use crate::math::Rng;

/// Logical desktop monitor rectangle (Y-down screen coordinates, independent of physical DPI).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MonitorRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub scale: f32,
    pub _pad: u32,
}

impl MonitorRect {
    #[inline]
    pub const fn new(x: f64, y: f64, width: f64, height: f64, scale: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
            scale,
            _pad: 0,
        }
    }

    #[inline]
    pub fn left(&self) -> f64 {
        self.x
    }

    #[inline]
    pub fn top(&self) -> f64 {
        self.y
    }

    #[inline]
    pub fn right(&self) -> f64 {
        self.x + self.width
    }

    #[inline]
    pub fn bottom(&self) -> f64 {
        self.y + self.height
    }

    #[inline]
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.left() && px <= self.right() && py >= self.top() && py <= self.bottom()
    }

    #[inline]
    fn clamp_inset(&self, px: f64, py: f64, r: f64) -> (f64, f64) {
        let min_x = self.left() + r;
        let max_x = (self.right() - r).max(min_x);
        let min_y = self.top() + r;
        let max_y = (self.bottom() - r).max(min_y);
        (px.clamp(min_x, max_x), py.clamp(min_y, max_y))
    }
}

/// Interactive throwable ball of yarn in screen coordinates (Y down, logical pixels).
#[derive(Clone, Debug)]
pub struct Yarn {
    pub present: bool,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub spin: f64,
    pub grabbed: bool,
    last_px: f64,
    last_py: f64,
    bounds: (f64, f64, f64, f64), // fallback single-rect (left, top, right, bottom)
    monitors: Vec<MonitorRect>,   // exact multi-monitor topology when provided
    rng: Rng,
}

impl Default for Yarn {
    fn default() -> Self {
        Self {
            present: false,
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            spin: 0.0,
            grabbed: false,
            last_px: 0.0,
            last_py: 0.0,
            bounds: (0.0, 0.0, 1920.0, 1080.0),
            monitors: Vec::new(),
            rng: Rng::from_time(),
        }
    }
}

impl Yarn {
    pub const RADIUS: f64 = 17.0;

    pub fn with_rng(rng: Rng) -> Self {
        Self {
            rng,
            ..Self::default()
        }
    }

    pub fn moving(&self) -> bool {
        self.present && (self.grabbed || self.vx.hypot(self.vy) > 3.0)
    }

    pub fn toss(&mut self, px: f64, py: f64, left: f64, top: f64, right: f64, bottom: f64) {
        self.present = true;
        self.grabbed = false;
        self.x = px;
        self.y = py;
        self.last_px = px;
        self.last_py = py;
        if right > left + 64.0 && bottom > top + 64.0 {
            self.bounds = (left, top, right, bottom);
        }
        let dir = if self.rng.bool() { 1.0 } else { -1.0 };
        self.vx = self.rng.range_f64(380.0, 620.0) * dir;
        self.vy = self.rng.range_f64(-300.0, 300.0);
    }

    pub fn remove(&mut self) {
        self.present = false;
        self.grabbed = false;
        self.vx = 0.0;
        self.vy = 0.0;
    }

    pub fn set_bounds(&mut self, left: f64, top: f64, right: f64, bottom: f64) {
        if right > left + 64.0 && bottom > top + 64.0 {
            self.bounds = (left, top, right, bottom);
        }
    }

    /// Updates exact multi-monitor desktop topology so the yarn ball bounces cleanly off outer
    /// display edges (including L-shaped or asymmetric setups) while rolling seamlessly across
    /// shared monitor seams.
    pub fn set_monitors(&mut self, monitors: &[MonitorRect]) {
        self.monitors.clear();
        let mut l = f64::INFINITY;
        let mut t = f64::INFINITY;
        let mut r = f64::NEG_INFINITY;
        let mut b = f64::NEG_INFINITY;
        for &m in monitors {
            if m.width > 64.0 && m.height > 64.0 {
                self.monitors.push(m);
                l = l.min(m.left());
                t = t.min(m.top());
                r = r.max(m.right());
                b = b.max(m.bottom());
            }
        }
        if l < r && t < b {
            self.bounds = (l, t, r, b);
        }
    }

    pub fn monitors(&self) -> &[MonitorRect] {
        &self.monitors
    }

    pub fn monitor_at(&self, px: f64, py: f64) -> Option<MonitorRect> {
        self.monitors.iter().copied().find(|m| m.contains(px, py))
    }

    pub fn hit_test(&self, px: f64, py: f64) -> bool {
        self.present && (px - self.x).hypot(py - self.y) < 22.0
    }

    pub fn grab(&mut self) {
        if self.present {
            self.grabbed = true;
            self.vx = 0.0;
            self.vy = 0.0;
        }
    }

    fn any_monitor_contains(&self, px: f64, py: f64) -> bool {
        self.monitors.iter().any(|m| m.contains(px, py))
    }

    fn collide_with_monitors(&mut self) {
        let r = Self::RADIUS;
        if let Some(m) = self.monitor_at(self.x, self.y) {
            if !self.any_monitor_contains(self.x - r, self.y) && self.x < m.left() + r {
                self.x = m.left() + r;
                self.vx = self.vx.abs() * 0.7;
            }
            if !self.any_monitor_contains(self.x + r, self.y) && self.x > m.right() - r {
                self.x = m.right() - r;
                self.vx = -self.vx.abs() * 0.7;
            }
            if !self.any_monitor_contains(self.x, self.y - r) && self.y < m.top() + r {
                self.y = m.top() + r;
                self.vy = self.vy.abs() * 0.7;
            }
            if !self.any_monitor_contains(self.x, self.y + r) && self.y > m.bottom() - r {
                self.y = m.bottom() - r;
                self.vy = -self.vy.abs() * 0.7;
            }
            return;
        }

        // Center escaped into a dead corner / gap: snap to nearest monitor's inset rect & bounce.
        let mut best_dist2 = f64::INFINITY;
        let mut best_pt = (self.x, self.y);
        for m in &self.monitors {
            let (cx, cy) = m.clamp_inset(self.x, self.y, r);
            let d2 = (cx - self.x).powi(2) + (cy - self.y).powi(2);
            if d2 < best_dist2 {
                best_dist2 = d2;
                best_pt = (cx, cy);
            }
        }
        if (best_pt.0 - self.x).abs() > 1e-4 {
            self.vx = -self.vx * 0.7;
            self.x = best_pt.0;
        }
        if (best_pt.1 - self.y).abs() > 1e-4 {
            self.vy = -self.vy * 0.7;
            self.y = best_pt.1;
        }
    }

    pub fn step(&mut self, dt: f64, px: f64, py: f64, held: bool) {
        if !self.present {
            return;
        }
        let d = dt.max(0.001);
        let pvx = (px - self.last_px) / d;
        let pvy = (py - self.last_py) / d;
        self.last_px = px;
        self.last_py = py;

        if self.grabbed {
            if held {
                self.vx += (pvx - self.vx) * 0.35;
                self.vy += (pvy - self.vy) * 0.35;
                self.spin += (px - self.x) / Self::RADIUS;
                self.x = px;
                self.y = py;
            } else {
                self.grabbed = false;
                let s = self.vx.hypot(self.vy);
                if s > 1600.0 {
                    self.vx *= 1600.0 / s;
                    self.vy *= 1600.0 / s;
                }
            }
        } else {
            let ox = self.x - px;
            let oy = self.y - py;
            let dd = ox.hypot(oy);
            let sp = pvx.hypot(pvy);
            if !held && dd < Self::RADIUS + 4.0 && sp > 420.0 {
                let n = dd.max(1.0);
                let push = (sp * 0.45).min(700.0);
                self.vx = ox / n * push * 0.4 + pvx / sp * push;
                self.vy = oy / n * push * 0.4 + pvy / sp * push;
            }
            self.x += self.vx * d;
            self.y += self.vy * d;
            self.spin += self.vx * d / Self::RADIUS;
            let f = (-1.5 * d).exp();
            self.vx *= f;
            self.vy *= f;
            if self.vx.hypot(self.vy) < 3.0 {
                self.vx = 0.0;
                self.vy = 0.0;
            }
            if !self.monitors.is_empty() {
                self.collide_with_monitors();
            } else {
                let r = Self::RADIUS;
                let (l, t, rgt, btm) = self.bounds;
                if self.x < l + r {
                    self.x = l + r;
                    self.vx = self.vx.abs() * 0.7;
                }
                if self.x > rgt - r {
                    self.x = rgt - r;
                    self.vx = -self.vx.abs() * 0.7;
                }
                if self.y < t + r {
                    self.y = t + r;
                    self.vy = self.vy.abs() * 0.7;
                }
                if self.y > btm - r {
                    self.y = btm - r;
                    self.vy = -self.vy.abs() * 0.7;
                }
            }
        }
    }
}
