//! Convert a WAV file to a chord of sine waves using psychoacoustic analysis
//!
//! Run: cargo run --release --example wav_to_chord -- input.wav [output.wav]

use sonor::protocol::AudioElement;
use sonor::util::{AnalysisOptions, Util};
use std::collections::HashMap;
use std::error::Error;

fn peak(samples: &[f64]) -> f64 {
    samples.iter().fold(0.0, |m, s| m.max(s.abs()))
}

fn dominant_frequency(samples: &[f64], sample_rate: u32) -> f64 {
    let (frequencies, magnitudes, _) = Util::analyze_spectrum(samples, sample_rate, 8192);
    let loudest = (0..magnitudes.len()).max_by(|&a, &b| magnitudes[a].total_cmp(&magnitudes[b]));
    loudest.map_or(0.0, |i| frequencies[i])
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let input = args
        .next()
        .ok_or("usage: wav_to_chord input.wav [output.wav]")?;

    let (original, sample_rate, channels) = Util::read_wav_file(&input)?;
    println!("=== ORIGINAL WAV FILE ===");
    println!("Sample rate: {} Hz, channels: {}", sample_rate, channels);
    println!(
        "Duration: {:.2} sec",
        original.len() as f64 / sample_rate as f64
    );
    println!("Peak amplitude: {:.4}", peak(&original));

    let options = AnalysisOptions {
        num_waves: 15,
        ..AnalysisOptions::new("wav_chord")
    };
    let (mut chord, metadata) = Util::wav_to_chord(&input, None, &options)?;

    println!(
        "\n=== DETECTED COMPONENTS ({}) ===",
        metadata["num_components"]
    );
    for component in metadata["components"].as_array().into_iter().flatten() {
        println!(
            "  {:8.2} Hz, amplitude {:.4}",
            component["frequency"].as_f64().unwrap_or(0.0),
            component["amplitude"].as_f64().unwrap_or(0.0)
        );
    }

    // The default envelope decays very slowly. 5.0 means to 1/e in 200 ms.
    let decay = HashMap::from([("set_lambda_dc".to_string(), vec![5.0])]);
    chord.msg(HashMap::from([("wav_chord_pluck".to_string(), decay)]));

    chord.set_on();
    let samples: Vec<f64> = (0..3 * sample_rate).map(|_| chord.sample()).collect();
    println!("\n=== COMPARISON ===");
    println!(
        "Dominant frequency - Original: {:.2} Hz",
        dominant_frequency(&original, sample_rate)
    );
    println!(
        "Dominant frequency - Generated: {:.2} Hz",
        dominant_frequency(&samples, sample_rate)
    );

    if let Some(output) = args.next() {
        let spec = hound::WavSpec {
            channels: 1,
            sample_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let gain = 0.9 * i16::MAX as f64 / peak(&samples).max(1e-9);
        let mut writer = hound::WavWriter::create(&output, spec)?;
        for sample in &samples {
            writer.write_sample((sample * gain) as i16)?;
        }
        writer.finalize()?;
        println!("Wrote {}", output);
    }
    Ok(())
}
