use std::cell::RefCell;

use catcursor_core::json::style_to_json;
use catcursor_core::math::Rng;
use catcursor_core::pose::{Act, Animator};
use catcursor_core::rig::{build_rig_into, Prim, RigFrame, Uniforms, CANVAS_H, MAX_PRIMS};
use catcursor_core::style::Style;

const UNIFORM_FLOATS: usize = 64;
const BOUNDS_FLOATS: usize = 4;
const PRIM_FLOATS: usize = 20;
const FRAME_BUF_LEN: usize = UNIFORM_FLOATS + BOUNDS_FLOATS + 1 + MAX_PRIMS * PRIM_FLOATS;
const MAX_SLOTS: usize = 8;

struct AnimSlot {
    anim: Animator,
    last_act: Act,
    total_time: f32,
}

impl AnimSlot {
    fn new(seed: u64, initial: Act) -> Self {
        let mut anim = Animator::new(Rng::new(seed));
        anim.play(initial, true);
        anim.snap();
        Self {
            anim,
            last_act: initial,
            total_time: 0.0,
        }
    }
}

struct WasmState {
    builtins: Vec<Style>,
    builtins_json: Vec<u8>,
    slots: Vec<AnimSlot>,
    rig: RigFrame,
    frame_buf: [f32; FRAME_BUF_LEN],
}

impl WasmState {
    fn new() -> Self {
        let builtins = Style::builtins();
        let items: Vec<String> = builtins.iter().map(style_to_json).collect();
        let builtins_json = format!("[{}]", items.join(",")).into_bytes();
        let mut slots = Vec::with_capacity(MAX_SLOTS);
        for i in 0..MAX_SLOTS {
            let init_act = if i == 0 { Act::Sleep } else { Act::Idle };
            slots.push(AnimSlot::new(42 + (i as u64) * 131, init_act));
        }
        Self {
            builtins,
            builtins_json,
            slots,
            rig: RigFrame::with_capacity(MAX_PRIMS),
            frame_buf: [0.0; FRAME_BUF_LEN],
        }
    }
}

thread_local! {
    static STATE: RefCell<WasmState> = RefCell::new(WasmState::new());
}

#[unsafe(no_mangle)]
pub extern "C" fn builtins_count() -> u32 {
    STATE.with(|s| s.borrow().builtins.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn builtins_json_ptr() -> *const u8 {
    STATE.with(|s| s.borrow().builtins_json.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn builtins_json_len() -> u32 {
    STATE.with(|s| s.borrow().builtins_json.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn frame_buf_ptr() -> *const f32 {
    STATE.with(|s| s.borrow().frame_buf.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn render_frame(
    style_idx: u32,
    act_u32: u32,
    yaw: f32,
    dt: f32,
    scale: f32,
    shadow: f32,
) -> u32 {
    render_frame_slot(0, style_idx, act_u32, yaw, dt, scale, shadow)
}

#[unsafe(no_mangle)]
pub extern "C" fn render_frame_slot(
    slot_id: u32,
    style_idx: u32,
    act_u32: u32,
    yaw: f32,
    dt: f32,
    scale: f32,
    shadow: f32,
) -> u32 {
    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        let idx = (style_idx as usize).min(st.builtins.len().saturating_sub(1));
        let style = st.builtins[idx].clone();
        let s_idx = (slot_id as usize).min(MAX_SLOTS - 1);

        let target_act = Act::from_u32(act_u32);
        let safe_dt = if dt.is_finite() { dt.clamp(0.0, 0.05) } else { 1.0 / 60.0 };

        let (eyes, wind, pose, time) = {
            let slot = &mut st.slots[s_idx];
            if target_act != slot.last_act {
                slot.anim.play(target_act, false);
                slot.last_act = target_act;
            }
            slot.anim.step(safe_dt);
            slot.total_time += safe_dt;
            (slot.anim.eyes(), slot.anim.wind, slot.anim.pose, slot.total_time)
        };

        let clamped_scale = scale.clamp(0.4, 4.0);
        build_rig_into(
            &mut st.rig,
            &pose,
            &style,
            yaw,
            eyes,
            -1.0,
            time,
            shadow.clamp(0.0, 1.0),
            wind,
        );
        st.rig.u.view[0] = clamped_scale;
        st.rig.u.view[1] = CANVAS_H * clamped_scale;

        let prim_count = st.rig.prims.len().min(MAX_PRIMS);
        let bounds = st.rig.bounds;

        unsafe {
            let u_floats = std::slice::from_raw_parts(
                (&st.rig.u as *const Uniforms) as *const f32,
                UNIFORM_FLOATS,
            );
            st.frame_buf[0..UNIFORM_FLOATS].copy_from_slice(u_floats);
            st.frame_buf[64..68].copy_from_slice(&bounds);
            st.frame_buf[68] = prim_count as f32;

            if prim_count > 0 {
                let p_floats = std::slice::from_raw_parts(
                    st.rig.prims.as_ptr() as *const f32,
                    prim_count * (std::mem::size_of::<Prim>() / 4),
                );
                st.frame_buf[69..69 + p_floats.len()].copy_from_slice(p_floats);
            }
        }

        prim_count as u32
    })
}
