#!/usr/bin/env cargo
//! Test: Verify that Util.fix_pop() prevents onset pops/clicks
//!
//! Generates two versions of the same chord:
//! 1. Without fix_pop - phases aligned, causes pop
//! 2. With fix_pop - phases spread, no pop
//!
//! Chord and Pluck fade in and so start smoothly on their own. To show what
//! fix_pop does by itself, the chord's element is played directly here, without
//! either.
//!
//! Measures and compares:
//! - Initial amplitude (should be near zero)
//! - Initial derivative (rate of change, should be minimized)
//! - Audible difference in WAV files

use sonor::music::{element_from_dump, Chord};
use sonor::protocol::AudioElement;
use sonor::util::Util;
use std::error::Error;

#[derive(Debug)]
struct OnsetMetrics {
    initial_amplitude: f64,
    initial_derivative: f64,
    max_derivative: f64,
}

fn measure_onset_characteristics(samples: &[f64], sample_rate: u32) -> Option<OnsetMetrics> {
    if samples.len() < 10 {
        return None;
    }

    // Initial amplitude (first sample)
    let initial_amplitude = samples[0].abs();

    // Initial derivative (difference between first two samples)
    let initial_derivative = (samples[1] - samples[0]).abs() * sample_rate as f64;

    // Maximum derivative in first 100 samples
    let max_derivative = samples
        .windows(2)
        .take(100)
        .map(|w| (w[1] - w[0]).abs() * sample_rate as f64)
        .fold(0.0f64, f64::max);

    Some(OnsetMetrics {
        initial_amplitude,
        initial_derivative,
        max_derivative,
    })
}

/// The element of a chord, switched on.
fn bare_element(chord: &Chord) -> Result<Box<dyn AudioElement>, Box<dyn Error>> {
    let mut element = element_from_dump(&chord.dump_value()["a"])?;
    element.set_on();
    Ok(element)
}

fn create_chord_without_fix() -> Result<Box<dyn AudioElement>, Box<dyn Error>> {
    let mut chord = Chord::new();
    chord.make_a_chord(4, "C", "major", false)?;
    // Do NOT call fix_pop
    bare_element(&chord)
}

fn create_chord_with_fix() -> Result<Box<dyn AudioElement>, Box<dyn Error>> {
    let mut chord = Chord::new();
    chord.make_a_chord(4, "C", "major", false)?;
    Util::fix_pop(&mut chord)?; // Apply fix
    bare_element(&chord)
}

fn generate_samples(chord: &mut dyn AudioElement, num_samples: usize) -> Vec<f64> {
    (0..num_samples).map(|_| chord.sample()).collect()
}

fn write_wav(filename: &str, samples: &[f64], sample_rate: u32) -> Result<(), Box<dyn Error>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer = hound::WavWriter::create(filename, spec)?;

    for &sample in samples {
        let clamped = sample.max(-1.0).min(1.0);
        let amplitude = (clamped * i16::MAX as f64) as i16;
        writer.write_sample(amplitude)?;
    }

    writer.finalize()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("{}", "=".repeat(60));
    println!("Testing Util.fix_pop() Effectiveness");
    println!("{}", "=".repeat(60));
    println!();

    let sample_rate = 44100;
    let duration = 1.0; // 1 second
    let num_samples = (sample_rate as f64 * duration) as usize;

    // Test 1: Without fix_pop
    println!("1. Generating chord WITHOUT fix_pop...");
    let mut chord_no_fix = create_chord_without_fix()?;
    let samples_no_fix = generate_samples(chord_no_fix.as_mut(), num_samples);
    let metrics_no_fix = measure_onset_characteristics(&samples_no_fix, sample_rate)
        .ok_or("Failed to measure onset characteristics")?;

    println!(
        "   Initial amplitude: {:.6}",
        metrics_no_fix.initial_amplitude
    );
    println!(
        "   Initial derivative: {:.2}",
        metrics_no_fix.initial_derivative
    );
    println!(
        "   Max derivative (first 100 samples): {:.2}",
        metrics_no_fix.max_derivative
    );
    println!();

    // Test 2: With fix_pop
    println!("2. Generating chord WITH fix_pop...");
    let mut chord_with_fix = create_chord_with_fix()?;
    let samples_with_fix = generate_samples(chord_with_fix.as_mut(), num_samples);
    let metrics_with_fix = measure_onset_characteristics(&samples_with_fix, sample_rate)
        .ok_or("Failed to measure onset characteristics")?;

    println!(
        "   Initial amplitude: {:.6}",
        metrics_with_fix.initial_amplitude
    );
    println!(
        "   Initial derivative: {:.2}",
        metrics_with_fix.initial_derivative
    );
    println!(
        "   Max derivative (first 100 samples): {:.2}",
        metrics_with_fix.max_derivative
    );
    println!();

    // Calculate improvements
    println!("3. Improvement Analysis:");
    println!();

    let deriv_improvement = (1.0
        - metrics_with_fix.initial_derivative
            / metrics_no_fix.initial_derivative.max(1e-10))
        * 100.0;
    let max_deriv_improvement = (1.0
        - metrics_with_fix.max_derivative / metrics_no_fix.max_derivative.max(1e-10))
        * 100.0;

    println!(
        "   Initial derivative reduction: {:.1}%",
        deriv_improvement
    );
    println!(
        "   Max derivative reduction: {:.1}%",
        max_deriv_improvement
    );
    println!();

    // Write WAV files for audible comparison
    println!("4. Writing WAV files for audible comparison...");
    write_wav("test_no_fix_pop.wav", &samples_no_fix, sample_rate)?;
    write_wav("test_with_fix_pop.wav", &samples_with_fix, sample_rate)?;
    println!("   - test_no_fix_pop.wav (should have audible click)");
    println!("   - test_with_fix_pop.wav (should be smooth)");
    println!();

    // Verdict
    println!("{}", "=".repeat(60));
    println!("VERDICT:");
    println!("{}", "=".repeat(60));

    if metrics_with_fix.initial_amplitude < 1e-9 {
        println!("✓ Starts at zero");
    } else {
        println!("✗ Does not start at zero");
    }

    if metrics_with_fix.initial_derivative < metrics_no_fix.initial_derivative * 0.5 {
        println!("✓ Initial derivative significantly reduced");
    } else {
        println!("✗ Initial derivative not significantly reduced");
    }

    if metrics_with_fix.max_derivative < metrics_no_fix.max_derivative * 0.8 {
        println!("✓ Maximum derivative reduced");
    } else {
        println!("✗ Maximum derivative not significantly reduced");
    }

    println!();
    println!("Listen to the WAV files to hear the difference:");
    println!("- test_no_fix_pop.wav should have a noticeable click at start");
    println!("- test_with_fix_pop.wav should start smoothly without click");
    println!();

    Ok(())
}
