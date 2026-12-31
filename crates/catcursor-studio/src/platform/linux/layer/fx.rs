//! Lightweight 2D FX rasterizer for the `wlr-layer-shell` overlay using `tiny-skia`
//! (already present in the workspace dependency tree via `gpui`).
//!
//! Consumes the shared [`catcursor_core::fx2d`] DrawList & SDF yarn-ball rasterizer so
//! Wayland/Hyprland, Windows, and future macOS render identical emotion FX and yarn sprites.

use catcursor_core::engine::CatFrameOut;
use catcursor_core::fx2d::{
    build_fx2d_into, render_yarn_ball_rgba, Fx2dCmd, FX2D_CANVAS_H, FX2D_CANVAS_W, YARN_TEX_SIZE,
};
use std::f32::consts::PI;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

const FX_W: u32 = FX2D_CANVAS_W as u32;
const FX_H: u32 = FX2D_CANVAS_H as u32;

pub struct LayerFx {
    yarn_rgba: Vec<u8>,
    last_yarn_spin: f64,
    last_yarn_red: bool,
    fx_pixmap: Pixmap,
    fx_cmds: Vec<Fx2dCmd>,
    sticker_cache: Option<(String, Vec<u8>, u32, u32)>,
}

impl LayerFx {
    pub fn new() -> Option<Self> {
        Some(Self {
            yarn_rgba: vec![0u8; YARN_TEX_SIZE * YARN_TEX_SIZE * 4],
            last_yarn_spin: f64::NAN,
            last_yarn_red: false,
            fx_pixmap: Pixmap::new(FX_W, FX_H)?,
            fx_cmds: Vec::with_capacity(16),
            sticker_cache: None,
        })
    }

    /// Renders a 64×64 premultiplied RGBA8 yarn ball rotated by `spin` radians using the shared
    /// core analytic SDF rasterizer (cached while spin & theme remain unchanged).
    pub fn render_yarn(&mut self, spin: f64, red_look: bool) -> (&[u8], i32, i32) {
        if !self.last_yarn_spin.is_finite()
            || self.last_yarn_red != red_look
            || (spin - self.last_yarn_spin).abs() > 0.005
        {
            render_yarn_ball_rgba(&mut self.yarn_rgba, spin, red_look);
            self.last_yarn_spin = spin;
            self.last_yarn_red = red_look;
        }
        (&self.yarn_rgba, YARN_TEX_SIZE as i32, YARN_TEX_SIZE as i32)
    }

    /// Renders active 2D emotion FX (`Sleep`, `Purr`, `Fall`, `Meow`) above the companion's head
    /// from the shared [`catcursor_core::fx2d`] DrawList.
    /// Returns `(rgba_bytes, screen_left, screen_top, width, height)` in logical screen coordinates.
    pub fn render_fx(
        &mut self,
        frame: &CatFrameOut,
        time: f32,
    ) -> Option<(&[u8], f32, f32, i32, i32)> {
        let (left, top) = build_fx2d_into(frame, time, &mut self.fx_cmds)?;
        self.fx_pixmap.fill(Color::TRANSPARENT);

        let mut paint = Paint::default();
        paint.anti_alias = true;

        for cmd in &self.fx_cmds {
            match *cmd {
                Fx2dCmd::Zzz {
                    x,
                    y,
                    size,
                    stroke_width,
                    rgba,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(x - size * 0.5, y - size * 0.5);
                    pb.line_to(x + size * 0.5, y - size * 0.5);
                    pb.line_to(x - size * 0.5, y + size * 0.5);
                    pb.line_to(x + size * 0.5, y + size * 0.5);
                    if let Some(path) = pb.finish() {
                        let stroke = Stroke {
                            width: stroke_width,
                            line_cap: LineCap::Round,
                            line_join: LineJoin::Round,
                            ..Default::default()
                        };
                        paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
                        self.fx_pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                Fx2dCmd::Heart {
                    cx,
                    cy,
                    scale: s,
                    rgba,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(cx, cy + s);
                    pb.cubic_to(
                        cx - s * 1.5,
                        cy,
                        cx - s * 1.2,
                        cy - s * 1.2,
                        cx,
                        cy - s * 0.35,
                    );
                    pb.cubic_to(
                        cx + s * 1.2,
                        cy - s * 1.2,
                        cx + s * 1.5,
                        cy,
                        cx,
                        cy + s,
                    );
                    pb.close();
                    if let Some(path) = pb.finish() {
                        paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
                        self.fx_pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                Fx2dCmd::Star {
                    cx,
                    cy,
                    outer_r,
                    inner_r,
                    rot_rad,
                    rgba,
                } => {
                    let mut pb = PathBuilder::new();
                    for p in 0..10 {
                        let a = (p as f32) * (PI / 5.0) - PI * 0.5 + rot_rad;
                        let rad = if p % 2 == 0 { outer_r } else { inner_r };
                        let px = cx + a.cos() * rad;
                        let py = cy + a.sin() * rad;
                        if p == 0 {
                            pb.move_to(px, py);
                        } else {
                            pb.line_to(px, py);
                        }
                    }
                    pb.close();
                    if let Some(path) = pb.finish() {
                        paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
                        self.fx_pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                Fx2dCmd::SpeechBubble {
                    cx,
                    cy,
                    width: bw,
                    height: bh,
                    corner_r: rad,
                    alpha,
                } => {
                    let x0 = cx - bw * 0.5;
                    let y0 = cy - bh * 0.5;
                    let mut pb = PathBuilder::new();
                    pb.move_to(x0 + rad, y0);
                    pb.line_to(x0 + bw - rad, y0);
                    pb.quad_to(x0 + bw, y0, x0 + bw, y0 + rad);
                    pb.line_to(x0 + bw, y0 + bh - rad);
                    pb.quad_to(x0 + bw, y0 + bh, x0 + bw - rad, y0 + bh);
                    pb.line_to(cx + 6.0, y0 + bh);
                    pb.line_to(cx, y0 + bh + 8.0);
                    pb.line_to(cx - 5.0, y0 + bh);
                    pb.line_to(x0 + rad, y0 + bh);
                    pb.quad_to(x0, y0 + bh, x0, y0 + bh - rad);
                    pb.line_to(x0, y0 + rad);
                    pb.quad_to(x0, y0, x0 + rad, y0);
                    pb.close();
                    if let Some(path) = pb.finish() {
                        paint.set_color_rgba8(255, 255, 255, alpha);
                        self.fx_pixmap.fill_path(
                            &path,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                        paint.set_color_rgba8(42, 46, 56, alpha);
                        let stroke = Stroke {
                            width: 1.8,
                            line_join: LineJoin::Round,
                            ..Default::default()
                        };
                        self.fx_pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                Fx2dCmd::BubbleDot {
                    cx,
                    cy,
                    radius,
                    alpha,
                } => {
                    paint.set_color_rgba8(48, 52, 66, alpha);
                    if let Some(dot) = PathBuilder::from_circle(cx, cy, radius) {
                        self.fx_pixmap.fill_path(
                            &dot,
                            &paint,
                            FillRule::Winding,
                            Transform::identity(),
                            None,
                        );
                    }
                }
                Fx2dCmd::TapLine {
                    ax,
                    ay,
                    bx,
                    by,
                    stroke_width,
                    rgba,
                } => {
                    let mut pb = PathBuilder::new();
                    pb.move_to(ax, ay);
                    pb.line_to(bx, by);
                    if let Some(path) = pb.finish() {
                        let halo_stroke = Stroke {
                            width: stroke_width + 2.0,
                            line_cap: LineCap::Round,
                            ..Default::default()
                        };
                        paint.set_color_rgba8(24, 28, 36, (rgba[3] as u16 * 3 / 4) as u8);
                        self.fx_pixmap.stroke_path(
                            &path,
                            &paint,
                            &halo_stroke,
                            Transform::identity(),
                            None,
                        );
                        let stroke = Stroke {
                            width: stroke_width,
                            line_cap: LineCap::Round,
                            ..Default::default()
                        };
                        paint.set_color_rgba8(rgba[0], rgba[1], rgba[2], rgba[3]);
                        self.fx_pixmap.stroke_path(
                            &path,
                            &paint,
                            &stroke,
                            Transform::identity(),
                            None,
                        );
                    }
                }
            }
        }

        Some((self.fx_pixmap.data(), left, top, FX_W as i32, FX_H as i32))
    }

    /// Loads and caches a picture sticker as premultiplied RGBA8.
    pub fn load_sticker(&mut self, path: &str) -> Option<(&[u8], u32, u32)> {
        if path.is_empty() {
            return None;
        }
        let needs_load = match &self.sticker_cache {
            Some((cached_path, _, _, _)) => cached_path != path,
            None => true,
        };
        if needs_load {
            let img = image::open(path).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            let mut premul = img.into_raw();
            for px in premul.chunks_exact_mut(4) {
                let a = px[3] as u16;
                px[0] = ((px[0] as u16 * a + 127) / 255) as u8;
                px[1] = ((px[1] as u16 * a + 127) / 255) as u8;
                px[2] = ((px[2] as u16 * a + 127) / 255) as u8;
            }
            self.sticker_cache = Some((path.to_string(), premul, w, h));
        }
        self.sticker_cache
            .as_ref()
            .map(|(_, data, w, h)| (data.as_slice(), *w, *h))
    }
}
