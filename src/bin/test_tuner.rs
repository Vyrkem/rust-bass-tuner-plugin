use hound::WavReader;
use bass_tuner::{yin_detect, freq_to_note};
// copie yin_detect et freq_to_note ici ou les importe depuis lib.rs

fn main() {
    let mut reader = WavReader::open("test.wav").unwrap();
    let sample_rate = reader.spec().sample_rate as f32;

    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|s| s.unwrap() as f32 / 32768.0)
        .collect();

    let window_size = 4096;
    let hop = 2048;

    for i in (0..samples.len().saturating_sub(window_size)).step_by(hop) {
        let window = &samples[i..i + window_size];
        if let Some(freq) = yin_detect(window, sample_rate, 0.15) {
            let (note, octave) = freq_to_note(freq);
            let midi = 12.0 * (freq / 440.0).log2() + 69.0;
            let cents = (midi - midi.round()) * 100.0;
            println!("{:.2}s → {}{}  {:.1} cents  ({:.1} Hz)",
                i as f32 / sample_rate, note, octave, cents, freq);
        }
    }
}
