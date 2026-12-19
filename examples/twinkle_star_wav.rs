use hound::{WavSpec, WavWriter};
/// Generate "Twinkle Twinkle Little Star" to a WAV file
///
/// This example demonstrates:
/// - Creating a simple melody using SoundElement
/// - Generating audio samples
/// - Writing to WAV file using hound
/// - Basic note sequencing with envelope
///
/// Run with: cargo run --example twinkle_star_wav
/// Output: twinkle_star.wav
use sonor::elements::SoundElement;

struct Note {
    frequency: f64,
    start_sample: usize,
    duration_samples: usize,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🎵 Generating Twinkle Twinkle Little Star 🎵\n");

    let sample_rate = 44100;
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

    // Create oscillators for each note
    let mut oscillators: Vec<SoundElement> = Vec::new();
    for note in &melody {
        let mut osc = SoundElement::new_rust(
            note.frequency,
            sample_rate as i32,
            None,
            0.0,
            0.3, // Scale to 30% to avoid clipping
        )
        .map_err(|e| {
            Box::new(std::io::Error::new(std::io::ErrorKind::Other, e))
                as Box<dyn std::error::Error>
        })?;
        osc.set_on_rust();
        oscillators.push(osc);
    }

    // Setup WAV writer
    let spec = WavSpec {
        channels: 1,
        sample_rate: sample_rate as u32,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };

    let mut writer = WavWriter::create("twinkle_star.wav", spec)?;

    println!(
        "Generating {} samples ({:.1} seconds)...",
        total_samples,
        total_samples as f64 / sample_rate as f64
    );

    // Generate audio
    for current_sample in 0..total_samples {
        let mut sample_value = 0.0f64;

        // Mix all active notes
        for (i, note) in melody.iter().enumerate() {
            if current_sample >= note.start_sample
                && current_sample < note.start_sample + note.duration_samples
            {
                // Calculate envelope (exponential decay for pluck effect)
                let note_time = (current_sample - note.start_sample) as f64 / sample_rate as f64;
                let envelope = (-3.0 * note_time).exp();

                // Get sample from oscillator and apply envelope
                let osc_sample = oscillators[i].sample_rust();
                sample_value += osc_sample * envelope;
            }
        }

        // Convert to i16 and write
        let amplitude = (sample_value * i16::MAX as f64) as i16;
        writer.write_sample(amplitude)?;

        // Progress indicator
        if current_sample % (sample_rate / 10) == 0 {
            let progress = (current_sample as f64 / total_samples as f64) * 100.0;
            print!("\rProgress: {:.0}%", progress);
            std::io::Write::flush(&mut std::io::stdout())?;
        }
    }

    writer.finalize()?;

    println!("\r✨ Successfully generated twinkle_star.wav! ✨");
    println!("\nPlay with: aplay twinkle_star.wav (Linux)");
    println!("       or: afplay twinkle_star.wav (macOS)");
    println!("       or: your favorite audio player");

    Ok(())
}
