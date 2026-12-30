//! Optional zero-dependency Linux `evdev` passive input spy for wlroots compositors.
//!
//! When the user has read access to `/dev/input/event*` (e.g. member of the `input` group),
//! this captures global mouse button presses, drag state, scroll wheel, and typing events so
//! Cat Cursor achieves 100% animation fidelity (`LeftPaw`, `RightPaw`, `BothPaws`, `Drag`,
//! `Roll`, `hide_typing`). If `/dev/input/event*` is not readable, it silently degrades to a
//! zero-overhead no-op without spawning threads or returning errors.

use std::fs::{self, File};
use std::io::Read;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::Arc;

const EV_KEY: u16 = 0x01;
const EV_REL: u16 = 0x02;

const BTN_LEFT: u16 = 0x110;
const BTN_RIGHT: u16 = 0x111;
const BTN_MIDDLE: u16 = 0x112;
const BTN_SIDE: u16 = 0x113;
const BTN_EXTRA: u16 = 0x114;
const REL_WHEEL: u16 = 0x08;

/// Standard 64-bit Linux `struct input_event` (24 bytes).
#[repr(C)]
#[derive(Clone, Copy)]
struct RawInputEvent {
    tv_sec: i64,
    tv_usec: i64,
    type_: u16,
    code: u16,
    value: i32,
}

#[derive(Default)]
struct SharedInput {
    left_down: AtomicBool,
    right_down: AtomicBool,
    other_down: AtomicBool,
    left_clicks: AtomicI32,
    right_clicks: AtomicI32,
    other_clicks: AtomicI32,
    scroll_steps: AtomicI32,
    typed: AtomicBool,
    stop: AtomicBool,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct EvdevSnapshot {
    pub left: bool,
    pub right: bool,
    pub other: bool,
    pub left_clicks: i32,
    pub right_clicks: i32,
    pub other_clicks: i32,
    pub scroll: f64,
    pub typed: bool,
}

pub struct EvdevSpy {
    state: Arc<SharedInput>,
    active_devices: usize,
}

impl EvdevSpy {
    pub fn start() -> Self {
        let state = Arc::new(SharedInput::default());
        let mut active_devices = 0usize;

        if let Ok(entries) = fs::read_dir("/dev/input") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let Some(name_str) = name.to_str() else {
                    continue;
                };
                if !name_str.starts_with("event") || !is_pointer_or_keyboard(name_str) {
                    continue;
                }
                let Ok(file) = File::open(entry.path()) else {
                    continue;
                };
                active_devices += 1;
                let shared = state.clone();
                let _ = std::thread::Builder::new()
                    .name(format!("cat-evdev-{name_str}"))
                    .spawn(move || read_evdev_loop(file, shared));
            }
        }

        Self {
            state,
            active_devices,
        }
    }

    pub fn take_snapshot(&self) -> EvdevSnapshot {
        if self.active_devices == 0 {
            return EvdevSnapshot::default();
        }
        EvdevSnapshot {
            left: self.state.left_down.load(Ordering::Relaxed),
            right: self.state.right_down.load(Ordering::Relaxed),
            other: self.state.other_down.load(Ordering::Relaxed),
            left_clicks: self.state.left_clicks.swap(0, Ordering::Relaxed),
            right_clicks: self.state.right_clicks.swap(0, Ordering::Relaxed),
            other_clicks: self.state.other_clicks.swap(0, Ordering::Relaxed),
            scroll: self.state.scroll_steps.swap(0, Ordering::Relaxed) as f64,
            typed: self.state.typed.swap(false, Ordering::Relaxed),
        }
    }
}

impl Drop for EvdevSpy {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Relaxed);
    }
}

fn is_pointer_or_keyboard(event_name: &str) -> bool {
    // Filter out lid switches, power buttons, audio jacks, accelerometers, etc.
    // Keep devices exposing EV_REL (mice/wheels) or keyboard/mouse EV_KEY bitmasks.
    let base = format!("/sys/class/input/{event_name}/device/capabilities");
    let has_rel = fs::read_to_string(format!("{base}/rel"))
        .map(|s| s.trim().chars().any(|c| c != '0' && !c.is_whitespace()))
        .unwrap_or(false);
    if has_rel {
        return true;
    }
    let has_keys = fs::read_to_string(format!("{base}/key"))
        .map(|s| {
            // Real keyboards/mice have multi-word key bitmasks (more than 1 hex word)
            s.split_whitespace().count() > 1
        })
        .unwrap_or(false);
    has_keys
}

fn is_modifier_key(code: u16) -> bool {
    matches!(
        code,
        29 | 97 | 42 | 54 | 56 | 100 | 125 | 126 | 58 | 69 | 70
    )
}

fn read_evdev_loop(mut file: File, state: Arc<SharedInput>) {
    let mut buf = [0u8; std::mem::size_of::<RawInputEvent>()];
    while !state.stop.load(Ordering::Relaxed) {
        if file.read_exact(&mut buf).is_err() {
            break;
        }
        let ev: RawInputEvent = unsafe { std::ptr::read_unaligned(buf.as_ptr() as *const _) };
        match ev.type_ {
            EV_KEY => match ev.code {
                BTN_LEFT => {
                    let down = ev.value != 0;
                    state.left_down.store(down, Ordering::Relaxed);
                    if ev.value == 1 {
                        state.left_clicks.fetch_add(1, Ordering::Relaxed);
                    }
                }
                BTN_RIGHT => {
                    let down = ev.value != 0;
                    state.right_down.store(down, Ordering::Relaxed);
                    if ev.value == 1 {
                        state.right_clicks.fetch_add(1, Ordering::Relaxed);
                    }
                }
                BTN_MIDDLE | BTN_SIDE | BTN_EXTRA => {
                    let down = ev.value != 0;
                    state.other_down.store(down, Ordering::Relaxed);
                    if ev.value == 1 {
                        state.other_clicks.fetch_add(1, Ordering::Relaxed);
                    }
                }
                code if code < 248 && ev.value == 1 && !is_modifier_key(code) => {
                    state.typed.store(true, Ordering::Relaxed);
                }
                _ => {}
            },
            EV_REL if ev.code == REL_WHEEL && ev.value != 0 => {
                state.scroll_steps.fetch_add(ev.value, Ordering::Relaxed);
            }
            _ => {}
        }
    }
}
