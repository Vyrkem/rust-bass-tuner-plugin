//! Parameters exposed to the host, and shared state between threads.

use std::sync::Arc;
use std::sync::atomic::AtomicI32;

use atomic_float::AtomicF32;
use nih_plug::prelude::*;
use nih_plug_egui::EguiState;

/// Which frequency is used as the reference for A4.
#[derive(Enum, PartialEq, Eq, Debug, Clone, Copy)]
pub enum TuningRef {
    #[id = "a440"]
    #[name = "A = 440 Hz"]
    A440,
    #[id = "a432"]
    #[name = "A = 432 Hz"]
    A432,
}

impl TuningRef {
    /// Returns the reference frequency in Hz.
    pub fn hz(self) -> f32 {
        match self {
            TuningRef::A440 => 440.0,
            TuningRef::A432 => 432.0,
        }
    }

    /// Human-readable label used in the UI.
    pub fn label(self) -> &'static str {
        match self {
            TuningRef::A440 => "A = 440 Hz",
            TuningRef::A432 => "A = 432 Hz",
        }
    }
}

#[derive(Params)]
pub struct TunerParams {
    #[persist = "editor-state"]
    pub editor_state: Arc<EguiState>,

    #[id = "reference"]
    pub reference: EnumParam<TuningRef>,
}

impl Default for TunerParams {
    fn default() -> Self {
        Self {
            editor_state: EguiState::from_size(420, 260),
            reference: EnumParam::new("Reference", TuningRef::A440),
        }
    }
}

/// Shared state written by the worker thread and read by the UI thread.
/// `midi_note == i32::MIN` means "no note currently detected".
pub struct TunerStatus {
    pub midi_note: AtomicI32,
    pub cents: AtomicF32,
}

impl TunerStatus {
    pub fn new() -> Self {
        Self {
            midi_note: AtomicI32::new(i32::MIN),
            cents: AtomicF32::new(0.0),
        }
    }
}
