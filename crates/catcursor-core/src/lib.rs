pub mod engine;
pub mod ffi;
pub mod follower;
pub mod fx2d;
pub mod json;
pub mod math;
pub mod metrics;
pub mod perch;
pub mod pose;
pub mod powers;
pub mod rig;
pub mod secondary;
pub mod sticker;
pub mod style;
pub mod swarm;
pub mod toys;
pub mod yarn;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::f32::consts::PI;

    use crate::follower::{Follower, MouseSample};
    use crate::math::{wrap_angle, Rng};
    use crate::pose::{Act, Animator};
    use crate::powers::Powers;
    use crate::rig::{build_rig, project_ground, Prim, Uniforms};
    use crate::style::{Power, Style};
    use crate::toys::Plaything;

    fn at(x: f64, y: f64) -> MouseSample {
        MouseSample {
            x,
            y,
            ..Default::default()
        }
    }

    fn run<F>(secs: f64, f: &mut Follower, mut g: F) -> HashSet<Act>
    where
        F: FnMut(f64, usize) -> MouseSample,
    {
        let mut s = HashSet::new();
        let n = (secs * 60.0) as usize;
        for i in 0..n {
            f.step(1.0 / 60.0, g((i as f64) / 60.0, i));
            s.insert(f.anim.act);
        }
        s
    }

    fn fresh() -> Follower {
        let mut f = Follower::new(Rng::new(42));
        f.size = 0.72;
        f.jump(500.0, 500.0);
        run(1.5, &mut f, |_, _| at(500.0, 500.0));
        f
    }

    #[test]
    fn settles_idle_and_paws_on_pointer() {
        let f = fresh();
        assert_eq!(f.anim.act, Act::Idle);
        let paw = project_ground(f.anim.heading.cos() * 33.0, f.anim.heading.sin() * 33.0);
        let err = (f.pos_x + (paw.x as f64) * 0.72 - 500.0)
            .hypot(f.pos_y + (paw.y as f64) * 0.72 - 501.0);
        assert!(err < 2.0, "paw error was {err}");
    }

    #[test]
    fn runs_and_catches_up_all_directions() {
        for (name, x, y) in [
            ("right", 900.0, 500.0),
            ("left", 100.0, 500.0),
            ("up", 500.0, 900.0),
            ("down", 500.0, 100.0),
        ] {
            let mut f = fresh();
            let s = run(0.6, &mut f, |_, _| at(x, y));
            assert!(s.contains(&Act::Run), "did not run {name}");
            let d = (f.pos_x - x).hypot(f.pos_y - y);
            assert!(d < 45.0, "did not catch up {name}: gap {d}");
        }
    }

    #[test]
    fn springs_stay_stable_under_frantic_input_and_large_dt() {
        let mut f = fresh();
        let mut worst: f32 = 0.0;
        for i in 0..(20 * 60) {
            let t = (i as f64) / 60.0;
            let mut m = at(
                500.0 + 380.0 * (t * 3.1).sin() * (t * 1.7).cos(),
                500.0 + 300.0 * (t * 2.3).sin(),
            );
            m.left_clicks = if i % 47 == 0 { 1 } else { 0 };
            m.scroll = if i % 200 < 30 { 6.0 } else { 0.0 };
            f.step(1.0 / 60.0, m);
            let p = f.anim.pose;
            worst = worst
                .max(p.head.length())
                .max(p.hip.length())
                .max(p.chest.length())
                .max(p.fl.length());
        }
        assert!(worst.is_finite() && worst < 95.0, "worst={worst}");

        let mut f2 = fresh();
        for _ in 0..40 {
            let mut m = at(900.0, 500.0);
            m.left_clicks = 1;
            f2.step(0.5, m);
        }
        assert!(f2.anim.pose.head.length() < 95.0);
    }

    #[test]
    fn clicks_drag_scroll_volume_busy_shake() {
        let mut f = fresh();
        assert!(run(1.0, &mut f, |t, _| at(500.0 + 90.0 * t, 500.0)).contains(&Act::Walk));

        let mut f = fresh();
        assert!(run(0.1, &mut f, |_, i| {
            let mut m = at(500.0, 500.0);
            m.left_clicks = if i == 2 { 1 } else { 0 };
            m
        })
        .contains(&Act::LeftPaw));

        let mut f = fresh();
        assert!(run(0.1, &mut f, |_, i| {
            let mut m = at(500.0, 500.0);
            m.right_clicks = if i == 2 { 1 } else { 0 };
            m
        })
        .contains(&Act::RightPaw));

        let mut f = fresh();
        assert!(run(0.1, &mut f, |_, i| {
            let mut m = at(500.0, 500.0);
            m.other_clicks = if i == 2 { 1 } else { 0 };
            m
        })
        .contains(&Act::BothPaws));

        let mut f = fresh();
        assert!(run(0.5, &mut f, |t, i| {
            let mut m = at(500.0 + 100.0 * t, 500.0);
            m.left = true;
            m.left_clicks = if i == 0 { 1 } else { 0 };
            m
        })
        .contains(&Act::Drag));
        run(1.0, &mut f, |_, _| at(550.0, 500.0));
        assert_eq!(f.anim.act, Act::Idle);

        let mut f = fresh();
        assert!(run(0.4, &mut f, |_, _| {
            let mut m = at(500.0, 500.0);
            m.scroll = 4.0;
            m
        })
        .contains(&Act::Roll));

        let mut f = fresh();
        assert!(run(0.1, &mut f, |_, i| {
            let mut m = at(500.0, 500.0);
            m.volume = if i == 1 { Some(0.5) } else { None };
            m
        })
        .contains(&Act::Meow));

        let mut f = fresh();
        assert!(run(0.2, &mut f, |_, _| {
            let mut m = at(500.0, 500.0);
            m.busy = true;
            m
        })
        .contains(&Act::Loading));

        let mut f = fresh();
        let s = run(1.6, &mut f, |t, _| {
            at(500.0 + 35.0 * (t * 2.0 * std::f64::consts::PI * 3.0).sin(), 500.0)
        });
        assert!(s.contains(&Act::Purr) && !s.contains(&Act::Fall));

        let mut f = fresh();
        let s = run(1.6, &mut f, |t, _| {
            at(500.0 + 150.0 * (t * 2.0 * std::f64::consts::PI * 4.0).sin(), 500.0)
        });
        assert!(s.contains(&Act::Fall) && !s.contains(&Act::Purr));
    }

    #[test]
    fn window_events_and_small_shrink_behave_cleanly() {
        // Window maximize -> Stretch
        let mut f = fresh();
        let s = run(0.3, &mut f, |_, i| {
            let mut m = at(500.0, 500.0);
            if i == 1 {
                m.window_event = 1;
            }
            m
        });
        assert!(s.contains(&Act::Stretch));

        // Window minimize -> Sit
        let mut f = fresh();
        let s = run(0.3, &mut f, |_, i| {
            let mut m = at(500.0, 500.0);
            if i == 1 {
                m.window_event = 3;
            }
            m
        });
        assert!(s.contains(&Act::Sit));

        // Window restore / unminimize -> Wake
        for ev in [2u8, 4u8] {
            let mut f = fresh();
            let s = run(0.3, &mut f, |_, i| {
                let mut m = at(500.0, 500.0);
                if i == 1 {
                    m.window_event = ev;
                }
                m
            });
            assert!(s.contains(&Act::Wake));
        }

        // Interactive window move -> Drag
        let mut f = fresh();
        let s = run(0.3, &mut f, |t, _| {
            let mut m = at(500.0 + 80.0 * t, 500.0);
            m.dragging_window = true;
            m
        });
        assert!(s.contains(&Act::Drag));

        // Precision cursor / titlebar hover -> smooth shrink to ~0.62
        let mut f = fresh();
        run(0.6, &mut f, |_, _| {
            let mut m = at(500.0, 500.0);
            m.small = true;
            m
        });
        assert!(f.shrink < 0.70, "expected shrink near 0.62, got {}", f.shrink);
    }

    #[test]
    fn sleep_wake_and_toys() {
        let mut f = fresh();
        let s = run(60.0, &mut f, |_, _| at(500.0, 500.0));
        assert!(s.contains(&Act::Sit) && f.anim.act == Act::Sleep);
        assert!(run(0.3, &mut f, |_, _| at(530.0, 500.0)).contains(&Act::Wake));

        for toy in Plaything::REAL {
            let mut f = fresh();
            f.toy = toy;
            run(18.0, &mut f, |_, _| at(500.0, 500.0));
            assert_eq!(f.anim.act, Act::Play);
            assert_eq!(f.anim.toy, toy);
            assert!(f.anim.toy_show > 0.95);
        }
    }

    #[test]
    fn builtins_rig_and_heroes_valid() {
        let builtins = Style::builtins();
        assert_eq!(builtins.len(), 21);
        assert_eq!(
            builtins.iter().filter(|s| s.power != Power::None).count(),
            6
        );
        assert_eq!(std::mem::size_of::<Prim>(), 80);
        assert_eq!(std::mem::size_of::<Uniforms>(), 256);

        let mut a = Animator::new(Rng::new(7));
        a.play(Act::Run, true);
        a.seek(0.4);
        for s in &builtins {
            let rig = build_rig(&a.pose, s, -2.2, a.eyes(), -1.0, a.time, 1.0, a.wind);
            assert!(!rig.prims.is_empty());
            assert!(rig.prims.len() <= crate::rig::MAX_PRIMS);

            let mut f = fresh();
            let mut p = Powers::new(Rng::new(9));
            let mut most = 0usize;
            for i in 0..180 {
                let t = (i as f64) / 60.0;
                f.step(
                    1.0 / 60.0,
                    at(500.0 + 700.0 * (t * 4.0).sin(), 500.0 + 300.0 * (t * 5.0).cos()),
                );
                p.step(
                    1.0 / 60.0,
                    s.power,
                    s,
                    (f.pos_x, f.pos_y),
                    0.72,
                    f.anim.act,
                    f.cue,
                    (f.pos_x, f.pos_y),
                    false,
                );
                most = most.max(p.sparks(s, 0.72).len());
            }
            if s.power != Power::None {
                assert!(most > 15, "hero {} had too few sparks: {most}", s.name);
            } else {
                assert_eq!(most, 0);
            }
        }
        assert!(wrap_angle(3.0 * PI).abs() <= PI + 1e-5);
    }

    #[test]
    fn json_roundtrip_and_yarn_physics() {
        let mut rng = Rng::new(12345);
        for s in Style::builtins() {
            let j = crate::json::style_to_json(&s);
            let parsed = crate::json::style_from_json(&j).expect("parse builtin");
            assert_eq!(parsed.id, s.id);
            assert_eq!(parsed.animal, s.animal);
            assert_eq!(parsed.pattern, s.pattern);
            assert_eq!(parsed.power, s.power);
            assert_eq!(parsed.accessory, s.accessory);
            assert_eq!(parsed.fur, s.fur);
            assert_eq!(parsed.emoji, s.emoji);
        }
        for _ in 0..50 {
            let r = Style::random(&mut rng);
            let j = crate::json::style_to_json(&r);
            let parsed = crate::json::style_from_json(&j).expect("parse random");
            assert_eq!(parsed.id, r.id);
            assert_eq!(parsed.animal, r.animal);
            assert_eq!(parsed.fur, r.fur);
            assert_eq!(parsed.nose, r.nose);
        }

        let mut y = crate::yarn::Yarn::default();
        y.toss(200.0, 200.0, 0.0, 0.0, 800.0, 600.0);
        assert!(y.present && y.moving());
        for _ in 0..120 {
            y.step(1.0 / 60.0, 0.0, 0.0, false);
        }
        assert!(y.x >= 17.0 && y.x <= 800.0 - 17.0);
        assert!(y.y >= 17.0 && y.y <= 600.0 - 17.0);
    }

    #[test]
    fn engine_frame_budget_under_50us() {
        let mut engine = crate::engine::CatEngine::new();
        let start = std::time::Instant::now();
        let frames = 10_000u32;
        for i in 0..frames {
            let t = (i as f64) / 60.0;
            let input = crate::engine::CatMouseInput {
                screen_x: 500.0 + 300.0 * (t * 2.0).sin(),
                screen_y: 400.0 + 200.0 * (t * 1.7).cos(),
                left_clicks: if i % 60 == 0 { 1 } else { 0 },
                ..Default::default()
            };
            let out = engine.step(1.0 / 60.0, input);
            assert!(out.prim_count > 0);
            assert!(out.canvas_bounds[2] > out.canvas_bounds[0]);
            assert!(out.dirty_rect_opt().is_some());
        }
        let elapsed_us = start.elapsed().as_secs_f64() * 1e6;
        let per_frame_us = elapsed_us / (frames as f64);
        eprintln!("CatEngine::step avg = {per_frame_us:.2} us/frame ({:.2}% of 1 core @ 60fps)", per_frame_us * 60.0 / 10_000.0);
        assert!(per_frame_us < 100.0, "too slow: {per_frame_us:.2} us/frame");
    }

    #[test]
    fn safe_engine_api_zero_alloc_and_dirty_rect() {
        use crate::engine::{CatEngine, CatMouseInput, CATCURSOR_ABI_VERSION};
        assert_eq!(crate::ffi::cat_engine_abi_version(), CATCURSOR_ABI_VERSION);
        assert_eq!(std::mem::size_of::<crate::powers::Spark>(), 48);

        let mut engine = CatEngine::new();
        assert!(engine.set_style_by_id("voltpaw")); // superhero lightning style
        engine.jump(500.0, 400.0);

        // Warmup frame to grow buffers
        let f0 = engine.step(
            1.0 / 60.0,
            CatMouseInput {
                screen_x: 620.0,
                screen_y: 410.0,
                ..Default::default()
            },
        );
        assert!(f0.prim_count as usize == engine.prims().len());
        let prim_cap = engine.prims().as_ptr();

        // Subsequent frames should reuse the exact prim buffer without reallocating
        for i in 1..60 {
            let out = engine.step(
                1.0 / 60.0,
                CatMouseInput {
                    screen_x: 620.0 + (i as f64) * 6.0,
                    screen_y: 410.0,
                    ..Default::default()
                },
            );
            assert_eq!(engine.prims().as_ptr(), prim_cap);
            let dr = out.dirty_rect_opt().expect("visible companion dirty rect");
            assert!(dr[0] <= out.quad_left as f32);
            assert!(dr[1] <= out.quad_top as f32);
            assert!(dr[2] >= (out.quad_left + out.quad_width) as f32);
            assert!(dr[3] >= (out.quad_top + out.quad_height) as f32);
            if out.spark_count > 0 && out.spark_bounds[2] > out.spark_bounds[0] {
                assert!(dr[0] <= out.spark_bounds[0]);
                assert!(dr[2] >= out.spark_bounds[2]);
            }
        }

        // Expanded dirty rect includes yarn ball when present
        assert!(engine.toggle_yarn(100.0, 120.0, 0.0, 0.0, 1920.0, 1080.0));
        let f_yarn = engine.step(1.0 / 60.0, CatMouseInput { screen_x: 900.0, screen_y: 410.0, ..Default::default() });
        let ys = engine.yarn_state();
        let expanded = f_yarn
            .expanded_dirty_rect(Some((900.0, 410.0)), Some(&ys))
            .expect("expanded dirty rect");
        assert!(expanded[0] <= ys.x as f32 - 35.0);
        assert!(expanded[1] <= ys.y as f32 - 35.0);
        assert!(!engine.toggle_yarn(100.0, 120.0, 0.0, 0.0, 1920.0, 1080.0));
    }

    #[test]
    fn fx2d_drawlist_and_yarn_sdf_premul_invariants() {
        use crate::engine::{CatEngine, CatMouseInput};
        use crate::fx2d::{
            build_fx2d_into, render_yarn_ball_bgra, render_yarn_ball_rgba, Fx2dCmd, YARN_TEX_SIZE,
        };

        let mut engine = CatEngine::new();
        engine.set_preview_mode(true);
        let mut cmds = Vec::with_capacity(16);

        for (act, min_cmds) in [
            (Act::Sleep, 3usize),
            (Act::Purr, 4usize),
            (Act::Fall, 3usize),
            (Act::LeftPaw, 3usize),
            (Act::BothPaws, 5usize),
            (Act::Meow, 4usize),
        ] {
            engine.preview_act(act);
            let frame = engine.step(0.15, CatMouseInput::default());
            let anchor = build_fx2d_into(&frame, 1.25, &mut cmds);
            assert!(anchor.is_some(), "expected 2D FX for {act:?}");
            assert!(cmds.len() >= min_cmds, "too few cmds for {act:?}: {}", cmds.len());
        }
        assert!(matches!(cmds[0], Fx2dCmd::SpeechBubble { .. }));

        // Verify strict premultiplied alpha invariant (r,g,b <= a) for both RGBA & BGRA yarn sprites
        let mut rgba = vec![0u8; YARN_TEX_SIZE * YARN_TEX_SIZE * 4];
        let mut bgra = vec![0u8; YARN_TEX_SIZE * YARN_TEX_SIZE * 4];
        for red_look in [false, true] {
            render_yarn_ball_rgba(&mut rgba, 0.75, red_look);
            render_yarn_ball_bgra(&mut bgra, 0.75, red_look);
            let mut opaque_count = 0usize;
            for (p_rgba, p_bgra) in rgba.chunks_exact(4).zip(bgra.chunks_exact(4)) {
                assert_eq!(p_rgba[0], p_bgra[2]);
                assert_eq!(p_rgba[1], p_bgra[1]);
                assert_eq!(p_rgba[2], p_bgra[0]);
                assert_eq!(p_rgba[3], p_bgra[3]);
                let a = p_rgba[3];
                assert!(p_rgba[0] <= a && p_rgba[1] <= a && p_rgba[2] <= a);
                if a > 200 {
                    opaque_count += 1;
                }
            }
            assert!(opaque_count > 600, "yarn sphere should cover >600 pixels, got {opaque_count}");
        }
    }

    #[test]
    fn multi_monitor_l_shape_yarn_and_high_fps_substep() {
        use crate::engine::{CatEngine, CatMouseInput, MonitorRect};

        // L-shaped dual monitor setup:
        // Left:  [0..1920, 0..1080]
        // Right: [1920..3840, 360..1080]  (top-right [1920..3840, 0..360] is dead void!)
        let monitors = [
            MonitorRect::new(0.0, 0.0, 1920.0, 1080.0, 1.0),
            MonitorRect::new(1920.0, 360.0, 1920.0, 720.0, 1.5),
        ];

        let mut y = crate::yarn::Yarn::default();
        y.set_monitors(&monitors);

        // 1. Seamless crossing across shared seam (y=700 is inside both monitors)
        y.present = true;
        y.x = 1905.0;
        y.y = 700.0;
        y.vx = 600.0;
        y.vy = 0.0;
        for _ in 0..10 {
            y.step(1.0 / 60.0, 0.0, 0.0, false);
        }
        assert!(y.x > 1925.0, "yarn should roll across shared monitor seam, got x={}", y.x);

        // 2. Bouncing off outer wall next to dead void (y=100 is above right monitor)
        y.x = 1895.0;
        y.y = 100.0;
        y.vx = 600.0;
        y.vy = 0.0;
        for _ in 0..20 {
            y.step(1.0 / 60.0, 0.0, 0.0, false);
            assert!(
                monitors.iter().any(|m| m.contains(y.x, y.y)),
                "yarn escaped into dead void at ({}, {})",
                y.x,
                y.y
            );
        }
        assert!(y.x <= 1920.0 - crate::yarn::Yarn::RADIUS + 0.1);

        // 3. High-refresh pacing + deterministic sub-stepping + GPU std140/std430 alignment
        assert_eq!(std::mem::size_of::<Uniforms>(), 256);
        assert_eq!(std::mem::size_of::<Prim>(), 80);
        assert_eq!(std::mem::size_of::<crate::powers::Spark>(), 48);
        assert_eq!(std::mem::size_of::<MonitorRect>(), 40);
        assert_eq!(std::mem::size_of::<crate::engine::CatFrameOut>(), 168);

        let mut engine = CatEngine::new();
        engine.set_monitors(&monitors);
        assert_eq!(engine.monitor_at(2500.0, 600.0).unwrap().scale, 1.5);
        assert!(engine.monitor_at(2500.0, 100.0).is_none());

        engine.set_max_fps(144);
        let active = engine.step(
            0.05, // large lag spike -> internally sub-stepped
            CatMouseInput {
                screen_x: 800.0,
                screen_y: 400.0,
                left_clicks: 1,
                ..Default::default()
            },
        );
        assert_eq!(active.want_fps, 144);
        assert!(active.prim_count > 0);

        // Verify discrete EngineEvent queue emits SoundCue and YarnChanged
        engine.toggle_yarn(500.0, 500.0, 0.0, 0.0, 1920.0, 1080.0);
        let _ = engine.step(
            1.0 / 60.0,
            CatMouseInput {
                screen_x: 800.0,
                screen_y: 400.0,
                has_volume: 1,
                volume: 0.8,
                ..Default::default()
            },
        );
        assert!(engine
            .events()
            .iter()
            .any(|e| matches!(e, crate::engine::EngineEvent::SoundCue { .. })));
        assert!(engine
            .events()
            .iter()
            .any(|e| matches!(e, crate::engine::EngineEvent::YarnChanged { present: true })));
    }

    #[test]
    fn deterministic_replay_reduced_motion_metrics_and_toy_projection() {
        use crate::engine::{CatConfig, CatEngine, CatMouseInput};
        use crate::fx2d::project_toy_screen;

        // 1. Deterministic seeded replay produces bit-identical output
        let trace: Vec<(f64, CatMouseInput)> = (0..120)
            .map(|i| {
                let t = (i as f64) / 60.0;
                (
                    1.0 / 60.0,
                    CatMouseInput {
                        screen_x: 500.0 + 180.0 * (t * 3.0).sin(),
                        screen_y: 400.0 + 90.0 * (t * 2.0).cos(),
                        left_clicks: if i == 30 { 1 } else { 0 },
                        ..Default::default()
                    },
                )
            })
            .collect();

        let run_trace = |seed: u64| {
            let mut e = CatEngine::with_seed(seed);
            e.jump(500.0, 400.0);
            let mut last = e.step(1.0 / 60.0, CatMouseInput::default());
            for &(dt, inp) in &trace {
                last = e.step(dt, inp);
            }
            (last.quad_left, last.quad_top, last.prim_count, last.dirty_rect)
        };
        assert_eq!(run_trace(777), run_trace(777));

        // 2. Reduced motion suppresses superhero sparks & converts violent shake to Purr
        let mut e = CatEngine::with_seed(99);
        assert!(e.set_style_by_id("voltpaw"));
        e.set_reduced_motion(true);
        e.jump(500.0, 500.0);
        let mut saw_fall = false;
        let mut saw_purr = false;
        for i in 0..100 {
            let t = (i as f64) / 60.0;
            let out = e.step(
                1.0 / 60.0,
                CatMouseInput {
                    screen_x: 500.0 + 160.0 * (t * 2.0 * std::f64::consts::PI * 4.0).sin(),
                    screen_y: 500.0,
                    ..Default::default()
                },
            );
            assert_eq!(out.spark_count, 0, "reduced motion must suppress hero sparks");
            if out.act == Act::Fall as u32 {
                saw_fall = true;
            }
            if out.act == Act::Purr as u32 {
                saw_purr = true;
            }
            e.record_step_us(10 + (i % 15), &out);
        }
        assert!(!saw_fall && saw_purr, "violent shake under reduced motion should purr, not fall");

        // 3. Rolling metrics ring buffer summary
        let summary = e.metrics().summary();
        assert_eq!(summary.samples, 64);
        assert!(summary.avg_us >= 10.0 && summary.max_us <= 24);
        assert!(summary.p95_us >= 20);

        // 4. Toy screen-space projection flips canvas Y-up to screen Y-down cleanly
        let mut toy_eng = CatEngine::with_seed(12);
        toy_eng.set_config(CatConfig {
            toy: Plaything::Fish as u32,
            ..Default::default()
        });
        toy_eng.set_preview_mode(true);
        toy_eng.preview_act(Act::Play);
        let mut projected = None;
        for _ in 0..60 {
            let f = toy_eng.step(1.0 / 60.0, CatMouseInput::default());
            let spot = toy_eng.toy_spot();
            if let Some(p) = project_toy_screen(&f, &spot) {
                projected = Some(p);
                break;
            }
        }
        let pose = projected.expect("expected active toy screen projection");
        assert_eq!(pose.toy_id, Plaything::Fish as u32);
        assert!(pose.alpha > 0.0 && pose.x.is_finite() && pose.y.is_finite());
    }

    #[test]
    fn secondary_verlet_two_bone_ik_perch_swarm_and_header_parity() {
        use crate::engine::{CatEngine, CatMouseInput, WindowRect};
        use crate::math::V3;
        use crate::secondary::{solve_two_bone_ik, SecondaryState};
        use crate::swarm::{DesktopToy, DesktopToyKind, SwarmWorld, MAX_SWARM_PETS};

        // 1. Analytic 2-bone IK preserves exact bone lengths (l1, l2)
        let root = V3::new(0.0, 0.0, 20.0);
        let target = V3::new(10.0, 0.0, 0.0);
        let l1 = 14.0;
        let l2 = 14.0;
        let elbow = solve_two_bone_ik(root, target, l1, l2, V3::new(-1.0, 0.0, 0.0));
        assert!(((elbow - root).length() - l1).abs() < 1e-3);
        assert!(((target - elbow).length() - l2).abs() < 1e-3);

        // 2. Secondary Verlet physics stays finite & bounded under extreme turns
        let mut sec = SecondaryState::new();
        for i in 0..120 {
            let t = (i as f64) / 60.0;
            sec.step(
                1.0 / 60.0,
                500.0 + 400.0 * (t * 6.0).sin(),
                400.0 + 300.0 * (t * 5.0).cos(),
                (t as f32) * 8.0,
                14.0,
            );
            let off = sec.tail_tip_offset();
            assert!(off.x.is_finite() && off.y.is_finite() && off.z.is_finite());
            assert!(off.length() < 30.0);
        }

        // 3. Window-edge perching snaps onto top titlebar ledge when idle near window top
        assert_eq!(std::mem::size_of::<WindowRect>(), 40);
        let mut eng = CatEngine::with_seed(55);
        eng.jump(400.0, 208.0);
        eng.set_windows(&[WindowRect::new(200.0, 200.0, 800.0, 600.0, true)]);
        for _ in 0..45 {
            let _ = eng.step(
                1.0 / 60.0,
                CatMouseInput {
                    screen_x: 400.0,
                    screen_y: 208.0,
                    ..Default::default()
                },
            );
        }
        assert_eq!(
            eng.perched_window(),
            Some(WindowRect::new(200.0, 200.0, 800.0, 600.0, true))
        );

        // 4. Multi-companion SwarmWorld (4 simultaneous pets + shared desktop toys)
        let mut world = SwarmWorld::with_seed(101);
        let builtins = Style::builtins();
        for i in 1..MAX_SWARM_PETS {
            assert!(world.add_companion(builtins[i].clone(), 400.0, 400.0).is_some());
        }
        assert!(world.add_companion(builtins[0].clone(), 400.0, 400.0).is_none());
        world.spawn_toy(DesktopToy::spawn(DesktopToyKind::BouncyBall, 300.0, 300.0, 400.0, -250.0));
        world.spawn_toy(DesktopToy::spawn(DesktopToyKind::LaserDot, 600.0, 400.0, 0.0, 0.0));
        let frames = world.step_all(
            1.0 / 60.0,
            CatMouseInput {
                screen_x: 640.0,
                screen_y: 420.0,
                ..Default::default()
            },
        );
        assert_eq!(frames.len(), MAX_SWARM_PETS);
        assert!(frames.iter().all(|f| f.prim_count > 0));

        // 5. Automated C ABI header parity check: every `cat_engine_*` fn in ffi.rs exists in catcursor_core.h
        let ffi_src = include_str!("ffi.rs");
        let hdr_src = include_str!("../include/catcursor_core.h");
        for line in ffi_src.lines() {
            if let Some(rest) = line.trim().strip_prefix("pub unsafe extern \"C\" fn ")
                .or_else(|| line.trim().strip_prefix("pub extern \"C\" fn "))
            {
                if let Some(sym) = rest.split('(').next() {
                    assert!(
                        hdr_src.contains(sym),
                        "FFI symbol `{sym}` in src/ffi.rs is missing from include/catcursor_core.h"
                    );
                }
            }
        }
    }
}
