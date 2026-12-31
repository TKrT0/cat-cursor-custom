//! Platform-agnostic 2D FX DrawList & analytic SDF yarn-ball rasterizer.
//!
//! Centralizes the animation math for emotion effects (`Sleep` Zzz, `Purr` hearts, `Fall` dizzy
//! stars, `Meow` speech bubble) and the 64×64 interactive yarn ball sprite so Linux (`wlr-layer-shell`
//! / KWin), Windows, and macOS share one visual truth with zero external crate dependencies.

use std::f32::consts::PI;

use crate::engine::{CatFrameOut, CatToySpot};
use crate::pose::Act;
use crate::rig::CANVAS_H;

/// Pixel dimensions (width and height) of the rendered desktop yarn ball sprite.
pub const YARN_TEX_SIZE: usize = 64;

/// Maximum decoded dimension (width or height) for user-supplied custom picture stickers so
/// multi-megapixel PNG/JPEG files cannot trigger OOM spikes across Linux, Windows, or macOS.
pub const MAX_STICKER_TEX_DIM: u32 = 256;

/// Logical screen-space (Y-down) placement of an active idle toy (`Yarn`, `Mouse`, `Feather`,
/// `Fish`), ready to render by any 2D backend without repeating canvas Y-up → screen Y-down math.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ToyScreenPose {
    pub x: f32,
    pub y: f32,
    pub shadow_x: f32,
    pub shadow_y: f32,
    pub scale: f32,
    pub far: f32,
    pub turn: f32,
    pub back: bool,
    pub behind_cat: bool,
    pub alpha: f32,
    pub toy_id: u32,
    pub time: f32,
}

/// Projects `CatToySpot` (canvas Y-up `0..220`) into logical screen-space Y-down coordinates.
pub fn project_toy_screen(frame: &CatFrameOut, toy: &CatToySpot) -> Option<ToyScreenPose> {
    if toy.show <= 0.02 || toy.toy_id == 0 || frame.alpha <= 0.005 {
        return None;
    }
    let sc = frame.scale.max(0.25);
    let ql = frame.quad_left as f32;
    let qt = frame.quad_top as f32;
    Some(ToyScreenPose {
        x: ql + toy.x * sc,
        y: qt + (CANVAS_H - toy.y) * sc,
        shadow_x: ql + toy.shadow_x * sc,
        shadow_y: qt + (CANVAS_H - toy.shadow_y) * sc,
        scale: sc,
        far: toy.far,
        turn: toy.turn,
        back: toy.back != 0,
        behind_cat: toy.behind_cat != 0,
        alpha: (toy.show * frame.alpha).clamp(0.0, 1.0),
        toy_id: toy.toy_id,
        time: toy.time,
    })
}

/// Declarative 2D FX drawing primitive in local FX box coordinates (origin top-left, Y-down,
/// 160×120 logical canvas centered above the companion's ears).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx2dCmd {
    /// Floating "Z" glyph for sleep state.
    Zzz {
        x: f32,
        y: f32,
        size: f32,
        stroke_width: f32,
        rgba: [u8; 4],
    },
    /// Floating heart for purr state.
    Heart {
        cx: f32,
        cy: f32,
        scale: f32,
        rgba: [u8; 4],
    },
    /// Orbiting 5-point dizzy star for fall state.
    Star {
        cx: f32,
        cy: f32,
        outer_r: f32,
        inner_r: f32,
        rot_rad: f32,
        rgba: [u8; 4],
    },
    /// Rounded speech pill with bottom tail for meow state.
    SpeechBubble {
        cx: f32,
        cy: f32,
        width: f32,
        height: f32,
        corner_r: f32,
        alpha: u8,
    },
    /// Animated sound-wave dot inside a speech bubble.
    BubbleDot {
        cx: f32,
        cy: f32,
        radius: f32,
        alpha: u8,
    },
    /// Comic tap-burst ray around a paw click (`LeftPaw` / `RightPaw` / `BothPaws`).
    TapLine {
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        stroke_width: f32,
        rgba: [u8; 4],
    },
}

/// Logical dimensions of the local 2D FX canvas emitted by [`build_fx2d_into`].
pub const FX2D_CANVAS_W: f32 = 160.0;
pub const FX2D_CANVAS_H: f32 = 120.0;

/// Returns the logical screen-space top-left `(left, top)` where the `160×120` 2D FX canvas
/// anchors cleanly above the companion's ears (accounting for canvas Y-up → screen Y-down).
#[inline]
pub fn fx2d_anchor_screen(frame: &CatFrameOut) -> (f32, f32) {
    let head_screen_x = frame.quad_left as f32 + frame.head_x * frame.scale;
    let ear_screen_y = frame.quad_top as f32 + (CANVAS_H - frame.ear_top_y) * frame.scale;
    (
        head_screen_x - FX2D_CANVAS_W * 0.5,
        ear_screen_y - FX2D_CANVAS_H + 12.0,
    )
}

/// Populates `out` in-place with declarative 2D emotion FX commands for `frame` (zero allocations
/// after warmup). Returns `Some((screen_left, screen_top))` if any commands were emitted.
pub fn build_fx2d_into(
    frame: &CatFrameOut,
    elapsed_secs: f32,
    out: &mut Vec<Fx2dCmd>,
) -> Option<(f32, f32)> {
    out.clear();
    if frame.fx_active == 0 || frame.alpha <= 0.01 {
        return None;
    }

    match Act::from_u32(frame.act) {
        Act::Sleep => {
            for i in 0..3 {
                let phase = (elapsed_secs * 0.48 + (i as f32) * 0.33).fract();
                let alpha =
                    ((phase * 4.0).min(1.0) * ((1.0 - phase) * 2.5).min(1.0)).clamp(0.0, 1.0);
                out.push(Fx2dCmd::Zzz {
                    x: 82.0 + phase * 36.0 + (phase * 6.0).sin() * 4.0,
                    y: 96.0 - phase * 76.0,
                    size: 8.0 + phase * 9.0,
                    stroke_width: 2.2 + phase * 1.2,
                    rgba: [140, 196, 255, (alpha * 230.0) as u8],
                });
            }
        }
        Act::Purr => {
            let accent = frame.accent_rgba;
            let r = (accent[0].clamp(0.0, 1.0) * 255.0).max(220.0) as u8;
            let g = (accent[1].clamp(0.0, 1.0) * 140.0).min(120.0) as u8;
            let b = (accent[2].clamp(0.0, 1.0) * 180.0).max(115.0) as u8;
            for i in 0..4 {
                let phase = (elapsed_secs * 0.65 + (i as f32) * 0.25).fract();
                let alpha =
                    ((phase * 5.0).min(1.0) * ((1.0 - phase) * 2.2).min(1.0)).clamp(0.0, 1.0);
                let spread = ((i as f32) - 1.5) * 18.0;
                out.push(Fx2dCmd::Heart {
                    cx: 80.0 + spread + (phase * 7.0 + i as f32).sin() * 5.0,
                    cy: 98.0 - phase * 74.0,
                    scale: 5.5 + (1.0 - phase) * 3.5,
                    rgba: [r, g, b, (alpha * 235.0) as u8],
                });
            }
        }
        Act::Fall => {
            for i in 0..3 {
                let ang = elapsed_secs * 4.5 + (i as f32) * (2.0 * PI / 3.0);
                let outer = 7.0 + (ang.sin() * 0.5 + 0.5) * 2.5;
                out.push(Fx2dCmd::Star {
                    cx: 80.0 + ang.cos() * 34.0,
                    cy: 74.0 + ang.sin() * 11.0,
                    outer_r: outer,
                    inner_r: outer * 0.42,
                    rot_rad: elapsed_secs * 2.0,
                    rgba: [255, 224, 92, 240],
                });
            }
        }
        Act::Meow => {
            let pop = (frame.anim_t * 6.0).clamp(0.0, 1.0);
            let fade = (1.0 - ((frame.anim_t - 0.55) / 0.45).clamp(0.0, 1.0)).clamp(0.0, 1.0);
            let alpha = (pop * fade * 240.0) as u8;
            if alpha >= 4 {
                let bw = 46.0 + frame.anim_loudness.clamp(0.0, 1.0) * 16.0;
                let cx = 80.0;
                let cy = 76.0 - pop * 8.0;
                out.push(Fx2dCmd::SpeechBubble {
                    cx,
                    cy,
                    width: bw,
                    height: 26.0,
                    corner_r: 11.0,
                    alpha,
                });
                for i in -1..=1 {
                    out.push(Fx2dCmd::BubbleDot {
                        cx: cx + (i as f32) * 9.0,
                        cy: cy + ((frame.anim_t * 14.0 + i as f32).sin() * 1.8),
                        radius: 2.3,
                        alpha,
                    });
                }
            }
        }
        Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
            let t = frame.anim_t.clamp(0.0, 1.0);
            let fade = ((t * 5.0).min(1.0) * (1.0 - t).powf(0.85)).clamp(0.0, 1.0);
            let alpha = (fade * 220.0) as u8;
            if alpha >= 4 {
                let rays: i32 = if frame.act == Act::BothPaws as u32 { 5 } else { 3 };
                let spread = if rays == 5 { 2.3 } else { 1.4 };
                let cx = 80.0;
                let cy = 96.0;
                let r0 = 10.0 + t * 10.0;
                let r1 = r0 + 10.0 * (1.0 - t * 0.45);
                for i in 0..rays {
                    let frac = (i as f32) / ((rays - 1).max(1) as f32) - 0.5;
                    let ang = -PI * 0.5 + frac * spread;
                    out.push(Fx2dCmd::TapLine {
                        ax: cx + ang.cos() * r0,
                        ay: cy + ang.sin() * r0,
                        bx: cx + ang.cos() * r1,
                        by: cy + ang.sin() * r1,
                        stroke_width: 2.2,
                        rgba: [255, 255, 255, alpha],
                    });
                }
            }
        }
        _ => {}
    }

    if out.is_empty() {
        None
    } else {
        Some(fx2d_anchor_screen(frame))
    }
}

/// Renders the interactive 64×64 desktop ball of yarn into a premultiplied **RGBA8** buffer
/// (`dst.len() >= 64 * 64 * 4`). Matches `Cat2D::paintYarnBall` with ground shadow, loose tail,
/// white halo, shaded sphere, and spinning wool strands.
pub fn render_yarn_ball_rgba(dst: &mut [u8], spin: f64, red_look: bool) {
    render_yarn_ball_impl(dst, spin, red_look, false);
}

/// Renders the interactive 64×64 desktop ball of yarn into a premultiplied **BGRA8** buffer
/// (`dst.len() >= 64 * 64 * 4`) with strict `b, g, r <= a` clamping for Win32 `UpdateLayeredWindow`.
pub fn render_yarn_ball_bgra(dst: &mut [u8], spin: f64, red_look: bool) {
    render_yarn_ball_impl(dst, spin, red_look, true);
}

fn render_yarn_ball_impl(dst: &mut [u8], spin: f64, red_look: bool, bgra: bool) {
    let needed = YARN_TEX_SIZE * YARN_TEX_SIZE * 4;
    if dst.len() < needed {
        return;
    }

    let smoothstep = |e0: f32, e1: f32, x: f32| -> f32 {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };
    let over = |d: [f32; 4], sr: f32, sg: f32, sb: f32, sa: f32| -> [f32; 4] {
        let a = sa.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        [
            sr * a + d[0] * inv,
            sg * a + d[1] * inv,
            sb * a + d[2] * inv,
            a + d[3] * inv,
        ]
    };

    // Sample loose cubic Bezier yarn tail (38,46) -> (48,56) -> (52,42) -> (61,49)
    let mut tail_pts = [(0.0f32, 0.0f32); 17];
    for (i, pt) in tail_pts.iter_mut().enumerate() {
        let t = i as f32 / 16.0;
        let u = 1.0 - t;
        let x = u * u * u * 38.0
            + 3.0 * u * u * t * 48.0
            + 3.0 * u * t * t * 52.0
            + t * t * t * 61.0;
        let y = u * u * u * 46.0
            + 3.0 * u * u * t * 56.0
            + 3.0 * u * t * t * 42.0
            + t * t * t * 49.0;
        *pt = (x, y);
    }

    let (base_r, base_g, base_b) = if red_look {
        (0.761f32, 0.227f32, 0.329f32) // #C23A54
    } else {
        (0.898f32, 0.706f32, 0.216f32) // #E5B437
    };
    let (dark_r, dark_g, dark_b) = if red_look {
        (0.557f32, 0.133f32, 0.224f32) // #8E2239
    } else {
        (0.725f32, 0.541f32, 0.118f32) // #B98A1E
    };

    let spin_c = (spin as f32).cos();
    let spin_s = (spin as f32).sin();
    let groups: [(f32, f32, i32); 3] = [
        (0.5f32.cos(), 0.5f32.sin(), 5),
        ((-1.0f32).cos(), (-1.0f32).sin(), 4),
        (2.2f32.cos(), 2.2f32.sin(), 4),
    ];

    for py in 0..YARN_TEX_SIZE {
        let y = py as f32 + 0.5;
        for px in 0..YARN_TEX_SIZE {
            let x = px as f32 + 0.5;
            let mut col = [0.0f32; 4];

            // 1. Soft elliptical ground shadow
            let sx = (x - 37.0) / 17.0;
            let sy = (y - 47.5) / 5.5;
            let sd = (sx * sx + sy * sy).sqrt();
            let sa = (1.0 - smoothstep(0.78, 1.05, sd)) * 0.16;
            if sa > 0.001 {
                col = over(col, 0.0, 0.0, 0.0, sa);
            }

            // 2. Distance to loose yarn tail
            let mut tail_d = 1e9f32;
            if x >= 33.0 && y >= 37.0 {
                for seg in tail_pts.windows(2) {
                    let (ax, ay) = seg[0];
                    let (bx, by) = seg[1];
                    let bax = bx - ax;
                    let bay = by - ay;
                    let denom = (bax * bax + bay * bay).max(1e-4);
                    let t = (((x - ax) * bax + (y - ay) * bay) / denom).clamp(0.0, 1.0);
                    let dx = x - (ax + bax * t);
                    let dy = y - (ay + bay * t);
                    tail_d = tail_d.min(dx.hypot(dy));
                }
            }
            let tail_halo_a = 1.0 - smoothstep(1.9, 2.8, tail_d);
            if tail_halo_a > 0.001 {
                col = over(col, 1.0, 1.0, 1.0, tail_halo_a);
            }

            // 3. White outline halo around sphere (r = 17.8)
            let dx = x - 32.0;
            let dy = y - 32.0;
            let dist = dx.hypot(dy);
            let halo_a = 1.0 - smoothstep(17.2, 18.3, dist);
            if halo_a > 0.001 {
                col = over(col, 1.0, 1.0, 1.0, halo_a);
            }

            // 4. Colored yarn tail stroke
            let tail_a = 1.0 - smoothstep(0.75, 1.5, tail_d);
            if tail_a > 0.001 {
                col = over(col, base_r, base_g, base_b, tail_a);
            }

            // 5. Spherical yarn ball body + rotating curved strands (r = 16.0)
            let body_a = 1.0 - smoothstep(15.4, 16.5, dist);
            if body_a > 0.001 {
                let hl = (1.0 - ((dx + 5.5).hypot(dy + 5.5) / 17.0).clamp(0.0, 1.0)).powf(2.0);
                let rim = ((dist / 16.0).clamp(0.0, 1.0)).powf(2.6) * 0.16;
                let mut br = (base_r * (1.0 - rim) + 0.16 * hl).min(1.0);
                let mut bg = (base_g * (1.0 - rim) + 0.14 * hl).min(1.0);
                let mut bb = (base_b * (1.0 - rim) + 0.14 * hl).min(1.0);

                // Rotate local coords by -spin so strands spin with roll
                let rx = dx * spin_c + dy * spin_s;
                let ry = -dx * spin_s + dy * spin_c;

                let mut strand = 0.0f32;
                for &(gc, gs, n) in &groups {
                    let gx = rx * gc + ry * gs;
                    let gy = -rx * gs + ry * gc;
                    let curve_off = (gx * gx) * 0.036 - gx * 0.08;
                    for i in 0..n {
                        let target_y = -(3.0 + i as f32 * 3.2) + curve_off;
                        let d_line = (gy - target_y).abs();
                        let s = 1.0 - smoothstep(0.35, 1.15, d_line);
                        if s > strand {
                            strand = s;
                        }
                    }
                }
                if strand > 0.001 {
                    let mix = strand * 0.85;
                    br = br * (1.0 - mix) + dark_r * mix;
                    bg = bg * (1.0 - mix) + dark_g * mix;
                    bb = bb * (1.0 - mix) + dark_b * mix;
                }
                col = over(col, br, bg, bb, body_a);
            }

            let idx = (py * YARN_TEX_SIZE + px) * 4;
            let a = (col[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            let r = ((col[0].clamp(0.0, 1.0) * 255.0).round() as u8).min(a);
            let g = ((col[1].clamp(0.0, 1.0) * 255.0).round() as u8).min(a);
            let b = ((col[2].clamp(0.0, 1.0) * 255.0).round() as u8).min(a);
            if bgra {
                dst[idx] = b;
                dst[idx + 1] = g;
                dst[idx + 2] = r;
                dst[idx + 3] = a;
            } else {
                dst[idx] = r;
                dst[idx + 1] = g;
                dst[idx + 2] = b;
                dst[idx + 3] = a;
            }
        }
    }
}
