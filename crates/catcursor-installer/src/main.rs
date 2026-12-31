#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

use gpui::prelude::FluentBuilder;
use gpui::*;
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

const APP_VERSION: &str = "1.0.0";
const LOGO_PNG: &[u8] = include_bytes!("../../../packaging/windows/cat-cursor-logo.png");
const ICO_BYTES: &[u8] = include_bytes!("../../../packaging/windows/cat-cursor.ico");
const LICENSE_BYTES: &[u8] = include_bytes!("../../../LICENSE");

#[cfg(target_os = "windows")]
const APP_EXE_BYTES: &[u8] = include_bytes!("../../../target/release/cat-cursor.exe");
#[cfg(not(target_os = "windows"))]
const APP_EXE_BYTES: &[u8] = &[];

#[derive(Clone, Debug, PartialEq)]
enum Phase {
    Ready,
    Working { progress: f32, step: String },
    Done { uninstalled: bool },
    Error(String),
}

struct InstallState {
    phase: Phase,
}

struct InstallerView {
    logo: Arc<RenderImage>,
    install_dir: PathBuf,
    already_installed: bool,
    autostart: bool,
    desktop_icon: bool,
    uninstall_mode: bool,
    state: Arc<Mutex<InstallState>>,
}

fn load_logo_image(size: usize) -> Arc<RenderImage> {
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
        px.swap(0, 2);
    }
    let img = RgbaImage::from_raw(size as u32, size as u32, raw)
        .unwrap_or_else(|| RgbaImage::new(size as u32, size as u32));
    Arc::new(RenderImage::new(smallvec![Frame::new(img)]))
}

fn default_install_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from(r"C:\Users\Public"))
        .join("CatCursor")
}

#[cfg(target_os = "windows")]
fn apply_window_icon() {
    use windows_sys::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, LoadImageW, SendMessageW,
        ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED, WM_SETICON,
    };

    unsafe extern "system" fn cb(hwnd: HWND, lparam: LPARAM) -> i32 {
        let target_pid = lparam as u32;
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == target_pid && IsWindowVisible(hwnd) != 0 {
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
        EnumWindows(Some(cb), pid as LPARAM);
    }
}

#[cfg(target_os = "windows")]
fn stop_cat_cursor_and_restore_cursor() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, PostMessageW, SystemParametersInfoW, WM_USER,
    };
    const CAT_WM_IPC_QUIT: u32 = WM_USER + 102;
    const CAT_SPI_SETCURSORS: u32 = 0x0057;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let class: Vec<u16> = "CatCursorIPCWindow\0".encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(class.as_ptr(), std::ptr::null());
        if !hwnd.is_null() {
            let _ = PostMessageW(hwnd, CAT_WM_IPC_QUIT, 0, 0);
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(50));
                if FindWindowW(class.as_ptr(), std::ptr::null()).is_null() {
                    break;
                }
            }
        }
        let _ = Command::new("taskkill.exe")
            .args(["/IM", "cat-cursor.exe", "/F", "/T"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        std::thread::sleep(Duration::from_millis(150));
        // Always restore default Windows cursors so pointer never disappears
        let _ = SystemParametersInfoW(CAT_SPI_SETCURSORS, 0, std::ptr::null_mut(), 0);
    }
}

#[cfg(target_os = "windows")]
fn run_hidden(prog: &str, args: &[&str]) {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let _ = Command::new(prog)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
}

#[cfg(target_os = "windows")]
fn create_shortcut(lnk: &Path, target: &Path, icon: &Path) {
    let esc = |p: &Path| p.to_string_lossy().replace('\'', "''");
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $s = $ws.CreateShortcut('{}'); \
         $s.TargetPath = '{}'; \
         $s.WorkingDirectory = '{}'; \
         $s.IconLocation = '{}'; \
         $s.Save()",
        esc(lnk),
        esc(target),
        esc(target.parent().unwrap_or(Path::new("."))),
        esc(icon),
    );
    run_hidden("powershell.exe", &["-NoProfile", "-Command", &script]);
}

#[cfg(target_os = "windows")]
fn start_menu_lnk() -> Option<PathBuf> {
    dirs::data_dir().map(|d| {
        d.join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Cat Cursor.lnk")
    })
}

#[cfg(target_os = "windows")]
fn desktop_lnk() -> Option<PathBuf> {
    dirs::desktop_dir().map(|d| d.join("Cat Cursor.lnk"))
}

fn set_progress(state: &Arc<Mutex<InstallState>>, progress: f32, step: &str) {
    if let Ok(mut g) = state.lock() {
        g.phase = Phase::Working {
            progress,
            step: step.to_string(),
        };
    }
}

#[cfg(target_os = "windows")]
fn run_install(install_dir: PathBuf, autostart: bool, desktop_icon: bool, state: Arc<Mutex<InstallState>>) {
    set_progress(&state, 0.12, "Stopping running Cat Cursor...");
    stop_cat_cursor_and_restore_cursor();

    set_progress(&state, 0.30, "Preparing installation folder...");
    if let Err(e) = std::fs::create_dir_all(&install_dir) {
        if let Ok(mut g) = state.lock() {
            g.phase = Phase::Error(format!("Failed to create folder: {e}"));
        }
        return;
    }

    let exe_dst = install_dir.join("cat-cursor.exe");
    let ico_dst = install_dir.join("cat-cursor.ico");
    let lic_dst = install_dir.join("LICENSE");
    let setup_dst = install_dir.join("cat-cursor-setup.exe");

    set_progress(&state, 0.52, "Installing Cat Cursor...");
    if let Err(e) = std::fs::write(&exe_dst, APP_EXE_BYTES) {
        if let Ok(mut g) = state.lock() {
            g.phase = Phase::Error(format!("Failed to write cat-cursor.exe: {e}"));
        }
        return;
    }
    let _ = std::fs::write(&ico_dst, ICO_BYTES);
    let _ = std::fs::write(&lic_dst, LICENSE_BYTES);
    if let Ok(cur_exe) = std::env::current_exe() {
        if cur_exe != setup_dst {
            let _ = std::fs::copy(&cur_exe, &setup_dst);
        }
    }

    set_progress(&state, 0.74, "Creating shortcuts...");
    if let Some(sm) = start_menu_lnk() {
        create_shortcut(&sm, &exe_dst, &ico_dst);
    }
    if desktop_icon {
        if let Some(dk) = desktop_lnk() {
            create_shortcut(&dk, &exe_dst, &ico_dst);
        }
    }

    set_progress(&state, 0.88, "Registering startup & uninstall...");
    let run_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if autostart {
        let val = format!("\"{}\" --background", exe_dst.display());
        run_hidden("reg.exe", &["add", run_key, "/v", "CatCursor", "/t", "REG_SZ", "/d", &val, "/f"]);
    } else {
        run_hidden("reg.exe", &["delete", run_key, "/v", "CatCursor", "/f"]);
    }

    // Remove any legacy Inno Setup uninstall entry & files so Apps & Features uses our dark uninstaller
    run_hidden(
        "reg.exe",
        &[
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8D4A2A3B-5C8C-4F55-9301-C47C0B50A001}_is1",
            "/f",
        ],
    );
    let _ = std::fs::remove_file(install_dir.join("unins000.exe"));
    let _ = std::fs::remove_file(install_dir.join("unins000.dat"));

    let unins_key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\CatCursor";
    let unins_cmd = format!("\"{}\" --uninstall", setup_dst.display());
    let ico_str = ico_dst.to_string_lossy().to_string();
    let dir_str = install_dir.to_string_lossy().to_string();
    run_hidden("reg.exe", &["add", unins_key, "/v", "DisplayName", "/t", "REG_SZ", "/d", "Cat Cursor", "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "DisplayVersion", "/t", "REG_SZ", "/d", APP_VERSION, "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "Publisher", "/t", "REG_SZ", "/d", "Cat Cursor Project", "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "DisplayIcon", "/t", "REG_SZ", "/d", &ico_str, "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "InstallLocation", "/t", "REG_SZ", "/d", &dir_str, "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "UninstallString", "/t", "REG_SZ", "/d", &unins_cmd, "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "NoModify", "/t", "REG_DWORD", "/d", "1", "/f"]);
    run_hidden("reg.exe", &["add", unins_key, "/v", "NoRepair", "/t", "REG_DWORD", "/d", "1", "/f"]);

    // Final cursor safety restore
    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    unsafe {
        let _ = SystemParametersInfoW(0x0057, 0, std::ptr::null_mut(), 0);
    }

    set_progress(&state, 1.0, "Installed!");
    std::thread::sleep(Duration::from_millis(220));
    if let Ok(mut g) = state.lock() {
        g.phase = Phase::Done { uninstalled: false };
    }
}

#[cfg(target_os = "windows")]
fn run_uninstall(install_dir: PathBuf, state: Arc<Mutex<InstallState>>) {
    set_progress(&state, 0.20, "Stopping Cat Cursor...");
    stop_cat_cursor_and_restore_cursor();

    set_progress(&state, 0.50, "Removing shortcuts & registry...");
    if let Some(sm) = start_menu_lnk() {
        let _ = std::fs::remove_file(sm);
    }
    if let Some(dk) = desktop_lnk() {
        let _ = std::fs::remove_file(dk);
    }
    run_hidden("reg.exe", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run", "/v", "CatCursor", "/f"]);
    run_hidden("reg.exe", &["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\CatCursor", "/f"]);
    run_hidden(
        "reg.exe",
        &[
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{8D4A2A3B-5C8C-4F55-9301-C47C0B50A001}_is1",
            "/f",
        ],
    );

    set_progress(&state, 0.80, "Removing application files...");
    let _ = std::fs::remove_file(install_dir.join("cat-cursor.exe"));
    let _ = std::fs::remove_file(install_dir.join("cat-cursor.ico"));
    let _ = std::fs::remove_file(install_dir.join("LICENSE"));
    let _ = std::fs::remove_file(install_dir.join("unins000.exe"));
    let _ = std::fs::remove_file(install_dir.join("unins000.dat"));

    use windows_sys::Win32::UI::WindowsAndMessaging::SystemParametersInfoW;
    unsafe {
        let _ = SystemParametersInfoW(0x0057, 0, std::ptr::null_mut(), 0);
    }

    set_progress(&state, 1.0, "Uninstalled!");
    std::thread::sleep(Duration::from_millis(220));
    if let Ok(mut g) = state.lock() {
        g.phase = Phase::Done { uninstalled: true };
    }
}

#[cfg(not(target_os = "windows"))]
fn run_install(_: PathBuf, _: bool, _: bool, state: Arc<Mutex<InstallState>>) {
    if let Ok(mut g) = state.lock() {
        g.phase = Phase::Error("Windows only installer.".into());
    }
}

#[cfg(not(target_os = "windows"))]
fn run_uninstall(_: PathBuf, state: Arc<Mutex<InstallState>>) {
    if let Ok(mut g) = state.lock() {
        g.phase = Phase::Error("Windows only installer.".into());
    }
}

impl InstallerView {
    fn new(uninstall_mode: bool) -> Self {
        let install_dir = default_install_dir();
        let already_installed = install_dir.join("cat-cursor.exe").exists();
        Self {
            logo: load_logo_image(128),
            install_dir,
            already_installed,
            autostart: true,
            desktop_icon: false,
            uninstall_mode,
            state: Arc::new(Mutex::new(InstallState {
                phase: Phase::Ready,
            })),
        }
    }

    fn start_install(&self, cx: &mut Context<Self>) {
        let dir = self.install_dir.clone();
        let auto = self.autostart;
        let desk = self.desktop_icon;
        let st = self.state.clone();
        std::thread::spawn(move || run_install(dir, auto, desk, st));
        cx.notify();
    }

    fn start_uninstall(&self, cx: &mut Context<Self>) {
        let dir = self.install_dir.clone();
        let st = self.state.clone();
        std::thread::spawn(move || run_uninstall(dir, st));
        cx.notify();
    }
}

impl Render for InstallerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let phase = self.state.lock().unwrap().phase.clone();
        if matches!(phase, Phase::Working { .. }) {
            window.request_animation_frame();
        }

        // Exact Warm Charcoal flat palette matching Cat Cursor Bento Studio
        let bg_canvas = rgb(0x141311);
        let bg_card = rgb(0x1B1917);
        let bg_ctrl = rgb(0x2C2925);
        let bg_hover = rgb(0x36322D);
        let border = rgb(0x34302B);
        let border_strong = rgb(0x47413A);
        let text_1 = rgb(0xF4F1EC);
        let text_2 = rgb(0xADA69B);
        let text_3 = rgb(0x7D766C);
        let accent = rgb(0xE5B437);
        let accent_hover = rgb(0xF0C554);
        let ok = rgb(0x4ADE80);
        let danger = rgb(0xEF4444);

        let dir_label = self.install_dir.to_string_lossy().to_string();

        // Top 44px draggable bar (6px top clearance for Windows)
        let titlebar = div()
            .h(px(44.0))
            .w_full()
            .bg(bg_card)
            .border_b_1()
            .border_color(border)
            .px(px(14.0))
            .flex()
            .items_center()
            .justify_between()
            .flex_shrink_0()
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .pt(px(6.0))
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text_2)
                            .child(format!("Cat Cursor Setup · v{APP_VERSION}")),
                    ),
            )
            .child(
                div()
                    .id("setup-close")
                    .size(px(30.0))
                    .rounded(px(6.0))
                    .hover(move |s| s.bg(danger))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .text_xs()
                    .text_color(text_1)
                    .on_click(|_, window, cx| {
                        window.remove_window();
                        cx.quit();
                    })
                    .child("✕"),
            );

        let body: AnyElement = match phase {
            Phase::Ready => {
                let is_uninstall = self.uninstall_mode;
                let primary_label = if is_uninstall {
                    "Uninstall Cat Cursor"
                } else if self.already_installed {
                    "Update Cat Cursor"
                } else {
                    "Install Cat Cursor"
                };

                div()
                    .flex_1()
                    .w_full()
                    .p(px(24.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    // Hero logo + title
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                img(self.logo.clone())
                                    .size(px(84.0))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .child(
                                div()
                                    .text_xl()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(text_1)
                                    .child("Cat Cursor"),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(text_3)
                                    .child(if self.uninstall_mode {
                                        "Remove Cat Cursor from this PC"
                                    } else if self.already_installed {
                                        "Update your existing installation"
                                    } else {
                                        "Desktop Companion for Windows 10 & 11"
                                    }),
                            ),
                    )
                    // Flat options card
                    .when(!self.uninstall_mode, |d| {
                        d.child(
                            div()
                                .w_full()
                                .p(px(14.0))
                                .rounded(px(10.0))
                                .bg(bg_card)
                                .border_1()
                                .border_color(border)
                                .flex()
                                .flex_col()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(8.0))
                                        .child(div().text_xs().text_color(text_3).child("Folder"))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(text_2)
                                                .overflow_hidden()
                                                .whitespace_nowrap()
                                                .child(dir_label),
                                        ),
                                )
                                .child(div().h(px(1.0)).w_full().bg(border))
                                .child(
                                    div()
                                        .id("opt-autostart")
                                        .h(px(28.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.autostart = !this.autostart;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(text_1)
                                                .child("Start with Windows"),
                                        )
                                        .child(
                                            div()
                                                .w(px(34.0))
                                                .h(px(18.0))
                                                .rounded(px(9.0))
                                                .p(px(2.0))
                                                .bg(if self.autostart {
                                                    accent
                                                } else {
                                                    border_strong
                                                })
                                                .flex()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .size(px(14.0))
                                                        .rounded(px(7.0))
                                                        .bg(rgb(0xFFFFFF))
                                                        .ml(if self.autostart {
                                                            px(16.0)
                                                        } else {
                                                            px(0.0)
                                                        }),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("opt-desktop")
                                        .h(px(28.0))
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.desktop_icon = !this.desktop_icon;
                                            cx.notify();
                                        }))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(text_1)
                                                .child("Create Desktop shortcut"),
                                        )
                                        .child(
                                            div()
                                                .w(px(34.0))
                                                .h(px(18.0))
                                                .rounded(px(9.0))
                                                .p(px(2.0))
                                                .bg(if self.desktop_icon {
                                                    accent
                                                } else {
                                                    border_strong
                                                })
                                                .flex()
                                                .items_center()
                                                .child(
                                                    div()
                                                        .size(px(14.0))
                                                        .rounded(px(7.0))
                                                        .bg(rgb(0xFFFFFF))
                                                        .ml(if self.desktop_icon {
                                                            px(16.0)
                                                        } else {
                                                            px(0.0)
                                                        }),
                                                ),
                                        ),
                                ),
                        )
                    })
                    // Action buttons
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .id("btn-primary")
                                    .flex_1()
                                    .h(px(40.0))
                                    .rounded(px(8.0))
                                    .bg(if is_uninstall { danger } else { accent })
                                    .hover(move |s| {
                                        s.bg(if is_uninstall {
                                            danger
                                        } else {
                                            accent_hover
                                        })
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(if is_uninstall {
                                        rgb(0xFFFFFF)
                                    } else {
                                        bg_canvas
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if this.uninstall_mode {
                                            this.start_uninstall(cx);
                                        } else {
                                            this.start_install(cx);
                                        }
                                    }))
                                    .child(primary_label),
                            )
                            .when(self.already_installed && !self.uninstall_mode, |d| {
                                d.child(
                                    div()
                                        .id("btn-uninstall")
                                        .h(px(40.0))
                                        .px(px(14.0))
                                        .rounded(px(8.0))
                                        .bg(bg_ctrl)
                                        .border_1()
                                        .border_color(border)
                                        .hover(move |s| s.bg(bg_hover).border_color(danger))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(text_2)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.start_uninstall(cx);
                                        }))
                                        .child("Uninstall"),
                                )
                            }),
                    )
                    .into_any_element()
            }
            Phase::Working { progress, step } => div()
                .flex_1()
                .w_full()
                .p(px(28.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(18.0))
                .child(
                    img(self.logo.clone())
                        .size(px(84.0))
                        .object_fit(ObjectFit::Contain),
                )
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(text_1)
                        .child(step),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(8.0))
                        .rounded(px(4.0))
                        .bg(bg_ctrl)
                        .border_1()
                        .border_color(border)
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative(progress.clamp(0.05, 1.0)))
                                .bg(accent),
                        ),
                )
                .into_any_element(),
            Phase::Done { uninstalled } => {
                let exe_path = self.install_dir.join("cat-cursor.exe");
                div()
                    .flex_1()
                    .w_full()
                    .p(px(28.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap(px(16.0))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .items_center()
                            .justify_center()
                            .gap(px(10.0))
                            .child(
                                img(self.logo.clone())
                                    .size(px(84.0))
                                    .object_fit(ObjectFit::Contain),
                            )
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(ok)
                                    .child(if uninstalled {
                                        "Cat Cursor Removed"
                                    } else {
                                        "Ready to Play!"
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(text_2)
                                    .child(if uninstalled {
                                        "Your Windows cursor has been restored."
                                    } else {
                                        "Installed to LocalAppData\\CatCursor"
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .gap(px(8.0))
                            .when(!uninstalled, |d| {
                                d.child(
                                    div()
                                        .id("btn-launch")
                                        .flex_1()
                                        .h(px(40.0))
                                        .rounded(px(8.0))
                                        .bg(accent)
                                        .hover(move |s| s.bg(accent_hover))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_pointer()
                                        .text_sm()
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(bg_canvas)
                                        .on_click(move |_, window, cx| {
                                            let _ = Command::new(&exe_path).spawn();
                                            window.remove_window();
                                            cx.quit();
                                        })
                                        .child("Launch Cat Cursor"),
                                )
                            })
                            .child(
                                div()
                                    .id("btn-done-close")
                                    .h(px(40.0))
                                    .px(px(18.0))
                                    .rounded(px(8.0))
                                    .bg(bg_ctrl)
                                    .border_1()
                                    .border_color(border)
                                    .hover(move |s| s.bg(bg_hover).border_color(border_strong))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(text_1)
                                    .on_click(|_, window, cx| {
                                        window.remove_window();
                                        cx.quit();
                                    })
                                    .child("Close"),
                            ),
                    )
                    .into_any_element()
            }
            Phase::Error(msg) => div()
                .flex_1()
                .w_full()
                .p(px(28.0))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(14.0))
                .child(
                    div()
                        .text_base()
                        .font_weight(FontWeight::BOLD)
                        .text_color(danger)
                        .child("Installation Failed"),
                )
                .child(div().text_xs().text_color(text_2).child(msg))
                .child(
                    div()
                        .id("btn-err-close")
                        .h(px(36.0))
                        .px(px(20.0))
                        .rounded(px(6.0))
                        .bg(bg_ctrl)
                        .border_1()
                        .border_color(border)
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(text_1)
                        .on_click(|_, window, cx| {
                            window.remove_window();
                            cx.quit();
                        })
                        .child("Close"),
                )
                .into_any_element(),
        };

        div()
            .size_full()
            .bg(bg_canvas)
            .border_1()
            .border_color(border_strong)
            .flex()
            .flex_col()
            .overflow_hidden()
            .child(titlebar)
            .child(body)
    }
}

fn main() {
    let uninstall_mode = std::env::args().any(|a| a == "--uninstall");

    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(460.0), px(472.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Cat Cursor Setup".into()),
                appears_transparent: true,
                traffic_light_position: None,
            }),
            window_decorations: Some(WindowDecorations::Client),
            is_resizable: false,
            is_minimizable: false,
            is_movable: true,
            focus: true,
            show: true,
            ..Default::default()
        };

        let _ = cx.open_window(options, move |_, cx| {
            cx.new(|_| InstallerView::new(uninstall_mode))
        });

        #[cfg(target_os = "windows")]
        apply_window_icon();
    });
}
