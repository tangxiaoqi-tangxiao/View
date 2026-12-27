mod geometry;
mod imaging;
mod model;
mod theme;
mod viewer;

#[cfg(test)]
mod tests;

use gpui_kit::assets::AllAssets;
use gpui_kit::{App, AppContext, Bounds, TaskExt, WindowBounds, WindowOptions, px, size};
use imaging::window_icon;
use std::{env, path::PathBuf};
use viewer::Viewer;

fn main() {
    let startup = env::args_os().nth(1).map(PathBuf::from);
    gpui_kit::application()
        .with_assets(AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
            let bounds = Bounds::centered(None, size(px(1280.), px(780.)), cx);
            let startup_path = startup.clone();
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(960.), px(600.))),
                    icon: window_icon(),
                    titlebar: Some(gpui_kit::TitlebarOptions {
                        title: Some("View".into()),
                        appears_transparent: true,
                        traffic_light_position: None,
                    }),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    let viewer = cx.new(|cx| Viewer::new(cx, startup_path.clone()));
                    let focus = viewer.read(cx).focus_handle.clone();
                    window.focus(&focus, cx);
                    viewer
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
