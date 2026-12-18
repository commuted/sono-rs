/// Unit tests for utility functions using direct Rust API
/// Tests for phase alignment utilities (fix_pop, spread_phases, adjust_phases_for_zero_start)
///
/// Note: Psychoacoustic analysis tests are skipped as those features are not implemented
/// in sonor (see FEATURE_COMPARISON.md)

use sonor::util::Util;
use sonor::music::Chord;
use std::f64::consts::PI;

// ============================================================================
// spread_phases Tests
// ============================================================================

#[cfg(test)]
mod spread_phases_tests {
    use super::*;

    #[test]
    fn test_spread_phases_single() {
        let phases = Util::spread_phases(1);
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0], 0.0);
    }

    #[test]
    fn test_spread_phases_two() {
        let phases = Util::spread_phases(2);
        assert_eq!(phases.len(), 2);
        assert_eq!(phases[0], 0.0);
        assert!((phases[1] - PI).abs() < 1e-10);
    }

    #[test]
    fn test_spread_phases_three() {
        let phases = Util::spread_phases(3);
        assert_eq!(phases.len(), 3);
        assert_eq!(phases[0], 0.0);
        assert!((phases[1] - 2.0 * PI / 3.0).abs() < 1e-10);
        assert!((phases[2] - 4.0 * PI / 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_spread_phases_four() {
        let phases = Util::spread_phases(4);
        assert_eq!(phases.len(), 4);
        assert_eq!(phases[0], 0.0);
        assert!((phases[1] - PI / 2.0).abs() < 1e-10);
        assert!((phases[2] - PI).abs() < 1e-10);
        assert!((phases[3] - 3.0 * PI / 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_spread_phases_range() {
        for n in 1..20 {
            let phases = Util::spread_phases(n);
            assert_eq!(phases.len(), n);
            
            // All phases should be in [0, 2π)
            for phase in &phases {
                assert!(*phase >= 0.0 && *phase < 2.0 * PI);
            }
        }
    }

    #[test]
    fn test_spread_phases_evenly_distributed() {
        let n = 8;
        let phases = Util::spread_phases(n);
        let expected_spacing = 2.0 * PI / n as f64;
        
        for i in 0..n {
            let expected = i as f64 * expected_spacing;
            assert!((phases[i] - expected).abs() < 1e-10);
        }
    }
}

// ============================================================================
// adjust_phases_for_zero_start Tests
// ============================================================================

#[cfg(test)]
mod adjust_phases_tests {
    use super::*;

    #[test]
    fn test_adjust_phases_single_zero() {
        let mut phases = vec![0.0];
        Util::adjust_phases_for_zero_start(&mut phases);
        // Single phase at 0 should stay at 0
        assert_eq!(phases[0], 0.0);
    }

    #[test]
    fn test_adjust_phases_two_opposite() {
        let mut phases = vec![0.0, PI];
        Util::adjust_phases_for_zero_start(&mut phases);
        
        // sin(0) + sin(π) = 0 + 0 = 0, already at zero
        // Phases might be adjusted slightly but sum should be near zero
        let sum = phases.iter().map(|p| p.sin()).sum::<f64>();
        assert!(sum.abs() < 1e-6);
    }

    #[test]
    fn test_adjust_phases_achieves_zero_sum() {
        // Start with phases that don't sum to zero
        let mut phases = vec![0.0, PI / 4.0, PI / 2.0];
        
        Util::adjust_phases_for_zero_start(&mut phases);
        
        // After adjustment, sum of sin(phase) should be near zero
        let sum = phases.iter().map(|p| p.sin()).sum::<f64>();
        assert!(sum.abs() < 1e-6, "Sum of sin(phases) = {}, expected ~0", sum);
    }

    #[test]
    fn test_adjust_phases_preserves_count() {
        for n in 1..10 {
            let mut phases = Util::spread_phases(n);
            let original_len = phases.len();
            
            Util::adjust_phases_for_zero_start(&mut phases);
            
            assert_eq!(phases.len(), original_len);
        }
    }

    #[test]
    fn test_adjust_phases_range_bounded() {
        let mut phases = vec![0.0, PI / 3.0, 2.0 * PI / 3.0, PI];
        
        Util::adjust_phases_for_zero_start(&mut phases);
        
        // All phases should remain in reasonable range
        for phase in &phases {
            assert!(phase.abs() < 10.0, "Phase {} out of reasonable range", phase);
        }
    }
}

// ============================================================================
// fix_pop Tests
// ============================================================================

#[cfg(test)]
mod fix_pop_tests {
    use super::*;

    #[test]
    fn test_fix_pop_on_major_chord() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok());
    }

    #[test]
    fn test_fix_pop_on_minor_chord() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "minor", false).unwrap();
        
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok());
    }

    #[test]
    fn test_fix_pop_on_7th_chord() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "7", false).unwrap();
        
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok());
    }

    #[test]
    fn test_fix_pop_on_empty_chord() {
        let mut chord = Chord::new();
        
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok());
    }

    #[test]
    fn test_fix_pop_returns_ok() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok());
    }

    #[test]
    fn test_fix_pop_does_not_panic() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        // Should not panic
        let _ = Util::fix_pop(&mut chord);
    }

    #[test]
    fn test_fix_pop_on_different_chord_types() {
        let chord_types = vec!["major", "minor", "dim", "aug", "7", "maj7", "m7"];
        
        for chord_type in chord_types {
            let mut chord = Chord::new();
            chord.make_a_chord(4, "C", chord_type, false).unwrap();
            
            let result = Util::fix_pop(&mut chord);
            assert!(result.is_ok(), "fix_pop failed for {} chord", chord_type);
        }
    }

    #[test]
    fn test_fix_pop_multiple_times() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        // Apply fix_pop multiple times - should not error
        for _ in 0..5 {
            let result = Util::fix_pop(&mut chord);
            assert!(result.is_ok());
        }
    }

    #[test]
    fn test_fix_pop_on_different_octaves() {
        for octave in 2..7 {
            let mut chord = Chord::new();
            chord.make_a_chord(octave, "C", "major", false).unwrap();
            
            let result = Util::fix_pop(&mut chord);
            assert!(result.is_ok(), "fix_pop failed for octave {}", octave);
        }
    }

    #[test]
    fn test_fix_pop_on_different_roots() {
        let roots = vec!["C", "D", "E", "F", "G", "A", "B", "C#", "Eb"];
        
        for root in roots {
            let mut chord = Chord::new();
            chord.make_a_chord(4, root, "major", false).unwrap();
            
            let result = Util::fix_pop(&mut chord);
            assert!(result.is_ok(), "fix_pop failed for root {}", root);
        }
    }

    // Note: The actual effectiveness of fix_pop (reducing onset clicks)
    // is tested in examples/test_fix_pop.rs which generates audio files
    // and measures amplitude/derivative reduction.
    // These unit tests verify the API works correctly.
}

// ============================================================================
// Integration Tests
// ============================================================================

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_spread_and_adjust_workflow() {
        // Simulate the workflow used in fix_pop
        let n = 3;
        let mut phases = Util::spread_phases(n);
        
        // Phases should be evenly spread
        assert_eq!(phases.len(), n);
        
        // Adjust for zero start
        Util::adjust_phases_for_zero_start(&mut phases);
        
        // Sum should be near zero
        let sum = phases.iter().map(|p| p.sin()).sum::<f64>();
        assert!(sum.abs() < 1e-6);
    }

    #[test]
    fn test_fix_pop_workflow() {
        // Create chord, apply fix_pop, verify it works
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        // Apply fix_pop
        Util::fix_pop(&mut chord).unwrap();
        
        // Activate and generate samples - should not panic
        chord.set_on();
        for _ in 0..1000 {
            chord.sample();
        }
    }

    #[test]
    fn test_fix_pop_with_pluck() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", true).unwrap();
        
        // Apply fix_pop
        Util::fix_pop(&mut chord).unwrap();
        
        // Activate, arm pluck, and generate samples
        chord.set_on();
        chord.sample_pluck();
        
        for _ in 0..1000 {
            chord.sample();
        }
    }

    #[test]
    fn test_multiple_chords_independent() {
        let mut chord1 = Chord::new();
        chord1.make_a_chord(4, "C", "major", false).unwrap();
        Util::fix_pop(&mut chord1).unwrap();
        
        let mut chord2 = Chord::new();
        chord2.make_a_chord(4, "G", "major", false).unwrap();
        Util::fix_pop(&mut chord2).unwrap();
        
        // Both should work independently
        chord1.set_on();
        chord2.set_on();
        
        for _ in 0..100 {
            chord1.sample();
            chord2.sample();
        }
    }
}

// ============================================================================
// Notes on Skipped Tests
// ============================================================================

// The following test categories from test_util.py are NOT ported because
// the underlying features are not implemented in sonor (see FEATURE_COMPARISON.md):
//
// 1. min_derivative tests - Requires scipy-like optimization library
//    - TestMinDerivativeBasic
//    - TestMinDerivativeEmptyChord
//    - TestMinDerivativeSingleElement
//    - TestMinDerivativeMultipleElements
//    - TestMinDerivativeComparison
//
// 2. Psychoacoustic analysis tests - Requires MPEG-2 Model 2 implementation
//    - TestAbsoluteThresholdOfHearing
//    - TestFreqToBark
//    - TestBarkToFreq
//    - TestGetCriticalBand
//    - TestSpreadingFunction
//    - TestEstimateTonality
//    - TestCalculateMaskingThreshold
//    - TestCalculateSMR
//
// 3. WAV file analysis tests - Requires FFT and psychoacoustic analysis
//    - TestReadWAVFile
//    - TestAnalyzeSpectrum
//    - TestSelectFrequenciesPsychoacoustic
//    - TestCreateSoundFromComponents
//    - TestWAVToChord
//    - TestArrayToChord
//
// These features represent approximately 49% of the sono library functionality
// that is not yet implemented in sonor. See FEATURE_COMPARISON.md for details
// on implementation priorities and required dependencies.
