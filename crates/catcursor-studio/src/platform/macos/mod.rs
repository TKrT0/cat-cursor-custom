//! macOS desktop backend & menu bar tray scaffold (AppKit / Metal / CGEventTap).
//!
//! Implements the shared [`DesktopBackend`] contract from [`crate::platform`] so macOS support
//! stays compile-time synchronized with Linux and Windows as new features are added.

use crate::platform::{DesktopBackend, PlatformEvent, TrayCommand, TraySnapshot};
use std::sync::mpsc::Sender;
use std::sync::Arc;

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

impl DesktopBackend for PlatformBridge {
    fn is_effect_loaded(&self) -> bool { Self::is_effect_loaded(self) }
    fn debug_state(&self) -> String { Self::debug_state(self) }
    fn load_effect(&self) -> bool { Self::load_effect(self) }
    fn unload_effect(&self) { Self::unload_effect(self) }
    fn set_enabled(&self, enabled: bool) { Self::set_enabled(self, enabled) }
    fn set_style_json(&self, json: &str) { Self::set_style_json(self, json) }
    fn set_says_text(&self, says: &str) { Self::set_says_text(self, says) }
    fn set_size(&self, percent: f64) { Self::set_size(self, percent) }
    fn set_opacity(&self, opacity: f64) { Self::set_opacity(self, opacity) }
    fn set_hide_pointer_mode(&self, mode: i32) { Self::set_hide_pointer_mode(self, mode) }
    fn set_show_dot(&self, show: bool) { Self::set_show_dot(self, show) }
    fn set_hide_typing(&self, hide: bool) { Self::set_hide_typing(self, hide) }
    fn set_allow_sleep(&self, allow: bool) { Self::set_allow_sleep(self, allow) }
    fn set_window_reactions(&self, enabled: bool) { Self::set_window_reactions(self, enabled) }
    fn set_toy(&self, toy_id: u32) { Self::set_toy(self, toy_id) }
    fn set_look_red(&self, red: bool) { Self::set_look_red(self, red) }
    fn toggle_yarn(&self) { Self::toggle_yarn(self) }
    fn trigger_meow(&self, loudness: f64) { Self::trigger_meow(self, loudness) }
}
