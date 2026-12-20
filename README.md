# sono-rs

[![CI](https://github.com/commuted/sono-rs/workflows/CI/badge.svg)](https://github.com/commuted/sono-rs/actions)
[![License](https://img.shields.io/badge/license-BSD--3--Clause-blue.svg)](LICENSE)
[![Rust Version](https://img.shields.io/badge/rust-1.85%2B-orange.svg)](https://www.rust-lang.org)

High-performance audio synthesis library in Rust, with an optional Python package. Both are called
`sonor`. Rust programs do not need Python.

This is a Rust port of the [sono](https://github.com/commuted/sono) audio synthesis library, providing zero-cost abstractions for real-time audio generation with optional Python bindings.

## Features

- 🎵 **Core Elements**: Sine/triangle wave oscillators with phase control
- 🔊 **Rich Oscillators**: Sawtooth, Square (with PWM), White Noise
- 🎛️ **Modulation**: LFO, ADSR envelopes, Frequency Modulation
- 🎚️ **Filters**: Biquad filters (lowpass, highpass, bandpass, notch, peak, shelving)
- 🎹 **Musical Abstractions**: Chords and Instruments with MIDI support
- 🎼 **Sequencing**: Multi-channel event-based playback with sample-accurate timing
- 🎤 **Lyrics**: Word- and syllable-synchronized, with karaoke examples
- 📁 **I/O**: WAV file playback with sample rate conversion
- 🔬 **Analysis**: Psychoacoustic WAV-to-chord conversion
- 🐍 **Python Bindings**: Full Python API via PyO3
- ⚡ **High Performance**: Zero-cost abstractions, no GIL contention
- 🎮 **Real-time Audio**: Optional cpal integration for live playback

## Try it: karaoke

```bash
# A recording, with the word being sung highlighted
cargo run --release --features realtime-audio --example karaoke_wav

# Synthesized music, with highlighted lyrics at any tempo
cargo run --release --features realtime-audio --example karaoke_synth -- --bpm 80
```

```text
  Twinkle twinkle [lit]tle star
  How I wonder what you are
```

Play your own song with `karaoke_wav -- song.wav song.lrc`. Without a sound card, add
`-- --render out.wav` to write a file instead.

## Installation

sonor is not published yet. The crate called `sonor` on crates.io is an unrelated project.

**Rust:** refer to a copy of this repository in your `Cargo.toml`:

```toml
[dependencies]
sonor = { path = "../sono-rs" }
```

**Python** 3.10 to 3.12 (PyO3 0.20 does not support newer versions yet):

```bash
pip install maturin
maturin develop --release     # inside a virtual environment
```

## Quick Start

```python
import sonor as sl

chord = sl.Chord().make_a_chord((4, "C", "m7"))
chord.set_on()
samples = [chord.sample() for _ in range(44100)]  # one second
```

```rust
use sonor::music::Chord;
use sonor::protocol::AudioElement;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut chord = Chord::new();
    chord.make_a_chord(4, "C", "m7", true)?;
    chord.set_on();
    let samples: Vec<f64> = (0..44100).map(|_| chord.sample()).collect(); // one second
    assert_eq!(samples.len(), 44100);
    Ok(())
}
```

**The [user guide](GUIDE.md) continues from here:** writing files, building sounds, sequencing,
lyrics, recordings, realtime playback, and what to do when something sounds wrong.

## Examples

Run them with `cargo run --release --example NAME`. Those marked ▶ play through the sound card and
need `--features realtime-audio`; the karaoke examples write a file without it.

| Example | Shows |
|---|---|
| `karaoke_wav` ▶ | A recording with synchronized lyrics |
| `karaoke_synth` ▶ | A synthesized song with synchronized lyrics |
| `twinkle_star` ▶ | A melody in realtime |
| `frequency_sweep_msgbus` ▶ | Changing an element while it plays |
| `chord_progression` | Chords written to a file |
| `new_features_demo` | Oscillators, envelopes, vibrato, filters, noise |
| `sync_lyrics_and_controls` | Lyric and device control events |
| `wav_to_chord` | Turning a recording into a chord |
| `twinkle_star_wav` | A melody written to a file |
| `test_fix_pop` | Measuring clicks at the start of a note |

## Architecture

The library uses a **composite tree architecture** where all audio elements implement a uniform protocol:

```rust
pub trait AudioElement {
    fn sample(&mut self) -> f64;           // Generate next sample
    fn sample_pluck(&mut self) -> f64;     // Trigger pluck envelopes
    fn set_on(&mut self);                  // Activate element
    fn set_off(&mut self);                 // Deactivate element
    fn set_scale(&mut self, scale: f64);   // Set amplitude
    fn get_scale(&self) -> f64;            // Get amplitude
    fn get_type(&self) -> String;          // Type identification
    fn get_name(&self) -> String;          // Instance name
    // ... plus msg() and dump() for control and serialization
}
```

This enables:
- ✅ Arbitrary nesting and composition
- ✅ Uniform interface for all elements
- ✅ Zero-cost abstractions
- ✅ Type-safe signal processing

Elements can also be read and changed by name while they play, see
[Saving, loading and remote control](GUIDE.md#saving-loading-and-remote-control).

## Performance

Time per sample, and for analyzing a recording of 4 seconds:

| Operation | sono | sonor from Python | sonor from Rust |
|---|---|---|---|
| Sine wave | 135 ns | 92 ns | 9 ns |
| Plucked 4-note chord | 1214 ns | 344 ns (3.5x) | 72 ns (17x) |
| The same in a sequencer | 2169 ns | 713 ns (3x) | 139 ns (16x) |
| `wav_to_chord` | 799 ms | 9.7 ms (82x) | |

Measured on an AMD Ryzen 5 PRO 5650U, one thread. At 44100 Hz there are 22676 ns per sample.
From Python, most of the time goes into calling `sample()` once per sample.

## Documentation

- 📖 [User guide](GUIDE.md)
- 🦀 Rust API: `cargo doc --open`
- 📝 [Contributing](CONTRIBUTING.md), including how sonor is tested against sono
- 📋 [Changelog](CHANGELOG.md)

## Development

### Prerequisites

- Rust 1.85 or later
- Python 3.10 to 3.12, only for the Python package
- ALSA development libraries (Linux, for real-time audio)

### Building

```bash
# Build Rust library
cargo build --release

# Build with real-time audio support
cargo build --release --features realtime-audio

# Build the Python package
maturin develop

# Run tests (see CONTRIBUTING.md for the comparison with sono)
cargo test --features realtime-audio
```

### Project Structure

```
sono-rs/
├── src/
│   ├── elements.rs       # Core audio elements
│   ├── oscillators.rs    # Additional oscillators
│   ├── modulation.rs     # Modulation sources
│   ├── filters.rs        # Digital filters
│   ├── io_elements.rs    # I/O elements
│   ├── music.rs          # Musical abstractions
│   ├── sequencer.rs      # Event sequencing
│   ├── util.rs           # Utilities
│   └── protocol.rs       # Trait definitions
├── sonor-python/         # Crate with the Python classes, which wrap those in src/
├── python/sonor/         # Python package
├── tests/                # Rust tests
├── examples/             # Example programs
├── .github/workflows/    # CI/CD pipelines
└── pyproject.toml        # Python package config
```

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) for guidelines.

### Quick Contribution Checklist

- [ ] Code follows Rust style guidelines (`cargo fmt`)
- [ ] All tests pass (`cargo test --all-features`)
- [ ] Clippy is happy (`cargo clippy --workspace --all-targets --all-features -- -D warnings`)
- [ ] Documentation is updated
- [ ] Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)

## Related Projects

- [sono](https://github.com/commuted/sono) - Original Python implementation
- [cpal](https://github.com/RustAudio/cpal) - Cross-platform audio I/O
- [hound](https://github.com/ruuda/hound) - WAV encoding/decoding

## License

This project is licensed under the BSD 3-Clause License - see the [LICENSE](LICENSE) file for details.

## Acknowledgments

- Based on the original [sono](https://github.com/commuted/sono) library
- Inspired by classic synthesis techniques and modern DSP practices
- Built with [PyO3](https://github.com/PyO3/pyo3) for Python bindings

## Citation

If you use sonor in academic work, please cite:

```bibtex
@software{sonor2024,
  title = {sonor: High-performance audio synthesis library},
  author = {sono contributors},
  year = {2024},
  url = {https://github.com/commuted/sono-rs}
}
```

---

**Status**: Alpha - API may change

**Minimum Supported Rust Version**: 1.85

**Python Version**: 3.10 to 3.12
