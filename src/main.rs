// Release builds are GUI-only: without this Windows starts view.exe with a
// console window, which flashes up whenever an image is opened via Explorer
// or a file association. Debug builds keep the console for diagnostics.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod activation;
mod folder_order;
mod geometry;
mod imaging;
mod model;
mod theme;
mod viewer;
mod window_state;

#[cfg(test)]
mod tests;

use gpui_kit::assets::AllAssets;
use gpui_kit::{App, AppContext, TaskExt, WindowOptions, px, size};
use imaging::window_icon;
use std::{env, path::PathBuf};
use viewer::Viewer;

fn main() {
    let startup = env::args_os().nth(1).map(PathBuf::from);
    #[cfg(windows)]
    let (startup, startup_order) = activation::startup(startup);
    #[cfg(not(windows))]
    let startup_order = startup.as_deref().and_then(folder_order::snapshot);
    // Restore the size, position and maximized state of the last session.
    let saved_window = window_state::load();
    gpui_kit::application()
        .with_assets(AllAssets)
        .run(move |cx: &mut App| {
            gpui_kit::init(cx);
            gpui_kit::component::Theme::change(gpui_kit::component::ThemeMode::Dark, None, cx);
            let window_bounds = window_state::initial_bounds(saved_window, cx);
            let startup_path = startup.clone();
            let startup_order = startup_order.clone();
            gpui_kit::open_window(
                WindowOptions {
                    // Windows can route wheel input to View without activating
                    // it. Keep scroll animation at the normal frame cadence
                    // even when isolated wheel events do not count as high-rate input.
                    inactive_frame_interval: None,
                    window_bounds: Some(window_bounds),
                    window_min_size: Some(size(
                        px(window_state::MIN_WIDTH),
                        px(window_state::MIN_HEIGHT),
                    )),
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
                    let viewer = cx.new(|cx| Viewer::new(window, cx, startup_path, startup_order));
                    let focus = viewer.read(cx).focus_handle.clone();
                    window.focus(&focus, cx);
                    viewer
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
