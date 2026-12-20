#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use gpui::{px, size, App, AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions};

use differ::ui::assets::{load_embedded_fonts, Assets};
use differ::ui::root::DifferApp;

fn main() {
    gpui_platform::application()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            load_embedded_fonts(cx);
            let bounds = Bounds::centered(None, size(px(1400.0), px(900.0)), cx);
            let task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(500.0), px(450.0))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Differ".into()),
                        ..Default::default()
                    }),
                    app_id: Some("com.noirlang.differ".into()),
                    focus: true,
                    show: true,
                    ..Default::default()
                },
                |window, cx| cx.new(|cx| DifferApp::new(window, cx)),
            );
            cx.spawn(async move |cx| match task.await {
                Ok(handle) => {
                    cx.update(|cx| {
                        cx.activate(true);
                        let _ = handle.update(cx, |_, window, _| {
                            window.activate_window();
                        });
                    });
                }
                Err(err) => {
                    eprintln!("[differ] failed to open window: {:#}", err);
                }
            })
            .detach();
        });
}
