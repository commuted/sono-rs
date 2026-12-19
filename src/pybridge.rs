//! Glue between the Rust element graph and Python objects.
//!
//! [`PyElement`] lets any Python object with the element protocol be a child
//! in a Rust element tree. Objects that are exactly one of this crate's own
//! classes are sampled natively, without a Python method call.

use crate::declick;
use crate::elements::*;
use crate::filters::BiquadFilter;
use crate::io_elements::{DeviceInputElement, WAVFileElement};
use crate::modulation::{EnvelopedElement, FrequencyModulation, ADSR, LFO};
use crate::music::Chord;
use crate::oscillators::{SawtoothElement, SquareElement, WhiteNoiseElement};
use crate::protocol::AudioElement;
use crate::value;
use pyo3::exceptions::{PyRecursionError, PyValueError};
use pyo3::prelude::*;
use pyo3::pyclass::boolean_struct::False;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PyLong, PyString, PyTuple};
use pyo3::PyClass;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;

// ---------------------------------------------------------------------------
// Deferred exceptions
// ---------------------------------------------------------------------------

thread_local! {
    static PENDING: RefCell<Option<PyErr>> = const { RefCell::new(None) };
}

/// Remember an exception raised somewhere below an infallible trait method.
pub(crate) fn defer(error: PyErr) {
    PENDING.with(|p| {
        p.borrow_mut().get_or_insert(error);
    });
}

/// Raise the exception recorded by [`defer`], if any.
pub(crate) fn check() -> PyResult<()> {
    match PENDING.with(|p| p.borrow_mut().take()) {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

pub(crate) fn value_err(message: impl Into<String>) -> PyErr {
    PyValueError::new_err(message.into())
}

// ---------------------------------------------------------------------------
// Value conversion
// ---------------------------------------------------------------------------

const MAX_DEPTH: usize = 900;

/// Convert a Python object to JSON. Objects without a JSON form become null.
pub(crate) fn py_to_value(obj: &PyAny) -> PyResult<Value> {
    convert(obj, 0)
}

fn convert(obj: &PyAny, depth: usize) -> PyResult<Value> {
    if depth > MAX_DEPTH {
        return Err(PyRecursionError::new_err("structure is nested too deeply"));
    }
    if obj.is_none() {
        return Ok(Value::Null);
    }
    if let Ok(b) = obj.downcast::<PyBool>() {
        return Ok(Value::Bool(b.is_true()));
    }
    if obj.is_instance_of::<PyLong>() {
        if let Ok(i) = obj.extract::<i64>() {
            return Ok(Value::from(i));
        }
        return Ok(Value::from(obj.extract::<f64>()?));
    }
    if obj.is_instance_of::<PyFloat>() {
        return Ok(Value::from(obj.extract::<f64>()?));
    }
    if let Ok(s) = obj.downcast::<PyString>() {
        return Ok(Value::from(s.to_str()?));
    }
    if let Ok(dict) = obj.downcast::<PyDict>() {
        let mut map = Map::new();
        for (key, v) in dict {
            map.insert(key.str()?.to_str()?.to_string(), convert(v, depth + 1)?);
        }
        return Ok(Value::Object(map));
    }
    if obj.is_instance_of::<PyList>() || obj.is_instance_of::<PyTuple>() {
        let items = obj.iter()?.map(|item| convert(item?, depth + 1));
        return Ok(Value::Array(items.collect::<PyResult<_>>()?));
    }
    // NumPy scalars and other number-likes
    if let Ok(i) = obj.extract::<i64>() {
        return Ok(Value::from(i));
    }
    Ok(obj.extract::<f64>().map(Value::from).unwrap_or(Value::Null))
}

pub(crate) fn value_to_py(py: Python<'_>, v: &Value) -> PyResult<PyObject> {
    Ok(match v {
        Value::Null => py.None(),
        Value::Bool(b) => b.into_py(py),
        Value::Number(n) => match (n.as_i64(), n.as_u64()) {
            (Some(i), _) => i.into_py(py),
            (None, Some(u)) => u.into_py(py),
            _ => n.as_f64().unwrap_or(f64::NAN).into_py(py),
        },
        Value::String(s) => s.into_py(py),
        Value::Array(items) => {
            let list = PyList::empty(py);
            for item in items {
                list.append(value_to_py(py, item)?)?;
            }
            list.into_py(py)
        }
        Value::Object(map) => {
            let dict = PyDict::new(py);
            for (key, item) in map {
                dict.set_item(key, value_to_py(py, item)?)?;
            }
            dict.into_py(py)
        }
    })
}

// ---------------------------------------------------------------------------
// PyElement
// ---------------------------------------------------------------------------

type SampleFn = fn(&PyAny) -> PyResult<f64>;

/// A Python object used as a node of a Rust element tree.
pub struct PyElement {
    obj: PyObject,
    sample: SampleFn,
    sample_pluck: SampleFn,
}

fn native_sample<T: AudioElement + PyClass<Frozen = False>>(obj: &PyAny) -> PyResult<f64> {
    Ok(obj.downcast::<PyCell<T>>()?.try_borrow_mut()?.sample())
}

fn native_pluck<T: AudioElement + PyClass<Frozen = False>>(obj: &PyAny) -> PyResult<f64> {
    Ok(obj
        .downcast::<PyCell<T>>()?
        .try_borrow_mut()?
        .sample_pluck())
}

fn dynamic_sample(obj: &PyAny) -> PyResult<f64> {
    obj.call_method0(pyo3::intern!(obj.py(), "sample"))?
        .extract()
}

fn dynamic_pluck(obj: &PyAny) -> PyResult<f64> {
    obj.call_method0(pyo3::intern!(obj.py(), "sample_pluck"))?
        .extract()
}

macro_rules! for_each_element {
    ($callback:ident, $obj:expr) => {
        $callback!(
            $obj,
            SoundElement,
            SumElements,
            MultiplyElements,
            MixElements,
            Pluck,
            FixedAttenuate,
            SawtoothElement,
            SquareElement,
            WhiteNoiseElement,
            LFO,
            FrequencyModulation,
            ADSR,
            EnvelopedElement,
            BiquadFilter,
            WAVFileElement,
            DeviceInputElement,
            Chord
        )
    };
}

macro_rules! sample_fns {
    ($obj:expr, $($t:ident),+) => {{
        let ty = $obj.get_type();
        // Exact type only: a Python subclass may override sample().
        $(if ty.is($obj.py().get_type::<$t>()) {
            return (native_sample::<$t>, native_pluck::<$t>);
        })+
    }};
}

macro_rules! is_any_instance {
    ($obj:expr, $($t:ident),+) => { false $(|| $obj.is_instance_of::<$t>())+ };
}

fn select_sample_fns(obj: &PyAny) -> (SampleFn, SampleFn) {
    for_each_element!(sample_fns, obj);
    (dynamic_sample, dynamic_pluck)
}

/// True if `obj` is an instance of one of this crate's element classes.
pub(crate) fn is_element(obj: &PyAny) -> bool {
    for_each_element!(is_any_instance, obj)
}

impl PyElement {
    pub fn new(obj: &PyAny) -> Self {
        let (sample, sample_pluck) = select_sample_fns(obj);
        PyElement {
            obj: obj.into_py(obj.py()),
            sample,
            sample_pluck,
        }
    }

    /// Wrap a child passed to `owner`, requiring a `sample` attribute.
    pub(crate) fn child(obj: &PyAny, owner: &str) -> PyResult<Box<dyn AudioElement>> {
        if !obj.hasattr("sample")? {
            return Err(value_err(format!(
                "object assignment to {} has no attribute sample()",
                owner
            )));
        }
        Ok(Box::new(PyElement::new(obj)))
    }

    pub(crate) fn opt_child(
        obj: Option<&PyAny>,
        owner: &str,
    ) -> PyResult<Option<Box<dyn AudioElement>>> {
        obj.map(|o| Self::child(o, owner)).transpose()
    }

    pub(crate) fn object(&self) -> &PyObject {
        &self.obj
    }

    fn attempt<R: Default>(&self, f: impl FnOnce(&PyAny) -> PyResult<R>) -> R {
        Python::with_gil(|py| {
            f(self.obj.as_ref(py)).unwrap_or_else(|error| {
                defer(error);
                R::default()
            })
        })
    }

    fn call(&self, method: &str) {
        self.attempt(|o| o.call_method0(method).map(|_| ()));
    }
}

impl AudioElement for PyElement {
    fn sample(&mut self) -> f64 {
        self.attempt(self.sample)
    }

    fn sample_pluck(&mut self) -> f64 {
        self.attempt(self.sample_pluck)
    }

    fn set_on(&mut self) {
        self.call("set_on");
    }

    fn set_off(&mut self) {
        self.call("set_off");
    }

    fn trigger(&mut self) {
        self.call("trigger");
    }

    fn release_envelope(&mut self) {
        self.call("release_envelope");
    }

    fn set_scale(&mut self, scale: f64) {
        self.attempt(|o| o.call_method1("set_scale", (scale,)).map(|_| ()));
    }

    fn get_scale(&self) -> f64 {
        self.attempt(|o| o.call_method0("get_scale")?.extract())
    }

    fn get_type(&self) -> String {
        self.attempt(|o| o.call_method0("get_type")?.extract())
    }

    fn get_name(&self) -> String {
        self.attempt(|o| o.call_method0("get_name")?.extract())
    }

    fn msg(&mut self, msg: value::NumericMsg) -> HashMap<String, String> {
        value::numeric_msg(self, msg)
    }

    fn dump(&self) -> HashMap<String, String> {
        value::flat_dump(&self.dump_value())
    }

    fn dump_value(&self) -> Value {
        self.attempt(|o| py_to_value(o.call_method0("dump")?))
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        Ok(self.attempt(|o| {
            let msg = value_to_py(o.py(), msg)?;
            py_to_value(o.call_method1("msg", (msg,))?)
        }))
    }

    fn carrier_frequency(&self) -> Option<f64> {
        self.attempt(|o| {
            if o.hasattr("set_frequency")? && o.hasattr("get_frequency")? {
                o.call_method0("get_frequency")?.extract().map(Some)
            } else {
                Ok(None)
            }
        })
    }

    fn set_carrier_frequency(&mut self, frequency: f64) {
        self.attempt(|o| {
            o.call_method1(pyo3::intern!(o.py(), "set_frequency"), (frequency,))
                .map(|_| ())
        });
    }

    fn find_sample_rate(&self) -> Option<f64> {
        // Elements without dump() are fine here, so no error is deferred
        Python::with_gil(|py| {
            let dump = self.obj.as_ref(py).call_method0("dump").ok()?;
            declick::find_sample_rate(&py_to_value(dump).ok()?)
        })
    }

    fn py_object(&self, py: Python<'_>) -> Option<PyObject> {
        Some(self.obj.clone_ref(py))
    }
}

/// The Python object of an optional child, or `None`.
pub(crate) fn child_object(
    py: Python<'_>,
    child: &Option<Box<dyn AudioElement>>,
) -> Option<PyObject> {
    child.as_ref().and_then(|c| c.py_object(py))
}

// ---------------------------------------------------------------------------
// Shared Python methods
// ---------------------------------------------------------------------------

/// Python-facing methods every node has, including `Chord`.
macro_rules! py_node_methods {
    ($t:ident) => {
        #[pyo3::pymethods]
        impl $t {
            #[pyo3(name = "sample")]
            fn py_sample(&mut self) -> pyo3::PyResult<f64> {
                let value = crate::protocol::AudioElement::sample(self);
                crate::pybridge::check()?;
                Ok(value)
            }

            #[pyo3(name = "sample_pluck")]
            fn py_sample_pluck(&mut self) -> pyo3::PyResult<f64> {
                let value = crate::protocol::AudioElement::sample_pluck(self);
                crate::pybridge::check()?;
                Ok(value)
            }

            #[pyo3(name = "set_on")]
            fn py_set_on(&mut self) -> pyo3::PyResult<()> {
                crate::protocol::AudioElement::set_on(self);
                crate::pybridge::check()
            }

            #[pyo3(name = "set_off")]
            fn py_set_off(&mut self) -> pyo3::PyResult<()> {
                crate::protocol::AudioElement::set_off(self);
                crate::pybridge::check()
            }

            #[pyo3(name = "get_type")]
            fn py_get_type(&self) -> &'static str {
                Self::TYPE
            }

            #[pyo3(name = "get_name")]
            fn py_get_name(&self) -> String {
                self.name.clone()
            }

            #[getter(_name)]
            fn py_name_attr(&self) -> String {
                self.name.clone()
            }

            #[pyo3(name = "dump")]
            fn py_dump(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::PyObject> {
                let value = crate::protocol::AudioElement::dump_value(self);
                crate::pybridge::check()?;
                crate::pybridge::value_to_py(py, &value)
            }

            #[pyo3(name = "msg")]
            fn py_msg(
                &mut self,
                py: pyo3::Python<'_>,
                msg: &pyo3::PyAny,
            ) -> pyo3::PyResult<pyo3::PyObject> {
                let msg = crate::pybridge::py_to_value(msg)?;
                let result = crate::protocol::AudioElement::msg_value(self, &msg);
                crate::pybridge::check()?;
                let result = result.map_err(crate::pybridge::value_err)?;
                crate::pybridge::value_to_py(py, &result)
            }
        }
    };
}
pub(crate) use py_node_methods;

/// [`py_node_methods`] plus the scale accessors of the element protocol.
macro_rules! py_element_methods {
    ($t:ident) => {
        crate::pybridge::py_node_methods!($t);

        #[pyo3::pymethods]
        impl $t {
            #[pyo3(name = "get_scale")]
            fn py_get_scale(&self) -> f64 {
                crate::protocol::AudioElement::get_scale(self)
            }

            #[getter(_scale)]
            fn py_scale_attr(&self) -> f64 {
                crate::protocol::AudioElement::get_scale(self)
            }

            #[pyo3(name = "set_scale")]
            fn py_set_scale(&mut self, scale: f64) {
                crate::protocol::AudioElement::set_scale(self, scale)
            }
        }
    };
}
pub(crate) use py_element_methods;
