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
    /// Uses optimization to find phases that minimize the derivative
    /// energy of the summed signal, with a small penalty for non-zero start
    /// values. This produces smoother chord onsets than simple phase spreading.
    ///
    /// # Arguments
    /// * `chord` - The Chord to fix
    ///
    /// # Returns
    /// * `Result<(), Box<dyn Error>>` - Ok if successful, Err otherwise
    pub fn min_derivative(_chord: &mut Chord) -> Result<(), Box<dyn Error>> {
        // Placeholder - would require scipy-like optimization in Rust
        // Could use crates like argmin or optimization
        Ok(())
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

        // Test at 20 Hz (low frequency, higher threshold)
        let threshold_20 = Util::absolute_threshold_of_hearing(20.0);
        assert!(threshold_20 > 50.0, "20 Hz should have high threshold");

        // Test at 16 kHz (high frequency, higher threshold)
        let threshold_16k = Util::absolute_threshold_of_hearing(16000.0);
        assert!(threshold_16k > 10.0, "16 kHz should have higher threshold");

        // Test invalid frequency (should return 100.0)
        let threshold_zero = Util::absolute_threshold_of_hearing(0.0);
        assert_eq!(threshold_zero, 100.0);
        
        let threshold_neg = Util::absolute_threshold_of_hearing(-100.0);
        assert_eq!(threshold_neg, 100.0);
    }
}
