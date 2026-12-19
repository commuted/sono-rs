//! Word-synchronized lyrics and device controls
//!
//! A short song (C - Am - F - G - C) whose channel also carries AmSyncLyric
//! events, which move a pointer along the lyrics word by word, and AmControl
//! events, which would drive lights or bells.
//!
//! Run: cargo run --release --example sync_lyrics_and_controls
//! Output: sync_lyrics_demo.wav

use serde_json::{json, Value};
use sonor::music::{Chord, Instrument};
use sonor::sequencer::{AmChord, AmControl, AmSyncLyric, Channel, Event, EventItem, Sequencer};
use sonor::util::Util;
use std::error::Error;

const SAMPLE_RATE: i64 = 44100;
const BEAT: i64 = SAMPLE_RATE; // 60 BPM

fn add(channel: &mut Channel, beat: i64, item: EventItem) -> Result<(), String> {
    let mut event = Event::new_rust(beat * BEAT, None)?;
    event.add_event_item(item);
    channel.add_event_rust(event)
}

fn create_song() -> Result<Sequencer, Box<dyn Error>> {
    let mut piano = Instrument::new_with_name("piano".to_string());
    for (name, root, quality) in [
        ("C", "C", "major"),
        ("Am", "A", "minor"),
        ("F", "F", "major"),
        ("G", "G", "major"),
    ] {
        let mut chord = Chord::new();
        chord.make_a_chord(4, root, quality, true)?;
        Util::fix_pop(&mut chord)?;
        piano.add_note(chord, name.to_string());
    }

    let mut channel = Channel::new_rust(Some("main".to_string()));
    for (bar, name) in (0..).zip(["C", "Am", "F", "G", "C"]) {
        let chord = piano.get_note(name).ok_or("missing chord")?;
        let item = AmChord::new("piano".into(), chord, "add_pluck".into(), 2 * BEAT)?;
        add(&mut channel, 2 * bar, EventItem::Chord(item))?;
    }

    let lines = [
        (0, "Twinkle twinkle little star"),
        (4, "How I wonder what you are"),
    ];
    for (start, line) in lines {
        for (word, _) in (0..).zip(line.split_whitespace()) {
            let item = AmSyncLyric::new(line.to_string(), word)?;
            add(
                &mut channel,
                start + word as i64,
                EventItem::SyncLyric(item),
            )?;
        }
    }

    for (beat, device, action, parameters) in [
        (
            0,
            "stage_light",
            "on",
            json!({"intensity": 0.8, "color": "white"}),
        ),
        (2, "stage_light", "pulse", json!({"duration": 0.5})),
        (3, "bell", "ring", json!({"volume": 0.7})),
        (
            4,
            "stage_light",
            "set_color",
            json!({"color": "blue", "transition": 0.5}),
        ),
        (
            8,
            "stage_light",
            "set_intensity",
            json!({"intensity": 1.0, "transition": 0.3}),
        ),
        (9, "bell", "ring", json!({"volume": 1.0})),
        (10, "stage_light", "fade_out", json!({"duration": 2.0})),
    ] {
        let parameters = serde_json::from_value(parameters)?;
        let item = AmControl::new(device.into(), action.into(), Some(parameters));
        add(&mut channel, beat, EventItem::Control(item))?;
    }

    let mut sequencer = Sequencer::new_rust(None, SAMPLE_RATE as i32, 0.005);
    sequencer.add_channel_rust("main".to_string(), channel, vec![piano]);
    Ok(sequencer)
}

/// The sentence with the current word in brackets
fn with_pointer(sentence: &str, current: i32) -> String {
    let words = (0..).zip(sentence.split_whitespace());
    let words = words.map(|(i, w)| {
        if i == current {
            format!("[{}]", w)
        } else {
            w.to_string()
        }
    });
    words.collect::<Vec<_>>().join(" ")
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut sequencer = create_song()?;
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create("sync_lyrics_demo.wav", spec)?;

    while sequencer.get_time_rust() < 12 * BEAT {
        let time = sequencer.get_time_rust() as f64 / SAMPLE_RATE as f64;
        for output in sequencer.step() {
            writer.write_sample((output.sample.clamp(-1.0, 1.0) * i16::MAX as f64) as i16)?;
            for item in &output.items {
                match item {
                    EventItem::SyncLyric(lyric) => {
                        println!(
                            "{:6.2}s: {}",
                            time,
                            with_pointer(&lyric.sentence, lyric.word_index)
                        );
                    }
                    EventItem::Control(control) => println!(
                        "{:6.2}s: CONTROL {}.{}({})",
                        time,
                        control.device,
                        control.action,
                        Value::from_iter(control.parameters.clone())
                    ),
                    _ => {}
                }
            }
        }
    }
    writer.finalize()?;
    println!("Wrote sync_lyrics_demo.wav");
    Ok(())
}
