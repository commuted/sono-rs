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
#[derive(Clone)]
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
            
            // Zero-crossing detection with epsilon
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        self.sample_val = self.scale * self.phase.sin();
        self.phase += self.phase_increment;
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
            
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        self.sample_val = self.scale * (2.0 / PI) * self.phase.sin().asin();
        self.phase += self.phase_increment;
        self.sample_val
    }

    fn set_phase(&mut self, phase: f64) {
        self.phase = phase;
    }

    fn set_init_phase(&mut self, phase: f64) {
        self.init_phase = phase;
        self.phase = phase;
    }

    fn get_phase(&self) -> f64 {
        self.phase
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn get_frequency(&self) -> f64 {
        self.frequency
    }

    fn set_frequency(&mut self, frequency: f64) -> PyResult<()> {
        if frequency <= 0.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Frequency must be positive",
            ));
        }
        self.frequency = frequency;
        self.phase_increment = (frequency / self.sample_rate as f64) * 2.0 * PI;
        Ok(())
    }

    fn get_sample_rate(&self) -> i32 {
        self.sample_rate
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

    fn get_scale(&self) -> f64 {
        self.scale
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_type(&self) -> &'static str {
        "SoundElement"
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

    fn set_frequency_to_midi_note(&mut self, midi_key_no: i32) -> f64 {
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

/// Multiply two audio elements (ring modulation)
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

    fn get_type(&self) -> &'static str {
        "MultiplyElements"
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

/// Sum two audio elements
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

    fn get_type(&self) -> &'static str {
        "SumElements"
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

/// Mix two audio elements using audio mixing formula: Z = A + B - A*B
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

    fn get_type(&self) -> &'static str {
        "MixElements"
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

/// Exponential decay envelope (pluck)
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

    fn get_type(&self) -> &'static str {
        "Pluck"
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

    fn get_type(&self) -> &'static str {
        "FixedAttenuate"
    }

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sound_element_creation() {
        let se = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(se.get_frequency(), 440.0);
        assert_eq!(se.get_sample_rate(), 44100);
        assert_eq!(se.get_scale(), 1.0);
    }

    #[test]
    fn test_sound_element_sample_generation() {
        let mut se = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        se.set_on();
        let sample = se.sample();
        assert!(sample >= -1.0 && sample <= 1.0);
    }

    #[test]
    fn test_midi_note_conversion() {
        let freq = SoundElement::midi_note(69, 12);
        assert!((freq - 440.0).abs() < 0.001);
    }

    #[test]
    fn test_frequency_validation() {
        let result = SoundElement::new(-1.0, 44100, None, 0.0, 1.0);
        assert!(result.is_err());
    }
}
