//! Morsel (GPUI) entry point.

mod actions;
mod assets;
mod code_editor;
mod editor;
mod panels;
mod settings_window;
mod shell;
mod state;
mod style;
mod terminal;
mod text_input;

use gpui::{
    prelude::*, px, size, App, Bounds, Focusable, TitlebarOptions, WindowBounds, WindowOptions,
};

use crate::{
    assets::Assets,
    shell::MorselApp,
    state::{GlobalSettings, SettingsStore},
};

fn main() {
    env_logger::init();
    gpui_platform::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            let store = cx.new(|_| SettingsStore::load());
            let backdrop = store.read(cx).settings.backdrop.to_gpui();
            cx.set_global(GlobalSettings(store));

            actions::bind_keys(cx);
            code_editor::bind_keys(cx);
            text_input::bind_keys(cx);

            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_background: backdrop,
                titlebar: Some(TitlebarOptions {
                    title: Some("Morsel".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            let _ = cx.open_window(options, |window, cx| {
                let app = cx.new(|cx| MorselApp::new(window, cx));
                let fh = app.read(cx).focus_handle(cx);
                window.focus(&fh, cx);
                app
            });
            cx.activate(true);
        });
}
