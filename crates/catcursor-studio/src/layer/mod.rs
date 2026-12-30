//! Native Wayland `wlr-layer-shell` + EGL/GLES 3.0 overlay backend for Hyprland and
//! wlroots/Smithay compositors.

mod fx;
mod gl;
mod runtime;
mod wayland;

use crate::hyprland_ipc::create_cursor_provider;
use crate::kwin_dbus::KWinEvent;
use catcursor_core::json::style_from_json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use wayland_client::protocol::wl_registry;
use wayland_client::{Connection, Dispatch, QueueHandle};

#[derive(Clone)]
pub(super) struct LayerConfig {
    pub enabled: bool,
    pub style_json: String,
    pub picture_path: String,
    pub says_text: String,
    pub size_percent: f64,
    pub opacity: f64,
    pub hide_pointer_mode: i32,
    pub show_dot: bool,
    pub hide_typing: bool,
    pub allow_sleep: bool,
    pub window_reactions: bool,
    pub toy: u32,
    pub look_red: bool,
    pub pending_yarn_toggle: bool,
    pub pending_meow: Option<f32>,
    pub style_dirty: bool,
    pub config_dirty: bool,
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style_json: String::new(),
            picture_path: String::new(),
            says_text: String::new(),
            size_percent: 72.0,
            opacity: 1.0,
            hide_pointer_mode: 1,
            show_dot: true,
            hide_typing: true,
            allow_sleep: true,
            window_reactions: true,
            toy: 2,
            look_red: false,
            pending_yarn_toggle: false,
            pending_meow: None,
            style_dirty: false,
            config_dirty: true,
        }
    }
}

pub struct LayerShellBridge {
    cfg: Arc<Mutex<LayerConfig>>,
    running: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    backend_label: String,
}

/// Quick probe to check if `zwlr_layer_shell_v1` is exposed by the current Wayland compositor.
pub fn is_layer_shell_available() -> bool {
    let Ok(conn) = Connection::connect_to_env() else {
        return false;
    };
    let mut queue = conn.new_event_queue::<ProbeState>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());
    let mut state = ProbeState {
        has_layer_shell: false,
    };
    let _ = queue.roundtrip(&mut state);
    state.has_layer_shell
}

struct ProbeState {
    has_layer_shell: bool,
}

impl Dispatch<wl_registry::WlRegistry, ()> for ProbeState {
    fn event(
        state: &mut Self,
        _proxy: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _data: &(),
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global { interface, .. } = event {
            if interface == "zwlr_layer_shell_v1" {
                state.has_layer_shell = true;
            }
        }
    }
}

impl LayerShellBridge {
    pub fn try_new(events_tx: Sender<KWinEvent>) -> Option<Arc<Self>> {
        if !is_layer_shell_available() {
            return None;
        }
        let provider = create_cursor_provider();
        let backend_label = provider.backend_name().to_string();
        let cfg = Arc::new(Mutex::new(LayerConfig::default()));
        let running = Arc::new(AtomicBool::new(true));
        let ready = Arc::new(AtomicBool::new(false));

        let cfg_t = cfg.clone();
        let running_t = running.clone();
        let ready_t = ready.clone();
        std::thread::Builder::new()
            .name("cat-wayland-overlay".into())
            .spawn(move || {
                runtime::run_layer_overlay_loop(cfg_t, running_t, ready_t, provider, events_tx);
            })
            .ok()?;

        Some(Arc::new(Self {
            cfg,
            running,
            ready,
            backend_label,
        }))
    }

    pub fn is_effect_loaded(&self) -> bool {
        self.running.load(Ordering::Relaxed) && self.ready.load(Ordering::Relaxed)
    }

    pub fn debug_state(&self) -> String {
        let enabled = self.cfg.lock().map(|c| c.enabled).unwrap_or(false);
        format!("wlroots backend={} enabled={}", self.backend_label, enabled)
    }

    pub fn load_effect(&self) -> bool {
        self.is_effect_loaded()
    }

    pub fn unload_effect(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.enabled = enabled;
        }
    }

    pub fn set_style_json(&self, json: &str) {
        if let Ok(mut c) = self.cfg.lock() {
            c.picture_path = style_from_json(json)
                .and_then(|s| s.image_file)
                .unwrap_or_default();
            c.style_json = json.to_string();
            c.style_dirty = true;
        }
    }

    pub fn set_says_text(&self, says: &str) {
        if let Ok(mut c) = self.cfg.lock() {
            c.says_text = says.to_string();
        }
    }

    pub fn set_size(&self, percent: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.size_percent = percent;
            c.config_dirty = true;
        }
    }

    pub fn set_opacity(&self, opacity: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.opacity = opacity;
            c.config_dirty = true;
        }
    }

    pub fn set_hide_pointer_mode(&self, mode: i32) {
        if let Ok(mut c) = self.cfg.lock() {
            c.hide_pointer_mode = mode;
            c.config_dirty = true;
        }
    }

    pub fn set_show_dot(&self, show: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.show_dot = show;
            c.config_dirty = true;
        }
    }

    pub fn set_hide_typing(&self, hide: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.hide_typing = hide;
            c.config_dirty = true;
        }
    }

    pub fn set_allow_sleep(&self, allow: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.allow_sleep = allow;
            c.config_dirty = true;
        }
    }

    pub fn set_window_reactions(&self, enabled: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.window_reactions = enabled;
        }
    }

    pub fn set_toy(&self, toy_id: u32) {
        if let Ok(mut c) = self.cfg.lock() {
            c.toy = toy_id;
            c.config_dirty = true;
        }
    }

    pub fn set_look_red(&self, red: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.look_red = red;
        }
    }

    pub fn toggle_yarn(&self) {
        if let Ok(mut c) = self.cfg.lock() {
            c.pending_yarn_toggle = true;
        }
    }

    pub fn trigger_meow(&self, loudness: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.pending_meow = Some(loudness.clamp(0.1, 1.0) as f32);
        }
    }
}

impl Drop for LayerShellBridge {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
    }
}
