//! Behavior that must match sono. Golden values were generated with sono.
//!
//! tests/parity/compare_with_sono.py compares the two libraries directly and
//! in much more depth, but needs Python.

use serde_json::json;
use sonor::elements::{MixElements, Pluck, SoundElement, SumElements};
use sonor::filters::BiquadFilter;
use sonor::modulation::{EnvelopedElement, FrequencyModulation, ADSR, LFO};
use sonor::music::{element_from_dump, Chord, Instrument, MixType};
use sonor::oscillators::SawtoothElement;
use sonor::protocol::AudioElement;
use sonor::sequencer::{AmChord, AmLyric, Channel, Event, EventItem, Sequencer};
use sonor::util::Util;

fn sine(frequency: f64) -> Box<dyn AudioElement> {
    Box::new(SoundElement::new(frequency, 44100, None, 0.0, 1.0).unwrap())
}

fn chord(quality: &str, pluck: bool) -> Chord {
    let mut chord = Chord::new();
    chord.make_a_chord(4, "C", quality, pluck).unwrap();
    chord
}

fn play(element: &mut dyn AudioElement, n: usize) -> Vec<f64> {
    (0..n).map(|_| element.sample()).collect()
}

fn peak(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}

/// Largest step between consecutive samples, starting from silence.
fn largest_jump(samples: &[f64]) -> f64 {
    let previous = std::iter::once(&0.0).chain(samples);
    previous
        .zip(samples)
        .fold(0.0, |m, (a, b)| m.max((b - a).abs()))
}

fn assert_golden(samples: &[f64], golden: &[(usize, f64)]) {
    for &(i, expected) in golden {
        assert!(
            (samples[i] - expected).abs() < 1e-9,
            "sample {}: {} instead of {}",
            i,
            samples[i],
            expected
        );
    }
}

// --- Golden output ----------------------------------------------------------

#[test]
fn plucked_chord_with_fix_pop() {
    let mut chord = chord("9", true);
    Util::fix_pop(&mut chord).unwrap();
    chord.set_on();
    let golden = [
        (0, 2.6407553015263387e-20),
        (1, -5.5220163866949e-07),
        (50, 0.08852926723417143),
        (100, -0.13210935530080697),
        (50000, 0.24099264329554346),
        (88000, 0.13210396789374473),
        (88190, -0.004988969803981606), // in the closing ramp
    ];
    assert_golden(&play(&mut chord, 88300), &golden);
}

#[test]
fn filtered_sawtooth() {
    let saw = SawtoothElement::new(110.0, 44100, None, 0.0, 1.0).unwrap();
    let saw = Box::new(saw);
    let mut filter =
        BiquadFilter::new_rust(saw, "lowpass", 800.0, 2.0, 0.0, 44100, None, 1.0).unwrap();
    filter.set_on();
    let golden = [
        (0, -0.0031546856342245474),
        (10, -0.5189293838094935),
        (500, -0.5594270973258181),
        (999, -0.0449628383896641),
    ];
    assert_golden(&play(&mut filter, 1000), &golden);
}

#[test]
fn enveloped_vibrato() {
    let lfo = LFO::new_rust(5.0, 10.0, "sine", 44100, None).unwrap();
    let vibrato = FrequencyModulation::new_rust(sine(440.0), Box::new(lfo), None);
    let envelope = ADSR::new(0.01, 0.02, 0.5, 0.02, 44100, None).unwrap();
    let mut element = EnvelopedElement::new_rust(Box::new(vibrato), Box::new(envelope), None);
    element.set_on();
    let mut samples = play(&mut element, 2000);
    element.set_off();
    samples.extend(play(&mut element, 1000));
    let golden = [
        (100, -0.0020919419314098337),
        (700, 0.08796300507054511),
        (1999, 0.48884909664743664),
        (2300, 0.08874846051230174),
    ];
    assert_golden(&samples, &golden);
}

// --- Clicks -----------------------------------------------------------------

#[test]
fn set_on_alone_starts_a_pluck() {
    // Used to be silent until sample_pluck()
    let mut chord = chord("major", true);
    chord.set_on();
    assert!(peak(&play(&mut chord, 1000)) > 0.5);
}

#[test]
fn expired_pluck_can_be_retriggered() {
    let mut pluck = Pluck::new(Some(sine(440.0)), None, 1.0, 0.03, 0.05, 44100);
    pluck.set_on();
    play(&mut pluck, 3000);
    assert_eq!(pluck.sample(), 0.0);
    pluck.set_on();
    assert!(peak(&play(&mut pluck, 500)) > 0.9);
}

#[test]
fn pluck_ends_without_a_click() {
    // With this slow decay the level is still 94% when the pluck ends
    let mut pluck = Pluck::new(Some(sine(440.0)), None, 1.0, 0.03, 2.0, 44100);
    pluck.set_on();
    let samples = play(&mut pluck, 90000);
    assert!(peak(&samples[87000..87500]) > 0.9);
    assert!(largest_jump(&samples) < 0.064); // 2π * 440 / 44100 = 0.063
    assert_eq!(peak(&samples[88201..]), 0.0);
}

#[test]
fn combinators_stop_at_a_zero_crossing() {
    let mut sum = SumElements::new(Some(sine(440.0)), Some(sine(660.0)), None, 0.5);
    sum.set_on();
    play(&mut sum, 20);
    sum.set_off();
    assert!(sum.sample().abs() > 0.1, "cut off instead of settling");
    play(&mut sum, 100);
    assert_eq!(peak(&play(&mut sum, 100)), 0.0);
}

#[test]
fn fix_pop_reaches_every_combinator() {
    let mix = MixElements::new(Some(sine(300.0)), Some(sine(400.0)), None, 1.0);
    let mut chord = Chord::with_note(Box::new(mix), None);
    Util::fix_pop(&mut chord).unwrap();
    // Both start at zero, in opposite directions
    let dump = chord.dump_value();
    let phase = |key: &str| dump["a"][key]["get_phase"].as_f64().unwrap();
    assert!((phase("a") - std::f64::consts::PI).abs() < 1e-12);
    assert!(phase("b").abs() < 1e-12);
}

#[test]
fn min_derivative_lowers_the_derivative_energy() {
    for quality in ["major", "m7", "9", "m11"] {
        let (mut plain, mut smooth) = (chord(quality, false), chord(quality, false));
        Util::min_derivative(&mut smooth).unwrap();
        plain.set_on();
        smooth.set_on();
        let energy = |chord: &mut Chord| {
            let samples = play(chord, 88); // 2 ms
            samples
                .windows(2)
                .map(|w| (w[1] - w[0]).powi(2))
                .sum::<f64>()
        };
        assert!(energy(&mut smooth) < energy(&mut plain), "{}", quality);
    }
}

// --- Sequencer --------------------------------------------------------------

fn sequence(events: Vec<(i64, EventItem)>) -> Sequencer {
    let mut channel = Channel::new_rust(None);
    for (time, item) in events {
        let mut event = Event::new_rust(time, None).unwrap();
        event.add_event_item(item);
        channel.add_event_rust(event).unwrap();
    }
    let mut sequencer = Sequencer::new_rust(None, 44100, 0.005);
    sequencer.add_channel_rust("main".to_string(), channel, vec![]);
    sequencer
}

fn note(chord: &Chord, action: &str, duration: i64) -> EventItem {
    let chord = chord.clone();
    EventItem::Chord(AmChord::new("piano".into(), chord, action.into(), duration).unwrap())
}

fn run(sequencer: &mut Sequencer, n: usize) -> Vec<f64> {
    (0..n).map(|_| sequencer.step()[0].sample).collect()
}

#[test]
fn expired_note_fades_out_in_220_samples() {
    // 5 ms at 44100 Hz is 220.5 samples, which Python rounds to 220
    let voice = Chord::with_note(sine(440.0), None);
    let mut sequencer = sequence(vec![(0, note(&voice, "add", 30))]);
    let samples = run(&mut sequencer, 400);
    assert!(largest_jump(&samples) < 0.07);
    assert!(samples[248].abs() > 0.0);
    assert_eq!(peak(&samples[250..]), 0.0);
}

#[test]
fn retriggered_chord_is_sampled_once_per_step() {
    // The same chord must not also play as its own fading tail, which would
    // advance it at double speed
    let voice = Chord::with_note(sine(440.0), None);
    let events = vec![
        (0, note(&voice, "add", 1000)),
        (100, note(&voice, "add", 1000)),
    ];
    let samples = run(&mut sequence(events), 300);
    let mut reference = Chord::with_note(sine(440.0), None);
    reference.set_on();
    let expected = play(&mut reference, 200);
    // Skip the 2 ms crossfade from the first note
    for (a, b) in samples[100..].iter().zip(&expected).skip(88) {
        assert!((a - b).abs() < 1e-12);
    }
}

#[test]
fn channels_are_reported_in_insertion_order() {
    let mut sequencer = Sequencer::new_rust(None, 44100, 0.005);
    let names: Vec<String> = (0..20).map(|i| format!("channel {}", i)).collect();
    for name in &names {
        sequencer.add_channel_rust(name.clone(), Channel::new_rust(None), vec![]);
    }
    let outputs: Vec<String> = sequencer.step().into_iter().map(|o| o.channel).collect();
    assert_eq!(outputs, names);
}

#[test]
fn lyrics_are_delivered_at_their_time() {
    let lyric = EventItem::Lyric(AmLyric::new("la".to_string()));
    let mut sequencer = sequence(vec![(3, lyric)]);
    for time in 0..6 {
        let expected = if time == 3 { json!(["la"]) } else { json!([]) };
        assert_eq!(sequencer.sample_rust()[0]["lyrics"], expected);
    }
}

// --- Serialization ----------------------------------------------------------

#[test]
fn loads_a_dump_written_by_sono() {
    let dump = json!({
        "get_type": "Chord", "get_name": "c", "a": {
            "get_scale": 1.0, "get_lambda_dc": 2.0, "get_type": "Pluck", "get_stop": 1.5,
            "get_name": "p", "get_sample_rate": 44100, "a": {
                "get_scale": 1.0, "get_type": "MultiplyElements", "get_name": "m",
                "a": {"get_name": "s", "get_frequency": 440.0, "get_phase": 0.5,
                      "get_type": "SoundElement", "get_sample_rate": 44100, "get_scale": 0.8},
                "b": {"get_name": "e", "get_type": "ADSR", "attack": 0.1, "decay": 0.1,
                      "sustain": 0.5, "release": 0.2, "get_sample_rate": 44100}
            }
        }
    });
    let mut chord = Chord::from_dump(&dump).unwrap();
    assert_eq!(chord.get_name(), "c");
    assert_eq!(chord.dump_value(), dump);
    chord.set_on();
    assert!(peak(&play(&mut chord, 5000)) > 0.1);
}

#[test]
fn a_bare_element_becomes_a_chord() {
    let element = SoundElement::new(440.0, 44100, Some("leaf".into()), 0.0, 1.0).unwrap();
    let chord = Chord::from_dump(&element.dump_value()).unwrap();
    assert_eq!(chord.get_name(), "leaf");
}

#[test]
fn broken_dumps_are_rejected() {
    for dump in [
        json!({}),
        json!({"get_type": "Nonsense", "get_name": "x"}),
        json!({"get_type": "SoundElement", "get_name": "x"}),
        json!({"get_type": "Chord", "get_name": "x", "a": 5}),
    ] {
        assert!(element_from_dump(&dump).is_err(), "{}", dump);
    }
}

#[test]
fn instruments_round_trip() {
    let mut piano = Instrument::new_with_name("piano".to_string());
    let chords = [(4, "C", "major"), (3, "A", "m7(omit5)/G")];
    piano.make_from_chords(&chords, MixType::SUM, true).unwrap();
    let mut copy = Instrument::new_with_name("piano".to_string());
    copy.instrument_factory(&piano.dump_value(), true).unwrap();
    assert_eq!(copy.dump_value(), piano.dump_value());
    assert_eq!(copy.get_note_lst(), ["4Cmajor", "3Am7(omit5)/G"]);
    assert!(copy.instrument_factory(&piano.dump_value(), false).is_err());
}

#[test]
fn messages_reach_nested_elements_and_report_errors() {
    let leaf = SoundElement::new(440.0, 44100, Some("leaf".into()), 0.0, 1.0).unwrap();
    let sum = SumElements::new(Some(Box::new(leaf)), None, Some("sum".into()), 0.5);
    let mut chord = Chord::with_note(Box::new(sum), Some("c".into()));
    let msg = json!({"leaf": {"set_frequency": [220.0], "get_frequency": []}});
    let expected = json!({"c": {"a": {"sum": {"a": {"leaf": {"get_frequency": 220.0}}}}}});
    assert_eq!(chord.msg_value(&msg).unwrap(), expected);
    assert!(chord
        .msg_value(&json!({"leaf": {"set_frequency": [-1.0]}}))
        .is_err());
}
