//! Event sequencing for multi-channel playback
//!
//! This module provides:
//! - Event: Occurs at specific time with actions
//! - Channel: Ordered list of events
//! - Sequencer: Multi-channel event processor
//! - DuplicateAmChordError: Exception for duplicate chord events

use pyo3::prelude::*;
use pyo3::exceptions::PyException;

#[pyclass]
pub struct Event {
    name: String,
}

#[pymethods]
impl Event {
    #[new]
    fn new() -> Self {
        Event {
            name: format!("Event_{}", rand::random::<u64>()),
        }
    }
}

#[pyclass]
pub struct Channel {
    name: String,
}

#[pymethods]
impl Channel {
    #[new]
    fn new() -> Self {
        Channel {
            name: format!("Channel_{}", rand::random::<u64>()),
        }
    }
}

#[pyclass]
pub struct Sequencer {
    name: String,
}

#[pymethods]
impl Sequencer {
    #[new]
    fn new() -> Self {
        Sequencer {
            name: format!("Sequencer_{}", rand::random::<u64>()),
        }
    }
}

// Custom exception for duplicate chord events
pyo3::create_exception!(sonor, DuplicateAmChordError, PyException);
