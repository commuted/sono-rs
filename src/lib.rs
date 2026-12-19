//! # sonor - Audio Synthesis Library
//!
//! A Rust implementation of the sono audio synthesis library. The Python package
//! is made by a separate crate, `sonor-python`.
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
mod resample;
mod value;

pub use util::Util;

#[cfg(test)]
pub mod test_helpers;

/// Internals for language bindings such as `sonor-python`. Not covered by semantic
/// versioning.
#[doc(hidden)]
pub mod binding {
    pub use crate::declick::find_sample_rate;
    pub use crate::music::{build_node, chord_dump, chords_in_dump, Node};
    pub use crate::sequencer::{
        AmChordOf, AmControlOf, AmMSGOf, ChannelOf, EventItemOf, EventOf, Host, SequencerOf, Slot,
    };
    pub use crate::util::Analysis;
    pub use crate::value::{flat_dump, name_or_auto, named, numeric_msg, run_commands, NumericMsg};
}

/// Compiles and runs the Rust code in the user guide.
#[cfg(doctest)]
#[doc = include_str!("../GUIDE.md")]
pub struct Guide;
