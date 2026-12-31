//! macOS desktop backend & menu bar tray scaffold (AppKit / Metal / CGEventTap).
//!
//! Placeholder module defining the `PlatformBridge` / `TrayController` contract so
//! macOS support can be implemented cleanly alongside `linux/` and `windows/`.

use crate::lang::Lang;
use catcursor_core::style::Style;
use std::sync::mpsc::Sender;
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum PlatformEvent {
    SoundCue(i32, i32),
    ActivateWindow,
    QuitApp,
    ToggleGlobalShortcut,
    ToggleYarn,
}

#[derive(Clone, Debug)]
pub enum TrayCommand {
    OpenStudio,
    CloseStudio,
    ToggleStudio,
    ToggleEnabled,
    SelectStyle(String),
    SurpriseMe,
    SetHidePointerMode(i32),
    ToggleYarn,
    ToggleSounds,
    OpenUpdate,
    Quit,
}

#[derive(Clone)]
pub struct TraySnapshot {
    pub current_style: Style,
    pub current_name: String,
    pub all_styles: Vec<(String, String)>,
    pub enabled: bool,
    pub sounds: bool,
    pub hide_pointer_mode: i32,
    pub window_open: bool,
}

impl TraySnapshot {
    pub fn build(
        current_style: Style,
        all_styles: &[(String, String)],
        enabled: bool,
        sounds: bool,
        hide_pointer_mode: i32,
        window_open: bool,
        _update_version: Option<&str>,
        _lang: &Lang,
    ) -> Self {
        let current_name = all_styles
            .iter()
            .find(|(id, _)| *id == current_style.id)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| current_style.name.clone());
        Self {
            current_style,
            current_name,
            all_styles: all_styles.to_vec(),
            enabled,
            sounds,
            hide_pointer_mode,
            window_open,
        }
    }
}

pub struct TrayController;

impl TrayController {
    pub fn spawn(_initial: TraySnapshot, _tx: Sender<TrayCommand>) -> Self {
        Self
    }

    pub fn update(&self, _snap: TraySnapshot) {}

    pub fn notify_update(&self, _title: &str, _body: &str) {}
}

pub fn handle_single_instance(
    _background: bool,
    _replace: bool,
    _events_tx: Sender<PlatformEvent>,
) -> bool {
    false
}

pub struct PlatformBridge;

impl PlatformBridge {
    pub fn new(_events_tx: Sender<PlatformEvent>) -> Arc<Self> {
        Arc::new(Self)
    }

    pub fn is_effect_loaded(&self) -> bool {
        false
    }

    pub fn debug_state(&self) -> String {
        "macos-stub".to_string()
    }

    pub fn load_effect(&self) -> bool {
        false
    }

    pub fn unload_effect(&self) {}
    pub fn set_enabled(&self, _enabled: bool) {}
    pub fn set_style_json(&self, _json: &str) {}
    pub fn set_says_text(&self, _says: &str) {}
    pub fn set_size(&self, _percent: f64) {}
    pub fn set_opacity(&self, _opacity: f64) {}
    pub fn set_hide_pointer_mode(&self, _mode: i32) {}
    pub fn set_show_dot(&self, _show: bool) {}
    pub fn set_hide_typing(&self, _hide: bool) {}
    pub fn set_allow_sleep(&self, _allow: bool) {}
    pub fn set_window_reactions(&self, _enabled: bool) {}
    pub fn set_toy(&self, _toy_id: u32) {}
    pub fn set_look_red(&self, _red: bool) {}
    pub fn toggle_yarn(&self) {}
    pub fn trigger_meow(&self, _loudness: f64) {}
}
