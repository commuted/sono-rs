//! Glue between the Rust element graph and Python objects.
//!
//! The classes of this package wrap the types of the `sonor` crate, see
//! [`Wrapper`]. [`PyElement`] lets any Python object with the element protocol be
//! a child in a Rust element tree. Objects that are exactly one of this package's
//! own classes are sampled natively, without a Python method call.

use crate::elements::*;
use crate::music::Chord;
use pyo3::exceptions::{PyRecursionError, PyValueError};
use pyo3::prelude::*;
use pyo3::pyclass::boolean_struct::False;
use pyo3::types::{PyBool, PyDict, PyFloat, PyList, PyLong, PyString, PyTuple};
use pyo3::PyClass;
use serde_json::{Map, Value};
use sonor::binding::{find_sample_rate, flat_dump, numeric_msg, NumericMsg};
use sonor::protocol::AudioElement;
use std::any::Any;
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
// Wrappers
// ---------------------------------------------------------------------------

/// A Python class around a type of the `sonor` crate.
pub(crate) trait Wrapper {
    type Inner;

    fn inner(&self) -> &Self::Inner;
    fn inner_mut(&mut self) -> &mut Self::Inner;

    /// Raise what went wrong in the last call, if anything.
    fn check(&mut self) -> PyResult<()> {
        check()
    }
}

/// Define a Python class that wraps a type of the `sonor` crate.
macro_rules! wrapper {
    ($(#[$attr:meta])* $t:ident, $inner:ty $(, $check:item)?) => {
        $(#[$attr])*
        #[pyo3::pyclass(subclass, module = "sonor")]
        pub struct $t(pub(crate) $inner);

        impl $crate::bridge::Wrapper for $t {
            type Inner = $inner;

            fn inner(&self) -> &$inner {
                &self.0
            }

            fn inner_mut(&mut self) -> &mut $inner {
                &mut self.0
            }

            $($check)?
        }
    };
}
pub(crate) use wrapper;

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

fn native_sample<T>(obj: &PyAny) -> PyResult<f64>
where
    T: Wrapper + PyClass<Frozen = False>,
    T::Inner: AudioElement,
{
    let mut element = obj.downcast::<PyCell<T>>()?.try_borrow_mut()?;
    Ok(AudioElement::sample(element.inner_mut()))
}

fn native_pluck<T>(obj: &PyAny) -> PyResult<f64>
where
    T: Wrapper + PyClass<Frozen = False>,
    T::Inner: AudioElement,
{
    let mut element = obj.downcast::<PyCell<T>>()?.try_borrow_mut()?;
    Ok(AudioElement::sample_pluck(element.inner_mut()))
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

/// True if `obj` is an instance of one of this package's element classes.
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

    fn msg(&mut self, msg: NumericMsg) -> HashMap<String, String> {
        numeric_msg(self, msg)
    }

    fn dump(&self) -> HashMap<String, String> {
        flat_dump(&self.dump_value())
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
            find_sample_rate(&py_to_value(dump).ok()?)
        })
    }

    fn as_any(&self) -> Option<&dyn Any> {
        Some(self)
    }
}

/// The Python object of an optional child, or `None`.
pub(crate) fn child_object(py: Python<'_>, child: Option<&dyn AudioElement>) -> Option<PyObject> {
    let element = child?.as_any()?.downcast_ref::<PyElement>()?;
    Some(element.object().clone_ref(py))
}

// ---------------------------------------------------------------------------
// Shared Python methods
// ---------------------------------------------------------------------------

/// Python methods every node has, including `Chord`.
macro_rules! node_methods {
    ($t:ident) => {
        #[pymethods]
        impl $t {
            fn sample(&mut self) -> PyResult<f64> {
                let value = AudioElement::sample(self.inner_mut());
                self.check()?;
                Ok(value)
            }

            fn sample_pluck(&mut self) -> PyResult<f64> {
                let value = AudioElement::sample_pluck(self.inner_mut());
                self.check()?;
                Ok(value)
            }

            fn set_on(&mut self) -> PyResult<()> {
                AudioElement::set_on(self.inner_mut());
                self.check()
            }

            fn set_off(&mut self) -> PyResult<()> {
                AudioElement::set_off(self.inner_mut());
                self.check()
            }

            fn get_type(&self) -> &'static str {
                <$t as Wrapper>::Inner::TYPE
            }

            fn get_name(&self) -> String {
                AudioElement::get_name(self.inner())
            }

            #[getter]
            fn _name(&self) -> String {
                self.get_name()
            }

            fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
                let value = AudioElement::dump_value(self.inner());
                $crate::bridge::check()?;
                $crate::bridge::value_to_py(py, &value)
            }

            fn msg(&mut self, py: Python<'_>, msg: &PyAny) -> PyResult<PyObject> {
                let msg = $crate::bridge::py_to_value(msg)?;
                let result = AudioElement::msg_value(self.inner_mut(), &msg);
                self.check()?;
                let result = result.map_err($crate::bridge::value_err)?;
                $crate::bridge::value_to_py(py, &result)
            }
        }
    };
}
pub(crate) use node_methods;

/// [`node_methods`] plus the scale accessors of the element protocol.
macro_rules! element_methods {
    ($t:ident) => {
        $crate::bridge::node_methods!($t);

        #[pymethods]
        impl $t {
            fn get_scale(&self) -> f64 {
                AudioElement::get_scale(self.inner())
            }

            #[getter]
            fn _scale(&self) -> f64 {
                AudioElement::get_scale(self.inner())
            }

            fn set_scale(&mut self, scale: f64) {
                AudioElement::set_scale(self.inner_mut(), scale)
            }
        }
    };
}
pub(crate) use element_methods;
