//! The Python package `sonor`.
//!
//! The classes here wrap the types of the `sonor` crate, which knows nothing about
//! Python.

// Triggered by the code pyo3 0.20 generates for #[pymethods]
#![allow(non_local_definitions)]

mod bridge;
mod elements;
mod music;
mod sequencer;
mod util;

use pyo3::prelude::*;

#[pymodule]
fn _sonor(py: Python, m: &PyModule) -> PyResult<()> {
    // Core elements
    m.add_class::<elements::SoundElement>()?;
    m.add_class::<elements::SumElements>()?;
    m.add_class::<elements::MultiplyElements>()?;
    m.add_class::<elements::MixElements>()?;
    m.add_class::<elements::Pluck>()?;
    m.add_class::<elements::FixedAttenuate>()?;

    // Oscillators
    m.add_class::<elements::SawtoothElement>()?;
    m.add_class::<elements::SquareElement>()?;
    m.add_class::<elements::WhiteNoiseElement>()?;

    // Modulation
    m.add_class::<elements::LFO>()?;
    m.add_class::<elements::ADSR>()?;
    m.add_class::<elements::FrequencyModulation>()?;
    m.add_class::<elements::EnvelopedElement>()?;

    // Filters
    m.add_class::<elements::BiquadFilter>()?;

    // I/O Elements
    m.add_class::<elements::WAVFileElement>()?;
    m.add_class::<elements::DeviceInputElement>()?;

    // Music
    m.add_class::<music::Chord>()?;
    m.add_class::<music::Instrument>()?;

    // Sequencer
    m.add_class::<sequencer::Event>()?;
    m.add_class::<sequencer::Channel>()?;
    m.add_class::<sequencer::Sequencer>()?;
    m.add(
        "DuplicateAmChordError",
        py.get_type::<sequencer::DuplicateAmChordError>(),
    )?;

    // Utilities
    m.add_class::<util::Util>()?;

    Ok(())
}
