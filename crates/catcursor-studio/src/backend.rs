//! Linux compositor backend router: automatically selects `wlr-layer-shell` (Hyprland,
//! Sway, Niri, River, etc.) or KDE Plasma 6 KWin D-Bus (`kwin.rs`) at runtime.

#[cfg(feature = "kwin")]
use crate::kwin_dbus;
#[cfg(feature = "layer-shell")]
use crate::layer_backend;
use std::sync::mpsc::Sender;
use std::sync::Arc;

pub use crate::kwin_dbus::{handle_single_instance, KWinEvent};

enum LinuxBackend {
    #[cfg(feature = "layer-shell")]
    LayerShell(Arc<layer_backend::LayerShellBridge>),
    #[cfg(feature = "kwin")]
    KWin(Arc<kwin_dbus::KWinBridge>),
}

pub struct KWinBridge {
    inner: LinuxBackend,
}

impl KWinBridge {
    pub fn new(events_tx: Sender<KWinEvent>) -> Arc<Self> {
        #[cfg(feature = "layer-shell")]
        {
            let has_hyprland = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")
                .map(|s| !s.is_empty())
                .unwrap_or(false);
            let prefer_layer_shell =
                has_hyprland || std::env::var_os("KDE_FULL_SESSION").is_none();
            if prefer_layer_shell {
                if let Some(layer) = layer_backend::LayerShellBridge::try_new(events_tx.clone()) {
                    return Arc::new(Self {
                        inner: LinuxBackend::LayerShell(layer),
                    });
                }
            }
        }

        #[cfg(feature = "kwin")]
        {
            let kwin = kwin_dbus::KWinBridge::new(events_tx.clone());
            return Arc::new(Self {
                inner: LinuxBackend::KWin(kwin),
            });
        }

        #[cfg(all(feature = "layer-shell", not(feature = "kwin")))]
        {
            let layer = layer_backend::LayerShellBridge::try_new(events_tx)
                .expect("wlr-layer-shell compositor not available");
            return Arc::new(Self {
                inner: LinuxBackend::LayerShell(layer),
            });
        }
    }

    pub fn is_effect_loaded(&self) -> bool {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.is_effect_loaded(),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.is_effect_loaded(),
        }
    }

    pub fn debug_state(&self) -> String {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.debug_state(),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.debug_state(),
        }
    }

    pub fn load_effect(&self) -> bool {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.load_effect(),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.load_effect(),
        }
    }

    pub fn unload_effect(&self) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.unload_effect(),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.unload_effect(),
        }
    }

    pub fn set_enabled(&self, enabled: bool) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_enabled(enabled),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_enabled(enabled),
        }
    }

    pub fn set_style_json(&self, json: &str) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_style_json(json),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_style_json(json),
        }
    }

    pub fn set_says_text(&self, says: &str) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_says_text(says),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_says_text(says),
        }
    }

    pub fn set_size(&self, percent: f64) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_size(percent),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_size(percent),
        }
    }

    pub fn set_opacity(&self, opacity: f64) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_opacity(opacity),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_opacity(opacity),
        }
    }

    pub fn set_hide_pointer_mode(&self, mode: i32) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_hide_pointer_mode(mode),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_hide_pointer_mode(mode),
        }
    }

    pub fn set_show_dot(&self, show: bool) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_show_dot(show),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_show_dot(show),
        }
    }

    pub fn set_hide_typing(&self, hide: bool) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_hide_typing(hide),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_hide_typing(hide),
        }
    }

    pub fn set_allow_sleep(&self, allow: bool) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_allow_sleep(allow),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_allow_sleep(allow),
        }
    }

    pub fn set_window_reactions(&self, enabled: bool) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_window_reactions(enabled),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_window_reactions(enabled),
        }
    }

    pub fn set_toy(&self, toy_id: u32) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_toy(toy_id),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_toy(toy_id),
        }
    }

    pub fn set_look_red(&self, red: bool) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.set_look_red(red),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.set_look_red(red),
        }
    }

    pub fn toggle_yarn(&self) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.toggle_yarn(),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.toggle_yarn(),
        }
    }

    pub fn trigger_meow(&self, loudness: f64) {
        match &self.inner {
            #[cfg(feature = "layer-shell")]
            LinuxBackend::LayerShell(b) => b.trigger_meow(loudness),
            #[cfg(feature = "kwin")]
            LinuxBackend::KWin(b) => b.trigger_meow(loudness),
        }
    }
}
