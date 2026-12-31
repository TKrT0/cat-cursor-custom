//! Windows 10/11 native overlay (`backend.rs`) and system tray (`tray.rs`).

pub mod backend;
pub mod tray;

pub use backend::{
    apply_window_icon, drain_thread_quit_messages, handle_single_instance, init_dpi_awareness,
    KWinBridge as PlatformBridge, KWinEvent as PlatformEvent,
};
pub use tray::{TrayCommand, TrayController, TraySnapshot};
