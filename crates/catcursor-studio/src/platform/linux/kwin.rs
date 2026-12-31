use futures_util::StreamExt;
#[cfg(feature = "kwin")]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
#[cfg(feature = "kwin")]
use std::sync::Arc;
use zbus::{Connection, Proxy};

#[cfg(feature = "kwin")]
const KWIN_BUS: &str = "org.kde.KWin";
#[cfg(feature = "kwin")]
const EFFECTS_PATH: &str = "/Effects";
#[cfg(feature = "kwin")]
const EFFECTS_IFACE: &str = "org.kde.kwin.Effects";
#[cfg(feature = "kwin")]
const EFFECT_ID: &str = "catcursor_effect";
#[cfg(feature = "kwin")]
const LEGACY_EFFECT_ID: &str = "catcursor";
#[cfg(feature = "kwin")]
const CAT_PATH: &str = "/CatCursor";
#[cfg(feature = "kwin")]
const CAT_IFACE: &str = "org.kde.kwin.CatCursor";

const APP_BUS: &str = "org.kde.CatCursorApp";
const APP_PATH: &str = "/App";
const APP_IFACE: &str = "org.kde.CatCursorApp";

pub use crate::platform::PlatformEvent as KWinEvent;

struct AppInstanceIface {
    tx: Sender<KWinEvent>,
}

#[zbus::interface(name = "org.kde.CatCursorApp")]
impl AppInstanceIface {
    fn activate(&self) {
        let _ = self.tx.send(KWinEvent::ActivateWindow);
    }

    fn quit_app(&self) {
        let _ = self.tx.send(KWinEvent::QuitApp);
    }

    fn toggle_enabled(&self) {
        let _ = self.tx.send(KWinEvent::ToggleGlobalShortcut);
    }

    fn toggle_yarn(&self) {
        let _ = self.tx.send(KWinEvent::ToggleYarn);
    }
}

/// Checks if another instance of `cat-cursor` is already registered on D-Bus.
/// Returns `true` if we should exit (existing instance was activated).
pub fn handle_single_instance(background: bool, replace: bool, events_tx: Sender<KWinEvent>) -> bool {
    let Ok(conn) = pollster::block_on(Connection::session()) else {
        return false;
    };

    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--toggle") {
        let _ = pollster::block_on(conn.call_method(
            Some(APP_BUS),
            APP_PATH,
            Some(APP_IFACE),
            "ToggleEnabled",
            &(),
        ));
        return true;
    }
    if args.iter().any(|a| a == "--yarn") {
        let _ = pollster::block_on(conn.call_method(
            Some(APP_BUS),
            APP_PATH,
            Some(APP_IFACE),
            "ToggleYarn",
            &(),
        ));
        return true;
    }

    if replace {
        let _ = pollster::block_on(conn.call_method(
            Some(APP_BUS),
            APP_PATH,
            Some(APP_IFACE),
            "QuitApp",
            &(),
        ));
    }

    let registered = pollster::block_on(async {
        let _ = conn
            .object_server()
            .at(APP_PATH, AppInstanceIface { tx: events_tx.clone() })
            .await;
        let attempts = if replace { 30 } else { 1 };
        for i in 0..attempts {
            if let Ok(reply) = conn
                .request_name_with_flags(
                    APP_BUS,
                    zbus::fdo::RequestNameFlags::DoNotQueue.into(),
                )
                .await
            {
                if matches!(
                    reply,
                    zbus::fdo::RequestNameReply::PrimaryOwner
                        | zbus::fdo::RequestNameReply::AlreadyOwner
                ) {
                    return true;
                }
            }
            if i + 1 < attempts {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        false
    });

    if !registered {
        if !background {
            let _ = pollster::block_on(conn.call_method(
                Some(APP_BUS),
                APP_PATH,
                Some(APP_IFACE),
                "Activate",
                &(),
            ));
        }
        return true;
    }

    // Keep connection alive in background so D-Bus service & KGlobalAccel listener stay active
    let use_kglobalaccel = std::env::var_os("KDE_FULL_SESSION").is_some();
    std::thread::Builder::new()
        .name("cat-app-dbus".into())
        .spawn(move || {
            pollster::block_on(async move {
                if use_kglobalaccel {
                    // Register global KDE shortcut Ctrl+Alt+Shift+C via org.kde.kglobalaccel
                    // Qt::CTRL (0x04000000) | Qt::ALT (0x08000000) | Qt::SHIFT (0x02000000) | Qt::Key_C (0x43)
                    const KEY_COMBO: i32 = 0x0400_0000 | 0x0800_0000 | 0x0200_0000 | 0x43;
                    let action_id = [
                        "cat-cursor",
                        "toggle_cat_cursor",
                        "Cat Cursor",
                        "Toggle Cat Cursor",
                    ];
                    let _ = conn
                        .call_method(
                            Some("org.kde.kglobalaccel"),
                            "/kglobalaccel",
                            Some("org.kde.KGlobalAccel"),
                            "doRegister",
                            &(action_id.as_slice(),),
                        )
                        .await;
                    let _ = conn
                        .call_method(
                            Some("org.kde.kglobalaccel"),
                            "/kglobalaccel",
                            Some("org.kde.KGlobalAccel"),
                            "setShortcut",
                            &(action_id.as_slice(), vec![KEY_COMBO], 0x2u32),
                        )
                        .await;

                    if let Ok(proxy) = Proxy::new(
                        &conn,
                        "org.kde.kglobalaccel",
                        "/component/cat_2dcursor",
                        "org.kde.kglobalaccel.Component",
                    )
                    .await
                    {
                        if let Ok(mut stream) = proxy.receive_signal("globalShortcutPressed").await {
                            while let Some(msg) = stream.next().await {
                                if let Ok((_, act_name, _)) =
                                    msg.body().deserialize::<(String, String, i64)>()
                                {
                                    if act_name == "toggle_cat_cursor" {
                                        let _ = events_tx.send(KWinEvent::ToggleGlobalShortcut);
                                    }
                                }
                            }
                        }
                    }
                }
                // Keep D-Bus connection alive forever
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(3600));
                }
            });
        })
        .ok();

    false
}

#[cfg(feature = "kwin")]
pub struct KWinBridge {
    conn: Option<Connection>,
    loaded_by_us: AtomicBool,
}

#[cfg(feature = "kwin")]
impl KWinBridge {
    pub fn new(events_tx: Sender<KWinEvent>) -> Arc<Self> {
        let conn = pollster::block_on(Connection::session()).ok();

        // Spawn lightweight background listener for org.kde.kwin.CatCursor.soundCue(i32, i32)
        if let Some(c) = conn.clone() {
            std::thread::Builder::new()
                .name("kwin-dbus-signals".into())
                .spawn(move || {
                    pollster::block_on(async move {
                        let Ok(proxy) = Proxy::new(&c, KWIN_BUS, CAT_PATH, CAT_IFACE).await else {
                            return;
                        };
                        let Ok(mut stream) = proxy.receive_signal("soundCue").await else {
                            return;
                        };
                        while let Some(msg) = stream.next().await {
                            if let Ok((act_id, animal_id)) = msg.body().deserialize::<(i32, i32)>() {
                                let _ = events_tx.send(KWinEvent::SoundCue(act_id, animal_id));
                            }
                        }
                    });
                })
                .ok();
        }

        Arc::new(Self {
            conn,
            loaded_by_us: AtomicBool::new(false),
        })
    }

    pub fn is_effect_loaded(&self) -> bool {
        let Some(ref conn) = self.conn else {
            return false;
        };
        pollster::block_on(async {
            let reply = conn
                .call_method(
                    Some(KWIN_BUS),
                    EFFECTS_PATH,
                    Some(EFFECTS_IFACE),
                    "isEffectLoaded",
                    &(EFFECT_ID,),
                )
                .await
                .ok()?;
            reply.body().deserialize::<bool>().ok()
        })
        .unwrap_or(false)
    }

    pub fn debug_state(&self) -> String {
        let Some(ref conn) = self.conn else {
            return String::new();
        };
        pollster::block_on(async {
            let reply = conn
                .call_method(Some(KWIN_BUS), CAT_PATH, Some(CAT_IFACE), "debugState", &())
                .await
                .ok()?;
            reply.body().deserialize::<String>().ok()
        })
        .unwrap_or_default()
    }

    pub fn load_effect(&self) -> bool {
        let Some(ref conn) = self.conn else {
            return false;
        };
        let ok = pollster::block_on(async {
            // Unload legacy effect id if present
            let _ = conn
                .call_method(
                    Some(KWIN_BUS),
                    EFFECTS_PATH,
                    Some(EFFECTS_IFACE),
                    "unloadEffect",
                    &(LEGACY_EFFECT_ID,),
                )
                .await;
            let loaded = conn
                .call_method(
                    Some(KWIN_BUS),
                    EFFECTS_PATH,
                    Some(EFFECTS_IFACE),
                    "loadEffect",
                    &(EFFECT_ID,),
                )
                .await
                .ok()
                .and_then(|r| r.body().deserialize::<bool>().ok())
                .unwrap_or(false);
            loaded
        });
        let final_ok = ok || self.is_effect_loaded();
        if final_ok {
            self.loaded_by_us.store(true, Ordering::Relaxed);
        }
        final_ok
    }

    pub fn unload_effect(&self) {
        let Some(ref conn) = self.conn else {
            return;
        };
        pollster::block_on(async {
            for id in [EFFECT_ID, LEGACY_EFFECT_ID] {
                let _ = conn
                    .call_method(
                        Some(KWIN_BUS),
                        EFFECTS_PATH,
                        Some(EFFECTS_IFACE),
                        "unloadEffect",
                        &(id,),
                    )
                    .await;
            }
        });
        self.loaded_by_us.store(false, Ordering::Relaxed);
    }

    fn call_void<B: serde::Serialize + zbus::zvariant::DynamicType>(&self, method: &str, body: B) {
        let Some(ref conn) = self.conn else {
            return;
        };
        let _ = pollster::block_on(conn.call_method(
            Some(KWIN_BUS),
            CAT_PATH,
            Some(CAT_IFACE),
            method,
            &body,
        ));
    }

    pub fn set_enabled(&self, enabled: bool) {
        if enabled && !self.is_effect_loaded() {
            self.load_effect();
        }
        self.call_void("setEnabled", (enabled,));
    }

    pub fn set_style_json(&self, json: &str) {
        self.call_void("setStyleJson", (json,));
    }

    pub fn set_says_text(&self, says: &str) {
        self.call_void("setSaysText", (says,));
    }

    pub fn set_size(&self, percent: f64) {
        self.call_void("setSize", (percent,));
    }

    pub fn set_opacity(&self, opacity: f64) {
        self.call_void("setOpacity", (opacity,));
    }

    pub fn set_hide_pointer_mode(&self, mode: i32) {
        self.call_void("setHidePointerMode", (mode,));
    }

    pub fn set_show_dot(&self, show: bool) {
        self.call_void("setShowDot", (show,));
    }

    pub fn set_hide_typing(&self, hide: bool) {
        self.call_void("setHideTyping", (hide,));
    }

    pub fn set_allow_sleep(&self, allow: bool) {
        self.call_void("setAllowSleep", (allow,));
    }

    pub fn set_window_reactions(&self, enabled: bool) {
        self.call_void("setWindowReactions", (enabled,));
    }

    pub fn set_toy(&self, toy_id: u32) {
        self.call_void("setToy", (toy_id,));
    }

    pub fn set_look_red(&self, red: bool) {
        self.call_void("setLookRed", (red,));
    }

    pub fn toggle_yarn(&self) {
        self.call_void("toggleYarn", ());
    }

    pub fn trigger_meow(&self, loudness: f64) {
        self.call_void("triggerMeow", (loudness,));
    }
}

#[cfg(feature = "kwin")]
impl Drop for KWinBridge {
    fn drop(&mut self) {
        if self.loaded_by_us.load(Ordering::Relaxed) {
            self.unload_effect();
        }
    }
}
