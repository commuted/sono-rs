#!/usr/bin/env cargo
//! Demo of new sonor features: oscillators, ADSR, LFO, filters, WAV playback
//!
//! This example demonstrates:
//! 1. New oscillator types (Sawtooth, Square, WhiteNoise)
//! 2. ADSR envelope for amplitude control
//! 3. LFO for vibrato (frequency modulation)
//! 4. Biquad filter for tone shaping
//! 5. WAV file playback
//! 6. Combining multiple features
//!
//! Run: cargo run --example new_features_demo

use sonor::elements::{MixElements, SoundElement};
use sonor::filters::BiquadFilter;
use sonor::io_elements::WAVFileElement;
use sonor::modulation::{EnvelopedElement, FrequencyModulation, ADSR, LFO};
use sonor::oscillators::{SawtoothElement, SquareElement, WhiteNoiseElement};
use sonor::protocol::AudioElement;
use std::collections::HashMap;
use std::error::Error;

/// Set a parameter of an element inside a tree, by element name.
///
/// A tree owns its elements, so they are controlled through messages.
fn send(tree: &mut dyn AudioElement, name: &str, command: &str, value: f64) {
    let commands = HashMap::from([(command.to_string(), vec![value])]);
    tree.msg(HashMap::from([(name.to_string(), commands)]));
}

fn envelope(
    source: impl AudioElement + 'static,
    (attack, decay, sustain, release): (f64, f64, f64, f64),
) -> Result<EnvelopedElement, String> {
    let env = ADSR::new(attack, decay, sustain, release, 44100, None)?;
    Ok(EnvelopedElement::new_rust(
        Box::new(source),
        Box::new(env),
        None,
    ))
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
    println!("Wrote {} samples to {}", samples.len(), filename);
    Ok(())
}

fn demo_sawtooth() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 1: Sawtooth with ADSR ===");

    // Create sawtooth oscillator
    let saw = SawtoothElement::new(220.0, 44100, None, 0.0, 1.0)?; // A3

    // Apply an envelope: 50ms attack, 100ms decay, 60% sustain, 300ms release
    let mut enveloped = envelope(saw, (0.05, 0.1, 0.6, 0.3))?;

    // Generate 2 seconds of audio
    let sample_rate = 44100;
    let duration = 2.0;
    let note_duration = 1.0; // Hold note for 1 second

    let mut samples = Vec::new();
    enveloped.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        // Release after 1 second
        if i == (note_duration * sample_rate as f64) as usize {
            enveloped.set_off();
        }
        samples.push(enveloped.sample());
    }

    write_wav("demo1_sawtooth_adsr.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_square_pwm() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 2: Square Wave with PWM ===");

    // Create square oscillator with 50% duty cycle
    let square = SquareElement::new(440.0, 44100, 0.5, Some("square".into()), 0.0, 1.0)?;

    // Apply envelope
    let mut enveloped = envelope(square, (0.01, 0.05, 0.8, 0.2))?;

    let sample_rate = 44100;
    let duration = 2.0;
    let mut samples = Vec::new();

    enveloped.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        // Modulate duty cycle over time (10% to 90%)
        let duty = 0.1 + 0.8 * (i as f64 / (duration * sample_rate as f64));
        send(&mut enveloped, "square", "set_duty_cycle", duty);

        if i == (1.5 * sample_rate as f64) as usize {
            enveloped.set_off();
        }

        samples.push(enveloped.sample());
    }

    write_wav("demo2_square_pwm.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_vibrato() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 3: Vibrato with LFO ===");

    // Create carrier oscillator
    let carrier = SoundElement::new(440.0, 44100, None, 0.0, 1.0)?;

    // Create LFO for vibrato (5 Hz, ±10 Hz depth)
    let lfo = LFO::new(5.0, 10.0, "sine", 44100, None, 0.0)?;

    // Apply frequency modulation
    let vibrato = FrequencyModulation::new_rust(Box::new(carrier), Box::new(lfo), None);

    // Add envelope
    let mut enveloped = envelope(vibrato, (0.1, 0.2, 0.7, 0.4))?;

    let sample_rate = 44100;
    let duration = 3.0;
    let mut samples = Vec::new();

    enveloped.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        if i == (2.5 * sample_rate as f64) as usize {
            enveloped.set_off();
        }
        samples.push(enveloped.sample());
    }

    write_wav("demo3_vibrato.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_filtered_sawtooth() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 4: Filtered Sawtooth ===");

    // Create sawtooth (rich harmonics)
    let saw = SawtoothElement::new(110.0, 44100, None, 0.0, 1.0)?; // A2

    // Apply lowpass filter with resonance
    let filtered = BiquadFilter::new_rust(
        Box::new(saw),
        "lowpass",
        1000.0, // 1 kHz cutoff
        5.0,    // High resonance
        0.0,
        44100,
        Some("filter".into()),
        1.0,
    )?;

    // Add envelope
    let mut enveloped = envelope(filtered, (0.02, 0.3, 0.4, 0.5))?;

    let sample_rate = 44100;
    let duration = 3.0;
    let mut samples = Vec::new();

    enveloped.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        // Sweep filter cutoff from 200 Hz to 4000 Hz
        let progress = i as f64 / (duration * sample_rate as f64);
        let cutoff = 200.0 + 3800.0 * progress;
        send(&mut enveloped, "filter", "set_cutoff", cutoff);

        if i == (2.5 * sample_rate as f64) as usize {
            enveloped.set_off();
        }

        samples.push(enveloped.sample());
    }

    write_wav("demo4_filtered_sawtooth.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_noise_percussion() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 5: Noise Percussion ===");

    // Create white noise
    let noise = WhiteNoiseElement::new(44100, None, 1.0, Some(42))?; // Reproducible

    // Apply bandpass filter (snare-like)
    let noise = Box::new(noise);
    let filtered = BiquadFilter::new_rust(noise, "bandpass", 2000.0, 2.0, 0.0, 44100, None, 1.0)?;

    // Short, punchy envelope
    let mut enveloped = envelope(filtered, (0.001, 0.05, 0.0, 0.1))?;

    let sample_rate = 44100;
    let duration = 2.0;
    let mut samples = Vec::new();

    // Create 4 hits
    let hit_times = vec![0.0, 0.5, 1.0, 1.5];
    let mut current_hit = 0;

    for i in 0..(duration * sample_rate as f64) as usize {
        let time = i as f64 / sample_rate as f64;

        // Trigger next hit
        if current_hit < hit_times.len() && time >= hit_times[current_hit] {
            enveloped.set_on();
            current_hit += 1;
        }

        samples.push(enveloped.sample());
    }

    write_wav("demo5_noise_percussion.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_complex_patch() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 6: Complex Patch ===");

    // Layer 1: Filtered sawtooth bass
    let bass = Box::new(SawtoothElement::new(55.0, 44100, None, 0.0, 1.0)?); // A1
    let bass = BiquadFilter::new_rust(bass, "lowpass", 300.0, 1.0, 0.0, 44100, None, 1.0)?;
    let bass = envelope(bass, (0.01, 0.1, 0.8, 0.3))?;
    let bass_name = bass.get_name();

    // Layer 2: Square lead with vibrato
    let lead = Box::new(SquareElement::new(440.0, 44100, 0.3, None, 0.0, 1.0)?);
    let lfo = Box::new(LFO::new(6.0, 8.0, "sine", 44100, None, 0.0)?);
    let lead = envelope(
        FrequencyModulation::new_rust(lead, lfo, None),
        (0.05, 0.2, 0.6, 0.4),
    )?;
    let lead_name = lead.get_name();

    // Mix layers
    let mut mixed = MixElements::new(Some(Box::new(bass)), Some(Box::new(lead)), None, 1.0);

    let sample_rate = 44100;
    let duration = 3.0;
    let at = |seconds: f64| (seconds * sample_rate as f64) as usize;
    let mut samples = Vec::new();

    for i in 0..at(duration) {
        // Bass from 0 to 2.5 s, lead from 0.5 to 2.7 s
        if i == 0 {
            send(&mut mixed, &bass_name, "set_on", 0.0);
        }
        if i == at(0.5) {
            send(&mut mixed, &lead_name, "set_on", 0.0);
        }
        if i == at(2.5) {
            send(&mut mixed, &bass_name, "set_off", 0.0);
        }
        if i == at(2.7) {
            send(&mut mixed, &lead_name, "set_off", 0.0);
        }
        samples.push(mixed.sample());
    }

    write_wav("demo6_complex_patch.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_wav_playback() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 7: WAV File Playback ===");

    match WAVFileElement::new("demo1_sawtooth_adsr.wav", false, 44100, None, 1.0) {
        Ok(mut wav) => {
            let sample_rate = 44100;
            let duration = 2.0;
            let mut samples = Vec::new();

            wav.set_on();

            for _ in 0..(duration * sample_rate as f64) as usize {
                let sample = wav.sample();
                if wav.is_finished() {
                    break;
                }
                samples.push(sample);
            }

            write_wav("demo7_wav_playback.wav", &samples, sample_rate)?;
            println!(
                "Played back {} samples from demo1_sawtooth_adsr.wav",
                samples.len()
            );
        }
        Err(_) => {
            println!("Skipping WAV playback demo (demo1 file not found)");
        }
    }

    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("{}", "=".repeat(60));
    println!("sonor New Features Demo");
    println!("{}", "=".repeat(60));
    println!("\nThis will generate several WAV files demonstrating:");
    println!("- New oscillators (Sawtooth, Square, WhiteNoise)");
    println!("- ADSR envelopes");
    println!("- LFO vibrato");
    println!("- Biquad filters");
    println!("- WAV file playback");
    println!("- Complex patches");

    demo_sawtooth()?;
    demo_square_pwm()?;
    demo_vibrato()?;
    demo_filtered_sawtooth()?;
    demo_noise_percussion()?;
    demo_complex_patch()?;
    demo_wav_playback()?;

    println!("\n{}", "=".repeat(60));
    println!("All demos complete! Check the generated WAV files.");
    println!("{}", "=".repeat(60));

    Ok(())
}
