use crate::math::Rng;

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
    bounds: (f64, f64, f64, f64), // left, top, right, bottom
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
            rng: Rng::from_time(),
        }
    }
}

impl Yarn {
    pub const RADIUS: f64 = 17.0;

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
        self.bounds = (left, top, right, bottom);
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
