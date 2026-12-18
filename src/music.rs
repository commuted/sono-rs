//! Musical abstractions for chords and instruments
//!
//! This module provides:
//! - Chord: Wraps element tree as playable note
//! - Instrument: Named collection of chords

use crate::elements::{
    PluckRust, SoundElement, SumElementsRust,
};
use crate::protocol::AudioElement;
use pyo3::prelude::*;
use std::collections::HashMap;
use std::error::Error;
use std::sync::{Arc, Mutex};

#[pyclass]
#[derive(Clone)]
pub struct Chord {
    name: String,
    note: Option<Arc<Mutex<Box<dyn AudioElement>>>>,
}

impl std::fmt::Debug for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chord")
            .field("name", &self.name)
            .field("note", &"<AudioElement>")
            .finish()
    }
}

impl Chord {
    /// Create a new Chord with optional note
    pub fn new() -> Self {
        Chord {
            name: format!("Chord_{}", rand::random::<u64>()),
            note: None,
        }
    }

    /// Create a chord from a chord specification
    ///
    /// # Arguments
    /// * `octave` - The octave number (e.g., 4 for middle C octave)
    /// * `root` - The root note name (e.g., "C", "D#", "Bb")
    /// * `quality` - The chord quality (e.g., "major", "minor", "7", "maj7")
    /// * `pluck` - Whether to wrap the chord in a Pluck envelope
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn make_a_chord(
        &mut self,
        octave: i32,
        root: &str,
        quality: &str,
        pluck: bool,
    ) -> Result<(), Box<dyn Error>> {
        let note_map: HashMap<&str, i32> = [
            ("C", 0),
            ("C#", 1),
            ("Db", 1),
            ("D", 2),
            ("D#", 3),
            ("Eb", 3),
            ("E", 4),
            ("F", 5),
            ("F#", 6),
            ("Gb", 6),
            ("G", 7),
            ("G#", 8),
            ("Ab", 8),
            ("A", 9),
            ("A#", 10),
            ("Bb", 10),
            ("B", 11),
        ]
        .iter()
        .cloned()
        .collect();

        let chord_intervals: HashMap<&str, Vec<i32>> = [
            ("major", vec![0, 4, 7]),
            ("maj7", vec![0, 4, 7, 11]),
            ("6", vec![0, 4, 7, 9]),
            ("6/9", vec![0, 4, 7, 9, 14]),
            ("maj9", vec![0, 4, 7, 11, 14]),
            ("minor", vec![0, 3, 7]),
            ("m7", vec![0, 3, 7, 10]),
            ("m6", vec![0, 3, 7, 9]),
            ("m6/9", vec![0, 3, 7, 9, 14]),
            ("m9", vec![0, 3, 7, 10, 14]),
            ("m11", vec![0, 3, 7, 10, 14, 17]),
            ("minMaj7", vec![0, 3, 7, 11]),
            ("7", vec![0, 4, 7, 10]),
            ("9", vec![0, 4, 7, 10, 14]),
            ("11", vec![0, 4, 7, 10, 14, 17]),
            ("dim", vec![0, 3, 6]),
            ("dim7", vec![0, 3, 6, 9]),
            ("half-dim", vec![0, 3, 6, 10]),
            ("aug", vec![0, 4, 8]),
            ("aug7", vec![0, 4, 8, 10]),
            ("7-5", vec![0, 4, 6, 10]),
            ("7+5", vec![0, 4, 8, 10]),
            ("7-9", vec![0, 4, 7, 10, 13]),
            ("7+9", vec![0, 4, 7, 10, 15]),
            ("7#11", vec![0, 4, 7, 10, 18]),
            ("5", vec![0, 7]),
            ("add9", vec![0, 4, 7, 14]),
            ("add2", vec![0, 2, 4, 7]),
            ("add11", vec![0, 4, 7, 17]),
            ("add4", vec![0, 4, 5, 7]),
            ("sus4", vec![0, 5, 7]),
            ("sus2", vec![0, 2, 7]),
        ]
        .iter()
        .cloned()
        .collect();

        // Calculate base MIDI note
        let base_midi = (octave + 1) * 12
            + note_map
                .get(root)
                .ok_or(format!("Unknown root note: {}", root))?;

        // Get chord intervals
        let intervals = chord_intervals
            .get(quality)
            .ok_or(format!("Unknown chord quality: {}", quality))?;

        // Create sound elements for each interval
        let mut elements: Vec<Box<dyn AudioElement>> = Vec::new();
        for &interval in intervals {
            let mut elem = SoundElement::new_rust(440.0, 0.0, 44100, 1.0);
            elem.set_frequency_to_midi_note(base_midi + interval);
            elements.push(Box::new(elem));
        }

        // Combine elements using SumElementsRust
        while elements.len() > 1 {
            let a = elements.remove(0);
            let b = elements.remove(0);
            let combined = SumElementsRust::new(a, b, 0.5);
            elements.push(Box::new(combined));
        }

        let mut root_element = elements.remove(0);

        // Wrap in PluckRust if requested
        if pluck {
            root_element = Box::new(PluckRust::new(root_element, 44100, 3.0, 0.03, 1.0));
        }

        self.note = Some(Arc::new(Mutex::new(root_element)));
        self.name = format!("{}{}{}", octave, root, quality);

        Ok(())
    }

    /// Get the chord's name
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Set the chord's name
    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    /// Get the chord's type identifier
    pub fn get_type(&self) -> &str {
        "Chord"
    }
}

impl AudioElement for Chord {
    fn sample(&mut self) -> f64 {
        self.note.as_ref().map_or(0.0, |n| {
            n.lock().unwrap().sample()
        })
    }

    fn sample_pluck(&mut self) -> f64 {
        self.note.as_ref().map_or(0.0, |n| {
            n.lock().unwrap().sample_pluck()
        })
    }

    fn set_on(&mut self) {
        if let Some(ref note) = self.note {
            note.lock().unwrap().set_on();
        }
    }

    fn set_off(&mut self) {
        if let Some(ref note) = self.note {
            note.lock().unwrap().set_off();
        }
    }

    fn set_scale(&mut self, scale: f64) {
        if let Some(ref note) = self.note {
            note.lock().unwrap().set_scale(scale);
        }
    }

    fn get_scale(&self) -> f64 {
        self.note.as_ref().map_or(1.0, |n| {
            n.lock().unwrap().get_scale()
        })
    }

    fn get_type(&self) -> String {
        "Chord".to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        if let Some(ref note) = self.note {
            note.lock().unwrap().msg(msg)
        } else {
            HashMap::new()
        }
    }

    fn dump(&self) -> HashMap<String, String> {
        let mut result = HashMap::new();
        result.insert("type".to_string(), "Chord".to_string());
        result.insert("name".to_string(), self.name.clone());
        
        // Include the underlying element's dump
        if let Some(ref note) = self.note {
            let child_dump = note.lock().unwrap().dump();
            result.insert("a".to_string(), serde_json::to_string(&child_dump).unwrap_or_default());
        }
        
        result
    }
}

impl Default for Chord {
    fn default() -> Self {
        Self::new()
    }
}

#[pymethods]
impl Chord {
    #[new]
    fn py_new() -> Self {
        Chord::new()
    }

    fn py_make_a_chord(
        &mut self,
        octave: i32,
        root: &str,
        quality: &str,
        pluck: bool,
    ) -> PyResult<()> {
        self.make_a_chord(octave, root, quality, pluck)
            .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
    }

    fn py_sample(&mut self) -> f64 {
        self.sample()
    }

    fn py_sample_pluck(&mut self) -> f64 {
        self.sample_pluck()
    }

    fn py_set_on(&mut self) {
        self.set_on();
    }

    fn py_set_off(&mut self) {
        self.set_off();
    }

    fn py_get_name(&self) -> String {
        self.get_name().to_string()
    }

    fn py_set_name(&mut self, name: String) {
        self.set_name(name);
    }
}

#[pyclass]
pub struct Instrument {
    name: String,
    chords: HashMap<String, Chord>,
}

impl Instrument {
    /// Create a new Instrument
    pub fn new() -> Self {
        Instrument {
            name: format!("Instrument_{}", rand::random::<u64>()),
            chords: HashMap::new(),
        }
    }

    /// Add a chord to the instrument
    pub fn add_chord(&mut self, name: String, chord: Chord) {
        self.chords.insert(name, chord);
    }

    /// Get a chord by name
    pub fn get_chord(&self, name: &str) -> Option<&Chord> {
        self.chords.get(name)
    }

    /// Get a mutable chord by name
    pub fn get_chord_mut(&mut self, name: &str) -> Option<&mut Chord> {
        self.chords.get_mut(name)
    }
}

#[pymethods]
impl Instrument {
    #[new]
    fn py_new() -> Self {
        Instrument::new()
    }

    fn py_add_chord(&mut self, name: String, chord: Chord) {
        self.add_chord(name, chord);
    }
}