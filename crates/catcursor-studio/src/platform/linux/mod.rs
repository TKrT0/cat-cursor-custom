//! Linux desktop backends & system tray (`StatusNotifierItem`).
//!
//! Runtime-dispatches between Hyprland/wlroots (`wlr-layer-shell`) and
//! KDE Plasma 6 KWin D-Bus (`kwin.rs`) behind `PlatformBridge`.

pub mod backend;
#[cfg(feature = "layer-shell")]
pub mod evdev_input;
#[cfg(feature = "layer-shell")]
pub mod hyprland_ipc;
pub mod kwin;
#[cfg(feature = "layer-shell")]
pub mod layer;
pub mod tray;

pub use backend::{
    handle_single_instance, KWinBridge as PlatformBridge, KWinEvent as PlatformEvent,
};
pub use tray::{TrayCommand, TrayController, TraySnapshot};
