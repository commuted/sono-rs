#!/usr/bin/env cargo
//! Chord Progression Demo
//!
//! This example demonstrates how to use the sonor library to create a chord
//! progression and write it out to a WAV file.
//!
//! The progression is I-V-vi-IV in C major (C - G - Am - F), a classic pop
//! chord progression used in countless songs.
//!
//! Usage:
//!     cargo run --example chord_progression [output_file]
//!
//!     output_file: Optional path for the output WAV file (default: progression.wav)

use sonor::music::Chord;
use sonor::protocol::AudioElement;
use sonor::util::Util;
use std::env;
use std::error::Error;

fn create_chord_progression() -> Result<Vec<Chord>, Box<dyn Error>> {
    // Define the chord progression: C - G - Am - F
    // Each tuple is (octave, root_note, chord_type)
    let progression = vec![
        (4, "C", "major"),  // I   - C major
        (4, "G", "major"),  // V   - G major
        (4, "A", "minor"),  // vi  - A minor
        (4, "F", "major"),  // IV  - F major
    ];

    let mut chords = Vec::new();

    for (octave, root, quality) in progression {
        let mut chord = Chord::new();
        chord.make_a_chord(octave, root, quality, true)?; // pluck=true
        
        // Fix pop by spreading phases and adjusting for zero start
        Util::fix_pop(&mut chord)?;
        
        chords.push(chord);
    }

    Ok(chords)
}

fn generate_samples(
    chords: &mut [Chord],
    sample_rate: u32,
    chord_duration_sec: f64,
) -> Vec<f64> {
    let samples_per_chord = (sample_rate as f64 * chord_duration_sec) as usize;
    let mut all_samples = Vec::new();

    for chord in chords.iter_mut() {
        // Activate the chord (triggers the pluck)
        chord.set_on();

        // Generate samples for this chord
        for _ in 0..samples_per_chord {
            let sample = chord.sample();
            all_samples.push(sample);
        }

        // Deactivate chord
        chord.set_off();
    }

    all_samples
}

fn normalize_samples(samples: &[f64]) -> Vec<f64> {
    if samples.is_empty() {
        return samples.to_vec();
    }

    let max_val = samples
        .iter()
        .map(|s| s.abs())
        .fold(0.0f64, f64::max);

    if max_val == 0.0 {
        return samples.to_vec();
    }

    // Leave some headroom (normalize to 90% of max)
    let scale = 0.9 / max_val;
    samples.iter().map(|s| s * scale).collect()
}

fn write_wav(
    filename: &str,
    samples: &[f64],
    sample_rate: u32,
) -> Result<(), Box<dyn Error>> {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer = hound::WavWriter::create(filename, spec)?;

    // Convert float samples to 16-bit integers
    for &sample in samples {
        let amplitude = (sample * i16::MAX as f64) as i16;
        writer.write_sample(amplitude)?;
    }

    writer.finalize()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    // Configuration
    let sample_rate = 44100;
    let chord_duration = 1.5; // seconds per chord
    let args: Vec<String> = env::args().collect();
    let output_file = if args.len() > 1 {
        &args[1]
    } else {
        "progression.wav"
    };

    println!("Chord Progression Demo");
    println!("{}", "=".repeat(40));
    println!("Sample rate: {} Hz", sample_rate);
    println!("Chord duration: {} seconds", chord_duration);
    println!("Output file: {}", output_file);
    println!();

    // Create the chord progression
    println!("Creating chord progression (C - G - Am - F)...");
    let mut chords = create_chord_progression()?;

    // Generate audio samples
    println!("Generating audio samples...");
    let samples = generate_samples(&mut chords, sample_rate, chord_duration);
    println!(
        "  Generated {} samples ({:.1} seconds)",
        samples.len(),
        samples.len() as f64 / sample_rate as f64
    );

    // Normalize
    println!("Normalizing audio...");
    let samples = normalize_samples(&samples);

    // Write WAV file
    println!("Writing WAV file: {}", output_file);
    write_wav(output_file, &samples, sample_rate)?;

    println!();
    println!("Done! Play the file with: aplay {}", output_file);
    println!("Or open it in any audio player.");

    Ok(())
}
