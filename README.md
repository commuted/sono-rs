# sonor

Audio synthesis library - Rust implementation with Python bindings.

This is a Rust port of the [sono](https://github.com/yourusername/sono) audio synthesis library, providing high-performance audio generation with Python bindings via PyO3.

## Features

- **Core Elements**: Sine wave oscillators, combinators (Sum, Multiply, Mix), envelopes (Pluck, ADSR)
- **Oscillators**: Sawtooth, Square (with PWM), White Noise
- **Modulation**: LFO, ADSR envelopes, Frequency Modulation
- **Filters**: Biquad filters (lowpass, highpass, bandpass, notch, peak, shelving)
- **Musical Abstractions**: Chords and Instruments
- **Sequencing**: Multi-channel event-based playback
- **I/O**: WAV file playback and device input
- **Analysis**: Psychoacoustic WAV-to-chord conversion

## Installation

### From Source

```bash
# Install maturin
pip install maturin

# Build and install
maturin develop

# Or build wheel
maturin build --release
```

### Development

```bash
# Install with dev dependencies
pip install -e ".[dev]"

# Run tests
pytest

# Run Rust tests
cargo test
```

## Quick Start

```python
import sonor

# Create a sine wave oscillator
osc = sonor.SoundElement(frequency=440.0)
osc.set_on()

# Generate samples
samples = [osc.sample() for _ in range(44100)]

# Use sawtooth oscillator
saw = sonor.SawtoothElement(frequency=220.0)
saw.set_on()

# Apply ADSR envelope
env = sonor.ADSR(attack=0.01, decay=0.1, sustain=0.7, release=0.3)
enveloped = sonor.EnvelopedElement(saw, env)
```

## Architecture

The library uses a composite tree architecture where all audio elements implement a uniform protocol:

- `sample()` - Generate next audio sample
- `sample_pluck()` - Trigger pluck envelopes
- `set_on()` / `set_off()` - Activate/deactivate
- `set_scale()` / `get_scale()` - Amplitude control

This enables arbitrary nesting and composition of audio elements.

## Performance

The Rust implementation provides significant performance improvements over the pure Python version:

- Zero-cost abstractions
- No GIL contention for audio generation
- SIMD optimizations where applicable
- Efficient memory layout

## License

BSD 3-Clause License

## Credits

Based on the original [sono](https://github.com/yourusername/sono) library.
