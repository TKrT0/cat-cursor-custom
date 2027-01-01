//! macOS-specific GPUI Studio chrome: native left traffic-light inset, AppKit resize & zoom,
//! and clean macOS titlebar without duplicate Windows/Linux window buttons.

use super::{CatStudioView, WindowSignal};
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
            traffic_light_position: Some(point(px(14.0), px(16.0))),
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

pub fn after_open_window() {}

pub fn register_window_closed_handler(_cx: &mut App) {
    // Handled inside main.rs on macOS so closing Studio hides to the Menu Bar
    // without terminating the persistent AppKit runloop.
}

pub fn close_window<V: 'static>(window: &mut Window, _cx: &mut Context<V>) {
    window.remove_window();
}

pub fn after_run_cleanup() {}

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
        if quit {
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
        if close {
            let _ = cx.update(|app| {
                for win in app.windows() {
                    let _ = win.update(app, |_, window, _| {
                        window.remove_window();
                    });
                }
            });
            break;
        }
        if focus {
            let _ = cx.update(|app| {
                crate::platform::macos::set_activation_policy(true);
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
    // Reserve space on the left for macOS native close/minimize/zoom traffic lights.
    px(78.0)
}

pub fn window_corner_radius(is_maximized: bool) -> Pixels {
    if is_maximized {
        px(0.0)
    } else {
        px(12.0)
    }
}

pub fn configure_drag_area(d: Div) -> Div {
    d.window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |ev, window, _| {
            if ev.click_count >= 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        })
}

pub fn render_resize_edges(_is_maximized: bool) -> Div {
    // AppKit manages native window resizing on macOS.
    div()
}

pub fn render_window_controls(
    _is_maximized: bool,
    _t: Theme,
    _min_tip: String,
    _max_tip: String,
    _close_tip: String,
    _cx: &mut Context<CatStudioView>,
) -> Div {
    // macOS uses native left-aligned traffic-light buttons; omit Windows/Linux controls.
    div()
}

pub fn backend_connected_label(lang: &Lang, debug_state: &str) -> String {
    if debug_state == "macos-metal" {
        lang.ui(
            "macOS Metal Overlay",
            "macOS Metal Overlay",
            "macOS Metal Overlay",
            "macOS Metal オーバーレイ",
            "macOS Metal 叠加层",
        )
    } else {
        lang.ui(
            "macOS Studio",
            "macOS Studio",
            "macOS Studio",
            "macOS Studio",
            "macOS Studio",
        )
    }
}
