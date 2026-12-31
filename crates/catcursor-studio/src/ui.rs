use crate::avatar::{
    make_app_logo_image, make_gpui_avatar, make_gpui_avatar_gray, make_gpui_pattern_swatch,
};
use crate::config::{
    is_autostart_enabled, save_custom_styles, save_settings, set_autostart_enabled, AppSettings,
};
use crate::lang::Lang;
use crate::platform::{PlatformBridge, TrayCommand, TrayController, TraySnapshot};
use crate::sound::SoundEngine;
use crate::stage_gl::StageRenderer;
use crate::theme::{
    format_hex, hex_to_rgba, hsv_to_rgb, hsv_to_rgba, normalize_hex_input, parse_rgb, rgb_to_hsv,
    Theme, CURATED_COLORS, CURATED_EMOJIS,
};
use crate::update::{open_release_url, UpdateInfo, REPO_RELEASES_URL};
use catcursor_core::json::style_to_json;
use catcursor_core::math::Rng;
use catcursor_core::style::{Accessory, Animal, Pattern, Power, Style};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct SharedAppState {
    pub settings: AppSettings,
    pub builtins: Vec<Style>,
    pub customs: Vec<Style>,
    pub lang: Lang,
    pub kwin: Arc<PlatformBridge>,
    pub sound: Arc<SoundEngine>,
    pub tray: Option<TrayController>,
    pub rng: Rng,
    pub kwin_loaded: bool,
    pub kwin_outdated: bool,
    pub kwin_debug: String,
    pub window_open: bool,
    pub available_update: Option<UpdateInfo>,
    pub revision: u64,
}

impl SharedAppState {
    pub fn visible_update(&self) -> Option<UpdateInfo> {
        self.available_update
            .as_ref()
            .filter(|u| u.version != self.settings.dismissed_update_version)
            .cloned()
    }

    pub fn is_builtin(&self, id: &str) -> bool {
        self.builtins.iter().any(|b| b.id == id)
    }

    pub fn current_style(&self) -> Style {
        if let Some(c) = self.customs.iter().find(|s| s.id == self.settings.selected_id) {
            return c.clone();
        }
        if let Some(b) = self.builtins.iter().find(|s| s.id == self.settings.selected_id) {
            return b.clone();
        }
        self.builtins.first().cloned().unwrap_or_default()
    }

    pub fn style_display_name(&self, s: &Style) -> String {
        if self.is_builtin(&s.id) {
            self.lang.style_title(&s.id, &s.name)
        } else {
            s.name.clone()
        }
    }

    pub fn current_says(&self) -> String {
        let s = self.current_style();
        if self.is_builtin(&s.id) {
            self.lang.says_word(&s.word)
        } else {
            s.word
        }
    }

    pub fn all_style_pairs(&self) -> Vec<(String, String)> {
        let mut out = Vec::with_capacity(self.builtins.len() + self.customs.len());
        for s in &self.builtins {
            out.push((s.id.clone(), self.style_display_name(s)));
        }
        for s in &self.customs {
            out.push((s.id.clone(), s.name.clone()));
        }
        out
    }

    pub fn save(&self) {
        save_settings(&self.settings);
        save_custom_styles(&self.customs);
    }

    pub fn refresh_kwin_status(&mut self) {
        let loaded = self.kwin.is_effect_loaded();
        let dbg = if loaded {
            self.kwin.debug_state()
        } else {
            String::new()
        };
        self.kwin_loaded = loaded;
        self.kwin_outdated =
            loaded && !dbg.starts_with("v5-fullmouse") && !dbg.starts_with("wlroots");
        self.kwin_debug = dbg;
    }

    pub fn push_style_to_kwin(&self) {
        let st = self.current_style();
        self.kwin.set_style_json(&style_to_json(&st));
        self.kwin.set_says_text(&self.current_says());
    }

    pub fn apply_all_to_kwin(&mut self) {
        if self.settings.enabled {
            self.kwin.load_effect();
        }
        self.kwin.set_enabled(self.settings.enabled);
        self.kwin.set_size(self.settings.size);
        self.kwin.set_opacity(self.settings.opacity);
        self.kwin
            .set_hide_pointer_mode(self.settings.hide_pointer_mode);
        self.kwin.set_show_dot(self.settings.show_dot);
        self.kwin.set_hide_typing(self.settings.hide_typing);
        self.kwin.set_allow_sleep(self.settings.allow_sleep);
        self.kwin
            .set_window_reactions(self.settings.window_reactions);
        self.kwin.set_toy(self.settings.toy);
        self.kwin.set_look_red(self.settings.red_look);
        self.push_style_to_kwin();
        self.refresh_kwin_status();
    }

    pub fn sync_tray(&self) {
        if let Some(ref tray) = self.tray {
            let upd_ver = self.visible_update();
            let snap = TraySnapshot::build(
                self.current_style(),
                &self.all_style_pairs(),
                self.settings.enabled,
                self.settings.sounds,
                self.settings.hide_pointer_mode,
                self.window_open,
                upd_ver.as_ref().map(|u| u.version.as_str()),
                &self.lang,
            );
            tray.update(snap);
        }
    }

    pub fn edit_current_style(&mut self, f: impl FnOnce(&mut Style)) {
        let mut st = self.current_style();
        f(&mut st);
        if self.is_builtin(&st.id) {
            let suffix = (self.rng.next_u64() & 0xFFFF_FFFF) as u32;
            let new_id = format!("custom-{suffix:08x}");
            let base = self.style_display_name(&st);
            let tpl = self.lang.tr("edit.copyName", "My {name}");
            let orig_name = self
                .builtins
                .iter()
                .find(|b| b.id == self.settings.selected_id)
                .map(|b| b.name.as_str())
                .unwrap_or("");
            st.id = new_id.clone();
            if st.name.trim().is_empty() || st.name == orig_name {
                st.name = tpl.replace("{name}", &base);
            }
            self.customs.push(st);
            self.settings.selected_id = new_id;
        } else if let Some(slot) = self.customs.iter_mut().find(|c| c.id == st.id) {
            *slot = st;
        }
        self.revision += 1;
        self.push_style_to_kwin();
        self.save();
        self.sync_tray();
    }

    pub fn apply_tray_command(&mut self, cmd: TrayCommand) -> bool {
        match cmd {
            TrayCommand::ToggleEnabled => {
                self.settings.enabled = !self.settings.enabled;
                if self.settings.enabled {
                    self.apply_all_to_kwin();
                } else {
                    self.kwin.set_enabled(false);
                    self.refresh_kwin_status();
                }
                self.save();
                self.sync_tray();
                self.revision += 1;
                false
            }
            TrayCommand::SelectStyle(id) => {
                if self.settings.selected_id != id {
                    self.settings.selected_id = id;
                    self.push_style_to_kwin();
                    self.save();
                    self.sync_tray();
                    self.revision += 1;
                }
                false
            }
            TrayCommand::SurpriseMe => {
                let st = Style::random(&mut self.rng);
                self.settings.selected_id = st.id.clone();
                self.customs.push(st);
                self.push_style_to_kwin();
                self.save();
                self.sync_tray();
                self.revision += 1;
                false
            }
            TrayCommand::SetHidePointerMode(mode) => {
                self.settings.hide_pointer_mode = mode.clamp(0, 2);
                self.kwin
                    .set_hide_pointer_mode(self.settings.hide_pointer_mode);
                self.save();
                self.sync_tray();
                self.revision += 1;
                false
            }
            TrayCommand::ToggleYarn => {
                self.kwin.toggle_yarn();
                false
            }
            TrayCommand::ToggleSounds => {
                self.settings.sounds = !self.settings.sounds;
                self.sound.set_enabled(self.settings.sounds);
                self.save();
                self.sync_tray();
                self.revision += 1;
                false
            }
            TrayCommand::OpenUpdate => {
                let url = self
                    .available_update
                    .as_ref()
                    .map(|u| u.url.as_str())
                    .unwrap_or(REPO_RELEASES_URL);
                open_release_url(url);
                false
            }
            TrayCommand::OpenStudio | TrayCommand::CloseStudio | TrayCommand::ToggleStudio => false,
            TrayCommand::Quit => {
                self.save();
                self.kwin.unload_effect();
                true
            }
        }
    }
}

struct StudioTooltip {
    text: String,
    bg: Rgba,
    border: Rgba,
    fg: Rgba,
}

impl Render for StudioTooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(8.0))
            .py(px(4.0))
            .rounded(px(6.0))
            .bg(self.bg)
            .border_1()
            .border_color(self.border)
            .text_xs()
            .text_color(self.fg)
            .shadow_md()
            .child(self.text.clone())
    }
}

fn make_tooltip(
    text: impl Into<String>,
    t: Theme,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    let bg = t.tooltip_bg();
    let border = if t.dark {
        t.border_strong
    } else {
        rgb(0x2F3542)
    };
    let fg = t.tooltip_fg();
    move |_window, cx| {
        cx.new(|_| StudioTooltip {
            text: text.clone(),
            bg,
            border,
            fg,
        })
        .into()
    }
}

fn icon(path: &'static str, size_px: f32, color: Rgba) -> impl IntoElement {
    svg()
        .path(path)
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum SliderKey {
    Body,
    Head,
    Ears,
    Tail,
    Fluff,
    EyeSize,
    PupilSize,
    OutlineWidth,
    CursorSize,
    CursorOpacity,
    SoundVolume,
}

#[derive(Clone, Copy, Debug)]
enum ActiveDrag {
    Stage { press_x: f32, last_x: f32, moved: bool },
    Slider { key: SliderKey, min: f64, max: f64 },
    ColorSv,
    ColorHue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ActiveTextField {
    StyleName,
    StyleWord,
    StyleEmoji,
    ColorHex,
    PaletteQuery,
}

#[derive(Clone)]
enum PaletteAction {
    SelectStyle(String),
    PlayAct(u32, bool),
    ToggleEnabled,
    ToggleYarn,
    SurpriseMe,
    ToggleTheme,
    ToggleAccent,
    CycleLanguage,
    SetPointerMode(i32),
    SwitchTab(usize),
    OpenUpdate(String),
}

struct PaletteEntry {
    title: String,
    group: String,
    style_id: Option<String>,
    icon_path: Option<&'static str>,
    action: PaletteAction,
}

struct StudioStrings {
    #[allow(dead_code)]
    state_on: String,
    #[allow(dead_code)]
    state_off: String,
    turn_on: String,
    turn_off: String,
    yarn_throw: String,
    surprise: String,
    copy_style: String,
    delete_style: String,
    cancel: String,
    tab_style: String,
    tab_shape: String,
    tab_cursor: String,
    lang_pill: String,
    lang_tooltip: String,
    accent_tooltip: String,
    theme_tooltip: String,
    #[allow(dead_code)]
    minimize_tip: String,
    #[allow(dead_code)]
    maximize_tip: String,
    close_tip: String,
    palette_trigger: String,
    palette_placeholder: String,
    palette_empty: String,
    palette_grp_styles: String,
    palette_grp_actions: String,
    palette_grp_moves: String,
    filter_all: String,
    filter_classic: String,
    filter_heroes: String,
    stage_turn: String,
    copy_note: String,
    rename_hint: String,
    lbl_name: String,
    lbl_says: String,
    lbl_species: String,
    lbl_pattern: String,
    lbl_nose: String,
    lbl_palette: String,
    lbl_done: String,
    lbl_hex: String,
    lbl_copied: String,
    lbl_sticker_title: String,
    lbl_emoji: String,
    lbl_own_picture: String,
    lbl_clear_picture: String,
    lbl_edge_color: String,
    lbl_edge_width: String,
    lbl_body: String,
    lbl_head: String,
    lbl_ears: String,
    lbl_tail: String,
    lbl_fluff: String,
    lbl_eye_size: String,
    lbl_pupil_size: String,
    lbl_accessory: String,
    lbl_power: String,
    lbl_cursor_size: String,
    lbl_cursor_opacity: String,
    lbl_pointer_mode: String,
    ptr_smart: String,
    ptr_always: String,
    ptr_keep: String,
    lbl_dot: String,
    lbl_typing: String,
    lbl_naps: String,
    lbl_win_react: String,
    lbl_login: String,
    lbl_toy_title: String,
    lbl_sounds: String,
    lbl_volume: String,
    lbl_check_updates: String,
    update_banner: String,
    update_download: String,
    update_dismiss: String,
    kwin_connected: String,
    kwin_offline: String,
    kwin_reload: String,
    act_walk: String,
    act_run: String,
    act_sit: String,
    act_sleep: String,
    act_purr: String,
    act_fall: String,
    act_talk: String,
    act_play: String,
    an_cat: String,
    an_fox: String,
    an_bunny: String,
    an_bear: String,
    an_dog: String,
    an_raccoon: String,
    an_rock: String,
    an_rat: String,
    an_picture: String,
    pat_solid: String,
    pat_tabby: String,
    pat_tuxedo: String,
    pat_patches: String,
    pat_points: String,
    pat_spots: String,
    pat_suit: String,
    pat_hood: String,
    sw_fur: String,
    sw_fur2: String,
    sw_eye: String,
    sw_pupil: String,
    sw_outline: String,
    sw_inner: String,
    sw_accent: String,
    sw_accessory: String,
    wear_none: String,
    wear_collar: String,
    wear_bow: String,
    wear_santa: String,
    wear_cape: String,
    pow_none: String,
    pow_lightning: String,
    pow_fire: String,
    pow_ice: String,
    pow_quake: String,
    pow_shadow: String,
    pow_stars: String,
    toy_none: String,
    toy_any: String,
    toy_yarn: String,
    toy_mouse: String,
    toy_feather: String,
    toy_fish: String,
}

impl StudioStrings {
    fn from_lang(l: &Lang, lang_pref: &str) -> Self {
        Self {
            state_on: l.tr("state.on", "On"),
            state_off: l.tr("state.off", "Off"),
            turn_on: l.tr("menu.on", "Turn on"),
            turn_off: l.tr("menu.off", "Turn off"),
            yarn_throw: l.tr("menu.yarnThrow", "Throw a ball of yarn"),
            surprise: l.tr("gallery.surprise", "Surprise me"),
            copy_style: l.tr("gallery.copy", "Copy this style"),
            delete_style: l.tr("gallery.delete", "Delete"),
            cancel: l.ui("Cancel", "Cancelar", "Annuler", "キャンセル", "取消"),
            tab_style: l.tr("tab.style", "Style"),
            tab_shape: l.tr("edit.shape", "Shape"),
            tab_cursor: l.tr("tab.cursor", "Cursor"),
            lang_pill: if lang_pref.is_empty() {
                "Auto".to_string()
            } else {
                l.display_name(lang_pref)
            },
            lang_tooltip: l.tr("language.title", "Language"),
            accent_tooltip: l.tr("look.title", "Accent colour"),
            theme_tooltip: l.ui(
                "Switch light / dark theme",
                "Cambiar tema claro / oscuro",
                "Changer le thème",
                "ライト / ダーク切替",
                "切换浅色 / 深色主题",
            ),
            minimize_tip: l.tr("menu.minimize", "Minimize"),
            maximize_tip: l.ui("Maximize", "Maximizar", "Agrandir", "最大化", "最大化"),
            close_tip: l.ui(
                "Hide to tray (Esc)",
                "Ocultar en bandeja (Esc)",
                "Masquer (Échap)",
                "トレイに隠す (Esc)",
                "隐藏到托盘 (Esc)",
            ),
            palette_trigger: l.ui("Commands", "Comandos", "Commandes", "コマンド", "命令"),
            palette_placeholder: l.ui(
                "Jump to character, animation, or command…",
                "Ir a un personaje, animación o comando…",
                "Aller à un personnage ou une action…",
                "キャラ・アクション・コマンドを検索…",
                "搜索角色、动作或命令…",
            ),
            palette_empty: l.ui(
                "No matching commands",
                "Sin resultados",
                "Aucun résultat",
                "一致する項目がありません",
                "无匹配结果",
            ),
            palette_grp_styles: l.tr("gallery.title", "Styles"),
            palette_grp_actions: l.ui("Actions", "Acciones", "Actions", "アクション", "操作"),
            palette_grp_moves: l.ui("Animations", "Animaciones", "Animations", "アニメーション", "动画"),
            filter_all: l.ui("All", "Todos", "Tous", "すべて", "全部"),
            filter_classic: l.ui("Classic", "Clásicos", "Classiques", "クラシック", "经典"),
            filter_heroes: l.ui("Heroes", "Héroes", "Héros", "ヒーロー", "英雄"),
            stage_turn: l.tr("stage.turn", "Drag to turn"),
            copy_note: l.tr("edit.copyNote", "Change anything to start your own copy."),
            rename_hint: l.ui(
                "Click name to rename",
                "Clic en el nombre para renombrar",
                "Cliquez sur le nom pour renommer",
                "名前をクリックして変更",
                "点击名称重命名",
            ),
            lbl_name: l.tr("edit.name", "Name"),
            lbl_says: l.tr("edit.says", "Says"),
            lbl_species: l.tr("edit.character", "Character"),
            lbl_pattern: l.tr("edit.pattern", "Pattern"),
            lbl_nose: l.tr("edit.nose", "Nose"),
            lbl_palette: l.tr("edit.coat", "Coat"),
            lbl_done: l.ui("Done", "Listo", "Terminé", "完了", "完成"),
            lbl_hex: "HEX".to_string(),
            lbl_copied: l.ui("Copied", "Copiado", "Copié", "コピー済", "已复制"),
            lbl_sticker_title: l.tr("edit.sticker", "Sticker"),
            lbl_emoji: l.tr("edit.emoji", "Emoji"),
            lbl_own_picture: l.tr("edit.ownPicture", "Use my own picture…"),
            lbl_clear_picture: l.ui(
                "Use emoji",
                "Usar emoji",
                "Utiliser emoji",
                "絵文字を使う",
                "使用表情",
            ),
            lbl_edge_color: l.tr("edit.edgeColour", "Edge colour"),
            lbl_edge_width: l.tr("edit.edgeWidth", "Edge"),
            lbl_body: l.tr("edit.body", "Body"),
            lbl_head: l.tr("edit.head", "Head"),
            lbl_ears: l.tr("edit.ears", "Ears"),
            lbl_tail: l.tr("edit.tail", "Tail"),
            lbl_fluff: l.tr("edit.fluff", "Tail fluff"),
            lbl_eye_size: l.tr("edit.eyeSize", "Eye size"),
            lbl_pupil_size: l.tr("edit.pupilSize", "Pupil size"),
            lbl_accessory: l.tr("edit.wearing", "Wearing"),
            lbl_power: l.tr("edit.power", "Power"),
            lbl_cursor_size: l.tr("cursor.size", "Size"),
            lbl_cursor_opacity: l.tr("cursor.opacity", "Opacity"),
            lbl_pointer_mode: l.tr("cursor.hideArrow", "System pointer"),
            ptr_smart: l.ui(
                "Smart",
                "Inteligente",
                "Intelligent",
                "スマート",
                "智能",
            ),
            ptr_always: l.ui(
                "Always hide",
                "Ocultar siempre",
                "Toujours masquer",
                "常に隠す",
                "始终隐藏",
            ),
            ptr_keep: l.ui(
                "Keep cursor",
                "Mantener cursor",
                "Garder curseur",
                "残す",
                "保留光标",
            ),
            lbl_dot: l.tr("cursor.dot", "Show a dot where you click"),
            lbl_typing: l.tr("cursor.typing", "Step aside while I type"),
            lbl_naps: l.tr("cursor.naps", "Nap when I'm away"),
            lbl_win_react: l.ui(
                "React to windows",
                "Reaccionar a ventanas",
                "Réagir aux fenêtres",
                "ウィンドウ連動",
                "窗口联动反应",
            ),
            lbl_login: l.tr("cursor.login", "Open at login"),
            lbl_toy_title: l.tr("toy.title", "When you are away, it plays with"),
            lbl_sounds: l.tr("cursor.sounds", "Sound effects"),
            lbl_volume: l.tr("cursor.volume", "Volume"),
            lbl_check_updates: l.ui(
                "Check for updates",
                "Buscar actualizaciones",
                "Vérifier les mises à jour",
                "アップデートを確認",
                "检查更新",
            ),
            update_banner: l.ui(
                "Cat Cursor v{v} is available",
                "Cat Cursor v{v} disponible",
                "Cat Cursor v{v} disponible",
                "Cat Cursor v{v} が利用可能",
                "Cat Cursor v{v} 现已发布",
            ),
            update_download: l.ui(
                "Download",
                "Descargar",
                "Télécharger",
                "ダウンロード",
                "下载",
            ),
            update_dismiss: l.ui("Dismiss", "Ocultar", "Masquer", "閉じる", "忽略"),
            kwin_connected: if cfg!(target_os = "windows") {
                l.ui(
                    "Overlay active",
                    "Overlay activo",
                    "Overlay actif",
                    "オーバーレイ有効",
                    "悬浮层已启用",
                )
            } else {
                l.ui(
                    "KWin active",
                    "KWin activo",
                    "KWin actif",
                    "KWin 有効",
                    "KWin 已连接",
                )
            },
            kwin_offline: l.ui(
                "KWin offline",
                "KWin desconectado",
                "KWin hors ligne",
                "KWin オフライン",
                "KWin 未加载",
            ),
            kwin_reload: l.ui(
                "KWin reload needed",
                "Recargar KWin",
                "Recharger KWin",
                "KWin 再読込が必要",
                "需要重载 KWin",
            ),
            act_walk: l.tr("move.walk", "Walk"),
            act_run: l.tr("move.run", "Run"),
            act_sit: l.tr("move.sit", "Sit"),
            act_sleep: l.tr("move.sleep", "Sleep"),
            act_purr: l.tr("move.purr", "Purr"),
            act_fall: l.tr("move.fall", "Fall"),
            act_talk: l.tr("move.meow", "Talk"),
            act_play: l.tr("move.play", "Play"),
            an_cat: l.tr("animal.cat", "Cat"),
            an_fox: l.tr("animal.fox", "Fox"),
            an_bunny: l.tr("animal.bunny", "Bunny"),
            an_bear: l.tr("animal.bear", "Bear"),
            an_dog: l.tr("animal.dog", "Dog"),
            an_raccoon: l.ui("Raccoon", "Mapache", "Raton laveur", "アライグマ", "浣熊"),
            an_rock: l.ui("Rock", "Roca", "Rocher", "いし", "石头"),
            an_rat: l.ui("Rat", "Rata", "Rat", "ネズミ", "老鼠"),
            an_picture: l.tr("animal.picture", "Picture"),
            pat_solid: l.tr("pattern.solid", "Solid"),
            pat_tabby: l.tr("pattern.tabby", "Tabby"),
            pat_tuxedo: l.tr("pattern.tuxedo", "Tuxedo"),
            pat_patches: l.tr("pattern.patches", "Patches"),
            pat_points: l.tr("pattern.points", "Points"),
            pat_spots: l.tr("pattern.spots", "Spots"),
            pat_suit: l.tr("pattern.suit", "Suit & mask"),
            pat_hood: l.tr("pattern.hood", "Suit & hood"),
            sw_fur: l.tr("edit.mainColour", "Main colour"),
            sw_fur2: l.tr("edit.secondColour", "Second colour"),
            sw_eye: l.tr("edit.eyes", "Eyes"),
            sw_pupil: l.tr("edit.pupils", "Pupils"),
            sw_outline: l.tr("edit.edgeColour", "Edge colour"),
            sw_inner: l.tr("edit.insideEars", "Inside ears"),
            sw_accent: l.tr("edit.powerColour", "Power colour"),
            sw_accessory: l.tr("edit.itsColour", "Accessory"),
            wear_none: l.tr("wear.none", "None"),
            wear_collar: l.tr("wear.collar", "Collar & bell"),
            wear_bow: l.tr("wear.bow", "Bow"),
            wear_santa: l.tr("wear.santa", "Santa hat"),
            wear_cape: l.tr("wear.cape", "Cape"),
            pow_none: l.tr("power.none", "None"),
            pow_lightning: l.tr("power.lightning", "Lightning"),
            pow_fire: l.tr("power.fire", "Fire"),
            pow_ice: l.tr("power.ice", "Ice"),
            pow_quake: l.tr("power.quake", "Earthquake"),
            pow_shadow: l.tr("power.shadow", "Shadow"),
            pow_stars: l.tr("power.stars", "Stardust"),
            toy_none: l.tr("toy.none", "Nothing"),
            toy_any: l.tr("toy.any", "Surprise"),
            toy_yarn: l.tr("toy.yarn", "Yarn"),
            toy_mouse: l.tr("toy.mouse", "Mouse"),
            toy_feather: l.tr("toy.feather", "Feather"),
            toy_fish: l.tr("toy.fish", "Plush fish"),
        }
    }

    fn swatch_label<'a>(&'a self, field: &'a str) -> &'a str {
        match field {
            "fur" => &self.sw_fur,
            "fur2" => &self.sw_fur2,
            "eye" => &self.sw_eye,
            "pupil" => &self.sw_pupil,
            "outline" => &self.sw_outline,
            "inner" => &self.sw_inner,
            "accent" => &self.sw_accent,
            "accessoryColor" => &self.sw_accessory,
            _ => field,
        }
    }
}

pub struct CatStudioView {
    shared: Arc<Mutex<SharedAppState>>,
    focus_handle: FocusHandle,
    filmstrip_scroll: ScrollHandle,
    stage: StageRenderer,
    stage_image: Arc<RenderImage>,
    pending_drop_images: Vec<Arc<RenderImage>>,
    last_anim_tick: Instant,
    last_stage_tick: Instant,
    synced_revision: u64,
    app_logo: Arc<RenderImage>,
    app_logo_gray: Arc<RenderImage>,
    avatars: HashMap<String, Arc<RenderImage>>,
    avatars_gray: HashMap<String, Arc<RenderImage>>,
    species_thumbs: HashMap<u32, Arc<RenderImage>>,
    pattern_thumbs: HashMap<u32, Arc<RenderImage>>,
    active_tab: usize,
    active_act: u32,
    gallery_filter: usize,
    active_color_field: Option<&'static str>,
    picker_hsv: (f32, f32, f32),
    copied_hex_until: Option<Instant>,
    active_text: Option<ActiveTextField>,
    text_buf: String,
    confirm_delete: bool,
    active_drag: Option<ActiveDrag>,
    slider_bounds: Rc<RefCell<HashMap<SliderKey, Bounds<Pixels>>>>,
    sv_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    hue_bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
    // Spring-interpolated switch progress [0.0..1.0]
    switch_anim: HashMap<&'static str, f32>,
    // Zed-style Ctrl+K command palette
    palette_open: bool,
    palette_query: String,
    palette_selected: usize,
}

impl CatStudioView {
    pub fn new(
        shared: Arc<Mutex<SharedAppState>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (initial_style, toy, rev) = {
            let st = shared.lock().unwrap();
            (st.current_style(), st.settings.toy, st.revision)
        };
        let mut stage = StageRenderer::new(&initial_style, toy);
        let stage_image = stage.step_and_render(1.0 / 60.0);
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle);
        let now = Instant::now();

        let mut view = Self {
            shared,
            focus_handle,
            filmstrip_scroll: ScrollHandle::new(),
            stage,
            stage_image,
            pending_drop_images: Vec::new(),
            last_anim_tick: now,
            last_stage_tick: now,
            synced_revision: rev,
            app_logo: make_app_logo_image(64, false),
            app_logo_gray: make_app_logo_image(64, true),
            avatars: HashMap::new(),
            avatars_gray: HashMap::new(),
            species_thumbs: HashMap::new(),
            pattern_thumbs: HashMap::new(),
            active_tab: 0,
            active_act: 1,
            gallery_filter: 0,
            active_color_field: None,
            picker_hsv: (350.0, 0.6, 0.9),
            copied_hex_until: None,
            active_text: None,
            text_buf: String::new(),
            confirm_delete: false,
            active_drag: None,
            slider_bounds: Rc::new(RefCell::new(HashMap::new())),
            sv_bounds: Rc::new(RefCell::new(None)),
            hue_bounds: Rc::new(RefCell::new(None)),
            switch_anim: HashMap::new(),
            palette_open: false,
            palette_query: String::new(),
            palette_selected: 0,
        };
        view.rebuild_avatars();

        view
    }

    fn rebuild_style_thumbs(&mut self, cur: &Style) {
        for (_, old) in self.species_thumbs.drain() {
            self.pending_drop_images.push(old);
        }
        for (_, old) in self.pattern_thumbs.drain() {
            self.pending_drop_images.push(old);
        }
        for an in [
            Animal::Cat,
            Animal::Fox,
            Animal::Bunny,
            Animal::Bear,
            Animal::Dog,
            Animal::Raccoon,
            Animal::Rock,
            Animal::Rat,
            Animal::Picture,
        ] {
            let mut preview = cur.clone();
            preview.animal = an;
            if an == Animal::Picture {
                preview.image_file = None;
            }
            self.species_thumbs
                .insert(an as u32, make_gpui_avatar(&preview, 72));
        }
        for pat in [
            Pattern::Solid,
            Pattern::Tabby,
            Pattern::Tuxedo,
            Pattern::Patches,
            Pattern::Points,
            Pattern::Spots,
            Pattern::Suit,
            Pattern::Hood,
        ] {
            self.pattern_thumbs
                .insert(pat as u32, make_gpui_pattern_swatch(cur, pat, 96, 68));
        }
    }

    fn rebuild_avatars(&mut self) {
        for (_, old) in self.avatars.drain() {
            self.pending_drop_images.push(old);
        }
        for (_, old) in self.avatars_gray.drain() {
            self.pending_drop_images.push(old);
        }
        let cur = {
            let st = self.shared.lock().unwrap();
            for s in st.builtins.iter().chain(st.customs.iter()) {
                self.avatars.insert(s.id.clone(), make_gpui_avatar(s, 72));
                self.avatars_gray
                    .insert(s.id.clone(), make_gpui_avatar_gray(s, 72));
            }
            st.current_style()
        };
        self.rebuild_style_thumbs(&cur);
    }

    /// Advances UI switch springs and (at <= 60 FPS focused / <= 20 FPS unfocused) renders
    /// the next OpenGL preview frame, immediately dropping the previous GPU texture so memory
    /// never accumulates when Wayland/Windows pauses frame callbacks while minimized or hidden.
    fn tick_stage(&mut self, window: &mut Window) {
        let now = Instant::now();
        let anim_dt = now
            .duration_since(self.last_anim_tick)
            .as_secs_f64()
            .clamp(0.001, 0.05);
        self.last_anim_tick = now;

        let (rev, style, toy, settings) = {
            let st = self.shared.lock().unwrap();
            (
                st.revision,
                st.current_style(),
                st.settings.toy,
                st.settings.clone(),
            )
        };
        let mut force_render = false;
        if rev != self.synced_revision {
            self.synced_revision = rev;
            self.stage.set_style(&style);
            self.stage.set_toy(toy);
            self.rebuild_avatars();
            force_render = true;
        }

        // Smooth exponential ease-out for every toggle switch
        let targets: [(&'static str, bool); 7] = [
            ("sw-nose", style.nose),
            ("sw-dot", settings.show_dot),
            ("sw-type", settings.hide_typing),
            ("sw-sleep", settings.allow_sleep),
            ("sw-winreact", settings.window_reactions),
            ("sw-autostart", is_autostart_enabled()),
            ("sw-snd", settings.sounds),
        ];
        let lerp = (1.0 - (-18.0 * anim_dt as f32).exp()).clamp(0.05, 1.0);
        for (k, on) in targets {
            let target = if on { 1.0 } else { 0.0 };
            let entry = self.switch_anim.entry(k).or_insert(target);
            *entry += (target - *entry) * lerp;
            if (*entry - target).abs() < 0.004 {
                *entry = target;
            }
        }

        let min_interval = if window.is_window_active() {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(50)
        };
        let stage_elapsed = now.duration_since(self.last_stage_tick);
        if force_render || stage_elapsed >= min_interval {
            let stage_dt = stage_elapsed.as_secs_f64().clamp(0.001, 0.05);
            self.last_stage_tick = now;
            let next = self.stage.step_and_render(stage_dt);
            let old = std::mem::replace(&mut self.stage_image, next);
            let _ = window.drop_image(old);
        }
    }

    fn get_color_field(style: &Style, field: &str) -> String {
        match field {
            "fur" => style.fur.clone(),
            "fur2" => style.fur2.clone(),
            "eye" => style.eye.clone(),
            "pupil" => style.pupil.clone(),
            "outline" => style.outline.clone(),
            "inner" => style.inner.clone(),
            "accent" => style.accent.clone(),
            "accessoryColor" => style.accessory_color.clone(),
            _ => "000000".into(),
        }
    }

    fn set_color_field(style: &mut Style, field: &str, hex: String) {
        match field {
            "fur" => style.fur = hex,
            "fur2" => style.fur2 = hex,
            "eye" => style.eye = hex,
            "pupil" => style.pupil = hex,
            "outline" => style.outline = hex,
            "inner" => style.inner = hex,
            "accent" => style.accent = hex,
            "accessoryColor" => style.accessory_color = hex,
            _ => {}
        }
    }

    fn select_style_id(&mut self, id: String, cx: &mut Context<Self>) {
        self.confirm_delete = false;
        self.active_text = None;
        let st_now = {
            let mut st = self.shared.lock().unwrap();
            st.settings.selected_id = id;
            st.push_style_to_kwin();
            st.save();
            st.sync_tray();
            st.revision += 1;
            self.synced_revision = st.revision;
            st.current_style()
        };
        self.stage.set_style(&st_now);
        self.rebuild_style_thumbs(&st_now);
        if let Some(cf) = self.active_color_field {
            let hex = Self::get_color_field(&st_now, cf);
            let (r, g, b) = parse_rgb(&hex);
            self.picker_hsv = rgb_to_hsv(r, g, b);
        }
        cx.notify();
    }

    fn mutate_style(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut Style)) {
        let (st_now, rev) = {
            let mut st = self.shared.lock().unwrap();
            st.edit_current_style(f);
            (st.current_style(), st.revision)
        };
        self.synced_revision = rev;
        self.stage.set_style(&st_now);
        self.rebuild_avatars();
        cx.notify();
    }

    fn open_color_field(&mut self, field: &'static str, cur_style: &Style) {
        if self.active_color_field == Some(field) {
            self.active_color_field = None;
            if self.active_text == Some(ActiveTextField::ColorHex) {
                self.active_text = None;
            }
        } else {
            let hex = Self::get_color_field(cur_style, field);
            let (r, g, b) = parse_rgb(&hex);
            self.picker_hsv = rgb_to_hsv(r, g, b);
            self.active_color_field = Some(field);
        }
    }

    fn apply_picker_hsv(&mut self, h: f32, s: f32, v: f32, cx: &mut Context<Self>) {
        self.picker_hsv = (h.clamp(0.0, 360.0), s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
        if let Some(field) = self.active_color_field {
            let (r, g, b) = hsv_to_rgb(self.picker_hsv.0, self.picker_hsv.1, self.picker_hsv.2);
            let hex = format_hex(r, g, b);
            if self.active_text == Some(ActiveTextField::ColorHex) {
                self.text_buf = hex.clone();
            }
            self.mutate_style(cx, |st| Self::set_color_field(st, field, hex));
        }
    }

    fn apply_slider_value(&mut self, key: SliderKey, v: f64, cx: &mut Context<Self>) {
        match key {
            SliderKey::Body => self.mutate_style(cx, |s| s.chub = (v / 100.0) as f32),
            SliderKey::Head => self.mutate_style(cx, |s| s.head = (v / 100.0) as f32),
            SliderKey::Ears => self.mutate_style(cx, |s| s.ears = (v / 100.0) as f32),
            SliderKey::Tail => self.mutate_style(cx, |s| s.tail = (v / 100.0) as f32),
            SliderKey::Fluff => self.mutate_style(cx, |s| s.fluff = (v / 100.0) as f32),
            SliderKey::EyeSize => self.mutate_style(cx, |s| s.eye_size = (v / 100.0) as f32),
            SliderKey::PupilSize => self.mutate_style(cx, |s| s.pupil_size = (v / 100.0) as f32),
            SliderKey::OutlineWidth => {
                self.mutate_style(cx, |s| s.outline_width = (v / 100.0) as f32)
            }
            SliderKey::CursorSize => {
                let mut st = self.shared.lock().unwrap();
                st.settings.size = v;
                st.kwin.set_size(v);
                st.save();
                cx.notify();
            }
            SliderKey::CursorOpacity => {
                let mut st = self.shared.lock().unwrap();
                st.settings.opacity = v / 100.0;
                st.kwin.set_opacity(st.settings.opacity);
                st.save();
                cx.notify();
            }
            SliderKey::SoundVolume => {
                let mut st = self.shared.lock().unwrap();
                st.settings.sound_volume = v / 100.0;
                st.sound.set_volume(st.settings.sound_volume);
                st.save();
                cx.notify();
            }
        }
    }

    fn build_palette_entries(&self, s: &StudioStrings) -> Vec<PaletteEntry> {
        let mut items = Vec::new();
        let (pairs, upd_opt) = {
            let st = self.shared.lock().unwrap();
            (st.all_style_pairs(), st.available_update.clone())
        };
        if let Some(upd) = upd_opt {
            items.push(PaletteEntry {
                title: s.update_banner.replace("{v}", &upd.version),
                group: s.palette_grp_actions.clone(),
                style_id: None,
                icon_path: Some("icons/download.svg"),
                action: PaletteAction::OpenUpdate(upd.url),
            });
        }
        for (id, name) in pairs {
            items.push(PaletteEntry {
                title: name,
                group: s.palette_grp_styles.clone(),
                style_id: Some(id.clone()),
                icon_path: None,
                action: PaletteAction::SelectStyle(id),
            });
        }
        items.push(PaletteEntry {
            title: s.surprise.clone(),
            group: s.palette_grp_actions.clone(),
            style_id: None,
            icon_path: Some("icons/dice.svg"),
            action: PaletteAction::SurpriseMe,
        });
        items.push(PaletteEntry {
            title: s.yarn_throw.clone(),
            group: s.palette_grp_actions.clone(),
            style_id: None,
            icon_path: Some("icons/yarn.svg"),
            action: PaletteAction::ToggleYarn,
        });
        items.push(PaletteEntry {
            title: format!("{} / {}", s.turn_on, s.turn_off),
            group: s.palette_grp_actions.clone(),
            style_id: None,
            icon_path: Some("icons/power.svg"),
            action: PaletteAction::ToggleEnabled,
        });
        items.push(PaletteEntry {
            title: s.theme_tooltip.clone(),
            group: s.palette_grp_actions.clone(),
            style_id: None,
            icon_path: Some("icons/sun.svg"),
            action: PaletteAction::ToggleTheme,
        });
        items.push(PaletteEntry {
            title: s.accent_tooltip.clone(),
            group: s.palette_grp_actions.clone(),
            style_id: None,
            icon_path: Some("icons/palette.svg"),
            action: PaletteAction::ToggleAccent,
        });
        items.push(PaletteEntry {
            title: s.lang_tooltip.clone(),
            group: s.palette_grp_actions.clone(),
            style_id: None,
            icon_path: Some("icons/globe.svg"),
            action: PaletteAction::CycleLanguage,
        });
        for (lbl, mode) in [
            (&s.ptr_smart, 1),
            (&s.ptr_always, 2),
            (&s.ptr_keep, 0),
        ] {
            items.push(PaletteEntry {
                title: format!("{}: {}", s.lbl_pointer_mode, lbl),
                group: s.palette_grp_actions.clone(),
                style_id: None,
                icon_path: Some("icons/cursor.svg"),
                action: PaletteAction::SetPointerMode(mode),
            });
        }
        for (lbl, tab) in [
            (&s.tab_style, 0),
            (&s.tab_shape, 1),
            (&s.tab_cursor, 2),
        ] {
            items.push(PaletteEntry {
                title: lbl.clone(),
                group: s.palette_grp_actions.clone(),
                style_id: None,
                icon_path: Some("icons/sliders.svg"),
                action: PaletteAction::SwitchTab(tab),
            });
        }
        for (lbl, act_id, sfx) in [
            (&s.act_walk, 1, false),
            (&s.act_run, 2, false),
            (&s.act_sit, 3, false),
            (&s.act_sleep, 5, false),
            (&s.act_purr, 12, true),
            (&s.act_fall, 11, true),
            (&s.act_talk, 14, true),
            (&s.act_play, 16, false),
        ] {
            items.push(PaletteEntry {
                title: lbl.clone(),
                group: s.palette_grp_moves.clone(),
                style_id: None,
                icon_path: Some("icons/sparkle.svg"),
                action: PaletteAction::PlayAct(act_id, sfx),
            });
        }

        let q = self.palette_query.trim().to_lowercase();
        if q.is_empty() {
            items
        } else {
            items
                .into_iter()
                .filter(|it| {
                    it.title.to_lowercase().contains(&q) || it.group.to_lowercase().contains(&q)
                })
                .collect()
        }
    }

    fn execute_palette_action(&mut self, action: PaletteAction, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.palette_query.clear();
        self.palette_selected = 0;
        if self.active_text == Some(ActiveTextField::PaletteQuery) {
            self.active_text = None;
            self.text_buf.clear();
        }
        match action {
            PaletteAction::SelectStyle(id) => self.select_style_id(id, cx),
            PaletteAction::PlayAct(act_id, sfx) => {
                self.stage.play_act(act_id);
                if sfx {
                    let aid = self.stage.last_animal_id;
                    self.shared.lock().unwrap().sound.play_cue(act_id as i32, aid);
                }
                cx.notify();
            }
            PaletteAction::ToggleEnabled => {
                self.shared
                    .lock()
                    .unwrap()
                    .apply_tray_command(TrayCommand::ToggleEnabled);
                cx.notify();
            }
            PaletteAction::ToggleYarn => {
                self.shared.lock().unwrap().kwin.toggle_yarn();
            }
            PaletteAction::SurpriseMe => {
                let (st_now, rev) = {
                    let mut st = self.shared.lock().unwrap();
                    st.apply_tray_command(TrayCommand::SurpriseMe);
                    (st.current_style(), st.revision)
                };
                self.synced_revision = rev;
                self.stage.set_style(&st_now);
                self.rebuild_avatars();
                cx.notify();
            }
            PaletteAction::ToggleTheme => {
                let mut st = self.shared.lock().unwrap();
                st.settings.dark_mode = !st.settings.dark_mode;
                st.save();
                cx.notify();
            }
            PaletteAction::ToggleAccent => {
                let mut st = self.shared.lock().unwrap();
                st.settings.red_look = !st.settings.red_look;
                st.kwin.set_look_red(st.settings.red_look);
                st.save();
                cx.notify();
            }
            PaletteAction::CycleLanguage => {
                let mut st = self.shared.lock().unwrap();
                let ids = Lang::available_ids();
                let cur_idx = ids
                    .iter()
                    .position(|id| *id == st.settings.language)
                    .unwrap_or(0);
                let next_id = ids[(cur_idx + 1) % ids.len()].to_string();
                st.settings.language = next_id.clone();
                st.lang.set_language(&next_id);
                st.push_style_to_kwin();
                st.save();
                st.sync_tray();
                cx.notify();
            }
            PaletteAction::SetPointerMode(mode) => {
                self.shared
                    .lock()
                    .unwrap()
                    .apply_tray_command(TrayCommand::SetHidePointerMode(mode));
                cx.notify();
            }
            PaletteAction::SwitchTab(tab) => {
                self.active_tab = tab;
                cx.notify();
            }
            PaletteAction::OpenUpdate(url) => {
                open_release_url(&url);
            }
        }
    }

    fn open_palette(&mut self, cx: &mut Context<Self>) {
        self.commit_text_edit(cx);
        self.palette_open = true;
        self.palette_query.clear();
        self.palette_selected = 0;
        self.active_text = Some(ActiveTextField::PaletteQuery);
        self.text_buf.clear();
        cx.notify();
    }

    fn close_palette(&mut self, cx: &mut Context<Self>) {
        self.palette_open = false;
        self.palette_query.clear();
        self.palette_selected = 0;
        if self.active_text == Some(ActiveTextField::PaletteQuery) {
            self.active_text = None;
            self.text_buf.clear();
        }
        cx.notify();
    }

    fn begin_text_edit(&mut self, field: ActiveTextField, initial: String, cx: &mut Context<Self>) {
        self.active_text = Some(field);
        self.text_buf = initial;
        cx.notify();
    }

    fn commit_text_edit(&mut self, cx: &mut Context<Self>) {
        let Some(field) = self.active_text.take() else {
            return;
        };
        let val = self.text_buf.trim().to_string();
        match field {
            ActiveTextField::PaletteQuery => {
                self.palette_query = self.text_buf.clone();
            }
            ActiveTextField::StyleName => {
                if !val.is_empty() {
                    self.mutate_style(cx, |s| s.name = val);
                }
            }
            ActiveTextField::StyleWord => {
                if !val.is_empty() {
                    self.mutate_style(cx, |s| s.word = val);
                }
            }
            ActiveTextField::StyleEmoji => {
                if !val.is_empty() {
                    self.mutate_style(cx, |s| {
                        s.animal = Animal::Picture;
                        s.image_file = None;
                        s.emoji = val;
                    });
                }
            }
            ActiveTextField::ColorHex => {
                if let (Some(cf), Some(hex)) = (self.active_color_field, normalize_hex_input(&val))
                {
                    let (r, g, b) = parse_rgb(&hex);
                    self.picker_hsv = rgb_to_hsv(r, g, b);
                    self.mutate_style(cx, |s| Self::set_color_field(s, cf, hex));
                }
            }
        }
        cx.notify();
    }

    fn handle_text_keydown(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.active_text else {
            return false;
        };
        let key = ev.keystroke.key.as_str();
        let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;

        if field == ActiveTextField::PaletteQuery {
            if key == "escape" {
                self.close_palette(cx);
                return true;
            }
            if key == "up" {
                self.palette_selected = self.palette_selected.saturating_sub(1);
                cx.notify();
                return true;
            }
            if key == "down" {
                self.palette_selected = self.palette_selected.saturating_add(1);
                cx.notify();
                return true;
            }
            if key == "enter" {
                let strings = {
                    let st = self.shared.lock().unwrap();
                    StudioStrings::from_lang(&st.lang, &st.settings.language)
                };
                let entries = self.build_palette_entries(&strings);
                if !entries.is_empty() {
                    let idx = self.palette_selected.min(entries.len() - 1);
                    let action = entries[idx].action.clone();
                    self.execute_palette_action(action, cx);
                } else {
                    self.close_palette(cx);
                }
                return true;
            }
        }

        if key == "escape" {
            self.active_text = None;
            self.text_buf.clear();
            cx.notify();
            return true;
        }
        if key == "enter" {
            self.commit_text_edit(cx);
            return true;
        }
        if key == "backspace" {
            if ctrl {
                self.text_buf.clear();
            } else {
                self.text_buf.pop();
            }
            if field == ActiveTextField::PaletteQuery {
                self.palette_query = self.text_buf.clone();
                self.palette_selected = 0;
            }
            cx.notify();
            return true;
        }
        if ctrl && key.eq_ignore_ascii_case("v") {
            if let Some(clip) = cx.read_from_clipboard() {
                if let Some(txt) = clip.text() {
                    let clean = txt.replace(['\r', '\n'], "");
                    self.append_text_chars(field, &clean);
                    if field == ActiveTextField::PaletteQuery {
                        self.palette_query = self.text_buf.clone();
                        self.palette_selected = 0;
                    }
                    cx.notify();
                }
            }
            return true;
        }
        if ctrl && key.eq_ignore_ascii_case("u") {
            self.text_buf.clear();
            if field == ActiveTextField::PaletteQuery {
                self.palette_query.clear();
                self.palette_selected = 0;
            }
            cx.notify();
            return true;
        }
        if !ctrl && !ev.keystroke.modifiers.alt {
            if let Some(ref ch) = ev.keystroke.key_char {
                if !ch.chars().all(|c| c.is_control()) {
                    self.append_text_chars(field, ch);
                    if field == ActiveTextField::PaletteQuery {
                        self.palette_query = self.text_buf.clone();
                        self.palette_selected = 0;
                    }
                    cx.notify();
                    return true;
                }
            }
        }
        false
    }

    fn append_text_chars(&mut self, field: ActiveTextField, s: &str) {
        let max_len = match field {
            ActiveTextField::PaletteQuery => 40,
            ActiveTextField::StyleName => 28,
            ActiveTextField::StyleWord => 20,
            ActiveTextField::StyleEmoji => 8,
            ActiveTextField::ColorHex => 7,
        };
        for c in s.chars() {
            if self.text_buf.chars().count() >= max_len {
                break;
            }
            if field == ActiveTextField::ColorHex && !c.is_ascii_hexdigit() && c != '#' {
                continue;
            }
            self.text_buf.push(c);
        }
    }

    fn update_slider_from_x(
        &mut self,
        key: SliderKey,
        min: f64,
        max: f64,
        mouse_x: f32,
        cx: &mut Context<Self>,
    ) {
        let maybe_b = self.slider_bounds.borrow().get(&key).copied();
        if let Some(bounds) = maybe_b {
            let left: f32 = bounds.origin.x.into();
            let width: f32 = bounds.size.width.into();
            if width > 4.0 {
                let frac = ((mouse_x - left) / width).clamp(0.0, 1.0) as f64;
                let v = (min + frac * (max - min)).clamp(min, max);
                self.apply_slider_value(key, v, cx);
            }
        }
    }

    fn update_sv_from_pos(&mut self, pos: Point<Pixels>, cx: &mut Context<Self>) {
        let maybe_b = *self.sv_bounds.borrow();
        if let Some(bounds) = maybe_b {
            let left: f32 = bounds.origin.x.into();
            let top: f32 = bounds.origin.y.into();
            let w: f32 = bounds.size.width.into();
            let h: f32 = bounds.size.height.into();
            if w > 4.0 && h > 4.0 {
                let mx: f32 = pos.x.into();
                let my: f32 = pos.y.into();
                let s = ((mx - left) / w).clamp(0.0, 1.0);
                let v = (1.0 - (my - top) / h).clamp(0.0, 1.0);
                self.apply_picker_hsv(self.picker_hsv.0, s, v, cx);
            }
        }
    }

    fn update_hue_from_x(&mut self, mouse_x: f32, cx: &mut Context<Self>) {
        let maybe_b = *self.hue_bounds.borrow();
        if let Some(bounds) = maybe_b {
            let left: f32 = bounds.origin.x.into();
            let w: f32 = bounds.size.width.into();
            if w > 4.0 {
                let h = (((mouse_x - left) / w).clamp(0.0, 1.0)) * 359.5;
                self.apply_picker_hsv(h, self.picker_hsv.1, self.picker_hsv.2, cx);
            }
        }
    }

    fn render_switch(
        &self,
        id: &'static str,
        label: String,
        checked: bool,
        t: Theme,
        cx: &mut Context<Self>,
        on_toggle: impl Fn(&mut Self, bool, &mut Context<Self>) + 'static,
    ) -> impl IntoElement {
        let anim = self
            .switch_anim
            .get(id)
            .copied()
            .unwrap_or(if checked { 1.0 } else { 0.0 });
        let thumb_ml = 16.0 * anim;

        div()
            .id(id)
            .h(px(32.0))
            .px(px(8.0))
            .mx(px(-8.0))
            .rounded(px(6.0))
            .hover(move |st| st.bg(t.bg_hover))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                on_toggle(this, !checked, cx);
            }))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .flex_1()
                    .child(label),
            )
            .child(
                div()
                    .w(px(36.0))
                    .h(px(20.0))
                    .rounded(px(10.0))
                    .bg(if checked { t.accent } else { t.border_strong })
                    .p(px(2.0))
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .child(
                        div()
                            .size(px(16.0))
                            .rounded(px(8.0))
                            .bg(rgb(0xFFFFFF))
                            .ml(px(thumb_ml)),
                    ),
            )
    }

    fn render_slider(
        &self,
        id: &'static str,
        key: SliderKey,
        label: String,
        value: f64,
        min: f64,
        max: f64,
        step: f64,
        suffix: &'static str,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let pct = (((value - min) / (max - min).max(1e-6)).clamp(0.0, 1.0)) as f32;
        let is_dragging = matches!(
            self.active_drag,
            Some(ActiveDrag::Slider { key: k, .. }) if k == key
        );
        let bounds_map = self.slider_bounds.clone();
        let thumb_sz = if is_dragging { 14.0 } else { 12.0 };
        let thumb_off = -(thumb_sz * 0.5);

        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_secondary)
                            .child(label),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child(
                                div()
                                    .id((id, 1usize))
                                    .size(px(18.0))
                                    .rounded(px(4.0))
                                    .hover(move |st| st.bg(t.bg_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(t.text_muted)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_slider_value(
                                            key,
                                            (value - step).clamp(min, max),
                                            cx,
                                        );
                                    }))
                                    .child("−"),
                            )
                            .child(
                                div()
                                    .min_w(px(38.0))
                                    .text_right()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(if is_dragging {
                                        t.accent
                                    } else {
                                        t.text_primary
                                    })
                                    .child(format!("{}{}", value.round() as i64, suffix)),
                            )
                            .child(
                                div()
                                    .id((id, 2usize))
                                    .size(px(18.0))
                                    .rounded(px(4.0))
                                    .hover(move |st| st.bg(t.bg_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(t.text_muted)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.apply_slider_value(
                                            key,
                                            (value + step).clamp(min, max),
                                            cx,
                                        );
                                    }))
                                    .child("+"),
                            ),
                    ),
            )
            .child(
                div()
                    .id((id, 3usize))
                    .relative()
                    .h(px(18.0))
                    .w_full()
                    .flex()
                    .items_center()
                    .cursor(CursorStyle::PointingHand)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.active_text = None;
                            this.active_drag = Some(ActiveDrag::Slider { key, min, max });
                            let mx: f32 = ev.position.x.into();
                            this.update_slider_from_x(key, min, max, mx, cx);
                        }),
                    )
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .h(px(4.0))
                            .rounded(px(2.0))
                            .bg(t.border_hairline)
                            .child(
                                div()
                                    .absolute()
                                    .left_0()
                                    .top_0()
                                    .bottom_0()
                                    .w(relative(pct))
                                    .rounded(px(2.0))
                                    .bg(t.accent),
                            )
                            .child(
                                div()
                                    .absolute()
                                    .left(relative(pct))
                                    .top(px((4.0 - thumb_sz) * 0.5))
                                    .ml(px(thumb_off))
                                    .size(px(thumb_sz))
                                    .rounded(px(thumb_sz * 0.5))
                                    .bg(rgb(0xFFFFFF))
                                    .border_2()
                                    .border_color(if is_dragging {
                                        t.accent_hover
                                    } else {
                                        t.accent
                                    })
                                    .shadow_sm(),
                            ),
                    )
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                bounds_map.borrow_mut().insert(key, bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
    }

    fn render_inline_text_field(
        &self,
        id: &'static str,
        field: ActiveTextField,
        label: String,
        display_val: String,
        placeholder: &str,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let editing = self.active_text == Some(field);
        let shown = if editing {
            self.text_buf.clone()
        } else {
            display_val.clone()
        };
        let is_empty = shown.is_empty();
        let ph = placeholder.to_string();
        let initial_for_click = display_val;

        div()
            .id(id)
            .flex_1()
            .h(px(32.0))
            .px(px(12.0))
            .rounded(px(6.0))
            .bg(if editing { t.bg_canvas } else { t.bg_control })
            .border_1()
            .border_color(if editing {
                t.accent
            } else {
                t.border_hairline
            })
            .hover(move |st| {
                if editing {
                    st
                } else {
                    st.border_color(t.border_strong)
                }
            })
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .cursor(CursorStyle::IBeam)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus_handle);
                    if this.active_text != Some(field) {
                        this.commit_text_edit(cx);
                        this.begin_text_edit(field, initial_for_click.clone(), cx);
                    }
                }),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if is_empty && !editing {
                        t.text_muted
                    } else {
                        t.text_primary
                    })
                    .child(if editing {
                        format!("{shown}▏")
                    } else if is_empty {
                        ph
                    } else {
                        shown
                    }),
            )
            .child(if editing {
                icon("icons/check.svg", 12.0, t.accent).into_any_element()
            } else {
                div()
                    .text_xs()
                    .text_color(t.text_muted)
                    .flex_shrink_0()
                    .child(label)
                    .into_any_element()
            })
    }

    fn render_resize_edges(&self, is_maximized: bool) -> impl IntoElement {
        #[cfg(target_os = "windows")]
        {
            let _ = is_maximized;
            return div();
        }
        #[cfg(not(target_os = "windows"))]
        {
            if is_maximized {
                return div();
            }
            let edge = px(5.0);
            let corner = px(11.0);
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .top(corner)
                        .bottom(corner)
                        .w(edge)
                        .cursor(CursorStyle::ResizeLeftRight)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::Left)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .right_0()
                        .top(corner)
                        .bottom(corner)
                        .w(edge)
                        .cursor(CursorStyle::ResizeLeftRight)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::Right)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left(corner)
                        .right(corner)
                        .h(edge)
                        .cursor(CursorStyle::ResizeUpDown)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::Top)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left(corner)
                        .right(corner)
                        .h(edge)
                        .cursor(CursorStyle::ResizeUpDown)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::Bottom)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size(corner)
                        .cursor(CursorStyle::ResizeUpLeftDownRight)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::TopLeft)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .right_0()
                        .size(corner)
                        .cursor(CursorStyle::ResizeUpRightDownLeft)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::TopRight)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .size(corner)
                        .cursor(CursorStyle::ResizeUpRightDownLeft)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::BottomLeft)
                        }),
                )
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .right_0()
                        .size(corner)
                        .cursor(CursorStyle::ResizeUpLeftDownRight)
                        .on_mouse_down(MouseButton::Left, |_, w, _| {
                            w.start_window_resize(ResizeEdge::BottomRight)
                        }),
                )
        }
    }

    fn render_drag_spacer(is_maximized: bool) -> Div {
        let top_gap = if is_maximized { px(0.0) } else { px(6.0) };
        let inner = div()
            .flex_1()
            .h_full()
            .window_control_area(WindowControlArea::Drag);
        #[cfg(not(target_os = "windows"))]
        let inner = inner.on_mouse_down(MouseButton::Left, |ev, window, _| {
            if ev.click_count >= 2 {
                window.zoom_window();
            } else {
                window.start_window_move();
            }
        });
        div()
            .flex_1()
            .min_w(px(16.0))
            .h_full()
            .pt(top_gap)
            .flex()
            .child(inner)
    }
}

impl Render for CatStudioView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.tick_stage(window);
        for old in self.pending_drop_images.drain(..) {
            let _ = window.drop_image(old);
        }
        window.request_animation_frame();

        let is_maximized = window.is_maximized();
        let (
            settings,
            cur_style,
            cur_display,
            cur_says,
            is_builtin,
            kwin_loaded,
            kwin_outdated,
            visible_update,
            gallery,
            s,
        ) = {
            let st = self.shared.lock().unwrap();
            let cur = st.current_style();
            let is_b = st.is_builtin(&cur.id);
            let cur_disp = st.style_display_name(&cur);
            let says = st.current_says();
            let strings = StudioStrings::from_lang(&st.lang, &st.settings.language);
            let upd = st.visible_update();

            let mut gal = Vec::new();
            for item in st.builtins.iter().chain(st.customs.iter()) {
                let is_hero = item.power != Power::None;
                let is_custom = !st.is_builtin(&item.id);
                if self.gallery_filter == 1 && is_hero {
                    continue;
                }
                if self.gallery_filter == 2 && !is_hero {
                    continue;
                }
                gal.push((
                    item.id.clone(),
                    st.style_display_name(item),
                    is_hero,
                    is_custom,
                    item.accent.clone(),
                ));
            }

            (
                st.settings.clone(),
                cur,
                cur_disp,
                says,
                is_b,
                st.kwin_loaded,
                st.kwin_outdated,
                upd,
                gal,
                strings,
            )
        };

        let t = Theme::for_style(settings.dark_mode, settings.red_look, &cur_style);

        let active_ok = settings.enabled && kwin_loaded && !kwin_outdated;
        let status_dot_col = if !kwin_loaded {
            t.text_muted
        } else if kwin_outdated {
            t.warning
        } else if settings.enabled {
            t.success
        } else {
            t.text_muted
        };

        let cur_gal_idx = gallery
            .iter()
            .position(|(id, _, _, _, _)| id == &cur_style.id);
        let prev_style_id = cur_gal_idx.and_then(|idx| {
            if gallery.is_empty() {
                None
            } else {
                let p = (idx + gallery.len() - 1) % gallery.len();
                Some(gallery[p].0.clone())
            }
        });
        let next_style_id = cur_gal_idx.and_then(|idx| {
            if gallery.is_empty() {
                None
            } else {
                let n = (idx + 1) % gallery.len();
                Some(gallery[n].0.clone())
            }
        });

        let filter_label = match self.gallery_filter {
            1 => s.filter_classic.clone(),
            2 => s.filter_heroes.clone(),
            _ => s.filter_all.clone(),
        };

        // =====================================================================
        // 48px FLAT BENTO HEADER BAR (STRICT 32px CONTROLS / 48px BAR)
        // =====================================================================
        let titlebar = div()
            .h(px(48.0))
            .w_full()
            .bg(t.bg_chrome)
            .border_b_1()
            .border_color(t.border_hairline)
            .px(px(16.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .flex_shrink_0()
            // App-Icon Power Toggle (colored + green dot when ON, muted gray when OFF)
            .child(
                div()
                    .id("tb-power")
                    .relative()
                    .size(px(32.0))
                    .rounded(px(6.0))
                    .bg(t.bg_control)
                    .border_1()
                    .border_color(t.border_hairline)
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .tooltip(make_tooltip(
                        format!(
                            "{} (Ctrl+Alt+Shift+C)",
                            if settings.enabled {
                                &s.turn_off
                            } else {
                                &s.turn_on
                            }
                        ),
                        t,
                    ))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.shared
                            .lock()
                            .unwrap()
                            .apply_tray_command(TrayCommand::ToggleEnabled);
                        cx.notify();
                    }))
                    .child(
                        img(if settings.enabled {
                            self.app_logo.clone()
                        } else {
                            self.app_logo_gray.clone()
                        })
                        .size(px(24.0))
                        .rounded(px(4.0))
                        .flex_shrink_0(),
                    )
                    .when(settings.enabled, |d| {
                        d.child(
                            div()
                                .absolute()
                                .right(px(2.0))
                                .bottom(px(2.0))
                                .size(px(8.0))
                                .rounded(px(4.0))
                                .bg(if active_ok { t.success } else { status_dot_col })
                                .border_2()
                                .border_color(t.bg_control),
                        )
                    }),
            )
            // Draggable app title (leaves 6px top clearance when unmaximized for Windows HTTOP resize)
            .child({
                let brand_drag = div()
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(WindowControlArea::Drag)
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .child("Cat Cursor"),
                    );
                #[cfg(not(target_os = "windows"))]
                let brand_drag = brand_drag.on_mouse_down(MouseButton::Left, |ev, window, _| {
                    if ev.click_count >= 2 {
                        window.zoom_window();
                    } else {
                        window.start_window_move();
                    }
                });
                div()
                    .h_full()
                    .pt(if is_maximized { px(0.0) } else { px(6.0) })
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .child(brand_drag)
            })
            .child(Self::render_drag_spacer(is_maximized))
            // Centered Search / Command Palette trigger pill (32px height)
            .child(
                div()
                    .id("tb-cmd")
                    .h(px(32.0))
                    .w(px(260.0))
                    .px(px(12.0))
                    .rounded(px(6.0))
                    .bg(t.bg_control)
                    .border_1()
                    .border_color(t.border_hairline)
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.0))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .tooltip(make_tooltip(format!("{} (Ctrl+K)", s.palette_trigger), t))
                    .on_click(cx.listener(|this, _, window, cx| {
                        window.focus(&this.focus_handle);
                        this.open_palette(cx);
                    }))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .child(icon("icons/search.svg", 13.0, t.text_muted))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_muted)
                                    .child(s.palette_trigger.clone()),
                            ),
                    )
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(4.0))
                            .bg(t.bg_chrome)
                            .border_1()
                            .border_color(t.border_hairline)
                            .text_xs()
                            .text_color(t.text_muted)
                            .child("Ctrl K"),
                    ),
            )
            .child(Self::render_drag_spacer(is_maximized))
            // Right toolbar controls (strictly 32px tall: Theme, Lang, Window Controls)
            .child(
                div()
                    .id("tb-theme")
                    .size(px(32.0))
                    .rounded(px(6.0))
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_hairline))
                    .border_1()
                    .border_color(rgba(0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .tooltip(make_tooltip(s.theme_tooltip.clone(), t))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let mut st = this.shared.lock().unwrap();
                        st.settings.dark_mode = !st.settings.dark_mode;
                        st.save();
                        cx.notify();
                    }))
                    .child(icon(
                        if settings.dark_mode {
                            "icons/sun.svg"
                        } else {
                            "icons/moon.svg"
                        },
                        13.0,
                        t.text_secondary,
                    )),
            )
            .child(
                div()
                    .id("tb-lang")
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_hairline))
                    .border_1()
                    .border_color(rgba(0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .tooltip(make_tooltip(s.lang_tooltip.clone(), t))
                    .on_click(cx.listener(|this, _, _, cx| {
                        let mut st = this.shared.lock().unwrap();
                        let ids = Lang::available_ids();
                        let cur_idx = ids
                            .iter()
                            .position(|id| *id == st.settings.language)
                            .unwrap_or(0);
                        let next_id = ids[(cur_idx + 1) % ids.len()].to_string();
                        st.settings.language = next_id.clone();
                        st.lang.set_language(&next_id);
                        st.push_style_to_kwin();
                        st.save();
                        st.sync_tray();
                        cx.notify();
                    }))
                    .child(icon("icons/globe.svg", 13.0, t.text_muted))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_secondary)
                            .whitespace_nowrap()
                            .child(s.lang_pill.clone()),
                    ),
            )
            .child(
                div()
                    .w(px(1.0))
                    .h(px(16.0))
                    .bg(t.border_hairline)
                    .flex_shrink_0(),
            )
            // CSD Window Controls (strictly 32x32px)
            .child({
                let btn = div()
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
                    .child(icon("icons/minimize.svg", 12.0, t.text_secondary));
                #[cfg(target_os = "windows")]
                let btn = btn.window_control_area(WindowControlArea::Min);
                #[cfg(not(target_os = "windows"))]
                let btn = btn
                    .tooltip(make_tooltip(s.minimize_tip.clone(), t))
                    .on_click(|_, window, _| window.minimize_window());
                btn
            })
            .child({
                let btn = div()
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
                    .child(icon(
                        if is_maximized {
                            "icons/restore.svg"
                        } else {
                            "icons/maximize.svg"
                        },
                        11.0,
                        t.text_secondary,
                    ));
                // On Windows, GPUI's `window.zoom_window()` only calls SW_MAXIMIZE and never
                // restores; `WindowControlArea::Max` (HTMAXBUTTON) natively toggles maximize <->
                // windowed AND enables Windows 11 Snap Layouts on hover!
                #[cfg(target_os = "windows")]
                let btn = btn.window_control_area(WindowControlArea::Max);
                #[cfg(not(target_os = "windows"))]
                let btn = btn
                    .tooltip(make_tooltip(s.maximize_tip.clone(), t))
                    .on_click(|_, window, _| window.zoom_window());
                btn
            })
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
                    .tooltip(make_tooltip(s.close_tip.clone(), t))
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.commit_text_edit(cx);
                        this.shared.lock().unwrap().save();
                        window.remove_window();
                        cx.quit();
                    }))
                    .child(icon("icons/close.svg", 12.0, t.text_primary)),
            );

        // =====================================================================
        // BENTO TILE 1 (LEFT): FLAT STAGE CARD (ZERO GRADIENTS, ZERO SHADOW PILL)
        // =====================================================================
        let is_stage_dragging = matches!(self.active_drag, Some(ActiveDrag::Stage { .. }));
        let editing_stage_name = self.active_text == Some(ActiveTextField::StyleName);
        let stage_name_for_click = cur_display.clone();

        let kwin_status_label = if !kwin_loaded {
            s.kwin_offline.clone()
        } else if kwin_outdated {
            s.kwin_reload.clone()
        } else {
            s.kwin_connected.clone()
        };

        let stage_tile = div()
            .flex_1()
            .h_full()
            .min_w(px(0.0))
            .rounded(px(10.0))
            .bg(t.bg_chrome)
            .border_1()
            .border_color(t.border_hairline)
            .p(px(16.0))
            .overflow_hidden()
            .flex()
            .flex_col()
            .justify_between()
            // Stage header: editable name + prev/next/surprise 32x32 buttons
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .id("stage-title")
                                    .flex()
                                    .items_center()
                                    .gap(px(8.0))
                                    .cursor(CursorStyle::IBeam)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            window.focus(&this.focus_handle);
                                            if this.active_text != Some(ActiveTextField::StyleName)
                                            {
                                                this.commit_text_edit(cx);
                                                this.begin_text_edit(
                                                    ActiveTextField::StyleName,
                                                    stage_name_for_click.clone(),
                                                    cx,
                                                );
                                            }
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_xl()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(t.text_primary)
                                            .child(if editing_stage_name {
                                                format!("{}▏", self.text_buf)
                                            } else {
                                                cur_display.clone()
                                            }),
                                    )
                                    .when(!editing_stage_name, |d| {
                                        d.child(icon("icons/edit.svg", 13.0, t.text_muted))
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(t.text_muted)
                                    .child(format!(
                                        "{} · {}",
                                        s.stage_turn,
                                        if is_builtin {
                                            s.copy_note.clone()
                                        } else {
                                            s.rename_hint.clone()
                                        }
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .flex_shrink_0()
                            .child(
                                div()
                                    .id("btn-prev-style")
                                    .size(px(32.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_control)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_sm()
                                    .text_color(t.text_secondary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(ref pid) = prev_style_id {
                                            this.select_style_id(pid.clone(), cx);
                                        }
                                    }))
                                    .child("‹"),
                            )
                            .child(
                                div()
                                    .id("btn-next-style")
                                    .size(px(32.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_control)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_sm()
                                    .text_color(t.text_secondary)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let Some(ref nid) = next_style_id {
                                            this.select_style_id(nid.clone(), cx);
                                        }
                                    }))
                                    .child("›"),
                            )
                            .child(
                                div()
                                    .id("btn-surprise")
                                    .size(px(32.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_control)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(make_tooltip(s.surprise.clone(), t))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete = false;
                                        let (st_now, rev) = {
                                            let mut st = this.shared.lock().unwrap();
                                            st.apply_tray_command(TrayCommand::SurpriseMe);
                                            (st.current_style(), st.revision)
                                        };
                                        this.synced_revision = rev;
                                        this.stage.set_style(&st_now);
                                        this.rebuild_avatars();
                                        cx.notify();
                                    }))
                                    .child(icon("icons/dice.svg", 14.0, t.accent)),
                            )
                            .child(
                                div()
                                    .id("tb-yarn")
                                    .size(px(32.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_control)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(make_tooltip(s.yarn_throw.clone(), t))
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.shared.lock().unwrap().kwin.toggle_yarn();
                                    }))
                                    .child(icon("icons/yarn.svg", 14.0, t.accent)),
                            ),
                    ),
            )
            // Center interactive live companion stage
            .child(
                div()
                    .id("atelier-stage")
                    .flex_1()
                    .min_h(px(0.0))
                    .w_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor(if is_stage_dragging {
                        CursorStyle::ClosedHand
                    } else {
                        CursorStyle::OpenHand
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, _| {
                            let x: f32 = ev.position.x.into();
                            this.active_drag = Some(ActiveDrag::Stage {
                                press_x: x,
                                last_x: x,
                                moved: false,
                            });
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|this, _, _, _| {
                            this.stage.play_act(8);
                            let aid = this.stage.last_animal_id;
                            this.shared.lock().unwrap().sound.play_cue(8, aid);
                        }),
                    )
                    .on_mouse_down(
                        MouseButton::Middle,
                        cx.listener(|this, _, _, _| {
                            this.stage.play_act(9);
                            let aid = this.stage.last_animal_id;
                            this.shared.lock().unwrap().sound.play_cue(9, aid);
                        }),
                    )
                    .on_scroll_wheel(cx.listener(|this, _, _, _| {
                        this.stage.play_act(15);
                        let aid = this.stage.last_animal_id;
                        this.shared.lock().unwrap().sound.play_cue(15, aid);
                    }))
                    .child(
                        img(self.stage_image.clone())
                            .size_full()
                            .max_w(px(360.0))
                            .max_h(px(326.0))
                            .object_fit(ObjectFit::Contain),
                    ),
            )
            // Bottom group inside stage tile: segmented action controls + quiet status line
            .child(
                div()
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(10.0))
                    .flex_shrink_0()
                    .child(
                        div()
                            .p(px(3.0))
                            .rounded(px(8.0))
                            .bg(t.bg_canvas)
                            .border_1()
                            .border_color(t.border_hairline)
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .children(
                                [
                                    (s.act_walk.clone(), "icons/act_walk.svg", 1u32, false),
                                    (s.act_run.clone(), "icons/act_run.svg", 2, false),
                                    (s.act_sit.clone(), "icons/act_sit.svg", 3, false),
                                    (s.act_sleep.clone(), "icons/act_sleep.svg", 5, false),
                                    (s.act_talk.clone(), "icons/act_talk.svg", 14, true),
                                    (s.act_play.clone(), "icons/act_play.svg", 16, false),
                                ]
                                .into_iter()
                                .map(|(lbl, ico_path, act_id, sfx)| {
                                    let active = self.active_act == act_id;
                                    div()
                                        .id(("act-chip", act_id as usize))
                                        .relative()
                                        .overflow_hidden()
                                        .h(px(32.0))
                                        .min_w(px(64.0))
                                        .px(px(10.0))
                                        .rounded(px(6.0))
                                        .bg(if active { t.bg_hover } else { rgba(0) })
                                        .border_1()
                                        .border_color(if active {
                                            t.border_hairline
                                        } else {
                                            rgba(0)
                                        })
                                        .hover(move |st| {
                                            if active {
                                                st
                                            } else {
                                                st.bg(t.bg_hover)
                                            }
                                        })
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            t.text_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.active_act = act_id;
                                            this.stage.play_act(act_id);
                                            if sfx {
                                                let aid = this.stage.last_animal_id;
                                                this.shared
                                                    .lock()
                                                    .unwrap()
                                                    .sound
                                                    .play_cue(act_id as i32, aid);
                                            }
                                            cx.notify();
                                        }))
                                        .child(icon(
                                            ico_path,
                                            13.0,
                                            if active { t.accent } else { t.text_muted },
                                        ))
                                        .child(lbl)
                                        .when(active, |d| {
                                            d.child(
                                                div()
                                                    .absolute()
                                                    .left(px(6.0))
                                                    .right(px(6.0))
                                                    .bottom_0()
                                                    .h(px(2.0))
                                                    .bg(t.accent),
                                            )
                                        })
                                }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(8.0))
                            .child(div().size(px(6.0)).rounded(px(3.0)).bg(status_dot_col))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(if kwin_outdated {
                                        t.warning
                                    } else {
                                        t.text_muted
                                    })
                                    .child(format!("Ctrl+Alt+Shift+C · {kwin_status_label}")),
                            ),
                    ),
            );

        // =====================================================================
        // BENTO TILE 2 (RIGHT): 48px HEADER + CLEAN FLAT EDITOR
        // =====================================================================
        let editor_header = div()
            .h(px(48.0))
            .w_full()
            .px(px(16.0))
            .border_b_1()
            .border_color(t.border_hairline)
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.0))
            .flex_shrink_0()
            .child(
                div()
                    .p(px(3.0))
                    .rounded(px(8.0))
                    .bg(t.bg_chrome)
                    .border_1()
                    .border_color(t.border_hairline)
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .children(
                        [
                            (s.tab_style.clone(), 0usize),
                            (s.tab_shape.clone(), 1),
                            (s.tab_cursor.clone(), 2),
                        ]
                        .into_iter()
                        .map(|(lbl, idx)| {
                            let active = self.active_tab == idx;
                            div()
                                .id(("tab", idx))
                                .relative()
                                .overflow_hidden()
                                .h(px(32.0))
                                .min_w(px(72.0))
                                .px(px(12.0))
                                .rounded(px(6.0))
                                .bg(if active { t.bg_hover } else { rgba(0) })
                                .border_1()
                                .border_color(if active {
                                    t.border_hairline
                                } else {
                                    rgba(0)
                                })
                                .hover(move |st| if active { st } else { st.bg(t.bg_hover) })
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(if active {
                                    FontWeight::SEMIBOLD
                                } else {
                                    FontWeight::MEDIUM
                                })
                                .text_color(if active {
                                    t.text_primary
                                } else {
                                    t.text_secondary
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.active_tab = idx;
                                    this.active_text = None;
                                    cx.notify();
                                }))
                                .child(lbl)
                                .when(active, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .left(px(6.0))
                                            .right(px(6.0))
                                            .bottom_0()
                                            .h(px(2.0))
                                            .bg(t.accent),
                                    )
                                })
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .flex_shrink_0()
                    .when(self.confirm_delete && !is_builtin, |d| {
                        d.child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .px(px(6.0))
                                .h(px(32.0))
                                .rounded(px(6.0))
                                .bg(t.danger_soft)
                                .border_1()
                                .border_color(t.danger)
                                .child(
                                    div()
                                        .id("btn-del-cancel")
                                        .px(px(8.0))
                                        .h(px(24.0))
                                        .rounded(px(4.0))
                                        .hover(move |st| st.bg(t.bg_hover))
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .text_xs()
                                        .text_color(t.text_primary)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_delete = false;
                                            cx.notify();
                                        }))
                                        .child(s.cancel.clone()),
                                )
                                .child(
                                    div()
                                        .id("btn-del-confirm")
                                        .px(px(8.0))
                                        .h(px(24.0))
                                        .rounded(px(4.0))
                                        .bg(t.danger)
                                        .flex()
                                        .items_center()
                                        .cursor_pointer()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.confirm_delete = false;
                                            let (st_now, rev) = {
                                                let mut st = this.shared.lock().unwrap();
                                                let cur_id = st.settings.selected_id.clone();
                                                if !st.is_builtin(&cur_id) {
                                                    st.customs.retain(|c| c.id != cur_id);
                                                    st.settings.selected_id = "midnight".into();
                                                    st.push_style_to_kwin();
                                                    st.save();
                                                    st.sync_tray();
                                                    st.revision += 1;
                                                }
                                                (st.current_style(), st.revision)
                                            };
                                            this.synced_revision = rev;
                                            this.stage.set_style(&st_now);
                                            this.rebuild_avatars();
                                            cx.notify();
                                        }))
                                        .child(s.delete_style.clone()),
                                ),
                        )
                    })
                    .child(
                        div()
                            .id("btn-copy")
                            .h(px(32.0))
                            .px(px(12.0))
                            .rounded(px(6.0))
                            .bg(t.bg_control)
                            .border_1()
                            .border_color(t.border_hairline)
                            .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .tooltip(make_tooltip(s.copy_style.clone(), t))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.confirm_delete = false;
                                let (st_now, rev) = {
                                    let mut st = this.shared.lock().unwrap();
                                    let mut dup = st.current_style();
                                    let suffix = (st.rng.next_u64() & 0xFFFF_FFFF) as u32;
                                    let new_id = format!("custom-{suffix:08x}");
                                    let tpl = st.lang.tr("edit.copyName", "My {name}");
                                    let base = st.style_display_name(&dup);
                                    dup.name = tpl.replace("{name}", &base);
                                    dup.id = new_id.clone();
                                    st.customs.push(dup);
                                    st.settings.selected_id = new_id;
                                    st.push_style_to_kwin();
                                    st.save();
                                    st.sync_tray();
                                    st.revision += 1;
                                    (st.current_style(), st.revision)
                                };
                                this.synced_revision = rev;
                                this.stage.set_style(&st_now);
                                this.rebuild_avatars();
                                cx.notify();
                            }))
                            .child(icon("icons/copy.svg", 12.0, t.text_secondary))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.text_primary)
                                    .whitespace_nowrap()
                                    .child(s.copy_style.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("btn-del")
                            .size(px(32.0))
                            .rounded(px(6.0))
                            .bg(t.bg_control)
                            .border_1()
                            .border_color(t.border_hairline)
                            .when(!is_builtin, |d| {
                                d.hover(move |st| st.bg(t.danger_soft).border_color(t.danger))
                                    .cursor_pointer()
                                    .tooltip(make_tooltip(s.delete_style.clone(), t))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_delete = !this.confirm_delete;
                                        cx.notify();
                                    }))
                            })
                            .when(is_builtin, |d| d.opacity(0.35))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(
                                "icons/trash.svg",
                                13.0,
                                if self.confirm_delete && !is_builtin {
                                    t.danger
                                } else {
                                    t.text_secondary
                                },
                            )),
                    ),
            );

        let inspector_body: AnyElement = match self.active_tab {
            0 => self
                .render_style_inspector(&cur_style, &cur_display, &cur_says, t, &s, cx)
                .into_any_element(),
            1 => self
                .render_shape_inspector(&cur_style, t, &s, cx)
                .into_any_element(),
            _ => self
                .render_cursor_inspector(&settings, &cur_says, t, &s, cx)
                .into_any_element(),
        };

        let editor_tile = div()
            .flex_1()
            .h_full()
            .min_w(px(0.0))
            .rounded(px(10.0))
            .bg(t.bg_inspector)
            .border_1()
            .border_color(t.border_hairline)
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(editor_header)
            .child(
                div()
                    .id("inspector-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(px(16.0))
                    .child(inspector_body),
            );

        // =====================================================================
        // BENTO TILE 3 (BOTTOM): FULL-WIDTH 96px HORIZONTAL ROSTER DECK
        // =====================================================================
        let roster_tile = div()
            .h(px(96.0))
            .w_full()
            .rounded(px(10.0))
            .bg(t.bg_inspector)
            .border_1()
            .border_color(t.border_hairline)
            .px(px(12.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .flex_shrink_0()
            .overflow_hidden()
            // Compact filter cycle button (All -> Classic -> Heroes)
            .child(
                div()
                    .id("roster-filter-cycle")
                    .h(px(64.0))
                    .min_w(px(68.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .bg(t.bg_control)
                    .border_1()
                    .border_color(t.border_hairline)
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.0))
                    .flex_shrink_0()
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.gallery_filter = (this.gallery_filter + 1) % 3;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(filter_label),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(t.text_muted)
                            .child(format!("{}", gallery.len())),
                    ),
            )
            // Scroll left button
            .child(
                div()
                    .id("roster-scroll-left")
                    .w(px(32.0))
                    .h(px(64.0))
                    .rounded(px(6.0))
                    .bg(t.bg_control)
                    .border_1()
                    .border_color(t.border_hairline)
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(t.text_secondary)
                    .on_click(cx.listener(|this, _, _, _| {
                        let mut cur = this.filmstrip_scroll.offset();
                        cur.x = (cur.x + px(280.0)).min(px(0.0));
                        this.filmstrip_scroll.set_offset(cur);
                    }))
                    .child("‹"),
            )
            // Scrollable horizontal tiles wrapped in overflow_hidden so GPUI clips strictly between < and > buttons
            .child(
                div()
                    .flex_1()
                    .min_w(px(0.0))
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .id("filmstrip-scroll")
                            .track_scroll(&self.filmstrip_scroll)
                            .w_full()
                            .h_full()
                            .overflow_x_scroll()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .on_scroll_wheel(cx.listener(|this, ev: &ScrollWheelEvent, _, _| {
                                let d = ev.delta.pixel_delta(px(32.0));
                                let step = if d.x.abs() > d.y.abs() { d.x } else { d.y };
                                let mut cur = this.filmstrip_scroll.offset();
                                cur.x = (cur.x + step).min(px(0.0));
                                this.filmstrip_scroll.set_offset(cur);
                            }))
                            .children(gallery.into_iter().enumerate().map(
                                |(i, (id, name, is_hero, is_custom, acc_hex))| {
                                    let selected = id == cur_style.id;
                                    let av = self.avatars.get(&id).cloned();
                                    let id_click = id.clone();
                                    let tag_text = if is_hero {
                                        s.filter_heroes.clone()
                                    } else if is_custom {
                                        "Custom".to_string()
                                    } else {
                                        s.filter_classic.clone()
                                    };
                                    div()
                                        .id(("tile", i))
                                        .relative()
                                        .overflow_hidden()
                                        .w(px(136.0))
                                        .h(px(64.0))
                                        .px(px(12.0))
                                        .rounded(px(6.0))
                                        .bg(if selected { t.bg_hover } else { t.bg_control })
                                        .border_1()
                                        .border_color(if selected {
                                            t.border_strong
                                        } else {
                                            t.border_hairline
                                        })
                                        .hover(move |st| {
                                            if selected {
                                                st
                                            } else {
                                                st.bg(t.bg_hover).border_color(t.border_strong)
                                            }
                                        })
                                        .flex()
                                        .items_center()
                                        .gap(px(10.0))
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.select_style_id(id_click.clone(), cx);
                                        }))
                                        .when(selected, |d| {
                                            d.child(
                                                div()
                                                    .absolute()
                                                    .left_0()
                                                    .top(px(6.0))
                                                    .bottom(px(6.0))
                                                    .w(px(3.0))
                                                    .bg(t.accent),
                                            )
                                        })
                                        .when_some(av, |d, a| {
                                            d.child(
                                                img(a)
                                                    .size(px(34.0))
                                                    .rounded(px(6.0))
                                                    .flex_shrink_0(),
                                            )
                                        })
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w(px(0.0))
                                                .flex()
                                                .flex_col()
                                                .child(
                                                    div()
                                                        .overflow_hidden()
                                                        .whitespace_nowrap()
                                                        .text_xs()
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(t.text_primary)
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(4.0))
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(t.text_muted)
                                                                .whitespace_nowrap()
                                                                .child(tag_text),
                                                        )
                                                        .when(is_hero, |d| {
                                                            d.child(icon(
                                                                "icons/bolt.svg",
                                                                10.0,
                                                                hex_to_rgba(&acc_hex),
                                                            ))
                                                        }),
                                                ),
                                        )
                                },
                            )),
                    ),
            )
            // Scroll right button
            .child(
                div()
                    .id("roster-scroll-right")
                    .w(px(32.0))
                    .h(px(64.0))
                    .rounded(px(6.0))
                    .bg(t.bg_control)
                    .border_1()
                    .border_color(t.border_hairline)
                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_shrink_0()
                    .cursor_pointer()
                    .text_sm()
                    .text_color(t.text_secondary)
                    .on_click(cx.listener(|this, _, _, _| {
                        let mut cur = this.filmstrip_scroll.offset();
                        cur.x -= px(280.0);
                        this.filmstrip_scroll.set_offset(cur);
                    }))
                    .child("›"),
            );

        // =====================================================================
        // ZED-STYLE CTRL+K COMMAND PALETTE OVERLAY
        // =====================================================================
        let palette_overlay = if self.palette_open {
            let entries = self.build_palette_entries(&s);
            let sel_idx = if entries.is_empty() {
                0
            } else {
                self.palette_selected.min(entries.len() - 1)
            };
            Some(
                div()
                    .id("cmd-scrim")
                    .absolute()
                    .inset_0()
                    .bg(t.bg_scrim)
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(px(68.0))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.close_palette(cx);
                        }),
                    )
                    .child(
                        div()
                            .id("cmd-modal")
                            .w(px(460.0))
                            .max_h(px(420.0))
                            .rounded(px(11.0))
                            .bg(t.bg_popover)
                            .border_1()
                            .border_color(t.border_strong)
                            .shadow(t.palette_shadow())
                            .overflow_hidden()
                            .flex()
                            .flex_col()
                            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                                cx.stop_propagation();
                            })
                            // Search input header
                            .child(
                                div()
                                    .h(px(42.0))
                                    .flex_shrink_0()
                                    .px(px(14.0))
                                    .border_b_1()
                                    .border_color(t.border_hairline)
                                    .flex()
                                    .items_center()
                                    .gap(px(10.0))
                                    .child(icon("icons/search.svg", 14.0, t.accent))
                                    .child(
                                        div()
                                            .flex_1()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_sm()
                                            .text_color(if self.palette_query.is_empty() {
                                                t.text_muted
                                            } else {
                                                t.text_primary
                                            })
                                            .child(if self.palette_query.is_empty() {
                                                s.palette_placeholder.clone()
                                            } else {
                                                format!("{}▏", self.palette_query)
                                            }),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.0))
                                            .py(px(2.0))
                                            .rounded(px(4.0))
                                            .bg(t.bg_control)
                                            .text_xs()
                                            .text_color(t.text_muted)
                                            .child("Esc"),
                                    ),
                            )
                            // Results list
                            .child(
                                div()
                                    .id("cmd-results")
                                    .w_full()
                                    .max_h(px(372.0))
                                    .min_h(px(0.0))
                                    .overflow_y_scroll()
                                    .p(px(6.0))
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(2.0))
                                            .when(entries.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .py(px(28.0))
                                                        .flex()
                                                        .justify_center()
                                                        .text_xs()
                                                        .text_color(t.text_muted)
                                                        .child(s.palette_empty.clone()),
                                                )
                                            })
                                            .children(entries.into_iter().enumerate().map(|(idx, entry)| {
                                                let active = idx == sel_idx;
                                                let av = entry
                                                    .style_id
                                                    .as_ref()
                                                    .and_then(|sid| self.avatars.get(sid).cloned());
                                                let act = entry.action;
                                                div()
                                                    .id(("cmd-row", idx))
                                                    .relative()
                                                    .h(px(34.0))
                                                    .flex_shrink_0()
                                                    .px(px(10.0))
                                                    .rounded(px(6.0))
                                                    .bg(if active { t.bg_hover } else { rgba(0) })
                                                    .hover(move |st| {
                                                        if active { st } else { st.bg(t.bg_hover) }
                                                    })
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(10.0))
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.execute_palette_action(act.clone(), cx);
                                                    }))
                                                    .when(active, |d| {
                                                        d.child(
                                                            div()
                                                                .absolute()
                                                                .left_0()
                                                                .top(px(6.0))
                                                                .bottom(px(6.0))
                                                                .w(px(3.0))
                                                                .rounded(px(2.0))
                                                                .bg(t.accent),
                                                        )
                                                    })
                                                    .when_some(av, |d, a| {
                                                        d.child(
                                                            img(a)
                                                                .size(px(20.0))
                                                                .rounded(px(5.0))
                                                                .flex_shrink_0(),
                                                        )
                                                    })
                                                    .when_some(entry.icon_path, |d, p| {
                                                        d.child(icon(
                                                            p,
                                                            13.0,
                                                            if active { t.accent } else { t.text_muted },
                                                        ))
                                                    })
                                                    .child(
                                                        div()
                                                            .flex_1()
                                                            .min_w(px(0.0))
                                                            .overflow_hidden()
                                                            .whitespace_nowrap()
                                                            .text_xs()
                                                            .font_weight(if active {
                                                                FontWeight::SEMIBOLD
                                                            } else {
                                                                FontWeight::MEDIUM
                                                            })
                                                            .text_color(t.text_primary)
                                                            .child(entry.title),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .text_xs()
                                                            .text_color(t.text_muted)
                                                            .child(entry.group),
                                                    )
                                            })),
                                    ),
                            ),
                    ),
            )
        } else {
            None
        };

        // =====================================================================
        // OUTER CSD SHELL
        // IMPORTANT (Windows GPUI 0.2.2): Do NOT attach `.track_focus(...)` or
        // `.on_mouse_down(...)` on the outer shell wrapping the titlebar!
        // GPUI's built-in `track_focus` mouse-down listener calls `window.prevent_default()`,
        // which causes `WM_NCLBUTTONDOWN` (`HTCAPTION` drag and `HTTOP`/`HTLEFT`/... resize)
        // to return `Some(0)` and skip `DefWindowProcW`, breaking native drag & resize.
        // Putting `.track_focus(...)` on the main body below the titlebar keeps all keyboard
        // shortcuts working while letting Windows handle drag, Aero Snap, and 8-edge resize.
        // =====================================================================
        let update_bar = visible_update.map(|upd| {
            let upd_url = upd.url.clone();
            let upd_ver = upd.version.clone();
            div()
                .h(px(36.0))
                .w_full()
                .px(px(16.0))
                .bg(t.accent_soft)
                .border_b_1()
                .border_color(t.border_hairline)
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .flex_shrink_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .child(icon("icons/download.svg", 14.0, t.accent))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.text_primary)
                                .child(s.update_banner.replace("{v}", &upd.version)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        .child(
                            div()
                                .id("btn-upd-download")
                                .h(px(24.0))
                                .px(px(11.0))
                                .rounded(px(6.0))
                                .bg(t.accent)
                                .hover(move |st| st.bg(t.accent_hover))
                                .flex()
                                .items_center()
                                .cursor_pointer()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .on_click(cx.listener(move |_, _, _, _| {
                                    open_release_url(&upd_url);
                                }))
                                .child(s.update_download.clone()),
                        )
                        .child(
                            div()
                                .id("btn-upd-dismiss")
                                .size(px(24.0))
                                .rounded(px(6.0))
                                .hover(move |st| st.bg(t.bg_hover))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .tooltip(make_tooltip(s.update_dismiss.clone(), t))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let mut st = this.shared.lock().unwrap();
                                    st.settings.dismissed_update_version = upd_ver.clone();
                                    st.save();
                                    st.sync_tray();
                                    cx.notify();
                                }))
                                .child(icon("icons/close.svg", 12.0, t.text_primary)),
                        ),
                )
        });

        div()
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                let Some(drag) = this.active_drag else {
                    return;
                };
                match drag {
                    ActiveDrag::Stage {
                        press_x,
                        last_x,
                        mut moved,
                    } => {
                        let x: f32 = ev.position.x.into();
                        let dx = x - last_x;
                        if (x - press_x).abs() > 4.0 {
                            moved = true;
                        }
                        if moved {
                            this.stage.turn(dx * 0.016);
                        }
                        this.active_drag = Some(ActiveDrag::Stage {
                            press_x,
                            last_x: x,
                            moved,
                        });
                    }
                    ActiveDrag::Slider { key, min, max } => {
                        let mx: f32 = ev.position.x.into();
                        this.update_slider_from_x(key, min, max, mx, cx);
                    }
                    ActiveDrag::ColorSv => {
                        this.update_sv_from_pos(ev.position, cx);
                    }
                    ActiveDrag::ColorHue => {
                        let mx: f32 = ev.position.x.into();
                        this.update_hue_from_x(mx, cx);
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(drag) = this.active_drag.take() {
                        if let ActiveDrag::Stage { moved: false, .. } = drag {
                            this.stage.play_act(7);
                            let aid = this.stage.last_animal_id;
                            this.shared.lock().unwrap().sound.play_cue(7, aid);
                        }
                        cx.notify();
                    }
                }),
            )
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                let key = ev.keystroke.key.as_str();
                let ctrl = ev.keystroke.modifiers.control || ev.keystroke.modifiers.platform;
                if ctrl && key.eq_ignore_ascii_case("k") {
                    if this.palette_open {
                        this.close_palette(cx);
                    } else {
                        this.open_palette(cx);
                    }
                    return;
                }
                if this.handle_text_keydown(ev, cx) {
                    return;
                }
                if key == "escape" {
                    if this.confirm_delete {
                        this.confirm_delete = false;
                        cx.notify();
                    } else if this.active_color_field.is_some() {
                        this.active_color_field = None;
                        cx.notify();
                    } else {
                        this.shared.lock().unwrap().save();
                        window.remove_window();
                        cx.quit();
                    }
                } else if ctrl && key.eq_ignore_ascii_case("w") {
                    this.shared.lock().unwrap().save();
                    window.remove_window();
                    cx.quit();
                }
            }))
            .relative()
            .size_full()
            .rounded(if cfg!(target_os = "windows") || is_maximized {
                px(0.0)
            } else {
                px(11.0)
            })
            .bg(t.bg_canvas)
            .when(!is_maximized, |d| {
                d.border_1().border_color(t.border_strong)
            })
            .overflow_hidden()
            .flex()
            .flex_col()
            .child(titlebar)
            .when_some(update_bar, |d, bar| d.child(bar))
            .child(
                div()
                    .track_focus(&self.focus_handle)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, window, cx| {
                            window.focus(&this.focus_handle);
                            if this.active_text.is_some() && !this.palette_open {
                                this.commit_text_edit(cx);
                            }
                        }),
                    )
                    .flex_1()
                    .w_full()
                    .p(px(16.0))
                    .gap(px(16.0))
                    .bg(t.bg_canvas)
                    .flex()
                    .flex_col()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_1()
                            .w_full()
                            .min_h(px(0.0))
                            .flex()
                            .gap(px(16.0))
                            .overflow_hidden()
                            .child(stage_tile)
                            .child(editor_tile),
                    )
                    .child(roster_tile),
            )
            .when_some(palette_overlay, |d, overlay| d.child(overlay))
            .child(self.render_resize_edges(is_maximized))
    }
}

impl CatStudioView {
    fn section_block(_t: Theme) -> Div {
        div().flex().flex_col().gap(px(8.0))
    }

    fn section_title(title: String, t: Theme) -> impl IntoElement {
        div()
            .text_size(px(11.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text_muted)
            .child(title.to_uppercase())
    }

    fn render_style_inspector(
        &self,
        cur: &Style,
        cur_display: &str,
        cur_says: &str,
        t: Theme,
        s: &StudioStrings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_picture = cur.animal == Animal::Picture;

        let animals = [
            (s.an_cat.clone(), Animal::Cat),
            (s.an_fox.clone(), Animal::Fox),
            (s.an_bunny.clone(), Animal::Bunny),
            (s.an_bear.clone(), Animal::Bear),
            (s.an_dog.clone(), Animal::Dog),
            (s.an_raccoon.clone(), Animal::Raccoon),
            (s.an_rock.clone(), Animal::Rock),
            (s.an_rat.clone(), Animal::Rat),
            (s.an_picture.clone(), Animal::Picture),
        ];

        let patterns = [
            (s.pat_solid.clone(), Pattern::Solid),
            (s.pat_tabby.clone(), Pattern::Tabby),
            (s.pat_tuxedo.clone(), Pattern::Tuxedo),
            (s.pat_patches.clone(), Pattern::Patches),
            (s.pat_points.clone(), Pattern::Points),
            (s.pat_spots.clone(), Pattern::Spots),
            (s.pat_suit.clone(), Pattern::Suit),
            (s.pat_hood.clone(), Pattern::Hood),
        ];

        let swatches: [(&str, &'static str); 8] = [
            (&s.sw_fur, "fur"),
            (&s.sw_fur2, "fur2"),
            (&s.sw_eye, "eye"),
            (&s.sw_pupil, "pupil"),
            (&s.sw_outline, "outline"),
            (&s.sw_inner, "inner"),
            (&s.sw_accent, "accent"),
            (&s.sw_accessory, "accessoryColor"),
        ];

        let mut col = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            // Section 1: Identity (Name & Voice)
            .child(
                Self::section_block(t)
                    .child(Self::section_title(format!("{} / {}", s.lbl_name, s.lbl_says), t))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(self.render_inline_text_field(
                                "tf-name",
                                ActiveTextField::StyleName,
                                s.lbl_name.clone(),
                                cur_display.to_string(),
                                "Midnight",
                                t,
                                cx,
                            ))
                            .child(self.render_inline_text_field(
                                "tf-word",
                                ActiveTextField::StyleWord,
                                s.lbl_says.clone(),
                                cur_says.to_string(),
                                "MEOW!",
                                t,
                                cx,
                            ))
                            .child(
                                div()
                                    .id("btn-say-preview")
                                    .size(px(32.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_control)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .flex_shrink_0()
                                    .cursor_pointer()
                                    .tooltip(make_tooltip(s.act_talk.clone(), t))
                                    .on_click(cx.listener(|this, _, _, _| {
                                        this.stage.play_act(14);
                                        let aid = this.stage.last_animal_id;
                                        let st = this.shared.lock().unwrap();
                                        st.sound.play_cue(14, aid);
                                        st.kwin.trigger_meow(0.85);
                                    }))
                                    .child(icon("icons/volume.svg", 13.0, t.accent)),
                            ),
                    ),
            )
            // Section 2: Character / Species (symmetrical 3x3 grid of live colored SDF avatars!)
            .child(
                Self::section_block(t)
                    .child(Self::section_title(s.lbl_species.clone(), t))
                    .child(div().grid().grid_cols(3).gap(px(8.0)).children(
                        animals.into_iter().enumerate().map(|(i, (lbl, an))| {
                            let active = cur.animal == an;
                            let thumb = self.species_thumbs.get(&(an as u32)).cloned();
                            div()
                                .id(("animal", i))
                                .relative()
                                .overflow_hidden()
                                .w_full()
                                .h(px(72.0))
                                .px(px(8.0))
                                .py(px(6.0))
                                .rounded(px(8.0))
                                .bg(if active { t.bg_hover } else { t.bg_control })
                                .border_1()
                                .border_color(if active {
                                    t.border_strong
                                } else {
                                    t.border_hairline
                                })
                                .hover(move |st| {
                                    if active {
                                        st
                                    } else {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    }
                                })
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(4.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.mutate_style(cx, |s| s.animal = an);
                                }))
                                .child(if an == Animal::Picture {
                                    icon(
                                        "icons/smile.svg",
                                        26.0,
                                        if active { t.accent } else { t.text_secondary },
                                    )
                                    .into_any_element()
                                } else if let Some(img_arc) = thumb {
                                    img(img_arc)
                                        .size(px(32.0))
                                        .rounded(px(6.0))
                                        .flex_shrink_0()
                                        .into_any_element()
                                } else {
                                    icon("icons/sparkle.svg", 22.0, t.text_muted).into_any_element()
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            t.text_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .whitespace_nowrap()
                                        .child(lbl),
                                )
                                .when(active, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .right(px(8.0))
                                            .bottom_0()
                                            .h(px(2.0))
                                            .bg(t.accent),
                                    )
                                })
                        }),
                    )),
            );

        if is_picture {
            let has_img = cur.image_file.as_ref().is_some_and(|p| !p.is_empty());
            col = col
                .child(
                    Self::section_block(t)
                        .child(Self::section_title(s.lbl_sticker_title.clone(), t))
                        .child(
                            div()
                                .flex()
                                .items_end()
                                .gap(px(8.0))
                                .child(self.render_inline_text_field(
                                    "tf-emoji",
                                    ActiveTextField::StyleEmoji,
                                    s.lbl_emoji.clone(),
                                    cur.emoji.clone(),
                                    "🐸",
                                    t,
                                    cx,
                                ))
                                .child(
                                    div()
                                        .id("btn-pick-img-2")
                                        .h(px(32.0))
                                        .px(px(12.0))
                                        .rounded(px(6.0))
                                        .bg(t.bg_control)
                                        .border_1()
                                        .border_color(t.border_hairline)
                                        .hover(move |st| st.bg(t.bg_hover).border_color(t.accent))
                                        .flex()
                                        .items_center()
                                        .gap(px(5.0))
                                        .flex_shrink_0()
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            let picked = rfd::FileDialog::new()
                                                .add_filter(
                                                    "Images",
                                                    &["png", "jpg", "jpeg", "webp", "gif"],
                                                )
                                                .pick_file();
                                            if let Some(path) = picked {
                                                let p = path.to_string_lossy().to_string();
                                                this.mutate_style(cx, |s| {
                                                    s.animal = Animal::Picture;
                                                    s.image_file = Some(p);
                                                });
                                            }
                                        }))
                                        .child(icon("icons/image.svg", 12.0, t.accent))
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(t.text_primary)
                                                .child(s.lbl_own_picture.clone()),
                                        ),
                                ),
                        )
                        .when(has_img, |d| {
                            d.child(
                                div()
                                    .id("btn-clear-img")
                                    .h(px(26.0))
                                    .px(px(9.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_control)
                                    .hover(move |st| st.bg(t.bg_hover))
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.mutate_style(cx, |s| s.image_file = None);
                                    }))
                                    .child(icon("icons/x-circle.svg", 12.0, t.text_secondary))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(t.text_secondary)
                                            .child(s.lbl_clear_picture.clone()),
                                    ),
                            )
                        })
                        .child(div().flex().flex_wrap().gap(px(5.0)).children(
                            CURATED_EMOJIS.into_iter().enumerate().map(|(ei, em)| {
                                let active = !has_img && cur.emoji == em;
                                div()
                                    .id(("em", ei))
                                    .size(px(32.0))
                                    .rounded(px(6.0))
                                    .bg(if active { t.accent_soft } else { t.bg_control })
                                    .border_1()
                                    .border_color(if active {
                                        t.accent
                                    } else {
                                        t.border_hairline
                                    })
                                    .hover(move |st| st.bg(t.bg_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .text_base()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mutate_style(cx, |s| {
                                            s.animal = Animal::Picture;
                                            s.image_file = None;
                                            s.emoji = em.to_string();
                                        });
                                    }))
                                    .child(em)
                            }),
                        )),
                )
                .child(
                    Self::section_block(t)
                        .child(self.render_swatch_row(
                            99,
                            &s.lbl_edge_color,
                            "outline",
                            cur,
                            t,
                            cx,
                        ))
                        .when(self.active_color_field == Some("outline"), |d| {
                            d.child(self.render_gpu_hsv_picker(cur, "outline", t, s, cx))
                        })
                        .child(self.render_slider(
                            "pic-out",
                            SliderKey::OutlineWidth,
                            s.lbl_edge_width.clone(),
                            (cur.outline_width * 100.0) as f64,
                            0.0,
                            180.0,
                            10.0,
                            "%",
                            t,
                            cx,
                        )),
                );
        } else {
            // Section 3: Coat Pattern & Nose (symmetrical 4x2 grid of live procedural swatches!)
            col = col
                .child(
                    Self::section_block(t)
                        .child(Self::section_title(s.lbl_pattern.clone(), t))
                        .child(div().grid().grid_cols(4).gap(px(8.0)).children(
                            patterns.into_iter().enumerate().map(|(i, (lbl, pat))| {
                                let active = cur.pattern == pat;
                                let swatch = self.pattern_thumbs.get(&(pat as u32)).cloned();
                                div()
                                    .id(("pat", i))
                                    .relative()
                                    .overflow_hidden()
                                    .w_full()
                                    .h(px(72.0))
                                    .px(px(6.0))
                                    .py(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if active { t.bg_hover } else { t.bg_control })
                                    .border_1()
                                    .border_color(if active {
                                        t.border_strong
                                    } else {
                                        t.border_hairline
                                    })
                                    .hover(move |st| {
                                        if active {
                                            st
                                        } else {
                                            st.bg(t.bg_hover).border_color(t.border_strong)
                                        }
                                    })
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mutate_style(cx, |s| s.pattern = pat);
                                    }))
                                    .when_some(swatch, |d, img_arc| {
                                        d.child(
                                            img(img_arc)
                                                .w(px(48.0))
                                                .h(px(34.0))
                                                .rounded(px(5.0))
                                                .flex_shrink_0(),
                                        )
                                    })
                                    .child(
                                        div()
                                            .w_full()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_center()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                t.text_primary
                                            } else {
                                                t.text_secondary
                                            })
                                            .child(lbl),
                                    )
                                    .when(active, |d| {
                                        d.child(
                                            div()
                                                .absolute()
                                                .left(px(8.0))
                                                .right(px(8.0))
                                                .bottom_0()
                                                .h(px(2.0))
                                                .bg(t.accent),
                                        )
                                    })
                            }),
                        ))
                        .child(self.render_switch(
                            "sw-nose",
                            s.lbl_nose.clone(),
                            cur.nose,
                            t,
                            cx,
                            |this, v, cx| this.mutate_style(cx, |s| s.nose = v),
                        )),
                )
                // Section 4: Palette Swatches + Smooth GPU HSV Picker
                .child({
                    let mut sec = Self::section_block(t)
                        .child(Self::section_title(s.lbl_palette.clone(), t))
                        .child(div().grid().grid_cols(2).gap(px(8.0)).children(
                            swatches.into_iter().enumerate().map(|(i, (lbl, field))| {
                                self.render_swatch_row(i, lbl, field, cur, t, cx)
                            }),
                        ));
                    if let Some(field) = self.active_color_field {
                        sec = sec.child(self.render_gpu_hsv_picker(cur, field, t, s, cx));
                    }
                    sec
                });
        }

        col.child(div().h(px(12.0)))
    }

    fn render_swatch_row(
        &self,
        idx: usize,
        label: &str,
        field: &'static str,
        cur: &Style,
        t: Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let hex = Self::get_color_field(cur, field);
        let selected = self.active_color_field == Some(field);
        let cur_clone = cur.clone();
        div()
            .id(("sw", idx))
            .relative()
            .overflow_hidden()
            .h(px(32.0))
            .px(px(10.0))
            .rounded(px(6.0))
            .bg(if selected { t.bg_hover } else { t.bg_control })
            .border_1()
            .border_color(if selected {
                t.border_strong
            } else {
                t.border_hairline
            })
            .hover(move |st| st.bg(t.bg_hover).border_color(t.border_strong))
            .flex()
            .items_center()
            .gap(px(8.0))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.open_color_field(field, &cur_clone);
                cx.notify();
            }))
            .child(
                div()
                    .size(px(16.0))
                    .rounded(px(8.0))
                    .bg(hex_to_rgba(&hex))
                    .border_1()
                    .border_color(t.border_strong)
                    .flex_shrink_0(),
            )
            .child(
                div()
                    .flex_1()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_xs()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .child(label.to_string()),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(t.text_muted)
                    .flex_shrink_0()
                    .child(format!("#{}", hex.to_uppercase())),
            )
            .when(selected, |d| {
                d.child(
                    div()
                        .absolute()
                        .left(px(6.0))
                        .right(px(6.0))
                        .bottom_0()
                        .h(px(2.0))
                        .bg(t.accent),
                )
            })
            .into_any_element()
    }

    /// True GPU-accelerated smooth linear-gradient 2D HSV picker + smooth 6-stop Hue rainbow bar.
    fn render_gpu_hsv_picker(
        &self,
        cur: &Style,
        field: &'static str,
        t: Theme,
        s: &StudioStrings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let cur_hex = Self::get_color_field(cur, field).to_uppercase();
        let (h, sat, val) = self.picker_hsv;
        let pure_hue = hsv_to_rgba(h, 1.0, 1.0);
        let sv_bounds_ref = self.sv_bounds.clone();
        let hue_bounds_ref = self.hue_bounds.clone();
        let copied_recently = self
            .copied_hex_until
            .is_some_and(|until| Instant::now() < until);

        let hue_segments: [(f32, f32); 6] = [
            (0.0, 60.0),
            (60.0, 120.0),
            (120.0, 180.0),
            (180.0, 240.0),
            (240.0, 300.0),
            (300.0, 360.0),
        ];

        div()
            .mt(px(4.0))
            .p(px(10.0))
            .rounded(px(9.0))
            .bg(t.bg_control)
            .border_1()
            .border_color(t.border_strong)
            .flex()
            .flex_col()
            .gap(px(9.0))
            // Header: active swatch + field + editable hex + copy + done
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .overflow_hidden()
                            .child(
                                div()
                                    .size(px(16.0))
                                    .rounded(px(8.0))
                                    .bg(hex_to_rgba(&cur_hex))
                                    .border_1()
                                    .border_color(rgba(0xFFFFFF44))
                                    .flex_shrink_0(),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .whitespace_nowrap()
                                    .child(s.swatch_label(field).to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.0))
                            .child({
                                let editing_hex =
                                    self.active_text == Some(ActiveTextField::ColorHex);
                                let hex_for_click = cur_hex.clone();
                                div()
                                    .id("cp-hex")
                                    .h(px(28.0))
                                    .w(px(76.0))
                                    .px(px(8.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_inspector)
                                    .border_1()
                                    .border_color(if editing_hex {
                                        t.accent
                                    } else {
                                        t.border_hairline
                                    })
                                    .flex()
                                    .items_center()
                                    .cursor(CursorStyle::IBeam)
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(move |this, _, window, cx| {
                                            cx.stop_propagation();
                                            window.focus(&this.focus_handle);
                                            if this.active_text != Some(ActiveTextField::ColorHex) {
                                                this.commit_text_edit(cx);
                                                this.begin_text_edit(
                                                    ActiveTextField::ColorHex,
                                                    hex_for_click.clone(),
                                                    cx,
                                                );
                                            }
                                        }),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(t.text_primary)
                                            .child(if editing_hex {
                                                format!(
                                                    "#{}▏",
                                                    self.text_buf.trim_start_matches('#')
                                                )
                                            } else {
                                                format!("#{cur_hex}")
                                            }),
                                    )
                            })
                            .child({
                                let hex_copy = format!("#{cur_hex}");
                                div()
                                    .id("cp-copy-hex")
                                    .size(px(28.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_inspector)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| st.bg(t.bg_hover))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .tooltip(make_tooltip(
                                        if copied_recently {
                                            s.lbl_copied.clone()
                                        } else {
                                            s.lbl_hex.clone()
                                        },
                                        t,
                                    ))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            hex_copy.clone(),
                                        ));
                                        this.copied_hex_until =
                                            Some(Instant::now() + Duration::from_secs(2));
                                        cx.notify();
                                    }))
                                    .child(icon(
                                        if copied_recently {
                                            "icons/check.svg"
                                        } else {
                                            "icons/copy.svg"
                                        },
                                        11.0,
                                        if copied_recently {
                                            t.success
                                        } else {
                                            t.text_secondary
                                        },
                                    ))
                            })
                            .child(
                                div()
                                    .id("close-cp")
                                    .h(px(28.0))
                                    .px(px(10.0))
                                    .rounded(px(6.0))
                                    .bg(t.bg_inspector)
                                    .border_1()
                                    .border_color(t.border_hairline)
                                    .hover(move |st| st.bg(t.bg_hover).border_color(t.accent))
                                    .flex()
                                    .items_center()
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(t.text_primary)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.commit_text_edit(cx);
                                        this.active_color_field = None;
                                        cx.notify();
                                    }))
                                    .child(s.lbl_done.clone()),
                            ),
                    ),
            )
            // Silky GPU-rendered continuous 2D Saturation x Value gradient pad
            .child(
                div()
                    .id("cp-sv-pad")
                    .relative()
                    .w_full()
                    .h(px(124.0))
                    .rounded(px(7.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(t.border_hairline)
                    .cursor(CursorStyle::Crosshair)
                    .bg(linear_gradient(
                        90.0,
                        linear_color_stop(rgb(0xFFFFFF), 0.0),
                        linear_color_stop(pure_hue, 1.0),
                    ))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.active_text = None;
                            this.active_drag = Some(ActiveDrag::ColorSv);
                            this.update_sv_from_pos(ev.position, cx);
                        }),
                    )
                    // Vertical black value gradient overlay
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(linear_gradient(
                                180.0,
                                linear_color_stop(rgba(0x00000000), 0.0),
                                linear_color_stop(rgb(0x000000), 1.0),
                            )),
                    )
                    // Floating circular loupe crosshair
                    .child(
                        div()
                            .absolute()
                            .left(relative(sat))
                            .top(relative(1.0 - val))
                            .ml(px(-7.0))
                            .mt(px(-7.0))
                            .size(px(14.0))
                            .rounded(px(7.0))
                            .bg(hex_to_rgba(&cur_hex))
                            .border_2()
                            .border_color(rgb(0xFFFFFF))
                            .shadow_md(),
                    )
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                *sv_bounds_ref.borrow_mut() = Some(bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            // Silky GPU-rendered 6-segment continuous Hue rainbow bar
            .child(
                div()
                    .id("cp-hue-bar")
                    .relative()
                    .w_full()
                    .h(px(14.0))
                    .rounded(px(7.0))
                    .overflow_hidden()
                    .border_1()
                    .border_color(t.border_hairline)
                    .cursor(CursorStyle::PointingHand)
                    .flex()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            this.active_text = None;
                            this.active_drag = Some(ActiveDrag::ColorHue);
                            let mx: f32 = ev.position.x.into();
                            this.update_hue_from_x(mx, cx);
                        }),
                    )
                    .children(hue_segments.into_iter().map(|(h0, h1)| {
                        div().flex_1().h_full().bg(linear_gradient(
                            90.0,
                            linear_color_stop(hsv_to_rgba(h0, 1.0, 1.0), 0.0),
                            linear_color_stop(hsv_to_rgba(h1, 1.0, 1.0), 1.0),
                        ))
                    }))
                    .child(
                        div()
                            .absolute()
                            .left(relative((h / 360.0).clamp(0.0, 1.0)))
                            .top_0()
                            .ml(px(-7.0))
                            .size(px(14.0))
                            .rounded(px(7.0))
                            .bg(pure_hue)
                            .border_2()
                            .border_color(rgb(0xFFFFFF))
                            .shadow_sm(),
                    )
                    .child(
                        canvas(
                            move |bounds, _, _| {
                                *hue_bounds_ref.borrow_mut() = Some(bounds);
                            },
                            |_, _, _, _| {},
                        )
                        .absolute()
                        .inset_0(),
                    ),
            )
            // 24 compact circular color dots
            .child(div().flex().flex_wrap().gap(px(5.0)).children(
                CURATED_COLORS.into_iter().enumerate().map(|(ci, preset)| {
                    let is_cur = cur_hex.eq_ignore_ascii_case(preset);
                    div()
                        .id(("preset-col", ci))
                        .size(px(19.0))
                        .rounded(px(10.0))
                        .bg(hex_to_rgba(preset))
                        .border_1()
                        .border_color(if is_cur {
                            t.accent
                        } else {
                            rgba(0xFFFFFF33)
                        })
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            let (r, g, b) = parse_rgb(preset);
                            this.picker_hsv = rgb_to_hsv(r, g, b);
                            this.mutate_style(cx, |st| {
                                Self::set_color_field(st, field, preset.to_string())
                            });
                        }))
                }),
            ))
    }

    fn render_shape_inspector(
        &self,
        cur: &Style,
        t: Theme,
        s: &StudioStrings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let is_picture = cur.animal == Animal::Picture;

        let accessories = [
            (s.wear_none.clone(), Accessory::None),
            (s.wear_collar.clone(), Accessory::Collar),
            (s.wear_bow.clone(), Accessory::Bow),
            (s.wear_santa.clone(), Accessory::Santa),
            (s.wear_cape.clone(), Accessory::Cape),
        ];
        let powers = [
            (s.pow_none.clone(), Power::None),
            (s.pow_lightning.clone(), Power::Lightning),
            (s.pow_fire.clone(), Power::Fire),
            (s.pow_ice.clone(), Power::Ice),
            (s.pow_quake.clone(), Power::Quake),
            (s.pow_shadow.clone(), Power::Shadow),
            (s.pow_stars.clone(), Power::Stars),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            // 1. Accessories (top)
            .when(!is_picture, |d| {
                d.child(
                    Self::section_block(t)
                        .child(Self::section_title(s.lbl_accessory.clone(), t))
                        .child(div().grid().grid_cols(5).gap(px(8.0)).children(
                            accessories.into_iter().enumerate().map(|(i, (lbl, acc))| {
                                let active = cur.accessory == acc;
                                let ico_path = match acc {
                                    Accessory::None => "icons/acc_none.svg",
                                    Accessory::Collar => "icons/acc_collar.svg",
                                    Accessory::Bow => "icons/acc_bow.svg",
                                    Accessory::Santa => "icons/acc_santa.svg",
                                    Accessory::Cape => "icons/acc_cape.svg",
                                };
                                div()
                                    .id(("acc", i))
                                    .relative()
                                    .overflow_hidden()
                                    .w_full()
                                    .h(px(68.0))
                                    .px(px(6.0))
                                    .rounded(px(8.0))
                                    .bg(if active { t.bg_hover } else { t.bg_control })
                                    .border_1()
                                    .border_color(if active {
                                        t.border_strong
                                    } else {
                                        t.border_hairline
                                    })
                                    .hover(move |st| {
                                        if active {
                                            st
                                        } else {
                                            st.bg(t.bg_hover).border_color(t.border_strong)
                                        }
                                    })
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.mutate_style(cx, |s| s.accessory = acc);
                                    }))
                                    .child(icon(
                                        ico_path,
                                        24.0,
                                        if active { t.accent } else { t.text_secondary },
                                    ))
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(if active {
                                                FontWeight::SEMIBOLD
                                            } else {
                                                FontWeight::MEDIUM
                                            })
                                            .text_color(if active {
                                                t.text_primary
                                            } else {
                                                t.text_secondary
                                            })
                                            .whitespace_nowrap()
                                            .child(lbl),
                                    )
                                    .when(active, |d| {
                                        d.child(
                                            div()
                                                .absolute()
                                                .left(px(8.0))
                                                .right(px(8.0))
                                                .bottom_0()
                                                .h(px(2.0))
                                                .bg(t.accent),
                                        )
                                    })
                            }),
                        )),
                )
            })
            // 2. Super Powers
            .child(
                Self::section_block(t)
                    .child(Self::section_title(s.lbl_power.clone(), t))
                    .child(div().grid().grid_cols(4).gap(px(8.0)).children(
                        powers.into_iter().enumerate().map(|(i, (lbl, pw))| {
                            let active = cur.power == pw;
                            let ico_path = match pw {
                                Power::None => "icons/pow_none.svg",
                                Power::Lightning => "icons/pow_lightning.svg",
                                Power::Fire => "icons/pow_fire.svg",
                                Power::Ice => "icons/pow_ice.svg",
                                Power::Quake => "icons/pow_quake.svg",
                                Power::Shadow => "icons/pow_shadow.svg",
                                Power::Stars => "icons/pow_stars.svg",
                            };
                            div()
                                .id(("pow", i))
                                .relative()
                                .overflow_hidden()
                                .w_full()
                                .h(px(68.0))
                                .px(px(6.0))
                                .rounded(px(8.0))
                                .bg(if active { t.bg_hover } else { t.bg_control })
                                .border_1()
                                .border_color(if active {
                                    t.border_strong
                                } else {
                                    t.border_hairline
                                })
                                .hover(move |st| {
                                    if active {
                                        st
                                    } else {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    }
                                })
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.mutate_style(cx, |s| s.power = pw);
                                }))
                                .child(icon(
                                    ico_path,
                                    24.0,
                                    if active { t.accent } else { t.text_secondary },
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            t.text_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .whitespace_nowrap()
                                        .child(lbl),
                                )
                                .when(active, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .right(px(8.0))
                                            .bottom_0()
                                            .h(px(2.0))
                                            .bg(t.accent),
                                    )
                                })
                        }),
                    )),
            )
            // 3. Proportions Sliders (moved down below icon grids)
            .when(!is_picture, |d| {
                d.child(
                    Self::section_block(t)
                        .child(Self::section_title(s.tab_shape.clone(), t))
                        .child(self.render_slider(
                            "sh-chub",
                            SliderKey::Body,
                            s.lbl_body.clone(),
                            (cur.chub * 100.0) as f64,
                            75.0,
                            135.0,
                            5.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-head",
                            SliderKey::Head,
                            s.lbl_head.clone(),
                            (cur.head * 100.0) as f64,
                            80.0,
                            130.0,
                            5.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-ears",
                            SliderKey::Ears,
                            s.lbl_ears.clone(),
                            (cur.ears * 100.0) as f64,
                            60.0,
                            145.0,
                            5.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-tail",
                            SliderKey::Tail,
                            s.lbl_tail.clone(),
                            (cur.tail * 100.0) as f64,
                            50.0,
                            140.0,
                            5.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-fluff",
                            SliderKey::Fluff,
                            s.lbl_fluff.clone(),
                            (cur.fluff * 100.0) as f64,
                            80.0,
                            280.0,
                            10.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-eyes",
                            SliderKey::EyeSize,
                            s.lbl_eye_size.clone(),
                            (cur.eye_size * 100.0) as f64,
                            65.0,
                            135.0,
                            5.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-pupil",
                            SliderKey::PupilSize,
                            s.lbl_pupil_size.clone(),
                            (cur.pupil_size * 100.0) as f64,
                            40.0,
                            95.0,
                            4.0,
                            "%",
                            t,
                            cx,
                        ))
                        .child(self.render_slider(
                            "sh-out",
                            SliderKey::OutlineWidth,
                            s.lbl_edge_width.clone(),
                            (cur.outline_width * 100.0) as f64,
                            0.0,
                            180.0,
                            10.0,
                            "%",
                            t,
                            cx,
                        )),
                )
            })
            .child(div().h(px(12.0)))
    }

    fn render_cursor_inspector(
        &self,
        settings: &AppSettings,
        cur_says: &str,
        t: Theme,
        s: &StudioStrings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let toys = [
            (s.toy_none.clone(), 0u32),
            (s.toy_any.clone(), 1),
            (s.toy_yarn.clone(), 2),
            (s.toy_mouse.clone(), 3),
            (s.toy_feather.clone(), 4),
            (s.toy_fish.clone(), 5),
        ];

        div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            // Size & Opacity
            .child(
                Self::section_block(t)
                    .child(self.render_slider(
                        "cur-size",
                        SliderKey::CursorSize,
                        s.lbl_cursor_size.clone(),
                        settings.size,
                        30.0,
                        180.0,
                        5.0,
                        "%",
                        t,
                        cx,
                    ))
                    .child(self.render_slider(
                        "cur-op",
                        SliderKey::CursorOpacity,
                        s.lbl_cursor_opacity.clone(),
                        settings.opacity * 100.0,
                        20.0,
                        100.0,
                        5.0,
                        "%",
                        t,
                        cx,
                    )),
            )
            // System pointer mode (symmetrical 3-col grid with detailed SVG icons)
            .child(
                Self::section_block(t)
                    .child(Self::section_title(s.lbl_pointer_mode.clone(), t))
                    .child(div().grid().grid_cols(3).gap(px(8.0)).children(
                        [
                            (s.ptr_smart.clone(), "icons/ptr_smart.svg", 1i32),
                            (s.ptr_always.clone(), "icons/ptr_always.svg", 2),
                            (s.ptr_keep.clone(), "icons/ptr_keep.svg", 0),
                        ]
                        .into_iter()
                        .map(|(lbl, ico_path, mode)| {
                            let active = settings.hide_pointer_mode == mode;
                            div()
                                .id(("ptr-mode", mode as usize))
                                .relative()
                                .overflow_hidden()
                                .w_full()
                                .h(px(64.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .bg(if active { t.bg_hover } else { t.bg_control })
                                .border_1()
                                .border_color(if active {
                                    t.border_strong
                                } else {
                                    t.border_hairline
                                })
                                .hover(move |st| {
                                    if active {
                                        st
                                    } else {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    }
                                })
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.shared
                                        .lock()
                                        .unwrap()
                                        .apply_tray_command(TrayCommand::SetHidePointerMode(mode));
                                    cx.notify();
                                }))
                                .child(icon(
                                    ico_path,
                                    24.0,
                                    if active { t.accent } else { t.text_secondary },
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            t.text_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .whitespace_nowrap()
                                        .child(lbl),
                                )
                                .when(active, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .right(px(8.0))
                                            .bottom_0()
                                            .h(px(2.0))
                                            .bg(t.accent),
                                    )
                                })
                        }),
                    )),
            )
            // Behavior switches (with smooth 60 FPS spring thumb animation!)
            .child(
                Self::section_block(t)
                    .gap(px(2.0))
                    .child(self.render_switch(
                        "sw-dot",
                        s.lbl_dot.clone(),
                        settings.show_dot,
                        t,
                        cx,
                        |this, v, cx| {
                            let mut st = this.shared.lock().unwrap();
                            st.settings.show_dot = v;
                            st.kwin.set_show_dot(v);
                            st.save();
                            cx.notify();
                        },
                    ))
                    .child(self.render_switch(
                        "sw-type",
                        s.lbl_typing.clone(),
                        settings.hide_typing,
                        t,
                        cx,
                        |this, v, cx| {
                            let mut st = this.shared.lock().unwrap();
                            st.settings.hide_typing = v;
                            st.kwin.set_hide_typing(v);
                            st.save();
                            cx.notify();
                        },
                    ))
                    .child(self.render_switch(
                        "sw-sleep",
                        s.lbl_naps.clone(),
                        settings.allow_sleep,
                        t,
                        cx,
                        |this, v, cx| {
                            let mut st = this.shared.lock().unwrap();
                            st.settings.allow_sleep = v;
                            st.kwin.set_allow_sleep(v);
                            st.save();
                            cx.notify();
                        },
                    ))
                    .child(self.render_switch(
                        "sw-winreact",
                        s.lbl_win_react.clone(),
                        settings.window_reactions,
                        t,
                        cx,
                        |this, v, cx| {
                            let mut st = this.shared.lock().unwrap();
                            st.settings.window_reactions = v;
                            st.kwin.set_window_reactions(v);
                            st.save();
                            cx.notify();
                        },
                    ))
                    .child(self.render_switch(
                        "sw-autostart",
                        s.lbl_login.clone(),
                        is_autostart_enabled(),
                        t,
                        cx,
                        |_this, v, cx| {
                            set_autostart_enabled(v);
                            cx.notify();
                        },
                    ))
                    .child(self.render_switch(
                        "sw-updates",
                        s.lbl_check_updates.clone(),
                        settings.check_updates,
                        t,
                        cx,
                        |this, v, cx| {
                            let mut st = this.shared.lock().unwrap();
                            st.settings.check_updates = v;
                            st.save();
                            cx.notify();
                        },
                    )),
            )
            // Idle Toy (symmetrical 3x2 grid with detailed SVG icons)
            .child(
                Self::section_block(t)
                    .child(Self::section_title(s.lbl_toy_title.clone(), t))
                    .child(div().grid().grid_cols(3).gap(px(8.0)).children(
                        toys.into_iter().map(|(lbl, tid)| {
                            let active = settings.toy == tid;
                            let ico_path = match tid {
                                1 => "icons/toy_any.svg",
                                2 => "icons/toy_yarn.svg",
                                3 => "icons/toy_mouse.svg",
                                4 => "icons/toy_feather.svg",
                                5 => "icons/toy_fish.svg",
                                _ => "icons/toy_none.svg",
                            };
                            div()
                                .id(("toy", tid as usize))
                                .relative()
                                .overflow_hidden()
                                .w_full()
                                .h(px(64.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .bg(if active { t.bg_hover } else { t.bg_control })
                                .border_1()
                                .border_color(if active {
                                    t.border_strong
                                } else {
                                    t.border_hairline
                                })
                                .hover(move |st| {
                                    if active {
                                        st
                                    } else {
                                        st.bg(t.bg_hover).border_color(t.border_strong)
                                    }
                                })
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap(px(5.0))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    {
                                        let mut st = this.shared.lock().unwrap();
                                        st.settings.toy = tid;
                                        st.kwin.set_toy(tid);
                                        st.save();
                                    }
                                    this.stage.set_toy(tid);
                                    cx.notify();
                                }))
                                .child(icon(
                                    ico_path,
                                    24.0,
                                    if active { t.accent } else { t.text_secondary },
                                ))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if active {
                                            FontWeight::SEMIBOLD
                                        } else {
                                            FontWeight::MEDIUM
                                        })
                                        .text_color(if active {
                                            t.text_primary
                                        } else {
                                            t.text_secondary
                                        })
                                        .whitespace_nowrap()
                                        .child(lbl),
                                )
                                .when(active, |d| {
                                    d.child(
                                        div()
                                            .absolute()
                                            .left(px(8.0))
                                            .right(px(8.0))
                                            .bottom_0()
                                            .h(px(2.0))
                                            .bg(t.accent),
                                    )
                                })
                        }),
                    )),
            )
            // Audio
            .child(
                Self::section_block(t)
                    .child(self.render_switch(
                        "sw-snd",
                        s.lbl_sounds.clone(),
                        settings.sounds,
                        t,
                        cx,
                        |this, _, cx| {
                            this.shared
                                .lock()
                                .unwrap()
                                .apply_tray_command(TrayCommand::ToggleSounds);
                            cx.notify();
                        },
                    ))
                    .child(self.render_slider(
                        "snd-vol",
                        SliderKey::SoundVolume,
                        s.lbl_volume.clone(),
                        settings.sound_volume * 100.0,
                        0.0,
                        100.0,
                        5.0,
                        "%",
                        t,
                        cx,
                    ))
                    .child(
                        div()
                            .id("btn-meow")
                            .h(px(32.0))
                            .px(px(12.0))
                            .rounded(px(6.0))
                            .bg(t.bg_control)
                            .border_1()
                            .border_color(t.border_hairline)
                            .hover(move |st| st.bg(t.bg_hover).border_color(t.accent))
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(6.0))
                            .cursor_pointer()
                            .on_click(cx.listener(|this, _, _, _| {
                                this.stage.play_act(14);
                                let aid = this.stage.last_animal_id;
                                let st = this.shared.lock().unwrap();
                                st.sound.play_cue(14, aid);
                                st.kwin.trigger_meow(0.85);
                            }))
                            .child(icon("icons/volume.svg", 13.0, t.accent))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(t.text_primary)
                                    .child(cur_says.to_string()),
                            ),
                    ),
            )
            .child(div().h(px(12.0)))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum WindowSignal {
    Focus,
    Close,
    Quit,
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
