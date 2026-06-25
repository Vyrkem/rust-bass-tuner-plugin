use atomic_float::AtomicF32;
use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui, EguiState};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;
use triple_buffer::triple_buffer;

const FFT_SIZE: usize = 4096;
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// État partagé entre le thread audio et l'UI.
/// `midi_note == i32::MIN` signifie "pas de note détectée".
#[derive(Default)]
struct TunerStatus {
    midi_note: AtomicI32,
    cents: AtomicF32,
}


struct Tuner {
    params: Arc<TunerParams>,
    status: Arc<TunerStatus>,
    sample_rate: f32,
    buffer: Vec<f32>,
    write_pos: usize,
    samples_since_snapshot: usize,

    // Producteur : audio thread écrit ici
    snapshot_tx: Option<triple_buffer::Input<Vec<f32>>>,

    // Worker thread
    worker_stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<()>>,
}

impl Default for Tuner {
    fn default() -> Self {
        let status = Arc::new(TunerStatus::default());
        status.midi_note.store(i32::MIN, Ordering::Relaxed);
        Self {
            params: Arc::new(TunerParams::default()),
            status,
            sample_rate: 44100.0,
            buffer: vec![0.0; FFT_SIZE],
            write_pos: 0,
            samples_since_snapshot: 0,
            snapshot_tx: None,
            worker_stop: Arc::new(AtomicBool::new(false)),
            worker: None,
        }
    }
}

impl Tuner {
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

#[derive(Params)]
struct TunerParams {
    #[persist = "editor-state"]
    editor_state: Arc<EguiState>,
}

impl Default for TunerParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(420, 220),
        }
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
        let status = self.status.clone();
        let editor_state = self.params.editor_state.clone();

        create_egui_editor(
            editor_state,
            (),
            |_, _| {},
            move |egui_ctx, _setter, _state| {
                egui::CentralPanel::default().show(egui_ctx, |ui| {
                    let midi = status.midi_note.load(Ordering::Relaxed);
                    let cents = status.cents.load(Ordering::Relaxed);

                    ui.vertical_centered(|ui| {
                        ui.add_space(20.0);
                        if midi == i32::MIN {
                            ui.heading(
                                egui::RichText::new("--").size(72.0).color(egui::Color32::GRAY),
                            );
                            ui.add_space(20.0);
                            ui.label("Pas de signal");
                        } else {
                            let note = NOTE_NAMES[midi.rem_euclid(12) as usize];
                            let octave = midi.div_euclid(12) - 1;

                            let color = if cents.abs() < 5.0 {
                                egui::Color32::from_rgb(80, 220, 100)
                            } else if cents.abs() < 15.0 {
                                egui::Color32::from_rgb(220, 200, 80)
                            } else {
                                egui::Color32::from_rgb(220, 80, 80)
                            };

                            ui.heading(
                                egui::RichText::new(format!("{}{}", note, octave))
                                    .size(72.0)
                                    .color(color),
                            );
                            ui.label(
                                egui::RichText::new(format!("{:+.1} cents", cents))
                                    .size(18.0)
                                    .color(color),
                            );

                            ui.add_space(15.0);
                            draw_cents_meter(ui, cents);
                        }
                    });
                });
            },
        )
    }


    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.samples_since_snapshot = 0;

        // Coupe l'ancien worker s'il existe
        self.stop_worker();

        // SPSC lock-free entre audio et worker
        let (input, mut output) = triple_buffer(&vec![0.0f32; FFT_SIZE]);
        self.snapshot_tx = Some(input);

        // Nouveau flag d'arrêt
        let stop = Arc::new(AtomicBool::new(false));
        self.worker_stop = stop.clone();

        let status = self.status.clone();
        let sample_rate = self.sample_rate;


        let handle = thread::spawn(move || {
            let mut smoothed_cents = 0.0f32;


            while !stop.load(Ordering::Relaxed) {
                thread::sleep(Duration::from_millis(25)); // ~40 Hz d'analyse
                let snapshot: &Vec<f32> = output.read();


                // Seuil de bruit
                let rms = (snapshot.iter().map(|s| s * s).sum::<f32>()
                    / snapshot.len() as f32)
                    .sqrt();
                if rms < 0.005 {
                    status.midi_note.store(i32::MIN, Ordering::Relaxed);
                    smoothed_cents = 0.0;   // ← reset
                    continue;
                }

                if let Some(freq) = yin_detect(snapshot, sample_rate, 0.15) {
                    let midi_f = 12.0 * (freq / 440.0).log2() + 69.0;
                    let midi_round = midi_f.round() as i32;
                    let cents = (midi_f - midi_f.round()) * 100.0;

                    smoothed_cents = 0.3 * cents + 0.7 * smoothed_cents;

                    status.midi_note.store(midi_round, Ordering::Relaxed);
                    status.cents.store(smoothed_cents, Ordering::Relaxed);

                }

            }
        });
        self.worker = Some(handle);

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
        for channel_samples in buffer.iter_samples() {
            let sample = channel_samples.into_iter().next().copied().unwrap_or(0.0);
            self.buffer[self.write_pos] = sample;
            self.write_pos = (self.write_pos + 1) % FFT_SIZE;
            self.samples_since_snapshot += 1;
        }

        // Publie un snapshot du ring buffer ~tous les FFT_SIZE/4 samples
        let snapshot_hop = FFT_SIZE / 4;
        if self.samples_since_snapshot >= snapshot_hop {
            self.samples_since_snapshot = 0;

            if let Some(tx) = self.snapshot_tx.as_mut() {
                // Le slot a déjà FFT_SIZE éléments alloués → on copie sans allouer
                let dest: &mut Vec<f32> = tx.input_buffer_mut();
                let n_old = FFT_SIZE - self.write_pos;
                dest[..n_old].copy_from_slice(&self.buffer[self.write_pos..]);
                dest[n_old..].copy_from_slice(&self.buffer[..self.write_pos]);
                tx.publish();
            }
        }

        ProcessStatus::Normal
    }

}

fn draw_cents_meter(ui: &mut egui::Ui, cents: f32) {
    let desired_size = egui::vec2(380.0, 50.0);
    let (rect, _response) = ui.allocate_exact_size(desired_size, egui::Sense::hover());
    let painter = ui.painter();

    // Fond
    painter.rect_filled(rect, 6.0, egui::Color32::from_gray(30));

    // Graduations à -50, -25, 0, +25, +50 cents
    for &c in &[-50.0, -25.0, 0.0, 25.0, 50.0] {
        let x = rect.center().x + (c / 50.0) * (rect.width() / 2.0 - 10.0);
        let stroke = if c == 0.0 {
            egui::Stroke::new(2.0, egui::Color32::from_gray(120))
        } else {
            egui::Stroke::new(1.0, egui::Color32::from_gray(70))
        };
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 8.0),
                egui::pos2(x, rect.bottom() - 8.0),
            ],
            stroke,
        );
    }

    // Aiguille
    let clamped = cents.clamp(-50.0, 50.0);
    let needle_x = rect.center().x + (clamped / 50.0) * (rect.width() / 2.0 - 10.0);
    let needle_color = if cents.abs() < 5.0 {
        egui::Color32::from_rgb(80, 220, 100)
    } else {
        egui::Color32::from_rgb(220, 180, 80)
    };
    let needle_rect = egui::Rect::from_center_size(
        egui::pos2(needle_x, rect.center().y),
        egui::vec2(6.0, rect.height() - 6.0),
    );
    painter.rect_filled(needle_rect, 2.0, needle_color);
}

pub fn freq_to_note(freq: f32) -> (&'static str, i32) {
    let midi = 12.0 * (freq / 440.0).log2() + 69.0;
    let midi_round = midi.round() as i32;
    let note = NOTE_NAMES[midi_round.rem_euclid(12) as usize];
    let octave = midi_round.div_euclid(12) - 1;
    (note, octave)
}

pub fn yin_detect(buffer: &[f32], sample_rate: f32, threshold: f32) -> Option<f32> {
    let tau_max = buffer.len() / 2;
    let mut diff = vec![0.0f32; tau_max];

    for tau in 1..tau_max {
        let mut sum = 0.0;
        for i in 0..tau_max {
            let d = buffer[i] - buffer[i + tau];
            sum += d * d;
        }
        diff[tau] = sum;
    }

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

    for tau in 2..tau_max - 1 {
        if cmnd[tau] < threshold && cmnd[tau] < cmnd[tau - 1] && cmnd[tau] < cmnd[tau + 1] {
            return Some(sample_rate / tau as f32);
        }
    }
    None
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
