# User guide

How to make sounds, music and karaoke with sonor, from Python and from Rust.

The Python package has the same classes and methods as
[sono](https://github.com/commuted/sono), the original written in Python. Everything
shown in Python here works with both: use `import sono as sl` or `import sonor as sl`.

1. [Installation](#installation)
2. [The idea](#the-idea)
3. [A first sound](#a-first-sound)
4. [Chords, and starting and stopping notes](#chords-and-starting-and-stopping-notes)
5. [Building sounds](#building-sounds)
6. [Music: the sequencer](#music-the-sequencer)
7. [Lyrics and karaoke](#lyrics-and-karaoke)
8. [WAV files](#wav-files)
9. [Realtime playback](#realtime-playback)
10. [Saving, loading and remote control](#saving-loading-and-remote-control)
11. [Python and Rust compared](#python-and-rust-compared)
12. [When something sounds wrong](#when-something-sounds-wrong)

## Installation

sonor is not published yet, so it is installed from a copy of this repository.

**Python** 3.10 or later, with a Rust compiler to build the extension:

```bash
pip install maturin
maturin develop --release     # in this directory, inside a virtual environment
```

**Rust:** refer to the copy in your `Cargo.toml`. (The crate called `sonor` on crates.io is
an unrelated project.)

```toml
[dependencies]
sonor = { path = "../sono-rs" }
hound = "3.5"       # to write WAV files
```

## The idea

A sound is a tree of **elements**. An oscillator makes a wave, a filter changes what its source
makes, a sum adds two sounds, and so on. All elements have the same few methods, so they can be
combined freely:

| Method | Meaning |
|---|---|
| `set_on()` | Start the sound from its beginning |
| `sample()` | The next value of the wave, a number between -1 and 1 |
| `set_off()` | Stop the sound, or let it fade out if it has an envelope |

Audio is made by calling `sample()` 44100 times per second of sound. Nothing happens in the
background: you decide whether the samples go to a file, to the loudspeaker or into a
calculation. All times are counted in samples.

## A first sound

```python
import wave
import numpy as np
import sonor as sl

def write_wav(path, samples):
    with wave.open(path, "wb") as f:
        f.setnchannels(1)
        f.setsampwidth(2)
        f.setframerate(44100)
        f.writeframes((np.clip(samples, -1, 1) * 32767).astype("<i2").tobytes())

tone = sl.SoundElement(frequency=440.0, scale=0.5)
tone.set_on()
write_wav("tone.wav", [tone.sample() for _ in range(44100)])  # one second
```

```rust,no_run
use sonor::elements::SoundElement;
use sonor::protocol::AudioElement;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Frequency, sample rate, name, phase, scale
    let mut tone = SoundElement::new(440.0, 44100, None, 0.0, 0.5)?;
    tone.set_on();

    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 44100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut file = hound::WavWriter::create("tone.wav", spec)?;
    for _ in 0..44100 {
        let sample = tone.sample().clamp(-1.0, 1.0);
        file.write_sample((sample * 32767.0) as i16)?;
    }
    file.finalize()?;
    Ok(())
}
```

## Chords, and starting and stopping notes

`make_a_chord` takes an octave, a root note and a chord type. With `pluck=True`, the default, it
dies away like a plucked string.

```python
chord = sl.Chord().make_a_chord((4, "C", "m7"))
chord.set_on()
write_wav("chord.wav", [chord.sample() for _ in range(2 * 44100)])
```

```rust
use sonor::music::Chord;
use sonor::protocol::AudioElement;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut chord = Chord::new();
    chord.make_a_chord(4, "C", "m7", true)?; // true: plucked
    chord.set_on();
    let samples: Vec<f64> = (0..2 * 44100).map(|_| chord.sample()).collect();
    assert_eq!(samples.len(), 88200);
    Ok(())
}
```

- **Types:** `major minor dim aug 5 6 7 9 11 maj7 maj9 m6 m7 m9 m11 minMaj7 dim7 half-dim sus2 sus4
  6/9 m6/9 add2 add4 add9 add11 aug7 7-5 7+5 7-9 7+9 7#11`
- **Bass note:** `major/E`. **Left-out notes:** `9(omit3)`, `maj7(omit5)/E`
- An unknown type plays only the root in Python, and is an error in Rust.

Notes start and restart without clicks:

- A `Chord` or `Pluck` fades in over 2 ms.
- `set_on()` on one that is **still sounding** crossfades from the old sound to the new one.
- `set_off()` followed by `set_on()` starts without the old sound. Do this to write one chord to
  several files.

`sample_pluck()` restarts plucked sounds and returns the first sample; that sample belongs to the
sound. You rarely need it, since `set_on()` does the same.

## Building sounds

| Element | What it does |
|---|---|
| `SoundElement` | Sine wave |
| `SawtoothElement`, `SquareElement` | Bright, buzzy waves, raw material for filters |
| `WhiteNoiseElement` | Noise, for percussion and wind. The same seed gives the same noise |
| `SumElements` | A + B, at half volume unless you set `scale` |
| `MixElements` | A + B - A·B |
| `MultiplyElements` | A · B: one sound modulates the other |
| `FixedAttenuate` | Changes the volume |
| `Pluck` | Dies away: `lambda_dc` is how fast, `stop` the length in seconds |
| `ADSR` with `EnvelopedElement` | Attack, decay, sustain, release |
| `LFO` with `FrequencyModulation` | Vibrato and FM sounds |
| `BiquadFilter` | `lowpass highpass bandpass notch peak lowshelf highshelf` |
| `WAVFileElement` | Plays a recording |
| `DeviceInputElement` | Placeholder for a microphone; returns silence |

This is a string-like voice: a sawtooth with vibrato, made softer by a filter, with an envelope.

```python
def voice(frequency):
    string = sl.SawtoothElement(frequency=frequency)
    vibrato = sl.FrequencyModulation(string, sl.LFO(rate=5.5, depth=0.006 * frequency))
    soft = sl.BiquadFilter(vibrato, "lowpass", cutoff=3.5 * frequency, q=1.5)
    soft.set_scale(0.35)
    envelope = sl.ADSR(attack=0.03, decay=0.15, sustain=0.7, release=0.1)
    return sl.Chord(sl.EnvelopedElement(soft, envelope))

note = voice(261.6)
note.set_on()
samples = [note.sample() for _ in range(44100)]
note.set_off()                                      # starts the release
samples += [note.sample() for _ in range(8820)]
write_wav("voice.wav", samples)
```

```rust
use sonor::filters::BiquadFilter;
use sonor::modulation::{EnvelopedElement, FrequencyModulation, ADSR, LFO};
use sonor::music::Chord;
use sonor::oscillators::SawtoothElement;
use sonor::protocol::AudioElement;

const RATE: i32 = 44100;

fn voice(frequency: f64) -> Result<Chord, String> {
    let string = SawtoothElement::new(frequency, RATE, None, 0.0, 1.0)?;
    let lfo = LFO::new(5.5, 0.006 * frequency, "sine", RATE, None, 0.0)?;
    let vibrato = FrequencyModulation::new_rust(Box::new(string), Box::new(lfo), None);
    // Filter type, cutoff, q, gain, sample rate, name, scale
    let soft = BiquadFilter::new_rust(
        Box::new(vibrato), "lowpass", 3.5 * frequency, 1.5, 0.0, RATE, None, 0.35,
    )?;
    let envelope = ADSR::new(0.03, 0.15, 0.7, 0.1, RATE, None)?;
    let sound = EnvelopedElement::new_rust(Box::new(soft), Box::new(envelope), None);
    Ok(Chord::with_note(Box::new(sound), None))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut note = voice(261.6)?;
    note.set_on();
    let mut samples: Vec<f64> = (0..44100).map(|_| note.sample()).collect();
    note.set_off(); // starts the release
    samples.extend((0..8820).map(|_| note.sample()));
    Ok(())
}
```

Wrapping your element in a `Chord` gives you click-free restarts, and is what the sequencer plays.

## Music: the sequencer

A `Sequencer` has channels, a `Channel` has events, and an `Event` has a time in samples and one
item: a chord, a lyric, a message or a device control. Each channel plays one chord at a time, so
use a channel per instrument.

```python
BEAT = 44100 // 2  # 120 beats per minute

def at(beat, item):
    event = sl.Event(beat * BEAT)
    event.add_event(item)
    return event

piano = sl.Channel(name="piano")
for beat, (root, kind) in enumerate([("C", "major"), ("A", "minor"), ("F", "major"), ("G", "7")]):
    chord = sl.Chord().make_a_chord((4, root, kind))
    piano.add_event(at(2 * beat, sl.Event.AmChord("piano", chord, "add", 2 * BEAT)))

song = sl.Sequencer()
song.add_channel("piano", piano)
samples = [sum(channel["sample"] for channel in song.sample()) for _ in range(8 * BEAT)]
write_wav("song.wav", samples)
```

```rust
use sonor::music::Chord;
use sonor::sequencer::{AmChord, Channel, Event, EventItem, Sequencer};

const BEAT: i64 = 44100 / 2; // 120 beats per minute

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut piano = Channel::new_rust(Some("piano".into()));
    let chords = [("C", "major"), ("A", "minor"), ("F", "major"), ("G", "7")];
    for (i, (root, kind)) in (0..).zip(chords) {
        let mut chord = Chord::new();
        chord.make_a_chord(4, root, kind, true)?;
        let item = AmChord::new("piano".into(), chord, "add".into(), 2 * BEAT)?;
        let mut event = Event::new_rust(2 * i * BEAT, None)?;
        event.add_event_item(EventItem::Chord(item));
        piano.add_event_rust(event)?;
    }
    let mut song = Sequencer::new_rust(None, 44100, 0.005);
    song.add_channel_rust("piano".into(), piano, vec![]);
    let samples: Vec<f64> = (0..8 * BEAT)
        .map(|_| song.step().iter().map(|channel| channel.sample).sum())
        .collect();
    assert!(samples.iter().any(|s| s.abs() > 0.5));
    Ok(())
}
```

The actions of `AmChord` are `add` (play for a duration), `rm` (stop early) and `pluck` (play the
current chord again). Notes end with a 5 ms fade. One chord object can be used for many events.

## Lyrics and karaoke

`AmSyncLyric` events carry a sentence and the number of the word being sung. They come out of
`sample()` at their time, next to the audio:

```python
line = "Twinkle twinkle little star"
words = sl.Channel(name="words")
for number in range(4):
    words.add_event(at(number, sl.Event.AmSyncLyric(line, number)))

song = sl.Sequencer()
song.add_channel("words", words)
for time in range(4 * BEAT):
    for lyric in song.sample()[0]["sync_lyrics"]:
        word = lyric["sentence"].split()[lyric["word_index"]]
        print(f"{time / 44100:.1f} s: {word}")
```

Two examples turn this into karaoke. Each exists in Python (in sono's `examples/`) and in Rust:

| Example | Music | Lyrics |
|---|---|---|
| `karaoke_wav` | Your recording, any sample rate | An LRC file with word times |
| `karaoke_synth` | Synthesized from a score, at any tempo | Part of the score |

```bash
cargo run --release --features realtime-audio --example karaoke_wav
cargo run --release --features realtime-audio --example karaoke_wav -- song.wav song.lrc
cargo run --release --features realtime-audio --example karaoke_synth -- --no-melody --bpm 80
```

The word times are in the widespread "enhanced LRC" format. Where tags follow each other without a
space, they mark the syllables of a word, to show exactly what to pronounce when:

```text
[00:02.40]<00:02.40>Twin<00:03.00>kle <00:03.60>twin<00:04.20>kle <00:04.80>star<00:06.00>
```

For your own recording, karaoke editors can make such a file by tapping along, and speech tools
such as [WhisperX](https://github.com/m-bain/whisperX) find word times automatically.

## WAV files

`WAVFileElement` plays a recording: 8 to 32 bits, mono or stereo (which is mixed to mono). Files
with another sample rate are converted when playback starts.

```python
recording = sl.WAVFileElement("song.wav")
recording.set_on()
samples = []
while not recording.is_finished():
    samples.append(recording.sample())
```

```rust,no_run
use sonor::io_elements::WAVFileElement;
use sonor::protocol::AudioElement;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Path, loop, sample rate, name, scale
    let mut recording = WAVFileElement::new("song.wav", false, 44100, None, 1.0)?;
    recording.set_on();
    let mut samples = Vec::new();
    while !recording.is_finished() {
        samples.push(recording.sample());
    }
    Ok(())
}
```

The opposite also works: `wav_to_chord` finds the most audible frequencies of a recording and
builds a chord from them.

```python
chord, info = sl.Util.wav_to_chord("chord.wav", num_waves=10)
for partial in info["components"][:3]:
    print(f"{partial['frequency']:.1f} Hz, level {partial['amplitude']:.3f}")
```

## Realtime playback

The sound card takes samples at its own pace. If they are not ready in time, the sound is
interrupted; if they are computed early, they wait in a buffer before they are heard. Two rules
follow:

1. **Compute ahead, in a thread that does nothing else.** Printing, files and locks can wait for
   other things, and the sound card does not.
2. **Show things when they are heard, not when they are computed.** The difference can be half a
   second.

In Python with [sounddevice](https://python-sounddevice.readthedocs.io), the simplest way is to
write blocks, which waits while the buffer is full:

```python,no_run
import sounddevice

chord.set_on()
with sounddevice.OutputStream(samplerate=44100, channels=1, dtype="float32") as output:
    for _ in range(100):
        block = [chord.sample() for _ in range(1024)]
        output.write(np.array(block, np.float32).reshape(-1, 1))
```

In Rust, `cpal` calls you back for samples. The device decides the sample rate, so create your
elements with the rate from `config.sample_rate()`: one made for 44100 Hz plays 1.5 semitones too
high at 48000 Hz. Build with `--release`.

Complete players that follow both rules: `examples/common/mod.rs` here, and
`examples/lyric_player.py` in sono.

## Saving, loading and remote control

`dump()` describes an element tree as plain data, which can be saved as JSON. `msg()` reads and
changes the settings of any element in a tree by its name, also while it plays.

```python
import json

tone = sl.SoundElement(frequency=440.0, name="tone")
chord = sl.Chord(sl.Pluck(tone, name="envelope"), name="note")

text = json.dumps(chord.dump())
copy = sl.Chord()
copy.note_factory_hier_db(json.loads(text))

copy.msg({"tone": {"set_frequency": [880.0]}, "envelope": {"set_lambda_dc": [2.0]}})
assert copy.dump()["a"]["a"]["get_frequency"] == 880.0
```

```rust
use serde_json::json;
use sonor::elements::{Pluck, SoundElement};
use sonor::music::Chord;
use sonor::protocol::AudioElement;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let tone = SoundElement::new(440.0, 44100, Some("tone".into()), 0.0, 1.0)?;
    // Element, name, scale, decay, length in seconds, sample rate
    let pluck = Pluck::new(Some(Box::new(tone)), Some("envelope".into()), 1.0, 0.03, 2.0, 44100);
    let chord = Chord::with_note(Box::new(pluck), Some("note".into()));

    let text = chord.dump_value().to_string();
    let mut copy = Chord::from_dump(&serde_json::from_str(&text)?)?;

    copy.msg_value(&json!({"tone": {"set_frequency": [880.0]}}))?;
    assert_eq!(copy.dump_value()["a"]["a"]["get_frequency"], 880.0);
    Ok(())
}
```

The dumps of sono and sonor are interchangeable.

## Python and Rust compared

| | Python | Rust |
|---|---|---|
| Element methods | Built in | `use sonor::protocol::AudioElement` |
| Optional settings | Keyword arguments | All arguments are given, in order |
| Invalid values | `ValueError` | `Result`; `Pluck::new` panics, `Pluck::try_new` does not |
| Event, channel and sequencer methods | `add_event`, `sample`, ... | `add_event_rust`, `step`, ... |
| Save and control | `dump()`, `msg()` | `dump_value()`, `msg_value()` |
| A copied chord | `copy = chord` is the same chord | So is `chord.clone()`: both play one sound |

`cargo doc --open` shows the complete Rust API; `help(sl.Pluck)` that of a Python class.

## When something sounds wrong

| Symptom | Cause |
|---|---|
| Silence | `set_on()` was not called. A plucked chord also ends by itself after 2 seconds |
| Silence from `DeviceInputElement` | It is a placeholder, there is no microphone input yet |
| Distortion | Samples beyond ±1. Lower `scale`, or the volume of each channel: the sequencer does not add them up for you |
| Wrong pitch | The elements were made for another sample rate than the output. `make_a_chord` is for 44100 Hz |
| A click at the start | A bare oscillator starts at once. Put it in a `Chord` or `Pluck`, or use `Util.fix_pop(chord)` |
| A file starts with a bit of another sound | Call `set_off()` before `set_on()` |
| Crackling in realtime | Not computed fast enough: use `--release`, or sonor instead of sono |
| A note is cut short | A channel plays one chord at a time. Use another channel |
