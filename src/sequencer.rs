//! Event sequencing for multi-channel playback
//!
//! This module provides:
//! - Event: Occurs at specific time with actions
//! - Channel: Ordered list of events
//! - Sequencer: Multi-channel event processor
//! - DuplicateAmChordError: Exception for duplicate chord events

use crate::music::{Chord, Instrument};
use crate::protocol::AudioElement;
use crate::pybridge::{self, defer, py_to_value, value_err, value_to_py};
use crate::value::{auto_name, name_or_auto, round_half_even};
use indexmap::IndexMap;
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::pyclass::boolean_struct::False;
use pyo3::types::{PyDict, PyList};
use pyo3::PyClass;
use serde_json::{json, Value};
use std::collections::HashMap;

// Custom exception for duplicate chord events
pyo3::create_exception!(sonor, DuplicateAmChordError, PyException);

// ============================================================================
// Handles
// ============================================================================

/// Either a Rust value or a reference to its Python counterpart.
///
/// Python callers keep references to what they pass in, and expect later
/// changes to be seen and the same object to be handed back.
#[derive(Clone, Debug)]
pub enum Handle<T: PyClass> {
    Native(T),
    Object(Py<T>),
}

impl<T: PyClass> From<T> for Handle<T> {
    fn from(value: T) -> Self {
        Handle::Native(value)
    }
}

impl<T: PyClass<Frozen = False>> Handle<T> {
    /// Run `f` on the value.
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        match self {
            Handle::Native(value) => f(value),
            Handle::Object(object) => Python::with_gil(|py| f(&object.as_ref(py).borrow())),
        }
    }

    /// Run `f` on the value. If it is in use elsewhere, record an error for
    /// the calling Python method and return the default.
    fn with_mut<R: Default>(&mut self, f: impl FnOnce(&mut T) -> R) -> R {
        match self {
            Handle::Native(value) => f(value),
            Handle::Object(object) => {
                Python::with_gil(|py| match object.as_ref(py).try_borrow_mut() {
                    Ok(mut value) => f(&mut value),
                    Err(error) => {
                        defer(error.into());
                        R::default()
                    }
                })
            }
        }
    }
}

impl<T: PyClass + Clone> Handle<T>
where
    T: Into<PyClassInitializer<T>>,
{
    fn object(&self, py: Python<'_>) -> PyResult<PyObject> {
        Ok(match self {
            Handle::Native(value) => Py::new(py, value.clone())?.into_py(py),
            Handle::Object(object) => object.clone_ref(py).into_py(py),
        })
    }
}

impl Handle<Chord> {
    fn same(&self, other: &Self) -> bool {
        match (self, other) {
            (Handle::Native(a), Handle::Native(b)) => a.same(b),
            (Handle::Object(a), Handle::Object(b)) => a.is(b),
            _ => false,
        }
    }
}

// ============================================================================
// Event Inner Types
// ============================================================================

/// Represents a chord action in an event
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct AmChord {
    pub instrument: String,
    pub chord: Handle<Chord>,
    pub action: String,
    pub duration: i64,
}

impl AmChord {
    pub fn new(
        instrument: String,
        chord: impl Into<Handle<Chord>>,
        action: String,
        duration: i64,
    ) -> Result<Self, String> {
        if duration < 0 {
            return Err("Duration must be non-negative".to_string());
        }
        if !matches!(action.as_str(), "add" | "rm" | "add_pluck" | "pluck") {
            return Err("AmChord action must be one of: add, rm, add_pluck, pluck".to_string());
        }
        Ok(AmChord {
            instrument,
            chord: chord.into(),
            action,
            duration,
        })
    }
}

#[pymethods]
impl AmChord {
    #[new]
    fn py_new(instrument: String, chord: &PyAny, action: String, duration: i64) -> PyResult<Self> {
        if duration < 0 {
            return Err(value_err("Duration must be non-negative"));
        }
        let chord: Py<Chord> = chord
            .extract()
            .map_err(|_| value_err("chord must be a Chord instance"))?;
        Self::new(instrument, Handle::Object(chord), action, duration).map_err(value_err)
    }

    #[getter(_instrument)]
    fn py_instrument(&self) -> &str {
        &self.instrument
    }

    #[getter(_chord)]
    fn py_chord(&self, py: Python<'_>) -> PyResult<PyObject> {
        self.chord.object(py)
    }

    #[getter(_action)]
    fn py_action(&self) -> &str {
        &self.action
    }

    #[getter(_duration)]
    fn py_duration(&self) -> i64 {
        self.duration
    }
}

/// Represents an exception event
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct AmException {
    pub message: String,
}

#[pymethods]
impl AmException {
    #[new]
    pub fn new(message: String) -> Self {
        AmException { message }
    }

    #[getter(_message)]
    fn py_message(&self) -> &str {
        &self.message
    }
}

/// Represents a lyric event
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct AmLyric {
    pub text: String,
}

#[pymethods]
impl AmLyric {
    #[new]
    pub fn new(text: String) -> Self {
        AmLyric { text }
    }

    #[getter(_text)]
    fn py_text(&self) -> &str {
        &self.text
    }
}

type Dict = HashMap<String, Value>;

fn dict_from_py(obj: &PyAny) -> PyResult<Dict> {
    match py_to_value(obj)? {
        Value::Object(map) => Ok(map.into_iter().collect()),
        _ => Ok(Dict::new()),
    }
}

/// The caller's own object if there is one, else `dict` converted to Python.
fn dict_object(py: Python<'_>, dict: &Dict, object: &Option<PyObject>) -> PyResult<PyObject> {
    match object {
        Some(object) => Ok(object.clone_ref(py)),
        None => value_to_py(py, &json!(dict)),
    }
}

/// Represents a message event
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct AmMSG {
    pub msg: Dict,
    /// The dict passed from Python, which may hold values JSON cannot.
    object: Option<PyObject>,
}

impl AmMSG {
    pub fn new(msg: Dict) -> Self {
        AmMSG { msg, object: None }
    }
}

#[pymethods]
impl AmMSG {
    #[new]
    fn py_new(msg: &PyAny) -> PyResult<Self> {
        Ok(AmMSG {
            msg: dict_from_py(msg)?,
            object: Some(msg.into_py(msg.py())),
        })
    }

    #[getter(_msg)]
    fn py_msg(&self, py: Python<'_>) -> PyResult<PyObject> {
        dict_object(py, &self.msg, &self.object)
    }
}

/// Represents a device control event
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct AmControl {
    pub device: String,
    pub action: String,
    pub parameters: Dict,
    /// The parameters passed from Python, see [`AmMSG`].
    object: Option<PyObject>,
}

impl AmControl {
    pub fn new(device: String, action: String, parameters: Option<Dict>) -> Self {
        AmControl {
            device,
            action,
            parameters: parameters.unwrap_or_default(),
            object: None,
        }
    }
}

#[pymethods]
impl AmControl {
    #[new]
    #[pyo3(signature = (device, action, parameters=None))]
    fn py_new(device: String, action: String, parameters: Option<&PyAny>) -> PyResult<Self> {
        Ok(AmControl {
            device,
            action,
            parameters: parameters
                .map(dict_from_py)
                .transpose()?
                .unwrap_or_default(),
            object: parameters.map(|p| p.into_py(p.py())),
        })
    }

    #[getter(_device)]
    fn py_device(&self) -> &str {
        &self.device
    }

    #[getter(_action)]
    fn py_action(&self) -> &str {
        &self.action
    }

    #[getter(_parameters)]
    fn py_parameters(&self, py: Python<'_>) -> PyResult<PyObject> {
        dict_object(py, &self.parameters, &self.object)
    }
}

/// Represents a word-synchronized lyric event
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct AmSyncLyric {
    pub sentence: String,
    pub word_index: i32,
}

impl AmSyncLyric {
    pub fn new(sentence: String, word_index: i32) -> Result<Self, String> {
        if word_index < 0 {
            return Err("word_index must be non-negative".to_string());
        }
        Ok(AmSyncLyric {
            sentence,
            word_index,
        })
    }
}

#[pymethods]
impl AmSyncLyric {
    #[new]
    fn py_new(sentence: String, word_index: i32) -> PyResult<Self> {
        Self::new(sentence, word_index).map_err(value_err)
    }

    #[getter(_sentence)]
    fn py_sentence(&self) -> &str {
        &self.sentence
    }

    #[getter(_word_index)]
    fn py_word_index(&self) -> i32 {
        self.word_index
    }
}

/// Enum to hold any event type
#[derive(Clone, Debug)]
pub enum EventItem {
    Chord(AmChord),
    Exception(AmException),
    Lyric(AmLyric),
    Message(AmMSG),
    Control(AmControl),
    SyncLyric(AmSyncLyric),
}

impl EventItem {
    fn from_object(obj: &PyAny) -> Option<Self> {
        obj.extract::<AmChord>()
            .map(EventItem::Chord)
            .or_else(|_| obj.extract().map(EventItem::Exception))
            .or_else(|_| obj.extract().map(EventItem::Lyric))
            .or_else(|_| obj.extract().map(EventItem::Message))
            .or_else(|_| obj.extract().map(EventItem::Control))
            .or_else(|_| obj.extract().map(EventItem::SyncLyric))
            .ok()
    }

    fn object(&self, py: Python<'_>) -> PyResult<PyObject> {
        Ok(match self.clone() {
            EventItem::Chord(item) => Py::new(py, item)?.into_py(py),
            EventItem::Exception(item) => Py::new(py, item)?.into_py(py),
            EventItem::Lyric(item) => Py::new(py, item)?.into_py(py),
            EventItem::Message(item) => Py::new(py, item)?.into_py(py),
            EventItem::Control(item) => Py::new(py, item)?.into_py(py),
            EventItem::SyncLyric(item) => Py::new(py, item)?.into_py(py),
        })
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        match self {
            EventItem::Chord(c) => json!({
                "type": "AmChord",
                "instrument": c.instrument,
                "chord": c.chord.with(|chord| chord.dump_value()),
                "action": c.action,
                "duration": c.duration,
            }),
            EventItem::Exception(e) => json!({"type": "AmException", "message": e.message}),
            EventItem::Lyric(l) => json!({"type": "AmLyric", "text": l.text}),
            EventItem::Message(m) => json!({"type": "AmMSG", "msg": m.msg}),
            EventItem::Control(c) => json!({
                "type": "AmControl",
                "device": c.device,
                "action": c.action,
                "parameters": c.parameters,
            }),
            EventItem::SyncLyric(s) => json!({
                "type": "AmSyncLyric",
                "sentence": s.sentence,
                "word_index": s.word_index,
            }),
        }
    }

    fn dump_object(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = value_to_py(py, &self.dump_value())?;
        match self {
            EventItem::Message(m) => dump.as_ref(py).set_item("msg", m.py_msg(py)?)?,
            EventItem::Control(c) => dump
                .as_ref(py)
                .set_item("parameters", c.py_parameters(py)?)?,
            _ => {}
        }
        Ok(dump)
    }
}

// ============================================================================
// Python message helpers
// ============================================================================

/// The commands addressed to `name`, if any.
fn commands_for<'py>(msg: &'py PyDict, name: &str) -> PyResult<Option<&'py PyDict>> {
    match msg.get_item(name)? {
        Some(commands) => Ok(Some(commands.downcast()?)),
        None => Ok(None),
    }
}

// ============================================================================
// Event Class
// ============================================================================

#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct Event {
    name: String,
    time: i64,
    event: Option<EventItem>,
    /// The Python object passed as event item.
    object: Option<PyObject>,
}

fn check_time(time: i64, what: &str) -> Result<(), String> {
    if time < 0 {
        return Err(format!("{} must be non-negative", what));
    }
    Ok(())
}

#[pymethods]
impl Event {
    #[new]
    #[pyo3(signature = (ptime, event=None, name=None))]
    fn py_new(ptime: i64, event: Option<&PyAny>, name: Option<String>) -> PyResult<Self> {
        let mut result = Self::new_rust(ptime, name).map_err(value_err)?;
        if let Some(item) = event {
            result.event = EventItem::from_object(item);
            result.object = Some(item.into_py(item.py()));
        }
        Ok(result)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn AmChord(py: Python<'_>) -> PyObject {
        py.get_type::<AmChord>().into_py(py)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn AmException(py: Python<'_>) -> PyObject {
        py.get_type::<AmException>().into_py(py)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn AmLyric(py: Python<'_>) -> PyObject {
        py.get_type::<AmLyric>().into_py(py)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn AmMSG(py: Python<'_>) -> PyObject {
        py.get_type::<AmMSG>().into_py(py)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn AmControl(py: Python<'_>) -> PyObject {
        py.get_type::<AmControl>().into_py(py)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn AmSyncLyric(py: Python<'_>) -> PyObject {
        py.get_type::<AmSyncLyric>().into_py(py)
    }

    fn add_event(&mut self, item: &PyAny) -> PyResult<()> {
        self.event = Some(EventItem::from_object(item).ok_or_else(|| {
            value_err(
                "item must be one of: Event.AmChord, Event.AmException, Event.AmLyric, \
                 Event.AmMSG, Event.AmControl, Event.AmSyncLyric",
            )
        })?);
        self.object = Some(item.into_py(item.py()));
        Ok(())
    }

    fn get_event(&self, py: Python<'_>) -> PyResult<Option<PyObject>> {
        match (&self.object, &self.event) {
            (Some(object), _) => Ok(Some(object.clone_ref(py))),
            (None, Some(item)) => item.object(py).map(Some),
            (None, None) => Ok(None),
        }
    }

    fn get_type(&self) -> &'static str {
        "Event"
    }

    fn get_time(&self) -> i64 {
        self.time
    }

    fn set_time(&mut self, ptime: i64) -> PyResult<()> {
        self.set_time_rust(ptime).map_err(value_err)
    }

    fn get_name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: String) {
        self.name = name;
    }

    fn msg(&mut self, py: Python<'_>, msg: &PyDict) -> PyResult<PyObject> {
        let name = self.name.clone();
        let results = PyDict::new(py);
        for (cmd, args) in commands_for(msg, &name)?.into_iter().flatten() {
            let cmd: &str = cmd.extract()?;
            match cmd {
                "get_time" => results.set_item(cmd, self.time)?,
                "set_time" => self.set_time(args.get_item(0)?.extract()?)?,
                "get_type" => results.set_item(cmd, self.get_type())?,
                "get_name" => results.set_item(cmd, &self.name)?,
                "set_name" => self.name = args.get_item(0)?.extract()?,
                "get_event" => results.set_item(cmd, self.get_event(py)?)?,
                _ => {}
            }
        }
        wrap_results(py, &name, results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = PyDict::new(py);
        dump.set_item("get_type", self.get_type())?;
        dump.set_item("get_time", self.time)?;
        dump.set_item("get_name", &self.name)?;
        let item = self.event.as_ref().map(|e| e.dump_object(py)).transpose()?;
        dump.set_item("event", item)?;
        pybridge::check()?;
        Ok(dump.into_py(py))
    }
}

fn wrap_results(py: Python<'_>, name: &str, results: &PyDict) -> PyResult<PyObject> {
    let outer = PyDict::new(py);
    outer.set_item(name, results)?;
    Ok(outer.into_py(py))
}

// Rust API for Event
impl Event {
    pub fn new_rust(ptime: i64, name: Option<String>) -> Result<Self, String> {
        check_time(ptime, "Event time")?;
        Ok(Event {
            name: name_or_auto(name, "Event"),
            time: ptime,
            event: None,
            object: None,
        })
    }

    pub fn add_event_item(&mut self, item: EventItem) {
        self.event = Some(item);
        self.object = None;
    }

    pub fn get_event_item(&self) -> Option<&EventItem> {
        self.event.as_ref()
    }

    pub fn get_time_rust(&self) -> i64 {
        self.time
    }

    pub fn set_time_rust(&mut self, ptime: i64) -> Result<(), String> {
        check_time(ptime, "Event time")?;
        self.time = ptime;
        Ok(())
    }

    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }

    pub fn set_name_rust(&mut self, name: String) {
        self.name = name;
    }

    pub fn get_type_rust(&self) -> &'static str {
        "Event"
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        json!({
            "get_type": "Event",
            "get_time": self.time,
            "get_name": self.name,
            "event": self.event.as_ref().map(EventItem::dump_value),
        })
    }

    fn has_chord(&self) -> bool {
        matches!(self.event, Some(EventItem::Chord(_)))
    }
}

// ============================================================================
// Channel Class
// ============================================================================

#[pyclass(subclass, module = "sonor")]
#[derive(Clone)]
pub struct Channel {
    name: String,
    event_list: Vec<(i64, Handle<Event>)>, // (ptime, Event) sorted by ptime
}

#[pymethods]
impl Channel {
    #[new]
    #[pyo3(signature = (event_list=None, name=None))]
    fn py_new(event_list: Option<Vec<&PyAny>>, name: Option<String>) -> PyResult<Self> {
        let mut channel = Channel::new_rust(name);
        for event in event_list.into_iter().flatten() {
            channel.add_event(event)?;
        }
        Ok(channel)
    }

    fn get_type(&self) -> &'static str {
        "Channel"
    }

    fn get_name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: String) {
        self.name = name;
    }

    fn add_event(&mut self, entry: &PyAny) -> PyResult<()> {
        let event: Py<Event> = entry
            .extract()
            .map_err(|_| value_err("add_event must be an Event instance"))?;
        let handle = Handle::Object(event);
        let ptime = handle.with(|e| e.time);
        self.insert(handle).map_err(|message| {
            let error = DuplicateAmChordError::new_err(message);
            // Setting an attribute on a fresh exception cannot fail.
            let _ = error.value(entry.py()).setattr("ptime", ptime);
            error
        })
    }

    #[pyo3(signature = (event_list, offset=0))]
    fn add_event_list(&mut self, event_list: Vec<&PyAny>, offset: i64) -> PyResult<()> {
        for object in event_list {
            if let Ok(event) = object.downcast::<PyCell<Event>>() {
                let time = event.borrow().time + offset;
                event.borrow_mut().set_time(time)?;
                self.add_event(object)?;
            }
        }
        Ok(())
    }

    fn get_events(&self, py: Python<'_>, ptime: i64) -> PyResult<Vec<PyObject>> {
        self.handles_at(ptime).map(|e| e.object(py)).collect()
    }

    fn remove_event(&mut self, name: &str) -> PyResult<()> {
        self.remove_event_rust(name).map_err(value_err)
    }

    fn get_event_list(&self, py: Python<'_>) -> PyResult<Vec<PyObject>> {
        self.event_list.iter().map(|(_, e)| e.object(py)).collect()
    }

    fn next_event(&self, ptime: i64) -> Option<i64> {
        self.next_event_rust(ptime)
    }

    fn get_ptime_list(&self) -> Vec<i64> {
        self.get_ptime_list_rust()
    }

    fn msg(&mut self, py: Python<'_>, msg: &PyDict) -> PyResult<PyObject> {
        let name = self.name.clone();
        let results = PyDict::new(py);
        if let Some(commands) = commands_for(msg, &name)? {
            for (cmd, args) in commands {
                let cmd: &str = cmd.extract()?;
                match cmd {
                    "get_name" => results.set_item(cmd, &self.name)?,
                    "set_name" => self.name = args.get_item(0)?.extract()?,
                    "get_type" => results.set_item(cmd, self.get_type())?,
                    "get_event_list" => results.set_item(cmd, self.get_event_list(py)?)?,
                    "next_event" => {
                        let ptime = args.get_item(0)?.extract()?;
                        results.set_item(cmd, self.next_event(ptime))?;
                    }
                    "get_ptime_list" => results.set_item(cmd, self.get_ptime_list())?,
                    "get_events" => {
                        let ptime = args.get_item(0)?.extract()?;
                        results.set_item(cmd, self.get_events(py, ptime)?)?;
                    }
                    _ => {}
                }
            }
            // Route messages to underlying events
            for (_, event) in &self.event_list {
                let event = event.object(py)?;
                let result = event.call_method1(py, "msg", (msg,))?;
                results.set_item(event.call_method0(py, "get_name")?, result)?;
            }
        }
        wrap_results(py, &name, results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = PyDict::new(py);
        dump.set_item("get_type", self.get_type())?;
        dump.set_item("get_name", &self.name)?;
        let events = PyList::empty(py);
        for (_, event) in &self.event_list {
            events.append(event.with(|e| e.dump(py))?)?;
        }
        dump.set_item("events", events)?;
        Ok(dump.into_py(py))
    }
}

// Rust API for Channel
impl Channel {
    pub fn new_rust(name: Option<String>) -> Self {
        Channel {
            name: name_or_auto(name, "Channel"),
            event_list: Vec::new(),
        }
    }

    /// Add an event, keeping the list sorted by time.
    ///
    /// Fails if it would be the second AmChord at the same time.
    pub fn add_event_rust(&mut self, event: Event) -> Result<(), String> {
        self.insert(Handle::Native(event))
    }

    fn insert(&mut self, event: Handle<Event>) -> Result<(), String> {
        let (ptime, is_chord) = event.with(|e| (e.time, e.has_chord()));
        if is_chord && self.handles_at(ptime).any(|e| e.with(Event::has_chord)) {
            return Err(format!("An AmChord already exists at ptime {}", ptime));
        }
        let index = self.event_list.partition_point(|(pt, _)| *pt <= ptime);
        self.event_list.insert(index, (ptime, event));
        Ok(())
    }

    fn handles_at(&self, ptime: i64) -> impl Iterator<Item = &Handle<Event>> {
        self.event_list
            .iter()
            .filter(move |(pt, _)| *pt == ptime)
            .map(|(_, event)| event)
    }

    /// All events at `ptime`.
    pub fn get_events_rust(&self, ptime: i64) -> Vec<Event> {
        self.handles_at(ptime)
            .map(|event| event.with(Event::clone))
            .collect()
    }

    pub fn remove_event_rust(&mut self, name: &str) -> Result<(), String> {
        let index = self
            .event_list
            .iter()
            .position(|(_, event)| event.with(|e| e.name == name))
            .ok_or_else(|| format!("Event '{}' not found in list", name))?;
        self.event_list.remove(index);
        Ok(())
    }

    /// Time of the first event at or after `ptime`.
    pub fn next_event_rust(&self, ptime: i64) -> Option<i64> {
        let index = self.event_list.partition_point(|(pt, _)| *pt < ptime);
        self.event_list.get(index).map(|(pt, _)| *pt)
    }

    /// Distinct event times, earliest first.
    pub fn get_ptime_list_rust(&self) -> Vec<i64> {
        let mut times: Vec<i64> = self.event_list.iter().map(|(pt, _)| *pt).collect();
        times.dedup();
        times
    }

    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }

    pub fn set_name_rust(&mut self, name: String) {
        self.name = name;
    }

    pub fn get_type_rust(&self) -> &'static str {
        "Channel"
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        let events = self.event_list.iter();
        json!({
            "get_type": "Channel",
            "get_name": self.name,
            "events": events.map(|(_, e)| e.with(Event::dump_value)).collect::<Vec<_>>(),
        })
    }
}

// ============================================================================
// Sequencer Class
// ============================================================================

struct SequencerChannel {
    events: Handle<Channel>,
    instruments: Vec<InstrumentHandle>,
}

enum InstrumentHandle {
    Native(Box<Instrument>),
    Object(Py<Instrument>),
}

impl InstrumentHandle {
    fn dump_value(&self) -> Value {
        match self {
            InstrumentHandle::Native(i) => i.dump_value(),
            InstrumentHandle::Object(i) => {
                Python::with_gil(|py| i.as_ref(py).borrow().dump_value())
            }
        }
    }
}

/// What one channel produced for one sample.
pub struct ChannelOutput {
    pub channel: String,
    pub sample: f64,
    /// Items of the events at this time, chords included.
    pub items: Vec<EventItem>,
}

#[pyclass(subclass, module = "sonor")]
pub struct Sequencer {
    name: String,
    channels: IndexMap<String, SequencerChannel>,
    time: i64,
    release_samples: i64,
    active_channel: IndexMap<String, Option<(Handle<Chord>, i64)>>, // (chord, end_time)
    // Fading-out chord per channel (chord, samples_remaining). Separate from
    // active_channel, which is None as soon as a note has ended.
    releasing: IndexMap<String, (Handle<Chord>, i64)>,
    // Samples obtained by plucking a channel's active chord while processing
    // events. They are part of the sound, so step() outputs them.
    plucked: HashMap<String, f64>,
    next_event_time: i64,
    event_q: IndexMap<String, Vec<i64>>,
}

fn no_channel(name: &str) -> String {
    format!("{} channel not found in _channels", name)
}

#[pymethods]
impl Sequencer {
    #[new]
    #[pyo3(signature = (channels=None, name=None, sample_rate=44100, release_sec=0.005))]
    fn py_new(
        channels: Option<&PyDict>,
        name: Option<String>,
        sample_rate: i32,
        release_sec: f64,
    ) -> PyResult<Self> {
        let mut sequencer = Self::new_rust(name, sample_rate, release_sec);
        for (name, entry) in channels.into_iter().flatten() {
            let channel = entry.get_item("event_list")?.extract()?;
            let instruments = entry.get_item("instruments")?.extract()?;
            sequencer.add_channel(name.extract()?, channel, instruments);
        }
        Ok(sequencer)
    }

    fn get_type(&self) -> &'static str {
        "Sequencer"
    }

    fn get_name(&self) -> &str {
        &self.name
    }

    fn set_name(&mut self, name: String) {
        self.name = name;
    }

    fn get_time(&self) -> i64 {
        self.time
    }

    fn set_time(&mut self, time: i64) -> PyResult<()> {
        self.set_time_rust(time).map_err(value_err)
    }

    #[pyo3(signature = (name, channel, instruments=None))]
    fn add_channel(
        &mut self,
        name: String,
        channel: Py<Channel>,
        instruments: Option<Vec<Py<Instrument>>>,
    ) {
        let instruments = instruments.into_iter().flatten();
        self.insert_channel(
            name,
            Handle::Object(channel),
            instruments.map(InstrumentHandle::Object).collect(),
        );
    }

    /// `{"event_list": Channel, "instruments": [Instrument]}` of a channel.
    fn get_channel(&self, py: Python<'_>, name: &str) -> PyResult<PyObject> {
        let entry = PyDict::new(py);
        entry.set_item("event_list", self.get_event_list(py, name)?)?;
        entry.set_item("instruments", self.get_instruments(py, name)?)?;
        Ok(entry.into_py(py))
    }

    fn get_event_list(&self, py: Python<'_>, name: &str) -> PyResult<PyObject> {
        self.channel(name).map_err(value_err)?.events.object(py)
    }

    fn get_instruments(&self, py: Python<'_>, name: &str) -> PyResult<Vec<Option<PyObject>>> {
        let channel = self.channel(name).map_err(value_err)?;
        Ok(channel
            .instruments
            .iter()
            .map(|i| match i {
                InstrumentHandle::Object(object) => Some(object.clone_ref(py).into_py(py)),
                InstrumentHandle::Native(_) => None,
            })
            .collect())
    }

    fn add_instrument_to_channel(
        &mut self,
        channel_name: &str,
        instrument: Py<Instrument>,
    ) -> PyResult<()> {
        self.channels
            .get_mut(channel_name)
            .ok_or_else(|| value_err(no_channel(channel_name)))?
            .instruments
            .push(InstrumentHandle::Object(instrument));
        Ok(())
    }

    fn remove_channel(&mut self, name: &str) -> PyResult<()> {
        self.remove_channel_rust(name).map_err(value_err)
    }

    fn init(&mut self) {
        self.init_rust();
    }

    fn generate_event_queue(&mut self) {
        self.generate_event_queue_rust();
    }

    fn process_events(&mut self) -> PyResult<()> {
        self.process_events_rust();
        pybridge::check()
    }

    /// Generate one sample per channel, plus the items of any events.
    fn sample(&mut self, py: Python<'_>) -> PyResult<PyObject> {
        let outputs = self.step();
        pybridge::check()?;
        let result = PyList::empty(py);
        for output in outputs {
            let lyrics = PyList::empty(py);
            let messages = PyList::empty(py);
            let controls = PyList::empty(py);
            let sync_lyrics = PyList::empty(py);
            for item in &output.items {
                match item {
                    EventItem::Lyric(lyric) => lyrics.append(&lyric.text)?,
                    EventItem::Message(msg) => messages.append(msg.py_msg(py)?)?,
                    EventItem::Control(control) => {
                        let dict = PyDict::new(py);
                        dict.set_item("device", &control.device)?;
                        dict.set_item("action", &control.action)?;
                        dict.set_item("parameters", control.py_parameters(py)?)?;
                        controls.append(dict)?;
                    }
                    EventItem::SyncLyric(sync) => {
                        let dict = PyDict::new(py);
                        dict.set_item("sentence", &sync.sentence)?;
                        dict.set_item("word_index", sync.word_index)?;
                        sync_lyrics.append(dict)?;
                    }
                    EventItem::Chord(_) | EventItem::Exception(_) => {}
                }
            }
            let dict = PyDict::new(py);
            dict.set_item(pyo3::intern!(py, "channel"), output.channel)?;
            dict.set_item(pyo3::intern!(py, "sample"), output.sample)?;
            dict.set_item(pyo3::intern!(py, "lyrics"), lyrics)?;
            dict.set_item(pyo3::intern!(py, "messages"), messages)?;
            dict.set_item(pyo3::intern!(py, "controls"), controls)?;
            dict.set_item(pyo3::intern!(py, "sync_lyrics"), sync_lyrics)?;
            result.append(dict)?;
        }
        Ok(result.into_py(py))
    }

    fn msg(&mut self, py: Python<'_>, msg: &PyDict) -> PyResult<PyObject> {
        let name = self.name.clone();
        let results = PyDict::new(py);
        if let Some(commands) = commands_for(msg, &name)? {
            for (cmd, args) in commands {
                let cmd: &str = cmd.extract()?;
                match cmd {
                    "get_name" => results.set_item(cmd, &self.name)?,
                    "set_name" => self.name = args.get_item(0)?.extract()?,
                    "get_type" => results.set_item(cmd, self.get_type())?,
                    "get_time" => results.set_item(cmd, self.time)?,
                    "set_time" => self.set_time(args.get_item(0)?.extract()?)?,
                    _ => {}
                }
            }
            // Route messages to underlying channels
            for (channel_name, channel) in &self.channels {
                let channel = channel.events.object(py)?;
                results.set_item(channel_name, channel.call_method1(py, "msg", (msg,))?)?;
            }
        }
        wrap_results(py, &name, results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let channels = PyDict::new(py);
        for (name, channel) in &self.channels {
            let instruments = PyList::empty(py);
            for instrument in &channel.instruments {
                instruments.append(value_to_py(py, &instrument.dump_value())?)?;
            }
            let entry = PyDict::new(py);
            entry.set_item("event_list", channel.events.with(|c| c.dump(py))?)?;
            entry.set_item("instruments", instruments)?;
            channels.set_item(name, entry)?;
        }
        pybridge::check()?;
        let dump = PyDict::new(py);
        dump.set_item("get_type", self.get_type())?;
        dump.set_item("get_name", &self.name)?;
        dump.set_item("get_time", self.time)?;
        dump.set_item("channels", channels)?;
        Ok(dump.into_py(py))
    }

    // Snapshots of the internal state, under sono's attribute names

    #[getter(_channels)]
    fn py_channels(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for name in self.channels.keys() {
            dict.set_item(name, self.get_channel(py, name)?)?;
        }
        Ok(dict.into_py(py))
    }

    #[getter(_active_channel)]
    fn py_active_channel(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, active) in &self.active_channel {
            let active = match active {
                Some((chord, end_time)) => Some((chord.object(py)?, *end_time)),
                None => None,
            };
            dict.set_item(name, active)?;
        }
        Ok(dict.into_py(py))
    }

    #[getter(_releasing)]
    fn py_releasing(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, (chord, remaining)) in &self.releasing {
            dict.set_item(name, (chord.object(py)?, *remaining))?;
        }
        Ok(dict.into_py(py))
    }

    #[getter(_event_q)]
    fn py_event_q(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, times) in &self.event_q {
            dict.set_item(name, times.clone())?;
        }
        Ok(dict.into_py(py))
    }

    #[getter(_release_samples)]
    fn py_release_samples(&self) -> i64 {
        self.release_samples
    }
}

// Rust API for Sequencer
impl Sequencer {
    /// Create a sequencer.
    ///
    /// Notes end with a linear fade of `release_sec` seconds (at least one
    /// sample) so that they stop without a click.
    pub fn new_rust(name: Option<String>, sample_rate: i32, release_sec: f64) -> Self {
        let release_samples = round_half_even(release_sec * sample_rate as f64) as i64;
        Sequencer {
            name: name
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| auto_name("Sequencer")),
            channels: IndexMap::new(),
            time: 0,
            release_samples: release_samples.max(1),
            active_channel: IndexMap::new(),
            releasing: IndexMap::new(),
            plucked: HashMap::new(),
            next_event_time: 0,
            event_q: IndexMap::new(),
        }
    }

    pub fn add_channel_rust(
        &mut self,
        name: String,
        channel: Channel,
        instruments: Vec<Instrument>,
    ) {
        let instruments = instruments.into_iter();
        self.insert_channel(
            name,
            Handle::Native(channel),
            instruments
                .map(|i| InstrumentHandle::Native(Box::new(i)))
                .collect(),
        );
    }

    fn insert_channel(
        &mut self,
        name: String,
        events: Handle<Channel>,
        instruments: Vec<InstrumentHandle>,
    ) {
        self.channels.insert(
            name.clone(),
            SequencerChannel {
                events,
                instruments,
            },
        );
        self.active_channel.insert(name, None);
        self.generate_event_queue_rust();
    }

    pub fn remove_channel_rust(&mut self, name: &str) -> Result<(), String> {
        self.channels
            .shift_remove(name)
            .ok_or_else(|| no_channel(name))?;
        self.active_channel.shift_remove(name);
        self.releasing.shift_remove(name);
        self.plucked.remove(name);
        self.generate_event_queue_rust();
        Ok(())
    }

    fn channel(&self, name: &str) -> Result<&SequencerChannel, String> {
        self.channels.get(name).ok_or_else(|| no_channel(name))
    }

    pub fn init_rust(&mut self) {
        self.generate_event_queue_rust();
    }

    pub fn generate_event_queue_rust(&mut self) {
        self.event_q = self
            .channels
            .iter()
            .map(|(name, c)| (name.clone(), c.events.with(Channel::get_ptime_list_rust)))
            .collect();
    }

    pub fn get_time_rust(&self) -> i64 {
        self.time
    }

    pub fn set_time_rust(&mut self, time: i64) -> Result<(), String> {
        check_time(time, "Time")?;
        self.time = time;
        Ok(())
    }

    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }

    pub fn get_type_rust(&self) -> &'static str {
        "Sequencer"
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        let mut channels = json!({});
        for (name, channel) in &self.channels {
            let instruments = channel.instruments.iter();
            channels[name.as_str()] = json!({
                "event_list": channel.events.with(Channel::dump_value),
                "instruments": instruments.map(|i| i.dump_value()).collect::<Vec<_>>(),
            });
        }
        json!({
            "get_type": "Sequencer",
            "get_name": self.name,
            "get_time": self.time,
            "channels": channels,
        })
    }

    /// Next sample of the channel's fading-out chord, or 0.0 if there is none.
    fn release_sample(&mut self, channel_name: &str) -> f64 {
        let Some((chord, remaining)) = self.releasing.get_mut(channel_name) else {
            return 0.0;
        };
        let fade = *remaining as f64 / self.release_samples as f64;
        let value = chord.with_mut(|c| c.sample()) * fade;
        *remaining -= 1;
        if *remaining <= 0 {
            chord.with_mut(|c| c.set_off());
            self.releasing.shift_remove(channel_name);
        }
        value
    }

    /// Apply the chord events at the current time.
    pub fn process_events_rust(&mut self) {
        let mut actions = Vec::new();
        for (name, channel) in &self.channels {
            channel.events.with(|c| {
                for event in c.handles_at(self.time) {
                    if let Some(EventItem::Chord(chord)) = event.with(|e| e.event.clone()) {
                        actions.push((name.clone(), chord));
                    }
                }
            });
        }
        for (name, item) in actions {
            match item.action.as_str() {
                "pluck" => {
                    if let Some(Some((chord, _))) = self.active_channel.get_mut(&name) {
                        let first = chord.with_mut(|c| c.sample_pluck());
                        self.plucked.insert(name, first);
                    }
                }
                "rm" => {
                    if let Some(active) = self.active_channel.get_mut(&name) {
                        if let Some((chord, _)) = active.take() {
                            self.releasing.insert(name, (chord, self.release_samples));
                        }
                    }
                }
                _ => self.start_chord(name, item),
            }
        }
    }

    fn start_chord(&mut self, channel_name: String, item: AmChord) {
        let mut chord = item.chord;

        // Fade the previous note out instead of cutting it, which would click.
        // Not when it is the same chord retriggered: one chord cannot be both
        // the active voice and its own tail (it would be sampled twice).
        if let Some(Some((previous, _))) = self.active_channel.get(&channel_name) {
            if !previous.same(&chord) {
                let tail = (previous.clone(), self.release_samples);
                if let Some((mut older, _)) = self.releasing.insert(channel_name.clone(), tail) {
                    if !older.same(previous) {
                        older.with_mut(|c| c.set_off());
                    }
                }
            }
        }
        // For the same reason, take the chord back if it is the fading tail. It
        // has partly faded already; go on from that level.
        let mut level = 1.0;
        if let Some((tail, remaining)) = self.releasing.get(&channel_name) {
            if tail.same(&chord) {
                level = *remaining as f64 / self.release_samples as f64;
                self.releasing.shift_remove(&channel_name);
            }
        }

        chord.with_mut(|c| c.start(level));
        self.plucked.remove(&channel_name);
        if item.action == "add_pluck" {
            let first = chord.with_mut(|c| c.sample_pluck());
            self.plucked.insert(channel_name.clone(), first);
        }
        let end_time = self.time + item.duration;
        self.active_channel
            .insert(channel_name, Some((chord, end_time)));
    }

    /// Advance by one sample and return each channel's output, in the order
    /// the channels were added.
    pub fn step(&mut self) -> Vec<ChannelOutput> {
        let mut items: HashMap<String, Vec<EventItem>> = HashMap::new();

        if self.time == self.next_event_time {
            let mut next: Option<i64> = None;
            for (name, channel) in &self.channels {
                channel.events.with(|c| {
                    let now = c.handles_at(self.time);
                    let found: Vec<_> = now.filter_map(|e| e.with(|e| e.event.clone())).collect();
                    if !found.is_empty() {
                        items.insert(name.clone(), found);
                    }
                    if let Some(time) = c.next_event_rust(self.time + 1) {
                        next = Some(next.map_or(time, |n| n.min(time)));
                    }
                });
            }
            if !items.is_empty() {
                self.process_events_rust();
            }
            if let Some(next) = next {
                self.next_event_time = next;
            }
        }

        let names: Vec<String> = self.channels.keys().cloned().collect();
        let mut outputs = Vec::with_capacity(names.len());
        for name in names {
            let mut sample = 0.0;
            let plucked = self.plucked.remove(&name);
            if let Some(active) = self.active_channel.get_mut(&name) {
                match active {
                    Some((chord, end_time)) if self.time < *end_time => {
                        sample = plucked.unwrap_or_else(|| chord.with_mut(|c| c.sample()));
                    }
                    // Duration elapsed: let the chord fade out
                    _ => {
                        if let Some((chord, _)) = active.take() {
                            self.releasing
                                .insert(name.clone(), (chord, self.release_samples));
                        }
                    }
                }
            }
            sample += self.release_sample(&name);
            outputs.push(ChannelOutput {
                items: items.remove(&name).unwrap_or_default(),
                channel: name,
                sample,
            });
        }
        self.time += 1;
        outputs
    }

    /// [`Sequencer::step`] with the result as JSON maps, shaped like the
    /// dictionaries returned by sono.
    pub fn sample_rust(&mut self) -> Vec<HashMap<String, Value>> {
        let to_map = |output: ChannelOutput| {
            let (mut lyrics, mut messages) = (Vec::new(), Vec::new());
            let (mut controls, mut sync_lyrics) = (Vec::new(), Vec::new());
            for item in output.items {
                match item {
                    EventItem::Lyric(l) => lyrics.push(json!(l.text)),
                    EventItem::Message(m) => messages.push(json!(m.msg)),
                    EventItem::Control(c) => controls.push(json!({
                        "device": c.device,
                        "action": c.action,
                        "parameters": c.parameters,
                    })),
                    EventItem::SyncLyric(s) => sync_lyrics.push(json!({
                        "sentence": s.sentence,
                        "word_index": s.word_index,
                    })),
                    EventItem::Chord(_) | EventItem::Exception(_) => {}
                }
            }
            HashMap::from([
                ("channel".to_string(), json!(output.channel)),
                ("sample".to_string(), json!(output.sample)),
                ("lyrics".to_string(), json!(lyrics)),
                ("messages".to_string(), json!(messages)),
                ("controls".to_string(), json!(controls)),
                ("sync_lyrics".to_string(), json!(sync_lyrics)),
            ])
        };
        self.step().into_iter().map(to_map).collect()
    }
}
