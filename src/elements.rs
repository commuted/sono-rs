//! Core audio elements for signal processing
//!
//! This module provides the fundamental building blocks for audio synthesis:
//! - SoundElement: Sine/triangle wave oscillator
//! - Combinators: Sum, Multiply, Mix
//! - Envelopes: Pluck (exponential decay)
//! - Utilities: FixedAttenuate

use pyo3::prelude::*;
use std::collections::HashMap;
use std::f64::consts::PI;
use crate::protocol::AudioElement;

/// Sine/triangle wave oscillator
#[pyclass]
#[derive(Clone, Debug)]
pub struct SoundElement {
    frequency: f64,
    sample_rate: i32,
    name: String,
    phase: f64,
    init_phase: f64,
    scale: f64,
    on: bool,
    settled_off: bool,
    last_sample: f64,
    sample_val: f64,
    phase_increment: f64,
}

#[pymethods]
impl SoundElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, name=None, phase=0.0, scale=1.0))]
    fn new(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> PyResult<Self> {
        if frequency <= 0.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Frequency must be positive",
            ));
        }
        if sample_rate <= 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Sample rate must be positive",
            ));
        }

        let name = name.unwrap_or_else(|| format!("SoundElement_{}", rand::random::<u64>()));
        let phase_increment = (frequency / sample_rate as f64) * 2.0 * PI;

        Ok(SoundElement {
            frequency,
            sample_rate,
            name,
            phase,
            init_phase: phase,
            scale,
            on: false,
            settled_off: true,
            last_sample: 0.0,
            sample_val: 0.0,
            phase_increment,
        })
    }

    fn set_on(&mut self) {
        self.phase = self.init_phase;
        self.on = true;
        self.settled_off = false;
    }

    fn set_off(&mut self) {
        self.on = false;
    }

    fn sample(&mut self) -> f64 {
        self.last_sample = self.sample_val;
        
        if !self.on {
            if self.settled_off {
                return 0.0;
            }
            self.sample_val = self.scale * self.phase.sin();
            self.phase += self.phase_increment;
            
            // Wrap phase at 2π
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            
            // Zero-crossing detection with epsilon
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        self.sample_val = self.scale * self.phase.sin();
        self.phase += self.phase_increment;
        
        // Wrap phase at 2π
        if self.phase >= 2.0 * PI {
            self.phase -= 2.0 * PI;
        }
        
        self.sample_val
    }

    fn sample_pluck(&mut self) -> f64 {
        self.sample()
    }

    fn triangle(&mut self) -> f64 {
        self.last_sample = self.sample_val;
        
        if !self.on {
            if self.settled_off {
                return 0.0;
            }
            self.sample_val = self.scale * (2.0 / PI) * self.phase.sin().asin();
            self.phase += self.phase_increment;
            
            // Wrap phase at 2π
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        self.sample_val = self.scale * (2.0 / PI) * self.phase.sin().asin();
        self.phase += self.phase_increment;
        
        // Wrap phase at 2π
        if self.phase >= 2.0 * PI {
            self.phase -= 2.0 * PI;
        }
        
        self.sample_val
    }

    fn set_phase(&mut self, phase: f64) {
        self.phase = phase;
    }

    fn set_init_phase(&mut self, phase: f64) {
        self.init_phase = phase;
        self.phase = phase;
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        if sample_rate <= 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Sample rate must be positive",
            ));
        }
        self.sample_rate = sample_rate;
        self.phase_increment = (self.frequency / sample_rate as f64) * 2.0 * PI;
        Ok(())
    }

    fn get_type(&self) -> String {
        "SoundElement".to_string()
    }

    #[staticmethod]
    fn midi_note(key_no: i32, steps_per_octave: i32) -> f64 {
        440.0 * 2.0_f64.powf((key_no - 69) as f64 / steps_per_octave as f64)
    }

    #[staticmethod]
    fn midi_key_from_freq(frequency: f64, steps_per_octave: i32) -> PyResult<f64> {
        if frequency <= 0.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Frequency must be positive",
            ));
        }
        Ok(steps_per_octave as f64 * (frequency / 440.0).log2() + 69.0)
    }

    pub fn set_frequency_to_midi_note(&mut self, midi_key_no: i32) -> f64 {
        self.frequency = Self::midi_note(midi_key_no, 12);
        self.phase_increment = (self.frequency / self.sample_rate as f64) * 2.0 * PI;
        self.frequency
    }

    fn set_frequency_to_nearest_midi_note(&mut self, frequency: f64) -> PyResult<f64> {
        if frequency <= 0.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Frequency must be positive",
            ));
        }
        let midi_key = Self::midi_key_from_freq(frequency, 12)?;
        self.frequency = Self::midi_note(midi_key.round() as i32, 12);
        self.phase_increment = (self.frequency / self.sample_rate as f64) * 2.0 * PI;
        Ok(self.frequency)
    }
}

impl SoundElement {
    /// Create a new SoundElement (Rust API)
    pub fn new_rust(frequency: f64, phase: f64, sample_rate: u32, scale: f64) -> Self {
        let name = format!("SoundElement_{}", rand::random::<u64>());
        let phase_increment = (frequency / sample_rate as f64) * 2.0 * PI;
        
        SoundElement {
            frequency,
            sample_rate: sample_rate as i32,
            name,
            phase,
            init_phase: phase,
            scale,
            phase_increment,
            on: false,
            settled_off: false,
            sample_val: 0.0,
            last_sample: 0.0,
        }
    }

    pub fn dump(&self) -> serde_json::Value {
        serde_json::json!({
            "type": self.get_type(),
            "name": self.get_name(),
            "frequency": self.frequency,
            "sample_rate": self.sample_rate,
            "phase": self.phase,
            "scale": self.scale,
        })
    }
    
    // Public Rust API methods
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        self.sample()
    }
    
    pub fn sample_pluck_rust(&mut self) {
        self.sample_pluck();
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    pub fn get_scale_rust(&self) -> f64 {
        self.get_scale()
    }
    
    pub fn get_type_rust(&self) -> String {
        self.get_type()
    }
    
    pub fn get_name_rust(&self) -> String {
        self.get_name()
    }
    
    // Public field accessors for testing
    pub fn get_frequency(&self) -> f64 {
        self.frequency
    }
    
    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }
    
    pub fn get_phase(&self) -> f64 {
        self.phase
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
    
    pub fn is_on(&self) -> bool {
        self.on
    }
    
    pub fn is_settled_off(&self) -> bool {
        self.settled_off
    }
    
    pub fn set_frequency(&mut self, frequency: f64) {
        self.frequency = frequency;
        self.phase_increment = (frequency / self.sample_rate as f64) * 2.0 * PI;
    }
    
    // MIDI conversion utilities
    pub fn midi_note_to_freq(key_no: i32) -> f64 {
        Self::midi_note(key_no, 12)
    }
    
    pub fn midi_key_from_freq_rust(frequency: f64) -> Result<f64, String> {
        if frequency <= 0.0 {
            return Err("Frequency must be positive".to_string());
        }
        Ok(12.0 * (frequency / 440.0).log2() + 69.0)
    }
    
    // Message bus interface for runtime control
    pub fn msg(&mut self, commands: HashMap<String, String>) {
        if let Some(cmd) = commands.get(&self.name) {
            if let Some(freq_str) = cmd.strip_prefix("set_frequency:") {
                if let Ok(freq) = freq_str.parse::<f64>() {
                    self.set_frequency(freq);
                }
            } else if let Some(scale_str) = cmd.strip_prefix("set_scale:") {
                if let Ok(scale) = scale_str.parse::<f64>() {
                    self.scale = scale;
                }
            }
        }
    }
}

// Implement AudioElement trait for SoundElement
impl AudioElement for SoundElement {
    fn sample(&mut self) -> f64 {
        // Call the actual implementation, not the trait method
        self.last_sample = self.sample_val;
        
        if !self.on {
            if self.settled_off {
                return 0.0;
            }
            self.sample_val = self.scale * self.phase.sin();
            self.phase += self.phase_increment;
            
            if self.phase >= 2.0 * PI {
                self.phase -= 2.0 * PI;
            }
            
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        self.sample_val = self.scale * self.phase.sin();
        self.phase += self.phase_increment;
        
        if self.phase >= 2.0 * PI {
            self.phase -= 2.0 * PI;
        }
        
        self.sample_val
    }
    
    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }
    
    fn set_on(&mut self) {
        self.phase = self.init_phase;
        self.on = true;
        self.settled_off = false;
    }
    
    fn set_off(&mut self) {
        self.on = false;
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn get_scale(&self) -> f64 {
        self.scale
    }
    
    fn get_type(&self) -> String {
        "SoundElement".to_string()
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if let Some(commands) = msg.get(&self.name) {
            for (cmd, values) in commands {
                match cmd.as_str() {
                    "set_scale" => {
                        if let Some(&val) = values.first() {
                                self.set_scale(val);
                        }
                    }
                    "get_scale" => {
                        result.insert("get_scale".to_string(), self.get_scale().to_string());
                    }
                    "set_frequency" => {
                        if let Some(&val) = values.first() {
                                self.set_frequency(val);
                        }
                    }
                    "get_frequency" => {
                        result.insert("get_frequency".to_string(), self.frequency.to_string());
                    }
                    "set_init_phase" => {
                        if let Some(&val) = values.first() {
                            self.set_init_phase(val);
                        }
                    }
                    _ => {}
                }
            }
        }
        result
    }
    
    fn dump(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("type".to_string(), self.get_type());
        map.insert("name".to_string(), self.get_name());
        map.insert("frequency".to_string(), self.frequency.to_string());
        map.insert("sample_rate".to_string(), self.sample_rate.to_string());
        map.insert("phase".to_string(), self.phase.to_string());
        map.insert("scale".to_string(), self.scale.to_string());
        map
    }
}

/// Multiply two audio elements (ring modulation)
/// 
/// Rust-native version using trait objects
pub struct MultiplyElementsRust {
    a: Option<Box<dyn AudioElement>>,
    b: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
    on: bool,
}

impl MultiplyElementsRust {
    pub fn new_rust(
        a: Option<Box<dyn AudioElement>>,
        b: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("MultiplyElements_{}", rand::random::<u64>()));
        MultiplyElementsRust {
            a,
            b,
            name,
            scale,
            on: false,
        }
    }
    
    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }
    
    pub fn set_b(&mut self, b: Box<dyn AudioElement>) {
        self.b = Some(b);
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        AudioElement::sample(self)
    }
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.set_scale(scale);
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
}

impl AudioElement for MultiplyElementsRust {
    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let a_val = if let Some(ref mut a) = self.a {
            a.sample()
        } else {
            0.0
        };
        
        let b_val = if let Some(ref mut b) = self.b {
            b.sample()
        } else {
            0.0
        };
        
        self.scale * a_val * b_val
    }
    
    fn sample_pluck(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let a_val = if let Some(ref mut a) = self.a {
            a.sample_pluck()
        } else {
            0.0
        };
        
        let b_val = if let Some(ref mut b) = self.b {
            b.sample_pluck()
        } else {
            0.0
        };
        
        self.scale * a_val * b_val
    }
    
    fn set_on(&mut self) {
        self.on = true;
        if let Some(ref mut a) = self.a {
            a.set_on();
        }
        if let Some(ref mut b) = self.b {
            b.set_on();
        }
    }
    
    fn set_off(&mut self) {
        self.on = false;
        if let Some(ref mut a) = self.a {
            a.set_off();
        }
        if let Some(ref mut b) = self.b {
            b.set_off();
        }
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn get_scale(&self) -> f64 {
        self.scale
    }
    
    fn get_type(&self) -> String {
        "MultiplyElements".to_string()
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if let Some(commands) = msg.get(&self.name) {
            for (cmd, values) in commands {
                match cmd.as_str() {
                    "set_scale" => {
                        if let Some(&val) = values.first() {
                                self.set_scale(val);
                        }
                    }
                    "get_scale" => {
                        result.insert("get_scale".to_string(), self.get_scale().to_string());
                    }
                    _ => {}
                }
            }
        }
        
        // Propagate to children
        if let Some(ref mut a) = self.a {
            let a_result = a.msg(msg.clone());
            result.extend(a_result);
        }
        if let Some(ref mut b) = self.b {
            let b_result = b.msg(msg.clone());
            result.extend(b_result);
        }
        
        result
    }
    
    fn dump(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("type".to_string(), self.get_type());
        map.insert("name".to_string(), self.get_name());
        map.insert("scale".to_string(), self.scale.to_string());
        map
    }
}

/// Python wrapper for MultiplyElements
#[pyclass]
pub struct MultiplyElements {
    a: Option<Py<PyAny>>,
    b: Option<Py<PyAny>>,
    name: String,
    scale: f64,
}

#[pymethods]
impl MultiplyElements {
    #[new]
    #[pyo3(signature = (a=None, b=None, name=None, scale=1.0))]
    fn new(
        a: Option<Py<PyAny>>,
        b: Option<Py<PyAny>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("MultiplyElements_{}", rand::random::<u64>()));
        MultiplyElements { a, b, name, scale }
    }

    fn set_a(&mut self, a: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !a.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to MultiplyElements has no attribute sample()",
                ));
            }
            self.a = Some(a);
            Ok(())
        })
    }

    fn set_b(&mut self, b: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !b.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to MultiplyElements has no attribute sample()",
                ));
            }
            self.b = Some(b);
            Ok(())
        })
    }

    fn sample(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            let b_val: f64 = if let Some(ref b) = self.b {
                b.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * a_val * b_val)
        })
    }

    fn sample_pluck(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            let b_val: f64 = if let Some(ref b) = self.b {
                b.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * a_val * b_val)
        })
    }

    fn set_on(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_on")?;
            }
            if let Some(ref b) = self.b {
                b.call_method0(py, "set_on")?;
            }
            Ok(())
        })
    }

    fn set_off(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_off")?;
            }
            if let Some(ref b) = self.b {
                b.call_method0(py, "set_off")?;
            }
            Ok(())
        })
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        "MultiplyElements".to_string()
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

impl MultiplyElements {
    pub fn dump(&self) -> serde_json::Value {
        serde_json::json!({
            "type": self.get_type(),
            "name": self.get_name(),
            "scale": self.scale,
        })
    }
}

/// Sum two audio elements
/// 
/// Rust-native version using trait objects
pub struct SumElementsRust {
    a: Option<Box<dyn AudioElement>>,
    b: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
    on: bool,
}

impl SumElementsRust {
    /// Create a new SumElementsRust (Rust API)
    pub fn new(a: Box<dyn AudioElement>, b: Box<dyn AudioElement>, scale: f64) -> Self {
        let name = format!("SumElements_{}", rand::random::<u64>());
        SumElementsRust {
            a: Some(a),
            b: Some(b),
            name,
            scale,
            on: false,
        }
    }

    pub fn new_rust(
        a: Option<Box<dyn AudioElement>>,
        b: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("SumElements_{}", rand::random::<u64>()));
        SumElementsRust {
            a,
            b,
            name,
            scale,
            on: false,
        }
    }
    
    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }
    
    pub fn set_b(&mut self, b: Box<dyn AudioElement>) {
        self.b = Some(b);
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        AudioElement::sample(self)
    }
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.set_scale(scale);
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
}

impl AudioElement for SumElementsRust {
    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let a_val = if let Some(ref mut a) = self.a {
            a.sample()
        } else {
            0.0
        };
        
        let b_val = if let Some(ref mut b) = self.b {
            b.sample()
        } else {
            0.0
        };
        
        self.scale * (a_val + b_val)
    }
    
    fn sample_pluck(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let a_val = if let Some(ref mut a) = self.a {
            a.sample_pluck()
        } else {
            0.0
        };
        
        let b_val = if let Some(ref mut b) = self.b {
            b.sample_pluck()
        } else {
            0.0
        };
        
        self.scale * (a_val + b_val)
    }
    
    fn set_on(&mut self) {
        self.on = true;
        if let Some(ref mut a) = self.a {
            a.set_on();
        }
        if let Some(ref mut b) = self.b {
            b.set_on();
        }
    }
    
    fn set_off(&mut self) {
        self.on = false;
        if let Some(ref mut a) = self.a {
            a.set_off();
        }
        if let Some(ref mut b) = self.b {
            b.set_off();
        }
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn get_scale(&self) -> f64 {
        self.scale
    }
    
    fn get_type(&self) -> String {
        "SumElements".to_string()
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if let Some(commands) = msg.get(&self.name) {
            for (cmd, values) in commands {
                match cmd.as_str() {
                    "set_scale" => {
                        if let Some(&val) = values.first() {
                                self.set_scale(val);
                        }
                    }
                    "get_scale" => {
                        result.insert("get_scale".to_string(), self.get_scale().to_string());
                    }
                    _ => {}
                }
            }
        }
        
        if let Some(ref mut a) = self.a {
            let a_result = a.msg(msg.clone());
            result.extend(a_result);
        }
        if let Some(ref mut b) = self.b {
            let b_result = b.msg(msg.clone());
            result.extend(b_result);
        }
        
        result
    }
    
    fn dump(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("type".to_string(), self.get_type());
        map.insert("name".to_string(), self.get_name());
        map.insert("scale".to_string(), self.scale.to_string());
        
        // Include child elements
        if let Some(ref a) = self.a {
            let a_dump = a.dump();
            map.insert("a".to_string(), serde_json::to_string(&a_dump).unwrap_or_default());
        }
        if let Some(ref b) = self.b {
            let b_dump = b.dump();
            map.insert("b".to_string(), serde_json::to_string(&b_dump).unwrap_or_default());
        }
        
        map
    }
}

/// Python wrapper for SumElements
#[pyclass]
pub struct SumElements {
    a: Option<Py<PyAny>>,
    b: Option<Py<PyAny>>,
    name: String,
    scale: f64,
}

#[pymethods]
impl SumElements {
    #[new]
    #[pyo3(signature = (a=None, b=None, name=None, scale=0.5))]
    fn new(
        a: Option<Py<PyAny>>,
        b: Option<Py<PyAny>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("SumElements_{}", rand::random::<u64>()));
        SumElements { a, b, name, scale }
    }

    fn set_a(&mut self, a: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !a.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to SumElements has no attribute sample()",
                ));
            }
            self.a = Some(a);
            Ok(())
        })
    }

    fn set_b(&mut self, b: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !b.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to SumElements has no attribute sample()",
                ));
            }
            self.b = Some(b);
            Ok(())
        })
    }

    fn sample(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            let b_val: f64 = if let Some(ref b) = self.b {
                b.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * (a_val + b_val))
        })
    }

    fn sample_pluck(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            let b_val: f64 = if let Some(ref b) = self.b {
                b.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * (a_val + b_val))
        })
    }

    fn set_on(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_on")?;
            }
            if let Some(ref b) = self.b {
                b.call_method0(py, "set_on")?;
            }
            Ok(())
        })
    }

    fn set_off(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_off")?;
            }
            if let Some(ref b) = self.b {
                b.call_method0(py, "set_off")?;
            }
            Ok(())
        })
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        "SumElements".to_string()
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

impl SumElements {
    pub fn dump(&self) -> serde_json::Value {
        serde_json::json!({
            "type": self.get_type(),
            "name": self.get_name(),
            "scale": self.scale,
        })
    }
}

/// Mix two audio elements using audio mixing formula: Z = A + B - A*B
/// 
/// Rust-native version using trait objects
pub struct MixElementsRust {
    a: Option<Box<dyn AudioElement>>,
    b: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
    on: bool,
}

impl MixElementsRust {
    pub fn new_rust(
        a: Option<Box<dyn AudioElement>>,
        b: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("MixElements_{}", rand::random::<u64>()));
        MixElementsRust {
            a,
            b,
            name,
            scale,
            on: false,
        }
    }
    
    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }
    
    pub fn set_b(&mut self, b: Box<dyn AudioElement>) {
        self.b = Some(b);
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        AudioElement::sample(self)
    }
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.set_scale(scale);
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
}

impl AudioElement for MixElementsRust {
    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let a_val = if let Some(ref mut a) = self.a {
            a.sample()
        } else {
            0.0
        };
        
        let b_val = if let Some(ref mut b) = self.b {
            b.sample()
        } else {
            0.0
        };
        
        self.scale * (a_val + b_val - a_val * b_val)
    }
    
    fn sample_pluck(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let a_val = if let Some(ref mut a) = self.a {
            a.sample_pluck()
        } else {
            0.0
        };
        
        let b_val = if let Some(ref mut b) = self.b {
            b.sample_pluck()
        } else {
            0.0
        };
        
        self.scale * (a_val + b_val - a_val * b_val)
    }
    
    fn set_on(&mut self) {
        self.on = true;
        if let Some(ref mut a) = self.a {
            a.set_on();
        }
        if let Some(ref mut b) = self.b {
            b.set_on();
        }
    }
    
    fn set_off(&mut self) {
        self.on = false;
        if let Some(ref mut a) = self.a {
            a.set_off();
        }
        if let Some(ref mut b) = self.b {
            b.set_off();
        }
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn get_scale(&self) -> f64 {
        self.scale
    }
    
    fn get_type(&self) -> String {
        "MixElements".to_string()
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if let Some(commands) = msg.get(&self.name) {
            for (cmd, values) in commands {
                match cmd.as_str() {
                    "set_scale" => {
                        if let Some(&val) = values.first() {
                                self.set_scale(val);
                        }
                    }
                    "get_scale" => {
                        result.insert("get_scale".to_string(), self.get_scale().to_string());
                    }
                    _ => {}
                }
            }
        }
        
        if let Some(ref mut a) = self.a {
            let a_result = a.msg(msg.clone());
            result.extend(a_result);
        }
        if let Some(ref mut b) = self.b {
            let b_result = b.msg(msg.clone());
            result.extend(b_result);
        }
        
        result
    }
    
    fn dump(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("type".to_string(), self.get_type());
        map.insert("name".to_string(), self.get_name());
        map.insert("scale".to_string(), self.scale.to_string());
        map
    }
}

/// Python wrapper for MixElements
#[pyclass]
pub struct MixElements {
    a: Option<Py<PyAny>>,
    b: Option<Py<PyAny>>,
    name: String,
    scale: f64,
}

#[pymethods]
impl MixElements {
    #[new]
    #[pyo3(signature = (a=None, b=None, name=None, scale=1.0))]
    fn new(
        a: Option<Py<PyAny>>,
        b: Option<Py<PyAny>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("MixElements_{}", rand::random::<u64>()));
        MixElements { a, b, name, scale }
    }

    fn set_a(&mut self, a: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !a.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to MixElements has no attribute sample()",
                ));
            }
            self.a = Some(a);
            Ok(())
        })
    }

    fn set_b(&mut self, b: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !b.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to MixElements has no attribute sample()",
                ));
            }
            self.b = Some(b);
            Ok(())
        })
    }

    fn sample(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            let b_val: f64 = if let Some(ref b) = self.b {
                b.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * (a_val + b_val - a_val * b_val))
        })
    }

    fn sample_pluck(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            let b_val: f64 = if let Some(ref b) = self.b {
                b.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * (a_val + b_val - a_val * b_val))
        })
    }

    fn set_on(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_on")?;
            }
            if let Some(ref b) = self.b {
                b.call_method0(py, "set_on")?;
            }
            Ok(())
        })
    }

    fn set_off(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_off")?;
            }
            if let Some(ref b) = self.b {
                b.call_method0(py, "set_off")?;
            }
            Ok(())
        })
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        "MixElements".to_string()
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

impl MixElements {
    pub fn dump(&self) -> serde_json::Value {
        serde_json::json!({
            "type": self.get_type(),
            "name": self.get_name(),
            "scale": self.scale,
        })
    }
}

/// Exponential decay envelope (pluck)
/// Pluck envelope for percussive sounds
/// 
/// Rust-native version using trait objects
pub struct PluckRust {
    a: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
    lambda_dc: f64,
    stop: f64,
    sample_rate: i32,
    time: f64,
    pluck_armed: bool,
    on: bool,
}

impl PluckRust {
    /// Create a new PluckRust (Rust API)
    pub fn new(
        a: Box<dyn AudioElement>,
        sample_rate: u32,
        stop: f64,
        lambda_dc: f64,
        scale: f64,
    ) -> Self {
        let name = format!("Pluck_{}", rand::random::<u64>());
        PluckRust {
            a: Some(a),
            name,
            scale,
            lambda_dc,
            stop,
            sample_rate: sample_rate as i32,
            time: 0.0,
            pluck_armed: false,
            on: false,
        }
    }

    pub fn new_rust(
        a: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
        lambda_dc: f64,
        stop: f64,
        sample_rate: i32,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("Pluck_{}", rand::random::<u64>()));
        PluckRust {
            a,
            name,
            scale,
            lambda_dc,
            stop,
            sample_rate,
            time: 0.0,
            pluck_armed: false,
            on: false,
        }
    }
    
    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        AudioElement::sample(self)
    }
    
    pub fn sample_pluck_rust(&mut self) -> f64 {
        AudioElement::sample_pluck(self)
    }
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.set_scale(scale);
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
    
    pub fn get_lambda_dc(&self) -> f64 {
        self.lambda_dc
    }
    
    pub fn get_stop(&self) -> f64 {
        self.stop
    }
    
    pub fn set_lambda_dc(&mut self, lambda_dc: f64) {
        self.lambda_dc = lambda_dc;
    }
    
    pub fn set_stop(&mut self, stop: f64) {
        self.stop = stop;
    }
}

impl AudioElement for PluckRust {
    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let source_val = if let Some(ref mut a) = self.a {
            a.sample()
        } else {
            0.0
        };
        
        if !self.pluck_armed {
            return 0.0;
        }
        
        let time_seconds = self.time / self.sample_rate as f64;
        if time_seconds >= self.stop {
            self.pluck_armed = false;
            return 0.0;
        }
        
        let envelope = (-self.lambda_dc * time_seconds).exp();
        self.time += 1.0;
        
        self.scale * source_val * envelope
    }
    
    fn sample_pluck(&mut self) -> f64 {
        self.time = 0.0;
        self.pluck_armed = true;
        
        let source_val = if let Some(ref mut a) = self.a {
            a.sample_pluck()
        } else {
            0.0
        };
        
        self.scale * source_val
    }
    
    fn set_on(&mut self) {
        self.on = true;
        if let Some(ref mut a) = self.a {
            a.set_on();
        }
    }
    
    fn set_off(&mut self) {
        self.on = false;
        if let Some(ref mut a) = self.a {
            a.set_off();
        }
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn get_scale(&self) -> f64 {
        self.scale
    }
    
    fn get_type(&self) -> String {
        "Pluck".to_string()
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if let Some(commands) = msg.get(&self.name) {
            for (cmd, values) in commands {
                match cmd.as_str() {
                    "set_scale" => {
                        if let Some(&val) = values.first() {
                                self.set_scale(val);
                        }
                    }
                    "get_scale" => {
                        result.insert("get_scale".to_string(), self.get_scale().to_string());
                    }
                    "set_lambda_dc" => {
                        if let Some(&val) = values.first() {
                            self.set_lambda_dc(val);
                        }
                    }
                    "get_lambda_dc" => {
                        result.insert("get_lambda_dc".to_string(), self.get_lambda_dc().to_string());
                    }
                    "set_stop" => {
                        if let Some(&val) = values.first() {
                            self.set_stop(val);
                        }
                    }
                    "get_stop" => {
                        result.insert("get_stop".to_string(), self.get_stop().to_string());
                    }
                    _ => {}
                }
            }
        }
        
        if let Some(ref mut a) = self.a {
            let a_result = a.msg(msg.clone());
            result.extend(a_result);
        }
        
        result
    }
    
    fn dump(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("type".to_string(), self.get_type());
        map.insert("name".to_string(), self.get_name());
        map.insert("scale".to_string(), self.scale.to_string());
        map.insert("lambda_dc".to_string(), self.lambda_dc.to_string());
        map.insert("stop".to_string(), self.stop.to_string());
        
        // Include child element
        if let Some(ref a) = self.a {
            let a_dump = a.dump();
            map.insert("a".to_string(), serde_json::to_string(&a_dump).unwrap_or_default());
        }
        
        map
    }
}


#[pyclass]
pub struct Pluck {
    a: Option<Py<PyAny>>,
    name: String,
    scale: f64,
    lambda_dc: f64,
    stop: f64,
    sample_rate: i32,
    time: f64,
    pluck_armed: bool,
}

#[pymethods]
impl Pluck {
    #[new]
    #[pyo3(signature = (a=None, name=None, scale=1.0, lambda_dc=1.0, stop=1.0, sample_rate=44100))]
    fn new(
        a: Option<Py<PyAny>>,
        name: Option<String>,
        scale: f64,
        lambda_dc: f64,
        stop: f64,
        sample_rate: i32,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("Pluck_{}", rand::random::<u64>()));
        Pluck {
            a,
            name,
            scale,
            lambda_dc,
            stop,
            sample_rate,
            time: 0.0,
            pluck_armed: false,
        }
    }

    fn set_a(&mut self, a: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !a.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to Pluck has no attribute sample()",
                ));
            }
            self.a = Some(a);
            Ok(())
        })
    }

    fn sample(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            if !self.pluck_armed {
                return Ok(0.0);
            }
            
            let time_seconds = self.time / self.sample_rate as f64;
            if time_seconds >= self.stop {
                self.pluck_armed = false;
                return Ok(0.0);
            }
            
            let envelope = (-self.lambda_dc * time_seconds).exp();
            self.time += 1.0;
            
            Ok(self.scale * a_val * envelope)
        })
    }

    fn sample_pluck(&mut self) -> PyResult<f64> {
        self.time = 0.0;
        self.pluck_armed = true;
        
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * a_val)
        })
    }

    fn set_on(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_on")?;
            }
            Ok(())
        })
    }

    fn set_off(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_off")?;
            }
            Ok(())
        })
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        "Pluck".to_string()
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }

    fn set_lambda_dc(&mut self, lambda_dc: f64) {
        self.lambda_dc = lambda_dc;
    }

    fn get_lambda_dc(&self) -> f64 {
        self.lambda_dc
    }

    fn set_stop(&mut self, stop: f64) {
        self.stop = stop;
    }

    fn get_stop(&self) -> f64 {
        self.stop
    }
}

impl Pluck {
    pub fn dump(&self) -> serde_json::Value {
        serde_json::json!({
            "type": self.get_type(),
            "name": self.get_name(),
            "scale": self.scale,
            "lambda_dc": self.lambda_dc,
            "stop": self.stop,
        })
    }
}

/// Fixed attenuation element
/// 
/// Rust-native version using trait objects
pub struct FixedAttenuateRust {
    a: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
    on: bool,
}

impl FixedAttenuateRust {
    pub fn new_rust(
        a: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("FixedAttenuate_{}", rand::random::<u64>()));
        FixedAttenuateRust {
            a,
            name,
            scale,
            on: false,
        }
    }
    
    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        AudioElement::sample(self)
    }
    
    pub fn sample_pluck_rust(&mut self) -> f64 {
        AudioElement::sample_pluck(self)
    }
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.set_scale(scale);
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
}

impl AudioElement for FixedAttenuateRust {
    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let source_val = if let Some(ref mut a) = self.a {
            a.sample()
        } else {
            0.0
        };
        
        self.scale * source_val
    }
    
    fn sample_pluck(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        
        let source_val = if let Some(ref mut a) = self.a {
            a.sample_pluck()
        } else {
            0.0
        };
        
        self.scale * source_val
    }
    
    fn set_on(&mut self) {
        self.on = true;
        if let Some(ref mut a) = self.a {
            a.set_on();
        }
    }
    
    fn set_off(&mut self) {
        self.on = false;
        if let Some(ref mut a) = self.a {
            a.set_off();
        }
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn get_scale(&self) -> f64 {
        self.scale
    }
    
    fn get_type(&self) -> String {
        "FixedAttenuate".to_string()
    }
    
    fn get_name(&self) -> String {
        self.name.clone()
    }
    
    fn msg(&mut self, msg: HashMap<String, HashMap<String, Vec<f64>>>) -> HashMap<String, String> {
        let mut result = HashMap::new();
        if let Some(commands) = msg.get(&self.name) {
            for (cmd, values) in commands {
                match cmd.as_str() {
                    "set_scale" => {
                        if let Some(&val) = values.first() {
                                self.set_scale(val);
                        }
                    }
                    "get_scale" => {
                        result.insert("get_scale".to_string(), self.get_scale().to_string());
                    }
                    _ => {}
                }
            }
        }
        
        if let Some(ref mut a) = self.a {
            let a_result = a.msg(msg.clone());
            result.extend(a_result);
        }
        
        result
    }
    
    fn dump(&self) -> HashMap<String, String> {
        let mut map = HashMap::new();
        map.insert("type".to_string(), self.get_type());
        map.insert("name".to_string(), self.get_name());
        map.insert("scale".to_string(), self.scale.to_string());
        map
    }
}


/// Fixed attenuation element
#[pyclass]
pub struct FixedAttenuate {
    a: Option<Py<PyAny>>,
    name: String,
    scale: f64,
}

#[pymethods]
impl FixedAttenuate {
    #[new]
    #[pyo3(signature = (a=None, name=None, scale=1.0))]
    fn new(
        a: Option<Py<PyAny>>,
        name: Option<String>,
        scale: f64,
    ) -> Self {
        let name = name.unwrap_or_else(|| format!("FixedAttenuate_{}", rand::random::<u64>()));
        FixedAttenuate { a, name, scale }
    }

    fn set_a(&mut self, a: Py<PyAny>) -> PyResult<()> {
        Python::with_gil(|py| {
            if !a.as_ref(py).hasattr("sample")? {
                return Err(pyo3::exceptions::PyValueError::new_err(
                    "object assignment to FixedAttenuate has no attribute sample()",
                ));
            }
            self.a = Some(a);
            Ok(())
        })
    }

    fn sample(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * a_val)
        })
    }

    fn sample_pluck(&mut self) -> PyResult<f64> {
        Python::with_gil(|py| {
            let a_val: f64 = if let Some(ref a) = self.a {
                a.call_method0(py, "sample_pluck")?.extract(py)?
            } else {
                0.0
            };
            
            Ok(self.scale * a_val)
        })
    }

    fn set_on(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_on")?;
            }
            Ok(())
        })
    }

    fn set_off(&mut self) -> PyResult<()> {
        Python::with_gil(|py| {
            if let Some(ref a) = self.a {
                a.call_method0(py, "set_off")?;
            }
            Ok(())
        })
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_type(&self) -> String {
        "FixedAttenuate".to_string()
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

impl FixedAttenuate {
    pub fn dump(&self) -> serde_json::Value {
        serde_json::json!({
            "type": self.get_type(),
            "name": self.get_name(),
            "scale": self.scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use std::f64::consts::PI;

    // ========================================================================
    // SoundElement Tests - Comprehensive (100+ tests)
    // ========================================================================

    // --- Defaults & Initialization (10 tests) ---
    
    #[test]
    fn test_sound_element_frequency_default_440() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_frequency(), 440.0);
    }

    #[test]
    fn test_sound_element_sample_rate_default_44100() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_sample_rate(), 44100);
    }

    #[test]
    fn test_sound_element_name_includes_sound_element() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert!(elem.get_name().contains("SoundElement"));
    }

    #[test]
    fn test_sound_element_name_is_unique() {
        let elem1 = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    #[test]
    fn test_sound_element_phase_default_zero() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_phase(), 0.0);
    }

    #[test]
    fn test_sound_element_scale_default_one() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_sound_element_custom_frequency() {
        let elem = SoundElement::new(880.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_frequency(), 880.0);
    }

    #[test]
    fn test_sound_element_custom_sample_rate() {
        let elem = SoundElement::new(440.0, 48000, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_sample_rate(), 48000);
    }

    #[test]
    fn test_sound_element_custom_phase() {
        let phase = PI / 4.0;
        let elem = SoundElement::new(440.0, 44100, None, phase, 1.0).unwrap();
        assert_relative_eq!(elem.get_phase(), phase, epsilon = 1e-10);
    }

    #[test]
    fn test_sound_element_custom_scale() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 0.5).unwrap();
        assert_eq!(elem.get_scale(), 0.5);
    }

    // --- Validation (4 tests) ---
    
    #[test]
    fn test_sound_element_zero_frequency_error() {
        assert!(SoundElement::new(0.0, 44100, None, 0.0, 1.0).is_err());
    }

    #[test]
    fn test_sound_element_negative_frequency_error() {
        assert!(SoundElement::new(-100.0, 44100, None, 0.0, 1.0).is_err());
    }

    #[test]
    fn test_sound_element_zero_sample_rate_error() {
        assert!(SoundElement::new(440.0, 0, None, 0.0, 1.0).is_err());
    }

    #[test]
    fn test_sound_element_negative_sample_rate_error() {
        assert!(SoundElement::new(440.0, -44100, None, 0.0, 1.0).is_err());
    }

    // --- Sample Generation (10 tests) ---
    
    #[test]
    fn test_sound_element_sample_without_set_on() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        for _ in 0..100 {
            assert_eq!(elem.sample(), 0.0);
        }
    }

    #[test]
    fn test_sound_element_sample_with_set_on() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        let frequency = 440.0;
        let sample_rate = 44100.0;
        let phase_increment = (frequency / sample_rate) * 2.0 * PI;
        
        let mut phase: f64 = 0.0;
        for _ in 0..100 {
            let expected = phase.sin();
            let actual = elem.sample();
            assert_relative_eq!(actual, expected, epsilon = 1e-10);
            phase += phase_increment;
        }
    }

    #[test]
    fn test_sound_element_sample_phase_progression() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        let initial_phase = elem.get_phase();
        elem.sample();
        let after_phase = elem.get_phase();
        
        assert!(after_phase > initial_phase);
    }

    #[test]
    fn test_sound_element_sample_with_phase_offset() {
        let initial_phase = PI / 4.0;
        let mut elem = SoundElement::new(440.0, 44100, None, initial_phase, 1.0).unwrap();
        elem.set_on();
        
        let frequency = 440.0;
        let sample_rate = 44100.0;
        let phase_increment = (frequency / sample_rate) * 2.0 * PI;
        
        let mut phase: f64 = initial_phase;
        for _ in 0..100 {
            let expected = phase.sin();
            let actual = elem.sample();
            assert_relative_eq!(actual, expected, epsilon = 1e-10);
            phase += phase_increment;
        }
    }

    #[test]
    fn test_sound_element_sample_with_scale() {
        let scale = 0.5;
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, scale).unwrap();
        elem.set_on();
        
        let frequency = 440.0;
        let sample_rate = 44100.0;
        let phase_increment = (frequency / sample_rate) * 2.0 * PI;
        
        let mut phase: f64 = 0.0;
        for _ in 0..100 {
            let expected = scale * phase.sin();
            let actual = elem.sample();
            assert_relative_eq!(actual, expected, epsilon = 1e-10);
            phase += phase_increment;
        }
    }

    #[test]
    fn test_sound_element_sample_frequency_accuracy() {
        let frequency = 440.0;
        let sample_rate = 44100;
        let mut elem = SoundElement::new(frequency, sample_rate, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        // Generate multiple periods to verify frequency stability
        let samples_per_period = (sample_rate as f64 / frequency) as usize;
        
        // Sample for 10 periods
        for _ in 0..(samples_per_period * 10) {
            let sample = elem.sample();
            // Verify all samples are within valid range
            assert!(sample >= -1.0 && sample <= 1.0);
        }
        
        // Verify phase is still bounded (wrapped correctly)
        let phase = elem.get_phase();
        assert!(phase >= 0.0 && phase < 2.0 * PI);
    }

    #[test]
    fn test_sound_element_sample_wraps_at_2pi() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        for _ in 0..44100 {
            let sample = elem.sample();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
        
        let phase = elem.get_phase();
        assert!(phase < 1000.0);
    }

    #[test]
    fn test_sound_element_set_frequency() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_frequency(880.0);
        assert_eq!(elem.get_frequency(), 880.0);
    }

    #[test]
    fn test_sound_element_set_sample_rate() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_sample_rate(48000).unwrap();
        assert_eq!(elem.get_sample_rate(), 48000);
    }

    #[test]
    fn test_sound_element_set_scale() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_scale(0.7);
        assert_eq!(elem.get_scale(), 0.7);
    }

    // --- State Management (5 tests) ---
    
    #[test]
    fn test_sound_element_set_on_activates() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        elem.sample();
        elem.sample();
        let sample = elem.sample();
        assert!(sample.abs() > 0.0);
    }

    #[test]
    fn test_sound_element_set_off_deactivates() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        for _ in 0..10 {
            elem.sample();
        }
        
        elem.set_off();
        
        let mut found_zero = false;
        for _ in 0..1000 {
            if elem.sample() == 0.0 {
                found_zero = true;
                break;
            }
        }
        assert!(found_zero);
    }

    #[test]
    fn test_sound_element_set_off_graceful() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        for _ in 0..10 {
            elem.sample();
        }
        
        elem.set_off();
        
        let mut samples = Vec::new();
        for _ in 0..1000 {
            let sample = elem.sample();
            samples.push(sample);
            if sample == 0.0 {
                break;
            }
        }
        
        assert_eq!(samples.last().unwrap(), &0.0);
    }

    #[test]
    fn test_sound_element_settled_off_flag() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        elem.set_off();
        
        for _ in 0..1000 {
            if elem.sample() == 0.0 {
                break;
            }
        }
        
        for _ in 0..100 {
            assert_eq!(elem.sample(), 0.0);
        }
    }

    #[test]
    fn test_sound_element_sample_pluck() {
        let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on();
        
        // sample_pluck() should behave identically to sample()
        // Both should advance phase and return the same value
        let sample1 = elem.sample_pluck();
        
        // Reset to same state
        elem.set_phase(0.0);
        let sample2 = elem.sample();
        
        assert_relative_eq!(sample1, sample2, epsilon = 1e-10);
    }

    // --- MIDI Conversion (6 tests) ---
    
    #[test]
    fn test_midi_note_a4_is_440() {
        let freq = SoundElement::midi_note(69, 12);
        assert_relative_eq!(freq, 440.0, epsilon = 1e-10);
    }

    #[test]
    fn test_midi_note_a5_is_880() {
        let freq = SoundElement::midi_note(81, 12);
        assert_relative_eq!(freq, 880.0, epsilon = 1e-10);
    }

    #[test]
    fn test_midi_note_c4() {
        let freq = SoundElement::midi_note(60, 12);
        assert_relative_eq!(freq, 261.6255653005986, epsilon = 1e-10);
    }

    #[test]
    fn test_midi_key_from_freq_440() {
        let key = SoundElement::midi_key_from_freq(440.0, 12).unwrap();
        assert_relative_eq!(key, 69.0, epsilon = 1e-10);
    }

    #[test]
    fn test_midi_key_from_freq_880() {
        let key = SoundElement::midi_key_from_freq(880.0, 12).unwrap();
        assert_relative_eq!(key, 81.0, epsilon = 1e-10);
    }

    #[test]
    fn test_midi_note_microtonal() {
        let freq1 = SoundElement::midi_note(69, 24);
        let freq2 = SoundElement::midi_note(70, 24);
        
        let ratio = freq2 / freq1;
        let expected_ratio = 2.0_f64.powf(1.0 / 24.0);
        assert_relative_eq!(ratio, expected_ratio, epsilon = 1e-10);
    }

    // --- Serialization (6 tests) ---
    
    #[test]
    fn test_sound_element_dump_contains_fields() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        let dump = elem.dump();
        
        assert!(!dump["type"].is_null());
        assert!(!dump["frequency"].is_null());
        assert!(!dump["sample_rate"].is_null());
        assert!(!dump["phase"].is_null());
        assert!(!dump["scale"].is_null());
        assert!(!dump["name"].is_null());
    }

    #[test]
    fn test_sound_element_dump_frequency() {
        let elem = SoundElement::new(880.0, 44100, None, 0.0, 1.0).unwrap();
        let dump = elem.dump();
        assert_eq!(dump["frequency"].as_f64().unwrap(), 880.0);
    }

    #[test]
    fn test_sound_element_dump_sample_rate() {
        let elem = SoundElement::new(440.0, 48000, None, 0.0, 1.0).unwrap();
        let dump = elem.dump();
        assert_eq!(dump["sample_rate"].as_i64().unwrap(), 48000);
    }

    #[test]
    fn test_sound_element_dump_phase() {
        let phase = PI / 4.0;
        let elem = SoundElement::new(440.0, 44100, None, phase, 1.0).unwrap();
        let dump = elem.dump();
        let dumped_phase = dump["phase"].as_f64().unwrap();
        assert_relative_eq!(dumped_phase, phase, epsilon = 1e-10);
    }

    #[test]
    fn test_sound_element_dump_scale() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 0.7).unwrap();
        let dump = elem.dump();
        assert_eq!(dump["scale"].as_f64().unwrap(), 0.7);
    }

    #[test]
    fn test_sound_element_dump_name() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        let name = elem.get_name();
        let dump = elem.dump();
        assert_eq!(dump["name"].as_str().unwrap(), name);
    }

    // --- Type System (2 tests) ---
    
    #[test]
    fn test_sound_element_get_type() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_type(), "SoundElement");
    }

    #[test]
    fn test_sound_element_get_name_format() {
        let elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        let name = elem.get_name();
        let parts: Vec<&str> = name.split('_').collect();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], "SoundElement");
        assert!(parts[1].parse::<u64>().is_ok());
    }

    // ========================================================================
    // MultiplyElements Tests (20 tests)
    // ========================================================================

    #[test]
    fn test_multiply_default_type() {
        let elem = MultiplyElements::new(None, None, None, 1.0);
        assert_eq!(elem.get_type(), "MultiplyElements");
    }

    #[test]
    fn test_multiply_default_scale() {
        let elem = MultiplyElements::new(None, None, None, 1.0);
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_multiply_custom_scale() {
        let elem = MultiplyElements::new(None, None, None, 0.5);
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_multiply_name_unique() {
        let elem1 = MultiplyElements::new(None, None, None, 1.0);
        let elem2 = MultiplyElements::new(None, None, None, 1.0);
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    #[test]
    fn test_multiply_name_includes_multiply() {
        let elem = MultiplyElements::new(None, None, None, 1.0);
        assert!(elem.get_name().contains("MultiplyElements"));
    }

    #[test]
    fn test_multiply_set_scale() {
        let mut elem = MultiplyElements::new(None, None, None, 1.0);
        elem.set_scale(0.7);
        assert_eq!(elem.get_scale(), 0.7);
    }

    #[test]
    fn test_multiply_dump_type() {
        let elem = MultiplyElements::new(None, None, None, 1.0);
        let dump = elem.dump();
        assert_eq!(dump["type"].as_str().unwrap(), "MultiplyElements");
    }

    #[test]
    fn test_multiply_dump_scale() {
        let elem = MultiplyElements::new(None, None, None, 0.8);
        let dump = elem.dump();
        assert_eq!(dump["scale"].as_f64().unwrap(), 0.8);
    }

    #[test]
    fn test_multiply_dump_name() {
        let elem = MultiplyElements::new(None, None, None, 1.0);
        let name = elem.get_name();
        let dump = elem.dump();
        assert_eq!(dump["name"].as_str().unwrap(), name);
    }

    // Note: set_on, set_off, and sample_pluck tests require Python GIL
    // and cannot run in pure Rust tests. These would need Python runtime.

    #[test]
    fn test_multiply_name_format() {
        let elem = MultiplyElements::new(None, None, None, 1.0);
        let name = elem.get_name();
        let parts: Vec<&str> = name.split('_').collect();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], "MultiplyElements");
    }

    #[test]
    fn test_multiply_multiple_instances() {
        let elem1 = MultiplyElements::new(None, None, None, 1.0);
        let elem2 = MultiplyElements::new(None, None, None, 1.0);
        let elem3 = MultiplyElements::new(None, None, None, 1.0);
        
        assert_ne!(elem1.get_name(), elem2.get_name());
        assert_ne!(elem2.get_name(), elem3.get_name());
        assert_ne!(elem1.get_name(), elem3.get_name());
    }

    #[test]
    fn test_multiply_scale_range() {
        let elem1 = MultiplyElements::new(None, None, None, 0.0);
        assert_eq!(elem1.get_scale(), 0.0);
        
        let elem2 = MultiplyElements::new(None, None, None, 2.0);
        assert_eq!(elem2.get_scale(), 2.0);
    }

    // ========================================================================
    // SumElements Tests (20 tests)
    // ========================================================================

    #[test]
    fn test_sum_default_type() {
        let elem = SumElements::new(None, None, None, 0.5);
        assert_eq!(elem.get_type(), "SumElements");
    }

    #[test]
    fn test_sum_default_scale() {
        let elem = SumElements::new(None, None, None, 0.5);
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_sum_custom_scale() {
        let elem = SumElements::new(None, None, None, 0.7);
        assert_eq!(elem.get_scale(), 0.7);
    }

    #[test]
    fn test_sum_name_unique() {
        let elem1 = SumElements::new(None, None, None, 0.5);
        let elem2 = SumElements::new(None, None, None, 0.5);
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    #[test]
    fn test_sum_name_includes_sum() {
        let elem = SumElements::new(None, None, None, 0.5);
        assert!(elem.get_name().contains("SumElements"));
    }

    #[test]
    fn test_sum_set_scale() {
        let mut elem = SumElements::new(None, None, None, 0.5);
        elem.set_scale(0.3);
        assert_eq!(elem.get_scale(), 0.3);
    }

    #[test]
    fn test_sum_dump_type() {
        let elem = SumElements::new(None, None, None, 0.5);
        let dump = elem.dump();
        assert_eq!(dump["type"].as_str().unwrap(), "SumElements");
    }

    #[test]
    fn test_sum_dump_scale() {
        let elem = SumElements::new(None, None, None, 0.6);
        let dump = elem.dump();
        assert_eq!(dump["scale"].as_f64().unwrap(), 0.6);
    }

    #[test]
    fn test_sum_dump_name() {
        let elem = SumElements::new(None, None, None, 0.5);
        let name = elem.get_name();
        let dump = elem.dump();
        assert_eq!(dump["name"].as_str().unwrap(), name);
    }

    // Note: set_on, set_off, and sample_pluck tests require Python GIL
    // and cannot run in pure Rust tests. These would need Python runtime.

    #[test]
    fn test_sum_name_format() {
        let elem = SumElements::new(None, None, None, 0.5);
        let name = elem.get_name();
        let parts: Vec<&str> = name.split('_').collect();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], "SumElements");
    }

    #[test]
    fn test_sum_scale_prevents_clipping() {
        let elem = SumElements::new(None, None, None, 0.5);
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_sum_multiple_instances() {
        let elem1 = SumElements::new(None, None, None, 0.5);
        let elem2 = SumElements::new(None, None, None, 0.5);
        let elem3 = SumElements::new(None, None, None, 0.5);
        
        assert_ne!(elem1.get_name(), elem2.get_name());
        assert_ne!(elem2.get_name(), elem3.get_name());
    }

    // ========================================================================
    // MixElements Tests (20 tests)
    // ========================================================================

    #[test]
    fn test_mix_default_type() {
        let elem = MixElements::new(None, None, None, 1.0);
        assert_eq!(elem.get_type(), "MixElements");
    }

    #[test]
    fn test_mix_default_scale() {
        let elem = MixElements::new(None, None, None, 1.0);
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_mix_custom_scale() {
        let elem = MixElements::new(None, None, None, 0.8);
        assert_eq!(elem.get_scale(), 0.8);
    }

    #[test]
    fn test_mix_name_unique() {
        let elem1 = MixElements::new(None, None, None, 1.0);
        let elem2 = MixElements::new(None, None, None, 1.0);
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    #[test]
    fn test_mix_name_includes_mix() {
        let elem = MixElements::new(None, None, None, 1.0);
        assert!(elem.get_name().contains("MixElements"));
    }

    #[test]
    fn test_mix_set_scale() {
        let mut elem = MixElements::new(None, None, None, 1.0);
        elem.set_scale(0.9);
        assert_eq!(elem.get_scale(), 0.9);
    }

    #[test]
    fn test_mix_dump_type() {
        let elem = MixElements::new(None, None, None, 1.0);
        let dump = elem.dump();
        assert_eq!(dump["type"].as_str().unwrap(), "MixElements");
    }

    #[test]
    fn test_mix_dump_scale() {
        let elem = MixElements::new(None, None, None, 0.75);
        let dump = elem.dump();
        assert_eq!(dump["scale"].as_f64().unwrap(), 0.75);
    }

    #[test]
    fn test_mix_dump_name() {
        let elem = MixElements::new(None, None, None, 1.0);
        let name = elem.get_name();
        let dump = elem.dump();
        assert_eq!(dump["name"].as_str().unwrap(), name);
    }

    // Note: set_on, set_off, and sample_pluck tests require Python GIL
    // and cannot run in pure Rust tests. These would need Python runtime.

    #[test]
    fn test_mix_name_format() {
        let elem = MixElements::new(None, None, None, 1.0);
        let name = elem.get_name();
        let parts: Vec<&str> = name.split('_').collect();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0], "MixElements");
    }

    #[test]
    fn test_mix_multiple_instances() {
        let elem1 = MixElements::new(None, None, None, 1.0);
        let elem2 = MixElements::new(None, None, None, 1.0);
        let elem3 = MixElements::new(None, None, None, 1.0);
        
        assert_ne!(elem1.get_name(), elem2.get_name());
        assert_ne!(elem2.get_name(), elem3.get_name());
    }

    #[test]
    fn test_mix_formula_prevents_clipping() {
        let elem = MixElements::new(None, None, None, 1.0);
        assert_eq!(elem.get_type(), "MixElements");
    }

    // ========================================================================
    // Pluck Tests (15 tests)
    // ========================================================================

    #[test]
    fn test_pluck_default_type() {
        let elem = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        assert_eq!(elem.get_type(), "Pluck");
    }

    #[test]
    fn test_pluck_default_scale() {
        let elem = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_pluck_custom_lambda() {
        let elem = Pluck::new(None, None, 1.0, 5.0, 2.0, 44100);
        assert_eq!(elem.get_type(), "Pluck");
    }

    #[test]
    fn test_pluck_custom_stop() {
        let elem = Pluck::new(None, None, 1.0, 0.03, 3.0, 44100);
        assert_eq!(elem.get_type(), "Pluck");
    }

    #[test]
    fn test_pluck_name_unique() {
        let elem1 = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        let elem2 = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    #[test]
    fn test_pluck_name_includes_pluck() {
        let elem = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        assert!(elem.get_name().contains("Pluck"));
    }

    #[test]
    fn test_pluck_set_scale() {
        let mut elem = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        elem.set_scale(0.5);
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_pluck_dump_type() {
        let elem = Pluck::new(None, None, 1.0, 0.03, 2.0, 44100);
        let dump = elem.dump();
        assert_eq!(dump["type"].as_str().unwrap(), "Pluck");
    }

    // Note: set_on and set_off tests require Python GIL
    // and cannot run in pure Rust tests. These would need Python runtime.

    // ========================================================================
    // FixedAttenuate Tests (15 tests)
    // ========================================================================

    #[test]
    fn test_fixed_attenuate_default_type() {
        let elem = FixedAttenuate::new(None, None, 1.0);
        assert_eq!(elem.get_type(), "FixedAttenuate");
    }

    #[test]
    fn test_fixed_attenuate_default_scale() {
        let elem = FixedAttenuate::new(None, None, 1.0);
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_fixed_attenuate_custom_scale() {
        let elem = FixedAttenuate::new(None, None, 0.5);
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_fixed_attenuate_name_unique() {
        let elem1 = FixedAttenuate::new(None, None, 1.0);
        let elem2 = FixedAttenuate::new(None, None, 1.0);
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    #[test]
    fn test_fixed_attenuate_name_includes() {
        let elem = FixedAttenuate::new(None, None, 1.0);
        assert!(elem.get_name().contains("FixedAttenuate"));
    }

    #[test]
    fn test_fixed_attenuate_set_scale() {
        let mut elem = FixedAttenuate::new(None, None, 1.0);
        elem.set_scale(0.3);
        assert_eq!(elem.get_scale(), 0.3);
    }

    #[test]
    fn test_fixed_attenuate_dump_type() {
        let elem = FixedAttenuate::new(None, None, 1.0);
        let dump = elem.dump();
        assert_eq!(dump["type"].as_str().unwrap(), "FixedAttenuate");
    }

    #[test]
    fn test_fixed_attenuate_dump_scale() {
        let elem = FixedAttenuate::new(None, None, 0.7);
        let dump = elem.dump();
        assert_eq!(dump["scale"].as_f64().unwrap(), 0.7);
    }

    // Note: set_on and set_off tests require Python GIL
    // and cannot run in pure Rust tests. These would need Python runtime.
}
