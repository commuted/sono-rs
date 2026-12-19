//! Play or render a [`Sequencer`] whose channels carry synchronized lyrics.
//!
//! Shared by the karaoke examples. The audio has to be computed ahead of time and
//! waits in a buffer before it is heard, so lyrics must not be shown when their
//! event comes out of the sequencer. The player tags each event with its sample
//! time and shows it when that sample is heard.

// Each example uses a part of this, depending on the enabled features
#![allow(dead_code)]

use sonor::sequencer::{AmSyncLyric, Channel, Event, EventItem, Sequencer};
use std::collections::VecDeque;
use std::error::Error;
use std::io::{stdout, IsTerminal, Write};

/// Samples per block.
const BLOCK: usize = 512;

/// Sample rate of rendered files.
const FILE_RATE: u32 = 44100;

// --- Lyrics ------------------------------------------------------------------

/// The time in seconds, the sentence and the word number of an [`AmSyncLyric`].
#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub seconds: f64,
    pub sentence: String,
    pub index: usize,
}

/// Parse "01:02.50" to seconds.
fn parse_time(text: &str) -> Option<f64> {
    let (minutes, seconds) = text.trim().split_once(':')?;
    let minutes: u32 = minutes.parse().ok()?;
    let seconds: f64 = seconds.parse().ok()?;
    Some(60.0 * minutes as f64 + seconds)
}

/// Read an LRC lyric file with word times ("enhanced LRC").
///
/// A line looks like this, with the last tag marking its end:
///
/// ```text
/// [00:02.40]<00:02.40>Twin<00:03.00>kle <00:03.60>star<00:04.80>
/// ```
///
/// Tags without a space in between separate the syllables of a word. The words of
/// a line without word times are spread evenly until the next line.
///
/// In the sentence of a cue, syllables are separated by "- " as in sheet music.
/// The index of the end tag points behind the last word.
pub fn parse_lrc(text: &str) -> Vec<Cue> {
    let mut offset = 0.0;
    let mut lines: Vec<(f64, &str)> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        // A repeated line may have several times
        let (mut body, mut times) = (line.trim_start(), Vec::new());
        while let Some((tag, rest)) = body.strip_prefix('[').and_then(|b| b.split_once(']')) {
            if let Some(milliseconds) = tag.strip_prefix("offset:") {
                offset = milliseconds.trim().parse().unwrap_or(0.0) / 1000.0;
            }
            times.extend(parse_time(tag));
            body = rest;
        }
        lines.extend(times.into_iter().map(|time| (time, body)));
    }
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut cues = Vec::new();
    for (i, &(start, body)) in lines.iter().enumerate() {
        let parts: Vec<(f64, &str)> = body
            .split('<')
            .filter_map(|part| part.split_once('>'))
            .filter_map(|(time, text)| Some((parse_time(time)?, text)))
            .collect();
        let (sentence, times) = if parts.is_empty() {
            let count = body.split_whitespace().count();
            let next = lines.get(i + 1).map(|line| line.0);
            let end = next.unwrap_or(start + 0.5 * count as f64);
            let time = |k| start + (end - start) * k as f64 / count as f64;
            (body.trim().to_string(), (0..count).map(time).collect())
        } else {
            let mut sentence = String::new();
            for (k, (_, part)) in parts.iter().enumerate() {
                sentence.push_str(part);
                let more = parts.get(k + 1).is_some_and(|p| !p.1.trim().is_empty());
                if more && !part.ends_with(' ') {
                    sentence.push_str("- ");
                }
            }
            let times: Vec<f64> = parts.iter().map(|part| part.0).collect();
            (sentence.trim().to_string(), times)
        };
        if !sentence.is_empty() {
            cues.extend(times.into_iter().enumerate().map(|(index, time)| Cue {
                seconds: (time - offset).max(0.0),
                sentence: sentence.clone(),
                index,
            }));
        }
    }
    cues
}

/// Add an item to a channel at a time in seconds.
pub fn add(channel: &mut Channel, seconds: f64, rate: u32, item: EventItem) -> Result<(), String> {
    let mut event = Event::new_rust((seconds * rate as f64).round() as i64, None)?;
    event.add_event_item(item);
    channel.add_event_rust(event)
}

/// Add lyrics to a channel.
pub fn add_lyrics(channel: &mut Channel, cues: &[Cue], rate: u32) -> Result<(), String> {
    for cue in cues {
        let lyric = AmSyncLyric::new(cue.sentence.clone(), cue.index as i32)?;
        add(channel, cue.seconds, rate, EventItem::SyncLyric(lyric))?;
    }
    Ok(())
}

/// The sentence with its word number `index` highlighted.
pub fn highlight(sentence: &str, index: usize, color: bool) -> String {
    let words: Vec<&str> = sentence.split_whitespace().collect();
    let mut line = String::new();
    for (k, word) in words.iter().enumerate() {
        // A syllable is joined to the next
        let syllable = word.strip_suffix('-').filter(|_| k + 1 < words.len());
        let text = syllable.unwrap_or(word);
        line += &match (k.cmp(&index), color) {
            (std::cmp::Ordering::Less, true) => format!("\x1b[32m{}\x1b[0m", text),
            (std::cmp::Ordering::Equal, true) => format!("\x1b[1;30;43m{}\x1b[0m", text),
            (std::cmp::Ordering::Equal, false) => format!("[{}]", text),
            _ => text.to_string(),
        };
        if syllable.is_none() {
            line.push(' ');
        }
    }
    line.trim_end().to_string()
}

/// Shows the current and the next line, or one line per word if the output is not
/// a terminal.
struct LyricDisplay {
    terminal: bool,
    /// The lines of the song in order, to know which comes next
    upcoming: VecDeque<String>,
    sentence: String,
    index: usize,
}

impl LyricDisplay {
    fn new(cues: &[Cue]) -> Self {
        let first =
            |k: usize| k == 0 || cues[k].index == 0 || cues[k].sentence != cues[k - 1].sentence;
        let lines = (0..cues.len()).filter(|&k| first(k));
        LyricDisplay {
            terminal: stdout().is_terminal(),
            upcoming: lines.map(|k| cues[k].sentence.clone()).collect(),
            sentence: String::new(),
            index: 0,
        }
    }

    /// Show the first line during the intro.
    fn start(&self) {
        if self.terminal {
            self.draw();
        }
    }

    fn show(&mut self, seconds: f64, item: &EventItem) {
        match item {
            EventItem::SyncLyric(lyric) => {
                let index = lyric.word_index as usize;
                let starts = index == 0 || lyric.sentence != self.sentence;
                if starts && self.upcoming.front() == Some(&lyric.sentence) {
                    self.upcoming.pop_front();
                }
                self.sentence = lyric.sentence.clone();
                self.index = index;
                if self.terminal {
                    self.draw();
                } else if index < lyric.sentence.split_whitespace().count() {
                    println!(
                        "{:6.2}s: {}",
                        seconds,
                        highlight(&self.sentence, index, false)
                    );
                }
            }
            EventItem::Control(control) => {
                let text = format!("{:6.2}s: {}.{}", seconds, control.device, control.action);
                if self.terminal {
                    println!("\r\x1b[2K\x1b[36m{}\x1b[0m", text);
                    self.draw();
                } else {
                    println!("{}", text);
                }
            }
            _ => {}
        }
    }

    fn draw(&self) {
        let next = self.upcoming.front().map_or("", |s| s.as_str());
        // Two lines, with the cursor staying on the first
        print!(
            "\r\x1b[2K  {}\n\x1b[2K  \x1b[2m{}\x1b[0m\x1b[1A\r",
            highlight(&self.sentence, self.index, true),
            highlight(next, usize::MAX, false)
        );
        let _ = stdout().flush();
    }

    fn finish(&self) {
        if self.terminal {
            println!("\n");
        }
    }
}

// --- Audio -------------------------------------------------------------------

/// A lyric or control and its time in samples.
type Timed = (u64, EventItem);

/// Computes the song block by block. The sequencer's channels are summed.
struct Source {
    sequencer: Sequencer,
    position: u64,
    length: u64,
    volume: f64,
}

impl Source {
    /// The next block, or `None` at the end of the song.
    fn next_block(&mut self, events: &mut impl FnMut(Timed)) -> Option<Vec<f32>> {
        let count = (self.length - self.position).min(BLOCK as u64);
        if count == 0 {
            return None;
        }
        let mut block = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let mut sum = 0.0;
            for output in self.sequencer.step() {
                sum += output.sample;
                for item in output.items {
                    if matches!(item, EventItem::SyncLyric(_) | EventItem::Control(_)) {
                        events((self.position, item));
                    }
                }
            }
            block.push((sum * self.volume).clamp(-1.0, 1.0) as f32);
            self.position += 1;
        }
        Some(block)
    }
}

/// Where the sound goes.
pub enum Output {
    /// The default output device (needs the feature `realtime-audio`)
    Device { rate: u32 },
    /// A WAV file
    File { path: String },
}

impl Output {
    /// Choose the output by the `--render FILE` option. Without it, and if this
    /// was built without realtime audio, `default_file` is written.
    pub fn new(render: Option<String>, default_file: &str) -> Result<Self, Box<dyn Error>> {
        if let Some(path) = render {
            return Ok(Output::File { path });
        }
        #[cfg(feature = "realtime-audio")]
        {
            let _ = default_file;
            let rate = realtime::default_config()?.1.sample_rate().0;
            Ok(Output::Device { rate })
        }
        #[cfg(not(feature = "realtime-audio"))]
        {
            println!("Built without realtime audio (--features realtime-audio): writing a file\n");
            let path = default_file.to_string();
            Ok(Output::File { path })
        }
    }

    /// Sample rate to create the song with. A device has its own, and playing at
    /// another one would change the pitch.
    pub fn rate(&self) -> u32 {
        match self {
            Output::Device { rate } => *rate,
            Output::File { .. } => FILE_RATE,
        }
    }

    /// Play `length` samples of the sequencer and show its lyrics in time.
    ///
    /// `cues` are the song's lyrics, needed to show the next line.
    pub fn play(
        &self,
        sequencer: Sequencer,
        length: u64,
        cues: &[Cue],
        volume: f64,
    ) -> Result<(), Box<dyn Error>> {
        let source = Source {
            sequencer,
            position: 0,
            length,
            volume,
        };
        let mut display = LyricDisplay::new(cues);
        display.start();
        match self {
            Output::File { path } => render(source, path, &mut display)?,
            #[cfg(feature = "realtime-audio")]
            Output::Device { rate } => realtime::play(source, *rate, &mut display)?,
            #[cfg(not(feature = "realtime-audio"))]
            Output::Device { .. } => return Err("built without realtime audio".into()),
        }
        display.finish();
        Ok(())
    }
}

fn render(
    mut source: Source,
    path: &str,
    display: &mut LyricDisplay,
) -> Result<(), Box<dyn Error>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: FILE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec)?;
    let mut show = |(time, item): Timed| display.show(time as f64 / FILE_RATE as f64, &item);
    while let Some(block) = source.next_block(&mut show) {
        for sample in block {
            writer.write_sample((sample as f64 * i16::MAX as f64) as i16)?;
        }
    }
    writer.finalize()?;
    println!("Wrote {}", path);
    Ok(())
}

#[cfg(feature = "realtime-audio")]
mod realtime {
    use super::{LyricDisplay, Source, Timed, BLOCK};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use cpal::{Device, FromSample, SampleFormat, SizedSample, Stream, SupportedStreamConfig};
    use std::collections::VecDeque;
    use std::error::Error;
    use std::sync::mpsc::{channel, sync_channel, Receiver};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// Blocks computed ahead; bridges moments in which the computer is busy.
    const BLOCKS_AHEAD: usize = 16;

    pub fn default_config() -> Result<(Device, SupportedStreamConfig), Box<dyn Error>> {
        let device = cpal::default_host().default_output_device();
        let device = device.ok_or("No output device available")?;
        let config = device.default_output_config()?;
        Ok((device, config))
    }

    /// Sample number `position` is heard at `time`.
    #[derive(Clone, Copy)]
    struct Anchor {
        time: Instant,
        position: u64,
        delivered: u64,
    }

    impl Anchor {
        /// Number of samples heard until `now`.
        fn heard(&self, now: Instant, rate: u32) -> u64 {
            let samples = match now.checked_duration_since(self.time) {
                Some(since) => self.position as f64 + since.as_secs_f64() * rate as f64,
                None => {
                    let until = self.time.duration_since(now).as_secs_f64();
                    self.position as f64 - until * rate as f64
                }
            };
            // Never ahead of what the device got, also if the sound was interrupted
            (samples.max(0.0) as u64).min(self.delivered)
        }
    }

    /// Runs in the audio callback: takes finished blocks, never waits.
    struct Feeder {
        blocks: Receiver<Vec<f32>>,
        block: std::vec::IntoIter<f32>,
        delivered: u64,
        dropouts: u64,
        anchor: Arc<Mutex<(Option<Anchor>, u64)>>,
    }

    impl Feeder {
        fn next(&mut self) -> Option<f32> {
            if self.block.len() == 0 {
                self.block = self.blocks.try_recv().ok()?.into_iter();
            }
            self.block.next()
        }

        fn fill<T: SizedSample + FromSample<f32>>(
            &mut self,
            data: &mut [T],
            channels: usize,
            delay: Duration,
            length: u64,
        ) {
            let position = self.delivered;
            let mut missing = false;
            for frame in data.chunks_mut(channels) {
                let sample = self.next();
                self.delivered += sample.is_some() as u64;
                missing |= sample.is_none();
                frame.fill(T::from_sample(sample.unwrap_or(0.0)));
            }
            self.dropouts += (missing && self.delivered < length) as u64;
            // If the display is reading right now, the next callback will do
            if let Ok(mut anchor) = self.anchor.try_lock() {
                let time = Instant::now() + delay;
                let (position, delivered) = (position, self.delivered);
                let current = Anchor {
                    time,
                    position,
                    delivered,
                };
                *anchor = (Some(current), self.dropouts);
            }
        }
    }

    fn start<T: SizedSample + FromSample<f32>>(
        device: &Device,
        config: SupportedStreamConfig,
        mut feeder: Feeder,
        length: u64,
    ) -> Result<Stream, Box<dyn Error>> {
        let channels = config.channels() as usize;
        let callback = move |data: &mut [T], info: &cpal::OutputCallbackInfo| {
            let times = info.timestamp();
            let delay = times.playback.duration_since(&times.callback);
            feeder.fill(data, channels, delay.unwrap_or_default(), length);
        };
        let on_error = |error| eprintln!("Stream error: {}", error);
        let stream = device.build_output_stream(&config.into(), callback, on_error, None)?;
        stream.play()?;
        Ok(stream)
    }

    pub fn play(
        mut source: Source,
        rate: u32,
        display: &mut LyricDisplay,
    ) -> Result<(), Box<dyn Error>> {
        let (device, config) = default_config()?;
        let length = source.length;
        let (send_block, blocks) = sync_channel(BLOCKS_AHEAD);
        let (send_event, events) = channel::<Timed>();

        // Computes the song; send() waits while enough blocks are ready
        let worker = std::thread::spawn(move || {
            let mut on_event = |event| drop(send_event.send(event));
            while let Some(block) = source.next_block(&mut on_event) {
                if send_block.send(block).is_err() {
                    break;
                }
            }
        });
        // Let the worker get ahead before the device starts asking
        std::thread::sleep(Duration::from_millis(50));

        let shared = Arc::new(Mutex::new((None, 0)));
        let feeder = Feeder {
            blocks,
            block: Vec::new().into_iter(),
            delivered: 0,
            dropouts: 0,
            anchor: shared.clone(),
        };
        let _stream = match config.sample_format() {
            SampleFormat::F32 => start::<f32>(&device, config, feeder, length)?,
            SampleFormat::I16 => start::<i16>(&device, config, feeder, length)?,
            SampleFormat::I32 => start::<i32>(&device, config, feeder, length)?,
            SampleFormat::U16 => start::<u16>(&device, config, feeder, length)?,
            format => return Err(format!("Unsupported sample format: {}", format).into()),
        };

        let mut pending: VecDeque<Timed> = VecDeque::new();
        let mut heard = 0;
        let (mut progress, mut dropouts) = (Instant::now(), 0);
        while heard < length {
            std::thread::sleep(Duration::from_millis(5));
            let (anchor, count) = *shared.lock().unwrap();
            dropouts = count;
            let now = anchor.map_or(0, |a: Anchor| a.heard(Instant::now(), rate));
            if now > heard {
                (heard, progress) = (now, Instant::now());
            } else if progress.elapsed() > Duration::from_secs(5) {
                return Err("the output device stopped".into());
            }
            pending.extend(events.try_iter());
            while pending.front().is_some_and(|event| event.0 <= heard) {
                let (time, item) = pending.pop_front().unwrap();
                display.show(time as f64 / rate as f64, &item);
            }
        }
        worker.join().map_err(|_| "the synthesis failed")?;
        // The last block is still on its way through the device
        std::thread::sleep(Duration::from_secs_f64(BLOCK as f64 / rate as f64));
        if dropouts > 0 {
            println!(
                "\nThe sound was interrupted {} times: try --release",
                dropouts
            );
        }
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn heard_position() {
            let time = Instant::now() + Duration::from_secs(10);
            let anchor = Anchor {
                time,
                position: 1000,
                delivered: 1500,
            };
            let at = |ms: i64| {
                let shift = Duration::from_millis(ms.unsigned_abs());
                let now = if ms < 0 { time - shift } else { time + shift };
                anchor.heard(now, 1000)
            };
            assert_eq!(
                [at(-5000), at(-100), at(0), at(200), at(900)],
                [0, 900, 1000, 1200, 1500]
            );
        }

        #[test]
        fn lyrics_wait_for_the_sound_after_a_dropout() {
            let (send, blocks) = sync_channel(4);
            let shared = Arc::new(Mutex::new((None, 0)));
            let mut feeder = Feeder {
                blocks,
                block: Vec::new().into_iter(),
                delivered: 0,
                dropouts: 0,
                anchor: shared.clone(),
            };
            let mut data = [0f32; 200]; // 100 stereo frames
            send.send(vec![0.5; 150]).unwrap();
            feeder.fill(&mut data, 2, Duration::ZERO, 1000);
            assert_eq!(data, [0.5; 200]);
            feeder.fill(&mut data, 2, Duration::ZERO, 1000); // 50 frames are missing
            assert_eq!(data[98..102], [0.5, 0.5, 0.0, 0.0]);
            feeder.fill(&mut data, 2, Duration::ZERO, 1000);
            let (anchor, dropouts) = *shared.lock().unwrap();
            assert_eq!((anchor.unwrap().delivered, dropouts), (150, 2));
            let much_later = Instant::now() + Duration::from_secs(60);
            assert_eq!(anchor.unwrap().heard(much_later, 44100), 150);
        }
    }
}

/// The value following the option `name`, removed from `args` together with it.
pub fn take_option(args: &mut Vec<String>, name: &str) -> Result<Option<String>, String> {
    let Some(i) = args.iter().position(|a| a == name) else {
        return Ok(None);
    };
    args.remove(i);
    if i >= args.len() {
        return Err(format!("{} needs a value", name));
    }
    Ok(Some(args.remove(i)))
}

/// Like [`take_option`], for a number.
pub fn take_number(args: &mut Vec<String>, name: &str) -> Result<Option<f64>, String> {
    let value = take_option(args, name)?;
    let number = value.map(|v| {
        v.parse()
            .map_err(|_| format!("{}: not a number: {}", name, v))
    });
    number.transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cues(text: &str) -> Vec<(f64, String, usize)> {
        let cues = parse_lrc(text).into_iter();
        cues.map(|c| (c.seconds, c.sentence, c.index)).collect()
    }

    #[test]
    fn words_and_syllables() {
        let found = cues("[00:01.00]<00:01.00>Twin<00:01.50>kle <00:02.25>star<01:03.00>");
        let expected = [(1.0, 0), (1.5, 1), (2.25, 2), (63.0, 3)];
        assert_eq!(
            found,
            expected.map(|(t, i)| (t, "Twin- kle star".to_string(), i))
        );
        assert_eq!(highlight("Twin- kle star", 1, false), "Twin[kle] star");
        assert_eq!(highlight("Twin- kle star", 3, false), "Twinkle star");
    }

    #[test]
    fn line_times_repeats_and_offset() {
        let found = cues("[ti:x]\n[00:10.00]one two\n[00:14.00][00:02.00]la\n[00:20.00]\n[ar:y]");
        let expected = [
            (2.0, "la", 0),
            (10.0, "one two", 0),
            (12.0, "one two", 1),
            (14.0, "la", 0),
        ];
        assert_eq!(found, expected.map(|(t, s, i)| (t, s.to_string(), i)));
        assert_eq!(cues("[offset:+500]\n[00:02.00]<00:02.00>a")[0].0, 1.5);
    }
}
