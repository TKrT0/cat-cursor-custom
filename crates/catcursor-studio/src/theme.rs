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

/// Sora Ink Atelier palette tokens.
/// Light (Paper & Sumi): crisp gallery light-table + mineral drawer + deep Sumi anchor rail + Vermilion accent.
/// Dark (Obsidian): matte studio acetate + deep carbon drawer + luminous Cinnabar accent.
#[derive(Clone, Copy)]
pub struct Theme {
    pub dark: bool,
    pub bg_rail: Rgba,
    pub bg_rail_hover: Rgba,
    pub bg_rail_active: Rgba,
    pub fg_rail: Rgba,
    pub fg_rail_active: Rgba,
    pub bg_canvas: Rgba,
    pub bg_canvas_deep: Rgba,
    pub bg_chrome: Rgba,
    pub bg_inspector: Rgba,
    pub bg_well: Rgba,
    pub bg_control: Rgba,
    pub bg_seg_active: Rgba,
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
    pub accent_soft_fg: Rgba,
    pub success: Rgba,
    pub warning: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
}

impl Theme {
    pub fn of(dark: bool, red: bool) -> Self {
        if dark {
            Self {
                dark: true,
                bg_rail: rgb(0x090B0E),
                bg_rail_hover: rgb(0x141820),
                bg_rail_active: rgb(0x202633),
                fg_rail: rgb(0x8A94A6),
                fg_rail_active: rgb(0xF4F6FA),
                bg_canvas: rgb(0x0D0F13),
                bg_canvas_deep: rgb(0x0A0C10),
                bg_chrome: rgb(0x0D0F13),
                bg_inspector: rgb(0x14171D),
                bg_well: rgb(0x0F1218),
                bg_control: rgb(0x1B1F28),
                bg_seg_active: rgb(0x272E3B),
                bg_hover: rgb(0x1C2029),
                bg_dock: rgba(0x1B1F28F2),
                bg_popover: rgb(0x1B1F28),
                bg_scrim: rgba(0x07090DAA),
                border_hairline: rgb(0x232833),
                border_strong: rgb(0x374051),
                text_primary: rgb(0xF3F5F8),
                text_secondary: rgb(0xB4BDCB),
                text_muted: rgb(0x8C96A8),
                accent: if red { rgb(0xE24426) } else { rgb(0x38A3C7) },
                accent_hover: if red { rgb(0xF05436) } else { rgb(0x54B7D8) },
                accent_soft: if red { rgb(0x2D1816) } else { rgb(0x142730) },
                accent_soft_fg: if red { rgb(0xFFA594) } else { rgb(0x8AD6EE) },
                success: rgb(0x34D399),
                warning: rgb(0xF0B429),
                danger: rgb(0xDC3838),
                danger_soft: rgb(0x301417),
            }
        } else {
            Self {
                dark: false,
                bg_rail: rgb(0x111318),
                bg_rail_hover: rgb(0x1D212B),
                bg_rail_active: rgb(0x272D3B),
                fg_rail: rgb(0x9AA3B5),
                fg_rail_active: rgb(0xF7F8FA),
                bg_canvas: rgb(0xFFFFFF),
                bg_canvas_deep: rgb(0xF8F9FB),
                bg_chrome: rgb(0xFFFFFF),
                bg_inspector: rgb(0xF4F5F7),
                bg_well: rgb(0xE8EBF0),
                bg_control: rgb(0xFFFFFF),
                bg_seg_active: rgb(0xFFFFFF),
                bg_hover: rgb(0xEBEEF2),
                bg_dock: rgba(0xFFFFFFF2),
                bg_popover: rgb(0xFFFFFF),
                bg_scrim: rgba(0x11131866),
                border_hairline: rgb(0xE0E4EC),
                border_strong: rgb(0xC2C9D6),
                text_primary: rgb(0x111318),
                text_secondary: rgb(0x464F5E),
                text_muted: rgb(0x5C6678),
                accent: if red { rgb(0xD9381E) } else { rgb(0x145975) },
                accent_hover: if red { rgb(0xBC2D16) } else { rgb(0x0F475E) },
                accent_soft: if red { rgb(0xFDECE8) } else { rgb(0xE5F1F6) },
                accent_soft_fg: if red { rgb(0x9E2410) } else { rgb(0x0F475E) },
                success: rgb(0x137347),
                warning: rgb(0xB45309),
                danger: rgb(0xB91C1C),
                danger_soft: rgb(0xFDECEC),
            }
        }
    }

    pub fn tooltip_bg(self) -> Rgba {
        if self.dark {
            rgb(0x232833)
        } else {
            rgb(0x111318)
        }
    }

    pub fn tooltip_fg(self) -> Rgba {
        rgb(0xF3F5F8)
    }

    pub fn floating_shadow(self) -> Vec<BoxShadow> {
        let alpha = if self.dark { 0.44 } else { 0.10 };
        vec![
            BoxShadow {
                color: Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: alpha,
                },
                offset: point(px(0.0), px(8.0)),
                blur_radius: px(24.0),
                spread_radius: px(-2.0),
            },
            BoxShadow {
                color: Hsla {
                    h: 0.0,
                    s: 0.0,
                    l: 0.0,
                    a: alpha * 0.55,
                },
                offset: point(px(0.0), px(1.0)),
                blur_radius: px(3.0),
                spread_radius: px(0.0),
            },
        ]
    }

    pub fn palette_shadow(self) -> Vec<BoxShadow> {
        let alpha = if self.dark { 0.58 } else { 0.16 };
        vec![BoxShadow {
            color: Hsla {
                h: 0.0,
                s: 0.0,
                l: 0.0,
                a: alpha,
            },
            offset: point(px(0.0), px(16.0)),
            blur_radius: px(40.0),
            spread_radius: px(-4.0),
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
