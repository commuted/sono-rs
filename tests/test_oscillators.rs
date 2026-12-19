/// Unit tests for oscillator elements using direct Rust API
/// Tests for SawtoothElement, SquareElement, and WhiteNoiseElement

use sonor::oscillators::{SawtoothElement, SquareElement, WhiteNoiseElement};
use std::f64::consts::PI;

#[cfg(test)]
mod sawtooth_tests {
    use super::*;

    // ============================================================================
    // Initialization Tests
    // ============================================================================

    #[test]
    fn test_sawtooth_default_frequency() {
        let elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_frequency(), 440.0);
    }

    #[test]
    fn test_sawtooth_default_sample_rate() {
        let elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_sample_rate(), 44100);
    }

    #[test]
    fn test_sawtooth_default_phase() {
        let elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_phase(), 0.0);
    }

    #[test]
    fn test_sawtooth_default_scale() {
        let elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_sawtooth_custom_frequency() {
        let elem = SawtoothElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.get_frequency(), 880.0);
    }

    #[test]
    fn test_sawtooth_name_unique() {
        let elem1 = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    // ============================================================================
    // Validation Tests
    // ============================================================================

    #[test]
    fn test_sawtooth_zero_frequency_error() {
        let result = SawtoothElement::new_rust(0.0, 44100, None, 0.0, 1.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_sawtooth_negative_frequency_error() {
        let result = SawtoothElement::new_rust(-440.0, 44100, None, 0.0, 1.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_sawtooth_zero_sample_rate_error() {
        let result = SawtoothElement::new_rust(440.0, 0, None, 0.0, 1.0);
        assert!(result.is_err());
    }

    // ============================================================================
    // Sample Generation Tests
    // ============================================================================

    #[test]
    fn test_sawtooth_inactive_returns_zero() {
        let mut elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        assert_eq!(elem.sample_rust(), 0.0);
    }

    #[test]
    fn test_sawtooth_active_generates_samples() {
        let mut elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        let sample = elem.sample_rust();
        assert!(sample >= -1.0 && sample <= 1.0);
    }

    #[test]
    fn test_sawtooth_waveform_shape() {
        let mut elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        // Sawtooth should ramp from -1 to 1
        let mut samples = Vec::new();
        for _ in 0..100 {
            samples.push(elem.sample_rust());
        }
        
        // Check that samples generally increase (sawtooth ramp)
        let mut increasing_count = 0;
        for i in 1..samples.len() {
            if samples[i] > samples[i-1] {
                increasing_count += 1;
            }
        }
        
        // Most samples should be increasing (allowing for phase wrap)
        assert!(increasing_count > 80);
    }

    #[test]
    fn test_sawtooth_range() {
        let mut elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem.set_on_rust();
        
        for _ in 0..1000 {
            let sample = elem.sample_rust();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }

    #[test]
    fn test_sawtooth_scale_affects_amplitude() {
        let mut elem = SawtoothElement::new_rust(440.0, 44100, None, 0.0, 0.5).unwrap();
        elem.set_on_rust();
        
        for _ in 0..1000 {
            let sample = elem.sample_rust();
            assert!(sample >= -0.5 && sample <= 0.5);
        }
    }
}

#[cfg(test)]
mod square_tests {
    use super::*;

    // ============================================================================
    // Initialization Tests
    // ============================================================================

    #[test]
    fn test_square_default_frequency() {
        let elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        assert_eq!(elem.get_frequency(), 440.0);
    }

    #[test]
    fn test_square_default_duty_cycle() {
        let elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        assert!((elem.get_duty_cycle() - 0.5).abs() < 1e-10);
    }

    #[test]
    fn test_square_custom_duty_cycle() {
        let elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.25).unwrap();
        assert!((elem.get_duty_cycle() - 0.25).abs() < 1e-10);
    }

    #[test]
    fn test_square_name_unique() {
        let elem1 = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        let elem2 = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    // ============================================================================
    // Validation Tests
    // ============================================================================

    #[test]
    fn test_square_zero_frequency_error() {
        let result = SquareElement::new_rust(0.0, 44100, None, 0.0, 1.0, 0.5);
        assert!(result.is_err());
    }

    #[test]
    fn test_square_invalid_duty_cycle_low() {
        let result = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, -0.1);
        assert!(result.is_err());
    }

    #[test]
    fn test_square_invalid_duty_cycle_high() {
        let result = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 1.1);
        assert!(result.is_err());
    }

    #[test]
    fn test_square_duty_cycle_boundary_zero() {
        let result = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_square_duty_cycle_boundary_one() {
        let result = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 1.0);
        assert!(result.is_err());
    }

    // ============================================================================
    // Sample Generation Tests
    // ============================================================================

    #[test]
    fn test_square_inactive_returns_zero() {
        let mut elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        assert_eq!(elem.sample_rust(), 0.0);
    }

    #[test]
    fn test_square_active_generates_samples() {
        let mut elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        elem.set_on_rust();
        let sample = elem.sample_rust();
        assert!(sample >= -1.0 && sample <= 1.0);
    }

    #[test]
    fn test_square_waveform_binary() {
        let mut elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        elem.set_on_rust();
        
        // Square wave should be mostly at -1 or 1
        let mut samples = Vec::new();
        for _ in 0..1000 {
            samples.push(elem.sample_rust());
        }
        
        // Count samples near extremes
        let near_extremes = samples.iter()
            .filter(|&&s| (s - 1.0).abs() < 0.1 || (s + 1.0).abs() < 0.1)
            .count();
        
        // Most samples should be near -1 or 1
        assert!(near_extremes > 900);
    }

    #[test]
    fn test_square_duty_cycle_25_percent() {
        let mut elem = SquareElement::new_rust(100.0, 44100, None, 0.0, 1.0, 0.25).unwrap();
        elem.set_on_rust();
        
        // Generate one period
        let samples_per_period = 44100 / 100;
        let mut high_count = 0;
        
        for _ in 0..samples_per_period {
            if elem.sample_rust() > 0.0 {
                high_count += 1;
            }
        }
        
        // Should be approximately 25% high
        let duty_ratio = high_count as f64 / samples_per_period as f64;
        assert!((duty_ratio - 0.25).abs() < 0.05);
    }

    #[test]
    fn test_square_duty_cycle_75_percent() {
        let mut elem = SquareElement::new_rust(100.0, 44100, None, 0.0, 1.0, 0.75).unwrap();
        elem.set_on_rust();
        
        let samples_per_period = 44100 / 100;
        let mut high_count = 0;
        
        for _ in 0..samples_per_period {
            if elem.sample_rust() > 0.0 {
                high_count += 1;
            }
        }
        
        let duty_ratio = high_count as f64 / samples_per_period as f64;
        assert!((duty_ratio - 0.75).abs() < 0.05);
    }

    #[test]
    fn test_square_set_duty_cycle() {
        let mut elem = SquareElement::new_rust(440.0, 44100, None, 0.0, 1.0, 0.5).unwrap();
        elem.set_duty_cycle_rust(0.3);
        assert!((elem.get_duty_cycle() - 0.3).abs() < 1e-10);
    }
}

#[cfg(test)]
mod white_noise_tests {
    use super::*;

    // ============================================================================
    // Initialization Tests
    // ============================================================================

    #[test]
    fn test_noise_default_scale() {
        let elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        assert_eq!(elem.get_scale(), 1.0);
    }

    #[test]
    fn test_noise_custom_scale() {
        let elem = WhiteNoiseElement::new_rust(None, 0.5, None).unwrap();
        assert_eq!(elem.get_scale(), 0.5);
    }

    #[test]
    fn test_noise_with_seed() {
        let elem = WhiteNoiseElement::new_rust(None, 1.0, Some(42)).unwrap();
        assert!(elem.get_name().contains("WhiteNoiseElement"));
    }

    #[test]
    fn test_noise_name_unique() {
        let elem1 = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        let elem2 = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        assert_ne!(elem1.get_name(), elem2.get_name());
    }

    // ============================================================================
    // Sample Generation Tests
    // ============================================================================

    #[test]
    fn test_noise_inactive_returns_zero() {
        let mut elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        assert_eq!(elem.sample_rust(), 0.0);
    }

    #[test]
    fn test_noise_active_generates_samples() {
        let mut elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        elem.set_on_rust();
        let sample = elem.sample_rust();
        assert!(sample >= -1.0 && sample <= 1.0);
    }

    #[test]
    fn test_noise_range() {
        let mut elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        elem.set_on_rust();
        
        for _ in 0..1000 {
            let sample = elem.sample_rust();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }

    #[test]
    fn test_noise_scale_affects_amplitude() {
        let mut elem = WhiteNoiseElement::new_rust(None, 0.5, None).unwrap();
        elem.set_on_rust();
        
        for _ in 0..1000 {
            let sample = elem.sample_rust();
            assert!(sample >= -0.5 && sample <= 0.5);
        }
    }

    #[test]
    fn test_noise_randomness() {
        let mut elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        elem.set_on_rust();
        
        // Generate samples and check they're not all the same
        let mut samples = Vec::new();
        for _ in 0..100 {
            samples.push(elem.sample_rust());
        }
        
        // Check variance - noise should have high variance
        let mean: f64 = samples.iter().sum::<f64>() / samples.len() as f64;
        let variance: f64 = samples.iter()
            .map(|&s| (s - mean).powi(2))
            .sum::<f64>() / samples.len() as f64;
        
        // White noise should have significant variance
        assert!(variance > 0.1);
    }

    #[test]
    fn test_noise_seeded_reproducible() {
        let mut elem1 = WhiteNoiseElement::new_rust(None, 1.0, Some(42)).unwrap();
        let mut elem2 = WhiteNoiseElement::new_rust(None, 1.0, Some(42)).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        // Same seed should produce same sequence
        for _ in 0..100 {
            assert_eq!(elem1.sample_rust(), elem2.sample_rust());
        }
    }

    #[test]
    fn test_noise_different_seeds_different() {
        let mut elem1 = WhiteNoiseElement::new_rust(None, 1.0, Some(42)).unwrap();
        let mut elem2 = WhiteNoiseElement::new_rust(None, 1.0, Some(43)).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        // Different seeds should produce different sequences
        let mut different_count = 0;
        for _ in 0..100 {
            if elem1.sample_rust() != elem2.sample_rust() {
                different_count += 1;
            }
        }
        
        // Most samples should be different
        assert!(different_count > 90);
    }

    #[test]
    fn test_noise_mean_near_zero() {
        let mut elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        elem.set_on_rust();
        
        // Generate many samples
        let mut sum = 0.0;
        let count = 10000;
        for _ in 0..count {
            sum += elem.sample_rust();
        }
        
        let mean = sum / count as f64;
        
        // Mean should be close to zero for white noise
        assert!(mean.abs() < 0.1);
    }

    #[test]
    fn test_noise_set_scale() {
        let mut elem = WhiteNoiseElement::new_rust(None, 1.0, None).unwrap();
        elem.set_scale_rust(0.3);
        assert_eq!(elem.get_scale(), 0.3);
    }
}
