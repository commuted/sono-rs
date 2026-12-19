//! Psychoacoustic analysis utilities
//!
//! This module provides:
//! - WAV file analysis using psychoacoustic models
//! - FFT-based frequency analysis
//! - MPEG-style masking calculations
//! - Chord synthesis from audio
//! - Phase alignment utilities to prevent onset clicks

use crate::elements::check_sample_rate;
use crate::io_elements::{decode_wav, mix_to_mono};
use crate::music::Chord;
use crate::phases;
use crate::protocol::AudioElement;
use hound::WavReader;
use rustfft::{num_complex::Complex, FftPlanner};
use serde_json::{json, Map, Value};
use std::error::Error;
use std::f64::consts::PI;
use std::io::Read;

// =============================================================================
// MPEG-2 Psychoacoustic Model 2 Constants
// =============================================================================

/// Critical band edges in Hz (ISO/IEC 11172-3 Table D.1)
const CRITICAL_BAND_EDGES: [f64; 26] = [
    0.0, 100.0, 200.0, 300.0, 400.0, 510.0, 630.0, 770.0, 920.0, 1080.0, 1270.0, 1480.0, 1720.0,
    2000.0, 2320.0, 2700.0, 3150.0, 3700.0, 4400.0, 5300.0, 6400.0, 7700.0, 9500.0, 12000.0,
    15500.0, 20500.0,
];

/// Dynamic range assumed when relating a spectrum to dB SPL
const PEAK_SPL: f64 = 96.0;

/// A spectral component: (frequency in Hz, amplitude, phase in radians)
pub type Component = (f64, f64, f64);

/// Spectrum as (frequencies, magnitudes in dB, phases)
pub type Spectrum = (Vec<f64>, Vec<f64>, Vec<f64>);

/// Parameters of the audio-to-chord conversions
#[derive(Clone, Debug)]
pub struct AnalysisOptions {
    /// Number of sine partials to extract
    pub num_waves: usize,
    /// FFT window size
    pub fft_size: usize,
    /// Name of the generated chord and prefix of its elements
    pub name: String,
    /// Wrap the chord in a Pluck envelope
    pub pluck: bool,
}

impl AnalysisOptions {
    /// sono's defaults: 32 partials, 4096-point FFT, with pluck.
    pub fn new(name: &str) -> Self {
        AnalysisOptions {
            num_waves: 32,
            fft_size: 4096,
            name: name.to_string(),
            pluck: true,
        }
    }

    #[doc(hidden)]
    pub fn check(&self) -> Result<(), String> {
        if self.num_waves < 1 {
            return Err("Number of waves must be at least 1".to_string());
        }
        if self.fft_size < 256 {
            return Err("FFT size must be at least 256".to_string());
        }
        Ok(())
    }
}

/// Dump of the element tree to build, plus metadata about the analysis
#[doc(hidden)]
pub type Analysis = (Value, Map<String, Value>);

pub struct Util {}

impl Util {
    // =========================================================================
    // Phase alignment
    // =========================================================================

    /// Fix the pop/click at chord start by aligning the start phases.
    ///
    /// Spreads the phases of the chord's SoundElements, then adjusts them so
    /// that the chord starts at zero with zero slope, taking into account how
    /// loud each element is in the mix. Where that is impossible, as for a
    /// single note, it starts at zero with the smallest possible slope.
    ///
    /// Pluck and Chord fade in, which prevents clicks for any waveform. This is
    /// only needed in addition when that is not enough, or for elements that
    /// are played without either.
    ///
    /// # Arguments
    /// * `chord` - The Chord to fix
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn fix_pop(chord: &mut Chord) -> Result<(), Box<dyn Error>> {
        Self::align_phases(chord, phases::zero_start)
    }

    /// Fix the pop/click at chord start using derivative minimization.
    ///
    /// Like [`Util::fix_pop`], but among the phases with which the chord starts
    /// at zero with zero slope, it searches for those that keep the slope small
    /// over the first 2 ms. The start is softer, at the cost of an optimization.
    ///
    /// # Arguments
    /// * `chord` - The Chord to fix
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn min_derivative(chord: &mut Chord) -> Result<(), Box<dyn Error>> {
        Self::align_phases(chord, phases::smooth_start)
    }

    /// Send the phases through the chord's message interface. `set_init_phase`
    /// makes them persist through `set_on()`.
    fn align_phases(
        chord: &mut Chord,
        solve: impl Fn(&phases::Group) -> Vec<f64>,
    ) -> Result<(), Box<dyn Error>> {
        let mut msg = Map::new();
        for (name, phase) in phases::align(&chord.dump_value()["a"], solve) {
            msg.insert(name, json!({"set_init_phase": [phase]}));
        }
        if !msg.is_empty() {
            chord.msg_value(&Value::Object(msg))?;
        }
        Ok(())
    }

    /// Collect (name, frequency, scale) of every SoundElement in `dump`.
    #[doc(hidden)]
    pub fn collect_sound_elements(dump: &Value, elements: &mut Vec<(String, f64, f64)>) {
        if dump["get_type"] == "SoundElement" {
            elements.push((
                dump["get_name"].as_str().unwrap_or_default().to_string(),
                dump["get_frequency"].as_f64().unwrap_or(0.0),
                dump["get_scale"].as_f64().unwrap_or(0.0),
            ));
        }
        for key in ["a", "b"] {
            if dump[key].is_object() {
                Self::collect_sound_elements(&dump[key], elements);
            }
        }
    }

    /// Spread phases evenly across 2π for a given number of oscillators
    ///
    /// # Arguments
    /// * `n` - Number of oscillators
    ///
    /// # Returns
    /// * `Vec<f64>` - Vector of phases in radians
    pub fn spread_phases(n: usize) -> Vec<f64> {
        (0..n).map(|i| (2.0 * PI * i as f64) / n as f64).collect()
    }

    /// Adjust phases to make the sum of sin(phase) equal to zero
    ///
    /// All oscillators count as equally loud. [`Util::fix_pop`] does not use this
    /// function; it takes their levels into account.
    ///
    /// # Arguments
    /// * `phases` - Mutable vector of phases to adjust
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn adjust_phases_for_zero_start(phases: &mut [f64]) -> Result<(), Box<dyn Error>> {
        if phases.is_empty() {
            return Ok(());
        }

        // Calculate current sum of initial values
        let current_sum: f64 = phases.iter().map(|p| p.sin()).sum();

        // If already close to zero, no adjustment needed
        if current_sum.abs() < 1e-10 {
            return Ok(());
        }

        // Try adjusting the last phase
        let n = phases.len();
        let partial_sum: f64 = phases[..n - 1].iter().map(|p| p.sin()).sum();
        let target_sin = -partial_sum;

        if target_sin.abs() <= 1.0 {
            // Can solve with single phase adjustment
            phases[n - 1] = target_sin.asin();
        } else {
            // Need to adjust multiple phases
            let adjustment_per_phase = current_sum / n as f64;
            for phase in phases.iter_mut() {
                let current_val = phase.sin();
                let new_val = current_val - adjustment_per_phase;
                if new_val.abs() <= 1.0 {
                    *phase = new_val.asin();
                }
            }
        }

        Ok(())
    }

    // =========================================================================
    // MPEG-2 Psychoacoustic Model 2 Methods
    // =========================================================================

    /// Calculate the absolute threshold of hearing at frequency f (Hz).
    ///
    /// Based on the Terhardt formula used in MPEG audio psychoacoustic models.
    /// This represents the minimum sound pressure level (SPL) that can be
    /// perceived by the human ear at a given frequency.
    ///
    /// # Arguments
    /// * `f` - Frequency in Hz
    ///
    /// # Returns
    /// * Threshold in dB SPL
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let threshold = Util::absolute_threshold_of_hearing(1000.0);
    /// assert!(threshold < 10.0); // 1 kHz is very audible
    /// ```
    pub fn absolute_threshold_of_hearing(f: f64) -> f64 {
        if f <= 0.0 {
            return 100.0; // Effectively inaudible
        }

        let f_khz = f / 1000.0;

        // Terhardt's formula (used in MPEG psychoacoustic models)
        3.64 * f_khz.powf(-0.8) - 6.5 * (-0.6 * (f_khz - 3.3).powi(2)).exp() + 1e-3 * f_khz.powi(4)
    }

    /// Convert frequency in Hz to critical band rate (Bark scale).
    ///
    /// Using Zwicker's formula for frequency to Bark conversion.
    ///
    /// # Arguments
    /// * `f` - Frequency in Hz
    ///
    /// # Returns
    /// * Critical band rate in Bark (0-24 range)
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let bark = Util::freq_to_bark(1000.0);
    /// assert!(bark > 8.0 && bark < 9.0); // ~8.5 Bark
    /// ```
    pub fn freq_to_bark(f: f64) -> f64 {
        if f <= 0.0 {
            return 0.0;
        }
        13.0 * (0.00076 * f).atan() + 3.5 * ((f / 7500.0).powi(2)).atan()
    }

    /// Convert critical band rate (Bark) to frequency in Hz.
    ///
    /// Inverse of Zwicker's formula, approximated via binary search.
    ///
    /// # Arguments
    /// * `z` - Critical band rate in Bark
    ///
    /// # Returns
    /// * Frequency in Hz
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let freq = Util::bark_to_freq(8.5);
    /// assert!(freq > 900.0 && freq < 1100.0); // ~1000 Hz
    /// ```
    pub fn bark_to_freq(z: f64) -> f64 {
        let mut f_low = 0.0;
        let mut f_high = 24000.0;

        // Binary search for inverse
        for _ in 0..50 {
            let f_mid = (f_low + f_high) / 2.0;
            let z_mid = Self::freq_to_bark(f_mid);
            if z_mid < z {
                f_low = f_mid;
            } else {
                f_high = f_mid;
            }
        }

        (f_low + f_high) / 2.0
    }

    /// Get the critical band index for a frequency.
    ///
    /// Returns the index (0-24) of the critical band that contains
    /// the given frequency according to ISO/IEC 11172-3.
    ///
    /// # Arguments
    /// * `f` - Frequency in Hz
    ///
    /// # Returns
    /// * Critical band index (0-24)
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let band = Util::get_critical_band(1000.0);
    /// assert_eq!(band, 8); // 920-1080 Hz
    /// ```
    pub fn get_critical_band(f: f64) -> usize {
        for i in 0..CRITICAL_BAND_EDGES.len() - 1 {
            if CRITICAL_BAND_EDGES[i] <= f && f < CRITICAL_BAND_EDGES[i + 1] {
                return i;
            }
        }
        CRITICAL_BAND_EDGES.len() - 2
    }

    /// Calculate the spreading function with level dependency.
    ///
    /// Models how masking spreads across frequency. Higher level maskers
    /// have a gentler upper slope (more masking toward higher frequencies).
    ///
    /// # Arguments
    /// * `dz` - Difference in critical band rate (Bark) between masker and maskee
    /// * `masker_level` - Level of the masker in dB
    ///
    /// # Returns
    /// * Attenuation in dB
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let attenuation = Util::spreading_function_db(1.0, 60.0);
    /// assert!(attenuation < 0.0); // Positive dz means attenuation
    /// ```
    pub fn spreading_function_db(dz: f64, masker_level: f64) -> f64 {
        if dz >= 0.0 {
            // Upper slope becomes gentler with increasing level
            let level_factor = ((masker_level - 40.0) / 80.0).max(0.0);
            let upper_slope = -27.0 + level_factor * 10.0; // dB/Bark
            upper_slope * dz
        } else {
            // Lower slope (steeper, ~27 dB/Bark)
            let lower_slope = 27.0;
            lower_slope * dz
        }
    }

    /// Estimate the tonality of a spectral component.
    ///
    /// Returns a value between 0 (noise-like) and 1 (tone-like).
    /// Based on spectral flatness and local peak detection.
    ///
    /// # Arguments
    /// * `spectrum_db` - Spectrum in dB
    /// * `bin_index` - Index of the bin to analyze
    /// * `window_size` - Size of the analysis window (default 3)
    ///
    /// # Returns
    /// * Tonality index (0.0 to 1.0)
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let spectrum = vec![40.0, 45.0, 60.0, 50.0, 42.0]; // Peak at index 2
    /// let tonality = Util::estimate_tonality(&spectrum, 2, 3);
    /// assert!(tonality > 0.2); // Local peak; anything else gives 0.0
    /// ```
    pub fn estimate_tonality(spectrum_db: &[f64], bin_index: usize, window_size: usize) -> f64 {
        let n_bins = spectrum_db.len();

        // Get local window
        let start = bin_index.saturating_sub(window_size);
        let end = (bin_index + window_size + 1).min(n_bins);
        let local = &spectrum_db[start..end];

        if local.len() < 3 {
            return 0.5;
        }

        // Check if this is a local maximum (tonal indicator)
        let center_idx = bin_index - start;
        if center_idx == 0 || center_idx >= local.len() - 1 {
            return 0.5;
        }

        let is_peak =
            local[center_idx] > local[center_idx - 1] && local[center_idx] > local[center_idx + 1];

        if !is_peak {
            return 0.0; // Not a tonal component
        }

        // Calculate local spectral flatness (geometric mean / arithmetic mean)
        let local_linear: Vec<f64> = local.iter().map(|&db| 10.0_f64.powf(db / 20.0)).collect();

        // Geometric mean
        let log_sum: f64 = local_linear.iter().map(|&x| (x + 1e-10).ln()).sum();
        let geo_mean = (log_sum / local_linear.len() as f64).exp();

        // Arithmetic mean
        let arith_mean: f64 = local_linear.iter().sum::<f64>() / local_linear.len() as f64;

        let sfm = geo_mean / (arith_mean + 1e-10);

        // Convert SFM to tonality index
        let sfm_db = 10.0 * (sfm + 1e-10).log10();

        // Map SFM to tonality: -60 dB -> 1.0 (tonal), 0 dB -> 0.0 (noise)
        let mut tonality = (sfm_db / -60.0).clamp(0.0, 1.0);

        // Boost tonality for strong peaks
        let peak_prominence =
            local[center_idx] - (local[center_idx - 1] + local[center_idx + 1]) / 2.0;
        if peak_prominence > 3.0 {
            tonality = (tonality + 0.2).min(1.0);
        }

        tonality
    }

    /// Shift a spectrum so that its peak is at 96 dB SPL.
    fn to_spl(spectrum_db: &[f64]) -> Vec<f64> {
        let max_level = max_of(spectrum_db);
        spectrum_db
            .iter()
            .map(|&db| db - max_level + PEAK_SPL)
            .collect()
    }

    /// Calculate the global masking threshold at each frequency bin.
    ///
    /// Implements MPEG-2 Psychoacoustic Model 2 masking calculation.
    ///
    /// # Arguments
    /// * `frequencies` - Array of frequency bins in Hz
    /// * `spectrum_db` - Magnitude spectrum in dB
    ///
    /// # Returns
    /// * Masking threshold in dB for each frequency bin
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let freqs = vec![100.0, 200.0, 300.0, 400.0, 500.0];
    /// let spectrum = vec![40.0, 50.0, 60.0, 45.0, 42.0];
    /// let threshold = Util::calculate_masking_threshold(&freqs, &spectrum);
    /// assert_eq!(threshold.len(), freqs.len());
    /// ```
    pub fn calculate_masking_threshold(frequencies: &[f64], spectrum_db: &[f64]) -> Vec<f64> {
        let spectrum_spl = Self::to_spl(spectrum_db);
        let barks: Vec<f64> = frequencies.iter().map(|&f| Self::freq_to_bark(f)).collect();
        let hearing: Vec<f64> = frequencies
            .iter()
            .map(|&f| Self::absolute_threshold_of_hearing(f))
            .collect();

        // Thresholds add up as powers, starting from the threshold of hearing
        let mut power: Vec<f64> = hearing.iter().map(|&db| 10.0_f64.powf(db / 10.0)).collect();

        // Maskers are audible local maxima
        for i in 1..frequencies.len().saturating_sub(1) {
            let level = spectrum_spl[i];
            if frequencies[i] <= 0.0
                || level <= spectrum_spl[i - 1]
                || level <= spectrum_spl[i + 1]
                || level <= hearing[i]
            {
                continue;
            }
            // Masking offset depends on tonality
            let tonality = Self::estimate_tonality(&spectrum_spl, i, 3);
            let offset = tonality * (14.5 + barks[i]) + (1.0 - tonality) * 5.5;

            for ((p, &bark), &f) in power.iter_mut().zip(&barks).zip(frequencies) {
                if f > 0.0 {
                    let spread = Self::spreading_function_db(bark - barks[i], level);
                    *p += 10.0_f64.powf((level + spread - offset) / 10.0);
                }
            }
        }
        power.iter().map(|p| 10.0 * p.log10()).collect()
    }

    /// Calculate Signal-to-Mask Ratio for each frequency component.
    ///
    /// SMR = signal level - masking threshold
    ///
    /// # Arguments
    /// * `frequencies` - Array of frequency bins in Hz
    /// * `spectrum_db` - Magnitude spectrum in dB
    ///
    /// # Returns
    /// * SMR in dB for each frequency bin
    ///
    /// # Example
    /// ```
    /// use sonor::Util;
    /// let freqs = vec![100.0, 200.0, 300.0, 400.0, 500.0];
    /// let spectrum = vec![40.0, 50.0, 60.0, 45.0, 42.0];
    /// let smr = Util::calculate_smr(&freqs, &spectrum);
    /// assert_eq!(smr.len(), freqs.len());
    /// ```
    pub fn calculate_smr(frequencies: &[f64], spectrum_db: &[f64]) -> Vec<f64> {
        let threshold = Self::calculate_masking_threshold(frequencies, spectrum_db);
        Self::to_spl(spectrum_db)
            .iter()
            .zip(&threshold)
            .map(|(signal, mask)| signal - mask)
            .collect()
    }

    // =========================================================================
    // WAV File Processing Methods
    // =========================================================================

    /// Read a WAV file and mix it to mono.
    ///
    /// # Returns
    /// * (audio normalized to -1..1, sample rate, number of channels)
    pub fn read_wav_file(filepath: &str) -> Result<(Vec<f64>, u32, u16), Box<dyn Error>> {
        Self::read_wav(WavReader::open(filepath)?)
    }

    fn read_wav<R: Read>(reader: WavReader<R>) -> Result<(Vec<f64>, u32, u16), Box<dyn Error>> {
        let spec = reader.spec();
        let audio = mix_to_mono(decode_wav(reader)?, spec.channels as usize);
        Ok((audio, spec.sample_rate, spec.channels))
    }

    /// Analyze the spectrum of audio using FFT with Hann windowing.
    ///
    /// Audio longer than `fft_size` is analyzed with Welch's method (averaged
    /// periodogram, 50% overlap); shorter audio is padded with zeros.
    ///
    /// # Returns
    /// * (frequencies, magnitude in dB, phases)
    pub fn analyze_spectrum(audio: &[f64], sample_rate: u32, fft_size: usize) -> Spectrum {
        // Symmetric Hann window, like numpy.hanning
        let window: Vec<f64> = (0..fft_size)
            .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / (fft_size - 1) as f64).cos())
            .collect();
        let hop_size = fft_size / 2;
        let n_windows = audio.len().saturating_sub(fft_size) / hop_size + 1;
        let n_bins = fft_size / 2 + 1;

        let fft = FftPlanner::new().plan_fft_forward(fft_size);
        let mut buffer = vec![Complex::new(0.0, 0.0); fft_size];
        let mut power_sum = vec![0.0; n_bins];
        let mut phase_sum = vec![Complex::new(0.0, 0.0); n_bins];
        for segment in (0..n_windows).map(|i| &audio[i * hop_size..]) {
            for (i, slot) in buffer.iter_mut().enumerate() {
                *slot = Complex::new(segment.get(i).copied().unwrap_or(0.0) * window[i], 0.0);
            }
            fft.process(&mut buffer);
            for (i, bin) in buffer[..n_bins].iter().enumerate() {
                power_sum[i] += bin.norm_sqr();
                phase_sum[i] += bin;
            }
        }

        let frequencies = (0..n_bins)
            .map(|i| i as f64 * sample_rate as f64 / fft_size as f64)
            .collect();
        let magnitude_db = power_sum
            .iter()
            .map(|p| 10.0 * (p / n_windows as f64 + 1e-10).log10())
            .collect();
        let phases = phase_sum.iter().map(|c| c.arg()).collect();
        (frequencies, magnitude_db, phases)
    }

    /// Select the most perceptually significant frequency components.
    ///
    /// Ranks frequencies by their Signal-to-Mask Ratio (SMR) and prefers
    /// components at least 0.5 Bark apart.
    pub fn select_frequencies_psychoacoustic(
        (frequencies, magnitude_db, phases): &Spectrum,
        num_waves: usize,
    ) -> Vec<Component> {
        let smr = Self::calculate_smr(frequencies, magnitude_db);
        let max_db = max_of(magnitude_db);

        let mut candidates: Vec<(f64, Component)> = Vec::new();
        for i in 0..frequencies.len() {
            let amplitude = 10.0_f64.powf((magnitude_db[i] - max_db) / 20.0);
            if frequencies[i] > 0.0 && amplitude >= 1e-6 {
                candidates.push((smr[i], (frequencies[i], amplitude, phases[i])));
            }
        }
        // Most significant first; the sort is stable, as in sono
        candidates.sort_by(|a, b| b.0.total_cmp(&a.0));

        let mut selected: Vec<Component> = Vec::new();
        for &(_, component) in &candidates {
            if selected.len() >= num_waves {
                break;
            }
            let bark = Self::freq_to_bark(component.0);
            if selected
                .iter()
                .all(|s| (bark - Self::freq_to_bark(s.0)).abs() >= 0.5)
            {
                selected.push(component);
            }
        }
        // If that is not enough, relax the spacing constraint
        for &(_, component) in &candidates {
            if selected.len() >= num_waves {
                break;
            }
            if selected.iter().all(|s| (component.0 - s.0).abs() >= 1.0) {
                selected.push(component);
            }
        }
        selected
    }

    /// Dump of an element tree that sums one sine per component.
    #[doc(hidden)]
    pub fn components_dump(
        components: &[Component],
        sample_rate: u32,
        name: &str,
        pluck: bool,
    ) -> Result<Value, String> {
        let sample_rate = i32::try_from(sample_rate).map_err(|_| "Sample rate out of range")?;
        check_sample_rate(sample_rate)?;
        let mut nodes: Vec<Value> = components
            .iter()
            .enumerate()
            .map(|(i, &(frequency, amplitude, phase))| {
                json!({
                    "get_name": format!("{}_partial_{}", name, i),
                    "get_frequency": frequency,
                    "get_phase": phase,
                    "get_type": "SoundElement",
                    "get_sample_rate": sample_rate,
                    "get_scale": amplitude,
                })
            })
            .collect();

        // Combine pairwise; scale 1.0 preserves the amplitudes
        let mut sum_counter = 0;
        while nodes.len() > 1 {
            let mut combined = Vec::with_capacity(nodes.len() / 2 + 1);
            let mut rest = nodes.into_iter();
            while let Some(a) = rest.next() {
                let Some(b) = rest.next() else {
                    combined.push(a);
                    break;
                };
                combined.push(json!({
                    "get_scale": 1.0,
                    "get_type": "SumElements",
                    "get_name": format!("{}_sum_{}", name, sum_counter),
                    "a": a,
                    "b": b,
                }));
                sum_counter += 1;
            }
            nodes = combined;
        }
        let mut root = nodes.pop().ok_or("No components provided")?;
        if pluck {
            root = json!({
                "get_scale": 1.0,
                "get_lambda_dc": 0.03,
                "get_type": "Pluck",
                "get_stop": 2.0,
                "get_name": format!("{}_pluck", name),
                "get_sample_rate": sample_rate,
                "a": root,
            });
        }
        Ok(json!({"get_type": "Chord", "get_name": name, "a": root}))
    }

    /// Create a Chord from frequency components.
    pub fn create_sound_from_components(
        components: &[Component],
        sample_rate: u32,
        name: &str,
        pluck: bool,
    ) -> Result<Chord, Box<dyn Error>> {
        let dump = Self::components_dump(components, sample_rate, name, pluck)?;
        Ok(Chord::from_dump(&dump)?)
    }

    /// Analyze mono audio and describe the chord approximating it.
    fn analyze(
        audio: &[f64],
        sample_rate: u32,
        channels: u16,
        output_sample_rate: u32,
        source: (&str, &str),
        options: &AnalysisOptions,
    ) -> Result<Analysis, String> {
        let spectrum = Self::analyze_spectrum(audio, sample_rate, options.fft_size);
        let components = Self::select_frequencies_psychoacoustic(&spectrum, options.num_waves);
        let dump = Self::components_dump(
            &components,
            output_sample_rate,
            &options.name,
            options.pluck,
        )?;

        let mut metadata = Map::new();
        metadata.insert(source.0.to_string(), json!(source.1));
        metadata.insert("source_sample_rate".to_string(), json!(sample_rate));
        metadata.insert("source_channels".to_string(), json!(channels));
        metadata.insert("source_duration_samples".to_string(), json!(audio.len()));
        metadata.insert("output_sample_rate".to_string(), json!(output_sample_rate));
        metadata.insert("num_components".to_string(), json!(components.len()));
        metadata.insert("fft_size".to_string(), json!(options.fft_size));
        metadata.insert("pluck".to_string(), json!(options.pluck));
        let components = components
            .iter()
            .map(|(f, a, p)| json!({"frequency": f, "amplitude": a, "phase": p}));
        metadata.insert("components".to_string(), components.collect());
        Ok((dump, metadata))
    }

    #[doc(hidden)]
    pub fn analyze_file(
        input_path: &str,
        target_sample_rate: Option<u32>,
        options: &AnalysisOptions,
    ) -> Result<Analysis, Box<dyn Error>> {
        options.check()?;
        let (audio, sample_rate, channels) = Self::read_wav_file(input_path)?;
        let output_rate = target_sample_rate.map_or(sample_rate, |t| t.min(sample_rate));
        let source = ("source_file", input_path);
        Ok(Self::analyze(
            &audio,
            sample_rate,
            channels,
            output_rate,
            source,
            options,
        )?)
    }

    #[doc(hidden)]
    pub fn analyze_samples(
        audio: Vec<f64>,
        channels: u16,
        sample_rate: u32,
        source_type: &str,
        options: &AnalysisOptions,
    ) -> Result<Analysis, String> {
        if audio.is_empty() {
            return Err("Audio array is empty".to_string());
        }
        options.check()?;
        let mut audio = mix_to_mono(audio, channels as usize);
        // Normalize if values are outside [-1, 1]
        let peak = audio.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
        if peak > 1.0 {
            audio.iter_mut().for_each(|x| *x /= peak);
        }
        let source = ("source_type", source_type);
        Self::analyze(&audio, sample_rate, channels, sample_rate, source, options)
    }

    #[doc(hidden)]
    pub fn analyze_bytes(
        bytes: &[u8],
        sample_rate: u32,
        sample_width: usize,
        channels: u16,
        options: &AnalysisOptions,
    ) -> Result<Analysis, String> {
        if bytes.is_empty() {
            return Err("Audio bytes are empty".to_string());
        }
        let audio: Vec<f64> = match sample_width {
            1 => bytes.iter().map(|&b| (b as f64 - 128.0) / 128.0).collect(),
            2 => bytes
                .chunks_exact(2)
                .map(|b| i16::from_le_bytes([b[0], b[1]]) as f64 / 32768.0)
                .collect(),
            4 => bytes
                .chunks_exact(4)
                .map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64 / 2147483648.0)
                .collect(),
            _ => return Err(format!("Unsupported sample width: {}", sample_width)),
        };
        if channels == 0 || bytes.len() % (sample_width * channels as usize) != 0 {
            return Err("Audio bytes do not contain a whole number of frames".to_string());
        }
        Self::analyze_samples(audio, channels, sample_rate, "numpy_array", options)
    }

    #[doc(hidden)]
    pub fn analyze_reader<R: Read>(
        reader: R,
        options: &AnalysisOptions,
    ) -> Result<Analysis, Box<dyn Error>> {
        let (audio, sample_rate, channels) = Self::read_wav(WavReader::new(reader)?)?;
        let (dump, mut metadata) =
            Self::analyze_samples(audio, 1, sample_rate, "file_object", options)?;
        metadata.insert("source_channels".to_string(), json!(channels));
        Ok((dump, metadata))
    }

    // =========================================================================
    // Public WAV to Chord Methods
    // =========================================================================

    /// Convert a WAV file to a Chord using psychoacoustic analysis.
    ///
    /// Uses MPEG-2 Psychoacoustic Model 2 to identify perceptually significant
    /// frequency components and creates a Chord containing sine wave partials.
    ///
    /// The chord's sample rate is that of the file, or `target_sample_rate` if
    /// that is lower. Returns the chord and metadata about the analysis.
    pub fn wav_to_chord(
        input_path: &str,
        target_sample_rate: Option<u32>,
        options: &AnalysisOptions,
    ) -> Result<(Chord, Map<String, Value>), Box<dyn Error>> {
        let (dump, metadata) = Self::analyze_file(input_path, target_sample_rate, options)?;
        Ok((Chord::from_dump(&dump)?, metadata))
    }

    /// Convert audio samples to a Chord using psychoacoustic analysis.
    ///
    /// `audio` holds `channels` interleaved channels, which are mixed to mono.
    /// Values should be in [-1, 1] and are normalized otherwise.
    pub fn array_to_chord(
        audio: &[f64],
        channels: u16,
        sample_rate: u32,
        options: &AnalysisOptions,
    ) -> Result<(Chord, Map<String, Value>), Box<dyn Error>> {
        let (dump, metadata) =
            Self::analyze_samples(audio.to_vec(), channels, sample_rate, "array", options)?;
        Ok((Chord::from_dump(&dump)?, metadata))
    }

    /// Convert raw little-endian PCM to a Chord using psychoacoustic analysis.
    ///
    /// `sample_width` is in bytes: 1 (unsigned), 2 or 4 (signed).
    pub fn bytes_to_chord(
        bytes: &[u8],
        sample_rate: u32,
        sample_width: usize,
        channels: u16,
        options: &AnalysisOptions,
    ) -> Result<(Chord, Map<String, Value>), Box<dyn Error>> {
        let (dump, metadata) =
            Self::analyze_bytes(bytes, sample_rate, sample_width, channels, options)?;
        Ok((Chord::from_dump(&dump)?, metadata))
    }

    /// Convert WAV data from any reader to a Chord.
    pub fn reader_to_chord<R: Read>(
        reader: R,
        options: &AnalysisOptions,
    ) -> Result<(Chord, Map<String, Value>), Box<dyn Error>> {
        let (dump, metadata) = Self::analyze_reader(reader, options)?;
        Ok((Chord::from_dump(&dump)?, metadata))
    }
}

fn max_of(values: &[f64]) -> f64 {
    values.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_spread_phases() {
        let phases = Util::spread_phases(4);
        assert_eq!(phases.len(), 4);
        assert!((phases[0] - 0.0).abs() < 1e-10);
        assert!((phases[1] - PI / 2.0).abs() < 1e-10);
        assert!((phases[2] - PI).abs() < 1e-10);
        assert!((phases[3] - 3.0 * PI / 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_adjust_phases_for_zero_start() {
        let mut phases = vec![0.0, PI / 2.0, PI];
        Util::adjust_phases_for_zero_start(&mut phases).unwrap();

        // Sum of sin(phase) should be close to zero
        let sum: f64 = phases.iter().map(|p| p.sin()).sum();
        assert!(sum.abs() < 1e-6);
    }

    #[test]
    fn test_adjust_phases_empty() {
        let mut phases: Vec<f64> = vec![];
        assert!(Util::adjust_phases_for_zero_start(&mut phases).is_ok());
    }

    #[test]
    fn test_absolute_threshold_of_hearing() {
        // Test at 1 kHz (very audible, should be low threshold)
        let threshold_1k = Util::absolute_threshold_of_hearing(1000.0);
        assert!(threshold_1k < 10.0, "1 kHz should have low threshold");
        assert!(threshold_1k > -10.0, "Threshold should be reasonable");

        // Test at 4 kHz (most sensitive frequency, should be lowest)
        let threshold_4k = Util::absolute_threshold_of_hearing(4000.0);
        assert!(
            threshold_4k < threshold_1k,
            "4 kHz should be more sensitive than 1 kHz"
        );

        // Test at 20 Hz (very low, should be high threshold)
        let threshold_20 = Util::absolute_threshold_of_hearing(20.0);
        assert!(threshold_20 > 50.0, "20 Hz should have high threshold");

        // Test at 0 Hz (edge case)
        let threshold_0 = Util::absolute_threshold_of_hearing(0.0);
        assert_eq!(threshold_0, 100.0, "0 Hz should be inaudible");

        // Test at negative frequency (edge case)
        let threshold_neg = Util::absolute_threshold_of_hearing(-100.0);
        assert_eq!(
            threshold_neg, 100.0,
            "Negative frequency should be inaudible"
        );

        // Test at 16 kHz (high frequency, should be higher threshold)
        let threshold_16k = Util::absolute_threshold_of_hearing(16000.0);
        assert!(
            threshold_16k > threshold_4k,
            "16 kHz should be less sensitive than 4 kHz"
        );
    }

    #[test]
    fn test_freq_to_bark() {
        // Test at 0 Hz (edge case)
        assert_eq!(Util::freq_to_bark(0.0), 0.0);

        // Test at negative frequency (edge case)
        assert_eq!(Util::freq_to_bark(-100.0), 0.0);

        // Test at 1 kHz (should be around 8.5 Bark)
        let bark_1k = Util::freq_to_bark(1000.0);
        assert!(
            bark_1k > 8.0 && bark_1k < 9.0,
            "1 kHz should be ~8.5 Bark, got {}",
            bark_1k
        );

        // Test at 100 Hz (low frequency, should be around 1 Bark)
        let bark_100 = Util::freq_to_bark(100.0);
        assert!(
            bark_100 > 0.5 && bark_100 < 1.5,
            "100 Hz should be ~1 Bark, got {}",
            bark_100
        );

        // Test at 10 kHz (high frequency, should be around 22 Bark)
        let bark_10k = Util::freq_to_bark(10000.0);
        assert!(
            bark_10k > 21.0 && bark_10k < 23.0,
            "10 kHz should be ~22 Bark, got {}",
            bark_10k
        );
    }

    #[test]
    fn test_bark_to_freq() {
        // Test round-trip conversion
        let freq_original = 1000.0;
        let bark = Util::freq_to_bark(freq_original);
        let freq_recovered = Util::bark_to_freq(bark);
        assert!(
            (freq_recovered - freq_original).abs() < 1.0,
            "Round-trip conversion failed: {} -> {} Bark -> {}",
            freq_original,
            bark,
            freq_recovered
        );

        // Test at 0 Bark (should be close to 0 Hz)
        let freq_0 = Util::bark_to_freq(0.0);
        assert!(
            freq_0 < 50.0,
            "0 Bark should be close to 0 Hz, got {}",
            freq_0
        );

        // Test at 8.5 Bark (should be around 1000 Hz)
        let freq_8_5 = Util::bark_to_freq(8.5);
        assert!(
            freq_8_5 > 900.0 && freq_8_5 < 1100.0,
            "8.5 Bark should be ~1000 Hz, got {}",
            freq_8_5
        );
    }

    #[test]
    fn test_get_critical_band() {
        // Test at 0 Hz (should be band 0)
        assert_eq!(Util::get_critical_band(0.0), 0);

        // Test at 50 Hz (should be band 0)
        assert_eq!(Util::get_critical_band(50.0), 0);

        // Test at 150 Hz (should be band 1)
        assert_eq!(Util::get_critical_band(150.0), 1);

        // Test at 1000 Hz (should be band 8, between 920-1080 Hz)
        assert_eq!(Util::get_critical_band(1000.0), 8);

        // Test at 10000 Hz (should be band 22, between 9500-12000 Hz)
        assert_eq!(Util::get_critical_band(10000.0), 22);

        // Test at very high frequency (should be last band, which is len-2)
        assert_eq!(
            Util::get_critical_band(20000.0),
            CRITICAL_BAND_EDGES.len() - 2
        );
    }

    #[test]
    fn test_estimate_tonality() {
        // Test with a clear tonal peak
        let spectrum = vec![40.0, 45.0, 60.0, 50.0, 42.0];
        let tonality = Util::estimate_tonality(&spectrum, 2, 1);
        assert!(
            tonality > 0.0,
            "Clear peak should be tonal, got {}",
            tonality
        );
        assert!(tonality < 1.0, "Tonality should be less than 1.0");

        // Test with no peak (not a local maximum)
        let tonality_no_peak = Util::estimate_tonality(&spectrum, 1, 1);
        assert_eq!(tonality_no_peak, 0.0, "Non-peak should have 0 tonality");

        // Test with flat spectrum (noise-like)
        let flat_spectrum = vec![50.0, 50.0, 50.0, 50.0, 50.0];
        let tonality_flat = Util::estimate_tonality(&flat_spectrum, 2, 1);
        assert_eq!(tonality_flat, 0.0, "Flat spectrum should not be tonal");

        // Test edge cases
        let small_spectrum = vec![40.0, 50.0];
        let tonality_small = Util::estimate_tonality(&small_spectrum, 0, 1);
        assert_eq!(tonality_small, 0.5, "Small spectrum should return default");

        // Test with strong peak prominence (30 dB above neighbors)
        let strong_peak = vec![40.0, 42.0, 70.0, 43.0, 41.0];
        let tonality_strong = Util::estimate_tonality(&strong_peak, 2, 1);
        assert!(
            tonality_strong > 0.2,
            "Strong peak should have higher tonality, got {}",
            tonality_strong
        );
        assert!(tonality_strong < 1.0, "Tonality should be less than 1.0");
    }

    #[test]
    fn test_calculate_masking_threshold() {
        // Create a simple spectrum with one strong component
        let frequencies = vec![100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0];
        let spectrum = vec![40.0, 45.0, 80.0, 50.0, 45.0, 40.0]; // Peak at 500 Hz

        let threshold = Util::calculate_masking_threshold(&frequencies, &spectrum);

        // Check basic properties
        assert_eq!(threshold.len(), frequencies.len());

        // Threshold should be higher near the masker (500 Hz)
        assert!(
            threshold[2] > threshold[0],
            "Threshold near masker should be higher"
        );
        assert!(
            threshold[2] > threshold[5],
            "Threshold near masker should be higher"
        );

        // All thresholds should be finite
        for t in &threshold {
            assert!(t.is_finite(), "Threshold should be finite");
        }

        // Test with zero frequencies (edge case)
        let freqs_with_zero = vec![0.0, 100.0, 200.0];
        let spectrum_zero = vec![50.0, 60.0, 55.0];
        let threshold_zero = Util::calculate_masking_threshold(&freqs_with_zero, &spectrum_zero);
        assert_eq!(threshold_zero.len(), 3);
        assert!(threshold_zero[0].is_finite());
    }

    #[test]
    fn test_calculate_smr() {
        // Create a spectrum with varying levels
        let frequencies = vec![100.0, 200.0, 500.0, 1000.0, 2000.0];
        let spectrum = vec![40.0, 50.0, 80.0, 60.0, 45.0];

        let smr = Util::calculate_smr(&frequencies, &spectrum);

        // Check basic properties
        assert_eq!(smr.len(), frequencies.len());

        // All SMR values should be finite
        for s in &smr {
            assert!(s.is_finite(), "SMR should be finite");
        }

        // The strongest component (500 Hz at 80 dB) should have positive or high SMR
        // (signal is well above masking threshold)
        assert!(
            smr[2] > -10.0,
            "Strong component should have reasonable SMR, got {}",
            smr[2]
        );

        // Test with uniform spectrum
        let uniform_freqs = vec![100.0, 200.0, 300.0, 400.0];
        let uniform_spectrum = vec![50.0, 50.0, 50.0, 50.0];
        let uniform_smr = Util::calculate_smr(&uniform_freqs, &uniform_spectrum);
        assert_eq!(uniform_smr.len(), 4);

        // All values should be finite
        for s in &uniform_smr {
            assert!(s.is_finite(), "SMR should be finite");
        }
    }

    #[test]
    fn test_spreading_function_db() {
        // Test with positive dz (masking toward higher frequencies)
        let attenuation_pos = Util::spreading_function_db(1.0, 60.0);
        assert!(
            attenuation_pos < 0.0,
            "Positive dz should give negative attenuation"
        );

        // Test with negative dz (masking toward lower frequencies)
        let attenuation_neg = Util::spreading_function_db(-1.0, 60.0);
        assert!(
            attenuation_neg < 0.0,
            "Negative dz should give negative value (steeper slope)"
        );

        // Test level dependency: higher level should give gentler upper slope
        let attenuation_low = Util::spreading_function_db(1.0, 40.0);
        let attenuation_high = Util::spreading_function_db(1.0, 80.0);
        assert!(
            attenuation_high.abs() < attenuation_low.abs(),
            "Higher masker level should give gentler slope (less attenuation)"
        );

        // Test at dz = 0 (no frequency difference)
        let attenuation_zero = Util::spreading_function_db(0.0, 60.0);
        assert_eq!(
            attenuation_zero, 0.0,
            "Zero dz should give zero attenuation"
        );
    }
}
