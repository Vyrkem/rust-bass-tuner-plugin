use bass_tuner::{freq_to_note, yin_detect};
use hound::WavReader;
use std::env;
use std::process::exit;

const REFERENCE_HZ: f32 = 440.0;
const YIN_THRESHOLD: f32 = 0.15;
const WINDOW_SIZE: usize = 4096;
const HOP: usize = 2048;

fn main() {
    let path = env::args().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: test_tuner <file.wav>");
        exit(1);
    });

    let mut reader = match WavReader::open(&path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("Failed to open {path}: {e}");
            exit(1);
        }
    };

    let spec = reader.spec();
    let sample_rate = spec.sample_rate as f32;
    let channels = spec.channels as usize;

    // Keep only channel 0 if the file is stereo.
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .enumerate()
        .filter_map(|(i, s)| (i % channels == 0).then(|| s.ok().map(|v| v as f32 / 32768.0)))
        .flatten()
        .collect();

    for i in (0..samples.len().saturating_sub(WINDOW_SIZE)).step_by(HOP) {
        let window = &samples[i..i + WINDOW_SIZE];
        if let Some(freq) = yin_detect(window, sample_rate, YIN_THRESHOLD) {
            let (note, octave) = freq_to_note(freq, REFERENCE_HZ);
            let midi: f32 = 12.0 * (freq / REFERENCE_HZ).log2() + 69.0;
            let cents = (midi - midi.round()) * 100.0;
            println!(
                "{:.2}s → {}{}  {:+.1} cents  ({:.1} Hz)",
                i as f32 / sample_rate,
                note,
                octave,
                cents,
                freq,
            );
        }
    }
}
