//! Background analysis thread: runs YIN and publishes results to `TunerStatus`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::dsp::{NOISE_FLOOR_RMS, YIN_THRESHOLD, freq_to_midi_f, rms, yin_detect};
use crate::params::{TunerParams, TunerStatus};

/// Interval between two consecutive pitch analyses (~40 Hz).
pub const WORKER_PERIOD: Duration = Duration::from_millis(25);

/// Exponential smoothing coefficient α for the cents readout.
/// Higher = more reactive, lower = smoother.
pub const CENTS_SMOOTHING_ALPHA: f32 = 0.3;

/// Runs until `stop` is set to `true`.
pub fn worker_loop(
    stop: Arc<AtomicBool>,
    mut output: triple_buffer::Output<Vec<f32>>,
    status: Arc<TunerStatus>,
    params: Arc<TunerParams>,
    sample_rate: f32,
) {
    let mut smoothed_cents = 0.0f32;

    while !stop.load(Ordering::Relaxed) {
        thread::sleep(WORKER_PERIOD);
        let snapshot = output.read();

        if rms(snapshot) < NOISE_FLOOR_RMS {
            status.midi_note.store(i32::MIN, Ordering::Relaxed);
            smoothed_cents = 0.0;
            continue;
        }

        if let Some(freq) = yin_detect(snapshot, sample_rate, YIN_THRESHOLD) {
            let ref_hz = params.reference.value().hz();
            let midi_f = freq_to_midi_f(freq, ref_hz);
            let midi_round = midi_f.round() as i32;
            let cents = (midi_f - midi_f.round()) * 100.0;

            smoothed_cents =
                CENTS_SMOOTHING_ALPHA * cents + (1.0 - CENTS_SMOOTHING_ALPHA) * smoothed_cents;

            status.midi_note.store(midi_round, Ordering::Relaxed);
            status.cents.store(smoothed_cents, Ordering::Relaxed);
        }
    }
}
