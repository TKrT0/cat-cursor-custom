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
            // Actions (6)
            "icons/act_walk.svg" => Some(
                r#"<circle cx="13" cy="4.5" r="2" fill="currentColor" fill-opacity="0.18"/><path d="M10 10.5l2.5-2 2.5 2.5 3.5.5"/><path d="M12.5 8.5l-1.2 5.5 3.2 2.5 1 4.5"/><path d="M11.3 14L8.5 21"/><path d="M9.8 10.6L7.5 13.5"/>"#,
            ),
            "icons/act_run.svg" => Some(
                r#"<circle cx="15.5" cy="4.5" r="2" fill="currentColor" fill-opacity="0.18"/><path d="M4 11h3.5M2.5 15H5"/><path d="M9.5 10l4-2 2.5 3 3.5-1"/><path d="M13.5 8l-2.2 5 3.5 2.5L13 21"/><path d="M11.3 13l-3.8 1.5-2.5 4"/>"#,
            ),
            "icons/act_sit.svg" => Some(
                r#"<path d="M8.5 4.2l1.2 3.3h4.6l1.2-3.3 1.4 4.3a5 5 0 0 1-1.3 4.8L16.5 20a1 1 0 0 1-1 1h-7a1 1 0 0 1-1-1l.9-6.7a5 5 0 0 1-1.3-4.8z" fill="currentColor" fill-opacity="0.16"/><circle cx="10.2" cy="9.2" r="0.9" fill="currentColor"/><circle cx="13.8" cy="9.2" r="0.9" fill="currentColor"/><path d="M17 17.5c2 0 3.5-1.2 3.5-3.2"/>"#,
            ),
            "icons/act_sleep.svg" => Some(
                r#"<path d="M19.5 14.5A7.5 7.5 0 1 1 9.5 4.5a5.8 5.8 0 0 0 10 10z" fill="currentColor" fill-opacity="0.16"/><path d="M15.2 4h3.8l-3.8 4h3.8"/><path d="M19.5 9.2h2.2l-2.2 2.3h2.2"/>"#,
            ),
            "icons/act_talk.svg" => Some(
                r#"<path d="M4 5.5A1.5 1.5 0 0 1 5.5 4h13A1.5 1.5 0 0 1 20 5.5v9a1.5 1.5 0 0 1-1.5 1.5H10l-4.5 4v-4h0A1.5 1.5 0 0 1 4 14.5z" fill="currentColor" fill-opacity="0.14"/><circle cx="8.5" cy="10" r="1" fill="currentColor"/><circle cx="12" cy="10" r="1" fill="currentColor"/><circle cx="15.5" cy="10" r="1" fill="currentColor"/>"#,
            ),
            "icons/act_play.svg" => Some(
                r#"<circle cx="11" cy="12" r="7.5" fill="currentColor" fill-opacity="0.14"/><path d="M5.2 9c3.2 1.8 8.2 1.8 11.6 0"/><path d="M4.8 13.5c3.8 1.8 8.6 1.2 12.6-.8"/><path d="M8.5 5c1.5 4.5 1.5 9.5 0 14"/><path d="M14.5 18.2c2.2 2.2 4.8 1.6 6.5-.2"/>"#,
            ),
            // Accessories (5) — detailed multi-part vector art
            "icons/acc_none.svg" => Some(
                r#"<circle cx="12" cy="12" r="8" fill="currentColor" fill-opacity="0.06"/><line x1="6.4" y1="6.4" x2="17.6" y2="17.6"/>"#,
            ),
            "icons/acc_collar.svg" => Some(
                r#"<path d="M4.5 8.8C4.5 6.8 7.9 5.5 12 5.5s7.5 1.3 7.5 3.3c0 2-3.4 3.7-7.5 3.7s-7.5-1.7-7.5-3.7z" fill="currentColor" fill-opacity="0.16"/><path d="M5.2 10.6c1.6 1.4 4.1 2.2 6.8 2.2s5.2-.8 6.8-2.2"/><circle cx="12" cy="16.8" r="3.4" fill="currentColor" fill-opacity="0.22"/><line x1="12" y1="12.6" x2="12" y2="13.4"/><circle cx="12" cy="17.2" r="1" fill="currentColor"/><path d="M9.8 18.6c.7.4 1.4.6 2.2.6s1.5-.2 2.2-.6"/>"#,
            ),
            "icons/acc_bow.svg" => Some(
                r#"<path d="M10.2 10.8L3.8 6.2a1.2 1.2 0 0 0-1.8 1v7.6a1.2 1.2 0 0 0 1.8 1l6.4-4.6" fill="currentColor" fill-opacity="0.2"/><path d="M13.8 10.8l6.4-4.6a1.2 1.2 0 0 1 1.8 1v7.6a1.2 1.2 0 0 1-1.8 1l-6.4-4.6" fill="currentColor" fill-opacity="0.2"/><path d="M10.6 13.8L8.2 19.5l2.8-1 1 2"/><path d="M13.4 13.8l2.4 5.7-2.8-1-1 2"/><rect x="9.6" y="8.8" width="4.8" height="4.8" rx="1.6" fill="currentColor" fill-opacity="0.3"/>"#,
            ),
            "icons/acc_santa.svg" => Some(
                r#"<path d="M4.2 15.8C5.4 9.5 10.2 5.2 15.6 5.2c1.6 0 2.9 1.3 3.4 3.6l.8 2.4-2.8 1.6-2-2.2c-1.8 0-3.2 2-3.8 5.2z" fill="currentColor" fill-opacity="0.18"/><rect x="2.5" y="15.5" width="14.5" height="4.2" rx="2.1" fill="currentColor" fill-opacity="0.1"/><circle cx="19.5" cy="13.5" r="2.3" fill="currentColor" fill-opacity="0.25"/>"#,
            ),
            "icons/acc_cape.svg" => Some(
                r#"<path d="M7.5 4.8h9l4.2 14.8c-2.6-1-4.8-.6-6.2.4-1.5-1.1-3.5-1.1-5 0-1.4-1-3.6-1.4-6.2-.4L7.5 4.8z" fill="currentColor" fill-opacity="0.18"/><path d="M8.8 5.2a3.2 3.2 0 0 0 6.4 0"/><circle cx="12" cy="8.2" r="1.2" fill="currentColor"/><path d="M10.2 12l-1.4 6M13.8 12l1.4 6"/>"#,
            ),
            // Super Powers (7) — detailed layered symbols
            "icons/pow_none.svg" => Some(
                r#"<circle cx="12" cy="12" r="8" fill="currentColor" fill-opacity="0.06"/><line x1="6.4" y1="6.4" x2="17.6" y2="17.6"/>"#,
            ),
            "icons/pow_lightning.svg" => Some(
                r#"<polygon points="13.2 2.2 4 13.4 11.4 13.4 10.4 21.8 20 10.4 12.6 10.4 13.2 2.2" fill="currentColor" fill-opacity="0.22"/><path d="M5 4.5l1.5 1.5M18.5 18l1.5 1.5M19 4.5L17.5 6"/>"#,
            ),
            "icons/pow_fire.svg" => Some(
                r#"<path d="M12.2 2.2c2.2 3.2 6.8 6.4 6.8 11.5a7 7 0 1 1-14 0c0-2.6 1.2-4.6 2.8-6.4-.1 1.9 1.1 3.1 2.4 3.1.4-2.8-.2-5.4 2-8.2z" fill="currentColor" fill-opacity="0.2"/><path d="M12.2 11.8c1.2 1.4 2.8 2.6 2.8 4.6a2.9 2.9 0 1 1-5.8 0c0-1.6 1.4-3.1 3-4.6z" fill="currentColor" fill-opacity="0.26"/>"#,
            ),
            "icons/pow_ice.svg" => Some(
                r#"<line x1="12" y1="2.2" x2="12" y2="21.8"/><line x1="3.5" y1="7.1" x2="20.5" y2="16.9"/><line x1="20.5" y1="7.1" x2="3.5" y2="16.9"/><path d="M9.6 4.6L12 7l2.4-2.4M9.6 19.4L12 17l2.4 2.4"/><path d="M4.6 10.6L7.8 9.6 6.8 6.4M19.4 13.4l-3.2 1 1 3.2"/><path d="M17.2 6.4l-1 3.2 3.2 1M6.8 17.6l1-3.2-3.2-1"/><circle cx="12" cy="12" r="2" fill="currentColor" fill-opacity="0.25"/>"#,
            ),
            "icons/pow_quake.svg" => Some(
                r#"<circle cx="12" cy="12" r="8.5" stroke-opacity="0.32" stroke-dasharray="2.5 2.5"/><polyline points="2.5 13 6 13 8.2 7.2 11.4 17.8 14.5 9.2 16.8 13.8 19 11.8 21.5 13"/>"#,
            ),
            "icons/pow_shadow.svg" => Some(
                r#"<path d="M20.2 14.2A8.4 8.4 0 1 1 9.8 3.8a6.5 6.5 0 0 0 10.4 10.4z" fill="currentColor" fill-opacity="0.24"/><path d="M16 5.2l1.1 2.2 2.2 1.1-2.2 1.1L16 11.8l-1.1-2.2-2.2-1.1 2.2-1.1z" fill="currentColor" fill-opacity="0.22"/>"#,
            ),
            "icons/pow_stars.svg" => Some(
                r#"<path d="M11.5 2.5L13.8 8.7 20 11l-6.2 2.3-2.3 6.2-2.3-6.2L3 11l6.2-2.3z" fill="currentColor" fill-opacity="0.22"/><path d="M18.8 3.2v3.6M17 5h3.6M6 17.5v3M4.5 19h3"/>"#,
            ),
            // Pointer modes (3)
            "icons/ptr_smart.svg" => Some(
                r#"<path d="M4 3l6.8 16.8 2.4-6 6.2-2.4L4 3z" fill="currentColor" fill-opacity="0.18"/><path d="M18.2 15.2l1 2.1 2.1 1-2.1 1-1 2.1-1-2.1-2.1-1 2.1-1z" fill="currentColor" fill-opacity="0.25"/>"#,
            ),
            "icons/ptr_always.svg" => Some(
                r#"<path d="M2.5 12s3.8-6.2 9.5-6.2 9.5 6.2 9.5 6.2-3.8 6.2-9.5 6.2S2.5 12 2.5 12z" fill="currentColor" fill-opacity="0.12"/><circle cx="12" cy="12" r="2.8"/><line x1="4" y1="4" x2="20" y2="20"/>"#,
            ),
            "icons/ptr_keep.svg" => Some(
                r#"<path d="M5 3.2L18.8 11.4l-6.2 1.8-2.4 6.6L5 3.2z" fill="currentColor" fill-opacity="0.22"/><line x1="12.6" y1="13.2" x2="17.8" y2="18.4"/>"#,
            ),
            // Idle toys (6)
            "icons/toy_none.svg" => Some(
                r#"<circle cx="12" cy="12" r="8" fill="currentColor" fill-opacity="0.06"/><line x1="6.4" y1="6.4" x2="17.6" y2="17.6"/>"#,
            ),
            "icons/toy_any.svg" => Some(
                r#"<rect x="4" y="4" width="16" height="16" rx="3.2" fill="currentColor" fill-opacity="0.14"/><circle cx="8.5" cy="8.5" r="1.2" fill="currentColor"/><circle cx="15.5" cy="8.5" r="1.2" fill="currentColor"/><circle cx="12" cy="12" r="1.2" fill="currentColor"/><circle cx="8.5" cy="15.5" r="1.2" fill="currentColor"/><circle cx="15.5" cy="15.5" r="1.2" fill="currentColor"/>"#,
            ),
            "icons/toy_yarn.svg" => Some(
                r#"<circle cx="10.8" cy="12" r="7.5" fill="currentColor" fill-opacity="0.16"/><path d="M5.2 8.8c3.2 1.6 8 1.6 11.2 0"/><path d="M4.5 13.2c3.8 1.6 8.4 1.2 12.2-.6"/><path d="M8 5c1.2 4.5 1.2 9.5 0 14"/><path d="M12.5 5.4c1 3.4 1 7.2.2 11"/><path d="M15.6 17.8c2.2 2.2 4.8 1.4 6.2-.8"/>"#,
            ),
            "icons/toy_mouse.svg" => Some(
                r#"<ellipse cx="10.2" cy="13.8" rx="6.2" ry="4.4" fill="currentColor" fill-opacity="0.18"/><circle cx="13.6" cy="9" r="2.5" fill="currentColor" fill-opacity="0.22"/><circle cx="8.2" cy="13.2" r="0.8" fill="currentColor"/><path d="M4.2 14.2L2.2 13.5M4.2 15.2l-2 .6"/><path d="M16.4 14.2c2.2-.2 3.8 1 3.8 2.8 0 1.6-1.2 2.5-2.6 2.5"/>"#,
            ),
            "icons/toy_feather.svg" => Some(
                r#"<path d="M20.2 3.8c-5.4.6-10.2 4.8-13.2 11.2l-2 4.2 4.2-2c6.4-3 10.6-7.8 11-13.4z" fill="currentColor" fill-opacity="0.18"/><path d="M4.2 19.8L16.5 7.5"/><path d="M9.5 12.2l1.2-3.5M12.2 15l3.5-1.2M13.6 8.8l2.2 2.2"/>"#,
            ),
            "icons/toy_fish.svg" => Some(
                r#"<path d="M3 12c2.8-4.8 7.8-6.2 12.6-2.4l4.8-3.6v12l-4.8-3.6C10.8 18.2 5.8 16.8 3 12z" fill="currentColor" fill-opacity="0.18"/><path d="M10.2 7.5l2.2-2.8 2.2 3.2"/><path d="M10.6 8.6a6 6 0 0 0 0 6.8"/><circle cx="7.4" cy="11.2" r="1" fill="currentColor"/>"#,
            ),
            _ => None,
        };
        Ok(body.map(|b| Cow::Owned(wrap_svg(b).into_bytes())))
    }

    fn list(&self, _path: &str) -> Result<Vec<SharedString>> {
        Ok(vec![])
    }
}
