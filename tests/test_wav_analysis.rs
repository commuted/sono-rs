//! WAV decoding, playback, and WAV-to-chord conversion

use sonor::io_elements::WAVFileElement;
use sonor::protocol::AudioElement;
use sonor::util::{AnalysisOptions, Util};
use std::f64::consts::PI;
use std::io::Cursor;
use std::path::PathBuf;

const RATE: u32 = 44100;

/// A temporary file that is removed when dropped
struct TempFile(PathBuf);

impl TempFile {
    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn wav_bytes(samples: &[f64], bits: u16, channels: u16, rate: u32) -> Vec<u8> {
    let spec = hound::WavSpec {
        channels,
        sample_rate: rate,
        bits_per_sample: bits,
        sample_format: hound::SampleFormat::Int,
    };
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
    let full_scale = 2f64.powi(bits as i32 - 1);
    for s in samples {
        writer
            .write_sample((s * (full_scale - 1.0)) as i32)
            .unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

fn wav_file(samples: &[f64], bits: u16, channels: u16, rate: u32) -> TempFile {
    let name = format!("sonor_test_{}.wav", rand::random::<u64>());
    let file = TempFile(std::env::temp_dir().join(name));
    std::fs::write(&file.0, wav_bytes(samples, bits, channels, rate)).unwrap();
    file
}

fn two_tones() -> Vec<f64> {
    let tone = |f: f64, i: usize| (2.0 * PI * f * i as f64 / RATE as f64).sin();
    (0..8820)
        .map(|i| 0.5 * tone(440.0, i) + 0.25 * tone(1500.0, i))
        .collect()
}

#[test]
fn all_bit_depths_are_decoded() {
    let signal = two_tones();
    for bits in [8, 16, 24, 32] {
        let file = wav_file(&signal, bits, 1, RATE);
        let (audio, rate, channels) = Util::read_wav_file(file.path()).unwrap();
        assert_eq!((rate, channels, audio.len()), (RATE, 1, signal.len()));
        let tolerance = 2.0 / 2f64.powi(bits as i32 - 1);
        for (a, b) in audio.iter().zip(&signal) {
            assert!((a - b).abs() <= tolerance, "{} bit: {} vs {}", bits, a, b);
        }
    }
}

#[test]
fn stereo_is_mixed_to_mono() {
    let file = wav_file(&[0.5, -0.5, 0.25, 0.75], 16, 2, RATE);
    let (audio, _, channels) = Util::read_wav_file(file.path()).unwrap();
    assert_eq!(channels, 2);
    assert!(audio[0].abs() < 1e-4 && (audio[1] - 0.5).abs() < 1e-4);
}

#[test]
fn playback_stops_or_loops() {
    let file = wav_file(&[0.1, 0.2, 0.3], 16, 1, RATE);
    let mut wav = WAVFileElement::new(file.path(), false, 44100, None, 1.0).unwrap();
    assert_eq!(wav.sample(), 0.0);
    wav.set_on();
    let samples: Vec<f64> = (0..5).map(|_| wav.sample()).collect();
    assert!((samples[2] - 0.3).abs() < 1e-3);
    assert_eq!(samples[3..], [0.0, 0.0]);
    assert!(wav.is_finished());

    wav.set_loop(true);
    wav.set_on();
    let samples: Vec<f64> = (0..5).map(|_| wav.sample()).collect();
    assert_eq!(samples[3..], samples[..2]);
    assert!(!wav.is_finished());
}

#[test]
fn invalid_files_are_rejected() {
    let file = TempFile(std::env::temp_dir().join(format!("{}.wav", rand::random::<u64>())));
    let open = || {
        WAVFileElement::new(file.path(), false, 44100, None, 1.0)
            .err()
            .unwrap()
    };
    assert!(open().contains("not found"));
    std::fs::write(&file.0, b"this is not a WAV file").unwrap();
    assert!(open().contains("Invalid WAV file"));
}

#[test]
fn components_match_sono() {
    // sono.Util.array_to_chord(two_tones, 44100, num_waves=4, fft_size=2048)
    let expected = [
        (452.197265625, 0.9152532699125189, -2.4048417513325293),
        (1485.791015625, 0.42342012049927286, 0.43710636808441183),
        (150.732421875, 0.00014677391021432882, -2.5407036144313655),
        (968.994140625, 2.537881252245752e-05, 1.0086234579822633),
    ];
    let options = AnalysisOptions {
        num_waves: 4,
        fft_size: 2048,
        ..AnalysisOptions::new("tones")
    };
    let (chord, metadata) = Util::array_to_chord(&two_tones(), 1, RATE, &options).unwrap();
    assert_eq!(chord.get_name(), "tones");
    let components = metadata["components"].as_array().unwrap();
    assert_eq!(components.len(), expected.len());
    for (component, (frequency, amplitude, phase)) in components.iter().zip(expected) {
        assert_eq!(component["frequency"], frequency);
        assert!((component["amplitude"].as_f64().unwrap() - amplitude).abs() < 1e-9);
        assert!((component["phase"].as_f64().unwrap() - phase).abs() < 1e-6);
    }
}

#[test]
fn all_sources_give_the_same_chord() {
    let signal = two_tones();
    let options = AnalysisOptions::new("x");
    let bytes = wav_bytes(&signal, 16, 1, RATE);
    let file = wav_file(&signal, 16, 1, RATE);
    let pcm = &bytes[bytes.len() - 2 * signal.len()..];

    let (_, a) = Util::wav_to_chord(file.path(), None, &options).unwrap();
    let (_, b) = Util::reader_to_chord(&bytes[..], &options).unwrap();
    let (_, c) = Util::bytes_to_chord(pcm, RATE, 2, 1, &options).unwrap();
    assert_eq!(a["components"], b["components"]);
    assert_eq!(a["components"], c["components"]);
}

#[test]
fn output_rate_is_never_above_the_source_rate() {
    let file = wav_file(&two_tones(), 16, 1, RATE);
    let options = AnalysisOptions::new("x");
    for (target, expected) in [(None, 44100), (Some(22050), 22050), (Some(96000), 44100)] {
        let (_, metadata) = Util::wav_to_chord(file.path(), target, &options).unwrap();
        assert_eq!(metadata["output_sample_rate"], expected);
    }
}

#[test]
fn invalid_input_is_rejected() {
    let options = AnalysisOptions::new("x");
    assert!(Util::array_to_chord(&[], 1, RATE, &options).is_err());
    assert!(Util::bytes_to_chord(&[0; 6], RATE, 3, 1, &options).is_err());
    assert!(Util::bytes_to_chord(&[0; 5], RATE, 2, 1, &options).is_err());
    assert!(Util::reader_to_chord(&b"nonsense"[..], &options).is_err());
    let none = AnalysisOptions {
        num_waves: 0,
        ..options.clone()
    };
    assert!(Util::array_to_chord(&[0.5; 999], 1, RATE, &none).is_err());
    let small = AnalysisOptions {
        fft_size: 128,
        ..options
    };
    assert!(Util::array_to_chord(&[0.5; 999], 1, RATE, &small).is_err());
}
