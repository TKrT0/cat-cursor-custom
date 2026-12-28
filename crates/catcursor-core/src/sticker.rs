use std::f32::consts::PI;

use crate::pose::{Act, Animator};

/// Exact sticker (emoji or custom image) animation transform in canvas units (240x220, Y up).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct StickerTransform {
    pub x: f32,
    pub y: f32,
    pub rot: f32,
    pub sx: f32,
    pub sy: f32,
    pub shadow_sx: f32,
    pub spin_center: u8,
    pub _pad: [u8; 3],
}

pub fn compute_sticker(a: &Animator) -> StickerTransform {
    let t = a.t;
    let big_t = a.time;
    let w = a.phase * 2.0 * PI;
    let left: f32 = if a.heading.cos() <= 0.0 { 1.0 } else { -1.0 };

    let mut x = 0.0f32;
    let mut y = 0.0f32;
    let mut rot = 0.0f32;
    let mut sx = 1.0f32;
    let mut sy = 1.0f32;

    match a.act {
        Act::Walk | Act::Drag => {
            y = w.sin().abs() * 9.0;
            rot = w.sin() * 0.12;
            sy = 1.0 + (w * 2.0).sin() * 0.05;
            sx = 2.0 - sy;
        }
        Act::Run => {
            y = w.sin().abs() * 16.0;
            rot = left * 0.2 + w.sin() * 0.08;
            sy = 1.0 + w.sin().abs() * 0.1;
            sx = 2.0 - sy;
        }
        Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
            let k = if t < 0.07 {
                t / 0.07
            } else {
                (1.0 - (t - 0.07) / 0.3).max(0.0)
            };
            sy = 1.0 - 0.25 * k;
            sx = 1.0 + 0.2 * k;
            rot = left * 0.18 * k;
        }
        Act::Fall => {
            rot = if t < 0.8 {
                t / 0.8 * 4.0 * PI
            } else {
                PI * 0.5 * left * ((2.6 - t) * 3.0).clamp(0.0, 1.0)
            };
            y = if t < 0.8 { 8.0 } else { 0.0 };
        }
        Act::Purr => {
            rot = (big_t * 12.0).sin() * 0.12;
            x = (big_t * 40.0).sin() * 0.8;
        }
        Act::Roll => {
            rot = a.roll_angle * left;
        }
        Act::Sleep => {
            let k = (t * 2.0).min(1.0);
            sy = 1.0 - 0.28 * k + (big_t * 1.6).sin() * 0.03;
            sx = 1.0 + 0.14 * k;
        }
        Act::Meow => {
            sy = 1.0 + (t.min(1.0) * PI).sin() * 0.14;
            sx = 2.0 - sy;
        }
        Act::Stretch | Act::Wake => {
            sx = 1.0 + (t.min(1.0) * PI).sin() * 0.22;
            sy = 2.0 - sx;
        }
        Act::Loading => {
            rot = (big_t * 3.0).sin() * 0.15;
        }
        Act::Play => {
            rot = left * 0.08 + (big_t * 8.0).sin() * 0.1;
            y = (big_t * 4.0).sin().abs() * 7.0;
            sy = 1.0 + (big_t * 8.0).sin() * 0.05;
            sx = 2.0 - sy;
        }
        _ => {
            sy = 1.0 + (big_t * 2.4).sin() * 0.025;
            sx = 2.0 - sy;
        }
    }

    StickerTransform {
        x,
        y,
        rot,
        sx,
        sy,
        shadow_sx: sx,
        spin_center: u8::from(matches!(a.act, Act::Roll | Act::Fall)),
        _pad: [0; 3],
    }
}
