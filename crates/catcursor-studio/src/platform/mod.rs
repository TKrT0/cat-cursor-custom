//! Cross-platform desktop backend & system tray router (Linux, Windows, macOS).
//!
//! Each OS module implements the same surface contract:
//! - `handle_single_instance(background, replace, events_tx) -> bool`
//! - `PlatformBridge` (compositor effect or native overlay controller)
//! - `PlatformEvent` (`SoundCue`, `ActivateWindow`, `QuitApp`, `ToggleGlobalShortcut`)
//! - `TrayCommand`, `TraySnapshot`, `TrayController`

#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
pub use linux::{
    handle_single_instance, PlatformBridge, PlatformEvent, TrayCommand, TrayController,
    TraySnapshot,
};

#[cfg(target_os = "windows")]
pub use windows::{
    apply_window_icon, drain_thread_quit_messages, handle_single_instance, init_dpi_awareness,
    PlatformBridge, PlatformEvent, TrayCommand, TrayController, TraySnapshot,
};

#[cfg(target_os = "macos")]
pub use macos::{
    handle_single_instance, PlatformBridge, PlatformEvent, TrayCommand, TrayController,
    TraySnapshot,
};
