//! Lightweight compositor IPC cursor & fullscreen providers for `wlr-layer-shell`.
//!
//! Uses direct UNIX domain sockets (`UnixStream`) to Hyprland's `.socket.sock` and
//! `.socket2.sock` — zero extra crates and zero `hyprctl` process spawning.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, RwLock};
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MonitorGeom {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub scale: f64,
    pub refresh_hz: u32,
}

#[derive(Clone, Debug, Default)]
struct MonitorState {
    geom: MonitorGeom,
    fullscreen: bool,
}

pub trait CursorProvider: Send + Sync {
    fn poll_cursor(&self) -> Option<(f64, f64)>;
    fn monitor_geometry(&self, name: &str) -> Option<MonitorGeom>;
    fn is_fullscreen_on_monitor(&self, name: &str) -> bool;
    fn take_window_event(&self) -> u8;
    fn backend_name(&self) -> &'static str;
}

pub fn create_cursor_provider() -> Arc<dyn CursorProvider> {
    if let Some(hypr) = HyprlandProvider::try_new() {
        return Arc::new(hypr);
    }
    Arc::new(FallbackProvider)
}

pub struct HyprlandProvider {
    cmd_sock: PathBuf,
    monitors: Arc<RwLock<HashMap<String, MonitorState>>>,
    window_event: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
}

impl HyprlandProvider {
    pub fn try_new() -> Option<Self> {
        let sig = std::env::var("HYPRLAND_INSTANCE_SIGNATURE").ok()?;
        if sig.is_empty() {
            return None;
        }
        let sock_dir = resolve_hypr_socket_dir(&sig)?;
        let cmd_sock = sock_dir.join(".socket.sock");
        let evt_sock = sock_dir.join(".socket2.sock");
        if !cmd_sock.exists() {
            return None;
        }

        let monitors = Arc::new(RwLock::new(HashMap::new()));
        let window_event = Arc::new(AtomicU8::new(0));
        let stop = Arc::new(AtomicBool::new(false));

        let provider = Self {
            cmd_sock: cmd_sock.clone(),
            monitors: monitors.clone(),
            window_event: window_event.clone(),
            stop: stop.clone(),
        };
        provider.refresh_state();

        // Push-based event listener on .socket2.sock (blocks in kernel, 0% idle CPU)
        std::thread::Builder::new()
            .name("hypr-ipc-events".into())
            .spawn(move || {
                run_hypr_event_loop(evt_sock, cmd_sock, monitors, window_event, stop);
            })
            .ok();

        Some(provider)
    }

    fn refresh_state(&self) {
        refresh_monitors_from_sock(&self.cmd_sock, &self.monitors);
    }
}

impl CursorProvider for HyprlandProvider {
    fn poll_cursor(&self) -> Option<(f64, f64)> {
        let mut stream = UnixStream::connect(&self.cmd_sock).ok()?;
        let timeout = Some(Duration::from_millis(50));
        let _ = stream.set_read_timeout(timeout);
        let _ = stream.set_write_timeout(timeout);
        stream.write_all(b"cursorpos").ok()?;
        let mut buf = [0u8; 64];
        let n = stream.read(&mut buf).ok()?;
        let s = std::str::from_utf8(&buf[..n]).ok()?;
        parse_cursorpos(s)
    }

    fn monitor_geometry(&self, name: &str) -> Option<MonitorGeom> {
        self.monitors.read().ok()?.get(name).map(|m| m.geom)
    }

    fn is_fullscreen_on_monitor(&self, name: &str) -> bool {
        self.monitors
            .read()
            .ok()
            .and_then(|map| map.get(name).map(|m| m.fullscreen))
            .unwrap_or(false)
    }

    fn take_window_event(&self) -> u8 {
        self.window_event.swap(0, Ordering::Relaxed)
    }

    fn backend_name(&self) -> &'static str {
        "Hyprland (wlr-layer-shell)"
    }
}

impl Drop for HyprlandProvider {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

struct FallbackProvider;

impl CursorProvider for FallbackProvider {
    fn poll_cursor(&self) -> Option<(f64, f64)> {
        None
    }

    fn monitor_geometry(&self, _name: &str) -> Option<MonitorGeom> {
        None
    }

    fn is_fullscreen_on_monitor(&self, _name: &str) -> bool {
        false
    }

    fn take_window_event(&self) -> u8 {
        0
    }

    fn backend_name(&self) -> &'static str {
        "Wayland (wlr-layer-shell)"
    }
}

fn resolve_hypr_socket_dir(sig: &str) -> Option<PathBuf> {
    if let Ok(xdg) = std::env::var("XDG_RUNTIME_DIR") {
        let p = PathBuf::from(xdg).join("hypr").join(sig);
        if p.exists() {
            return Some(p);
        }
    }
    let fallback = PathBuf::from("/tmp/hypr").join(sig);
    if fallback.exists() {
        return Some(fallback);
    }
    None
}

fn hypr_request(sock_path: &PathBuf, cmd: &str) -> Option<String> {
    let mut stream = UnixStream::connect(sock_path).ok()?;
    let timeout = Some(Duration::from_millis(50));
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);
    stream.write_all(cmd.as_bytes()).ok()?;
    let mut out = String::with_capacity(64);
    stream.read_to_string(&mut out).ok()?;
    Some(out)
}

fn parse_cursorpos(s: &str) -> Option<(f64, f64)> {
    let (xs, ys) = s.trim().split_once(',')?;
    let x = xs.trim().parse::<f64>().ok()?;
    let y = ys.trim().parse::<f64>().ok()?;
    if x.is_finite() && y.is_finite() {
        Some((x, y))
    } else {
        None
    }
}

fn parse_monitors_and_fullscreen(
    monitors_json: &str,
    clients_json: &str,
) -> HashMap<String, MonitorState> {
    // Only true fullscreen (fullscreen == 2 in Hyprland) suppresses the companion;
    // maximized windows (fullscreen == 1) keep the companion visible.
    let mut ws_true_fullscreen: HashMap<i64, bool> = HashMap::new();
    if let Ok(serde_json::Value::Array(clients)) = serde_json::from_str(clients_json) {
        for c in clients {
            let fs_mode = c.get("fullscreen").and_then(|v| v.as_i64()).unwrap_or(0);
            let fs_client = c
                .get("fullscreenClient")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if fs_mode == 2 || fs_client == 2 {
                if let Some(ws_id) = c
                    .get("workspace")
                    .and_then(|w| w.get("id"))
                    .and_then(|v| v.as_i64())
                {
                    ws_true_fullscreen.insert(ws_id, true);
                }
            }
        }
    }

    let mut result = HashMap::new();
    if let Ok(serde_json::Value::Array(monitors)) = serde_json::from_str(monitors_json) {
        for m in monitors {
            let Some(name) = m.get("name").and_then(|v| v.as_str()) else {
                continue;
            };
            let x = m.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = m.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let raw_w = m.get("width").and_then(|v| v.as_i64()).unwrap_or(1920) as f64;
            let raw_h = m.get("height").and_then(|v| v.as_i64()).unwrap_or(1080) as f64;
            let scale = m
                .get("scale")
                .and_then(|v| v.as_f64())
                .filter(|&s| s > 0.1)
                .unwrap_or(1.0);
            let refresh_hz = m
                .get("refreshRate")
                .and_then(|v| v.as_f64())
                .filter(|&r| r >= 24.0 && r <= 480.0)
                .map(|r| r.round() as u32)
                .unwrap_or(60)
                .clamp(30, 240);
            let transform = m.get("transform").and_then(|v| v.as_i64()).unwrap_or(0);
            let (eff_w, eff_h) = if matches!(transform, 1 | 3 | 5 | 7) {
                (raw_h, raw_w)
            } else {
                (raw_w, raw_h)
            };
            let w = (eff_w / scale).round().max(1.0) as i32;
            let h = (eff_h / scale).round().max(1.0) as i32;

            let active_ws_id = m
                .get("activeWorkspace")
                .and_then(|ws| ws.get("id"))
                .and_then(|v| v.as_i64())
                .unwrap_or(-1);
            let fullscreen = ws_true_fullscreen
                .get(&active_ws_id)
                .copied()
                .unwrap_or(false);

            result.insert(
                name.to_string(),
                MonitorState {
                    geom: MonitorGeom {
                        x,
                        y,
                        w,
                        h,
                        scale,
                        refresh_hz,
                    },
                    fullscreen,
                },
            );
        }
    }
    result
}

fn refresh_monitors_from_sock(
    cmd_sock: &PathBuf,
    monitors: &Arc<RwLock<HashMap<String, MonitorState>>>,
) {
    let Some(m_json) = hypr_request(cmd_sock, "j/monitors") else {
        return;
    };
    let c_json = hypr_request(cmd_sock, "j/clients").unwrap_or_else(|| "[]".into());
    let parsed = parse_monitors_and_fullscreen(&m_json, &c_json);
    if !parsed.is_empty() {
        if let Ok(mut guard) = monitors.write() {
            *guard = parsed;
        }
    }
}

fn run_hypr_event_loop(
    evt_sock: PathBuf,
    cmd_sock: PathBuf,
    monitors: Arc<RwLock<HashMap<String, MonitorState>>>,
    window_event: Arc<AtomicU8>,
    stop: Arc<AtomicBool>,
) {
    while !stop.load(Ordering::Relaxed) {
        let Ok(stream) = UnixStream::connect(&evt_sock) else {
            std::thread::sleep(Duration::from_secs(2));
            continue;
        };
        let mut reader = BufReader::new(stream);
        let mut line = String::new();
        while !stop.load(Ordering::Relaxed) {
            line.clear();
            match reader.read_line(&mut line) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let trimmed = line.trim();
                    if let Some(val) = trimmed.strip_prefix("fullscreen>>") {
                        refresh_monitors_from_sock(&cmd_sock, &monitors);
                        if val == "1" {
                            window_event.store(1, Ordering::Relaxed);
                        } else if val == "0" {
                            window_event.store(2, Ordering::Relaxed);
                        }
                    } else if trimmed.starts_with("workspace>>")
                        || trimmed.starts_with("focusedmon>>")
                        || trimmed.starts_with("monitoradded>>")
                        || trimmed.starts_with("monitorremoved>>")
                        || trimmed.starts_with("closewindow>>")
                    {
                        refresh_monitors_from_sock(&cmd_sock, &monitors);
                    }
                }
            }
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyprland_cursorpos() {
        assert_eq!(parse_cursorpos("1234, 567\n"), Some((1234.0, 567.0)));
        assert_eq!(parse_cursorpos("-100, 42"), Some((-100.0, 42.0)));
        assert_eq!(parse_cursorpos("invalid"), None);
    }

    #[test]
    fn parses_monitors_and_fullscreen_state() {
        let monitors = r#"[
            {"name":"DP-1","x":0,"y":0,"width":2560,"height":1440,"scale":1.25,"refreshRate":144.0,"transform":0,"activeWorkspace":{"id":1}},
            {"name":"HDMI-A-1","x":2048,"y":0,"width":1920,"height":1080,"scale":1.0,"refreshRate":60.0,"transform":1,"activeWorkspace":{"id":2}}
        ]"#;
        let clients = r#"[
            {"workspace":{"id":1},"fullscreen":2,"fullscreenClient":2},
            {"workspace":{"id":2},"fullscreen":1,"fullscreenClient":1}
        ]"#;
        let map = parse_monitors_and_fullscreen(monitors, clients);
        let dp1 = map.get("DP-1").expect("DP-1 present");
        assert_eq!(dp1.geom.w, 2048);
        assert_eq!(dp1.geom.h, 1152);
        assert_eq!(dp1.geom.refresh_hz, 144);
        assert!(dp1.fullscreen);

        // Maximized (fullscreen == 1) should NOT hide the companion
        let hdmi = map.get("HDMI-A-1").expect("HDMI-A-1 present");
        assert_eq!(hdmi.geom.w, 1080);
        assert_eq!(hdmi.geom.h, 1920);
        assert!(!hdmi.fullscreen);
    }
}
