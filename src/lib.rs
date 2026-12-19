//! # sonor - Audio Synthesis Library
//!
//! A Rust implementation of the sono audio synthesis library with Python bindings.
//!
//! This library provides:
//! - Audio element protocol for composable signal processing
//! - Oscillators (sine, sawtooth, square, noise)
//! - Modulation (LFO, ADSR, FM)
//! - Filters (biquad)
//! - Musical abstractions (chords, instruments)
//! - Event sequencing
//! - WAV file I/O
//! - Psychoacoustic analysis utilities

// Triggered by the code pyo3 0.20 generates for #[pymethods]
#![allow(non_local_definitions)]

use pyo3::prelude::*;

pub mod elements;
pub mod filters;
pub mod io_elements;
pub mod modulation;
pub mod music;
pub mod oscillators;
pub mod protocol;
pub mod sequencer;
pub mod util;

mod declick;
mod minimize;
mod mt19937;
mod phases;
mod pybridge;
mod resample;
mod value;

pub use util::Util;

#[cfg(test)]
pub mod test_helpers;

/// Python module initialization
#[pymodule]
fn sonor(_py: Python, m: &PyModule) -> PyResult<()> {
    // Core elements
    m.add_class::<elements::SoundElement>()?;
    m.add_class::<elements::SumElements>()?;
    m.add_class::<elements::MultiplyElements>()?;
    m.add_class::<elements::MixElements>()?;
    m.add_class::<elements::Pluck>()?;
    m.add_class::<elements::FixedAttenuate>()?;

    // Oscillators
    m.add_class::<oscillators::SawtoothElement>()?;
    m.add_class::<oscillators::SquareElement>()?;
    m.add_class::<oscillators::WhiteNoiseElement>()?;

    // Modulation
    m.add_class::<modulation::LFO>()?;
    m.add_class::<modulation::ADSR>()?;
    m.add_class::<modulation::FrequencyModulation>()?;
    m.add_class::<modulation::EnvelopedElement>()?;

    // Filters
    m.add_class::<filters::BiquadFilter>()?;

    // I/O Elements
    m.add_class::<io_elements::WAVFileElement>()?;
    m.add_class::<io_elements::DeviceInputElement>()?;

    // Music
    m.add_class::<music::Chord>()?;
    m.add_class::<music::Instrument>()?;

    // Sequencer
    m.add_class::<sequencer::Event>()?;
    m.add_class::<sequencer::Channel>()?;
    m.add_class::<sequencer::Sequencer>()?;
    m.add(
        "DuplicateAmChordError",
        _py.get_type::<sequencer::DuplicateAmChordError>(),
    )?;

    // Utilities
    m.add_class::<util::Util>()?;

    Ok(())
}

/// Compiles and runs the Rust code in the user guide.
#[cfg(doctest)]
#[doc = include_str!("../GUIDE.md")]
pub struct Guide;
