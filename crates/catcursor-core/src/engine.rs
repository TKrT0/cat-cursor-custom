//! Safe, cross-platform Rust API for the Cat Cursor simulation & rendering engine.
//!
//! All Rust consumers (`catcursor-studio`, Linux Wayland/wlroots overlay, Windows native overlay,
//! and future macOS backends) should use `CatEngine` directly without `unsafe` FFI or JSON
//! round-trips. C/C++/ObjC/Swift hosts (such as KDE Plasma 6 KWin) use the thin C ABI wrapper in
//! [`crate::ffi`].

use crate::follower::{Follower, MouseSample};
use crate::json::{style_from_json, style_to_json};
use crate::math::{frac, hex_to_rgba, wrap_angle, Rng};
use crate::metrics::{FrameMetrics, FrameSample};
use crate::perch::PerchTracker;
pub use crate::perch::WindowRect;
use crate::pose::Act;
use crate::powers::{Powers, Spark, SparkScratch};
use crate::rig::{
    build_rig_into, Prim, RigFrame, Uniforms, CANVAS_H, CANVAS_W, MAX_PRIMS, ORIGIN_X, ORIGIN_Y,
};
use crate::secondary::SecondaryState;
use crate::sticker::{compute_sticker, StickerTransform};
use crate::style::{Animal, Power, Style};
use crate::toys::Plaything;
pub use crate::yarn::MonitorRect;
use crate::yarn::Yarn;

/// Monotonically incremented whenever any `#[repr(C)]` FFI struct layout changes.
pub const CATCURSOR_ABI_VERSION: u32 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CatMouseInput {
    pub screen_x: f64,
    pub screen_y: f64,
    pub left: u8,
    pub right: u8,
    pub other: u8,
    pub busy: u8,
    pub small: u8,
    pub typed: u8,
    pub dragging_window: u8,
    pub window_event: u8,
    pub left_clicks: i32,
    pub right_clicks: i32,
    pub other_clicks: i32,
    pub scroll: f64,
    pub has_volume: u8,
    pub _pad2: [u8; 3],
    pub volume: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CatConfig {
    pub size_percent: f64, // Default 72.0
    pub opacity: f64,      // Default 1.0
    pub hide_pointer: u8,  // 0 = off, 1 = smart (arrow only), 2 = always
    pub show_dot: u8,      // Default 1
    pub hide_typing: u8,   // Default 1
    pub allow_sleep: u8,   // Default 1
    pub toy: u32,          // Plaything enum (default 2 = Yarn)
}

impl Default for CatConfig {
    fn default() -> Self {
        Self {
            size_percent: 72.0,
            opacity: 1.0,
            hide_pointer: 1,
            show_dot: 1,
            hide_typing: 1,
            allow_sleep: 1,
            toy: Plaything::Yarn as u32,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CatToySpot {
    pub x: f32,
    pub y: f32,
    pub shadow_x: f32,
    pub shadow_y: f32,
    pub far: f32,
    pub turn: f32,
    pub back: u8,
    pub behind_cat: u8,
    pub _pad: [u8; 2],
    pub show: f32,
    pub toy_id: u32,
    pub time: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct CatYarnState {
    pub present: u8,
    pub moving: u8,
    pub grabbed: u8,
    pub _pad: u8,
    pub x: f64,
    pub y: f64,
    pub spin: f64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CatFrameOut {
    pub quad_left: f64,
    pub quad_top: f64,
    pub quad_width: f64,
    pub quad_height: f64,
    pub scale: f32,
    pub alpha: f32,
    pub show_dot: u8,
    pub is_picture: u8,
    pub fx_active: u8,
    pub _pad: u8,
    pub act: u32,
    pub cue: i32, // -1 if none, else Act as i32
    pub animal: u32,
    pub head_x: f32,
    pub head_y: f32,
    pub ear_top_y: f32,
    pub paw_x: f32,
    pub paw_y: f32,
    pub anim_t: f32,
    pub anim_heading: f32,
    pub anim_loudness: f32,
    pub accent_rgba: [f32; 4],
    pub canvas_bounds: [f32; 4], // min_x, min_y, max_x, max_y in canvas units
    pub spark_bounds: [f32; 4],  // min_x, min_y, max_x, max_y in screen logical coords
    /// Unified logical screen-space dirty rect `[min_x, min_y, max_x, max_y]` covering the
    /// companion quad, active 2D FX headroom (bubbles/Zzz/hearts/stars/toys), and superhero
    /// sparks. Empty (`[0.0; 4]`) when invisible and spark-free.
    ///
    /// Excludes the OS-dependent click dot and desktop yarn ball (which Windows renders in its
    /// own separate layered window); use [`Self::expanded_dirty_rect`] to union those when needed.
    pub dirty_rect: [f32; 4],
    pub prim_count: u32,
    pub spark_count: u32,
    pub want_fps: u32,
}

impl CatFrameOut {
    /// Returns `Some([min_x, min_y, max_x, max_y])` if the companion/FX/sparks dirty rect is
    /// non-empty.
    #[inline]
    pub fn dirty_rect_opt(&self) -> Option<[f32; 4]> {
        if self.dirty_rect[2] > self.dirty_rect[0] && self.dirty_rect[3] > self.dirty_rect[1] {
            Some(self.dirty_rect)
        } else {
            None
        }
    }

    /// Unions `self.dirty_rect` with an optional pointer click dot (`dot_pos`) and/or interactive
    /// desktop yarn ball (`yarn`) for compositors/overlays that render them on the same surface.
    pub fn expanded_dirty_rect(
        &self,
        dot_pos: Option<(f32, f32)>,
        yarn: Option<&CatYarnState>,
    ) -> Option<[f32; 4]> {
        let mut min_x = f32::INFINITY;
        let mut min_y = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        let mut max_y = f32::NEG_INFINITY;

        let mut include = |l: f32, t: f32, r: f32, b: f32| {
            min_x = min_x.min(l);
            min_y = min_y.min(t);
            max_x = max_x.max(r);
            max_y = max_y.max(b);
        };

        if let Some([l, t, r, b]) = self.dirty_rect_opt() {
            include(l, t, r, b);
        }
        if let Some((mx, my)) = dot_pos {
            if self.alpha > 0.005 {
                include(mx - 14.0, my - 14.0, mx + 14.0, my + 14.0);
            }
        }
        if let Some(y) = yarn {
            if y.present != 0 {
                let yx = y.x as f32;
                let yy = y.y as f32;
                include(yx - 36.0, yy - 36.0, yx + 36.0, yy + 36.0);
            }
        }

        if min_x < max_x && min_y < max_y {
            Some([min_x, min_y, max_x, max_y])
        } else {
            None
        }
    }
}

/// Discrete simulation events emitted during [`CatEngine::step`] (zero-alloc reusable queue).
///
/// Preferred over the scalar `CatFrameOut::cue` in Rust backends so sub-stepped ticks never
/// drop simultaneous audio or state-change cues.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EngineEvent {
    /// Play a vocal/action sound cue for `(act, animal)` with intensity `loudness` (`0.0..=1.0`).
    SoundCue {
        act: u32,
        animal: u32,
        loudness: f32,
    },
    /// Interactive desktop yarn ball appeared or disappeared.
    YarnChanged { present: bool },
}

pub struct CatEngine {
    builtins: Vec<Style>,
    current: Style,
    style_idx: usize,
    config: CatConfig,
    follower: Follower,
    powers: Powers,
    yarn: Yarn,
    secondary: SecondaryState,
    perch: PerchTracker,
    typing_hidden: bool,
    fade: f64,
    last_frame: RigFrame,
    last_sparks: Vec<Spark>,
    spark_scratch: SparkScratch,
    last_toy: CatToySpot,
    last_sticker: StickerTransform,
    events: Vec<EngineEvent>,
    metrics: FrameMetrics,
    last_yarn_present: bool,
    preview_mode: bool,
    reduced_motion: bool,
    max_fps: u32,
    rng: Rng,
}

impl CatEngine {
    pub fn new() -> Self {
        Self::with_seed_rng(Rng::from_time())
    }

    /// Creates a deterministic `CatEngine` seeded from `seed` (ideal for reproducible replay tests).
    pub fn with_seed(seed: u64) -> Self {
        Self::with_seed_rng(Rng::new(seed))
    }

    fn with_seed_rng(mut rng: Rng) -> Self {
        let builtins = Style::builtins();
        let current = builtins[0].clone();
        let follower = Follower::new(Rng::new(rng.next_u64()));
        let powers = Powers::new(Rng::new(rng.next_u64()));
        let yarn = Yarn::with_rng(Rng::new(rng.next_u64()));
        Self {
            builtins,
            current,
            style_idx: 0,
            config: CatConfig::default(),
            follower,
            powers,
            yarn,
            secondary: SecondaryState::new(),
            perch: PerchTracker::default(),
            typing_hidden: false,
            fade: 1.0,
            last_frame: RigFrame::with_capacity(MAX_PRIMS),
            last_sparks: Vec::with_capacity(256),
            spark_scratch: SparkScratch::with_capacity(128),
            last_toy: CatToySpot::default(),
            last_sticker: StickerTransform::default(),
            events: Vec::with_capacity(8),
            metrics: FrameMetrics::new(),
            last_yarn_present: false,
            preview_mode: false,
            reduced_motion: false,
            max_fps: 60,
            rng,
        }
    }

    /// Configures the physical-to-logical input coordinate scale (`1.0` for logical Wayland/macOS
    /// coordinates; per-monitor DPI scale on Win32 physical pixel coordinates) so shake/petting
    /// gestures feel identical across mixed-DPI displays.
    pub fn set_input_dpi_scale(&mut self, scale: f64) {
        self.follower.dpi_scale = scale.clamp(0.5, 4.0);
    }

    /// Enables accessibility Reduced Motion mode: replaces dizzy-fall spins with calm purring and
    /// suppresses flashing superhero power sparks.
    pub fn set_reduced_motion(&mut self, enabled: bool) {
        self.reduced_motion = enabled;
        self.follower.reduced_motion = enabled;
        if enabled {
            self.powers.clear();
        }
    }

    #[inline]
    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    #[inline]
    pub fn metrics(&self) -> &FrameMetrics {
        &self.metrics
    }

    /// Records an external frame timing sample into the rolling telemetry ring buffer.
    #[inline]
    pub fn record_step_us(&mut self, step_us: u32, frame: &CatFrameOut) {
        self.metrics.push(FrameSample {
            step_us,
            prim_count: frame.prim_count.min(u16::MAX as u32) as u16,
            spark_count: frame.spark_count.min(u16::MAX as u32) as u16,
            want_fps: frame.want_fps.min(u16::MAX as u32) as u16,
        });
    }

    /// Returns all discrete events emitted during the most recent [`Self::step`] call.
    #[inline]
    pub fn events(&self) -> &[EngineEvent] {
        &self.events
    }

    /// Sets the target active refresh rate (clamped to `30..=240` Hz) for adaptive `want_fps`
    /// pacing on high-refresh monitors (e.g. 120Hz ProMotion, 144Hz/240Hz displays).
    pub fn set_max_fps(&mut self, max_fps: u32) {
        self.max_fps = max_fps.clamp(30, 240);
    }

    #[inline]
    pub fn max_fps(&self) -> u32 {
        self.max_fps
    }

    /// Updates exact multi-monitor desktop topology (used for L-shaped yarn collision & DPI lookup).
    pub fn set_monitors(&mut self, monitors: &[MonitorRect]) {
        self.yarn.set_monitors(monitors);
    }

    #[inline]
    pub fn monitors(&self) -> &[MonitorRect] {
        self.yarn.monitors()
    }

    #[inline]
    pub fn monitor_at(&self, screen_x: f64, screen_y: f64) -> Option<MonitorRect> {
        self.yarn.monitor_at(screen_x, screen_y)
    }

    pub fn jump(&mut self, screen_x: f64, screen_y: f64) {
        self.follower.jump(screen_x + 60.0, -(screen_y - 30.0));
        self.secondary.reset();
    }

    /// Updates visible desktop window ledges for window-edge perching (sitting/sleeping on top
    /// of active window titlebars).
    pub fn set_windows(&mut self, windows: &[WindowRect]) {
        self.perch.set_windows(windows);
    }

    #[inline]
    pub fn perched_window(&self) -> Option<WindowRect> {
        self.perch.active_window()
    }

    #[inline]
    pub fn secondary(&self) -> &SecondaryState {
        &self.secondary
    }

    pub fn set_config(&mut self, cfg: CatConfig) {
        self.config = cfg;
    }

    pub fn config(&self) -> CatConfig {
        self.config
    }

    pub fn builtins(&self) -> &[Style] {
        &self.builtins
    }

    pub fn current_style(&self) -> &Style {
        &self.current
    }

    pub fn current_style_json(&self) -> String {
        style_to_json(&self.current)
    }

    pub fn builtin_style_json(&self, idx: usize) -> Option<String> {
        self.builtins.get(idx).map(style_to_json)
    }

    pub fn random_style(&mut self) -> Style {
        Style::random(&mut self.rng)
    }

    pub fn set_style(&mut self, style: Style) {
        if style.power != self.current.power {
            self.powers.clear();
        }
        self.current = style;
    }

    pub fn set_style_index(&mut self, idx: usize) {
        if !self.builtins.is_empty() {
            self.style_idx = idx % self.builtins.len();
            self.current = self.builtins[self.style_idx].clone();
            self.powers.clear();
        }
    }

    pub fn set_style_by_id(&mut self, id: &str) -> bool {
        if let Some(pos) = self.builtins.iter().position(|st| st.id == id) {
            self.style_idx = pos;
            self.current = self.builtins[pos].clone();
            self.powers.clear();
            true
        } else {
            false
        }
    }

    pub fn set_style_json(&mut self, json: &str) -> bool {
        if let Some(st) = style_from_json(json) {
            self.set_style(st);
            true
        } else {
            false
        }
    }

    pub fn set_preview_mode(&mut self, enabled: bool) {
        self.preview_mode = enabled;
        if self.preview_mode {
            self.follower.anim.heading = -2.25;
            self.follower.pos_x = 120.0;
            self.follower.pos_y = -58.0;
        }
    }

    pub fn preview_turn(&mut self, delta_rad: f32) {
        if self.preview_mode {
            self.follower.anim.heading = wrap_angle(self.follower.anim.heading + delta_rad);
        }
    }

    pub fn preview_act(&mut self, act: Act) {
        self.follower.anim.toys = Plaything::from_u32(self.config.toy);
        self.follower.anim.play(act, true);
        if act == Act::Meow {
            self.follower.anim.loudness = 0.85;
        }
    }

    pub fn preview_act_id(&mut self, act_id: u32) {
        self.preview_act(Act::from_u32(act_id));
    }

    #[inline]
    pub fn uniforms(&self) -> &Uniforms {
        &self.last_frame.u
    }

    #[inline]
    pub fn prims(&self) -> &[Prim] {
        &self.last_frame.prims
    }

    #[inline]
    pub fn sparks(&self) -> &[Spark] {
        &self.last_sparks
    }

    #[inline]
    pub fn toy_spot(&self) -> CatToySpot {
        self.last_toy
    }

    #[inline]
    pub fn sticker(&self) -> StickerTransform {
        self.last_sticker
    }

    pub fn yarn_toss(&mut self, px: f64, py: f64, left: f64, top: f64, right: f64, bottom: f64) {
        self.yarn.toss(px, py, left, top, right, bottom);
    }

    pub fn yarn_remove(&mut self) {
        self.yarn.remove();
    }

    pub fn yarn_set_bounds(&mut self, left: f64, top: f64, right: f64, bottom: f64) {
        self.yarn.set_bounds(left, top, right, bottom);
    }

    pub fn yarn_hit_test(&self, px: f64, py: f64) -> bool {
        self.yarn.hit_test(px, py)
    }

    pub fn yarn_grab(&mut self) {
        self.yarn.grab();
    }

    pub fn yarn_state(&self) -> CatYarnState {
        CatYarnState {
            present: u8::from(self.yarn.present),
            moving: u8::from(self.yarn.moving()),
            grabbed: u8::from(self.yarn.grabbed),
            _pad: 0,
            x: self.yarn.x,
            y: self.yarn.y,
            spin: self.yarn.spin,
        }
    }

    /// Toggles the desktop yarn ball (removes if present, tosses at `(px, py)` inside bounds if
    /// absent). Returns `true` if yarn is now present.
    pub fn toggle_yarn(
        &mut self,
        px: f64,
        py: f64,
        left: f64,
        top: f64,
        right: f64,
        bottom: f64,
    ) -> bool {
        if self.yarn.present {
            self.yarn.remove();
            false
        } else {
            self.yarn.toss(px, py, left, top, right, bottom);
            true
        }
    }

    pub fn step(&mut self, dt: f64, input: CatMouseInput) -> CatFrameOut {
        let dt = dt.clamp(0.001, 0.05);
        let k = (self.config.size_percent / 100.0).clamp(0.25, 2.5);
        self.follower.size = k;
        self.follower.allow_sleep = self.config.allow_sleep != 0;
        self.follower.toy = Plaything::from_u32(self.config.toy);

        let was_x = self.follower.pos_x;
        let was_y = self.follower.pos_y;
        self.events.clear();

        // Deterministic sub-stepping: caps each physics integration step to <= 1/60s so lag spikes
        // never overshoot springs while high-refresh ticks (120/144/240Hz) run in a single step.
        const MAX_SUBSTEP: f64 = 1.0 / 60.0;
        let substeps = ((dt / MAX_SUBSTEP).ceil() as u32).clamp(1, 4);
        let sub_dt = dt / (substeps as f64);
        let mut frame_cue: Option<Act> = None;

        if self.preview_mode {
            self.follower.cue = None;
            self.follower.anim.toys = self.follower.toy;
            if self.follower.anim.act == Act::Run {
                self.follower.anim.gait = 2.6;
            } else if self.follower.anim.act == Act::Walk {
                self.follower.anim.gait = 1.6;
            }
            for _ in 0..substeps {
                self.follower.anim.step(sub_dt as f32);
                if self.follower.anim.finished() {
                    self.follower.anim.play(Act::Idle, false);
                }
            }
        } else {
            let animal_id = self.current.animal as u32;
            let (target_x, target_y) = self.perch.step(
                dt,
                input.screen_x,
                input.screen_y,
                self.follower.idle,
                input.dragging_window != 0 || input.left != 0,
            );
            for step_idx in 0..substeps {
                let first = step_idx == 0;
                let sample = MouseSample {
                    x: target_x,
                    y: -target_y,
                    left: input.left != 0,
                    right: input.right != 0,
                    other: input.other != 0,
                    left_clicks: if first { input.left_clicks } else { 0 },
                    right_clicks: if first { input.right_clicks } else { 0 },
                    other_clicks: if first { input.other_clicks } else { 0 },
                    scroll: if first { input.scroll } else { 0.0 },
                    volume: if first && input.has_volume != 0 {
                        Some(input.volume)
                    } else {
                        None
                    },
                    busy: input.busy != 0,
                    small: input.small != 0,
                    typed: first && input.typed != 0,
                    dragging_window: input.dragging_window != 0,
                    window_event: if first { input.window_event } else { 0 },
                };
                self.follower.step(sub_dt, sample);
                if let Some(cue_act) = self.follower.cue {
                    if frame_cue.is_none() {
                        frame_cue = Some(cue_act);
                    }
                    self.events.push(EngineEvent::SoundCue {
                        act: cue_act as u32,
                        animal: animal_id,
                        loudness: self.follower.anim.loudness,
                    });
                }
                self.yarn
                    .step(sub_dt, input.screen_x, input.screen_y, input.left != 0);
            }
            self.follower.cue = frame_cue;
            if self.yarn.present != self.last_yarn_present {
                self.last_yarn_present = self.yarn.present;
                self.events.push(EngineEvent::YarnChanged {
                    present: self.yarn.present,
                });
            }
        }

        if !self.preview_mode {
            if input.typed != 0 && self.config.hide_typing != 0 && self.follower.idle > 0.3 {
                self.typing_hidden = true;
            }
            if self.follower.idle < 0.05
                || (self.follower.calm > 30.0 && self.follower.anim.act == Act::Play)
            {
                self.typing_hidden = false;
            }
        } else {
            self.typing_hidden = false;
        }
        let fade_target = if self.typing_hidden { 0.0 } else { 1.0 };
        self.fade += (fade_target - self.fade) * (1.0 - (-10.0 * dt).exp());

        let style = &self.current;
        if !self.preview_mode && !self.reduced_motion {
            self.secondary.step(
                dt as f32,
                self.follower.pos_x,
                self.follower.pos_y,
                self.follower.anim.heading,
                self.follower.anim.turn_rate,
            );
        }
        let a = &self.follower.anim;
        let mut pose = a.pose;
        if !self.preview_mode && !self.reduced_motion {
            let tip = self.secondary.tail_tip_offset();
            pose.tail_side = (pose.tail_side + tip.y * 0.045).clamp(-1.4, 1.4);
            pose.tail_side_curl = (pose.tail_side_curl + tip.y * 0.03).clamp(-1.4, 1.4);
            pose.tail_up = (pose.tail_up + tip.z * 0.025).clamp(-0.9, 1.3);
            pose.ear_back = (pose.ear_back - self.secondary.ear_lag.x * 0.06).clamp(-0.4, 1.0);
        }
        let spinner = if a.act == Act::Loading {
            frac(a.time * 1.1)
        } else {
            -1.0
        };
        build_rig_into(
            &mut self.last_frame,
            &pose,
            style,
            a.heading + a.spin(),
            a.eyes(),
            spinner,
            a.time,
            1.0,
            a.wind + self.secondary.cape_sway.abs() * 0.04,
        );

        let q = k * self.follower.shrink;
        let alpha = (self.fade * self.config.opacity) as f32;

        // Toy spot in canvas coordinates (240x220, Y up)
        if a.toy_show > 0.02 {
            let s = a.toy.spot(a.toy_time);
            let h = a.heading;
            let proj = |vx: f32, vy: f32, vz: f32| -> (f32, f32) {
                (
                    120.0 + (vx * h.cos() - vy * h.sin()),
                    58.0 + ((vx * h.sin() + vy * h.cos()) * 0.42 + vz * 0.9075),
                )
            };
            let (px, py) = proj(s.p.x, s.p.y, s.p.z);
            let (lx, ly) = proj(s.p.x, s.p.y, 0.0);
            let far = (1.0 - s.p.z / 90.0).max(0.4);
            self.last_toy = CatToySpot {
                x: px,
                y: py,
                shadow_x: lx,
                shadow_y: ly,
                far,
                turn: s.turn * if h.cos() <= 0.0 { -1.0 } else { 1.0 },
                back: u8::from(s.back),
                behind_cat: u8::from(a.act == Act::Play && h.sin() > 0.1),
                _pad: [0; 2],
                show: a.toy_show,
                toy_id: a.toy as u32,
                time: a.toy_time,
            };
        } else {
            self.last_toy = CatToySpot::default();
        }

        // Sticker transform
        self.last_sticker = compute_sticker(a);

        // Superhero powers (zero-allocation reuse of `last_sparks` + `spark_scratch`)
        let h = a.heading as f64;
        let paw_world = (
            self.follower.pos_x + h.cos() * 33.0 * q,
            self.follower.pos_y + h.sin() * 33.0 * 0.42 * q,
        );
        let eff_power = if style.animal == Animal::Picture || self.reduced_motion {
            Power::None
        } else {
            style.power
        };
        self.powers.step(
            dt,
            eff_power,
            style,
            (self.follower.pos_x, self.follower.pos_y),
            q,
            a.act,
            self.follower.cue,
            paw_world,
            alpha < 0.5,
        );
        self.powers
            .write_sparks_into(style, q, &mut self.last_sparks, &mut self.spark_scratch);

        let mut sp_min_x = f32::INFINITY;
        let mut sp_min_y = f32::INFINITY;
        let mut sp_max_x = f32::NEG_INFINITY;
        let mut sp_max_y = f32::NEG_INFINITY;
        for sp in &mut self.last_sparks {
            sp.ab[1] = -sp.ab[1];
            sp.ab[3] = -sp.ab[3];
            let r = sp.shape[0].max(sp.shape[1]);
            let pad = if sp.shape[2] < 0.5 {
                r * 4.0 + 4.0
            } else {
                r * 1.5 + 3.0
            };
            sp_min_x = sp_min_x.min(sp.ab[0] - pad).min(sp.ab[2] - pad);
            sp_max_x = sp_max_x.max(sp.ab[0] + pad).max(sp.ab[2] + pad);
            sp_min_y = sp_min_y.min(sp.ab[1] - pad).min(sp.ab[3] - pad);
            sp_max_y = sp_max_y.max(sp.ab[1] + pad).max(sp.ab[3] + pad);
        }
        let spark_bounds = if sp_min_x.is_finite() {
            [sp_min_x, sp_min_y, sp_max_x, sp_max_y]
        } else {
            [0.0; 4]
        };

        let quad_w = (CANVAS_W as f64) * q;
        let quad_h = (CANVAS_H as f64) * q;
        let quad_left = self.follower.pos_x - (ORIGIN_X as f64) * q;
        let quad_bottom = -self.follower.pos_y + (ORIGIN_Y as f64) * q;
        let quad_top = quad_bottom - quad_h;

        let fx_active = a.toy_show > 0.02
            || matches!(
                a.act,
                Act::LeftPaw
                    | Act::RightPaw
                    | Act::BothPaws
                    | Act::Sleep
                    | Act::Meow
                    | Act::Purr
                    | Act::Fall
            );

        // Unified logical screen-space dirty rect (companion + 2D FX headroom + sparks)
        let mut d_min_x = f32::INFINITY;
        let mut d_min_y = f32::INFINITY;
        let mut d_max_x = f32::NEG_INFINITY;
        let mut d_max_y = f32::NEG_INFINITY;
        if alpha > 0.005 {
            let ql = quad_left as f32;
            let qt = quad_top as f32;
            let qw = quad_w as f32;
            let qh = quad_h as f32;
            d_min_x = ql - 8.0;
            d_min_y = qt - 8.0;
            d_max_x = ql + qw + 8.0;
            d_max_y = qt + qh + 8.0;

            if matches!(a.act, Act::Sleep | Act::Fall | Act::Purr | Act::Meow) {
                let sf = (q as f32).max(0.6);
                let pad_x = 56.0 * sf;
                let pad_top = 68.0 * sf;
                d_min_x -= pad_x;
                d_max_x += pad_x;
                d_min_y -= pad_top;

                // Also ensure headroom around the character's ear top in screen Y-down coords
                let hx = ql + self.last_frame.head.x * (q as f32);
                let ey = qt + (CANVAS_H - self.last_frame.ear_top.y) * (q as f32);
                d_min_x = d_min_x.min(hx - 88.0 * sf);
                d_max_x = d_max_x.max(hx + 88.0 * sf);
                d_min_y = d_min_y.min(ey - 112.0 * sf);
            }
        }
        if !self.last_sparks.is_empty() && spark_bounds[2] > spark_bounds[0] {
            d_min_x = d_min_x.min(spark_bounds[0] - 8.0);
            d_min_y = d_min_y.min(spark_bounds[1] - 8.0);
            d_max_x = d_max_x.max(spark_bounds[2] + 8.0);
            d_max_y = d_max_y.max(spark_bounds[3] + 8.0);
        }
        let dirty_rect = if d_min_x < d_max_x && d_min_y < d_max_y {
            [d_min_x, d_min_y, d_max_x, d_max_y]
        } else {
            [0.0; 4]
        };

        let quiet = !self.preview_mode
            && self.follower.idle > 1.5
            && (self.follower.pos_x - was_x).hypot(self.follower.pos_y - was_y) < 0.05
            && !self.yarn.moving()
            && self.powers.is_empty()
            && a.act != Act::Play;
        let want_fps = if a.act == Act::Sleep && self.follower.idle > 45.0 {
            15
        } else if quiet {
            (self.max_fps / 2).clamp(24, 60)
        } else {
            self.max_fps
        };

        CatFrameOut {
            quad_left,
            quad_top,
            quad_width: quad_w,
            quad_height: quad_h,
            scale: q as f32,
            alpha,
            show_dot: u8::from(
                self.config.show_dot != 0 && self.config.hide_pointer != 0 && !self.typing_hidden,
            ),
            is_picture: u8::from(style.animal == Animal::Picture),
            fx_active: u8::from(fx_active),
            _pad: 0,
            act: a.act as u32,
            cue: self.follower.cue.map(|c| c as i32).unwrap_or(-1),
            animal: style.animal as u32,
            head_x: self.last_frame.head.x,
            head_y: self.last_frame.head.y,
            ear_top_y: self.last_frame.ear_top.y,
            paw_x: self.last_frame.paw.x,
            paw_y: self.last_frame.paw.y,
            anim_t: a.t,
            anim_heading: a.heading,
            anim_loudness: a.loudness,
            accent_rgba: hex_to_rgba(&style.accent, 1.0),
            canvas_bounds: self.last_frame.bounds,
            spark_bounds,
            dirty_rect,
            prim_count: self.last_frame.prims.len() as u32,
            spark_count: self.last_sparks.len() as u32,
            want_fps,
        }
    }
}

impl Default for CatEngine {
    fn default() -> Self {
        Self::new()
    }
}
