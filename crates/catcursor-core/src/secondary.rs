//! Secondary Verlet/spring physics chains (tails, floppy ears, capes) and analytic 2-bone IK.
//!
//! Pure, zero-dependency math designed to add organic follow-through inertia on rapid mouse
//! flicks and accurate paw grounding during window-edge perching without ever destabilizing
//! under large `dt` or frantic input.

use crate::math::V3;

/// Fixed-size damped Verlet/spring chain for organic secondary motion (tails, ears, capes).
#[derive(Clone, Debug)]
pub struct SecondaryChain<const N: usize> {
    pub pos: [V3; N],
    pub prev: [V3; N],
    pub rest_len: f32,
    pub damping: f32,
    pub stiffness: f32,
    pub max_dev: f32,
    initialized: bool,
}

impl<const N: usize> SecondaryChain<N> {
    pub const fn new(rest_len: f32, damping: f32, stiffness: f32, max_dev: f32) -> Self {
        Self {
            pos: [V3::new(0.0, 0.0, 0.0); N],
            prev: [V3::new(0.0, 0.0, 0.0); N],
            rest_len,
            damping,
            stiffness,
            max_dev,
            initialized: false,
        }
    }

    pub fn reset(&mut self, anchor: V3, dir: V3) {
        let d = dir.normalize();
        for i in 0..N {
            let p = anchor + d * (self.rest_len * (i as f32));
            self.pos[i] = p;
            self.prev[i] = p;
        }
        self.initialized = true;
    }

    /// Integrates the chain one step toward `rest_targets` (node 0 is pinned to `rest_targets[0]`)
    /// under an external inertia/gravity acceleration `accel`.
    pub fn step(&mut self, dt: f32, rest_targets: &[V3; N], accel: V3) {
        if N == 0 {
            return;
        }
        let dt = dt.clamp(0.001, 0.033);
        if !self.initialized {
            self.pos = *rest_targets;
            self.prev = *rest_targets;
            self.initialized = true;
            return;
        }

        self.pos[0] = rest_targets[0];
        self.prev[0] = rest_targets[0];

        let damp = (-self.damping * dt).exp();
        let dt2 = dt * dt;

        for i in 1..N {
            let cur = self.pos[i];
            let vel = (cur - self.prev[i]) * damp;
            let spring = (rest_targets[i] - cur) * self.stiffness;
            let mut next = cur + vel + (spring + accel) * dt2;

            // Clamp maximum deviation from kinematic rest pose so frantic shakes never explode
            let dev = next - rest_targets[i];
            let dev_len = dev.length();
            if dev_len > self.max_dev {
                next = rest_targets[i] + dev * (self.max_dev / dev_len);
            }
            if !next.x.is_finite() || !next.y.is_finite() || !next.z.is_finite() {
                next = rest_targets[i];
            }
            self.prev[i] = cur;
            self.pos[i] = next;
        }

        // Distance constraint pass (2 iterations keep segment lengths crisp)
        for _ in 0..2 {
            self.pos[0] = rest_targets[0];
            for i in 1..N {
                let delta = self.pos[i] - self.pos[i - 1];
                let len = delta.length();
                if len > 1e-4 {
                    let target_len = (rest_targets[i] - rest_targets[i - 1])
                        .length()
                        .max(self.rest_len * 0.5);
                    self.pos[i] = self.pos[i - 1] + delta * (target_len / len);
                }
            }
        }
    }

    /// Returns the secondary displacement `(pos[i] - rest[i])` for node `i`.
    #[inline]
    pub fn offset(&self, idx: usize, rest: V3) -> V3 {
        if idx < N && self.initialized {
            self.pos[idx] - rest
        } else {
            V3::default()
        }
    }
}

/// Companion secondary motion state tracking damped follow-through for tail, ears, and cape.
#[derive(Clone, Debug)]
pub struct SecondaryState {
    pub tail: SecondaryChain<4>,
    pub ear_lag: V3,
    pub ear_vel: V3,
    pub cape_sway: f32,
    pub cape_vel: f32,
    last_pos: Option<(f64, f64)>,
    last_vel: (f64, f64),
}

impl Default for SecondaryState {
    fn default() -> Self {
        Self::new()
    }
}

impl SecondaryState {
    pub fn new() -> Self {
        Self {
            tail: SecondaryChain::new(11.0, 9.5, 165.0, 14.0),
            ear_lag: V3::default(),
            ear_vel: V3::default(),
            cape_sway: 0.0,
            cape_vel: 0.0,
            last_pos: None,
            last_vel: (0.0, 0.0),
        }
    }

    pub fn reset(&mut self) {
        self.ear_lag = V3::default();
        self.ear_vel = V3::default();
        self.cape_sway = 0.0;
        self.cape_vel = 0.0;
        self.last_pos = None;
        self.last_vel = (0.0, 0.0);
    }

    /// Updates secondary spring chains from world position `(pos_x, pos_y)`, heading, and turn rate.
    pub fn step(&mut self, dt: f32, pos_x: f64, pos_y: f64, heading: f32, turn_rate: f32) {
        let dt = dt.clamp(0.001, 0.033);
        let (lx, ly) = self.last_pos.unwrap_or((pos_x, pos_y));
        self.last_pos = Some((pos_x, pos_y));

        let vx = (pos_x - lx) / (dt as f64);
        let vy = (pos_y - ly) / (dt as f64);
        let ax = ((vx - self.last_vel.0) / (dt as f64)).clamp(-3200.0, 3200.0) as f32;
        let ay = ((vy - self.last_vel.1) / (dt as f64)).clamp(-3200.0, 3200.0) as f32;
        self.last_vel = (vx, vy);

        // Rotate world acceleration into local companion space (x forward, y left)
        let ch = heading.cos();
        let sh = heading.sin();
        let local_ax = ax * ch + ay * sh;
        let local_ay = -ax * sh + ay * ch;

        // Inertial lag opposes forward acceleration + centrifugal swing on fast turns
        let inertia = V3::new(
            (-local_ax * 0.014).clamp(-35.0, 35.0),
            (-local_ay * 0.016 - turn_rate * 4.5).clamp(-40.0, 40.0),
            -6.0 - (vx.hypot(vy) as f32 * 0.004).min(12.0),
        );

        let rest_tail = [
            V3::new(0.0, 0.0, 0.0),
            V3::new(-11.0, 0.0, 4.0),
            V3::new(-22.0, 0.0, 10.0),
            V3::new(-31.0, 0.0, 18.0),
        ];
        self.tail.step(dt, &rest_tail, inertia * 3.2);

        // Floppy ear spring (damped harmonic oscillator)
        let ear_target = V3::new(
            (-local_ax * 0.0018).clamp(-3.5, 3.5),
            (-local_ay * 0.0020 - turn_rate * 0.45).clamp(-4.0, 4.0),
            (-local_ax.abs() * 0.0008).clamp(-2.5, 2.5),
        );
        let ear_k = 140.0f32;
        let ear_c = 16.0f32;
        self.ear_vel += ((ear_target - self.ear_lag) * ear_k - self.ear_vel * ear_c) * dt;
        self.ear_lag += self.ear_vel * dt;
        if self.ear_lag.length() > 4.5 {
            self.ear_lag = self.ear_lag.normalize() * 4.5;
        }

        // Cape lateral sway
        let cape_target = (-turn_rate * 1.4 - local_ay * 0.003).clamp(-8.0, 8.0);
        self.cape_vel += ((cape_target - self.cape_sway) * 90.0 - self.cape_vel * 11.0) * dt;
        self.cape_sway = (self.cape_sway + self.cape_vel * dt).clamp(-9.0, 9.0);
    }

    /// Returns the lateral/vertical lag offset for the tail tip (`node 3`).
    #[inline]
    pub fn tail_tip_offset(&self) -> V3 {
        self.tail.offset(3, V3::new(-31.0, 0.0, 18.0))
    }
}

/// Analytic 2-bone inverse kinematics solver (law of cosines).
///
/// Given a limb `root` (shoulder/hip), desired `target` (paw), upper/lower bone lengths `l1`/`l2`,
/// and a preferred bend plane hint `bend_hint`, returns the exact mid-joint position (elbow/knee).
/// Never produces NaN and clamps smoothly when `target` is unreachable or collapsed onto `root`.
pub fn solve_two_bone_ik(root: V3, target: V3, l1: f32, l2: f32, bend_hint: V3) -> V3 {
    let l1 = l1.max(1e-3);
    let l2 = l2.max(1e-3);
    let to_target = target - root;
    let raw_dist = to_target.length();
    if raw_dist < 1e-4 {
        let dir = bend_hint.normalize();
        return root + dir * l1;
    }

    let min_reach = (l1 - l2).abs() + 1e-3;
    let max_reach = (l1 + l2) - 1e-3;
    let d = raw_dist.clamp(min_reach, max_reach);
    let axis = to_target / raw_dist;

    // Cosine of angle at `root` between `axis` and upper bone
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();

    // Orthogonalize `bend_hint` against `axis`
    let proj = bend_hint - axis * bend_hint.dot(axis);
    let bend_dir = if proj.length() > 1e-4 {
        proj.normalize()
    } else {
        // Fallback perpendicular vector if `bend_hint` is collinear with `axis`
        let fallback = if axis.z.abs() < 0.9 {
            V3::new(0.0, 0.0, 1.0)
        } else {
            V3::new(1.0, 0.0, 0.0)
        };
        axis.cross(fallback).normalize()
    };

    root + axis * (l1 * cos_a) + bend_dir * (l1 * sin_a)
}
