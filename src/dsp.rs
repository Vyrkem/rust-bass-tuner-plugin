//! Pure DSP helpers: pitch detection, note conversion, ring buffer.

/// Size of the analysis window in samples.
pub const FFT_SIZE: usize = 4096;

/// YIN cumulative mean normalized difference threshold.
/// See de Cheveigné & Kawahara 2002, section 4.
pub const YIN_THRESHOLD: f32 = 0.15;

/// RMS level below which the input is considered silent.
pub const NOISE_FLOOR_RMS: f32 = 0.005;

/// MIDI note number for A4.
pub const MIDI_A4: i32 = 69;

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Fixed-size circular buffer of samples with O(1) push.
pub struct RingBuffer {
    data: Vec<f32>,
    write_pos: usize,
}

impl RingBuffer {
    pub fn new(size: usize) -> Self {
        Self {
            data: vec![0.0; size],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.data.fill(0.0);
        self.write_pos = 0;
    }

    pub fn push(&mut self, sample: f32) {
        self.data[self.write_pos] = sample;
        self.write_pos = (self.write_pos + 1) % self.data.len();
    }

    /// Copies the buffer content into `dest` in linear (time-ordered) order,
    /// oldest sample first. `dest.len()` must equal `self.len()`.
    pub fn copy_linear_into(&self, dest: &mut [f32]) {
        debug_assert_eq!(dest.len(), self.data.len());
        let n_old = self.data.len() - self.write_pos;
        dest[..n_old].copy_from_slice(&self.data[self.write_pos..]);
        dest[n_old..].copy_from_slice(&self.data[..self.write_pos]);
    }
}

/// Converts a frequency in Hz to a floating-point MIDI note number,
/// relative to the given reference (usually 440 Hz).
pub fn freq_to_midi_f(freq: f32, reference_hz: f32) -> f32 {
    12.0 * (freq / reference_hz).log2() + MIDI_A4 as f32
}

/// Returns the note name and octave for a given frequency.
pub fn freq_to_note(freq: f32, reference_hz: f32) -> (&'static str, i32) {
    let midi_round = freq_to_midi_f(freq, reference_hz).round() as i32;
    let note = NOTE_NAMES[midi_round.rem_euclid(12) as usize];
    let octave = midi_round.div_euclid(12) - 1;
    (note, octave)
}

/// Root-mean-square amplitude of a buffer.
pub fn rms(buffer: &[f32]) -> f32 {
    if buffer.is_empty() {
        return 0.0;
    }
    (buffer.iter().map(|s| s * s).sum::<f32>() / buffer.len() as f32).sqrt()
}

/// YIN monophonic pitch detection.
/// Returns the estimated fundamental frequency in Hz, or `None` if no stable
/// pitch could be found below `threshold`.
pub fn yin_detect(buffer: &[f32], sample_rate: f32, threshold: f32) -> Option<f32> {
    let tau_max = buffer.len() / 2;
    let mut diff = vec![0.0f32; tau_max];

    // Step 1: squared-difference function.
    for tau in 1..tau_max {
        let mut sum = 0.0;
        for i in 0..tau_max {
            let d = buffer[i] - buffer[i + tau];
            sum += d * d;
        }
        diff[tau] = sum;
    }

    // Step 2: cumulative mean normalized difference.
    let mut cmnd = vec![0.0f32; tau_max];
    cmnd[0] = 1.0;
    let mut running_sum = 0.0;
    for tau in 1..tau_max {
        running_sum += diff[tau];
        cmnd[tau] = if running_sum > 0.0 {
            diff[tau] * tau as f32 / running_sum
        } else {
            1.0
        };
    }

    // Step 3: absolute threshold — first local minimum below threshold.
    for tau in 2..tau_max - 1 {
        if cmnd[tau] < threshold && cmnd[tau] < cmnd[tau - 1] && cmnd[tau] < cmnd[tau + 1] {
            return Some(sample_rate / tau as f32);
        }
    }
    None
}
