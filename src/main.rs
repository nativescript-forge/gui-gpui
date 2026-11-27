//! NativeScript Forge — GPUI desktop application.

mod app;
mod assets;
mod core;
mod ui;

use gpui_kit::*;

use crate::app::AppRoot;

fn main() {
    application()
        .with_assets(assets::AppAssets::new())
        .run(|cx| {
            init(cx);

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::centered(size(px(1280.0), px(840.0)), cx)),
                window_min_size: Some(size(px(960.0), px(640.0))),
                titlebar: Some(TitlebarOptions {
                    title: Some("NativeScript Forge".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(12.0), px(12.0))),
                }),
                ..WindowOptions::default()
            };

            open_window(options, cx, |_window, cx| cx.new(AppRoot::new))
                .expect("failed to open window");
        });
}
