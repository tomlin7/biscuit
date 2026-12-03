//! Morsel theme tokens and shared GPUI styling helpers.
//!
//! Mirrors the 4 built-in themes from Morsel (`dark`, `light`, `gruvbox`, `catppuccin`)
//! and provides island-chrome layout helpers.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui::{div, font, prelude::*, px, rgba, svg, Div, Font, FontFallbacks, Hsla, SharedString};

pub fn mono_font() -> Font {
    let mut f = font("Cascadia Code");
    f.fallbacks = Some(FontFallbacks::from_fonts(vec![
        "Cascadia Mono".into(),
        "JetBrains Mono".into(),
        "Consolas".into(),
        "Menlo".into(),
        "monospace".into(),
    ]));
    f
}
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeKind {
    Dark = 0,
    Light = 1,
    Gruvbox = 2,
    Catppuccin = 3,
}

impl ThemeKind {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Light,
            2 => Self::Gruvbox,
            3 => Self::Catppuccin,
            _ => Self::Dark,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Gruvbox,
            Self::Gruvbox => Self::Catppuccin,
            Self::Catppuccin => Self::Dark,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Gruvbox => "Gruvbox",
            Self::Catppuccin => "Catppuccin",
        }
    }

    pub const ALL: [ThemeKind; 4] = [
        ThemeKind::Dark,
        ThemeKind::Light,
        ThemeKind::Gruvbox,
        ThemeKind::Catppuccin,
    ];
}

#[derive(Clone, Copy)]
#[allow(dead_code)]
pub struct ThemePalette {
    pub bg_root: u32,
    pub bg_island: u32,
    pub bg_island_elevated: u32,
    pub bg_hover: u32,
    pub bg_active: u32,
    pub bg_input: u32,
    pub bg_tab: u32,
    pub bg_tab_active: u32,
    pub border: u32,
    pub border_subtle: u32,
    pub fg: u32,
    pub fg_muted: u32,
    pub fg_dim: u32,
    pub fg_inverse: u32,
    pub accent: u32,
    pub accent_soft: u32,
    pub danger_bg: u32,
    pub danger_fg: u32,
    pub warn_fg: u32,
    pub success_fg: u32,
    pub selection: u32,
    pub syn_keyword: u32,
    pub syn_string: u32,
    pub syn_comment: u32,
    pub syn_number: u32,
    pub syn_type: u32,
    pub syn_function: u32,
}

pub const DARK_PALETTE: ThemePalette = ThemePalette {
    bg_root: 0x000000ff,
    bg_island: 0x141414ff,
    bg_island_elevated: 0x1a1a1aff,
    bg_hover: 0x1e1e1eff,
    bg_active: 0x252525ff,
    bg_input: 0x1a1a1aff,
    bg_tab: 0x1a1a1aff,
    bg_tab_active: 0x1c1c1cff,
    border: 0x2a2a2aff,
    border_subtle: 0x1f1f1fff,
    fg: 0xe8e8e8ff,
    fg_muted: 0x8a8a8aff,
    fg_dim: 0x5c5c5cff,
    fg_inverse: 0xffffffff,
    accent: 0x3b82f6ff,
    accent_soft: 0x3b82f626,
    danger_bg: 0x3a1515ff,
    danger_fg: 0xf0b4b4ff,
    warn_fg: 0xfbbf24ff,
    success_fg: 0x4ade80ff,
    selection: 0x3b82f640,
    syn_keyword: 0xc084fcff,
    syn_string: 0x86efacff,
    syn_comment: 0x6b7280ff,
    syn_number: 0xfbbf24ff,
    syn_type: 0x60a5faff,
    syn_function: 0x93c5fdff,
};

pub const LIGHT_PALETTE: ThemePalette = ThemePalette {
    bg_root: 0xe4e4e4ff,
    bg_island: 0xffffffff,
    bg_island_elevated: 0xf5f5f5ff,
    bg_hover: 0xf0f0f0ff,
    bg_active: 0xe8e8e8ff,
    bg_input: 0xf5f5f5ff,
    bg_tab: 0xf5f5f5ff,
    bg_tab_active: 0xffffffff,
    border: 0xd4d4d4ff,
    border_subtle: 0xe4e4e4ff,
    fg: 0x1a1a1aff,
    fg_muted: 0x6b6b6bff,
    fg_dim: 0x9a9a9aff,
    fg_inverse: 0x000000ff,
    accent: 0x2563ebff,
    accent_soft: 0x2563eb1f,
    danger_bg: 0xfde8e8ff,
    danger_fg: 0x9b1c1cff,
    warn_fg: 0xd97706ff,
    success_fg: 0x16a34aff,
    selection: 0x2563eb2e,
    syn_keyword: 0x7c3aedff,
    syn_string: 0x15803dff,
    syn_comment: 0x9ca3afff,
    syn_number: 0xb45309ff,
    syn_type: 0x1d4ed8ff,
    syn_function: 0x0369a1ff,
};

pub const GRUVBOX_PALETTE: ThemePalette = ThemePalette {
    bg_root: 0x1d2021ff,
    bg_island: 0x282828ff,
    bg_island_elevated: 0x3c3836ff,
    bg_hover: 0x3c3836ff,
    bg_active: 0x504945ff,
    bg_input: 0x3c3836ff,
    bg_tab: 0x32302fff,
    bg_tab_active: 0x3c3836ff,
    border: 0x504945ff,
    border_subtle: 0x3c3836ff,
    fg: 0xebdbb2ff,
    fg_muted: 0xa89984ff,
    fg_dim: 0x928374ff,
    fg_inverse: 0x1d2021ff,
    accent: 0xfe8019ff,
    accent_soft: 0xfe80192e,
    danger_bg: 0x3c1f1eff,
    danger_fg: 0xfb4934ff,
    warn_fg: 0xfabd2fff,
    success_fg: 0xb8bb26ff,
    selection: 0xfe801940,
    syn_keyword: 0xfb4934ff,
    syn_string: 0xb8bb26ff,
    syn_comment: 0x928374ff,
    syn_number: 0xd3869bff,
    syn_type: 0xfabd2fff,
    syn_function: 0x8ec07cff,
};

pub const CATPPUCCIN_PALETTE: ThemePalette = ThemePalette {
    bg_root: 0x11111bff,
    bg_island: 0x1e1e2eff,
    bg_island_elevated: 0x313244ff,
    bg_hover: 0x313244ff,
    bg_active: 0x45475aff,
    bg_input: 0x313244ff,
    bg_tab: 0x181825ff,
    bg_tab_active: 0x313244ff,
    border: 0x45475aff,
    border_subtle: 0x313244ff,
    fg: 0xcdd6f4ff,
    fg_muted: 0xa6adc8ff,
    fg_dim: 0x6c7086ff,
    fg_inverse: 0x11111bff,
    accent: 0xcba6f7ff,
    accent_soft: 0xcba6f72e,
    danger_bg: 0x3b1c28ff,
    danger_fg: 0xf38ba8ff,
    warn_fg: 0xf9e2afff,
    success_fg: 0xa6e3a1ff,
    selection: 0xcba6f740,
    syn_keyword: 0xcba6f7ff,
    syn_string: 0xa6e3a1ff,
    syn_comment: 0x6c7086ff,
    syn_number: 0xfab387ff,
    syn_type: 0x89b4faff,
    syn_function: 0x89dcebff,
};

static ACTIVE_THEME: AtomicU8 = AtomicU8::new(0);

pub fn set_theme(kind: ThemeKind) {
    ACTIVE_THEME.store(kind as u8, Ordering::Relaxed);
}

pub fn current_theme() -> ThemeKind {
    ThemeKind::from_u8(ACTIVE_THEME.load(Ordering::Relaxed))
}

pub fn theme() -> &'static ThemePalette {
    match current_theme() {
        ThemeKind::Dark => &DARK_PALETTE,
        ThemeKind::Light => &LIGHT_PALETTE,
        ThemeKind::Gruvbox => &GRUVBOX_PALETTE,
        ThemeKind::Catppuccin => &CATPPUCCIN_PALETTE,
    }
}

/// Compatibility shim for `text_input.rs`.
#[allow(dead_code)]
pub struct CompatColors {
    pub text: u32,
    pub text_dim: u32,
    pub text_faint: u32,
    pub selection: u32,
    pub accent: u32,
}

pub fn colors() -> CompatColors {
    let t = theme();
    CompatColors {
        text: t.fg,
        text_dim: t.fg_muted,
        text_faint: t.fg_dim,
        selection: t.selection,
        accent: t.accent,
    }
}

pub const ISLAND_RADIUS: f32 = 12.0;
pub const CONTROL_RADIUS: f32 = 8.0;
pub const SHELL_GAP: f32 = 10.0;
pub const TITLEBAR_HEIGHT: f32 = 42.0;
pub const STATUSBAR_HEIGHT: f32 = 28.0;

pub fn icon(name: &str, size: f32, color: Hsla) -> impl IntoElement {
    let path: SharedString = format!("icons/{name}.svg").into();
    svg()
        .path(path)
        .size(px(size))
        .text_color(color)
        .flex_shrink_0()
}

pub fn icon_button(
    id: impl Into<gpui::ElementId>,
    icon_name: &str,
    active: bool,
    size: f32,
) -> gpui::Stateful<Div> {
    let t = theme();
    let fg = if active { rgba(t.accent) } else { rgba(t.fg_muted) };
    let bg = if active { rgba(t.accent_soft) } else { rgba(0x00000000) };
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .size(px(28.0))
        .rounded(px(CONTROL_RADIUS))
        .bg(bg)
        .cursor_pointer()
        .hover(move |s| s.bg(rgba(t.bg_hover)))
        .child(icon(icon_name, size, fg.into()))
}

pub fn island() -> Div {
    let t = theme();
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .min_h_0()
        .overflow_hidden()
        .bg(rgba(t.bg_island))
        .border_1()
        .border_color(rgba(t.border_subtle))
        .rounded(px(ISLAND_RADIUS))
}
