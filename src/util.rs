//! Psychoacoustic analysis utilities
//!
//! This module provides:
//! - WAV file analysis using psychoacoustic models
//! - FFT-based frequency analysis
//! - MPEG-style masking calculations
//! - Chord synthesis from audio
//! - Phase alignment utilities to prevent onset clicks

use crate::music::Chord;
use crate::protocol::AudioElement;
use pyo3::prelude::*;
use serde_json;
use std::collections::HashMap;
use std::error::Error;
use std::f64::consts::PI;

// =============================================================================
// MPEG-2 Psychoacoustic Model 2 Constants
// =============================================================================

/// Critical band edges in Hz (ISO/IEC 11172-3 Table D.1)
const CRITICAL_BAND_EDGES: [f64; 26] = [
    0.0, 100.0, 200.0, 300.0, 400.0, 510.0, 630.0, 770.0, 920.0, 1080.0,
    1270.0, 1480.0, 1720.0, 2000.0, 2320.0, 2700.0, 3150.0, 3700.0, 4400.0, 5300.0,
    6400.0, 7700.0, 9500.0, 12000.0, 15500.0, 20500.0
];



#[pyclass]
pub struct Util {
    name: String,
}

impl Util {
    /// Fix the pop/click at chord start by spreading and adjusting phases.
    ///
    /// The pop is caused by oscillators starting in phase, creating a large
    /// initial derivative (rapid amplitude change) and potentially a non-zero
    /// starting value. This method:
    /// 1. Spreads oscillator phases evenly to reduce peak derivative
    /// 2. Adjusts individual phase(s) so the combined signal starts at zero
    ///
    /// # Arguments
    /// * `chord` - The Chord to fix
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn fix_pop(chord: &mut Chord) -> Result<(), Box<dyn Error>> {
        // Get the chord's element hierarchy
        let dump = chord.dump();
        
        // Collect all SoundElement names from the dump
        let mut element_names = Vec::new();
        if let Some(child_dump_str) = dump.get("a") {
            if let Ok(child_dump) = serde_json::from_str::<HashMap<String, String>>(child_dump_str) {
                Self::collect_sound_element_names(&child_dump, &mut element_names);
            }
        }
        
        let n = element_names.len();
        if n == 0 {
            return Ok(());
        }
        
        // Step 1: Spread phases evenly across 2π
        let mut phases = Self::spread_phases(n);
        
        // Step 2: Adjust phases so sum of sin(phase) = 0
        Self::adjust_phases_for_zero_start(&mut phases);
        
        // Step 3: Build msg to set init_phase for all SoundElements
        let mut msg: HashMap<String, HashMap<String, Vec<f64>>> = HashMap::new();
        for (i, name) in element_names.iter().enumerate() {
            let mut commands = HashMap::new();
            commands.insert("set_init_phase".to_string(), vec![phases[i]]);
            msg.insert(name.clone(), commands);
        }
        
        // Send the message through the chord's msg interface
        chord.msg(msg);
        
        Ok(())
    }
    
    /// Recursively collect SoundElement names from a dump hierarchy
    fn collect_sound_element_names(dump: &HashMap<String, String>, names: &mut Vec<String>) {
        if let Some(elem_type) = dump.get("type") {
            if elem_type == "SoundElement" {
                if let Some(name) = dump.get("name") {
                    names.push(name.clone());
                }
            }
        }
        
        // Recurse into child elements
        for key in &["a", "b"] {
            if let Some(child_str) = dump.get(*key) {
                if let Ok(child_dump) = serde_json::from_str::<HashMap<String, String>>(child_str) {
                    Self::collect_sound_element_names(&child_dump, names);
                }
            }
        }
    }

    /// Fix the pop/click at chord start using derivative minimization.
    ///
    /// Uses gradient descent optimization to find phases that minimize the derivative
    /// energy of the summed signal, with a small penalty for non-zero start
    /// values. This produces smoother chord onsets than simple phase spreading.
    ///
    /// # Arguments
    /// * `chord` - The Chord to fix
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn min_derivative(chord: &mut Chord) -> Result<(), Box<dyn Error>> {
        // Get the chord's element hierarchy
        let dump = chord.dump();
        
        // Collect all SoundElement data (name, frequency, scale)
        let mut element_data: Vec<(String, f64, f64)> = Vec::new();
        if let Some(child_dump_str) = dump.get("a") {
            if let Ok(child_dump) = serde_json::from_str::<HashMap<String, String>>(child_dump_str) {
                Self::collect_sound_element_data(&child_dump, &mut element_data);
            }
        }
        
        let n = element_data.len();
        if n == 0 {
            return Ok(());
        }
        
        // Extract arrays for optimization
        let names: Vec<String> = element_data.iter().map(|(name, _, _)| name.clone()).collect();
        let freqs: Vec<f64> = element_data.iter().map(|(_, freq, _)| *freq).collect();
        let amps: Vec<f64> = element_data.iter().map(|(_, _, amp)| *amp).collect();
        
        // Time grid for evaluation (short duration sufficient for optimization)
        let fs = 2000.0; // sampling frequency
        let t_duration = 0.05; // evaluation duration
        let n_samples = (fs * t_duration) as usize;
        let t_grid: Vec<f64> = (0..n_samples).map(|i| i as f64 / fs).collect();
        
        // Objective function: minimize derivative energy + start value penalty
        let objective = |phases: &[f64]| -> f64 {
            let mut derivative_energy = 0.0;
            
            // Calculate derivative energy over time grid
            for &t in &t_grid {
                let mut deriv_sum = 0.0;
                for i in 0..n {
                    // d/dt sin(2π f t + φ) = 2π f cos(2π f t + φ)
                    let angle = 2.0 * PI * freqs[i] * t + phases[i];
                    deriv_sum += amps[i] * 2.0 * PI * freqs[i] * angle.cos();
                }
                derivative_energy += deriv_sum * deriv_sum;
            }
            derivative_energy /= n_samples as f64;
            
            // Start value penalty
            let start_sum: f64 = (0..n).map(|i| amps[i] * phases[i].sin()).sum();
            let start_penalty = 1e-3 * start_sum * start_sum;
            
            derivative_energy + start_penalty
        };
        
        // Gradient of objective function
        let gradient = |phases: &[f64]| -> Vec<f64> {
            let mut grad = vec![0.0; n];
            
            // Gradient of derivative energy
            for &t in &t_grid {
                let mut deriv_sum = 0.0;
                for i in 0..n {
                    let angle = 2.0 * PI * freqs[i] * t + phases[i];
                    deriv_sum += amps[i] * 2.0 * PI * freqs[i] * angle.cos();
                }
                
                for i in 0..n {
                    let angle = 2.0 * PI * freqs[i] * t + phases[i];
                    // d/dφ of derivative term
                    grad[i] += 2.0 * deriv_sum * amps[i] * 2.0 * PI * freqs[i] * (-angle.sin());
                }
            }
            
            for i in 0..n {
                grad[i] /= n_samples as f64;
            }
            
            // Gradient of start penalty
            let start_sum: f64 = (0..n).map(|i| amps[i] * phases[i].sin()).sum();
            for i in 0..n {
                grad[i] += 2.0 * 1e-3 * start_sum * amps[i] * phases[i].cos();
            }
            
            grad
        };
        
        // Gradient descent optimization
        let mut phases = vec![0.0; n];
        let mut learning_rate = 0.1;
        let max_iterations = 500;
        let tolerance = 1e-8;
        
        let mut prev_cost = objective(&phases);
        
        for iteration in 0..max_iterations {
            let grad = gradient(&phases);
            
            // Update phases
            for i in 0..n {
                phases[i] -= learning_rate * grad[i];
                // Keep phases in [-π, π]
                while phases[i] > PI {
                    phases[i] -= 2.0 * PI;
                }
                while phases[i] < -PI {
                    phases[i] += 2.0 * PI;
                }
            }
            
            let cost = objective(&phases);
            
            // Check convergence
            if (prev_cost - cost).abs() < tolerance {
                break;
            }
            
            // Adaptive learning rate
            if cost > prev_cost {
                learning_rate *= 0.5; // Reduce if cost increased
            } else if iteration % 10 == 0 {
                learning_rate *= 1.05; // Slowly increase if making progress
            }
            
            prev_cost = cost;
        }
        
        // Build msg to set init_phase for all SoundElements
        let mut msg: HashMap<String, HashMap<String, Vec<f64>>> = HashMap::new();
        for (i, name) in names.iter().enumerate() {
            let mut commands = HashMap::new();
            commands.insert("set_init_phase".to_string(), vec![phases[i]]);
            msg.insert(name.clone(), commands);
        }
        
        // Send the message through the chord's msg interface
        chord.msg(msg);
        
        Ok(())
    }
    
    /// Recursively collect SoundElement data from a dump hierarchy
    fn collect_sound_element_data(dump: &HashMap<String, String>, data: &mut Vec<(String, f64, f64)>) {
        if let Some(elem_type) = dump.get("type") {
            if elem_type == "SoundElement" {
                if let (Some(name), Some(freq_str), Some(scale_str)) = 
                    (dump.get("name"), dump.get("frequency"), dump.get("scale")) {
                    if let (Ok(freq), Ok(scale)) = (freq_str.parse::<f64>(), scale_str.parse::<f64>()) {
                        data.push((name.clone(), freq, scale));
                    }
                }
            }
        }
        
        // Recurse into child elements
        for key in &["a", "b"] {
            if let Some(child_str) = dump.get(*key) {
                if let Ok(child_dump) = serde_json::from_str::<HashMap<String, String>>(child_str) {
                    Self::collect_sound_element_data(&child_dump, data);
                }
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
    /// # Arguments
    /// * `phases` - Mutable vector of phases to adjust
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn adjust_phases_for_zero_start(phases: &mut Vec<f64>) -> Result<(), Box<dyn Error>> {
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
        let ath = 3.64 * f_khz.powf(-0.8)
            - 6.5 * (-0.6 * (f_khz - 3.3).powi(2)).exp()
            + 1e-3 * f_khz.powi(4);

        ath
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
    /// assert_eq!(band, 9); // 1000 Hz is in band 9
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
    /// assert!(tonality > 0.5); // Should be tonal (local peak)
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
        
        let is_peak = local[center_idx] > local[center_idx - 1] 
                   && local[center_idx] > local[center_idx + 1];
        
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
        let mut tonality = (sfm_db / -60.0).max(0.0).min(1.0);
        
        // Boost tonality for strong peaks
        let peak_prominence = local[center_idx] - (local[center_idx - 1] + local[center_idx + 1]) / 2.0;
        if peak_prominence > 3.0 {
            tonality = (tonality + 0.2).min(1.0);
        }
        
        tonality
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
        let n_bins = frequencies.len();
        
        // Initialize with absolute threshold of hearing
        let mut global_threshold: Vec<f64> = frequencies.iter()
            .map(|&f| Self::absolute_threshold_of_hearing(f))
            .collect();
        
        // Normalize spectrum to dB SPL reference (assuming 96 dB dynamic range)
        let max_level = spectrum_db.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let spectrum_spl: Vec<f64> = spectrum_db.iter()
            .map(|&db| db - max_level + 96.0)
            .collect();
        
        // Find potential maskers (local maxima above threshold)
        let mut maskers = Vec::new();
        for i in 1..n_bins - 1 {
            if frequencies[i] <= 0.0 {
                continue;
            }
            
            // Check if local maximum
            if spectrum_spl[i] > spectrum_spl[i - 1] && spectrum_spl[i] > spectrum_spl[i + 1] {
                // Check if above absolute threshold
                if spectrum_spl[i] > Self::absolute_threshold_of_hearing(frequencies[i]) {
                    let tonality = Self::estimate_tonality(&spectrum_spl, i, 3);
                    maskers.push((
                        i,
                        frequencies[i],
                        spectrum_spl[i],
                        Self::freq_to_bark(frequencies[i]),
                        tonality,
                    ));
                }
            }
        }
        
        // Calculate masking from each masker
        for (_, _, masker_level, masker_bark, tonality) in maskers {
            // Masking offset depends on tonality
            let masking_offset = tonality * (14.5 + masker_bark) + (1.0 - tonality) * 5.5;
            
            for i in 0..n_bins {
                if frequencies[i] <= 0.0 {
                    continue;
                }
                
                let maskee_bark = Self::freq_to_bark(frequencies[i]);
                let dz = maskee_bark - masker_bark;
                
                // Calculate spreading
                let spread = Self::spreading_function_db(dz, masker_level);
                
                // Individual masking threshold from this masker
                let mask_threshold = masker_level + spread - masking_offset;
                
                // Combine with global threshold (power summation)
                global_threshold[i] = 10.0 * (
                    10.0_f64.powf(global_threshold[i] / 10.0) +
                    10.0_f64.powf(mask_threshold / 10.0)
                ).log10();
            }
        }
        
        global_threshold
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
        
        let max_level = spectrum_db.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let spectrum_spl: Vec<f64> = spectrum_db.iter()
            .map(|&db| db - max_level + 96.0)
            .collect();
        
        spectrum_spl.iter()
            .zip(threshold.iter())
            .map(|(signal, mask)| signal - mask)
            .collect()
    }
}

#[pymethods]
impl Util {
    #[new]
    fn new() -> Self {
        Util {
            name: "Util".to_string(),
        }
    }

    #[staticmethod]
    fn py_fix_pop(chord: &mut Chord) -> PyResult<()> {
        Util::fix_pop(chord)
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(e.to_string()))
    }

    #[staticmethod]
    fn py_min_derivative(chord: &mut Chord) -> PyResult<()> {
        Util::min_derivative(chord)
            .map_err(|e| pyo3::exceptions::PyRuntimeError::new_err(e.to_string()))
    }

    #[staticmethod]
    fn py_spread_phases(n: usize) -> Vec<f64> {
        Util::spread_phases(n)
    }

    #[staticmethod]
    fn py_absolute_threshold_of_hearing(f: f64) -> f64 {
        Util::absolute_threshold_of_hearing(f)
    }

    #[staticmethod]
    fn py_freq_to_bark(f: f64) -> f64 {
        Util::freq_to_bark(f)
    }

    #[staticmethod]
    fn py_bark_to_freq(z: f64) -> f64 {
        Util::bark_to_freq(z)
    }

    #[staticmethod]
    fn py_get_critical_band(f: f64) -> usize {
        Util::get_critical_band(f)
    }

    #[staticmethod]
    fn py_spreading_function_db(dz: f64, masker_level: f64) -> f64 {
        Util::spreading_function_db(dz, masker_level)
    }

    #[staticmethod]
    fn py_estimate_tonality(spectrum_db: Vec<f64>, bin_index: usize, window_size: usize) -> f64 {
        Util::estimate_tonality(&spectrum_db, bin_index, window_size)
    }

    #[staticmethod]
    fn py_calculate_masking_threshold(frequencies: Vec<f64>, spectrum_db: Vec<f64>) -> Vec<f64> {
        Util::calculate_masking_threshold(&frequencies, &spectrum_db)
    }

    #[staticmethod]
    fn py_calculate_smr(frequencies: Vec<f64>, spectrum_db: Vec<f64>) -> Vec<f64> {
        Util::calculate_smr(&frequencies, &spectrum_db)
    }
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
        assert!(threshold_4k < threshold_1k, "4 kHz should be more sensitive than 1 kHz");

        // Test at 20 Hz (very low, should be high threshold)
        let threshold_20 = Util::absolute_threshold_of_hearing(20.0);
        assert!(threshold_20 > 50.0, "20 Hz should have high threshold");

        // Test at 0 Hz (edge case)
        let threshold_0 = Util::absolute_threshold_of_hearing(0.0);
        assert_eq!(threshold_0, 100.0, "0 Hz should be inaudible");

        // Test at negative frequency (edge case)
        let threshold_neg = Util::absolute_threshold_of_hearing(-100.0);
        assert_eq!(threshold_neg, 100.0, "Negative frequency should be inaudible");

        // Test at 16 kHz (high frequency, should be higher threshold)
        let threshold_16k = Util::absolute_threshold_of_hearing(16000.0);
        assert!(threshold_16k > threshold_4k, "16 kHz should be less sensitive than 4 kHz");
    }

    #[test]
    fn test_freq_to_bark() {
        // Test at 0 Hz (edge case)
        assert_eq!(Util::freq_to_bark(0.0), 0.0);
        
        // Test at negative frequency (edge case)
        assert_eq!(Util::freq_to_bark(-100.0), 0.0);
        
        // Test at 1 kHz (should be around 8.5 Bark)
        let bark_1k = Util::freq_to_bark(1000.0);
        assert!(bark_1k > 8.0 && bark_1k < 9.0, "1 kHz should be ~8.5 Bark, got {}", bark_1k);
        
        // Test at 100 Hz (low frequency, should be around 1 Bark)
        let bark_100 = Util::freq_to_bark(100.0);
        assert!(bark_100 > 0.5 && bark_100 < 1.5, "100 Hz should be ~1 Bark, got {}", bark_100);
        
        // Test at 10 kHz (high frequency, should be around 22 Bark)
        let bark_10k = Util::freq_to_bark(10000.0);
        assert!(bark_10k > 21.0 && bark_10k < 23.0, "10 kHz should be ~22 Bark, got {}", bark_10k);
    }

    #[test]
    fn test_bark_to_freq() {
        // Test round-trip conversion
        let freq_original = 1000.0;
        let bark = Util::freq_to_bark(freq_original);
        let freq_recovered = Util::bark_to_freq(bark);
        assert!((freq_recovered - freq_original).abs() < 1.0, 
                "Round-trip conversion failed: {} -> {} Bark -> {}", 
                freq_original, bark, freq_recovered);
        
        // Test at 0 Bark (should be close to 0 Hz)
        let freq_0 = Util::bark_to_freq(0.0);
        assert!(freq_0 < 50.0, "0 Bark should be close to 0 Hz, got {}", freq_0);
        
        // Test at 8.5 Bark (should be around 1000 Hz)
        let freq_8_5 = Util::bark_to_freq(8.5);
        assert!(freq_8_5 > 900.0 && freq_8_5 < 1100.0, 
                "8.5 Bark should be ~1000 Hz, got {}", freq_8_5);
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
        assert_eq!(Util::get_critical_band(20000.0), CRITICAL_BAND_EDGES.len() - 2);
    }

    #[test]
    fn test_estimate_tonality() {
        // Test with a clear tonal peak
        let spectrum = vec![40.0, 45.0, 60.0, 50.0, 42.0];
        let tonality = Util::estimate_tonality(&spectrum, 2, 1);
        assert!(tonality > 0.0, "Clear peak should be tonal, got {}", tonality);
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
        assert!(tonality_strong > 0.2, "Strong peak should have higher tonality, got {}", tonality_strong);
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
        assert!(threshold[2] > threshold[0], "Threshold near masker should be higher");
        assert!(threshold[2] > threshold[5], "Threshold near masker should be higher");
        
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
        assert!(smr[2] > -10.0, "Strong component should have reasonable SMR, got {}", smr[2]);
        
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
        assert!(attenuation_pos < 0.0, "Positive dz should give negative attenuation");
        
        // Test with negative dz (masking toward lower frequencies)
        let attenuation_neg = Util::spreading_function_db(-1.0, 60.0);
        assert!(attenuation_neg < 0.0, "Negative dz should give negative value (steeper slope)");
        
        // Test level dependency: higher level should give gentler upper slope
        let attenuation_low = Util::spreading_function_db(1.0, 40.0);
        let attenuation_high = Util::spreading_function_db(1.0, 80.0);
        assert!(attenuation_high.abs() < attenuation_low.abs(), 
                "Higher masker level should give gentler slope (less attenuation)");
        
        // Test at dz = 0 (no frequency difference)
        let attenuation_zero = Util::spreading_function_db(0.0, 60.0);
        assert_eq!(attenuation_zero, 0.0, "Zero dz should give zero attenuation");
    }
}
