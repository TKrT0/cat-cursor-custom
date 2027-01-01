#![allow(unexpected_cfgs)]
//! Native macOS transparent click-through Metal desktop overlay (`NSPanel` + `CAMetalLayer`).
//!
//! Renders the animated companion, superhero sparks, idle toys, throwable yarn ball,
//! 2D speech bubbles / hearts / stars / Zzz, picture stickers, and click pointer dot
//! directly on top of the desktop at up to 60 FPS (adaptive 15 FPS when asleep, 0 GPU when off).

use super::dispatch_main_async;
use crate::platform::fx_raster::LayerFx;
use crate::platform::{DesktopBackend, PlatformEvent};
use catcursor_core::engine::{CatConfig, CatEngine, CatMouseInput, EngineEvent, MonitorRect};
use catcursor_core::fx2d::{project_toy_screen, YARN_TEX_SIZE};
use core_graphics::display::{CGDisplayHideCursor, CGDisplayShowCursor, CGMainDisplayID};
use core_graphics::event::{CGEvent, CGEventType};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use core_graphics::geometry::{CGPoint, CGRect, CGSize};
use metal::foreign_types::{ForeignType, ForeignTypeRef};
use metal::*;
use objc::declare::ClassDecl;
use objc::runtime::{Class, Object, Sel};
use objc::{class, msg_send, sel, sel_impl};
use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant};

static PANEL_CLASS_ONCE: Once = Once::new();

fn ensure_overlay_panel_class() -> *const Class {
    PANEL_CLASS_ONCE.call_once(|| {
        extern "C" fn constrain_frame(
            _this: &Object,
            _cmd: Sel,
            frame_rect: cocoa::foundation::NSRect,
            _screen: *mut Object,
        ) -> cocoa::foundation::NSRect {
            // Never let AppKit clamp the overlay down below the Menu Bar (30pt offset).
            frame_rect
        }
        extern "C" fn cannot_become(_this: &Object, _cmd: Sel) -> bool {
            false
        }

        let superclass = class!(NSPanel);
        let mut decl = ClassDecl::new("CatCursorOverlayPanel", superclass)
            .expect("register CatCursorOverlayPanel class");
        unsafe {
            decl.add_method(
                sel!(constrainFrameRect:toScreen:),
                constrain_frame
                    as extern "C" fn(
                        &Object,
                        Sel,
                        cocoa::foundation::NSRect,
                        *mut Object,
                    ) -> cocoa::foundation::NSRect,
            );
            decl.add_method(
                sel!(canBecomeKeyWindow),
                cannot_become as extern "C" fn(&Object, Sel) -> bool,
            );
            decl.add_method(
                sel!(canBecomeMainWindow),
                cannot_become as extern "C" fn(&Object, Sel) -> bool,
            );
        }
        decl.register();
    });
    Class::get("CatCursorOverlayPanel").expect("CatCursorOverlayPanel registered")
}

#[repr(C)]
#[derive(Clone, Copy)]
struct MacMonitor {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
}

struct MacOverlayConfig {
    enabled: bool,
    style_json: String,
    style_dirty: bool,
    says_text: String,
    says_dirty: bool,
    size_percent: f64,
    opacity: f64,
    hide_pointer_mode: i32,
    show_dot: bool,
    hide_typing: bool,
    allow_sleep: bool,
    window_reactions: bool,
    toy_id: u32,
    red_look: bool,
    config_dirty: bool,
    pending_yarn_toggle: bool,
    pending_meow: Option<f64>,
    monitors: Vec<MacMonitor>,
}

impl Default for MacOverlayConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            style_json: String::new(),
            style_dirty: false,
            says_text: String::new(),
            says_dirty: false,
            size_percent: 72.0,
            opacity: 1.0,
            hide_pointer_mode: 1,
            show_dot: true,
            hide_typing: true,
            allow_sleep: true,
            window_reactions: true,
            toy_id: 2,
            red_look: true,
            config_dirty: true,
            pending_yarn_toggle: false,
            pending_meow: None,
            monitors: Vec::new(),
        }
    }
}

struct SharedHandles {
    panel_ptr: AtomicUsize,
    metal_layer_ptr: AtomicUsize,
    scroll_accum_milli: AtomicI32,
}

impl SharedHandles {
    fn new() -> Self {
        Self {
            panel_ptr: AtomicUsize::new(0),
            metal_layer_ptr: AtomicUsize::new(0),
            scroll_accum_milli: AtomicI32::new(0),
        }
    }
}

unsafe fn record_scroll_event(ev: *mut Object, accum: &AtomicI32) {
    if ev.is_null() {
        return;
    }
    let dy: f64 = unsafe { msg_send![ev, scrollingDeltaY] };
    let dx: f64 = unsafe { msg_send![ev, scrollingDeltaX] };
    let delta = if dy.abs() >= dx.abs() { dy } else { dx };
    if delta.abs() > 0.001 {
        let milli = (delta * 1000.0).round().clamp(-50_000.0, 50_000.0) as i32;
        if milli != 0 {
            accum.fetch_add(milli, Ordering::Relaxed);
        }
    }
}

/// Ensures `CGDisplayShowCursor` is ALWAYS balanced with `CGDisplayHideCursor`.
struct CursorHideGuard {
    hidden: bool,
}

impl CursorHideGuard {
    fn new() -> Self {
        Self { hidden: false }
    }

    fn set_hidden(&mut self, want_hidden: bool) {
        if want_hidden == self.hidden {
            return;
        }
        unsafe {
            let main = CGMainDisplayID();
            if want_hidden {
                let _ = CGDisplayHideCursor(main);
            } else {
                let _ = CGDisplayShowCursor(main);
            }
        }
        self.hidden = want_hidden;
    }
}

impl Drop for CursorHideGuard {
    fn drop(&mut self) {
        self.set_hidden(false);
    }
}

fn query_monitors_on_main() -> Vec<MacMonitor> {
    let mut out = Vec::new();
    unsafe {
        let screens: *mut Object = msg_send![class!(NSScreen), screens];
        if screens.is_null() {
            return out;
        }
        let count: usize = msg_send![screens, count];
        if count == 0 {
            return out;
        }
        let primary: *mut Object = msg_send![screens, objectAtIndex: 0usize];
        let pframe: CGRect = msg_send![primary, frame];
        let primary_h = pframe.size.height;

        for i in 0..count {
            let scr: *mut Object = msg_send![screens, objectAtIndex: i];
            let f: CGRect = msg_send![scr, frame];
            let scale: f64 = msg_send![scr, backingScaleFactor];
            // Convert Cocoa bottom-left Y-up -> CoreGraphics top-left Y-down
            let y_top = primary_h - (f.origin.y + f.size.height);
            out.push(MacMonitor {
                x: f.origin.x,
                y: y_top,
                w: f.size.width,
                h: f.size.height,
                scale: scale.clamp(1.0, 3.0),
            });
        }
    }
    out
}

fn create_overlay_panel_on_main(handles: Arc<SharedHandles>, cfg: Arc<Mutex<MacOverlayConfig>>) {
    let monitors = query_monitors_on_main();
    let first = monitors.first().copied().unwrap_or(MacMonitor {
        x: 0.0,
        y: 0.0,
        w: 1440.0,
        h: 900.0,
        scale: 2.0,
    });
    if let Ok(mut c) = cfg.lock() {
        if !monitors.is_empty() {
            c.monitors = monitors;
        }
    }

    unsafe {
        let panel_cls = ensure_overlay_panel_class();
        let panel: *mut Object = msg_send![panel_cls, alloc];
        // NSWindowStyleMaskBorderless (0) | NSWindowStyleMaskNonactivatingPanel (1<<7)
        let style_mask: usize = 1 << 7;
        // Primary screen Cocoa frame
        let screens: *mut Object = msg_send![class!(NSScreen), screens];
        let frame = if !screens.is_null() {
            let count: usize = msg_send![screens, count];
            if count > 0 {
                let s0: *mut Object = msg_send![screens, objectAtIndex: 0usize];
                let rf: CGRect = msg_send![s0, frame];
                rf
            } else {
                CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(first.w, first.h))
            }
        } else {
            CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(first.w, first.h))
        };

        // NSBackingStoreBuffered = 2
        let panel: *mut Object = msg_send![
            panel,
            initWithContentRect: frame
            styleMask: style_mask
            backing: 2usize
            defer: false
        ];
        if panel.is_null() {
            return;
        }
        let clear: *mut Object = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![panel, setOpaque: false];
        let _: () = msg_send![panel, setBackgroundColor: clear];
        let _: () = msg_send![panel, setHasShadow: false];
        let _: () = msg_send![panel, setIgnoresMouseEvents: true];
        let _: () = msg_send![panel, setReleasedWhenClosed: false];
        // NSWindowSharingNone (0): completely invisible to screenshots, color pickers & screen sharing
        let _: () = msg_send![panel, setSharingType: 0usize];
        // Explicitly set full-screen frame including Menu Bar area (no clamping)
        let _: () = msg_send![panel, setFrame: frame display: false];
        // Safe kCGStatusWindowLevel (25): floats above all normal app windows while staying
        // BELOW macOS Screenshot HUD, Color Picker, Spotlight, Lock Screen & WindowServer overlays
        let _: () = msg_send![panel, setLevel: 25isize];
        // CanJoinAllSpaces (1) | Stationary (16) | IgnoresCycle (64) | FullScreenAuxiliary (256)
        let behavior: usize = 1 | 16 | 64 | 256;
        let _: () = msg_send![panel, setCollectionBehavior: behavior];

        let content: *mut Object = msg_send![panel, contentView];
        let bounds: CGRect = msg_send![content, bounds];

        let metal_layer: *mut Object = msg_send![class!(CAMetalLayer), layer];
        let Some(dev) = Device::system_default() else {
            return;
        };
        let dev_ptr: *mut Object = dev.as_ptr() as *mut Object;
        let _: () = msg_send![metal_layer, setDevice: dev_ptr];
        // MTLPixelFormatBGRA8Unorm = 80
        let _: () = msg_send![metal_layer, setPixelFormat: 80usize];
        let _: () = msg_send![metal_layer, setOpaque: false];
        let _: () = msg_send![metal_layer, setFramebufferOnly: true];
        let _: () = msg_send![metal_layer, setFrame: bounds];
        // kCALayerWidthSizable (1<<1) | kCALayerHeightSizable (1<<4)
        let _: () = msg_send![metal_layer, setAutoresizingMask: (1usize << 1) | (1usize << 4)];
        let _: () = msg_send![metal_layer, setContentsScale: first.scale];
        let drawable_sz = CGSize::new(frame.size.width * first.scale, frame.size.height * first.scale);
        let _: () = msg_send![metal_layer, setDrawableSize: drawable_sz];
        // True AppKit layer-hosting view: setLayer BEFORE setWantsLayer:YES
        let _: () = msg_send![content, setLayer: metal_layer];
        let _: () = msg_send![content, setWantsLayer: true];

        let _: () = msg_send![panel, orderFrontRegardless];

        let _: *mut Object = msg_send![panel, retain];
        let _: *mut Object = msg_send![metal_layer, retain];
        handles.panel_ptr.store(panel as usize, Ordering::SeqCst);
        handles
            .metal_layer_ptr
            .store(metal_layer as usize, Ordering::SeqCst);

        // Passive global + local scroll-wheel monitors so Roll animation triggers on trackpad/mouse scroll
        const NS_EVENT_MASK_SCROLL_WHEEL: u64 = 1u64 << 22;
        let h_global = handles.clone();
        let global_block = block2::RcBlock::new(move |ev: *mut c_void| {
            record_scroll_event(ev as *mut Object, &h_global.scroll_accum_milli);
        });
        let gm: *mut Object = msg_send![
            class!(NSEvent),
            addGlobalMonitorForEventsMatchingMask: NS_EVENT_MASK_SCROLL_WHEEL
            handler: &*global_block
        ];
        if !gm.is_null() {
            let _: *mut Object = msg_send![gm, retain];
        }
        std::mem::forget(global_block);

        let h_local = handles.clone();
        let local_block = block2::RcBlock::new(move |ev: *mut c_void| -> *mut c_void {
            record_scroll_event(ev as *mut Object, &h_local.scroll_accum_milli);
            ev
        });
        let lm: *mut Object = msg_send![
            class!(NSEvent),
            addLocalMonitorForEventsMatchingMask: NS_EVENT_MASK_SCROLL_WHEEL
            handler: &*local_block
        ];
        if !lm.is_null() {
            let _: *mut Object = msg_send![lm, retain];
        }
        std::mem::forget(local_block);
    }
}

fn move_panel_to_monitor_on_main(handles: Arc<SharedHandles>, m: MacMonitor) {
    let panel = handles.panel_ptr.load(Ordering::SeqCst) as *mut Object;
    let layer = handles.metal_layer_ptr.load(Ordering::SeqCst) as *mut Object;
    if panel.is_null() || layer.is_null() {
        return;
    }
    unsafe {
        let screens: *mut Object = msg_send![class!(NSScreen), screens];
        let primary_h = if !screens.is_null() {
            let count: usize = msg_send![screens, count];
            if count > 0 {
                let s0: *mut Object = msg_send![screens, objectAtIndex: 0usize];
                let rf: CGRect = msg_send![s0, frame];
                rf.size.height
            } else {
                m.h
            }
        } else {
            m.h
        };
        let cocoa_y = primary_h - (m.y + m.h);
        let frame = CGRect::new(&CGPoint::new(m.x, cocoa_y), &CGSize::new(m.w, m.h));
        let _: () = msg_send![panel, setFrame: frame display: false];
        let content: *mut Object = msg_send![panel, contentView];
        let bounds: CGRect = msg_send![content, bounds];
        let _: () = msg_send![layer, setFrame: bounds];
        let _: () = msg_send![layer, setContentsScale: m.scale];
        let dsz = CGSize::new(m.w * m.scale, m.h * m.scale);
        let _: () = msg_send![layer, setDrawableSize: dsz];
    }
}

fn set_panel_visible_on_main(handles: Arc<SharedHandles>, visible: bool) {
    let panel = handles.panel_ptr.load(Ordering::SeqCst) as *mut Object;
    if panel.is_null() {
        return;
    }
    unsafe {
        if visible {
            let _: () = msg_send![panel, orderFrontRegardless];
        } else {
            let _: () = msg_send![panel, orderOut: ptr::null_mut::<Object>()];
        }
    }
}

/// Returns true while macOS Screenshot (`Cmd+Shift+5` / `Cmd+Shift+4` / `Screenshot.app`),
/// Color Picker / Digital Color Meter / `NSColorSampler`, Screen Saver, or Lock Screen is active.
/// Hiding (`orderOut:`) our overlay panel guarantees zero WindowServer conflicts, zero `Cmd+Shift+5`
/// window-picker errors, and 100% invisibility in captures & color sampling.
fn is_system_capture_or_picker_active() -> bool {
    use std::ffi::{c_char, CStr, CString};

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGWindowListCopyWindowInfo(option: u32, relative_to_window: u32) -> *const c_void;
        fn CGSessionCopyCurrentDictionary() -> *const c_void;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFArrayGetCount(the_array: *const c_void) -> isize;
        fn CFArrayGetValueAtIndex(the_array: *const c_void, idx: isize) -> *const c_void;
        fn CFDictionaryGetValue(the_dict: *const c_void, key: *const c_void) -> *const c_void;
        fn CFStringCreateWithCString(
            alloc: *const c_void,
            c_str: *const c_char,
            encoding: u32,
        ) -> *const c_void;
        fn CFStringGetCString(
            the_string: *const c_void,
            buffer: *mut c_char,
            buffer_size: isize,
            encoding: u32,
        ) -> u8;
        fn CFNumberGetValue(
            number: *const c_void,
            the_type: isize,
            value_ptr: *mut c_void,
        ) -> u8;
        fn CFBooleanGetValue(boolean: *const c_void) -> u8;
        fn CFRelease(cf: *const c_void);
    }

    const K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY: u32 = 1;
    const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
    const K_CF_NUMBER_SINT32_TYPE: isize = 3;

    unsafe {
        // 1. Check if session screen is locked (prevents WindowServer/iGPU issues on lock/wake)
        let sess = CGSessionCopyCurrentDictionary();
        if !sess.is_null() {
            let lock_key = CFStringCreateWithCString(
                ptr::null(),
                c"CGSSessionScreenIsLocked".as_ptr(),
                K_CF_STRING_ENCODING_UTF8,
            );
            let mut locked = false;
            if !lock_key.is_null() {
                let v = CFDictionaryGetValue(sess, lock_key);
                if !v.is_null() && CFBooleanGetValue(v) != 0 {
                    locked = true;
                }
                CFRelease(lock_key);
            }
            CFRelease(sess);
            if locked {
                return true;
            }
        }

        // 2. Collect PIDs of locale-independent macOS screenshot / color picker / screensaver bundles
        let mut blocked_pids: [i32; 16] = [0; 16];
        let mut pid_count: usize = 0;
        let bundle_ids = [
            "com.apple.screencaptureui",
            "com.apple.screenshot.launcher",
            "com.apple.DigitalColorMeter",
            "com.apple.ScreenSaver.Engine",
        ];
        let pool = cocoa::foundation::NSAutoreleasePool::new(cocoa::base::nil);
        for bid in bundle_ids {
            if let Ok(cs) = CString::new(bid) {
                let ns_bid: *mut Object =
                    msg_send![class!(NSString), stringWithUTF8String: cs.as_ptr()];
                let apps: *mut Object = msg_send![
                    class!(NSRunningApplication),
                    runningApplicationsWithBundleIdentifier: ns_bid
                ];
                if !apps.is_null() {
                    let n: usize = msg_send![apps, count];
                    for i in 0..n {
                        if pid_count < blocked_pids.len() {
                            let app: *mut Object = msg_send![apps, objectAtIndex: i];
                            let pid: i32 = msg_send![app, processIdentifier];
                            if pid > 0 {
                                blocked_pids[pid_count] = pid;
                                pid_count += 1;
                            }
                        }
                    }
                }
            }
        }
        let _: () = msg_send![pool, drain];

        // 3. Scan on-screen windows:
        //    NOTE: macOS keeps `Screenshot` (`com.apple.screencaptureui`) resident forever after
        //    the first screenshot with an empty idle window at layer 24. Real active capture HUDs,
        //    window-selection overlays, and `NSColorSampler` loupes sit at `kCGWindowLayer >= 100`.
        let list = CGWindowListCopyWindowInfo(K_CG_WINDOW_LIST_OPTION_ON_SCREEN_ONLY, 0);
        if list.is_null() {
            return false;
        }
        let owner_key = CFStringCreateWithCString(
            ptr::null(),
            c"kCGWindowOwnerName".as_ptr(),
            K_CF_STRING_ENCODING_UTF8,
        );
        let pid_key = CFStringCreateWithCString(
            ptr::null(),
            c"kCGWindowOwnerPID".as_ptr(),
            K_CF_STRING_ENCODING_UTF8,
        );
        let layer_key = CFStringCreateWithCString(
            ptr::null(),
            c"kCGWindowLayer".as_ptr(),
            K_CF_STRING_ENCODING_UTF8,
        );

        let mut active = false;
        let count = CFArrayGetCount(list);
        let mut buf = [0u8; 96];
        for i in 0..count {
            let dict = CFArrayGetValueAtIndex(list, i);
            if dict.is_null() {
                continue;
            }
            let mut layer: i32 = 0;
            if !layer_key.is_null() {
                let lval = CFDictionaryGetValue(dict, layer_key);
                if !lval.is_null() {
                    let _ = CFNumberGetValue(
                        lval,
                        K_CF_NUMBER_SINT32_TYPE,
                        &mut layer as *mut i32 as *mut c_void,
                    );
                }
            }
            // High-level system capture / loupe / screensaver overlay (layer >= 1000)
            if layer >= 1000 {
                active = true;
                break;
            }
            // Ignore idle background daemon windows at low layers (like Screenshot's permanent layer 24 window)
            if layer < 100 {
                continue;
            }
            // Match known bundle PIDs (locale-independent) at active overlay layer >= 100
            if pid_count > 0 && !pid_key.is_null() {
                let pval = CFDictionaryGetValue(dict, pid_key);
                if !pval.is_null() {
                    let mut wpid: i32 = 0;
                    if CFNumberGetValue(pval, K_CF_NUMBER_SINT32_TYPE, &mut wpid as *mut i32 as *mut c_void) != 0
                        && blocked_pids[..pid_count].contains(&wpid)
                    {
                        active = true;
                        break;
                    }
                }
            }
            // Match owner name substrings at active overlay layer >= 100
            if !owner_key.is_null() {
                let val = CFDictionaryGetValue(dict, owner_key);
                if !val.is_null()
                    && CFStringGetCString(
                        val,
                        buf.as_mut_ptr() as *mut c_char,
                        buf.len() as isize,
                        K_CF_STRING_ENCODING_UTF8,
                    ) != 0
                {
                    if let Ok(name) = CStr::from_ptr(buf.as_ptr() as *const c_char).to_str() {
                        let lower = name.to_ascii_lowercase();
                        if lower.contains("screencapture")
                            || lower.contains("screenshot")
                            || lower.contains("captura")
                            || lower.contains("colorsampler")
                            || lower.contains("screensaver")
                        {
                            active = true;
                            break;
                        }
                    }
                }
            }
        }
        if !owner_key.is_null() {
            CFRelease(owner_key);
        }
        if !pid_key.is_null() {
            CFRelease(pid_key);
        }
        if !layer_key.is_null() {
            CFRelease(layer_key);
        }
        CFRelease(list);
        active
    }
}

fn poll_cursor_and_buttons() -> (f64, f64, bool, bool, bool) {
    let src = CGEventSource::new(CGEventSourceStateID::HIDSystemState).ok();
    let pos = src
        .as_ref()
        .and_then(|s| CGEvent::new(s.clone()).ok())
        .map(|ev| ev.location())
        .unwrap_or(CGPoint::new(640.0, 400.0));

    // CGEventSourceButtonState via CoreGraphics framework
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceButtonState(state_id: i32, button: u32) -> bool;
    }
    let (l, r, m) = unsafe {
        (
            CGEventSourceButtonState(1, 0),
            CGEventSourceButtonState(1, 1),
            CGEventSourceButtonState(1, 2),
        )
    };
    let _ = CGEventType::MouseMoved;
    (pos.x, pos.y, l, r, m)
}

fn make_ortho_mvp(left: f32, top: f32, width: f32, height: f32) -> [f32; 16] {
    let w = width.max(1.0);
    let h = height.max(1.0);
    let sx = 2.0 / w;
    let sy = -2.0 / h;
    let tx = -1.0 - left * sx;
    let ty = 1.0 - top * sy;
    [
        sx,  0.0, 0.0, 0.0,
        0.0, sy,  0.0, 0.0,
        0.0, 0.0, 1.0, 0.0,
        tx,  ty,  0.0, 1.0,
    ]
}

struct OverlayPipelines {
    device: Device,
    queue: CommandQueue,
    cat_pso: RenderPipelineState,
    spark_pso: RenderPipelineState,
    dot_pso: RenderPipelineState,
    tex_pso: RenderPipelineState,
    sampler: SamplerState,
    yarn_tex: Texture,
    toy_tex: Texture,
    fx_tex: Texture,
    sticker_tex: Option<(Texture, u32, u32)>,
    last_sticker_key: String,
}

impl OverlayPipelines {
    fn new() -> Option<Self> {
        let device = Device::system_default()?;
        let queue = device.new_command_queue();
        let src = include_str!("../../../../../shaders/metal/catcursor.metal");
        let opts = CompileOptions::new();
        let lib = match device.new_library_with_source(src, &opts) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("overlay metal compile error: {e}");
                return None;
            }
        };

        let make_pso = |vs_name: &str, fs_name: &str| -> Option<RenderPipelineState> {
            let vs = lib.get_function(vs_name, None).ok()?;
            let fs = lib.get_function(fs_name, None).ok()?;
            let desc = RenderPipelineDescriptor::new();
            desc.set_vertex_function(Some(&vs));
            desc.set_fragment_function(Some(&fs));
            let att = desc.color_attachments().object_at(0)?;
            att.set_pixel_format(MTLPixelFormat::BGRA8Unorm);
            att.set_blending_enabled(true);
            att.set_rgb_blend_operation(MTLBlendOperation::Add);
            att.set_alpha_blend_operation(MTLBlendOperation::Add);
            att.set_source_rgb_blend_factor(MTLBlendFactor::One);
            att.set_destination_rgb_blend_factor(MTLBlendFactor::OneMinusSourceAlpha);
            att.set_source_alpha_blend_factor(MTLBlendFactor::One);
            att.set_destination_alpha_blend_factor(MTLBlendFactor::OneMinusSourceAlpha);
            device.new_render_pipeline_state(&desc).ok()
        };

        let cat_pso = make_pso("cat_vs", "cat_fs")?;
        let spark_pso = make_pso("spark_vs", "spark_fs")?;
        let dot_pso = make_pso("dot_vs", "dot_fs")?;
        let tex_pso = make_pso("tex_vs", "tex_fs")?;

        let sdesc = SamplerDescriptor::new();
        sdesc.set_min_filter(MTLSamplerMinMagFilter::Linear);
        sdesc.set_mag_filter(MTLSamplerMinMagFilter::Linear);
        sdesc.set_address_mode_s(MTLSamplerAddressMode::ClampToEdge);
        sdesc.set_address_mode_t(MTLSamplerAddressMode::ClampToEdge);
        let sampler = device.new_sampler(&sdesc);

        let make_managed_tex = |w: u64, h: u64| -> Texture {
            let td = TextureDescriptor::new();
            td.set_texture_type(MTLTextureType::D2);
            td.set_pixel_format(MTLPixelFormat::RGBA8Unorm);
            td.set_width(w);
            td.set_height(h);
            td.set_storage_mode(MTLStorageMode::Managed);
            td.set_usage(MTLTextureUsage::ShaderRead);
            device.new_texture(&td)
        };

        let yarn_tex = make_managed_tex(YARN_TEX_SIZE as u64, YARN_TEX_SIZE as u64);
        let toy_tex = make_managed_tex(64, 64);
        let fx_tex = make_managed_tex(
            catcursor_core::fx2d::FX2D_CANVAS_W as u64,
            catcursor_core::fx2d::FX2D_CANVAS_H as u64,
        );

        Some(Self {
            device,
            queue,
            cat_pso,
            spark_pso,
            dot_pso,
            tex_pso,
            sampler,
            yarn_tex,
            toy_tex,
            fx_tex,
            sticker_tex: None,
            last_sticker_key: String::new(),
        })
    }

    fn upload_rgba(tex: &Texture, w: u32, h: u32, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() < (w as usize * h as usize * 4) {
            return;
        }
        tex.replace_region(
            MTLRegion::new_2d(0, 0, w as u64, h as u64),
            0,
            rgba.as_ptr() as *const _,
            (w * 4) as u64,
        );
    }

    fn ensure_sticker_tex(&mut self, key: &str, w: u32, h: u32, rgba: &[u8]) -> Option<&Texture> {
        let need_new = self
            .sticker_tex
            .as_ref()
            .map(|(_, tw, th)| *tw != w || *th != h)
            .unwrap_or(true);
        if need_new {
            let td = TextureDescriptor::new();
            td.set_texture_type(MTLTextureType::D2);
            td.set_pixel_format(MTLPixelFormat::RGBA8Unorm);
            td.set_width(w as u64);
            td.set_height(h as u64);
            td.set_storage_mode(MTLStorageMode::Managed);
            td.set_usage(MTLTextureUsage::ShaderRead);
            let tex = self.device.new_texture(&td);
            Self::upload_rgba(&tex, w, h, rgba);
            self.sticker_tex = Some((tex, w, h));
            self.last_sticker_key = key.to_string();
        } else if self.last_sticker_key != key {
            if let Some((ref tex, _, _)) = self.sticker_tex {
                Self::upload_rgba(tex, w, h, rgba);
                self.last_sticker_key = key.to_string();
            }
        }
        self.sticker_tex.as_ref().map(|(t, _, _)| t)
    }
}

fn draw_quad_tex(
    enc: &RenderCommandEncoderRef,
    tex_pso: &RenderPipelineStateRef,
    sampler: &SamplerStateRef,
    tex: &TextureRef,
    mvp: &[f32; 16],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    alpha: f32,
) {
    #[repr(C)]
    struct TexParams {
        mvp: [f32; 16],
        alpha: f32,
        _pad: [f32; 3],
    }
    let verts: [f32; 24] = [
        x,     y,     0.0, 0.0,
        x + w, y,     1.0, 0.0,
        x + w, y + h, 1.0, 1.0,
        x,     y,     0.0, 0.0,
        x + w, y + h, 1.0, 1.0,
        x,     y + h, 0.0, 1.0,
    ];
    let params = TexParams {
        mvp: *mvp,
        alpha,
        _pad: [0.0; 3],
    };
    enc.set_render_pipeline_state(tex_pso);
    enc.set_vertex_bytes(0, std::mem::size_of_val(&verts) as u64, verts.as_ptr() as *const _);
    enc.set_vertex_bytes(1, std::mem::size_of::<TexParams>() as u64, &params as *const _ as *const _);
    enc.set_fragment_bytes(1, std::mem::size_of::<TexParams>() as u64, &params as *const _ as *const _);
    enc.set_fragment_texture(0, Some(tex));
    enc.set_fragment_sampler_state(0, Some(sampler));
    enc.draw_primitives(MTLPrimitiveType::Triangle, 0, 6);
}

fn run_macos_overlay_loop(
    cfg_arc: Arc<Mutex<MacOverlayConfig>>,
    handles: Arc<SharedHandles>,
    running: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
    events_tx: Sender<PlatformEvent>,
) {
    let Some(mut p) = OverlayPipelines::new() else {
        return;
    };
    let Some(mut fx) = LayerFx::new() else {
        return;
    };

    let mut engine = CatEngine::new();
    let (ix, iy, _, _, _) = poll_cursor_and_buttons();
    engine.jump(ix, iy);
    ready.store(true, Ordering::Relaxed);

    let mut cursor_guard = CursorHideGuard::new();
    let mut prev_l = false;
    let mut prev_r = false;
    let mut prev_m = false;
    let start_time = Instant::now();
    let mut last_tick = Instant::now();
    let mut last_panel_mon: Option<MacMonitor> = None;
    let mut panel_visible = true;
    let mut monitors_buf: Vec<MonitorRect> = Vec::with_capacity(4);
    let mut spark_verts: Vec<f32> = Vec::with_capacity(192 * 24);
    let mut last_mon_refresh = Instant::now();
    let mut last_capture_check = Instant::now() - Duration::from_secs(1);
    let mut last_capture_seen: Option<Instant> = None;

    while running.load(Ordering::Relaxed) {
        let frame_start = Instant::now();
        let dt = last_tick.elapsed().as_secs_f64().clamp(0.001, 0.05);
        last_tick = frame_start;

        // Periodically refresh screen topology in case displays were plugged/unplugged
        if last_mon_refresh.elapsed() >= Duration::from_secs(2) {
            last_mon_refresh = Instant::now();
            let cfg_clone = cfg_arc.clone();
            dispatch_main_async(move || {
                let mons = query_monitors_on_main();
                if !mons.is_empty() {
                    if let Ok(mut c) = cfg_clone.lock() {
                        c.monitors = mons;
                    }
                }
            });
        }

        let (enabled, opacity, hide_mode, show_dot, red_look, says_text, pending_yarn, pending_meow, monitors) = {
            let mut c = match cfg_arc.lock() {
                Ok(g) => g,
                Err(_) => break,
            };
            if c.style_dirty {
                c.style_dirty = false;
                engine.set_style_json(&c.style_json);
            }
            if c.config_dirty {
                c.config_dirty = false;
                engine.set_config(CatConfig {
                    size_percent: c.size_percent,
                    opacity: c.opacity,
                    hide_pointer: c.hide_pointer_mode.clamp(0, 2) as u8,
                    show_dot: u8::from(c.show_dot),
                    hide_typing: u8::from(c.hide_typing),
                    allow_sleep: u8::from(c.allow_sleep),
                    toy: c.toy_id,
                });
            }
            c.says_dirty = false;
            let yt = std::mem::take(&mut c.pending_yarn_toggle);
            let pm = c.pending_meow.take();
            (
                c.enabled,
                c.opacity as f32,
                c.hide_pointer_mode,
                c.show_dot,
                c.red_look,
                c.says_text.clone(),
                yt,
                pm,
                c.monitors.clone(),
            )
        };

        if last_capture_check.elapsed() >= Duration::from_millis(50) {
            last_capture_check = Instant::now();
            if is_system_capture_or_picker_active() {
                last_capture_seen = Some(Instant::now());
            }
        }
        // Keep hidden for 650 ms after capture UI closes so the cat never flashes into the shutter frame
        let capture_suppressed = last_capture_seen
            .is_some_and(|t| t.elapsed() < Duration::from_millis(650));

        if !enabled || capture_suppressed {
            cursor_guard.set_hidden(false);
            if panel_visible {
                panel_visible = false;
                let h = handles.clone();
                dispatch_main_async(move || set_panel_visible_on_main(h, false));
            }
            std::thread::sleep(Duration::from_millis(40));
            continue;
        }

        if !panel_visible {
            panel_visible = true;
            let h = handles.clone();
            dispatch_main_async(move || set_panel_visible_on_main(h, true));
        }

        // Wait until AppKit creates the overlay panel with real NSScreen geometry
        if monitors.is_empty()
            || handles.panel_ptr.load(Ordering::SeqCst) == 0
            || handles.metal_layer_ptr.load(Ordering::SeqCst) == 0
        {
            std::thread::sleep(Duration::from_millis(16));
            continue;
        }

        // Update virtual screen monitor list for multi-monitor yarn ball
        let (mut vx0, mut vy0, mut vx1, mut vy1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        monitors_buf.clear();
        for m in &monitors {
            monitors_buf.push(MonitorRect::new(m.x, m.y, m.w, m.h, m.scale as f32));
            vx0 = vx0.min(m.x);
            vy0 = vy0.min(m.y);
            vx1 = vx1.max(m.x + m.w);
            vy1 = vy1.max(m.y + m.h);
        }
        if !monitors_buf.is_empty() {
            engine.set_monitors(&monitors_buf);
        }

        let (mx, my, btn_l, btn_r, btn_m) = poll_cursor_and_buttons();
        let left_clicks = i32::from(btn_l && !prev_l);
        let right_clicks = i32::from(btn_r && !prev_r);
        let other_clicks = i32::from(btn_m && !prev_m);
        prev_l = btn_l;
        prev_r = btn_r;
        prev_m = btn_m;

        if pending_yarn {
            let (l, t, r, b) = if vx0 < vx1 && vy0 < vy1 {
                (vx0, vy0, vx1, vy1)
            } else {
                (0.0, 0.0, 1440.0, 900.0)
            };
            engine.toggle_yarn(mx, my, l, t, r, b);
        }
        if left_clicks > 0 && engine.yarn_hit_test(mx, my) {
            engine.yarn_grab();
        }

        let input = CatMouseInput {
            screen_x: mx,
            screen_y: my,
            left: u8::from(btn_l),
            right: u8::from(btn_r),
            other: u8::from(btn_m),
            left_clicks,
            right_clicks,
            other_clicks,
            scroll: handles.scroll_accum_milli.swap(0, Ordering::Relaxed) as f64 / 1000.0,
            has_volume: u8::from(pending_meow.is_some()),
            volume: pending_meow.unwrap_or(0.0) as f32,
            ..Default::default()
        };

        let frame = engine.step(dt, input);
        for ev in engine.events() {
            if let EngineEvent::SoundCue { act, animal, .. } = *ev {
                let _ = events_tx.send(PlatformEvent::SoundCue(act as i32, animal as i32));
            }
        }
        let visible = frame.alpha > 0.005;
        let elapsed_secs = start_time.elapsed().as_secs_f32();

        // Smart cursor hiding (only when explicitly enabled via Always=2 mode to stay safe)
        cursor_guard.set_hidden(hide_mode == 2 && visible);

        // Move panel to the monitor containing the cursor
        let mon_idx = monitors
            .iter()
            .position(|m| mx >= m.x && mx < m.x + m.w && my >= m.y && my < m.y + m.h)
            .unwrap_or(0);
        let mon = monitors[mon_idx];
        let mon_changed = match last_panel_mon {
            None => true,
            Some(prev) => {
                (prev.x - mon.x).abs() > 0.5
                    || (prev.y - mon.y).abs() > 0.5
                    || (prev.w - mon.w).abs() > 0.5
                    || (prev.h - mon.h).abs() > 0.5
                    || (prev.scale - mon.scale).abs() > 0.01
            }
        };
        if mon_changed {
            last_panel_mon = Some(mon);
            let h = handles.clone();
            dispatch_main_async(move || move_panel_to_monitor_on_main(h, mon));
        }

        let layer_ptr = handles.metal_layer_ptr.load(Ordering::SeqCst) as *mut Object;
        if layer_ptr.is_null() {
            std::thread::sleep(Duration::from_millis(24));
            continue;
        }

        // Pre-upload picture sticker texture (if active) before borrowing `p` for command encoding
        let sticker_draw: Option<(u32, u32)> = if visible && frame.is_picture != 0 {
            let img_path = engine
                .current_style()
                .image_file
                .as_deref()
                .unwrap_or("");
            if let Some((srgba, sw, sh)) = fx.load_sticker(img_path) {
                let _ = p.ensure_sticker_tex(img_path, sw, sh, srgba);
                Some((sw, sh))
            } else {
                None
            }
        } else {
            None
        };

        let pool = unsafe { cocoa::foundation::NSAutoreleasePool::new(cocoa::base::nil) };
        let drawable: *mut Object = unsafe { msg_send![layer_ptr, nextDrawable] };
        if !drawable.is_null() {
            let tex_ptr: *mut c_void = unsafe { msg_send![drawable, texture] };
            if !tex_ptr.is_null() {
                let target_tex = unsafe { TextureRef::from_ptr(tex_ptr as *mut MTLTexture) };
                let rp = RenderPassDescriptor::new();
                if let Some(ca) = rp.color_attachments().object_at(0) {
                    ca.set_texture(Some(target_tex));
                    ca.set_load_action(MTLLoadAction::Clear);
                    ca.set_store_action(MTLStoreAction::Store);
                    ca.set_clear_color(MTLClearColor::new(0.0, 0.0, 0.0, 0.0));

                    let cmd = p.queue.new_command_buffer();
                    let enc = cmd.new_render_command_encoder(rp);
                    enc.set_viewport(MTLViewport {
                        originX: 0.0,
                        originY: 0.0,
                        width: target_tex.width() as f64,
                        height: target_tex.height() as f64,
                        znear: 0.0,
                        zfar: 1.0,
                    });

                    let mvp = make_ortho_mvp(mon.x as f32, mon.y as f32, mon.w as f32, mon.h as f32);

                    // 1. Yarn ball
                    let yarn = engine.yarn_state();
                    if yarn.present != 0 {
                        let (yrgba, yw, yh) = fx.render_yarn(yarn.spin, red_look);
                        OverlayPipelines::upload_rgba(&p.yarn_tex, yw as u32, yh as u32, yrgba);
                        let sz = 54.0f32;
                        draw_quad_tex(
                            enc,
                            &p.tex_pso,
                            &p.sampler,
                            &p.yarn_tex,
                            &mvp,
                            yarn.x as f32 - sz * 0.5,
                            yarn.y as f32 - sz * 0.5,
                            sz,
                            sz,
                            opacity,
                        );
                    }

                    // 2. Batched Superhero Sparks
                    let sparks = engine.sparks();
                    let sp_count = (frame.spark_count as usize).min(sparks.len()).min(192);
                    if sp_count > 0 && visible {
                        spark_verts.clear();
                        for (i, sp) in sparks[..sp_count].iter().enumerate() {
                            let kind = sp.shape[2].round() as i32;
                            let pad = sp.shape[0].max(sp.shape[1]) * 2.2 + 8.0;
                            let (x0, y0, x1, y1) = if kind == 0 || kind == 7 {
                                (
                                    sp.ab[0].min(sp.ab[2]) - pad,
                                    sp.ab[1].min(sp.ab[3]) - pad,
                                    sp.ab[0].max(sp.ab[2]) + pad,
                                    sp.ab[1].max(sp.ab[3]) + pad,
                                )
                            } else {
                                (
                                    sp.ab[0] - pad,
                                    sp.ab[1] - pad,
                                    sp.ab[0] + pad,
                                    sp.ab[1] + pad,
                                )
                            };
                            let fi = i as f32;
                            spark_verts.extend_from_slice(&[
                                x0, y0, fi, 0.0,
                                x1, y0, fi, 0.0,
                                x1, y1, fi, 0.0,
                                x0, y0, fi, 0.0,
                                x1, y1, fi, 0.0,
                                x0, y1, fi, 0.0,
                            ]);
                        }
                        #[repr(C)]
                        struct SparkParams {
                            mvp: [f32; 16],
                            alpha: f32,
                            _pad: [f32; 3],
                        }
                        let spars = SparkParams {
                            mvp,
                            alpha: opacity * frame.alpha,
                            _pad: [0.0; 3],
                        };
                        enc.set_render_pipeline_state(&p.spark_pso);
                        enc.set_vertex_bytes(
                            0,
                            (spark_verts.len() * 4) as u64,
                            spark_verts.as_ptr() as *const _,
                        );
                        enc.set_vertex_bytes(
                            1,
                            std::mem::size_of::<SparkParams>() as u64,
                            &spars as *const _ as *const _,
                        );
                        enc.set_vertex_bytes(
                            2,
                            (sp_count * std::mem::size_of::<catcursor_core::powers::Spark>()) as u64,
                            sparks.as_ptr() as *const _,
                        );
                        enc.set_fragment_bytes(
                            1,
                            std::mem::size_of::<SparkParams>() as u64,
                            &spars as *const _ as *const _,
                        );
                        enc.draw_primitives(MTLPrimitiveType::Triangle, 0, (sp_count * 6) as u64);
                    }

                    // 3. Idle Toy
                    let toy_spot = engine.toy_spot();
                    if visible {
                        if let Some(pose) = project_toy_screen(&frame, &toy_spot) {
                            let (trgba, tx, ty, tw, th) = fx.render_toy(&pose, red_look);
                            if tw == 64 && th == 64 {
                                OverlayPipelines::upload_rgba(&p.toy_tex, 64, 64, trgba);
                                let sz = 64.0 * pose.scale.clamp(0.45, 2.2) * 0.72;
                                draw_quad_tex(
                                    enc,
                                    &p.tex_pso,
                                    &p.sampler,
                                    &p.toy_tex,
                                    &mvp,
                                    tx,
                                    ty,
                                    sz,
                                    sz,
                                    opacity * frame.alpha,
                                );
                            }
                        }
                    }

                    // 4. Cat Companion (SDF or Picture Sticker)
                    if visible {
                        if frame.is_picture != 0 {
                            if sticker_draw.is_some() {
                                if let Some((ref stex, _, _)) = p.sticker_tex {
                                    let st = engine.sticker();
                                    let s = frame.scale;
                                    let base = 76.0 * s;
                                    let dw = base * st.sx.abs().max(0.2);
                                    let dh = base * st.sy.abs().max(0.2);
                                    let cx = frame.quad_left as f32 + frame.quad_width as f32 * 0.5 + st.x * s;
                                    let cy = frame.quad_top as f32 + frame.quad_height as f32 * 0.55 - st.y * s;
                                    draw_quad_tex(
                                        enc,
                                        &p.tex_pso,
                                        &p.sampler,
                                        stex,
                                        &mvp,
                                        cx - dw * 0.5,
                                        cy - dh * 0.5,
                                        dw,
                                        dh,
                                        opacity * frame.alpha,
                                    );
                                }
                            }
                        } else if frame.prim_count > 0 {
                            let mut u = *engine.uniforms();
                            let qx = frame.quad_left as f32;
                            let qy = frame.quad_top as f32;
                            let qw = frame.quad_width as f32;
                            let qh = frame.quad_height as f32;
                            u.view[0] = frame.scale;
                            u.view[1] = qh;
                            let cat_verts: [f32; 24] = [
                                qx,      qy,      0.0, 0.0,
                                qx + qw, qy,      qw,  0.0,
                                qx + qw, qy + qh, qw,  qh,
                                qx,      qy,      0.0, 0.0,
                                qx + qw, qy + qh, qw,  qh,
                                qx,      qy + qh, 0.0, qh,
                            ];
                            #[repr(C)]
                            struct FrameParams {
                                mvp: [f32; 16],
                                bounds: [f32; 4],
                                alpha: f32,
                                _pad: [f32; 3],
                            }
                            let fp = FrameParams {
                                mvp,
                                bounds: frame.canvas_bounds,
                                alpha: opacity * frame.alpha,
                                _pad: [0.0; 3],
                            };
                            let prims = engine.prims();
                            let pcount = (frame.prim_count as usize).min(prims.len());
                            enc.set_render_pipeline_state(&p.cat_pso);
                            enc.set_vertex_bytes(
                                0,
                                std::mem::size_of_val(&cat_verts) as u64,
                                cat_verts.as_ptr() as *const _,
                            );
                            enc.set_vertex_bytes(
                                1,
                                std::mem::size_of::<FrameParams>() as u64,
                                &fp as *const _ as *const _,
                            );
                            enc.set_fragment_bytes(
                                1,
                                std::mem::size_of::<FrameParams>() as u64,
                                &fp as *const _ as *const _,
                            );
                            enc.set_fragment_bytes(
                                2,
                                std::mem::size_of::<catcursor_core::rig::Uniforms>() as u64,
                                &u as *const _ as *const _,
                            );
                            enc.set_fragment_bytes(
                                3,
                                (pcount * std::mem::size_of::<catcursor_core::rig::Prim>()) as u64,
                                prims.as_ptr() as *const _,
                            );
                            enc.draw_primitives(MTLPrimitiveType::Triangle, 0, 6);
                        }
                    }

                    // 5. 2D FX (Meow speech bubble, Zzz, hearts, dizzy stars, tap rays)
                    if visible && frame.fx_active != 0 {
                        if let Some((frgba, fx_x, fx_y, fx_w, fx_h)) =
                            fx.render_fx(&frame, &says_text, elapsed_secs)
                        {
                            OverlayPipelines::upload_rgba(&p.fx_tex, fx_w as u32, fx_h as u32, frgba);
                            draw_quad_tex(
                                enc,
                                &p.tex_pso,
                                &p.sampler,
                                &p.fx_tex,
                                &mvp,
                                fx_x,
                                fx_y,
                                fx_w as f32,
                                fx_h as f32,
                                opacity * frame.alpha,
                            );
                        }
                    }

                    // 6. Pointer Click Dot
                    if show_dot && frame.show_dot != 0 {
                        let dr = 4.5f32;
                        let ext = dr + 4.0;
                        let dx = mx as f32;
                        let dy = my as f32;
                        let dverts: [f32; 24] = [
                            dx - ext, dy - ext, -ext, -ext,
                            dx + ext, dy - ext,  ext, -ext,
                            dx + ext, dy + ext,  ext,  ext,
                            dx - ext, dy - ext, -ext, -ext,
                            dx + ext, dy + ext,  ext,  ext,
                            dx - ext, dy + ext, -ext,  ext,
                        ];
                        #[repr(C)]
                        struct DotParams {
                            mvp: [f32; 16],
                            radius: f32,
                            alpha: f32,
                            _pad: [f32; 2],
                        }
                        let dp = DotParams {
                            mvp,
                            radius: dr,
                            alpha: opacity,
                            _pad: [0.0; 2],
                        };
                        enc.set_render_pipeline_state(&p.dot_pso);
                        enc.set_vertex_bytes(0, std::mem::size_of_val(&dverts) as u64, dverts.as_ptr() as *const _);
                        enc.set_vertex_bytes(1, std::mem::size_of::<DotParams>() as u64, &dp as *const _ as *const _);
                        enc.set_fragment_bytes(1, std::mem::size_of::<DotParams>() as u64, &dp as *const _ as *const _);
                        enc.draw_primitives(MTLPrimitiveType::Triangle, 0, 6);
                    }

                    enc.end_encoding();
                    unsafe {
                        let drawable_obj = drawable as *mut Object;
                        let cmd_obj = cmd.as_ptr() as *mut Object;
                        let _: () = msg_send![cmd_obj, presentDrawable: drawable_obj];
                    }
                    cmd.commit();
                }
            }
        }
        unsafe {
            let _: () = msg_send![pool, drain];
        }

        // Adaptive pacing: 60 FPS active, 15 FPS idle/asleep
        let target_fps = frame.want_fps.clamp(15, 60) as u64;
        let budget = Duration::from_micros(1_000_000 / target_fps);
        let elapsed = frame_start.elapsed();
        if elapsed < budget {
            std::thread::sleep(budget - elapsed);
        }
    }

    cursor_guard.set_hidden(false);
    let h = handles.clone();
    dispatch_main_async(move || set_panel_visible_on_main(h, false));
}

pub struct PlatformBridge {
    cfg: Arc<Mutex<MacOverlayConfig>>,
    handles: Arc<SharedHandles>,
    running: Arc<AtomicBool>,
    ready: Arc<AtomicBool>,
}

impl PlatformBridge {
    pub fn new(events_tx: Sender<PlatformEvent>) -> Arc<Self> {
        let cfg = Arc::new(Mutex::new(MacOverlayConfig::default()));
        let handles = Arc::new(SharedHandles::new());
        let running = Arc::new(AtomicBool::new(true));
        let ready = Arc::new(AtomicBool::new(false));

        let h_main = handles.clone();
        let c_main = cfg.clone();
        dispatch_main_async(move || create_overlay_panel_on_main(h_main, c_main));

        let c_bg = cfg.clone();
        let h_bg = handles.clone();
        let r_bg = running.clone();
        let rd_bg = ready.clone();
        std::thread::Builder::new()
            .name("cat-macos-overlay".into())
            .spawn(move || run_macos_overlay_loop(c_bg, h_bg, r_bg, rd_bg, events_tx))
            .ok();

        Arc::new(Self {
            cfg,
            handles,
            running,
            ready,
        })
    }

    pub fn is_effect_loaded(&self) -> bool {
        self.ready.load(Ordering::Relaxed)
    }

    pub fn debug_state(&self) -> String {
        if self.ready.load(Ordering::Relaxed) {
            "macos-metal".to_string()
        } else {
            "macos-init".to_string()
        }
    }

    pub fn load_effect(&self) -> bool {
        self.running.store(true, Ordering::Relaxed);
        self.ready.load(Ordering::Relaxed)
    }

    pub fn unload_effect(&self) {
        self.running.store(false, Ordering::Relaxed);
        let h = self.handles.clone();
        dispatch_main_async(move || set_panel_visible_on_main(h, false));
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.enabled = enabled;
        }
    }

    pub fn set_style_json(&self, json: &str) {
        if let Ok(mut c) = self.cfg.lock() {
            c.style_json = json.to_string();
            c.style_dirty = true;
        }
    }

    pub fn set_says_text(&self, says: &str) {
        if let Ok(mut c) = self.cfg.lock() {
            c.says_text = says.to_string();
            c.says_dirty = true;
        }
    }

    pub fn set_size(&self, percent: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.size_percent = percent;
            c.config_dirty = true;
        }
    }

    pub fn set_opacity(&self, opacity: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.opacity = opacity;
            c.config_dirty = true;
        }
    }

    pub fn set_hide_pointer_mode(&self, mode: i32) {
        if let Ok(mut c) = self.cfg.lock() {
            c.hide_pointer_mode = mode;
            c.config_dirty = true;
        }
    }

    pub fn set_show_dot(&self, show: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.show_dot = show;
            c.config_dirty = true;
        }
    }

    pub fn set_hide_typing(&self, hide: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.hide_typing = hide;
            c.config_dirty = true;
        }
    }

    pub fn set_allow_sleep(&self, allow: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.allow_sleep = allow;
            c.config_dirty = true;
        }
    }

    pub fn set_window_reactions(&self, enabled: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.window_reactions = enabled;
        }
    }

    pub fn set_toy(&self, toy_id: u32) {
        if let Ok(mut c) = self.cfg.lock() {
            c.toy_id = toy_id;
            c.config_dirty = true;
        }
    }

    pub fn set_look_red(&self, red: bool) {
        if let Ok(mut c) = self.cfg.lock() {
            c.red_look = red;
        }
    }

    pub fn toggle_yarn(&self) {
        if let Ok(mut c) = self.cfg.lock() {
            c.pending_yarn_toggle = true;
        }
    }

    pub fn trigger_meow(&self, loudness: f64) {
        if let Ok(mut c) = self.cfg.lock() {
            c.pending_meow = Some(loudness);
        }
    }
}

impl DesktopBackend for PlatformBridge {
    fn is_effect_loaded(&self) -> bool { Self::is_effect_loaded(self) }
    fn debug_state(&self) -> String { Self::debug_state(self) }
    fn load_effect(&self) -> bool { Self::load_effect(self) }
    fn unload_effect(&self) { Self::unload_effect(self) }
    fn set_enabled(&self, enabled: bool) { Self::set_enabled(self, enabled) }
    fn set_style_json(&self, json: &str) { Self::set_style_json(self, json) }
    fn set_says_text(&self, says: &str) { Self::set_says_text(self, says) }
    fn set_size(&self, percent: f64) { Self::set_size(self, percent) }
    fn set_opacity(&self, opacity: f64) { Self::set_opacity(self, opacity) }
    fn set_hide_pointer_mode(&self, mode: i32) { Self::set_hide_pointer_mode(self, mode) }
    fn set_show_dot(&self, show: bool) { Self::set_show_dot(self, show) }
    fn set_hide_typing(&self, hide: bool) { Self::set_hide_typing(self, hide) }
    fn set_allow_sleep(&self, allow: bool) { Self::set_allow_sleep(self, allow) }
    fn set_window_reactions(&self, enabled: bool) { Self::set_window_reactions(self, enabled) }
    fn set_toy(&self, toy_id: u32) { Self::set_toy(self, toy_id) }
    fn set_look_red(&self, red: bool) { Self::set_look_red(self, red) }
    fn toggle_yarn(&self) { Self::toggle_yarn(self) }
    fn trigger_meow(&self, loudness: f64) { Self::trigger_meow(self, loudness) }
}
