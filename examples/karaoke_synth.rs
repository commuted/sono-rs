//! Karaoke: synthesized music with the current syllable highlighted.
//!
//! ```bash
//! cargo run --release --features realtime-audio --example karaoke_synth
//! cargo run --release --example karaoke_synth -- --render out.wav
//! ```
//!
//! `--no-melody` plays the accompaniment only, to sing yourself; `--bpm 80` is
//! slower, to practise.
//!
//! Everything comes from one score: notes, accompaniment and lyrics cannot drift
//! apart, at any tempo. The melody is a filtered sawtooth with vibrato and an ADSR
//! envelope, over plucked chords and a bass.

mod common;

use common::{add, add_lyrics, take_number, take_option, Cue, Output};
use serde_json::Value;
use sonor::elements::{Pluck, SoundElement};
use sonor::filters::BiquadFilter;
use sonor::modulation::{EnvelopedElement, FrequencyModulation, ADSR, LFO};
use sonor::music::{element_from_dump, Chord};
use sonor::oscillators::SawtoothElement;
use sonor::protocol::AudioElement;
use sonor::sequencer::{AmChord, Channel, EventItem, Sequencer};
use std::collections::{hash_map::Entry, HashMap};
use std::error::Error;

const INTRO: usize = 4; // beats

// Lyrics and melody. "-" continues a word; notes are MIDI numbers, and the last
// note of each line lasts 2 beats, all others 1 beat.
type Line = (&'static str, [i32; 7]);
const A1: Line = (
    "Twin- kle twin- kle lit- tle star",
    [60, 60, 67, 67, 69, 69, 67],
);
const A2: Line = ("How I won- der what you are", [65, 65, 64, 64, 62, 62, 60]);
const B1: Line = ("Up a- bove the world so high", [67, 67, 65, 65, 64, 64, 62]);
const B2: Line = ("Like a dia- mond in the sky", [67, 67, 65, 65, 64, 64, 62]);
const SONG: [Line; 6] = [A1, A2, B1, B2, A1, A2];

// Accompaniment, 2 beats each: the intro, then one row per line above
const CHORDS: [&str; 26] = [
    "C", "G", //
    "C", "C", "F", "C", //
    "F", "C", "G", "C", //
    "C", "F", "C", "G", //
    "C", "F", "C", "G", //
    "C", "C", "F", "C", //
    "F", "C", "G", "C",
];

fn frequency_of(note: i32) -> f64 {
    440.0 * 2f64.powf((note - 69) as f64 / 12.0)
}

/// The melody instrument.
fn voice(note: i32, rate: i32) -> Result<Chord, String> {
    let frequency = frequency_of(note);
    let string = SawtoothElement::new(frequency, rate, None, 0.0, 1.0)?;
    let lfo = LFO::new_rust(5.5, 0.006 * frequency, "sine", rate, None)?;
    let vibrato = FrequencyModulation::new_rust(Box::new(string), Box::new(lfo), None);
    let cutoff = 3.5 * frequency;
    let filtered = BiquadFilter::new_rust(
        Box::new(vibrato),
        "lowpass",
        cutoff,
        1.5,
        0.0,
        rate,
        None,
        0.35,
    )?;
    let envelope = ADSR::new(0.03, 0.15, 0.7, 0.1, rate, None)?;
    let enveloped = EnvelopedElement::new_rust(Box::new(filtered), Box::new(envelope), None);
    Ok(Chord::with_note(Box::new(enveloped), None))
}

fn pluck(element: Box<dyn AudioElement>, decay: f64, scale: f64, rate: i32) -> Chord {
    let pluck = Pluck::new(Some(element), None, scale, decay, 2.0, rate);
    Chord::with_note(Box::new(pluck), None)
}

/// Change the sample rate of all elements in a dump.
fn set_rate(dump: &mut Value, rate: i32) {
    if let Some(fields) = dump.as_object_mut() {
        for (key, value) in fields {
            if key == "get_sample_rate" {
                *value = rate.into();
            } else {
                set_rate(value, rate);
            }
        }
    }
}

/// The sequencer, the lyrics and the length in samples.
fn create_song(
    bpm: f64,
    melody: bool,
    rate: u32,
) -> Result<(Sequencer, Vec<Cue>, u64), Box<dyn Error>> {
    let beat = 60.0 / bpm; // seconds
    let play = |channel: &mut Channel, time: usize, chord: &Chord, beats: f64| {
        let duration = (beats * beat * rate as f64).round() as i64;
        let item = AmChord::new(
            channel.get_name_rust(),
            chord.clone(),
            "add".into(),
            duration,
        )?;
        add(channel, time as f64 * beat, rate, EventItem::Chord(item))
    };
    let mut lead = Channel::new_rust(Some("lead".into()));
    let mut chords = Channel::new_rust(Some("chords".into()));
    let mut bass = Channel::new_rust(Some("bass".into()));

    // One object per sound is enough: playing it again restarts it without a click
    let mut voices = HashMap::new();
    let mut cues = Vec::new();
    let mut time = INTRO;
    for (sentence, notes) in SONG {
        let cue = |time: usize, index| Cue {
            seconds: time as f64 * beat,
            sentence: sentence.to_string(),
            index,
        };
        for (index, note) in notes.into_iter().enumerate() {
            let beats = if index + 1 == notes.len() { 2 } else { 1 };
            cues.push(cue(time, index));
            if melody {
                if let Entry::Vacant(entry) = voices.entry(note) {
                    entry.insert(voice(note, rate as i32)?);
                }
                play(&mut lead, time, &voices[&note], 0.9 * beats as f64)?;
            }
            time += beats;
        }
        cues.push(cue(time, notes.len())); // all sung
    }
    add_lyrics(&mut lead, &cues, rate)?;

    let mut sounds = HashMap::new();
    for (root, kind, low) in [("C", "major", 36), ("F", "major", 41), ("G", "7", 43)] {
        let mut chord = Chord::new();
        chord.make_a_chord(3, root, kind, false)?;
        // make_a_chord() is for 44100 Hz; the device may need another rate
        let mut dump = chord.dump_value()["a"].take();
        set_rate(&mut dump, rate as i32);
        let harmony = pluck(element_from_dump(&dump)?, 2.5, 0.35, rate as i32);
        let low = SoundElement::new(frequency_of(low), rate as i32, None, 0.0, 1.0)?;
        sounds.insert(root, (harmony, pluck(Box::new(low), 1.5, 0.3, rate as i32)));
    }
    for (i, root) in CHORDS.into_iter().enumerate() {
        let (harmony, low) = &sounds[root];
        // oom-pah: bass on the first beat, chord on the second
        play(&mut bass, 2 * i, low, 2.0)?;
        play(&mut chords, 2 * i + 1, harmony, 1.0)?;
    }

    let mut sequencer = Sequencer::new_rust(None, rate as i32, 0.005);
    for channel in [lead, chords, bass] {
        sequencer.add_channel_rust(channel.get_name_rust(), channel, vec![]);
    }
    let length = ((time + 1) as f64 * beat * rate as f64).round() as u64;
    Ok((sequencer, cues, length))
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let output = Output::new(take_option(&mut args, "--render")?, "karaoke_synth.wav")?;
    let volume = take_number(&mut args, "--volume")?.unwrap_or(1.0);
    let bpm = take_number(&mut args, "--bpm")?.unwrap_or(100.0);
    let melody = !args.iter().any(|a| a == "--no-melody");
    if bpm <= 0.0 {
        return Err("--bpm must be positive".into());
    }

    let (sequencer, cues, length) = create_song(bpm, melody, output.rate())?;
    output.play(sequencer, length, &cues, volume)
}
