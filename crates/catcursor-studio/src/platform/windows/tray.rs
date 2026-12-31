#![cfg(target_os = "windows")]
#![allow(unsafe_op_in_unsafe_fn)]

use crate::avatar::make_tray_bgra;
use crate::lang::Lang;
use catcursor_core::style::Style;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, OnceLock};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIconIndirect, CreatePopupMenu, CreateWindowExW, DefWindowProcW,
    DestroyIcon, DestroyMenu, DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW,
    PostMessageW, RegisterClassW, SetForegroundWindow, TrackPopupMenu, TranslateMessage, HICON,
    HMENU, ICONINFO, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, MSG,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON, WM_LBUTTONUP, WM_MBUTTONUP, WM_RBUTTONUP,
    WM_USER, WNDCLASSW,
};

const WM_TRAY_CALLBACK: u32 = WM_USER + 201;
const WM_TRAY_REFRESH: u32 = WM_USER + 202;
const WM_TRAY_QUIT: u32 = WM_USER + 203;
const WM_TRAY_NOTIFY: u32 = WM_USER + 204;
const NIN_BALLOONUSERCLICK: u32 = WM_USER + 5;

const ID_TOGGLE_ENABLED: usize = 1001;
const ID_SURPRISE: usize = 1002;
const ID_YARN: usize = 1003;
const ID_SOUNDS: usize = 1004;
const ID_STUDIO: usize = 1005;
const ID_QUIT: usize = 1006;
const ID_OPEN_UPDATE: usize = 1007;
const ID_PTR_SMART: usize = 1010;
const ID_PTR_ALWAYS: usize = 1011;
const ID_PTR_KEEP: usize = 1012;
const ID_STYLE_BASE: usize = 2000;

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
    OpenUpdate,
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
    pub update_label: Option<String>,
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
        update_version: Option<&str>,
        lang: &Lang,
    ) -> Self {
        let current_name = all_styles
            .iter()
            .find(|(id, _)| *id == current_style.id)
            .map(|(_, n)| n.clone())
            .unwrap_or_else(|| current_style.name.clone());
        let update_label = update_version.map(|v| {
            let tpl = lang.ui(
                "Update available: v{v}",
                "Actualización disponible: v{v}",
                "Mise à jour disponible : v{v}",
                "アップデートあり: v{v}",
                "有新版本可用: v{v}",
            );
            tpl.replace("{v}", v)
        });
        Self {
            current_style,
            current_name,
            all_styles: all_styles.to_vec(),
            enabled,
            sounds,
            hide_pointer_mode,
            window_open,
            update_label,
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

struct SharedTray {
    snap: TraySnapshot,
    tx: Sender<TrayCommand>,
    hicon: HICON,
    pending_notice: Option<(String, String)>,
}

unsafe impl Send for SharedTray {}
unsafe impl Sync for SharedTray {}

static TRAY_STATE: OnceLock<Arc<Mutex<SharedTray>>> = OnceLock::new();

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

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
}

unsafe fn show_context_menu(hwnd: HWND) {
    let Some(shared) = TRAY_STATE.get() else {
        return;
    };
    let (snap, tx) = {
        let Ok(st) = shared.lock() else {
            return;
        };
        (st.snap.clone(), st.tx.clone())
    };

    let menu: HMENU = CreatePopupMenu();
    let style_menu: HMENU = CreatePopupMenu();
    let ptr_menu: HMENU = CreatePopupMenu();

    let state_txt = if snap.enabled {
        &snap.label_state_on
    } else {
        &snap.label_state_off
    };
    let header = wide(&format!("{} ({})", snap.current_name, state_txt));
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, header.as_ptr());
    if let Some(ref upd_lbl) = snap.update_label {
        AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
        let upd_w = wide(upd_lbl);
        AppendMenuW(menu, MF_STRING, ID_OPEN_UPDATE, upd_w.as_ptr());
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());

    let toggle_lbl = wide(&format!(
        "{}  (Ctrl+Alt+Shift+C)",
        if snap.enabled {
            &snap.label_off
        } else {
            &snap.label_on
        }
    ));
    AppendMenuW(menu, MF_STRING, ID_TOGGLE_ENABLED, toggle_lbl.as_ptr());

    for (idx, (id, name)) in snap.all_styles.iter().enumerate() {
        let flags = if *id == snap.current_style.id {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let lbl = wide(name);
        AppendMenuW(style_menu, flags, ID_STYLE_BASE + idx, lbl.as_ptr());
    }
    AppendMenuW(style_menu, MF_SEPARATOR, 0, std::ptr::null());
    let surp = wide(&snap.label_surprise);
    AppendMenuW(style_menu, MF_STRING, ID_SURPRISE, surp.as_ptr());
    let style_title = wide(&snap.label_style);
    AppendMenuW(menu, MF_POPUP, style_menu as usize, style_title.as_ptr());

    for (cmd_id, mode, lbl_str) in [
        (ID_PTR_SMART, 1, &snap.label_ptr_smart),
        (ID_PTR_ALWAYS, 2, &snap.label_ptr_always),
        (ID_PTR_KEEP, 0, &snap.label_ptr_keep),
    ] {
        let flags = if snap.hide_pointer_mode == mode {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        };
        let lbl = wide(lbl_str);
        AppendMenuW(ptr_menu, flags, cmd_id, lbl.as_ptr());
    }
    let ptr_title = wide(&snap.label_pointer);
    AppendMenuW(menu, MF_POPUP, ptr_menu as usize, ptr_title.as_ptr());

    let yarn_lbl = wide(&snap.label_yarn);
    AppendMenuW(menu, MF_STRING, ID_YARN, yarn_lbl.as_ptr());

    let snd_lbl = wide(&snap.label_sounds);
    AppendMenuW(
        menu,
        if snap.sounds {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING
        },
        ID_SOUNDS,
        snd_lbl.as_ptr(),
    );

    AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
    let studio_lbl = if snap.window_open {
        wide(&format!("{} Studio", snap.label_hide_window))
    } else {
        wide(&snap.label_customize)
    };
    AppendMenuW(menu, MF_STRING, ID_STUDIO, studio_lbl.as_ptr());
    let quit_lbl = wide(&snap.label_quit);
    AppendMenuW(menu, MF_STRING, ID_QUIT, quit_lbl.as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let chosen = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON | 0x0100, // TPM_RETURNCMD
        pt.x,
        pt.y,
        0,
        hwnd,
        std::ptr::null(),
    ) as usize;
    DestroyMenu(menu);

    match chosen {
        ID_TOGGLE_ENABLED => {
            let _ = tx.send(TrayCommand::ToggleEnabled);
        }
        ID_SURPRISE => {
            let _ = tx.send(TrayCommand::SurpriseMe);
        }
        ID_YARN => {
            let _ = tx.send(TrayCommand::ToggleYarn);
        }
        ID_SOUNDS => {
            let _ = tx.send(TrayCommand::ToggleSounds);
        }
        ID_PTR_SMART => {
            let _ = tx.send(TrayCommand::SetHidePointerMode(1));
        }
        ID_PTR_ALWAYS => {
            let _ = tx.send(TrayCommand::SetHidePointerMode(2));
        }
        ID_PTR_KEEP => {
            let _ = tx.send(TrayCommand::SetHidePointerMode(0));
        }
        ID_STUDIO => {
            let _ = tx.send(if snap.window_open {
                TrayCommand::CloseStudio
            } else {
                TrayCommand::OpenStudio
            });
        }
        ID_OPEN_UPDATE => {
            let _ = tx.send(TrayCommand::OpenUpdate);
        }
        ID_QUIT => {
            let _ = tx.send(TrayCommand::Quit);
        }
        x if x >= ID_STYLE_BASE => {
            let idx = x - ID_STYLE_BASE;
            if let Some((id, _)) = snap.all_styles.get(idx) {
                let _ = tx.send(TrayCommand::SelectStyle(id.clone()));
            }
        }
        _ => {}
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
                    show_context_menu(hwnd);
                }
                NIN_BALLOONUSERCLICK => {
                    if let Some(shared) = TRAY_STATE.get() {
                        if let Ok(st) = shared.lock() {
                            let _ = st.tx.send(TrayCommand::OpenUpdate);
                        }
                    }
                }
                _ => {}
            }
            0
        }
        WM_TRAY_REFRESH => {
            update_notify_icon(hwnd, false);
            0
        }
        WM_TRAY_NOTIFY => {
            if let Some(shared) = TRAY_STATE.get() {
                if let Ok(mut st) = shared.lock() {
                    if let Some((title, body)) = st.pending_notice.take() {
                        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
                        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
                        nid.hWnd = hwnd;
                        nid.uID = 1;
                        nid.uFlags = NIF_INFO;
                        nid.dwInfoFlags = NIIF_INFO;
                        for (i, ch) in title.encode_utf16().take(63).enumerate() {
                            nid.szInfoTitle[i] = ch;
                        }
                        for (i, ch) in body.encode_utf16().take(255).enumerate() {
                            nid.szInfo[i] = ch;
                        }
                        Shell_NotifyIconW(NIM_MODIFY, &nid);
                    }
                }
            }
            0
        }
        WM_TRAY_QUIT => {
            let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
            nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &nid);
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
        let _ = TRAY_STATE.set(Arc::new(Mutex::new(SharedTray {
            snap,
            tx,
            hicon: std::ptr::null_mut(),
            pending_notice: None,
        })));
        let hwnd_raw = Arc::new(Mutex::new(0usize));
        let hwnd_out = hwnd_raw.clone();

        std::thread::Builder::new()
            .name("cat-win-tray".into())
            .spawn(move || unsafe {
                let hinst = GetModuleHandleW(std::ptr::null());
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

    pub fn notify_update(&self, title: &str, body: &str) {
        if let Some(shared) = TRAY_STATE.get() {
            if let Ok(mut st) = shared.lock() {
                st.pending_notice = Some((title.to_string(), body.to_string()));
            }
        }
        if let Ok(raw) = self.hwnd_raw.lock() {
            if *raw != 0 {
                unsafe {
                    PostMessageW(*raw as HWND, WM_TRAY_NOTIFY, 0, 0);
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
