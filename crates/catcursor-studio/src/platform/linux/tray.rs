use crate::avatar::make_tray_icon;
use crate::platform::{TrayCommand, TraySnapshot};
use ksni::blocking::{Handle, TrayMethods};
use ksni::menu::{CheckmarkItem, RadioGroup, RadioItem, StandardItem, SubMenu};
use ksni::{Category, Icon, MenuItem, Status, ToolTip, Tray};
use std::sync::mpsc::Sender;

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
