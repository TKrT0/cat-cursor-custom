use catcursor_core::style::{Animal, Pattern, Style};
use gpui::RenderImage;
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use std::sync::Arc;

fn parse_hex(hex: &str, fallback: [u8; 3]) -> [u8; 3] {
    let h = hex.trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return [r, g, b];
        }
    }
    fallback
}

/// Simple analytic SDF canvas for crisp anti-aliased animal head avatars.
struct Canvas {
    size: usize,
    rgba: Vec<u8>, // straight RGBA8
}

impl Canvas {
    fn new(size: usize) -> Self {
        Self {
            size,
            rgba: vec![0u8; size * size * 4],
        }
    }

    fn blend_pixel(&mut self, x: usize, y: usize, col: [u8; 4], cov: f32) {
        let a = (col[3] as f32 / 255.0) * cov.clamp(0.0, 1.0);
        if a <= 0.001 {
            return;
        }
        let idx = (y * self.size + x) * 4;
        let da = self.rgba[idx + 3] as f32 / 255.0;
        let out_a = a + da * (1.0 - a);
        if out_a <= 0.0001 {
            return;
        }
        for c in 0..3 {
            let sc = col[c] as f32;
            let dc = self.rgba[idx + c] as f32;
            let v = (sc * a + dc * da * (1.0 - a)) / out_a;
            self.rgba[idx + c] = v.clamp(0.0, 255.0) as u8;
        }
        self.rgba[idx + 3] = (out_a * 255.0).clamp(0.0, 255.0) as u8;
    }

    fn fill_sdf<F: Fn(f32, f32) -> f32>(&mut self, col: [u8; 4], sdf: F) {
        let s = self.size as f32;
        let aa = 1.25 / s;
        for y in 0..self.size {
            let ny = (y as f32 + 0.5) / s;
            for x in 0..self.size {
                let nx = (x as f32 + 0.5) / s;
                let d = sdf(nx, ny);
                let cov = (0.5 - d / aa).clamp(0.0, 1.0);
                if cov > 0.0 {
                    self.blend_pixel(x, y, col, cov);
                }
            }
        }
    }
}

fn sd_ellipse(px: f32, py: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let dx = (px - cx) / rx;
    let dy = (py - cy) / ry;
    (dx.hypot(dy) - 1.0) * rx.min(ry)
}

fn sd_triangle(px: f32, py: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    let edge = |p0: (f32, f32), p1: (f32, f32)| -> (f32, f32) {
        let ex = p1.0 - p0.0;
        let ey = p1.1 - p0.1;
        let vx = px - p0.0;
        let vy = py - p0.1;
        let t = ((vx * ex + vy * ey) / (ex * ex + ey * ey).max(1e-6)).clamp(0.0, 1.0);
        let qx = vx - ex * t;
        let qy = vy - ey * t;
        (qx * qx + qy * qy, vx * ey - vy * ex)
    };
    let (d0, s0) = edge(a, b);
    let (d1, s1) = edge(b, c);
    let (d2, s2) = edge(c, a);
    let d = d0.min(d1).min(d2).sqrt();
    let inside = (s0 >= 0.0 && s1 >= 0.0 && s2 >= 0.0) || (s0 <= 0.0 && s1 <= 0.0 && s2 <= 0.0);
    if inside { -d } else { d }
}

fn sd_round_rect(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = (px - cx).abs() - (hx - r);
    let qy = (py - cy).abs() - (hy - r);
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn render_avatar_rgba(style: &Style, size: usize, sleepy: bool, badge: Option<[u8; 3]>) -> Vec<u8> {
    let mut cv = Canvas::new(size);

    if style.animal == Animal::Picture {
        if let Some(ref path) = style.image_file {
            if let Ok(img) = image::open(path) {
                let resized = img
                    .resize_exact(size as u32, size as u32, image::imageops::FilterType::Triangle)
                    .to_rgba8();
                let s = size as f32;
                for y in 0..size {
                    for x in 0..size {
                        let nx = (x as f32 + 0.5) / s;
                        let ny = (y as f32 + 0.5) / s;
                        let d = (nx - 0.5).hypot(ny - 0.5) - 0.44;
                        let cov = (0.5 - d * s / 1.3).clamp(0.0, 1.0);
                        if cov > 0.0 {
                            let p = resized.get_pixel(x as u32, y as u32).0;
                            cv.blend_pixel(x, y, p, cov);
                        }
                    }
                }
                if let Some(bc) = badge {
                    draw_badge(&mut cv, bc);
                }
                return cv.rgba;
            }
        }
        // Fallback pleasant circle badge for emoji sticker
        let acc = parse_hex(&style.accent, [0xE5, 0xB4, 0x37]);
        cv.fill_sdf([acc[0], acc[1], acc[2], 255], |x, y| {
            (x - 0.5).hypot(y - 0.5) - 0.40
        });
        cv.fill_sdf([250, 250, 247, 255], |x, y| {
            ((x - 0.5).hypot(y - 0.5) - 0.40).abs() - 0.03
        });
        if let Some(bc) = badge {
            draw_badge(&mut cv, bc);
        }
        return cv.rgba;
    }

    let fur = parse_hex(&style.fur, [0x14, 0x14, 0x18]);
    let fur2 = parse_hex(&style.fur2, [0x2A, 0x2A, 0x2A]);
    let eye = parse_hex(&style.eye, [0xE5, 0xB4, 0x37]);
    let pupil = parse_hex(&style.pupil, [0x10, 0x10, 0x14]);
    let inner = parse_hex(&style.inner, [0xF0, 0x9A, 0xA8]);
    let outline = parse_hex(&style.outline, [0xFA, 0xFA, 0xF7]);
    let animal = style.animal;
    let pat = style.pattern;

    let (hy, ry) = if animal == Animal::Bunny {
        (0.60, 0.28)
    } else {
        (0.57, 0.31)
    };
    let head_sdf = |x: f32, y: f32| sd_ellipse(x, y, 0.50, hy, 0.34, ry);

    let ears_sdf = |x: f32, y: f32| -> f32 {
        match animal {
            Animal::Bunny => sd_ellipse(x, y, 0.34, 0.28, 0.09, 0.22)
                .min(sd_ellipse(x, y, 0.66, 0.28, 0.09, 0.22)),
            Animal::Bear => sd_ellipse(x, y, 0.25, 0.28, 0.12, 0.12)
                .min(sd_ellipse(x, y, 0.75, 0.28, 0.12, 0.12)),
            Animal::Dog => sd_round_rect(x, y, 0.19, 0.56, 0.10, 0.20, 0.08)
                .min(sd_round_rect(x, y, 0.81, 0.56, 0.10, 0.20, 0.08)),
            Animal::Raccoon => sd_ellipse(x, y, 0.26, 0.29, 0.11, 0.13)
                .min(sd_ellipse(x, y, 0.74, 0.29, 0.11, 0.13)),
            Animal::Rock => 1.0,
            Animal::Rat => sd_ellipse(x, y, 0.27, 0.26, 0.11, 0.12)
                .min(sd_ellipse(x, y, 0.73, 0.26, 0.11, 0.12)),
            _ => sd_triangle(x, y, (0.20, 0.48), (0.16, 0.13), (0.42, 0.32))
                .min(sd_triangle(x, y, (0.80, 0.48), (0.84, 0.13), (0.58, 0.32))),
        }
    };

    let sil_sdf = |x: f32, y: f32| head_sdf(x, y).min(ears_sdf(x, y));

    // Soft dark drop halo + crisp outline + body fill
    cv.fill_sdf([0, 0, 0, 80], |x, y| sil_sdf(x, y) - 0.055);
    cv.fill_sdf([outline[0], outline[1], outline[2], 255], |x, y| {
        sil_sdf(x, y) - 0.036
    });
    let base_col = if pat == Pattern::Hood { fur2 } else { fur };
    cv.fill_sdf([base_col[0], base_col[1], base_col[2], 255], sil_sdf);

    // Inner ears
    if !matches!(animal, Animal::Dog | Animal::Rock) {
        let inner_sdf = |x: f32, y: f32| -> f32 {
            match animal {
                Animal::Bunny => sd_ellipse(x, y, 0.34, 0.28, 0.045, 0.14)
                    .min(sd_ellipse(x, y, 0.66, 0.28, 0.045, 0.14)),
                Animal::Bear => sd_ellipse(x, y, 0.25, 0.28, 0.065, 0.065)
                    .min(sd_ellipse(x, y, 0.75, 0.28, 0.065, 0.065)),
                Animal::Raccoon => sd_ellipse(x, y, 0.26, 0.29, 0.062, 0.075)
                    .min(sd_ellipse(x, y, 0.74, 0.29, 0.062, 0.075)),
                Animal::Rat => sd_ellipse(x, y, 0.27, 0.26, 0.062, 0.07)
                    .min(sd_ellipse(x, y, 0.73, 0.26, 0.062, 0.07)),
                _ => sd_triangle(x, y, (0.23, 0.41), (0.20, 0.21), (0.36, 0.34))
                    .min(sd_triangle(x, y, (0.77, 0.41), (0.80, 0.21), (0.64, 0.34))),
            }
        };
        cv.fill_sdf([inner[0], inner[1], inner[2], 255], inner_sdf);
    }

    // Face markings clipped inside head
    let mark_col = if pat == Pattern::Hood { fur } else { fur2 };
    match pat {
        Pattern::Solid if animal == Animal::Raccoon => {
            cv.fill_sdf([inner[0], inner[1], inner[2], 255], |x, y| {
                head_sdf(x, y).max(
                    sd_ellipse(x, y, 0.50, hy + 0.16, 0.24, 0.16)
                        .min(sd_ellipse(x, y, 0.36, hy - 0.13, 0.11, 0.045))
                        .min(sd_ellipse(x, y, 0.64, hy - 0.13, 0.11, 0.045)),
                )
            });
            cv.fill_sdf([fur2[0], fur2[1], fur2[2], 255], |x, y| {
                head_sdf(x, y).max(
                    sd_ellipse(x, y, 0.35, hy - 0.01, 0.15, 0.09)
                        .min(sd_ellipse(x, y, 0.65, hy - 0.01, 0.15, 0.09))
                        .min(sd_round_rect(x, y, 0.50, hy - 0.06, 0.032, 0.12, 0.02)),
                )
            });
        }
        Pattern::Tuxedo => {
            cv.fill_sdf([mark_col[0], mark_col[1], mark_col[2], 255], |x, y| {
                head_sdf(x, y).max(sd_ellipse(x, y, 0.50, hy + 0.18, 0.23, 0.18))
            });
        }
        Pattern::Patches => {
            cv.fill_sdf([mark_col[0], mark_col[1], mark_col[2], 255], |x, y| {
                head_sdf(x, y).max(sd_ellipse(x, y, 0.68, hy - 0.06, 0.22, 0.22))
            });
        }
        Pattern::Points => {
            cv.fill_sdf([mark_col[0], mark_col[1], mark_col[2], 255], |x, y| {
                head_sdf(x, y).max(sd_ellipse(x, y, 0.50, hy + 0.04, 0.23, 0.17))
            });
        }
        Pattern::Suit => {
            cv.fill_sdf([mark_col[0], mark_col[1], mark_col[2], 255], |x, y| {
                head_sdf(x, y).max(sd_round_rect(x, y, 0.50, hy - 0.02, 0.34, 0.095, 0.07))
            });
        }
        Pattern::Hood => {
            cv.fill_sdf([mark_col[0], mark_col[1], mark_col[2], 255], |x, y| {
                head_sdf(x, y).max(sd_ellipse(x, y, 0.50, hy + 0.15, 0.20, 0.14))
            });
        }
        _ => {}
    }

    // Eyes
    let ey = hy - 0.02;
    let ex_l = 0.36;
    let ex_r = 0.64;
    if sleepy {
        let ec = [245, 245, 240, 255];
        cv.fill_sdf(ec, |x, y| {
            sd_round_rect(x, y, ex_l, ey + 0.01, 0.065, 0.02, 0.018)
                .min(sd_round_rect(x, y, ex_r, ey + 0.01, 0.065, 0.02, 0.018))
        });
    } else {
        let er = if animal == Animal::Rat { 0.115 } else { 0.088 };
        let pr = er * style.pupil_size.clamp(0.45, 0.88);
        cv.fill_sdf([eye[0], eye[1], eye[2], 255], |x, y| {
            sd_ellipse(x, y, ex_l, ey, er, er * 1.08)
                .min(sd_ellipse(x, y, ex_r, ey, er, er * 1.08))
        });
        cv.fill_sdf([pupil[0], pupil[1], pupil[2], 255], |x, y| {
            sd_ellipse(x, y, ex_l, ey, pr, pr * 1.08)
                .min(sd_ellipse(x, y, ex_r, ey, pr, pr * 1.08))
        });
        cv.fill_sdf([255, 255, 255, 255], |x, y| {
            sd_ellipse(x, y, ex_l - er * 0.30, ey - er * 0.32, er * 0.28, er * 0.28)
                .min(sd_ellipse(x, y, ex_r - er * 0.30, ey - er * 0.32, er * 0.28, er * 0.28))
        });
    }

    // Nose
    if style.nose || matches!(animal, Animal::Fox | Animal::Dog | Animal::Bear | Animal::Raccoon) {
        let dark = matches!(animal, Animal::Fox | Animal::Dog | Animal::Bear | Animal::Raccoon);
        let nc = if dark { [26, 18, 18, 255] } else { [240, 138, 155, 255] };
        let (rx, ry_n) = if dark { (0.062, 0.042) } else { (0.044, 0.030) };
        cv.fill_sdf(nc, |x, y| sd_ellipse(x, y, 0.50, hy + 0.09, rx, ry_n));
    }

    if let Some(bc) = badge {
        draw_badge(&mut cv, bc);
    }

    cv.rgba
}

fn draw_badge(cv: &mut Canvas, col: [u8; 3]) {
    let cx = 0.82;
    let cy = 0.82;
    let r = 0.14;
    cv.fill_sdf([255, 255, 255, 255], |x, y| (x - cx).hypot(y - cy) - (r + 0.045));
    cv.fill_sdf([col[0], col[1], col[2], 255], |x, y| (x - cx).hypot(y - cy) - r);
}

/// Convert straight RGBA8 to GPUI's BGRA8 RenderImage.
pub fn make_gpui_avatar(style: &Style, size: usize) -> Arc<RenderImage> {
    let mut px = render_avatar_rgba(style, size, false, None);
    for chunk in px.chunks_exact_mut(4) {
        chunk.swap(0, 2); // RGBA -> BGRA for GPUI RenderImage
    }
    let img = RgbaImage::from_raw(size as u32, size as u32, px)
        .unwrap_or_else(|| RgbaImage::new(size as u32, size as u32));
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

/// Straight RGBA8 companion avatar for native tray flyouts (optionally grayscale/dimmed when OFF).
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub fn make_avatar_rgba(style: &Style, size: usize, dimmed: bool) -> Vec<u8> {
    let mut px = render_avatar_rgba(style, size, dimmed, None);
    if dimmed {
        for c in px.chunks_exact_mut(4) {
            let luma = ((c[0] as u32 * 77 + c[1] as u32 * 150 + c[2] as u32 * 29) >> 8) as u8;
            c[0] = luma;
            c[1] = luma;
            c[2] = luma;
            c[3] = ((c[3] as u16 * 150) / 255) as u8;
        }
    }
    px
}

/// Load the main Cat Cursor app logo PNG (`packaging/windows/cat-cursor-logo.png`)
/// as a crisp BGRA8 GPUI RenderImage (optionally desaturated + dimmed for OFF state).
pub fn make_app_logo_image(size: usize, gray: bool) -> Arc<RenderImage> {
    const LOGO_PNG: &[u8] = include_bytes!("../../../packaging/windows/cat-cursor-logo.png");
    let decoded = image::load_from_memory(LOGO_PNG)
        .map(|im| {
            im.resize_exact(
                size as u32,
                size as u32,
                image::imageops::FilterType::Lanczos3,
            )
            .to_rgba8()
        })
        .unwrap_or_else(|_| RgbaImage::new(size as u32, size as u32));
    let mut raw = decoded.into_raw();
    for px in raw.chunks_exact_mut(4) {
        if gray {
            let luma = ((px[0] as u32 * 77 + px[1] as u32 * 150 + px[2] as u32 * 29) >> 8) as u8;
            px[0] = luma;
            px[1] = luma;
            px[2] = luma;
            px[3] = ((px[3] as u16 * 135) / 255) as u8;
        }
        px.swap(0, 2); // RGBA -> BGRA for GPUI RenderImage
    }
    let img = RgbaImage::from_raw(size as u32, size as u32, raw)
        .unwrap_or_else(|| RgbaImage::new(size as u32, size as u32));
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

/// Convert grayscale dimmed RGBA8 to GPUI's BGRA8 RenderImage (for OFF state icon).
pub fn make_gpui_avatar_gray(style: &Style, size: usize) -> Arc<RenderImage> {
    let mut px = render_avatar_rgba(style, size, true, None);
    for chunk in px.chunks_exact_mut(4) {
        chunk[3] = ((chunk[3] as u16 * 140) / 255) as u8;
        chunk.swap(0, 2); // RGBA -> BGRA for GPUI RenderImage
    }
    let img = RgbaImage::from_raw(size as u32, size as u32, px)
        .unwrap_or_else(|| RgbaImage::new(size as u32, size as u32));
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

/// Generate a crisp anti-aliased coat pattern preview swatch tinted live with
/// the active companion's `fur`, `fur2`, `accent`, `eye`, and `outline` colors.
pub fn make_gpui_pattern_swatch(
    style: &Style,
    pattern: Pattern,
    width: usize,
    height: usize,
) -> Arc<RenderImage> {
    let fur = parse_hex(&style.fur, [0x1A, 0x1A, 0x20]);
    let fur2 = parse_hex(&style.fur2, [0x42, 0x3D, 0x38]);
    let accent = parse_hex(&style.accent, [0xE5, 0xB4, 0x37]);
    let eye = parse_hex(&style.eye, [0xE5, 0xB4, 0x37]);
    let outline = parse_hex(&style.outline, [0xFA, 0xFA, 0xF7]);

    let mix = |a: [u8; 3], b: [u8; 3], t: f32| -> [u8; 3] {
        let t = t.clamp(0.0, 1.0);
        [
            (a[0] as f32 * (1.0 - t) + b[0] as f32 * t).clamp(0.0, 255.0) as u8,
            (a[1] as f32 * (1.0 - t) + b[1] as f32 * t).clamp(0.0, 255.0) as u8,
            (a[2] as f32 * (1.0 - t) + b[2] as f32 * t).clamp(0.0, 255.0) as u8,
        ]
    };

    let smoothstep = |e0: f32, e1: f32, x: f32| -> f32 {
        let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    };

    let mut bgra = vec![0u8; width * height * 4];
    let wf = width as f32;
    let hf = height as f32;
    let rad = 0.14f32;

    for y in 0..height {
        let v = (y as f32 + 0.5) / hf;
        for x in 0..width {
            let u = (x as f32 + 0.5) / wf;
            let mut col: [u8; 3];

            match pattern {
                Pattern::Solid => {
                    // Subtle matte coat texture + delicate top/bottom sheen band so dark fur reads nicely
                    let tuft = (1.0 - smoothstep(0.0, 0.04, ((u - 0.5).abs() * 1.4 - (v - 0.34).abs()).abs()))
                        * smoothstep(0.28, 0.32, v)
                        * (1.0 - smoothstep(0.42, 0.46, v));
                    let soft_lift = (1.0 - v) * 0.08 + tuft * 0.14;
                    col = mix(fur, [255, 255, 255], soft_lift);
                }
                Pattern::Tabby => {
                    // Curved mackerel stripes + classic forehead M ridges
                    let wave = (u * 3.14159 * 2.0).sin() * 0.07;
                    let s1 = 1.0 - smoothstep(0.05, 0.095, (v - 0.24 - wave).abs());
                    let s2 = 1.0 - smoothstep(0.055, 0.10, (v - 0.50 + wave * 0.8).abs());
                    let s3 = 1.0 - smoothstep(0.05, 0.095, (v - 0.77 - wave * 0.9).abs());
                    let vert = (1.0 - smoothstep(0.04, 0.08, (u - 0.5).abs()))
                        * (1.0 - smoothstep(0.0, 0.08, (v - 0.45).max(0.0)));
                    let mask = (s1.max(s2).max(s3).max(vert * 0.7)).clamp(0.0, 1.0);
                    let stripe_col = if fur2 == fur {
                        mix(fur, [20, 18, 16], 0.42)
                    } else {
                        fur2
                    };
                    col = mix(fur, stripe_col, mask * 0.92);
                }
                Pattern::Tuxedo => {
                    // Crisp white V-shaped chest bib + lower paws + tiny bowtie collar pip
                    let bib_half = 0.06 + (1.0 - v) * 0.34;
                    let bib = (1.0 - smoothstep(bib_half - 0.03, bib_half + 0.03, (u - 0.5).abs()))
                        * smoothstep(0.18, 0.24, v);
                    let lower = smoothstep(0.76, 0.82, v);
                    let bib_col = if fur2 == fur { [248, 246, 240] } else { fur2 };
                    col = mix(fur, bib_col, bib.max(lower));
                    // Subtle accent bow knot in center of collar
                    let knot = 1.0 - smoothstep(0.06, 0.09, ((u - 0.5) * 1.1).hypot((v - 0.26) * 1.2));
                    let bow_l = 1.0 - smoothstep(0.05, 0.08, ((u - 0.39) * 0.8).hypot((v - 0.26) * 1.7));
                    let bow_r = 1.0 - smoothstep(0.05, 0.08, ((u - 0.61) * 0.8).hypot((v - 0.26) * 1.7));
                    col = mix(col, accent, bow_l.max(bow_r).max(knot));
                }
                Pattern::Patches => {
                    // Organic calico / bicolor patches
                    let p1 = 1.0 - smoothstep(0.28, 0.32, ((u - 0.20) * 1.05).hypot((v - 0.26) * 0.95));
                    let p2 = 1.0 - smoothstep(0.30, 0.34, ((u - 0.84) * 0.95).hypot((v - 0.72) * 0.9));
                    let p3 = 1.0 - smoothstep(0.18, 0.22, ((u - 0.68) * 1.2).hypot((v - 0.20) * 1.1));
                    let c2 = if fur2 == fur { [230, 152, 74] } else { fur2 };
                    col = mix(fur, c2, p1.max(p3));
                    col = mix(col, accent, p2 * 0.95);
                }
                Pattern::Points => {
                    // Soft Siamese dark muzzle/mask vignette blending smoothly into cream/fur
                    let d = ((u - 0.5) * 0.92).hypot((v - 0.54) * 1.08);
                    let mask = 1.0 - smoothstep(0.18, 0.44, d);
                    let edge = smoothstep(0.38, 0.62, d);
                    let pt_col = if fur2 == fur {
                        mix(fur, [52, 40, 32], 0.62)
                    } else {
                        fur2
                    };
                    col = mix(fur, pt_col, mask.max(edge * 0.55));
                    // Tiny bright eye glints hint
                    let el = 1.0 - smoothstep(0.04, 0.065, ((u - 0.37) * 1.2).hypot(v - 0.46));
                    let er = 1.0 - smoothstep(0.04, 0.065, ((u - 0.63) * 1.2).hypot(v - 0.46));
                    col = mix(col, eye, el.max(er) * 0.85);
                }
                Pattern::Spots => {
                    let spots: [(f32, f32, f32); 7] = [
                        (0.20, 0.26, 0.11),
                        (0.50, 0.20, 0.085),
                        (0.79, 0.30, 0.12),
                        (0.34, 0.56, 0.105),
                        (0.66, 0.58, 0.095),
                        (0.18, 0.80, 0.09),
                        (0.82, 0.82, 0.10),
                    ];
                    let sp_col = if fur2 == fur {
                        mix(fur, [24, 22, 20], 0.55)
                    } else {
                        fur2
                    };
                    let mut m = 0.0f32;
                    for &(sx, sy, sr) in &spots {
                        let d = ((u - sx) * 1.15).hypot(v - sy);
                        m = m.max(1.0 - smoothstep(sr - 0.025, sr + 0.025, d));
                    }
                    col = mix(fur, sp_col, m);
                }
                Pattern::Suit => {
                    // Hero domino mask band + glowing angular eyes + chest emblem stripe
                    let mask_band = (1.0 - smoothstep(0.16, 0.21, (v - 0.44).abs()))
                        * (1.0 - smoothstep(0.42, 0.48, (u - 0.5).abs()));
                    let belt = 1.0 - smoothstep(0.06, 0.095, (v - 0.82).abs());
                    col = mix(fur, accent, mask_band.max(belt * 0.85));
                    // Hero eye slits
                    let el = 1.0 - smoothstep(0.055, 0.085, ((u - 0.34) * 0.85).hypot((v - 0.44) * 1.7));
                    let er = 1.0 - smoothstep(0.055, 0.085, ((u - 0.66) * 0.85).hypot((v - 0.44) * 1.7));
                    col = mix(col, [250, 250, 248], el.max(er));
                    // Tiny V-trim at nose bridge
                    let vtrim = (1.0 - smoothstep(0.025, 0.05, (v - 0.56 - (u - 0.5).abs() * 0.5).abs()))
                        * (1.0 - smoothstep(0.12, 0.16, (u - 0.5).abs()));
                    col = mix(col, outline, vtrim * 0.5);
                }
                Pattern::Hood => {
                    // Curved hero cowl hood framing the face opening
                    let opening = ((u - 0.5) * 1.08).hypot((v - 0.62) * 0.92);
                    let in_face = 1.0 - smoothstep(0.28, 0.33, opening);
                    let trim = 1.0 - smoothstep(0.022, 0.045, (opening - 0.31).abs());
                    col = mix(accent, fur, in_face);
                    col = mix(col, outline, trim * 0.45);
                    // Subtle eye glints inside hood
                    let el = 1.0 - smoothstep(0.04, 0.065, ((u - 0.40) * 1.2).hypot(v - 0.58));
                    let er = 1.0 - smoothstep(0.04, 0.065, ((u - 0.60) * 1.2).hypot(v - 0.58));
                    col = mix(col, eye, el.max(er) * 0.9);
                }
            }

            // Rounded rectangle SDF alpha clip with clean inner edge border
            let d = sd_round_rect(u, v, 0.5, 0.5, 0.49, 0.49, rad);
            let alpha = (0.5 - d * wf.min(hf) / 1.25).clamp(0.0, 1.0);
            if alpha > 0.001 {
                let border = (1.0 - smoothstep(0.012, 0.042, d.abs())) * 0.25;
                let final_c = mix(col, outline, border);
                let idx = (y * width + x) * 4;
                bgra[idx] = final_c[2];
                bgra[idx + 1] = final_c[1];
                bgra[idx + 2] = final_c[0];
                bgra[idx + 3] = (alpha * 255.0).clamp(0.0, 255.0) as u8;
            }
        }
    }

    let img = RgbaImage::from_raw(width as u32, height as u32, bgra)
        .unwrap_or_else(|| RgbaImage::new(width as u32, height as u32));
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

/// Generate ksni::Icon (ARGB32 big-endian) for the KDE Plasma system tray.
#[cfg(target_os = "linux")]
pub fn make_tray_icon(style: &Style, enabled: bool, muted: bool, size: usize) -> ksni::Icon {
    let badge = if !enabled {
        [0x7F, 0x8C, 0x8D]
    } else if muted {
        [0xE6, 0x7E, 0x22]
    } else {
        [0x2E, 0xCC, 0x71]
    };
    let rgba = render_avatar_rgba(style, size, !enabled, Some(badge));
    let mut argb = Vec::with_capacity(rgba.len());
    for chunk in rgba.chunks_exact(4) {
        let a = if enabled { chunk[3] } else { ((chunk[3] as u16 * 165) / 255) as u8 };
        argb.push(a);
        argb.push(chunk[0]);
        argb.push(chunk[1]);
        argb.push(chunk[2]);
    }
    ksni::Icon {
        width: size as i32,
        height: size as i32,
        data: argb,
    }
}

/// Generate BGRA8 pixel buffer for native Win32 HICON tray icons.
#[cfg(target_os = "windows")]
pub fn make_tray_bgra(style: &Style, enabled: bool, muted: bool, size: usize) -> Vec<u8> {
    let badge = if !enabled {
        [0x7F, 0x8C, 0x8D]
    } else if muted {
        [0xE6, 0x7E, 0x22]
    } else {
        [0x2E, 0xCC, 0x71]
    };
    let mut rgba = render_avatar_rgba(style, size, !enabled, Some(badge));
    for chunk in rgba.chunks_exact_mut(4) {
        if !enabled {
            chunk[3] = ((chunk[3] as u16 * 165) / 255) as u8;
        }
        chunk.swap(0, 2); // RGBA -> BGRA for Win32 DIB
    }
    rgba
}

/// Generate a crisp 48x48 BGRA8 hardware cursor (hotspot at (5, 5)) combining the precision click
/// guide dot at the top-left tip with the active companion's 36x36 avatar tucked beside it.
/// Rendered by Windows in the hardware cursor plane strictly ON TOP of the taskbar, minimized
/// window previews (`TaskListThumbnailWnd`), Start Menu, and elevated Task Manager.
#[cfg(target_os = "windows")]
pub fn make_cursor_bgra(style: &Style) -> Vec<u8> {
    const SZ: usize = 48;
    const AV_SZ: usize = 36;
    const AV_OFF: usize = 11;

    let mut cv = Canvas::new(SZ);
    let avatar = render_avatar_rgba(style, AV_SZ, false, None);

    // 1. Soft drop shadow beneath the mini-companion head so it pops on both light & dark previews
    for y in 0..AV_SZ {
        for x in 0..AV_SZ {
            let a = avatar[(y * AV_SZ + x) * 4 + 3];
            if a > 12 {
                let dx = AV_OFF + x + 1;
                let dy = AV_OFF + y + 1;
                if dx < SZ && dy < SZ {
                    cv.blend_pixel(dx, dy, [0, 0, 0, 95], a as f32 / 255.0);
                }
            }
        }
    }

    // 2. Blit the crisp 36x36 companion avatar at (AV_OFF, AV_OFF)
    for y in 0..AV_SZ {
        for x in 0..AV_SZ {
            let src = (y * AV_SZ + x) * 4;
            let a = avatar[src + 3];
            if a > 0 {
                let dx = AV_OFF + x;
                let dy = AV_OFF + y;
                if dx < SZ && dy < SZ {
                    cv.blend_pixel(
                        dx,
                        dy,
                        [avatar[src], avatar[src + 1], avatar[src + 2], a],
                        1.0,
                    );
                }
            }
        }
    }

    // 3. Precision click dot at hotspot (5.0, 5.0): shadow + white ring + dark center
    let hx = 5.0f32;
    let hy = 5.0f32;
    for y in 0..14 {
        for x in 0..14 {
            let d = ((x as f32 + 0.5) - hx).hypot((y as f32 + 0.5) - hy);
            let sh = ((6.2 - d) / 2.2).clamp(0.0, 1.0);
            if sh > 0.0 {
                cv.blend_pixel(x, y, [0, 0, 0, 90], sh);
            }
            let ring = (0.5 - (d - 4.3) / 1.1).clamp(0.0, 1.0);
            if ring > 0.0 {
                cv.blend_pixel(x, y, [255, 255, 255, 255], ring);
            }
            let inner = (0.5 - (d - 2.4) / 1.0).clamp(0.0, 1.0);
            if inner > 0.0 {
                cv.blend_pixel(x, y, [38, 38, 38, 250], inner);
            }
        }
    }

    let mut bgra = cv.rgba;
    for chunk in bgra.chunks_exact_mut(4) {
        chunk.swap(0, 2); // RGBA -> BGRA for Win32 DIB
    }
    bgra
}
