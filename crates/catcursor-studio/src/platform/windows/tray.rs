#![cfg(target_os = "windows")]
#![allow(unsafe_op_in_unsafe_fn)]

use crate::avatar::{make_avatar_rgba, make_tray_bgra};
use crate::lang::Lang;
use crate::theme::Theme;
use catcursor_core::style::Style;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, GetDC, GetMonitorInfoW, InvalidateRect, MonitorFromPoint,
    ReleaseDC, SelectObject, SetBkMode, SetTextColor, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS,
    DT_CENTER, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER,
    HBITMAP, MONITORINFO, MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT, SRCCOPY,
    TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_ESCAPE,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconIndirect, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetMessageW, IsWindowVisible, LoadCursorW, PostMessageW,
    RegisterClassW, SetCursor, SetForegroundWindow, SetWindowPos, ShowWindow, TranslateMessage,
    HICON, HWND_TOPMOST, ICONINFO, IDC_ARROW, IDC_HAND, MSG, SWP_SHOWWINDOW, SW_HIDE, WA_INACTIVE,
    WM_ACTIVATE, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
    WM_RBUTTONUP, WM_SETCURSOR, WM_USER, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const WM_MOUSELEAVE: u32 = 0x02A3;

const WM_TRAY_CALLBACK: u32 = WM_USER + 201;
const WM_TRAY_REFRESH: u32 = WM_USER + 202;
const WM_TRAY_QUIT: u32 = WM_USER + 203;

const FLYOUT_W: f32 = 284.0;
const FLYOUT_H: f32 = 346.0;

#[derive(Clone, Debug)]
pub enum TrayCommand {
    OpenStudio,
    CloseStudio,
    ToggleStudio,
    ToggleEnabled,
    SelectStyle(String),
    SurpriseMe,
    SetHidePointerMode(i32),
    ToggleYarn,
    ToggleSounds,
    Quit,
}

#[derive(Clone)]
pub struct TraySnapshot {
    pub current_style: Style,
    pub current_name: String,
    pub all_styles: Vec<(String, String)>,
    pub enabled: bool,
    pub sounds: bool,
    pub hide_pointer_mode: i32,
    pub window_open: bool,
    pub label_on: String,
    pub label_off: String,
    pub label_state_on: String,
    pub label_state_off: String,
    pub label_style: String,
    pub label_surprise: String,
    pub label_yarn: String,
    pub label_sounds: String,
    pub label_customize: String,
    pub label_hide_window: String,
    pub label_quit: String,
    pub label_pointer: String,
    pub label_ptr_smart: String,
    pub label_ptr_always: String,
    pub label_ptr_keep: String,
}

impl TraySnapshot {
    pub fn build(
        current_style: Style,
        all_styles: &[(String, String)],
        enabled: bool,
        sounds: bool,
        hide_pointer_mode: i32,
        window_open: bool,
        lang: &Lang,
    ) -> Self {
        let current_name = all_styles
            .iter()
            .find(|(id, _)| *id == current_style.id)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| current_style.name.clone());
        Self {
            current_style,
            current_name,
            all_styles: all_styles.to_vec(),
            enabled,
            sounds,
            hide_pointer_mode,
            window_open,
            label_on: lang.tr("menu.on", "Turn on"),
            label_off: lang.tr("menu.off", "Turn off"),
            label_state_on: lang.tr("state.on", "On"),
            label_state_off: lang.tr("state.off", "Off"),
            label_style: lang.tr("menu.style", "Style"),
            label_surprise: lang.tr("gallery.surprise", "Surprise me"),
            label_yarn: lang.tr("menu.yarnThrow", "Throw a ball of yarn"),
            label_sounds: lang.tr("menu.sounds", "Sound effects"),
            label_customize: lang.tr("menu.customize", "Customize…"),
            label_hide_window: lang.tr("menu.close", "Close"),
            label_quit: lang.tr("menu.quit", "Quit Cat Cursor"),
            label_pointer: lang.tr("cursor.hideArrow", "System Pointer"),
            label_ptr_smart: lang.ui(
                "Smart (arrow only)",
                "Inteligente (solo flecha)",
                "Intelligent (flèche seule)",
                "スマート（矢印のみ）",
                "智能（仅隐藏箭头）",
            ),
            label_ptr_always: lang.ui(
                "Always replace",
                "Reemplazar siempre",
                "Toujours remplacer",
                "常に置換",
                "始终替换",
            ),
            label_ptr_keep: lang.ui(
                "Keep system cursor",
                "Mantener cursor del sistema",
                "Garder le curseur système",
                "システムカーソルを残す",
                "保留系统光标",
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum HitTarget {
    HeaderPower,
    Surprise,
    QuickStyle(usize),
    PointerMode(i32),
    Yarn,
    Sounds,
    Studio,
    Quit,
}

#[derive(Clone, Copy)]
struct HitRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    target: HitTarget,
}

impl HitRect {
    fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

struct SharedTray {
    snap: TraySnapshot,
    tx: Sender<TrayCommand>,
    hicon: HICON,
    flyout_hwnd: HWND,
    hovered: Option<HitTarget>,
    tracking_mouse: bool,
    scale: f32,
    quick_styles: Vec<Style>,
    hit_rects: Vec<HitRect>,
}

unsafe impl Send for SharedTray {}
unsafe impl Sync for SharedTray {}

static TRAY_STATE: OnceLock<Arc<Mutex<SharedTray>>> = OnceLock::new();
static BUILTIN_STYLES: OnceLock<Vec<Style>> = OnceLock::new();

fn builtin_styles() -> &'static [Style] {
    BUILTIN_STYLES.get_or_init(Style::builtins).as_slice()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn compute_quick_styles(snap: &TraySnapshot) -> Vec<Style> {
    fn push_unique(out: &mut Vec<Style>, st: Style) {
        if out.len() < 5 && !out.iter().any(|e| e.id == st.id) {
            out.push(st);
        }
    }
    let builtins = builtin_styles();
    let mut out: Vec<Style> = Vec::with_capacity(5);
    let preferred = ["midnight", "marmalade", "tuxedo", "calico", "siamese"];

    // Always keep current style visible in the 5-slot strip
    let cur_in_preferred = preferred.iter().any(|id| *id == snap.current_style.id);
    if !cur_in_preferred {
        push_unique(&mut out, snap.current_style.clone());
    }
    for pid in preferred {
        if let Some(st) = builtins.iter().find(|s| s.id == pid) {
            push_unique(&mut out, st.clone());
        }
    }
    for (id, _) in &snap.all_styles {
        if out.len() >= 5 {
            break;
        }
        if let Some(st) = builtins.iter().find(|s| &s.id == id) {
            push_unique(&mut out, st.clone());
        }
    }
    out
}

fn build_hit_rects() -> Vec<HitRect> {
    let mut rects = Vec::with_capacity(14);
    // 1. Header power card
    rects.push(HitRect {
        x: 12.0,
        y: 12.0,
        w: 260.0,
        h: 54.0,
        target: HitTarget::HeaderPower,
    });
    // 2. Surprise mini-button
    rects.push(HitRect {
        x: 204.0,
        y: 74.0,
        w: 68.0,
        h: 18.0,
        target: HitTarget::Surprise,
    });
    // 3. 5 Quick Switch companion tiles
    let tile_w = 47.2;
    let tile_gap = 6.0;
    for i in 0..5 {
        rects.push(HitRect {
            x: 12.0 + i as f32 * (tile_w + tile_gap),
            y: 97.0,
            w: tile_w,
            h: 44.0,
            target: HitTarget::QuickStyle(i),
        });
    }
    // 4. 3 Pointer Mode segments (Smart=1, Hide=2, Keep=0)
    let seg_w = 82.0;
    let seg_gap = 4.0;
    for (i, mode) in [1i32, 2, 0].into_iter().enumerate() {
        rects.push(HitRect {
            x: 15.0 + i as f32 * (seg_w + seg_gap),
            y: 174.0,
            w: seg_w,
            h: 28.0,
            target: HitTarget::PointerMode(mode),
        });
    }
    // 5. Yarn & Sound rows
    rects.push(HitRect {
        x: 12.0,
        y: 215.0,
        w: 260.0,
        h: 34.0,
        target: HitTarget::Yarn,
    });
    rects.push(HitRect {
        x: 12.0,
        y: 251.0,
        w: 260.0,
        h: 34.0,
        target: HitTarget::Sounds,
    });
    // 6. Footer buttons
    rects.push(HitRect {
        x: 12.0,
        y: 302.0,
        w: 172.0,
        h: 32.0,
        target: HitTarget::Studio,
    });
    rects.push(HitRect {
        x: 190.0,
        y: 302.0,
        w: 82.0,
        h: 32.0,
        target: HitTarget::Quit,
    });
    rects
}

// =============================================================================
// CRISP ANTI-ALIASED 2D SOFTWARE CANVAS (BGRA8 TOP-DOWN DIB)
// =============================================================================

struct FlyoutCanvas {
    w: usize,
    h: usize,
    bgra: Vec<u8>,
}

impl FlyoutCanvas {
    fn new(w: usize, h: usize, bg: [u8; 3]) -> Self {
        let mut bgra = vec![0u8; w * h * 4];
        for px in bgra.chunks_exact_mut(4) {
            px[0] = bg[2];
            px[1] = bg[1];
            px[2] = bg[0];
            px[3] = 255;
        }
        Self { w, h, bgra }
    }

    #[inline]
    fn blend_px(&mut self, x: i32, y: i32, rgb: [u8; 3], alpha: f32) {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 || alpha <= 0.002 {
            return;
        }
        let a = alpha.clamp(0.0, 1.0);
        let idx = (y as usize * self.w + x as usize) * 4;
        let inv = 1.0 - a;
        self.bgra[idx] = (rgb[2] as f32 * a + self.bgra[idx] as f32 * inv).round() as u8;
        self.bgra[idx + 1] = (rgb[1] as f32 * a + self.bgra[idx + 1] as f32 * inv).round() as u8;
        self.bgra[idx + 2] = (rgb[0] as f32 * a + self.bgra[idx + 2] as f32 * inv).round() as u8;
        self.bgra[idx + 3] = 255;
    }

    fn fill_round_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        r: f32,
        fill: [u8; 3],
        border: Option<[u8; 3]>,
        border_w: f32,
    ) {
        let cx = x + w * 0.5;
        let cy = y + h * 0.5;
        let bx = (w * 0.5 - r).max(0.0);
        let by = (h * 0.5 - r).max(0.0);
        let x0 = (x - 1.5).floor().max(0.0) as i32;
        let y0 = (y - 1.5).floor().max(0.0) as i32;
        let x1 = (x + w + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (y + h + 1.5).ceil().min(self.h as f32) as i32;

        for py in y0..y1 {
            let qy = (py as f32 + 0.5 - cy).abs() - by;
            for px in x0..x1 {
                let qx = (px as f32 + 0.5 - cx).abs() - bx;
                let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov <= 0.002 {
                    continue;
                }
                if let Some(bc) = border {
                    let inner_cov = (0.5 - (d + border_w)).clamp(0.0, 1.0);
                    let border_cov = (cov - inner_cov).clamp(0.0, 1.0);
                    if inner_cov > 0.002 {
                        self.blend_px(px, py, fill, inner_cov);
                    }
                    if border_cov > 0.002 {
                        self.blend_px(px, py, bc, border_cov);
                    }
                } else {
                    self.blend_px(px, py, fill, cov);
                }
            }
        }
    }

    fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, col: [u8; 3]) {
        let x0 = (cx - r - 1.5).floor().max(0.0) as i32;
        let y0 = (cy - r - 1.5).floor().max(0.0) as i32;
        let x1 = (cx + r + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (cy + r + 1.5).ceil().min(self.h as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let d = (px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) - r;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_px(px, py, col, cov);
                }
            }
        }
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, sw: f32, col: [u8; 3]) {
        let half = sw * 0.5;
        let x0 = (cx - r - half - 1.5).floor().max(0.0) as i32;
        let y0 = (cy - r - half - 1.5).floor().max(0.0) as i32;
        let x1 = (cx + r + half + 1.5).ceil().min(self.w as f32) as i32;
        let y1 = (cy + r + half + 1.5).ceil().min(self.h as f32) as i32;
        for py in y0..y1 {
            for px in x0..x1 {
                let d = ((px as f32 + 0.5 - cx).hypot(py as f32 + 0.5 - cy) - r).abs() - half;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_px(px, py, col, cov);
                }
            }
        }
    }

    fn stroke_segment(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, sw: f32, col: [u8; 3]) {
        let half = sw * 0.5;
        let bx0 = (x0.min(x1) - half - 1.5).floor().max(0.0) as i32;
        let by0 = (y0.min(y1) - half - 1.5).floor().max(0.0) as i32;
        let bx1 = (x0.max(x1) + half + 1.5).ceil().min(self.w as f32) as i32;
        let by1 = (y0.max(y1) + half + 1.5).ceil().min(self.h as f32) as i32;
        let dx = x1 - x0;
        let dy = y1 - y0;
        let len2 = (dx * dx + dy * dy).max(1e-5);
        for py in by0..by1 {
            for px in bx0..bx1 {
                let vx = px as f32 + 0.5 - x0;
                let vy = py as f32 + 0.5 - y0;
                let t = ((vx * dx + vy * dy) / len2).clamp(0.0, 1.0);
                let d = (vx - dx * t).hypot(vy - dy * t) - half;
                let cov = (0.5 - d).clamp(0.0, 1.0);
                if cov > 0.002 {
                    self.blend_px(px, py, col, cov);
                }
            }
        }
    }

    fn blit_rgba(&mut self, rgba: &[u8], rw: usize, rh: usize, dx: i32, dy: i32) {
        for sy in 0..rh {
            let py = dy + sy as i32;
            if py < 0 || py >= self.h as i32 {
                continue;
            }
            for sx in 0..rw {
                let px = dx + sx as i32;
                if px < 0 || px >= self.w as i32 {
                    continue;
                }
                let si = (sy * rw + sx) * 4;
                let a = rgba[si + 3] as f32 / 255.0;
                if a > 0.002 {
                    self.blend_px(px, py, [rgba[si], rgba[si + 1], rgba[si + 2]], a);
                }
            }
        }
    }

    fn draw_switch(
        &mut self,
        x: f32,
        y: f32,
        s: f32,
        on: bool,
        on_col: [u8; 3],
        off_bg: [u8; 3],
        off_border: [u8; 3],
    ) {
        let w = 34.0 * s;
        let h = 18.0 * s;
        let r = h * 0.5;
        let fill = if on { on_col } else { off_bg };
        let border = if on { Some(on_col) } else { Some(off_border) };
        self.fill_round_rect(x, y, w, h, r, fill, border, 1.0 * s);
        let knob_r = 6.0 * s;
        let knob_cx = if on {
            x + w - h * 0.5
        } else {
            x + h * 0.5
        };
        let knob_cy = y + h * 0.5;
        self.fill_circle(knob_cx, knob_cy, knob_r, [247, 244, 239]);
    }

    fn draw_yarn_icon(&mut self, cx: f32, cy: f32, s: f32, col: [u8; 3]) {
        let r = 5.5 * s;
        let sw = 1.35 * s;
        self.stroke_circle(cx, cy, r, sw, col);
        self.stroke_segment(cx - 4.0 * s, cy - 2.0 * s, cx + 4.0 * s, cy - 1.0 * s, sw, col);
        self.stroke_segment(cx - 4.0 * s, cy + 2.0 * s, cx + 4.0 * s, cy + 1.0 * s, sw, col);
        self.stroke_segment(cx - 1.2 * s, cy - 5.0 * s, cx + 0.8 * s, cy + 5.0 * s, sw, col);
    }

    fn draw_speaker_icon(&mut self, cx: f32, cy: f32, s: f32, col: [u8; 3]) {
        let sw = 1.35 * s;
        // Speaker body
        self.fill_round_rect(cx - 5.0 * s, cy - 2.2 * s, 3.0 * s, 4.4 * s, 0.8 * s, col, None, 0.0);
        self.stroke_segment(cx - 2.0 * s, cy - 2.2 * s, cx + 1.0 * s, cy - 4.6 * s, sw, col);
        self.stroke_segment(cx - 2.0 * s, cy + 2.2 * s, cx + 1.0 * s, cy + 4.6 * s, sw, col);
        self.stroke_segment(cx + 1.0 * s, cy - 4.6 * s, cx + 1.0 * s, cy + 4.6 * s, sw, col);
        // Sound wave
        self.stroke_segment(cx + 3.6 * s, cy - 2.4 * s, cx + 4.6 * s, cy, sw, col);
        self.stroke_segment(cx + 4.6 * s, cy, cx + 3.6 * s, cy + 2.4 * s, sw, col);
    }

    fn draw_window_icon(&mut self, cx: f32, cy: f32, s: f32, col: [u8; 3]) {
        let w = 11.0 * s;
        let h = 9.5 * s;
        let x = cx - w * 0.5;
        let y = cy - h * 0.5;
        let sw = 1.3 * s;
        self.stroke_segment(x, y, x + w, y, sw, col);
        self.stroke_segment(x, y + h, x + w, y + h, sw, col);
        self.stroke_segment(x, y, x, y + h, sw, col);
        self.stroke_segment(x + w, y, x + w, y + h, sw, col);
        self.stroke_segment(x, y + 3.0 * s, x + w, y + 3.0 * s, sw, col);
    }

    fn draw_power_icon(&mut self, cx: f32, cy: f32, s: f32, col: [u8; 3]) {
        let r = 4.6 * s;
        let sw = 1.4 * s;
        // Draw bottom/side arc of power symbol by sampling 14 segments
        let mut prev = None;
        for step in 0..=14 {
            let deg = -48.0f32 + (step as f32 / 14.0) * 276.0;
            let rad = deg.to_radians();
            let px = cx + rad.cos() * r;
            let py = cy + rad.sin() * r;
            if let Some((lx, ly)) = prev {
                self.stroke_segment(lx, ly, px, py, sw, col);
            }
            prev = Some((px, py));
        }
        self.stroke_segment(cx, cy - 5.4 * s, cx, cy - 0.5 * s, sw, col);
    }
}

fn colorref(rgb: [u8; 3]) -> u32 {
    (rgb[0] as u32) | ((rgb[1] as u32) << 8) | ((rgb[2] as u32) << 16)
}

unsafe fn draw_text_gdi(
    hdc: *mut core::ffi::c_void,
    text: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    px_height: i32,
    weight: i32,
    rgb: [u8; 3],
    flags: u32,
) {
    let face = wide("Segoe UI");
    let font = CreateFontW(
        -px_height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        DEFAULT_PITCH as u32,
        face.as_ptr(),
    );
    let old = SelectObject(hdc, font as *mut _);
    SetBkMode(hdc, TRANSPARENT as i32);
    SetTextColor(hdc, colorref(rgb));
    let mut rc = RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    };
    let wtxt = wide(text);
    DrawTextW(
        hdc,
        wtxt.as_ptr(),
        (wtxt.len() - 1) as i32,
        &mut rc,
        flags | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS,
    );
    SelectObject(hdc, old);
    DeleteObject(font as *mut _);
}

fn rgba_to_rgb(c: gpui::Rgba) -> [u8; 3] {
    [
        (c.r * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.g * 255.0).round().clamp(0.0, 255.0) as u8,
        (c.b * 255.0).round().clamp(0.0, 255.0) as u8,
    ]
}

unsafe fn paint_flyout(hwnd: HWND) {
    let Some(shared) = TRAY_STATE.get() else {
        return;
    };
    let (snap, hovered, scale, quick_styles) = {
        let Ok(st) = shared.lock() else {
            return;
        };
        (
            st.snap.clone(),
            st.hovered,
            st.scale,
            st.quick_styles.clone(),
        )
    };

    let s = scale.clamp(1.0, 2.5);
    let pw = (FLYOUT_W * s).round() as i32;
    let ph = (FLYOUT_H * s).round() as i32;

    // Warm Charcoal palette + dynamic cat accent (matches Bento Studio 1-to-1)
    let theme = Theme::for_style(true, true, &snap.current_style);
    let accent = rgba_to_rgb(theme.accent);
    let bg_flyout = [0x1B, 0x19, 0x17];
    let bg_card = [0x22, 0x20, 0x1D];
    let bg_ctrl = [0x28, 0x25, 0x21];
    let bg_hover = [0x32, 0x2E, 0x29];
    let border = [0x34, 0x30, 0x2B];
    let border_strong = [0x47, 0x41, 0x3A];
    let text_1 = [0xF3, 0xEF, 0xEA];
    let text_2 = [0xB3, 0xAB, 0xA0];
    let text_3 = [0x7A, 0x73, 0x6A];
    let green = [0x3B, 0xB2, 0x73];
    let danger = [0xD9, 0x5B, 0x5B];

    let mut cv = FlyoutCanvas::new(pw as usize, ph as usize, bg_flyout);

    // 1. Header Card
    let hdr_hov = hovered == Some(HitTarget::HeaderPower);
    cv.fill_round_rect(
        12.0 * s,
        12.0 * s,
        260.0 * s,
        54.0 * s,
        8.0 * s,
        if hdr_hov { bg_ctrl } else { bg_card },
        Some(if hdr_hov { border_strong } else { border }),
        1.0 * s,
    );
    // Avatar box inside header
    cv.fill_round_rect(
        22.0 * s,
        21.0 * s,
        36.0 * s,
        36.0 * s,
        7.0 * s,
        bg_ctrl,
        Some(border),
        1.0 * s,
    );
    let av_px = (26.0 * s).round().max(16.0) as usize;
    let cur_av = make_avatar_rgba(&snap.current_style, av_px, !snap.enabled);
    cv.blit_rgba(
        &cur_av,
        av_px,
        av_px,
        (22.0 * s + (36.0 * s - av_px as f32) * 0.5).round() as i32,
        (21.0 * s + (36.0 * s - av_px as f32) * 0.5).round() as i32,
    );
    // Status dot on avatar box bottom-right
    let dot_cx = 56.5 * s;
    let dot_cy = 55.5 * s;
    cv.fill_circle(dot_cx, dot_cy, 6.2 * s, if hdr_hov { bg_ctrl } else { bg_card });
    cv.fill_circle(dot_cx, dot_cy, 4.3 * s, if snap.enabled { green } else { text_3 });
    // Power switch
    cv.draw_switch(228.0 * s, 30.0 * s, s, snap.enabled, green, bg_hover, border_strong);

    // 2. Surprise mini-button hover
    if hovered == Some(HitTarget::Surprise) {
        cv.fill_round_rect(204.0 * s, 74.0 * s, 68.0 * s, 18.0 * s, 4.0 * s, bg_hover, None, 0.0);
    }

    // 3. 5 Quick Switch companion tiles
    let tile_w = 47.2;
    let tile_gap = 6.0;
    let q_av_px = (28.0 * s).round().max(16.0) as usize;
    for (i, st) in quick_styles.iter().enumerate() {
        let tx = 12.0 + i as f32 * (tile_w + tile_gap);
        let active = st.id == snap.current_style.id;
        let hov = hovered == Some(HitTarget::QuickStyle(i));
        let fill = if active || hov { bg_hover } else { bg_card };
        let bcol = if active || hov { border_strong } else { border };
        cv.fill_round_rect(
            tx * s,
            97.0 * s,
            tile_w * s,
            44.0 * s,
            6.0 * s,
            fill,
            Some(bcol),
            1.0 * s,
        );
        let rgba = make_avatar_rgba(st, q_av_px, false);
        cv.blit_rgba(
            &rgba,
            q_av_px,
            q_av_px,
            (tx * s + (tile_w * s - q_av_px as f32) * 0.5).round() as i32,
            (97.0 * s + (44.0 * s - q_av_px as f32) * 0.5).round() as i32,
        );
        if active {
            cv.fill_round_rect(
                (tx + 8.0) * s,
                (97.0 + 44.0 - 2.6) * s,
                (tile_w - 16.0) * s,
                2.6 * s,
                1.3 * s,
                accent,
                None,
                0.0,
            );
        }
    }

    // 4. Pointer Arrow 3-way segmented bar
    cv.fill_round_rect(
        12.0 * s,
        171.0 * s,
        260.0 * s,
        34.0 * s,
        7.0 * s,
        bg_card,
        Some(border),
        1.0 * s,
    );
    let seg_w = 82.0;
    let seg_gap = 4.0;
    for (i, mode) in [1i32, 2, 0].into_iter().enumerate() {
        let sx = 15.0 + i as f32 * (seg_w + seg_gap);
        let active = snap.hide_pointer_mode == mode;
        let hov = hovered == Some(HitTarget::PointerMode(mode));
        if active {
            cv.fill_round_rect(sx * s, 174.0 * s, seg_w * s, 28.0 * s, 5.0 * s, bg_hover, None, 0.0);
            cv.fill_round_rect(
                (sx + 10.0) * s,
                (174.0 + 28.0 - 2.2) * s,
                (seg_w - 20.0) * s,
                2.2 * s,
                1.1 * s,
                accent,
                None,
                0.0,
            );
        } else if hov {
            cv.fill_round_rect(sx * s, 174.0 * s, seg_w * s, 28.0 * s, 5.0 * s, bg_ctrl, None, 0.0);
        }
    }

    // 5. Yarn & Sound action rows
    let yarn_hov = hovered == Some(HitTarget::Yarn);
    if yarn_hov {
        cv.fill_round_rect(12.0 * s, 215.0 * s, 260.0 * s, 34.0 * s, 6.0 * s, bg_hover, Some(border), 1.0 * s);
    }
    cv.draw_yarn_icon(27.0 * s, 232.0 * s, s, if yarn_hov { text_1 } else { text_2 });

    let snd_hov = hovered == Some(HitTarget::Sounds);
    if snd_hov {
        cv.fill_round_rect(12.0 * s, 251.0 * s, 260.0 * s, 34.0 * s, 6.0 * s, bg_hover, Some(border), 1.0 * s);
    }
    cv.draw_speaker_icon(27.0 * s, 268.0 * s, s, if snd_hov { text_1 } else { text_2 });
    cv.draw_switch(228.0 * s, 259.0 * s, s, snap.sounds, accent, bg_hover, border_strong);

    // 6. Divider
    cv.fill_round_rect(12.0 * s, 293.0 * s, 260.0 * s, 1.0 * s, 0.0, border, None, 0.0);

    // 7. Footer buttons
    let stu_hov = hovered == Some(HitTarget::Studio);
    cv.fill_round_rect(
        12.0 * s,
        302.0 * s,
        172.0 * s,
        32.0 * s,
        6.0 * s,
        if stu_hov { bg_hover } else { bg_ctrl },
        Some(if stu_hov { border_strong } else { border }),
        1.0 * s,
    );
    cv.draw_window_icon(47.0 * s, 318.0 * s, s, if stu_hov { text_1 } else { text_2 });

    let quit_hov = hovered == Some(HitTarget::Quit);
    cv.fill_round_rect(
        190.0 * s,
        302.0 * s,
        82.0 * s,
        32.0 * s,
        6.0 * s,
        if quit_hov { bg_hover } else { bg_ctrl },
        Some(if quit_hov { danger } else { border }),
        1.0 * s,
    );
    cv.draw_power_icon(212.0 * s, 318.0 * s, s, if quit_hov { danger } else { text_2 });

    // Create offscreen DIB, copy software canvas, draw ClearType text, BitBlt to window
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mem_dc = CreateCompatibleDC(hdc);
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: pw,
            biHeight: -ph,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let dib = CreateDIBSection(mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    if !dib.is_null() && !bits.is_null() {
        let old_bmp = SelectObject(mem_dc, dib as *mut _);
        std::ptr::copy_nonoverlapping(cv.bgra.as_ptr(), bits as *mut u8, cv.bgra.len());

        // Header text
        draw_text_gdi(
            mem_dc,
            &snap.current_name,
            (68.0 * s) as i32,
            (20.0 * s) as i32,
            (152.0 * s) as i32,
            (20.0 * s) as i32,
            (15.0 * s) as i32,
            600,
            text_1,
            DT_LEFT,
        );
        draw_text_gdi(
            mem_dc,
            "Ctrl+Alt+Shift+C",
            (68.0 * s) as i32,
            (39.0 * s) as i32,
            (152.0 * s) as i32,
            (16.0 * s) as i32,
            (12.5 * s) as i32,
            400,
            text_3,
            DT_LEFT,
        );

        // Quick switch section label + Surprise
        draw_text_gdi(
            mem_dc,
            "QUICK SWITCH",
            (14.0 * s) as i32,
            (75.0 * s) as i32,
            (150.0 * s) as i32,
            (16.0 * s) as i32,
            (11.5 * s) as i32,
            600,
            text_3,
            DT_LEFT,
        );
        draw_text_gdi(
            mem_dc,
            &snap.label_surprise,
            (204.0 * s) as i32,
            (74.0 * s) as i32,
            (66.0 * s) as i32,
            (18.0 * s) as i32,
            (12.0 * s) as i32,
            500,
            if hovered == Some(HitTarget::Surprise) { text_1 } else { text_2 },
            DT_RIGHT,
        );

        // Pointer arrow label + 3 segment labels
        draw_text_gdi(
            mem_dc,
            "POINTER ARROW",
            (14.0 * s) as i32,
            (150.0 * s) as i32,
            (180.0 * s) as i32,
            (16.0 * s) as i32,
            (11.5 * s) as i32,
            600,
            text_3,
            DT_LEFT,
        );
        for (i, (mode, label)) in [(1i32, "Smart"), (2, "Hide"), (0, "Keep")].into_iter().enumerate() {
            let sx = 15.0 + i as f32 * (seg_w + seg_gap);
            let active = snap.hide_pointer_mode == mode;
            draw_text_gdi(
                mem_dc,
                label,
                (sx * s) as i32,
                (174.0 * s) as i32,
                (seg_w * s) as i32,
                (27.0 * s) as i32,
                (13.0 * s) as i32,
                if active { 600 } else { 500 },
                if active { text_1 } else { text_2 },
                DT_CENTER,
            );
        }

        // Yarn row text
        draw_text_gdi(
            mem_dc,
            &snap.label_yarn,
            (42.0 * s) as i32,
            (215.0 * s) as i32,
            (180.0 * s) as i32,
            (34.0 * s) as i32,
            (14.0 * s) as i32,
            400,
            text_1,
            DT_LEFT,
        );
        draw_text_gdi(
            mem_dc,
            "Play",
            (224.0 * s) as i32,
            (215.0 * s) as i32,
            (38.0 * s) as i32,
            (34.0 * s) as i32,
            (12.5 * s) as i32,
            400,
            text_3,
            DT_RIGHT,
        );

        // Sound row text
        draw_text_gdi(
            mem_dc,
            &snap.label_sounds,
            (42.0 * s) as i32,
            (251.0 * s) as i32,
            (176.0 * s) as i32,
            (34.0 * s) as i32,
            (14.0 * s) as i32,
            400,
            text_1,
            DT_LEFT,
        );

        // Footer button labels
        let studio_txt = if snap.window_open {
            format!("{} Studio", snap.label_hide_window)
        } else {
            "Open Studio".to_string()
        };
        draw_text_gdi(
            mem_dc,
            &studio_txt,
            (58.0 * s) as i32,
            (302.0 * s) as i32,
            (118.0 * s) as i32,
            (32.0 * s) as i32,
            (13.5 * s) as i32,
            500,
            text_1,
            DT_LEFT,
        );
        draw_text_gdi(
            mem_dc,
            "Quit",
            (224.0 * s) as i32,
            (302.0 * s) as i32,
            (44.0 * s) as i32,
            (32.0 * s) as i32,
            (13.5 * s) as i32,
            500,
            if quit_hov { danger } else { text_2 },
            DT_LEFT,
        );

        BitBlt(hdc, 0, 0, pw, ph, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(dib as *mut _);
    }
    DeleteDC(mem_dc);
    EndPaint(hwnd, &ps);
}

unsafe fn apply_flyout_dwm_style(hwnd: HWND) {
    let hmod = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
    if hmod.is_null() {
        return;
    }
    if let Some(f) = GetProcAddress(hmod, b"DwmSetWindowAttribute\0".as_ptr()) {
        let set_attr: unsafe extern "system" fn(
            HWND,
            u32,
            *const core::ffi::c_void,
            u32,
        ) -> i32 = std::mem::transmute(f);
        // DWMWA_WINDOW_CORNER_PREFERENCE (33) = DWMWCP_ROUND (2)
        let corner: u32 = 2;
        let _ = set_attr(hwnd, 33, &corner as *const u32 as *const _, 4);
        // DWMWA_BORDER_COLOR (34) = COLORREF BGR for #47413A
        let border_col: u32 = 0x003A_4147;
        let _ = set_attr(hwnd, 34, &border_col as *const u32 as *const _, 4);
    }
}

unsafe fn dpi_scale_for_window(hwnd: HWND) -> f32 {
    let hmod = LoadLibraryA(b"user32.dll\0".as_ptr());
    if !hmod.is_null() {
        if let Some(f) = GetProcAddress(hmod, b"GetDpiForWindow\0".as_ptr()) {
            let get_dpi: unsafe extern "system" fn(HWND) -> u32 = std::mem::transmute(f);
            let dpi = get_dpi(hwnd);
            if dpi >= 96 {
                return (dpi as f32 / 96.0).clamp(1.0, 2.5);
            }
        }
    }
    1.0
}

unsafe fn show_or_toggle_flyout(tray_hwnd: HWND) {
    let Some(shared) = TRAY_STATE.get() else {
        return;
    };
    let flyout_hwnd = {
        let Ok(st) = shared.lock() else {
            return;
        };
        st.flyout_hwnd
    };
    if flyout_hwnd.is_null() {
        return;
    }

    if IsWindowVisible(flyout_hwnd) != 0 {
        ShowWindow(flyout_hwnd, SW_HIDE);
        return;
    }

    let scale = dpi_scale_for_window(flyout_hwnd);
    let pw = (FLYOUT_W * scale).round() as i32;
    let ph = (FLYOUT_H * scale).round() as i32;

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);

    let mon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
    let mut mi: MONITORINFO = std::mem::zeroed();
    mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    let (wx0, wy0, wx1, wy1) = if GetMonitorInfoW(mon, &mut mi) != 0 {
        (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom)
    } else {
        (0, 0, 1920, 1040)
    };

    let margin = (10.0 * scale).round() as i32;
    let mut fx = pt.x - pw / 2;
    let mut fy = pt.y - ph - margin;
    if fy < wy0 + margin {
        fy = pt.y + margin;
    }
    fx = fx.clamp(wx0 + margin, (wx1 - pw - margin).max(wx0));
    fy = fy.clamp(wy0 + margin, (wy1 - ph - margin).max(wy0));

    if let Ok(mut st) = shared.lock() {
        st.scale = scale;
        st.hovered = None;
        st.tracking_mouse = false;
        st.quick_styles = compute_quick_styles(&st.snap);
        st.hit_rects = build_hit_rects();
    }

    let _ = tray_hwnd;
    SetWindowPos(flyout_hwnd, HWND_TOPMOST, fx, fy, pw, ph, SWP_SHOWWINDOW);
    SetForegroundWindow(flyout_hwnd);
    InvalidateRect(flyout_hwnd, std::ptr::null(), 0);
}

unsafe fn handle_flyout_click(hwnd: HWND, x_px: f32, y_px: f32) {
    let Some(shared) = TRAY_STATE.get() else {
        return;
    };
    let (target, tx, close_after, cmd) = {
        let Ok(mut st) = shared.lock() else {
            return;
        };
        let lx = x_px / st.scale.max(1.0);
        let ly = y_px / st.scale.max(1.0);
        let target = st
            .hit_rects
            .iter()
            .find(|r| r.contains(lx, ly))
            .map(|r| r.target);
        let Some(t) = target else {
            return;
        };
        let tx = st.tx.clone();
        let (cmd, close_after) = match t {
            HitTarget::HeaderPower => {
                st.snap.enabled = !st.snap.enabled;
                (Some(TrayCommand::ToggleEnabled), false)
            }
            HitTarget::Surprise => (Some(TrayCommand::SurpriseMe), false),
            HitTarget::QuickStyle(idx) => {
                if let Some(chosen) = st.quick_styles.get(idx).cloned() {
                    let id = chosen.id.clone();
                    st.snap.current_name = st
                        .snap
                        .all_styles
                        .iter()
                        .find(|(sid, _)| *sid == id)
                        .map(|(_, n)| n.clone())
                        .unwrap_or_else(|| chosen.name.clone());
                    st.snap.current_style = chosen;
                    (Some(TrayCommand::SelectStyle(id)), false)
                } else {
                    (None, false)
                }
            }
            HitTarget::PointerMode(mode) => {
                st.snap.hide_pointer_mode = mode;
                (Some(TrayCommand::SetHidePointerMode(mode)), false)
            }
            HitTarget::Yarn => (Some(TrayCommand::ToggleYarn), true),
            HitTarget::Sounds => {
                st.snap.sounds = !st.snap.sounds;
                (Some(TrayCommand::ToggleSounds), false)
            }
            HitTarget::Studio => {
                let c = if st.snap.window_open {
                    TrayCommand::CloseStudio
                } else {
                    TrayCommand::OpenStudio
                };
                (Some(c), true)
            }
            HitTarget::Quit => (Some(TrayCommand::Quit), true),
        };
        (t, tx, close_after, cmd)
    };

    let _ = target;
    if let Some(c) = cmd {
        let _ = tx.send(c);
    }
    if close_after {
        ShowWindow(hwnd, SW_HIDE);
    } else {
        InvalidateRect(hwnd, std::ptr::null(), 0);
    }
}

unsafe extern "system" fn flyout_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => 1,
        WM_PAINT => {
            paint_flyout(hwnd);
            0
        }
        WM_MOUSEMOVE => {
            let x = (lparam as u32 & 0xFFFF) as i16 as f32;
            let y = ((lparam as u32 >> 16) & 0xFFFF) as i16 as f32;
            if let Some(shared) = TRAY_STATE.get() {
                let mut need_repaint = false;
                let mut need_track = false;
                if let Ok(mut st) = shared.lock() {
                    if !st.tracking_mouse {
                        st.tracking_mouse = true;
                        need_track = true;
                    }
                    let lx = x / st.scale.max(1.0);
                    let ly = y / st.scale.max(1.0);
                    let next = st
                        .hit_rects
                        .iter()
                        .find(|r| r.contains(lx, ly))
                        .map(|r| r.target);
                    if st.hovered != next {
                        st.hovered = next;
                        need_repaint = true;
                    }
                }
                if need_track {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut tme);
                }
                if need_repaint {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_MOUSELEAVE => {
            if let Some(shared) = TRAY_STATE.get() {
                let mut need_repaint = false;
                if let Ok(mut st) = shared.lock() {
                    st.tracking_mouse = false;
                    if st.hovered.is_some() {
                        st.hovered = None;
                        need_repaint = true;
                    }
                }
                if need_repaint {
                    InvalidateRect(hwnd, std::ptr::null(), 0);
                }
            }
            0
        }
        WM_SETCURSOR => {
            let is_hov = TRAY_STATE
                .get()
                .and_then(|s| s.lock().ok())
                .map(|st| st.hovered.is_some())
                .unwrap_or(false);
            let cur = LoadCursorW(std::ptr::null_mut(), if is_hov { IDC_HAND } else { IDC_ARROW });
            SetCursor(cur);
            1
        }
        WM_LBUTTONUP => {
            let x = (lparam as u32 & 0xFFFF) as i16 as f32;
            let y = ((lparam as u32 >> 16) & 0xFFFF) as i16 as f32;
            handle_flyout_click(hwnd, x, y);
            0
        }
        WM_KEYDOWN => {
            if wparam as u16 == VK_ESCAPE {
                ShowWindow(hwnd, SW_HIDE);
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                ShowWindow(hwnd, SW_HIDE);
            }
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// =============================================================================
// SYSTEM TRAY ICON & MESSAGE LOOP
// =============================================================================

unsafe fn create_hicon_from_bgra(bgra: &[u8], size: i32) -> HICON {
    let screen_dc = GetDC(std::ptr::null_mut());
    let bmi = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        },
        bmiColors: [std::mem::zeroed(); 1],
    };
    let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
    let color_bmp: HBITMAP = CreateDIBSection(
        screen_dc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits,
        std::ptr::null_mut(),
        0,
    );
    if !bits.is_null() {
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());
    }
    let mask_bmp: HBITMAP = CreateBitmap(size, size, 1, 1, std::ptr::null());
    let ii = ICONINFO {
        fIcon: 1,
        xHotspot: 0,
        yHotspot: 0,
        hbmMask: mask_bmp,
        hbmColor: color_bmp,
    };
    let hicon = CreateIconIndirect(&ii);
    DeleteObject(color_bmp as *mut _);
    DeleteObject(mask_bmp as *mut _);
    ReleaseDC(std::ptr::null_mut(), screen_dc);
    hicon
}

unsafe fn update_notify_icon(hwnd: HWND, add: bool) {
    let Some(shared) = TRAY_STATE.get() else {
        return;
    };
    let flyout_hwnd = {
        let Ok(mut st) = shared.lock() else {
            return;
        };
        let bgra = make_tray_bgra(
            &st.snap.current_style,
            st.snap.enabled,
            !st.snap.sounds,
            32,
        );
        let new_icon = create_hicon_from_bgra(&bgra, 32);
        if !st.hicon.is_null() {
            DestroyIcon(st.hicon);
        }
        st.hicon = new_icon;

        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = st.hicon;

        let state_txt = if st.snap.enabled {
            &st.snap.label_state_on
        } else {
            &st.snap.label_state_off
        };
        let tip = format!("Cat Cursor — {} ({})", st.snap.current_name, state_txt);
        for (i, ch) in tip.encode_utf16().take(127).enumerate() {
            nid.szTip[i] = ch;
        }

        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_MODIFY }, &nid);
        st.quick_styles = compute_quick_styles(&st.snap);
        st.flyout_hwnd
    };

    if !flyout_hwnd.is_null() && IsWindowVisible(flyout_hwnd) != 0 {
        InvalidateRect(flyout_hwnd, std::ptr::null(), 0);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY_CALLBACK => {
            let event = (lparam as u32) & 0xFFFF;
            match event {
                WM_LBUTTONUP => {
                    if let Some(shared) = TRAY_STATE.get() {
                        if let Ok(st) = shared.lock() {
                            let _ = st.tx.send(TrayCommand::ToggleStudio);
                        }
                    }
                }
                WM_MBUTTONUP => {
                    if let Some(shared) = TRAY_STATE.get() {
                        if let Ok(st) = shared.lock() {
                            let _ = st.tx.send(TrayCommand::ToggleEnabled);
                        }
                    }
                }
                WM_RBUTTONUP => {
                    show_or_toggle_flyout(hwnd);
                }
                _ => {}
            }
            0
        }
        WM_TRAY_REFRESH => {
            update_notify_icon(hwnd, false);
            0
        }
        WM_TRAY_QUIT => {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
            if let Some(shared) = TRAY_STATE.get() {
                if let Ok(mut st) = shared.lock() {
                    if !st.flyout_hwnd.is_null() {
                        DestroyWindow(st.flyout_hwnd);
                        st.flyout_hwnd = std::ptr::null_mut();
                    }
                }
            }
            DestroyWindow(hwnd);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub struct TrayController {
    hwnd_raw: Arc<Mutex<usize>>,
}

impl TrayController {
    pub fn spawn(snap: TraySnapshot, tx: Sender<TrayCommand>) -> Self {
        let quick = compute_quick_styles(&snap);
        let _ = TRAY_STATE.set(Arc::new(Mutex::new(SharedTray {
            snap,
            tx,
            hicon: std::ptr::null_mut(),
            flyout_hwnd: std::ptr::null_mut(),
            hovered: None,
            tracking_mouse: false,
            scale: 1.0,
            quick_styles: quick,
            hit_rects: build_hit_rects(),
        })));
        let hwnd_raw = Arc::new(Mutex::new(0usize));
        let hwnd_out = hwnd_raw.clone();

        std::thread::Builder::new()
            .name("cat-win-tray".into())
            .spawn(move || unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());

                // Hidden tray message window
                let cls = wide("CatCursorWinTray");
                let wc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(tray_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinst,
                    hIcon: std::ptr::null_mut(),
                    hCursor: std::ptr::null_mut(),
                    hbrBackground: std::ptr::null_mut(),
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: cls.as_ptr(),
                };
                RegisterClassW(&wc);
                let hwnd = CreateWindowExW(
                    0,
                    cls.as_ptr(),
                    cls.as_ptr(),
                    0,
                    0,
                    0,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                );
                if hwnd.is_null() {
                    return;
                }

                // Modern Bento Flyout popup window
                let fcls = wide("CatCursorTrayFlyout");
                let fwc = WNDCLASSW {
                    style: 0,
                    lpfnWndProc: Some(flyout_wnd_proc),
                    cbClsExtra: 0,
                    cbWndExtra: 0,
                    hInstance: hinst,
                    hIcon: std::ptr::null_mut(),
                    hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                    hbrBackground: std::ptr::null_mut(),
                    lpszMenuName: std::ptr::null(),
                    lpszClassName: fcls.as_ptr(),
                };
                RegisterClassW(&fwc);
                let flyout = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                    fcls.as_ptr(),
                    fcls.as_ptr(),
                    WS_POPUP,
                    0,
                    0,
                    FLYOUT_W as i32,
                    FLYOUT_H as i32,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    hinst,
                    std::ptr::null(),
                );
                if !flyout.is_null() {
                    apply_flyout_dwm_style(flyout);
                    if let Some(shared) = TRAY_STATE.get() {
                        if let Ok(mut st) = shared.lock() {
                            st.flyout_hwnd = flyout;
                        }
                    }
                }

                if let Ok(mut g) = hwnd_out.lock() {
                    *g = hwnd as usize;
                }
                update_notify_icon(hwnd, true);

                let mut msg: MSG = std::mem::zeroed();
                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            })
            .ok();

        Self { hwnd_raw }
    }

    pub fn update(&self, snap: TraySnapshot) {
        if let Some(shared) = TRAY_STATE.get() {
            if let Ok(mut st) = shared.lock() {
                st.snap = snap;
            }
        }
        if let Ok(raw) = self.hwnd_raw.lock() {
            if *raw != 0 {
                unsafe {
                    PostMessageW(*raw as HWND, WM_TRAY_REFRESH, 0, 0);
                }
            }
        }
    }
}

impl Drop for TrayController {
    fn drop(&mut self) {
        if let Ok(raw) = self.hwnd_raw.lock() {
            if *raw != 0 {
                unsafe {
                    PostMessageW(*raw as HWND, WM_TRAY_QUIT, 0, 0);
                }
            }
        }
    }
}
