//! Bass Tuner — a chromatic tuner plugin (CLAP + VST3).
//!
//! Architecture: audio thread copies samples into a ring buffer and
//! periodically publishes a snapshot into a lock-free `triple_buffer`.
//! A background worker thread reads the snapshots, runs YIN pitch detection,
//! and updates atomic status values that the egui editor reads back.

mod dsp;
mod params;
mod ui;
mod worker;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use nih_plug::prelude::*;
use triple_buffer::triple_buffer;

use crate::dsp::{FFT_SIZE, RingBuffer};
use crate::params::{TunerParams, TunerStatus};

pub use crate::dsp::{freq_to_note, yin_detect};

/// Divisor for the analysis hop: analysis runs every `FFT_SIZE / N` samples.
const ANALYSIS_HOP_DIVISOR: usize = 4;

struct Tuner {
    params: Arc<TunerParams>,
    status: Arc<TunerStatus>,
    sample_rate: f32,
    ring: RingBuffer,
    samples_since_snapshot: usize,

    /// Audio thread → worker thread channel (lock-free, allocation-free).
    snapshot_tx: Option<triple_buffer::Input<Vec<f32>>>,

    /// Worker thread lifecycle.
    worker_stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Default for Tuner {
    fn default() -> Self {
        Self {
            params: Arc::new(TunerParams::default()),
            status: Arc::new(TunerStatus::new()),
            sample_rate: 44100.0,
            ring: RingBuffer::new(FFT_SIZE),
            samples_since_snapshot: 0,
            snapshot_tx: None,
            worker_stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }
}

impl Tuner {
    /// Signals the worker to stop and joins it. Idempotent.
    fn stop_worker(&mut self) {
        self.worker_stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.worker.take() {
            let _ = h.join();
        }
        self.snapshot_tx = None;
    }
}

impl Drop for Tuner {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

impl Plugin for Tuner {
    const NAME: &'static str = "Bass Tuner";
    const VENDOR: &'static str = "Cedric";
    const URL: &'static str = "";
    const EMAIL: &'static str = "";
    const VERSION: &'static str = "0.1.0";

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: NonZeroU32::new(1),
        main_output_channels: NonZeroU32::new(1),
        ..AudioIOLayout::const_default()
    }];

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn editor(&mut self, _async_executor: AsyncExecutor<Self>) -> Option<Box<dyn Editor>> {
        ui::create_editor(self.params.clone(), self.status.clone())
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        self.ring.reset();
        self.samples_since_snapshot = 0;

        // Restart the worker thread with the new configuration.
        self.stop_worker();

        let (input, output) = triple_buffer(&vec![0.0f32; FFT_SIZE]);
        self.snapshot_tx = Some(input);

        let stop = Arc::new(AtomicBool::new(false));
        self.worker_stop = stop.clone();

        let status = self.status.clone();
        let params = self.params.clone();
        let sample_rate = self.sample_rate;

        self.worker = Some(thread::spawn(move || {
            worker::worker_loop(stop, output, status, params, sample_rate);
        }));

        true
    }

    fn deactivate(&mut self) {
        self.stop_worker();
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        _context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        // Feed the ring buffer, one sample at a time.
        for channel_samples in buffer.iter_samples() {
            let sample = channel_samples.into_iter().next().copied().unwrap_or(0.0);
            self.ring.push(sample);
            self.samples_since_snapshot += 1;
        }

        // Every FFT_SIZE / ANALYSIS_HOP_DIVISOR samples, publish a snapshot to the worker.
        let snapshot_hop = FFT_SIZE / ANALYSIS_HOP_DIVISOR;
        if self.samples_since_snapshot >= snapshot_hop {
            self.samples_since_snapshot = 0;
            if let Some(tx) = self.snapshot_tx.as_mut() {
                self.ring.copy_linear_into(tx.input_buffer_mut());
                tx.publish();
            }
        }

        ProcessStatus::Normal
    }
}

impl ClapPlugin for Tuner {
    const CLAP_ID: &'static str = "com.cedric.bass-tuner";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A simple bass tuner");
    const CLAP_MANUAL_URL: Option<&'static str> = None;
    const CLAP_SUPPORT_URL: Option<&'static str> = None;
    const CLAP_FEATURES: &'static [ClapFeature] = &[
        ClapFeature::AudioEffect,
        ClapFeature::Analyzer,
        ClapFeature::Mono,
        ClapFeature::Utility,
    ];
}

impl Vst3Plugin for Tuner {
    const VST3_CLASS_ID: [u8; 16] = *b"CedricBassTuner!";
    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Analyzer, Vst3SubCategory::Tools];
}

nih_export_clap!(Tuner);
nih_export_vst3!(Tuner);
