//! Linux desktop backends & system tray (`StatusNotifierItem`).
//!
//! Currently ships the KDE Plasma 6 KWin D-Bus backend (`kwin.rs`).
//! Additional Wayland/wlroots backends (e.g. Hyprland `wlr-layer-shell`) can plug
//! into this module as runtime-dispatched variants behind `PlatformBridge`.

pub mod kwin;
pub mod tray;

pub use kwin::{handle_single_instance, KWinBridge as PlatformBridge, KWinEvent as PlatformEvent};
pub use tray::{TrayCommand, TrayController, TraySnapshot};
