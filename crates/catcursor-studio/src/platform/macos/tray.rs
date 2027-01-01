#![allow(unexpected_cfgs)]
//! Native macOS Menu Bar Bento Flyout matching the Windows tray flyout (`platform/windows/tray.rs`).
//!
//! Anchors a crisp `284 × 346` pt rounded Warm Charcoal panel directly beneath the top Menu Bar
//! `NSStatusItem` with:
//! - Header power card (companion avatar, name, On/Off status, pill switch)
//! - 5-slot Quick Switch companion strip + `Surprise` action
//! - 3-segment System Pointer selector (`Smart` | `Hide` | `Keep`)
//! - Yarn ball & Sound effects rows with pill switch
//! - Footer `Customize…` / `Close` & `Quit` buttons

use super::dispatch_main_async;
use crate::avatar::make_avatar_rgba;
use crate::platform::{TrayCommand, TraySnapshot};
use crate::theme::Theme;
use catcursor_core::style::Style;
use cocoa::foundation::{NSPoint, NSRect, NSSize};
use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel};
use objc::{class, msg_send, sel, sel_impl};
use std::ffi::{c_void, CString};
use std::sync::mpsc::Sender;
use std::sync::{Mutex, Once, OnceLock};
use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

const FLYOUT_W: f64 = 284.0;
const FLYOUT_H: f64 = 346.0;
const RENDER_SCALE: u32 = 2;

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

struct TrayGlobal {
    cmd_tx: Sender<TrayCommand>,
    snap: TraySnapshot,
    quick_styles: Vec<Style>,
    hit_rects: Vec<HitRect>,
    hovered: Option<HitTarget>,
    status_item: usize,
    target: usize,
    panel: usize,
    flyout_view: usize,
    outside_monitor: usize,
}

static TRAY_STATE: OnceLock<Mutex<Option<TrayGlobal>>> = OnceLock::new();
static BUILTIN_STYLES: OnceLock<Vec<Style>> = OnceLock::new();
static CLASSES_ONCE: Once = Once::new();

fn tray_state() -> &'static Mutex<Option<TrayGlobal>> {
    TRAY_STATE.get_or_init(|| Mutex::new(None))
}

fn builtin_styles() -> &'static [Style] {
    BUILTIN_STYLES.get_or_init(Style::builtins).as_slice()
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
    if !preferred.iter().any(|id| *id == snap.current_style.id) {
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
    rects.push(HitRect { x: 12.0, y: 12.0, w: 260.0, h: 54.0, target: HitTarget::HeaderPower });
    rects.push(HitRect { x: 204.0, y: 74.0, w: 68.0, h: 18.0, target: HitTarget::Surprise });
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
    rects.push(HitRect { x: 12.0, y: 215.0, w: 260.0, h: 34.0, target: HitTarget::Yarn });
    rects.push(HitRect { x: 12.0, y: 251.0, w: 260.0, h: 34.0, target: HitTarget::Sounds });
    rects.push(HitRect { x: 12.0, y: 302.0, w: 172.0, h: 32.0, target: HitTarget::Studio });
    rects.push(HitRect { x: 190.0, y: 302.0, w: 82.0, h: 32.0, target: HitTarget::Quit });
    rects
}

fn rgba_to_color(c: gpui::Rgba) -> Color {
    Color::from_rgba(c.r, c.g, c.b, c.a).unwrap_or(Color::BLACK)
}

fn ns_color(c: gpui::Rgba) -> *mut Object {
    unsafe {
        msg_send![
            class!(NSColor),
            colorWithSRGBRed: c.r as f64
            green: c.g as f64
            blue: c.b as f64
            alpha: c.a as f64
        ]
    }
}

fn round_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w * 0.5).min(h * 0.5).max(0.0);
    if r <= 0.01 {
        let mut pb = PathBuilder::new();
        pb.push_rect(tiny_skia::Rect::from_xywh(x, y, w, h)?);
        return pb.finish();
    }
    let k = 0.552_284_8 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn fill_round_rect(
    pm: &mut Pixmap,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    fill: gpui::Rgba,
    stroke: Option<(gpui::Rgba, f32)>,
) {
    let Some(path) = round_rect_path(x, y, w, h, r) else {
        return;
    };
    let mut paint = Paint::default();
    paint.anti_alias = true;
    paint.set_color(rgba_to_color(fill));
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    if let Some((sc, sw)) = stroke {
        paint.set_color(rgba_to_color(sc));
        let st = Stroke {
            width: sw,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        pm.stroke_path(&path, &paint, &st, Transform::identity(), None);
    }
}

fn blit_avatar(pm: &mut Pixmap, style: &Style, size_px: usize, dimmed: bool, dst_x: i32, dst_y: i32) {
    let rgba = make_avatar_rgba(style, size_px, dimmed);
    let pw = pm.width() as i32;
    let ph = pm.height() as i32;
    let data = pm.data_mut();
    for sy in 0..size_px as i32 {
        let dy = dst_y + sy;
        if dy < 0 || dy >= ph {
            continue;
        }
        for sx in 0..size_px as i32 {
            let dx = dst_x + sx;
            if dx < 0 || dx >= pw {
                continue;
            }
            let si = (sy as usize * size_px + sx as usize) * 4;
            let sa = rgba[si + 3] as f32 / 255.0;
            if sa <= 0.002 {
                continue;
            }
            let di = (dy as usize * pw as usize + dx as usize) * 4;
            let inv = 1.0 - sa;
            for c in 0..3 {
                let src = rgba[si + c] as f32 * sa;
                let dst = data[di + c] as f32 * inv;
                data[di + c] = (src + dst).round().clamp(0.0, 255.0) as u8;
            }
            let da = data[di + 3] as f32 * inv + sa * 255.0;
            data[di + 3] = da.round().clamp(0.0, 255.0) as u8;
        }
    }
}



unsafe fn nsstring(s: &str) -> *mut Object {
    let c = CString::new(s).unwrap_or_else(|_| CString::new("").unwrap());
    unsafe { msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()] }
}

unsafe fn draw_text(
    text: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    size: f64,
    weight: f64,
    color: gpui::Rgba,
    align: usize, // 0=left, 1=right, 2=center
) {
    unsafe {
        let font: *mut Object = msg_send![class!(NSFont), systemFontOfSize: size weight: weight];
        let pstyle: *mut Object = msg_send![class!(NSMutableParagraphStyle), new];
        let _: () = msg_send![pstyle, setAlignment: align];
        // NSLineBreakByTruncatingTail = 4
        let _: () = msg_send![pstyle, setLineBreakMode: 4usize];

        let dict: *mut Object = msg_send![class!(NSMutableDictionary), dictionary];
        let _: () = msg_send![dict, setObject: font forKey: nsstring("NSFont")];
        let _: () = msg_send![dict, setObject: ns_color(color) forKey: nsstring("NSColor")];
        let _: () = msg_send![dict, setObject: pstyle forKey: nsstring("NSParagraphStyleAttributeName")];
        let _: () = msg_send![pstyle, release];

        let astr: *mut Object = msg_send![class!(NSAttributedString), alloc];
        let astr: *mut Object = msg_send![astr, initWithString: nsstring(text) attributes: dict];
        let rect = NSRect::new(NSPoint::new(x, y), NSSize::new(w, h));
        let _: () = msg_send![astr, drawInRect: rect];
        let _: () = msg_send![astr, release];
    }
}

unsafe fn make_tray_nsimage(snap: &TraySnapshot) -> *mut Object {
    let size: usize = 36;
    let mut rgba = make_avatar_rgba(&snap.current_style, size, !snap.enabled);
    unsafe {
        let rep: *mut Object = msg_send![class!(NSBitmapImageRep), alloc];
        let rep: *mut Object = msg_send![
            rep,
            initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>()
            pixelsWide: size as isize
            pixelsHigh: size as isize
            bitsPerSample: 8isize
            samplesPerPixel: 4isize
            hasAlpha: true
            isPlanar: false
            colorSpaceName: nsstring("NSDeviceRGBColorSpace")
            bytesPerRow: (size * 4) as isize
            bitsPerPixel: 32isize
        ];
        if rep.is_null() {
            return std::ptr::null_mut();
        }
        let dst: *mut u8 = msg_send![rep, bitmapData];
        if !dst.is_null() {
            for px in rgba.chunks_exact_mut(4) {
                let a = px[3] as f32 / 255.0;
                px[0] = (px[0] as f32 * a).round().clamp(0.0, 255.0) as u8;
                px[1] = (px[1] as f32 * a).round().clamp(0.0, 255.0) as u8;
                px[2] = (px[2] as f32 * a).round().clamp(0.0, 255.0) as u8;
            }
            std::ptr::copy_nonoverlapping(rgba.as_ptr(), dst, rgba.len());
        }
        let img: *mut Object = msg_send![class!(NSImage), alloc];
        let img: *mut Object = msg_send![img, initWithSize: NSSize::new(18.0, 18.0)];
        let _: () = msg_send![img, addRepresentation: rep];
        let _: () = msg_send![rep, release];
        let img: *mut Object = msg_send![img, autorelease];
        img
    }
}

fn hide_flyout() {
    let panel_ptr = tray_state()
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|s| s.panel))
        .unwrap_or(0);
    if panel_ptr != 0 {
        unsafe {
            let _: () = msg_send![panel_ptr as *mut Object, orderOut: std::ptr::null_mut::<Object>()];
        }
    }
}

fn toggle_flyout_on_main() {
    let (status_item, panel_ptr, view_ptr) = {
        let Ok(guard) = tray_state().lock() else { return };
        let Some(ref g) = *guard else { return };
        (g.status_item, g.panel, g.flyout_view)
    };
    if status_item == 0 || panel_ptr == 0 {
        return;
    }
    let panel = panel_ptr as *mut Object;
    unsafe {
        let is_vis: bool = msg_send![panel, isVisible];
        if is_vis {
            let _: () = msg_send![panel, orderOut: std::ptr::null_mut::<Object>()];
            return;
        }
        let button: *mut Object = msg_send![status_item as *mut Object, button];
        if button.is_null() {
            return;
        }
        let btn_win: *mut Object = msg_send![button, window];
        let btn_bounds: NSRect = msg_send![button, bounds];
        let in_win: NSRect = msg_send![button, convertRect: btn_bounds toView: std::ptr::null_mut::<Object>()];
        let screen_rect: NSRect = msg_send![btn_win, convertRectToScreen: in_win];

        let screens: *mut Object = msg_send![class!(NSScreen), screens];
        let mut x = screen_rect.origin.x + screen_rect.size.width * 0.5 - FLYOUT_W * 0.5;
        let mut y = screen_rect.origin.y - FLYOUT_H - 6.0;
        if !screens.is_null() {
            let count: usize = msg_send![screens, count];
            for i in 0..count {
                let s: *mut Object = msg_send![screens, objectAtIndex: i];
                let vf: NSRect = msg_send![s, visibleFrame];
                if screen_rect.origin.x >= vf.origin.x
                    && screen_rect.origin.x <= vf.origin.x + vf.size.width
                {
                    x = x.clamp(vf.origin.x + 8.0, vf.origin.x + vf.size.width - FLYOUT_W - 8.0);
                    y = y.max(vf.origin.y + 8.0);
                    break;
                }
            }
        }
        let frame = NSRect::new(NSPoint::new(x, y), NSSize::new(FLYOUT_W, FLYOUT_H));
        let _: () = msg_send![panel, setFrame: frame display: false];
        if view_ptr != 0 {
            let _: () = msg_send![view_ptr as *mut Object, setNeedsDisplay: true];
        }
        let _: () = msg_send![panel, makeKeyAndOrderFront: std::ptr::null_mut::<Object>()];
        let app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        let _: () = msg_send![app, activateIgnoringOtherApps: true];
    }
}

fn ensure_classes() {
    CLASSES_ONCE.call_once(|| {
        // 1. Target action class for NSStatusBarButton
        extern "C" fn on_toggle(_this: &Object, _cmd: Sel, _sender: *mut Object) {
            toggle_flyout_on_main();
        }
        let mut target_decl = ClassDecl::new("CatCursorTrayTarget", class!(NSObject))
            .expect("register CatCursorTrayTarget");
        unsafe {
            target_decl.add_method(
                sel!(toggleFlyout:),
                on_toggle as extern "C" fn(&Object, Sel, *mut Object),
            );
        }
        target_decl.register();

        // 2. Non-activating borderless rounded panel for the Bento flyout
        extern "C" fn can_become_key(_this: &Object, _cmd: Sel) -> bool {
            true
        }
        let mut panel_decl = ClassDecl::new("CatCursorTrayPanel", class!(NSPanel))
            .expect("register CatCursorTrayPanel");
        unsafe {
            panel_decl.add_method(
                sel!(canBecomeKeyWindow),
                can_become_key as extern "C" fn(&Object, Sel) -> bool,
            );
        }
        panel_decl.register();

        // 3. Flipped NSView rendering the Bento flyout at 2x Retina
        extern "C" fn is_flipped(_this: &Object, _cmd: Sel) -> bool {
            true
        }
        extern "C" fn accepts_first_mouse(_this: &Object, _cmd: Sel, _ev: *mut Object) -> bool {
            true
        }
        extern "C" fn update_tracking(this: &Object, _cmd: Sel) {
            unsafe {
                let areas: *mut Object = msg_send![this, trackingAreas];
                let count: usize = msg_send![areas, count];
                for i in 0..count {
                    let a: *mut Object = msg_send![areas, objectAtIndex: i];
                    let _: () = msg_send![this, removeTrackingArea: a];
                }
                let bounds: NSRect = msg_send![this, bounds];
                // MouseEnteredAndExited (1) | MouseMoved (2) | ActiveAlways (128) | InVisibleRect (512)
                let opts: usize = 1 | 2 | 128 | 512;
                let ta: *mut Object = msg_send![class!(NSTrackingArea), alloc];
                let ta: *mut Object = msg_send![ta, initWithRect: bounds options: opts owner: this userInfo: std::ptr::null_mut::<Object>()];
                let _: () = msg_send![this, addTrackingArea: ta];
                let _: () = msg_send![ta, release];
            }
        }
        extern "C" fn on_mouse_moved(this: &Object, _cmd: Sel, ev: *mut Object) {
            if ev.is_null() {
                return;
            }
            let pt_win: NSPoint = unsafe { msg_send![ev, locationInWindow] };
            let pt: NSPoint = unsafe { msg_send![this, convertPoint: pt_win fromView: std::ptr::null_mut::<Object>()] };
            let changed = {
                let Ok(mut guard) = tray_state().lock() else { return };
                let Some(ref mut g) = *guard else { return };
                let hit = g
                    .hit_rects
                    .iter()
                    .find(|r| r.contains(pt.x as f32, pt.y as f32))
                    .map(|r| r.target);
                if hit != g.hovered {
                    g.hovered = hit;
                    true
                } else {
                    false
                }
            };
            if changed {
                unsafe {
                    let _: () = msg_send![this, setNeedsDisplay: true];
                }
            }
        }
        extern "C" fn on_mouse_exited(this: &Object, _cmd: Sel, _ev: *mut Object) {
            let changed = {
                let Ok(mut guard) = tray_state().lock() else { return };
                let Some(ref mut g) = *guard else { return };
                if g.hovered.is_some() {
                    g.hovered = None;
                    true
                } else {
                    false
                }
            };
            if changed {
                unsafe {
                    let _: () = msg_send![this, setNeedsDisplay: true];
                }
            }
        }
        extern "C" fn on_mouse_up(this: &Object, _cmd: Sel, ev: *mut Object) {
            if ev.is_null() {
                return;
            }
            let pt_win: NSPoint = unsafe { msg_send![ev, locationInWindow] };
            let pt: NSPoint = unsafe { msg_send![this, convertPoint: pt_win fromView: std::ptr::null_mut::<Object>()] };
            let (tx, cmd, close_after) = {
                let Ok(guard) = tray_state().lock() else { return };
                let Some(ref g) = *guard else { return };
                let Some(r) = g.hit_rects.iter().find(|r| r.contains(pt.x as f32, pt.y as f32)) else {
                    return;
                };
                match r.target {
                    HitTarget::HeaderPower => (g.cmd_tx.clone(), TrayCommand::ToggleEnabled, false),
                    HitTarget::Surprise => (g.cmd_tx.clone(), TrayCommand::SurpriseMe, false),
                    HitTarget::QuickStyle(i) => {
                        let Some(st) = g.quick_styles.get(i) else { return };
                        (g.cmd_tx.clone(), TrayCommand::SelectStyle(st.id.clone()), false)
                    }
                    HitTarget::PointerMode(m) => {
                        (g.cmd_tx.clone(), TrayCommand::SetHidePointerMode(m), false)
                    }
                    HitTarget::Yarn => (g.cmd_tx.clone(), TrayCommand::ToggleYarn, true),
                    HitTarget::Sounds => (g.cmd_tx.clone(), TrayCommand::ToggleSounds, false),
                    HitTarget::Studio => (g.cmd_tx.clone(), TrayCommand::ToggleStudio, true),
                    HitTarget::Quit => (g.cmd_tx.clone(), TrayCommand::Quit, true),
                }
            };
            let _ = tx.send(cmd);
            if close_after {
                hide_flyout();
            }
        }
        extern "C" fn draw_rect(_this: &Object, _cmd: Sel, _dirty: NSRect) {
            let (snap, quick, hovered) = {
                let Ok(guard) = tray_state().lock() else { return };
                let Some(ref g) = *guard else { return };
                (g.snap.clone(), g.quick_styles.clone(), g.hovered)
            };

            let t = Theme::for_style(true, true, &snap.current_style);
            let bg_canvas = t.bg_canvas;
            let bg_card = t.bg_chrome;
            let bg_ctrl = t.bg_control;
            let bg_hover = t.bg_hover;
            let border = t.border_hairline;
            let border_strong = t.border_strong;
            let text_1 = t.text_primary;
            let text_2 = t.text_secondary;
            let text_3 = t.text_muted;
            let accent = t.accent;
            let danger = t.danger;

            let s = RENDER_SCALE as f32;
            let pw = (FLYOUT_W as u32) * RENDER_SCALE;
            let ph = (FLYOUT_H as u32) * RENDER_SCALE;
            let Some(mut pm) = Pixmap::new(pw, ph) else { return };

            // Draw scaled 2x shapes cleanly
            {
                let bg_fill = |pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, r: f32, fill: gpui::Rgba, stroke: Option<(gpui::Rgba, f32)>| {
                    fill_round_rect(pm, x * s, y * s, w * s, h * s, r * s, fill, stroke.map(|(c, sw)| (c, sw * s)));
                };
                let draw_sw = |pm: &mut Pixmap, x: f32, y: f32, on: bool| {
                    let (fill, border) = if on { (accent, accent) } else { (bg_hover, border_strong) };
                    bg_fill(pm, x, y, 32.0, 18.0, 9.0, fill, Some((border, 1.0)));
                    let kx = if on { x + 16.0 } else { x + 2.0 };
                    bg_fill(pm, kx, y + 2.0, 14.0, 14.0, 7.0, gpui::rgb(0xFFFFFF), None);
                };

                bg_fill(&mut pm, 0.0, 0.0, FLYOUT_W as f32, FLYOUT_H as f32, 12.0, bg_canvas, Some((border_strong, 1.0)));

                let hdr_hov = hovered == Some(HitTarget::HeaderPower);
                bg_fill(&mut pm, 12.0, 12.0, 260.0, 54.0, 8.0, if hdr_hov { bg_hover } else { bg_card }, Some((if hdr_hov { border_strong } else { border }, 1.0)));
                blit_avatar(&mut pm, &snap.current_style, (36.0 * s) as usize, !snap.enabled, (22.0 * s) as i32, (21.0 * s) as i32);
                draw_sw(&mut pm, 228.0, 30.0, snap.enabled);

                if hovered == Some(HitTarget::Surprise) {
                    bg_fill(&mut pm, 204.0, 74.0, 68.0, 18.0, 4.0, bg_hover, None);
                }

                let tile_w = 47.2;
                let tile_gap = 6.0;
                let q_px = (30.0 * s) as usize;
                for (i, st) in quick.iter().enumerate() {
                    let tx = 12.0 + i as f32 * (tile_w + tile_gap);
                    let active = st.id == snap.current_style.id;
                    let hov = hovered == Some(HitTarget::QuickStyle(i));
                    let fill = if active { bg_hover } else if hov { bg_ctrl } else { bg_card };
                    bg_fill(&mut pm, tx, 97.0, tile_w, 44.0, 6.0, fill, Some((if active || hov { border_strong } else { border }, 1.0)));
                    blit_avatar(&mut pm, st, q_px, false, ((tx + (tile_w - 30.0) * 0.5) * s) as i32, (104.0 * s) as i32);
                    if active {
                        bg_fill(&mut pm, tx + 8.0, 138.4, tile_w - 16.0, 2.6, 1.3, accent, None);
                    }
                }

                bg_fill(&mut pm, 12.0, 171.0, 260.0, 34.0, 7.0, bg_card, Some((border, 1.0)));
                let seg_w = 82.0;
                let seg_gap = 4.0;
                for (i, mode) in [1i32, 2, 0].into_iter().enumerate() {
                    let sx = 15.0 + i as f32 * (seg_w + seg_gap);
                    let active = snap.hide_pointer_mode == mode;
                    let hov = hovered == Some(HitTarget::PointerMode(mode));
                    if active {
                        bg_fill(&mut pm, sx, 174.0, seg_w, 28.0, 5.0, bg_hover, None);
                        bg_fill(&mut pm, sx + 10.0, 199.8, seg_w - 20.0, 2.2, 1.1, accent, None);
                    } else if hov {
                        bg_fill(&mut pm, sx, 174.0, seg_w, 28.0, 5.0, bg_ctrl, None);
                    }
                }

                let yarn_hov = hovered == Some(HitTarget::Yarn);
                if yarn_hov {
                    bg_fill(&mut pm, 12.0, 215.0, 260.0, 34.0, 6.0, bg_hover, Some((border, 1.0)));
                }
                let snd_hov = hovered == Some(HitTarget::Sounds);
                if snd_hov {
                    bg_fill(&mut pm, 12.0, 251.0, 260.0, 34.0, 6.0, bg_hover, Some((border, 1.0)));
                }
                draw_sw(&mut pm, 228.0, 259.0, snap.sounds);

                // Vector icons drawn with scaled stroke
                let mut paint = Paint::default();
                paint.anti_alias = true;
                let st = Stroke { width: 1.4 * s, line_cap: LineCap::Round, ..Default::default() };
                paint.set_color(rgba_to_color(if yarn_hov { text_1 } else { text_2 }));
                if let Some(c) = PathBuilder::from_circle(27.0 * s, 232.0 * s, 6.2 * s) {
                    pm.stroke_path(&c, &paint, &st, Transform::identity(), None);
                }
                let mut ypb = PathBuilder::new();
                ypb.move_to(22.6 * s, 230.0 * s);
                ypb.quad_to(27.0 * s, 234.0 * s, 31.4 * s, 230.0 * s);
                ypb.move_to(23.4 * s, 235.2 * s);
                ypb.quad_to(27.0 * s, 230.5 * s, 31.8 * s, 234.0 * s);
                if let Some(p) = ypb.finish() {
                    pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
                }
                paint.set_color(rgba_to_color(if snd_hov { text_1 } else { text_2 }));
                let mut spb = PathBuilder::new();
                spb.move_to(21.5 * s, 265.8 * s);
                spb.line_to(24.2 * s, 265.8 * s);
                spb.line_to(27.8 * s, 262.8 * s);
                spb.line_to(27.8 * s, 273.2 * s);
                spb.line_to(24.2 * s, 270.2 * s);
                spb.line_to(21.5 * s, 270.2 * s);
                spb.close();
                if let Some(p) = spb.finish() {
                    pm.fill_path(&p, &paint, FillRule::Winding, Transform::identity(), None);
                }
                let mut sap = PathBuilder::new();
                sap.move_to(30.2 * s, 265.0 * s);
                sap.quad_to(32.5 * s, 268.0 * s, 30.2 * s, 271.0 * s);
                if let Some(p) = sap.finish() {
                    pm.stroke_path(&p, &paint, &st, Transform::identity(), None);
                }

                bg_fill(&mut pm, 12.0, 293.0, 260.0, 1.0, 0.0, border, None);

                let stu_hov = hovered == Some(HitTarget::Studio);
                bg_fill(&mut pm, 12.0, 302.0, 172.0, 32.0, 6.0, if stu_hov { bg_hover } else { bg_ctrl }, Some((if stu_hov { border_strong } else { border }, 1.0)));
                let quit_hov = hovered == Some(HitTarget::Quit);
                bg_fill(&mut pm, 190.0, 302.0, 82.0, 32.0, 6.0, if quit_hov { bg_hover } else { bg_ctrl }, Some((if quit_hov { danger } else { border }, 1.0)));
            }

            // Blit pixmap into NSView via NSBitmapImageRep
            unsafe {
                let rep: *mut Object = msg_send![class!(NSBitmapImageRep), alloc];
                let rep: *mut Object = msg_send![
                    rep,
                    initWithBitmapDataPlanes: std::ptr::null_mut::<*mut u8>()
                    pixelsWide: pw as isize
                    pixelsHigh: ph as isize
                    bitsPerSample: 8isize
                    samplesPerPixel: 4isize
                    hasAlpha: true
                    isPlanar: false
                    colorSpaceName: nsstring("NSDeviceRGBColorSpace")
                    bytesPerRow: (pw * 4) as isize
                    bitsPerPixel: 32isize
                ];
                if !rep.is_null() {
                    let dst: *mut u8 = msg_send![rep, bitmapData];
                    if !dst.is_null() {
                        std::ptr::copy_nonoverlapping(pm.data().as_ptr(), dst, pm.data().len());
                    }
                    let img: *mut Object = msg_send![class!(NSImage), alloc];
                    let img: *mut Object = msg_send![img, initWithSize: NSSize::new(FLYOUT_W, FLYOUT_H)];
                    let _: () = msg_send![img, addRepresentation: rep];
                    let _: () = msg_send![rep, release];
                    let dst_r = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(FLYOUT_W, FLYOUT_H));
                    let _: () = msg_send![img, drawInRect: dst_r];
                    let _: () = msg_send![img, release];
                }

                // Crisp native macOS SF Pro text
                // NSFontWeightSemibold = 0.3, Medium = 0.23, Regular = 0.0, Bold = 0.4
                draw_text(&snap.current_name, 68.0, 19.0, 152.0, 20.0, 13.5, 0.3, text_1, 0);
                let state_txt = if snap.enabled { &snap.label_state_on } else { &snap.label_state_off };
                draw_text(state_txt, 68.0, 38.0, 152.0, 16.0, 11.5, 0.0, text_3, 0);

                draw_text(&snap.label_style.to_uppercase(), 14.0, 76.0, 150.0, 16.0, 10.0, 0.3, text_3, 0);
                draw_text(
                    &snap.label_surprise,
                    204.0,
                    75.0,
                    66.0,
                    16.0,
                    11.0,
                    0.23,
                    if hovered == Some(HitTarget::Surprise) { accent } else { text_2 },
                    1,
                );

                draw_text(&snap.label_pointer.to_uppercase(), 14.0, 151.0, 200.0, 16.0, 10.0, 0.3, text_3, 0);
                let seg_labels = [
                    (1i32, short_label(&snap.label_ptr_smart, "Smart")),
                    (2i32, "Hide"),
                    (0i32, short_label(&snap.label_ptr_keep, "Keep")),
                ];
                let seg_w = 82.0f64;
                let seg_gap = 4.0f64;
                for (i, (mode, lbl)) in seg_labels.iter().enumerate() {
                    let sx = 15.0 + i as f64 * (seg_w + seg_gap);
                    let active = snap.hide_pointer_mode == *mode;
                    draw_text(
                        lbl,
                        sx,
                        180.0,
                        seg_w,
                        18.0,
                        11.5,
                        if active { 0.3 } else { 0.0 },
                        if active { text_1 } else { text_2 },
                        2,
                    );
                }

                draw_text(&snap.label_yarn, 44.0, 224.0, 180.0, 18.0, 12.5, 0.0, text_1, 0);
                draw_text(&snap.label_sounds, 44.0, 260.0, 180.0, 18.0, 12.5, 0.0, text_1, 0);

                let stu_lbl = if snap.window_open { &snap.label_hide_window } else { &snap.label_customize };
                draw_text(stu_lbl, 12.0, 310.0, 172.0, 18.0, 12.5, 0.23, text_1, 2);
                draw_text(
                    "Quit",
                    190.0,
                    310.0,
                    82.0,
                    18.0,
                    12.5,
                    0.23,
                    if hovered == Some(HitTarget::Quit) { danger } else { text_2 },
                    2,
                );
            }
        }

        let mut view_decl = ClassDecl::new("CatCursorFlyoutView", class!(NSView))
            .expect("register CatCursorFlyoutView");
        unsafe {
            view_decl.add_method(sel!(isFlipped), is_flipped as extern "C" fn(&Object, Sel) -> bool);
            view_decl.add_method(
                sel!(acceptsFirstMouse:),
                accepts_first_mouse as extern "C" fn(&Object, Sel, *mut Object) -> bool,
            );
            view_decl.add_method(
                sel!(updateTrackingAreas),
                update_tracking as extern "C" fn(&Object, Sel),
            );
            view_decl.add_method(
                sel!(mouseMoved:),
                on_mouse_moved as extern "C" fn(&Object, Sel, *mut Object),
            );
            view_decl.add_method(
                sel!(mouseExited:),
                on_mouse_exited as extern "C" fn(&Object, Sel, *mut Object),
            );
            view_decl.add_method(
                sel!(mouseUp:),
                on_mouse_up as extern "C" fn(&Object, Sel, *mut Object),
            );
            view_decl.add_method(
                sel!(drawRect:),
                draw_rect as extern "C" fn(&Object, Sel, NSRect),
            );
        }
        view_decl.register();
    });
}

fn short_label<'a>(full: &'a str, fallback: &'a str) -> &'a str {
    let first = full.split([' ', '(']).next().unwrap_or(fallback).trim();
    if first.is_empty() || first.len() > 10 {
        fallback
    } else {
        first
    }
}

fn apply_snapshot_on_main(snap: TraySnapshot) {
    ensure_classes();

    let (status_item, view_ptr) = {
        let Ok(mut guard) = tray_state().lock() else { return };
        let Some(ref mut g) = *guard else { return };
        g.quick_styles = compute_quick_styles(&snap);
        g.snap = snap.clone();

        if g.status_item == 0 {
            unsafe {
                let target_obj: *mut Object = msg_send![Class::get("CatCursorTrayTarget").unwrap(), new];
                let bar: *mut Object = msg_send![class!(NSStatusBar), systemStatusBar];
                let item: *mut Object = msg_send![bar, statusItemWithLength: -1.0f64];
                let _: *mut Object = msg_send![item, retain];
                let button: *mut Object = msg_send![item, button];
                if !button.is_null() {
                    let _: () = msg_send![button, setTarget: target_obj];
                    let _: () = msg_send![button, setAction: sel!(toggleFlyout:)];
                }

                // Create floating Bento panel
                let frame = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(FLYOUT_W, FLYOUT_H));
                let panel: *mut Object = msg_send![Class::get("CatCursorTrayPanel").unwrap(), alloc];
                let panel: *mut Object = msg_send![panel, initWithContentRect: frame styleMask: 0usize backing: 2usize defer: false];
                let clear: *mut Object = msg_send![class!(NSColor), clearColor];
                let _: () = msg_send![panel, setOpaque: false];
                let _: () = msg_send![panel, setBackgroundColor: clear];
                let _: () = msg_send![panel, setHasShadow: true];
                let _: () = msg_send![panel, setLevel: 101isize];
                // CanJoinAllSpaces (1) | FullScreenAuxiliary (256) — mutually exclusive with MoveToActiveSpace (2)
                let _: () = msg_send![panel, setCollectionBehavior: 1usize | 256];
                let _: () = msg_send![panel, setReleasedWhenClosed: false];

                let view: *mut Object = msg_send![Class::get("CatCursorFlyoutView").unwrap(), alloc];
                let view: *mut Object = msg_send![view, initWithFrame: NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(FLYOUT_W, FLYOUT_H))];
                let _: () = msg_send![view, setWantsLayer: true];
                let layer: *mut Object = msg_send![view, layer];
                if !layer.is_null() {
                    let _: () = msg_send![layer, setCornerRadius: 12.0f64];
                    let _: () = msg_send![layer, setMasksToBounds: true];
                }
                let _: () = msg_send![panel, setContentView: view];

                // Dismiss when clicking anywhere outside the flyout
                let mask: u64 = (1u64 << 1) | (1u64 << 3); // LeftMouseDown | RightMouseDown
                let dismiss_block = block2::RcBlock::new(move |_ev: *mut c_void| {
                    hide_flyout();
                });
                let mon: *mut Object = msg_send![
                    class!(NSEvent),
                    addGlobalMonitorForEventsMatchingMask: mask
                    handler: &*dismiss_block
                ];
                if !mon.is_null() {
                    let _: *mut Object = msg_send![mon, retain];
                }
                std::mem::forget(dismiss_block);

                let _: *mut Object = msg_send![panel, retain];
                let _: *mut Object = msg_send![view, retain];
                g.status_item = item as usize;
                g.target = target_obj as usize;
                g.panel = panel as usize;
                g.flyout_view = view as usize;
                g.outside_monitor = mon as usize;
            }
        }
        (g.status_item, g.flyout_view)
    };

    if status_item != 0 {
        unsafe {
            let button: *mut Object = msg_send![status_item as *mut Object, button];
            if !button.is_null() {
                let icon = make_tray_nsimage(&snap);
                if !icon.is_null() {
                    let _: () = msg_send![button, setImage: icon];
                }
                let tip = format!(
                    "Cat Cursor · {} ({})",
                    snap.current_name,
                    if snap.enabled { &snap.label_state_on } else { &snap.label_state_off }
                );
                let _: () = msg_send![button, setToolTip: nsstring(&tip)];
            }
        }
    }
    if view_ptr != 0 {
        unsafe {
            let _: () = msg_send![view_ptr as *mut Object, setNeedsDisplay: true];
        }
    }
}

pub fn remove_status_item() {
    let (item_ptr, target_ptr, panel_ptr, mon_ptr) = {
        let Ok(mut guard) = tray_state().lock() else { return };
        let Some(ref mut g) = *guard else { return };
        let res = (g.status_item, g.target, g.panel, g.outside_monitor);
        g.status_item = 0;
        g.target = 0;
        g.panel = 0;
        g.flyout_view = 0;
        g.outside_monitor = 0;
        res
    };
    if mon_ptr != 0 {
        unsafe {
            let _: () = msg_send![class!(NSEvent), removeMonitor: mon_ptr as *mut Object];
            let _: () = msg_send![mon_ptr as *mut Object, release];
        }
    }
    if panel_ptr != 0 {
        unsafe {
            let _: () = msg_send![panel_ptr as *mut Object, orderOut: std::ptr::null_mut::<Object>()];
            let _: () = msg_send![panel_ptr as *mut Object, release];
        }
    }
    if item_ptr != 0 {
        unsafe {
            let bar: *mut Object = msg_send![class!(NSStatusBar), systemStatusBar];
            let _: () = msg_send![bar, removeStatusItem: item_ptr as *mut Object];
            let _: () = msg_send![item_ptr as *mut Object, release];
        }
    }
    if target_ptr != 0 {
        unsafe {
            let _: () = msg_send![target_ptr as *mut Object, release];
        }
    }
}

pub struct TrayController;

impl TrayController {
    pub fn spawn(initial: TraySnapshot, tx: Sender<TrayCommand>) -> Self {
        let quick = compute_quick_styles(&initial);
        if let Ok(mut guard) = tray_state().lock() {
            *guard = Some(TrayGlobal {
                cmd_tx: tx,
                snap: initial.clone(),
                quick_styles: quick,
                hit_rects: build_hit_rects(),
                hovered: None,
                status_item: 0,
                target: 0,
                panel: 0,
                flyout_view: 0,
                outside_monitor: 0,
            });
        }
        dispatch_main_async(move || {
            apply_snapshot_on_main(initial);
        });
        Self
    }

    pub fn update(&self, snap: TraySnapshot) {
        dispatch_main_async(move || {
            apply_snapshot_on_main(snap);
        });
    }

    pub fn notify_update(&self, title: &str, body: &str) {
        let t = title.replace('\\', "\\\\").replace('"', "\\\"");
        let b = body.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!("display notification \"{b}\" with title \"{t}\"");
        std::thread::spawn(move || {
            let _ = std::process::Command::new("osascript")
                .arg("-e")
                .arg(&script)
                .status();
        });
    }
}
