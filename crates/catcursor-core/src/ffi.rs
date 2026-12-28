#![allow(clippy::missing_safety_doc)]

use std::ffi::{c_char, CStr};

use crate::follower::{Follower, MouseSample};
use crate::json::{style_from_json, style_to_json};
use crate::math::{frac, hex_to_rgba, Rng};
use crate::pose::Act;
use crate::powers::{Powers, Spark};
use crate::rig::{build_rig, Prim, RigFrame, Uniforms, CANVAS_H, CANVAS_W, ORIGIN_X, ORIGIN_Y};
use crate::sticker::{compute_sticker, StickerTransform};
use crate::style::{Animal, Power, Style};
use crate::toys::Plaything;
use crate::yarn::Yarn;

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
    pub prim_count: u32,
    pub spark_count: u32,
    pub want_fps: u32,
}

pub struct CatEngine {
    builtins: Vec<Style>,
    current: Style,
    style_idx: usize,
    config: CatConfig,
    follower: Follower,
    powers: Powers,
    yarn: Yarn,
    typing_hidden: bool,
    fade: f64,
    last_frame: RigFrame,
    last_sparks: Vec<Spark>,
    last_toy: CatToySpot,
    last_sticker: StickerTransform,
    preview_mode: bool,
    rng: Rng,
}

impl CatEngine {
    pub fn new() -> Self {
        let builtins = Style::builtins();
        let current = builtins[0].clone();
        Self {
            builtins,
            current,
            style_idx: 0,
            config: CatConfig::default(),
            follower: Follower::default(),
            powers: Powers::default(),
            yarn: Yarn::default(),
            typing_hidden: false,
            fade: 1.0,
            last_frame: RigFrame::default(),
            last_sparks: Vec::new(),
            last_toy: CatToySpot::default(),
            last_sticker: StickerTransform::default(),
            preview_mode: false,
            rng: Rng::from_time(),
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

        if self.preview_mode {
            self.follower.cue = None;
            self.follower.anim.toys = self.follower.toy;
            if self.follower.anim.act == Act::Run {
                self.follower.anim.gait = 2.6;
            } else if self.follower.anim.act == Act::Walk {
                self.follower.anim.gait = 1.6;
            }
            self.follower.anim.step(dt as f32);
            if self.follower.anim.finished() {
                self.follower.anim.play(Act::Idle, false);
            }
        } else {
            let sample = MouseSample {
                x: input.screen_x,
                y: -input.screen_y,
                left: input.left != 0,
                right: input.right != 0,
                other: input.other != 0,
                left_clicks: input.left_clicks,
                right_clicks: input.right_clicks,
                other_clicks: input.other_clicks,
                scroll: input.scroll,
                volume: if input.has_volume != 0 {
                    Some(input.volume)
                } else {
                    None
                },
                busy: input.busy != 0,
                small: input.small != 0,
                typed: input.typed != 0,
                dragging_window: input.dragging_window != 0,
                window_event: input.window_event,
            };
            self.follower.step(dt, sample);
            self.yarn
                .step(dt, input.screen_x, input.screen_y, input.left != 0);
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
        let a = &self.follower.anim;
        let spinner = if a.act == Act::Loading {
            frac(a.time * 1.1)
        } else {
            -1.0
        };
        let rig = build_rig(
            &a.pose,
            style,
            a.heading + a.spin(),
            a.eyes(),
            spinner,
            a.time,
            1.0,
            a.wind,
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

        // Superhero powers
        let h = a.heading as f64;
        let paw_world = (
            self.follower.pos_x + h.cos() * 33.0 * q,
            self.follower.pos_y + h.sin() * 33.0 * 0.42 * q,
        );
        let eff_power = if style.animal == Animal::Picture {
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
        let mut sparks = self.powers.sparks(style, q);
        let mut sp_min_x = f32::INFINITY;
        let mut sp_min_y = f32::INFINITY;
        let mut sp_max_x = f32::NEG_INFINITY;
        let mut sp_max_y = f32::NEG_INFINITY;
        for sp in &mut sparks {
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

        let quiet = !self.preview_mode
            && self.follower.idle > 1.5
            && (self.follower.pos_x - was_x).hypot(self.follower.pos_y - was_y) < 0.05
            && !self.yarn.moving()
            && self.powers.is_empty()
            && a.act != Act::Play;
        let want_fps = if a.act == Act::Sleep && self.follower.idle > 45.0 {
            15
        } else if quiet {
            30
        } else {
            60
        };

        let out = CatFrameOut {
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
            head_x: rig.head.x,
            head_y: rig.head.y,
            ear_top_y: rig.ear_top.y,
            paw_x: rig.paw.x,
            paw_y: rig.paw.y,
            anim_t: a.t,
            anim_heading: a.heading,
            anim_loudness: a.loudness,
            accent_rgba: hex_to_rgba(&style.accent, 1.0),
            canvas_bounds: rig.bounds,
            spark_bounds,
            prim_count: rig.prims.len() as u32,
            spark_count: sparks.len() as u32,
            want_fps,
        };

        self.last_frame = rig;
        self.last_sparks = sparks;
        out
    }
}

impl Default for CatEngine {
    fn default() -> Self {
        Self::new()
    }
}

fn write_cstr(src: &str, buf: *mut c_char, buf_len: usize) -> usize {
    if buf.is_null() || buf_len == 0 {
        return src.len();
    }
    let bytes = src.as_bytes();
    let n = bytes.len().min(buf_len - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buf as *mut u8, n);
        *buf.add(n) = 0;
    }
    n
}

#[no_mangle]
pub extern "C" fn cat_engine_new() -> *mut CatEngine {
    Box::into_raw(Box::new(CatEngine::new()))
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_free(engine: *mut CatEngine) {
    if !engine.is_null() {
        drop(Box::from_raw(engine));
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_jump(engine: *mut CatEngine, screen_x: f64, screen_y: f64) {
    if let Some(e) = engine.as_mut() {
        e.follower.jump(screen_x + 60.0, -(screen_y - 30.0));
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_set_config(engine: *mut CatEngine, cfg: CatConfig) {
    if let Some(e) = engine.as_mut() {
        e.config = cfg;
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_style_count(engine: *const CatEngine) -> u32 {
    engine.as_ref().map(|e| e.builtins.len() as u32).unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_get_builtin_json(
    engine: *const CatEngine,
    idx: u32,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    let Some(e) = engine.as_ref() else { return 0 };
    let Some(s) = e.builtins.get(idx as usize) else {
        return 0;
    };
    write_cstr(&style_to_json(s), buf, buf_len)
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_get_style_json(
    engine: *const CatEngine,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    let Some(e) = engine.as_ref() else { return 0 };
    write_cstr(&style_to_json(&e.current), buf, buf_len)
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_random_style_json(
    engine: *mut CatEngine,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    let Some(e) = engine.as_mut() else { return 0 };
    let s = Style::random(&mut e.rng);
    write_cstr(&style_to_json(&s), buf, buf_len)
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_set_style_index(engine: *mut CatEngine, idx: u32) {
    if let Some(e) = engine.as_mut() {
        if !e.builtins.is_empty() {
            e.style_idx = (idx as usize) % e.builtins.len();
            e.current = e.builtins[e.style_idx].clone();
            e.powers.clear();
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_set_style_by_id(
    engine: *mut CatEngine,
    id: *const c_char,
) -> u8 {
    let (Some(e), Some(cstr)) = (engine.as_mut(), (!id.is_null()).then(|| CStr::from_ptr(id)))
    else {
        return 0;
    };
    let Ok(s) = cstr.to_str() else {
        return 0;
    };
    if let Some(pos) = e.builtins.iter().position(|st| st.id == s) {
        e.style_idx = pos;
        e.current = e.builtins[pos].clone();
        e.powers.clear();
        1
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_set_style_json(
    engine: *mut CatEngine,
    json: *const c_char,
) -> u8 {
    let (Some(e), Some(cstr)) = (engine.as_mut(), (!json.is_null()).then(|| CStr::from_ptr(json)))
    else {
        return 0;
    };
    let Ok(s) = cstr.to_str() else {
        return 0;
    };
    if let Some(st) = style_from_json(s) {
        if st.power != e.current.power {
            e.powers.clear();
        }
        e.current = st;
        1
    } else {
        0
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_set_preview_mode(engine: *mut CatEngine, enabled: u8) {
    if let Some(e) = engine.as_mut() {
        e.preview_mode = enabled != 0;
        if e.preview_mode {
            e.follower.anim.heading = -2.25;
            e.follower.pos_x = 120.0;
            e.follower.pos_y = -58.0;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_preview_turn(engine: *mut CatEngine, delta_rad: f32) {
    if let Some(e) = engine.as_mut() {
        if e.preview_mode {
            e.follower.anim.heading = crate::math::wrap_angle(e.follower.anim.heading + delta_rad);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_preview_act(engine: *mut CatEngine, act_id: u32) {
    if let Some(e) = engine.as_mut() {
        let act = match act_id {
            0 => Act::Idle,
            1 => Act::Walk,
            2 => Act::Run,
            3 => Act::Sit,
            4 => Act::Loading,
            5 => Act::Sleep,
            6 => Act::Wake,
            7 => Act::LeftPaw,
            8 => Act::RightPaw,
            9 => Act::BothPaws,
            10 => Act::Drag,
            11 => Act::Fall,
            12 => Act::Purr,
            13 => Act::Stretch,
            14 => Act::Meow,
            15 => Act::Roll,
            16 => Act::Play,
            _ => Act::Idle,
        };
        e.follower.anim.toys = Plaything::from_u32(e.config.toy);
        e.follower.anim.play(act, true);
        if act == Act::Meow {
            e.follower.anim.loudness = 0.85;
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_step(
    engine: *mut CatEngine,
    dt: f64,
    input: CatMouseInput,
) -> CatFrameOut {
    if let Some(e) = engine.as_mut() {
        e.step(dt, input)
    } else {
        std::mem::zeroed()
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_uniforms(engine: *const CatEngine) -> *const Uniforms {
    engine
        .as_ref()
        .map(|e| &e.last_frame.u as *const Uniforms)
        .unwrap_or(std::ptr::null())
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_prims(engine: *const CatEngine) -> *const Prim {
    engine
        .as_ref()
        .map(|e| e.last_frame.prims.as_ptr())
        .unwrap_or(std::ptr::null())
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_sparks(engine: *const CatEngine) -> *const Spark {
    engine
        .as_ref()
        .map(|e| e.last_sparks.as_ptr())
        .unwrap_or(std::ptr::null())
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_toy_spot(engine: *const CatEngine) -> CatToySpot {
    engine.as_ref().map(|e| e.last_toy).unwrap_or_default()
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_sticker(engine: *const CatEngine) -> StickerTransform {
    engine.as_ref().map(|e| e.last_sticker).unwrap_or_default()
}

// ---- Yarn FFI ----

#[no_mangle]
pub unsafe extern "C" fn cat_engine_yarn_toss(
    engine: *mut CatEngine,
    px: f64,
    py: f64,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) {
    if let Some(e) = engine.as_mut() {
        e.yarn.toss(px, py, left, top, right, bottom);
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_yarn_remove(engine: *mut CatEngine) {
    if let Some(e) = engine.as_mut() {
        e.yarn.remove();
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_yarn_set_bounds(
    engine: *mut CatEngine,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) {
    if let Some(e) = engine.as_mut() {
        e.yarn.set_bounds(left, top, right, bottom);
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_yarn_hit_test(engine: *const CatEngine, px: f64, py: f64) -> u8 {
    engine
        .as_ref()
        .map(|e| u8::from(e.yarn.hit_test(px, py)))
        .unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_yarn_grab(engine: *mut CatEngine) {
    if let Some(e) = engine.as_mut() {
        e.yarn.grab();
    }
}

#[no_mangle]
pub unsafe extern "C" fn cat_engine_yarn_state(engine: *const CatEngine) -> CatYarnState {
    if let Some(e) = engine.as_ref() {
        CatYarnState {
            present: u8::from(e.yarn.present),
            moving: u8::from(e.yarn.moving()),
            grabbed: u8::from(e.yarn.grabbed),
            _pad: 0,
            x: e.yarn.x,
            y: e.yarn.y,
            spin: e.yarn.spin,
        }
    } else {
        CatYarnState::default()
    }
}
