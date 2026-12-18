//! Additional oscillator types for audio synthesis
//!
//! This module provides specialized oscillators beyond the basic sine wave:
//! - SawtoothElement: Rich in harmonics, ideal for brass/strings
//! - SquareElement: Odd harmonics only, hollow sound with PWM support
//! - WhiteNoiseElement: Random noise for percussion and effects

use pyo3::prelude::*;
use std::f64::consts::PI;
use rand::Rng;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// Sawtooth wave oscillator - rich in harmonics
#[pyclass]
#[derive(Clone)]
pub struct SawtoothElement {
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
impl SawtoothElement {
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

        let name = name.unwrap_or_else(|| format!("SawtoothElement_{}", rand::random::<u64>()));
        let phase_increment = (frequency / sample_rate as f64) * 2.0 * PI;

        Ok(SawtoothElement {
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
            // Sawtooth: 2 * (phase / (2π)) - 1
            let normalized_phase = (self.phase % (2.0 * PI)) / (2.0 * PI);
            self.sample_val = self.scale * (2.0 * normalized_phase - 1.0);
            self.phase += self.phase_increment;
            
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        let normalized_phase = (self.phase % (2.0 * PI)) / (2.0 * PI);
        self.sample_val = self.scale * (2.0 * normalized_phase - 1.0);
        self.phase += self.phase_increment;
        self.sample_val
    }

    fn sample_pluck(&mut self) -> f64 {
        self.sample()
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

    fn get_type(&self) -> &'static str {
        "SawtoothElement"
    }
}

impl SawtoothElement {
    // Public Rust API (non-Python)
    pub fn new_rust(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> Result<Self, String> {
        if frequency <= 0.0 {
            return Err("Frequency must be positive".to_string());
        }
        if sample_rate <= 0 {
            return Err("Sample rate must be positive".to_string());
        }

        let name = name.unwrap_or_else(|| format!("SawtoothElement_{}", rand::random::<u64>()));
        let phase_increment = (frequency / sample_rate as f64) * 2.0 * PI;

        Ok(SawtoothElement {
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
    
    pub fn get_type_rust(&self) -> &'static str {
        self.get_type()
    }
    
    pub fn get_name_rust(&self) -> String {
        self.get_name()
    }
    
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
}

/// Square wave oscillator with PWM support
#[pyclass]
#[derive(Clone)]
pub struct SquareElement {
    frequency: f64,
    sample_rate: i32,
    duty_cycle: f64,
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
impl SquareElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, duty_cycle=0.5, name=None, phase=0.0, scale=1.0))]
    fn new(
        frequency: f64,
        sample_rate: i32,
        duty_cycle: f64,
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
        if duty_cycle <= 0.0 || duty_cycle >= 1.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Duty cycle must be between 0.0 and 1.0",
            ));
        }

        let name = name.unwrap_or_else(|| format!("SquareElement_{}", rand::random::<u64>()));
        let phase_increment = (frequency / sample_rate as f64) * 2.0 * PI;

        Ok(SquareElement {
            frequency,
            sample_rate,
            duty_cycle,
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
            let normalized_phase = (self.phase % (2.0 * PI)) / (2.0 * PI);
            self.sample_val = self.scale * if normalized_phase < self.duty_cycle { 1.0 } else { -1.0 };
            self.phase += self.phase_increment;
            
            if self.sample_val.abs() < 1e-10 || (self.last_sample * self.sample_val) < 0.0 {
                self.settled_off = true;
                return 0.0;
            }
            return self.sample_val;
        }
        
        let normalized_phase = (self.phase % (2.0 * PI)) / (2.0 * PI);
        self.sample_val = self.scale * if normalized_phase < self.duty_cycle { 1.0 } else { -1.0 };
        self.phase += self.phase_increment;
        self.sample_val
    }

    fn sample_pluck(&mut self) -> f64 {
        self.sample()
    }

    fn set_duty_cycle(&mut self, duty_cycle: f64) -> PyResult<()> {
        if duty_cycle <= 0.0 || duty_cycle >= 1.0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Duty cycle must be between 0.0 and 1.0",
            ));
        }
        self.duty_cycle = duty_cycle;
        Ok(())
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

    fn get_type(&self) -> &'static str {
        "SquareElement"
    }
}

impl SquareElement {
    // Public Rust API (non-Python)
    pub fn new_rust(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
        duty_cycle: f64,
    ) -> Result<Self, String> {
        if frequency <= 0.0 {
            return Err("Frequency must be positive".to_string());
        }
        if sample_rate <= 0 {
            return Err("Sample rate must be positive".to_string());
        }
        if duty_cycle < 0.0 || duty_cycle > 1.0 {
            return Err("Duty cycle must be between 0.0 and 1.0".to_string());
        }

        let name = name.unwrap_or_else(|| format!("SquareElement_{}", rand::random::<u64>()));
        let phase_increment = (frequency / sample_rate as f64) * 2.0 * PI;

        Ok(SquareElement {
            frequency,
            sample_rate,
            duty_cycle,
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
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        self.sample()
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
    
    pub fn get_name_rust(&self) -> String {
        self.get_name()
    }
    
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
    
    pub fn get_duty_cycle(&self) -> f64 {
        self.duty_cycle
    }
    
    pub fn set_duty_cycle_rust(&mut self, duty_cycle: f64) {
        self.duty_cycle = duty_cycle;
    }
}

/// White noise generator
#[pyclass]
pub struct WhiteNoiseElement {
    sample_rate: i32,
    name: String,
    scale: f64,
    seed: Option<u64>,
    on: bool,
    rng: StdRng,
}

#[pymethods]
impl WhiteNoiseElement {
    #[new]
    #[pyo3(signature = (sample_rate=44100, name=None, scale=1.0, seed=None))]
    fn new(
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
        seed: Option<u64>,
    ) -> PyResult<Self> {
        if sample_rate <= 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Sample rate must be positive",
            ));
        }

        let name = name.unwrap_or_else(|| format!("WhiteNoiseElement_{}", rand::random::<u64>()));
        let rng = if let Some(s) = seed {
            StdRng::seed_from_u64(s)
        } else {
            StdRng::from_entropy()
        };

        Ok(WhiteNoiseElement {
            sample_rate,
            name,
            scale,
            seed,
            on: false,
            rng,
        })
    }

    fn set_on(&mut self) {
        self.on = true;
        // Reset RNG if seed is set
        if let Some(s) = self.seed {
            self.rng = StdRng::seed_from_u64(s);
        }
    }

    fn set_off(&mut self) {
        self.on = false;
    }

    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        self.scale * (self.rng.gen::<f64>() * 2.0 - 1.0)
    }

    fn sample_pluck(&mut self) -> f64 {
        self.sample()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        if sample_rate <= 0 {
            return Err(pyo3::exceptions::PyValueError::new_err(
                "Sample rate must be positive",
            ));
        }
        self.sample_rate = sample_rate;
        Ok(())
    }

    fn get_type(&self) -> &'static str {
        "WhiteNoiseElement"
    }

    fn get_seed(&self) -> Option<u64> {
        self.seed
    }

    fn set_seed(&mut self, seed: Option<u64>) {
        self.seed = seed;
        self.rng = if let Some(s) = seed {
            StdRng::seed_from_u64(s)
        } else {
            StdRng::from_entropy()
        };
    }
}

impl WhiteNoiseElement {
    // Public Rust API (non-Python)
    pub fn new_rust(
        name: Option<String>,
        scale: f64,
        seed: Option<u64>,
    ) -> Result<Self, String> {
        let sample_rate = 44100; // Default sample rate
        let name = name.unwrap_or_else(|| format!("WhiteNoiseElement_{}", rand::random::<u64>()));
        let rng = if let Some(s) = seed {
            StdRng::seed_from_u64(s)
        } else {
            StdRng::from_entropy()
        };

        Ok(WhiteNoiseElement {
            sample_rate,
            name,
            scale,
            seed,
            on: false,
            rng,
        })
    }
    
    pub fn set_on_rust(&mut self) {
        self.set_on();
    }
    
    pub fn sample_rust(&mut self) -> f64 {
        self.sample()
    }
    
    pub fn set_scale_rust(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }
    
    pub fn get_scale(&self) -> f64 {
        self.scale
    }
    
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
    
    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }
    
    pub fn set_off_rust(&mut self) {
        self.set_off();
    }
    
    pub fn is_on(&self) -> bool {
        self.on
    }
    
    pub fn get_type_rust(&self) -> &'static str {
        self.get_type()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_sawtooth_creation() {
        let saw = SawtoothElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(saw.get_frequency(), 440.0);
        assert_eq!(saw.get_type(), "SawtoothElement");
    }

    #[test]
    fn test_sawtooth_sample_range() {
        let mut saw = SawtoothElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
        saw.set_on();
        for _ in 0..1000 {
            let sample = saw.sample();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }

    #[test]
    fn test_square_creation() {
        let sq = SquareElement::new(440.0, 44100, 0.5, None, 0.0, 1.0).unwrap();
        assert_eq!(sq.get_frequency(), 440.0);
        assert_eq!(sq.get_duty_cycle(), 0.5);
        assert_eq!(sq.get_type(), "SquareElement");
    }

    #[test]
    fn test_square_pwm() {
        let mut sq = SquareElement::new(440.0, 44100, 0.3, None, 0.0, 1.0).unwrap();
        sq.set_duty_cycle(0.7).unwrap();
        assert_eq!(sq.get_duty_cycle(), 0.7);
    }

    #[test]
    fn test_white_noise_creation() {
        let noise = WhiteNoiseElement::new(44100, None, 1.0, Some(42)).unwrap();
        assert_eq!(noise.get_sample_rate(), 44100);
        assert_eq!(noise.get_seed(), Some(42));
        assert_eq!(noise.get_type(), "WhiteNoiseElement");
    }

    #[test]
    fn test_white_noise_reproducibility() {
        let mut noise1 = WhiteNoiseElement::new(44100, None, 1.0, Some(42)).unwrap();
        let mut noise2 = WhiteNoiseElement::new(44100, None, 1.0, Some(42)).unwrap();
        
        noise1.set_on();
        noise2.set_on();
        
        for _ in 0..100 {
            assert_eq!(noise1.sample(), noise2.sample());
        }
    }

    #[test]
    fn test_invalid_duty_cycle() {
        let result = SquareElement::new(440.0, 44100, 1.5, None, 0.0, 1.0);
        assert!(result.is_err());
    }
}
