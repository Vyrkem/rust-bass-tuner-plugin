//! egui-based editor for the plugin.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use nih_plug::prelude::*;
use nih_plug_egui::{create_egui_editor, egui};

use crate::dsp::NOTE_NAMES;
use crate::params::{TunerParams, TunerStatus, TuningRef};

// ─── Tuning thresholds ─────────────────────────────────────────────────────

const IN_TUNE_TOLERANCE_CENTS: f32 = 5.0;
const NEAR_TUNE_TOLERANCE_CENTS: f32 = 15.0;

// ─── Colors ────────────────────────────────────────────────────────────────

const COLOR_IN_TUNE: egui::Color32 = egui::Color32::from_rgb(80, 220, 100);
const COLOR_NEAR: egui::Color32 = egui::Color32::from_rgb(220, 200, 80);
const COLOR_OFF: egui::Color32 = egui::Color32::from_rgb(220, 80, 80);
const COLOR_INACTIVE: egui::Color32 = egui::Color32::GRAY;
const COLOR_METER_BG: egui::Color32 = egui::Color32::from_rgb(30, 30, 30);
const COLOR_METER_TICK: egui::Color32 = egui::Color32::from_rgb(70, 70, 70);
const COLOR_METER_TICK_CENTER: egui::Color32 = egui::Color32::from_rgb(120, 120, 120);

// ─── Layout ────────────────────────────────────────────────────────────────

const METER_WIDTH: f32 = 380.0;
const METER_HEIGHT: f32 = 50.0;
const METER_PADDING: f32 = 10.0;
const CENTS_METER_RANGE: f32 = 50.0;
const NOTE_FONT_SIZE: f32 = 72.0;
const CENTS_FONT_SIZE: f32 = 18.0;

// ─── Public entry point ────────────────────────────────────────────────────

pub fn create_editor(
    params: Arc<TunerParams>,
    status: Arc<TunerStatus>,
) -> Option<Box<dyn Editor>> {
    let editor_state = params.editor_state.clone();
    create_egui_editor(
        editor_state,
        (),
        |_, _| {},
        move |ctx, setter, _state| {
            draw_top_bar(ctx, setter, &params);
            draw_main(ctx, &status);
        },
    )
}

// ─── Panels ────────────────────────────────────────────────────────────────

fn draw_top_bar(ctx: &egui::Context, setter: &ParamSetter, params: &TunerParams) {
    egui::TopBottomPanel::top("controls").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Reference:");
            let current = params.reference.value();
            egui::ComboBox::from_id_salt("ref_combo")
                .selected_text(current.label())
                .show_ui(ui, |ui| {
                    for &r in &[TuningRef::A440, TuningRef::A432] {
                        if ui.selectable_label(current == r, r.label()).clicked() {
                            setter.begin_set_parameter(&params.reference);
                            setter.set_parameter(&params.reference, r);
                            setter.end_set_parameter(&params.reference);
                        }
                    }
                });
        });
    });
}

fn draw_main(ctx: &egui::Context, status: &TunerStatus) {
    egui::CentralPanel::default().show(ctx, |ui| {
        let midi = status.midi_note.load(Ordering::Relaxed);
        let cents = status.cents.load(Ordering::Relaxed);

        ui.vertical_centered(|ui| {
            ui.add_space(20.0);
            if midi == i32::MIN {
                draw_no_signal(ui);
            } else {
                draw_note(ui, midi, cents);
            }
        });
    });
}

// ─── Widgets ───────────────────────────────────────────────────────────────

fn draw_no_signal(ui: &mut egui::Ui) {
    ui.heading(
        egui::RichText::new("--")
            .size(NOTE_FONT_SIZE)
            .color(COLOR_INACTIVE),
    );
    ui.add_space(20.0);
    ui.label("No signal");
}

fn draw_note(ui: &mut egui::Ui, midi: i32, cents: f32) {
    let note = NOTE_NAMES[midi.rem_euclid(12) as usize];
    let octave = midi.div_euclid(12) - 1;
    let color = color_for_cents(cents);

    ui.heading(
        egui::RichText::new(format!("{}{}", note, octave))
            .size(NOTE_FONT_SIZE)
            .color(color),
    );
    ui.label(
        egui::RichText::new(format!("{:+.1} cents", cents))
            .size(CENTS_FONT_SIZE)
            .color(color),
    );
    ui.add_space(15.0);
    draw_cents_meter(ui, cents);
}

fn draw_cents_meter(ui: &mut egui::Ui, cents: f32) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(METER_WIDTH, METER_HEIGHT), egui::Sense::hover());
    let painter = ui.painter();

    painter.rect_filled(rect, 6.0, COLOR_METER_BG);

    let usable_half = rect.width() / 2.0 - METER_PADDING;

    // Graduations
    for &c in &[-50.0, -25.0, 0.0, 25.0, 50.0] {
        let x = rect.center().x + (c / CENTS_METER_RANGE) * usable_half;
        let stroke = if c == 0.0 {
            egui::Stroke::new(2.0, COLOR_METER_TICK_CENTER)
        } else {
            egui::Stroke::new(1.0, COLOR_METER_TICK)
        };
        painter.line_segment(
            [
                egui::pos2(x, rect.top() + 8.0),
                egui::pos2(x, rect.bottom() - 8.0),
            ],
            stroke,
        );
    }

    // Needle
    let clamped = cents.clamp(-CENTS_METER_RANGE, CENTS_METER_RANGE);
    let needle_x = rect.center().x + (clamped / CENTS_METER_RANGE) * usable_half;
    let needle_rect = egui::Rect::from_center_size(
        egui::pos2(needle_x, rect.center().y),
        egui::vec2(6.0, rect.height() - 6.0),
    );
    painter.rect_filled(needle_rect, 2.0, color_for_cents(cents));
}

// ─── Helpers ───────────────────────────────────────────────────────────────

fn color_for_cents(cents: f32) -> egui::Color32 {
    let abs = cents.abs();
    if abs < IN_TUNE_TOLERANCE_CENTS {
        COLOR_IN_TUNE
    } else if abs < NEAR_TUNE_TOLERANCE_CENTS {
        COLOR_NEAR
    } else {
        COLOR_OFF
    }
}
