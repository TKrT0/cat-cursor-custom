//! Lightweight 2D FX rasterizer for the `wlr-layer-shell` overlay using `tiny-skia`
//! (already present in the workspace dependency tree via `gpui`).
//!
//! Renders yarn ball, sleep Zzz, purr hearts, dizzy stars, meow speech bubble, and
//! picture stickers into premultiplied RGBA8 buffers ready for `tex.frag`.

use catcursor_core::ffi::CatFrameOut;
use catcursor_core::pose::Act;
use std::f32::consts::PI;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Point,
    RadialGradient, SpreadMode, Stroke, Transform,
};

const YARN_SIZE: u32 = 64;
const FX_W: u32 = 160;
const FX_H: u32 = 120;

pub struct LayerFx {
    yarn_pixmap: Pixmap,
    fx_pixmap: Pixmap,
    sticker_cache: Option<(String, Vec<u8>, u32, u32)>,
}

impl LayerFx {
    pub fn new() -> Option<Self> {
        Some(Self {
            yarn_pixmap: Pixmap::new(YARN_SIZE, YARN_SIZE)?,
            fx_pixmap: Pixmap::new(FX_W, FX_H)?,
            sticker_cache: None,
        })
    }

    /// Renders a 64x64 premultiplied RGBA8 yarn ball rotated by `spin` radians.
    pub fn render_yarn(&mut self, spin: f64) -> (&[u8], i32, i32) {
        self.yarn_pixmap.fill(Color::TRANSPARENT);
        let c = (YARN_SIZE as f32) * 0.5;
        let r = 17.0f32;

        // Soft drop shadow
        if let Some(pb) = PathBuilder::from_circle(c, c + 3.0, r + 2.0) {
            let mut paint = Paint::default();
            paint.set_color_rgba8(0, 0, 0, 72);
            paint.anti_alias = true;
            self.yarn_pixmap.fill_path(&pb, &paint, FillRule::Winding, Transform::identity(), None);
        }

        // Shaded wool sphere
        if let Some(pb) = PathBuilder::from_circle(c, c, r) {
            let mut paint = Paint::default();
            paint.anti_alias = true;
            if let Some(grad) = RadialGradient::new(
                Point::from_xy(c - 5.0, c - 5.0),
                Point::from_xy(c, c),
                r * 1.15,
                vec![
                    GradientStop::new(0.0, Color::from_rgba8(242, 102, 114, 255)),
                    GradientStop::new(0.65, Color::from_rgba8(198, 48, 66, 255)),
                    GradientStop::new(1.0, Color::from_rgba8(126, 24, 38, 255)),
                ],
                SpreadMode::Pad,
                Transform::identity(),
            ) {
                paint.shader = grad;
            } else {
                paint.set_color_rgba8(198, 48, 66, 255);
            }
            self.yarn_pixmap.fill_path(&pb, &paint, FillRule::Winding, Transform::identity(), None);
        }

        // Curved yarn strands rotating with `spin`
        let rot = Transform::from_rotate_at((spin as f32).to_degrees(), c, c);
        let mut strand_paint = Paint::default();
        strand_paint.set_color_rgba8(255, 168, 174, 155);
        strand_paint.anti_alias = true;
        let stroke = Stroke {
            width: 2.0,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };

        for offset in [-8.0f32, -2.5, 3.0, 8.0] {
            let mut pb = PathBuilder::new();
            let chord = (r * r - offset * offset).max(4.0).sqrt() * 0.92;
            pb.move_to(c - chord, c + offset);
            pb.quad_to(c, c + offset - 5.0, c + chord, c + offset);
            if let Some(path) = pb.finish() {
                self.yarn_pixmap.stroke_path(&path, &strand_paint, &stroke, rot, None);
            }
        }

        let cross_rot = Transform::from_rotate_at((spin as f32).to_degrees() + 62.0, c, c);
        strand_paint.set_color_rgba8(110, 18, 30, 130);
        for offset in [-5.5f32, 1.5, 7.5] {
            let mut pb = PathBuilder::new();
            let chord = (r * r - offset * offset).max(4.0).sqrt() * 0.88;
            pb.move_to(c - chord, c + offset);
            pb.quad_to(c, c + offset + 4.5, c + chord, c + offset);
            if let Some(path) = pb.finish() {
                self.yarn_pixmap.stroke_path(&path, &strand_paint, &stroke, cross_rot, None);
            }
        }

        (self.yarn_pixmap.data(), YARN_SIZE as i32, YARN_SIZE as i32)
    }

    /// Renders active 2D emotion FX (`Sleep`, `Purr`, `Fall`, `Meow`) above the companion's head.
    /// Returns `(rgba_bytes, screen_left, screen_top, width, height)` in logical screen coordinates.
    pub fn render_fx(
        &mut self,
        frame: &CatFrameOut,
        time: f32,
    ) -> Option<(&[u8], f32, f32, i32, i32)> {
        if frame.fx_active == 0 || frame.alpha <= 0.01 {
            return None;
        }
        let act = frame.act;
        let is_sleep = act == Act::Sleep as u32;
        let is_purr = act == Act::Purr as u32;
        let is_fall = act == Act::Fall as u32;
        let is_meow = act == Act::Meow as u32;
        if !(is_sleep || is_purr || is_fall || is_meow) {
            return None;
        }

        self.fx_pixmap.fill(Color::TRANSPARENT);

        // Anchor above the companion's ears in logical screen coordinates
        let head_screen_x = frame.quad_left as f32 + frame.head_x * frame.scale;
        let ear_screen_y = frame.quad_top as f32 + frame.ear_top_y * frame.scale;
        let left = head_screen_x - (FX_W as f32) * 0.5;
        let top = ear_screen_y - (FX_H as f32) + 12.0;

        if is_sleep {
            draw_zzz(&mut self.fx_pixmap, time);
        } else if is_purr {
            draw_hearts(&mut self.fx_pixmap, time, frame.accent_rgba);
        } else if is_fall {
            draw_dizzy_stars(&mut self.fx_pixmap, time);
        } else if is_meow {
            draw_meow_bubble(&mut self.fx_pixmap, frame.anim_t, frame.anim_loudness);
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

fn draw_zzz(pm: &mut Pixmap, time: f32) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    for i in 0..3 {
        let phase = (time * 0.48 + (i as f32) * 0.33).fract();
        let alpha = ((phase * 4.0).min(1.0) * ((1.0 - phase) * 2.5).min(1.0)).clamp(0.0, 1.0);
        let x = 82.0 + phase * 36.0 + (phase * 6.0).sin() * 4.0;
        let y = 96.0 - phase * 76.0;
        let sz = 8.0 + phase * 9.0;

        let mut pb = PathBuilder::new();
        pb.move_to(x - sz * 0.5, y - sz * 0.5);
        pb.line_to(x + sz * 0.5, y - sz * 0.5);
        pb.line_to(x - sz * 0.5, y + sz * 0.5);
        pb.line_to(x + sz * 0.5, y + sz * 0.5);
        if let Some(path) = pb.finish() {
            let stroke = Stroke {
                width: 2.2 + phase * 1.2,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            paint.set_color_rgba8(140, 196, 255, (alpha * 230.0) as u8);
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}

fn draw_hearts(pm: &mut Pixmap, time: f32, accent: [f32; 4]) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    let r = (accent[0].clamp(0.0, 1.0) * 255.0).max(220.0) as u8;
    let g = (accent[1].clamp(0.0, 1.0) * 140.0).min(120.0) as u8;
    let b = (accent[2].clamp(0.0, 1.0) * 180.0).max(115.0) as u8;

    for i in 0..4 {
        let phase = (time * 0.65 + (i as f32) * 0.25).fract();
        let alpha = ((phase * 5.0).min(1.0) * ((1.0 - phase) * 2.2).min(1.0)).clamp(0.0, 1.0);
        let spread = ((i as f32) - 1.5) * 18.0;
        let cx = 80.0 + spread + (phase * 7.0 + i as f32).sin() * 5.0;
        let cy = 98.0 - phase * 74.0;
        let s = 5.5 + (1.0 - phase) * 3.5;

        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy + s);
        pb.cubic_to(cx - s * 1.5, cy, cx - s * 1.2, cy - s * 1.2, cx, cy - s * 0.35);
        pb.cubic_to(cx + s * 1.2, cy - s * 1.2, cx + s * 1.5, cy, cx, cy + s);
        pb.close();
        if let Some(path) = pb.finish() {
            paint.set_color_rgba8(r, g, b, (alpha * 235.0) as u8);
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

fn draw_dizzy_stars(pm: &mut Pixmap, time: f32) {
    let mut paint = Paint::default();
    paint.anti_alias = true;
    for i in 0..3 {
        let ang = time * 4.5 + (i as f32) * (2.0 * PI / 3.0);
        let cx = 80.0 + ang.cos() * 34.0;
        let cy = 74.0 + ang.sin() * 11.0;
        let outer = 7.0 + (ang.sin() * 0.5 + 0.5) * 2.5;
        let inner = outer * 0.42;

        let mut pb = PathBuilder::new();
        for p in 0..10 {
            let a = (p as f32) * (PI / 5.0) - PI * 0.5 + time * 2.0;
            let rad = if p % 2 == 0 { outer } else { inner };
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
            paint.set_color_rgba8(255, 224, 92, 240);
            pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

fn draw_meow_bubble(pm: &mut Pixmap, anim_t: f32, loudness: f32) {
    let pop = (anim_t * 6.0).clamp(0.0, 1.0);
    let fade = (1.0 - ((anim_t - 0.55) / 0.45).clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let alpha = (pop * fade * 240.0) as u8;
    if alpha < 4 {
        return;
    }

    let bw = 46.0 + loudness.clamp(0.0, 1.0) * 16.0;
    let bh = 26.0;
    let cx = 80.0;
    let cy = 76.0 - pop * 8.0;
    let x0 = cx - bw * 0.5;
    let y0 = cy - bh * 0.5;
    let rad = 11.0;

    // Rounded speech pill + tail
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
        let mut fill = Paint::default();
        fill.set_color_rgba8(255, 255, 255, alpha);
        fill.anti_alias = true;
        pm.fill_path(&path, &fill, FillRule::Winding, Transform::identity(), None);

        let mut border = Paint::default();
        border.set_color_rgba8(42, 46, 56, alpha);
        border.anti_alias = true;
        let stroke = Stroke {
            width: 1.8,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pm.stroke_path(&path, &border, &stroke, Transform::identity(), None);
    }

    // Minimalist sound wave dots inside the bubble (zero font dependency)
    let mut dot_paint = Paint::default();
    dot_paint.set_color_rgba8(48, 52, 66, alpha);
    dot_paint.anti_alias = true;
    for i in -1..=1 {
        let dx = cx + (i as f32) * 9.0;
        let dy = cy + ((anim_t * 14.0 + i as f32).sin() * 1.8);
        if let Some(dot) = PathBuilder::from_circle(dx, dy, 2.3) {
            pm.fill_path(&dot, &dot_paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}
