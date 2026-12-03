//! Embedded Tabler & Morsel SVG icons compiled into the binary.

use std::borrow::Cow;

use gpui::{AssetSource, SharedString};

pub struct Assets;

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        &[$((
            concat!("icons/", $name, ".svg"),
            include_bytes!(concat!("../assets/icons/", $name, ".svg")),
        )),*]
    };
}

const ICONS: &[(&str, &[u8])] = icons![
    "activity",
    "adjustments-horizontal",
    "alert-triangle",
    "arrow-clockwise",
    "arrow-left",
    "arrow-right",
    "arrow-up",
    "bell",
    "blocks",
    "book",
    "bookmark",
    "brand-rust",
    "check",
    "chevron-down",
    "chevron-left",
    "chevron-right",
    "clipboard",
    "code",
    "copy",
    "dots",
    "eye-off",
    "file-diff",
    "folder",
    "folder-open",
    "git-branch",
    "history",
    "layout-columns",
    "layout-sidebar-left-collapse",
    "layout-sidebar-left-expand",
    "list",
    "list-filter",
    "loader",
    "minus",
    "moon",
    "palette",
    "panel-left",
    "panel-right",
    "pencil",
    "pin",
    "player-pause",
    "player-play",
    "plus",
    "puzzle",
    "refresh",
    "rotate-ccw",
    "search",
    "settings",
    "sparkle",
    "star",
    "terminal",
    "trash",
    "window-close",
    "window-maximize",
    "window-minimize",
    "window-restore",
    "wrench",
    "x",
    "zap",
];

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(ICONS
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, bytes)| Cow::Borrowed(*bytes)))
    }

    fn list(&self, path: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(ICONS
            .iter()
            .filter(|(name, _)| name.starts_with(path))
            .map(|(name, _)| SharedString::from(*name))
            .collect())
    }
}
