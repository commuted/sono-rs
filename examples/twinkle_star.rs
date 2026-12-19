use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
/// Real-time "Twinkle Twinkle Little Star" playback using cpal
///
/// This example demonstrates:
/// - Creating a simple melody using SoundElement
/// - Real-time audio output with cpal
/// - Basic note sequencing
///
/// Requirements: libasound2-dev (Linux), CoreAudio (macOS), WASAPI (Windows)
/// Install on Linux: sudo apt-get install libasound2-dev
///
/// Run with: cargo run --example twinkle_star --features realtime-audio
use sonor::elements::SoundElement;
use std::sync::{Arc, Mutex};

struct Note {
    frequency: f64,
    start_sample: usize,
    duration_samples: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🎵 Twinkle Twinkle Little Star 🎵\n");

    // Setup audio output
    let host = cpal::default_host();
    let device = host
        .default_output_device()
        .ok_or("No output device available")?;

    let config = device.default_output_config()?;
    println!("Output device: {}", device.name()?);
    println!("Sample rate: {} Hz", config.sample_rate().0);
    println!("Channels: {}", config.channels());
    println!();

    // The notes are computed at the rate of the device, or their pitch would be off
    let sample_rate = config.sample_rate().0 as usize;
    let quarter_note = sample_rate / 2; // 0.5 seconds at 120 BPM
    let half_note = quarter_note * 2;

    // Note frequencies (octave 4)
    let c4 = 261.63;
    let d4 = 293.66;
    let e4 = 329.63;
    let f4 = 349.23;
    let g4 = 392.00;
    let a4 = 440.00;

    // Melody: C C G G | A A G - | F F E E | D D C -
    let melody = vec![
        Note {
            frequency: c4,
            start_sample: 0,
            duration_samples: quarter_note,
        }, // Twinkle
        Note {
            frequency: c4,
            start_sample: quarter_note,
            duration_samples: quarter_note,
        }, // twinkle
        Note {
            frequency: g4,
            start_sample: quarter_note * 2,
            duration_samples: quarter_note,
        }, // little
        Note {
            frequency: g4,
            start_sample: quarter_note * 3,
            duration_samples: quarter_note,
        }, // star
        Note {
            frequency: a4,
            start_sample: quarter_note * 4,
            duration_samples: quarter_note,
        }, // How
        Note {
            frequency: a4,
            start_sample: quarter_note * 5,
            duration_samples: quarter_note,
        }, // I
        Note {
            frequency: g4,
            start_sample: quarter_note * 6,
            duration_samples: half_note,
        }, // wonder
        Note {
            frequency: f4,
            start_sample: quarter_note * 8,
            duration_samples: quarter_note,
        }, // what
        Note {
            frequency: f4,
            start_sample: quarter_note * 9,
            duration_samples: quarter_note,
        }, // you
        Note {
            frequency: e4,
            start_sample: quarter_note * 10,
            duration_samples: quarter_note,
        }, // are
        Note {
            frequency: e4,
            start_sample: quarter_note * 11,
            duration_samples: quarter_note,
        },
        Note {
            frequency: d4,
            start_sample: quarter_note * 12,
            duration_samples: quarter_note,
        },
        Note {
            frequency: d4,
            start_sample: quarter_note * 13,
            duration_samples: quarter_note,
        },
        Note {
            frequency: c4,
            start_sample: quarter_note * 14,
            duration_samples: half_note,
        },
    ];

    let total_samples = quarter_note * 18;

    // Lyrics
    println!("Lyrics:");
    println!("  Twinkle twinkle little star");
    println!("  How I wonder what you are\n");

    println!("Playing...\n");

    // Extract channels before config is moved
    let channels = config.channels();

    // Shared state for audio generation
    let sample_clock = Arc::new(Mutex::new(0usize));
    let melody_arc = Arc::new(melody);

    // Create oscillators for each note
    let mut oscillators: Vec<Option<SoundElement>> = Vec::new();
    for note in melody_arc.iter() {
        let mut osc = SoundElement::new_rust(
            note.frequency,
            sample_rate as i32,
            None,
            0.0,
            0.3, // Scale to 30% to avoid clipping
        )?;
        osc.set_on_rust();
        oscillators.push(Some(osc));
    }
    let oscillators_arc = Arc::new(Mutex::new(oscillators));

    // Build output stream
    let sample_clock_clone = sample_clock.clone();
    let melody_clone = melody_arc.clone();
    let oscillators_clone = oscillators_arc.clone();

    let stream = match config.sample_format() {
        cpal::SampleFormat::F32 => {
            device.build_output_stream(
                &config.into(),
                move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    let mut clock = sample_clock_clone.lock().unwrap();
                    let mut oscs = oscillators_clone.lock().unwrap();

                    for frame in data.chunks_mut(channels as usize) {
                        let current_sample = *clock;

                        // Mix all active notes
                        let mut sample_value = 0.0f64;

                        for (i, note) in melody_clone.iter().enumerate() {
                            if current_sample >= note.start_sample
                                && current_sample < note.start_sample + note.duration_samples
                            {
                                if let Some(ref mut osc) = oscs[i] {
                                    sample_value += osc.sample_rust();
                                }
                            }
                        }

                        // Apply exponential decay envelope for pluck effect
                        let mut envelope = 1.0;
                        for note in melody_clone.iter() {
                            if current_sample >= note.start_sample
                                && current_sample < note.start_sample + note.duration_samples
                            {
                                let note_time = (current_sample - note.start_sample) as f64
                                    / sample_rate as f64;
                                envelope = (-3.0 * note_time).exp();
                                break;
                            }
                        }

                        sample_value *= envelope;

                        // Write to all channels
                        for sample in frame.iter_mut() {
                            *sample = sample_value as f32;
                        }

                        *clock += 1;

                        // Stop when done
                        if *clock >= total_samples {
                            break;
                        }
                    }
                },
                |err| eprintln!("Stream error: {}", err),
                None,
            )?
        }
        _ => return Err("Unsupported sample format".into()),
    };

    // Start playback
    stream.play()?;

    // Wait for playback to complete
    let duration_secs = total_samples as f64 / sample_rate as f64;
    println!("Duration: {:.1} seconds\n", duration_secs);

    std::thread::sleep(std::time::Duration::from_secs_f64(duration_secs + 0.5));

    println!("\n✨ Playback complete! ✨");

    Ok(())
}
