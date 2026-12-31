use gpui::{AssetSource, Result, SharedString};
use std::borrow::Cow;

/// Embedded crisp 1.8px-stroke SVG vector icons (zero emoji UI icons).
pub struct StudioAssets;

fn wrap_svg(body: &str) -> String {
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 24 24\" fill=\"none\" \
         stroke=\"currentColor\" stroke-width=\"1.8\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{body}</svg>"
    )
}

impl AssetSource for StudioAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        let body = match path {
            "icons/minimize.svg" => Some(r#"<line x1="5" y1="12" x2="19" y2="12"/>"#),
            "icons/maximize.svg" => Some(r#"<rect x="5" y="5" width="14" height="14" rx="2"/>"#),
            "icons/restore.svg" => Some(
                r#"<rect x="7" y="7" width="12" height="12" rx="1.8"/><path d="M5 15V6.8A1.8 1.8 0 0 1 6.8 5H15"/>"#,
            ),
            "icons/close.svg" => {
                Some(r#"<line x1="6" y1="6" x2="18" y2="18"/><line x1="18" y1="6" x2="6" y2="18"/>"#)
            }
            "icons/sun.svg" => Some(
                r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41"/>"#,
            ),
            "icons/moon.svg" => Some(r#"<path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/>"#),
            "icons/yarn.svg" => Some(
                r#"<circle cx="11" cy="12" r="7.5"/><path d="M5.5 8.5c3 1.5 8 1.5 11 0M5 13c3.5 1.5 8.5 1.5 12-.5M8 5.5c1 4.5 1 9 0 13M14.5 18.5c2 2 4.5 1 6-.5"/>"#,
            ),
            "icons/power.svg" => Some(r#"<path d="M12 3v8"/><path d="M18.36 6.64a9 9 0 1 1-12.73 0"/>"#),
            "icons/sparkle.svg" => Some(
                r#"<path d="M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9L12 3z"/><path d="M19 3v3M20.5 4.5h-3M5 17v3M6.5 18.5h-3"/>"#,
            ),
            "icons/bolt.svg" => Some(r#"<polygon points="13 2 3 14 12 14 11 22 21 10 12 10 13 2"/>"#),
            "icons/copy.svg" => Some(
                r#"<rect x="9" y="9" width="11" height="11" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/>"#,
            ),
            "icons/trash.svg" => Some(
                r#"<polyline points="3 6 5 6 21 6"/><path d="M19 6l-1 14a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2L5 6"/><path d="M10 11v6M14 11v6M9 6V4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v2"/>"#,
            ),
            "icons/palette.svg" => Some(
                r#"<circle cx="12" cy="12" r="9"/><circle cx="8.5" cy="10" r="1.1"/><circle cx="12" cy="7.5" r="1.1"/><circle cx="15.5" cy="10" r="1.1"/><path d="M14.5 15.5a2 2 0 0 1-2 2"/>"#,
            ),
            "icons/sliders.svg" => Some(
                r#"<line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/>"#,
            ),
            "icons/cursor.svg" => Some(r#"<path d="M4 3l7.2 17 2.6-6.2L20 11.2 4 3z"/>"#),
            "icons/volume.svg" => Some(
                r#"<polygon points="11 5 6 9 2 9 2 15 6 15 11 19 11 5"/><path d="M15.5 8.5a5 5 0 0 1 0 7M19 5a9.5 9.5 0 0 1 0 14"/>"#,
            ),
            "icons/window.svg" => Some(
                r#"<rect x="3" y="4" width="18" height="16" rx="2.5"/><line x1="3" y1="9" x2="21" y2="9"/><circle cx="6.5" cy="6.5" r="0.7"/><circle cx="9.5" cy="6.5" r="0.7"/>"#,
            ),
            "icons/globe.svg" => Some(
                r#"<circle cx="12" cy="12" r="9"/><line x1="3" y1="12" x2="21" y2="12"/><path d="M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>"#,
            ),
            "icons/image.svg" => Some(
                r#"<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="8.5" cy="9.5" r="1.5"/><polyline points="21 15 16 10 5 20"/>"#,
            ),
            "icons/dice.svg" => Some(
                r#"<rect x="3" y="3" width="18" height="18" rx="3"/><circle cx="8.5" cy="8.5" r="1.1"/><circle cx="15.5" cy="8.5" r="1.1"/><circle cx="12" cy="12" r="1.1"/><circle cx="8.5" cy="15.5" r="1.1"/><circle cx="15.5" cy="15.5" r="1.1"/>"#,
            ),
            "icons/check.svg" => Some(r#"<polyline points="20 6 9 17 4 12"/>"#),
            "icons/search.svg" => Some(
                r#"<circle cx="11" cy="11" r="7"/><line x1="21" y1="21" x2="16.65" y2="16.65"/>"#,
            ),
            "icons/edit.svg" => Some(
                r#"<path d="M12 20h9"/><path d="M16.5 3.5a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4Z"/>"#,
            ),
            "icons/x-circle.svg" => Some(
                r#"<circle cx="12" cy="12" r="9"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/>"#,
            ),
            "icons/smile.svg" => Some(
                r#"<circle cx="12" cy="12" r="9"/><path d="M8 14s1.5 2 4 2 4-2 4-2"/><line x1="9" y1="9" x2="9.01" y2="9"/><line x1="15" y1="9" x2="15.01" y2="9"/>"#,
            ),
            "icons/keyboard.svg" => Some(
                r#"<rect x="2" y="5" width="20" height="14" rx="2"/><line x1="6" y1="9" x2="6.01" y2="9"/><line x1="10" y1="9" x2="10.01" y2="9"/><line x1="14" y1="9" x2="14.01" y2="9"/><line x1="18" y1="9" x2="18.01" y2="9"/><line x1="7" y1="15" x2="17" y2="15"/>"#,
            ),
            "icons/chevron-down.svg" => Some(r#"<polyline points="6 9 12 15 18 9"/>"#),
            "icons/chevron-up.svg" => Some(r#"<polyline points="18 15 12 9 6 15"/>"#),
            "icons/chevron-left.svg" => Some(r#"<polyline points="15 18 9 12 15 6"/>"#),
            "icons/chevron-right.svg" => Some(r#"<polyline points="9 18 15 12 9 6"/>"#),
            "icons/panel-left.svg" => Some(
                r#"<rect x="3" y="4" width="18" height="16" rx="2.5"/><line x1="9" y1="4" x2="9" y2="20"/>"#,
            ),
            "icons/sp-cat.svg" => {
                Some(r#"<path d="M4.5 11 6.5 4.5 10.5 8h3l4-3.5 2 6.5a7.5 7.5 0 0 1-15 0Z"/>"#)
            }
            "icons/sp-fox.svg" => {
                Some(r#"<path d="M4 10.5 6 3.5 10.5 8h3L18 3.5l2 7-8 9.5-8-9.5Z"/>"#)
            }
            "icons/sp-bunny.svg" => Some(
                r#"<ellipse cx="9" cy="7" rx="2.2" ry="4.8"/><ellipse cx="15" cy="7" rx="2.2" ry="4.8"/><circle cx="12" cy="15.5" r="5.2"/>"#,
            ),
            "icons/sp-bear.svg" => Some(
                r#"<circle cx="6.5" cy="7.5" r="2.6"/><circle cx="17.5" cy="7.5" r="2.6"/><circle cx="12" cy="13.8" r="6.2"/>"#,
            ),
            "icons/sp-dog.svg" => Some(
                r#"<path d="M6.5 9c-2.6.6-3.6 3.8-2.6 6.2M17.5 9c2.6.6 3.6 3.8 2.6 6.2"/><circle cx="12" cy="13.2" r="5.8"/>"#,
            ),
            "icons/sp-raccoon.svg" => Some(
                r#"<path d="M5 10 6.5 5l3.5 2.5h4L17.5 5 19 10a7 7 0 0 1-14 0Z"/><path d="M7.5 11.5h3M13.5 11.5h3"/>"#,
            ),
            "icons/sp-rock.svg" => Some(
                r#"<path d="M5 16.5 6.5 9.5 11 6.5 17 8.5 19.5 15.5 15 18H8.5L5 16.5Z"/>"#,
            ),
            "icons/sp-rat.svg" => Some(
                r#"<circle cx="7.5" cy="7.5" r="3"/><circle cx="16.5" cy="7.5" r="3"/><path d="M7 12c0 3.2 2.2 6.5 5 7.5 2.8-1 5-4.3 5-7.5"/>"#,
            ),
            "icons/download.svg" => Some(
                r#"<path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/>"#,
            ),
            _ => None,
        };
        Ok(body.map(|b| Cow::Owned(wrap_svg(b).into_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
