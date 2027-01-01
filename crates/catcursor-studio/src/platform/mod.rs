//! Cross-platform desktop backend & system tray contract (Linux, Windows, macOS).
//!
//! Defines the single shared source of truth for:
//! - [`PlatformEvent`] (sound cues, window activation, global shortcuts, quit)
//! - [`TrayCommand`] & [`TraySnapshot`] (localized tray menu state)
//! - [`DesktopBackend`] (compile-time parity contract across KWin, wlroots, Windows, macOS)
//!
//! Each OS module implements [`DesktopBackend`] on its `PlatformBridge`, plus `TrayController`
//! and `handle_single_instance(background, replace, events_tx) -> bool`.

use crate::lang::Lang;
use catcursor_core::style::Style;

/// Events emitted by the active OS backend (compositor, hooks, D-Bus, Win32 IPC, etc.)
/// back to the Studio companion controller.
#[derive(Clone, Debug)]
pub enum PlatformEvent {
    SoundCue(i32, i32),
    ActivateWindow,
    QuitApp,
    ToggleGlobalShortcut,
    ToggleYarn,
}

/// User commands triggered from the OS system tray / menu bar.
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

/// Localized, immutable snapshot rendered by each OS's system tray implementation.
#[derive(Clone)]
pub struct TraySnapshot {
    pub current_style: Style,
    pub current_name: String,
    pub all_styles: Vec<(String, String)>, // (id, display_name)
    pub enabled: bool,
    pub sounds: bool,
    pub hide_pointer_mode: i32,
    pub window_open: bool,
    pub update_label: Option<String>,
    pub label_on: String,
    pub label_off: String,
    pub label_state_on: String,
    pub label_state_off: String,
    pub label_style: String,
    pub label_surprise: String,
    pub label_yarn: String,
    pub label_sounds: String,
    pub label_customize: String,
    pub label_hide_window: String,
    pub label_quit: String,
    pub label_pointer: String,
    pub label_ptr_smart: String,
    pub label_ptr_always: String,
    pub label_ptr_keep: String,
    pub label_tooltip_desc: String,
}

impl TraySnapshot {
    #[allow(clippy::too_many_arguments)]
    pub fn build(
        current_style: Style,
        all_styles: &[(String, String)],
        enabled: bool,
        sounds: bool,
        hide_pointer_mode: i32,
        window_open: bool,
        update_version: Option<&str>,
        lang: &Lang,
    ) -> Self {
        let current_name = all_styles
            .iter()
            .find(|(id, _)| *id == current_style.id)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| current_style.name.clone());
        let update_label = update_version.map(|v| {
            let tpl = lang.ui(
                "Update available: v{v}",
                "Actualización disponible: v{v}",
                "Mise à jour disponible : v{v}",
                "アップデートあり: v{v}",
                "有新版本可用: v{v}",
            );
            tpl.replace("{v}", v)
        });
        Self {
            current_style,
            current_name,
            all_styles: all_styles.to_vec(),
            enabled,
            sounds,
            hide_pointer_mode,
            window_open,
            update_label,
            label_on: lang.tr("menu.on", "Turn on"),
            label_off: lang.tr("menu.off", "Turn off"),
            label_state_on: lang.tr("state.on", "On"),
            label_state_off: lang.tr("state.off", "Off"),
            label_style: lang.tr("menu.style", "Style"),
            label_surprise: lang.tr("gallery.surprise", "Surprise me"),
            label_yarn: lang.tr("menu.yarnThrow", "Throw a ball of yarn"),
            label_sounds: lang.tr("menu.sounds", "Sound effects"),
            label_customize: lang.tr("menu.customize", "Customize…"),
            label_hide_window: lang.tr("menu.close", "Close"),
            label_quit: lang.tr("menu.quit", "Quit Cat Cursor"),
            label_pointer: lang.tr("cursor.hideArrow", "System Pointer"),
            label_ptr_smart: lang.ui(
                "Smart (arrow only)",
                "Inteligente (solo flecha)",
                "Intelligent (flèche seule)",
                "スマート（矢印のみ）",
                "智能（仅隐藏箭头）",
            ),
            label_ptr_always: lang.ui(
                "Always replace",
                "Reemplazar siempre",
                "Toujours remplacer",
                "常に置換",
                "始终替换",
            ),
            label_ptr_keep: lang.ui(
                "Keep system cursor",
                "Mantener cursor del sistema",
                "Garder le curseur système",
                "システムカーソルを残す",
                "保留系统光标",
            ),
            label_tooltip_desc: lang.ui(
                "Left click: Studio · Middle click: Toggle · Right click: Menu",
                "Clic izq.: Studio · Clic medio: Activar/Desactivar · Clic der.: Menú",
                "Clic gauche : Studio · Clic milieu : Basculer · Clic droit : Menu",
                "左クリック: Studio · 中クリック: 切替 · 右クリック: メニュー",
                "左键: Studio · 中键: 开关 · 右键: 菜单",
            ),
        }
    }
}

/// Compile-time parity contract implemented by every OS overlay/compositor backend.
#[allow(dead_code)]
pub trait DesktopBackend: Send + Sync {
    fn is_effect_loaded(&self) -> bool;
    fn debug_state(&self) -> String;
    fn load_effect(&self) -> bool;
    fn unload_effect(&self);
    fn set_enabled(&self, enabled: bool);
    fn set_style_json(&self, json: &str);
    fn set_says_text(&self, says: &str);
    fn set_size(&self, percent: f64);
    fn set_opacity(&self, opacity: f64);
    fn set_hide_pointer_mode(&self, mode: i32);
    fn set_show_dot(&self, show: bool);
    fn set_hide_typing(&self, hide: bool);
    fn set_allow_sleep(&self, allow: bool);
    fn set_window_reactions(&self, enabled: bool);
    fn set_toy(&self, toy_id: u32);
    fn set_look_red(&self, red: bool);
    fn toggle_yarn(&self);
    fn trigger_meow(&self, loudness: f64);
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub mod fx_raster;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
pub use linux::{handle_single_instance, PlatformBridge, TrayController};

#[cfg(target_os = "windows")]
pub use windows::{
    apply_window_icon, drain_thread_quit_messages, handle_single_instance, init_dpi_awareness,
    PlatformBridge, TrayController,
};

#[cfg(target_os = "macos")]
pub use macos::{handle_single_instance, PlatformBridge, TrayController};
