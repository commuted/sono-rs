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

use sonor::elements::{EnvelopedElement, MixElements};
use sonor::filters::BiquadFilter;
use sonor::io_elements::WAVFileElement;
use sonor::modulation::{FrequencyModulation, LFO, ADSR};
use sonor::oscillators::{SawtoothElement, SquareElement, WhiteNoiseElement};
use sonor::protocol::AudioElement;
use std::error::Error;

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
    let saw = SawtoothElement::new(220.0, 44100); // A3

    // Create ADSR envelope
    let env = ADSR::new(
        0.05, // 50ms attack
        0.1,  // 100ms decay
        0.6,  // 60% sustain level
        0.3,  // 300ms release
        44100,
    );

    // Combine oscillator with envelope
    let mut enveloped = EnvelopedElement::new(Box::new(saw), Box::new(env));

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
    let mut square = SquareElement::new(440.0, 0.5, 44100);

    // Apply envelope
    let env = ADSR::new(0.01, 0.05, 0.8, 0.2, 44100);
    let mut enveloped = EnvelopedElement::new(Box::new(square.clone()), Box::new(env));

    let sample_rate = 44100;
    let duration = 2.0;
    let mut samples = Vec::new();

    enveloped.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        // Modulate duty cycle over time (10% to 90%)
        let duty = 0.1 + 0.8 * (i as f64 / (duration * sample_rate as f64));
        square.set_duty_cycle(duty);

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
    let carrier = sonor::elements::SoundElement::new(440.0, 0.0, 44100, 1.0);

    // Create LFO for vibrato (5 Hz, ±10 Hz depth)
    let lfo = LFO::new(5.0, 10.0, "sine", 44100)?;

    // Apply frequency modulation
    let vibrato = FrequencyModulation::new(Box::new(carrier), Box::new(lfo));

    // Add envelope
    let env = ADSR::new(0.1, 0.2, 0.7, 0.4, 44100);
    let mut enveloped = EnvelopedElement::new(Box::new(vibrato), Box::new(env));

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
    let saw = SawtoothElement::new(110.0, 44100); // A2

    // Apply lowpass filter with resonance
    let mut filtered = BiquadFilter::new(
        Box::new(saw),
        "lowpass",
        1000.0, // 1 kHz cutoff
        5.0,    // High resonance
        44100,
    )?;

    // Add envelope
    let env = ADSR::new(0.02, 0.3, 0.4, 0.5, 44100);
    let mut enveloped = EnvelopedElement::new(Box::new(filtered.clone()), Box::new(env));

    let sample_rate = 44100;
    let duration = 3.0;
    let mut samples = Vec::new();

    enveloped.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        // Sweep filter cutoff from 200 Hz to 4000 Hz
        let progress = i as f64 / (duration * sample_rate as f64);
        let cutoff = 200.0 + 3800.0 * progress;
        filtered.set_cutoff(cutoff)?;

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
    let noise = WhiteNoiseElement::new(Some(42)); // Reproducible

    // Apply bandpass filter (snare-like)
    let filtered = BiquadFilter::new(Box::new(noise), "bandpass", 2000.0, 2.0, 44100)?;

    // Short, punchy envelope
    let env = ADSR::new(0.001, 0.05, 0.0, 0.1, 44100);
    let mut enveloped = EnvelopedElement::new(Box::new(filtered), Box::new(env));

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
    let bass = SawtoothElement::new(55.0, 44100); // A1
    let bass_filter = BiquadFilter::new(Box::new(bass), "lowpass", 300.0, 1.0, 44100)?;
    let bass_env = ADSR::new(0.01, 0.1, 0.8, 0.3, 44100);
    let mut bass_final = EnvelopedElement::new(Box::new(bass_filter), Box::new(bass_env));

    // Layer 2: Square lead with vibrato
    let lead = SquareElement::new(440.0, 0.3, 44100);
    let lead_lfo = LFO::new(6.0, 8.0, "sine", 44100)?;
    let lead_vibrato = FrequencyModulation::new(Box::new(lead), Box::new(lead_lfo));
    let lead_env = ADSR::new(0.05, 0.2, 0.6, 0.4, 44100);
    let mut lead_final = EnvelopedElement::new(Box::new(lead_vibrato), Box::new(lead_env));

    // Mix layers
    let mut mixed = MixElements::new(Box::new(bass_final.clone()), Box::new(lead_final.clone()));

    let sample_rate = 44100;
    let duration = 3.0;
    let mut samples = Vec::new();

    // Start bass
    bass_final.set_on();

    for i in 0..(duration * sample_rate as f64) as usize {
        let time = i as f64 / sample_rate as f64;

        // Start lead at 0.5s
        if i == (0.5 * sample_rate as f64) as usize {
            lead_final.set_on();
        }

        // Release bass at 2.5s
        if i == (2.5 * sample_rate as f64) as usize {
            bass_final.set_off();
        }

        // Release lead at 2.7s
        if i == (2.7 * sample_rate as f64) as usize {
            lead_final.set_off();
        }

        samples.push(mixed.sample());
    }

    write_wav("demo6_complex_patch.wav", &samples, sample_rate)?;
    Ok(())
}

fn demo_wav_playback() -> Result<(), Box<dyn Error>> {
    println!("\n=== Demo 7: WAV File Playback ===");

    match WAVFileElement::new("demo1_sawtooth_adsr.wav", false) {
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
