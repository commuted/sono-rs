//! Python classes of chords and instruments.

use crate::bridge::{check, child_object, is_element, node_methods, py_to_value};
use crate::bridge::{value_err, value_to_py, wrapper, PyElement, Wrapper};
use crate::elements::*;
use indexmap::IndexMap;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use serde_json::{json, Value};
use sonor::binding::Node;
use sonor::binding::{build_node, chord_dump, chords_in_dump, name_or_auto, named, run_commands};
use sonor::music;
use sonor::protocol::AudioElement;

/// Rebuild an element tree from a dump. Every node becomes a Python object, so
/// that Python code can inspect and modify the tree.
pub(crate) fn object_from_dump(py: Python<'_>, dump: &Value) -> PyResult<PyObject> {
    let node = build_node(dump, &mut |child| {
        let object = object_from_dump(py, child).map_err(|e| e.value(py).to_string())?;
        Ok(Box::new(PyElement::new(object.as_ref(py))))
    });
    macro_rules! to_object {
        ($node:expr, $($t:ident),+) => {
            match $node { $(Node::$t(e) => Py::new(py, $t(e))?.into_py(py)),+ }
        };
    }
    Ok(to_object!(
        node.map_err(value_err)?,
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
    ))
}

// ===========================================================================
// Chord
// ===========================================================================

/// How `make_a_chord` combines the notes of a chord.
#[pyclass(module = "sonor")]
#[allow(clippy::upper_case_acronyms)]
#[derive(Clone, Copy)]
pub enum MixType {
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

wrapper!(
    /// An element tree playable as one note
    ///
    /// `set_on()` starts the chord with a 2 ms fade-in. Restarting a chord that is
    /// still sounding fades the old sound out while the new one fades in; call
    /// `set_off()` first to start without it, for example when rendering the same
    /// chord to several files.
    Chord,
    music::Chord
);
node_methods!(Chord);

impl Chord {
    fn set_object(&mut self, note: Option<&PyAny>) -> PyResult<()> {
        let element = match note {
            None => None,
            Some(note) if !is_element(note) => {
                return Err(value_err(
                    "object assignment to Chord has no attribute sample()",
                ))
            }
            // A chord as note means: play what that chord plays
            Some(note) => match note.extract::<PyRef<'_, Chord>>() {
                Ok(chord) => chord.get_note(note.py()),
                Err(_) => Some(note.into_py(note.py())),
            },
        };
        self.0.set_note(element.map(|element| {
            Python::with_gil(|py| {
                Box::new(PyElement::new(element.as_ref(py))) as Box<dyn AudioElement>
            })
        }));
        Ok(())
    }

    fn make(
        py: Python<'_>,
        (octave, root, quality): &(i32, String, String),
        mix: Option<&PyAny>,
        pluck: bool,
    ) -> PyResult<Chord> {
        let mix = match mix.map(|mix| mix.extract()) {
            None | Some(Ok(MixType::SUM)) => music::MixType::SUM,
            Some(Ok(MixType::MIX)) => music::MixType::MIX,
            Some(Err(_)) => return Err(value_err("Invalid mix type")),
        };
        let dump = chord_dump(*octave, root, quality, mix, pluck, false).map_err(value_err)?;
        let mut chord = Chord(music::Chord::new());
        chord.set_object(Some(object_from_dump(py, &dump)?.as_ref(py)))?;
        chord.set_name(format!("{}{}{}", octave, root, quality));
        Ok(chord)
    }
}

#[pymethods]
impl Chord {
    #[new]
    #[pyo3(signature = (note=None, name=None))]
    fn new(note: Option<&PyAny>, name: Option<String>) -> PyResult<Self> {
        let mut chord = Chord(music::Chord::new());
        chord.set_object(note)?;
        chord.set_name(name_or_auto(name, music::Chord::TYPE));
        Ok(chord)
    }

    #[classattr]
    #[allow(non_snake_case)]
    fn MixType(py: Python<'_>) -> PyObject {
        py.get_type::<MixType>().into_py(py)
    }

    fn set_name(&mut self, name: String) {
        self.0.set_name(name);
    }

    fn get_note(&self, py: Python<'_>) -> Option<PyObject> {
        self.0.with_element(|e| child_object(py, Some(e))).flatten()
    }

    #[getter]
    fn _a(&self, py: Python<'_>) -> Option<PyObject> {
        self.get_note(py)
    }

    #[pyo3(signature = (note))]
    fn set_note(&mut self, note: Option<&PyAny>) -> PyResult<()> {
        self.set_object(note)
    }

    #[pyo3(signature = (note))]
    fn set_a(&mut self, note: Option<&PyAny>) -> PyResult<()> {
        self.set_object(note)
    }

    /// Return a new Chord for `(octave, root, chord_type)`.
    #[pyo3(signature = (chord, mix=None, pluck=true))]
    fn make_a_chord(
        &self,
        py: Python<'_>,
        chord: (i32, String, String),
        mix: Option<&PyAny>,
        pluck: bool,
    ) -> PyResult<Chord> {
        Self::make(py, &chord, mix, pluck)
    }

    /// Rebuild this chord from a dump, replacing its name and note.
    fn note_factory_hier_db(&mut self, py: Python<'_>, data: &PyAny) -> PyResult<()> {
        let object = object_from_dump(py, &py_to_value(data)?)?;
        let object = object.as_ref(py);
        self.set_name(object.call_method0("get_name")?.extract()?);
        self.set_object(Some(object))
    }
}

// ===========================================================================
// Instrument
// ===========================================================================

/// Named, ordered collection of chords
///
/// Unlike its counterpart in Rust, it can hold elements other than chords.
#[pyclass(subclass, module = "sonor")]
pub struct Instrument {
    name: String,
    notes: IndexMap<String, PyElement>,
}

impl Instrument {
    pub(crate) fn dump_value(&self) -> Value {
        let mut dump = json!({"get_type": music::Instrument::TYPE, "get_name": self.name});
        for (key, note) in &self.notes {
            dump[key.as_str()] = note.dump_value();
        }
        dump
    }
}

#[pymethods]
impl Instrument {
    #[new]
    #[pyo3(signature = (instrument=None, name=None))]
    fn new(instrument: Option<&PyDict>, name: Option<String>) -> PyResult<Self> {
        let mut notes = IndexMap::new();
        for (key, note) in instrument.into_iter().flatten() {
            notes.insert(key.extract()?, PyElement::new(note));
        }
        let name = name_or_auto(name, music::Instrument::TYPE);
        Ok(Instrument { name, notes })
    }

    fn get_type(&self) -> &'static str {
        music::Instrument::TYPE
    }

    fn get_name(&self) -> &str {
        &self.name
    }

    #[getter]
    fn _name(&self) -> &str {
        &self.name
    }

    fn get_note_lst(&self) -> Vec<String> {
        self.notes.keys().cloned().collect()
    }

    #[pyo3(signature = (note, name=None))]
    fn add_note(&mut self, note: &PyAny, name: Option<String>) -> PyResult<()> {
        if !is_element(note) {
            return Err(value_err(
                "object assignment as Chord has no attribute sample()",
            ));
        }
        let key = match name.filter(|n| !n.is_empty()) {
            Some(name) => name,
            None => note.call_method0("get_name")?.extract()?,
        };
        self.notes.insert(key, PyElement::new(note));
        Ok(())
    }

    fn get_note(&self, py: Python<'_>, note: &str) -> Option<PyObject> {
        self.notes.get(note).map(|n| n.object().clone_ref(py))
    }

    #[pyo3(signature = (chords_lst, mix=None, pluck=true))]
    fn make_from_chords(
        &mut self,
        py: Python<'_>,
        chords_lst: Vec<(i32, String, String)>,
        mix: Option<&PyAny>,
        pluck: bool,
    ) -> PyResult<()> {
        for spec in &chords_lst {
            let chord = Py::new(py, Chord::make(py, spec, mix, pluck)?)?;
            self.add_note(chord.as_ref(py), None)?;
        }
        Ok(())
    }

    fn msg(&mut self, py: Python<'_>, msg: &PyAny) -> PyResult<PyObject> {
        let msg = py_to_value(msg)?;
        let results = run_commands(&self.name, &msg, |cmd, _| {
            Ok(match cmd {
                "get_name" => Some(json!(self.name)),
                "get_type" => Some(json!(self.get_type())),
                "get_note_lst" => Some(json!(self.get_note_lst())),
                _ => None,
            })
        })
        .map_err(value_err)?;
        let mut results = named(&self.name, results);
        // Like sono, only forward messages that address the instrument itself
        if msg.get(&self.name).is_some() {
            for (key, note) in &mut self.notes {
                let result = note.msg_value(&msg);
                check()?;
                results[key.as_str()] = result.map_err(value_err)?;
            }
        }
        value_to_py(py, &results)
    }

    fn dump(&self, py: Python<'_>) -> PyResult<PyObject> {
        let dump = self.dump_value();
        check()?;
        value_to_py(py, &dump)
    }

    #[pyo3(signature = (instr_dump, force=true))]
    fn instrument_factory(
        &mut self,
        py: Python<'_>,
        instr_dump: &PyAny,
        force: bool,
    ) -> PyResult<()> {
        let dump = py_to_value(instr_dump)?;
        let taken = |name: &str| self.notes.contains_key(name);
        let mut chords = Vec::new();
        for (key, value) in
            chords_in_dump(&dump, if force { None } else { Some(&taken) }).map_err(value_err)?
        {
            chords.push((key.to_string(), object_from_dump(py, value)?));
        }
        for (key, chord) in chords {
            self.add_note(chord.as_ref(py), Some(key))?;
        }
        Ok(())
    }
}
