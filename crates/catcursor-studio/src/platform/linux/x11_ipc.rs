//! Pure-Rust X11 fallback cursor & fullscreen provider via `x11rb`.
//!
//! Enables cursor tracking, screen geometry, and `_NET_WM_STATE_FULLSCREEN` detection on X11
//! sessions (i3, bspwm, AwesomeWM, XFCE, Cinnamon, MATE) or XWayland fallbacks without extra
//! native Xlib dependencies.

use super::hyprland_ipc::{CursorProvider, MonitorGeom};
use std::sync::Mutex;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{Atom, AtomEnum, ConnectionExt, Window};
use x11rb::rust_connection::RustConnection;

struct X11Inner {
    conn: RustConnection,
    root: Window,
    screen_w: i32,
    screen_h: i32,
    atom_active_window: Atom,
    atom_wm_state: Atom,
    atom_wm_state_fullscreen: Atom,
}

pub struct X11Provider {
    inner: Mutex<X11Inner>,
}

impl X11Provider {
    pub fn try_new() -> Option<Self> {
        if std::env::var("DISPLAY").ok().filter(|s| !s.is_empty()).is_none() {
            return None;
        }
        let (conn, screen_num) = x11rb::connect(None).ok()?;
        let screen = conn.setup().roots.get(screen_num)?;
        let root = screen.root;
        let screen_w = screen.width_in_pixels as i32;
        let screen_h = screen.height_in_pixels as i32;

        let intern = |name: &[u8]| -> Atom {
            conn.intern_atom(false, name)
                .ok()
                .and_then(|c| c.reply().ok())
                .map(|r| r.atom)
                .unwrap_or(0)
        };
        let atom_active_window = intern(b"_NET_ACTIVE_WINDOW");
        let atom_wm_state = intern(b"_NET_WM_STATE");
        let atom_wm_state_fullscreen = intern(b"_NET_WM_STATE_FULLSCREEN");

        Some(Self {
            inner: Mutex::new(X11Inner {
                conn,
                root,
                screen_w,
                screen_h,
                atom_active_window,
                atom_wm_state,
                atom_wm_state_fullscreen,
            }),
        })
    }
}

impl CursorProvider for X11Provider {
    fn poll_cursor(&self) -> Option<(f64, f64)> {
        let g = self.inner.lock().ok()?;
        let reply = g.conn.query_pointer(g.root).ok()?.reply().ok()?;
        Some((reply.root_x as f64, reply.root_y as f64))
    }

    fn monitor_geometry(&self, _name: &str) -> Option<MonitorGeom> {
        let g = self.inner.lock().ok()?;
        Some(MonitorGeom {
            x: 0,
            y: 0,
            w: g.screen_w.max(64),
            h: g.screen_h.max(64),
            scale: 1.0,
            refresh_hz: 60,
        })
    }

    fn is_fullscreen_on_monitor(&self, _name: &str) -> bool {
        let Ok(g) = self.inner.lock() else {
            return false;
        };
        if g.atom_active_window == 0
            || g.atom_wm_state == 0
            || g.atom_wm_state_fullscreen == 0
        {
            return false;
        }
        let Ok(prop_cookie) = g.conn.get_property(
            false,
            g.root,
            g.atom_active_window,
            AtomEnum::WINDOW,
            0,
            1,
        ) else {
            return false;
        };
        let Some(active_win) = prop_cookie
            .reply()
            .ok()
            .and_then(|r| r.value32()?.next())
            .filter(|&w| w != 0)
        else {
            return false;
        };
        let Ok(state_cookie) = g.conn.get_property(
            false,
            active_win,
            g.atom_wm_state,
            AtomEnum::ATOM,
            0,
            16,
        ) else {
            return false;
        };
        state_cookie
            .reply()
            .ok()
            .and_then(|r| r.value32().map(|mut it| it.any(|a| a == g.atom_wm_state_fullscreen)))
            .unwrap_or(false)
    }

    fn take_window_event(&self) -> u8 {
        0
    }

    fn backend_name(&self) -> &'static str {
        "X11 (x11rb)"
    }
}
