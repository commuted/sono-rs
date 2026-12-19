//! Python class of the analysis utilities.

use crate::bridge::{check, py_to_value, value_err, value_to_py};
use crate::music::{object_from_dump, Chord};
use pyo3::exceptions::{PyFileNotFoundError, PyTypeError};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict, PyString};
use serde_json::Value;
use sonor::binding::Analysis;
use sonor::util::{AnalysisOptions, Component};
use std::error::Error;

fn numpy(py: Python<'_>) -> PyResult<&PyModule> {
    PyModule::import(py, "numpy")
}

fn to_array(py: Python<'_>, values: Vec<f64>) -> PyResult<PyObject> {
    Ok(numpy(py)?.call_method1("array", (values,))?.into_py(py))
}

/// Interleaved samples and channel count of a 1-D or (samples, channels) array.
fn samples_from_array(audio: &PyAny) -> PyResult<(Vec<f64>, u16)> {
    let np = numpy(audio.py())?;
    let array = np.call_method1("asarray", (audio, "<f8"))?;
    let channels = match array.getattr("shape")?.extract::<Vec<usize>>()?[..] {
        [_] => 1,
        [_, channels] => channels,
        _ => return Err(value_err("Audio array must have 1 or 2 dimensions")),
    };
    let channels = u16::try_from(channels).map_err(|_| value_err("Too many channels"))?;
    let bytes: &PyBytes = array.call_method0("tobytes")?.downcast()?;
    let samples = bytes
        .as_bytes()
        .chunks_exact(8)
        .map(|b| f64::from_le_bytes(b.try_into().expect("chunk of 8 bytes")))
        .collect();
    Ok((samples, channels))
}

/// Build the analyzed chord out of Python objects.
fn analysis_to_py(py: Python<'_>, (dump, metadata): Analysis) -> PyResult<(PyObject, PyObject)> {
    Ok((
        object_from_dump(py, &dump)?,
        value_to_py(py, &Value::Object(metadata))?,
    ))
}

fn file_error(path: &str, error: Box<dyn Error>) -> PyErr {
    if std::path::Path::new(path).exists() {
        value_err(error.to_string())
    } else {
        PyFileNotFoundError::new_err(format!("{}: {}", error, path))
    }
}

type Fix = fn(&mut sonor::music::Chord) -> Result<(), Box<dyn Error>>;

/// Apply a phase fix to a chord, reporting errors from Python elements.
fn fix_chord(chord: &mut Chord, fix: Fix) -> PyResult<()> {
    let result = fix(&mut chord.0);
    check()?;
    result.map_err(|e| value_err(e.to_string()))
}

/// Negative sizes become 0, which `AnalysisOptions::check` rejects.
fn options(num_waves: i64, fft_size: i64, name: &str, pluck: bool) -> AnalysisOptions {
    AnalysisOptions {
        num_waves: num_waves.max(0) as usize,
        fft_size: fft_size.max(0) as usize,
        name: name.to_string(),
        pluck,
    }
}

fn check_same_length(a: &[f64], b: &[f64]) -> PyResult<()> {
    if a.len() != b.len() {
        return Err(value_err("arrays must have the same length"));
    }
    Ok(())
}

/// Phase alignment and conversion of recordings to chords
#[pyclass(module = "sonor")]
pub struct Util {}

#[pymethods]
impl Util {
    #[new]
    fn new() -> Self {
        Util {}
    }

    #[staticmethod]
    fn fix_pop(chord: &mut Chord) -> PyResult<()> {
        fix_chord(chord, sonor::Util::fix_pop)
    }

    #[staticmethod]
    fn min_derivative(chord: &mut Chord) -> PyResult<()> {
        fix_chord(chord, sonor::Util::min_derivative)
    }

    #[staticmethod]
    fn spread_phases(n: usize) -> Vec<f64> {
        sonor::Util::spread_phases(n)
    }

    /// Append the names of all SoundElements in `dump` to `names`.
    #[staticmethod]
    fn _collect_sound_element_names(dump: &PyAny, names: &PyAny) -> PyResult<()> {
        let mut elements = Vec::new();
        sonor::Util::collect_sound_elements(&py_to_value(dump)?, &mut elements);
        for (name, _, _) in elements {
            names.call_method1("append", (name,))?;
        }
        Ok(())
    }

    /// Append (name, frequency, scale) of all SoundElements in `dump`.
    #[staticmethod]
    fn _collect_sound_element_data(dump: &PyAny, data: &PyAny) -> PyResult<()> {
        let mut elements = Vec::new();
        sonor::Util::collect_sound_elements(&py_to_value(dump)?, &mut elements);
        for element in elements {
            data.call_method1("append", (element,))?;
        }
        Ok(())
    }

    #[staticmethod]
    fn _absolute_threshold_of_hearing(f: f64) -> f64 {
        sonor::Util::absolute_threshold_of_hearing(f)
    }

    #[staticmethod]
    fn _freq_to_bark(f: f64) -> f64 {
        sonor::Util::freq_to_bark(f)
    }

    #[staticmethod]
    fn _bark_to_freq(z: f64) -> f64 {
        sonor::Util::bark_to_freq(z)
    }

    #[staticmethod]
    fn _get_critical_band(f: f64) -> usize {
        sonor::Util::get_critical_band(f)
    }

    #[staticmethod]
    fn _spreading_function_db(dz: f64, masker_level: f64) -> f64 {
        sonor::Util::spreading_function_db(dz, masker_level)
    }

    #[staticmethod]
    #[pyo3(signature = (spectrum_db, bin_index, window_size=3))]
    fn _estimate_tonality(
        spectrum_db: Vec<f64>,
        bin_index: usize,
        window_size: usize,
    ) -> PyResult<f64> {
        if bin_index >= spectrum_db.len() {
            return Err(pyo3::exceptions::PyIndexError::new_err(
                "bin_index out of range",
            ));
        }
        Ok(sonor::Util::estimate_tonality(
            &spectrum_db,
            bin_index,
            window_size,
        ))
    }

    #[staticmethod]
    #[pyo3(signature = (frequencies, spectrum_db, sample_rate=None))]
    fn _calculate_masking_threshold(
        py: Python<'_>,
        frequencies: Vec<f64>,
        spectrum_db: Vec<f64>,
        sample_rate: Option<f64>,
    ) -> PyResult<PyObject> {
        let _ = sample_rate; // accepted for compatibility, unused in sono too
        check_same_length(&frequencies, &spectrum_db)?;
        to_array(
            py,
            sonor::Util::calculate_masking_threshold(&frequencies, &spectrum_db),
        )
    }

    #[staticmethod]
    #[pyo3(signature = (frequencies, spectrum_db, sample_rate=None))]
    fn _calculate_smr(
        py: Python<'_>,
        frequencies: Vec<f64>,
        spectrum_db: Vec<f64>,
        sample_rate: Option<f64>,
    ) -> PyResult<PyObject> {
        let _ = sample_rate;
        check_same_length(&frequencies, &spectrum_db)?;
        to_array(py, sonor::Util::calculate_smr(&frequencies, &spectrum_db))
    }

    #[staticmethod]
    fn _read_wav_file(py: Python<'_>, filepath: &str) -> PyResult<(PyObject, u32, u16)> {
        let (audio, sample_rate, channels) =
            sonor::Util::read_wav_file(filepath).map_err(|e| file_error(filepath, e))?;
        Ok((to_array(py, audio)?, sample_rate, channels))
    }

    #[staticmethod]
    #[pyo3(signature = (audio, sample_rate, fft_size=4096))]
    fn _analyze_spectrum(
        py: Python<'_>,
        audio: &PyAny,
        sample_rate: u32,
        fft_size: usize,
    ) -> PyResult<(PyObject, PyObject, PyObject)> {
        if fft_size < 2 {
            return Err(value_err("FFT size must be at least 2"));
        }
        let (audio, _) = samples_from_array(audio)?;
        let (frequencies, magnitude_db, phases) =
            sonor::Util::analyze_spectrum(&audio, sample_rate, fft_size);
        Ok((
            to_array(py, frequencies)?,
            to_array(py, magnitude_db)?,
            to_array(py, phases)?,
        ))
    }

    #[staticmethod]
    fn _select_frequencies_psychoacoustic(
        frequencies: Vec<f64>,
        magnitude_db: Vec<f64>,
        phases: Vec<f64>,
        sample_rate: f64,
        num_waves: usize,
    ) -> PyResult<Vec<Component>> {
        let _ = sample_rate;
        check_same_length(&frequencies, &magnitude_db)?;
        check_same_length(&frequencies, &phases)?;
        let spectrum = (frequencies, magnitude_db, phases);
        Ok(sonor::Util::select_frequencies_psychoacoustic(
            &spectrum, num_waves,
        ))
    }

    #[staticmethod]
    #[pyo3(signature = (components, sample_rate, name="wav_sound", pluck=true))]
    fn _create_sound_from_components(
        py: Python<'_>,
        components: Vec<Component>,
        sample_rate: u32,
        name: &str,
        pluck: bool,
    ) -> PyResult<PyObject> {
        let dump = sonor::Util::components_dump(&components, sample_rate, name, pluck)
            .map_err(value_err)?;
        object_from_dump(py, &dump)
    }

    #[staticmethod]
    #[pyo3(signature = (input_path, num_waves=32, target_sample_rate=None, fft_size=4096, name="wav_chord", pluck=true))]
    fn wav_to_chord(
        py: Python<'_>,
        input_path: &str,
        num_waves: i64,
        target_sample_rate: Option<u32>,
        fft_size: i64,
        name: &str,
        pluck: bool,
    ) -> PyResult<(PyObject, PyObject)> {
        let options = options(num_waves, fft_size, name, pluck);
        options.check().map_err(value_err)?;
        let analysis = sonor::Util::analyze_file(input_path, target_sample_rate, &options)
            .map_err(|e| file_error(input_path, e))?;
        analysis_to_py(py, analysis)
    }

    #[staticmethod]
    #[pyo3(signature = (audio, sample_rate, num_waves=32, fft_size=4096, name="array_chord", pluck=true))]
    fn array_to_chord(
        py: Python<'_>,
        audio: &PyAny,
        sample_rate: u32,
        num_waves: i64,
        fft_size: i64,
        name: &str,
        pluck: bool,
    ) -> PyResult<(PyObject, PyObject)> {
        let (audio, channels) = samples_from_array(audio)?;
        let options = options(num_waves, fft_size, name, pluck);
        let analysis =
            sonor::Util::analyze_samples(audio, channels, sample_rate, "numpy_array", &options)
                .map_err(value_err)?;
        analysis_to_py(py, analysis)
    }

    #[staticmethod]
    #[pyo3(signature = (audio_bytes, sample_rate, sample_width=2, n_channels=1, num_waves=32, fft_size=4096, name="bytes_chord", pluck=true))]
    #[allow(clippy::too_many_arguments)]
    fn bytes_to_chord(
        py: Python<'_>,
        audio_bytes: &[u8],
        sample_rate: u32,
        sample_width: usize,
        n_channels: u16,
        num_waves: i64,
        fft_size: i64,
        name: &str,
        pluck: bool,
    ) -> PyResult<(PyObject, PyObject)> {
        let options = options(num_waves, fft_size, name, pluck);
        let analysis = sonor::Util::analyze_bytes(
            audio_bytes,
            sample_rate,
            sample_width,
            n_channels,
            &options,
        )
        .map_err(value_err)?;
        analysis_to_py(py, analysis)
    }

    #[staticmethod]
    #[pyo3(signature = (fileobj, num_waves=32, fft_size=4096, name="fileobj_chord", pluck=true))]
    fn fileobj_to_chord(
        py: Python<'_>,
        fileobj: &PyAny,
        num_waves: i64,
        fft_size: i64,
        name: &str,
        pluck: bool,
    ) -> PyResult<(PyObject, PyObject)> {
        let data: &PyBytes = fileobj.call_method0("read")?.downcast()?;
        let options = options(num_waves, fft_size, name, pluck);
        let analysis = sonor::Util::analyze_reader(data.as_bytes(), &options)
            .map_err(|e| value_err(e.to_string()))?;
        analysis_to_py(py, analysis)
    }

    /// Convert a path, NumPy array, PCM bytes or WAV file object to a Chord.
    #[staticmethod]
    #[pyo3(signature = (source, sample_rate=None, num_waves=32, fft_size=4096, name="audio_chord", pluck=true, **kwargs))]
    #[allow(clippy::too_many_arguments)]
    fn to_chord(
        py: Python<'_>,
        source: &PyAny,
        sample_rate: Option<u32>,
        num_waves: i64,
        fft_size: i64,
        name: &str,
        pluck: bool,
        kwargs: Option<&PyDict>,
    ) -> PyResult<(PyObject, PyObject)> {
        let option = |key: &str| match kwargs {
            Some(kwargs) => kwargs.get_item(key),
            None => Ok(None),
        };
        let is_path = source.is_instance_of::<PyString>() || source.hasattr("__fspath__")?;
        if is_path {
            let target = option("target_sample_rate")?;
            let target = target.map(|t| t.extract()).transpose()?.flatten();
            let path = source.str()?.to_str()?;
            return Self::wav_to_chord(py, path, num_waves, target, fft_size, name, pluck);
        }
        if source.is_instance(numpy(py)?.getattr("ndarray")?)? {
            let rate = sample_rate
                .ok_or_else(|| value_err("sample_rate is required for numpy array input"))?;
            return Self::array_to_chord(py, source, rate, num_waves, fft_size, name, pluck);
        }
        if let Ok(bytes) = source.downcast::<PyBytes>() {
            let rate =
                sample_rate.ok_or_else(|| value_err("sample_rate is required for bytes input"))?;
            let width = option("sample_width")?.map_or(Ok(2), |w| w.extract())?;
            let channels = option("n_channels")?.map_or(Ok(1), |c| c.extract())?;
            let bytes = bytes.as_bytes();
            return Self::bytes_to_chord(
                py, bytes, rate, width, channels, num_waves, fft_size, name, pluck,
            );
        }
        if source.hasattr("read")? {
            return Self::fileobj_to_chord(py, source, num_waves, fft_size, name, pluck);
        }
        Err(PyTypeError::new_err(format!(
            "Unsupported source type: {}",
            source.get_type().name()?
        )))
    }
}
