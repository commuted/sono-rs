//! I/O elements for audio input/output
//!
//! This module provides:
//! - WAVFileElement: WAV file playback with event control
//! - DeviceInputElement: Live audio input

use pyo3::prelude::*;

#[pyclass]
pub struct WAVFileElement {
    name: String,
}

#[pymethods]
impl WAVFileElement {
    #[new]
    fn new() -> Self {
        WAVFileElement {
            name: format!("WAVFileElement_{}", rand::random::<u64>()),
        }
    }
}

#[pyclass]
pub struct DeviceInputElement {
    name: String,
}

#[pymethods]
impl DeviceInputElement {
    #[new]
    fn new() -> Self {
        DeviceInputElement {
            name: format!("DeviceInputElement_{}", rand::random::<u64>()),
        }
    }
}
