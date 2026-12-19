# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added
- WAV analysis: `Util::wav_to_chord`, `array_to_chord`, `bytes_to_chord`, `reader_to_chord`
- BiquadFilter, LFO, ADSR, FrequencyModulation, EnvelopedElement, WAVFileElement and
  DeviceInputElement, which were empty placeholders
- Factories: `Chord::from_dump`, `Instrument::instrument_factory`, `element_from_dump`
- Slash bass, omitted notes and `MixType` in `make_a_chord`
- `python/sonor` package, so that `maturin develop` works; same API as sono
- `dump_value`/`msg_value` on every element, in sono's nested format
- `tests/parity/compare_with_sono.py`, a sample-by-sample comparison with sono
- `GUIDE.md`, a user guide whose code is run by the tests
- Karaoke examples `karaoke_wav` and `karaoke_synth`, with highlighted syllables, and a player that
  shows lyrics when they are heard
- Examples `wav_to_chord` and `sync_lyrics_and_controls`
- Comprehensive Rust unit test suite with 39 tests using hierarchical API access
- Message bus interface for runtime control of audio elements
- Frequency sweep example demonstrating both hierarchical and message bus patterns
- Direct Rust API methods (`*_rust()`) for zero-overhead access
- Support for instance-based control via HashMap message passing

### Fixed
- Pluck: `set_on()` starts the envelope (it stayed silent), the end is ramped to zero instead of
  cut off, and the defaults match sono (stop 2.0 s, lambda 0.03)
- Combinators no longer cut their inputs off on `set_off()`
- Sequencer: retriggering a chord no longer plays it twice; channels keep their order; the default
  release is 220 samples as in sono; Python gets numbers and lists instead of strings
- WAVFileElement converts sample rates with an anti-aliasing filter. Files below the target rate
  stopped early, and for files above it `is_finished()` never became true
- Example `twinkle_star` plays at the right pitch if the device does not run at 44100 Hz
- Clicks at note start: Pluck and Chord fade in over 2 ms
- Clicks when a note that is still sounding is restarted: the old sound is crossfaded into the new
  one over 2 ms, also when the Sequencer retriggers a chord or takes it back while it fades out
- `fix_pop` made chords of 5 and 6 notes click more, because it took all notes to be equally loud,
  and `min_derivative` made most chords click more, because it ignored the step at the start. Both
  now solve for a start at zero with zero slope, with the real level of each element, and reach
  elements inside MixElements, MultiplyElements and FixedAttenuate
- Sequencer: the first sample of a plucked chord is no longer skipped
- Chord notes are combined in the same order as in sono, which determines their levels
- Seeded WhiteNoiseElement produces the same samples as sono

### Changed
- The Python classes moved to a separate crate, `sonor-python`. Rust programs no longer need Python to
  be built or to run. The Python package is unchanged
- Rust: `AmChord.chord` is a `Chord`; `Handle`, `DuplicateAmChordError` and the feature
  `extension-module` are gone; `WAVFileElement::take_error` tells why a file could not be played
- The first samples of a Pluck or Chord are no longer at full level. `set_off()` before `set_on()`
  starts a note without the crossfade, e.g. to render one chord to several files
- `SoundElement::new_rust` takes (frequency, sample_rate, name, phase, scale) and returns a Result
- Setters that validate their argument return a Result
- The `...Rust` element types are aliases of the Python-visible ones
- `WhiteNoiseElement` seeds are `i64`; `Channel::get_events_rust` returns owned events
- Python: `Util.py_fix_pop` and similar lost their `py_` prefix
- Enhanced SoundElement with public accessor methods for testing

### Removed
- FEATURE_COMPARISON.md, which was outdated. The differences to sono are in CONTRIBUTING.md
- TEST_HIERARCHY.md, an outdated plan, and TEST_PORT_SUMMARY.md, now part of CONTRIBUTING.md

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

[Unreleased]: https://github.com/commuted/sono-rs/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/commuted/sono-rs/releases/tag/v0.1.0
