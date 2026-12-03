//! Dedicated Settings window — all configuration options live here, keeping the main window minimal.

use gpui::{
    div, prelude::*, px, rgba, size, AnyElement, App, Bounds, Context, Entity, SharedString,
    Subscription, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowControlArea, WindowOptions,
};

use crate::state::{global_settings, GlobalSettings, SettingsCategory};
use crate::style::{icon, icon_button, theme, ThemeKind, CONTROL_RADIUS};
use crate::text_input::{Changed as InputChanged, TextInput};

pub struct SettingsWindow {
    active_tab: SettingsCategory,
    ai_key_input: Entity<TextInput>,
    ai_url_input: Entity<TextInput>,
    _subs: Vec<Subscription>,
}

impl SettingsWindow {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let s = global_settings(cx);
        let ai_key_input = cx.new(|cx| {
            let mut ti = TextInput::new("sk-...", cx).masked();
            ti.set_text(&s.ai_api_key, false, cx);
            ti
        });
        let ai_url_input = cx.new(|cx| {
            let mut ti = TextInput::new("https://api.openai.com/v1", cx);
            ti.set_text(&s.ai_base_url, false, cx);
            ti
        });

        let mut subs = Vec::new();
        subs.push(cx.subscribe(&ai_key_input, |_, input, _: &InputChanged, cx| {
            let val = input.read(cx).text().to_string();
            let store = cx.global::<GlobalSettings>().0.clone();
            store.update(cx, |st, cx| {
                st.update(|s| s.ai_api_key = val);
                cx.notify();
            });
        }));
        subs.push(cx.subscribe(&ai_url_input, |_, input, _: &InputChanged, cx| {
            let val = input.read(cx).text().to_string();
            let store = cx.global::<GlobalSettings>().0.clone();
            store.update(cx, |st, cx| {
                st.update(|s| s.ai_base_url = val);
                cx.notify();
            });
        }));

        let store = cx.global::<GlobalSettings>().0.clone();
        subs.push(cx.observe(&store, |_, _, cx| cx.notify()));

        Self {
            active_tab: SettingsCategory::Appearance,
            ai_key_input,
            ai_url_input,
            _subs: subs,
        }
    }

    fn toggle_row(
        &self,
        label: &'static str,
        value: bool,
        cx: &mut Context<Self>,
        f: fn(&mut crate::state::AppSettings),
    ) -> AnyElement {
        let t = theme();
        div()
            .id(SharedString::from(format!("sw-tog-{label}")))
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .px(px(12.0))
            .py(px(10.0))
            .rounded(px(CONTROL_RADIUS))
            .bg(rgba(t.bg_island))
            .border_1()
            .border_color(rgba(t.border_subtle))
            .cursor_pointer()
            .hover(|s| s.bg(rgba(t.bg_hover)))
            .on_click(cx.listener(move |_, _, _, cx| {
                let store = cx.global::<GlobalSettings>().0.clone();
                store.update(cx, |st, cx| {
                    st.update(f);
                    cx.notify();
                });
            }))
            .child(div().text_size(px(13.0)).text_color(rgba(t.fg)).child(label))
            .child(
                div()
                    .px(px(10.0))
                    .py(px(3.0))
                    .rounded(px(999.0))
                    .bg(if value { rgba(t.accent) } else { rgba(t.bg_active) })
                    .text_size(px(11.5))
                    .text_color(if value { rgba(t.fg_inverse) } else { rgba(t.fg_muted) })
                    .child(if value { "On" } else { "Off" }),
            )
            .into_any_element()
    }
}

impl Render for SettingsWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let s = global_settings(cx);

        let nav_btn = |id: &'static str,
                       icon_name: &'static str,
                       label: &'static str,
                       cat: SettingsCategory,
                       cx: &mut Context<Self>| {
            let active = self.active_tab == cat;
            div()
                .id(id)
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(7.0))
                .rounded(px(CONTROL_RADIUS))
                .bg(if active { rgba(t.bg_active) } else { rgba(0x00000000) })
                .text_size(px(12.5))
                .text_color(if active { rgba(t.fg) } else { rgba(t.fg_muted) })
                .cursor_pointer()
                .hover(|st| st.bg(rgba(t.bg_hover)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.active_tab = cat;
                    cx.notify();
                }))
                .child(icon(
                    icon_name,
                    14.0,
                    if active { rgba(t.accent).into() } else { rgba(t.fg_muted).into() },
                ))
                .child(label)
        };

        let content: AnyElement = match self.active_tab {
            SettingsCategory::Appearance => div()
                .flex()
                .flex_col()
                .gap(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.0))
                        .child(div().text_size(px(12.0)).text_color(rgba(t.fg_muted)).child("Theme"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .flex_wrap()
                                .gap(px(8.0))
                                .children(ThemeKind::ALL.into_iter().map(|kind| {
                                    let active = s.theme == kind;
                                    div()
                                        .id(SharedString::from(format!("sw-thm-{}", kind.label())))
                                        .px(px(14.0))
                                        .py(px(8.0))
                                        .rounded(px(CONTROL_RADIUS))
                                        .bg(if active { rgba(t.accent) } else { rgba(t.bg_island) })
                                        .border_1()
                                        .border_color(rgba(t.border_subtle))
                                        .text_size(px(12.5))
                                        .text_color(if active { rgba(t.fg_inverse) } else { rgba(t.fg) })
                                        .cursor_pointer()
                                        .on_click(cx.listener(move |_, _, _, cx| {
                                            let store = cx.global::<GlobalSettings>().0.clone();
                                            store.update(cx, |st, cx| {
                                                st.update(|cfg| cfg.theme = kind);
                                                cx.notify();
                                            });
                                        }))
                                        .child(kind.label())
                                })),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(CONTROL_RADIUS))
                        .bg(rgba(t.bg_island))
                        .border_1()
                        .border_color(rgba(t.border_subtle))
                        .child(
                            div()
                                .text_size(px(13.0))
                                .text_color(rgba(t.fg))
                                .child(format!("Font Size ({:.0}px)", s.font_size)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(4.0))
                                .child(icon_button("sw-font-dec", "minus", false, 13.0).on_click(
                                    cx.listener(|_, _, _, cx| {
                                        let store = cx.global::<GlobalSettings>().0.clone();
                                        store.update(cx, |st, cx| {
                                            st.update(|c| c.font_size = (c.font_size - 1.0).max(10.0));
                                            cx.notify();
                                        });
                                    }),
                                ))
                                .child(icon_button("sw-font-inc", "plus", false, 13.0).on_click(
                                    cx.listener(|_, _, _, cx| {
                                        let store = cx.global::<GlobalSettings>().0.clone();
                                        store.update(cx, |st, cx| {
                                            st.update(|c| c.font_size = (c.font_size + 1.0).min(24.0));
                                            cx.notify();
                                        });
                                    }),
                                )),
                        ),
                )
                .child(self.toggle_row("Hide Dotfiles", s.hide_dotfiles, cx, |c| {
                    c.hide_dotfiles = !c.hide_dotfiles;
                }))
                .into_any_element(),
            SettingsCategory::Editor => div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px(px(12.0))
                        .py(px(10.0))
                        .rounded(px(CONTROL_RADIUS))
                        .bg(rgba(t.bg_island))
                        .border_1()
                        .border_color(rgba(t.border_subtle))
                        .child(div().text_size(px(13.0)).text_color(rgba(t.fg)).child("Tab Size"))
                        .child(
                            div()
                                .id("sw-tabsize")
                                .px(px(10.0))
                                .py(px(3.0))
                                .rounded(px(999.0))
                                .bg(rgba(t.bg_active))
                                .text_size(px(12.0))
                                .text_color(rgba(t.fg))
                                .cursor_pointer()
                                .on_click(cx.listener(|_, _, _, cx| {
                                    let store = cx.global::<GlobalSettings>().0.clone();
                                    store.update(cx, |st, cx| {
                                        st.update(|c| c.tab_size = if c.tab_size == 4 { 2 } else { 4 });
                                        cx.notify();
                                    });
                                }))
                                .child(format!("{} spaces", s.tab_size)),
                        ),
                )
                .child(self.toggle_row("Word Wrap", s.word_wrap, cx, |c| c.word_wrap = !c.word_wrap))
                .child(self.toggle_row("Minimap", s.minimap, cx, |c| c.minimap = !c.minimap))
                .child(self.toggle_row("Relative Line Numbers", s.relative_line_numbers, cx, |c| {
                    c.relative_line_numbers = !c.relative_line_numbers;
                }))
                .child(self.toggle_row("Auto Save", s.auto_save, cx, |c| c.auto_save = !c.auto_save))
                .into_any_element(),
            SettingsCategory::Ai => div()
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(div().text_size(px(12.0)).text_color(rgba(t.fg_muted)).child("Model"))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.0))
                                .children(["claude-sonnet-4", "gpt-4o", "gemini-2.5-pro"].into_iter().map(
                                    |m| {
                                        let active = s.ai_model == m;
                                        div()
                                            .id(SharedString::from(format!("sw-ai-{m}")))
                                            .px(px(10.0))
                                            .py(px(6.0))
                                            .rounded(px(CONTROL_RADIUS))
                                            .bg(if active { rgba(t.accent) } else { rgba(t.bg_island) })
                                            .border_1()
                                            .border_color(rgba(t.border_subtle))
                                            .text_size(px(12.0))
                                            .text_color(if active { rgba(t.fg_inverse) } else { rgba(t.fg) })
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |_, _, _, cx| {
                                                let store = cx.global::<GlobalSettings>().0.clone();
                                                store.update(cx, |st, cx| {
                                                    st.update(|c| c.ai_model = m.to_string());
                                                    cx.notify();
                                                });
                                            }))
                                            .child(m)
                                    },
                                )),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(div().text_size(px(12.0)).text_color(rgba(t.fg_muted)).child("Base URL"))
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(CONTROL_RADIUS))
                                .bg(rgba(t.bg_input))
                                .border_1()
                                .border_color(rgba(t.border_subtle))
                                .child(self.ai_url_input.clone()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.0))
                        .child(div().text_size(px(12.0)).text_color(rgba(t.fg_muted)).child("API Key"))
                        .child(
                            div()
                                .px(px(10.0))
                                .py(px(6.0))
                                .rounded(px(CONTROL_RADIUS))
                                .bg(rgba(t.bg_input))
                                .border_1()
                                .border_color(rgba(t.border_subtle))
                                .child(self.ai_key_input.clone()),
                        ),
                )
                .into_any_element(),
        };

        div()
            .size_full()
            .bg(rgba(t.bg_root))
            .text_color(rgba(t.fg))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(38.0))
                    .w_full()
                    .px(px(12.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgba(t.fg_muted))
                            .child("Settings"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        div()
                            .id("sw-close")
                            .w(px(32.0))
                            .h(px(26.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|st| st.bg(rgba(0xe81123ff)))
                            .on_click(|_, window, _| window.remove_window())
                            .child(icon("window-close", 12.0, rgba(t.fg).into())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .p(px(10.0))
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(160.0))
                            .flex()
                            .flex_col()
                            .gap(px(4.0))
                            .child(nav_btn(
                                "sw-nav-app",
                                "palette",
                                "Appearance",
                                SettingsCategory::Appearance,
                                cx,
                            ))
                            .child(nav_btn(
                                "sw-nav-ed",
                                "code",
                                "Editor",
                                SettingsCategory::Editor,
                                cx,
                            ))
                            .child(nav_btn(
                                "sw-nav-ai",
                                "sparkle",
                                "AI",
                                SettingsCategory::Ai,
                                cx,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .p(px(14.0))
                            .rounded(px(12.0))
                            .bg(rgba(t.bg_island_elevated))
                            .border_1()
                            .border_color(rgba(t.border_subtle))
                            .child(content),
                    ),
            )
    }
}

pub fn open_settings_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(620.0), px(480.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Morsel Settings".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let _ = cx.open_window(options, |_window, cx| cx.new(SettingsWindow::new));
}

struct AcrylicTestWindow {
    mode: &'static str,
}

impl Render for AcrylicTestWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme();
        let pill = |id: &'static str,
                    label: &'static str,
                    bg_mode: WindowBackgroundAppearance,
                    cx: &mut Context<Self>| {
            let active = self.mode == label;
            div()
                .id(id)
                .px(px(10.0))
                .py(px(5.0))
                .rounded(px(999.0))
                .bg(if active { rgba(t.accent) } else { rgba(0xffffff18) })
                .text_size(px(12.0))
                .text_color(if active { rgba(t.fg_inverse) } else { rgba(t.fg) })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.mode = label;
                    window.set_background_appearance(WindowBackgroundAppearance::Opaque);
                    window.set_background_appearance(bg_mode);
                    cx.notify();
                }))
                .child(label)
        };

        div()
            .size_full()
            .bg(rgba(0x14141470))
            .text_color(rgba(t.fg))
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(34.0))
                    .w_full()
                    .px(px(10.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgba(t.fg))
                            .child("Acrylic Test"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(
                        div()
                            .id("ac-close")
                            .w(px(28.0))
                            .h(px(24.0))
                            .rounded(px(6.0))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(|st| st.bg(rgba(0xe81123ff)))
                            .on_click(|_, window, _| window.remove_window())
                            .child(icon("window-close", 11.0, rgba(t.fg).into())),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .p(px(16.0))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .text_color(rgba(t.fg))
                            .child(format!("Backdrop: {}", self.mode)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap(px(6.0))
                            .child(pill(
                                "ac-blur",
                                "Acrylic",
                                WindowBackgroundAppearance::Blurred,
                                cx,
                            ))
                            .child(pill(
                                "ac-mica",
                                "Mica",
                                WindowBackgroundAppearance::MicaBackdrop,
                                cx,
                            ))
                            .child(pill(
                                "ac-alt",
                                "Mica Alt",
                                WindowBackgroundAppearance::MicaAltBackdrop,
                                cx,
                            )),
                    ),
            )
    }
}

pub fn open_acrylic_test_window(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(360.0), px(220.0)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        window_background: WindowBackgroundAppearance::Blurred,
        titlebar: Some(TitlebarOptions {
            title: Some("Acrylic Test".into()),
            appears_transparent: true,
            ..Default::default()
        }),
        ..Default::default()
    };
    let _ = cx.open_window(options, |_window, cx| {
        cx.new(|_| AcrylicTestWindow { mode: "Acrylic" })
    });
}
