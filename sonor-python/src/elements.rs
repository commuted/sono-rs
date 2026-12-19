//! Python classes of the elements.

use crate::bridge::{check, child_object, element_methods, value_err, wrapper};
use crate::bridge::{PyElement, Wrapper};
use pyo3::exceptions::{PyFileNotFoundError, PyOSError};
use pyo3::prelude::*;
use sonor::protocol::AudioElement;
use sonor::{elements, filters, io_elements, modulation, oscillators};

fn wrap(object: &PyAny) -> Box<dyn AudioElement> {
    Box::new(PyElement::new(object))
}

// ===========================================================================
// Oscillators
// ===========================================================================

macro_rules! oscillator_methods {
    ($t:ident) => {
        element_methods!($t);

        #[pymethods]
        impl $t {
            fn get_frequency(&self) -> f64 {
                self.0.get_frequency()
            }

            fn set_frequency(&mut self, frequency: f64) -> PyResult<()> {
                self.0.set_frequency(frequency).map_err(value_err)
            }

            fn get_sample_rate(&self) -> i32 {
                self.0.get_sample_rate()
            }

            fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
                self.0.set_sample_rate(sample_rate).map_err(value_err)
            }

            fn get_phase(&self) -> f64 {
                self.0.get_phase()
            }

            fn set_phase(&mut self, phase: f64) {
                self.0.set_phase(phase);
            }

            fn set_init_phase(&mut self, phase: f64) {
                self.0.set_init_phase(phase);
            }

            #[getter]
            fn _frequency(&self) -> f64 {
                self.0.get_frequency()
            }

            #[getter]
            fn _sample_rate(&self) -> i32 {
                self.0.get_sample_rate()
            }

            #[getter]
            fn _phase(&self) -> f64 {
                self.0.get_phase()
            }

            #[getter]
            fn _phase_increment(&self) -> f64 {
                self.0.get_phase_increment()
            }

            #[getter]
            fn _on(&self) -> bool {
                self.0.is_on()
            }
        }
    };
}

wrapper!(
    /// Sine/triangle wave oscillator
    SoundElement,
    elements::SoundElement
);
oscillator_methods!(SoundElement);

#[pymethods]
impl SoundElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, name=None, phase=0.0, scale=1.0))]
    fn new(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> PyResult<Self> {
        elements::SoundElement::new(frequency, sample_rate, name, phase, scale)
            .map(Self)
            .map_err(value_err)
    }

    fn triangle(&mut self) -> f64 {
        self.0.triangle()
    }

    #[staticmethod]
    #[pyo3(signature = (key_no, steps_per_octave=12.0))]
    fn midi_note(key_no: f64, steps_per_octave: f64) -> f64 {
        440.0 * 2.0_f64.powf((key_no - 69.0) / steps_per_octave)
    }

    #[staticmethod]
    #[pyo3(signature = (frequency, steps_per_octave=12))]
    fn midi_key_from_freq(frequency: f64, steps_per_octave: i32) -> PyResult<f64> {
        elements::SoundElement::midi_key_from_freq(frequency, steps_per_octave).map_err(value_err)
    }

    fn set_frequency_to_midi_note(&mut self, midi_key_no: i32) -> f64 {
        self.0.set_frequency_to_midi_note(midi_key_no)
    }

    fn set_frequency_to_nearest_midi_note(&mut self, frequency: f64) -> PyResult<f64> {
        self.0
            .set_frequency_to_nearest_midi_note(frequency)
            .map_err(value_err)
    }
}

wrapper!(
    /// Sawtooth wave oscillator - rich in harmonics
    SawtoothElement,
    oscillators::SawtoothElement
);
oscillator_methods!(SawtoothElement);

#[pymethods]
impl SawtoothElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, name=None, phase=0.0, scale=1.0))]
    fn new(
        frequency: f64,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> PyResult<Self> {
        oscillators::SawtoothElement::new(frequency, sample_rate, name, phase, scale)
            .map(Self)
            .map_err(value_err)
    }
}

wrapper!(
    /// Square wave oscillator with pulse width modulation
    SquareElement,
    oscillators::SquareElement
);
oscillator_methods!(SquareElement);

#[pymethods]
impl SquareElement {
    #[new]
    #[pyo3(signature = (frequency=440.0, sample_rate=44100, duty_cycle=0.5, name=None, phase=0.0, scale=1.0))]
    fn new(
        frequency: f64,
        sample_rate: i32,
        duty_cycle: f64,
        name: Option<String>,
        phase: f64,
        scale: f64,
    ) -> PyResult<Self> {
        oscillators::SquareElement::new(frequency, sample_rate, duty_cycle, name, phase, scale)
            .map(Self)
            .map_err(value_err)
    }

    fn get_duty_cycle(&self) -> f64 {
        self.0.get_duty_cycle()
    }

    fn set_duty_cycle(&mut self, duty_cycle: f64) -> PyResult<()> {
        self.0.set_duty_cycle(duty_cycle).map_err(value_err)
    }
}

wrapper!(
    /// White noise generator. The same seed gives the same noise as in sono
    WhiteNoiseElement,
    oscillators::WhiteNoiseElement
);
element_methods!(WhiteNoiseElement);

#[pymethods]
impl WhiteNoiseElement {
    #[new]
    #[pyo3(signature = (sample_rate=44100, name=None, scale=1.0, seed=None))]
    fn new(
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
        seed: Option<i64>,
    ) -> PyResult<Self> {
        oscillators::WhiteNoiseElement::new(sample_rate, name, scale, seed)
            .map(Self)
            .map_err(value_err)
    }

    fn get_seed(&self) -> Option<i64> {
        self.0.get_seed()
    }

    #[pyo3(signature = (seed))]
    fn set_seed(&mut self, seed: Option<i64>) {
        self.0.set_seed(seed);
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _on(&self) -> bool {
        self.0.is_on()
    }
}

// ===========================================================================
// Combinators
// ===========================================================================

macro_rules! binary_element {
    ($(#[$doc:meta])* $t:ident, $default_scale:literal) => {
        wrapper!(
            $(#[$doc])*
            ///
            /// Like its inputs it has no on/off state of its own: after `set_off()`
            /// the inputs keep sounding until they settle at a zero crossing.
            $t,
            elements::$t
        );
        element_methods!($t);

        #[pymethods]
        impl $t {
            #[new]
            #[pyo3(signature = (a=None, b=None, name=None, scale=$default_scale))]
            fn new(
                a: Option<&PyAny>,
                b: Option<&PyAny>,
                name: Option<String>,
                scale: f64,
            ) -> PyResult<Self> {
                let a = PyElement::opt_child(a, elements::$t::TYPE)?;
                let b = PyElement::opt_child(b, elements::$t::TYPE)?;
                Ok(Self(elements::$t::new(a, b, name, scale)))
            }

            fn set_a(&mut self, a: &PyAny) -> PyResult<()> {
                self.0.set_a(PyElement::child(a, elements::$t::TYPE)?);
                Ok(())
            }

            fn set_b(&mut self, b: &PyAny) -> PyResult<()> {
                self.0.set_b(PyElement::child(b, elements::$t::TYPE)?);
                Ok(())
            }

            /// Names of the two inputs (None if unset).
            fn get_instances(&self) -> (Option<String>, Option<String>) {
                (
                    self.0.a().map(|a| a.get_name()),
                    self.0.b().map(|b| b.get_name()),
                )
            }

            #[getter]
            fn _a(&self, py: Python<'_>) -> Option<PyObject> {
                child_object(py, self.0.a())
            }

            #[getter]
            fn _b(&self, py: Python<'_>) -> Option<PyObject> {
                child_object(py, self.0.b())
            }
        }
    };
}

binary_element!(
    /// Multiply two audio elements (ring modulation, Z = A * B)
    MultiplyElements,
    1.0
);
binary_element!(
    /// Mix two audio elements (Z = A + B - A*B)
    MixElements,
    1.0
);
binary_element!(
    /// Sum two audio elements (Z = A + B)
    SumElements,
    0.5
);

wrapper!(
    /// Exponential decay envelope (Z = A * e^(-lambda*t)) ending after `stop` seconds
    ///
    /// `set_on()` and `sample_pluck()` both start the decay from full amplitude.
    /// A 2 ms fade-in and a linear 10 ms fade-out before `stop` keep both ends free
    /// of clicks. Restarting a Pluck that is still sounding fades the old sound out
    /// while the new one fades in; call `set_off()` first to start without it.
    Pluck,
    elements::Pluck
);
element_methods!(Pluck);

#[pymethods]
impl Pluck {
    #[new]
    #[pyo3(signature = (a=None, name=None, sample_rate=44100, stop=2.0, lambda_dc=0.03, scale=1.0))]
    fn new(
        a: Option<&PyAny>,
        name: Option<String>,
        sample_rate: i32,
        stop: f64,
        lambda_dc: f64,
        scale: f64,
    ) -> PyResult<Self> {
        let a = PyElement::opt_child(a, elements::Pluck::TYPE)?;
        elements::Pluck::try_new(a, name, scale, lambda_dc, stop, sample_rate)
            .map(Self)
            .map_err(value_err)
    }

    fn set_a(&mut self, a: &PyAny) -> PyResult<()> {
        self.0.set_a(PyElement::child(a, elements::Pluck::TYPE)?);
        Ok(())
    }

    fn get_lambda_dc(&self) -> f64 {
        self.0.get_lambda_dc()
    }

    fn set_lambda_dc(&mut self, lambda_dc: f64) -> PyResult<()> {
        self.0.set_lambda_dc(lambda_dc).map_err(value_err)
    }

    fn get_stop(&self) -> f64 {
        self.0.get_stop()
    }

    fn set_stop(&mut self, stop: f64) -> PyResult<()> {
        self.0.set_stop(stop).map_err(value_err)
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _a(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.a())
    }

    #[getter]
    fn _on(&self) -> bool {
        self.0.is_on()
    }
}

wrapper!(
    /// Fixed attenuation element
    FixedAttenuate,
    elements::FixedAttenuate
);
element_methods!(FixedAttenuate);

#[pymethods]
impl FixedAttenuate {
    #[new]
    #[pyo3(signature = (a=None, name=None, scale=1.0))]
    fn new(a: Option<&PyAny>, name: Option<String>, scale: f64) -> PyResult<Self> {
        let a = PyElement::opt_child(a, elements::FixedAttenuate::TYPE)?;
        Ok(Self(elements::FixedAttenuate::new(a, name, scale)))
    }

    fn set_a(&mut self, a: &PyAny) -> PyResult<()> {
        self.0
            .set_a(PyElement::child(a, elements::FixedAttenuate::TYPE)?);
        Ok(())
    }

    #[getter]
    fn _a(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.a())
    }
}

// ===========================================================================
// Modulation
// ===========================================================================

wrapper!(
    /// Low frequency oscillator for vibrato, tremolo and other modulation
    #[allow(clippy::upper_case_acronyms)]
    LFO,
    modulation::LFO
);
element_methods!(LFO);

#[pymethods]
impl LFO {
    #[new]
    #[pyo3(signature = (rate=5.0, depth=1.0, waveform="sine", sample_rate=44100, name=None, phase=0.0))]
    fn new(
        rate: f64,
        depth: f64,
        waveform: &str,
        sample_rate: i32,
        name: Option<String>,
        phase: f64,
    ) -> PyResult<Self> {
        modulation::LFO::new(rate, depth, waveform, sample_rate, name, phase)
            .map(Self)
            .map_err(value_err)
    }

    fn get_modulation_value(&mut self) -> f64 {
        AudioElement::sample(&mut self.0)
    }

    fn get_rate(&self) -> f64 {
        self.0.get_rate()
    }

    fn set_rate(&mut self, rate: f64) -> PyResult<()> {
        self.0.set_rate_rust(rate).map_err(value_err)
    }

    fn get_depth(&self) -> f64 {
        self.0.get_depth()
    }

    fn set_depth(&mut self, depth: f64) {
        self.0.set_depth_rust(depth);
    }

    fn get_waveform(&self) -> &'static str {
        self.0.get_waveform()
    }

    fn set_waveform(&mut self, waveform: &str) -> PyResult<()> {
        self.0.set_waveform_rust(waveform).map_err(value_err)
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _on(&self) -> bool {
        self.0.is_on()
    }
}

wrapper!(
    /// Frequency modulation: the modulator shifts the frequency of the carrier
    FrequencyModulation,
    modulation::FrequencyModulation
);
element_methods!(FrequencyModulation);

#[pymethods]
impl FrequencyModulation {
    #[new]
    #[pyo3(signature = (carrier, modulator, name=None))]
    fn new(
        carrier: Option<&PyAny>,
        modulator: Option<&PyAny>,
        name: Option<String>,
    ) -> PyResult<Self> {
        modulation::FrequencyModulation::try_new(carrier.map(wrap), modulator.map(wrap), name)
            .map(Self)
            .map_err(value_err)
    }

    fn get_base_frequency(&self) -> f64 {
        self.0.get_base_frequency()
    }

    fn set_base_frequency(&mut self, frequency: f64) -> PyResult<()> {
        self.0
            .set_base_frequency_rust(frequency)
            .map_err(value_err)?;
        check()
    }

    #[getter]
    fn _carrier(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.carrier())
    }

    #[getter]
    fn _modulator(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.modulator())
    }
}

wrapper!(
    /// Attack-decay-sustain-release envelope
    #[allow(clippy::upper_case_acronyms)]
    ADSR,
    modulation::ADSR
);
element_methods!(ADSR);

#[pymethods]
impl ADSR {
    #[new]
    #[pyo3(signature = (attack=0.01, decay=0.1, sustain=0.7, release=0.3, sample_rate=44100, name=None))]
    fn new(
        attack: f64,
        decay: f64,
        sustain: f64,
        release: f64,
        sample_rate: i32,
        name: Option<String>,
    ) -> PyResult<Self> {
        modulation::ADSR::new(attack, decay, sustain, release, sample_rate, name)
            .map(Self)
            .map_err(value_err)
    }

    fn trigger(&mut self) {
        AudioElement::set_on(&mut self.0);
    }

    fn release_envelope(&mut self) {
        AudioElement::set_off(&mut self.0);
    }

    fn get_modulation_value(&mut self) -> f64 {
        AudioElement::sample(&mut self.0)
    }

    fn get_state(&self) -> &'static str {
        self.0.get_state()
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _attack(&self) -> f64 {
        self.0.get_attack()
    }

    #[getter]
    fn _decay(&self) -> f64 {
        self.0.get_decay()
    }

    #[getter]
    fn _sustain(&self) -> f64 {
        self.0.get_sustain()
    }

    #[getter]
    fn _release(&self) -> f64 {
        self.0.get_release()
    }

    #[getter]
    fn _attack_samples(&self) -> i64 {
        self.0.get_attack_samples()
    }
}

wrapper!(
    /// A sound shaped by an envelope
    EnvelopedElement,
    modulation::EnvelopedElement
);
element_methods!(EnvelopedElement);

#[pymethods]
impl EnvelopedElement {
    #[new]
    #[pyo3(signature = (source, envelope, name=None))]
    fn new(source: Option<&PyAny>, envelope: Option<&PyAny>, name: Option<String>) -> Self {
        let (source, envelope) = (source.map(wrap), envelope.map(wrap));
        Self(modulation::EnvelopedElement::new(source, envelope, name))
    }

    #[getter]
    fn _source(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.source())
    }

    #[getter]
    fn _envelope(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.envelope())
    }
}

// ===========================================================================
// Filter
// ===========================================================================

wrapper!(
    /// Biquad filter
    ///
    /// Types: lowpass, highpass, bandpass, notch, peak, lowshelf, highshelf.
    BiquadFilter,
    filters::BiquadFilter
);
element_methods!(BiquadFilter);

#[pymethods]
impl BiquadFilter {
    #[new]
    #[pyo3(signature = (source, filter_type="lowpass", cutoff=1000.0, q=0.707, gain=0.0, sample_rate=44100, name=None))]
    fn new(
        source: Option<&PyAny>,
        filter_type: &str,
        cutoff: f64,
        q: f64,
        gain: f64,
        sample_rate: i32,
        name: Option<String>,
    ) -> PyResult<Self> {
        let source = source.map(wrap);
        filters::BiquadFilter::new(source, filter_type, cutoff, q, gain, sample_rate, name, 1.0)
            .map(Self)
            .map_err(value_err)
    }

    fn get_filter_type(&self) -> &'static str {
        self.0.get_filter_type()
    }

    fn set_filter_type(&mut self, filter_type: &str) -> PyResult<()> {
        self.0.set_filter_type_rust(filter_type).map_err(value_err)
    }

    fn get_cutoff(&self) -> f64 {
        self.0.get_cutoff()
    }

    fn set_cutoff(&mut self, cutoff: f64) -> PyResult<()> {
        self.0.set_cutoff_rust(cutoff).map_err(value_err)
    }

    fn get_q(&self) -> f64 {
        self.0.get_q()
    }

    fn set_q(&mut self, q: f64) -> PyResult<()> {
        self.0.set_q_rust(q).map_err(value_err)
    }

    fn get_gain(&self) -> f64 {
        self.0.get_gain()
    }

    fn set_gain(&mut self, gain: f64) {
        self.0.set_gain_rust(gain);
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _source(&self, py: Python<'_>) -> Option<PyObject> {
        child_object(py, self.0.source())
    }

    // Filter memory and coefficients, under sono's attribute names

    #[getter]
    fn _x1(&self) -> f64 {
        self.0.state()[0]
    }

    #[getter]
    fn _x2(&self) -> f64 {
        self.0.state()[1]
    }

    #[getter]
    fn _y1(&self) -> f64 {
        self.0.state()[2]
    }

    #[getter]
    fn _y2(&self) -> f64 {
        self.0.state()[3]
    }

    #[getter]
    fn _b0(&self) -> f64 {
        self.0.coefficients()[0]
    }

    #[getter]
    fn _b1(&self) -> f64 {
        self.0.coefficients()[1]
    }

    #[getter]
    fn _b2(&self) -> f64 {
        self.0.coefficients()[2]
    }

    #[getter]
    fn _a1(&self) -> f64 {
        self.0.coefficients()[3]
    }

    #[getter]
    fn _a2(&self) -> f64 {
        self.0.coefficients()[4]
    }
}

// ===========================================================================
// Input and output
// ===========================================================================

wrapper!(
    /// WAV file playback with start/stop control, looping and resampling
    ///
    /// The header is checked on construction; samples are loaded and converted to
    /// the target sample rate by the first `set_on()`.
    WAVFileElement,
    io_elements::WAVFileElement,
    fn check(&mut self) -> PyResult<()> {
        match self.0.take_error() {
            Some(error) => Err(PyOSError::new_err(error)),
            None => check(),
        }
    }
);
element_methods!(WAVFileElement);

#[pymethods]
impl WAVFileElement {
    #[new]
    #[pyo3(signature = (filepath, r#loop=false, sample_rate=44100, name=None, scale=1.0))]
    fn new(
        filepath: std::path::PathBuf,
        r#loop: bool,
        sample_rate: i32,
        name: Option<String>,
        scale: f64,
    ) -> PyResult<Self> {
        let path = filepath.to_string_lossy();
        io_elements::WAVFileElement::new(&path, r#loop, sample_rate, name, scale)
            .map(Self)
            .map_err(|e| {
                if filepath.exists() {
                    value_err(e)
                } else {
                    PyFileNotFoundError::new_err(e)
                }
            })
    }

    fn reset(&mut self) {
        self.0.reset();
    }

    fn get_position(&self) -> usize {
        self.0.get_position()
    }

    fn get_duration(&mut self) -> PyResult<usize> {
        let duration = self.0.get_duration();
        self.check()?;
        Ok(duration)
    }

    fn is_finished(&self) -> bool {
        self.0.is_finished()
    }

    fn get_filepath(&self) -> &str {
        self.0.get_filepath()
    }

    fn get_loop(&self) -> bool {
        self.0.get_loop()
    }

    fn set_loop(&mut self, r#loop: bool) {
        self.0.set_loop(r#loop);
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _on(&self) -> bool {
        self.0.is_on()
    }

    #[getter]
    fn _resample_ratio(&self) -> f64 {
        self.0.get_resample_ratio()
    }
}

wrapper!(
    /// Live audio input placeholder
    ///
    /// Has the full element interface but captures nothing and returns silence,
    /// exactly like sono's DeviceInputElement.
    DeviceInputElement,
    io_elements::DeviceInputElement
);
element_methods!(DeviceInputElement);

#[pymethods]
impl DeviceInputElement {
    #[new]
    #[pyo3(signature = (device_id=0, sample_rate=44100, channels=1, name=None, scale=1.0))]
    fn new(
        device_id: i32,
        sample_rate: i32,
        channels: i32,
        name: Option<String>,
        scale: f64,
    ) -> PyResult<Self> {
        io_elements::DeviceInputElement::new(device_id, sample_rate, channels, name, scale)
            .map(Self)
            .map_err(value_err)
    }

    fn get_device_id(&self) -> i32 {
        self.0.get_device_id()
    }

    fn get_channels(&self) -> i32 {
        self.0.get_channels()
    }

    fn get_sample_rate(&self) -> i32 {
        self.0.get_sample_rate()
    }

    fn set_sample_rate(&mut self, sample_rate: i32) -> PyResult<()> {
        self.0.set_sample_rate_rust(sample_rate).map_err(value_err)
    }

    #[getter]
    fn _on(&self) -> bool {
        self.0.is_on()
    }
}
