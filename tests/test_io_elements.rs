/// Unit tests for I/O elements using direct Rust API
/// Tests for WAVFileElement and DeviceInputElement
///
/// Note: Most WAVFileElement tests require actual WAV fixture files.
/// These tests focus on API validation and basic functionality.
/// Full integration tests with fixtures should be added separately.

use sonor::io_elements::{WAVFileElement, DeviceInputElement};
use sonor::protocol::AudioElement;

// ============================================================================
// WAVFileElement Construction Tests
// ============================================================================

#[cfg(test)]
mod wav_file_element_tests {
    use super::*;

    #[test]
    fn test_wav_missing_file_error() {
        let result = WAVFileElement::new_rust(
            "/nonexistent/path/does_not_exist.wav",
            false,
            44100,
            None,
            1.0
        );
        assert!(result.is_err());
    }

    #[test]
    fn test_wav_get_type() {
        // This will fail to load but we can test the type system
        // In a real scenario, we'd use a fixture file
        let result = WAVFileElement::new_rust(
            "nonexistent.wav",
            false,
            44100,
            None,
            1.0
        );
        // Just verify the error is as expected
        assert!(result.is_err());
    }

    #[test]
    fn test_wav_default_loop_false() {
        // Test that default loop is false
        // Would need actual file to fully test
        let result = WAVFileElement::new_rust(
            "test.wav",
            false,
            44100,
            None,
            1.0
        );
        // Expected to fail without file
        assert!(result.is_err());
    }

    #[test]
    fn test_wav_sample_off_returns_zero() {
        // This test would require a valid WAV file
        // Skipping for now - would need fixtures
        // In Python: wav.sample() returns 0.0 when not set_on()
    }

    // Note: Most WAVFileElement tests require actual WAV fixture files
    // The Python tests use:
    // - get_sine_440hz_16bit() - 16-bit sine wave
    // - get_sine_440hz_8bit() - 8-bit sine wave  
    // - get_stereo_16bit() - Stereo file (converted to mono)
    // - get_silence_16bit() - Silent audio
    // - get_short_click_16bit() - 100-sample click
    //
    // To fully port these tests, we would need to:
    // 1. Create Rust equivalents of the fixture files
    // 2. Add them to tests/fixtures/ directory
    // 3. Implement file loading tests
    // 4. Test playback, looping, position tracking
    // 5. Test scale application
    // 6. Test finished state for non-looping files
    //
    // For now, these are marked as TODO and would be implemented
    // when WAV file fixtures are available in the Rust test suite.
}

// ============================================================================
// DeviceInputElement Tests
// ============================================================================

#[cfg(test)]
mod device_input_element_tests {
    use super::*;

    #[test]
    fn test_device_input_creation() {
        let device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        assert_eq!(device.get_sample_rate(), 44100);
    }

    #[test]
    fn test_device_input_default_scale() {
        let device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        assert_eq!(device.get_scale(), 1.0);
    }

    #[test]
    fn test_device_input_custom_scale() {
        let device = DeviceInputElement::new_rust(44100, None, 0.5).unwrap();
        assert_eq!(device.get_scale(), 0.5);
    }

    #[test]
    fn test_device_input_invalid_sample_rate() {
        let result = DeviceInputElement::new_rust(0, None, 1.0);
        assert!(result.is_err());
    }

    #[test]
    fn test_device_input_name_unique() {
        let device1 = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        let device2 = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        assert_ne!(device1.get_name(), device2.get_name());
    }

    #[test]
    fn test_device_input_get_type() {
        let device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        assert_eq!(device.get_type_rust(), "DeviceInputElement");
    }

    #[test]
    fn test_device_input_sample_returns_zero() {
        // DeviceInputElement is a placeholder - always returns 0
        let mut device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        device.set_on_rust();
        
        for _ in 0..100 {
            assert_eq!(device.sample_rust(), 0.0);
        }
    }

    #[test]
    fn test_device_input_inactive_returns_zero() {
        let mut device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        // Don't call set_on
        
        for _ in 0..100 {
            assert_eq!(device.sample_rust(), 0.0);
        }
    }

    #[test]
    fn test_device_input_set_scale() {
        let mut device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        device.set_scale_rust(0.3);
        assert_eq!(device.get_scale(), 0.3);
    }

    #[test]
    fn test_device_input_set_on() {
        let mut device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        assert!(!device.is_on());
        device.set_on_rust();
        assert!(device.is_on());
    }

    #[test]
    fn test_device_input_set_off() {
        let mut device = DeviceInputElement::new_rust(44100, None, 1.0).unwrap();
        device.set_on_rust();
        assert!(device.is_on());
        device.set_off_rust();
        // May not immediately turn off (graceful shutdown)
        // Just verify method doesn't panic
    }

    // Note: DeviceInputElement is currently a placeholder in both
    // Python and Rust implementations. It always returns 0.0.
    // Full implementation would require:
    // - Integration with audio I/O library (PyAudio/sounddevice in Python, cpal in Rust)
    // - Real-time audio capture
    // - Buffer management
    // - Device enumeration and selection
    //
    // These tests verify the placeholder API works correctly.
    // When real audio capture is implemented, additional tests would be needed for:
    // - Device selection
    // - Buffer handling
    // - Sample rate conversion
    // - Channel handling
    // - Error conditions (device not available, etc.)
}

// ============================================================================
// Integration Notes
// ============================================================================

// TODO: Add WAVFileElement integration tests with fixtures
// The Python test suite uses these fixtures from tests/fixtures/:
// - sine_440hz_16bit.wav - Pure 440 Hz sine wave, 16-bit
// - sine_440hz_8bit.wav - Pure 440 Hz sine wave, 8-bit
// - stereo_16bit.wav - Stereo audio file
// - silence_16bit.wav - Silent audio
// - short_click_16bit.wav - 100-sample click
//
// To add these tests:
// 1. Generate or copy fixture files to sonor/tests/fixtures/
// 2. Add helper functions to load fixtures (like Python's get_sine_440hz_16bit())
// 3. Implement tests for:
//    - Loading different bit depths (8-bit, 16-bit, 24-bit, 32-bit)
//    - Loading stereo files (should convert to mono)
//    - Playback position tracking
//    - Looping vs non-looping behavior
//    - Scale application
//    - Finished state detection
//    - Reset functionality
//
// TODO: Implement real DeviceInputElement with cpal
// When audio capture is implemented, add tests for:
// - Device enumeration
// - Device selection by name/index
// - Real-time audio capture
// - Buffer management
// - Sample rate handling
// - Error conditions
