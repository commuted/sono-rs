/// Comprehensive unit tests using direct Rust API (hierarchical access)
/// These tests use the *_rust() methods to test without PyO3 dependencies

use sonor::elements::SoundElement;
use std::f64::consts::PI;

#[cfg(test)]
mod sound_element_tests {
    use super::*;

    // ============================================================================
    // Initialization & Defaults Tests
    // ============================================================================

    #[test]
    fn test_frequency_default_440() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_frequency(), 440.0);
    }

    #[test]
    fn test_sample_rate_default_44100() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_sample_rate(), 44100);
    }

    #[test]
    fn test_phase_default_zero() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_phase(), 0.0);
    }

    #[test]
    fn test_scale_default_one() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 1.0, 1.0).unwrap();
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_custom_frequency() {
        let elem = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_frequency(), 880.0);
    }

    #[test]
    fn test_custom_sample_rate() {
        let elem = SoundElement::new_rust(440.0, 48000, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_sample_rate(), 48000);
    }

    #[test]
    fn test_custom_phase() {
        let elem = SoundElement::new_rust(440.0, 44100, None, PI / 2.0, 1.0).unwrap();
        assert!((elem.get_phase() - PI / 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_custom_scale() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 0.5).unwrap();
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_name_includes_sound_element() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert!(elem.get_name().contains("SoundElement"));
    }

    #[test]
    fn test_name_is_unique() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    // ============================================================================
    // Validation Tests
    // ============================================================================

    #[test]
    fn test_zero_frequency_error() {
        let result = SoundElement::new_rust(0.0, 44100, None, 0.0, 1.0);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Frequency must be positive"));
    }

    #[test]
    fn test_negative_frequency_error() {
        let result = SoundElement::new_rust(-440.0, 44100, None, 0.0, 1.0);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Frequency must be positive"));
    }

    #[test]
    fn test_zero_sample_rate_error() {
        let result = SoundElement::new_rust(440.0, 0, None, 0.0, 1.0);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Sample rate must be positive"));
    }

    #[test]
    fn test_negative_sample_rate_error() {
        let result = SoundElement::new_rust(440.0, -44100, None, 0.0, 1.0);
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert!(err.contains("Sample rate must be positive"));
    }

    // ============================================================================
    // Sample Generation Tests
    // ============================================================================

    #[test]
    fn test_sample_without_set_on_returns_zero() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let sample = elem.sample_rust();
        assert_eq!(sample, 0.0);
    }

    #[test]
    fn test_sample_with_set_on_returns_sine() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        let sample = elem.sample_rust();
        // First sample at phase=0 should be sin(0) = 0
        assert!((sample - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_sample_phase_progression() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        let sample1 = elem.sample_rust();
        let phase1 = elem.get_phase();
        let sample2 = elem.sample_rust();
        let phase2 = elem.get_phase();
        
        // Phase should advance
        assert!(phase2 > phase1);
        // Samples should be different
        assert_ne!(sample1, sample2);
    }

    #[test]
    fn test_sample_with_phase_offset() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, PI / 2.0, 1.0).unwrap();
        elem.set_on_rust();
        let sample = elem.sample_rust();
        // At phase=π/2, sin(π/2) = 1.0
        assert!((sample - 1.0).abs() < 1e-10);
    }

    #[test]
    fn test_sample_with_scale() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, PI / 2.0, 0.5).unwrap();
        elem.set_on_rust();
        let sample = elem.sample_rust();
        // At phase=π/2, sin(π/2) * 0.5 = 0.5
        assert!((sample - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_sample_frequency_accuracy() {
        let freq = 440.0;
        let sample_rate = 44100;
        let mut elem = SoundElement::new_rust(freq, sample_rate, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        // Generate one full period
        let samples_per_period = (sample_rate as f64 / freq) as usize;
        let mut samples = Vec::new();
        for _ in 0..samples_per_period {
            samples.push(elem.sample_rust());
        }
        
        // After one period, phase should be close to 2π
        let expected_phase = 2.0 * PI;
        assert!((elem.get_phase() - expected_phase).abs() < 0.1);
    }

    #[test]
    fn test_sample_wraps_at_2pi() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        // Generate many samples to ensure phase wraps
        for _ in 0..44100 {
            elem.sample_rust();
        }
        
        // Phase should be wrapped to [0, 2π)
        let phase = elem.get_phase();
        assert!(phase >= 0.0 && phase < 2.0 * PI);
    }

    #[test]
    fn test_sample_range() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        // Generate samples and verify range
        for _ in 0..1000 {
            let sample = elem.sample_rust();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }

    // ============================================================================
    // State Management Tests
    // ============================================================================

    #[test]
    fn test_set_on_activates() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert!(!elem.is_on());
        elem.set_on_rust();
        assert!(elem.is_on());
    }

    #[test]
    fn test_set_off_deactivates() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        assert!(elem.is_on());
        elem.set_off_rust();
        // Note: set_off doesn't immediately turn off, it waits for zero crossing
        // So we just verify the method doesn't panic
    }

    #[test]
    fn test_set_off_graceful_shutdown() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        elem.set_off_rust();
        
        // Generate samples until settled_off
        let mut count = 0;
        while !elem.is_settled_off() && count < 1000 {
            elem.sample_rust();
            count += 1;
        }
        
        // Should eventually settle off
        assert!(elem.is_settled_off());
        assert!(!elem.is_on());
    }

    // ============================================================================
    // MIDI Conversion Tests
    // ============================================================================

    #[test]
    fn test_midi_note_a4_is_440() {
        let freq = SoundElement::midi_note_to_freq(69);
        assert!((freq - 440.0).abs() < 0.01);
    }

    #[test]
    fn test_midi_note_a5_is_880() {
        let freq = SoundElement::midi_note_to_freq(81);
        assert!((freq - 880.0).abs() < 0.01);
    }

    #[test]
    fn test_midi_note_c4_is_261_63() {
        let freq = SoundElement::midi_note_to_freq(60);
        assert!((freq - 261.63).abs() < 0.01);
    }

    #[test]
    fn test_midi_key_from_freq_440() {
        let key = SoundElement::midi_key_from_freq_rust(440.0).unwrap();
        assert!((key - 69.0).abs() < 0.01);
    }

    #[test]
    fn test_midi_key_from_freq_880() {
        let key = SoundElement::midi_key_from_freq_rust(880.0).unwrap();
        assert!((key - 81.0).abs() < 0.01);
    }

    #[test]
    fn test_midi_note_microtonal() {
        // Test that MIDI conversion is continuous
        let freq1 = SoundElement::midi_note_to_freq(69);
        let freq2 = SoundElement::midi_note_to_freq(70);
        assert!(freq2 > freq1);
        
        // Semitone ratio should be 2^(1/12)
        let ratio = freq2 / freq1;
        let expected_ratio = 2.0_f64.powf(1.0 / 12.0);
        assert!((ratio - expected_ratio).abs() < 0.001);
    }

    // ============================================================================
    // Scale Tests
    // ============================================================================

    #[test]
    fn test_get_scale() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 0.7).unwrap();
        assert_eq!(elem.get_scale_rust(), 0.7);
    }

    #[test]
    fn test_set_scale() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_scale_rust(0.3);
        assert_eq!(elem.get_scale(), 0.3);
        assert_eq!(elem.get_scale_rust(), 0.3);
    }

    #[test]
    fn test_scale_affects_output() {
        let mut elem1 = SoundElement::new_rust(440.0, 44100, None, PI / 2.0, 1.0).unwrap();
        let mut elem2 = SoundElement::new_rust(440.0, 44100, None, PI / 2.0, 0.5).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        let sample1 = elem1.sample_rust();
        let sample2 = elem2.sample_rust();
        
        // sample2 should be half of sample1
        assert!((sample2 - sample1 * 0.5).abs() < 1e-10);
    }

    // ============================================================================
    // Type Tests
    // ============================================================================

    #[test]
    fn test_get_type() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_type_rust(), "SoundElement");
    }

    #[test]
    fn test_get_name() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let name = elem.get_name_rust();
        assert!(name.contains("SoundElement"));
    }

    // ============================================================================
    // Integration Tests
    // ============================================================================

    #[test]
    fn test_generate_one_second_audio() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        let mut samples = Vec::new();
        for _ in 0..44100 {
            samples.push(elem.sample_rust());
        }
        
        assert_eq!(samples.len(), 44100);
        
        // Verify all samples are in valid range
        for sample in &samples {
            assert!(sample >= &-1.0 && sample <= &1.0);
        }
        
        // Verify we have both positive and negative samples (sine wave)
        let has_positive = samples.iter().any(|&s| s > 0.5);
        let has_negative = samples.iter().any(|&s| s < -0.5);
        assert!(has_positive && has_negative);
    }

    #[test]
    fn test_frequency_change_during_playback() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        // Generate some samples at 440 Hz
        for _ in 0..1000 {
            elem.sample_rust();
        }
        
        // Change frequency
        elem.set_frequency(880.0).unwrap();
        
        // Generate more samples at 880 Hz
        for _ in 0..1000 {
            elem.sample_rust();
        }
        
        // Should complete without panic
        assert_eq!(elem.get_frequency(), 880.0);
    }

    #[test]
    fn test_multiple_elements_independent() {
        let mut elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        // Generate samples from both
        let _sample1 = elem1.sample_rust();
        let _sample2 = elem2.sample_rust();
        
        // They should be independent
        assert_ne!(elem1.get_phase(), elem2.get_phase());
        
        // Generate more samples
        for _ in 0..100 {
            elem1.sample_rust();
            elem2.sample_rust();
        }
        
        // Phases should still be different
        assert_ne!(elem1.get_phase(), elem2.get_phase());
    }
}
