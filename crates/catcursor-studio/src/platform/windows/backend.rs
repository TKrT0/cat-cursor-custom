#![cfg(target_os = "windows")]

use crate::avatar::make_cursor_bgra;
use catcursor_core::ffi::{
    cat_engine_free, cat_engine_jump, cat_engine_new, cat_engine_prims, cat_engine_set_config,
    cat_engine_set_style_json, cat_engine_sparks, cat_engine_step, cat_engine_sticker,
    cat_engine_uniforms, cat_engine_yarn_grab, cat_engine_yarn_hit_test, cat_engine_yarn_remove,
    cat_engine_yarn_set_bounds, cat_engine_yarn_state, cat_engine_yarn_toss, CatConfig, CatEngine,
    CatFrameOut, CatMouseInput,
};
use catcursor_core::json::style_from_json;
use catcursor_core::powers::Spark;
use catcursor_core::style::Style;
use glow::HasContext;
use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{
    GetLastError, COLORREF, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateBitmap, CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC,
    DeleteObject, DrawTextW, EndPaint, GdiFlush, GetDC, GetMonitorInfoW, MonitorFromPoint,
    MonitorFromWindow, ReleaseDC, SelectObject, SetBkMode, SetTextColor, AC_SRC_ALPHA, AC_SRC_OVER,
    ANTIALIASED_QUALITY, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, CLIP_DEFAULT_PRECIS,
    DEFAULT_CHARSET, DEFAULT_PITCH, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_NOPREFIX,
    DT_SINGLELINE, DT_VCENTER, FF_SWISS, FW_BOLD, HBITMAP, HDC, HFONT, HMONITOR, MONITORINFO,
    MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows_sys::Win32::Graphics::OpenGL::{
    wglCreateContext, wglDeleteContext, wglGetProcAddress, wglMakeCurrent, ChoosePixelFormat,
    SetPixelFormat, HGLRC, PFD_DOUBLEBUFFER, PFD_DRAW_TO_WINDOW, PFD_MAIN_PLANE,
    PFD_SUPPORT_OPENGL, PFD_TYPE_RGBA, PIXELFORMATDESCRIPTOR,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::Threading::{CreateMutexW, GetCurrentThreadId};
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_SHIFT, VK_CONTROL, VK_LCONTROL,
    VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RCONTROL, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    VK_VOLUME_DOWN, VK_VOLUME_MUTE, VK_VOLUME_UP,
};
use windows_sys::Win32::UI::Shell::{
    SHQueryUserNotificationState, QUERY_USER_NOTIFICATION_STATE, QUNS_NOT_PRESENT,
    QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateCursor, CreateIconIndirect, CreateWindowExW, DefWindowProcW,
    DestroyCursor, DestroyWindow, DispatchMessageW, FindWindowW, GetAncestor, GetClassNameW,
    GetCursorInfo, GetCursorPos, GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindow,
    GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, PeekMessageW,
    PostMessageW, PostThreadMessageW, RegisterClassW, SetSystemCursor, SetWindowLongW,
    SetWindowPos, SetWindowsHookExW, ShowWindow, SystemParametersInfoW, TranslateMessage,
    UnhookWindowsHookEx,
    UpdateLayeredWindow, WindowFromPoint, CURSORINFO, CURSOR_SHOWING, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZESTART, GA_ROOT,
    GWL_EXSTYLE, GW_HWNDPREV, HCURSOR, HHOOK, HTTRANSPARENT, HWND_TOPMOST, ICONINFO,
    KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT, OCR_APPSTARTING, OCR_NORMAL, PM_NOREMOVE, PM_REMOVE,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_SETCURSORS,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSENDCHANGING, SWP_NOSIZE, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOWNOACTIVATE, ULW_ALPHA, WH_KEYBOARD_LL, WH_MOUSE_LL, WM_CLOSE, WM_ENDSESSION,
    WM_ERASEBKGND, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCHITTEST, WM_PAINT, WM_QUERYENDSESSION,
    WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_USER, WNDCLASSW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};

const MAX_OVERLAY_W: i32 = 1280;
const MAX_OVERLAY_H: i32 = 1280;
const YARN_SZ: i32 = 64;
const MAX_SPARKS: usize = 512;
const WS_EX_NOREDIRECTIONBITMAP: u32 = 0x0020_0000;
const IPC_CLASS: &str = "CatCursorIPCWindow";
const WM_IPC_ACTIVATE: u32 = WM_USER + 101;
const WM_IPC_QUIT: u32 = WM_USER + 102;
const WM_HOOK_SET_ACTIVE: u32 = WM_USER + 301;
const HOTKEY_TOGGLE_ID: i32 = 1;

/// Enables Per-Monitor DPI Awareness V2 at process start (including `--background` tray mode)
/// so cursor coordinates, virtual desktop bounds, and layered overlays stay pixel-exact across
/// mixed-DPI multi-monitor setups on Windows 10 (1809+) and Windows 11.
pub fn init_dpi_awareness() {
    unsafe {
        let user32 = LoadLibraryA(b"user32.dll\0".as_ptr());
        if !user32.is_null() {
            if let Some(p) = GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr()) {
                let set_ctx: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32 =
                    std::mem::transmute(p);
                // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = (DPI_AWARENESS_CONTEXT)-4
                if set_ctx((-4isize) as *mut core::ffi::c_void) != 0 {
                    return;
                }
            }
            if let Some(p) = GetProcAddress(user32, b"SetProcessDPIAware\0".as_ptr()) {
                let set_aware: unsafe extern "system" fn() -> i32 = std::mem::transmute(p);
                let _ = set_aware();
            }
        }
    }
}

type GetDpiForMonitorFn = unsafe extern "system" fn(HMONITOR, u32, *mut u32, *mut u32) -> i32;
static GET_DPI_FOR_MONITOR: OnceLock<Option<GetDpiForMonitorFn>> = OnceLock::new();

unsafe fn monitor_dpi_scale(pt: POINT) -> f64 {
    let func = *GET_DPI_FOR_MONITOR.get_or_init(|| unsafe {
        let shcore = LoadLibraryA(b"shcore.dll\0".as_ptr());
        if shcore.is_null() {
            return None;
        }
        GetProcAddress(shcore, b"GetDpiForMonitor\0".as_ptr())
            .map(|p| std::mem::transmute::<_, GetDpiForMonitorFn>(p))
    });
    if let Some(get_dpi) = func {
        let hmon = unsafe { MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST) };
        if !hmon.is_null() {
            let mut dpi_x: u32 = 96;
            let mut dpi_y: u32 = 96;
            // MDT_EFFECTIVE_DPI = 0
            if unsafe { get_dpi(hmon, 0, &mut dpi_x, &mut dpi_y) } == 0 && dpi_x >= 72 {
                return (dpi_x as f64 / 96.0).clamp(1.0, 2.5);
            }
        }
    }
    1.0
}

/// Enables 1ms multimedia timer resolution on Windows (`timeBeginPeriod(1)`) while the
/// overlay loop is active so frame pacing hits a true jitter-free 60 FPS instead of Windows'
/// default 15.625ms tick (~32 FPS with jagged superhero particle trails).
struct WinTimerResGuard {
    end_fn: Option<unsafe extern "system" fn(u32) -> u32>,
}

impl WinTimerResGuard {
    fn enable_1ms() -> Self {
        unsafe {
            let winmm = LoadLibraryA(b"winmm.dll\0".as_ptr());
            if !winmm.is_null() {
                if let (Some(begin_p), Some(end_p)) = (
                    GetProcAddress(winmm, b"timeBeginPeriod\0".as_ptr()),
                    GetProcAddress(winmm, b"timeEndPeriod\0".as_ptr()),
                ) {
                    let begin_fn: unsafe extern "system" fn(u32) -> u32 =
                        std::mem::transmute(begin_p);
                    let end_fn: unsafe extern "system" fn(u32) -> u32 =
                        std::mem::transmute(end_p);
                    if begin_fn(1) == 0 {
                        return Self {
                            end_fn: Some(end_fn),
                        };
                    }
                }
            }
        }
        Self { end_fn: None }
    }
}

impl Drop for WinTimerResGuard {
    fn drop(&mut self) {
        if let Some(end_fn) = self.end_fn.take() {
            unsafe {
                let _ = end_fn(1);
            }
        }
    }
}

/// Computes the tight screen-space overlay rectangle covering the companion, click dot, and
/// the full live superhero particle trail (expanding smoothly up to `MAX_OVERLAY_W x MAX_OVERLAY_H`
/// while always keeping the companion completely unclipped).
fn compute_overlay_rect(
    frame: &CatFrameOut,
    mouse_x: f64,
    mouse_y: f64,
    draw_dot: bool,
) -> (i32, i32, i32, i32) {
    let cat_l = frame.quad_left - 8.0;
    let cat_t = frame.quad_top - 8.0;
    let cat_r = frame.quad_left + frame.quad_width + 8.0;
    let cat_b = frame.quad_top + frame.quad_height + 8.0;

    let mut min_x = cat_l;
    let mut min_y = cat_t;
    let mut max_x = cat_r;
    let mut max_y = cat_b;

    // Leave generous room above/around/below the companion when 2D FX (Meow speech bubble,
    // Sleep Zzz, Purr hearts, Fall dizzy stars) are active so bubbles and rolling paws never clip.
    if matches!(frame.act, 5 | 11 | 12 | 14) {
        let pad_x = 56.0 * (frame.scale as f64).max(0.6);
        let pad_top = 68.0 * (frame.scale as f64).max(0.6);
        let pad_bottom = 24.0 * (frame.scale as f64).max(0.6);
        min_x -= pad_x;
        max_x += pad_x;
        min_y -= pad_top;
        max_y += pad_bottom;
    }

    if draw_dot {
        min_x = min_x.min(mouse_x - 14.0);
        min_y = min_y.min(mouse_y - 14.0);
        max_x = max_x.max(mouse_x + 14.0);
        max_y = max_y.max(mouse_y + 14.0);
    }

    if frame.spark_count > 0
        && frame.spark_bounds[2] > frame.spark_bounds[0]
        && frame.spark_bounds[3] > frame.spark_bounds[1]
    {
        min_x = min_x.min(frame.spark_bounds[0] as f64 - 8.0);
        min_y = min_y.min(frame.spark_bounds[1] as f64 - 8.0);
        max_x = max_x.max(frame.spark_bounds[2] as f64 + 8.0);
        max_y = max_y.max(frame.spark_bounds[3] as f64 + 8.0);
    }

    let mut x0 = min_x.floor() as i32;
    let mut x1 = max_x.ceil() as i32;
    if x1 - x0 > MAX_OVERLAY_W {
        let lo = cat_r.ceil() as i32 - MAX_OVERLAY_W / 2;
        let hi = (cat_l.floor() as i32 + MAX_OVERLAY_W / 2).max(lo);
        let mid = ((x0 + x1) / 2).clamp(lo, hi);
        x0 = mid - MAX_OVERLAY_W / 2;
        x1 = x0 + MAX_OVERLAY_W;
    }

    let mut y0 = min_y.floor() as i32;
    let mut y1 = max_y.ceil() as i32;
    if y1 - y0 > MAX_OVERLAY_H {
        let lo = cat_b.ceil() as i32 - MAX_OVERLAY_H / 2;
        let hi = (cat_t.floor() as i32 + MAX_OVERLAY_H / 2).max(lo);
        let mid = ((y0 + y1) / 2).clamp(lo, hi);
        y0 = mid - MAX_OVERLAY_H / 2;
        y1 = y0 + MAX_OVERLAY_H;
    }

    let raw_w = (x1 - x0).clamp(16, MAX_OVERLAY_W);
    let raw_h = (y1 - y0).clamp(16, MAX_OVERLAY_H);
    // Quantize overlay dimensions into stable buckets (minimum 384px so normal walking,
    // running, speech bubbles, and dizzy stars never trigger a swapchain resize).
    let quantize = |n: i32, max_n: i32| -> i32 {
        for &b in &[384, 640, 960] {
            if n <= b {
                return b.min(max_n);
            }
        }
        max_n
    };
    let w = quantize(raw_w, MAX_OVERLAY_W);
    let h = quantize(raw_h, MAX_OVERLAY_H);
    let cx = (x0 + x1) / 2;
    let cy = (y0 + y1) / 2;
    (cx - w / 2, cy - h / 2, w, h)
}

/// Drains any leftover `WM_QUIT` messages from the calling thread's Win32 message queue after
/// a GPUI `Application::run()` exits so re-opening the Studio window works reliably every time.
pub fn drain_thread_quit_messages() {
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while PeekMessageW(&mut msg, std::ptr::null_mut(), WM_QUIT, WM_QUIT, PM_REMOVE) != 0 {}
    }
}

/// Applies the embedded Win32 application icon (resource ID 1, `cat-cursor.ico`) to the
/// Studio window so the Windows 11 taskbar and Alt+Tab switcher display the new Cat Cursor logo.
pub fn apply_window_icon() {
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, LoadImageW, SendMessageW,
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, WM_SETICON,
    };

    unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        let target_pid = lparam as u32;
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == target_pid && IsWindowVisible(hwnd) != 0 {
                // Never touch our layered overlay / yarn / IPC windows — only Studio's window!
                let mut cls_buf = [0u16; 64];
                let len = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
                let cls = String::from_utf16_lossy(&cls_buf[..len]);
                if cls == "CatCursorOverlayWindow"
                    || cls == "CatCursorYarnWindow"
                    || cls == "CatCursorIPCWindow"
                {
                    return 1;
                }
                let hinst = GetModuleHandleW(std::ptr::null());
                let big = LoadImageW(hinst, 1usize as *const u16, IMAGE_ICON, 32, 32, LR_SHARED);
                let small = LoadImageW(
                    hinst,
                    1usize as *const u16,
                    IMAGE_ICON,
                    16,
                    16,
                    LR_SHARED | LR_DEFAULTSIZE,
                );
                if !big.is_null() {
                    SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, big as LPARAM);
                }
                if !small.is_null() {
                    SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, small as LPARAM);
                }
            }
        }
        1
    }

    unsafe {
        let pid = GetCurrentProcessId();
        EnumWindows(Some(enum_cb), pid as LPARAM);
    }
}

/// Returns `true` if `target` sits above `overlay_hwnd` in the Win32 Z-order.
unsafe fn is_window_above_overlay(overlay_hwnd: HWND, target: HWND) -> bool {
    if target.is_null() || target == overlay_hwnd {
        return false;
    }
    unsafe {
        let mut cur = GetWindow(overlay_hwnd, GW_HWNDPREV);
        for _ in 0..512 {
            if cur.is_null() {
                return false;
            }
            if cur == target {
                return true;
            }
            cur = GetWindow(cur, GW_HWNDPREV);
        }
    }
    false
}

/// Disables Windows DWM fade/zoom transition animations on our click-through layered windows.
/// Prevents AMD Radeon iGPU / MPO drivers from flashing opaque black backing planes when
/// elevated windows like Task Manager open or change visibility.
unsafe fn disable_dwm_transitions(hwnd: HWND) {
    unsafe {
        let dwmapi = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
        if !dwmapi.is_null() {
            if let Some(p) = GetProcAddress(dwmapi, b"DwmSetWindowAttribute\0".as_ptr()) {
                let set_attr: unsafe extern "system" fn(
                    HWND,
                    u32,
                    *const core::ffi::c_void,
                    u32,
                ) -> i32 = std::mem::transmute(p);
                let val: i32 = 1; // TRUE
                // DWMWA_TRANSITIONS_FORCEDISABLED = 3
                let _ = set_attr(
                    hwnd,
                    3,
                    &val as *const i32 as *const core::ffi::c_void,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
}

/// Returns `true` when Windows Task Manager (`TaskManagerWindow`, elevated UIPI) is currently
/// the foreground window. Hiding the layered overlay while Task Manager is foreground eliminates
/// AMD iGPU MPO black-background glitches across all drivers.
unsafe fn is_task_manager_foreground() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut cls_buf = [0u16; 64];
        let len = GetClassNameW(fg, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
        String::from_utf16_lossy(&cls_buf[..len]) == "TaskManagerWindow"
    }
}

fn is_windows_shell_overlay_class(cls: &str) -> bool {
    matches!(
        cls,
        "Shell_TrayWnd"
            | "Shell_SecondaryTrayWnd"
            | "TaskListThumbnailWnd"
            | "ThumbnailDeviceHelperWnd"
            | "NotifyIconOverflowWindow"
            | "TopLevelWindowForOverflowXamlIsland"
            | "XamlExplorerHostIslandWindow"
            | "MultitaskingViewFrame"
            | "TaskManagerWindow"
            | "MSTaskSwWClass"
            | "MSTaskListWClass"
            | "TrayNotifyWnd"
            | "ReBarWindow32"
    ) || cls.starts_with("TaskList")
        || cls.starts_with("Shell_")
        || cls.starts_with("MSTask")
        || cls.starts_with("NotifyIcon")
        || cls.starts_with("TopLevelWindowForOverflow")
}

/// Checks whether the pointer `pt` is currently over a Windows Shell / UIPI surface that lives in
/// a protected DWM Z-order band above normal Win32 apps (Taskbar, `TaskListThumbnailWnd` app
/// previews with the `×` close button, Start Menu, or elevated Task Manager).
/// Deliberately excludes normal right-click context menus (`#32768`, `Xaml_WindowedPopupClass`)
/// so right-clicking never hides superhero particles!
unsafe fn check_higher_band_under_cursor(
    hwnd: HWND,
    yarn_hwnd: HWND,
    yarn_visible: bool,
    pt: POINT,
    explorer_pid_cache: &mut u32,
) -> bool {
    unsafe {
        // Layer 0: If elevated Task Manager is foreground, switch cleanly to hardware Mini-Cat
        // so AMD iGPU MPO drivers never composite a black plane behind Taskmgr.exe.
        if is_task_manager_foreground() {
            return true;
        }

        // Layer 1: Direct check for the Windows 10/11 taskbar thumbnail preview popup
        static THUMB_CLS: OnceLock<Vec<u16>> = OnceLock::new();
        static TRAY_CLS: OnceLock<Vec<u16>> = OnceLock::new();
        let thumb_cls = THUMB_CLS.get_or_init(|| wide("TaskListThumbnailWnd"));
        let tray_cls = TRAY_CLS.get_or_init(|| wide("Shell_TrayWnd"));

        let thumb_hwnd = FindWindowW(thumb_cls.as_ptr(), std::ptr::null());
        if !thumb_hwnd.is_null() && IsWindowVisible(thumb_hwnd) != 0 {
            let mut tr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(thumb_hwnd, &mut tr) != 0
                && pt.x >= tr.left
                && pt.x < tr.right
                && pt.y >= tr.top
                && pt.y < tr.bottom
            {
                return true;
            }
        }

        // Refresh explorer.exe PID from Shell_TrayWnd if needed
        if *explorer_pid_cache == 0 {
            let tray_hwnd = FindWindowW(tray_cls.as_ptr(), std::ptr::null());
            if !tray_hwnd.is_null() {
                let mut pid: u32 = 0;
                GetWindowThreadProcessId(tray_hwnd, &mut pid);
                *explorer_pid_cache = pid;
            }
        }

        let hit = WindowFromPoint(pt);
        if hit.is_null() {
            return false;
        }
        let root = GetAncestor(hit, GA_ROOT);
        let target = if root.is_null() { hit } else { root };
        if target == hwnd || target == yarn_hwnd {
            return false;
        }

        let mut cls_buf = [0u16; 64];
        let len_root = GetClassNameW(target, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
        let cls_root = String::from_utf16_lossy(&cls_buf[..len_root]);

        // Never treat normal right-click context menus as taskbar occlusion (keeps particles visible!)
        if cls_root == "#32768" || cls_root == "Xaml_WindowedPopupClass" {
            return false;
        }

        // Layer 2: Any WS_EX_TOPMOST window owned by explorer.exe (taskbars, previews, tray flyouts)
        if *explorer_pid_cache != 0 {
            let mut target_pid: u32 = 0;
            GetWindowThreadProcessId(target, &mut target_pid);
            if target_pid == *explorer_pid_cache {
                let ex = GetWindowLongW(target, GWL_EXSTYLE) as u32;
                if (ex & WS_EX_TOPMOST) != 0 {
                    return true;
                }
            }
        }

        // Layer 2b: Windows 11 Quick Settings / Action Center / Notification Center / Start Menu
        // (top-level WS_EX_TOPMOST CoreWindow / ControlCenterWindow) and our Bento Tray Flyout.
        // Normal WinUI/UWP apps have root ApplicationFrameWindow without WS_EX_TOPMOST, so they
        // keep the full animated cat while Action Center / tray flyouts seamlessly show Mini-Cat.
        if cls_root == "Windows.UI.Core.CoreWindow"
            || cls_root == "ControlCenterWindow"
            || cls_root == "CatCursorTrayFlyout"
        {
            let ex = GetWindowLongW(target, GWL_EXSTYLE) as u32;
            if (ex & WS_EX_TOPMOST) != 0 {
                return true;
            }
        }

        // Layer 3: Known Windows Shell / Task Manager classes
        let mut is_shell = is_windows_shell_overlay_class(&cls_root);
        if !is_shell && hit != target {
            let len_hit = GetClassNameW(hit, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
            let cls_hit = String::from_utf16_lossy(&cls_buf[..len_hit]);
            is_shell = is_windows_shell_overlay_class(&cls_hit);
        }

        if is_shell {
            return true;
        }

        if !is_window_above_overlay(hwnd, target) {
            return false;
        }

        // Non-shell topmost window jumped above us: try raising our overlay first.
        keep_overlay_topmost(hwnd, yarn_hwnd, yarn_visible, true);
        is_window_above_overlay(hwnd, target)
    }
}

/// Raises our click-through layered overlay above the Windows taskbar (`Shell_TrayWnd`),
/// taskbar thumbnail previews (`TaskListThumbnailWnd`), popups, and all normal windows without
/// stealing focus or fighting elevated UIPI windows.
unsafe fn keep_overlay_topmost(hwnd: HWND, yarn_hwnd: HWND, yarn_visible: bool, force: bool) {
    unsafe {
        if !force {
            let above = GetWindow(hwnd, GW_HWNDPREV);
            if above.is_null() {
                return;
            }
            let mut cls_buf = [0u16; 64];
            let len = GetClassNameW(above, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
            let cls_name = String::from_utf16_lossy(&cls_buf[..len]);
            // Elevated UIPI windows like Task Manager live in a higher OS Z-order band;
            // don't churn SetWindowPos trying to climb above them.
            if cls_name == "TaskManagerWindow" {
                return;
            }
        }
        let flags =
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
        if yarn_visible && !yarn_hwnd.is_null() {
            let _ = SetWindowPos(yarn_hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
        }
        let _ = SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, flags);
    }
}

/// Dedicated WndProc for click-through layered overlay windows.
/// Suppresses GDI background erasing / painting so Windows DWM never flashes a black square
/// during UIPI / Task Manager / secure desktop transitions.
unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_NCPAINT: u32 = 0x0085;
    const WM_SETICON_MSG: u32 = 0x0080;
    match msg {
        WM_ERASEBKGND => 1,
        WM_NCPAINT | WM_SETICON_MSG => 0,
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            0
        },
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

#[derive(Clone, Debug)]
pub enum KWinEvent {
    SoundCue(i32, i32),
    ActivateWindow,
    QuitApp,
    ToggleGlobalShortcut,
    ToggleYarn,
}

static IPC_EVENTS_TX: OnceLock<Mutex<Option<Sender<KWinEvent>>>> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe extern "system" fn ipc_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_IPC_ACTIVATE => {
            if let Some(m) = IPC_EVENTS_TX.get() {
                if let Ok(g) = m.lock() {
                    if let Some(ref tx) = *g {
                        let _ = tx.send(KWinEvent::ActivateWindow);
                    }
                }
            }
            0
        }
        WM_IPC_QUIT | WM_CLOSE => {
            SystemCursorGuard::restore_all();
            if let Some(m) = IPC_EVENTS_TX.get() {
                if let Ok(g) = m.lock() {
                    if let Some(ref tx) = *g {
                        let _ = tx.send(KWinEvent::QuitApp);
                    }
                }
            }
            0
        }
        WM_QUERYENDSESSION => {
            SystemCursorGuard::restore_all();
            1
        }
        WM_ENDSESSION => {
            if wparam != 0 {
                SystemCursorGuard::restore_all();
                if let Some(m) = IPC_EVENTS_TX.get() {
                    if let Ok(g) = m.lock() {
                        if let Some(ref tx) = *g {
                            let _ = tx.send(KWinEvent::QuitApp);
                        }
                    }
                }
            }
            0
        }
        WM_HOTKEY => {
            if wparam as i32 == HOTKEY_TOGGLE_ID {
                if let Some(m) = IPC_EVENTS_TX.get() {
                    if let Ok(g) = m.lock() {
                        if let Some(ref tx) = *g {
                            let _ = tx.send(KWinEvent::ToggleGlobalShortcut);
                        }
                    }
                }
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Checks if another instance of `cat-cursor.exe` is already running.
/// Returns `true` if we should exit immediately.
pub fn handle_single_instance(
    background: bool,
    replace: bool,
    events_tx: Sender<KWinEvent>,
) -> bool {
    let cls_w = wide(IPC_CLASS);
    let mutex_w = wide("Local\\CatCursorSingleInstanceMutex");

    unsafe {
        if replace {
            let existing = FindWindowW(cls_w.as_ptr(), std::ptr::null());
            if !existing.is_null() {
                PostMessageW(existing, WM_IPC_QUIT, 0, 0);
                for _ in 0..30 {
                    std::thread::sleep(Duration::from_millis(50));
                    if FindWindowW(cls_w.as_ptr(), std::ptr::null()).is_null() {
                        break;
                    }
                }
            }
        }

        let hmutex = CreateMutexW(std::ptr::null(), 1, mutex_w.as_ptr());
        if !hmutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            if !background {
                let existing = FindWindowW(cls_w.as_ptr(), std::ptr::null());
                if !existing.is_null() {
                    PostMessageW(existing, WM_IPC_ACTIVATE, 0, 0);
                }
            }
            return true;
        }
    }

    let _ = IPC_EVENTS_TX.set(Mutex::new(Some(events_tx)));

    // Spawn hidden message window thread for single-instance IPC + global hotkey Ctrl+Alt+Shift+C
    std::thread::Builder::new()
        .name("cat-win-ipc".into())
        .spawn(move || unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let cls = wide(IPC_CLASS);
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(ipc_wnd_proc),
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
            let _ = RegisterHotKey(
                hwnd,
                HOTKEY_TOGGLE_ID,
                MOD_CONTROL | MOD_ALT | MOD_SHIFT,
                b'C' as u32,
            );

            let mut msg: MSG = std::mem::zeroed();
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnregisterHotKey(hwnd, HOTKEY_TOGGLE_ID);
            let _ = DestroyWindow(hwnd);
        })
        .ok();

    false
}

// ============================================================================
// Shared global input hook state (low-level mouse, keyboard, and window events)
// ============================================================================

struct HookInputState {
    left_down: AtomicBool,
    right_down: AtomicBool,
    middle_down: AtomicBool,
    left_clicks: AtomicU32,
    right_clicks: AtomicU32,
    middle_clicks: AtomicU32,
    scroll_ticks: AtomicI32,
    typing_events: AtomicU32,
    volume_events: AtomicU32,
    win_dragging: AtomicBool,
    win_minimized: AtomicU32,
    win_restored: AtomicU32,
}

static HOOK_STATE: OnceLock<HookInputState> = OnceLock::new();

fn hook_state() -> &'static HookInputState {
    HOOK_STATE.get_or_init(|| HookInputState {
        left_down: AtomicBool::new(false),
        right_down: AtomicBool::new(false),
        middle_down: AtomicBool::new(false),
        left_clicks: AtomicU32::new(0),
        right_clicks: AtomicU32::new(0),
        middle_clicks: AtomicU32::new(0),
        scroll_ticks: AtomicI32::new(0),
        typing_events: AtomicU32::new(0),
        volume_events: AtomicU32::new(0),
        win_dragging: AtomicBool::new(false),
        win_minimized: AtomicU32::new(0),
        win_restored: AtomicU32::new(0),
    })
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let hs = hook_state();
        match wparam as u32 {
            WM_LBUTTONDOWN => {
                hs.left_down.store(true, Ordering::Relaxed);
                hs.left_clicks.fetch_add(1, Ordering::Relaxed);
            }
            WM_LBUTTONUP => {
                hs.left_down.store(false, Ordering::Relaxed);
            }
            WM_RBUTTONDOWN => {
                hs.right_down.store(true, Ordering::Relaxed);
                hs.right_clicks.fetch_add(1, Ordering::Relaxed);
            }
            WM_RBUTTONUP => {
                hs.right_down.store(false, Ordering::Relaxed);
            }
            WM_MBUTTONDOWN => {
                hs.middle_down.store(true, Ordering::Relaxed);
                hs.middle_clicks.fetch_add(1, Ordering::Relaxed);
            }
            WM_MBUTTONUP => {
                hs.middle_down.store(false, Ordering::Relaxed);
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
                let info = unsafe { &*(lparam as *const MSLLHOOKSTRUCT) };
                let delta = ((info.mouseData >> 16) as i16) as i32;
                let dir = if delta >= 0 { 1 } else { -1 };
                hs.scroll_ticks.fetch_add(dir, Ordering::Relaxed);
            }
            _ => {}
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn kbd_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && (wparam as u32 == WM_KEYDOWN || wparam as u32 == WM_SYSKEYDOWN) {
        let info = unsafe { &*(lparam as *const KBDLLHOOKSTRUCT) };
        let vk = info.vkCode as u16;
        let hs = hook_state();
        if vk == VK_VOLUME_UP || vk == VK_VOLUME_DOWN || vk == VK_VOLUME_MUTE {
            hs.volume_events.fetch_add(1, Ordering::Relaxed);
        } else if !matches!(
            vk,
            VK_SHIFT
                | VK_LSHIFT
                | VK_RSHIFT
                | VK_CONTROL
                | VK_LCONTROL
                | VK_RCONTROL
                | VK_MENU
                | VK_LMENU
                | VK_RMENU
                | VK_LWIN
                | VK_RWIN
        ) {
            hs.typing_events.fetch_add(1, Ordering::Relaxed);
        }
    }
    unsafe { CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam) }
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _thread: u32,
    _time: u32,
) {
    let hs = hook_state();
    match event {
        EVENT_SYSTEM_MOVESIZESTART => hs.win_dragging.store(true, Ordering::Relaxed),
        EVENT_SYSTEM_MOVESIZEEND => hs.win_dragging.store(false, Ordering::Relaxed),
        EVENT_SYSTEM_MINIMIZESTART => {
            hs.win_minimized.fetch_add(1, Ordering::Relaxed);
        }
        EVENT_SYSTEM_MINIMIZEEND => {
            hs.win_restored.fetch_add(1, Ordering::Relaxed);
        }
        _ => {}
    }
}

/// Dedicated zero-blocking thread owning `WH_MOUSE_LL`, `WH_KEYBOARD_LL`, and `SetWinEventHook`.
/// Keeping low-level hooks off the sleeping/rendering overlay thread eliminates all Windows mouse
/// input stalls ("static/jittery mousepad" feel), and unhooking completely while disabled or inside
/// fullscreen Steam games guarantees 0.00ms added input latency.
struct WinHookThread {
    tid: u32,
    active: bool,
}

impl WinHookThread {
    fn spawn() -> Self {
        let (tx, rx) = std::sync::mpsc::sync_channel::<u32>(1);
        std::thread::Builder::new()
            .name("cat-win-hooks".into())
            .spawn(move || unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
                // Force creation of this thread's Win32 message queue before exposing its TID.
                let mut msg: MSG = std::mem::zeroed();
                let _ = PeekMessageW(&mut msg, std::ptr::null_mut(), WM_USER, WM_USER, PM_NOREMOVE);
                let _ = tx.send(GetCurrentThreadId());

                let mut mouse_hook: HHOOK = std::ptr::null_mut();
                let mut kbd_hook: HHOOK = std::ptr::null_mut();
                let mut win_hook: HWINEVENTHOOK = std::ptr::null_mut();

                while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                    if msg.message == WM_HOOK_SET_ACTIVE {
                        if msg.wParam != 0 {
                            if mouse_hook.is_null() {
                                mouse_hook =
                                    SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hinst, 0);
                            }
                            if kbd_hook.is_null() {
                                kbd_hook =
                                    SetWindowsHookExW(WH_KEYBOARD_LL, Some(kbd_hook_proc), hinst, 0);
                            }
                            if win_hook.is_null() {
                                win_hook = SetWinEventHook(
                                    EVENT_SYSTEM_MOVESIZESTART,
                                    EVENT_SYSTEM_MINIMIZEEND,
                                    std::ptr::null_mut(),
                                    Some(win_event_proc),
                                    0,
                                    0,
                                    0, // WINEVENT_OUTOFCONTEXT
                                );
                            }
                        } else {
                            if !win_hook.is_null() {
                                UnhookWinEvent(win_hook);
                                win_hook = std::ptr::null_mut();
                            }
                            if !mouse_hook.is_null() {
                                UnhookWindowsHookEx(mouse_hook);
                                mouse_hook = std::ptr::null_mut();
                            }
                            if !kbd_hook.is_null() {
                                UnhookWindowsHookEx(kbd_hook);
                                kbd_hook = std::ptr::null_mut();
                            }
                            let hs = hook_state();
                            hs.left_down.store(false, Ordering::Relaxed);
                            hs.right_down.store(false, Ordering::Relaxed);
                            hs.middle_down.store(false, Ordering::Relaxed);
                            hs.win_dragging.store(false, Ordering::Relaxed);
                        }
                        continue;
                    }
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }

                if !win_hook.is_null() {
                    UnhookWinEvent(win_hook);
                }
                if !mouse_hook.is_null() {
                    UnhookWindowsHookEx(mouse_hook);
                }
                if !kbd_hook.is_null() {
                    UnhookWindowsHookEx(kbd_hook);
                }
            })
            .ok();

        let tid = rx.recv().unwrap_or(0);
        Self { tid, active: false }
    }

    fn set_active(&mut self, active: bool) {
        if self.active == active || self.tid == 0 {
            return;
        }
        self.active = active;
        unsafe {
            let _ = PostThreadMessageW(
                self.tid,
                WM_HOOK_SET_ACTIVE,
                usize::from(active),
                0,
            );
        }
    }
}

impl Drop for WinHookThread {
    fn drop(&mut self) {
        if self.tid != 0 {
            unsafe {
                let _ = PostThreadMessageW(self.tid, WM_QUIT, 0, 0);
            }
            self.tid = 0;
        }
    }
}

// ============================================================================
// Safe System Cursor Guard (Native / Transparent / 48x48 Hardware Mini-Cat)
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
enum WinCursorMode {
    Native,
    Hidden(i32),
    MiniCat(i32, u64), // (hide_mode, style_rev)
}

unsafe fn create_hcursor_from_bgra(bgra: &[u8], size: i32, hot_x: u32, hot_y: u32) -> HCURSOR {
    unsafe {
        let screen_dc = GetDC(std::ptr::null_mut());
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size, // top-down DIB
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
        let mask_len = ((size as usize * size as usize) + 7) / 8;
        let mask_zeros = vec![0u8; mask_len];
        let mask_bmp: HBITMAP =
            CreateBitmap(size, size, 1, 1, mask_zeros.as_ptr() as *const core::ffi::c_void);
        let ii = ICONINFO {
            fIcon: 0, // Cursor (uses xHotspot / yHotspot)
            xHotspot: hot_x,
            yHotspot: hot_y,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hcur = CreateIconIndirect(&ii) as HCURSOR;
        DeleteObject(color_bmp as *mut _);
        DeleteObject(mask_bmp as *mut _);
        ReleaseDC(std::ptr::null_mut(), screen_dc);
        hcur
    }
}

struct SystemCursorGuard {
    mode: WinCursorMode,
}

impl SystemCursorGuard {
    fn new() -> Self {
        Self {
            mode: WinCursorMode::Native,
        }
    }

    fn is_hidden(&self) -> bool {
        matches!(self.mode, WinCursorMode::Hidden(_))
    }

    fn is_mini_cat(&self) -> bool {
        matches!(self.mode, WinCursorMode::MiniCat(_, _))
    }

    fn sync(&mut self, want: WinCursorMode, style: &Style) {
        if self.mode == want {
            return;
        }
        let prev_level = match self.mode {
            WinCursorMode::Native => 0,
            WinCursorMode::Hidden(m) | WinCursorMode::MiniCat(m, _) => m,
        };
        let next_level = match want {
            WinCursorMode::Native => 0,
            WinCursorMode::Hidden(m) | WinCursorMode::MiniCat(m, _) => m,
        };
        // Only call SPI_SETCURSORS when returning to Native or dropping OCR_APPSTARTING (2 -> 1);
        // switching directly between Hidden <-> MiniCat replaces OCR_NORMAL atomically with 0 flicker!
        if next_level == 0 || (prev_level >= 2 && next_level < 2) {
            Self::restore_all();
        }
        match want {
            WinCursorMode::Native => {}
            WinCursorMode::Hidden(m) => unsafe {
                let and_mask = [0xFFu8; 128];
                let xor_mask = [0x00u8; 128];
                let hinst = GetModuleHandleW(std::ptr::null());
                let ids: &[u32] = if m >= 2 {
                    &[OCR_NORMAL, OCR_APPSTARTING]
                } else {
                    &[OCR_NORMAL]
                };
                for &id in ids {
                    let cur = CreateCursor(
                        hinst,
                        0,
                        0,
                        32,
                        32,
                        and_mask.as_ptr() as *const core::ffi::c_void,
                        xor_mask.as_ptr() as *const core::ffi::c_void,
                    );
                    if !cur.is_null() && SetSystemCursor(cur, id) == 0 {
                        DestroyCursor(cur);
                    }
                }
            },
            WinCursorMode::MiniCat(m, _) => unsafe {
                let bgra = make_cursor_bgra(style);
                let ids: &[u32] = if m >= 2 {
                    &[OCR_NORMAL, OCR_APPSTARTING]
                } else {
                    &[OCR_NORMAL]
                };
                for &id in ids {
                    let cur = create_hcursor_from_bgra(&bgra, 48, 5, 5);
                    if !cur.is_null() && SetSystemCursor(cur, id) == 0 {
                        DestroyCursor(cur);
                    }
                }
            },
        }
        self.mode = want;
    }

    fn restore_all() {
        unsafe {
            let _ = SystemParametersInfoW(SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
        }
    }
}

impl Drop for SystemCursorGuard {
    fn drop(&mut self) {
        if self.mode != WinCursorMode::Native {
            Self::restore_all();
            self.mode = WinCursorMode::Native;
        }
    }
}

// ============================================================================
// Native Windows 10/11 DirectComposition Presenter (WS_EX_NOREDIRECTIONBITMAP)
// Bypasses legacy GDI UpdateLayeredWindow redirection bitmaps completely so
// Windows 11 DWM / MPO / WinUI transitions can NEVER turn the overlay into an
// opaque black or white rectangle.
// ============================================================================

struct DCompPresenter {
    device: windows::Win32::Graphics::Direct3D11::ID3D11Device,
    factory: windows::Win32::Graphics::Dxgi::IDXGIFactory2,
    context: windows::Win32::Graphics::Direct3D11::ID3D11DeviceContext,
    dcomp: windows::Win32::Graphics::DirectComposition::IDCompositionDevice,
    _target: windows::Win32::Graphics::DirectComposition::IDCompositionTarget,
    visual: windows::Win32::Graphics::DirectComposition::IDCompositionVisual,
    swap_chain: windows::Win32::Graphics::Dxgi::IDXGISwapChain1,
    w: i32,
    h: i32,
}

impl DCompPresenter {
    fn new(hwnd: HWND, init_w: i32, init_h: i32) -> Option<Self> {
        use windows::core::Interface;
        use windows::Win32::Foundation::HWND as WinHwnd;
        use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP};
        use windows::Win32::Graphics::Direct3D11::{
            D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            D3D11_SDK_VERSION,
        };
        use windows::Win32::Graphics::DirectComposition::{
            DCompositionCreateDevice, IDCompositionDevice,
        };
        use windows::Win32::Graphics::Dxgi::Common::{
            DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
        };
        use windows::Win32::Graphics::Dxgi::{
            IDXGIDevice, IDXGIFactory2, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
            DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
        };

        unsafe {
            let mut dev: Option<ID3D11Device> = None;
            let mut ctx: Option<ID3D11DeviceContext> = None;
            let hr = D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                windows::Win32::Foundation::HMODULE(std::ptr::null_mut()),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            );
            if hr.is_err() {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_WARP,
                    windows::Win32::Foundation::HMODULE(std::ptr::null_mut()),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut dev),
                    None,
                    Some(&mut ctx),
                )
                .ok()?;
            }
            let device = dev?;
            let context = ctx?;
            let dxgi_device: IDXGIDevice = device.cast().ok()?;
            let adapter = dxgi_device.GetAdapter().ok()?;
            let factory: IDXGIFactory2 = adapter.GetParent().ok()?;

            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: init_w.max(16) as u32,
                Height: init_h.max(16) as u32,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };
            let swap_chain = factory
                .CreateSwapChainForComposition(&device, &desc, None)
                .ok()?;

            let dcomp: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device).ok()?;
            let target = dcomp.CreateTargetForHwnd(WinHwnd(hwnd), true).ok()?;
            let visual = dcomp.CreateVisual().ok()?;
            visual.SetContent(&swap_chain).ok()?;
            target.SetRoot(&visual).ok()?;
            dcomp.Commit().ok()?;

            Some(Self {
                device,
                factory,
                context,
                dcomp,
                _target: target,
                visual,
                swap_chain,
                w: init_w.max(16),
                h: init_h.max(16),
            })
        }
    }

    fn present(&mut self, w: i32, h: i32, src_bgra: &[u8], src_stride_bytes: u32) -> bool {
        use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
        use windows::Win32::Graphics::Dxgi::Common::{
            DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
        };
        use windows::Win32::Graphics::Dxgi::{
            DXGI_PRESENT, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
            DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
        };

        let w = w.clamp(16, MAX_OVERLAY_W);
        let h = h.clamp(16, MAX_OVERLAY_H);
        unsafe {
            let mut resized = false;
            if w != self.w || h != self.h {
                self.context.ClearState();
                self.context.Flush();
                let ok = self
                    .swap_chain
                    .ResizeBuffers(
                        2,
                        w as u32,
                        h as u32,
                        DXGI_FORMAT_B8G8R8A8_UNORM,
                        DXGI_SWAP_CHAIN_FLAG(0),
                    )
                    .is_ok();
                if !ok {
                    // Fallback: recreate composition swapchain cleanly at the new bucket size
                    let desc = DXGI_SWAP_CHAIN_DESC1 {
                        Width: w as u32,
                        Height: h as u32,
                        Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        Stereo: false.into(),
                        SampleDesc: DXGI_SAMPLE_DESC {
                            Count: 1,
                            Quality: 0,
                        },
                        BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                        BufferCount: 2,
                        Scaling: DXGI_SCALING_STRETCH,
                        SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                        AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                        Flags: 0,
                    };
                    let Ok(new_sc) =
                        self.factory
                            .CreateSwapChainForComposition(&self.device, &desc, None)
                    else {
                        return false;
                    };
                    if self.visual.SetContent(&new_sc).is_err() {
                        return false;
                    }
                    self.swap_chain = new_sc;
                }
                self.w = w;
                self.h = h;
                resized = true;
            }
            let Ok(backbuf) = self.swap_chain.GetBuffer::<ID3D11Texture2D>(0) else {
                return false;
            };
            self.context.UpdateSubresource(
                &backbuf,
                0,
                None,
                src_bgra.as_ptr() as *const core::ffi::c_void,
                src_stride_bytes,
                0,
            );
            drop(backbuf);
            if self.swap_chain.Present(0, DXGI_PRESENT(0)).is_err() {
                return false;
            }
            if resized {
                let _ = self.dcomp.Commit();
            }
            true
        }
    }
}

// ============================================================================
// Overlay WGL Offscreen Renderer -> DirectComposition / UpdateLayeredWindow
// ============================================================================

struct OverlayGl {
    dummy_hwnd: HWND,
    dummy_hdc: HDC,
    hglrc: HGLRC,
    gl: glow::Context,
    program: glow::Program,
    spark_program: glow::Program,
    dot_program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    prims_tex: glow::Texture,
    sparks_tex: glow::Texture,
    fbo: glow::Framebuffer,
    color_tex: glow::Texture,
    u_mvp: Option<glow::UniformLocation>,
    u_uniforms: Option<glow::UniformLocation>,
    u_bounds: Option<glow::UniformLocation>,
    u_prims_tex: Option<glow::UniformLocation>,
    u_alpha: Option<glow::UniformLocation>,
    u_spark_mvp: Option<glow::UniformLocation>,
    u_spark_tex: Option<glow::UniformLocation>,
    u_spark_alpha: Option<glow::UniformLocation>,
    u_dot_mvp: Option<glow::UniformLocation>,
    u_dot_radius: Option<glow::UniformLocation>,
    u_dot_alpha: Option<glow::UniformLocation>,
    spark_verts: Vec<f32>,
    readback: Vec<u8>,
}

unsafe fn compile_gl_program(
    gl: &glow::Context,
    vert_body: &str,
    frag_body: &str,
) -> Option<glow::Program> {
    let vert_src = format!("#version 330 core\n{vert_body}");
    let frag_src = format!("#version 330 core\n{frag_body}");
    unsafe {
        let vs = gl.create_shader(glow::VERTEX_SHADER).ok()?;
        gl.shader_source(vs, &vert_src);
        gl.compile_shader(vs);
        if !gl.get_shader_compile_status(vs) {
            gl.delete_shader(vs);
            return None;
        }
        let fs = gl.create_shader(glow::FRAGMENT_SHADER).ok()?;
        gl.shader_source(fs, &frag_src);
        gl.compile_shader(fs);
        if !gl.get_shader_compile_status(fs) {
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            return None;
        }
        let prog = gl.create_program().ok()?;
        gl.attach_shader(prog, vs);
        gl.attach_shader(prog, fs);
        gl.link_program(prog);
        gl.delete_shader(vs);
        gl.delete_shader(fs);
        if !gl.get_program_link_status(prog) {
            gl.delete_program(prog);
            return None;
        }
        Some(prog)
    }
}

impl OverlayGl {
    fn init() -> Option<Self> {
        unsafe {
            let hinst = GetModuleHandleW(std::ptr::null());
            let cls = wide("CatCursorOverlayWGL");
            let wc = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(DefWindowProcW),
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
            let dummy_hwnd = CreateWindowExW(
                0,
                cls.as_ptr(),
                cls.as_ptr(),
                WS_POPUP,
                0,
                0,
                16,
                16,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            if dummy_hwnd.is_null() {
                return None;
            }
            let dummy_hdc = GetDC(dummy_hwnd);
            let pfd = PIXELFORMATDESCRIPTOR {
                nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
                nVersion: 1,
                dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
                iPixelType: PFD_TYPE_RGBA,
                cColorBits: 32,
                cRedBits: 0,
                cRedShift: 0,
                cGreenBits: 0,
                cGreenShift: 0,
                cBlueBits: 0,
                cBlueShift: 0,
                cAlphaBits: 8,
                cAlphaShift: 0,
                cAccumBits: 0,
                cAccumRedBits: 0,
                cAccumGreenBits: 0,
                cAccumBlueBits: 0,
                cAccumAlphaBits: 0,
                cDepthBits: 0,
                cStencilBits: 0,
                cAuxBuffers: 0,
                iLayerType: PFD_MAIN_PLANE as u8,
                bReserved: 0,
                dwLayerMask: 0,
                dwVisibleMask: 0,
                dwDamageMask: 0,
            };
            let pf = ChoosePixelFormat(dummy_hdc, &pfd);
            if pf == 0 || SetPixelFormat(dummy_hdc, pf, &pfd) == 0 {
                ReleaseDC(dummy_hwnd, dummy_hdc);
                DestroyWindow(dummy_hwnd);
                return None;
            }
            let hglrc = wglCreateContext(dummy_hdc);
            if hglrc.is_null() || wglMakeCurrent(dummy_hdc, hglrc) == 0 {
                if !hglrc.is_null() {
                    wglDeleteContext(hglrc);
                }
                ReleaseDC(dummy_hwnd, dummy_hdc);
                DestroyWindow(dummy_hwnd);
                return None;
            }

            let opengl32 = LoadLibraryA(b"opengl32.dll\0".as_ptr());
            let gl = glow::Context::from_loader_function(|name| {
                let Ok(cname) = CString::new(name) else {
                    return std::ptr::null();
                };
                if let Some(p) = wglGetProcAddress(cname.as_ptr() as *const u8) {
                    let addr = p as usize;
                    if addr > 3 && addr != usize::MAX {
                        return addr as *const _;
                    }
                }
                if !opengl32.is_null() {
                    if let Some(p) = GetProcAddress(opengl32, cname.as_ptr() as *const u8) {
                        return p as *const _;
                    }
                }
                std::ptr::null()
            });

            let program = compile_gl_program(
                &gl,
                include_str!("../../../../../shaders/cat.vert"),
                include_str!("../../../../../shaders/cat.frag"),
            )?;
            let spark_program = compile_gl_program(
                &gl,
                include_str!("../../../../../shaders/spark.vert"),
                include_str!("../../../../../shaders/spark.frag"),
            )?;
            let dot_program = compile_gl_program(
                &gl,
                include_str!("../../../../../shaders/cat.vert"),
                include_str!("../../../../../shaders/dot.frag"),
            )?;

            let u_mvp = gl.get_uniform_location(program, "modelViewProjectionMatrix");
            let u_uniforms = gl.get_uniform_location(program, "u");
            let u_bounds = gl.get_uniform_location(program, "uBounds");
            let u_prims_tex = gl.get_uniform_location(program, "uPrimsTex");
            let u_alpha = gl.get_uniform_location(program, "uAlpha");

            let u_spark_mvp = gl.get_uniform_location(spark_program, "modelViewProjectionMatrix");
            let u_spark_tex = gl.get_uniform_location(spark_program, "uSparksTex");
            let u_spark_alpha = gl.get_uniform_location(spark_program, "uAlpha");

            let u_dot_mvp = gl.get_uniform_location(dot_program, "modelViewProjectionMatrix");
            let u_dot_radius = gl.get_uniform_location(dot_program, "uRadius");
            let u_dot_alpha = gl.get_uniform_location(dot_program, "uAlpha");

            let vao = gl.create_vertex_array().ok()?;
            let vbo = gl.create_buffer().ok()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);

            let prims_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(prims_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA32F as i32,
                5,
                96,
                0,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(None),
            );

            let sparks_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(sparks_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA32F as i32,
                3,
                MAX_SPARKS as i32,
                0,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(None),
            );

            let color_tex = gl.create_texture().ok()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(color_tex));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                MAX_OVERLAY_W,
                MAX_OVERLAY_H,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );

            let fbo = gl.create_framebuffer().ok()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(color_tex),
                0,
            );
            if gl.check_framebuffer_status(glow::FRAMEBUFFER) != glow::FRAMEBUFFER_COMPLETE {
                return None;
            }
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);

            Some(Self {
                dummy_hwnd,
                dummy_hdc,
                hglrc,
                gl,
                program,
                spark_program,
                dot_program,
                vao,
                vbo,
                prims_tex,
                sparks_tex,
                fbo,
                color_tex,
                u_mvp,
                u_uniforms,
                u_bounds,
                u_prims_tex,
                u_alpha,
                u_spark_mvp,
                u_spark_tex,
                u_spark_alpha,
                u_dot_mvp,
                u_dot_radius,
                u_dot_alpha,
                spark_verts: Vec::with_capacity(MAX_SPARKS * 24),
                readback: vec![0u8; (MAX_OVERLAY_W * MAX_OVERLAY_H * 4) as usize],
            })
        }
    }

    /// Renders superhero particles, companion body, and click guide dot in exact screen coordinates
    /// into the top-left `draw_w x draw_h` sub-rectangle of our `MAX_OVERLAY_W`-strided premultiplied
    /// BGRA8 DIB ready for Win32 UpdateLayeredWindow.
    #[allow(clippy::too_many_arguments)]
    fn render_frame(
        &mut self,
        engine: *const CatEngine,
        frame: &CatFrameOut,
        win_left: f32,
        win_top: f32,
        draw_w: i32,
        draw_h: i32,
        mouse_x: f32,
        mouse_y: f32,
        draw_dot: bool,
        opacity: f32,
        dst_bgra: &mut [u8],
    ) -> bool {
        let draw_w = draw_w.clamp(16, MAX_OVERLAY_W);
        let draw_h = draw_h.clamp(16, MAX_OVERLAY_H);
        let read_len = (draw_w as usize) * (draw_h as usize) * 4;
        unsafe {
            if wglMakeCurrent(self.dummy_hdc, self.hglrc) == 0 {
                return false;
            }
            let gl = &self.gl;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.viewport(0, 0, draw_w, draw_h);
            gl.enable(glow::SCISSOR_TEST);
            gl.scissor(0, 0, draw_w, draw_h);
            gl.color_mask(true, true, true, true);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            let fw = draw_w as f32;
            let fh = draw_h as f32;
            // Ortho mapping screen coords [win_left..win_left+fw] -> [-1..+1],
            // [win_top..win_top+fh] -> [-1..+1] so glReadPixels row 0 is win_top (zero Y-flip).
            let mvp: [f32; 16] = [
                2.0 / fw,
                0.0,
                0.0,
                0.0,
                0.0,
                2.0 / fh,
                0.0,
                0.0,
                0.0,
                0.0,
                -1.0,
                0.0,
                -(2.0 * win_left + fw) / fw,
                -(2.0 * win_top + fh) / fh,
                0.0,
                1.0,
            ];
            let alpha = (frame.alpha * opacity).clamp(0.0, 1.0);

            gl.bind_vertex_array(Some(self.vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));

            // 1. Batched superhero particle sparks (lightning, fire, ice, quake, shadow, stars)
            if frame.spark_count > 0 && alpha > 0.005 {
                let s_ptr = cat_engine_sparks(engine);
                let count = (frame.spark_count as usize).min(MAX_SPARKS);
                if !s_ptr.is_null() && count > 0 {
                    let sparks = std::slice::from_raw_parts(s_ptr, count);
                    let spark_bytes = std::slice::from_raw_parts(
                        s_ptr as *const u8,
                        count * std::mem::size_of::<Spark>(),
                    );
                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.sparks_tex));
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        3,
                        count as i32,
                        glow::RGBA,
                        glow::FLOAT,
                        glow::PixelUnpackData::Slice(Some(spark_bytes)),
                    );

                    self.spark_verts.clear();
                    for (i, sp) in sparks.iter().enumerate() {
                        let (ax, ay, bx, by) = (sp.ab[0], sp.ab[1], sp.ab[2], sp.ab[3]);
                        let mut dx = bx - ax;
                        let mut dy = by - ay;
                        let len = dx.hypot(dy);
                        if len > 0.001 {
                            dx /= len;
                            dy /= len;
                        } else {
                            dx = 1.0;
                            dy = 0.0;
                        }
                        let r = sp.shape[0].max(sp.shape[1]);
                        let pad = if sp.shape[2] < 0.5 {
                            r * 4.0 + 3.0
                        } else {
                            r * 1.5 + 2.0
                        };
                        let nx = -dy;
                        let ny = dx;
                        let idx_f = i as f32;

                        let corner = |cx: f32, cy: f32| -> (f32, f32) {
                            let base_x = if cx > 0.0 { bx } else { ax };
                            let base_y = if cx > 0.0 { by } else { ay };
                            (
                                base_x + dx * cx * pad + nx * cy * pad,
                                base_y + dy * cx * pad + ny * cy * pad,
                            )
                        };
                        let p0 = corner(-1.0, -1.0);
                        let p1 = corner(1.0, -1.0);
                        let p2 = corner(1.0, 1.0);
                        let p3 = corner(-1.0, 1.0);
                        self.spark_verts.extend_from_slice(&[
                            p0.0, p0.1, idx_f, 0.0,
                            p1.0, p1.1, idx_f, 0.0,
                            p2.0, p2.1, idx_f, 0.0,
                            p0.0, p0.1, idx_f, 0.0,
                            p2.0, p2.1, idx_f, 0.0,
                            p3.0, p3.1, idx_f, 0.0,
                        ]);
                    }

                    let vbytes = std::slice::from_raw_parts(
                        self.spark_verts.as_ptr() as *const u8,
                        self.spark_verts.len() * std::mem::size_of::<f32>(),
                    );
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, vbytes, glow::STREAM_DRAW);
                    gl.use_program(Some(self.spark_program));
                    gl.uniform_matrix_4_f32_slice(self.u_spark_mvp.as_ref(), false, &mvp);
                    gl.uniform_1_i32(self.u_spark_tex.as_ref(), 0);
                    gl.uniform_1_f32(self.u_spark_alpha.as_ref(), alpha);
                    gl.draw_arrays(glow::TRIANGLES, 0, (count * 6) as i32);
                }
            }

            // 2. Companion character SDF body at exact KWin screen quad (skip when in Sticker mode)
            if frame.is_picture == 0 && frame.prim_count > 0 && alpha > 0.005 {
                let u_ptr = cat_engine_uniforms(engine);
                let p_ptr = cat_engine_prims(engine);
                if !u_ptr.is_null() && !p_ptr.is_null() {
                    let mut u = *u_ptr;
                    let qw = frame.quad_width as f32;
                    let qh = frame.quad_height as f32;
                    u.view[0] = frame.scale;
                    u.view[1] = qh;

                    gl.active_texture(glow::TEXTURE0);
                    gl.bind_texture(glow::TEXTURE_2D, Some(self.prims_tex));
                    let count = (frame.prim_count as i32).min(96);
                    let prim_bytes = std::slice::from_raw_parts(
                        p_ptr as *const u8,
                        (count as usize) * std::mem::size_of::<catcursor_core::rig::Prim>(),
                    );
                    gl.tex_sub_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        0,
                        0,
                        5,
                        count,
                        glow::RGBA,
                        glow::FLOAT,
                        glow::PixelUnpackData::Slice(Some(prim_bytes)),
                    );

                    let l = frame.quad_left as f32;
                    let t = frame.quad_top as f32;
                    let r = l + qw;
                    let b = t + qh;
                    let cat_verts: [f32; 24] = [
                        l, t, 0.0, 0.0,
                        r, t, qw,  0.0,
                        r, b, qw,  qh,
                        l, t, 0.0, 0.0,
                        r, b, qw,  qh,
                        l, b, 0.0, qh,
                    ];
                    let cbytes = std::slice::from_raw_parts(
                        cat_verts.as_ptr() as *const u8,
                        std::mem::size_of_val(&cat_verts),
                    );
                    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, cbytes, glow::STREAM_DRAW);

                    gl.use_program(Some(self.program));
                    gl.uniform_matrix_4_f32_slice(self.u_mvp.as_ref(), false, &mvp);
                    let u_floats = std::slice::from_raw_parts(&u.view[0] as *const f32, 64);
                    gl.uniform_4_f32_slice(self.u_uniforms.as_ref(), u_floats);
                    gl.uniform_4_f32(
                        self.u_bounds.as_ref(),
                        frame.canvas_bounds[0],
                        frame.canvas_bounds[1],
                        frame.canvas_bounds[2],
                        frame.canvas_bounds[3],
                    );
                    gl.uniform_1_i32(self.u_prims_tex.as_ref(), 0);
                    gl.uniform_1_f32(self.u_alpha.as_ref(), alpha);
                    gl.draw_arrays(glow::TRIANGLES, 0, 6);
                }
            }

            // 3. Click guide dot at exact pointer tip
            if draw_dot && alpha > 0.005 {
                let rad = 10.0f32;
                let dl = mouse_x - rad;
                let dt = mouse_y - rad;
                let dr = mouse_x + rad;
                let db = mouse_y + rad;
                let dot_verts: [f32; 24] = [
                    dl, dt, -rad, -rad,
                    dr, dt,  rad, -rad,
                    dr, db,  rad,  rad,
                    dl, dt, -rad, -rad,
                    dr, db,  rad,  rad,
                    dl, db, -rad,  rad,
                ];
                let dbytes = std::slice::from_raw_parts(
                    dot_verts.as_ptr() as *const u8,
                    std::mem::size_of_val(&dot_verts),
                );
                gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, dbytes, glow::STREAM_DRAW);
                gl.use_program(Some(self.dot_program));
                gl.uniform_matrix_4_f32_slice(self.u_dot_mvp.as_ref(), false, &mvp);
                gl.uniform_1_f32(self.u_dot_radius.as_ref(), 4.2);
                gl.uniform_1_f32(self.u_dot_alpha.as_ref(), alpha);
                gl.draw_arrays(glow::TRIANGLES, 0, 6);
            }

            gl.bind_vertex_array(None);
            gl.disable(glow::SCISSOR_TEST);
            gl.pixel_store_i32(glow::PACK_ALIGNMENT, 4);
            gl.read_pixels(
                0,
                0,
                draw_w,
                draw_h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut self.readback[..read_len])),
            );
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }

        // Premultiplied RGBA -> strictly clamped premultiplied BGRA into the MAX_OVERLAY_W-strided DIB.
        // Clamping RGB <= A guarantees DWM UpdateLayeredWindow never overflows into opaque black
        // artifacts on drivers or during Task Manager / UIPI compositing switches.
        let row_bytes = (draw_w as usize) * 4;
        let dst_stride = (MAX_OVERLAY_W as usize) * 4;
        for y in 0..(draw_h as usize) {
            let src_row = &self.readback[y * row_bytes..(y + 1) * row_bytes];
            let dst_row = &mut dst_bgra[y * dst_stride..y * dst_stride + row_bytes];
            for (src, dst) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
                let a = src[3];
                dst[0] = src[2].min(a);
                dst[1] = src[1].min(a);
                dst[2] = src[0].min(a);
                dst[3] = a;
            }
        }
        true
    }
}

impl Drop for OverlayGl {
    fn drop(&mut self) {
        unsafe {
            let _ = wglMakeCurrent(self.dummy_hdc, self.hglrc);
            self.gl.delete_framebuffer(self.fbo);
            self.gl.delete_texture(self.color_tex);
            self.gl.delete_texture(self.prims_tex);
            self.gl.delete_texture(self.sparks_tex);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_vertex_array(self.vao);
            self.gl.delete_program(self.program);
            self.gl.delete_program(self.spark_program);
            self.gl.delete_program(self.dot_program);
            let _ = wglMakeCurrent(std::ptr::null_mut(), std::ptr::null_mut());
            let _ = wglDeleteContext(self.hglrc);
            let _ = ReleaseDC(self.dummy_hwnd, self.dummy_hdc);
            let _ = DestroyWindow(self.dummy_hwnd);
        }
    }
}

// ============================================================================
// Desktop Overlay Bridge (same interface as Linux KWinBridge)
// ============================================================================

struct WinOverlayConfig {
    enabled: bool,
    style_json: String,
    says_text: String,
    size_percent: f64,
    opacity: f64,
    hide_pointer_mode: i32,
    show_dot: bool,
    hide_typing: bool,
    allow_sleep: bool,
    window_reactions: bool,
    toy: u32,
    look_red: bool,
    pending_yarn_toggle: bool,
    pending_meow: Option<f64>,
    style_dirty: bool,
    cfg_dirty: bool,
    re_enabled: bool,
    stopping: bool,
}

pub struct KWinBridge {
    state: Arc<Mutex<WinOverlayConfig>>,
}

impl KWinBridge {
    pub fn new(events_tx: Sender<KWinEvent>) -> Arc<Self> {
        let state = Arc::new(Mutex::new(WinOverlayConfig {
            enabled: true,
            style_json: String::new(),
            says_text: "MEOW!".into(),
            size_percent: 72.0,
            opacity: 1.0,
            hide_pointer_mode: 1,
            show_dot: true,
            hide_typing: true,
            allow_sleep: true,
            window_reactions: true,
            toy: 2,
            look_red: true,
            pending_yarn_toggle: false,
            pending_meow: None,
            style_dirty: false,
            cfg_dirty: true,
            re_enabled: true,
            stopping: false,
        }));

        // Guarantee system cursor restoration if the process ever panics
        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            SystemCursorGuard::restore_all();
            prev_hook(info);
        }));

        let st_thread = state.clone();
        std::thread::Builder::new()
            .name("cat-win-overlay".into())
            .spawn(move || run_win_overlay_loop(st_thread, events_tx))
            .ok();

        Arc::new(Self { state })
    }

    pub fn is_effect_loaded(&self) -> bool {
        true
    }

    pub fn debug_state(&self) -> String {
        "v5-fullmouse-win32-native".into()
    }

    pub fn load_effect(&self) -> bool {
        true
    }

    pub fn unload_effect(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.enabled = false;
            st.stopping = true;
        }
        SystemCursorGuard::restore_all();
    }

    pub fn set_enabled(&self, enabled: bool) {
        if let Ok(mut st) = self.state.lock() {
            let turned_on = enabled && !st.enabled;
            st.enabled = enabled;
            if enabled {
                if turned_on {
                    st.re_enabled = true;
                }
                st.cfg_dirty = true;
                st.style_dirty = true;
            } else {
                SystemCursorGuard::restore_all();
            }
        }
    }

    pub fn set_style_json(&self, json: &str) {
        if let Ok(mut st) = self.state.lock() {
            st.style_json = json.to_string();
            st.style_dirty = true;
        }
    }

    pub fn set_says_text(&self, says: &str) {
        if let Ok(mut st) = self.state.lock() {
            st.says_text = says.to_string();
        }
    }

    pub fn set_size(&self, percent: f64) {
        if let Ok(mut st) = self.state.lock() {
            st.size_percent = percent;
            st.cfg_dirty = true;
        }
    }

    pub fn set_opacity(&self, opacity: f64) {
        if let Ok(mut st) = self.state.lock() {
            st.opacity = opacity;
            st.cfg_dirty = true;
        }
    }

    pub fn set_hide_pointer_mode(&self, mode: i32) {
        if let Ok(mut st) = self.state.lock() {
            st.hide_pointer_mode = mode.clamp(0, 2);
            st.cfg_dirty = true;
        }
    }

    pub fn set_show_dot(&self, show: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.show_dot = show;
            st.cfg_dirty = true;
        }
    }

    pub fn set_hide_typing(&self, hide: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.hide_typing = hide;
            st.cfg_dirty = true;
        }
    }

    pub fn set_allow_sleep(&self, allow: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.allow_sleep = allow;
            st.cfg_dirty = true;
        }
    }

    pub fn set_window_reactions(&self, enabled: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.window_reactions = enabled;
        }
    }

    pub fn set_toy(&self, toy_id: u32) {
        if let Ok(mut st) = self.state.lock() {
            st.toy = toy_id;
            st.cfg_dirty = true;
        }
    }

    pub fn set_look_red(&self, red: bool) {
        if let Ok(mut st) = self.state.lock() {
            st.look_red = red;
        }
    }

    pub fn toggle_yarn(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.pending_yarn_toggle = true;
        }
    }

    pub fn trigger_meow(&self, loudness: f64) {
        if let Ok(mut st) = self.state.lock() {
            st.pending_meow = Some(loudness);
        }
    }
}

impl Drop for KWinBridge {
    fn drop(&mut self) {
        self.unload_effect();
    }
}

// ============================================================================
// Native 2D FX & Sticker Overlay Renderer (Speech Bubble "Dice", Zzz, Hearts,
// Dizzy Stars, Tap Marks & Custom Picture/Emoji Stickers)
// ============================================================================

const TEXT_SCRATCH_W: i32 = 320;
const TEXT_SCRATCH_H: i32 = 96;

struct Win2dFx {
    text_dc: HDC,
    text_bmp: HBITMAP,
    text_old_bmp: *mut core::ffi::c_void,
    text_bits: *mut core::ffi::c_void,
    cached_img_path: String,
    cached_img_rgba: Option<(u32, u32, Vec<u8>)>,
}

impl Win2dFx {
    unsafe fn new(screen_dc: HDC) -> Self {
        let (text_dc, text_bmp, text_old_bmp, text_bits) =
            unsafe { create_top_down_dib(screen_dc, TEXT_SCRATCH_W, TEXT_SCRATCH_H) };
        Self {
            text_dc,
            text_bmp,
            text_old_bmp,
            text_bits,
            cached_img_path: String::new(),
            cached_img_rgba: None,
        }
    }

    fn blend_over_dib(
        dst: &mut [u8],
        draw_w: i32,
        draw_h: i32,
        x: i32,
        y: i32,
        sr: f32,
        sg: f32,
        sb: f32,
        sa: f32,
    ) {
        if x < 0 || y < 0 || x >= draw_w || y >= draw_h || sa <= 0.002 {
            return;
        }
        let a = sa.clamp(0.0, 1.0);
        let inv = 1.0 - a;
        let idx = ((y as usize) * (MAX_OVERLAY_W as usize) + (x as usize)) * 4;
        if idx + 3 >= dst.len() {
            return;
        }
        let db = dst[idx] as f32 / 255.0;
        let dg = dst[idx + 1] as f32 / 255.0;
        let dr = dst[idx + 2] as f32 / 255.0;
        let da = dst[idx + 3] as f32 / 255.0;

        let out_a = (a + da * inv).clamp(0.0, 1.0);
        let out_r = (sr * a + dr * inv).clamp(0.0, out_a);
        let out_g = (sg * a + dg * inv).clamp(0.0, out_a);
        let out_b = (sb * a + db * inv).clamp(0.0, out_a);

        let ua = (out_a * 255.0).round() as u8;
        dst[idx] = ((out_b * 255.0).round() as u8).min(ua);
        dst[idx + 1] = ((out_g * 255.0).round() as u8).min(ua);
        dst[idx + 2] = ((out_r * 255.0).round() as u8).min(ua);
        dst[idx + 3] = ua;
    }

    fn draw_comic_oval(
        dst: &mut [u8],
        draw_w: i32,
        draw_h: i32,
        cx: f32,
        cy: f32,
        rx: f32,
        ry: f32,
        border: f32,
        alpha: f32,
    ) {
        let min_x = ((cx - rx - border - 2.0).floor() as i32).max(0);
        let max_x = ((cx + rx + border + 2.0).ceil() as i32).min(draw_w - 1);
        let min_y = ((cy - ry - border - 2.0).floor() as i32).max(0);
        let max_y = ((cy + ry + border + 2.0).ceil() as i32).min(draw_h - 1);
        let rmin = rx.min(ry).max(1.0);
        for py in min_y..=max_y {
            let dy = (py as f32 + 0.5 - cy) / ry.max(1.0);
            for px in min_x..=max_x {
                let dx = (px as f32 + 0.5 - cx) / rx.max(1.0);
                let d_px = (dx.hypot(dy) - 1.0) * rmin;
                let outer_a = (0.5 - (d_px - border * 0.5) / 1.15).clamp(0.0, 1.0);
                if outer_a <= 0.002 {
                    continue;
                }
                let inner_a = (0.5 - (d_px + border * 0.5) / 1.15).clamp(0.0, 1.0);
                // Crisp #141414 comic outline + pure #FFFFFF fill
                let sr = 0.08 + 0.92 * inner_a;
                let sg = 0.08 + 0.92 * inner_a;
                let sb = 0.08 + 0.92 * inner_a;
                Self::blend_over_dib(dst, draw_w, draw_h, px, py, sr, sg, sb, outer_a * alpha);
            }
        }
    }

    fn draw_line_halo(
        dst: &mut [u8],
        draw_w: i32,
        draw_h: i32,
        ax: f32,
        ay: f32,
        bx: f32,
        by: f32,
        radius: f32,
        alpha: f32,
    ) {
        let pad = radius + 2.5;
        let min_x = (ax.min(bx) - pad).floor() as i32;
        let max_x = (ax.max(bx) + pad).ceil() as i32;
        let min_y = (ay.min(by) - pad).floor() as i32;
        let max_y = (ay.max(by) + pad).ceil() as i32;
        let bax = bx - ax;
        let bay = by - ay;
        let denom = (bax * bax + bay * bay).max(1e-4);
        for py in min_y.max(0)..=max_y.min(draw_h - 1) {
            let y = py as f32 + 0.5;
            for px in min_x.max(0)..=max_x.min(draw_w - 1) {
                let x = px as f32 + 0.5;
                let t = (((x - ax) * bax + (y - ay) * bay) / denom).clamp(0.0, 1.0);
                let d = (x - (ax + bax * t)).hypot(y - (ay + bay * t));
                let halo_a = (0.5 - (d - (radius + 1.2)) / 1.1).clamp(0.0, 1.0);
                if halo_a > 0.002 {
                    Self::blend_over_dib(
                        dst,
                        draw_w,
                        draw_h,
                        px,
                        py,
                        0.98,
                        0.98,
                        0.97,
                        halo_a * alpha * 0.85,
                    );
                }
                let core_a = (0.5 - (d - radius) / 1.0).clamp(0.0, 1.0);
                if core_a > 0.002 {
                    Self::blend_over_dib(dst, draw_w, draw_h, px, py, 0.10, 0.10, 0.10, core_a * alpha);
                }
            }
        }
    }

    fn draw_heart(
        dst: &mut [u8],
        draw_w: i32,
        draw_h: i32,
        cx: f32,
        cy: f32,
        r: f32,
        col: [f32; 3],
        alpha: f32,
    ) {
        let pad = r * 1.55 + 2.5;
        let min_x = ((cx - pad).floor() as i32).max(0);
        let max_x = ((cx + pad).ceil() as i32).min(draw_w - 1);
        let min_y = ((cy - pad).floor() as i32).max(0);
        let max_y = ((cy + pad).ceil() as i32).min(draw_h - 1);
        let inv_r = 1.0 / r.max(1.0);
        for py in min_y..=max_y {
            let qy = -(py as f32 + 0.5 - cy) * inv_r + 0.25;
            for px in min_x..=max_x {
                let qx = (px as f32 + 0.5 - cx).abs() * inv_r;
                // Analytic heart SDF approximation
                let d_unit = if qy + qx > 1.0 {
                    ((qx - 0.25).hypot(qy - 0.75) - 0.3535) * r
                } else {
                    let t = (0.5 * (qx + qy)).max(0.0);
                    let d1 = qx.hypot(qy - 1.0);
                    let d2 = (qx - t).hypot(qy - t);
                    let sgn = if qx - qy < 0.0 { -1.0 } else { 1.0 };
                    d1.min(d2) * sgn * r
                };
                let halo_a = (0.5 - (d_unit - 1.4) / 1.1).clamp(0.0, 1.0);
                if halo_a > 0.002 {
                    Self::blend_over_dib(dst, draw_w, draw_h, px, py, 0.98, 0.98, 0.97, halo_a * alpha);
                }
                let fill_a = (0.5 - d_unit / 1.0).clamp(0.0, 1.0);
                if fill_a > 0.002 {
                    Self::blend_over_dib(
                        dst,
                        draw_w,
                        draw_h,
                        px,
                        py,
                        col[0],
                        col[1],
                        col[2],
                        fill_a * alpha,
                    );
                }
            }
        }
    }

    fn draw_star(
        dst: &mut [u8],
        draw_w: i32,
        draw_h: i32,
        cx: f32,
        cy: f32,
        r: f32,
        col: [f32; 3],
        alpha: f32,
    ) {
        let pad = r + 3.0;
        let min_x = ((cx - pad).floor() as i32).max(0);
        let max_x = ((cx + pad).ceil() as i32).min(draw_w - 1);
        let min_y = ((cy - pad).floor() as i32).max(0);
        let max_y = ((cy + pad).ceil() as i32).min(draw_h - 1);
        let inv_r = 1.0 / r.max(1.0);
        for py in min_y..=max_y {
            let ay = (py as f32 + 0.5 - cy).abs() * inv_r;
            for px in min_x..=max_x {
                let ax = (px as f32 + 0.5 - cx).abs() * inv_r;
                let d_unit = (ax.sqrt() + ay.sqrt() - 1.0) * r;
                let halo_a = (0.5 - (d_unit - 1.3) / 1.1).clamp(0.0, 1.0);
                if halo_a > 0.002 {
                    Self::blend_over_dib(dst, draw_w, draw_h, px, py, 0.98, 0.98, 0.97, halo_a * alpha);
                }
                let fill_a = (0.5 - d_unit / 1.0).clamp(0.0, 1.0);
                if fill_a > 0.002 {
                    Self::blend_over_dib(
                        dst,
                        draw_w,
                        draw_h,
                        px,
                        py,
                        col[0],
                        col[1],
                        col[2],
                        fill_a * alpha,
                    );
                }
            }
        }
    }

    /// Renders crisp full-Unicode text via GDI grayscale antialiasing onto the scratch DIB, then
    /// composites it with mathematically valid premultiplied alpha onto `dst` (zero GDI alpha bugs!).
    #[allow(clippy::too_many_arguments)]
    unsafe fn measure_and_draw_text(
        &self,
        text: &str,
        face: &str,
        px_height: i32,
        dst: &mut [u8],
        draw_w: i32,
        draw_h: i32,
        cx: f32,
        cy: f32,
        col: [f32; 3],
        halo: Option<[f32; 3]>,
        alpha: f32,
    ) -> (i32, i32) {
        if self.text_bits.is_null() || text.is_empty() || px_height < 6 {
            return (0, 0);
        }
        unsafe {
            let face_w = wide(face);
            let text_w = wide(text);
            let font: HFONT = CreateFontW(
                -px_height,
                0,
                0,
                0,
                FW_BOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                face_w.as_ptr(),
            );
            if font.is_null() {
                return (0, 0);
            }
            let old_font = SelectObject(self.text_dc, font as *mut _);
            SetBkMode(self.text_dc, TRANSPARENT as i32);
            SetTextColor(self.text_dc, 0x00FF_FFFF as COLORREF);

            let mut rc = RECT {
                left: 0,
                top: 0,
                right: TEXT_SCRATCH_W - 8,
                bottom: TEXT_SCRATCH_H - 8,
            };
            let char_len = (text_w.len() as i32 - 1).max(0);
            DrawTextW(
                self.text_dc,
                text_w.as_ptr(),
                char_len,
                &mut rc,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            let tw = (rc.right - rc.left + 6).clamp(8, TEXT_SCRATCH_W);
            let th = (rc.bottom - rc.top + 6).clamp(8, TEXT_SCRATCH_H);

            // Clear only the used region of scratch DIB to pure black
            let src_slice = std::slice::from_raw_parts_mut(
                self.text_bits as *mut u8,
                (TEXT_SCRATCH_W * TEXT_SCRATCH_H * 4) as usize,
            );
            for y in 0..(th as usize) {
                let row = y * (TEXT_SCRATCH_W as usize) * 4;
                src_slice[row..row + (tw as usize) * 4].fill(0);
            }

            let mut draw_rc = RECT {
                left: 0,
                top: 0,
                right: tw,
                bottom: th,
            };
            DrawTextW(
                self.text_dc,
                text_w.as_ptr(),
                char_len,
                &mut draw_rc,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            );

            SelectObject(self.text_dc, old_font);
            DeleteObject(font as *mut _);

            let ox = (cx - tw as f32 * 0.5).round() as i32;
            let oy = (cy - th as f32 * 0.5).round() as i32;

            if let Some(hcol) = halo {
                for y in 0..th {
                    for x in 0..tw {
                        let sidx = ((y as usize) * (TEXT_SCRATCH_W as usize) + (x as usize)) * 4;
                        let cov = src_slice[sidx + 1] as f32 / 255.0;
                        if cov > 0.12 {
                            for dy in -1..=1 {
                                for dx in -1..=1 {
                                    Self::blend_over_dib(
                                        dst,
                                        draw_w,
                                        draw_h,
                                        ox + x + dx,
                                        oy + y + dy,
                                        hcol[0],
                                        hcol[1],
                                        hcol[2],
                                        cov * alpha * 0.85,
                                    );
                                }
                            }
                        }
                    }
                }
            }

            for y in 0..th {
                for x in 0..tw {
                    let sidx = ((y as usize) * (TEXT_SCRATCH_W as usize) + (x as usize)) * 4;
                    let cov = src_slice[sidx + 1] as f32 / 255.0;
                    if cov > 0.01 {
                        Self::blend_over_dib(
                            dst,
                            draw_w,
                            draw_h,
                            ox + x,
                            oy + y,
                            col[0],
                            col[1],
                            col[2],
                            cov * alpha,
                        );
                    }
                }
            }
            (tw, th)
        }
    }

    unsafe fn measure_text_width(&self, text: &str, px_height: i32) -> f32 {
        if text.is_empty() || px_height < 6 {
            return 40.0;
        }
        unsafe {
            let face_w = wide("Segoe UI");
            let text_w = wide(text);
            let font: HFONT = CreateFontW(
                -px_height,
                0,
                0,
                0,
                FW_BOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                ANTIALIASED_QUALITY as u32,
                (DEFAULT_PITCH | FF_SWISS) as u32,
                face_w.as_ptr(),
            );
            if font.is_null() {
                return (text.chars().count() as f32) * (px_height as f32 * 0.62);
            }
            let old_font = SelectObject(self.text_dc, font as *mut _);
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: TEXT_SCRATCH_W,
                bottom: TEXT_SCRATCH_H,
            };
            let char_len = (text_w.len() as i32 - 1).max(0);
            DrawTextW(
                self.text_dc,
                text_w.as_ptr(),
                char_len,
                &mut rc,
                DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX,
            );
            SelectObject(self.text_dc, old_font);
            DeleteObject(font as *mut _);
            (rc.right - rc.left) as f32
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn paint_all(
        &mut self,
        engine: *const CatEngine,
        frame: &CatFrameOut,
        style: &Style,
        says: &str,
        win_left: i32,
        win_top: i32,
        draw_w: i32,
        draw_h: i32,
        opacity: f32,
        dst: &mut [u8],
    ) {
        let base_alpha = (frame.alpha * opacity).clamp(0.0, 1.0);
        if base_alpha <= 0.005 {
            return;
        }

        let sc = frame.scale.max(0.25);
        let to_local = |cx: f32, cy: f32| -> (f32, f32) {
            (
                (frame.quad_left as f32 + cx * sc) - win_left as f32,
                (frame.quad_top as f32 + (220.0 - cy) * sc) - win_top as f32,
            )
        };

        // 0. Picture / Emoji sticker mode body (since SDF rig is skipped when is_picture != 0)
        if frame.is_picture != 0 {
            let st = unsafe { cat_engine_sticker(engine) };
            let (sh_cx, sh_cy) = to_local(122.0, 50.0);
            let sh_rx = 30.0 * st.shadow_sx * sc;
            let sh_ry = 8.0 * sc;
            let smin_x = ((sh_cx - sh_rx - 2.0).floor() as i32).max(0);
            let smax_x = ((sh_cx + sh_rx + 2.0).ceil() as i32).min(draw_w - 1);
            let smin_y = ((sh_cy - sh_ry - 2.0).floor() as i32).max(0);
            let smax_y = ((sh_cy + sh_ry + 2.0).ceil() as i32).min(draw_h - 1);
            for py in smin_y..=smax_y {
                let dy = (py as f32 + 0.5 - sh_cy) / sh_ry.max(1.0);
                for px in smin_x..=smax_x {
                    let dx = (px as f32 + 0.5 - sh_cx) / sh_rx.max(1.0);
                    let d = dx.hypot(dy);
                    if d < 1.0 {
                        let a = (1.0 - d * d) * 0.16 * base_alpha;
                        Self::blend_over_dib(dst, draw_w, draw_h, px, py, 0.0, 0.0, 0.0, a);
                    }
                }
            }

            let (cx, cy) = to_local(120.0 + st.x, 58.0 + st.y + 34.0);
            let want_path = style.image_file.as_deref().unwrap_or("");
            if want_path != self.cached_img_path {
                self.cached_img_path = want_path.to_string();
                self.cached_img_rgba = if !want_path.is_empty() {
                    image::open(want_path).ok().map(|im| {
                        let rgba = im.to_rgba8();
                        (rgba.width(), rgba.height(), rgba.into_raw())
                    })
                } else {
                    None
                };
            }

            if let Some((iw, ih, ref buf)) = self.cached_img_rgba {
                let d_px = 78.0 * sc;
                let fit = (d_px / (iw.max(1) as f32)).min(d_px / (ih.max(1) as f32));
                let hw = (iw as f32) * fit * 0.5 * st.sx.abs().max(0.2);
                let hh = (ih as f32) * fit * 0.5 * st.sy.abs().max(0.2);
                let cos_r = (-st.rot).cos();
                let sin_r = (-st.rot).sin();
                let rad = hw.hypot(hh) + 2.0;
                let min_x = ((cx - rad).floor() as i32).max(0);
                let max_x = ((cx + rad).ceil() as i32).min(draw_w - 1);
                let min_y = ((cy - rad).floor() as i32).max(0);
                let max_y = ((cy + rad).ceil() as i32).min(draw_h - 1);
                for py in min_y..=max_y {
                    let ry = py as f32 + 0.5 - cy;
                    for px in min_x..=max_x {
                        let rx = px as f32 + 0.5 - cx;
                        let lx = rx * cos_r + ry * sin_r;
                        let ly = -rx * sin_r + ry * cos_r;
                        let u = (lx / hw.max(1.0)) * 0.5 + 0.5;
                        let v = (ly / hh.max(1.0)) * 0.5 + 0.5;
                        if (0.0..1.0).contains(&u) && (0.0..1.0).contains(&v) {
                            let sx = ((u * (iw as f32)) as u32).min(iw - 1);
                            let sy = ((v * (ih as f32)) as u32).min(ih - 1);
                            let idx = ((sy * iw + sx) * 4) as usize;
                            let a = (buf[idx + 3] as f32 / 255.0) * base_alpha;
                            if a > 0.01 {
                                Self::blend_over_dib(
                                    dst,
                                    draw_w,
                                    draw_h,
                                    px,
                                    py,
                                    buf[idx] as f32 / 255.0,
                                    buf[idx + 1] as f32 / 255.0,
                                    buf[idx + 2] as f32 / 255.0,
                                    a,
                                );
                            }
                        }
                    }
                }
            } else {
                let emoji = if style.emoji.is_empty() {
                    "🐸"
                } else {
                    style.emoji.as_str()
                };
                let fh = (54.0 * sc * st.sy.abs().clamp(0.5, 1.5)).round() as i32;
                let r = 34.0 * sc;
                Self::draw_comic_oval(dst, draw_w, draw_h, cx, cy, r, r, 2.2 * sc, base_alpha);
                unsafe {
                    let _ = self.measure_and_draw_text(
                        emoji,
                        "Segoe UI Emoji",
                        fh.clamp(16, 76),
                        dst,
                        draw_w,
                        draw_h,
                        cx,
                        cy,
                        [0.12, 0.12, 0.12],
                        None,
                        base_alpha,
                    );
                }
            }
        }

        if frame.fx_active == 0 {
            return;
        }

        let t = frame.anim_t;
        let accent = [
            frame.accent_rgba[0],
            frame.accent_rgba[1],
            frame.accent_rgba[2],
        ];

        match frame.act {
            // Tap marks on left / right / both paw clicks
            7 | 8 | 9 => {
                let k = (t - 0.09) / 0.3;
                if k > 0.0 && k < 1.0 {
                    let dir = frame.anim_heading;
                    let base = (dir.sin() * 0.42).atan2(dir.cos());
                    let a = (1.0 - k) * base_alpha;
                    for i in -2..=2 {
                        let g = base + (i as f32) * 0.5;
                        let r0 = 9.0 + 7.0 * k;
                        let r1 = r0 + 7.0 * (1.0 - k * 0.6);
                        let ux = g.cos();
                        let uy = g.sin() * 0.75;
                        let (ax, ay) = to_local(frame.paw_x + ux * r0, frame.paw_y + uy * r0);
                        let (bx, by) = to_local(frame.paw_x + ux * r1, frame.paw_y + uy * r1);
                        Self::draw_line_halo(dst, draw_w, draw_h, ax, ay, bx, by, 1.1 * sc, a);
                    }
                }
            }
            // Sleeping Zzz
            5 => {
                if t > 1.2 {
                    for i in 0..3 {
                        let k = ((t - 1.2) / 2.7 + (i as f32) / 3.0) % 1.0;
                        let x = frame.head_x + 12.0 + 17.0 * k + (k * 7.0).sin() * 2.0;
                        let y = frame.ear_top_y + 2.0 + 36.0 * k;
                        let (lx, ly) = to_local(x, y);
                        let a = (k * 6.0).min(1.0) * (1.0 - k) * base_alpha;
                        let fh = ((11.0 + 11.0 * k) * sc).round() as i32;
                        unsafe {
                            let _ = self.measure_and_draw_text(
                                "Z",
                                "Segoe UI",
                                fh.clamp(10, 42),
                                dst,
                                draw_w,
                                draw_h,
                                lx,
                                ly,
                                [0.15, 0.15, 0.15],
                                Some([0.98, 0.98, 0.97]),
                                a,
                            );
                        }
                    }
                }
            }
            // Comic speech bubble ("MEOW!" / custom "Dice" word)
            14 => {
                let pop = (t / 0.13).min(1.0);
                let out = ((t - 0.88) / 0.22).max(0.0);
                let k = (if pop < 1.0 { pop * 1.12 } else { 1.0 }) * (1.0 - out * 0.35);
                let size = (0.62 + 0.5 * frame.anim_loudness) * k;
                let a = (1.0 - out).clamp(0.0, 1.0) * base_alpha;
                if size > 0.05 && a > 0.01 {
                    let side = if frame.anim_heading.cos() > 0.2 { 1.0 } else { -1.0 };
                    let txt = if says.trim().is_empty() { "MEOW!" } else { says };
                    let font_px = (20.0 * sc * size).round().clamp(11.0, 46.0) as i32;
                    let text_w = unsafe { self.measure_text_width(txt, font_px) };
                    let bw = (text_w + 26.0 * sc * size).max(58.0 * sc * size);
                    let bh = 32.0 * sc * size;
                    let cx_canvas = frame.head_x + side * 26.0;
                    let cy_canvas = frame.ear_top_y + 26.0;
                    let (bcx, bcy) = to_local(cx_canvas, cy_canvas);

                    // Two small leading thought dots under the comic oval
                    let d1x = bcx - side * 14.0 * sc * size;
                    let d1y = bcy + 22.0 * sc * size;
                    let d2x = bcx - side * 18.0 * sc * size;
                    let d2y = bcy + 30.0 * sc * size;
                    Self::draw_comic_oval(
                        dst,
                        draw_w,
                        draw_h,
                        d2x,
                        d2y,
                        2.8 * sc * size,
                        2.3 * sc * size,
                        1.7 * sc * size,
                        a,
                    );
                    Self::draw_comic_oval(
                        dst,
                        draw_w,
                        draw_h,
                        d1x,
                        d1y,
                        4.4 * sc * size,
                        3.7 * sc * size,
                        1.9 * sc * size,
                        a,
                    );
                    // Main speech bubble oval + crisp bold "Dice" text
                    let wob_y = (t * 18.0).sin() * 1.4 * sc * size;
                    Self::draw_comic_oval(
                        dst,
                        draw_w,
                        draw_h,
                        bcx,
                        bcy + wob_y,
                        bw * 0.5,
                        bh * 0.5,
                        2.6 * sc * size,
                        a,
                    );
                    unsafe {
                        let _ = self.measure_and_draw_text(
                            txt,
                            "Segoe UI",
                            font_px,
                            dst,
                            draw_w,
                            draw_h,
                            bcx,
                            bcy + wob_y,
                            [0.05, 0.05, 0.05],
                            None,
                            a,
                        );
                    }
                }
            }
            // Purr rising hearts
            12 => {
                for i in 0..4 {
                    let k = t / 1.5 - (i as f32) * 0.16;
                    if k <= 0.0 || k >= 1.0 {
                        continue;
                    }
                    let side = if i % 2 == 0 { 1.0 } else { -1.0 };
                    let x = frame.head_x + side * (17.0 + (i as f32) * 4.0) + (k * 8.0).sin() * 2.0;
                    let y = frame.ear_top_y - 8.0 + 34.0 * k;
                    let (lx, ly) = to_local(x, y);
                    let a = (1.0 - k * k) * base_alpha;
                    let r = (5.5 + ((i % 3) as f32) * 1.6) * sc;
                    Self::draw_heart(dst, draw_w, draw_h, lx, ly, r, accent, a);
                }
            }
            // Fall orbiting dizzy stars
            11 => {
                if t > 0.8 {
                    let fade =
                        ((t - 0.8) * 5.0).min(1.0) * ((2.6 - t) * 4.0).clamp(0.0, 1.0) * base_alpha;
                    if fade > 0.01 {
                        for i in 0..5 {
                            let g = (i as f32) / 5.0 * std::f32::consts::TAU + t * 4.0;
                            let x = frame.head_x + g.cos() * 23.0;
                            let y = frame.head_y + 27.0 + g.sin() * 7.0;
                            let (lx, ly) = to_local(x, y);
                            let r = (4.8 - g.sin()) * sc;
                            Self::draw_star(dst, draw_w, draw_h, lx, ly, r, accent, fade);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

impl Drop for Win2dFx {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.text_dc, self.text_old_bmp);
            DeleteObject(self.text_bmp as *mut _);
            DeleteDC(self.text_dc);
        }
    }
}

/// Renders the interactive desktop ball of yarn (64x64 premultiplied BGRA) matching `Cat2D::paintYarnBall`.
fn render_yarn_ball_bgra(dst: &mut [u8], spin: f64, red_look: bool) {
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
    for i in 0..=16 {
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
        tail_pts[i] = (x, y);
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

    for py in 0..YARN_SZ {
        let y = py as f32 + 0.5;
        for px in 0..YARN_SZ {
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
                // Subtle spherical shading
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
                    // Arch curve approximating QPainterPath quadTo(-r, -(y-5)) -> (0, -(y+7)) -> (0.7r, -(y-3))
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

            let idx = ((py * YARN_SZ + px) * 4) as usize;
            let a = (col[3].clamp(0.0, 1.0) * 255.0).round() as u8;
            let r = ((col[0].clamp(0.0, 1.0) * 255.0).round() as u8).min(a);
            let g = ((col[1].clamp(0.0, 1.0) * 255.0).round() as u8).min(a);
            let b = ((col[2].clamp(0.0, 1.0) * 255.0).round() as u8).min(a);
            dst[idx] = b;
            dst[idx + 1] = g;
            dst[idx + 2] = r;
            dst[idx + 3] = a;
        }
    }
}

/// Returns `true` when the companion should automatically hide itself and restore the native
/// cursor: exclusive/borderless fullscreen games on the cursor's current monitor, fullscreen
/// video players, screen lock, or any app that hides the system cursor.
unsafe fn is_windows_suppressed(our_overlay_hwnd: HWND, yarn_hwnd: HWND, cursor_pt: POINT) -> bool {
    unsafe {
        // 1. Official Windows notification state (exclusive D3D/Vulkan fullscreen games, lock screen)
        let mut quns: QUERY_USER_NOTIFICATION_STATE = 0;
        if SHQueryUserNotificationState(&mut quns) == 0 {
            if matches!(
                quns,
                QUNS_NOT_PRESENT | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
            ) {
                return true;
            }
        }

        // 2. Active game or media player hid the mouse cursor (ShowCursor(FALSE))
        let mut ci: CURSORINFO = std::mem::zeroed();
        ci.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
        if GetCursorInfo(&mut ci) != 0 && (ci.flags & CURSOR_SHOWING) == 0 {
            return true;
        }

        // 3. Multi-monitor aware borderless fullscreen check:
        //    Only suppress if the foreground fullscreen window is on the SAME monitor as the cursor!
        let fg = GetForegroundWindow();
        if !fg.is_null() && fg != our_overlay_hwnd && fg != yarn_hwnd {
            let mut cls_buf = [0u16; 64];
            let len = GetClassNameW(fg, cls_buf.as_mut_ptr(), cls_buf.len() as i32) as usize;
            let cls_name = String::from_utf16_lossy(&cls_buf[..len]);
            let is_shell = matches!(
                cls_name.as_str(),
                "Progman"
                    | "WorkerW"
                    | "Shell_TrayWnd"
                    | "Shell_SecondaryTrayWnd"
                    | "TaskListThumbnailWnd"
                    | "NotifyIconOverflowWindow"
                    | "TopLevelWindowForOverflowXamlIsland"
                    | "MultitaskingViewFrame"
                    | "Xaml_WindowedPopupClass"
                    | "Windows.UI.Core.CoreWindow"
                    | "ApplicationFrameWindow"
                    | "TaskManagerWindow"
                    | "Zed::Window"
            ) || cls_name.starts_with("CatCursor");

            if !is_shell {
                let fg_mon = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
                let cur_mon = MonitorFromPoint(cursor_pt, MONITOR_DEFAULTTONEAREST);
                if !fg_mon.is_null() && fg_mon == cur_mon {
                    let mut wr = RECT {
                        left: 0,
                        top: 0,
                        right: 0,
                        bottom: 0,
                    };
                    if GetWindowRect(fg, &mut wr) != 0 {
                        let mut mi: MONITORINFO = std::mem::zeroed();
                        mi.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                        if GetMonitorInfoW(fg_mon, &mut mi) != 0 {
                            let mr = mi.rcMonitor;
                            if wr.left <= mr.left
                                && wr.top <= mr.top
                                && wr.right >= mr.right
                                && wr.bottom >= mr.bottom
                            {
                                return true;
                            }
                        }
                    }
                }
            }
        }

        false
    }
}

unsafe fn create_top_down_dib(
    screen_dc: HDC,
    w: i32,
    h: i32,
) -> (HDC, HBITMAP, *mut core::ffi::c_void, *mut core::ffi::c_void) {
    unsafe {
        let mem_dc = CreateCompatibleDC(screen_dc);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down DIB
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
        let mut dib_bits: *mut core::ffi::c_void = std::ptr::null_mut();
        let hbmp: HBITMAP = CreateDIBSection(
            screen_dc,
            &bmi,
            DIB_RGB_COLORS,
            &mut dib_bits,
            std::ptr::null_mut(),
            0,
        );
        if !dib_bits.is_null() {
            std::ptr::write_bytes(dib_bits as *mut u8, 0, (w * h * 4) as usize);
        }
        let old_bmp = SelectObject(mem_dc, hbmp as *mut _);
        (mem_dc, hbmp, old_bmp, dib_bits)
    }
}

fn run_win_overlay_loop(state: Arc<Mutex<WinOverlayConfig>>, events_tx: Sender<KWinEvent>) {
    let _timer_guard = WinTimerResGuard::enable_1ms();
    let engine = cat_engine_new();
    let mut overlay_gl = OverlayGl::init();
    let mut cursor_guard = SystemCursorGuard::new();

    unsafe {
        let hinst = GetModuleHandleW(std::ptr::null());
        let cls = wide("CatCursorOverlayWindow");
        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(overlay_wnd_proc),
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

        let legacy_ex_style =
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let dcomp_ex_style = WS_EX_LAYERED
            | WS_EX_NOREDIRECTIONBITMAP
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            dcomp_ex_style,
            cls.as_ptr(),
            cls.as_ptr(),
            WS_POPUP,
            0,
            0,
            256,
            256,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            cat_engine_free(engine);
            return;
        }
        disable_dwm_transitions(hwnd);
        let mut dcomp = DCompPresenter::new(hwnd, 384, 384);
        if dcomp.is_none() {
            // Fallback to legacy WS_EX_LAYERED if DirectComposition is unavailable
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, legacy_ex_style as i32);
        }

        let yarn_hwnd = CreateWindowExW(
            legacy_ex_style,
            cls.as_ptr(),
            cls.as_ptr(),
            WS_POPUP,
            0,
            0,
            YARN_SZ,
            YARN_SZ,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinst,
            std::ptr::null(),
        );
        if !yarn_hwnd.is_null() {
            disable_dwm_transitions(yarn_hwnd);
        }

        let screen_dc = GetDC(std::ptr::null_mut());
        let (mem_dc, hbmp, old_bmp, dib_bits) =
            create_top_down_dib(screen_dc, MAX_OVERLAY_W, MAX_OVERLAY_H);
        let (yarn_dc, yarn_bmp, yarn_old_bmp, yarn_bits) =
            create_top_down_dib(screen_dc, YARN_SZ, YARN_SZ);
        let mut fx_2d = Win2dFx::new(screen_dc);

        let mut hook_thread = WinHookThread::spawn();

        let mut last_tick = Instant::now();
        let mut next_frame_at = Instant::now();
        let mut last_suppress_check = Instant::now() - Duration::from_secs(1);
        let mut last_topmost_check = Instant::now() - Duration::from_secs(1);
        let mut last_band_check = Instant::now() - Duration::from_secs(1);
        let mut last_gl_retry = Instant::now() - Duration::from_secs(2);
        let mut hide_pending_since: Option<Instant> = None;
        let mut explorer_pid_cache: u32 = 0;
        let mut current_style = Style::default();
        let mut style_rev: u64 = 1;
        let mut suppressed = false;
        let mut occluded_by_higher_band = false;
        let mut was_active = false;
        let mut visible = false;
        let mut yarn_visible = false;
        let mut last_fg_hwnd: HWND = std::ptr::null_mut();
        let mut last_yarn_spin = f64::NAN;
        let mut last_yarn_red = true;
        let mut last_eff_size = -1.0f64;

        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let src_pos = POINT { x: 0, y: 0 };

        loop {
            // Pump Win32 hook & window messages without blocking
            let mut msg: MSG = std::mem::zeroed();
            while PeekMessageW(&mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            let (
                stopping,
                enabled,
                size_percent,
                opacity,
                hide_mode,
                show_dot,
                hide_typing,
                allow_sleep,
                toy,
                look_red,
                says_text,
                style_update,
                cfg_dirty,
                re_enabled,
                yarn_toggle,
                meow_opt,
            ) = {
                let Ok(mut st) = state.lock() else {
                    break;
                };
                let style_u = if st.style_dirty {
                    st.style_dirty = false;
                    Some(st.style_json.clone())
                } else {
                    None
                };
                let cfg_d = st.cfg_dirty;
                st.cfg_dirty = false;
                let re_en = st.re_enabled;
                st.re_enabled = false;
                let yt = st.pending_yarn_toggle;
                st.pending_yarn_toggle = false;
                let m = st.pending_meow.take();
                (
                    st.stopping,
                    st.enabled,
                    st.size_percent,
                    st.opacity,
                    st.hide_pointer_mode,
                    st.show_dot,
                    st.hide_typing,
                    st.allow_sleep,
                    st.toy,
                    st.look_red,
                    st.says_text.clone(),
                    style_u,
                    cfg_d,
                    re_en,
                    yt,
                    m,
                )
            };

            if stopping {
                break;
            }

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);

            if let Some(json) = style_update {
                if let Some(parsed) = style_from_json(&json) {
                    current_style = parsed;
                    style_rev = style_rev.wrapping_add(1);
                }
                if let Ok(cstr) = CString::new(json) {
                    cat_engine_set_style_json(engine, cstr.as_ptr());
                }
            }

            // Per-monitor DPI scaling so the companion stays visually consistent across mixed-DPI displays
            let dpi_scale = monitor_dpi_scale(pt);
            let eff_size = (size_percent * dpi_scale).clamp(25.0, 250.0);
            if cfg_dirty || (eff_size - last_eff_size).abs() > 0.25 {
                last_eff_size = eff_size;
                cat_engine_set_config(
                    engine,
                    CatConfig {
                        size_percent: eff_size,
                        opacity,
                        hide_pointer: hide_mode as u8,
                        show_dot: if show_dot { 1 } else { 0 },
                        hide_typing: if hide_typing { 1 } else { 0 },
                        allow_sleep: if allow_sleep { 1 } else { 0 },
                        toy,
                    },
                );
            }

            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN) as f64;
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN) as f64;
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(800) as f64;
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(600) as f64;

            if yarn_toggle {
                let ys = cat_engine_yarn_state(engine);
                if ys.present != 0 {
                    cat_engine_yarn_remove(engine);
                } else {
                    cat_engine_yarn_toss(engine, pt.x as f64, pt.y as f64, vx, vy, vx + vw, vy + vh);
                }
            }

            let now_check = Instant::now();
            if re_enabled
                || now_check.duration_since(last_suppress_check) >= Duration::from_millis(120)
            {
                last_suppress_check = now_check;
                suppressed = is_windows_suppressed(hwnd, yarn_hwnd, pt);
            }

            let active_now = enabled && !suppressed;
            // Completely unhook WH_MOUSE_LL / WH_KEYBOARD_LL while OFF or inside Steam/fullscreen
            // games so Windows mouse input has 0.00ms latency and zero stutter.
            hook_thread.set_active(active_now);

            if active_now
                && now_check.duration_since(last_band_check) >= Duration::from_millis(30)
            {
                last_band_check = now_check;
                occluded_by_higher_band = check_higher_band_under_cursor(
                    hwnd,
                    yarn_hwnd,
                    yarn_visible,
                    pt,
                    &mut explorer_pid_cache,
                );
            } else if !active_now {
                occluded_by_higher_band = false;
            }

            // Cursor strategy:
            // - OFF / suppressed (Steam games) / "Keep cursor" -> Native Windows cursor (0ms)
            // - Over Windows Taskbar, App Previews (`TaskListThumbnailWnd`), Start Menu, or Task
            //   Manager -> 48x48 hardware Mini-Cat + click dot cursor (renders ON TOP of EVERY DWM
            //   Z-order band, including preview `×` close buttons!) with 0ms switch delay.
            // - Normal desktop/apps -> Hidden arrow + full 60 FPS OpenGL companion (140ms hysteresis
            //   when re-hiding after games/previews to prevent SPI_SETCURSORS flicker).
            let want_cursor = if !active_now || hide_mode <= 0 {
                WinCursorMode::Native
            } else if occluded_by_higher_band {
                WinCursorMode::MiniCat(hide_mode, style_rev)
            } else {
                WinCursorMode::Hidden(hide_mode)
            };

            match want_cursor {
                WinCursorMode::Native | WinCursorMode::MiniCat(_, _) => {
                    hide_pending_since = None;
                    cursor_guard.sync(want_cursor, &current_style);
                }
                WinCursorMode::Hidden(_) => {
                    if cursor_guard.mode == want_cursor {
                        hide_pending_since = None;
                    } else if cursor_guard.mode == WinCursorMode::Native {
                        let since = *hide_pending_since.get_or_insert(now_check);
                        if now_check.duration_since(since) >= Duration::from_millis(140) {
                            cursor_guard.sync(want_cursor, &current_style);
                            hide_pending_since = None;
                        }
                    } else {
                        // Leaving MiniCat back to desktop -> immediate smooth handoff to 60 FPS overlay
                        hide_pending_since = None;
                        cursor_guard.sync(want_cursor, &current_style);
                    }
                }
            }

            if !active_now {
                was_active = false;
                if visible {
                    ShowWindow(hwnd, SW_HIDE);
                    visible = false;
                }
                if yarn_visible && !yarn_hwnd.is_null() {
                    ShowWindow(yarn_hwnd, SW_HIDE);
                    yarn_visible = false;
                }
                std::thread::sleep(Duration::from_millis(45));
                continue;
            }

            let now = Instant::now();
            let just_activated = !was_active || re_enabled;
            was_active = true;
            if just_activated {
                // Drain stale keystrokes/clicks accumulated while disabled and snap the companion
                // right next to the cursor so toggling Off -> Close -> Reopen -> On always works!
                let hs = hook_state();
                let _ = hs.typing_events.swap(0, Ordering::Relaxed);
                let _ = hs.left_clicks.swap(0, Ordering::Relaxed);
                let _ = hs.right_clicks.swap(0, Ordering::Relaxed);
                let _ = hs.middle_clicks.swap(0, Ordering::Relaxed);
                let _ = hs.scroll_ticks.swap(0, Ordering::Relaxed);
                let _ = hs.volume_events.swap(0, Ordering::Relaxed);
                cat_engine_jump(engine, pt.x as f64, pt.y as f64);
                last_tick = now;
                next_frame_at = now;
            }
            let dt = now.duration_since(last_tick).as_secs_f64().clamp(0.001, 0.05);
            last_tick = now;

            let hs = hook_state();
            let vol_hits = hs.volume_events.swap(0, Ordering::Relaxed);
            let min_hits = hs.win_minimized.swap(0, Ordering::Relaxed);
            let res_hits = hs.win_restored.swap(0, Ordering::Relaxed);
            let l_clicks = hs.left_clicks.swap(0, Ordering::Relaxed) as i32;
            let r_clicks = hs.right_clicks.swap(0, Ordering::Relaxed) as i32;
            let m_clicks = hs.middle_clicks.swap(0, Ordering::Relaxed) as i32;

            // Keep multi-monitor virtual desktop bounds fresh and allow grabbing / dismissing the yarn ball
            let ys_pre = cat_engine_yarn_state(engine);
            if ys_pre.present != 0 {
                cat_engine_yarn_set_bounds(engine, vx, vy, vx + vw, vy + vh);
                if (l_clicks > 0 || r_clicks > 0)
                    && cat_engine_yarn_hit_test(engine, pt.x as f64, pt.y as f64) != 0
                {
                    if l_clicks > 0 {
                        cat_engine_yarn_grab(engine);
                    } else if r_clicks > 0 {
                        cat_engine_yarn_remove(engine);
                    }
                }
            }

            let mut input = CatMouseInput::default();
            input.screen_x = pt.x as f64;
            input.screen_y = pt.y as f64;
            input.left = u8::from(hs.left_down.load(Ordering::Relaxed));
            input.right = u8::from(hs.right_down.load(Ordering::Relaxed));
            input.other = u8::from(hs.middle_down.load(Ordering::Relaxed));
            input.left_clicks = l_clicks;
            input.right_clicks = r_clicks;
            input.other_clicks = m_clicks;
            input.small = u8::from(occluded_by_higher_band);
            input.scroll = hs.scroll_ticks.swap(0, Ordering::Relaxed) as f64;
            input.typed = u8::from(hs.typing_events.swap(0, Ordering::Relaxed) > 0);
            input.dragging_window = u8::from(hs.win_dragging.load(Ordering::Relaxed));
            if min_hits > 0 {
                input.window_event = 2;
            } else if res_hits > 0 {
                input.window_event = 3;
            }
            if let Some(loud) = meow_opt {
                input.has_volume = 1;
                input.volume = loud as f32;
            } else if vol_hits > 0 {
                input.has_volume = 1;
                input.volume = 0.78;
            }

            let frame = cat_engine_step(engine, dt, input);
            if frame.cue >= 0 {
                let _ = events_tx.send(KWinEvent::SoundCue(frame.cue, frame.animal as i32));
            }

            // Lazily recover WGL context if a GPU driver reset / Studio reopen invalidated it
            if overlay_gl.is_none()
                && (just_activated || now.duration_since(last_gl_retry) >= Duration::from_millis(500))
            {
                last_gl_retry = now;
                overlay_gl = OverlayGl::init();
            }

            // Update companion layered window (ALWAYS UpdateLayeredWindow BEFORE ShowWindow!)
            // Dynamically sizes the layered window around `catRect ∪ spark_bounds ∪ dotRect` so
            // long superhero trails flow freely across the screen without clipping while idle
            // frames only transfer a tiny ~190x180 box. When the 48x48 hardware Mini-Cat cursor
            // is active over the taskbar/app preview, hide the background overlay cleanly so no
            // half-clipped duplicate peeks out from behind the preview edge.
            let want_body_visible =
                !cursor_guard.is_mini_cat() && (frame.alpha > 0.005 || frame.spark_count > 0);
            let mut rendered_ok = false;
            if want_body_visible && !dib_bits.is_null() {
                let slice = std::slice::from_raw_parts_mut(
                    dib_bits as *mut u8,
                    (MAX_OVERLAY_W * MAX_OVERLAY_H * 4) as usize,
                );
                let draw_dot = frame.show_dot != 0 && cursor_guard.is_hidden();
                let (win_left, win_top, draw_w, draw_h) =
                    compute_overlay_rect(&frame, pt.x as f64, pt.y as f64, draw_dot);

                // If WGL context became invalid (e.g., after Studio WGL teardown on some drivers),
                // recreate it immediately once so the companion never vanishes.
                let mut frame_rendered = overlay_gl.as_mut().is_some_and(|gl| {
                    gl.render_frame(
                        engine,
                        &frame,
                        win_left as f32,
                        win_top as f32,
                        draw_w,
                        draw_h,
                        pt.x as f32,
                        pt.y as f32,
                        draw_dot,
                        opacity as f32,
                        slice,
                    )
                });
                if !frame_rendered {
                    overlay_gl = OverlayGl::init();
                    last_gl_retry = now;
                    frame_rendered = overlay_gl.as_mut().is_some_and(|gl| {
                        gl.render_frame(
                            engine,
                            &frame,
                            win_left as f32,
                            win_top as f32,
                            draw_w,
                            draw_h,
                            pt.x as f32,
                            pt.y as f32,
                            draw_dot,
                            opacity as f32,
                            slice,
                        )
                    });
                }

                if frame_rendered {
                    // Composite 2D FX ("MEOW!" speech bubble from Dice, Zzz, Purr hearts,
                    // Fall dizzy stars, tap marks, and Picture/Emoji stickers) cleanly on top
                    // of the OpenGL render before committing to DWM!
                    if frame.is_picture != 0 || frame.fx_active != 0 {
                        fx_2d.paint_all(
                            engine,
                            &frame,
                            &current_style,
                            &says_text,
                            win_left,
                            win_top,
                            draw_w,
                            draw_h,
                            opacity as f32,
                            slice,
                        );
                    }
                    if let Some(ref mut dc) = dcomp {
                        if dc.present(draw_w, draw_h, slice, (MAX_OVERLAY_W * 4) as u32) {
                            let mut swp_flags =
                                SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING;
                            if !visible {
                                swp_flags |= SWP_SHOWWINDOW;
                            }
                            let _ = SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                win_left,
                                win_top,
                                draw_w,
                                draw_h,
                                swp_flags,
                            );
                            visible = true;
                            rendered_ok = true;
                        }
                    } else {
                        let cur_fg = GetForegroundWindow();
                        if !visible || cur_fg != last_fg_hwnd {
                            last_fg_hwnd = cur_fg;
                            let _ = SetWindowLongW(
                                hwnd,
                                GWL_EXSTYLE,
                                (legacy_ex_style & !WS_EX_LAYERED) as i32,
                            );
                            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, legacy_ex_style as i32);
                        }
                        let _ = GdiFlush();
                        let win_pos = POINT {
                            x: win_left,
                            y: win_top,
                        };
                        let sz = SIZE {
                            cx: draw_w,
                            cy: draw_h,
                        };
                        if UpdateLayeredWindow(
                            hwnd,
                            screen_dc,
                            &win_pos,
                            &sz,
                            mem_dc,
                            &src_pos,
                            0 as COLORREF,
                            &blend,
                            ULW_ALPHA,
                        ) != 0
                        {
                            rendered_ok = true;
                        }
                    }
                }
            }

            if rendered_ok {
                if !visible {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE
                            | SWP_NOSIZE
                            | SWP_NOACTIVATE
                            | SWP_SHOWWINDOW
                            | SWP_NOOWNERZORDER
                            | SWP_NOSENDCHANGING,
                    );
                    visible = true;
                    last_topmost_check = now;
                } else if now.duration_since(last_topmost_check) >= Duration::from_millis(60) {
                    last_topmost_check = now;
                    keep_overlay_topmost(hwnd, yarn_hwnd, yarn_visible, false);
                }
            } else if visible {
                ShowWindow(hwnd, SW_HIDE);
                visible = false;
            }

            // Update interactive desktop yarn ball layered window
            let ys = cat_engine_yarn_state(engine);
            if ys.present != 0 && !yarn_hwnd.is_null() && !yarn_bits.is_null() {
                if !yarn_visible
                    || last_yarn_red != look_red
                    || !last_yarn_spin.is_finite()
                    || (ys.spin - last_yarn_spin).abs() > 0.005
                {
                    let yslice = std::slice::from_raw_parts_mut(
                        yarn_bits as *mut u8,
                        (YARN_SZ * YARN_SZ * 4) as usize,
                    );
                    render_yarn_ball_bgra(yslice, ys.spin, look_red);
                    last_yarn_spin = ys.spin;
                    last_yarn_red = look_red;
                }
                let y_pos = POINT {
                    x: ys.x.round() as i32 - YARN_SZ / 2,
                    y: ys.y.round() as i32 - YARN_SZ / 2,
                };
                let y_sz = SIZE {
                    cx: YARN_SZ,
                    cy: YARN_SZ,
                };
                if UpdateLayeredWindow(
                    yarn_hwnd,
                    screen_dc,
                    &y_pos,
                    &y_sz,
                    yarn_dc,
                    &src_pos,
                    0 as COLORREF,
                    &blend,
                    ULW_ALPHA,
                ) != 0
                {
                    if !yarn_visible {
                        ShowWindow(yarn_hwnd, SW_SHOWNOACTIVATE);
                        yarn_visible = true;
                        keep_overlay_topmost(hwnd, yarn_hwnd, true, true);
                    }
                } else if yarn_visible {
                    ShowWindow(yarn_hwnd, SW_HIDE);
                    yarn_visible = false;
                }
            } else if yarn_visible && !yarn_hwnd.is_null() {
                ShowWindow(yarn_hwnd, SW_HIDE);
                yarn_visible = false;
            }

            let frame_dur = match frame.want_fps {
                0..=15 => Duration::from_micros(66_667),
                16..=30 => Duration::from_micros(33_333),
                _ => Duration::from_micros(16_667),
            };
            next_frame_at += frame_dur;
            let now_end = Instant::now();
            if next_frame_at > now_end {
                std::thread::sleep(next_frame_at - now_end);
            } else if now_end.duration_since(next_frame_at) > Duration::from_millis(50) {
                next_frame_at = now_end;
            }
        }

        drop(hook_thread);
        drop(fx_2d);
        SelectObject(yarn_dc, yarn_old_bmp);
        DeleteObject(yarn_bmp as *mut _);
        DeleteDC(yarn_dc);
        if !yarn_hwnd.is_null() {
            DestroyWindow(yarn_hwnd);
        }
        SelectObject(mem_dc, old_bmp);
        DeleteObject(hbmp as *mut _);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);
        DestroyWindow(hwnd);
        let _ = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    }

    drop(cursor_guard);
    unsafe {
        cat_engine_free(engine);
    }
}
