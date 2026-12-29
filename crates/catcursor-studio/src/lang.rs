use crate::config::user_language_dirs;
use std::collections::HashMap;
use std::fs;

struct Pack {
    name: String,
    texts: HashMap<String, String>,
}

pub struct Lang {
    packs: HashMap<String, Pack>,
    current: String,
}

impl Lang {
    pub fn new(pref: &str) -> Self {
        let mut packs = HashMap::new();
        let raw_packs: [(&str, &str); 5] = [
            ("en", include_str!("../../../assets/Languages/en.json")),
            ("es", include_str!("../../../assets/Languages/es.json")),
            ("fr", include_str!("../../../assets/Languages/fr.json")),
            ("ja", include_str!("../../../assets/Languages/ja.json")),
            ("zh-Hans", include_str!("../../../assets/Languages/zh-Hans.json")),
        ];
        for (id, src) in raw_packs {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(src) {
                let name = val
                    .get("language")
                    .and_then(|v| v.as_str())
                    .unwrap_or(id)
                    .to_string();
                let mut texts = HashMap::new();
                if let Some(map) = val.get("texts").and_then(|v| v.as_object()) {
                    for (k, v) in map {
                        if let Some(s) = v.as_str() {
                            texts.insert(k.clone(), s.to_string());
                        }
                    }
                }
                packs.insert(id.to_string(), Pack { name, texts });
            }
        }

        // Load user/community JSON language packs (compatible with brocketdesign/cat-cursor Languages/*.json)
        for dir in user_language_dirs() {
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                let Ok(src) = fs::read_to_string(&path) else {
                    continue;
                };
                if let Ok(val) = serde_json::from_str::<serde_json::Value>(&src) {
                    let code = val
                        .get("code")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| path.file_stem().map(|s| s.to_string_lossy().to_string()))
                        .unwrap_or_default();
                    if code.is_empty() {
                        continue;
                    }
                    let name = val
                        .get("language")
                        .and_then(|v| v.as_str())
                        .unwrap_or(&code)
                        .to_string();
                    let mut texts = HashMap::new();
                    if let Some(map) = val.get("texts").and_then(|v| v.as_object()) {
                        for (k, v) in map {
                            if let Some(s) = v.as_str() {
                                texts.insert(k.clone(), s.to_string());
                            }
                        }
                    }
                    if !texts.is_empty() {
                        packs.insert(code, Pack { name, texts });
                    }
                }
            }
        }
        let mut lang = Self {
            packs,
            current: "en".to_string(),
        };
        lang.set_language(pref);
        lang
    }

    fn detect_system() -> String {
        let loc = std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LC_MESSAGES"))
            .or_else(|_| std::env::var("LANG"))
            .unwrap_or_default();
        if loc.starts_with("es") {
            "es".into()
        } else if loc.starts_with("fr") {
            "fr".into()
        } else if loc.starts_with("ja") {
            "ja".into()
        } else if loc.starts_with("zh_CN") || loc.starts_with("zh_SG") {
            "zh-Hans".into()
        } else {
            "en".into()
        }
    }

    pub fn set_language(&mut self, pref: &str) {
        if pref.is_empty() {
            self.current = Self::detect_system();
        } else if self.packs.contains_key(pref) {
            self.current = pref.to_string();
        } else {
            self.current = "en".to_string();
        }
    }

    pub fn available_ids() -> &'static [&'static str] {
        &["", "en", "es", "fr", "ja", "zh-Hans"]
    }

    pub fn display_name(&self, id: &str) -> String {
        if id.is_empty() {
            return self.tr("language.auto", "Auto");
        }
        self.packs
            .get(id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| id.to_string())
    }

    pub fn tr(&self, key: &str, fallback: &str) -> String {
        if let Some(s) = self.packs.get(&self.current).and_then(|p| p.texts.get(key)) {
            return s.clone();
        }
        if let Some(s) = self.packs.get("en").and_then(|p| p.texts.get(key)) {
            return s.clone();
        }
        fallback.to_string()
    }

    /// Small helper for Studio-only UI strings not present in upstream JSON packs.
    pub fn ui(&self, en: &str, es: &str, fr: &str, ja: &str, zh: &str) -> String {
        match self.current.as_str() {
            "es" => es,
            "fr" => fr,
            "ja" => ja,
            "zh-Hans" => zh,
            _ => en,
        }
        .to_string()
    }

    pub fn style_title(&self, id: &str, raw_name: &str) -> String {
        let key = format!("style.{id}");
        let t = self.tr(&key, "");
        if t.is_empty() {
            raw_name.to_string()
        } else {
            t
        }
    }

    pub fn says_word(&self, raw_word: &str) -> String {
        let key = match raw_word {
            "MEOW!" => Some("word.meow"),
            "YIP!" => Some("word.yip"),
            "SQUEAK!" => Some("word.squeak"),
            "ROAR!" => Some("word.roar"),
            "WOOF!" => Some("word.woof"),
            "HEY!" => Some("word.hey"),
            "RIBBIT!" => Some("word.ribbit"),
            "ZAP!" => Some("word.zap"),
            "FWOOSH!" => Some("word.fwoosh"),
            "BRRR!" => Some("word.brrr"),
            "BOOM!" => Some("word.boom"),
            "POOF!" => Some("word.poof"),
            "TA-DA!" => Some("word.tada"),
            _ => None,
        };
        if let Some(k) = key {
            self.tr(k, raw_word)
        } else {
            raw_word.to_string()
        }
    }
}
