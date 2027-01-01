//! Lightweight 2D FX & idle toy rasterizer for the `wlr-layer-shell` overlay using `tiny-skia`
//! and `cosmic-text` (both already in the workspace dependency tree via `gpui`).
//!
//! Consumes the shared [`catcursor_core::fx2d`] DrawList, toy screen projection, and analytic SDF
//! yarn-ball rasterizer so Wayland/Hyprland/Sway/Niri, Windows, and future macOS share visual truth.

use catcursor_core::engine::CatFrameOut;
use catcursor_core::fx2d::{
    build_fx2d_into, render_yarn_ball_rgba, Fx2dCmd, ToyScreenPose, FX2D_CANVAS_H, FX2D_CANVAS_W,
    MAX_STICKER_TEX_DIM, YARN_TEX_SIZE,
};
use cosmic_text::{
    Attrs, Buffer, Color as CtColor, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
};
use std::f32::consts::PI;
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

const FX_W: u32 = FX2D_CANVAS_W as u32;
const FX_H: u32 = FX2D_CANVAS_H as u32;
const TOY_SZ: u32 = 64;

pub struct LayerFx {
    yarn_rgba: Vec<u8>,
    last_yarn_spin: f64,
    last_yarn_red: bool,
    fx_pixmap: Pixmap,
    toy_pixmap: Pixmap,
    fx_cmds: Vec<Fx2dCmd>,
    font_system: Option<FontSystem>,
    swash_cache: SwashCache,
    sticker_cache: Option<(String, Vec<u8>, u32, u32)>,
}

impl LayerFx {
    pub fn new() -> Option<Self> {
        Some(Self {
            yarn_rgba: vec![0u8; YARN_TEX_SIZE * YARN_TEX_SIZE * 4],
            last_yarn_spin: f64::NAN,
            last_yarn_red: false,
            fx_pixmap: Pixmap::new(FX_W, FX_H)?,
            toy_pixmap: Pixmap::new(TOY_SZ, TOY_SZ)?,
            fx_cmds: Vec::with_capacity(16),
            font_system: None,
            swash_cache: SwashCache::new(),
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

    /// Renders an active idle toy (`1=Mouse`, `2=Yarn`, `3=Feather`, `4=Fish`) from the shared
    /// core [`ToyScreenPose`], returning `(rgba_bytes, screen_left, screen_top, width, height)`.
    pub fn render_toy(
        &mut self,
        pose: &ToyScreenPose,
        red_look: bool,
    ) -> (&[u8], f32, f32, i32, i32) {
        let sz = (TOY_SZ as f32) * pose.scale.clamp(0.45, 2.2) * 0.72;
        if pose.toy_id == 2 {
            // Reuse the crisp analytic SDF yarn ball for the Yarn idle toy
            let (rgba, yw, yh) = self.render_yarn(pose.turn as f64, red_look);
            return (rgba, pose.x - sz * 0.5, pose.y - sz * 0.5, yw, yh);
        }

        self.toy_pixmap.fill(Color::TRANSPARENT);
        let c = (TOY_SZ as f32) * 0.5;
        let rot = Transform::from_rotate_at(pose.turn.to_degrees(), c, c);
        let mut paint = Paint::default();
        paint.anti_alias = true;

        // Ground shadow ellipse
        if let Some(sh) = ellipse_path(c, c + 12.0, 14.0 * pose.far, 4.5 * pose.far) {
            paint.set_color_rgba8(0, 0, 0, 44);
            self.toy_pixmap
                .fill_path(&sh, &paint, FillRule::Winding, Transform::identity(), None);
        }

        match pose.toy_id {
            1 => {
                // Wind-up Mouse: curly tail, gray body, pink ears, dark eye & gold key
                let mut tail = PathBuilder::new();
                tail.move_to(c - 10.0, c + 2.0);
                tail.quad_to(c - 20.0, c - 4.0, c - 22.0, c + 4.0);
                if let Some(p) = tail.finish() {
                    paint.set_color_rgba8(232, 148, 162, 245);
                    let st = Stroke {
                        width: 2.2,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    };
                    self.toy_pixmap.stroke_path(&p, &paint, &st, rot, None);
                }
                if let Some(body) = ellipse_path(c + 1.0, c + 1.0, 13.0, 8.5) {
                    paint.set_color_rgba8(255, 255, 255, 245);
                    let halo = Stroke {
                        width: 3.4,
                        ..Default::default()
                    };
                    self.toy_pixmap.stroke_path(&body, &paint, &halo, rot, None);
                    paint.set_color_rgba8(152, 160, 174, 255);
                    self.toy_pixmap
                        .fill_path(&body, &paint, FillRule::Winding, rot, None);
                }
                for dy in [-6.5f32, -2.5] {
                    if let Some(ear) = PathBuilder::from_circle(c + 6.0, c + dy, 4.2) {
                        paint.set_color_rgba8(242, 164, 178, 255);
                        self.toy_pixmap
                            .fill_path(&ear, &paint, FillRule::Winding, rot, None);
                    }
                }
                if let Some(eye) = PathBuilder::from_circle(c + 10.5, c - 1.0, 1.8) {
                    paint.set_color_rgba8(26, 28, 34, 255);
                    self.toy_pixmap
                        .fill_path(&eye, &paint, FillRule::Winding, rot, None);
                }
                if let Some(key) = PathBuilder::from_circle(c - 5.0, c - 7.5, 3.2) {
                    paint.set_color_rgba8(229, 180, 55, 255);
                    let st = Stroke {
                        width: 2.0,
                        ..Default::default()
                    };
                    self.toy_pixmap.stroke_path(&key, &paint, &st, rot, None);
                }
            }
            3 => {
                // Feather Wand: warm stick + layered teal/coral/gold plume
                let mut stick = PathBuilder::new();
                stick.move_to(c - 18.0, c + 12.0);
                stick.line_to(c + 4.0, c - 4.0);
                if let Some(p) = stick.finish() {
                    paint.set_color_rgba8(255, 255, 255, 230);
                    let halo = Stroke {
                        width: 4.5,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    };
                    self.toy_pixmap.stroke_path(&p, &paint, &halo, rot, None);
                    paint.set_color_rgba8(186, 134, 78, 255);
                    let st = Stroke {
                        width: 2.4,
                        line_cap: LineCap::Round,
                        ..Default::default()
                    };
                    self.toy_pixmap.stroke_path(&p, &paint, &st, rot, None);
                }
                let plumes = [
                    (c + 10.0, c - 8.0, 11.0, 5.2, [58, 178, 196, 255]),
                    (c + 13.0, c - 3.0, 9.5, 4.4, [238, 108, 92, 255]),
                    (c + 8.0, c - 12.0, 8.5, 3.8, [238, 192, 74, 255]),
                ];
                for (px, py, rx, ry, col) in plumes {
                    if let Some(pl) = ellipse_path(px, py, rx, ry) {
                        paint.set_color_rgba8(col[0], col[1], col[2], col[3]);
                        self.toy_pixmap
                            .fill_path(&pl, &paint, FillRule::Winding, rot, None);
                    }
                }
            }
            _ => {
                // Plush Fish (toy_id == 4 or fallback)
                let mut tail = PathBuilder::new();
                tail.move_to(c - 10.0, c);
                tail.line_to(c - 20.0, c - 8.0);
                tail.line_to(c - 17.0, c);
                tail.line_to(c - 20.0, c + 8.0);
                tail.close();
                if let Some(tpath) = tail.finish() {
                    paint.set_color_rgba8(232, 116, 62, 255);
                    self.toy_pixmap
                        .fill_path(&tpath, &paint, FillRule::Winding, rot, None);
                }
                if let Some(body) = ellipse_path(c + 2.0, c, 13.5, 8.5) {
                    paint.set_color_rgba8(255, 255, 255, 245);
                    let halo = Stroke {
                        width: 3.4,
                        ..Default::default()
                    };
                    self.toy_pixmap.stroke_path(&body, &paint, &halo, rot, None);
                    paint.set_color_rgba8(245, 142, 72, 255);
                    self.toy_pixmap
                        .fill_path(&body, &paint, FillRule::Winding, rot, None);
                }
                if let Some(eye) = PathBuilder::from_circle(c + 9.5, c - 2.0, 2.0) {
                    paint.set_color_rgba8(24, 28, 36, 255);
                    self.toy_pixmap
                        .fill_path(&eye, &paint, FillRule::Winding, rot, None);
                }
            }
        }

        (
            self.toy_pixmap.data(),
            pose.x - sz * 0.5,
            pose.y - sz * 0.5,
            TOY_SZ as i32,
            TOY_SZ as i32,
        )
    }

    /// Renders active 2D emotion FX (`Sleep`, `Purr`, `Fall`, `Meow` with real `cosmic-text`
    /// speech bubble text, and `TapLine` click bursts) from [`catcursor_core::fx2d`].
    /// Returns `(rgba_bytes, screen_left, screen_top, width, height)` in logical screen coordinates.
    pub fn render_fx(
        &mut self,
        frame: &CatFrameOut,
        says_text: &str,
        time: f32,
    ) -> Option<(&[u8], f32, f32, i32, i32)> {
        let (left, top) = build_fx2d_into(frame, time, &mut self.fx_cmds)?;
        self.fx_pixmap.fill(Color::TRANSPARENT);

        let mut paint = Paint::default();
        paint.anti_alias = true;
        let mut drew_bubble_text = false;

        let cmd_count = self.fx_cmds.len();
        for idx in 0..cmd_count {
            let cmd = self.fx_cmds[idx];
            match cmd {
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
                    width: default_bw,
                    height: bh,
                    corner_r: rad,
                    alpha,
                } => {
                    let label = if says_text.trim().is_empty() {
                        "MEOW!"
                    } else {
                        says_text.trim()
                    };
                    let text_w = self.measure_bubble_text(label);
                    let bw = text_w
                        .map(|tw| (tw + 22.0).clamp(default_bw, FX2D_CANVAS_W - 10.0))
                        .unwrap_or(default_bw);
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
                        paint.set_color_rgba8(28, 32, 40, alpha);
                        let stroke = Stroke {
                            width: 1.9,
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
                    drew_bubble_text = self.draw_bubble_text(label, cx, cy, bw - 10.0, alpha);
                }
                Fx2dCmd::BubbleDot {
                    cx,
                    cy,
                    radius,
                    alpha,
                } => {
                    if !drew_bubble_text {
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

    fn measure_bubble_text(&mut self, text: &str) -> Option<f32> {
        let fs = self.font_system.get_or_insert_with(FontSystem::new);
        let mut buf = Buffer::new(fs, Metrics::new(14.5, 18.0));
        buf.set_size(fs, Some(FX2D_CANVAS_W - 12.0), Some(24.0));
        let attrs = Attrs::new().family(Family::SansSerif).weight(Weight::BOLD);
        buf.set_text(fs, text, &attrs, Shaping::Advanced);
        buf.shape_until_scroll(fs, false);
        let run = buf.layout_runs().next()?;
        if run.glyphs.is_empty() {
            return None;
        }
        Some(run.line_w)
    }

    fn draw_bubble_text(&mut self, text: &str, cx: f32, cy: f32, max_w: f32, alpha: u8) -> bool {
        let fs = self.font_system.get_or_insert_with(FontSystem::new);
        let mut buf = Buffer::new(fs, Metrics::new(14.5, 18.0));
        buf.set_size(fs, Some(max_w.max(24.0)), Some(24.0));
        let attrs = Attrs::new().family(Family::SansSerif).weight(Weight::BOLD);
        buf.set_text(fs, text, &attrs, Shaping::Advanced);
        buf.shape_until_scroll(fs, false);

        let Some(run_w) = buf.layout_runs().next().map(|r| r.line_w) else {
            return false;
        };
        if run_w <= 0.5 {
            return false;
        }

        let origin_x = (cx - run_w * 0.5).round() as i32;
        let origin_y = (cy - 9.0).round() as i32;
        let text_color = CtColor::rgba(20, 24, 32, alpha);
        let pm_w = self.fx_pixmap.width() as i32;
        let pm_h = self.fx_pixmap.height() as i32;
        let dst = self.fx_pixmap.data_mut();
        let mut drew_any = false;

        buf.draw(fs, &mut self.swash_cache, text_color, |gx, gy, w, h, col| {
            let ca = col.a();
            if ca == 0 || w == 0 || h == 0 {
                return;
            }
            drew_any = true;
            let sa = (ca as f32) / 255.0;
            let sr = (col.r() as f32) / 255.0;
            let sg = (col.g() as f32) / 255.0;
            let sb = (col.b() as f32) / 255.0;
            let inv = 1.0 - sa;
            for dy in 0..(h as i32) {
                let py = origin_y + gy + dy;
                if py < 0 || py >= pm_h {
                    continue;
                }
                for dx in 0..(w as i32) {
                    let px = origin_x + gx + dx;
                    if px < 0 || px >= pm_w {
                        continue;
                    }
                    let idx = ((py as usize) * (pm_w as usize) + (px as usize)) * 4;
                    let dr = (dst[idx] as f32) / 255.0;
                    let dg = (dst[idx + 1] as f32) / 255.0;
                    let db = (dst[idx + 2] as f32) / 255.0;
                    let da = (dst[idx + 3] as f32) / 255.0;
                    let out_a = (sa + da * inv).clamp(0.0, 1.0);
                    let ua = (out_a * 255.0).round() as u8;
                    dst[idx] = (((sr * sa + dr * inv).clamp(0.0, out_a) * 255.0).round() as u8).min(ua);
                    dst[idx + 1] = (((sg * sa + dg * inv).clamp(0.0, out_a) * 255.0).round() as u8).min(ua);
                    dst[idx + 2] = (((sb * sa + db * inv).clamp(0.0, out_a) * 255.0).round() as u8).min(ua);
                    dst[idx + 3] = ua;
                }
            }
        });

        drew_any
    }

    /// Loads and caches a picture sticker as premultiplied RGBA8, capped to `MAX_STICKER_TEX_DIM`
    /// (256×256) to prevent high-resolution PNG/JPEG files from bloating memory.
    pub fn load_sticker(&mut self, path: &str) -> Option<(&[u8], u32, u32)> {
        if path.is_empty() {
            return None;
        }
        let needs_load = match &self.sticker_cache {
            Some((cached_path, _, _, _)) => cached_path != path,
            None => true,
        };
        if needs_load {
            let mut decoded = image::open(path).ok()?;
            if decoded.width() > MAX_STICKER_TEX_DIM || decoded.height() > MAX_STICKER_TEX_DIM {
                decoded = decoded.resize(
                    MAX_STICKER_TEX_DIM,
                    MAX_STICKER_TEX_DIM,
                    image::imageops::FilterType::Triangle,
                );
            }
            let img = decoded.to_rgba8();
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

fn ellipse_path(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<tiny_skia::Path> {
    let k = 0.552_284_8;
    let ox = rx * k;
    let oy = ry * k;
    let mut pb = PathBuilder::new();
    pb.move_to(cx - rx, cy);
    pb.cubic_to(cx - rx, cy - oy, cx - ox, cy - ry, cx, cy - ry);
    pb.cubic_to(cx + ox, cy - ry, cx + rx, cy - oy, cx + rx, cy);
    pb.cubic_to(cx + rx, cy + oy, cx + ox, cy + ry, cx, cy + ry);
    pb.cubic_to(cx - ox, cy + ry, cx - rx, cy + oy, cx - rx, cy);
    pb.close();
    pb.finish()
}
