//! Python classes of events, channels and sequencers.

use crate::bridge::{self, defer, py_to_value, value_err, value_to_py, wrapper, Wrapper};
use crate::music::{Chord, Instrument};
use pyo3::exceptions::PyException;
use pyo3::prelude::*;
use pyo3::pyclass::boolean_struct::False;
use pyo3::types::{PyDict, PyList};
use pyo3::PyClass;
use serde_json::{json, Value};
use sonor::binding::{
    AmChordOf, AmControlOf, AmMSGOf, ChannelOf, EventItemOf, EventOf, Host, SequencerOf, Slot,
};
use sonor::sequencer as core;
use std::collections::HashMap;

pyo3::create_exception!(sonor, DuplicateAmChordError, PyException);

// ============================================================================
// Host
// ============================================================================

/// A reference to a Python object that wraps a Rust value.
///
/// Callers get back the objects they passed in, and their later changes to them
/// are seen.
pub struct Shared<T>(Py<T>);

impl<T> std::fmt::Debug for Shared<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Shared({:?})", self.0)
    }
}

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Shared(self.0.clone())
    }
}

impl<T> Slot<T::Inner> for Shared<T>
where
    T: Wrapper + PyClass<Frozen = False>,
{
    fn with<R>(&self, f: impl FnOnce(&T::Inner) -> R) -> R {
        Python::with_gil(|py| f(self.0.as_ref(py).borrow().inner()))
    }

    /// If the object is in use elsewhere, an error is recorded for the calling
    /// Python method.
    fn with_mut<R: Default>(&mut self, f: impl FnOnce(&mut T::Inner) -> R) -> R {
        Python::with_gil(|py| match self.0.as_ref(py).try_borrow_mut() {
            Ok(mut value) => f(value.inner_mut()),
            Err(error) => {
                defer(error.into());
                R::default()
            }
        })
    }
}

/// Events, channels and sequencers refer to Python objects.
#[derive(Clone, Debug)]
pub enum PythonHost {}

impl Host for PythonHost {
    type Chord = Shared<Chord>;
    type Event = Shared<Event>;
    type Channel = Shared<Channel>;
    type Instrument = Py<Instrument>;
    /// The object passed by the caller. A dict may hold values JSON cannot.
    type Data = Option<PyObject>;

    fn same_chord(a: &Self::Chord, b: &Self::Chord) -> bool {
        a.0.is(&b.0)
    }

    fn dump_instrument(instrument: &Self::Instrument) -> Value {
        Python::with_gil(|py| instrument.as_ref(py).borrow().dump_value())
    }
}

type EventItem = EventItemOf<PythonHost>;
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

// ============================================================================
// Event items
// ============================================================================

macro_rules! item_wrapper {
    ($(#[$doc:meta])* $t:ident, $inner:ty) => {
        $(#[$doc])*
        #[pyclass(subclass, module = "sonor")]
        #[derive(Clone)]
        pub struct $t($inner);
    };
}

item_wrapper!(
    /// Represents a chord action in an event
    AmChord,
    AmChordOf<PythonHost>
);

#[pymethods]
impl AmChord {
    #[new]
    fn new(instrument: String, chord: &PyAny, action: String, duration: i64) -> PyResult<Self> {
        if duration < 0 {
            return Err(value_err("Duration must be non-negative"));
        }
        let chord: Py<Chord> = chord
            .extract()
            .map_err(|_| value_err("chord must be a Chord instance"))?;
        AmChordOf::new(instrument, Shared(chord), action, duration)
            .map(Self)
            .map_err(value_err)
    }

    #[getter]
    fn _instrument(&self) -> &str {
        &self.0.instrument
    }

    #[getter]
    fn _chord(&self) -> Py<Chord> {
        self.0.chord.0.clone()
    }

    #[getter]
    fn _action(&self) -> &str {
        &self.0.action
    }

    #[getter]
    fn _duration(&self) -> i64 {
        self.0.duration
    }
}

item_wrapper!(
    /// Represents an exception event
    AmException,
    core::AmException
);

#[pymethods]
impl AmException {
    #[new]
    fn new(message: String) -> Self {
        Self(core::AmException::new(message))
    }

    #[getter]
    fn _message(&self) -> &str {
        &self.0.message
    }
}

item_wrapper!(
    /// Represents a lyric event
    AmLyric,
    core::AmLyric
);

#[pymethods]
impl AmLyric {
    #[new]
    fn new(text: String) -> Self {
        Self(core::AmLyric::new(text))
    }

    #[getter]
    fn _text(&self) -> &str {
        &self.0.text
    }
}

item_wrapper!(
    /// Represents a message event
    AmMSG,
    AmMSGOf<PythonHost>
);

#[pymethods]
impl AmMSG {
    #[new]
    fn new(msg: &PyAny) -> PyResult<Self> {
        let mut item = AmMSGOf::new(dict_from_py(msg)?);
        item.data = Some(msg.into_py(msg.py()));
        Ok(Self(item))
    }

    #[getter]
    fn _msg(&self, py: Python<'_>) -> PyResult<PyObject> {
        dict_object(py, &self.0.msg, &self.0.data)
    }
}

item_wrapper!(
    /// Represents a device control event
    AmControl,
    AmControlOf<PythonHost>
);

#[pymethods]
impl AmControl {
    #[new]
    #[pyo3(signature = (device, action, parameters=None))]
    fn new(device: String, action: String, parameters: Option<&PyAny>) -> PyResult<Self> {
        let dict = parameters.map(dict_from_py).transpose()?;
        let mut item = AmControlOf::new(device, action, dict);
        item.data = parameters.map(|p| p.into_py(p.py()));
        Ok(Self(item))
    }

    #[getter]
    fn _device(&self) -> &str {
        &self.0.device
    }

    #[getter]
    fn _action(&self) -> &str {
        &self.0.action
    }

    #[getter]
    fn _parameters(&self, py: Python<'_>) -> PyResult<PyObject> {
        dict_object(py, &self.0.parameters, &self.0.data)
    }
}

item_wrapper!(
    /// Represents a word-synchronized lyric event
    AmSyncLyric,
    core::AmSyncLyric
);

#[pymethods]
impl AmSyncLyric {
    #[new]
    fn new(sentence: String, word_index: i32) -> PyResult<Self> {
        core::AmSyncLyric::new(sentence, word_index)
            .map(Self)
            .map_err(value_err)
    }

    #[getter]
    fn _sentence(&self) -> &str {
        &self.0.sentence
    }

    #[getter]
    fn _word_index(&self) -> i32 {
        self.0.word_index
    }
}

fn item_from_object(obj: &PyAny) -> Option<EventItem> {
    obj.extract::<AmChord>()
        .map(|item| EventItemOf::Chord(item.0))
        .or_else(|_| {
            obj.extract::<AmException>()
                .map(|item| EventItemOf::Exception(item.0))
        })
        .or_else(|_| {
            obj.extract::<AmLyric>()
                .map(|item| EventItemOf::Lyric(item.0))
        })
        .or_else(|_| {
            obj.extract::<AmMSG>()
                .map(|item| EventItemOf::Message(item.0))
        })
        .or_else(|_| {
            obj.extract::<AmControl>()
                .map(|item| EventItemOf::Control(item.0))
        })
        .or_else(|_| {
            obj.extract::<AmSyncLyric>()
                .map(|item| EventItemOf::SyncLyric(item.0))
        })
        .ok()
}

fn dump_item(py: Python<'_>, item: &EventItem) -> PyResult<PyObject> {
    let dump = value_to_py(py, &item.dump_value())?;
    match item {
        EventItemOf::Message(m) => {
            let msg = dict_object(py, &m.msg, &m.data)?;
            dump.as_ref(py).set_item("msg", msg)?;
        }
        EventItemOf::Control(c) => {
            let parameters = dict_object(py, &c.parameters, &c.data)?;
            dump.as_ref(py).set_item("parameters", parameters)?;
        }
        _ => {}
    }
    Ok(dump)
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

fn wrap_results(py: Python<'_>, name: &str, results: &PyDict) -> PyResult<PyObject> {
    let outer = PyDict::new(py);
    outer.set_item(name, results)?;
    Ok(outer.into_py(py))
}

// ============================================================================
// Event
// ============================================================================

wrapper!(
    /// Something that happens at a point in time, given in samples
    Event,
    EventOf<PythonHost>
);

#[pymethods]
impl Event {
    #[new]
    #[pyo3(signature = (ptime, event=None, name=None))]
    fn new(ptime: i64, event: Option<&PyAny>, name: Option<String>) -> PyResult<Self> {
        let mut result = EventOf::new_rust(ptime, name).map_err(value_err)?;
        if let Some(item) = event {
            result.set_item(item_from_object(item), Some(item.into_py(item.py())));
        }
        Ok(Self(result))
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
        let event = item_from_object(item).ok_or_else(|| {
            value_err(
                "item must be one of: Event.AmChord, Event.AmException, Event.AmLyric, \
                 Event.AmMSG, Event.AmControl, Event.AmSyncLyric",
            )
        })?;
        self.0.set_item(Some(event), Some(item.into_py(item.py())));
        Ok(())
    }

    /// The item passed to the constructor or to `add_event`.
    fn get_event(&self, py: Python<'_>) -> Option<PyObject> {
        self.0.data().as_ref().map(|object| object.clone_ref(py))
    }

    fn get_type(&self) -> &'static str {
        self.0.get_type_rust()
    }

    fn get_time(&self) -> i64 {
        self.0.get_time_rust()
    }

    fn set_time(&mut self, ptime: i64) -> PyResult<()> {
        self.0.set_time_rust(ptime).map_err(value_err)
    }

    fn get_name(&self) -> String {
        self.0.get_name_rust()
    }

    fn set_name(&mut self, name: String) {
        self.0.set_name_rust(name);
    }

    fn msg(&mut self, py: Python<'_>, msg: &PyDict) -> PyResult<PyObject> {
        let name = self.get_name();
        let results = PyDict::new(py);
        for (cmd, args) in commands_for(msg, &name)?.into_iter().flatten() {
            let cmd: &str = cmd.extract()?;
            match cmd {
                "get_time" => results.set_item(cmd, self.get_time())?,
                "set_time" => self.set_time(args.get_item(0)?.extract()?)?,
                "get_type" => results.set_item(cmd, self.get_type())?,
                "get_name" => results.set_item(cmd, self.get_name())?,
                "set_name" => self.set_name(args.get_item(0)?.extract()?),
                "get_event" => results.set_item(cmd, self.get_event(py))?,
                _ => {}
            }
        }
        wrap_results(py, &name, results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = PyDict::new(py);
        dump.set_item("get_type", self.get_type())?;
        dump.set_item("get_time", self.get_time())?;
        dump.set_item("get_name", self.get_name())?;
        let item = self.0.get_event_item();
        let item = item.map(|item| dump_item(py, item)).transpose()?;
        dump.set_item("event", item)?;
        bridge::check()?;
        Ok(dump.into_py(py))
    }
}

// ============================================================================
// Channel
// ============================================================================

wrapper!(
    /// Events in order of time. A channel plays one chord at a time
    Channel,
    ChannelOf<PythonHost>
);

#[pymethods]
impl Channel {
    #[new]
    #[pyo3(signature = (event_list=None, name=None))]
    fn new(event_list: Option<Vec<&PyAny>>, name: Option<String>) -> PyResult<Self> {
        let mut channel = Self(ChannelOf::new_rust(name));
        for event in event_list.into_iter().flatten() {
            channel.add_event(event)?;
        }
        Ok(channel)
    }

    fn get_type(&self) -> &'static str {
        self.0.get_type_rust()
    }

    fn get_name(&self) -> String {
        self.0.get_name_rust()
    }

    fn set_name(&mut self, name: String) {
        self.0.set_name_rust(name);
    }

    fn add_event(&mut self, entry: &PyAny) -> PyResult<()> {
        let event: Py<Event> = entry
            .extract()
            .map_err(|_| value_err("add_event must be an Event instance"))?;
        let event = Shared(event);
        let ptime = event.with(|e| e.get_time_rust());
        self.0.add_event_rust(event).map_err(|message| {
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
                let time = event.borrow().get_time() + offset;
                event.borrow_mut().set_time(time)?;
                self.add_event(object)?;
            }
        }
        Ok(())
    }

    fn get_events(&self, ptime: i64) -> Vec<Py<Event>> {
        self.0.slots_at(ptime).map(|e| e.0.clone()).collect()
    }

    fn remove_event(&mut self, name: &str) -> PyResult<()> {
        self.0.remove_event_rust(name).map_err(value_err)
    }

    fn get_event_list(&self) -> Vec<Py<Event>> {
        self.0.slots().map(|e| e.0.clone()).collect()
    }

    fn next_event(&self, ptime: i64) -> Option<i64> {
        self.0.next_event_rust(ptime)
    }

    fn get_ptime_list(&self) -> Vec<i64> {
        self.0.get_ptime_list_rust()
    }

    fn msg(&mut self, py: Python<'_>, msg: &PyDict) -> PyResult<PyObject> {
        let name = self.get_name();
        let results = PyDict::new(py);
        if let Some(commands) = commands_for(msg, &name)? {
            for (cmd, args) in commands {
                let cmd: &str = cmd.extract()?;
                let first = |args: &PyAny| args.get_item(0)?.extract::<i64>();
                match cmd {
                    "get_name" => results.set_item(cmd, self.get_name())?,
                    "set_name" => self.set_name(args.get_item(0)?.extract()?),
                    "get_type" => results.set_item(cmd, self.get_type())?,
                    "get_event_list" => results.set_item(cmd, self.get_event_list().into_py(py))?,
                    "next_event" => results.set_item(cmd, self.next_event(first(args)?))?,
                    "get_ptime_list" => results.set_item(cmd, self.get_ptime_list())?,
                    "get_events" => {
                        results.set_item(cmd, self.get_events(first(args)?).into_py(py))?
                    }
                    _ => {}
                }
            }
            // Route messages to underlying events
            for event in self.get_event_list() {
                let result = event.call_method1(py, "msg", (msg,))?;
                results.set_item(event.call_method0(py, "get_name")?, result)?;
            }
        }
        wrap_results(py, &name, results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = PyDict::new(py);
        dump.set_item("get_type", self.get_type())?;
        dump.set_item("get_name", self.get_name())?;
        let events = PyList::empty(py);
        for event in self.0.slots() {
            events.append(event.0.as_ref(py).borrow().dump(py)?)?;
        }
        dump.set_item("events", events)?;
        Ok(dump.into_py(py))
    }
}

// ============================================================================
// Sequencer
// ============================================================================

wrapper!(
    /// Plays the events of its channels
    Sequencer,
    SequencerOf<PythonHost>
);

#[pymethods]
impl Sequencer {
    #[new]
    #[pyo3(signature = (channels=None, name=None, sample_rate=44100, release_sec=0.005))]
    fn new(
        channels: Option<&PyDict>,
        name: Option<String>,
        sample_rate: i32,
        release_sec: f64,
    ) -> PyResult<Self> {
        let mut sequencer = Self(SequencerOf::new_rust(name, sample_rate, release_sec));
        for (name, entry) in channels.into_iter().flatten() {
            let channel = entry.get_item("event_list")?.extract()?;
            let instruments = entry.get_item("instruments")?.extract()?;
            sequencer.add_channel(name.extract()?, channel, instruments);
        }
        Ok(sequencer)
    }

    fn get_type(&self) -> &'static str {
        self.0.get_type_rust()
    }

    fn get_name(&self) -> String {
        self.0.get_name_rust()
    }

    fn set_name(&mut self, name: String) {
        self.0.set_name_rust(name);
    }

    fn get_time(&self) -> i64 {
        self.0.get_time_rust()
    }

    fn set_time(&mut self, time: i64) -> PyResult<()> {
        self.0.set_time_rust(time).map_err(value_err)
    }

    #[pyo3(signature = (name, channel, instruments=None))]
    fn add_channel(
        &mut self,
        name: String,
        channel: Py<Channel>,
        instruments: Option<Vec<Py<Instrument>>>,
    ) {
        self.0
            .add_channel_rust(name, Shared(channel), instruments.unwrap_or_default());
    }

    /// `{"event_list": Channel, "instruments": [Instrument]}` of a channel.
    fn get_channel(&self, py: Python<'_>, name: &str) -> PyResult<PyObject> {
        let entry = PyDict::new(py);
        entry.set_item("event_list", self.get_event_list(name)?)?;
        entry.set_item("instruments", self.get_instruments(name)?.into_py(py))?;
        Ok(entry.into_py(py))
    }

    fn get_event_list(&self, name: &str) -> PyResult<Py<Channel>> {
        let channel = self.0.channel(name).map_err(value_err)?;
        Ok(channel.events.0.clone())
    }

    fn get_instruments(&self, name: &str) -> PyResult<Vec<Py<Instrument>>> {
        let channel = self.0.channel(name).map_err(value_err)?;
        Ok(channel.instruments.clone())
    }

    fn add_instrument_to_channel(
        &mut self,
        channel_name: &str,
        instrument: Py<Instrument>,
    ) -> PyResult<()> {
        let channel = self.0.channel_mut(channel_name).map_err(value_err)?;
        channel.instruments.push(instrument);
        Ok(())
    }

    fn remove_channel(&mut self, name: &str) -> PyResult<()> {
        self.0.remove_channel_rust(name).map_err(value_err)
    }

    fn init(&mut self) {
        self.0.init_rust();
    }

    fn generate_event_queue(&mut self) {
        self.0.generate_event_queue_rust();
    }

    fn process_events(&mut self) -> PyResult<()> {
        self.0.process_events_rust();
        bridge::check()
    }

    /// Generate one sample per channel, plus the items of any events.
    fn sample(&mut self, py: Python<'_>) -> PyResult<PyObject> {
        let outputs = self.0.step();
        bridge::check()?;
        let result = PyList::empty(py);
        for output in outputs {
            let lyrics = PyList::empty(py);
            let messages = PyList::empty(py);
            let controls = PyList::empty(py);
            let sync_lyrics = PyList::empty(py);
            for item in &output.items {
                match item {
                    EventItemOf::Lyric(lyric) => lyrics.append(&lyric.text)?,
                    EventItemOf::Message(m) => {
                        messages.append(dict_object(py, &m.msg, &m.data)?)?
                    }
                    EventItemOf::Control(c) => {
                        let dict = PyDict::new(py);
                        dict.set_item("device", &c.device)?;
                        dict.set_item("action", &c.action)?;
                        dict.set_item("parameters", dict_object(py, &c.parameters, &c.data)?)?;
                        controls.append(dict)?;
                    }
                    EventItemOf::SyncLyric(sync) => {
                        let dict = PyDict::new(py);
                        dict.set_item("sentence", &sync.sentence)?;
                        dict.set_item("word_index", sync.word_index)?;
                        sync_lyrics.append(dict)?;
                    }
                    EventItemOf::Chord(_) | EventItemOf::Exception(_) => {}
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
        let name = self.get_name();
        let results = PyDict::new(py);
        if let Some(commands) = commands_for(msg, &name)? {
            for (cmd, args) in commands {
                let cmd: &str = cmd.extract()?;
                match cmd {
                    "get_name" => results.set_item(cmd, self.get_name())?,
                    "set_name" => self.set_name(args.get_item(0)?.extract()?),
                    "get_type" => results.set_item(cmd, self.get_type())?,
                    "get_time" => results.set_item(cmd, self.get_time())?,
                    "set_time" => self.set_time(args.get_item(0)?.extract()?)?,
                    _ => {}
                }
            }
            // Route messages to underlying channels
            for (channel_name, channel) in self.0.channels() {
                let result = channel.events.0.call_method1(py, "msg", (msg,))?;
                results.set_item(channel_name, result)?;
            }
        }
        wrap_results(py, &name, results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let channels = PyDict::new(py);
        for (name, channel) in self.0.channels() {
            let instruments = PyList::empty(py);
            for instrument in &channel.instruments {
                let dump = PythonHost::dump_instrument(instrument);
                instruments.append(value_to_py(py, &dump)?)?;
            }
            let entry = PyDict::new(py);
            entry.set_item("event_list", channel.events.0.as_ref(py).borrow().dump(py)?)?;
            entry.set_item("instruments", instruments)?;
            channels.set_item(name, entry)?;
        }
        bridge::check()?;
        let dump = PyDict::new(py);
        dump.set_item("get_type", self.get_type())?;
        dump.set_item("get_name", self.get_name())?;
        dump.set_item("get_time", self.get_time())?;
        dump.set_item("channels", channels)?;
        Ok(dump.into_py(py))
    }

    // Snapshots of the internal state, under sono's attribute names

    #[getter]
    fn _channels(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, _) in self.0.channels() {
            dict.set_item(name, self.get_channel(py, name)?)?;
        }
        Ok(dict.into_py(py))
    }

    #[getter]
    fn _active_channel(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, active) in self.0.active() {
            let active = active.map(|(chord, end_time)| (chord.0.clone(), *end_time));
            dict.set_item(name, active)?;
        }
        Ok(dict.into_py(py))
    }

    #[getter]
    fn _releasing(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, (chord, remaining)) in self.0.releasing() {
            dict.set_item(name, (chord.0.clone(), *remaining))?;
        }
        Ok(dict.into_py(py))
    }

    #[getter]
    fn _event_q(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dict = PyDict::new(py);
        for (name, times) in self.0.event_queue() {
            dict.set_item(name, times.clone())?;
        }
        Ok(dict.into_py(py))
    }

    #[getter]
    fn _release_samples(&self) -> i64 {
        self.0.release_samples()
    }
}
