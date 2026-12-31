use std::f32::consts::PI;

use crate::math::{wrap_angle, Rng};
use crate::pose::{Act, Animator};
use crate::rig::project_ground;
use crate::toys::Plaything;

#[derive(Clone, Copy, Debug, Default)]
pub struct MouseSample {
    pub x: f64,
    pub y: f64, // Simulation space: Y up (caller negates Y-down screen coords)
    pub left: bool,
    pub right: bool,
    pub other: bool,
    pub left_clicks: i32,
    pub right_clicks: i32,
    pub other_clicks: i32,
    pub scroll: f64,
    pub volume: Option<f32>,
    pub busy: bool,
    pub small: bool,
    pub typed: bool,
    pub dragging_window: bool,
    pub window_event: u8, // 0=none, 1=maximized, 2=restored, 3=minimized, 4=unminimized
}

pub struct Follower {
    pub anim: Animator,
    pub pos_x: f64,
    pub pos_y: f64,
    pub size: f64,
    pub dpi_scale: f64,
    pub reduced_motion: bool,
    pub allow_sleep: bool,
    pub toy: Plaything,
    pub shrink: f64,
    pub idle: f64,
    pub gap: f64,
    pub cue: Option<Act>,
    pub calm: f64,
    last: Option<(f64, f64)>,
    trail: Option<(f64, f64)>,
    velocity: f64,
    wanted: f32,
    down_at: Option<(f64, f64)>,
    dragging: bool,
    scroll_idle: f64,
    reversals: Vec<(f64, f64)>,
    dir_x: f64,
    run_x: f64,
    run_start: f64,
    clock: f64,
    cooldown: f64,
    next_stretch: f64,
    play_from: f64,
    play_for: f64,
    rng: Rng,
}

impl Default for Follower {
    fn default() -> Self {
        Self::new(Rng::from_time())
    }
}

impl Follower {
    pub fn new(mut rng: Rng) -> Self {
        let anim_rng = Rng::new(rng.next_u64());
        Self {
            anim: Animator::new(anim_rng),
            pos_x: 400.0,
            pos_y: 400.0,
            size: 1.0,
            dpi_scale: 1.0,
            reduced_motion: false,
            allow_sleep: true,
            toy: Plaything::None,
            shrink: 1.0,
            idle: 0.0,
            gap: 0.0,
            cue: None,
            calm: 0.0,
            last: None,
            trail: None,
            velocity: 0.0,
            wanted: -2.3,
            down_at: None,
            dragging: false,
            scroll_idle: 9.0,
            reversals: Vec::new(),
            dir_x: 0.0,
            run_x: 0.0,
            run_start: 0.0,
            clock: 0.0,
            cooldown: 0.0,
            next_stretch: 14.0,
            play_from: 12.0,
            play_for: 15.0,
            rng,
        }
    }

    pub fn jump(&mut self, x: f64, y: f64) {
        self.pos_x = x;
        self.pos_y = y;
        self.last = Some((x, y));
    }

    pub fn step(&mut self, dt: f64, m: MouseSample) {
        self.clock += dt;
        self.cooldown -= dt;
        self.cue = None;

        let (from_x, from_y) = self.last.unwrap_or((m.x, m.y));
        self.last = Some((m.x, m.y));
        let dx = m.x - from_x;
        let moved = dx.hypot(m.y - from_y);
        let was_idle = self.idle;

        if moved > 0.5
            || (m.left_clicks + m.right_clicks + m.other_clicks) > 0
            || m.scroll != 0.0
            || m.dragging_window
            || m.window_event != 0
        {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
        if self.idle < was_idle {
            self.next_stretch = self.rng.range_f64(12.0, 17.0);
        }
        if self.idle == 0.0 || m.typed {
            if self.calm > 0.0 {
                self.play_from = self.rng.range_f64(11.0, 14.0);
                self.play_for = self.rng.range_f64(14.0, 20.0);
            }
            self.calm = 0.0;
        } else {
            self.calm += dt;
        }

        let target_shrink = if m.small { 0.62 } else { 1.0 };
        self.shrink += (target_shrink - self.shrink) * (1.0 - (-12.0 * dt).exp());
        let k = self.size * self.shrink;
        let act = self.anim.act;

        // Shake detection: quick left-right reversals. Speed distinguishes petting (purr) from shaking (fall).
        // Normalize physical-pixel inputs by `dpi_scale` (1.0 on logical Wayland/macOS, >1.0 on Win32 HiDPI).
        let dpi = self.dpi_scale.clamp(0.5, 4.0);
        if dx != 0.0 {
            if dx * self.dir_x < 0.0 {
                if self.run_x.abs() > 14.0 * dpi && self.clock - self.run_start < 0.6 {
                    let spd = self.run_x.abs() / (self.clock - self.run_start).max(0.01);
                    self.reversals.push((self.clock, spd));
                }
                self.run_x = 0.0;
                self.run_start = self.clock;
            }
            if self.run_x == 0.0 {
                self.run_start = self.clock - dt;
            }
            self.run_x += dx;
            self.dir_x = dx;
        }
        let now_clock = self.clock;
        self.reversals.retain(|&(at, _)| now_clock - at <= 1.3);
        let mut shake: Option<Act> = None;
        if self.reversals.len() >= 5 && self.cooldown <= 0.0 && !m.left {
            let avg_v: f64 =
                self.reversals.iter().map(|&(_, s)| s).sum::<f64>() / (self.reversals.len() as f64);
            let dizzy = avg_v > 1100.0 * dpi && !self.reduced_motion;
            shake = Some(if dizzy { Act::Fall } else { Act::Purr });
            self.reversals.clear();
            self.cooldown = 3.0;
        }

        // Heading & pursuit
        let reach: f32 = 33.0;
        let paw = |h: f32| -> (f64, f64) {
            let g = project_ground(h.cos() * reach, h.sin() * reach);
            ((g.x as f64) * k, (g.y as f64) * k - 1.0)
        };
        let to_x = m.x - self.pos_x;
        let to_y = m.y - self.pos_y;
        let dist = to_x.hypot(to_y);

        let (tail_x, tail_y) = self.trail.unwrap_or((m.x, m.y));
        let pull_x = m.x - tail_x;
        let pull_y = m.y - tail_y;
        let leash = pull_x.hypot(pull_y);
        let reach_leash = 12.0 * k;
        self.trail = Some((tail_x, tail_y));

        if leash > reach_leash {
            self.trail = Some((
                m.x - pull_x / leash * reach_leash,
                m.y - pull_y / leash * reach_leash,
            ));
            self.wanted = ((pull_y as f32) / 0.62).atan2(pull_x as f32);
        } else if self.idle > 0.35 && !m.left && act != Act::Fall && act != Act::Purr {
            self.wanted = if self.wanted.cos() <= 0.0 { -2.35 } else { -0.8 };
        }

        let locked = (act == Act::Fall || act == Act::Purr) && !self.anim.finished();
        if !locked {
            let mut turn = wrap_angle(self.wanted - self.anim.heading);
            if turn.abs() > 2.2
                && self.wanted.sin() < 0.4
                && (self.anim.heading + turn * 0.5).sin() > 0.1
            {
                turn -= if turn > 0.0 { 2.0 * PI } else { -2.0 * PI };
            }
            let max_turn = (dt as f32) * 15.0;
            let now_turn = (turn * (1.0 - (-18.0 * dt as f32).exp())).clamp(-max_turn, max_turn);
            self.anim.heading = wrap_angle(self.anim.heading + now_turn);
            self.anim.turn_rate +=
                (now_turn / (dt as f32) - self.anim.turn_rate) * (1.0 - (-20.0 * dt as f32).exp());
        } else {
            self.anim.turn_rate = 0.0;
        }

        let (qx, qy) = paw(self.anim.heading);
        let goal_x = m.x - qx;
        let goal_y = m.y - qy;
        let ex = goal_x - self.pos_x;
        let ey = goal_y - self.pos_y;
        let err = ex.hypot(ey);
        self.gap = dist;

        let mut speed = 0.0;
        let pull_in = if locked {
            (1.0 - 90.0 / err.max(1.0)).max(0.0)
        } else {
            1.0
        };
        if pull_in > 0.0 {
            let f = (1.0 - (-(if m.left { 22.0 } else { 11.0 }) * dt).exp()) * pull_in;
            self.pos_x += ex * f;
            self.pos_y += ey * f;
            speed = err * f / dt;
        }

        let unit = speed / k;
        let push = (unit - self.velocity) * (1.0 - (-9.0 * dt).exp());
        self.velocity += push;
        self.anim.push = ((push / dt) as f32 / 2200.0).clamp(-1.0, 1.0);

        // Action priority selection
        self.anim.held = m.left || m.right || m.other || m.dragging_window;
        if m.left_clicks > 0 {
            self.down_at = Some((m.x, m.y));
        }
        if !m.left && !m.dragging_window {
            self.down_at = None;
            self.dragging = false;
        } else if m.dragging_window {
            self.dragging = true;
        } else if let Some((dx0, dy0)) = self.down_at {
            if (m.x - dx0).hypot(m.y - dy0) > 6.0 {
                self.dragging = true;
            }
        }
        self.scroll_idle = if m.scroll != 0.0 {
            0.0
        } else {
            self.scroll_idle + dt
        };
        let moving = unit > 26.0 || err > 9.0 * k;

        if let Some(s) = shake {
            if s == Act::Fall {
                self.anim.heading = if self.anim.heading.cos() <= 0.0 {
                    -2.75
                } else {
                    -0.4
                };
                self.wanted = self.anim.heading;
            }
            self.anim.play(s, true);
            self.cue = Some(s);
        } else if (m.left_clicks > 0 && m.right_clicks > 0)
            || (m.left && m.right_clicks > 0)
            || (m.right && m.left_clicks > 0)
        {
            self.anim.play(Act::BothPaws, true);
            self.cue = Some(Act::BothPaws);
        } else if m.left_clicks > 0 {
            self.anim.play(Act::LeftPaw, true);
            self.cue = Some(Act::LeftPaw);
        } else if m.right_clicks > 0 {
            self.anim.play(Act::RightPaw, true);
            self.cue = Some(Act::RightPaw);
        } else if m.other_clicks > 0 {
            self.anim.play(Act::BothPaws, true);
            self.cue = Some(Act::BothPaws);
        } else if self.dragging {
            self.anim.play(Act::Drag, false);
        } else if m.window_event != 0 && act != Act::Fall && act != Act::Purr {
            match m.window_event {
                1 => self.anim.play(Act::Stretch, true), // Maximized
                2 => self.anim.play(Act::Wake, true),    // Unmaximized / Restored
                3 => self.anim.play(Act::Sit, false),    // Minimized
                4 => self.anim.play(Act::Wake, true),    // Unminimized
                _ => {}
            }
        } else if let Some(v) = m.volume {
            self.anim.loudness = v;
            let again = act == Act::Meow;
            self.anim.play(Act::Meow, true);
            self.cue = Some(Act::Meow);
            if again {
                self.anim.step(0.13);
            }
        } else if act.duration().is_some()
            && !self.anim.finished()
            && !(moving && (act == Act::Stretch || act == Act::Wake) && dist > 70.0 * k)
        {
            // Keep playing the timed move
        } else if self.scroll_idle < 0.32 && (m.scroll.abs() > 0.0 || act == Act::Roll) {
            if act != Act::Roll {
                self.cue = Some(Act::Roll);
            }
            self.anim.play(Act::Roll, false);
        } else if moving {
            if act == Act::Sleep && self.anim.t > 3.0 && dist < 90.0 * k {
                self.anim.play(Act::Wake, false);
            } else {
                let thresh = if act == Act::Run { 190.0 } else { 260.0 };
                self.anim.play(if unit > thresh { Act::Run } else { Act::Walk }, false);
            }
        } else if m.busy {
            self.anim.play(Act::Loading, false);
        } else if act == Act::Sleep && self.idle < 0.1 {
            self.anim.play(Act::Wake, false);
        } else if self.idle > (if self.toy == Plaything::None { 40.0 } else { 80.0 })
            && self.allow_sleep
        {
            self.anim.play(Act::Sleep, false);
        } else if self.toy != Plaything::None && self.calm > self.play_from {
            self.anim.toys = self.toy;
            if self.calm < self.play_from + self.play_for {
                self.anim.play(Act::Play, false);
            } else {
                self.play_from = self.calm + self.rng.range_f64(8.0, 14.0);
                self.play_for = self.rng.range_f64(14.0, 20.0);
                self.anim.play(Act::Sit, false);
            }
        } else if self.idle > 6.0 {
            if self.idle > self.next_stretch {
                self.next_stretch = self.idle + self.rng.range_f64(14.0, 24.0);
                self.anim.play(Act::Stretch, true);
            } else {
                self.anim.play(Act::Sit, false);
            }
        } else {
            self.anim.play(Act::Idle, false);
        }

        self.anim.gait = if self.anim.act == Act::Run {
            (unit as f32 / 120.0).clamp(2.0, 3.4)
        } else {
            (unit as f32 / 55.0).clamp(1.1, 2.6)
        };
        if m.scroll != 0.0 {
            let mag = ((m.scroll.abs() as f32) * 1.1 + 4.0).clamp(4.0, 16.0);
            self.anim.roll_speed = mag * if m.scroll > 0.0 { -1.0 } else { 1.0 };
        }
        self.anim.step(dt as f32);
    }
}
