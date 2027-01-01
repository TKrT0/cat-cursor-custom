#![allow(unexpected_cfgs)]
//! macOS desktop backend & menu bar tray (AppKit / Metal / CoreGraphics / AudioToolbox).
//!
//! Implements the shared [`DesktopBackend`] contract from [`crate::platform`] with:
//! - Persistent `NSStatusItem` Menu Bar tray (`tray.rs`)
//! - Transparent click-through `NSPanel` + `CAMetalLayer` desktop overlay (`overlay.rs`)
//! - Unix domain socket single-instance guard

use crate::platform::PlatformEvent;
use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Duration;

pub mod overlay;
pub mod tray;

pub use overlay::PlatformBridge;
pub use tray::{remove_status_item, TrayController};

#[link(name = "System")]
unsafe extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(
        queue: *const c_void,
        context: *mut c_void,
        work: extern "C" fn(*mut c_void),
    );
}

/// Schedules a closure to run asynchronously on the macOS AppKit main queue.
pub fn dispatch_main_async<F: FnOnce() + Send + 'static>(f: F) {
    extern "C" fn trampoline<F: FnOnce() + Send + 'static>(ctx: *mut c_void) {
        let closure = unsafe { Box::from_raw(ctx as *mut F) };
        closure();
    }
    let ctx = Box::into_raw(Box::new(f)) as *mut c_void;
    unsafe {
        dispatch_async_f(&_dispatch_main_q, ctx, trampoline::<F>);
    }
}

/// Switches macOS `NSApp` between `Regular` (Dock icon + Studio window) and `Accessory`
/// (Menu Bar companion only, no Dock icon). Must be called on the main thread.
pub fn set_activation_policy(regular: bool) {
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};
    unsafe {
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        if app.is_null() {
            return;
        }
        // NSApplicationActivationPolicyRegular = 0, NSApplicationActivationPolicyAccessory = 1
        let policy: isize = if regular { 0 } else { 1 };
        let _: bool = msg_send![app, setActivationPolicy: policy];
        if regular {
            let _: () = msg_send![app, activateIgnoringOtherApps: true];
        }
    }
}

fn instance_sock_path() -> PathBuf {
    let dir = dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
        .join("cat-cursor");
    let _ = std::fs::create_dir_all(&dir);
    dir.join("instance.sock")
}

pub fn handle_single_instance(
    background: bool,
    replace: bool,
    events_tx: Sender<PlatformEvent>,
) -> bool {
    let sock_path = instance_sock_path();
    if let Ok(mut stream) = UnixStream::connect(&sock_path) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
        if replace {
            let _ = stream.write_all(b"QUIT\n");
            let _ = stream.flush();
            drop(stream);
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(100));
                if UnixStream::connect(&sock_path).is_err() {
                    break;
                }
            }
        } else {
            if !background {
                let _ = stream.write_all(b"ACTIVATE\n");
                let _ = stream.flush();
            }
            return true;
        }
    }

    let _ = std::fs::remove_file(&sock_path);
    let Ok(listener) = UnixListener::bind(&sock_path) else {
        return false;
    };

    std::thread::Builder::new()
        .name("cat-mac-ipc".into())
        .spawn(move || {
            for conn in listener.incoming() {
                let Ok(stream) = conn else { continue };
                let _ = stream.set_read_timeout(Some(Duration::from_millis(300)));
                let mut reader = BufReader::new(stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    match line.trim() {
                        "ACTIVATE" => {
                            let _ = events_tx.send(PlatformEvent::ActivateWindow);
                        }
                        "QUIT" => {
                            let _ = events_tx.send(PlatformEvent::QuitApp);
                            break;
                        }
                        _ => {}
                    }
                }
            }
            let _ = std::fs::remove_file(&sock_path);
        })
        .ok();

    false
}
