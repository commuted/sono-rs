//! I/O elements for audio input/output
//!
//! This module provides:
//! - WAVFileElement: WAV file playback with event control
//! - DeviceInputElement: Live audio input (placeholder, as in sono)

use crate::elements::check_sample_rate;
use crate::protocol::AudioElement;
use crate::pybridge::{defer, py_element_methods, value_err};
use crate::resample::resample;
use crate::value::{
    arg_bool, arg_f64, arg_i32, flat_protocol, name_or_auto, named, round_half_even, run_commands,
    rust_api,
};
use hound::{SampleFormat, WavReader};
use pyo3::exceptions::{PyFileNotFoundError, PyOSError};
use pyo3::prelude::*;
use serde_json::{json, Value};
use std::io::Read;

// ===========================================================================
// WAV decoding
// ===========================================================================

/// Read all samples of a WAV stream as interleaved values in [-1, 1].
///
/// A data chunk that is shorter than its header claims (truncated or streamed
/// files) yields the complete frames that are present.
pub(crate) fn decode_wav<R: Read>(mut reader: WavReader<R>) -> Result<Vec<f64>, String> {
    let spec = reader.spec();
    let mut samples = Vec::new();
    match spec.sample_format {
        SampleFormat::Float => {
            for s in reader.samples::<f32>() {
                match s {
                    Ok(v) => samples.push(v as f64),
                    Err(hound::Error::IoError(_)) => break,
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
        SampleFormat::Int => {
            // hound returns 8-bit data already re-centered around zero.
            let full_scale = 2.0_f64.powi(spec.bits_per_sample as i32 - 1);
            for s in reader.samples::<i32>() {
                match s {
                    Ok(v) => samples.push(v as f64 / full_scale),
                    Err(hound::Error::IoError(_)) => break,
                    Err(e) => return Err(e.to_string()),
                }
            }
        }
    }
    let channels = spec.channels.max(1) as usize;
    samples.truncate(samples.len() / channels * channels);
    Ok(samples)
}

/// Average interleaved channels to mono.
pub(crate) fn mix_to_mono(samples: Vec<f64>, channels: usize) -> Vec<f64> {
    if channels <= 1 {
        return samples;
    }
    samples
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f64>() / channels as f64)
        .collect()
}

// ===========================================================================
// WAVFileElement
// ===========================================================================

/// WAV file playback with start/stop control, looping and resampling
///
/// The header is checked on construction; samples are loaded and converted to
/// the target sample rate by the first `set_on()`.
#[pyclass(subclass, module = "sonor")]
#[derive(Clone)]
pub struct WAVFileElement {
    name: String,
    filepath: String,
    looping: bool,
    sample_rate: i32,
    scale: f64,
    on: bool,
    file_samples: Vec<f64>, // at the sample rate of the file
    samples: Vec<f64>,      // at the target sample rate; empty if it is the same
    position: usize,
    file_sample_rate: u32,
    resample_ratio: f64,
}

rust_api!(WAVFileElement);
py_element_methods!(WAVFileElement);

impl WAVFileElement {
    pub fn new(
        filepath: &str,
        looping: bool,
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
    ) -> Result<Self, String> {
        check_sample_rate(sample_rate)?;
        let reader = Self::open(filepath)?;
        let spec = reader.spec();
        if spec.channels > 2 {
            return Err(format!(
                "Invalid WAV file: Unsupported channel count: {}",
                spec.channels
            ));
        }
        Ok(WAVFileElement {
            name: name_or_auto(name, Self::TYPE),
            filepath: filepath.to_string(),
            looping,
            sample_rate,
            scale,
            on: false,
            file_samples: Vec::new(),
            samples: Vec::new(),
            position: 0,
            file_sample_rate: spec.sample_rate,
            resample_ratio: spec.sample_rate as f64 / sample_rate as f64,
        })
    }

    /// Alias of [`WAVFileElement::new`].
    pub fn new_rust(
        filepath: &str,
        looping: bool,
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
    ) -> Result<Self, String> {
        Self::new(filepath, looping, sample_rate, name, scale)
    }

    fn open(filepath: &str) -> Result<WavReader<std::io::BufReader<std::fs::File>>, String> {
        WavReader::open(filepath).map_err(|e| match e {
            hound::Error::IoError(io) if io.kind() == std::io::ErrorKind::NotFound => {
                format!("WAV file not found: {}", filepath)
            }
            e => format!("Invalid WAV file: {}", e),
        })
    }

    /// Load the samples now instead of on the first `set_on()`.
    ///
    /// `set_on()` cannot report a file that became unreadable since
    /// construction (it plays silence); this can.
    pub fn load_samples(&mut self) -> Result<(), String> {
        if self.file_samples.is_empty() {
            let reader = Self::open(&self.filepath)?;
            let channels = reader.spec().channels as usize;
            self.file_samples = mix_to_mono(decode_wav(reader)?, channels);
            self.convert();
        }
        Ok(())
    }

    fn convert(&mut self) {
        let (from, to) = (self.file_sample_rate as usize, self.sample_rate as usize);
        self.samples = if from == to {
            Vec::new()
        } else {
            resample(&self.file_samples, from, to)
        };
    }

    /// The samples to play.
    fn playable(&self) -> &[f64] {
        if self.samples.is_empty() {
            &self.file_samples
        } else {
            &self.samples
        }
    }

    fn load_or_defer(&mut self) {
        if let Err(error) = self.load_samples() {
            defer(PyOSError::new_err(error));
        }
    }

    pub fn reset(&mut self) {
        self.position = 0;
    }

    /// Playback position in samples.
    pub fn get_position(&self) -> usize {
        self.position
    }

    /// Duration in samples at the target sample rate.
    pub fn get_duration(&mut self) -> usize {
        self.load_or_defer();
        self.playable().len()
    }

    /// Whether playback reached the end (never true when looping).
    pub fn is_finished(&self) -> bool {
        !self.looping && self.position >= self.playable().len()
    }

    pub fn get_filepath(&self) -> &str {
        &self.filepath
    }

    pub fn get_loop(&self) -> bool {
        self.looping
    }

    pub fn set_loop(&mut self, looping: bool) {
        self.looping = looping;
    }

    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    /// Set the target sample rate. Playback continues at the same point.
    pub fn set_sample_rate_rust(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        let position = self.position as f64 * sample_rate as f64 / self.sample_rate as f64;
        self.position = round_half_even(position) as usize;
        self.sample_rate = sample_rate;
        self.resample_ratio = self.file_sample_rate as f64 / sample_rate as f64;
        self.convert();
        Ok(())
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl AudioElement for WAVFileElement {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        if !self.on || self.file_samples.is_empty() {
            return 0.0;
        }
        if self.position >= self.playable().len() {
            if !self.looping {
                self.on = false;
                return 0.0;
            }
            self.position = 0;
        }
        self.position += 1;
        self.playable()[self.position - 1] * self.scale
    }

    fn sample_pluck(&mut self) -> f64 {
        AudioElement::sample(self)
    }

    fn set_on(&mut self) {
        self.load_or_defer();
        self.position = 0;
        self.on = true;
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
            "get_filepath": self.filepath,
            "get_loop": self.looping,
            "get_sample_rate": self.sample_rate,
            "get_scale": self.scale,
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "reset" => self.reset(),
                "set_loop" => self.looping = arg_bool(args, 0)?,
                "set_sample_rate" => self.set_sample_rate_rust(arg_i32(args, 0)?)?,
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_position" => return Ok(Some(json!(self.position))),
                "get_duration" => return Ok(Some(json!(self.get_duration()))),
                "is_finished" => return Ok(Some(json!(self.is_finished()))),
                "get_filepath" => return Ok(Some(json!(self.filepath))),
                "get_loop" => return Ok(Some(json!(self.looping))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                _ => {}
            }
            Ok(None)
        })?;
        Ok(named(&name, results))
    }
}

#[pymethods]
impl WAVFileElement {
    #[new]
    #[pyo3(signature = (filepath, r#loop=false, sample_rate=44100, name=None, scale=1.0))]
    fn py_new(
        filepath: std::path::PathBuf,
        r#loop: bool,
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
    ) -> PyResult<Self> {
        let path = filepath.to_string_lossy();
        Self::new(&path, r#loop, sample_rate, name, scale).map_err(|e| {
            if filepath.exists() {
                value_err(e)
            } else {
                PyFileNotFoundError::new_err(e)
            }
        })
    }

    #[pyo3(name = "reset")]
    fn py_reset(&mut self) {
        self.reset();
    }

    #[pyo3(name = "get_position")]
    fn py_get_position(&self) -> usize {
        self.position
    }

    #[pyo3(name = "get_duration")]
    fn py_get_duration(&mut self) -> PyResult<usize> {
        let duration = self.get_duration();
        crate::pybridge::check()?;
        Ok(duration)
    }

    #[pyo3(name = "is_finished")]
    fn py_is_finished(&self) -> bool {
        self.is_finished()
    }

    #[pyo3(name = "get_filepath")]
    fn py_get_filepath(&self) -> &str {
        &self.filepath
    }

    #[pyo3(name = "get_loop")]
    fn py_get_loop(&self) -> bool {
        self.looping
    }

    #[pyo3(name = "set_loop")]
    fn py_set_loop(&mut self, r#loop: bool) {
        self.looping = r#loop;
    }

    #[pyo3(name = "get_sample_rate")]
    fn py_get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    #[pyo3(name = "set_sample_rate")]
    fn py_set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter(_on)]
    fn py_on_attr(&self) -> bool {
        self.on
    }

    #[getter(_resample_ratio)]
    fn py_resample_ratio(&self) -> f64 {
        self.resample_ratio
    }
}

// ===========================================================================
// DeviceInputElement
// ===========================================================================

/// Live audio input placeholder
///
/// Has the full element interface but captures nothing and returns silence,
/// exactly like sono's DeviceInputElement.
#[pyclass(subclass, module = "sonor")]
#[derive(Clone, Debug)]
pub struct DeviceInputElement {
    name: String,
    device_id: i32,
    sample_rate: i32,
    channels: i32,
    scale: f64,
    on: bool,
}

rust_api!(DeviceInputElement);
py_element_methods!(DeviceInputElement);

impl DeviceInputElement {
    pub fn new(
        device_id: i32,
        sample_rate: i32,
        channels: i32,
        name: Option<String>,
        scale: f64,
    ) -> Result<Self, String> {
        check_sample_rate(sample_rate)?;
        if channels != 1 && channels != 2 {
            return Err("Channels must be 1 (mono) or 2 (stereo)".to_string());
        }
        Ok(DeviceInputElement {
            name: name_or_auto(name, Self::TYPE),
            device_id,
            sample_rate,
            channels,
            scale,
            on: false,
        })
    }

    /// Mono input from the default device.
    pub fn new_rust(sample_rate: i32, name: Option<String>, scale: f64) -> Result<Self, String> {
        Self::new(0, sample_rate, 1, name, scale)
    }

    pub fn get_device_id(&self) -> i32 {
        self.device_id
    }

    pub fn get_channels(&self) -> i32 {
        self.channels
    }

    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    pub fn set_sample_rate_rust(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        Ok(())
    }

    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl AudioElement for DeviceInputElement {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        0.0
    }

    fn sample_pluck(&mut self) -> f64 {
        0.0
    }

    fn set_on(&mut self) {
        self.on = true;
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
            "get_device_id": self.device_id,
            "get_channels": self.channels,
            "get_sample_rate": self.sample_rate,
            "get_scale": self.scale,
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_on" => self.on = true,
                "set_off" => self.on = false,
                "set_sample_rate" => self.set_sample_rate_rust(arg_i32(args, 0)?)?,
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(0.0))),
                "get_device_id" => return Ok(Some(json!(self.device_id))),
                "get_channels" => return Ok(Some(json!(self.channels))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                _ => {}
            }
            Ok(None)
        })?;
        Ok(named(&name, results))
    }
}

#[pymethods]
impl DeviceInputElement {
    #[new]
    #[pyo3(signature = (device_id=0, sample_rate=44100, channels=1, name=None, scale=1.0))]
    fn py_new(
        device_id: i32,
        sample_rate: i32,
        channels: i32,
        name: Option<String>,
        scale: f64,
    ) -> PyResult<Self> {
        Self::new(device_id, sample_rate, channels, name, scale).map_err(value_err)
    }

    #[pyo3(name = "get_device_id")]
    fn py_get_device_id(&self) -> i32 {
        self.device_id
    }

    #[pyo3(name = "get_channels")]
    fn py_get_channels(&self) -> i32 {
        self.channels
    }

    #[pyo3(name = "get_sample_rate")]
    fn py_get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    #[pyo3(name = "set_sample_rate")]
    fn py_set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter(_on)]
    fn py_on_attr(&self) -> bool {
        self.on
    }
}
