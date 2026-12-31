//! Main background overlay simulation and adaptive frame-pacing loop.

use super::fx::LayerFx;
use super::gl::LayerGl;
use super::wayland::WaylandState;
use super::LayerConfig;
use super::super::evdev_input::EvdevSpy;
use super::super::hyprland_ipc::CursorProvider;
use super::super::kwin::KWinEvent;
use catcursor_core::engine::{CatConfig, CatEngine, CatMouseInput, EngineEvent, MonitorRect};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use wayland_client::Connection;

pub(super) fn run_layer_overlay_loop(
    cfg_arc: Arc<Mutex<LayerConfig>>,
    running: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    provider: Arc<dyn CursorProvider>,
    events_tx: Sender<KWinEvent>,
) {
    let Ok(conn) = Connection::connect_to_env() else {
        return;
    };
    let mut queue = conn.new_event_queue::<WaylandState>();
    let qh = queue.handle();
    let _registry = conn.display().get_registry(&qh, ());

    let mut wl_state = WaylandState {
        compositor: None,
        layer_shell: None,
        viewporter: None,
        fractional_scale_mgr: None,
        outputs: Vec::new(),
    };
    if queue.roundtrip(&mut wl_state).is_err() {
        return;
    }
    if wl_state.compositor.is_none() || wl_state.layer_shell.is_none() {
        return;
    }
    // Second roundtrip collects wl_output geometry/name/scale events
    let _ = queue.roundtrip(&mut wl_state);
    wl_state.ensure_layer_surfaces(&qh);
    let _ = queue.roundtrip(&mut wl_state);

    let Some(mut gl) = LayerGl::init(&conn) else {
        return;
    };
    let Some(mut fx) = LayerFx::new() else {
        return;
    };

    let mut engine = CatEngine::new();
    let evdev = EvdevSpy::start();
    ready.store(true, Ordering::Relaxed);

    let mut last_cursor = provider.poll_cursor().unwrap_or((640.0, 480.0));
    engine.jump(last_cursor.0, last_cursor.1);

    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut monitors_buf: Vec<MonitorRect> = Vec::with_capacity(4);

    while running.load(Ordering::Relaxed) {
        let frame_start = Instant::now();

        let _ = queue.dispatch_pending(&mut wl_state);
        if let Some(guard) = queue.prepare_read() {
            let _ = guard.read();
        }
        let _ = queue.dispatch_pending(&mut wl_state);
        wl_state.ensure_layer_surfaces(&qh);

        // Sync exact multi-monitor topology & native refresh rate from Hyprland IPC / wl_output
        let (mut vx0, mut vy0, mut vx1, mut vy1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        let mut max_hz: u32 = 60;
        monitors_buf.clear();
        for out in &mut wl_state.outputs {
            if let Some(g) = provider.monitor_geometry(&out.name) {
                out.logical_x = g.x;
                out.logical_y = g.y;
                out.logical_w = g.w;
                out.logical_h = g.h;
                max_hz = max_hz.max(g.refresh_hz);
            }
            let (ox, oy, ow, oh) = out.logical_bounds();
            vx0 = vx0.min(ox);
            vy0 = vy0.min(oy);
            vx1 = vx1.max(ox + ow);
            vy1 = vy1.max(oy + oh);
            if ow > 64 && oh > 64 {
                monitors_buf.push(MonitorRect::new(
                    ox as f64,
                    oy as f64,
                    ow as f64,
                    oh as f64,
                    out.effective_scale(),
                ));
            }
        }
        engine.set_max_fps(max_hz);
        if !monitors_buf.is_empty() {
            engine.set_monitors(&monitors_buf);
        } else if vx0 < vx1 && vy0 < vy1 {
            engine.yarn_set_bounds(vx0 as f64, vy0 as f64, vx1 as f64, vy1 as f64);
        }

        let (snap, pending_yarn, pending_meow) = {
            let mut c = cfg_arc.lock().unwrap();
            let yarn_t = std::mem::take(&mut c.pending_yarn_toggle);
            let meow = c.pending_meow.take();
            if c.style_dirty {
                c.style_dirty = false;
                engine.set_style_json(&c.style_json);
            }
            if c.config_dirty {
                c.config_dirty = false;
                engine.set_config(CatConfig {
                    size_percent: c.size_percent,
                    opacity: c.opacity,
                    hide_pointer: c.hide_pointer_mode.clamp(0, 2) as u8,
                    show_dot: u8::from(c.show_dot),
                    hide_typing: u8::from(c.hide_typing),
                    allow_sleep: u8::from(c.allow_sleep),
                    toy: c.toy,
                });
            }
            (c.clone(), yarn_t, meow)
        };

        if !snap.enabled {
            for out in &mut wl_state.outputs {
                out.detach_and_release_egl(&gl.egl_inst, gl.display);
            }
            let _ = conn.flush();
            last_tick = Instant::now();
            std::thread::sleep(Duration::from_millis(120));
            continue;
        }

        if let Some(pos) = provider.poll_cursor() {
            last_cursor = pos;
        }

        if pending_yarn {
            let (l, t, r, b) = if vx0 < vx1 && vy0 < vy1 {
                (vx0 as f64, vy0 as f64, vx1 as f64, vy1 as f64)
            } else {
                (0.0, 0.0, 1920.0, 1080.0)
            };
            engine.toggle_yarn(last_cursor.0, last_cursor.1, l, t, r, b);
        }

        let now = Instant::now();
        let dt = now.duration_since(last_tick).as_secs_f64().clamp(0.001, 0.05);
        last_tick = now;

        let win_ev = if snap.window_reactions {
            provider.take_window_event()
        } else {
            let _ = provider.take_window_event();
            0
        };

        let ev_snap = evdev.take_snapshot();
        if ev_snap.left_clicks > 0 && engine.yarn_hit_test(last_cursor.0, last_cursor.1) {
            engine.yarn_grab();
        }

        let input = CatMouseInput {
            screen_x: last_cursor.0,
            screen_y: last_cursor.1,
            left: u8::from(ev_snap.left),
            right: u8::from(ev_snap.right),
            other: u8::from(ev_snap.other),
            typed: u8::from(ev_snap.typed),
            window_event: win_ev,
            left_clicks: ev_snap.left_clicks,
            right_clicks: ev_snap.right_clicks,
            other_clicks: ev_snap.other_clicks,
            scroll: ev_snap.scroll,
            has_volume: u8::from(pending_meow.is_some()),
            volume: pending_meow.unwrap_or(0.0),
            ..Default::default()
        };

        let frame = engine.step(dt, input);
        for ev in engine.events() {
            if let EngineEvent::SoundCue { act, animal, .. } = *ev {
                let _ = events_tx.send(KWinEvent::SoundCue(act as i32, animal as i32));
            }
        }

        let elapsed = start_time.elapsed().as_secs_f32();
        let draw_dot = snap.show_dot && frame.show_dot != 0;
        let opacity = snap.opacity as f32;

        for out in &mut wl_state.outputs {
            if !out.configured || provider.is_fullscreen_on_monitor(&out.name) {
                out.detach_and_release_egl(&gl.egl_inst, gl.display);
                continue;
            }
            gl.render_output(
                out,
                &engine,
                &frame,
                &mut fx,
                &snap.picture_path,
                &snap.says_text,
                last_cursor.0 as f32,
                last_cursor.1 as f32,
                draw_dot,
                snap.look_red,
                opacity,
                elapsed,
            );
        }

        let _ = conn.flush();

        // Adaptive frame pacing: native refresh rate (up to 240Hz) active, throttled when idle/sleep
        let target_fps = frame.want_fps.clamp(15, engine.max_fps());
        let budget = Duration::from_secs_f64(1.0 / (target_fps as f64));
        if let Some(rem) = budget.checked_sub(frame_start.elapsed()) {
            std::thread::sleep(rem);
        }
    }

    for out in &mut wl_state.outputs {
        out.detach_and_release_egl(&gl.egl_inst, gl.display);
    }
    let _ = conn.flush();
}
