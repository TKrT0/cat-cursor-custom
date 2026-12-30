//! Zero-dependency live preview server for Cat Cursor animals and GLSL shaders.
//!
//! Run with: `cargo run --release -p catcursor-core --example preview`
//! Then open `http://127.0.0.1:8765` in any WebGL2 browser.
//!
//! - Re-reads `shaders/cat.vert`, `shaders/cat.frag`, and `tools/preview.html` directly from disk
//!   so shader and UI edits hot-reload with zero Rust recompilation.
//! - Accepts live Style JSON in `POST /api/frame` so new animals/colors/proportions preview
//!   instantly using the exact `catcursor-core` rig engine.

use catcursor_core::json::{style_from_json, style_to_json};
use catcursor_core::math::Rng;
use catcursor_core::pose::{Act, Animator};
use catcursor_core::rig::{build_rig, Prim, Uniforms, CANVAS_H};
use catcursor_core::style::Style;
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

fn act_from_u32(v: u32) -> Act {
    match v {
        0 => Act::Idle,
        1 => Act::Walk,
        2 => Act::Run,
        3 => Act::Sit,
        4 => Act::Sleep,
        5 => Act::Wake,
        6 => Act::Stretch,
        7 => Act::LeftPaw,
        8 => Act::RightPaw,
        9 => Act::BothPaws,
        10 => Act::Drag,
        11 => Act::Fall,
        12 => Act::Purr,
        13 => Act::Loading,
        14 => Act::Meow,
        15 => Act::Roll,
        16 => Act::Play,
        _ => Act::Idle,
    }
}

fn parse_query_f32(query: &str, key: &str, default: f32) -> f32 {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                if let Ok(n) = v.parse::<f32>() {
                    if n.is_finite() {
                        return n;
                    }
                }
            }
        }
    }
    default
}

fn shader_mtime(root: &PathBuf) -> u64 {
    let mut best = 0u64;
    for rel in ["shaders/cat.vert", "shaders/cat.frag"] {
        if let Ok(meta) = fs::metadata(root.join(rel)) {
            if let Ok(m) = meta.modified() {
                if let Ok(d) = m.duration_since(UNIX_EPOCH) {
                    best = best.max(d.as_millis() as u64);
                }
            }
        }
    }
    best
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &[u8]) {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Content-Type\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(header.as_bytes());
    let _ = stream.write_all(body);
}

fn handle_client(mut stream: TcpStream, root: &PathBuf) {
    let mut buf = Vec::with_capacity(4096);
    let mut chunk = [0u8; 4096];
    let mut header_end = None;
    let mut content_len = 0usize;

    loop {
        let Ok(n) = stream.read(&mut chunk) else {
            return;
        };
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        if header_end.is_none() {
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = Some(pos + 4);
                let hdr = String::from_utf8_lossy(&buf[..pos]);
                for line in hdr.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        if k.eq_ignore_ascii_case("content-length") {
                            content_len = v.trim().parse().unwrap_or(0);
                        }
                    }
                }
            }
        }
        if let Some(end) = header_end {
            if buf.len() >= end + content_len {
                break;
            }
        }
        if buf.len() > 256 * 1024 {
            return;
        }
    }

    let Some(end) = header_end else {
        return;
    };
    let head = String::from_utf8_lossy(&buf[..end]);
    let first_line = head.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let target = parts.next().unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let body = &buf[end..(end + content_len).min(buf.len())];

    match (method, path) {
        ("OPTIONS", _) => respond(&mut stream, "204 No Content", "text/plain", b""),
        ("GET", "/") => {
            let html = fs::read(root.join("tools/preview.html"))
                .unwrap_or_else(|_| b"<h1>tools/preview.html not found</h1>".to_vec());
            respond(&mut stream, "200 OK", "text/html; charset=utf-8", &html);
        }
        ("GET", "/api/builtins") => {
            let items: Vec<String> = Style::builtins().iter().map(style_to_json).collect();
            let json = format!("[{}]", items.join(","));
            respond(&mut stream, "200 OK", "application/json", json.as_bytes());
        }
        ("GET", "/api/shaders") => {
            let vert = fs::read_to_string(root.join("shaders/cat.vert")).unwrap_or_default();
            let frag = fs::read_to_string(root.join("shaders/cat.frag")).unwrap_or_default();
            let mtime = shader_mtime(root);
            let json = format!(
                "{{\"vert\":{},\"frag\":{},\"mtime\":{}}}",
                json_escape(&vert),
                json_escape(&frag),
                mtime
            );
            respond(&mut stream, "200 OK", "application/json", json.as_bytes());
        }
        ("GET", "/api/shader-mtime") => {
            let json = format!("{{\"mtime\":{}}}", shader_mtime(root));
            respond(&mut stream, "200 OK", "application/json", json.as_bytes());
        }
        ("POST", "/api/frame") => {
            let body_str = String::from_utf8_lossy(body);
            let style = style_from_json(&body_str).unwrap_or_default();
            let act_u32 = parse_query_f32(query, "act", 0.0) as u32;
            let yaw = parse_query_f32(query, "yaw", -1.9);
            let t = parse_query_f32(query, "t", 0.0);
            let scale = parse_query_f32(query, "scale", 1.8).clamp(0.4, 4.0);

            let mut anim = Animator::new(Rng::new(42));
            anim.play(act_from_u32(act_u32), true);
            anim.seek(t);
            let mut rig = build_rig(&anim.pose, &style, yaw, anim.eyes(), -1.0, t, 1.0, anim.wind);
            rig.u.view[0] = scale;
            rig.u.view[1] = CANVAS_H * scale;

            let prim_count = rig.prims.len().min(96) as u32;
            let mut payload =
                Vec::with_capacity(256 + 16 + 4 + (prim_count as usize) * std::mem::size_of::<Prim>());
            unsafe {
                let u_bytes = std::slice::from_raw_parts(
                    (&rig.u as *const Uniforms) as *const u8,
                    std::mem::size_of::<Uniforms>(),
                );
                payload.extend_from_slice(u_bytes);
                for b in rig.bounds {
                    payload.extend_from_slice(&b.to_le_bytes());
                }
                payload.extend_from_slice(&prim_count.to_le_bytes());
                let p_bytes = std::slice::from_raw_parts(
                    rig.prims.as_ptr() as *const u8,
                    (prim_count as usize) * std::mem::size_of::<Prim>(),
                );
                payload.extend_from_slice(p_bytes);
            }
            respond(&mut stream, "200 OK", "application/octet-stream", &payload);
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"Not Found"),
    }
}

fn main() {
    let port: u16 = std::env::args()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(8765);
    let addr = format!("127.0.0.1:{port}");
    let listener = TcpListener::bind(&addr).expect("failed to bind preview server");
    let root = repo_root();
    println!("Cat Cursor Live Preview running at http://{addr}");
    println!("Watching shaders/cat.vert & shaders/cat.frag for instant hot-reload (Ctrl+C to stop).");

    for stream in listener.incoming().flatten() {
        handle_client(stream, &root);
    }
}
