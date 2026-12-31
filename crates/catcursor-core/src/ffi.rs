//! Thin C ABI wrapper around [`crate::engine::CatEngine`] for native C/C++/ObjC/Swift hosts
//! (such as the KDE Plasma 6 KWin compositor effect and future macOS native bridges).
//!
//! Rust callers in this workspace should use [`crate::engine::CatEngine`] directly.

#![allow(clippy::missing_safety_doc)]

use std::ffi::{c_char, CStr};

pub use crate::engine::{
    CatConfig, CatEngine, CatFrameOut, CatMouseInput, CatToySpot, CatYarnState, MonitorRect,
    WindowRect, CATCURSOR_ABI_VERSION,
};
use crate::json::style_to_json;
use crate::powers::Spark;
use crate::rig::{Prim, Uniforms};
use crate::sticker::StickerTransform;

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

#[unsafe(no_mangle)]
pub extern "C" fn cat_engine_abi_version() -> u32 {
    CATCURSOR_ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "C" fn cat_engine_new() -> *mut CatEngine {
    Box::into_raw(Box::new(CatEngine::new()))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_free(engine: *mut CatEngine) {
    if !engine.is_null() {
        unsafe { drop(Box::from_raw(engine)) };
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_jump(engine: *mut CatEngine, screen_x: f64, screen_y: f64) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.jump(screen_x, screen_y);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_config(engine: *mut CatEngine, cfg: CatConfig) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.set_config(cfg);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_max_fps(engine: *mut CatEngine, max_fps: u32) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.set_max_fps(max_fps);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_input_dpi_scale(engine: *mut CatEngine, scale: f64) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.set_input_dpi_scale(scale);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_reduced_motion(engine: *mut CatEngine, enabled: u8) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.set_reduced_motion(enabled != 0);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_monitors(
    engine: *mut CatEngine,
    monitors: *const MonitorRect,
    count: usize,
) {
    if let Some(e) = unsafe { engine.as_mut() } {
        if monitors.is_null() || count == 0 {
            e.set_monitors(&[]);
        } else {
            let slice = unsafe { std::slice::from_raw_parts(monitors, count.min(32)) };
            e.set_monitors(slice);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_windows(
    engine: *mut CatEngine,
    windows: *const WindowRect,
    count: usize,
) {
    if let Some(e) = unsafe { engine.as_mut() } {
        if windows.is_null() || count == 0 {
            e.set_windows(&[]);
        } else {
            let slice = unsafe { std::slice::from_raw_parts(windows, count.min(64)) };
            e.set_windows(slice);
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_style_count(engine: *const CatEngine) -> u32 {
    unsafe { engine.as_ref() }
        .map(|e| e.builtins().len() as u32)
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_get_builtin_json(
    engine: *const CatEngine,
    idx: u32,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    let Some(json) = e.builtin_style_json(idx as usize) else {
        return 0;
    };
    write_cstr(&json, buf, buf_len)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_get_style_json(
    engine: *const CatEngine,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    let Some(e) = (unsafe { engine.as_ref() }) else {
        return 0;
    };
    write_cstr(&e.current_style_json(), buf, buf_len)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_random_style_json(
    engine: *mut CatEngine,
    buf: *mut c_char,
    buf_len: usize,
) -> usize {
    let Some(e) = (unsafe { engine.as_mut() }) else {
        return 0;
    };
    let s = e.random_style();
    write_cstr(&style_to_json(&s), buf, buf_len)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_style_index(engine: *mut CatEngine, idx: u32) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.set_style_index(idx as usize);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_style_by_id(
    engine: *mut CatEngine,
    id: *const c_char,
) -> u8 {
    let (Some(e), Some(cstr)) = (
        unsafe { engine.as_mut() },
        (!id.is_null()).then(|| unsafe { CStr::from_ptr(id) }),
    ) else {
        return 0;
    };
    let Ok(s) = cstr.to_str() else {
        return 0;
    };
    u8::from(e.set_style_by_id(s))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_style_json(
    engine: *mut CatEngine,
    json: *const c_char,
) -> u8 {
    let (Some(e), Some(cstr)) = (
        unsafe { engine.as_mut() },
        (!json.is_null()).then(|| unsafe { CStr::from_ptr(json) }),
    ) else {
        return 0;
    };
    let Ok(s) = cstr.to_str() else {
        return 0;
    };
    u8::from(e.set_style_json(s))
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_set_preview_mode(engine: *mut CatEngine, enabled: u8) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.set_preview_mode(enabled != 0);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_preview_turn(engine: *mut CatEngine, delta_rad: f32) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.preview_turn(delta_rad);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_preview_act(engine: *mut CatEngine, act_id: u32) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.preview_act_id(act_id);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_step(
    engine: *mut CatEngine,
    dt: f64,
    input: CatMouseInput,
) -> CatFrameOut {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.step(dt, input)
    } else {
        unsafe { std::mem::zeroed() }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_uniforms(engine: *const CatEngine) -> *const Uniforms {
    unsafe { engine.as_ref() }
        .map(|e| e.uniforms() as *const Uniforms)
        .unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_prims(engine: *const CatEngine) -> *const Prim {
    unsafe { engine.as_ref() }
        .map(|e| e.prims().as_ptr())
        .unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_sparks(engine: *const CatEngine) -> *const Spark {
    unsafe { engine.as_ref() }
        .map(|e| e.sparks().as_ptr())
        .unwrap_or(std::ptr::null())
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_toy_spot(engine: *const CatEngine) -> CatToySpot {
    unsafe { engine.as_ref() }
        .map(CatEngine::toy_spot)
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_sticker(engine: *const CatEngine) -> StickerTransform {
    unsafe { engine.as_ref() }
        .map(CatEngine::sticker)
        .unwrap_or_default()
}

// ---- Yarn FFI ----

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_yarn_toss(
    engine: *mut CatEngine,
    px: f64,
    py: f64,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.yarn_toss(px, py, left, top, right, bottom);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_yarn_remove(engine: *mut CatEngine) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.yarn_remove();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_yarn_set_bounds(
    engine: *mut CatEngine,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.yarn_set_bounds(left, top, right, bottom);
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_yarn_hit_test(engine: *const CatEngine, px: f64, py: f64) -> u8 {
    unsafe { engine.as_ref() }
        .map(|e| u8::from(e.yarn_hit_test(px, py)))
        .unwrap_or(0)
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_yarn_grab(engine: *mut CatEngine) {
    if let Some(e) = unsafe { engine.as_mut() } {
        e.yarn_grab();
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn cat_engine_yarn_state(engine: *const CatEngine) -> CatYarnState {
    unsafe { engine.as_ref() }
        .map(CatEngine::yarn_state)
        .unwrap_or_default()
}
