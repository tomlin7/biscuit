//! Morsel (GPUI) entry point.

mod actions;
mod assets;
mod editor;
mod panels;
mod shell;
mod state;
mod style;
mod text_input;

use gpui::{
    prelude::*, px, size, App, Bounds, TitlebarOptions, WindowBounds, WindowOptions,
};

use crate::{assets::Assets, shell::MorselApp};

fn main() {
    env_logger::init();
    gpui_platform::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            actions::bind_keys(cx);
            text_input::bind_keys(cx);

            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Morsel".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                ..Default::default()
            };
            let _ = cx.open_window(options, |window, cx| {
                cx.new(|cx| MorselApp::new(window, cx))
            });
            cx.activate(true);
        });
}
