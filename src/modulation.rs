//! Modulation sources and envelopes
//!
//! This module provides:
//! - LFO: Low frequency oscillator for vibrato/tremolo
//! - ADSR: Attack-Decay-Sustain-Release envelope
//! - FrequencyModulation: Hierarchical FM synthesis
//! - EnvelopedElement: Apply envelope to any audio element

use crate::elements::{check_sample_rate, dump_child};
use crate::oscillators::cycle_position;
use crate::protocol::{AudioElement, ModulationSource};
use crate::value::{
    arg_f64, arg_i32, arg_str, flat_protocol, name_or_auto, named, run_commands, rust_api,
};
use serde_json::{json, Value};
use std::f64::consts::PI;

// ===========================================================================
// LFO
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
enum Waveform {
    Sine,
    Triangle,
    Square,
    Sawtooth,
}

impl Waveform {
    fn parse(name: &str) -> Result<Self, String> {
        match name {
            "sine" => Ok(Waveform::Sine),
            "triangle" => Ok(Waveform::Triangle),
            "square" => Ok(Waveform::Square),
            "sawtooth" => Ok(Waveform::Sawtooth),
            _ => Err("Waveform must be 'sine', 'triangle', 'square', or 'sawtooth'".to_string()),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Waveform::Sine => "sine",
            Waveform::Triangle => "triangle",
            Waveform::Square => "square",
            Waveform::Sawtooth => "sawtooth",
        }
    }
}

/// Low frequency oscillator for vibrato, tremolo and sweeps
///
/// Output is in [-depth, +depth]. `scale` in the element protocol is `depth`.
#[derive(Clone, Debug)]
#[allow(clippy::upper_case_acronyms)]
pub struct LFO {
    name: String,
    rate: f64,
    depth: f64,
    waveform: Waveform,
    sample_rate: i32,
    phase: f64,
    init_phase: f64,
    phase_increment: f64,
    on: bool,
}

rust_api!(LFO);

impl LFO {
    pub fn new(
        rate: f64,
        depth: f64,
        waveform: &str,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
    ) -> Result<Self, String> {
        Self::check_rate(rate)?;
        check_sample_rate(sample_rate)?;
        Ok(LFO {
            name: name_or_auto(name, Self::TYPE),
            rate,
            depth,
            waveform: Waveform::parse(waveform)?,
            sample_rate,
            phase,
            init_phase: phase,
            phase_increment: (rate / sample_rate as f64) * 2.0 * PI,
            on: false,
        })
    }

    /// Create an LFO starting at phase 0.
    pub fn new_rust(
        rate: f64,
        depth: f64,
        waveform: &str,
        sample_rate: i32,
        name: Option<String>,
    ) -> Result<Self, String> {
        Self::new(rate, depth, waveform, sample_rate, name, 0.0)
    }

    fn check_rate(rate: f64) -> Result<(), String> {
        if rate <= 0.0 {
            return Err("Rate must be positive".to_string());
        }
        Ok(())
    }

    pub fn get_rate(&self) -> f64 {
        self.rate
    }

    pub fn set_rate_rust(&mut self, rate: f64) -> Result<(), String> {
        Self::check_rate(rate)?;
        self.rate = rate;
        self.phase_increment = (rate / self.sample_rate as f64) * 2.0 * PI;
        Ok(())
    }

    pub fn get_depth(&self) -> f64 {
        self.depth
    }

    pub fn set_depth_rust(&mut self, depth: f64) {
        self.depth = depth;
    }

    pub fn get_waveform(&self) -> &'static str {
        self.waveform.name()
    }

    pub fn set_waveform_rust(&mut self, waveform: &str) -> Result<(), String> {
        self.waveform = Waveform::parse(waveform)?;
        Ok(())
    }

    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    pub fn set_sample_rate_rust(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.phase_increment = (self.rate / sample_rate as f64) * 2.0 * PI;
        Ok(())
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl AudioElement for LFO {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        if !self.on {
            return 0.0;
        }
        let value = match self.waveform {
            Waveform::Sine => self.phase.sin(),
            Waveform::Triangle => 4.0 * (cycle_position(self.phase) - 0.5).abs() - 1.0,
            Waveform::Square if cycle_position(self.phase) < 0.5 => 1.0,
            Waveform::Square => -1.0,
            Waveform::Sawtooth => 2.0 * cycle_position(self.phase) - 1.0,
        };
        self.phase += self.phase_increment;
        self.depth * value
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        self.phase = self.init_phase;
        self.on = true;
    }

    fn set_off(&mut self) {
        self.on = false;
    }

    fn set_scale(&mut self, scale: f64) {
        self.depth = scale;
    }

    fn get_scale(&self) -> f64 {
        self.depth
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
            "get_rate": self.rate,
            "get_depth": self.depth,
            "get_waveform": self.waveform.name(),
            "get_sample_rate": self.sample_rate,
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_rate" => self.set_rate_rust(arg_f64(args, 0)?)?,
                "set_depth" => self.depth = arg_f64(args, 0)?,
                "set_waveform" => self.set_waveform_rust(arg_str(args, 0)?)?,
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "set_sample_rate" => self.set_sample_rate_rust(arg_i32(args, 0)?)?,
                "get_rate" => return Ok(Some(json!(self.rate))),
                "get_depth" => return Ok(Some(json!(self.depth))),
                "get_waveform" => return Ok(Some(json!(self.waveform.name()))),
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                _ => {}
            }
            Ok(None)
        })?;
        Ok(named(&name, results))
    }
}

impl ModulationSource for LFO {
    fn get_modulation_value(&mut self) -> f64 {
        AudioElement::sample(self)
    }
}

// ===========================================================================
// FrequencyModulation
// ===========================================================================

/// Frequency modulation of a carrier by an LFO or another oscillator
///
/// The modulator's output in Hz is added to the carrier's base frequency.
pub struct FrequencyModulation {
    name: String,
    carrier: Option<Box<dyn AudioElement>>,
    modulator: Option<Box<dyn AudioElement>>,
    base_frequency: f64,
    scale: f64,
}

rust_api!(FrequencyModulation);

impl FrequencyModulation {
    /// Create a frequency modulator.
    ///
    /// Fails if the carrier has no adjustable frequency.
    pub fn try_new(
        carrier: Option<Box<dyn AudioElement>>,
        modulator: Option<Box<dyn AudioElement>>,
        name: Option<String>,
    ) -> Result<Self, String> {
        let base_frequency = match &carrier {
            Some(c) => c
                .carrier_frequency()
                .ok_or("Carrier must have set_frequency and get_frequency methods")?,
            None => 0.0,
        };
        Ok(FrequencyModulation {
            name: name_or_auto(name, Self::TYPE),
            carrier,
            modulator,
            base_frequency,
            scale: 1.0,
        })
    }

    /// Create a frequency modulator.
    ///
    /// # Panics
    /// If the carrier has no adjustable frequency. Use
    /// [`FrequencyModulation::try_new`] if that is not known.
    pub fn new_rust(
        carrier: Box<dyn AudioElement>,
        modulator: Box<dyn AudioElement>,
        name: Option<String>,
    ) -> Self {
        Self::try_new(Some(carrier), Some(modulator), name)
            .unwrap_or_else(|error| panic!("{}", error))
    }

    /// The element whose frequency is modulated.
    pub fn carrier(&self) -> Option<&dyn AudioElement> {
        self.carrier.as_deref()
    }

    /// The element that modulates it.
    pub fn modulator(&self) -> Option<&dyn AudioElement> {
        self.modulator.as_deref()
    }

    pub fn get_base_frequency(&self) -> f64 {
        self.base_frequency
    }

    /// Set the base (unmodulated) frequency.
    pub fn set_base_frequency_rust(&mut self, frequency: f64) -> Result<(), String> {
        if frequency <= 0.0 {
            return Err("Frequency must be positive".to_string());
        }
        self.base_frequency = frequency;
        if let Some(carrier) = &mut self.carrier {
            carrier.set_carrier_frequency(frequency);
        }
        Ok(())
    }

    fn modulate(&mut self, offset: f64) {
        if let Some(carrier) = &mut self.carrier {
            carrier.set_carrier_frequency((self.base_frequency + offset).max(0.1));
        }
    }
}

impl AudioElement for FrequencyModulation {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        let offset = self.modulator.as_mut().map_or(0.0, |m| m.sample());
        self.modulate(offset);
        self.carrier.as_mut().map_or(0.0, |c| c.sample()) * self.scale
    }

    fn sample_pluck(&mut self) -> f64 {
        let offset = self.modulator.as_mut().map_or(0.0, |m| m.sample_pluck());
        self.modulate(offset);
        self.carrier.as_mut().map_or(0.0, |c| c.sample_pluck()) * self.scale
    }

    fn set_on(&mut self) {
        for child in self.carrier.iter_mut().chain(self.modulator.iter_mut()) {
            child.set_on();
        }
    }

    fn set_off(&mut self) {
        for child in self.carrier.iter_mut().chain(self.modulator.iter_mut()) {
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
            "get_name": self.name,
            "get_type": Self::TYPE,
            "get_base_frequency": self.base_frequency,
            "get_scale": self.scale,
            "carrier": dump_child(&self.carrier),
            "modulator": dump_child(&self.modulator),
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let mut results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_base_frequency" => self.set_base_frequency_rust(arg_f64(args, 0)?)?,
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "get_base_frequency" => return Ok(Some(json!(self.base_frequency))),
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                _ => {}
            }
            Ok(None)
        })?;
        if let Some(carrier) = &mut self.carrier {
            results.insert("carrier".to_string(), carrier.msg_value(msg)?);
        }
        if let Some(modulator) = &mut self.modulator {
            results.insert("modulator".to_string(), modulator.msg_value(msg)?);
        }
        Ok(named(&name, results))
    }
}

// ===========================================================================
// ADSR
// ===========================================================================

#[derive(Clone, Copy, Debug, PartialEq)]
enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// Attack-Decay-Sustain-Release envelope with output in [0, 1]
///
/// Linear attack, exponential decay and release.
#[derive(Clone, Debug)]
#[allow(clippy::upper_case_acronyms)]
pub struct ADSR {
    name: String,
    attack: f64,
    decay: f64,
    sustain: f64,
    release: f64,
    sample_rate: i32,
    attack_samples: i64,
    decay_samples: i64,
    release_samples: i64,
    stage: Stage,
    sample_count: i64,
    current_level: f64,
    release_start_level: f64,
}

rust_api!(ADSR);

impl ADSR {
    pub fn new(
        attack: f64,
        decay: f64,
        sustain: f64,
        release: f64,
        sample_rate: i32,
        name: Option<String>,
    ) -> Result<Self, String> {
        Self::check(attack, decay, sustain, release)?;
        check_sample_rate(sample_rate)?;
        let mut adsr = ADSR {
            name: name_or_auto(name, Self::TYPE),
            attack,
            decay,
            sustain,
            release,
            sample_rate,
            attack_samples: 1,
            decay_samples: 1,
            release_samples: 1,
            stage: Stage::Idle,
            sample_count: 0,
            current_level: 0.0,
            release_start_level: 0.0,
        };
        adsr.update_sample_counts();
        Ok(adsr)
    }

    /// Alias of [`ADSR::new`].
    pub fn new_rust(
        attack: f64,
        decay: f64,
        sustain: f64,
        release: f64,
        sample_rate: i32,
        name: Option<String>,
    ) -> Result<Self, String> {
        Self::new(attack, decay, sustain, release, sample_rate, name)
    }

    fn check(attack: f64, decay: f64, sustain: f64, release: f64) -> Result<(), String> {
        if attack < 0.0 || decay < 0.0 || release < 0.0 {
            return Err("Attack, decay, and release times must be non-negative".to_string());
        }
        if !(0.0..=1.0).contains(&sustain) {
            return Err("Sustain level must be between 0.0 and 1.0".to_string());
        }
        Ok(())
    }

    fn update_sample_counts(&mut self) {
        let rate = self.sample_rate as f64;
        self.attack_samples = ((self.attack * rate) as i64).max(1);
        self.decay_samples = ((self.decay * rate) as i64).max(1);
        self.release_samples = ((self.release * rate) as i64).max(1);
    }

    fn set_times(&mut self, a: f64, d: f64, s: f64, r: f64) -> Result<(), String> {
        Self::check(a, d, s, r)?;
        (self.attack, self.decay, self.sustain, self.release) = (a, d, s, r);
        self.update_sample_counts();
        Ok(())
    }

    /// Length of the attack in samples.
    pub fn get_attack_samples(&self) -> i64 {
        self.attack_samples
    }

    pub fn get_attack(&self) -> f64 {
        self.attack
    }

    pub fn set_attack_rust(&mut self, attack: f64) -> Result<(), String> {
        self.set_times(attack, self.decay, self.sustain, self.release)
    }

    pub fn get_decay(&self) -> f64 {
        self.decay
    }

    pub fn set_decay_rust(&mut self, decay: f64) -> Result<(), String> {
        self.set_times(self.attack, decay, self.sustain, self.release)
    }

    pub fn get_sustain(&self) -> f64 {
        self.sustain
    }

    pub fn set_sustain_rust(&mut self, sustain: f64) -> Result<(), String> {
        self.set_times(self.attack, self.decay, sustain, self.release)
    }

    pub fn get_release(&self) -> f64 {
        self.release
    }

    pub fn set_release_rust(&mut self, release: f64) -> Result<(), String> {
        self.set_times(self.attack, self.decay, self.sustain, release)
    }

    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    pub fn set_sample_rate_rust(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.update_sample_counts();
        Ok(())
    }

    /// Current stage: "idle", "attack", "decay", "sustain" or "release".
    pub fn get_state(&self) -> &'static str {
        match self.stage {
            Stage::Idle => "idle",
            Stage::Attack => "attack",
            Stage::Decay => "decay",
            Stage::Sustain => "sustain",
            Stage::Release => "release",
        }
    }
}

impl AudioElement for ADSR {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        let count = self.sample_count as f64;
        match self.stage {
            Stage::Idle => return 0.0,
            Stage::Attack => {
                self.current_level = (count / self.attack_samples as f64).min(1.0);
                if self.sample_count >= self.attack_samples {
                    self.stage = Stage::Decay;
                    self.sample_count = 0;
                }
            }
            Stage::Decay => {
                let progress = count / self.decay_samples as f64;
                self.current_level = self.sustain + (1.0 - self.sustain) * (-5.0 * progress).exp();
                if self.sample_count >= self.decay_samples {
                    self.stage = Stage::Sustain;
                    self.current_level = self.sustain;
                }
            }
            Stage::Sustain => self.current_level = self.sustain,
            Stage::Release => {
                let progress = count / self.release_samples as f64;
                self.current_level = self.release_start_level * (-5.0 * progress).exp();
                if self.sample_count >= self.release_samples || self.current_level < 0.001 {
                    self.stage = Stage::Idle;
                    self.current_level = 0.0;
                }
            }
        }
        self.sample_count += 1;
        self.current_level
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        self.stage = Stage::Attack;
        self.sample_count = 0;
        self.current_level = 0.0;
    }

    fn set_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.sample_count = 0;
            self.release_start_level = self.current_level;
        }
    }

    /// No-op: envelopes always have a scale of 1.0.
    fn set_scale(&mut self, _scale: f64) {}

    fn get_scale(&self) -> f64 {
        1.0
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
            "attack": self.attack,
            "decay": self.decay,
            "sustain": self.sustain,
            "release": self.release,
            "get_sample_rate": self.sample_rate,
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "trigger" | "set_on" => AudioElement::set_on(self),
                "release" | "set_off" => AudioElement::set_off(self),
                "set_sample_rate" => self.set_sample_rate_rust(arg_i32(args, 0)?)?,
                "get_state" => return Ok(Some(json!(self.get_state()))),
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                _ => {}
            }
            Ok(None)
        })?;
        Ok(named(&name, results))
    }
}

impl ModulationSource for ADSR {
    fn get_modulation_value(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn trigger(&mut self) {
        AudioElement::set_on(self);
    }

    fn release(&mut self) {
        AudioElement::set_off(self);
    }
}

// ===========================================================================
// EnvelopedElement
// ===========================================================================

/// Multiply an audio element by an envelope
///
/// `set_off()` only releases the envelope; the source keeps running so that
/// the release phase is audible.
pub struct EnvelopedElement {
    name: String,
    source: Option<Box<dyn AudioElement>>,
    envelope: Option<Box<dyn AudioElement>>,
    scale: f64,
}

rust_api!(EnvelopedElement);

impl EnvelopedElement {
    /// The element whose level is shaped.
    pub fn source(&self) -> Option<&dyn AudioElement> {
        self.source.as_deref()
    }

    /// The element that shapes it.
    pub fn envelope(&self) -> Option<&dyn AudioElement> {
        self.envelope.as_deref()
    }

    pub fn new(
        source: Option<Box<dyn AudioElement>>,
        envelope: Option<Box<dyn AudioElement>>,
        name: Option<String>,
    ) -> Self {
        EnvelopedElement {
            name: name_or_auto(name, Self::TYPE),
            source,
            envelope,
            scale: 1.0,
        }
    }

    pub fn new_rust(
        source: Box<dyn AudioElement>,
        envelope: Box<dyn AudioElement>,
        name: Option<String>,
    ) -> Self {
        Self::new(Some(source), Some(envelope), name)
    }
}

impl AudioElement for EnvelopedElement {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        let source = self.source.as_mut().map_or(0.0, |s| s.sample());
        let envelope = self.envelope.as_mut().map_or(0.0, |e| e.sample());
        source * envelope * self.scale
    }

    fn sample_pluck(&mut self) -> f64 {
        let source = self.source.as_mut().map_or(0.0, |s| s.sample_pluck());
        let envelope = self.envelope.as_mut().map_or(0.0, |e| e.sample());
        source * envelope * self.scale
    }

    fn set_on(&mut self) {
        if let Some(source) = &mut self.source {
            source.set_on();
        }
        if let Some(envelope) = &mut self.envelope {
            envelope.trigger();
        }
    }

    fn set_off(&mut self) {
        if let Some(envelope) = &mut self.envelope {
            envelope.release_envelope();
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
            "get_name": self.name,
            "get_type": Self::TYPE,
            "get_scale": self.scale,
            "source": dump_child(&self.source),
            "envelope": dump_child(&self.envelope),
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let mut results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                _ => {}
            }
            Ok(None)
        })?;
        if let Some(source) = &mut self.source {
            results.insert("source".to_string(), source.msg_value(msg)?);
        }
        if let Some(envelope) = &mut self.envelope {
            results.insert("envelope".to_string(), envelope.msg_value(msg)?);
        }
        Ok(named(&name, results))
    }
}
