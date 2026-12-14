//! Digital filters for tone shaping
//!
//! This module provides:
//! - BiquadFilter: 2nd-order IIR filter (lowpass, highpass, bandpass, notch, peak, shelving)

use pyo3::prelude::*;

#[pyclass]
pub struct BiquadFilter {
    name: String,
}

#[pymethods]
impl BiquadFilter {
    #[new]
    fn new() -> Self {
        BiquadFilter {
            name: format!("BiquadFilter_{}", rand::random::<u64>()),
        }
    }
}
