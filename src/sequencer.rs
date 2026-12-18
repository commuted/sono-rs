//! Event sequencing for multi-channel playback
//!
//! This module provides:
//! - Event: Occurs at specific time with actions
//! - Channel: Ordered list of events
//! - Sequencer: Multi-channel event processor
//! - DuplicateAmChordError: Exception for duplicate chord events

use pyo3::prelude::*;
use pyo3::exceptions::PyException;
use std::collections::HashMap;
use crate::music::{Chord, Instrument};
use crate::protocol::AudioElement;
use serde_json;

// Custom exception for duplicate chord events
pyo3::create_exception!(sonor, DuplicateAmChordError, PyException);

// ============================================================================
// Event Inner Types
// ============================================================================

/// Represents a chord action in an event
#[derive(Clone, Debug)]
pub struct AmChord {
    pub instrument: String,
    pub chord: Chord,
    pub action: String,
    pub duration: i64,
}

impl AmChord {
    pub fn new(instrument: String, chord: Chord, action: String, duration: i64) -> PyResult<Self> {
        if duration < 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Duration must be non-negative"
            ));
        }
        if !matches!(action.as_str(), "add" | "rm" | "add_pluck" | "pluck") {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "AmChord action must be one of: add, rm, add_pluck, pluck"
            ));
        }
        Ok(AmChord {
            instrument,
            chord,
            action,
            duration,
        })
    }
}

/// Represents an exception event
#[derive(Clone, Debug)]
pub struct AmException {
    pub message: String,
}

impl AmException {
    pub fn new(message: String) -> Self {
        AmException { message }
    }
}

/// Represents a lyric event
#[derive(Clone, Debug)]
pub struct AmLyric {
    pub text: String,
}

impl AmLyric {
    pub fn new(text: String) -> Self {
        AmLyric { text }
    }
}

/// Represents a message event
#[derive(Clone, Debug)]
pub struct AmMSG {
    pub msg: HashMap<String, serde_json::Value>,
}

impl AmMSG {
    pub fn new(msg: HashMap<String, serde_json::Value>) -> Self {
        AmMSG { msg }
    }
}

/// Represents a device control event
#[derive(Clone, Debug)]
pub struct AmControl {
    pub device: String,
    pub action: String,
    pub parameters: HashMap<String, serde_json::Value>,
}

impl AmControl {
    pub fn new(device: String, action: String, parameters: Option<HashMap<String, serde_json::Value>>) -> Self {
        AmControl {
            device,
            action,
            parameters: parameters.unwrap_or_default(),
        }
    }
}

/// Represents a word-synchronized lyric event
#[derive(Clone, Debug)]
pub struct AmSyncLyric {
    pub sentence: String,
    pub word_index: i32,
}

impl AmSyncLyric {
    pub fn new(sentence: String, word_index: i32) -> PyResult<Self> {
        if word_index < 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "word_index must be non-negative"
            ));
        }
        Ok(AmSyncLyric {
            sentence,
            word_index,
        })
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

// ============================================================================
// Event Class
// ============================================================================

#[pyclass]
#[derive(Clone, Debug)]
pub struct Event {
    name: String,
    time: i64,
    event: Option<EventItem>,
}

#[pymethods]
impl Event {
    #[new]
    #[pyo3(signature = (ptime, event=None, name=None))]
    fn new(ptime: i64, event: Option<&PyAny>, name: Option<String>) -> PyResult<Self> {
        if ptime < 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Event time must be non-negative"
            ));
        }
        
        Ok(Event {
            name: name.unwrap_or_else(|| format!("Event_{}", rand::random::<u64>())),
            time: ptime,
            event: None, // Will be set via add_event if provided
        })
    }
    
    fn get_type(&self) -> &'static str {
        "Event"
    }
    
    fn get_time(&self) -> i64 {
        self.time
    }
    
    fn set_time(&mut self, ptime: i64) -> PyResult<()> {
        if ptime < 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Event time must be non-negative"
            ));
        }
        self.time = ptime;
        Ok(())
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn set_name(&mut self, name: String) {
        self.name = name;
    }
    
    fn get_event(&self) -> Option<String> {
        // Return a string representation of the event type
        self.event.as_ref().map(|e| match e {
            EventItem::Chord(_) => "AmChord".to_string(),
            EventItem::Exception(_) => "AmException".to_string(),
            EventItem::Lyric(_) => "AmLyric".to_string(),
            EventItem::Message(_) => "AmMSG".to_string(),
            EventItem::Control(_) => "AmControl".to_string(),
            EventItem::SyncLyric(_) => "AmSyncLyric".to_string(),
        })
    }
    
    // Python wrapper for add_event - accepts PyAny and converts to EventItem
    fn add_event(&mut self, _py: Python, _item: &PyAny) -> PyResult<()> {
        // For now, we'll need to handle this through a factory pattern
        // This is a placeholder - full implementation would need proper type checking
        Err(pyo3::exceptions::PyNotImplementedError::new_err(
            "add_event not yet implemented - use Rust API"
        ))
    }
    
    fn msg(&self, py: Python, msg: HashMap<String, HashMap<String, Vec<PyObject>>>) -> PyResult<PyObject> {
        let current_name = self.name.clone();
        let result_dict = pyo3::types::PyDict::new(py);
        let inner_dict = pyo3::types::PyDict::new(py);
        
        if let Some(commands) = msg.get(&current_name) {
            for (cmd, val) in commands {
                match cmd.as_str() {
                    "get_time" => {
                        inner_dict.set_item("get_time", self.time)?;
                    }
                    "set_time" => {
                        // Note: This is read-only in msg context
                        inner_dict.set_item("set_time", "read-only")?;
                    }
                    "get_type" => {
                        inner_dict.set_item("get_type", self.get_type())?;
                    }
                    "get_name" => {
                        inner_dict.set_item("get_name", &self.name)?;
                    }
                    "set_name" => {
                        // Note: This is read-only in msg context
                        inner_dict.set_item("set_name", "read-only")?;
                    }
                    "get_event" => {
                        if let Some(event_type) = self.get_event() {
                            inner_dict.set_item("get_event", event_type)?;
                        } else {
                            inner_dict.set_item("get_event", py.None())?;
                        }
                    }
                    _ => {}
                }
            }
        }
        
        result_dict.set_item(current_name, inner_dict)?;
        Ok(result_dict.into())
    }
    
    fn dump(&self, py: Python) -> PyResult<PyObject> {
        let result_dict = pyo3::types::PyDict::new(py);
        
        result_dict.set_item("get_type", self.get_type())?;
        result_dict.set_item("get_time", self.time)?;
        result_dict.set_item("get_name", &self.name)?;
        
        // Serialize event item if present
        if let Some(event_item) = &self.event {
            let event_dict = pyo3::types::PyDict::new(py);
            match event_item {
                EventItem::Chord(am_chord) => {
                    event_dict.set_item("type", "AmChord")?;
                    event_dict.set_item("instrument", &am_chord.instrument)?;
                    event_dict.set_item("action", &am_chord.action)?;
                    event_dict.set_item("duration", am_chord.duration)?;
                    // Note: chord.dump() would need to be called here
                    event_dict.set_item("chord", "chord_data")?;
                }
                EventItem::Exception(am_exc) => {
                    event_dict.set_item("type", "AmException")?;
                    event_dict.set_item("message", &am_exc.message)?;
                }
                EventItem::Lyric(am_lyric) => {
                    event_dict.set_item("type", "AmLyric")?;
                    event_dict.set_item("text", &am_lyric.text)?;
                }
                EventItem::Message(am_msg) => {
                    event_dict.set_item("type", "AmMSG")?;
                    event_dict.set_item("msg", format!("{:?}", am_msg.msg))?;
                }
                EventItem::Control(am_ctrl) => {
                    event_dict.set_item("type", "AmControl")?;
                    event_dict.set_item("device", &am_ctrl.device)?;
                    event_dict.set_item("action", &am_ctrl.action)?;
                    event_dict.set_item("parameters", format!("{:?}", am_ctrl.parameters))?;
                }
                EventItem::SyncLyric(am_sync) => {
                    event_dict.set_item("type", "AmSyncLyric")?;
                    event_dict.set_item("sentence", &am_sync.sentence)?;
                    event_dict.set_item("word_index", am_sync.word_index)?;
                }
            }
            result_dict.set_item("event", event_dict)?;
        } else {
            result_dict.set_item("event", py.None())?;
        }
        
        Ok(result_dict.into())
    }
}

// Rust API for Event
impl Event {
    pub fn new_rust(ptime: i64, name: Option<String>) -> Result<Self, String> {
        if ptime < 0 {
            return Err("Event time must be non-negative".to_string());
        }
        
        Ok(Event {
            name: name.unwrap_or_else(|| format!("Event_{}", rand::random::<u64>())),
            time: ptime,
            event: None,
        })
    }
    
    pub fn add_event_item(&mut self, item: EventItem) {
        self.event = Some(item);
    }
    
    pub fn get_event_item(&self) -> Option<&EventItem> {
        self.event.as_ref()
    }
    
    pub fn get_time_rust(&self) -> i64 {
        self.time
    }
    
    pub fn set_time_rust(&mut self, ptime: i64) -> Result<(), String> {
        if ptime < 0 {
            return Err("Event time must be non-negative".to_string());
        }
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
}

// ============================================================================
// Channel Class
// ============================================================================

#[pyclass]
#[derive(Clone)]
pub struct Channel {
    name: String,
    event_list: Vec<(i64, Event)>, // (ptime, Event) sorted by ptime
}

#[pymethods]
impl Channel {
    #[new]
    #[pyo3(signature = (event_list=None, name=None))]
    fn new(event_list: Option<Vec<Event>>, name: Option<String>) -> PyResult<Self> {
        let mut channel = Channel {
            name: name.unwrap_or_else(|| format!("Channel_{}", rand::random::<u64>())),
            event_list: Vec::new(),
        };
        
        if let Some(events) = event_list {
            for event in events {
                channel.add_event_rust(event)
                    .map_err(|e| pyo3::exceptions::PyValueError::new_err(e))?;
            }
        }
        
        Ok(channel)
    }
    
    fn get_type(&self) -> &'static str {
        "Channel"
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn set_name(&mut self, name: String) {
        self.name = name;
    }
    
    fn add_event(&mut self, event: Event) -> PyResult<()> {
        self.add_event_rust(event)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e))
    }
    
    fn add_event_list(&mut self, event_list: Vec<Event>, offset: Option<i64>) -> PyResult<()> {
        let offset = offset.unwrap_or(0);
        for mut event in event_list {
            event.set_time(event.get_time() + offset)?;
            self.add_event(event)?;
        }
        Ok(())
    }
    
    fn get_events(&self, ptime: i64) -> Vec<Event> {
        self.get_events_rust(ptime)
            .into_iter()
            .map(|e| e.clone())
            .collect()
    }
    
    fn remove_event(&mut self, name: String) -> PyResult<()> {
        let pos = self.event_list
            .iter()
            .position(|(_, event)| event.get_name_rust() == name);
        
        if let Some(pos) = pos {
            self.event_list.remove(pos);
            Ok(())
        } else {
            Err(pyo3::exceptions::PyValueError::new_err(
                format!("Event '{}' not found in list", name)
            ))
        }
    }
    
    fn get_event_list(&self) -> Vec<Event> {
        self.event_list
            .iter()
            .map(|(_, event)| event.clone())
            .collect()
    }
    
    fn next_event(&self, ptime: i64) -> Option<i64> {
        self.next_event_rust(ptime)
    }
    
    fn get_ptime_list(&self) -> Vec<i64> {
        self.get_ptime_list_rust()
    }
    
    fn msg(&self, py: Python, msg: HashMap<String, HashMap<String, Vec<PyObject>>>) -> PyResult<PyObject> {
        let current_name = self.name.clone();
        let result_dict = pyo3::types::PyDict::new(py);
        let inner_dict = pyo3::types::PyDict::new(py);
        
        if let Some(commands) = msg.get(&current_name) {
            for (cmd, val) in commands {
                match cmd.as_str() {
                    "get_name" => {
                        inner_dict.set_item("get_name", &self.name)?;
                    }
                    "set_name" => {
                        inner_dict.set_item("set_name", "read-only")?;
                    }
                    "get_type" => {
                        inner_dict.set_item("get_type", self.get_type())?;
                    }
                    "get_event_list" => {
                        let events: Vec<String> = self.event_list
                            .iter()
                            .map(|(_, e)| e.get_name_rust())
                            .collect();
                        inner_dict.set_item("get_event_list", events)?;
                    }
                    "next_event" => {
                        if let Some(ptime_obj) = val.first() {
                            let ptime: i64 = ptime_obj.extract(py)?;
                            if let Some(next) = self.next_event_rust(ptime) {
                                inner_dict.set_item("next_event", next)?;
                            } else {
                                inner_dict.set_item("next_event", py.None())?;
                            }
                        }
                    }
                    "get_ptime_list" => {
                        inner_dict.set_item("get_ptime_list", self.get_ptime_list_rust())?;
                    }
                    "get_events" => {
                        if let Some(ptime_obj) = val.first() {
                            let ptime: i64 = ptime_obj.extract(py)?;
                            let events: Vec<String> = self.get_events_rust(ptime)
                                .iter()
                                .map(|e| e.get_name_rust())
                                .collect();
                            inner_dict.set_item("get_events", events)?;
                        }
                    }
                    _ => {}
                }
            }
            
            // Route messages to underlying events
            for (_, event) in &self.event_list {
                let event_result = event.msg(py, msg.clone())?;
                let event_dict: &pyo3::types::PyDict = event_result.downcast(py)?;
                if !event_dict.is_empty() {
                    inner_dict.set_item(event.get_name_rust(), event_result)?;
                }
            }
        }
        
        result_dict.set_item(current_name, inner_dict)?;
        Ok(result_dict.into())
    }
    
    fn dump(&self, py: Python) -> PyResult<PyObject> {
        let result_dict = pyo3::types::PyDict::new(py);
        
        result_dict.set_item("get_type", self.get_type())?;
        result_dict.set_item("get_name", &self.name)?;
        
        // Serialize all events
        let events_list = pyo3::types::PyList::empty(py);
        for (_, event) in &self.event_list {
            let event_dump = event.dump(py)?;
            events_list.append(event_dump)?;
        }
        result_dict.set_item("events", events_list)?;
        
        Ok(result_dict.into())
    }
}

// Rust API for Channel
impl Channel {
    pub fn new_rust(name: Option<String>) -> Self {
        Channel {
            name: name.unwrap_or_else(|| format!("Channel_{}", rand::random::<u64>())),
            event_list: Vec::new(),
        }
    }
    
    pub fn add_event_rust(&mut self, event: Event) -> Result<(), String> {
        // Check for duplicate AmChord at same ptime
        let ptime = event.get_time_rust();
        if let Some(EventItem::Chord(_)) = event.get_event_item() {
            for (pt, existing_event) in &self.event_list {
                if *pt == ptime {
                    if let Some(EventItem::Chord(_)) = existing_event.get_event_item() {
                        return Err(format!("An AmChord already exists at ptime {}", ptime));
                    }
                }
            }
        }
        
        self.event_list.push((ptime, event));
        self.event_list.sort_by_key(|(pt, _)| *pt);
        Ok(())
    }
    
    pub fn get_events_rust(&self, ptime: i64) -> Vec<&Event> {
        self.event_list
            .iter()
            .filter(|(pt, _)| *pt == ptime)
            .map(|(_, event)| event)
            .collect()
    }
    
    pub fn next_event_rust(&self, ptime: i64) -> Option<i64> {
        self.event_list
            .iter()
            .find(|(pt, _)| *pt >= ptime)
            .map(|(pt, _)| *pt)
    }
    
    pub fn get_ptime_list_rust(&self) -> Vec<i64> {
        let mut seen = std::collections::HashSet::new();
        let mut result = Vec::new();
        
        for (pt, _) in &self.event_list {
            if seen.insert(*pt) {
                result.push(*pt);
            }
        }
        
        result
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
}

// ============================================================================
// Sequencer Class
// ============================================================================

#[pyclass]
pub struct Sequencer {
    name: String,
    channels: HashMap<String, (Channel, Vec<Instrument>)>,
    time: i64,
    sample_rate: i32,
    release_samples: i32,
    active_channel: HashMap<String, Option<(Chord, i64)>>, // (chord, end_time)
    releasing: HashMap<String, (Chord, i32)>, // (chord, samples_remaining)
    next_event_time: i64,
    event_q: HashMap<String, Vec<i64>>,
}

#[pymethods]
impl Sequencer {
    #[new]
    #[pyo3(signature = (name=None, sample_rate=44100, release_sec=0.005))]
    fn new(
        name: Option<String>,
        sample_rate: i32,
        release_sec: f64,
    ) -> Self {
        let release_samples = (release_sec * sample_rate as f64).round() as i32;
        let release_samples = release_samples.max(1);
        
        let mut sequencer = Sequencer {
            name: name.unwrap_or_else(|| format!("Sequencer_{}", rand::random::<u64>())),
            channels: HashMap::new(),
            time: 0,
            sample_rate,
            release_samples,
            active_channel: HashMap::new(),
            releasing: HashMap::new(),
            next_event_time: 0,
            event_q: HashMap::new(),
        };
        
        sequencer.init_rust();
        sequencer
    }
    
    fn get_type(&self) -> &'static str {
        "Sequencer"
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn set_name(&mut self, name: String) {
        self.name = name;
    }
    
    fn get_time(&self) -> i64 {
        self.time
    }
    
    fn set_time(&mut self, time: i64) -> PyResult<()> {
        if time < 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Time must be non-negative"
            ));
        }
        self.time = time;
        Ok(())
    }
    
    fn add_channel(&mut self, name: String, channel: Channel) {
        self.add_channel_rust(name, channel, Vec::new());
    }
    
    fn remove_channel(&mut self, name: String) -> PyResult<()> {
        if self.channels.remove(&name).is_some() {
            self.active_channel.remove(&name);
            self.releasing.remove(&name);
            self.generate_event_queue_rust();
            Ok(())
        } else {
            Err(pyo3::exceptions::PyValueError::new_err(
                format!("{} channel not found in _channels", name)
            ))
        }
    }
    
    fn init(&mut self) {
        self.init_rust();
    }
    
    fn sample(&mut self, py: Python) -> PyResult<PyObject> {
        let results = self.sample_rust();
        let py_list = pyo3::types::PyList::empty(py);
        
        for result in results {
            let py_dict = pyo3::types::PyDict::new(py);
            for (key, value) in result {
                py_dict.set_item(key, value.to_string())?;
            }
            py_list.append(py_dict)?;
        }
        
        Ok(py_list.into())
    }
    
    fn msg(&self, py: Python, msg: HashMap<String, HashMap<String, Vec<PyObject>>>) -> PyResult<PyObject> {
        let current_name = self.name.clone();
        let result_dict = pyo3::types::PyDict::new(py);
        let inner_dict = pyo3::types::PyDict::new(py);
        
        if let Some(commands) = msg.get(&current_name) {
            for (cmd, val) in commands {
                match cmd.as_str() {
                    "get_name" => {
                        inner_dict.set_item("get_name", &self.name)?;
                    }
                    "set_name" => {
                        inner_dict.set_item("set_name", "read-only")?;
                    }
                    "get_type" => {
                        inner_dict.set_item("get_type", self.get_type())?;
                    }
                    "get_time" => {
                        inner_dict.set_item("get_time", self.time)?;
                    }
                    "set_time" => {
                        inner_dict.set_item("set_time", "read-only")?;
                    }
                    _ => {}
                }
            }
            
            // Route messages to underlying channels
            for (channel_name, (channel, _)) in &self.channels {
                let channel_result = channel.msg(py, msg.clone())?;
                let channel_dict: &pyo3::types::PyDict = channel_result.downcast(py)?;
                if !channel_dict.is_empty() {
                    inner_dict.set_item(channel_name, channel_result)?;
                }
            }
        }
        
        result_dict.set_item(current_name, inner_dict)?;
        Ok(result_dict.into())
    }
    
    fn dump(&self, py: Python) -> PyResult<PyObject> {
        let result_dict = pyo3::types::PyDict::new(py);
        
        result_dict.set_item("get_type", self.get_type())?;
        result_dict.set_item("get_name", &self.name)?;
        result_dict.set_item("get_time", self.time)?;
        
        // Serialize all channels
        let channels_dict = pyo3::types::PyDict::new(py);
        for (channel_name, (channel, instruments)) in &self.channels {
            let channel_data = pyo3::types::PyDict::new(py);
            
            // Dump event list
            let event_list_dump = channel.dump(py)?;
            channel_data.set_item("event_list", event_list_dump)?;
            
            // Dump instruments (placeholder - would need Instrument.dump())
            let instruments_list = pyo3::types::PyList::empty(py);
            for _ in instruments {
                instruments_list.append("instrument_data")?;
            }
            channel_data.set_item("instruments", instruments_list)?;
            
            channels_dict.set_item(channel_name, channel_data)?;
        }
        result_dict.set_item("channels", channels_dict)?;
        
        Ok(result_dict.into())
    }
}

// Rust API for Sequencer
impl Sequencer {
    pub fn new_rust(name: Option<String>, sample_rate: i32, release_sec: f64) -> Self {
        let release_samples = (release_sec * sample_rate as f64).round() as i32;
        let release_samples = release_samples.max(1);
        
        let mut sequencer = Sequencer {
            name: name.unwrap_or_else(|| format!("Sequencer_{}", rand::random::<u64>())),
            channels: HashMap::new(),
            time: 0,
            sample_rate,
            release_samples,
            active_channel: HashMap::new(),
            releasing: HashMap::new(),
            next_event_time: 0,
            event_q: HashMap::new(),
        };
        
        sequencer.init_rust();
        sequencer
    }
    
    pub fn add_channel_rust(&mut self, name: String, channel: Channel, instruments: Vec<Instrument>) {
        self.channels.insert(name.clone(), (channel, instruments));
        self.active_channel.insert(name, None);
        self.generate_event_queue_rust();
    }
    
    pub fn init_rust(&mut self) {
        self.generate_event_queue_rust();
    }
    
    pub fn generate_event_queue_rust(&mut self) {
        self.event_q.clear();
        
        for (channel_name, (channel, _)) in &self.channels {
            let mut queue = Vec::new();
            let mut search_from = -1;
            
            loop {
                if let Some(next_time) = channel.next_event_rust(search_from) {
                    queue.push(next_time);
                    search_from = next_time + 1;
                } else {
                    break;
                }
            }
            
            self.event_q.insert(channel_name.clone(), queue);
        }
    }
    
    pub fn get_time_rust(&self) -> i64 {
        self.time
    }
    
    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }
    
    pub fn get_type_rust(&self) -> &'static str {
        "Sequencer"
    }
    
    fn release_sample(&mut self, channel_name: &str) -> f64 {
        if let Some((chord, remaining)) = self.releasing.get_mut(channel_name) {
            let fade = *remaining as f64 / self.release_samples as f64;
            let val = chord.sample() * fade;
            *remaining -= 1;
            
            if *remaining <= 0 {
                chord.set_off();
                self.releasing.remove(channel_name);
            }
            
            val
        } else {
            0.0
        }
    }
    
    pub fn process_events_rust(&mut self) {
        let channel_names: Vec<String> = self.channels.keys().cloned().collect();
        
        for channel_name in channel_names {
            if let Some((channel, _)) = self.channels.get(&channel_name) {
                let events = channel.get_events_rust(self.time);
                
                for event in events {
                    if let Some(EventItem::Chord(am_chord)) = event.get_event_item() {
                        let mut chord = am_chord.chord.clone();
                        let action = am_chord.action.clone();
                        let duration = am_chord.duration;
                        
                        match action.as_str() {
                            "add" | "add_pluck" => {
                                let end_time = self.time + duration;
                                
                                // Handle previous chord fade-out
                                if let Some(Some((prev_chord, _))) = self.active_channel.get(&channel_name) {
                                    // Check if it's not the same chord object
                                    if !std::ptr::eq(prev_chord, &chord) {
                                        // Move to releasing if not already there
                                        if let Some((existing_chord, _)) = self.releasing.get(&channel_name) {
                                            if !std::ptr::eq(existing_chord, prev_chord) {
                                                // Retire the older tail
                                                let mut old = self.releasing.remove(&channel_name).unwrap();
                                                old.0.set_off();
                                            }
                                        }
                                        self.releasing.insert(
                                            channel_name.clone(),
                                            (prev_chord.clone(), self.release_samples)
                                        );
                                    }
                                }
                                
                                // Reclaim from releasing if it's the same chord
                                if let Some((releasing_chord, _)) = self.releasing.get(&channel_name) {
                                    if std::ptr::eq(releasing_chord, &chord) {
                                        self.releasing.remove(&channel_name);
                                    }
                                }
                                
                                // Set as active chord
                                chord.set_on();
                                
                                if action == "add_pluck" {
                                    chord.sample_pluck();
                                }
                                
                                self.active_channel.insert(
                                    channel_name.clone(),
                                    Some((chord, end_time))
                                );
                            }
                            "pluck" => {
                                // Pluck existing chord if present
                                if let Some(Some((active_chord, _))) = self.active_channel.get_mut(&channel_name) {
                                    active_chord.sample_pluck();
                                }
                            }
                            "rm" => {
                                // Remove from active and start fade-out
                                if let Some(Some((active_chord, _))) = self.active_channel.remove(&channel_name) {
                                    self.releasing.insert(
                                        channel_name.clone(),
                                        (active_chord, self.release_samples)
                                    );
                                    self.active_channel.insert(channel_name.clone(), None);
                                }
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
    }
    
    pub fn sample_rust(&mut self) -> Vec<HashMap<String, serde_json::Value>> {
        // Collect lyrics, messages, controls, and sync lyrics for each channel
        let mut channel_lyrics: HashMap<String, Vec<String>> = HashMap::new();
        let mut channel_messages: HashMap<String, Vec<HashMap<String, serde_json::Value>>> = HashMap::new();
        let mut channel_controls: HashMap<String, Vec<HashMap<String, serde_json::Value>>> = HashMap::new();
        let mut channel_sync_lyrics: HashMap<String, Vec<HashMap<String, serde_json::Value>>> = HashMap::new();
        
        for channel_name in self.channels.keys() {
            channel_lyrics.insert(channel_name.clone(), Vec::new());
            channel_messages.insert(channel_name.clone(), Vec::new());
            channel_controls.insert(channel_name.clone(), Vec::new());
            channel_sync_lyrics.insert(channel_name.clone(), Vec::new());
        }
        
        // Check if we need to process events at current time
        if self.time == self.next_event_time {
            let mut next_times = Vec::new();
            
            for (channel_name, (channel, _)) in &self.channels {
                if let Some(event_time) = channel.next_event_rust(self.time) {
                    if event_time == self.time {
                        // Collect lyrics, messages, controls, and sync lyrics
                        let events = channel.get_events_rust(self.time);
                        for event in events {
                            match event.get_event_item() {
                                Some(EventItem::Lyric(lyric)) => {
                                    channel_lyrics.get_mut(channel_name).unwrap().push(lyric.text.clone());
                                }
                                Some(EventItem::Message(msg)) => {
                                    channel_messages.get_mut(channel_name).unwrap().push(msg.msg.clone());
                                }
                                Some(EventItem::Control(ctrl)) => {
                                    let mut ctrl_map = HashMap::new();
                                    ctrl_map.insert("device".to_string(), serde_json::json!(ctrl.device));
                                    ctrl_map.insert("action".to_string(), serde_json::json!(ctrl.action));
                                    ctrl_map.insert("parameters".to_string(), serde_json::json!(ctrl.parameters));
                                    channel_controls.get_mut(channel_name).unwrap().push(ctrl_map);
                                }
                                Some(EventItem::SyncLyric(sync)) => {
                                    let mut sync_map = HashMap::new();
                                    sync_map.insert("sentence".to_string(), serde_json::json!(sync.sentence));
                                    sync_map.insert("word_index".to_string(), serde_json::json!(sync.word_index));
                                    channel_sync_lyrics.get_mut(channel_name).unwrap().push(sync_map);
                                }
                                _ => {}
                            }
                        }
                    }
                }
                
                if let Some(next_time) = channel.next_event_rust(self.time + 1) {
                    next_times.push(next_time);
                }
            }
            
            self.process_events_rust();
            
            if !next_times.is_empty() {
                self.next_event_time = *next_times.iter().min().unwrap();
            }
        }
        
        // Poll each channel's active chord and generate samples
        let mut result = Vec::new();
        let channel_names: Vec<String> = self.channels.keys().cloned().collect();
        
        for channel_name in channel_names {
            let mut channel_sample = 0.0;
            
            // Get sample from active chord if present and not expired
            if let Some(active) = self.active_channel.get_mut(&channel_name) {
                if let Some((chord, end_time)) = active {
                    if self.time < *end_time {
                        channel_sample = chord.sample();
                    } else {
                        // Duration elapsed: move to release fade
                        self.releasing.insert(
                            channel_name.clone(),
                            (chord.clone(), self.release_samples)
                        );
                        self.active_channel.insert(channel_name.clone(), None);
                    }
                }
            }
            
            // Mix in fading-out chord
            channel_sample += self.release_sample(&channel_name);
            
            let mut result_map = HashMap::new();
            result_map.insert("channel".to_string(), serde_json::json!(channel_name));
            result_map.insert("sample".to_string(), serde_json::json!(channel_sample));
            result_map.insert("lyrics".to_string(), serde_json::json!(channel_lyrics.get(&channel_name).unwrap()));
            result_map.insert("messages".to_string(), serde_json::json!(channel_messages.get(&channel_name).unwrap()));
            result_map.insert("controls".to_string(), serde_json::json!(channel_controls.get(&channel_name).unwrap()));
            result_map.insert("sync_lyrics".to_string(), serde_json::json!(channel_sync_lyrics.get(&channel_name).unwrap()));
            
            result.push(result_map);
        }
        
        self.time += 1;
        result
    }
}

