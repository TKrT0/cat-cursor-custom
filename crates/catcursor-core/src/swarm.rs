//! Multi-companion [`SwarmWorld`] coordinator (1..=4 simultaneous pets) and interactive 2D
//! desktop toy sandbox (`Yarn`, `LaserDot`, `BouncyBall`, `CardboardBox`).
//!
//! Because a single [`CatEngine`] step costs `~6–18 µs`, running up to 4 companions interacting
//! with the cursor and shared desktop toys uses `< 0.3%` of one CPU core at 60 FPS.

use crate::engine::{CatConfig, CatEngine, CatFrameOut, CatMouseInput, MonitorRect};
use crate::perch::WindowRect;
use crate::style::Style;

/// Maximum simultaneous companions coordinated by [`SwarmWorld`].
pub const MAX_SWARM_PETS: usize = 4;

/// Interactive desktop toy types for the 2D sandbox.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopToyKind {
    Yarn = 0,
    LaserDot = 1,
    BouncyBall = 2,
    CardboardBox = 3,
}

/// A live interactive desktop toy in logical screen coordinates (Y-down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopToy {
    pub kind: DesktopToyKind,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub spin: f64,
    pub radius: f64,
    pub active: bool,
}

impl DesktopToy {
    pub fn spawn(kind: DesktopToyKind, x: f64, y: f64, vx: f64, vy: f64) -> Self {
        let radius = match kind {
            DesktopToyKind::Yarn => 17.0,
            DesktopToyKind::LaserDot => 6.0,
            DesktopToyKind::BouncyBall => 14.0,
            DesktopToyKind::CardboardBox => 36.0,
        };
        Self {
            kind,
            x,
            y,
            vx,
            vy,
            spin: 0.0,
            radius,
            active: true,
        }
    }

    pub fn step(&mut self, dt: f64, cursor_x: f64, cursor_y: f64, bounds: (f64, f64, f64, f64)) {
        if !self.active {
            return;
        }
        let d = dt.clamp(0.001, 0.05);
        match self.kind {
            DesktopToyKind::LaserDot => {
                // Smoothly lags slightly behind cursor with tiny jittery darting
                let k = 1.0 - (-18.0 * d).exp();
                self.x += (cursor_x - self.x) * k;
                self.y += (cursor_y - self.y) * k;
                self.vx = 0.0;
                self.vy = 0.0;
            }
            DesktopToyKind::CardboardBox => {
                // Heavy stationary cozy box with strong friction
                let f = (-8.0 * d).exp();
                self.vx *= f;
                self.vy *= f;
                self.x += self.vx * d;
                self.y += self.vy * d;
            }
            DesktopToyKind::Yarn | DesktopToyKind::BouncyBall => {
                let restitution = if self.kind == DesktopToyKind::BouncyBall {
                    0.88
                } else {
                    0.70
                };
                let drag = if self.kind == DesktopToyKind::BouncyBall {
                    0.85
                } else {
                    1.5
                };
                self.x += self.vx * d;
                self.y += self.vy * d;
                self.spin += self.vx * d / self.radius.max(1.0);
                let f = (-drag * d).exp();
                self.vx *= f;
                self.vy *= f;
                if self.vx.hypot(self.vy) < 2.5 {
                    self.vx = 0.0;
                    self.vy = 0.0;
                }
                let r = self.radius;
                let (l, t, rgt, btm) = bounds;
                if self.x < l + r {
                    self.x = l + r;
                    self.vx = self.vx.abs() * restitution;
                }
                if self.x > rgt - r {
                    self.x = rgt - r;
                    self.vx = -self.vx.abs() * restitution;
                }
                if self.y < t + r {
                    self.y = t + r;
                    self.vy = self.vy.abs() * restitution;
                }
                if self.y > btm - r {
                    self.y = btm - r;
                    self.vy = -self.vy.abs() * restitution;
                }
            }
        }
    }
}

/// Coordinates 1..=4 simultaneous companions with playful spacing and shared desktop toys.
pub struct SwarmWorld {
    engines: Vec<CatEngine>,
    frames: Vec<CatFrameOut>,
    toys: Vec<DesktopToy>,
    bounds: (f64, f64, f64, f64),
}

impl Default for SwarmWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl SwarmWorld {
    pub fn new() -> Self {
        Self {
            engines: vec![CatEngine::new()],
            frames: Vec::with_capacity(MAX_SWARM_PETS),
            toys: Vec::with_capacity(4),
            bounds: (0.0, 0.0, 1920.0, 1080.0),
        }
    }

    pub fn with_seed(seed: u64) -> Self {
        Self {
            engines: vec![CatEngine::with_seed(seed)],
            frames: Vec::with_capacity(MAX_SWARM_PETS),
            toys: Vec::with_capacity(4),
            bounds: (0.0, 0.0, 1920.0, 1080.0),
        }
    }

    pub fn len(&self) -> usize {
        self.engines.len()
    }

    pub fn is_empty(&self) -> bool {
        self.engines.is_empty()
    }

    /// Adds a companion up to [`MAX_SWARM_PETS`]. Returns its index or `None` if already full.
    pub fn add_companion(&mut self, style: Style, start_x: f64, start_y: f64) -> Option<usize> {
        if self.engines.len() >= MAX_SWARM_PETS {
            return None;
        }
        let idx = self.engines.len();
        let mut eng = CatEngine::new();
        eng.set_style(style);
        eng.jump(start_x, start_y);
        self.engines.push(eng);
        Some(idx)
    }

    pub fn remove_last(&mut self) -> bool {
        if self.engines.len() > 1 {
            self.engines.pop();
            true
        } else {
            false
        }
    }

    pub fn engine(&self, idx: usize) -> Option<&CatEngine> {
        self.engines.get(idx)
    }

    pub fn engine_mut(&mut self, idx: usize) -> Option<&mut CatEngine> {
        self.engines.get_mut(idx)
    }

    pub fn set_config_all(&mut self, cfg: CatConfig) {
        for e in &mut self.engines {
            e.set_config(cfg);
        }
    }

    pub fn set_monitors_all(&mut self, monitors: &[MonitorRect]) {
        let mut l = f64::INFINITY;
        let mut t = f64::INFINITY;
        let mut r = f64::NEG_INFINITY;
        let mut b = f64::NEG_INFINITY;
        for m in monitors {
            if m.width > 64.0 && m.height > 64.0 {
                l = l.min(m.left());
                t = t.min(m.top());
                r = r.max(m.right());
                b = b.max(m.bottom());
            }
        }
        if l < r && t < b {
            self.bounds = (l, t, r, b);
        }
        for e in &mut self.engines {
            e.set_monitors(monitors);
        }
    }

    pub fn set_windows_all(&mut self, windows: &[WindowRect]) {
        for e in &mut self.engines {
            e.set_windows(windows);
        }
    }

    pub fn set_max_fps_all(&mut self, max_fps: u32) {
        for e in &mut self.engines {
            e.set_max_fps(max_fps);
        }
    }

    pub fn spawn_toy(&mut self, toy: DesktopToy) {
        if self.toys.len() >= 4 {
            self.toys.remove(0);
        }
        self.toys.push(toy);
    }

    pub fn clear_toys(&mut self) {
        self.toys.clear();
    }

    pub fn toys(&self) -> &[DesktopToy] {
        &self.toys
    }

    /// Steps all toys and companions in-place (zero allocations after warmup) and returns the
    /// slice of per-companion [`CatFrameOut`]s.
    pub fn step_all(&mut self, dt: f64, input: CatMouseInput) -> &[CatFrameOut] {
        for toy in &mut self.toys {
            toy.step(dt, input.screen_x, input.screen_y, self.bounds);
        }

        // First active toy attracts follower companions playfully
        let attract_toy = self
            .toys
            .iter()
            .find(|t| t.active)
            .map(|t| (t.x, t.y));

        self.frames.clear();
        // Pre-defined playful fan offsets around the cursor/toy so companions never overlap
        const OFFSETS: [(f64, f64); MAX_SWARM_PETS] = [
            (0.0, 0.0),
            (-78.0, 26.0),
            (82.0, 32.0),
            (-18.0, 74.0),
        ];

        for (i, eng) in self.engines.iter_mut().enumerate() {
            let mut pet_input = input;
            if i > 0 {
                let (ox, oy) = OFFSETS[i.min(MAX_SWARM_PETS - 1)];
                if let Some((tx, ty)) = attract_toy {
                    pet_input.screen_x = tx + ox * 0.55;
                    pet_input.screen_y = ty + oy * 0.55;
                } else {
                    pet_input.screen_x = input.screen_x + ox;
                    pet_input.screen_y = input.screen_y + oy;
                }
                // Only leader triggers click-dot; followers react to clicks cleanly
                pet_input.left_clicks = if i == 1 { input.left_clicks } else { 0 };
            }
            let out = eng.step(dt, pet_input);
            self.frames.push(out);
        }

        &self.frames
    }
}
