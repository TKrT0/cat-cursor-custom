//! Unified cross-platform local IPC & CLI controller (`cat-cursor ctl ...`).
//!
//! Works identically across Linux (Hyprland, Sway, Niri, KDE Plasma 6), macOS, and Windows:
//! - Unix (Linux/macOS): user-private Unix domain socket (`$XDG_RUNTIME_DIR/cat-cursor-ctl.sock`).
//! - Windows: localhost loopback socket (`127.0.0.1`) authenticated by a per-session random token.
//!
//! Enables Waybar / Polybar / AGS / SwiftBar status widgets (`cat-cursor ctl status --json`),
//! shell scripting, editor hooks, and global shortcut bindings.

use crate::platform::TrayCommand;
use crate::ui::SharedAppState;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "kebab-case")]
pub enum CtlRequest {
    Status,
    Toggle,
    Yarn,
    Meow { loudness: f64 },
    Pet { id: String },
    Says { text: String, speak: bool },
    Studio { action: String }, // "open" | "close" | "toggle"
    Quit,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CtlStatus {
    pub enabled: bool,
    pub selected_id: String,
    pub selected_name: String,
    pub backend: String,
    pub window_open: bool,
    pub sounds: bool,
    pub version: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CtlResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<CtlStatus>,
}

#[derive(Serialize, Deserialize)]
struct WireEnvelope {
    #[serde(default)]
    token: String,
    request: CtlRequest,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ParsedCli {
    Help,
    Request { req: CtlRequest, json: bool },
    Error(String),
}

/// Parses arguments following `cat-cursor ctl ...`.
pub fn parse_cli_args(args: &[String]) -> ParsedCli {
    let mut json = false;
    let mut positional: Vec<&str> = Vec::new();
    for a in args {
        if a == "--json" || a == "-j" {
            json = true;
        } else {
            positional.push(a.as_str());
        }
    }
    let Some(&sub) = positional.first() else {
        return ParsedCli::Help;
    };
    match sub {
        "help" | "-h" | "--help" => ParsedCli::Help,
        "status" => ParsedCli::Request {
            req: CtlRequest::Status,
            json,
        },
        "toggle" => ParsedCli::Request {
            req: CtlRequest::Toggle,
            json,
        },
        "yarn" => ParsedCli::Request {
            req: CtlRequest::Yarn,
            json,
        },
        "meow" => {
            let loudness = positional
                .get(1)
                .and_then(|s| s.parse::<f64>().ok())
                .unwrap_or(0.85)
                .clamp(0.1, 1.0);
            ParsedCli::Request {
                req: CtlRequest::Meow { loudness },
                json,
            }
        }
        "pet" | "style" => {
            let Some(&id) = positional.get(1) else {
                return ParsedCli::Error("missing companion id (e.g. `cat-cursor ctl pet voltpaw`)".into());
            };
            ParsedCli::Request {
                req: CtlRequest::Pet { id: id.to_string() },
                json,
            }
        }
        "says" => {
            if positional.len() < 2 {
                return ParsedCli::Error("missing text (e.g. `cat-cursor ctl says \"Build OK!\"`)".into());
            }
            let text = positional[1..].join(" ");
            ParsedCli::Request {
                req: CtlRequest::Says { text, speak: true },
                json,
            }
        }
        "studio" => {
            let action = positional.get(1).copied().unwrap_or("toggle");
            if !matches!(action, "open" | "close" | "toggle") {
                return ParsedCli::Error(format!(
                    "unknown studio action `{action}` (expected open | close | toggle)"
                ));
            }
            ParsedCli::Request {
                req: CtlRequest::Studio {
                    action: action.to_string(),
                },
                json,
            }
        }
        "quit" | "stop" => ParsedCli::Request {
            req: CtlRequest::Quit,
            json,
        },
        other => ParsedCli::Error(format!(
            "unknown subcommand `{other}` (run `cat-cursor ctl help`)"
        )),
    }
}

pub fn print_ctl_help() {
    println!(
        "Cat Cursor Control CLI\n\
         Usage: cat-cursor ctl <command> [args] [--json]\n\n\
         Commands:\n\
           status [--json]           Show live companion & backend state (Waybar/AGS/SwiftBar ready)\n\
           toggle                    Pause or resume the desktop companion\n\
           yarn                      Throw or put away the interactive yarn ball\n\
           meow [0.1..1.0]           Trigger speech bubble & voice cue\n\
           pet <id>                  Switch companion style by ID (e.g. voltpaw, mise, manitas)\n\
           says <text...>            Temporarily speak custom text in the speech bubble\n\
           studio <open|close|toggle> Control the GPUI Studio window\n\
           quit                      Stop Cat Cursor and restore the native system cursor"
    );
}

/// Runs `cat-cursor ctl ...` in client mode and returns the desired process exit code.
pub fn run_ctl_cli(ctl_args: &[String]) -> i32 {
    match parse_cli_args(ctl_args) {
        ParsedCli::Help => {
            print_ctl_help();
            0
        }
        ParsedCli::Error(err) => {
            eprintln!("cat-cursor ctl: {err}");
            2
        }
        ParsedCli::Request { req, json } => match send_request(&req) {
            Ok(resp) => {
                if json {
                    if let Ok(s) = serde_json::to_string(&resp) {
                        println!("{s}");
                    }
                } else if let Some(ref st) = resp.status {
                    println!(
                        "state={} pet={} ({}) backend={} studio={} sounds={} version={}",
                        if st.enabled { "on" } else { "off" },
                        st.selected_name,
                        st.selected_id,
                        st.backend,
                        if st.window_open { "open" } else { "tray" },
                        if st.sounds { "on" } else { "off" },
                        st.version
                    );
                } else if let Some(ref msg) = resp.message {
                    println!("{msg}");
                }
                if resp.ok { 0 } else { 1 }
            }
            Err(e) => {
                if json {
                    let err_resp = CtlResponse {
                        ok: false,
                        message: Some(e),
                        status: None,
                    };
                    if let Ok(s) = serde_json::to_string(&err_resp) {
                        println!("{s}");
                    }
                } else {
                    eprintln!("cat-cursor ctl: {e}");
                }
                1
            }
        },
    }
}

fn handle_request(
    req: CtlRequest,
    shared: &Arc<Mutex<SharedAppState>>,
    cmd_tx: &Sender<TrayCommand>,
) -> CtlResponse {
    match req {
        CtlRequest::Status => {
            let Ok(st) = shared.lock() else {
                return CtlResponse {
                    ok: false,
                    message: Some("state lock poisoned".into()),
                    status: None,
                };
            };
            let style = st.current_style();
            let name = st.style_display_name(&style);
            let backend = st.kwin.debug_state();
            CtlResponse {
                ok: true,
                message: None,
                status: Some(CtlStatus {
                    enabled: st.settings.enabled,
                    selected_id: style.id,
                    selected_name: name,
                    backend,
                    window_open: st.window_open,
                    sounds: st.settings.sounds,
                    version: env!("CARGO_PKG_VERSION").to_string(),
                }),
            }
        }
        CtlRequest::Toggle => {
            let _ = cmd_tx.send(TrayCommand::ToggleEnabled);
            CtlResponse {
                ok: true,
                message: Some("toggled".into()),
                status: None,
            }
        }
        CtlRequest::Yarn => {
            let _ = cmd_tx.send(TrayCommand::ToggleYarn);
            CtlResponse {
                ok: true,
                message: Some("yarn toggled".into()),
                status: None,
            }
        }
        CtlRequest::Meow { loudness } => {
            if let Ok(st) = shared.lock() {
                st.kwin.trigger_meow(loudness);
            }
            CtlResponse {
                ok: true,
                message: Some("meow triggered".into()),
                status: None,
            }
        }
        CtlRequest::Pet { id } => {
            let exists = shared
                .lock()
                .map(|st| {
                    st.builtins.iter().any(|b| b.id == id)
                        || st.customs.iter().any(|c| c.id == id)
                })
                .unwrap_or(false);
            if !exists {
                return CtlResponse {
                    ok: false,
                    message: Some(format!("unknown pet id `{id}`")),
                    status: None,
                };
            }
            let _ = cmd_tx.send(TrayCommand::SelectStyle(id.clone()));
            CtlResponse {
                ok: true,
                message: Some(format!("selected `{id}`")),
                status: None,
            }
        }
        CtlRequest::Says { text, speak } => {
            if let Ok(st) = shared.lock() {
                st.kwin.set_says_text(&text);
                if speak {
                    st.kwin.trigger_meow(0.85);
                }
            }
            CtlResponse {
                ok: true,
                message: Some("says updated".into()),
                status: None,
            }
        }
        CtlRequest::Studio { action } => {
            let cmd = match action.as_str() {
                "open" => TrayCommand::OpenStudio,
                "close" => TrayCommand::CloseStudio,
                _ => TrayCommand::ToggleStudio,
            };
            let _ = cmd_tx.send(cmd);
            CtlResponse {
                ok: true,
                message: Some(format!("studio {action}")),
                status: None,
            }
        }
        CtlRequest::Quit => {
            let _ = cmd_tx.send(TrayCommand::Quit);
            CtlResponse {
                ok: true,
                message: Some("quitting".into()),
                status: None,
            }
        }
    }
}

// ============================================================================
// Unix Domain Socket Transport (Linux & macOS)
// ============================================================================

#[cfg(unix)]
fn ctl_socket_path() -> std::path::PathBuf {
    if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
        if !dir.is_empty() {
            return std::path::PathBuf::from(dir).join("cat-cursor-ctl.sock");
        }
    }
    let user = std::env::var("USER").unwrap_or_else(|_| "user".into());
    std::path::PathBuf::from(format!("/tmp/cat-cursor-ctl-{user}.sock"))
}

#[cfg(unix)]
pub fn spawn_ctl_server(
    shared: Arc<Mutex<SharedAppState>>,
    cmd_tx: Sender<TrayCommand>,
    should_quit: Arc<AtomicBool>,
) {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;

    let path = ctl_socket_path();
    let _ = std::fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else {
        return;
    };
    let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    let _ = listener.set_nonblocking(false);

    std::thread::Builder::new()
        .name("cat-ctl-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if should_quit.load(Ordering::SeqCst) {
                    break;
                }
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    let resp = match serde_json::from_str::<WireEnvelope>(line.trim()) {
                        Ok(env) => handle_request(env.request, &shared, &cmd_tx),
                        Err(e) => CtlResponse {
                            ok: false,
                            message: Some(format!("invalid request: {e}")),
                            status: None,
                        },
                    };
                    if let Ok(mut out) = serde_json::to_string(&resp) {
                        out.push('\n');
                        let mut w = &stream;
                        let _ = w.write_all(out.as_bytes());
                    }
                }
            }
            let _ = std::fs::remove_file(&path);
        })
        .ok();
}

#[cfg(unix)]
fn send_request(req: &CtlRequest) -> Result<CtlResponse, String> {
    send_request_to_unix_path(&ctl_socket_path(), req)
}

#[cfg(unix)]
fn send_request_to_unix_path(
    path: &std::path::Path,
    req: &CtlRequest,
) -> Result<CtlResponse, String> {
    use std::os::unix::net::UnixStream;

    let mut stream = UnixStream::connect(path)
        .map_err(|_| "Cat Cursor is not running (no control socket found)".to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let env = WireEnvelope {
        token: String::new(),
        request: req.clone(),
    };
    let mut payload = serde_json::to_string(&env).map_err(|e| e.to_string())?;
    payload.push('\n');
    stream
        .write_all(payload.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader
        .read_line(&mut resp_line)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(resp_line.trim()).map_err(|e| format!("invalid response: {e}"))
}

// ============================================================================
// Windows Loopback TCP + Per-Session Token Transport
// ============================================================================

#[cfg(target_os = "windows")]
#[derive(Serialize, Deserialize)]
struct WinCtlEndpoint {
    port: u16,
    token: String,
}

#[cfg(target_os = "windows")]
fn win_endpoint_path() -> std::path::PathBuf {
    crate::config::config_dir().join("ctl-endpoint.json")
}

#[cfg(target_os = "windows")]
pub fn spawn_ctl_server(
    shared: Arc<Mutex<SharedAppState>>,
    cmd_tx: Sender<TrayCommand>,
    should_quit: Arc<AtomicBool>,
) {
    use catcursor_core::math::Rng;
    use std::net::TcpListener;

    let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
        return;
    };
    let Ok(addr) = listener.local_addr() else {
        return;
    };
    let mut rng = Rng::from_time();
    let token = format!("{:016x}{:016x}", rng.next_u64(), rng.next_u64());
    let ep_path = win_endpoint_path();
    let ep = WinCtlEndpoint {
        port: addr.port(),
        token: token.clone(),
    };
    if let Ok(json) = serde_json::to_string(&ep) {
        let _ = std::fs::write(&ep_path, json);
    }

    std::thread::Builder::new()
        .name("cat-ctl-ipc".into())
        .spawn(move || {
            for stream in listener.incoming().flatten() {
                if should_quit.load(Ordering::SeqCst) {
                    break;
                }
                let _ = stream.set_read_timeout(Some(Duration::from_millis(250)));
                let _ = stream.set_write_timeout(Some(Duration::from_millis(250)));
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                if reader.read_line(&mut line).is_ok() {
                    let resp = match serde_json::from_str::<WireEnvelope>(line.trim()) {
                        Ok(env) if env.token == token => handle_request(env.request, &shared, &cmd_tx),
                        Ok(_) => CtlResponse {
                            ok: false,
                            message: Some("unauthorized".into()),
                            status: None,
                        },
                        Err(e) => CtlResponse {
                            ok: false,
                            message: Some(format!("invalid request: {e}")),
                            status: None,
                        },
                    };
                    if let Ok(mut out) = serde_json::to_string(&resp) {
                        out.push('\n');
                        let mut w = &stream;
                        let _ = w.write_all(out.as_bytes());
                    }
                }
            }
            let _ = std::fs::remove_file(&ep_path);
        })
        .ok();
}

#[cfg(target_os = "windows")]
fn send_request(req: &CtlRequest) -> Result<CtlResponse, String> {
    use std::net::TcpStream;

    let raw = std::fs::read_to_string(win_endpoint_path())
        .map_err(|_| "Cat Cursor is not running (no control endpoint found)".to_string())?;
    let ep: WinCtlEndpoint =
        serde_json::from_str(&raw).map_err(|_| "corrupt control endpoint file".to_string())?;
    let mut stream = TcpStream::connect(("127.0.0.1", ep.port))
        .map_err(|_| "Cat Cursor is not running".to_string())?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let env = WireEnvelope {
        token: ep.token,
        request: req.clone(),
    };
    let mut payload = serde_json::to_string(&env).map_err(|e| e.to_string())?;
    payload.push('\n');
    stream
        .write_all(payload.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(stream);
    let mut resp_line = String::new();
    reader
        .read_line(&mut resp_line)
        .map_err(|e| e.to_string())?;
    serde_json::from_str(resp_line.trim()).map_err(|e| format!("invalid response: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn parses_ctl_cli_subcommands() {
        assert_eq!(parse_cli_args(&args(&[])), ParsedCli::Help);
        assert_eq!(
            parse_cli_args(&args(&["status", "--json"])),
            ParsedCli::Request {
                req: CtlRequest::Status,
                json: true,
            }
        );
        assert_eq!(
            parse_cli_args(&args(&["pet", "voltpaw"])),
            ParsedCli::Request {
                req: CtlRequest::Pet {
                    id: "voltpaw".into(),
                },
                json: false,
            }
        );
        assert_eq!(
            parse_cli_args(&args(&["says", "Build", "passed!"])),
            ParsedCli::Request {
                req: CtlRequest::Says {
                    text: "Build passed!".into(),
                    speak: true,
                },
                json: false,
            }
        );
        assert_eq!(
            parse_cli_args(&args(&["meow", "0.6"])),
            ParsedCli::Request {
                req: CtlRequest::Meow { loudness: 0.6 },
                json: false,
            }
        );
        assert!(matches!(parse_cli_args(&args(&["pet"])), ParsedCli::Error(_)));
        assert!(matches!(
            parse_cli_args(&args(&["studio", "invalid"])),
            ParsedCli::Error(_)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn unix_ctl_socket_roundtrip() {
        use std::os::unix::net::UnixListener;

        let sock_path = std::env::temp_dir().join(format!(
            "cat-cursor-ctl-test-{}.sock",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&sock_path);
        let listener = UnixListener::bind(&sock_path).expect("bind temp sock");

        let server = std::thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                reader.read_line(&mut line).expect("read req");
                let env: WireEnvelope = serde_json::from_str(line.trim()).expect("parse env");
                assert_eq!(env.request, CtlRequest::Status);
                let resp = CtlResponse {
                    ok: true,
                    message: None,
                    status: Some(CtlStatus {
                        enabled: true,
                        selected_id: "voltpaw".into(),
                        selected_name: "Voltpaw".into(),
                        backend: "test".into(),
                        window_open: false,
                        sounds: true,
                        version: "1.1.0".into(),
                    }),
                };
                let mut out = serde_json::to_string(&resp).unwrap();
                out.push('\n');
                let mut w = &stream;
                w.write_all(out.as_bytes()).expect("write resp");
            }
        });

        let resp = send_request_to_unix_path(&sock_path, &CtlRequest::Status).expect("roundtrip");
        assert!(resp.ok);
        assert_eq!(resp.status.unwrap().selected_id, "voltpaw");

        let _ = server.join();
        let _ = std::fs::remove_file(&sock_path);
    }
}
