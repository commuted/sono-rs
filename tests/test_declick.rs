//! Tests for click-free note starts and restarts. The Python counterpart is
//! sono's tests/test_declick.py.

use sonor::elements::{FixedAttenuate, MultiplyElements, Pluck, SoundElement, SumElements};
use sonor::modulation::{EnvelopedElement, ADSR};
use sonor::music::{element_from_dump, Chord, MixType};
use sonor::oscillators::{SawtoothElement, SquareElement, WhiteNoiseElement};
use sonor::protocol::AudioElement;
use sonor::sequencer::{AmChord, Channel, Event, EventItem, Sequencer};
use sonor::util::Util;
use std::error::Error;
use std::f64::consts::PI;

/// Samples after which the 2 ms fade is over.
const FADE: usize = 89;

const CHORD_TYPES: [&str; 37] = [
    "5",
    "major",
    "minor",
    "dim",
    "aug",
    "sus2",
    "sus4",
    "maj7",
    "m7",
    "7",
    "6",
    "m6",
    "dim7",
    "half-dim",
    "minMaj7",
    "aug7",
    "7-5",
    "7+5",
    "add9",
    "add2",
    "add11",
    "add4",
    "6/9",
    "maj9",
    "m6/9",
    "m9",
    "9",
    "7-9",
    "7+9",
    "7#11",
    "m11",
    "11",
    "major/G",
    "m7/E",
    "9/D",
    "maj7(omit5)",
    "9(omit3)",
];

type Fix = fn(&mut Chord) -> Result<(), Box<dyn Error>>;
const FIXES: [Fix; 2] = [Util::fix_pop, Util::min_derivative];

fn oscillator(frequency: f64, phase: f64, scale: f64) -> Box<dyn AudioElement> {
    Box::new(SoundElement::new(frequency, 44100, None, phase, scale).unwrap())
}

fn sine(frequency: f64) -> Box<dyn AudioElement> {
    oscillator(frequency, 0.0, 1.0)
}

/// An element with an almost constant output of 1.
fn steady() -> Box<dyn AudioElement> {
    oscillator(0.01, PI / 2.0, 1.0)
}

fn pluck(a: Box<dyn AudioElement>) -> Pluck {
    Pluck::new(Some(a), None, 1.0, 0.03, 2.0, 44100)
}

fn sum(a: Box<dyn AudioElement>, b: Box<dyn AudioElement>) -> Box<dyn AudioElement> {
    Box::new(SumElements::new(Some(a), Some(b), None, 0.5))
}

fn chord(quality: &str, pluck: bool) -> Chord {
    let mut chord = Chord::new();
    chord.make_a_chord(4, "C", quality, pluck).unwrap();
    chord
}

fn play(element: &mut dyn AudioElement, n: usize) -> Vec<f64> {
    (0..n).map(|_| element.sample()).collect()
}

/// Largest step between consecutive samples.
fn largest_step(samples: &[f64]) -> f64 {
    samples
        .windows(2)
        .fold(0.0, |m, w| m.max((w[1] - w[0]).abs()))
}

// --- Onset ------------------------------------------------------------------

#[test]
fn notes_fade_in() {
    let mut plucked = pluck(steady());
    let mut sustained = Chord::with_note(steady(), None);
    for element in [&mut plucked as &mut dyn AudioElement, &mut sustained] {
        element.set_on();
        let samples = play(element, 200);
        assert!(samples[0] < 0.001);
        assert!(largest_step(&samples) < 0.02);
        assert!(samples[FADE] > 0.999);
    }
}

#[test]
fn chord_does_not_fade_in_elements_that_do_so_themselves() {
    let enveloped = || -> Box<dyn AudioElement> {
        let envelope = ADSR::new(0.01, 0.1, 0.5, 0.1, 44100, None).unwrap();
        Box::new(EnvelopedElement::new_rust(
            steady(),
            Box::new(envelope),
            None,
        ))
    };
    let plucked = || -> Box<dyn AudioElement> { Box::new(pluck(steady())) };
    for (mut plain, wrapped) in [(enveloped(), enveloped()), (plucked(), plucked())] {
        let mut wrapped = Chord::with_note(wrapped, None);
        plain.set_on();
        wrapped.set_on();
        assert_eq!(play(plain.as_mut(), 200), play(&mut wrapped, 200));
    }
}

#[test]
fn fade_in_follows_the_sample_rate() {
    let slow = || Box::new(SoundElement::new(0.01, 8000, None, PI / 2.0, 1.0).unwrap());
    let attenuated = FixedAttenuate::new(Some(slow()), None, 1.0);
    let plucked = Pluck::new(Some(slow()), None, 1.0, 0.03, 2.0, 8000);
    let elements: [Box<dyn AudioElement>; 2] = [Box::new(attenuated), Box::new(plucked)];
    for element in elements {
        let mut chord = Chord::with_note(element, None);
        chord.set_on();
        let samples = play(&mut chord, 17);
        assert!(samples[7] < 0.6);
        assert!(samples[16] > 0.999);
    }
}

#[test]
fn very_short_pluck_fades_in_and_out() {
    let mut pluck = Pluck::new(Some(steady()), None, 1.0, 0.03, 0.001, 44100);
    pluck.set_on();
    let samples = play(&mut pluck, 60);
    assert!(samples[0] < 0.01);
    assert!(samples.iter().any(|s| *s > 0.4));
    assert!(largest_step(&samples) < 0.1);
    assert_eq!(samples[59], 0.0);
}

#[test]
fn discontinuous_waveforms_start_at_zero() {
    let elements: [Box<dyn AudioElement>; 3] = [
        Box::new(SquareElement::new(110.0, 44100, 0.5, None, 0.0, 1.0).unwrap()),
        Box::new(SawtoothElement::new(110.0, 44100, None, 0.0, 1.0).unwrap()),
        Box::new(WhiteNoiseElement::new(44100, None, 1.0, Some(1)).unwrap()),
    ];
    for element in elements {
        let mut chord = Chord::with_note(element, None);
        chord.set_on();
        assert!(chord.sample().abs() < 0.001);
    }
}

// --- Restart ----------------------------------------------------------------

/// Restarting must continue from the current output, at any moment.
fn check_restart(element: &mut dyn AudioElement, with_pluck: bool) {
    for played in (2000..2400).step_by(10) {
        element.set_off();
        element.set_on();
        let mut samples = play(element, played);
        let limit = 1.5 * largest_step(&samples);
        if with_pluck {
            samples.push(element.sample_pluck());
        } else {
            element.set_on();
        }
        samples.extend(play(element, 500));
        assert!(largest_step(&samples) < limit, "after {} samples", played);
        assert!(samples.iter().all(|s| s.abs() <= 1.0));
    }
}

#[test]
fn restarted_notes_crossfade() {
    check_restart(&mut chord("major", true), false);
    check_restart(&mut chord("major", true), true);
    check_restart(&mut chord("major", false), false);
    check_restart(&mut pluck(sine(220.0)), false);
    let plucks = sum(Box::new(pluck(sine(220.0))), Box::new(pluck(sine(330.0))));
    let mut plucks = Chord::with_note(plucks, None);
    check_restart(&mut plucks, false);
    check_restart(&mut plucks, true);
}

#[test]
fn restart_within_the_crossfade_is_continuous() {
    let mut chord = chord("major", true);
    chord.set_on();
    let mut samples = play(&mut chord, 3000);
    for _ in 0..5 {
        chord.set_on();
        samples.extend(play(&mut chord, 20));
    }
    samples.extend(play(&mut chord, 500));
    assert!(largest_step(&samples) < 0.1);
}

#[test]
fn restart_during_envelope_release_is_continuous() {
    let envelope = ADSR::new(0.01, 0.1, 0.8, 0.5, 44100, None).unwrap();
    let element = EnvelopedElement::new_rust(sine(220.0), Box::new(envelope), None);
    let mut chord = Chord::with_note(Box::new(element), None);
    chord.set_on();
    play(&mut chord, 10000);
    chord.set_off();
    let mut samples = play(&mut chord, 1050);
    chord.set_on();
    samples.extend(play(&mut chord, 1000));
    assert!(largest_step(&samples) < 0.05);
}

#[test]
fn restart_plays_the_same_note_again() {
    let mut chord = chord("m7", true);
    chord.set_on();
    let first = play(&mut chord, 1000);
    chord.set_on();
    let second = play(&mut chord, 1000);
    assert_eq!(first[FADE..], second[FADE..]);
}

#[test]
fn set_off_gives_a_clean_start() {
    for pluck in [true, false] {
        let mut chord = chord("major", pluck);
        chord.set_on();
        let first = play(&mut chord, 1000);
        chord.set_off();
        chord.set_on();
        assert_eq!(first, play(&mut chord, 1000));
    }
}

// --- Sequencer --------------------------------------------------------------

/// Play one chord with the given (time, action, duration) events.
fn sequence(chord: &Chord, events: &[(i64, &str, i64)]) -> Vec<f64> {
    let mut channel = Channel::new_rust(None);
    for &(time, action, duration) in events {
        let chord = AmChord::new("i".into(), chord.clone(), action.into(), duration).unwrap();
        let mut event = Event::new_rust(time, None).unwrap();
        event.add_event_item(EventItem::Chord(chord));
        channel.add_event_rust(event).unwrap();
    }
    let mut sequencer = Sequencer::new_rust(None, 44100, 0.005);
    sequencer.add_channel_rust("main".to_string(), channel, vec![]);
    (0..3000).map(|_| sequencer.step()[0].sample).collect()
}

#[test]
fn sequencer_retriggers_without_a_step() {
    for pluck in [true, false] {
        for action in ["add", "add_pluck", "pluck"] {
            for time in [1003, 1050, 1111] {
                let events = [(0, "add_pluck", 2000), (time, action, 1500)];
                let samples = sequence(&chord("major", pluck), &events);
                assert!(largest_step(&samples) < 0.08, "{} at {}", action, time);
            }
        }
    }
}

#[test]
fn chord_taken_back_while_fading_out_is_continuous() {
    for time in (1010..1200).step_by(20) {
        let events = [(0, "add", 1000), (time, "add", 1500)];
        let samples = sequence(&chord("major", true), &events);
        assert!(largest_step(&samples) < 0.08, "at {}", time);
    }
}

#[test]
fn chord_reused_after_it_ended_starts_from_silence() {
    for pluck in [true, false] {
        let events = [(0, "add", 1000), (2000, "add", 900)];
        let samples = sequence(&chord("major", pluck), &events);
        assert_eq!(samples[1999], 0.0);
        assert_eq!(samples[..900], samples[2000..2900]);
    }
}

#[test]
fn plucking_outputs_every_sample() {
    assert_eq!(
        sequence(&chord("major", true), &[(0, "add", 2000)]),
        sequence(&chord("major", true), &[(0, "add_pluck", 2000)])
    );
}

// --- Phase alignment --------------------------------------------------------

/// First samples of the chord's element, without any fade-in.
fn raw_onset(chord: &Chord, n: usize) -> Vec<f64> {
    let mut element = element_from_dump(&chord.dump_value()["a"]).unwrap();
    element.set_on();
    play(element.as_mut(), n)
}

#[test]
fn all_chord_types_start_at_zero_with_zero_slope() {
    for fix in FIXES {
        for quality in CHORD_TYPES {
            for (octave, root) in [(4, "C"), (3, "F#"), (5, "A")] {
                let mut chord = Chord::new();
                chord.make_a_chord(octave, root, quality, false).unwrap();
                let unfixed = raw_onset(&chord, 2);
                fix(&mut chord).unwrap();
                let fixed = raw_onset(&chord, 2);
                let case = format!("{}{}{}", octave, root, quality);
                assert!(fixed[0].abs() < 1e-9, "{}: {}", case, fixed[0]);
                // What is left is curvature, not slope
                assert!(fixed[1].abs() < 0.2 * unfixed[1].abs(), "{}", case);
            }
        }
    }
}

#[test]
fn mixed_chords_start_at_zero() {
    for fix in FIXES {
        for quality in CHORD_TYPES {
            let mut chord = Chord::new();
            chord
                .make_a_chord_with(4, "C", quality, MixType::MIX, false)
                .unwrap();
            let unfixed = raw_onset(&chord, 2);
            fix(&mut chord).unwrap();
            let fixed = raw_onset(&chord, 2);
            assert!(fixed[0].abs() < 1e-9, "{}", quality);
            assert!(fixed[1].abs() < unfixed[1].abs(), "{}", quality);
        }
    }
}

#[test]
fn levels_in_the_tree_count() {
    for fix in FIXES {
        let pair = sum(oscillator(200.0, 0.0, 0.7), sine(310.0));
        let quiet = Box::new(FixedAttenuate::new(Some(pair), None, 0.6));
        let mut chord = Chord::with_note(sum(quiet, oscillator(450.0, 0.0, 0.25)), None);
        fix(&mut chord).unwrap();
        let samples = raw_onset(&chord, 2);
        assert!(samples[0].abs() < 1e-9 && samples[1].abs() < 0.002);
    }
}

#[test]
fn unbalanced_oscillators_start_at_zero_with_minimal_slope() {
    let slope = (2.0 * PI * 440.0 / 44100.0).sin();
    for fix in FIXES {
        let single = oscillator(440.0, 1.0, 1.0);
        let dominant = sum(sine(440.0), oscillator(440.0, 0.0, 0.25));
        for (element, expected) in [(single, slope), (dominant, 0.5 * 0.75 * slope)] {
            let mut chord = Chord::with_note(element, None);
            fix(&mut chord).unwrap();
            let samples = raw_onset(&chord, 2);
            assert!(samples[0].abs() < 1e-12);
            assert!((samples[1].abs() - expected).abs() < 1e-9);
        }
    }
}

#[test]
fn product_starts_at_zero() {
    for fix in FIXES {
        let voices = element_from_dump(&chord("maj7", false).dump_value()["a"]).unwrap();
        let carrier = oscillator(440.0, 1.0, 1.0);
        let product = MultiplyElements::new(Some(carrier), Some(voices), None, 1.0);
        let mut chord = Chord::with_note(Box::new(product), None);
        fix(&mut chord).unwrap();
        let samples = raw_onset(&chord, 2);
        assert!(samples[0].abs() < 1e-12 && samples[1].abs() < 1e-3);
    }
}

#[test]
fn min_derivative_is_at_least_as_smooth_as_fix_pop() {
    let energy = |quality, fix: Fix| {
        let mut chord = chord(quality, false);
        fix(&mut chord).unwrap();
        let samples = raw_onset(&chord, FADE);
        let steps = samples.windows(2).map(|w| (w[1] - w[0]).powi(2));
        steps.sum::<f64>()
    };
    for quality in CHORD_TYPES {
        let (smooth, plain) = (energy(quality, FIXES[1]), energy(quality, FIXES[0]));
        assert!(
            smooth <= 1.02 * plain,
            "{}: {} > {}",
            quality,
            smooth,
            plain
        );
    }
}

#[test]
fn chords_without_oscillators_are_left_alone() {
    for fix in FIXES {
        let noise = WhiteNoiseElement::new(44100, None, 1.0, Some(1)).unwrap();
        fix(&mut Chord::new()).unwrap();
        fix(&mut Chord::with_note(Box::new(noise), None)).unwrap();
    }
}
