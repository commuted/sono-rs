//! Musical abstractions for chords and instruments
//!
//! This module provides:
//! - Chord: Wraps element tree as playable note
//! - Instrument: Named collection of chords

use pyo3::prelude::*;

#[pyclass]
pub struct Chord {
    name: String,
}

#[pymethods]
impl Chord {
    #[new]
    fn new() -> Self {
        Chord {
            name: format!("Chord_{}", rand::random::<u64>()),
        }
    }
}

#[pyclass]
pub struct Instrument {
    name: String,
}

#[pymethods]
impl Instrument {
    #[new]
    fn new() -> Self {
        Instrument {
            name: format!("Instrument_{}", rand::random::<u64>()),
        }
    }
}
