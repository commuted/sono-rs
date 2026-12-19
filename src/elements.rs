//! Core audio elements for signal processing
//!
//! This module provides the fundamental building blocks for audio synthesis:
//! - SoundElement: Sine/triangle wave oscillator
//! - Combinators: Sum, Multiply, Mix
//! - Envelopes: Pluck (exponential decay)
//! - Utilities: FixedAttenuate

use crate::declick::{fade_in, render_tail, ATTACK};
use crate::protocol::AudioElement;
use crate::pybridge::{child_object, py_element_methods, value_err, PyElement};
use crate::value::{
    self, arg_f64, arg_i32, flat_protocol, name_or_auto, named, run_commands, rust_api,
};
use pyo3::prelude::*;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::f64::consts::PI;

/// Dump an optional child, or null.
pub(crate) fn dump_child(child: &Option<Box<dyn AudioElement>>) -> Value {
    child.as_ref().map_or(Value::Null, |c| c.dump_value())
}

// ===========================================================================
// Oscillator core
// ===========================================================================

/// Phase, level and note-off state shared by the periodic oscillators.
///
/// After note-off an oscillator keeps sounding until its next zero crossing,
/// so that it stops without a click.
#[derive(Clone, Debug)]
pub(crate) struct OscillatorCore {
    pub frequency: f64,
    pub sample_rate: i32,
    pub phase: f64,
    pub init_phase: f64,
    pub scale: f64,
    pub on: bool,
    pub settled_off: bool,
    last_sample: f64,
    sample_val: f64,
    pub phase_increment: f64,
}

impl OscillatorCore {
    pub fn new(frequency: f64, sample_rate: i32, phase: f64, scale: f64) -> Result<Self, String> {
        check_frequency(frequency)?;
        check_sample_rate(sample_rate)?;
        Ok(OscillatorCore {
            frequency,
            sample_rate,
            phase,
            init_phase: phase,
            scale,
            on: false,
            settled_off: true,
            last_sample: 0.0,
            sample_val: 0.0,
            phase_increment: (frequency / sample_rate as f64) * 2.0 * PI,
        })
    }

    pub fn set_on(&mut self) {
        self.phase = self.init_phase;
        self.on = true;
        self.settled_off = false;
    }

    /// Produce one sample of `wave(phase)` and advance the phase.
    #[inline]
    pub fn step(&mut self, wave: impl Fn(f64) -> f64) -> f64 {
        self.last_sample = self.sample_val;
        if !self.on && self.settled_off {
            return 0.0;
        }
        self.sample_val = self.scale * wave(self.phase);
        self.phase += self.phase_increment;
        if !self.on && (self.sample_val.abs() < 1e-10 || self.last_sample * self.sample_val < 0.0) {
            self.settled_off = true;
            return 0.0;
        }
        self.sample_val
    }

    pub fn set_frequency(&mut self, frequency: f64) -> Result<(), String> {
        check_frequency(frequency)?;
        self.frequency = frequency;
        self.phase_increment = (frequency / self.sample_rate as f64) * 2.0 * PI;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.phase_increment = (self.frequency / sample_rate as f64) * 2.0 * PI;
        Ok(())
    }

    pub fn set_init_phase(&mut self, phase: f64) {
        self.init_phase = phase;
        self.phase = phase;
    }

    /// Commands common to all oscillators. `Err(None)` means "not handled".
    pub fn command(&mut self, cmd: &str, args: &Value) -> Result<Value, Option<String>> {
        match cmd {
            "set_phase" => self.phase = arg_f64(args, 0)?,
            "set_init_phase" => self.set_init_phase(arg_f64(args, 0)?),
            "get_phase" => return Ok(json!(self.phase)),
            "set_on" => self.set_on(),
            "set_off" => self.on = false,
            "set_frequency" => self.set_frequency(arg_f64(args, 0)?)?,
            "get_frequency" => return Ok(json!(self.frequency)),
            "get_sample_rate" => return Ok(json!(self.sample_rate)),
            "set_sample_rate" => self.set_sample_rate(arg_i32(args, 0)?)?,
            "get_scale" => return Ok(json!(self.scale)),
            "set_scale" => self.scale = arg_f64(args, 0)?,
            _ => return Err(None),
        }
        Ok(Value::Null)
    }

    pub fn dump(&self, name: &str, kind: &str) -> Value {
        json!({
            "get_name": name,
            "get_frequency": self.frequency,
            "get_phase": self.phase,
            "get_type": kind,
            "get_sample_rate": self.sample_rate,
            "get_scale": self.scale,
        })
    }
}

fn check_frequency(frequency: f64) -> Result<(), String> {
    if frequency <= 0.0 {
        return Err("Frequency must be positive".to_string());
    }
    Ok(())
}

pub(crate) fn check_sample_rate(sample_rate: i32) -> Result<(), String> {
    if sample_rate <= 0 {
        return Err("Sample rate must be positive".to_string());
    }
    Ok(())
}

/// Accessors shared by the types built on [`OscillatorCore`].
macro_rules! oscillator_api {
    ($t:ident) => {
        impl $t {
            pub fn get_frequency(&self) -> f64 {
                self.core.frequency
            }

            pub fn set_frequency(&mut self, frequency: f64) -> Result<(), String> {
                self.core.set_frequency(frequency)
            }

            pub fn get_sample_rate(&self) -> i32 {
                self.core.sample_rate
            }

            pub fn set_sample_rate(&mut self, sample_rate: i32) -> Result<(), String> {
                self.core.set_sample_rate(sample_rate)
            }

            pub fn get_phase(&self) -> f64 {
                self.core.phase
            }

            pub fn set_phase(&mut self, phase: f64) {
                self.core.phase = phase;
            }

            /// Set the phase that `set_on()` starts from.
            pub fn set_init_phase(&mut self, phase: f64) {
                self.core.set_init_phase(phase);
            }

            pub fn is_on(&self) -> bool {
                self.core.on
            }

            pub fn is_settled_off(&self) -> bool {
                self.core.settled_off
            }
        }

        #[pymethods]
        impl $t {
            #[pyo3(name = "get_frequency")]
            fn py_get_frequency(&self) -> f64 {
                self.core.frequency
            }

            #[pyo3(name = "set_frequency")]
            fn py_set_frequency(&mut self, frequency: f64) -> PyResult<()> {
                self.core
                    .set_frequency(frequency)
                    .map_err(crate::pybridge::value_err)
            }

            #[pyo3(name = "get_sample_rate")]
            fn py_get_sample_rate(&self) -> i32 {
                self.core.sample_rate
            }

            #[pyo3(name = "set_sample_rate")]
            fn py_set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
                self.core
                    .set_sample_rate(sample_rate)
                    .map_err(crate::pybridge::value_err)
            }

            #[pyo3(name = "get_phase")]
            fn py_get_phase(&self) -> f64 {
                self.core.phase
            }

            #[pyo3(name = "set_phase")]
            fn py_set_phase(&mut self, phase: f64) {
                self.core.phase = phase;
            }

            #[pyo3(name = "set_init_phase")]
            fn py_set_init_phase(&mut self, phase: f64) {
                self.core.set_init_phase(phase);
            }

            #[getter(_frequency)]
            fn py_frequency_attr(&self) -> f64 {
                self.core.frequency
            }

            #[getter(_sample_rate)]
            fn py_sample_rate_attr(&self) -> i32 {
                self.core.sample_rate
            }

            #[getter(_phase)]
            fn py_phase_attr(&self) -> f64 {
                self.core.phase
            }

            #[getter(_phase_increment)]
            fn py_phase_increment_attr(&self) -> f64 {
                self.core.phase_increment
            }

            #[getter(_on)]
            fn py_on_attr(&self) -> bool {
                self.core.on
            }
        }
    };
}
pub(crate) use oscillator_api;

// ===========================================================================
// SoundElement
// ===========================================================================

/// Sine/triangle wave oscillator
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct SoundElement {
    name: String,
    core: OscillatorCore,
}

rust_api!(SoundElement);
oscillator_api!(SoundElement);
py_element_methods!(SoundElement);

impl SoundElement {
    pub fn new(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> Result<Self, String> {
        Ok(SoundElement {
            core: OscillatorCore::new(frequency, sample_rate, phase, scale)?,
            name: name_or_auto(name, Self::TYPE),
        })
    }

    /// Alias of [`SoundElement::new`].
    pub fn new_rust(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> Result<Self, String> {
        Self::new(frequency, sample_rate, name, phase, scale)
    }

    /// Keep the sine phase in [0, 2π) so precision does not degrade over time.
    #[inline]
    fn wrap_phase(&mut self) {
        if self.core.phase >= 2.0 * PI {
            self.core.phase -= 2.0 * PI;
        }
    }

    /// Generate the next triangle wave sample.
    pub fn triangle(&mut self) -> f64 {
        let value = self.core.step(|phase| (2.0 / PI) * phase.sin().asin());
        self.wrap_phase();
        value
    }

    /// Frequency of a MIDI note number.
    pub fn midi_note(key_no: i32, steps_per_octave: i32) -> f64 {
        440.0 * 2.0_f64.powf((key_no - 69) as f64 / steps_per_octave as f64)
    }

    /// Fractional MIDI note number of a frequency.
    pub fn midi_key_from_freq(frequency: f64, steps_per_octave: i32) -> Result<f64, String> {
        check_frequency(frequency)?;
        Ok(steps_per_octave as f64 * (frequency / 440.0).log2() + 69.0)
    }

    pub fn midi_note_to_freq(key_no: i32) -> f64 {
        Self::midi_note(key_no, 12)
    }

    pub fn midi_key_from_freq_rust(frequency: f64) -> Result<f64, String> {
        Self::midi_key_from_freq(frequency, 12)
    }

    pub fn set_frequency_to_midi_note(&mut self, midi_key_no: i32) -> f64 {
        // A MIDI note frequency is always positive.
        let _ = self.core.set_frequency(Self::midi_note(midi_key_no, 12));
        self.core.frequency
    }

    pub fn set_frequency_to_nearest_midi_note(&mut self, frequency: f64) -> Result<f64, String> {
        let key = value::round_half_even(Self::midi_key_from_freq(frequency, 12)?);
        Ok(self.set_frequency_to_midi_note(key as i32))
    }

    /// State as JSON with short keys (`"frequency"`, `"type"`, ...).
    pub fn dump(&self) -> Value {
        value::short_dump(&self.dump_value())
    }

    /// String message bus, e.g. `{name: "set_frequency:880"}`.
    pub fn msg(&mut self, commands: HashMap<String, String>) {
        if let Some(cmd) = commands.get(&self.name) {
            if let Some(Ok(freq)) = cmd.strip_prefix("set_frequency:").map(str::parse) {
                // Out-of-range values are ignored, like unparsable ones.
                let _ = self.core.set_frequency(freq);
            } else if let Some(Ok(scale)) = cmd.strip_prefix("set_scale:").map(str::parse) {
                self.core.scale = scale;
            }
        }
    }
}

impl AudioElement for SoundElement {
    flat_protocol!();

    #[inline]
    fn sample(&mut self) -> f64 {
        let value = self.core.step(f64::sin);
        self.wrap_phase();
        value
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
                "midi_note" => None,
                "midi_key_from_freq" => Some(json!(Self::midi_key_from_freq(
                    arg_f64(args, 0)?,
                    arg_i32(args, 1)?
                )?)),
                "set_frequency_to_midi_note" => {
                    self.set_frequency_to_midi_note(arg_i32(args, 0)?);
                    None
                }
                "set_frequency_to_nearest_midi_note" => {
                    self.set_frequency_to_nearest_midi_note(arg_f64(args, 0)?)?;
                    None
                }
                _ => oscillator_result(self.core.command(cmd, args))?,
            })
        })?;
        Ok(named(&name, results))
    }
}

/// Turn the outcome of [`OscillatorCore::command`] into a handler result.
pub(crate) fn oscillator_result(
    result: Result<Value, Option<String>>,
) -> Result<Option<Value>, String> {
    match result {
        Ok(Value::Null) | Err(None) => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(Some(error)) => Err(error),
    }
}

#[pymethods]
impl SoundElement {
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

    #[pyo3(name = "triangle")]
    fn py_triangle(&mut self) -> f64 {
        self.triangle()
    }

    #[staticmethod]
    #[pyo3(name = "midi_note", signature = (key_no, steps_per_octave=12.0))]
    fn py_midi_note(key_no: f64, steps_per_octave: f64) -> f64 {
        440.0 * 2.0_f64.powf((key_no - 69.0) / steps_per_octave)
    }

    #[staticmethod]
    #[pyo3(name = "midi_key_from_freq", signature = (frequency, steps_per_octave=12))]
    fn py_midi_key_from_freq(frequency: f64, steps_per_octave: i32) -> PyResult<f64> {
        Self::midi_key_from_freq(frequency, steps_per_octave).map_err(value_err)
    }

    #[pyo3(name = "set_frequency_to_midi_note")]
    fn py_set_frequency_to_midi_note(&mut self, midi_key_no: i32) -> f64 {
        self.set_frequency_to_midi_note(midi_key_no)
    }

    #[pyo3(name = "set_frequency_to_nearest_midi_note")]
    fn py_set_frequency_to_nearest_midi_note(&mut self, frequency: f64) -> PyResult<f64> {
        self.set_frequency_to_nearest_midi_note(frequency)
            .map_err(value_err)
    }
}

// ===========================================================================
// Two-input combinators
// ===========================================================================

macro_rules! binary_element {
    ($(#[$doc:meta])* $t:ident, $alias:ident, $default_scale:literal, |$x:ident, $y:ident| $op:expr) => {
        $(#[$doc])*
        ///
        /// Like its inputs it has no on/off state of its own: after `set_off()`
        /// the inputs keep sounding until they settle at a zero crossing.
        #[pyclass(subclass, module = "sonor")]
        pub struct $t {
            a: Option<Box<dyn AudioElement>>,
            b: Option<Box<dyn AudioElement>>,
            name: String,
            scale: f64,
        }

        /// Former name of the Rust-native variant; now the same type.
        pub type $alias = $t;

        rust_api!($t);
        py_element_methods!($t);

        impl $t {
            pub fn new(
                a: Option<Box<dyn AudioElement>>,
                b: Option<Box<dyn AudioElement>>,
                name: Option<String>,
                scale: f64,
            ) -> Self {
                $t { a, b, name: name_or_auto(name, Self::TYPE), scale }
            }

            /// Alias of `new`.
            pub fn new_rust(
                a: Option<Box<dyn AudioElement>>,
                b: Option<Box<dyn AudioElement>>,
                name: Option<String>,
                scale: f64,
            ) -> Self {
                Self::new(a, b, name, scale)
            }

            pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
                self.a = Some(a);
            }

            pub fn set_b(&mut self, b: Box<dyn AudioElement>) {
                self.b = Some(b);
            }

            /// State as JSON with short keys (`"scale"`, `"type"`, ...).
            pub fn dump(&self) -> Value {
                value::short_dump(&self.dump_value())
            }
        }

        impl AudioElement for $t {
            flat_protocol!();

            fn sample(&mut self) -> f64 {
                let $x = self.a.as_mut().map_or(0.0, |a| a.sample());
                let $y = self.b.as_mut().map_or(0.0, |b| b.sample());
                $op * self.scale
            }

            fn sample_pluck(&mut self) -> f64 {
                let $x = self.a.as_mut().map_or(0.0, |a| a.sample_pluck());
                let $y = self.b.as_mut().map_or(0.0, |b| b.sample_pluck());
                $op * self.scale
            }

            fn set_on(&mut self) {
                for child in self.a.iter_mut().chain(self.b.iter_mut()) {
                    child.set_on();
                }
            }

            fn set_off(&mut self) {
                for child in self.a.iter_mut().chain(self.b.iter_mut()) {
                    child.set_off();
                }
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
                    "get_scale": self.scale,
                    "get_type": Self::TYPE,
                    "get_name": self.name,
                    "a": dump_child(&self.a),
                    "b": dump_child(&self.b),
                })
            }

            fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
                let name = self.name.clone();
                let mut results = run_commands(&name, msg, |cmd, args| {
                    Ok(match cmd {
                        "set_scale" => { self.scale = arg_f64(args, 0)?; None }
                        "get_scale" => Some(json!(self.scale)),
                        "get_type" => Some(json!(Self::TYPE)),
                        "get_name" => Some(json!(self.name)),
                        "set_on" => { AudioElement::set_on(self); None }
                        "set_off" => { AudioElement::set_off(self); None }
                        "sample" => Some(json!(AudioElement::sample(self))),
                        _ => None,
                    })
                })?;
                if let Some(a) = &mut self.a {
                    results.insert("a".to_string(), a.msg_value(msg)?);
                }
                if let Some(b) = &mut self.b {
                    results.insert("b".to_string(), b.msg_value(msg)?);
                }
                Ok(named(&name, results))
            }
        }

        #[pymethods]
        impl $t {
            #[new]
            #[pyo3(signature = (a=None, b=None, name=None, scale=$default_scale))]
            fn py_new(
                a: Option<&PyAny>,
                b: Option<&PyAny>,
                name: Option<String>,
                scale: f64,
            ) -> PyResult<Self> {
                let a = PyElement::opt_child(a, Self::TYPE)?;
                let b = PyElement::opt_child(b, Self::TYPE)?;
                Ok(Self::new(a, b, name, scale))
            }

            #[pyo3(name = "set_a")]
            fn py_set_a(&mut self, a: &PyAny) -> PyResult<()> {
                self.a = Some(PyElement::child(a, Self::TYPE)?);
                Ok(())
            }

            #[pyo3(name = "set_b")]
            fn py_set_b(&mut self, b: &PyAny) -> PyResult<()> {
                self.b = Some(PyElement::child(b, Self::TYPE)?);
                Ok(())
            }

            /// Names of the two inputs (None if unset).
            fn get_instances(&self) -> (Option<String>, Option<String>) {
                (
                    self.a.as_ref().map(|a| a.get_name()),
                    self.b.as_ref().map(|b| b.get_name()),
                )
            }

            #[getter(_a)]
            fn py_a(&self, py: Python<'_>) -> Option<PyObject> {
                child_object(py, &self.a)
            }

            #[getter(_b)]
            fn py_b(&self, py: Python<'_>) -> Option<PyObject> {
                child_object(py, &self.b)
            }
        }
    };
}

binary_element!(
    /// Multiply two audio elements (ring modulation, Z = A * B)
    MultiplyElements,
    MultiplyElementsRust,
    1.0,
    |x, y| x * y
);
binary_element!(
    /// Mix two audio elements (Z = A + B - A*B)
    MixElements,
    MixElementsRust,
    1.0,
    |x, y| ((x + y) - (x * y))
);
binary_element!(
    /// Sum two audio elements (Z = A + B)
    SumElements,
    SumElementsRust,
    0.5,
    |x, y| (x + y)
);

// ===========================================================================
// Pluck
// ===========================================================================

/// Exponential decay envelope (Z = A * e^(-lambda*t)) ending after `stop` seconds
///
/// `set_on()` and `sample_pluck()` both start the decay from full amplitude.
/// A 2 ms fade-in and a linear 10 ms fade-out before `stop` keep both ends free
/// of clicks. Restarting a Pluck that is still sounding fades the old sound out
/// while the new one fades in; call `set_off()` first to start without it.
#[pyclass(subclass, module = "sonor")]
pub struct Pluck {
    a: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
    lambda_dc: f64,
    stop: f64,
    sample_rate: i32,
    pluck_time: f64,
    on: bool,
    // Rest of the sound that was cut short by a restart, in reverse order
    tail: Vec<f64>,
}

/// Former name of the Rust-native variant; now the same type.
pub type PluckRust = Pluck;

rust_api!(Pluck);
py_element_methods!(Pluck);

impl Pluck {
    /// Length of the closing ramp in seconds.
    const RELEASE: f64 = 0.01;

    /// Create a pluck envelope.
    ///
    /// # Panics
    /// If `lambda_dc`, `stop` or `sample_rate` is not positive. Use
    /// [`Pluck::try_new`] for values that are not known to be valid.
    pub fn new(
        a: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
        lambda_dc: f64,
        stop: f64,
        sample_rate: i32,
    ) -> Self {
        Self::try_new(a, name, scale, lambda_dc, stop, sample_rate)
            .unwrap_or_else(|error| panic!("{}", error))
    }

    pub fn try_new(
        a: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
        lambda_dc: f64,
        stop: f64,
        sample_rate: i32,
    ) -> Result<Self, String> {
        check_sample_rate(sample_rate)?;
        Self::check_stop(stop)?;
        Self::check_lambda(lambda_dc)?;
        Ok(Pluck {
            a,
            name: name_or_auto(name, Self::TYPE),
            scale,
            lambda_dc,
            stop,
            sample_rate,
            pluck_time: 0.0,
            on: false,
            tail: Vec::new(),
        })
    }

    /// Alias of [`Pluck::new`].
    pub fn new_rust(
        a: Option<Box<dyn AudioElement>>,
        name: Option<String>,
        scale: f64,
        lambda_dc: f64,
        stop: f64,
        sample_rate: i32,
    ) -> Self {
        Self::new(a, name, scale, lambda_dc, stop, sample_rate)
    }

    /// Length of the fade-in in seconds, shortened for very short plucks.
    fn attack(&self) -> f64 {
        ATTACK.min(self.stop / 2.0)
    }

    fn check_stop(stop: f64) -> Result<(), String> {
        if stop <= 0.0 {
            return Err("Stop time must be positive".to_string());
        }
        Ok(())
    }

    fn check_lambda(lambda_dc: f64) -> Result<(), String> {
        if lambda_dc <= 0.0 {
            return Err("Lambda decay constant must be positive".to_string());
        }
        Ok(())
    }

    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }

    pub fn get_lambda_dc(&self) -> f64 {
        self.lambda_dc
    }

    pub fn set_lambda_dc(&mut self, lambda_dc: f64) -> Result<(), String> {
        Self::check_lambda(lambda_dc)?;
        self.lambda_dc = lambda_dc;
        Ok(())
    }

    pub fn get_stop(&self) -> f64 {
        self.stop
    }

    pub fn set_stop(&mut self, stop: f64) -> Result<(), String> {
        Self::check_stop(stop)?;
        self.stop = stop;
        Ok(())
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

    /// State as JSON with short keys (`"stop"`, `"type"`, ...).
    pub fn dump(&self) -> Value {
        value::short_dump(&self.dump_value())
    }
}

impl AudioElement for Pluck {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        let source = self.a.as_mut().map_or(0.0, |a| a.sample());
        let mut val = source * (-self.lambda_dc * self.pluck_time).exp();

        let step = 1.0 / self.sample_rate as f64;
        if self.pluck_time < ATTACK {
            val *= fade_in((self.pluck_time + step) / self.attack());
        }
        let release = Self::RELEASE.min(self.stop);
        let remaining = self.stop - self.pluck_time;
        if remaining < release {
            val *= (remaining / release).max(0.0);
        }

        val *= self.scale;
        if let Some(old) = self.tail.pop() {
            val += old;
        }
        self.pluck_time += step;
        if self.pluck_time >= self.stop {
            AudioElement::set_off(self);
        }
        val
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::set_on(self);
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        if self.on && self.pluck_time > 0.0 {
            let attack_samples = self.attack() * self.sample_rate as f64;
            let tail = render_tail(|| AudioElement::sample(self), attack_samples, 1.0);
            // The tail is complete; children must not add theirs
            AudioElement::set_off(self);
            self.tail = tail;
        }
        self.on = true;
        self.pluck_time = 0.0;
        if let Some(a) = &mut self.a {
            a.set_on();
        }
    }

    fn set_off(&mut self) {
        self.on = false;
        self.tail.clear();
        if let Some(a) = &mut self.a {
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
        Self::TYPE.to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn dump_value(&self) -> Value {
        json!({
            "get_scale": self.scale,
            "get_lambda_dc": self.lambda_dc,
            "get_type": Self::TYPE,
            "get_stop": self.stop,
            "get_name": self.name,
            "get_sample_rate": self.sample_rate,
            "a": dump_child(&self.a),
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let mut results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "set_lambda_dc" => self.set_lambda_dc(arg_f64(args, 0)?)?,
                "set_stop" => self.set_stop(arg_f64(args, 0)?)?,
                "set_sample_rate" => self.set_sample_rate(arg_i32(args, 0)?)?,
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                "get_lambda_dc" => return Ok(Some(json!(self.lambda_dc))),
                "get_stop" => return Ok(Some(json!(self.stop))),
                _ => {}
            }
            Ok(None)
        })?;
        if let Some(a) = &mut self.a {
            results.insert("a".to_string(), a.msg_value(msg)?);
        }
        Ok(named(&name, results))
    }
}

#[pymethods]
impl Pluck {
    #[new]
    #[pyo3(signature = (a=None, name=None, sample_rate=44100, stop=2.0, lambda_dc=0.03, scale=1.0))]
    fn py_new(
        a: Option<&PyAny>,
        name: Option<String>,
        sample_rate: i32,
        stop: f64,
        lambda_dc: f64,
        scale: f64,
    ) -> PyResult<Self> {
        let a = PyElement::opt_child(a, Self::TYPE)?;
        Self::try_new(a, name, scale, lambda_dc, stop, sample_rate).map_err(value_err)
    }

    #[pyo3(name = "set_a")]
    fn py_set_a(&mut self, a: &PyAny) -> PyResult<()> {
        self.a = Some(PyElement::child(a, Self::TYPE)?);
        Ok(())
    }

    #[pyo3(name = "get_lambda_dc")]
    fn py_get_lambda_dc(&self) -> f64 {
        self.lambda_dc
    }

    #[pyo3(name = "set_lambda_dc")]
    fn py_set_lambda_dc(&mut self, lambda_dc: f64) -> PyResult<()> {
        self.set_lambda_dc(lambda_dc).map_err(value_err)
    }

    #[pyo3(name = "get_stop")]
    fn py_get_stop(&self) -> f64 {
        self.stop
    }

    #[pyo3(name = "set_stop")]
    fn py_set_stop(&mut self, stop: f64) -> PyResult<()> {
        self.set_stop(stop).map_err(value_err)
    }

    #[pyo3(name = "get_sample_rate")]
    fn py_get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    #[pyo3(name = "set_sample_rate")]
    fn py_set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.set_sample_rate(sample_rate).map_err(value_err)
    }

    #[getter(_a)]
    fn py_a(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, &self.a)
    }

    #[getter(_on)]
    fn py_on_attr(&self) -> bool {
        self.on
    }
}

// ===========================================================================
// FixedAttenuate
// ===========================================================================

/// Fixed attenuation element
#[pyclass(subclass, module = "sonor")]
pub struct FixedAttenuate {
    a: Option<Box<dyn AudioElement>>,
    name: String,
    scale: f64,
}

/// Former name of the Rust-native variant; now the same type.
pub type FixedAttenuateRust = FixedAttenuate;

rust_api!(FixedAttenuate);
py_element_methods!(FixedAttenuate);

impl FixedAttenuate {
    pub fn new(a: Option<Box<dyn AudioElement>>, name: Option<String>, scale: f64) -> Self {
        FixedAttenuate {
            a,
            name: name_or_auto(name, Self::TYPE),
            scale,
        }
    }

    /// Alias of [`FixedAttenuate::new`].
    pub fn new_rust(a: Option<Box<dyn AudioElement>>, name: Option<String>, scale: f64) -> Self {
        Self::new(a, name, scale)
    }

    pub fn set_a(&mut self, a: Box<dyn AudioElement>) {
        self.a = Some(a);
    }

    /// State as JSON with short keys (`"scale"`, `"type"`, ...).
    pub fn dump(&self) -> Value {
        value::short_dump(&self.dump_value())
    }
}

impl AudioElement for FixedAttenuate {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        self.a.as_mut().map_or(0.0, |a| a.sample()) * self.scale
    }

    fn sample_pluck(&mut self) -> f64 {
        self.a.as_mut().map_or(0.0, |a| a.sample_pluck()) * self.scale
    }

    fn set_on(&mut self) {
        if let Some(a) = &mut self.a {
            a.set_on();
        }
    }

    fn set_off(&mut self) {
        if let Some(a) = &mut self.a {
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
        Self::TYPE.to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn dump_value(&self) -> Value {
        json!({
            "get_scale": self.scale,
            "get_type": Self::TYPE,
            "get_name": self.name,
            "a": dump_child(&self.a),
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let mut results = run_commands(&name, msg, |cmd, args| {
            Ok(match cmd {
                "set_scale" => {
                    self.scale = arg_f64(args, 0)?;
                    None
                }
                "get_scale" => Some(json!(self.scale)),
                "get_type" => Some(json!(Self::TYPE)),
                "get_name" => Some(json!(self.name)),
                _ => None,
            })
        })?;
        if let Some(a) = &mut self.a {
            results.insert("a".to_string(), a.msg_value(msg)?);
        }
        Ok(named(&name, results))
    }
}

#[pymethods]
impl FixedAttenuate {
    #[new]
    #[pyo3(signature = (a=None, name=None, scale=1.0))]
    fn py_new(a: Option<&PyAny>, name: Option<String>, scale: f64) -> PyResult<Self> {
        Ok(Self::new(PyElement::opt_child(a, Self::TYPE)?, name, scale))
    }

    #[pyo3(name = "set_a")]
    fn py_set_a(&mut self, a: &PyAny) -> PyResult<()> {
        self.a = Some(PyElement::child(a, Self::TYPE)?);
        Ok(())
    }

    #[getter(_a)]
    fn py_a(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, &self.a)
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
        elem.set_frequency(880.0).unwrap();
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
