/// Unit tests for modulation elements using direct Rust API
/// Tests for LFO, ADSR, FrequencyModulation, and EnvelopedElement

use sonor::modulation::{LFO, ADSR, FrequencyModulation, EnvelopedElement};
use sonor::elements::SoundElement;
use sonor::protocol::AudioElement;

// ============================================================================
// Helper: ConstantSource for testing
// ============================================================================

/// Minimal audio element that always emits a constant value
struct ConstantSource {
    value: f64,
    frequency: f64,
    name: String,
    scale: f64,
    on: bool,
}

impl ConstantSource {
    fn new(value: f64, frequency: f64) -> Self {
        ConstantSource {
            value,
            frequency,
            name: format!("ConstantSource_{}", rand::random::<u64>()),
            scale: 1.0,
            on: false,
        }
    }
}

impl AudioElement for ConstantSource {
    fn sample(&mut self) -> f64 {
        if self.on { self.value } else { 0.0 }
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

    fn set_scale(&mut self, scale: f64) {
        self.scale = scale;
    }

    fn get_scale(&self) -> f64 {
        self.scale
    }

    fn get_type(&self) -> String {
        "ConstantSource".to_string()
    }

    fn get_name(&self) -> String {
        self.name.clone()
    }

    fn msg(&mut self, _msg: std::collections::HashMap<String, std::collections::HashMap<String, Vec<f64>>>) -> std::collections::HashMap<String, String> {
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
// LFO Tests
// ============================================================================

#[cfg(test)]
mod lfo_tests {
    use super::*;

    #[test]
    fn test_lfo_defaults() {
        let lfo = LFO::new_rust(5.0, 1.0, "sine", 44100, None).unwrap();
        assert_eq!(lfo.get_rate(), 5.0);
        assert_eq!(lfo.get_depth(), 1.0);
        assert_eq!(lfo.get_waveform(), "sine");
    }

    #[test]
    fn test_lfo_invalid_rate_zero() {
        let result = LFO::new_rust(0.0, 1.0, "sine", 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_lfo_invalid_rate_negative() {
        let result = LFO::new_rust(-5.0, 1.0, "sine", 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_lfo_invalid_sample_rate() {
        let result = LFO::new_rust(5.0, 1.0, "sine", 0, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_lfo_invalid_waveform() {
        let result = LFO::new_rust(5.0, 1.0, "noise", 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_lfo_sample_off_returns_zero() {
        let mut lfo = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        for _ in 0..20 {
            assert_eq!(lfo.sample_rust(), 0.0);
        }
    }

    #[test]
    fn test_lfo_sine_first_sample_zero() {
        let mut lfo = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        lfo.set_on_rust();
        assert!((lfo.sample_rust() - 0.0).abs() < 1e-9);
    }

    #[test]
    fn test_lfo_square_first_sample_is_depth() {
        let mut lfo = LFO::new_rust(5.0, 3.0, "square", 44100, None).unwrap();
        lfo.set_on_rust();
        assert!((lfo.sample_rust() - 3.0).abs() < 1e-9);
    }

    #[test]
    fn test_lfo_triangle_first_sample_is_depth() {
        let mut lfo = LFO::new_rust(5.0, 2.0, "triangle", 44100, None).unwrap();
        lfo.set_on_rust();
        assert!((lfo.sample_rust() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn test_lfo_sine_oscillates() {
        let mut lfo = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        lfo.set_on_rust();
        
        let mut samples = Vec::new();
        // One full cycle at 5 Hz
        for _ in 0..8820 {
            samples.push(lfo.sample_rust());
        }
        
        // Should have both positive and negative values
        let has_positive = samples.iter().any(|&s| s > 5.0);
        let has_negative = samples.iter().any(|&s| s < -5.0);
        assert!(has_positive && has_negative);
    }

    #[test]
    fn test_lfo_range_bounded_by_depth() {
        let mut lfo = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        lfo.set_on_rust();
        
        for _ in 0..1000 {
            let sample = lfo.sample_rust();
            assert!(sample >= -10.0 && sample <= 10.0);
        }
    }

    #[test]
    fn test_lfo_set_rate() {
        let mut lfo = LFO::new_rust(5.0, 1.0, "sine", 44100, None).unwrap();
        lfo.set_rate_rust(10.0).unwrap();
        assert_eq!(lfo.get_rate(), 10.0);
    }

    #[test]
    fn test_lfo_set_depth() {
        let mut lfo = LFO::new_rust(5.0, 1.0, "sine", 44100, None).unwrap();
        lfo.set_depth_rust(5.0);
        assert_eq!(lfo.get_depth(), 5.0);
    }

    #[test]
    fn test_lfo_set_waveform() {
        let mut lfo = LFO::new_rust(5.0, 1.0, "sine", 44100, None).unwrap();
        lfo.set_waveform_rust("square").unwrap();
        assert_eq!(lfo.get_waveform(), "square");
    }
}

// ============================================================================
// ADSR Tests
// ============================================================================

#[cfg(test)]
mod adsr_tests {
    use super::*;

    #[test]
    fn test_adsr_defaults() {
        let adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        assert_eq!(adsr.get_attack(), 0.01);
        assert_eq!(adsr.get_decay(), 0.1);
        assert_eq!(adsr.get_sustain(), 0.7);
        assert_eq!(adsr.get_release(), 0.3);
    }

    #[test]
    fn test_adsr_invalid_attack_negative() {
        let result = ADSR::new_rust(-0.01, 0.1, 0.7, 0.3, 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_adsr_invalid_decay_negative() {
        let result = ADSR::new_rust(0.01, -0.1, 0.7, 0.3, 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_adsr_invalid_sustain_low() {
        let result = ADSR::new_rust(0.01, 0.1, -0.1, 0.3, 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_adsr_invalid_sustain_high() {
        let result = ADSR::new_rust(0.01, 0.1, 1.1, 0.3, 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_adsr_invalid_release_negative() {
        let result = ADSR::new_rust(0.01, 0.1, 0.7, -0.3, 44100, None);
        assert!(result.is_err());
    }

    #[test]
    fn test_adsr_sample_off_returns_zero() {
        let mut adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        for _ in 0..20 {
            assert_eq!(adsr.sample_rust(), 0.0);
        }
    }

    #[test]
    fn test_adsr_attack_phase_ramps_up() {
        let mut adsr = ADSR::new_rust(0.1, 0.1, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_on_rust();
        
        let mut samples = Vec::new();
        // Sample during attack phase (0.1 seconds = 4410 samples at 44.1kHz)
        for _ in 0..4410 {
            samples.push(adsr.sample_rust());
        }
        
        // Should generally increase during attack
        let mut increasing_count = 0;
        for i in 1..samples.len() {
            if samples[i] > samples[i-1] {
                increasing_count += 1;
            }
        }
        
        // Most samples should be increasing
        assert!(increasing_count > 4000);
    }

    #[test]
    fn test_adsr_reaches_peak_after_attack() {
        let mut adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_on_rust();
        
        // Sample through attack phase (0.01 seconds = 441 samples)
        for _ in 0..441 {
            adsr.sample_rust();
        }
        
        // Should be near peak (1.0)
        let sample = adsr.sample_rust();
        assert!(sample > 0.9);
    }

    #[test]
    fn test_adsr_sustain_phase_stable() {
        let mut adsr = ADSR::new_rust(0.01, 0.01, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_on_rust();
        
        // Skip attack and decay (0.02 seconds = 882 samples)
        for _ in 0..882 {
            adsr.sample_rust();
        }
        
        // Sample during sustain
        let mut sustain_samples = Vec::new();
        for _ in 0..1000 {
            sustain_samples.push(adsr.sample_rust());
        }
        
        // All sustain samples should be close to sustain level (0.7)
        for sample in sustain_samples {
            assert!((sample - 0.7).abs() < 0.1);
        }
    }

    #[test]
    fn test_adsr_release_phase_ramps_down() {
        let mut adsr = ADSR::new_rust(0.01, 0.01, 0.7, 0.1, 44100, None).unwrap();
        adsr.set_on_rust();
        
        // Skip to sustain
        for _ in 0..1000 {
            adsr.sample_rust();
        }
        
        // Trigger release
        adsr.set_off_rust();
        
        let mut samples = Vec::new();
        for _ in 0..4410 {
            samples.push(adsr.sample_rust());
        }
        
        // Should generally decrease during release
        let mut decreasing_count = 0;
        for i in 1..samples.len() {
            if samples[i] < samples[i-1] {
                decreasing_count += 1;
            }
        }
        
        // Most samples should be decreasing
        assert!(decreasing_count > 4000);
    }

    #[test]
    fn test_adsr_set_attack() {
        let mut adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_attack_rust(0.05).unwrap();
        assert_eq!(adsr.get_attack(), 0.05);
    }

    #[test]
    fn test_adsr_set_decay() {
        let mut adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_decay_rust(0.2).unwrap();
        assert_eq!(adsr.get_decay(), 0.2);
    }

    #[test]
    fn test_adsr_set_sustain() {
        let mut adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_sustain_rust(0.5).unwrap();
        assert_eq!(adsr.get_sustain(), 0.5);
    }

    #[test]
    fn test_adsr_set_release() {
        let mut adsr = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        adsr.set_release_rust(0.5).unwrap();
        assert_eq!(adsr.get_release(), 0.5);
    }
}

// ============================================================================
// FrequencyModulation Tests
// ============================================================================

#[cfg(test)]
mod fm_tests {
    use super::*;

    #[test]
    fn test_fm_creation() {
        let carrier = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let modulator = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        
        let _fm = FrequencyModulation::new_rust(
            Box::new(carrier),
            Box::new(modulator),
            None
        );
    }

    #[test]
    fn test_fm_inactive_returns_zero() {
        let carrier = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let modulator = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        
        let mut fm = FrequencyModulation::new_rust(
            Box::new(carrier),
            Box::new(modulator),
            None
        );
        
        assert_eq!(fm.sample_rust(), 0.0);
    }

    #[test]
    fn test_fm_modulates_frequency() {
        let carrier = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let modulator = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        
        let mut fm = FrequencyModulation::new_rust(
            Box::new(carrier),
            Box::new(modulator),
            None
        );
        
        fm.set_on_rust();
        
        // Generate samples - should not panic
        for _ in 0..1000 {
            let sample = fm.sample_rust();
            assert!(sample >= -1.0 && sample <= 1.0);
        }
    }

    #[test]
    fn test_fm_name_unique() {
        let carrier1 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let modulator1 = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        let carrier2 = SoundElement::new_rust(440.0, 44100, None, 0.0, 1.0).unwrap();
        let modulator2 = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
        
        let fm1 = FrequencyModulation::new_rust(
            Box::new(carrier1),
            Box::new(modulator1),
            None
        );
        
        let fm2 = FrequencyModulation::new_rust(
            Box::new(carrier2),
            Box::new(modulator2),
            None
        );
        
        assert_ne!(fm1.get_name(), fm2.get_name());
    }
}

// ============================================================================
// EnvelopedElement Tests
// ============================================================================

#[cfg(test)]
mod enveloped_element_tests {
    use super::*;

    #[test]
    fn test_enveloped_creation() {
        let source = ConstantSource::new(1.0, 440.0);
        let envelope = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        
        let _env_elem = EnvelopedElement::new_rust(
            Box::new(source),
            Box::new(envelope),
            None
        );
    }

    #[test]
    fn test_enveloped_inactive_returns_zero() {
        let source = ConstantSource::new(1.0, 440.0);
        let envelope = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        
        let mut env_elem = EnvelopedElement::new_rust(
            Box::new(source),
            Box::new(envelope),
            None
        );
        
        assert_eq!(env_elem.sample_rust(), 0.0);
    }

    #[test]
    fn test_enveloped_applies_envelope() {
        let source = ConstantSource::new(1.0, 440.0);
        let envelope = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        
        let mut env_elem = EnvelopedElement::new_rust(
            Box::new(source),
            Box::new(envelope),
            None
        );
        
        env_elem.set_on_rust();
        
        // During attack, output should be less than source value
        let sample = env_elem.sample_rust();
        assert!(sample < 1.0);
        assert!(sample >= 0.0);
    }

    #[test]
    fn test_enveloped_reaches_sustain() {
        let source = ConstantSource::new(1.0, 440.0);
        let envelope = ADSR::new_rust(0.01, 0.01, 0.7, 0.3, 44100, None).unwrap();
        
        let mut env_elem = EnvelopedElement::new_rust(
            Box::new(source),
            Box::new(envelope),
            None
        );
        
        env_elem.set_on_rust();
        
        // Skip attack and decay
        for _ in 0..1000 {
            env_elem.sample_rust();
        }
        
        // Should be at sustain level (0.7 * 1.0 = 0.7)
        let sample = env_elem.sample_rust();
        assert!((sample - 0.7).abs() < 0.1);
    }

    #[test]
    fn test_enveloped_release_phase() {
        let source = ConstantSource::new(1.0, 440.0);
        let envelope = ADSR::new_rust(0.01, 0.01, 0.7, 0.1, 44100, None).unwrap();
        
        let mut env_elem = EnvelopedElement::new_rust(
            Box::new(source),
            Box::new(envelope),
            None
        );
        
        env_elem.set_on_rust();
        
        // Skip to sustain
        for _ in 0..1000 {
            env_elem.sample_rust();
        }
        
        // Trigger release
        env_elem.set_off_rust();
        
        // Sample during release
        let mut samples = Vec::new();
        for _ in 0..1000 {
            samples.push(env_elem.sample_rust());
        }
        
        // Should generally decrease
        let first_half_avg: f64 = samples[0..500].iter().sum::<f64>() / 500.0;
        let second_half_avg: f64 = samples[500..1000].iter().sum::<f64>() / 500.0;
        
        assert!(second_half_avg < first_half_avg);
    }

    #[test]
    fn test_enveloped_name_unique() {
        let source1 = ConstantSource::new(1.0, 440.0);
        let envelope1 = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        let source2 = ConstantSource::new(1.0, 440.0);
        let envelope2 = ADSR::new_rust(0.01, 0.1, 0.7, 0.3, 44100, None).unwrap();
        
        let env1 = EnvelopedElement::new_rust(
            Box::new(source1),
            Box::new(envelope1),
            None
        );
        
        let env2 = EnvelopedElement::new_rust(
            Box::new(source2),
            Box::new(envelope2),
            None
        );
        
        assert_ne!(env1.get_name(), env2.get_name());
    }
}
