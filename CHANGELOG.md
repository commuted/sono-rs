# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- Comprehensive Rust unit test suite with 39 tests using hierarchical API access
- Message bus interface for runtime control of audio elements
- Frequency sweep example demonstrating both hierarchical and message bus patterns
- Direct Rust API methods (`*_rust()`) for zero-overhead access
- Support for instance-based control via HashMap message passing

### Changed
- Enhanced SoundElement with public accessor methods for testing
- Improved architecture documentation in AGENTS.md

## [0.1.0] - 2024-12-15

### Added
- Initial Rust implementation of sono audio synthesis library
- Core audio elements: SoundElement (sine/triangle wave oscillator)
- Combinators: MultiplyElements, SumElements, MixElements
- Envelopes: Pluck (exponential decay), ADSR
- Additional oscillators: SawtoothElement, SquareElement (with PWM), WhiteNoiseElement
- Modulation sources: LFO, FrequencyModulation, EnvelopedElement
- Digital filters: BiquadFilter (lowpass, highpass, bandpass, notch, peak, shelving)
- I/O elements: WAVFileElement for playback, DeviceInputElement placeholder
- Musical abstractions: Chord and Instrument
- Event-based sequencer with multi-channel support
- Psychoacoustic WAV-to-chord analysis utilities
- Python bindings via PyO3
- Real-time audio output via cpal (optional feature)
- Composite tree architecture with uniform protocol
- Sample-accurate timing throughout
- MIDI note conversion utilities
- Serialization support (dump/msg methods)

### Examples
- `twinkle_star.rs` - Real-time playback of "Twinkle Twinkle Little Star"
- `twinkle_star_wav.rs` - WAV file generation without system audio
- `frequency_sweep_msgbus.rs` - Demonstrates hierarchical + message bus patterns

### Documentation
- README.md with quick start guide
- AGENTS.md with architecture guidelines for AI agents
- TEST_HIERARCHY.md documenting test organization
- Comprehensive inline documentation

### Testing
- Unit tests for all core components
- Integration tests for element composition
- Serialization round-trip tests
- Rust API tests independent of Python bindings

### Performance
- Zero-cost abstractions
- No GIL contention for audio generation
- Pre-calculated phase increments
- Efficient memory layout

[Unreleased]: https://github.com/yourusername/sonor/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/yourusername/sonor/releases/tag/v0.1.0
