//! Karaoke: a recording with the current word highlighted.
//!
//! ```bash
//! cargo run --release --features realtime-audio --example karaoke_wav
//! cargo run --release --features realtime-audio --example karaoke_wav -- song.wav song.lrc
//! cargo run --release --example karaoke_wav -- --render out.wav
//! ```
//!
//! The lyrics are an LRC file with word times ("enhanced LRC"), a format that many
//! karaoke tools read and write. Syllables can be timed, too, to show exactly what
//! to pronounce when. See `parse_lrc` in `common/mod.rs`.
//!
//! The recording is an element like any other, so it can be mixed with synthesized
//! sound. Here a metronome counts along if you ask for it with `--click BPM`.

mod common;

use common::{add, add_lyrics, parse_lrc, take_number, take_option, Cue, Output};
use sonor::elements::{Pluck, SoundElement};
use sonor::io_elements::WAVFileElement;
use sonor::music::Chord;
use sonor::sequencer::{AmChord, Channel, EventItem, Sequencer};
use std::error::Error;
use std::path::Path;

/// The sequencer and the length in samples.
fn create_song(
    wav: &str,
    cues: &[Cue],
    click_bpm: Option<f64>,
    rate: u32,
) -> Result<(Sequencer, u64), Box<dyn Error>> {
    // Files with a different sample rate are converted
    let mut recording = WAVFileElement::new(wav, false, rate as i32, None, 1.0)?;
    recording.load_samples()?;
    let length = recording.get_duration() as u64;

    let mut song = Channel::new_rust(Some("song".into()));
    let chord = Chord::with_note(Box::new(recording), None);
    let item = AmChord::new("recording".into(), chord, "add".into(), length as i64)?;
    add(&mut song, 0.0, rate, EventItem::Chord(item))?;
    add_lyrics(&mut song, cues, rate)?;

    let mut sequencer = Sequencer::new_rust(None, rate as i32, 0.005);
    sequencer.add_channel_rust("song".into(), song, vec![]);

    if let Some(bpm) = click_bpm.filter(|bpm| *bpm > 0.0) {
        let tone = SoundElement::new(1760.0, rate as i32, None, 0.0, 0.2)?;
        let tick = Pluck::new(Some(Box::new(tone)), None, 1.0, 60.0, 0.05, rate as i32);
        let tick = Chord::with_note(Box::new(tick), None);
        let mut clicks = Channel::new_rust(Some("clicks".into()));
        let times = (0..).map(|beat| beat as f64 * 60.0 / bpm);
        for time in times.take_while(|time| time * (rate as f64) < length as f64) {
            let item = AmChord::new("click".into(), tick.clone(), "add".into(), rate as i64 / 20)?;
            add(&mut clicks, time, rate, EventItem::Chord(item))?;
        }
        sequencer.add_channel_rust("clicks".into(), clicks, vec![]);
    }
    Ok((sequencer, length))
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let output = Output::new(take_option(&mut args, "--render")?, "karaoke_wav.wav")?;
    let volume = take_number(&mut args, "--volume")?.unwrap_or(1.0);
    let click_bpm = take_number(&mut args, "--click")?;

    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/data/twinkle.wav");
    let mut args = args.into_iter();
    let wav = args.next().map_or(demo, Into::into);
    let lrc = args.next().map_or(wav.with_extension("lrc"), Into::into);

    let text = std::fs::read_to_string(&lrc).map_err(|e| format!("{}: {}", lrc.display(), e))?;
    let cues = parse_lrc(&text);
    let wav = wav.to_str().ok_or("the file name is not valid Unicode")?;
    let (sequencer, length) = create_song(wav, &cues, click_bpm, output.rate())?;
    output.play(sequencer, length, &cues, volume)
}
