//! Additional oscillator types for audio synthesis
//!
//! This module provides specialized oscillators beyond the basic sine wave:
//! - SawtoothElement: Rich in harmonics, ideal for brass/strings
//! - SquareElement: Odd harmonics only, hollow sound with PWM support
//! - WhiteNoiseElement: Random noise for percussion and effects

use crate::elements::{check_sample_rate, oscillator_api, oscillator_result, OscillatorCore};
use crate::mt19937::PyRandom;
use crate::protocol::AudioElement;
use crate::pybridge::{py_element_methods, value_err};
use crate::value::{
    arg_f64, arg_i32, arg_int, flat_protocol, name_or_auto, named, run_commands, rust_api,
};
use pyo3::prelude::*;
use serde_json::{json, Value};
use std::f64::consts::PI;

/// Position within the current cycle, in [0, 1).
#[inline]
pub(crate) fn cycle_position(phase: f64) -> f64 {
    phase.rem_euclid(2.0 * PI) / (2.0 * PI)
}

/// Sawtooth wave oscillator - rich in harmonics
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct SawtoothElement {
    name: String,
    core: OscillatorCore,
}

rust_api!(SawtoothElement);
oscillator_api!(SawtoothElement);
py_element_methods!(SawtoothElement);

impl SawtoothElement {
    pub fn new(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> Result<Self, String> {
        Ok(SawtoothElement {
            core: OscillatorCore::new(frequency, sample_rate, phase, scale)?,
            name: name_or_auto(name, Self::TYPE),
        })
    }

    /// Alias of [`SawtoothElement::new`].
    pub fn new_rust(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> Result<Self, String> {
        Self::new(frequency, sample_rate, name, phase, scale)
    }
}

impl AudioElement for SawtoothElement {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        self.core.step(|phase| 2.0 * cycle_position(phase) - 1.0)
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        self.core.set_on();
    }

    fn set_off(&mut self) {
        self.core.on = false;
    }

    fn set_scale(&mut self, scale: f64) {
        self.core.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.core.scale
    }

    fn get_type(&self) -> String {
        Self::TYPE.to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn carrier_frequency(&self) -> Option<f64> {
        Some(self.core.frequency)
    }

    fn set_carrier_frequency(&mut self, frequency: f64) {
        let _ = self.core.set_frequency(frequency);
    }

    fn dump_value(&self) -> Value {
        self.core.dump(&self.name, Self::TYPE)
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            Ok(match cmd {
                "get_type" => Some(json!(Self::TYPE)),
                "get_name" => Some(json!(self.name)),
                "sample" => Some(json!(AudioElement::sample(self))),
                _ => oscillator_result(self.core.command(cmd, args))?,
            })
        })?;
        Ok(named(&name, results))
    }
}

#[pymethods]
impl SawtoothElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, name=None, phase=0.0, scale=1.0))]
    fn py_new(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> PyResult<Self> {
        Self::new(frequency, sample_rate, name, phase, scale).map_err(value_err)
    }
}

/// Square wave oscillator with PWM support
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct SquareElement {
    name: String,
    core: OscillatorCore,
    duty_cycle: f64,
}

rust_api!(SquareElement);
oscillator_api!(SquareElement);
py_element_methods!(SquareElement);

impl SquareElement {
    pub fn new(
        frequency: f64,
        sample_rate: i32,
        duty_cycle: f64,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> Result<Self, String> {
        let core = OscillatorCore::new(frequency, sample_rate, phase, scale)?;
        Self::check_duty_cycle(duty_cycle)?;
        Ok(SquareElement {
            core,
            duty_cycle,
            name: name_or_auto(name, Self::TYPE),
        })
    }

    /// Like [`SquareElement::new`], with the duty cycle last.
    pub fn new_rust(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
        duty_cycle: f64,
    ) -> Result<Self, String> {
        Self::new(frequency, sample_rate, duty_cycle, name, phase, scale)
    }

    fn check_duty_cycle(duty_cycle: f64) -> Result<(), String> {
        if duty_cycle > 0.0 && duty_cycle < 1.0 {
            Ok(())
        } else {
            Err("Duty cycle must be between 0.0 and 1.0".to_string())
        }
    }

    pub fn get_duty_cycle(&self) -> f64 {
        self.duty_cycle
    }

    /// Set the pulse width (PWM), between 0.0 and 1.0 exclusive.
    pub fn set_duty_cycle(&mut self, duty_cycle: f64) -> Result<(), String> {
        Self::check_duty_cycle(duty_cycle)?;
        self.duty_cycle = duty_cycle;
        Ok(())
    }

    /// Alias of [`SquareElement::set_duty_cycle`].
    pub fn set_duty_cycle_rust(&mut self, duty_cycle: f64) -> Result<(), String> {
        self.set_duty_cycle(duty_cycle)
    }
}

impl AudioElement for SquareElement {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        let duty = self.duty_cycle;
        self.core.step(|phase| {
            if cycle_position(phase) < duty {
                1.0
            } else {
                -1.0
            }
        })
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        self.core.set_on();
    }

    fn set_off(&mut self) {
        self.core.on = false;
    }

    fn set_scale(&mut self, scale: f64) {
        self.core.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.core.scale
    }

    fn get_type(&self) -> String {
        Self::TYPE.to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn carrier_frequency(&self) -> Option<f64> {
        Some(self.core.frequency)
    }

    fn set_carrier_frequency(&mut self, frequency: f64) {
        let _ = self.core.set_frequency(frequency);
    }

    fn dump_value(&self) -> Value {
        let mut dump = self.core.dump(&self.name, Self::TYPE);
        dump["get_duty_cycle"] = json!(self.duty_cycle);
        dump
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            Ok(match cmd {
                "get_type" => Some(json!(Self::TYPE)),
                "get_name" => Some(json!(self.name)),
                "sample" => Some(json!(AudioElement::sample(self))),
                "get_duty_cycle" => Some(json!(self.duty_cycle)),
                "set_duty_cycle" => {
                    self.set_duty_cycle(arg_f64(args, 0)?)?;
                    None
                }
                _ => oscillator_result(self.core.command(cmd, args))?,
            })
        })?;
        Ok(named(&name, results))
    }
}

#[pymethods]
impl SquareElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, duty_cycle=0.5, name=None, phase=0.0, scale=1.0))]
    fn py_new(
        frequency: f64,
        sample_rate: i32,
        duty_cycle: f64,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> PyResult<Self> {
        Self::new(frequency, sample_rate, duty_cycle, name, phase, scale).map_err(value_err)
    }

    #[pyo3(name = "get_duty_cycle")]
    fn py_get_duty_cycle(&self) -> f64 {
        self.duty_cycle
    }

    #[pyo3(name = "set_duty_cycle")]
    fn py_set_duty_cycle(&mut self, duty_cycle: f64) -> PyResult<()> {
        self.set_duty_cycle(duty_cycle).map_err(value_err)
    }
}

/// White noise generator
///
/// With a seed, the output is the same sequence sono produces for that seed.
#[pyclass(subclass, module = "sonor")]
#[derive(Clone)]
pub struct WhiteNoiseElement {
    sample_rate: i32,
    name: String,
    scale: f64,
    seed: Option<i64>,
    on: bool,
    rng: PyRandom,
}

rust_api!(WhiteNoiseElement);
py_element_methods!(WhiteNoiseElement);

impl WhiteNoiseElement {
    pub fn new(
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
        seed: Option<i64>,
    ) -> Result<Self, String> {
        check_sample_rate(sample_rate)?;
        Ok(WhiteNoiseElement {
            sample_rate,
            name: name_or_auto(name, Self::TYPE),
            scale,
            seed,
            on: false,
            rng: Self::make_rng(seed),
        })
    }

    /// Create a generator at the default sample rate of 44100 Hz.
    pub fn new_rust(name: Option<String>, scale: f64, seed: Option<i64>) -> Result<Self, String> {
        Self::new(44100, name, scale, seed)
    }

    fn make_rng(seed: Option<i64>) -> PyRandom {
        PyRandom::new(seed.map_or_else(rand::random::<u64>, i64::unsigned_abs))
    }

    pub fn get_seed(&self) -> Option<i64> {
        self.seed
    }

    /// Set the random seed and restart the generator.
    pub fn set_seed(&mut self, seed: Option<i64>) {
        self.seed = seed;
        self.rng = Self::make_rng(seed);
    }

    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    pub fn set_sample_rate(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        Ok(())
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl AudioElement for WhiteNoiseElement {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        self.scale * (self.rng.random() * 2.0 - 1.0)
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        self.on = true;
        if self.seed.is_some() {
            self.rng = Self::make_rng(self.seed);
        }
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
        Self::TYPE.to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn dump_value(&self) -> Value {
        json!({
            "get_name": self.name,
            "get_type": Self::TYPE,
            "get_sample_rate": self.sample_rate,
            "get_scale": self.scale,
            "get_seed": self.seed,
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                "get_seed" => return Ok(Some(json!(self.seed))),
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "set_sample_rate" => self.set_sample_rate(arg_i32(args, 0)?)?,
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "set_seed" => {
                    let random = matches!(args.get(0), Some(Value::Null));
                    self.set_seed(if random {
                        None
                    } else {
                        Some(arg_int(args, 0)?)
                    });
                }
                _ => {}
            }
            Ok(None)
        })?;
        Ok(named(&name, results))
    }
}

#[pymethods]
impl WhiteNoiseElement {
    #[new]
    #[pyo3(signature = (sample_rate=44100, name=None, scale=1.0, seed=None))]
    fn py_new(
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
        seed: Option<i64>,
    ) -> PyResult<Self> {
        Self::new(sample_rate, name, scale, seed).map_err(value_err)
    }

    #[pyo3(name = "get_seed")]
    fn py_get_seed(&self) -> Option<i64> {
        self.seed
    }

    #[pyo3(name = "set_seed", signature = (seed))]
    fn py_set_seed(&mut self, seed: Option<i64>) {
        self.set_seed(seed);
    }

    #[pyo3(name = "get_sample_rate")]
    fn py_get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    #[pyo3(name = "set_sample_rate")]
    fn py_set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.set_sample_rate(sample_rate).map_err(value_err)
    }

    #[getter(_on)]
    fn py_on_attr(&self) -> bool {
        self.on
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
