use gpui::{point, px, rgb, rgba, BoxShadow, Hsla, Rgba};

pub const CURATED_COLORS: [&str; 24] = [
    "050505", "1E1E24", "4A382F", "8A5A3A", "D9B48C", "FBF5EA", "FFFFFF", "8E97A3",
    "E2642B", "F08C2E", "E5B437", "FFC21F", "C23A54", "E85D75", "F08CA0", "D8392F",
    "5B9E6B", "3DD68C", "0F8B8D", "27C4F5", "3D8FD1", "4B2A9B", "7A4FE0", "F0569A",
];

pub const CURATED_EMOJIS: [&str; 16] = [
    "🐸", "🐱", "🦊", "🐰", "🐻", "🐶", "🐼", "🦄",
    "👻", "👾", "⭐", "🔥", "⚡", "🌸", "🍕", "💎",
];

/// Atelier / Zed-grade precision palette tokens.
/// Dark: deep carbon-slate studio ground with luminous hairline hierarchy.
/// Light: neutral gallery stone with clean white inspector plane.
#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg_canvas: Rgba,
    pub bg_canvas_deep: Rgba,
    pub bg_chrome: Rgba,
    pub bg_inspector: Rgba,
    pub bg_control: Rgba,
    pub bg_hover: Rgba,
    pub bg_dock: Rgba,
    pub bg_popover: Rgba,
    pub bg_scrim: Rgba,
    pub border_hairline: Rgba,
    pub border_strong: Rgba,
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_soft: Rgba,
    pub success: Rgba,
    pub success_soft: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
}

impl Theme {
    pub fn of(dark: bool, red: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg_canvas: rgb(0x111318),
                bg_canvas_deep: rgb(0x0B0D11),
                bg_chrome: rgb(0x14171E),
                bg_inspector: rgb(0x151820),
                bg_control: rgb(0x1C202A),
                bg_hover: rgb(0x232936),
                bg_dock: rgba(0x161A22EE),
                bg_popover: rgb(0x191D26),
                bg_scrim: rgba(0x05060999),
                border_hairline: rgb(0x222734),
                border_strong: rgb(0x323A4C),
                text_primary: rgb(0xEEF1F6),
                text_secondary: rgb(0x9EA8B8),
                text_muted: rgb(0x7A8598),
                accent: if red { rgb(0xE85D75) } else { rgb(0xE5B437) },
                accent_hover: if red { rgb(0xF3748A) } else { rgb(0xF2C652) },
                accent_soft: if red { rgb(0x2C1720) } else { rgb(0x2B2313) },
                success: rgb(0x3DD68C),
                success_soft: rgb(0x122A20),
                warning: rgb(0xF0B429),
                danger: rgb(0xEF4444),
                danger_soft: rgb(0x2E1519),
            }
        } else {
            Self {
                dark: false,
                bg_canvas: rgb(0xF3F2EE),
                bg_canvas_deep: rgb(0xE8E6DF),
                bg_chrome: rgb(0xECEAE4),
                bg_inspector: rgb(0xFAF9F6),
                bg_control: rgb(0xF0EEE8),
                bg_hover: rgb(0xE5E2DA),
                bg_dock: rgba(0xFFFFFFEE),
                bg_popover: rgb(0xFFFFFF),
                bg_scrim: rgba(0x10121866),
                border_hairline: rgb(0xDDDAD1),
                border_strong: rgb(0xC3BEB2),
                text_primary: rgb(0x15171C),
                text_secondary: rgb(0x4D525D),
                text_muted: rgb(0x626875),
                accent: if red { rgb(0xC23A54) } else { rgb(0xA67606) },
                accent_hover: if red { rgb(0xA92D45) } else { rgb(0x8D6304) },
                accent_soft: if red { rgb(0xFCECEF) } else { rgb(0xFBF3DC) },
                success: rgb(0x15803D),
                success_soft: rgb(0xE7F6ED),
                warning: rgb(0xB45309),
                danger: rgb(0xDC2626),
                danger_soft: rgb(0xFEECEC),
            }
        }
    }

    pub fn tooltip_bg(self) -> Rgba {
        if self.dark {
            rgb(0x222734)
        } else {
            rgb(0x1C1F26)
        }
    }

    pub fn tooltip_fg(self) -> Rgba {
        rgb(0xF2F4F8)
    }

    pub fn floating_shadow(self) -> Vec<BoxShadow> {
        let alpha = if self.dark { 0.45 } else { 0.14 };
        vec![
            BoxShadow {
                color: Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: alpha,
                },
                offset: point(px(0.0), px(10.0)),
                blur_radius: px(28.0),
                spread_radius: px(-4.0),
            },
            BoxShadow {
                color: Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: alpha * 0.5,
                },
                offset: point(px(0.0), px(2.0)),
                blur_radius: px(6.0),
                spread_radius: px(0.0),
            },
        ]
    }

    pub fn palette_shadow(self) -> Vec<BoxShadow> {
        let alpha = if self.dark { 0.62 } else { 0.22 };
        vec![BoxShadow {
            color: Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: alpha,
            },
            offset: point(px(0.0), px(18.0)),
            blur_radius: px(48.0),
            spread_radius: px(-6.0),
        }]
    }
}

pub fn parse_rgb(hex: &str) -> (u8, u8, u8) {
    let h = hex.trim().trim_start_matches('#');
    if h.len() >= 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&h[0..2], 16),
            u8::from_str_radix(&h[2..4], 16),
            u8::from_str_radix(&h[4..6], 16),
        ) {
            return (r, g, b);
        }
    }
    (0x14, 0x14, 0x18)
}

pub fn format_hex(r: u8, g: u8, b: u8) -> String {
    format!("{r:02X}{g:02X}{b:02X}")
}

pub fn hex_to_rgba(hex: &str) -> Rgba {
    let (r, g, b) = parse_rgb(hex);
    rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
}

pub fn hex_to_hsla_alpha(hex: &str, alpha: f32) -> Hsla {
    let mut c: Hsla = hex_to_rgba(hex).into();
    c.a = alpha;
    c
}

pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let rf = r as f32 / 255.0;
    let gf = g as f32 / 255.0;
    let bf = b as f32 / 255.0;
    let max = rf.max(gf).max(bf);
    let min = rf.min(gf).min(bf);
    let delta = max - min;

    let h = if delta < 1e-5 {
        0.0
    } else if (max - rf).abs() < 1e-5 {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max - gf).abs() < 1e-5 {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };

    let s = if max < 1e-5 { 0.0 } else { delta / max };
    (h.clamp(0.0, 360.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;

    let (rf, gf, bf) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };

    (
        ((rf + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((gf + m) * 255.0).round().clamp(0.0, 255.0) as u8,
        ((bf + m) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

pub fn hsv_to_rgba(h: f32, s: f32, v: f32) -> Rgba {
    let (r, g, b) = hsv_to_rgb(h, s, v);
    rgb(((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
}

pub fn normalize_hex_input(raw: &str) -> Option<String> {
    let clean: String = raw
        .trim()
        .trim_start_matches('#')
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    if clean.len() == 6 {
        Some(clean.to_ascii_uppercase())
    } else if clean.len() == 3 {
        let chars: Vec<char> = clean.chars().collect();
        Some(format!("{0}{0}{1}{1}{2}{2}", chars[0], chars[1], chars[2]).to_ascii_uppercase())
    } else {
        None
    }
}
