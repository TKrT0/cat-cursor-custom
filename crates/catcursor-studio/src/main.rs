#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod assets;
mod avatar;
mod config;
mod ctl;
mod lang;
mod platform;
mod sound;
mod stage_gl;
mod theme;
mod ui;
mod update;

use assets::StudioAssets;
use catcursor_core::math::Rng;
use catcursor_core::style::Style;
use config::{load_custom_styles, load_settings};
use gpui::*;
use lang::Lang;
use platform::{
    handle_single_instance, PlatformBridge, PlatformEvent, TrayCommand, TrayController,
    TraySnapshot,
};
use sound::SoundEngine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use ui::{spawn_window_signal_pump, CatStudioView, SharedAppState, WindowSignal};

enum MainLoopEvent {
    OpenWindow,
    Quit,
}

fn open_studio_window(shared: Arc<Mutex<SharedAppState>>, cx: &mut App) {
    let options = ui::os::window_options(cx);

    let _ = cx.open_window(options, move |window, cx| {
        cx.new(|cx| CatStudioView::new(shared.clone(), window, cx))
    });

    ui::os::after_open_window();
}

fn main() {
    #[cfg(target_os = "windows")]
    platform::init_dpi_awareness();

    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(|s| s.as_str()) == Some("ctl") {
        let code = ctl::run_ctl_cli(&args[2..]);
        std::process::exit(code);
    }
    let background_mode = args.iter().any(|a| a == "--background");
    let replace_existing = args.iter().any(|a| a == "--replace");

    let (kwin_tx, kwin_rx) = mpsc::channel::<PlatformEvent>();
    if handle_single_instance(background_mode, replace_existing, kwin_tx.clone()) {
        return;
    }

    let settings = load_settings();
    let builtins = Style::builtins();
    let customs = load_custom_styles();
    let lang = Lang::new(&settings.language);

    let kwin = PlatformBridge::new(kwin_tx);

    let kwin_for_vol = kwin.clone();
    let sound = SoundEngine::new(move |vol| {
        kwin_for_vol.trigger_meow(vol);
    });
    sound.set_enabled(settings.sounds);
    sound.set_volume(settings.sound_volume);

    let (cmd_tx, cmd_rx) = mpsc::channel::<TrayCommand>();
    let ctl_cmd_tx = cmd_tx.clone();

    // Forward KWin D-Bus signals & global shortcut / single-instance events
    let sound_for_cues = sound.clone();
    let cmd_tx_for_kwin = cmd_tx.clone();
    std::thread::Builder::new()
        .name("cat-cue-dispatch".into())
        .spawn(move || {
            while let Ok(ev) = kwin_rx.recv() {
                match ev {
                    PlatformEvent::SoundCue(act, animal) => sound_for_cues.play_cue(act, animal),
                    PlatformEvent::ActivateWindow => {
                        let _ = cmd_tx_for_kwin.send(TrayCommand::OpenStudio);
                    }
                    PlatformEvent::QuitApp => {
                        let _ = cmd_tx_for_kwin.send(TrayCommand::Quit);
                    }
                    PlatformEvent::ToggleGlobalShortcut => {
                        let _ = cmd_tx_for_kwin.send(TrayCommand::ToggleEnabled);
                    }
                    PlatformEvent::ToggleYarn => {
                        let _ = cmd_tx_for_kwin.send(TrayCommand::ToggleYarn);
                    }
                }
            }
        })
        .ok();

    let mut state = SharedAppState {
        settings,
        builtins,
        customs,
        lang,
        kwin,
        sound,
        tray: None,
        rng: Rng::from_time(),
        kwin_loaded: false,
        kwin_outdated: false,
        kwin_debug: String::new(),
        window_open: !background_mode,
        available_update: None,
        revision: 1,
    };

    let initial_snap = TraySnapshot::build(
        state.current_style(),
        &state.all_style_pairs(),
        state.settings.enabled,
        state.settings.sounds,
        state.settings.hide_pointer_mode,
        state.window_open,
        None,
        &state.lang,
    );
    state.tray = Some(TrayController::spawn(initial_snap, cmd_tx));
    state.apply_all_to_kwin();

    let shared = Arc::new(Mutex::new(state));
    let (main_tx, main_rx) = mpsc::channel::<MainLoopEvent>();
    let active_win_tx: Arc<Mutex<Option<Sender<WindowSignal>>>> = Arc::new(Mutex::new(None));
    let should_quit = Arc::new(AtomicBool::new(false));

    ctl::spawn_ctl_server(shared.clone(), ctl_cmd_tx, should_quit.clone());

    // Command router thread: handles tray/hotkey/D-Bus actions immediately whether the GPUI
    // Studio window is open OR closed in the system tray.
    {
        let shared = shared.clone();
        let active_win_tx = active_win_tx.clone();
        let should_quit = should_quit.clone();
        let main_tx = main_tx.clone();
        std::thread::Builder::new()
            .name("cat-cmd-router".into())
            .spawn(move || {
                while let Ok(cmd) = cmd_rx.recv() {
                    match cmd {
                        TrayCommand::OpenStudio => {
                            let sent_focus = active_win_tx
                                .lock()
                                .ok()
                                .and_then(|g| g.as_ref().map(|tx| tx.send(WindowSignal::Focus).is_ok()))
                                .unwrap_or(false);
                            if !sent_focus {
                                let _ = main_tx.send(MainLoopEvent::OpenWindow);
                            }
                        }
                        TrayCommand::CloseStudio => {
                            if let Ok(g) = active_win_tx.lock() {
                                if let Some(ref tx) = *g {
                                    let _ = tx.send(WindowSignal::Close);
                                }
                            }
                        }
                        TrayCommand::ToggleStudio => {
                            let sent_close = active_win_tx
                                .lock()
                                .ok()
                                .and_then(|g| g.as_ref().map(|tx| tx.send(WindowSignal::Close).is_ok()))
                                .unwrap_or(false);
                            if !sent_close {
                                let _ = main_tx.send(MainLoopEvent::OpenWindow);
                            }
                        }
                        TrayCommand::Quit => {
                            should_quit.store(true, Ordering::SeqCst);
                            {
                                let mut st = shared.lock().unwrap();
                                st.apply_tray_command(TrayCommand::Quit);
                            }
                            if let Ok(g) = active_win_tx.lock() {
                                if let Some(ref tx) = *g {
                                    let _ = tx.send(WindowSignal::Quit);
                                }
                            }
                            let _ = main_tx.send(MainLoopEvent::Quit);
                            break;
                        }
                        other => {
                            let mut st = shared.lock().unwrap();
                            st.apply_tray_command(other);
                        }
                    }
                }
            })
            .ok();
    }

    // Background update checker: waits 4s after startup so launch is instant, checks GitHub
    // Releases once and then every 6 hours while running in the system tray.
    {
        let shared = shared.clone();
        let should_quit = should_quit.clone();
        std::thread::Builder::new()
            .name("cat-update-check".into())
            .spawn(move || {
                let sleep_interruptible = |total_secs: u64, quit: &AtomicBool| -> bool {
                    for _ in 0..(total_secs * 2) {
                        if quit.load(Ordering::SeqCst) {
                            return false;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(500));
                    }
                    !quit.load(Ordering::SeqCst)
                };

                if !sleep_interruptible(4, &should_quit) {
                    return;
                }

                let mut last_notified: Option<String> = None;
                loop {
                    let enabled = shared
                        .lock()
                        .map(|st| st.settings.check_updates)
                        .unwrap_or(false);
                    if enabled {
                        if let Some(info) = update::fetch_latest_release() {
                            if let Ok(mut st) = shared.lock() {
                                let should_notify =
                                    last_notified.as_deref() != Some(info.version.as_str())
                                        && st.settings.dismissed_update_version != info.version;
                                st.available_update = Some(info.clone());
                                st.revision += 1;
                                st.sync_tray();
                                if should_notify {
                                    let title = st
                                        .lang
                                        .ui(
                                            "Cat Cursor v{v} available",
                                            "Cat Cursor v{v} disponible",
                                            "Cat Cursor v{v} disponible",
                                            "Cat Cursor v{v} が利用可能",
                                            "Cat Cursor v{v} 已发布",
                                        )
                                        .replace("{v}", &info.version);
                                    let body = st.lang.ui(
                                        "Open Studio or the tray menu to download the new version.",
                                        "Abre Studio o el menú de bandeja para descargar la nueva versión.",
                                        "Ouvrez Studio ou le menu de la barre pour télécharger la mise à jour.",
                                        "Studio またはトレイメニューから新バージョンをダウンロードできます。",
                                        "打开 Studio 或托盘菜单即可下载新版本。",
                                    );
                                    if let Some(ref tray) = st.tray {
                                        tray.notify_update(&title, &body);
                                    }
                                    last_notified = Some(info.version);
                                }
                            }
                        }
                    }
                    if !sleep_interruptible(6 * 60 * 60, &should_quit) {
                        break;
                    }
                }
            })
            .ok();
    }

    // On macOS, AppKit's NSApplication runloop must run ONCE for the lifetime of the process.
    // Closing Studio hides cleanly to the Menu Bar (Accessory policy) instead of quitting.
    #[cfg(target_os = "macos")]
    {
        let shared_run = shared.clone();
        let active_win_tx_run = active_win_tx.clone();
        let should_quit_run = should_quit.clone();
        Application::new()
            .with_assets(StudioAssets)
            .run(move |cx: &mut App| {
                {
                    let shared_close = shared_run.clone();
                    let active_close = active_win_tx_run.clone();
                    cx.on_window_closed(move |cx| {
                        if cx.windows().is_empty() {
                            if let Ok(mut g) = active_close.lock() {
                                *g = None;
                            }
                            if let Ok(mut st) = shared_close.lock() {
                                st.window_open = false;
                                st.save();
                                st.sync_tray();
                            }
                            platform::macos::set_activation_policy(false);
                        }
                    })
                    .detach();
                }

                if !background_mode {
                    platform::macos::set_activation_policy(true);
                    let (win_tx, win_rx) = mpsc::channel::<WindowSignal>();
                    if let Ok(mut g) = active_win_tx_run.lock() {
                        *g = Some(win_tx);
                    }
                    if let Ok(mut st) = shared_run.lock() {
                        st.window_open = true;
                        st.sync_tray();
                    }
                    open_studio_window(shared_run.clone(), cx);
                    spawn_window_signal_pump(win_rx, cx);
                } else {
                    platform::macos::set_activation_policy(false);
                }

                let shared_loop = shared_run.clone();
                let active_loop = active_win_tx_run.clone();
                let quit_loop = should_quit_run.clone();
                cx.spawn(async move |cx| loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(50))
                        .await;
                    let mut open_req = false;
                    let mut quit_req = false;
                    while let Ok(ev) = main_rx.try_recv() {
                        match ev {
                            MainLoopEvent::OpenWindow => open_req = true,
                            MainLoopEvent::Quit => quit_req = true,
                        }
                    }
                    if quit_req || quit_loop.load(Ordering::SeqCst) {
                        let _ = cx.update(|app| {
                            platform::macos::remove_status_item();
                            app.quit();
                        });
                        break;
                    }
                    if open_req {
                        let _ = cx.update(|app| {
                            platform::macos::set_activation_policy(true);
                            if let Some(win) = app.windows().first().copied() {
                                let _ = win.update(app, |_, window, _| {
                                    window.activate_window();
                                });
                            } else {
                                let (win_tx, win_rx) = mpsc::channel::<WindowSignal>();
                                if let Ok(mut g) = active_loop.lock() {
                                    *g = Some(win_tx);
                                }
                                if let Ok(mut st) = shared_loop.lock() {
                                    st.window_open = true;
                                    st.sync_tray();
                                }
                                open_studio_window(shared_loop.clone(), app);
                                spawn_window_signal_pump(win_rx, app);
                            }
                        });
                    }
                })
                .detach();
            });
    }

    // Daemon + On-Demand GPUI Studio loop (Linux & Windows):
    // Closing the GPUI Studio window returns cleanly from Application::run() and drops all
    // GPU/window memory while keeping the System Tray, overlay, hotkey, and audio alive!
    #[cfg(not(target_os = "macos"))]
    {
    let mut open_now = !background_mode;
    loop {
        if should_quit.load(Ordering::SeqCst) {
            break;
        }

        if open_now {
            let (win_tx, win_rx) = mpsc::channel::<WindowSignal>();
            if let Ok(mut g) = active_win_tx.lock() {
                *g = Some(win_tx);
            }
            if let Ok(mut st) = shared.lock() {
                st.window_open = true;
                st.sync_tray();
            }

            let shared_run = shared.clone();
            Application::new()
                .with_assets(StudioAssets)
                .run(move |cx: &mut App| {
                    ui::os::register_window_closed_handler(cx);
                    open_studio_window(shared_run, cx);
                    spawn_window_signal_pump(win_rx, cx);
                });

            ui::os::after_run_cleanup();

            if let Ok(mut g) = active_win_tx.lock() {
                *g = None;
            }
            if let Ok(mut st) = shared.lock() {
                st.window_open = false;
                st.save();
                st.sync_tray();
            }
            if should_quit.load(Ordering::SeqCst) {
                break;
            }
            // Drain any stale OpenWindow events queued right before closing
            while let Ok(ev) = main_rx.try_recv() {
                if matches!(ev, MainLoopEvent::Quit) {
                    should_quit.store(true, Ordering::SeqCst);
                    break;
                }
            }
            if should_quit.load(Ordering::SeqCst) {
                break;
            }
        }

        // Wait silently in System Tray until the user clicks the tray icon or quits
        match main_rx.recv() {
            Ok(MainLoopEvent::OpenWindow) => open_now = true,
            Ok(MainLoopEvent::Quit) | Err(_) => break,
        }
    }
    }

    // Final cleanup on explicit quit
    if let Ok(st) = shared.lock() {
        st.save();
        st.kwin.unload_effect();
    }
}
