use std::f64::consts::PI;

use crate::math::{hex_to_rgba, Rng};
use crate::pose::Act;
use crate::style::{Power, Style};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Spark {
    pub ab: [f32; 4],    // x1, y1, x2, y2
    pub color: [f32; 4], // r, g, b, a
    pub shape: [f32; 4], // ra, rb, kind, turn
}

/// Reusable scratch buffers for zero-allocation per-frame spark emission.
#[derive(Default)]
pub struct SparkScratch {
    cores: Vec<Spark>,
    path: Vec<((f64, f64), f64)>,
}

impl SparkScratch {
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            cores: Vec::with_capacity(cap),
            path: Vec::with_capacity(64),
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glow {
    Bolt = 0,
    Flame = 1,
    Flake = 2,
    Star = 3,
    Ring = 4,
    Smoke = 5,
    Rock = 6,
    Core = 7,
}

impl Glow {
    fn as_f32(self) -> f32 {
        (self as u32) as f32
    }
}

struct Bit {
    px: f64,
    py: f64,
    vx: f64,
    vy: f64,
    age: f64,
    life: f64,
    r: f64,
    grow: f64,
    turn: f64,
    spin: f64,
    kind: Glow,
    color: [f32; 4],
    fall: f64,
    floor: f64,
}

struct Arc {
    pts: Vec<(f64, f64)>,
    age: f64,
    life: f64,
    w: f64,
    color: [f32; 4],
}

pub struct Powers {
    bits: Vec<Bit>,
    arcs: Vec<Arc>,
    trail: Vec<(f64, f64, f64, bool)>, // x, y, t, on
    clock: f64,
    owed: f64,
    next_idle: f64,
    strands: Vec<Vec<f64>>,
    strand_at: f64,
    kind: Power,
    rng: Rng,
}

impl Default for Powers {
    fn default() -> Self {
        Self::new(Rng::from_time())
    }
}

impl Powers {
    pub fn new(rng: Rng) -> Self {
        Self {
            bits: Vec::new(),
            arcs: Vec::new(),
            trail: Vec::new(),
            clock: 0.0,
            owed: 0.0,
            next_idle: 1.5,
            strands: Vec::new(),
            strand_at: 0.0,
            kind: Power::None,
            rng,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.bits.is_empty() && self.arcs.is_empty() && !self.trail.iter().any(|t| t.3)
    }

    pub fn clear(&mut self) {
        self.bits.clear();
        self.arcs.clear();
        self.trail.clear();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        dt: f64,
        power: Power,
        s: &Style,
        feet: (f64, f64),
        k: f64,
        act: Act,
        cue: Option<Act>,
        paw: (f64, f64),
        quiet: bool,
    ) {
        if power != self.kind {
            self.clear();
            self.kind = power;
        }
        self.clock += dt;
        let main = hex_to_rgba(&s.accent, 1.0);
        let second = hex_to_rgba(&s.accessory_color, 1.0);

        let damp = (-2.2 * dt).exp();
        for b in &mut self.bits {
            b.age += dt;
            b.vy -= b.fall * k * dt;
            b.px += b.vx * dt;
            b.py += b.vy * dt;
            if b.fall > 0.0 && b.py < b.floor {
                b.py = b.floor;
                b.vy *= -0.35;
                b.vx *= 0.6;
            }
            b.vx *= damp;
            if b.fall == 0.0 {
                b.vy *= damp;
            }
            b.r += b.grow * k * dt;
            b.turn += b.spin * dt;
        }
        self.bits.retain(|b| b.age < b.life && b.r > 0.0);
        for a in &mut self.arcs {
            a.age += dt;
        }
        self.arcs.retain(|a| a.age < a.life);
        let now = self.clock;
        self.trail.retain(|t| now - t.2 <= 0.34);

        if power == Power::None || quiet {
            return;
        }

        let (lx, ly) = self.trail.last().map(|t| (t.0, t.1)).unwrap_or(feet);
        let dx = feet.0 - lx;
        let dy = feet.1 - ly;
        let dist = dx.hypot(dy);
        let speed = dist / dt.max(0.001) / k;
        let fast = act == Act::Run || ((act == Act::Drag || act == Act::Walk) && speed > 170.0);
        self.trail.push((feet.0, feet.1, self.clock, fast));
        let body = (feet.0, feet.1 + 30.0 * k);

        if fast && power != Power::Lightning && dist < 600.0 {
            let div = match power {
                Power::Fire => 3.2,
                Power::Shadow => 4.5,
                _ => 6.0,
            };
            self.owed += (dist / k / div + 0.25).min(16.0);
            while self.owed >= 1.0 {
                self.owed -= 1.0;
                let u = self.rng.f64();
                let ax = lx + dx * u + self.rng.range_f64(-9.0, 9.0) * k;
                let ay = ly + dy * u + self.rng.range_f64(8.0, 48.0) * k;
                match power {
                    Power::Fire => self.flame((ax, ay), k, main, second),
                    Power::Ice => {
                        if self.rng.f64() < 0.55 {
                            self.bits.push(Bit {
                                px: ax,
                                py: ay,
                                vx: self.rng.range_f64(-20.0, 20.0) * k,
                                vy: self.rng.range_f64(-25.0, 15.0) * k,
                                age: 0.0,
                                life: self.rng.range_f64(0.6, 1.1),
                                r: self.rng.range_f64(3.0, 6.5) * k,
                                grow: -1.0,
                                turn: self.rng.range_f64(0.0, 3.0),
                                spin: self.rng.range_f64(-2.0, 2.0),
                                kind: Glow::Flake,
                                color: main,
                                fall: 0.0,
                                floor: f64::NEG_INFINITY,
                            });
                        } else {
                            self.bits.push(Bit {
                                px: ax,
                                py: feet.1 + self.rng.range_f64(-2.0, 5.0) * k,
                                vx: 0.0,
                                vy: 0.0,
                                age: 0.0,
                                life: 0.9,
                                r: self.rng.range_f64(4.0, 8.0) * k,
                                grow: -4.0,
                                turn: 0.0,
                                spin: 0.0,
                                kind: Glow::Smoke,
                                color: hex_to_rgba("EAF8FF", 0.55),
                                fall: 0.0,
                                floor: f64::NEG_INFINITY,
                            });
                        }
                    }
                    Power::Quake => {
                        if self.rng.f64() < 0.35 {
                            let vx = self.rng.range_f64(-60.0, 60.0) * k;
                            let vy = self.rng.range_f64(60.0, 150.0) * k;
                            let fl = feet.1 + self.rng.range_f64(-6.0, 4.0) * k;
                            self.rock((ax, feet.1 + 3.0 * k), k, (vx, vy), fl);
                        } else {
                            self.bits.push(Bit {
                                px: ax,
                                py: feet.1 + self.rng.range_f64(0.0, 6.0) * k,
                                vx: self.rng.range_f64(-14.0, 14.0) * k,
                                vy: self.rng.range_f64(5.0, 24.0) * k,
                                age: 0.0,
                                life: 0.55,
                                r: self.rng.range_f64(4.0, 8.0) * k,
                                grow: 12.0,
                                turn: 0.0,
                                spin: 0.0,
                                kind: Glow::Smoke,
                                color: hex_to_rgba("CBB79C", 0.5),
                                fall: 0.0,
                                floor: f64::NEG_INFINITY,
                            });
                        }
                    }
                    Power::Shadow => self.smoke((ax, ay), k, main, second),
                    Power::Stars => {
                        let col = if self.rng.f64() < 0.65 { main } else { second };
                        self.bits.push(Bit {
                            px: ax,
                            py: ay,
                            vx: self.rng.range_f64(-18.0, 18.0) * k,
                            vy: self.rng.range_f64(-18.0, 18.0) * k,
                            age: 0.0,
                            life: self.rng.range_f64(0.5, 1.0),
                            r: self.rng.range_f64(6.0, 13.0) * k,
                            grow: -7.0,
                            turn: self.rng.range_f64(-0.4, 0.4),
                            spin: self.rng.range_f64(-1.0, 1.0),
                            kind: Glow::Star,
                            color: col,
                            fall: 0.0,
                            floor: f64::NEG_INFINITY,
                        });
                    }
                    _ => {}
                }
            }
        }

        if self.clock - self.strand_at > 0.045 {
            self.strand_at = self.clock;
            self.strands = (0..4)
                .map(|_| (0..64).map(|_| self.rng.range_f64(-1.0, 1.0)).collect())
                .collect();
        }

        if let Some(c) = cue {
            if matches!(c, Act::LeftPaw | Act::RightPaw | Act::BothPaws) {
                self.burst(
                    paw,
                    k,
                    main,
                    second,
                    if c == Act::BothPaws { 1.5 } else { 1.0 },
                    feet.1,
                );
            } else if matches!(c, Act::Meow | Act::Fall) {
                self.burst(body, k, main, second, 1.3, feet.1);
            }
        }

        if matches!(act, Act::Idle | Act::Sit) && self.clock > self.next_idle {
            self.next_idle = self.clock + self.rng.range_f64(0.35, 1.1);
            let side = if self.rng.bool() { 1.0 } else { -1.0 };
            let at = (
                body.0 + side * self.rng.range_f64(16.0, 34.0) * k,
                body.1 + self.rng.range_f64(-18.0, 26.0) * k,
            );
            match power {
                Power::Lightning => {
                    let b = (
                        at.0 + side * self.rng.range_f64(8.0, 20.0) * k,
                        at.1 + self.rng.range_f64(-20.0, 20.0) * k,
                    );
                    let col = if self.rng.bool() { main } else { second };
                    self.arc(at, b, 1.0 * k, 0.16, col, k);
                }
                Power::Fire => self.flame(at, k * 0.7, main, second),
                Power::Ice => self.bits.push(Bit {
                    px: at.0,
                    py: at.1 + 26.0 * k,
                    vx: self.rng.range_f64(-6.0, 6.0) * k,
                    vy: -22.0 * k,
                    age: 0.0,
                    life: 1.6,
                    r: 4.0 * k,
                    grow: -1.5,
                    turn: 0.0,
                    spin: 1.0,
                    kind: Glow::Flake,
                    color: main,
                    fall: 0.0,
                    floor: f64::NEG_INFINITY,
                }),
                Power::Shadow => self.smoke((at.0, feet.1 + 6.0 * k), k * 0.8, main, second),
                Power::Stars => self.bits.push(Bit {
                    px: at.0,
                    py: at.1,
                    vx: 0.0,
                    vy: 9.0 * k,
                    age: 0.0,
                    life: 0.9,
                    r: 9.0 * k,
                    grow: -5.0,
                    turn: 0.0,
                    spin: 0.8,
                    kind: Glow::Star,
                    color: main,
                    fall: 0.0,
                    floor: f64::NEG_INFINITY,
                }),
                _ => {}
            }
        }
    }

    fn flame(&mut self, p: (f64, f64), k: f64, a: [f32; 4], b: [f32; 4]) {
        let col = if self.rng.f64() < 0.6 { a } else { b };
        self.bits.push(Bit {
            px: p.0,
            py: p.1,
            vx: self.rng.range_f64(-14.0, 14.0) * k,
            vy: self.rng.range_f64(28.0, 85.0) * k,
            age: 0.0,
            life: self.rng.range_f64(0.3, 0.62),
            r: self.rng.range_f64(9.0, 17.0) * k,
            grow: -20.0,
            turn: 0.0,
            spin: 0.0,
            kind: Glow::Flame,
            color: col,
            fall: 0.0,
            floor: f64::NEG_INFINITY,
        });
    }

    fn smoke(&mut self, p: (f64, f64), k: f64, a: [f32; 4], b: [f32; 4]) {
        let mut col = if self.rng.f64() < 0.7 { b } else { a };
        col[3] = 0.55;
        self.bits.push(Bit {
            px: p.0,
            py: p.1,
            vx: self.rng.range_f64(-16.0, 16.0) * k,
            vy: self.rng.range_f64(2.0, 26.0) * k,
            age: 0.0,
            life: self.rng.range_f64(0.5, 0.95),
            r: self.rng.range_f64(9.0, 16.0) * k,
            grow: 12.0,
            turn: self.rng.range_f64(0.0, 6.0),
            spin: self.rng.range_f64(-2.0, 2.0),
            kind: Glow::Smoke,
            color: col,
            fall: 0.0,
            floor: f64::NEG_INFINITY,
        });
    }

    fn rock(&mut self, p: (f64, f64), k: f64, v: (f64, f64), floor: f64) {
        self.bits.push(Bit {
            px: p.0,
            py: p.1,
            vx: v.0,
            vy: v.1,
            age: 0.0,
            life: self.rng.range_f64(0.55, 0.9),
            r: self.rng.range_f64(4.0, 8.0) * k,
            grow: -1.0,
            turn: self.rng.range_f64(0.0, 6.0),
            spin: self.rng.range_f64(-9.0, 9.0),
            kind: Glow::Rock,
            color: hex_to_rgba("8B7B6B", 1.0),
            fall: 620.0,
            floor,
        });
    }

    fn arc(&mut self, a: (f64, f64), b: (f64, f64), w: f64, life: f64, color: [f32; 4], k: f64) {
        let n = 7usize;
        let dx = b.0 - a.0;
        let dy = b.1 - a.1;
        let l = dx.hypot(dy).max(1.0);
        let pts = (0..=n)
            .map(|i| {
                let u = (i as f64) / (n as f64);
                let j = if i == 0 || i == n {
                    0.0
                } else {
                    self.rng.range_f64(-1.0, 1.0) * (9.0 * k).min(l * 0.2)
                };
                (a.0 + dx * u - dy / l * j, a.1 + dy * u + dx / l * j)
            })
            .collect();
        self.arcs.push(Arc {
            pts,
            age: 0.0,
            life,
            w,
            color,
        });
    }

    fn burst(&mut self, p: (f64, f64), k: f64, a: [f32; 4], b: [f32; 4], big: f64, floor: f64) {
        let off = self.rng.range_f64(0.0, 6.0);
        match self.kind {
            Power::Lightning => {
                let n = (7.0 * big) as usize;
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    let l = self.rng.range_f64(26.0, 52.0) * k * big;
                    let life = self.rng.range_f64(0.14, 0.3);
                    self.arc(
                        p,
                        (p.0 + g.cos() * l, p.1 + g.sin() * l * 0.75),
                        1.5 * k,
                        life,
                        if i % 2 == 0 { a } else { b },
                        k,
                    );
                }
                self.bits.push(Bit {
                    px: p.0,
                    py: p.1,
                    vx: 0.0,
                    vy: 0.0,
                    age: 0.0,
                    life: 0.22,
                    r: 6.0 * k,
                    grow: 130.0 * big,
                    turn: 0.0,
                    spin: 0.0,
                    kind: Glow::Ring,
                    color: a,
                    fall: 0.0,
                    floor: f64::NEG_INFINITY,
                });
            }
            Power::Fire => {
                let n = (16.0 * big) as usize;
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    self.flame(p, k, a, b);
                    let vx = g.cos() * self.rng.range_f64(50.0, 130.0) * k * big;
                    let vy = g.sin() * self.rng.range_f64(30.0, 80.0) * k * big + 35.0 * k;
                    if let Some(last) = self.bits.last_mut() {
                        last.vx = vx;
                        last.vy = vy;
                    }
                }
            }
            Power::Ice => {
                let n = (8.0 * big) as usize;
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    let l = self.rng.range_f64(16.0, 30.0) * k * big;
                    self.arcs.push(Arc {
                        pts: vec![p, (p.0 + g.cos() * l, p.1 + g.sin() * l * 0.7)],
                        age: 0.0,
                        life: 0.4,
                        w: 2.6 * k,
                        color: a,
                    });
                }
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    self.bits.push(Bit {
                        px: p.0,
                        py: p.1,
                        vx: g.cos() * self.rng.range_f64(40.0, 110.0) * k,
                        vy: g.sin() * self.rng.range_f64(30.0, 80.0) * k + 20.0 * k,
                        age: 0.0,
                        life: 0.75,
                        r: self.rng.range_f64(4.0, 7.0) * k,
                        grow: -3.0,
                        turn: 0.0,
                        spin: self.rng.range_f64(-4.0, 4.0),
                        kind: Glow::Flake,
                        color: a,
                        fall: 0.0,
                        floor: f64::NEG_INFINITY,
                    });
                }
            }
            Power::Quake => {
                for i in 0..2 {
                    self.bits.push(Bit {
                        px: p.0,
                        py: p.1,
                        vx: 0.0,
                        vy: 0.0,
                        age: 0.0,
                        life: 0.42 + (i as f64) * 0.14,
                        r: (4.0 - (i as f64) * 2.0) * k + 1.0,
                        grow: (120.0 - (i as f64) * 35.0) * big,
                        turn: 0.0,
                        spin: 0.0,
                        kind: Glow::Ring,
                        color: if i == 0 { a } else { b },
                        fall: 0.0,
                        floor: f64::NEG_INFINITY,
                    });
                }
                let n = (9.0 * big) as usize;
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    let vx = g.cos() * self.rng.range_f64(50.0, 130.0) * k;
                    let vy = self.rng.range_f64(110.0, 230.0) * k * big;
                    let fl = floor + self.rng.range_f64(-10.0, 4.0) * k;
                    self.rock(p, k, (vx, vy), fl);
                }
            }
            Power::Shadow => {
                let n = (12.0 * big) as usize;
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    self.smoke(p, k, a, b);
                    let vx = g.cos() * self.rng.range_f64(40.0, 100.0) * k * big;
                    let vy = g.sin() * self.rng.range_f64(25.0, 60.0) * k * big;
                    if let Some(last) = self.bits.last_mut() {
                        last.vx = vx;
                        last.vy = vy;
                    }
                }
            }
            Power::Stars => {
                let n = (12.0 * big) as usize;
                for i in 0..n {
                    let g = off + (i as f64) / (n as f64) * 2.0 * PI + self.rng.range_f64(-0.2, 0.2);
                    self.bits.push(Bit {
                        px: p.0,
                        py: p.1,
                        vx: g.cos() * self.rng.range_f64(60.0, 150.0) * k * big,
                        vy: g.sin() * self.rng.range_f64(50.0, 110.0) * k * big,
                        age: 0.0,
                        life: self.rng.range_f64(0.45, 0.8),
                        r: self.rng.range_f64(8.0, 15.0) * k,
                        grow: -9.0,
                        turn: self.rng.range_f64(-0.5, 0.5),
                        spin: self.rng.range_f64(-2.0, 2.0),
                        kind: Glow::Star,
                        color: if i % 3 == 0 { b } else { a },
                        fall: 0.0,
                        floor: f64::NEG_INFINITY,
                    });
                }
            }
            Power::None => {}
        }
    }

    pub fn sparks(&self, s: &Style, k: f64) -> Vec<Spark> {
        let mut out = Vec::new();
        let mut scratch = SparkScratch::default();
        self.write_sparks_into(s, k, &mut out, &mut scratch);
        out
    }

    /// Populates `out` in-place using reusable `scratch` buffers (zero allocations after warmup).
    pub fn write_sparks_into(
        &self,
        s: &Style,
        k: f64,
        out: &mut Vec<Spark>,
        scratch: &mut SparkScratch,
    ) {
        out.clear();
        scratch.cores.clear();
        let main = hex_to_rgba(&s.accent, 1.0);
        let second = hex_to_rgba(&s.accessory_color, 1.0);

        let cores = &mut scratch.cores;
        let mut seg = |a: (f64, f64),
                       b: (f64, f64),
                       ra: f64,
                       rb: f64,
                       color: [f32; 4],
                       kind: Glow,
                       turn: f64| {
            let sp = Spark {
                ab: [a.0 as f32, a.1 as f32, b.0 as f32, b.1 as f32],
                color,
                shape: [ra as f32, rb as f32, kind.as_f32(), turn as f32],
            };
            out.push(sp);
            if kind == Glow::Bolt {
                let mut core = sp;
                core.shape[2] = Glow::Core.as_f32();
                cores.push(core);
            }
        };

        if self.kind == Power::Lightning && self.trail.len() > 2 && self.strands.len() == 4 {
            let path = &mut scratch.path;
            path.clear();
            let mut carry = 0.0;
            let gap = 13.0 * k;
            for i in (1..self.trail.len()).rev() {
                if !self.trail[i].3 {
                    continue;
                }
                let a = (self.trail[i].0, self.trail[i].1);
                let b = (self.trail[i - 1].0, self.trail[i - 1].1);
                let l = (b.0 - a.0).hypot(b.1 - a.1);
                if l <= 0.01 || l >= 900.0 {
                    continue;
                }
                while carry <= l && path.len() < 62 {
                    let u = carry / l;
                    path.push((
                        (a.0 + (b.0 - a.0) * u, a.1 + (b.1 - a.1) * u),
                        self.clock - self.trail[i].2,
                    ));
                    carry += gap;
                }
                carry -= l;
            }
            if path.len() > 1 {
                for (n, high) in [50.0, 34.0, 20.0, 8.0].into_iter().enumerate() {
                    let at = |i: usize| -> (f64, f64) {
                        let j = self.strands[n][i];
                        let o = ((i as f64) / 3.0).min(1.0);
                        (
                            path[i].0 .0 + self.strands[(n + 1) % 4][i] * 6.0 * k * o,
                            path[i].0 .1 + (high + j * 11.0 * o) * k,
                        )
                    };
                    for i in 0..(path.len() - 1) {
                        let f = (1.0 - path[i].1 / 0.34).max(0.0);
                        let g = (1.0 - path[i + 1].1 / 0.34).max(0.0);
                        if f <= 0.02 {
                            break;
                        }
                        let mut c = if n % 2 == 0 { main } else { second };
                        c[3] = (f * 1.6).min(1.0) as f32;
                        let w = if n == 1 { 3.0 } else { 2.0 };
                        seg(at(i), at(i + 1), w * k * f, w * k * g, c, Glow::Bolt, 0.0);
                        if i > 1 && self.strands[(n + 2) % 4][i].abs() > 0.86 {
                            let q = at(i);
                            seg(
                                q,
                                (
                                    q.0 + self.strands[n][i + 1] * 18.0 * k,
                                    q.1 + self.strands[(n + 3) % 4][i] * 20.0 * k,
                                ),
                                1.1 * k * f,
                                0.3 * k,
                                c,
                                Glow::Bolt,
                                0.0,
                            );
                        }
                    }
                }
            }
        }

        for b in &self.bits {
            let u = b.age / b.life;
            let mut c = b.color;
            c[3] *= ((1.0 - u) * if b.kind == Glow::Smoke { 1.2 } else { 2.2 }).min(1.0) as f32;
            seg((b.px, b.py), (b.px, b.py), b.r, b.r, c, b.kind, b.turn);
        }
        for a in &self.arcs {
            let f = 1.0 - a.age / a.life;
            let mut c = a.color;
            c[3] = (f * 1.8).min(1.0) as f32;
            let n = (a.pts.len().saturating_sub(1)).max(1) as f64;
            for i in 0..a.pts.len().saturating_sub(1) {
                seg(
                    a.pts[i],
                    a.pts[i + 1],
                    a.w * (1.0 - (i as f64) / n * 0.8),
                    a.w * (1.0 - ((i + 1) as f64) / n * 0.8),
                    c,
                    Glow::Bolt,
                    0.0,
                );
            }
        }
        out.extend_from_slice(&scratch.cores);
    }
}
