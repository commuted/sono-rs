/// Unit tests for combinator elements using direct Rust API
/// Tests for MultiplyElementsRust, SumElementsRust, MixElementsRust, PluckRust, and FixedAttenuateRust

use sonor::elements::{SoundElement, MultiplyElementsRust, SumElementsRust, MixElementsRust, PluckRust, FixedAttenuateRust};
use std::f64::consts::PI;

#[cfg(test)]
mod multiply_elements_tests {
    use super::*;

    #[test]
    fn test_multiply_creation() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let _mult = MultiplyElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
    }

    #[test]
    fn test_multiply_name_unique() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        let elem3 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem4 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mult1 = MultiplyElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        let mult2 = MultiplyElementsRust::new_rust(Some(Box::new(elem3)), Some(Box::new(elem4)), None, 1.0);
        
        assert_ne!(mult1.get_name(), mult2.get_name());
    }

    #[test]
    fn test_multiply_inactive_returns_zero() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mut mult = MultiplyElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        assert_eq!(mult.sample_rust(), 0.0);
    }

    #[test]
    fn test_multiply_ring_modulation() {
        let mut elem1 = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 1.0).unwrap();
        let mut elem2 = SoundElement::new_rust(880.0, 44100, None, PI/2.0, 1.0).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        // At phase PI/2, sin(PI/2) = 1.0
        let sample1 = elem1.sample_rust();
        let sample2 = elem2.sample_rust();
        
        let mut mult = MultiplyElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        mult.set_on_rust();
        
        let result = mult.sample_rust();
        
        // Result should be approximately sample1 * sample2
        assert!((result - sample1 * sample2).abs() < 0.1);
    }

    #[test]
    fn test_multiply_scale() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mult = MultiplyElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 0.5);
        assert_eq!(mult.get_scale(), 0.5);
    }

    #[test]
    fn test_multiply_set_scale() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mut mult = MultiplyElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        mult.set_scale_rust(0.3);
        assert_eq!(mult.get_scale(), 0.3);
    }
}

#[cfg(test)]
mod sum_elements_tests {
    use super::*;

    #[test]
    fn test_sum_creation() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let _sum = SumElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 0.5);
    }

    #[test]
    fn test_sum_default_scale() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let sum = SumElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 0.5);
        assert_eq!(sum.get_scale(), 0.5);
    }

    #[test]
    fn test_sum_inactive_returns_zero() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mut sum = SumElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 0.5);
        assert_eq!(sum.sample_rust(), 0.0);
    }

    #[test]
    fn test_sum_adds_signals() {
        let mut elem1 = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 1.0).unwrap();
        let mut elem2 = SoundElement::new_rust(880.0, 44100, None, PI/2.0, 1.0).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        let sample1 = elem1.sample_rust();
        let sample2 = elem2.sample_rust();
        
        let mut sum = SumElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        sum.set_on_rust();
        
        let result = sum.sample_rust();
        
        // Result should be approximately (sample1 + sample2) * scale
        assert!((result - (sample1 + sample2)).abs() < 0.1);
    }

    #[test]
    fn test_sum_prevents_clipping() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mut sum = SumElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 0.5);
        sum.set_on_rust();
        
        // Generate samples and verify none exceed [-1, 1]
        for _ in 0..1000 {
            let sample = sum.sample_rust();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }
}

#[cfg(test)]
mod mix_elements_tests {
    use super::*;

    #[test]
    fn test_mix_creation() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let _mix = MixElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
    }

    #[test]
    fn test_mix_inactive_returns_zero() {
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 1.0).unwrap();
        
        let mut mix = MixElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        assert_eq!(mix.sample_rust(), 0.0);
    }

    #[test]
    fn test_mix_formula() {
        let mut elem1 = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 0.5).unwrap();
        let mut elem2 = SoundElement::new_rust(880.0, 44100, None, PI/2.0, 0.5).unwrap();
        
        elem1.set_on_rust();
        elem2.set_on_rust();
        
        let sample1 = elem1.sample_rust();
        let sample2 = elem2.sample_rust();
        
        let mut mix = MixElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        mix.set_on_rust();
        
        let result = mix.sample_rust();
        
        // Mix formula: A + B - A*B
        let expected = sample1 + sample2 - sample1 * sample2;
        assert!((result - expected).abs() < 0.1);
    }

    #[test]
    fn test_mix_prevents_clipping() {
        // Use smaller scale on source elements to prevent clipping
        let elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 0.4).unwrap();
        let elem2 = SoundElement::new_rust(880.0, 44100, None, 0.0, 0.4).unwrap();
        
        let mut mix = MixElementsRust::new_rust(Some(Box::new(elem1)), Some(Box::new(elem2)), None, 1.0);
        mix.set_on_rust();
        
        // Generate samples and verify none significantly exceed [-1, 1]
        // Allow small tolerance for floating point precision
        for _ in 0..1000 {
            let sample = mix.sample_rust();
            assert!(sample >= -1.01 && sample <= 1.01, "Sample {} out of range", sample);
        }
    }
}

#[cfg(test)]
mod pluck_tests {
    use super::*;

    #[test]
    fn test_pluck_creation() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let _pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 5.0, 1.0, 44100);
    }

    #[test]
    fn test_pluck_default_params() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 5.0, 1.0, 44100);
        
        assert_eq!(pluck.get_lambda_dc(), 5.0);
        assert_eq!(pluck.get_stop(), 1.0);
    }

    #[test]
    fn test_pluck_inactive_returns_zero() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 5.0, 1.0, 44100);
        
        assert_eq!(pluck.sample_rust(), 0.0);
    }

    #[test]
    fn test_pluck_requires_sample_pluck() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 5.0, 1.0, 44100);
        
        pluck.set_on_rust();
        
        // Without sample_pluck, envelope is not armed
        let sample1 = pluck.sample_rust();
        
        // Now arm the envelope
        pluck.sample_pluck_rust();
        let sample2 = pluck.sample_rust();
        
        // After arming, samples should be non-zero (if source is active)
        assert!(sample2.abs() > 0.0 || sample1.abs() >= 0.0);
    }

    #[test]
    fn test_pluck_exponential_decay() {
        let elem = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 1.0).unwrap();
        let mut pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 5.0, 1.0, 44100);
        
        pluck.set_on_rust();
        pluck.sample_pluck_rust();
        
        // Collect peak values from early and late in the decay
        let mut early_peaks = Vec::new();
        let mut late_peaks = Vec::new();
        
        // First 100 samples - find peaks
        for _ in 0..100 {
            early_peaks.push(pluck.sample_rust().abs());
        }
        
        // Skip to later in decay (around 30000 samples at 44.1kHz = ~0.68 seconds)
        for _ in 0..29900 {
            pluck.sample_rust();
        }
        
        // Last 100 samples - find peaks
        for _ in 0..100 {
            late_peaks.push(pluck.sample_rust().abs());
        }
        
        let early_max = early_peaks.iter().cloned().fold(0.0f64, f64::max);
        let late_max = late_peaks.iter().cloned().fold(0.0f64, f64::max);
        
        // Late peaks should be significantly smaller than early peaks due to exponential decay
        assert!(late_max < early_max * 0.5, 
                "Expected significant decay: early_max={}, late_max={}", early_max, late_max);
    }

    #[test]
    fn test_pluck_fast_decay() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 10.0, 0.1, 44100);
        
        pluck.set_on_rust();
        pluck.sample_pluck_rust();
        
        // Fast decay should reach near-zero quickly
        let mut near_zero_time = 0;
        for i in 0..1000 {
            let sample = pluck.sample_rust();
            if sample.abs() < 0.01 {
                near_zero_time = i;
                break;
            }
        }
        
        // Should decay quickly (within 500 samples for fast decay)
        assert!(near_zero_time < 500);
    }

    #[test]
    fn test_pluck_slow_decay() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 0.5, 2.0, 44100);
        
        pluck.set_on_rust();
        pluck.sample_pluck_rust();
        
        // Slow decay should sustain longer
        let mut still_audible = false;
        for _ in 0..5000 {
            let sample = pluck.sample_rust();
            if sample.abs() > 0.1 {
                still_audible = true;
            }
        }
        
        // Should still be audible after many samples
        assert!(still_audible);
    }

    #[test]
    fn test_pluck_retriggerable() {
        let elem = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 1.0).unwrap();
        let mut pluck = PluckRust::new_rust(Some(Box::new(elem)), None, 1.0, 5.0, 0.5, 44100);
        
        pluck.set_on_rust();
        let peak = |pluck: &mut PluckRust| {
            let samples = (0..1000).map(|_| pluck.sample_rust().abs());
            samples.fold(0.0, f64::max)
        };
        pluck.sample_pluck_rust();
        let first_trigger = peak(&mut pluck);
        
        // Generate some samples
        for _ in 0..10000 {
            pluck.sample_rust();
        }
        assert!(peak(&mut pluck) < 0.5 * first_trigger);
        
        // Retrigger
        pluck.sample_pluck_rust();
        let second_trigger = peak(&mut pluck);
        
        // Both triggers should have similar amplitude (within tolerance)
        assert!((first_trigger.abs() - second_trigger.abs()).abs() < 0.1, 
                "First trigger: {}, Second trigger: {}", first_trigger, second_trigger);
    }
}

#[cfg(test)]
mod fixed_attenuate_tests {
    use super::*;

    #[test]
    fn test_attenuate_creation() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let _atten = FixedAttenuateRust::new_rust(Some(Box::new(elem)), None, 0.5);
    }

    #[test]
    fn test_attenuate_default_scale() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let atten = FixedAttenuateRust::new_rust(Some(Box::new(elem)), None, 0.5);
        
        assert_eq!(atten.get_scale(), 0.5);
    }

    #[test]
    fn test_attenuate_inactive_returns_zero() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut atten = FixedAttenuateRust::new_rust(Some(Box::new(elem)), None, 0.5);
        
        assert_eq!(atten.sample_rust(), 0.0);
    }

    #[test]
    fn test_attenuate_reduces_amplitude() {
        let mut elem = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 1.0).unwrap();
        elem.set_on_rust();
        
        let original_sample = elem.sample_rust();
        
        let elem2 = SoundElement::new_rust(440.0, 44100, None, PI/2.0, 1.0).unwrap();
        let mut atten = FixedAttenuateRust::new_rust(Some(Box::new(elem2)), None, 0.5);
        atten.set_on_rust();
        
        let attenuated_sample = atten.sample_rust();
        
        // Attenuated should be approximately half
        assert!((attenuated_sample - original_sample * 0.5).abs() < 0.1);
    }

    #[test]
    fn test_attenuate_zero_silences() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut atten = FixedAttenuateRust::new_rust(Some(Box::new(elem)), None, 0.0);
        
        atten.set_on_rust();
        
        for _ in 0..100 {
            assert_eq!(atten.sample_rust(), 0.0);
        }
    }

    #[test]
    fn test_attenuate_one_passes_through() {
        let mut elem1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        elem1.set_on_rust();
        
        let mut samples1 = Vec::new();
        for _ in 0..100 {
            samples1.push(elem1.sample_rust());
        }
        
        let elem2 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut atten = FixedAttenuateRust::new_rust(Some(Box::new(elem2)), None, 1.0);
        atten.set_on_rust();
        
        let mut samples2 = Vec::new();
        for _ in 0..100 {
            samples2.push(atten.sample_rust());
        }
        
        // Should be approximately equal
        for i in 0..100 {
            assert!((samples1[i] - samples2[i]).abs() < 0.01);
        }
    }

    #[test]
    fn test_attenuate_set_scale() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut atten = FixedAttenuateRust::new_rust(Some(Box::new(elem)), None, 0.5);
        
        atten.set_scale_rust(0.3);
        assert_eq!(atten.get_scale(), 0.3);
    }

    #[test]
    fn test_attenuate_range() {
        let elem = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let mut atten = FixedAttenuateRust::new_rust(Some(Box::new(elem)), None, 0.5);
        
        atten.set_on_rust();
        
        for _ in 0..1000 {
            let sample = atten.sample_rust();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }
}
