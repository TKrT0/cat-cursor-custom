use crate::avatar::make_tray_icon;
use crate::lang::Lang;
use catcursor_core::style::Style;
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Category, Icon, MenuItem, Status, ToolTip, Tray};
use std::sync::mpsc::Sender;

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
    pub all_styles: Vec<(String, String)>, // (id, display_name)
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
    pub label_tooltip_desc: String,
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
            label_tooltip_desc: lang.ui(
                "Left click: Studio · Middle click: Toggle · Right click: Menu",
                "Clic izq.: Studio · Clic medio: Activar/Desactivar · Clic der.: Menú",
                "Clic gauche : Studio · Clic milieu : Basculer · Clic droit : Menu",
                "左クリック: Studio · 中クリック: 切替 · 右クリック: メニュー",
                "左键: Studio · 中键: 开关 · 右键: 菜单",
            ),
        }
    }
}

pub struct CatTray {
    snap: TraySnapshot,
    tx: Sender<TrayCommand>,
}

impl Tray for CatTray {
    fn id(&self) -> String {
        "cat-cursor".into()
    }

    fn category(&self) -> Category {
        Category::ApplicationStatus
    }

    fn status(&self) -> Status {
        Status::Active
    }

    fn title(&self) -> String {
        "Cat Cursor".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![
            make_tray_icon(&self.snap.current_style, self.snap.enabled, !self.snap.sounds, 32),
            make_tray_icon(&self.snap.current_style, self.snap.enabled, !self.snap.sounds, 64),
        ]
    }

    fn tool_tip(&self) -> ToolTip {
        let st = if self.snap.enabled {
            &self.snap.label_state_on
        } else {
            &self.snap.label_state_off
        };
        ToolTip {
            title: format!("Cat Cursor — {} ({})", self.snap.current_name, st),
            description: self.snap.label_tooltip_desc.clone(),
            ..Default::default()
        }
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::ToggleStudio);
    }

    fn secondary_activate(&mut self, _x: i32, _y: i32) {
        let _ = self.tx.send(TrayCommand::ToggleEnabled);
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let state_txt = if self.snap.enabled {
            &self.snap.label_state_on
        } else {
            &self.snap.label_state_off
        };
        let header = StandardItem {
            label: format!("{} · {}", self.snap.current_name, state_txt),
            enabled: false,
            ..Default::default()
        };

        let toggle = StandardItem {
            label: format!(
                "{}  (Ctrl+Alt+Shift+C)",
                if self.snap.enabled {
                    &self.snap.label_off
                } else {
                    &self.snap.label_on
                }
            ),
            icon_name: if self.snap.enabled {
                "media-playback-pause".into()
            } else {
                "media-playback-start".into()
            },
            activate: Box::new(|this: &mut Self| {
                let _ = this.tx.send(TrayCommand::ToggleEnabled);
            }),
            ..Default::default()
        };

        let selected_char_idx = self
            .snap
            .all_styles
            .iter()
            .position(|(id, _)| *id == self.snap.current_style.id)
            .unwrap_or(0);
        let char_options: Vec<RadioItem> = self
            .snap
            .all_styles
            .iter()
            .map(|(_, name)| RadioItem {
                label: name.clone(),
                ..Default::default()
            })
            .collect();
        let char_submenu = SubMenu {
            label: self.snap.label_style.clone(),
            icon_name: "face-smile".into(),
            submenu: vec![
                RadioGroup {
                    selected: selected_char_idx,
                    select: Box::new(|this: &mut Self, idx| {
                        if let Some((id, _)) = this.snap.all_styles.get(idx) {
                            let _ = this.tx.send(TrayCommand::SelectStyle(id.clone()));
                        }
                    }),
                    options: char_options,
                }
                .into(),
                MenuItem::Separator,
                StandardItem {
                    label: self.snap.label_surprise.clone(),
                    icon_name: "roll".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayCommand::SurpriseMe);
                    }),
                    ..Default::default()
                }
                .into(),
            ],
            ..Default::default()
        };

        let ptr_selected = match self.snap.hide_pointer_mode {
            1 => 0,
            2 => 1,
            _ => 2,
        };
        let ptr_submenu = SubMenu {
            label: self.snap.label_pointer.clone(),
            icon_name: "input-mouse".into(),
            submenu: vec![RadioGroup {
                selected: ptr_selected,
                select: Box::new(|this: &mut Self, idx| {
                    let mode = match idx {
                        0 => 1,
                        1 => 2,
                        _ => 0,
                    };
                    let _ = this.tx.send(TrayCommand::SetHidePointerMode(mode));
                }),
                options: vec![
                    RadioItem {
                        label: self.snap.label_ptr_smart.clone(),
                        ..Default::default()
                    },
                    RadioItem {
                        label: self.snap.label_ptr_always.clone(),
                        ..Default::default()
                    },
                    RadioItem {
                        label: self.snap.label_ptr_keep.clone(),
                        ..Default::default()
                    },
                ],
            }
            .into()],
            ..Default::default()
        };

        let yarn = StandardItem {
            label: self.snap.label_yarn.clone(),
            icon_name: "games-highscores".into(),
            activate: Box::new(|this: &mut Self| {
                let _ = this.tx.send(TrayCommand::ToggleYarn);
            }),
            ..Default::default()
        };

        let sounds = CheckmarkItem {
            label: self.snap.label_sounds.clone(),
            checked: self.snap.sounds,
            icon_name: if self.snap.sounds {
                "audio-volume-high".into()
            } else {
                "audio-volume-muted".into()
            },
            activate: Box::new(|this: &mut Self| {
                let _ = this.tx.send(TrayCommand::ToggleSounds);
            }),
            ..Default::default()
        };

        let open_studio = if self.snap.window_open {
            StandardItem {
                label: format!("{} Studio", self.snap.label_hide_window),
                icon_name: "window-close".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::CloseStudio);
                }),
                ..Default::default()
            }
        } else {
            StandardItem {
                label: self.snap.label_customize.clone(),
                icon_name: "configure".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.tx.send(TrayCommand::OpenStudio);
                }),
                ..Default::default()
            }
        };

        let quit = StandardItem {
            label: self.snap.label_quit.clone(),
            icon_name: "application-exit".into(),
            activate: Box::new(|this: &mut Self| {
                let _ = this.tx.send(TrayCommand::Quit);
            }),
            ..Default::default()
        };

        let mut items: Vec<MenuItem<Self>> = vec![header.into()];
        if let Some(ref upd_lbl) = self.snap.update_label {
            items.push(MenuItem::Separator);
            items.push(
                StandardItem {
                    label: upd_lbl.clone(),
                    icon_name: "system-software-update".into(),
                    activate: Box::new(|this: &mut Self| {
                        let _ = this.tx.send(TrayCommand::OpenUpdate);
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items.extend([
            MenuItem::Separator,
            toggle.into(),
            char_submenu.into(),
            ptr_submenu.into(),
            yarn.into(),
            sounds.into(),
            MenuItem::Separator,
            open_studio.into(),
            quit.into(),
        ]);
        items
    }
}

pub struct TrayController {
    handle: Option<Handle<CatTray>>,
}

impl TrayController {
    pub fn spawn(snap: TraySnapshot, tx: Sender<TrayCommand>) -> Self {
        let tray = CatTray { snap, tx };
        let handle = match tray.assume_sni_available(true).spawn() {
            Ok(h) => Some(h),
            Err(e) => {
                eprintln!("cat-cursor: failed to register KDE system tray icon: {e}");
                None
            }
        };
        Self { handle }
    }

    pub fn update(&self, snap: TraySnapshot) {
        if let Some(ref h) = self.handle {
            h.update(move |t| {
                t.snap = snap;
            });
        }
    }

    pub fn notify_update(&self, title: &str, body: &str) {
        crate::update::send_linux_desktop_notification(title, body);
    }
}
