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

use pyo3::prelude::*;

pub mod protocol;
pub mod elements;
pub mod oscillators;
pub mod modulation;
pub mod filters;
pub mod io_elements;
pub mod music;
pub mod sequencer;
pub mod util;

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
    m.add("DuplicateAmChordError", _py.get_type::<sequencer::DuplicateAmChordError>())?;
    
    // Utilities
    m.add_class::<util::Util>()?;
    
    Ok(())
}