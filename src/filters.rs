//! Digital filters for tone shaping
//!
//! This module provides:
//! - BiquadFilter: 2nd-order IIR filter (lowpass, highpass, bandpass, notch, peak, shelving)

use crate::elements::{check_sample_rate, dump_child};
use crate::protocol::AudioElement;
use crate::pybridge::{child_object, py_element_methods, value_err, PyElement};
use crate::value::{
    arg_f64, arg_i32, arg_str, flat_protocol, name_or_auto, named, run_commands, rust_api,
};
use pyo3::prelude::*;
use serde_json::{json, Value};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
enum FilterType {
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
    Peak,
    Lowshelf,
    Highshelf,
}

impl FilterType {
    const ALL: [(FilterType, &'static str); 7] = [
        (FilterType::Lowpass, "lowpass"),
        (FilterType::Highpass, "highpass"),
        (FilterType::Bandpass, "bandpass"),
        (FilterType::Notch, "notch"),
        (FilterType::Peak, "peak"),
        (FilterType::Lowshelf, "lowshelf"),
        (FilterType::Highshelf, "highshelf"),
    ];

    fn parse(name: &str) -> Result<Self, String> {
        Self::ALL
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(t, _)| *t)
            .ok_or_else(|| {
                let names: Vec<_> = Self::ALL.iter().map(|(_, n)| format!("'{}'", n)).collect();
                format!("Filter type must be one of ({})", names.join(", "))
            })
    }

    fn name(self) -> &'static str {
        Self::ALL[self as usize].1
    }
}

/// Biquad (2nd-order IIR) filter, Direct Form I
#[pyclass(subclass, module = "sonor")]
pub struct BiquadFilter {
    name: String,
    source: Option<Box<dyn AudioElement>>,
    filter_type: FilterType,
    cutoff: f64,
    q: f64,
    gain: f64,
    sample_rate: i32,
    scale: f64,
    on: bool,
    // Last two inputs and outputs
    x1: f64,
    x2: f64,
    y1: f64,
    y2: f64,
    // Coefficients, normalized by a0
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

rust_api!(BiquadFilter);
py_element_methods!(BiquadFilter);

impl BiquadFilter {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        source: Option<Box<dyn AudioElement>>,
        filter_type: &str,
        cutoff: f64,
        q: f64,
        gain: f64,
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
    ) -> Result<Self, String> {
        let filter_type = FilterType::parse(filter_type)?;
        Self::check_cutoff(cutoff)?;
        Self::check_q(q)?;
        check_sample_rate(sample_rate)?;
        let mut filter = BiquadFilter {
            name: name_or_auto(name, Self::TYPE),
            source,
            filter_type,
            cutoff,
            q,
            gain,
            sample_rate,
            scale,
            on: false,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        };
        filter.calculate_coefficients();
        Ok(filter)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_rust(
        source: Box<dyn AudioElement>,
        filter_type: &str,
        cutoff: f64,
        q: f64,
        gain: f64,
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
    ) -> Result<Self, String> {
        Self::new(
            Some(source),
            filter_type,
            cutoff,
            q,
            gain,
            sample_rate,
            name,
            scale,
        )
    }

    fn check_cutoff(cutoff: f64) -> Result<(), String> {
        if cutoff <= 0.0 {
            return Err("Cutoff frequency must be positive".to_string());
        }
        Ok(())
    }

    fn check_q(q: f64) -> Result<(), String> {
        if q <= 0.0 {
            return Err("Q must be positive".to_string());
        }
        Ok(())
    }

    fn calculate_coefficients(&mut self) {
        let w0 = 2.0 * PI * self.cutoff / self.sample_rate as f64;
        let (sin_w0, cos_w0) = (w0.sin(), w0.cos());
        let alpha = sin_w0 / (2.0 * self.q);
        let a = 10.0_f64.powf(self.gain / 40.0); // dB to linear
        let shelf = 2.0 * a.sqrt() * alpha;

        let (b0, b1, b2, a0, a1, a2) = match self.filter_type {
            FilterType::Lowpass => (
                (1.0 - cos_w0) / 2.0,
                1.0 - cos_w0,
                (1.0 - cos_w0) / 2.0,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterType::Highpass => (
                (1.0 + cos_w0) / 2.0,
                -(1.0 + cos_w0),
                (1.0 + cos_w0) / 2.0,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterType::Bandpass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha),
            FilterType::Notch => (
                1.0,
                -2.0 * cos_w0,
                1.0,
                1.0 + alpha,
                -2.0 * cos_w0,
                1.0 - alpha,
            ),
            FilterType::Peak => (
                1.0 + alpha * a,
                -2.0 * cos_w0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cos_w0,
                1.0 - alpha / a,
            ),
            FilterType::Lowshelf => (
                a * ((a + 1.0) - (a - 1.0) * cos_w0 + shelf),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0),
                a * ((a + 1.0) - (a - 1.0) * cos_w0 - shelf),
                (a + 1.0) + (a - 1.0) * cos_w0 + shelf,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0),
                (a + 1.0) + (a - 1.0) * cos_w0 - shelf,
            ),
            FilterType::Highshelf => (
                a * ((a + 1.0) + (a - 1.0) * cos_w0 + shelf),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0),
                a * ((a + 1.0) + (a - 1.0) * cos_w0 - shelf),
                (a + 1.0) - (a - 1.0) * cos_w0 + shelf,
                2.0 * ((a - 1.0) - (a + 1.0) * cos_w0),
                (a + 1.0) - (a - 1.0) * cos_w0 - shelf,
            ),
        };
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    #[inline]
    fn filter(&mut self, x0: f64) -> f64 {
        let y0 = self.b0 * x0 + self.b1 * self.x1 + self.b2 * self.x2
            - self.a1 * self.y1
            - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x0;
        self.y2 = self.y1;
        self.y1 = y0;
        y0 * self.scale
    }

    pub fn get_filter_type(&self) -> &'static str {
        self.filter_type.name()
    }

    pub fn set_filter_type_rust(&mut self, filter_type: &str) -> Result<(), String> {
        self.filter_type = FilterType::parse(filter_type)?;
        self.calculate_coefficients();
        Ok(())
    }

    pub fn get_cutoff(&self) -> f64 {
        self.cutoff
    }

    pub fn set_cutoff_rust(&mut self, cutoff: f64) -> Result<(), String> {
        Self::check_cutoff(cutoff)?;
        self.cutoff = cutoff;
        self.calculate_coefficients();
        Ok(())
    }

    pub fn get_q(&self) -> f64 {
        self.q
    }

    pub fn set_q_rust(&mut self, q: f64) -> Result<(), String> {
        Self::check_q(q)?;
        self.q = q;
        self.calculate_coefficients();
        Ok(())
    }

    /// Gain in dB (used by the peak and shelf types).
    pub fn get_gain(&self) -> f64 {
        self.gain
    }

    pub fn set_gain_rust(&mut self, gain: f64) {
        self.gain = gain;
        self.calculate_coefficients();
    }

    pub fn get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    pub fn set_sample_rate_rust(&mut self, sample_rate: i32) -> Result<(), String> {
        check_sample_rate(sample_rate)?;
        self.sample_rate = sample_rate;
        self.calculate_coefficients();
        Ok(())
    }

    /// Whether the last of `set_on()`/`set_off()` was `set_on()`.
    ///
    /// Informational only: a switched-off filter still lets its source and its
    /// own response ring out.
    pub fn is_on(&self) -> bool {
        self.on
    }
}

impl AudioElement for BiquadFilter {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        let x0 = self.source.as_mut().map_or(0.0, |s| s.sample());
        self.filter(x0)
    }

    fn sample_pluck(&mut self) -> f64 {
        let x0 = self.source.as_mut().map_or(0.0, |s| s.sample_pluck());
        self.filter(x0)
    }

    fn set_on(&mut self) {
        self.on = true;
        if let Some(source) = &mut self.source {
            source.set_on();
        }
        (self.x1, self.x2, self.y1, self.y2) = (0.0, 0.0, 0.0, 0.0);
    }

    fn set_off(&mut self) {
        self.on = false;
        if let Some(source) = &mut self.source {
            source.set_off();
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
            "get_filter_type": self.filter_type.name(),
            "get_cutoff": self.cutoff,
            "get_q": self.q,
            "get_gain": self.gain,
            "get_sample_rate": self.sample_rate,
            "get_scale": self.scale,
            "source": dump_child(&self.source),
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let mut results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "set_cutoff" => self.set_cutoff_rust(arg_f64(args, 0)?)?,
                "set_q" => self.set_q_rust(arg_f64(args, 0)?)?,
                "set_gain" => self.set_gain_rust(arg_f64(args, 0)?),
                "set_filter_type" => self.set_filter_type_rust(arg_str(args, 0)?)?,
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                "set_sample_rate" => self.set_sample_rate_rust(arg_i32(args, 0)?)?,
                "set_scale" => self.scale = arg_f64(args, 0)?,
                "get_cutoff" => return Ok(Some(json!(self.cutoff))),
                "get_q" => return Ok(Some(json!(self.q))),
                "get_gain" => return Ok(Some(json!(self.gain))),
                "get_filter_type" => return Ok(Some(json!(self.filter_type.name()))),
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "get_name" => return Ok(Some(json!(self.name))),
                "sample" => return Ok(Some(json!(AudioElement::sample(self)))),
                "get_sample_rate" => return Ok(Some(json!(self.sample_rate))),
                "get_scale" => return Ok(Some(json!(self.scale))),
                _ => {}
            }
            Ok(None)
        })?;
        if let Some(source) = &mut self.source {
            results.insert("source".to_string(), source.msg_value(msg)?);
        }
        Ok(named(&name, results))
    }
}

#[pymethods]
impl BiquadFilter {
    #[new]
    #[pyo3(signature = (source, filter_type="lowpass", cutoff=1000.0, q=0.707, gain=0.0, sample_rate=44100, name=None))]
    fn py_new(
        source: Option<&PyAny>,
        filter_type: &str,
        cutoff: f64,
        q: f64,
        gain: f64,
        sample_rate: i32,
        name: Option<String>,
    ) -> PyResult<Self> {
        let source = source.map(|s| Box::new(PyElement::new(s)) as Box<dyn AudioElement>);
        Self::new(source, filter_type, cutoff, q, gain, sample_rate, name, 1.0).map_err(value_err)
    }

    #[pyo3(name = "get_filter_type")]
    fn py_get_filter_type(&self) -> &'static str {
        self.filter_type.name()
    }

    #[pyo3(name = "set_filter_type")]
    fn py_set_filter_type(&mut self, filter_type: &str) -> PyResult<()> {
        self.set_filter_type_rust(filter_type).map_err(value_err)
    }

    #[pyo3(name = "get_cutoff")]
    fn py_get_cutoff(&self) -> f64 {
        self.cutoff
    }

    #[pyo3(name = "set_cutoff")]
    fn py_set_cutoff(&mut self, cutoff: f64) -> PyResult<()> {
        self.set_cutoff_rust(cutoff).map_err(value_err)
    }

    #[pyo3(name = "get_q")]
    fn py_get_q(&self) -> f64 {
        self.q
    }

    #[pyo3(name = "set_q")]
    fn py_set_q(&mut self, q: f64) -> PyResult<()> {
        self.set_q_rust(q).map_err(value_err)
    }

    #[pyo3(name = "get_gain")]
    fn py_get_gain(&self) -> f64 {
        self.gain
    }

    #[pyo3(name = "set_gain")]
    fn py_set_gain(&mut self, gain: f64) {
        self.set_gain_rust(gain);
    }

    #[pyo3(name = "get_sample_rate")]
    fn py_get_sample_rate(&self) -> i32 {
        self.sample_rate
    }

    #[pyo3(name = "set_sample_rate")]
    fn py_set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter(_source)]
    fn py_source(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, &self.source)
    }

    // Filter memory and coefficients, under sono's attribute names

    #[getter(_x1)]
    fn py_x1(&self) -> f64 {
        self.x1
    }

    #[getter(_x2)]
    fn py_x2(&self) -> f64 {
        self.x2
    }

    #[getter(_y1)]
    fn py_y1(&self) -> f64 {
        self.y1
    }

    #[getter(_y2)]
    fn py_y2(&self) -> f64 {
        self.y2
    }

    #[getter(_b0)]
    fn py_b0(&self) -> f64 {
        self.b0
    }

    #[getter(_b1)]
    fn py_b1(&self) -> f64 {
        self.b1
    }

    #[getter(_b2)]
    fn py_b2(&self) -> f64 {
        self.b2
    }

    #[getter(_a1)]
    fn py_a1(&self) -> f64 {
        self.a1
    }

    #[getter(_a2)]
    fn py_a2(&self) -> f64 {
        self.a2
    }
}
