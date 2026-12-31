use catcursor_core::json::{style_from_json, style_to_json};
use catcursor_core::style::Style;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    #[serde(default = "default_selected")]
    pub selected_id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_size")]
    pub size: f64,
    #[serde(default = "default_one")]
    pub opacity: f64,
    #[serde(default = "default_hide_mode")]
    pub hide_pointer_mode: i32, // 0=keep, 1=smart (arrow only), 2=always
    #[serde(default = "default_true")]
    pub show_dot: bool,
    #[serde(default = "default_true")]
    pub hide_typing: bool,
    #[serde(default = "default_true")]
    pub allow_sleep: bool,
    #[serde(default = "default_true")]
    pub window_reactions: bool,
    #[serde(default = "default_true")]
    pub sounds: bool,
    #[serde(default = "default_vol")]
    pub sound_volume: f64,
    #[serde(default = "default_toy")]
    pub toy: u32,
    #[serde(default)]
    pub language: String,
    #[serde(default = "default_true")]
    pub red_look: bool,
    #[serde(default = "default_true")]
    pub dark_mode: bool,
    #[serde(default = "default_true")]
    pub check_updates: bool,
    #[serde(default)]
    pub dismissed_update_version: String,
}

fn default_selected() -> String {
    "midnight".into()
}
fn default_true() -> bool {
    true
}
fn default_size() -> f64 {
    72.0
}
fn default_one() -> f64 {
    1.0
}
fn default_hide_mode() -> i32 {
    1
}
fn default_vol() -> f64 {
    0.5
}
fn default_toy() -> u32 {
    2
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            selected_id: default_selected(),
            enabled: true,
            size: 72.0,
            opacity: 1.0,
            hide_pointer_mode: 1,
            show_dot: true,
            hide_typing: true,
            allow_sleep: true,
            window_reactions: true,
            sounds: true,
            sound_volume: 0.5,
            toy: 2,
            language: String::new(),
            red_look: true,
            dark_mode: true,
            check_updates: true,
            dismissed_update_version: String::new(),
        }
    }
}

pub fn config_dir() -> PathBuf {
    let dir = dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("cat-cursor");
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn load_settings() -> AppSettings {
    let path = config_dir().join("config.json");
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_settings(settings: &AppSettings) {
    let path = config_dir().join("config.json");
    if let Ok(json) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, json);
    }
}

pub fn load_custom_styles() -> Vec<Style> {
    let mut loaded: Vec<Style> = Vec::new();
    let path = config_dir().join("styles.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) {
            loaded.extend(arr.into_iter().filter_map(|v| style_from_json(&v.to_string())));
        }
    }

    // Compatibility with upstream brocketdesign/cat-cursor custom styles:
    // Automatically import non-duplicate custom styles from upstream folders if present.
    let mut imported_any = false;
    for upstream_path in upstream_style_candidates() {
        if upstream_path == path {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&upstream_path) else {
            continue;
        };
        let Ok(arr) = serde_json::from_str::<Vec<serde_json::Value>>(&raw) else {
            continue;
        };
        for v in arr {
            if let Some(st) = style_from_json(&v.to_string()) {
                if !loaded.iter().any(|existing| existing.id == st.id) {
                    loaded.push(st);
                    imported_any = true;
                }
            }
        }
    }
    if imported_any {
        save_custom_styles(&loaded);
    }

    loaded
}

fn upstream_style_candidates() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(cfg) = dirs::config_dir() {
        out.push(cfg.join("CatCursor").join("styles.json"));
        out.push(cfg.join("Cat Cursor").join("styles.json"));
    }
    if let Some(local) = dirs::data_local_dir() {
        out.push(local.join("CatCursor").join("styles.json"));
        out.push(local.join("Cat Cursor").join("styles.json"));
    }
    out
}

pub fn user_language_dirs() -> Vec<PathBuf> {
    let mut out = vec![config_dir().join("Languages")];
    if let Some(cfg) = dirs::config_dir() {
        out.push(cfg.join("CatCursor").join("Languages"));
        out.push(cfg.join("Cat Cursor").join("Languages"));
    }
    out
}

pub fn save_custom_styles(styles: &[Style]) {
    let path = config_dir().join("styles.json");
    let vals: Vec<serde_json::Value> = styles
        .iter()
        .filter_map(|s| serde_json::from_str(&style_to_json(s)).ok())
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&vals) {
        let _ = fs::write(path, json);
    }
}

#[cfg(target_os = "linux")]
fn autostart_file_path() -> PathBuf {
    dirs::config_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("autostart")
        .join("cat-cursor.desktop")
}

#[cfg(target_os = "linux")]
pub fn is_autostart_enabled() -> bool {
    autostart_file_path().exists()
}

#[cfg(target_os = "linux")]
pub fn set_autostart_enabled(enabled: bool) {
    let path = autostart_file_path();
    if enabled {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let desktop = "[Desktop Entry]\n\
Type=Application\n\
Name=Cat Cursor\n\
Comment=Animated cat, fox, bunny, bear, dog, and superhero companion for your KDE Plasma cursor\n\
Exec=cat-cursor --background\n\
Icon=cat-cursor\n\
Terminal=false\n\
X-KDE-autostart-phase=2\n\
StartupNotify=false\n";
        let _ = fs::write(path, desktop);
    } else {
        let _ = fs::remove_file(path);
    }
}

#[cfg(target_os = "windows")]
pub fn is_autostart_enabled() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ,
    };
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "CatCursor\0".encode_utf16().collect();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let mut typ = 0u32;
        let mut cb = 0u32;
        let ok = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            std::ptr::null_mut(),
            &mut typ,
            std::ptr::null_mut(),
            &mut cb,
        ) == 0;
        RegCloseKey(hkey);
        ok
    }
}

#[cfg(target_os = "windows")]
pub fn set_autostart_enabled(enabled: bool) {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_WRITE, REG_SZ,
    };
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Run\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "CatCursor\0".encode_utf16().collect();
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey) != 0 {
            return;
        }
        if enabled {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\" --background\0", exe.display());
                let wide: Vec<u16> = cmd.encode_utf16().collect();
                let _ = RegSetValueExW(
                    hkey,
                    val_name.as_ptr(),
                    0,
                    REG_SZ,
                    wide.as_ptr() as *const u8,
                    (wide.len() * 2) as u32,
                );
            }
        } else {
            let _ = RegDeleteValueW(hkey, val_name.as_ptr());
        }
        RegCloseKey(hkey);
    }
}

#[cfg(target_os = "macos")]
fn launch_agent_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("Library")
        .join("LaunchAgents")
        .join("com.catcursor.studio.plist")
}

#[cfg(target_os = "macos")]
pub fn is_autostart_enabled() -> bool {
    launch_agent_path().exists()
}

#[cfg(target_os = "macos")]
pub fn set_autostart_enabled(enabled: bool) {
    let path = launch_agent_path();
    if enabled {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let exe = std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "/Applications/Cat Cursor.app/Contents/MacOS/cat-cursor".into());
        let plist = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key><string>com.catcursor.studio</string>\n\
  <key>ProgramArguments</key>\n\
  <array><string>{exe}</string><string>--background</string></array>\n\
  <key>RunAtLoad</key><true/>\n\
</dict>\n\
</plist>\n"
        );
        let _ = fs::write(path, plist);
    } else {
        let _ = fs::remove_file(path);
    }
}
