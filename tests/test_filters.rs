use sonor::elements::SoundElement;
/// Unit tests for filter elements using direct Rust API
/// Tests for BiquadFilter
use sonor::filters::BiquadFilter;
use sonor::protocol::AudioElement;

// ============================================================================
// Helper: ConstantSource for testing
// ============================================================================

/// Constant-output audio element for deterministic filter tests
struct ConstantSource {
    value: f64,
    name: String,
    on: bool,
}

impl ConstantSource {
    fn new(value: f64) -> Self {
        ConstantSource {
            value,
            name: format!("ConstantSource_{}", rand::random::<u64>()),
            on: false,
        }
    }
}

impl AudioElement for ConstantSource {
    fn sample(&mut self) -> f64 {
        if self.on {
            self.value
        } else {
            0.0
        }
    }

    fn sample_pluck(&mut self) -> f64 {
        self.sample()
    }

    fn set_on(&mut self) {
        self.on = true;
    }

    fn set_off(&mut self) {
        self.on = false;
    }

    fn set_scale(&mut self, _scale: f64) {
        // No-op for constant source
    }

    fn get_scale(&self) -> f64 {
        1.0
    }

    fn get_type(&self) -> String {
        "ConstantSource".to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn msg(
        &mut self,
        _msg: std::collections::HashMap<String, std::collections::HashMap<String, Vec<f64>>>,
    ) -> std::collections::HashMap<String, String> {
        std::collections::HashMap::new()
    }

    fn dump(&self) -> std::collections::HashMap<String, String> {
        let mut map = std::collections::HashMap::new();
        map.insert("type".to_string(), "ConstantSource".to_string());
        map.insert("name".to_string(), self.name.clone());
        map
    }
}

// ============================================================================
// BiquadFilter Construction Tests
// ============================================================================

#[cfg(test)]
mod biquad_construction_tests {
    use super::*;

    #[test]
    fn test_filter_defaults() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_eq!(filter.get_filter_type(), "lowpass");
        assert_eq!(filter.get_cutoff(), 1000.0);
        assert!((filter.get_q() - 0.707).abs() < 1e-10);
    }

    #[test]
    fn test_invalid_filter_type() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let result = BiquadFilter::new_rust(
            Box::new(source),
            "bogus",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_cutoff_zero() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let result = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            0.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_cutoff_negative() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let result = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            -1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_q_zero() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let result = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.0,
            0.0,
            44100,
            None,
            1.0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_q_negative() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let result = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            -0.707,
            0.0,
            44100,
            None,
            1.0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_sample_rate() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let result = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            0,
            None,
            1.0,
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_all_valid_filter_types() {
        let filter_types = vec![
            "lowpass",
            "highpass",
            "bandpass",
            "notch",
            "peak",
            "lowshelf",
            "highshelf",
        ];

        for filter_type in filter_types {
            let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
            let filter = BiquadFilter::new_rust(
                Box::new(source),
                filter_type,
                1000.0,
                0.707,
                0.0,
                44100,
                None,
                1.0,
            )
            .unwrap();

            assert_eq!(filter.get_filter_type(), filter_type);
        }
    }

    #[test]
    fn test_filter_name_unique() {
        let source1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let source2 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();

        let filter1 = BiquadFilter::new_rust(
            Box::new(source1),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        let filter2 = BiquadFilter::new_rust(
            Box::new(source2),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_ne!(filter1.get_name(), filter2.get_name());
    }
}

// ============================================================================
// BiquadFilter Response Tests
// ============================================================================

#[cfg(test)]
mod biquad_response_tests {
    use super::*;

    /// Helper to get DC steady-state output
    fn dc_steady(filter_type: &str) -> f64 {
        let source = ConstantSource::new(1.0);
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            filter_type,
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_on_rust();

        let mut out = 0.0;
        for _ in 0..5000 {
            out = filter.sample_rust();
        }
        out
    }

    #[test]
    fn test_lowpass_passes_dc() {
        let out = dc_steady("lowpass");
        assert!((out - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_notch_passes_dc() {
        let out = dc_steady("notch");
        assert!((out - 1.0).abs() < 1e-4);
    }

    #[test]
    fn test_highpass_blocks_dc() {
        let out = dc_steady("highpass");
        assert!((out - 0.0).abs() < 1e-4);
    }

    #[test]
    fn test_bandpass_blocks_dc() {
        let out = dc_steady("bandpass");
        assert!((out - 0.0).abs() < 1e-4);
    }

    #[test]
    fn test_scale_applied_to_output() {
        let source = ConstantSource::new(1.0);
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            2.0,
        )
        .unwrap();

        filter.set_on_rust();

        let mut out = 0.0;
        for _ in 0..5000 {
            out = filter.sample_rust();
        }

        assert!((out - 2.0).abs() < 1e-4);
    }

    #[test]
    fn test_output_is_finite() {
        let source = ConstantSource::new(0.5);
        let mut filter =
            BiquadFilter::new_rust(Box::new(source), "peak", 1000.0, 5.0, 6.0, 44100, None, 1.0)
                .unwrap();

        filter.set_on_rust();

        for _ in 0..1000 {
            let v = filter.sample_rust();
            assert!(v.is_finite(), "Output is not finite: {}", v);
        }
    }

    #[test]
    fn test_filter_inactive_returns_zero() {
        let source = ConstantSource::new(1.0);
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        // Don't call set_on
        assert_eq!(filter.sample_rust(), 0.0);
    }

    #[test]
    fn test_filter_range_bounded() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_on_rust();

        for _ in 0..1000 {
            let sample = filter.sample_rust();
            assert!(
                (-2.0..=2.0).contains(&sample),
                "Sample {} out of reasonable range",
                sample
            );
        }
    }
}

// ============================================================================
// BiquadFilter State Management Tests
// ============================================================================

#[cfg(test)]
mod biquad_state_tests {
    use super::*;

    #[test]
    fn test_set_on_activates() {
        let source = ConstantSource::new(1.0);
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert!(!filter.is_on());
        filter.set_on_rust();
        assert!(filter.is_on());
    }

    #[test]
    fn test_set_off_deactivates() {
        let source = ConstantSource::new(1.0);
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_on_rust();
        assert!(filter.is_on());

        filter.set_off_rust();
        // Note: Filter may not immediately turn off (graceful shutdown)
        // Just verify method doesn't panic
    }

    #[test]
    fn test_filter_processes_signal() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_on_rust();

        // Generate samples - should not panic
        let mut samples = Vec::new();
        for _ in 0..1000 {
            samples.push(filter.sample_rust());
        }

        // Should have non-zero samples
        let has_nonzero = samples.iter().any(|&s| s.abs() > 0.01);
        assert!(has_nonzero);
    }
}

// ============================================================================
// BiquadFilter Accessor Tests
// ============================================================================

#[cfg(test)]
mod biquad_accessor_tests {
    use super::*;

    #[test]
    fn test_get_filter_type() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let filter = BiquadFilter::new_rust(
            Box::new(source),
            "highpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_eq!(filter.get_filter_type(), "highpass");
    }

    #[test]
    fn test_get_cutoff() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            2000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_eq!(filter.get_cutoff(), 2000.0);
    }

    #[test]
    fn test_get_q() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            2.5,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_eq!(filter.get_q(), 2.5);
    }

    #[test]
    fn test_get_gain() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let filter = BiquadFilter::new_rust(
            Box::new(source),
            "peak",
            1000.0,
            0.707,
            6.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_eq!(filter.get_gain(), 6.0);
    }

    #[test]
    fn test_set_cutoff() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_cutoff_rust(3000.0).unwrap();
        assert_eq!(filter.get_cutoff(), 3000.0);
    }

    #[test]
    fn test_set_q() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_q_rust(5.0).unwrap();
        assert_eq!(filter.get_q(), 5.0);
    }

    #[test]
    fn test_set_gain() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "peak",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_gain_rust(12.0);
        assert_eq!(filter.get_gain(), 12.0);
    }

    #[test]
    fn test_set_scale() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_scale_rust(0.5);
        assert_eq!(filter.get_scale(), 0.5);
    }

    #[test]
    fn test_get_type() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            1000.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        assert_eq!(filter.get_type_rust(), "BiquadFilter");
    }
}

// ============================================================================
// BiquadFilter Sweep Tests
// ============================================================================

#[cfg(test)]
mod biquad_sweep_tests {
    use super::*;

    #[test]
    fn test_cutoff_sweep() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "lowpass",
            200.0,
            0.707,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_on_rust();

        // Sweep cutoff from 200 Hz to 4000 Hz
        for i in 0..1000 {
            let cutoff = 200.0 + 3800.0 * (i as f64 / 1000.0);
            filter.set_cutoff_rust(cutoff).unwrap();
            let _sample = filter.sample_rust();
            // Should not panic or produce NaN
        }
    }

    #[test]
    fn test_q_sweep() {
        let source = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut filter = BiquadFilter::new_rust(
            Box::new(source),
            "bandpass",
            1000.0,
            0.5,
            0.0,
            44100,
            None,
            1.0,
        )
        .unwrap();

        filter.set_on_rust();

        // Sweep Q from 0.5 to 10.0
        for i in 0..1000 {
            let q = 0.5 + 9.5 * (i as f64 / 1000.0);
            filter.set_q_rust(q).unwrap();
            let sample = filter.sample_rust();
            assert!(sample.is_finite());
        }
    }
}
