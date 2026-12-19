/// Unit tests for music abstractions using direct Rust API
/// Tests for Chord and Instrument

use sonor::music::{Chord, Instrument};
use sonor::elements::SoundElement;
use sonor::protocol::AudioElement;
use std::f64::consts::PI;

// ============================================================================
// Chord Default Tests
// ============================================================================

#[cfg(test)]
mod chord_defaults_tests {
    use super::*;

    #[test]
    fn test_default_type() {
        let chord = Chord::new();
        assert_eq!(chord.get_type(), "Chord");
    }

    #[test]
    fn test_default_name_format() {
        let chord = Chord::new();
        assert!(chord.get_name().starts_with("Chord_"));
    }

    #[test]
    fn test_default_name_is_unique() {
        let chord1 = Chord::new();
        let chord2 = Chord::new();
        assert_ne!(chord1.get_name(), chord2.get_name());
    }

    #[test]
    fn test_default_sample_returns_zero() {
        let mut chord = Chord::new();
        assert_eq!(chord.sample(), 0.0);
    }
}

// ============================================================================
// Chord make_a_chord Tests
// ============================================================================

#[cfg(test)]
mod chord_make_a_chord_tests {
    use super::*;

    #[test]
    fn test_make_major_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "major", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_minor_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "minor", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_diminished_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "dim", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_augmented_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "aug", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_sus2_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "sus2", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_sus4_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "sus4", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_7_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "7", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_maj7_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "maj7", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_m7_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "m7", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_dim7_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "dim7", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_9_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "9", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_maj9_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "maj9", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_m9_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "m9", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_11_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "11", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_13_chord_is_unknown() {
        // sono's chord table has no "13"; sono plays just the root for it
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "13", false);
        assert!(result.is_err());
    }

    #[test]
    fn test_make_add9_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "add9", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_6_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "6", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_m6_chord() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "m6", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_chord_with_sharps() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C#", "major", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_chord_with_flats() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "Db", "major", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_chord_different_octaves() {
        for octave in 0..8 {
            let mut chord = Chord::new();
            let result = chord.make_a_chord(octave, "C", "major", false);
            assert!(result.is_ok(), "Failed for octave {}", octave);
        }
    }

    #[test]
    fn test_make_chord_with_pluck() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "major", true);
        assert!(result.is_ok());
    }

    #[test]
    fn test_make_chord_without_pluck() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "major", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_invalid_root_note() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "H", "major", false);
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_chord_quality() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "invalid_quality", false);
        assert!(result.is_err());
    }

    #[test]
    fn test_slash_bass_notation() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "major/E", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_omit_notation() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "major(omit5)", false);
        assert!(result.is_ok());
    }

    #[test]
    fn test_combined_slash_and_omit() {
        let mut chord = Chord::new();
        let result = chord.make_a_chord(4, "C", "maj7(omit5)/E", false);
        assert!(result.is_ok());
    }
}

// ============================================================================
// Chord Playback Tests
// ============================================================================

#[cfg(test)]
mod chord_playback_tests {
    use super::*;

    #[test]
    fn test_chord_sample_without_set_on() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        // Without set_on, should return 0
        assert_eq!(chord.sample(), 0.0);
    }

    #[test]
    fn test_chord_sample_with_set_on() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        chord.set_on();
        
        // With set_on, should generate samples
        let mut has_nonzero = false;
        for _ in 0..1000 {
            if chord.sample().abs() > 0.01 {
                has_nonzero = true;
                break;
            }
        }
        assert!(has_nonzero);
    }

    #[test]
    fn test_chord_with_pluck_requires_sample_pluck() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", true).unwrap();
        chord.set_on();
        
        // Without sample_pluck, pluck envelope not armed
        let sample1 = chord.sample();
        
        // Arm the pluck
        chord.sample_pluck();
        
        // Now should generate samples
        let mut has_nonzero = false;
        for _ in 0..100 {
            if chord.sample().abs() > 0.01 {
                has_nonzero = true;
                break;
            }
        }
        assert!(has_nonzero);
    }

    #[test]
    fn test_chord_generates_audio() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        chord.set_on();
        
        let mut samples = Vec::new();
        for _ in 0..1000 {
            samples.push(chord.sample());
        }
        
        // Should have both positive and negative samples
        let has_positive = samples.iter().any(|&s| s > 0.1);
        let has_negative = samples.iter().any(|&s| s < -0.1);
        assert!(has_positive && has_negative);
    }

    #[test]
    fn test_chord_range_bounded() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        chord.set_on();
        
        for _ in 0..1000 {
            let sample = chord.sample();
            assert!(sample >= -2.0 && sample <= 2.0, "Sample {} out of range", sample);
        }
    }
}

// ============================================================================
// Chord State Management Tests
// ============================================================================

#[cfg(test)]
mod chord_state_tests {
    use super::*;

    #[test]
    fn test_set_on() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        chord.set_on();
        // Should not panic
    }

    #[test]
    fn test_set_off() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        chord.set_on();
        chord.set_off();
        // Should not panic
    }

    #[test]
    fn test_set_scale() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        chord.set_scale(0.5);
        assert_eq!(chord.get_scale(), 0.5);
    }

    #[test]
    fn test_get_scale_default() {
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        // Default scale should be 1.0 or close to it
        let scale = chord.get_scale();
        assert!(scale > 0.0 && scale <= 1.0);
    }

    #[test]
    fn test_set_name() {
        let mut chord = Chord::new();
        chord.set_name("my_chord".to_string());
        assert_eq!(chord.get_name(), "my_chord");
    }

    #[test]
    fn test_get_type() {
        let chord = Chord::new();
        assert_eq!(chord.get_type(), "Chord");
    }
}

// ============================================================================
// Instrument Tests
// ============================================================================

#[cfg(test)]
mod instrument_tests {
    use super::*;

    #[test]
    fn test_instrument_creation() {
        let instrument = Instrument::new();
        assert!(instrument.get_name().starts_with("Instrument_"));
    }

    #[test]
    fn test_instrument_name_unique() {
        let inst1 = Instrument::new();
        let inst2 = Instrument::new();
        assert_ne!(inst1.get_name(), inst2.get_name());
    }

    #[test]
    fn test_instrument_custom_name() {
        let instrument = Instrument::new_with_name("piano".to_string());
        assert_eq!(instrument.get_name(), "piano");
    }

    #[test]
    fn test_instrument_add_note() {
        let mut instrument = Instrument::new();
        let mut chord = Chord::new();
        chord.make_a_chord(4, "C", "major", false).unwrap();
        
        instrument.add_note(chord, "C_major".to_string());
        
        let retrieved = instrument.get_note("C_major");
        assert!(retrieved.is_some());
    }

    #[test]
    fn test_instrument_get_nonexistent_note() {
        let instrument = Instrument::new();
        let retrieved = instrument.get_note("nonexistent");
        assert!(retrieved.is_none());
    }

    #[test]
    fn test_instrument_multiple_notes() {
        let mut instrument = Instrument::new();
        
        let mut chord1 = Chord::new();
        chord1.make_a_chord(4, "C", "major", false).unwrap();
        instrument.add_note(chord1, "C".to_string());
        
        let mut chord2 = Chord::new();
        chord2.make_a_chord(4, "G", "major", false).unwrap();
        instrument.add_note(chord2, "G".to_string());
        
        let mut chord3 = Chord::new();
        chord3.make_a_chord(4, "A", "minor", false).unwrap();
        instrument.add_note(chord3, "Am".to_string());
        
        assert!(instrument.get_note("C").is_some());
        assert!(instrument.get_note("G").is_some());
        assert!(instrument.get_note("Am").is_some());
    }

    #[test]
    fn test_instrument_replace_note() {
        let mut instrument = Instrument::new();
        
        let mut chord1 = Chord::new();
        chord1.make_a_chord(4, "C", "major", false).unwrap();
        instrument.add_note(chord1, "C".to_string());
        
        let mut chord2 = Chord::new();
        chord2.make_a_chord(5, "C", "major", false).unwrap();
        instrument.add_note(chord2, "C".to_string());
        
        // Should have replaced the first chord
        assert!(instrument.get_note("C").is_some());
    }

    #[test]
    fn test_instrument_get_type() {
        let instrument = Instrument::new();
        assert_eq!(instrument.get_type(), "Instrument");
    }
}

// ============================================================================
// Integration Tests
// ============================================================================

#[cfg(test)]
mod integration_tests {
    use super::*;

    #[test]
    fn test_chord_progression() {
        // Create I-V-vi-IV progression in C major
        let mut c_major = Chord::new();
        c_major.make_a_chord(4, "C", "major", false).unwrap();
        
        let mut g_major = Chord::new();
        g_major.make_a_chord(4, "G", "major", false).unwrap();
        
        let mut a_minor = Chord::new();
        a_minor.make_a_chord(4, "A", "minor", false).unwrap();
        
        let mut f_major = Chord::new();
        f_major.make_a_chord(4, "F", "major", false).unwrap();
        
        // Play each chord briefly
        for mut chord in vec![c_major, g_major, a_minor, f_major] {
            chord.set_on();
            for _ in 0..1000 {
                chord.sample();
            }
            chord.set_off();
        }
    }

    #[test]
    fn test_instrument_with_progression() {
        let mut instrument = Instrument::new_with_name("piano".to_string());
        
        // Add chords to instrument
        let mut c = Chord::new();
        c.make_a_chord(4, "C", "major", false).unwrap();
        instrument.add_note(c, "C".to_string());
        
        let mut g = Chord::new();
        g.make_a_chord(4, "G", "major", false).unwrap();
        instrument.add_note(g, "G".to_string());
        
        let mut am = Chord::new();
        am.make_a_chord(4, "A", "minor", false).unwrap();
        instrument.add_note(am, "Am".to_string());
        
        let mut f = Chord::new();
        f.make_a_chord(4, "F", "major", false).unwrap();
        instrument.add_note(f, "F".to_string());
        
        // Retrieve and play
        let progression = vec!["C", "G", "Am", "F"];
        for name in progression {
            if let Some(mut chord) = instrument.get_note(name) {
                chord.set_on();
                for _ in 0..500 {
                    chord.sample();
                }
                chord.set_off();
            }
        }
    }

    #[test]
    fn test_all_chord_types_playable() {
        let chord_types = vec![
            "major", "minor", "dim", "aug", "sus2", "sus4",
            "7", "maj7", "m7", "dim7", "half-dim",
            "9", "maj9", "m9", "add9",
            "11", "6", "m6"
        ];
        
        for chord_type in chord_types {
            let mut chord = Chord::new();
            let result = chord.make_a_chord(4, "C", chord_type, false);
            assert!(result.is_ok(), "Failed to create {} chord", chord_type);
            
            chord.set_on();
            let mut has_audio = false;
            for _ in 0..1000 {
                if chord.sample().abs() > 0.01 {
                    has_audio = true;
                    break;
                }
            }
            assert!(has_audio, "{} chord produced no audio", chord_type);
        }
    }
}
