//! Windows 10/11-specific GPUI Studio chrome, Win32 Snap Layouts / DWM controls, and lifecycle.
//!
//! Preserves all GPUI 0.2.2 Windows invariants documented in `AGENTS.md`:
//! - Uses `WindowControlArea::Min` / `WindowControlArea::Max` (native Win11 Snap Layouts + restore;
//!   never `window.zoom_window()`).
//! - Leaves drag area free of `.on_mouse_down` so `WM_NCLBUTTONDOWN` / `WM_NCLBUTTONDBLCLK` work.
//! - Calls `platform::apply_window_icon()` after window creation and
//!   `platform::drain_thread_quit_messages()` after `Application::run()` exits.

use super::{icon, make_tooltip, CatStudioView, WindowSignal};
use crate::lang::Lang;
use crate::theme::Theme;
use gpui::*;
use std::sync::mpsc::Receiver;
use std::time::Duration;

pub fn window_options(cx: &mut App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(1120.0), px(740.0)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Cat Cursor".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_decorations: Some(WindowDecorations::Client),
        window_min_size: Some(size(px(900.0), px(620.0))),
        app_id: Some("cat-cursor".into()),
        focus: true,
        show: true,
        is_resizable: true,
        is_minimizable: true,
        is_movable: true,
        ..Default::default()
    }
}

pub fn after_open_window() {
    crate::platform::apply_window_icon();
}

pub fn register_window_closed_handler(cx: &mut App) {
    cx.on_window_closed(|cx| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
}

pub fn close_window<V: 'static>(window: &mut Window, cx: &mut Context<V>) {
    window.remove_window();
    cx.quit();
}

pub fn after_run_cleanup() {
    crate::platform::drain_thread_quit_messages();
}

pub fn spawn_window_signal_pump(rx: Receiver<WindowSignal>, cx: &mut App) {
    cx.spawn(async move |cx| loop {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        let mut focus = false;
        let mut close = false;
        let mut quit = false;
        while let Ok(sig) = rx.try_recv() {
            match sig {
                WindowSignal::Focus => focus = true,
                WindowSignal::Close => close = true,
                WindowSignal::Quit => quit = true,
            }
        }
        if quit || close {
            let _ = cx.update(|app| {
                for win in app.windows() {
                    let _ = win.update(app, |_, window, _| {
                        window.remove_window();
                    });
                }
                app.quit();
            });
            break;
        }
        if focus {
            let _ = cx.update(|app| {
                if let Some(win) = app.windows().first().copied() {
                    let _ = win.update(app, |_, window, _| {
                        window.activate_window();
                    });
                }
            });
        }
    })
    .detach();
}

pub fn titlebar_left_inset() -> Pixels {
    px(16.0)
}

pub fn window_corner_radius(_is_maximized: bool) -> Pixels {
    // DWM applies native Windows 11 rounded corners and 1px frame border automatically.
    px(0.0)
}

pub fn configure_drag_area(d: Div) -> Div {
    // Native Win32 `HTCAPTION` handles drag, Aero Snap, and double-click maximize/restore.
    d.window_control_area(WindowControlArea::Drag)
}

pub fn render_resize_edges(_is_maximized: bool) -> Div {
    // Win32 `WM_NCHITTEST` provides native 8-edge resize borders.
    div()
}

pub fn render_window_controls(
    is_maximized: bool,
    t: Theme,
    _min_tip: String,
    _max_tip: String,
    close_tip: String,
    cx: &mut Context<CatStudioView>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(4.0))
        .flex_shrink_0()
        .child(
            div()
                .w(px(1.0))
                .h(px(16.0))
                .mx(px(4.0))
                .bg(t.border_hairline)
                .flex_shrink_0(),
        )
        .child(
            div()
                .id("wc-min")
                .size(px(32.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0))
                .hover(move |st| st.bg(t.bg_hover).border_color(t.border_hairline))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .window_control_area(WindowControlArea::Min)
                .child(icon("icons/minimize.svg", 12.0, t.text_secondary)),
        )
        .child(
            div()
                .id("wc-max")
                .size(px(32.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0))
                .hover(move |st| st.bg(t.bg_hover).border_color(t.border_hairline))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .window_control_area(WindowControlArea::Max)
                .child(icon(
                    if is_maximized {
                        "icons/restore.svg"
                    } else {
                        "icons/maximize.svg"
                    },
                    11.0,
                    t.text_secondary,
                )),
        )
        .child(
            div()
                .id("wc-close")
                .size(px(32.0))
                .rounded(px(6.0))
                .border_1()
                .border_color(rgba(0))
                .hover(move |st| st.bg(t.danger).border_color(t.danger))
                .flex()
                .items_center()
                .justify_center()
                .flex_shrink_0()
                .cursor_pointer()
                .tooltip(make_tooltip(close_tip, t))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.commit_text_edit(cx);
                    this.shared.lock().unwrap().save();
                    close_window(window, cx);
                }))
                .child(icon("icons/close.svg", 12.0, t.text_primary)),
        )
}

pub fn backend_connected_label(lang: &Lang, _debug_state: &str) -> String {
    lang.ui(
        "Overlay active",
        "Overlay activo",
        "Overlay actif",
        "オーバーレイ有効",
        "悬浮层已启用",
    )
}
