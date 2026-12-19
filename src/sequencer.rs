//! Event sequencing for multi-channel playback
//!
//! This module provides:
//! - Event: Occurs at specific time with actions
//! - Channel: Ordered list of events
//! - Sequencer: Multi-channel event processor

use crate::music::{Chord, Instrument};
use crate::protocol::AudioElement;
use crate::value::{auto_name, name_or_auto, round_half_even};
use indexmap::IndexMap;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fmt::Debug;

// ============================================================================
// Hosts
// ============================================================================

/// Something that gives access to a `T`.
///
/// Rust programs use the `T` itself. A language binding can use a reference to
/// one of its own objects, so that its callers get the same object back and
/// later changes to it are seen.
#[doc(hidden)]
pub trait Slot<T>: Clone + Debug + Send {
    /// Run `f` on the value.
    fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R;

    /// Run `f` on the value, or return the default if it is not accessible.
    fn with_mut<R: Default>(&mut self, f: impl FnOnce(&mut T) -> R) -> R;
}

macro_rules! owned_slot {
    ($($t:ty),+) => {
        $(impl Slot<$t> for $t {
            fn with<R>(&self, f: impl FnOnce(&$t) -> R) -> R {
                f(self)
            }

            fn with_mut<R: Default>(&mut self, f: impl FnOnce(&mut $t) -> R) -> R {
                f(self)
            }
        })+
    };
}

owned_slot!(Chord, Event, Channel);

/// How events, channels and sequencers hold on to what they are given.
///
/// [`Native`] is for Rust programs, language bindings bring their own.
#[doc(hidden)]
pub trait Host: Clone + Debug + Send + 'static {
    type Chord: Slot<Chord>;
    type Event: Slot<EventOf<Self>>;
    type Channel: Slot<ChannelOf<Self>>;
    type Instrument: Send;
    /// Extra data that a binding attaches to events and their items.
    type Data: Clone + Debug + Default + Send;

    /// True if both are the same chord, not just equal ones.
    fn same_chord(a: &Self::Chord, b: &Self::Chord) -> bool;

    fn dump_instrument(instrument: &Self::Instrument) -> Value;
}

/// Events, channels and sequencers own their parts.
#[doc(hidden)]
#[derive(Clone, Debug)]
pub enum Native {}

impl Host for Native {
    type Chord = Chord;
    type Event = Event;
    type Channel = Channel;
    type Instrument = Instrument;
    type Data = ();

    fn same_chord(a: &Chord, b: &Chord) -> bool {
        a.same(b)
    }

    fn dump_instrument(instrument: &Instrument) -> Value {
        instrument.dump_value()
    }
}

// ============================================================================
// Event Inner Types
// ============================================================================

/// Represents a chord action in an event
#[derive(Clone, Debug)]
pub struct AmChordOf<H: Host> {
    pub instrument: String,
    pub chord: H::Chord,
    pub action: String,
    pub duration: i64,
}

/// A chord action of a Rust program.
pub type AmChord = AmChordOf<Native>;

impl<H: Host> AmChordOf<H> {
    pub fn new(
        instrument: String,
        chord: H::Chord,
        action: String,
        duration: i64,
    ) -> Result<Self, String> {
        if duration < 0 {
            return Err("Duration must be non-negative".to_string());
        }
        if !matches!(action.as_str(), "add" | "rm" | "add_pluck" | "pluck") {
            return Err("AmChord action must be one of: add, rm, add_pluck, pluck".to_string());
        }
        Ok(AmChordOf {
            instrument,
            chord,
            action,
            duration,
        })
    }
}

/// Represents an exception event
#[derive(Clone, Debug)]
pub struct AmException {
    pub message: String,
}

impl AmException {
    pub fn new(message: String) -> Self {
        AmException { message }
    }
}

/// Represents a lyric event
#[derive(Clone, Debug)]
pub struct AmLyric {
    pub text: String,
}

impl AmLyric {
    pub fn new(text: String) -> Self {
        AmLyric { text }
    }
}

type Dict = HashMap<String, Value>;

/// Represents a message event
#[derive(Clone, Debug)]
pub struct AmMSGOf<H: Host> {
    pub msg: Dict,
    #[doc(hidden)]
    pub data: H::Data,
}

/// A message of a Rust program.
pub type AmMSG = AmMSGOf<Native>;

impl<H: Host> AmMSGOf<H> {
    pub fn new(msg: Dict) -> Self {
        AmMSGOf {
            msg,
            data: H::Data::default(),
        }
    }
}

/// Represents a device control event
#[derive(Clone, Debug)]
pub struct AmControlOf<H: Host> {
    pub device: String,
    pub action: String,
    pub parameters: Dict,
    #[doc(hidden)]
    pub data: H::Data,
}

/// A device control of a Rust program.
pub type AmControl = AmControlOf<Native>;

impl<H: Host> AmControlOf<H> {
    pub fn new(device: String, action: String, parameters: Option<Dict>) -> Self {
        AmControlOf {
            device,
            action,
            parameters: parameters.unwrap_or_default(),
            data: H::Data::default(),
        }
    }
}

/// Represents a word-synchronized lyric event
#[derive(Clone, Debug)]
pub struct AmSyncLyric {
    pub sentence: String,
    pub word_index: i32,
}

impl AmSyncLyric {
    pub fn new(sentence: String, word_index: i32) -> Result<Self, String> {
        if word_index < 0 {
            return Err("word_index must be non-negative".to_string());
        }
        Ok(AmSyncLyric {
            sentence,
            word_index,
        })
    }
}

/// Enum to hold any event type
#[derive(Clone, Debug)]
pub enum EventItemOf<H: Host> {
    Chord(AmChordOf<H>),
    Exception(AmException),
    Lyric(AmLyric),
    Message(AmMSGOf<H>),
    Control(AmControlOf<H>),
    SyncLyric(AmSyncLyric),
}

/// An event item of a Rust program.
pub type EventItem = EventItemOf<Native>;

impl<H: Host> EventItemOf<H> {
    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        match self {
            EventItemOf::Chord(c) => json!({
                "type": "AmChord",
                "instrument": c.instrument,
                "chord": c.chord.with(|chord| chord.dump_value()),
                "action": c.action,
                "duration": c.duration,
            }),
            EventItemOf::Exception(e) => json!({"type": "AmException", "message": e.message}),
            EventItemOf::Lyric(l) => json!({"type": "AmLyric", "text": l.text}),
            EventItemOf::Message(m) => json!({"type": "AmMSG", "msg": m.msg}),
            EventItemOf::Control(c) => json!({
                "type": "AmControl",
                "device": c.device,
                "action": c.action,
                "parameters": c.parameters,
            }),
            EventItemOf::SyncLyric(s) => json!({
                "type": "AmSyncLyric",
                "sentence": s.sentence,
                "word_index": s.word_index,
            }),
        }
    }
}

// ============================================================================
// Event Class
// ============================================================================

#[derive(Clone, Debug)]
pub struct EventOf<H: Host> {
    name: String,
    time: i64,
    event: Option<EventItemOf<H>>,
    data: H::Data,
}

/// An event of a Rust program.
pub type Event = EventOf<Native>;

fn check_time(time: i64, what: &str) -> Result<(), String> {
    if time < 0 {
        return Err(format!("{} must be non-negative", what));
    }
    Ok(())
}

impl<H: Host> EventOf<H> {
    pub fn new_rust(ptime: i64, name: Option<String>) -> Result<Self, String> {
        check_time(ptime, "Event time")?;
        Ok(EventOf {
            name: name_or_auto(name, "Event"),
            time: ptime,
            event: None,
            data: H::Data::default(),
        })
    }

    pub fn add_event_item(&mut self, item: EventItemOf<H>) {
        self.set_item(Some(item), H::Data::default());
    }

    #[doc(hidden)]
    pub fn set_item(&mut self, item: Option<EventItemOf<H>>, data: H::Data) {
        self.event = item;
        self.data = data;
    }

    #[doc(hidden)]
    pub fn data(&self) -> &H::Data {
        &self.data
    }

    pub fn get_event_item(&self) -> Option<&EventItemOf<H>> {
        self.event.as_ref()
    }

    pub fn get_time_rust(&self) -> i64 {
        self.time
    }

    pub fn set_time_rust(&mut self, ptime: i64) -> Result<(), String> {
        check_time(ptime, "Event time")?;
        self.time = ptime;
        Ok(())
    }

    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }

    pub fn set_name_rust(&mut self, name: String) {
        self.name = name;
    }

    pub fn get_type_rust(&self) -> &'static str {
        "Event"
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        json!({
            "get_type": "Event",
            "get_time": self.time,
            "get_name": self.name,
            "event": self.event.as_ref().map(EventItemOf::dump_value),
        })
    }

    fn has_chord(&self) -> bool {
        matches!(self.event, Some(EventItemOf::Chord(_)))
    }
}

// ============================================================================
// Channel Class
// ============================================================================

#[derive(Clone, Debug)]
pub struct ChannelOf<H: Host> {
    name: String,
    event_list: Vec<(i64, H::Event)>, // (ptime, Event) sorted by ptime
}

/// A channel of a Rust program.
pub type Channel = ChannelOf<Native>;

impl<H: Host> ChannelOf<H> {
    pub fn new_rust(name: Option<String>) -> Self {
        ChannelOf {
            name: name_or_auto(name, "Channel"),
            event_list: Vec::new(),
        }
    }

    /// Add an event, keeping the list sorted by time.
    ///
    /// Fails if it would be the second AmChord at the same time.
    pub fn add_event_rust(&mut self, event: H::Event) -> Result<(), String> {
        let (ptime, is_chord) = event.with(|e| (e.time, e.has_chord()));
        if is_chord && self.slots_at(ptime).any(|e| e.with(EventOf::has_chord)) {
            return Err(format!("An AmChord already exists at ptime {}", ptime));
        }
        let index = self.event_list.partition_point(|(pt, _)| *pt <= ptime);
        self.event_list.insert(index, (ptime, event));
        Ok(())
    }

    /// All events, sorted by time.
    #[doc(hidden)]
    pub fn slots(&self) -> impl Iterator<Item = &H::Event> {
        self.event_list.iter().map(|(_, event)| event)
    }

    /// The events at `ptime`.
    #[doc(hidden)]
    pub fn slots_at(&self, ptime: i64) -> impl Iterator<Item = &H::Event> {
        self.event_list
            .iter()
            .filter(move |(pt, _)| *pt == ptime)
            .map(|(_, event)| event)
    }

    /// All events at `ptime`.
    pub fn get_events_rust(&self, ptime: i64) -> Vec<EventOf<H>> {
        self.slots_at(ptime)
            .map(|event| event.with(EventOf::clone))
            .collect()
    }

    pub fn remove_event_rust(&mut self, name: &str) -> Result<(), String> {
        let index = self
            .event_list
            .iter()
            .position(|(_, event)| event.with(|e| e.name == name))
            .ok_or_else(|| format!("Event '{}' not found in list", name))?;
        self.event_list.remove(index);
        Ok(())
    }

    /// Time of the first event at or after `ptime`.
    pub fn next_event_rust(&self, ptime: i64) -> Option<i64> {
        let index = self.event_list.partition_point(|(pt, _)| *pt < ptime);
        self.event_list.get(index).map(|(pt, _)| *pt)
    }

    /// Distinct event times, earliest first.
    pub fn get_ptime_list_rust(&self) -> Vec<i64> {
        let mut times: Vec<i64> = self.event_list.iter().map(|(pt, _)| *pt).collect();
        times.dedup();
        times
    }

    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }

    pub fn set_name_rust(&mut self, name: String) {
        self.name = name;
    }

    pub fn get_type_rust(&self) -> &'static str {
        "Channel"
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        let events = self.event_list.iter();
        json!({
            "get_type": "Channel",
            "get_name": self.name,
            "events": events.map(|(_, e)| e.with(EventOf::dump_value)).collect::<Vec<_>>(),
        })
    }
}

// ============================================================================
// Sequencer Class
// ============================================================================

#[doc(hidden)]
pub struct SequencerChannel<H: Host> {
    pub events: H::Channel,
    pub instruments: Vec<H::Instrument>,
}

/// What one channel produced for one sample.
pub struct ChannelOutputOf<H: Host> {
    pub channel: String,
    pub sample: f64,
    /// Items of the events at this time, chords included.
    pub items: Vec<EventItemOf<H>>,
}

/// The output of a channel of a Rust program.
pub type ChannelOutput = ChannelOutputOf<Native>;

/// Plays the events of its channels.
pub struct SequencerOf<H: Host> {
    name: String,
    channels: IndexMap<String, SequencerChannel<H>>,
    time: i64,
    release_samples: i64,
    active_channel: IndexMap<String, Option<(H::Chord, i64)>>, // (chord, end_time)
    // Fading-out chord per channel (chord, samples_remaining). Separate from
    // active_channel, which is None as soon as a note has ended.
    releasing: IndexMap<String, (H::Chord, i64)>,
    // Samples obtained by plucking a channel's active chord while processing
    // events. They are part of the sound, so step() outputs them.
    plucked: HashMap<String, f64>,
    next_event_time: i64,
    event_q: IndexMap<String, Vec<i64>>,
}

/// A sequencer of a Rust program.
pub type Sequencer = SequencerOf<Native>;

fn no_channel(name: &str) -> String {
    format!("{} channel not found in _channels", name)
}

impl<H: Host> SequencerOf<H> {
    /// Create a sequencer.
    ///
    /// Notes end with a linear fade of `release_sec` seconds (at least one
    /// sample) so that they stop without a click.
    pub fn new_rust(name: Option<String>, sample_rate: i32, release_sec: f64) -> Self {
        let release_samples = round_half_even(release_sec * sample_rate as f64) as i64;
        SequencerOf {
            name: name
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| auto_name("Sequencer")),
            channels: IndexMap::new(),
            time: 0,
            release_samples: release_samples.max(1),
            active_channel: IndexMap::new(),
            releasing: IndexMap::new(),
            plucked: HashMap::new(),
            next_event_time: 0,
            event_q: IndexMap::new(),
        }
    }

    pub fn add_channel_rust(
        &mut self,
        name: String,
        channel: H::Channel,
        instruments: Vec<H::Instrument>,
    ) {
        self.channels.insert(
            name.clone(),
            SequencerChannel {
                events: channel,
                instruments,
            },
        );
        self.active_channel.insert(name, None);
        self.generate_event_queue_rust();
    }

    pub fn remove_channel_rust(&mut self, name: &str) -> Result<(), String> {
        self.channels
            .shift_remove(name)
            .ok_or_else(|| no_channel(name))?;
        self.active_channel.shift_remove(name);
        self.releasing.shift_remove(name);
        self.plucked.remove(name);
        self.generate_event_queue_rust();
        Ok(())
    }

    #[doc(hidden)]
    pub fn channel(&self, name: &str) -> Result<&SequencerChannel<H>, String> {
        self.channels.get(name).ok_or_else(|| no_channel(name))
    }

    #[doc(hidden)]
    pub fn channel_mut(&mut self, name: &str) -> Result<&mut SequencerChannel<H>, String> {
        self.channels.get_mut(name).ok_or_else(|| no_channel(name))
    }

    #[doc(hidden)]
    pub fn channels(&self) -> impl Iterator<Item = (&String, &SequencerChannel<H>)> {
        self.channels.iter()
    }

    /// The chord each channel is playing and the time at which it ends.
    #[doc(hidden)]
    pub fn active(&self) -> impl Iterator<Item = (&String, Option<&(H::Chord, i64)>)> {
        let active = self.active_channel.iter();
        active.map(|(name, chord)| (name, chord.as_ref()))
    }

    /// The chords that are fading out and how many samples are left.
    #[doc(hidden)]
    pub fn releasing(&self) -> impl Iterator<Item = (&String, &(H::Chord, i64))> {
        self.releasing.iter()
    }

    #[doc(hidden)]
    pub fn event_queue(&self) -> impl Iterator<Item = (&String, &Vec<i64>)> {
        self.event_q.iter()
    }

    #[doc(hidden)]
    pub fn release_samples(&self) -> i64 {
        self.release_samples
    }

    pub fn init_rust(&mut self) {
        self.generate_event_queue_rust();
    }

    pub fn generate_event_queue_rust(&mut self) {
        self.event_q = self
            .channels
            .iter()
            .map(|(name, c)| (name.clone(), c.events.with(ChannelOf::get_ptime_list_rust)))
            .collect();
    }

    pub fn get_time_rust(&self) -> i64 {
        self.time
    }

    pub fn set_time_rust(&mut self, time: i64) -> Result<(), String> {
        check_time(time, "Time")?;
        self.time = time;
        Ok(())
    }

    pub fn get_name_rust(&self) -> String {
        self.name.clone()
    }

    pub fn set_name_rust(&mut self, name: String) {
        self.name = name;
    }

    pub fn get_type_rust(&self) -> &'static str {
        "Sequencer"
    }

    /// Serialize in sono's format.
    pub fn dump_value(&self) -> Value {
        let mut channels = json!({});
        for (name, channel) in &self.channels {
            let instruments = channel.instruments.iter();
            channels[name.as_str()] = json!({
                "event_list": channel.events.with(ChannelOf::dump_value),
                "instruments": instruments.map(H::dump_instrument).collect::<Vec<_>>(),
            });
        }
        json!({
            "get_type": "Sequencer",
            "get_name": self.name,
            "get_time": self.time,
            "channels": channels,
        })
    }

    /// Next sample of the channel's fading-out chord, or 0.0 if there is none.
    fn release_sample(&mut self, channel_name: &str) -> f64 {
        let Some((chord, remaining)) = self.releasing.get_mut(channel_name) else {
            return 0.0;
        };
        let fade = *remaining as f64 / self.release_samples as f64;
        let value = chord.with_mut(|c| c.sample()) * fade;
        *remaining -= 1;
        if *remaining <= 0 {
            chord.with_mut(|c| c.set_off());
            self.releasing.shift_remove(channel_name);
        }
        value
    }

    /// Apply the chord events at the current time.
    pub fn process_events_rust(&mut self) {
        let mut actions = Vec::new();
        for (name, channel) in &self.channels {
            channel.events.with(|c| {
                for event in c.slots_at(self.time) {
                    if let Some(EventItemOf::Chord(chord)) = event.with(|e| e.event.clone()) {
                        actions.push((name.clone(), chord));
                    }
                }
            });
        }
        for (name, item) in actions {
            match item.action.as_str() {
                "pluck" => {
                    if let Some(Some((chord, _))) = self.active_channel.get_mut(&name) {
                        let first = chord.with_mut(|c| c.sample_pluck());
                        self.plucked.insert(name, first);
                    }
                }
                "rm" => {
                    if let Some(active) = self.active_channel.get_mut(&name) {
                        if let Some((chord, _)) = active.take() {
                            self.releasing.insert(name, (chord, self.release_samples));
                        }
                    }
                }
                _ => self.start_chord(name, item),
            }
        }
    }

    fn start_chord(&mut self, channel_name: String, item: AmChordOf<H>) {
        let mut chord = item.chord;

        // Fade the previous note out instead of cutting it, which would click.
        // Not when it is the same chord retriggered: one chord cannot be both
        // the active voice and its own tail (it would be sampled twice).
        if let Some(Some((previous, _))) = self.active_channel.get(&channel_name) {
            if !H::same_chord(previous, &chord) {
                let tail = (previous.clone(), self.release_samples);
                if let Some((mut older, _)) = self.releasing.insert(channel_name.clone(), tail) {
                    if !H::same_chord(&older, previous) {
                        older.with_mut(|c| c.set_off());
                    }
                }
            }
        }
        // For the same reason, take the chord back if it is the fading tail. It
        // has partly faded already; go on from that level.
        let mut level = 1.0;
        if let Some((tail, remaining)) = self.releasing.get(&channel_name) {
            if H::same_chord(tail, &chord) {
                level = *remaining as f64 / self.release_samples as f64;
                self.releasing.shift_remove(&channel_name);
            }
        }

        chord.with_mut(|c| c.start(level));
        self.plucked.remove(&channel_name);
        if item.action == "add_pluck" {
            let first = chord.with_mut(|c| c.sample_pluck());
            self.plucked.insert(channel_name.clone(), first);
        }
        let end_time = self.time + item.duration;
        self.active_channel
            .insert(channel_name, Some((chord, end_time)));
    }

    /// Advance by one sample and return each channel's output, in the order
    /// the channels were added.
    pub fn step(&mut self) -> Vec<ChannelOutputOf<H>> {
        let mut items: HashMap<String, Vec<EventItemOf<H>>> = HashMap::new();

        if self.time == self.next_event_time {
            let mut next: Option<i64> = None;
            for (name, channel) in &self.channels {
                channel.events.with(|c| {
                    let now = c.slots_at(self.time);
                    let found: Vec<_> = now.filter_map(|e| e.with(|e| e.event.clone())).collect();
                    if !found.is_empty() {
                        items.insert(name.clone(), found);
                    }
                    if let Some(time) = c.next_event_rust(self.time + 1) {
                        next = Some(next.map_or(time, |n| n.min(time)));
                    }
                });
            }
            if !items.is_empty() {
                self.process_events_rust();
            }
            if let Some(next) = next {
                self.next_event_time = next;
            }
        }

        let names: Vec<String> = self.channels.keys().cloned().collect();
        let mut outputs = Vec::with_capacity(names.len());
        for name in names {
            let mut sample = 0.0;
            let plucked = self.plucked.remove(&name);
            if let Some(active) = self.active_channel.get_mut(&name) {
                match active {
                    Some((chord, end_time)) if self.time < *end_time => {
                        sample = plucked.unwrap_or_else(|| chord.with_mut(|c| c.sample()));
                    }
                    // Duration elapsed: let the chord fade out
                    _ => {
                        if let Some((chord, _)) = active.take() {
                            self.releasing
                                .insert(name.clone(), (chord, self.release_samples));
                        }
                    }
                }
            }
            sample += self.release_sample(&name);
            outputs.push(ChannelOutputOf {
                items: items.remove(&name).unwrap_or_default(),
                channel: name,
                sample,
            });
        }
        self.time += 1;
        outputs
    }

    /// [`Sequencer::step`] with the result as JSON maps, shaped like the
    /// dictionaries returned by sono.
    pub fn sample_rust(&mut self) -> Vec<HashMap<String, Value>> {
        let to_map = |output: ChannelOutputOf<H>| {
            let (mut lyrics, mut messages) = (Vec::new(), Vec::new());
            let (mut controls, mut sync_lyrics) = (Vec::new(), Vec::new());
            for item in output.items {
                match item {
                    EventItemOf::Lyric(l) => lyrics.push(json!(l.text)),
                    EventItemOf::Message(m) => messages.push(json!(m.msg)),
                    EventItemOf::Control(c) => controls.push(json!({
                        "device": c.device,
                        "action": c.action,
                        "parameters": c.parameters,
                    })),
                    EventItemOf::SyncLyric(s) => sync_lyrics.push(json!({
                        "sentence": s.sentence,
                        "word_index": s.word_index,
                    })),
                    EventItemOf::Chord(_) | EventItemOf::Exception(_) => {}
                }
            }
            HashMap::from([
                ("channel".to_string(), json!(output.channel)),
                ("sample".to_string(), json!(output.sample)),
                ("lyrics".to_string(), json!(lyrics)),
                ("messages".to_string(), json!(messages)),
                ("controls".to_string(), json!(controls)),
                ("sync_lyrics".to_string(), json!(sync_lyrics)),
            ])
        };
        self.step().into_iter().map(to_map).collect()
    }
}
