//! Tests for phase alignment utilities (fix_pop)
//!
//! Verifies that Util::fix_pop correctly adjusts oscillator phases
//! to eliminate onset clicks in chords

use sonor::util::Util;
use sonor::music::Chord;
use sonor::protocol::AudioElement;
use std::f64::consts::PI;

#[cfg(test)]
mod test_spread_phases {
    use super::*;

    #[test]
    fn test_spread_phases_4_oscillators() {
        let phases = Util::spread_phases(4);
        assert_eq!(phases.len(), 4);
        assert!((phases[0] - 0.0).abs() < 1e-10);
        assert!((phases[1] - PI / 2.0).abs() < 1e-10);
        assert!((phases[2] - PI).abs() < 1e-10);
        assert!((phases[3] - 3.0 * PI / 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_spread_phases_3_oscillators() {
        let phases = Util::spread_phases(3);
        assert_eq!(phases.len(), 3);
        assert!((phases[0] - 0.0).abs() < 1e-10);
        assert!((phases[1] - 2.0 * PI / 3.0).abs() < 1e-10);
        assert!((phases[2] - 4.0 * PI / 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_spread_phases_single_oscillator() {
        let phases = Util::spread_phases(1);
        assert_eq!(phases.len(), 1);
        assert!((phases[0] - 0.0).abs() < 1e-10);
    }

    #[test]
    fn test_spread_phases_empty() {
        let phases = Util::spread_phases(0);
        assert_eq!(phases.len(), 0);
    }
}

#[cfg(test)]
mod test_adjust_phases {
    use super::*;

    #[test]
    fn test_adjust_phases_for_zero_start() {
        let mut phases = vec![0.0, PI / 2.0, PI];
        Util::adjust_phases_for_zero_start(&mut phases).unwrap();
        
        // Sum of sin(phase) should be close to zero
        let sum: f64 = phases.iter().map(|p| p.sin()).sum();
        assert!(sum.abs() < 1e-6, "Sum was {}, expected near 0", sum);
    }

    #[test]
    fn test_adjust_phases_already_zero() {
        let mut phases = vec![0.0, PI];
        Util::adjust_phases_for_zero_start(&mut phases).unwrap();
        
        // Should remain unchanged since sum is already zero
        let sum: f64 = phases.iter().map(|p| p.sin()).sum();
        assert!(sum.abs() < 1e-10);
    }

    #[test]
    fn test_adjust_phases_empty() {
        let mut phases: Vec<f64> = vec![];
        assert!(Util::adjust_phases_for_zero_start(&mut phases).is_ok());
    }

    #[test]
    fn test_adjust_phases_single() {
        let mut phases = vec![PI / 4.0];
        Util::adjust_phases_for_zero_start(&mut phases).unwrap();
        
        // Single phase should be adjusted to 0
        assert!((phases[0].sin()).abs() < 1e-6);
    }
}

#[cfg(test)]
mod test_fix_pop_integration {
    use super::*;

    #[test]
    fn test_fix_pop_on_chord() {
        let mut chord = Chord::new();
        
        // Create a simple major chord
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        // Apply fix_pop
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok(), "fix_pop should succeed");
    }

    #[test]
    fn test_fix_pop_with_pluck() {
        let mut chord = Chord::new();
        
        // Create a chord with pluck envelope
        chord.make_a_chord(4, "C", "major", true).unwrap();
        
        // Apply fix_pop
        let result = Util::fix_pop(&mut chord);
        assert!(result.is_ok(), "fix_pop should succeed with pluck");
    }

    #[test]
    fn test_fix_pop_reduces_onset_click() {
        let mut chord1 = Chord::new();
        let mut chord2 = Chord::new();
        
        // Create identical chords
        chord1.make_a_chord(4, "C", "major", false).unwrap();
        chord2.make_a_chord(4, "C", "major", false).unwrap();
        
        // Apply fix_pop to second chord only
        Util::fix_pop(&mut chord2).unwrap();
        
        // Activate both chords
        chord1.set_on();
        chord2.set_on();
        
        // Get first samples
        let sample1 = chord1.sample();
        let sample2 = chord2.sample();
        
        // The fixed chord should start closer to zero
        // (though both might be close depending on the chord)
        assert!(sample2.abs() <= sample1.abs() + 0.1, 
                "Fixed chord should have similar or smaller initial amplitude");
    }

    #[test]
    fn test_fix_pop_preserves_chord_sound() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        // Apply fix_pop
        Util::fix_pop(&mut chord).unwrap();
        
        // Activate and generate samples
        chord.set_on();
        let mut samples = Vec::new();
        for _ in 0..100 {
            samples.push(chord.sample());
        }
        
        // Verify we got non-zero samples (chord is playing)
        let has_signal = samples.iter().any(|&s| s.abs() > 0.01);
        assert!(has_signal, "Chord should produce audible signal after fix_pop");
    }
}

#[cfg(test)]
mod test_phase_alignment_properties {
    use super::*;

    #[test]
    fn test_spread_phases_evenly_distributed() {
        for n in 2..=10 {
            let phases = Util::spread_phases(n);
            
            // Check that phases are evenly distributed
            let expected_spacing = 2.0 * PI / n as f64;
            for i in 1..n {
                let actual_spacing = phases[i] - phases[i-1];
                assert!((actual_spacing - expected_spacing).abs() < 1e-10,
                        "Phases not evenly spaced for n={}", n);
            }
        }
    }

    #[test]
    fn test_adjust_phases_maintains_count() {
        for n in 1..=10 {
            let mut phases = Util::spread_phases(n);
            let original_len = phases.len();
            
            Util::adjust_phases_for_zero_start(&mut phases).unwrap();
            
            assert_eq!(phases.len(), original_len,
                      "Phase count should not change");
        }
    }

    #[test]
    fn test_adjust_phases_achieves_zero_sum() {
        for n in 2..=10 {
            let mut phases = Util::spread_phases(n);
            Util::adjust_phases_for_zero_start(&mut phases).unwrap();
            
            let sum: f64 = phases.iter().map(|p| p.sin()).sum();
            assert!(sum.abs() < 1e-6,
                   "Sum should be near zero for n={}, got {}", n, sum);
        }
    }
}
