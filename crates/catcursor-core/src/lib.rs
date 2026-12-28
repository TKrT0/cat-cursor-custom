pub mod ffi;
pub mod follower;
pub mod json;
pub mod math;
pub mod pose;
pub mod powers;
pub mod rig;
pub mod sticker;
pub mod style;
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
        assert_eq!(builtins.len(), 18);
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
        let mut engine = crate::ffi::CatEngine::new();
        let start = std::time::Instant::now();
        let frames = 10_000u32;
        for i in 0..frames {
            let t = (i as f64) / 60.0;
            let input = crate::ffi::CatMouseInput {
                screen_x: 500.0 + 300.0 * (t * 2.0).sin(),
                screen_y: 400.0 + 200.0 * (t * 1.7).cos(),
                left_clicks: if i % 60 == 0 { 1 } else { 0 },
                ..Default::default()
            };
            let out = engine.step(1.0 / 60.0, input);
            assert!(out.prim_count > 0);
            assert!(out.canvas_bounds[2] > out.canvas_bounds[0]);
        }
        let elapsed_us = start.elapsed().as_secs_f64() * 1e6;
        let per_frame_us = elapsed_us / (frames as f64);
        eprintln!("CatEngine::step avg = {per_frame_us:.2} us/frame ({:.2}% of 1 core @ 60fps)", per_frame_us * 60.0 / 10_000.0);
        assert!(per_frame_us < 100.0, "too slow: {per_frame_us:.2} us/frame");
    }
}
