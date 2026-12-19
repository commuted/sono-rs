//! Musical abstractions for chords and instruments
//!
//! This module provides:
//! - Chord: Wraps element tree as playable note
//! - Instrument: Named collection of chords
//! - Factories that rebuild element trees from their dumps

use crate::declick::{fade_in, render_tail, ATTACK};
use crate::elements::*;
use crate::filters::BiquadFilter;
use crate::io_elements::{DeviceInputElement, WAVFileElement};
use crate::modulation::{EnvelopedElement, FrequencyModulation, ADSR, LFO};
use crate::oscillators::{SawtoothElement, SquareElement, WhiteNoiseElement};
use crate::protocol::AudioElement;
use crate::pybridge::{self, is_element, py_node_methods, py_to_value, value_err, PyElement};
use crate::value::{arg_str, auto_name, flat_protocol, name_or_auto, named, run_commands};
use indexmap::IndexMap;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use serde_json::{json, Value};
use std::error::Error;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

// ===========================================================================
// Chord specifications
// ===========================================================================

/// How `make_a_chord` combines the notes of a chord.
#[pyclass(module = "sonor")]
#[allow(clippy::upper_case_acronyms)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MixType {
    #[default]
    SUM,
    MIX,
}

#[pymethods]
impl MixType {
    #[getter]
    fn name(&self) -> &'static str {
        match self {
            MixType::SUM => "SUM",
            MixType::MIX => "MIX",
        }
    }

    #[getter]
    fn value(&self) -> &'static str {
        match self {
            MixType::SUM => "SumElements",
            MixType::MIX => "MixElements",
        }
    }
}

fn note_offset(note: &str) -> Option<i32> {
    Some(match note {
        "C" => 0,
        "C#" | "Db" => 1,
        "D" => 2,
        "D#" | "Eb" => 3,
        "E" => 4,
        "F" => 5,
        "F#" | "Gb" => 6,
        "G" => 7,
        "G#" | "Ab" => 8,
        "A" => 9,
        "A#" | "Bb" => 10,
        "B" => 11,
        _ => return None,
    })
}

/// Semitone offsets of each chord type.
///
/// The order matters: notes are combined pairwise, so a note's position decides
/// its level in the mix. sono stores these as sets, and the order here is the
/// order in which CPython iterates over them.
fn chord_intervals(quality: &str) -> Option<&'static [i32]> {
    Some(match quality {
        "major" => &[0, 4, 7],
        "maj7" => &[0, 11, 4, 7],
        "6" => &[0, 9, 4, 7],
        "6/9" => &[0, 4, 7, 9, 14],
        "maj9" => &[0, 4, 7, 11, 14],
        "minor" => &[0, 3, 7],
        "m7" => &[0, 10, 3, 7],
        "m6" => &[0, 9, 3, 7],
        "m6/9" => &[0, 3, 7, 9, 14],
        "m9" => &[0, 3, 7, 10, 14],
        "m11" => &[0, 17, 3, 7, 10, 14],
        "minMaj7" => &[0, 11, 3, 7], // [0, 3, 11, 7] until sono has a .pyc cache
        "7" => &[0, 10, 4, 7],
        "9" => &[0, 4, 7, 10, 14],
        "11" => &[0, 17, 4, 7, 10, 14],
        "dim" => &[0, 3, 6],
        "dim7" => &[0, 9, 3, 6],
        "half-dim" => &[0, 10, 3, 6],
        "aug" => &[0, 8, 4],
        "aug7" => &[0, 8, 10, 4],
        "7-5" => &[0, 10, 4, 6],
        "7+5" => &[0, 8, 10, 4],
        "7-9" => &[0, 4, 7, 10, 13],
        "7+9" => &[0, 4, 7, 10, 15],
        "7#11" => &[0, 18, 4, 7, 10],
        "5" => &[0, 7],
        "add9" => &[0, 4, 14, 7],
        "add2" => &[0, 2, 4, 7],
        "add11" => &[0, 17, 4, 7],
        "add4" => &[0, 4, 5, 7],
        "sus4" => &[0, 5, 7],
        "sus2" => &[0, 2, 7],
        _ => return None,
    })
}

/// Order in which CPython iterates over a set built by inserting `values`.
///
/// Needed for chords with omitted notes, which sono rebuilds as a new set.
fn python_set_order(values: &[i32]) -> Vec<i32> {
    fn insert(table: &mut [Option<i32>], value: i32) {
        const LINEAR_PROBES: usize = 9;
        let mask = table.len() - 1;
        let mut perturb = value as usize;
        let mut i = perturb & mask;
        loop {
            let probes = if i + LINEAR_PROBES <= mask {
                LINEAR_PROBES
            } else {
                0
            };
            for slot in &mut table[i..=i + probes] {
                if slot.is_none() || *slot == Some(value) {
                    *slot = Some(value);
                    return;
                }
            }
            perturb >>= 5;
            i = (i * 5 + 1 + perturb) & mask;
        }
    }

    let mut table = vec![None; 8];
    for (count, &value) in values.iter().enumerate() {
        insert(&mut table, value);
        let used = count + 1;
        if used * 5 >= (table.len() - 1) * 3 {
            let mut size = 8;
            while size <= used * 4 {
                size *= 2;
            }
            let old = std::mem::replace(&mut table, vec![None; size]);
            for value in old.into_iter().flatten() {
                insert(&mut table, value);
            }
        }
    }
    table.into_iter().flatten().collect()
}

/// Remove an `(omit3,5)` clause from `quality` and return the omitted offsets.
fn parse_omit(quality: &str) -> (String, Vec<i32>) {
    let found = quality.match_indices("(omit").find_map(|(start, tag)| {
        let body = start + tag.len();
        let len = quality[body..].find(')').filter(|&len| len > 0)?;
        Some((start, body, body + len))
    });
    let Some((start, body, end)) = found else {
        return (quality.to_string(), Vec::new());
    };
    let mut omitted = Vec::new();
    for degree in quality[body..end].split(',') {
        omitted.extend_from_slice(match degree.trim().to_lowercase().as_str() {
            "1" | "root" => &[0],
            "3" => &[3, 4],
            "5" => &[7],
            "7" => &[10, 11],
            "9" => &[14],
            "11" => &[17],
            "13" => &[21],
            _ => &[],
        });
    }
    let rest = format!("{}{}", &quality[..start], &quality[end + 1..]);
    (rest, omitted)
}

/// Build the dump of the chord described by `octave`, `root` and `quality`.
///
/// With `strict`, an unknown root or chord type is an error. Otherwise, as in
/// sono, an unknown root counts as C and an unknown type as a single note.
fn chord_dump(
    octave: i32,
    root: &str,
    quality: &str,
    mix: MixType,
    pluck: bool,
    strict: bool,
) -> Result<Value, String> {
    let offset = match note_offset(root) {
        Some(offset) => offset,
        None if strict => return Err(format!("Unknown root note: {}", root)),
        None => 0,
    };
    let base_midi = (octave + 1) * 12 + offset;

    let (mut chord_type, omitted) = parse_omit(quality);
    // "major/E" has a bass note, "6/9" does not
    let mut bass = None;
    if let Some((kind, note)) = chord_type.rsplit_once('/') {
        if let Some(offset) = note_offset(note) {
            bass = Some(octave * 12 + offset);
            chord_type = kind.to_string();
        }
    }

    let mut offsets = match chord_intervals(&chord_type) {
        Some(intervals) => intervals.to_vec(),
        None if strict => return Err(format!("Unknown chord quality: {}", quality)),
        None => vec![0],
    };
    if !omitted.is_empty() {
        offsets.retain(|o| !omitted.contains(o));
        offsets = python_set_order(&offsets);
    }

    let notes = bass
        .into_iter()
        .chain(offsets.into_iter().map(|o| base_midi + o));
    let mut nodes: std::collections::VecDeque<Value> = notes
        .map(|key| {
            json!({
                "get_name": auto_name("SoundElement"),
                "get_frequency": SoundElement::midi_note(key, 12),
                "get_phase": 0.0,
                "get_type": "SoundElement",
                "get_sample_rate": 44100,
                "get_scale": 1.0,
            })
        })
        .collect();

    let (kind, scale) = match mix {
        MixType::SUM => ("SumElements", 0.5),
        MixType::MIX => ("MixElements", 1.0),
    };
    let tree = loop {
        let a = nodes
            .pop_front()
            .ok_or_else(|| format!("Chord has no notes left: {}", quality))?;
        let Some(b) = nodes.pop_front() else { break a };
        nodes.push_back(json!({
            "get_scale": scale,
            "get_type": kind,
            "get_name": auto_name(kind),
            "a": a,
            "b": b,
        }));
    };
    if !pluck {
        return Ok(tree);
    }
    Ok(json!({
        "get_scale": 1.0,
        "get_lambda_dc": 0.03,
        "get_type": "Pluck",
        "get_stop": 2.0,
        "get_name": auto_name("Pluck"),
        "get_sample_rate": 44100,
        "a": tree,
    }))
}

// ===========================================================================
// Factories
// ===========================================================================

type Child = Box<dyn AudioElement>;

/// An element reconstructed from its dump, before boxing.
macro_rules! node_enum {
    ($($t:ident),+) => {
        #[allow(clippy::large_enum_variant, clippy::upper_case_acronyms)]
        enum Node { $($t($t)),+ }

        impl Node {
            fn into_child(self) -> Child {
                match self { $(Node::$t(e) => Box::new(e)),+ }
            }

            fn into_object(self, py: Python<'_>) -> PyResult<PyObject> {
                Ok(match self { $(Node::$t(e) => Py::new(py, e)?.into_py(py)),+ })
            }
        }
    };
}

node_enum!(
    SoundElement,
    SumElements,
    MultiplyElements,
    MixElements,
    Pluck,
    FixedAttenuate,
    SawtoothElement,
    SquareElement,
    WhiteNoiseElement,
    LFO,
    FrequencyModulation,
    ADSR,
    EnvelopedElement,
    BiquadFilter,
    WAVFileElement,
    DeviceInputElement,
    Chord
);

/// Typed access to the fields of a dump.
struct Fields<'a>(&'a Value);

impl<'a> Fields<'a> {
    fn get(&self, key: &str) -> Result<&'a Value, String> {
        self.0
            .get(key)
            .ok_or_else(|| format!("element dump is missing '{}'", key))
    }

    fn f64(&self, key: &str) -> Result<f64, String> {
        self.get(key)?
            .as_f64()
            .ok_or_else(|| format!("'{}' must be a number", key))
    }

    fn i32(&self, key: &str) -> Result<i32, String> {
        let v = self.f64(key)?;
        if v.fract() != 0.0 || v.abs() > i32::MAX as f64 {
            return Err(format!("'{}' must be an integer", key));
        }
        Ok(v as i32)
    }

    fn str(&self, key: &str) -> Result<&'a str, String> {
        self.get(key)?
            .as_str()
            .ok_or_else(|| format!("'{}' must be a string", key))
    }

    fn name(&self) -> Result<Option<String>, String> {
        Ok(Some(self.str("get_name")?.to_string()))
    }
}

/// Construct the node described by `dump`, using `child` for its children.
fn build_node(
    dump: &Value,
    child: &mut dyn FnMut(&Value) -> Result<Child, String>,
) -> Result<Node, String> {
    let d = Fields(dump);
    let mut child = |key: &str| match d.get(key)? {
        Value::Null => Ok(None),
        value => child(value).map(Some),
    };
    Ok(match d.str("get_type")? {
        "SoundElement" => Node::SoundElement(SoundElement::new(
            d.f64("get_frequency")?,
            d.i32("get_sample_rate")?,
            d.name()?,
            d.f64("get_phase")?,
            d.f64("get_scale")?,
        )?),
        "SumElements" => Node::SumElements(SumElements::new(
            child("a")?,
            child("b")?,
            d.name()?,
            d.f64("get_scale")?,
        )),
        "MixElements" => Node::MixElements(MixElements::new(
            child("a")?,
            child("b")?,
            d.name()?,
            d.f64("get_scale")?,
        )),
        "MultiplyElements" => Node::MultiplyElements(MultiplyElements::new(
            child("a")?,
            child("b")?,
            d.name()?,
            d.f64("get_scale")?,
        )),
        "Pluck" => Node::Pluck(Pluck::try_new(
            child("a")?,
            d.name()?,
            d.f64("get_scale")?,
            d.f64("get_lambda_dc")?,
            d.f64("get_stop")?,
            d.i32("get_sample_rate")?,
        )?),
        "FixedAttenuate" => Node::FixedAttenuate(FixedAttenuate::new(
            child("a")?,
            d.name()?,
            d.f64("get_scale")?,
        )),
        "Chord" => {
            let mut chord = Chord::new();
            chord.name = d.str("get_name")?.to_string();
            chord.note = child("a")?.map(share);
            Node::Chord(chord)
        }
        "SawtoothElement" => Node::SawtoothElement(SawtoothElement::new(
            d.f64("get_frequency")?,
            d.i32("get_sample_rate")?,
            d.name()?,
            d.f64("get_phase")?,
            d.f64("get_scale")?,
        )?),
        "SquareElement" => Node::SquareElement(SquareElement::new(
            d.f64("get_frequency")?,
            d.i32("get_sample_rate")?,
            d.f64("get_duty_cycle")?,
            d.name()?,
            d.f64("get_phase")?,
            d.f64("get_scale")?,
        )?),
        "WhiteNoiseElement" => Node::WhiteNoiseElement(WhiteNoiseElement::new(
            d.i32("get_sample_rate")?,
            d.name()?,
            d.f64("get_scale")?,
            d.get("get_seed")?.as_i64(),
        )?),
        "LFO" => Node::LFO(LFO::new_rust(
            d.f64("get_rate")?,
            d.f64("get_depth")?,
            d.str("get_waveform")?,
            d.i32("get_sample_rate")?,
            d.name()?,
        )?),
        "FrequencyModulation" => {
            let (carrier, modulator) = (child("carrier")?, child("modulator")?);
            let mut fm = FrequencyModulation::try_new(carrier, modulator, d.name()?)?;
            fm.set_scale(d.f64("get_scale")?);
            Node::FrequencyModulation(fm)
        }
        "ADSR" => Node::ADSR(ADSR::new(
            d.f64("attack")?,
            d.f64("decay")?,
            d.f64("sustain")?,
            d.f64("release")?,
            d.i32("get_sample_rate")?,
            d.name()?,
        )?),
        "EnvelopedElement" => {
            let (source, envelope) = (child("source")?, child("envelope")?);
            let mut element = EnvelopedElement::new(source, envelope, d.name()?);
            element.set_scale(d.f64("get_scale")?);
            Node::EnvelopedElement(element)
        }
        "BiquadFilter" => Node::BiquadFilter(BiquadFilter::new(
            child("source")?,
            d.str("get_filter_type")?,
            d.f64("get_cutoff")?,
            d.f64("get_q")?,
            d.f64("get_gain")?,
            d.i32("get_sample_rate")?,
            d.name()?,
            d.f64("get_scale")?,
        )?),
        "WAVFileElement" => Node::WAVFileElement(WAVFileElement::new(
            d.str("get_filepath")?,
            d.get("get_loop")?.as_bool().unwrap_or(false),
            d.i32("get_sample_rate")?,
            d.name()?,
            d.f64("get_scale")?,
        )?),
        "DeviceInputElement" => Node::DeviceInputElement(DeviceInputElement::new(
            d.i32("get_device_id")?,
            d.i32("get_sample_rate")?,
            d.i32("get_channels")?,
            d.name()?,
            d.f64("get_scale")?,
        )?),
        other => {
            return Err(format!(
                "Chord factory failed: unknown element type '{}'",
                other
            ))
        }
    })
}

fn native_node(dump: &Value) -> Result<Node, String> {
    build_node(dump, &mut |child| Ok(native_node(child)?.into_child()))
}

/// Rebuild an element tree from a dump made by `dump_value()` or by sono.
pub fn element_from_dump(dump: &Value) -> Result<Box<dyn AudioElement>, String> {
    Ok(native_node(dump)?.into_child())
}

/// Like [`element_from_dump`], but every node is a Python object, so that
/// Python code can inspect and modify the tree.
pub(crate) fn object_from_dump(py: Python<'_>, dump: &Value) -> PyResult<PyObject> {
    let node = build_node(dump, &mut |child| {
        let object = object_from_dump(py, child).map_err(|e| e.value(py).to_string())?;
        Ok(Box::new(PyElement::new(object.as_ref(py))))
    });
    node.map_err(value_err)?.into_object(py)
}

// ===========================================================================
// Chord
// ===========================================================================

/// The element of a chord and the state of its onset.
struct Voice {
    element: Child,
    /// Sampled since the last start or stop, so it may be sounding.
    sampled: bool,
    /// Position in the fade-in, in samples. `None` when not fading in.
    onset: Option<u32>,
    attack_samples: f64,
    /// Rest of the sound that was cut short by a restart, in reverse order.
    tail: Vec<f64>,
}

impl Voice {
    /// Elements whose start is already shaped: by an envelope of their own, or
    /// by the recording.
    const SHAPED_ONSET: [&'static str; 4] =
        ["Pluck", "EnvelopedElement", "WAVFileElement", Chord::TYPE];

    fn sample(&mut self) -> f64 {
        let value = self.element.sample();
        self.shape_onset(value)
    }

    fn sample_pluck(&mut self) -> f64 {
        let value = self.element.sample_pluck();
        self.shape_onset(value)
    }

    /// Apply the fade-in and mix in the tail of the previous sound.
    fn shape_onset(&mut self, mut value: f64) -> f64 {
        self.sampled = true;
        if let Some(onset) = self.onset {
            let onset = onset + 1;
            let progress = onset as f64 / self.attack_samples;
            value *= fade_in(progress);
            self.onset = (progress < 1.0).then_some(onset);
        }
        if let Some(old) = self.tail.pop() {
            value += old;
        }
        value
    }

    /// Start the element, fading out what it was still playing at `level`.
    fn start(&mut self, level: f64) {
        self.attack_samples = ATTACK * self.element.find_sample_rate().unwrap_or(44100.0);
        if self.sampled {
            let attack_samples = self.attack_samples;
            let tail = render_tail(|| self.sample(), attack_samples, level);
            // The tail is complete; children must not add theirs
            self.stop();
            self.tail = tail;
        }
        let shaped = Self::SHAPED_ONSET.contains(&self.element.get_type().as_str());
        self.onset = (!shaped).then_some(0);
        self.element.set_on();
    }

    fn stop(&mut self) {
        self.sampled = false;
        self.tail.clear();
        self.element.set_off();
    }
}

type SharedVoice = Arc<Mutex<Voice>>;

fn share(element: Child) -> SharedVoice {
    Arc::new(Mutex::new(Voice {
        element,
        sampled: false,
        onset: None,
        attack_samples: 0.0,
        tail: Vec::new(),
    }))
}

fn lock(note: &SharedVoice) -> MutexGuard<'_, Voice> {
    // An element is plain numeric state, usable even after a panic elsewhere.
    note.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An element tree playable as one note
///
/// Cloning a chord yields a second handle to the same sounding element.
///
/// `set_on()` starts the chord with a 2 ms fade-in. Restarting a chord that is
/// still sounding fades the old sound out while the new one fades in; call
/// `set_off()` first to start without it, for example when rendering the same
/// chord to several files.
#[pyclass(subclass, module = "sonor")]
#[derive(Clone)]
pub struct Chord {
    name: String,
    note: Option<SharedVoice>,
    identity: Arc<()>,
}

py_node_methods!(Chord);

impl std::fmt::Debug for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Chord")
            .field("name", &self.name)
            .field("note", &self.note.as_ref().map(|_| "<AudioElement>"))
            .finish()
    }
}

impl Chord {
    /// Type identifier.
    pub const TYPE: &'static str = "Chord";

    /// Create a new, silent Chord
    pub fn new() -> Self {
        Chord {
            name: auto_name(Self::TYPE),
            note: None,
            identity: Arc::new(()),
        }
    }

    /// Create a chord playing `note`.
    pub fn with_note(note: Box<dyn AudioElement>, name: Option<String>) -> Self {
        Chord {
            name: name_or_auto(name, Self::TYPE),
            note: Some(share(note)),
            identity: Arc::new(()),
        }
    }

    /// Rebuild a chord from a dump made by `dump_value()` or by sono.
    ///
    /// The dump may also describe a bare element, whose name the chord takes.
    pub fn from_dump(dump: &Value) -> Result<Self, String> {
        Ok(match native_node(dump)? {
            Node::Chord(chord) => chord,
            node => {
                let element = node.into_child();
                let name = element.get_name();
                Chord::with_note(element, Some(name))
            }
        })
    }

    /// Create a chord from a chord specification
    ///
    /// # Arguments
    /// * `octave` - The octave number (e.g., 4 for middle C octave)
    /// * `root` - The root note name (e.g., "C", "D#", "Bb")
    /// * `quality` - The chord type (e.g., "major", "m7"), optionally with
    ///   omitted notes and a bass note: "maj7(omit5)/E"
    /// * `pluck` - Whether to wrap the chord in a Pluck envelope
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err for an unknown
    ///   root note or chord type
    pub fn make_a_chord(
        &mut self,
        octave: i32,
        root: &str,
        quality: &str,
        pluck: bool,
    ) -> Result<(), Box<dyn Error>> {
        self.make_a_chord_with(octave, root, quality, MixType::SUM, pluck)
    }

    /// [`Chord::make_a_chord`] with a choice of how the notes are combined.
    pub fn make_a_chord_with(
        &mut self,
        octave: i32,
        root: &str,
        quality: &str,
        mix: MixType,
        pluck: bool,
    ) -> Result<(), Box<dyn Error>> {
        let dump = chord_dump(octave, root, quality, mix, pluck, true)?;
        self.note = Some(share(element_from_dump(&dump)?));
        self.name = format!("{}{}{}", octave, root, quality);
        Ok(())
    }

    /// Get the chord's name
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// Set the chord's name
    pub fn set_name(&mut self, name: String) {
        self.name = name;
    }

    /// Get the chord's type identifier
    pub fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    /// Set the element this chord plays.
    pub fn set_note(&mut self, note: Option<Box<dyn AudioElement>>) {
        self.note = note.map(share);
    }

    /// True if both are handles to the same chord.
    pub(crate) fn same(&self, other: &Chord) -> bool {
        Arc::ptr_eq(&self.identity, &other.identity)
    }

    /// Start the chord, fading out what it was still playing at `level`.
    pub(crate) fn start(&mut self, level: f64) {
        if let Some(note) = &self.note {
            lock(note).start(level);
        }
    }

    fn set_note_object(&mut self, note: Option<&PyAny>) -> PyResult<()> {
        self.note = match note {
            None => None,
            Some(note) if !is_element(note) => {
                return Err(value_err(
                    "object assignment to Chord has no attribute sample()",
                ))
            }
            Some(note) => match note.extract::<PyRef<'_, Chord>>() {
                // A chord as note means: play what that chord plays
                Ok(chord) => chord.note.as_ref().map(|voice| {
                    match lock(voice).element.py_object(note.py()) {
                        Some(element) => share(Box::new(PyElement::new(element.as_ref(note.py())))),
                        None => voice.clone(),
                    }
                }),
                Err(_) => Some(share(Box::new(PyElement::new(note)))),
            },
        };
        Ok(())
    }
}

impl Default for Chord {
    fn default() -> Self {
        Self::new()
    }
}

impl AudioElement for Chord {
    flat_protocol!();

    fn sample(&mut self) -> f64 {
        self.note.as_ref().map_or(0.0, |n| lock(n).sample())
    }

    fn sample_pluck(&mut self) -> f64 {
        self.note.as_ref().map_or(0.0, |n| lock(n).sample_pluck())
    }

    fn set_on(&mut self) {
        if let Some(note) = &self.note {
            lock(note).start(1.0);
        }
    }

    fn set_off(&mut self) {
        if let Some(note) = &self.note {
            lock(note).stop();
        }
    }

    fn set_scale(&mut self, scale: f64) {
        if let Some(note) = &self.note {
            lock(note).element.set_scale(scale);
        }
    }

    fn get_scale(&self) -> f64 {
        self.note
            .as_ref()
            .map_or(1.0, |n| lock(n).element.get_scale())
    }

    fn get_type(&self) -> String {
        Self::TYPE.to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn dump_value(&self) -> Value {
        json!({
            "get_type": Self::TYPE,
            "get_name": self.name,
            "a": self.note.as_ref().map_or(Value::Null, |n| lock(n).element.dump_value()),
        })
    }

    fn msg_value(&mut self, msg: &Value) -> Result<Value, String> {
        let name = self.name.clone();
        let mut results = run_commands(&name, msg, |cmd, args| {
            match cmd {
                "get_name" => return Ok(Some(json!(self.name))),
                "get_type" => return Ok(Some(json!(Self::TYPE))),
                "set_name" => self.name = arg_str(args, 0)?.to_string(),
                "set_on" => AudioElement::set_on(self),
                "set_off" => AudioElement::set_off(self),
                _ => {}
            }
            Ok(None)
        })?;
        if let Some(note) = &self.note {
            results.insert("a".to_string(), lock(note).element.msg_value(msg)?);
        }
        Ok(named(&name, results))
    }
}

#[pymethods]
impl Chord {
    #[new]
    #[pyo3(signature = (note=None, name=None))]
    fn py_new(note: Option<&PyAny>, name: Option<String>) -> PyResult<Self> {
        let mut chord = Chord::new();
        chord.set_note_object(note)?;
        chord.name = name_or_auto(name, Self::TYPE);
        Ok(chord)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn MixType(py: Python<'_>) -> PyObject {
        py.get_type::<MixType>().into_py(py)
    }

    #[pyo3(name = "set_name")]
    fn py_set_name(&mut self, name: String) {
        self.name = name;
    }

    #[pyo3(name = "get_note")]
    fn py_get_note(&self, py: Python<'_>) -> Option<PyObject> {
        self.note
            .as_ref()
            .and_then(|n| lock(n).element.py_object(py))
    }

    #[getter(_a)]
    fn py_a(&self, py: Python<'_>) -> Option<PyObject> {
        self.py_get_note(py)
    }

    #[pyo3(name = "set_note", signature = (note))]
    fn py_set_note(&mut self, note: Option<&PyAny>) -> PyResult<()> {
        self.set_note_object(note)
    }

    #[pyo3(name = "set_a", signature = (note))]
    fn py_set_a(&mut self, note: Option<&PyAny>) -> PyResult<()> {
        self.set_note_object(note)
    }

    /// Return a new Chord for `(octave, root, chord_type)`.
    #[pyo3(name = "make_a_chord", signature = (chord, mix=None, pluck=true))]
    fn py_make_a_chord(
        &self,
        py: Python<'_>,
        chord: (i32, String, String),
        mix: Option<&PyAny>,
        pluck: bool,
    ) -> PyResult<Chord> {
        chord_object(py, &chord, mix, pluck)
    }

    /// Rebuild this chord from a dump, replacing its name and note.
    fn note_factory_hier_db(&mut self, py: Python<'_>, data: &PyAny) -> PyResult<()> {
        let object = object_from_dump(py, &py_to_value(data)?)?;
        let object = object.as_ref(py);
        self.name = object.call_method0("get_name")?.extract()?;
        self.set_note_object(Some(object))
    }
}

fn chord_object(
    py: Python<'_>,
    (octave, root, quality): &(i32, String, String),
    mix: Option<&PyAny>,
    pluck: bool,
) -> PyResult<Chord> {
    let mix = match mix {
        None => MixType::SUM,
        Some(mix) => mix.extract().map_err(|_| value_err("Invalid mix type"))?,
    };
    let dump = chord_dump(*octave, root, quality, mix, pluck, false).map_err(value_err)?;
    let mut chord = Chord::new();
    chord.set_note_object(Some(object_from_dump(py, &dump)?.as_ref(py)))?;
    chord.name = format!("{}{}{}", octave, root, quality);
    Ok(chord)
}

// ===========================================================================
// Instrument
// ===========================================================================

enum InstrumentNote {
    Chord(Chord),
    Object(PyElement),
}

impl InstrumentNote {
    fn element(&self) -> &dyn AudioElement {
        match self {
            InstrumentNote::Chord(chord) => chord,
            InstrumentNote::Object(object) => object,
        }
    }

    fn element_mut(&mut self) -> &mut dyn AudioElement {
        match self {
            InstrumentNote::Chord(chord) => chord,
            InstrumentNote::Object(object) => object,
        }
    }
}

/// Named, ordered collection of chords
#[pyclass(subclass, module = "sonor")]
pub struct Instrument {
    name: String,
    notes: IndexMap<String, InstrumentNote>,
}

impl Instrument {
    /// Type identifier.
    pub const TYPE: &'static str = "Instrument";

    /// Create a new Instrument
    pub fn new() -> Self {
        Self::new_with_name(auto_name(Self::TYPE))
    }

    /// Create a new Instrument with the given name
    pub fn new_with_name(name: String) -> Self {
        Instrument {
            name,
            notes: IndexMap::new(),
        }
    }

    /// Add a chord under `name`, replacing any previous one.
    pub fn add_note(&mut self, note: Chord, name: String) {
        self.notes.insert(name, InstrumentNote::Chord(note));
    }

    /// Get a handle to a chord by name (see [`Chord`] on cloning).
    pub fn get_note(&self, name: &str) -> Option<Chord> {
        self.get_chord(name).cloned()
    }

    /// Add a chord to the instrument
    pub fn add_chord(&mut self, name: String, chord: Chord) {
        self.add_note(chord, name);
    }

    /// Get a chord by name
    pub fn get_chord(&self, name: &str) -> Option<&Chord> {
        match self.notes.get(name) {
            Some(InstrumentNote::Chord(chord)) => Some(chord),
            _ => None,
        }
    }

    /// Get a mutable chord by name
    pub fn get_chord_mut(&mut self, name: &str) -> Option<&mut Chord> {
        match self.notes.get_mut(name) {
            Some(InstrumentNote::Chord(chord)) => Some(chord),
            _ => None,
        }
    }

    /// Names of all notes, in the order they were added.
    pub fn get_note_lst(&self) -> Vec<String> {
        self.notes.keys().cloned().collect()
    }

    pub fn get_name(&self) -> &str {
        &self.name
    }

    pub fn get_type(&self) -> &'static str {
        Self::TYPE
    }

    /// Create and add a chord for every `(octave, root, quality)`.
    pub fn make_from_chords(
        &mut self,
        chords: &[(i32, &str, &str)],
        mix: MixType,
        pluck: bool,
    ) -> Result<(), Box<dyn Error>> {
        for &(octave, root, quality) in chords {
            let mut chord = Chord::new();
            chord.make_a_chord_with(octave, root, quality, mix, pluck)?;
            let name = chord.name.clone();
            self.add_note(chord, name);
        }
        Ok(())
    }

    /// Serialize the instrument in sono's nested format.
    pub fn dump_value(&self) -> Value {
        let mut dump = json!({"get_type": Self::TYPE, "get_name": self.name});
        for (key, note) in &self.notes {
            dump[key.as_str()] = note.element().dump_value();
        }
        dump
    }

    /// Add the chords of an instrument dump.
    ///
    /// Fails without changes if a name is taken and `force` is false.
    pub fn instrument_factory(&mut self, dump: &Value, force: bool) -> Result<(), String> {
        let chords = self.chords_in_dump(dump, force)?;
        for (key, value) in chords {
            let chord = Chord::from_dump(value)?;
            self.add_note(chord, key.to_string());
        }
        Ok(())
    }

    fn chords_in_dump<'a>(
        &self,
        dump: &'a Value,
        force: bool,
    ) -> Result<Vec<(&'a str, &'a Value)>, String> {
        if dump["get_type"] != Self::TYPE {
            return Err("instrument_factory requires type 'Instrument' at top".to_string());
        }
        let mut chords = Vec::new();
        for (key, value) in dump.as_object().into_iter().flatten() {
            if key == "get_name" || key == "get_type" || value["get_type"] != Chord::TYPE {
                continue;
            }
            if !force && self.notes.contains_key(key) {
                return Err(format!(
                    "instrument_factory Chord collision for '{}', use force to replace",
                    key
                ));
            }
            chords.push((key.as_str(), value));
        }
        Ok(chords)
    }

    fn add_object(&mut self, note: &PyAny, name: Option<String>) -> PyResult<()> {
        if !is_element(note) {
            return Err(value_err(
                "object assignment as Chord has no attribute sample()",
            ));
        }
        let key = match name.filter(|n| !n.is_empty()) {
            Some(name) => name,
            None => note.call_method0("get_name")?.extract()?,
        };
        self.notes
            .insert(key, InstrumentNote::Object(PyElement::new(note)));
        Ok(())
    }
}

impl Default for Instrument {
    fn default() -> Self {
        Self::new()
    }
}

#[pymethods]
impl Instrument {
    #[new]
    #[pyo3(signature = (instrument=None, name=None))]
    fn py_new(instrument: Option<&PyDict>, name: Option<String>) -> PyResult<Self> {
        let mut result = Self::new_with_name(name_or_auto(name, Self::TYPE));
        for (key, note) in instrument.into_iter().flatten() {
            let key = key.extract()?;
            result
                .notes
                .insert(key, InstrumentNote::Object(PyElement::new(note)));
        }
        Ok(result)
    }

    #[pyo3(name = "get_type")]
    fn py_get_type(&self) -> &'static str {
        Self::TYPE
    }

    #[pyo3(name = "get_name")]
    fn py_get_name(&self) -> &str {
        &self.name
    }

    #[getter(_name)]
    fn py_name_attr(&self) -> &str {
        &self.name
    }

    #[pyo3(name = "get_note_lst")]
    fn py_get_note_lst(&self) -> Vec<String> {
        self.get_note_lst()
    }

    #[pyo3(name = "add_note", signature = (note, name=None))]
    fn py_add_note(&mut self, note: &PyAny, name: Option<String>) -> PyResult<()> {
        self.add_object(note, name)
    }

    #[pyo3(name = "get_note")]
    fn py_get_note(&self, py: Python<'_>, note: &str) -> PyResult<Option<PyObject>> {
        Ok(match self.notes.get(note) {
            None => None,
            Some(InstrumentNote::Object(object)) => Some(object.object().clone_ref(py)),
            Some(InstrumentNote::Chord(chord)) => Some(Py::new(py, chord.clone())?.into_py(py)),
        })
    }

    #[pyo3(name = "make_from_chords", signature = (chords_lst, mix=None, pluck=true))]
    fn py_make_from_chords(
        &mut self,
        py: Python<'_>,
        chords_lst: Vec<(i32, String, String)>,
        mix: Option<&PyAny>,
        pluck: bool,
    ) -> PyResult<()> {
        for spec in &chords_lst {
            let chord = Py::new(py, chord_object(py, spec, mix, pluck)?)?;
            self.add_object(chord.as_ref(py), None)?;
        }
        Ok(())
    }

    #[pyo3(name = "msg")]
    fn py_msg(&mut self, py: Python<'_>, msg: &PyAny) -> PyResult<PyObject> {
        let msg = py_to_value(msg)?;
        let results = run_commands(&self.name, &msg, |cmd, _| {
            Ok(match cmd {
                "get_name" => Some(json!(self.name)),
                "get_type" => Some(json!(Self::TYPE)),
                "get_note_lst" => Some(json!(self.get_note_lst())),
                _ => None,
            })
        })
        .map_err(value_err)?;
        let mut results = named(&self.name, results);
        // Like sono, only forward messages that address the instrument itself
        if msg.get(&self.name).is_some() {
            for (key, note) in &mut self.notes {
                let result = note.element_mut().msg_value(&msg);
                pybridge::check()?;
                results[key.as_str()] = result.map_err(value_err)?;
            }
        }
        pybridge::value_to_py(py, &results)
    }

    #[pyo3(name = "dump")]
    fn py_dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = self.dump_value();
        pybridge::check()?;
        pybridge::value_to_py(py, &dump)
    }

    #[pyo3(name = "instrument_factory", signature = (instr_dump, force=true))]
    fn py_instrument_factory(
        &mut self,
        py: Python<'_>,
        instr_dump: &PyAny,
        force: bool,
    ) -> PyResult<()> {
        let dump = py_to_value(instr_dump)?;
        let mut chords = Vec::new();
        for (key, value) in self.chords_in_dump(&dump, force).map_err(value_err)? {
            chords.push((key.to_string(), object_from_dump(py, value)?));
        }
        for (key, chord) in chords {
            self.add_object(chord.as_ref(py), Some(key))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omit_is_parsed_and_removed() {
        assert_eq!(parse_omit("maj7(omit5)/E"), ("maj7/E".to_string(), vec![7]));
        assert_eq!(parse_omit("9(omit3, 5)"), ("9".to_string(), vec![3, 4, 7]));
        assert_eq!(parse_omit("major"), ("major".to_string(), vec![]));
        assert_eq!(
            parse_omit("major(omit)"),
            ("major(omit)".to_string(), vec![])
        );
    }

    #[test]
    fn set_order_matches_cpython() {
        // list({0, 11, 4, 7}) and list({0, 17, 4, 7, 10, 14}) built by insertion
        assert_eq!(python_set_order(&[0, 4, 7, 11]), vec![0, 11, 4, 7]);
        assert_eq!(
            python_set_order(&[0, 4, 7, 10, 14, 17]),
            vec![0, 4, 7, 10, 14, 17]
        );
    }

    #[test]
    fn chord_round_trips_through_dump() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "m7(omit5)/G", true).unwrap();
        let mut copy = Chord::from_dump(&chord.dump_value()).unwrap();
        assert_eq!(copy.dump_value(), chord.dump_value());
        chord.set_on();
        copy.set_on();
        for _ in 0..1000 {
            assert_eq!(chord.sample(), copy.sample());
        }
    }
}
