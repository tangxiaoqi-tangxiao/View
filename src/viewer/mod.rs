use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, InteractiveElementExt, StyledExt};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, App, AppContext, Bounds, ClickEvent, ClipboardItem, Context, DispatchPhase,
    ExternalPaths, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseExitEvent, MouseMoveEvent, ParentElement, PinchEvent, Pixels, Point,
    Render, RenderImage, ScrollEvent, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Window, WindowControlArea, canvas, div, img, px, rgb,
};
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use crate::geometry::*;
use crate::imaging::*;
use crate::model::*;
use crate::theme::*;
use crate::window_state;

pub(crate) struct Viewer {
    pub(crate) focus_handle: FocusHandle,
    files: Vec<PathBuf>,
    index: usize,
    image_size: (u32, u32),
    zoom: Option<f32>,
    pan_x: f32,
    pan_y: f32,
    fit: f32,
    canvas_w: f32,
    canvas_h: f32,
    error: Option<String>,
    menu: Option<MenuKind>,
    info_open: bool,
    info_frost_cache: Option<(ui::InfoFrostKey, Option<Arc<RenderImage>>)>,
    info_histogram: Option<(std::sync::Arc<RenderImage>, std::sync::Arc<RenderImage>)>,
    strip_open: bool,
    slideshow: bool,
    slideshow_token: u64,
    toast: Option<Toast>,
    toast_seq: u64,
    confirm_delete: bool,
    ops: Vec<EditOp>,
    edit_token: u64,
    display_path: Option<PathBuf>,
    displayed_ops: Vec<EditOp>,
    editing: bool,
    pan_drag: Option<(Point<Pixels>, f32, f32)>,
    slider_bounds: Rc<Cell<Bounds<Pixels>>>,
    canvas_bounds: Rc<Cell<Bounds<Pixels>>>,
    images: HashMap<PathBuf, ImageEntry>,
    image_access: u64,
    prefetch_token: u64,
    // Long-strip reading mode: every image of the folder is stacked top to
    // bottom in one continuous, web-like vertically scrolling page fitted to
    // the canvas width. Nothing switches while scrolling.
    strip_mode: bool,
    strip_dims: Vec<Option<(u32, u32)>>,
    strip_widest_page: u32,
    strip_dims_ready: bool,
    strip_dims_token: u64,
    strip_offsets: Vec<f32>,
    strip_total_h: f32,
    strip_layout_w: f32,
    strip_scroll: f32,
    /// Where the smooth scroll animation is heading.
    strip_scroll_target: f32,
    /// Zoom of long-strip reading in the same unit as normal mode (`1.0` =
    /// 100% = actual pixels, relative to the widest page's natural width).
    /// `None` = fit to canvas width ("适合宽度"). Range is `fit..=MAX_ZOOM`,
    /// exactly like `zoom` in normal mode; zooming past the canvas width makes
    /// the pages wider than the viewport, pannable via `strip_pan_x`.
    strip_zoom: Option<f32>,
    /// Horizontal pan of a strip page wider than the canvas, in pixels from
    /// the centred position (clamped to ±(page_width - canvas_width) / 2).
    strip_pan_x: f32,
    /// Timestamp of the previous animation frame; `None` while idle.
    strip_last_tick: Option<std::time::Instant>,
    /// Active content drag: (pointer start, start scroll, start horizontal pan).
    strip_drag: Option<(Point<Pixels>, f32, f32)>,
    strip_bar_drag: bool,
    /// Overlay scrollbar visibility (0 = completely hidden, 1 = fully shown),
    /// animated per frame toward 1 while hovered / dragged / recently scrolled
    /// and back to 0 after the idle delay.
    strip_bar_alpha: f32,
    /// Timestamp of the last scroll / drag / hover activity on the scrollbar.
    strip_bar_last_activity: Option<std::time::Instant>,
    /// Pointer is inside the right-edge scrollbar hot zone.
    strip_bar_hover: bool,
    /// Timestamp of the previous scrollbar fade frame.
    strip_bar_last_tick: Option<std::time::Instant>,
    /// Canvas-local top / bottom insets of the scrollbar track, refreshed each
    /// render: set only when a toolbar actually covers that edge.
    strip_bar_inset_top: f32,
    strip_bar_inset_bottom: f32,
    strip_drag_velocity: f32,
    strip_drag_last: Option<(std::time::Instant, f32)>,
    strip_tiles: HashMap<PathBuf, StripEntry>,
    strip_access: u64,
    scale_factor: f32,
    /// Fullscreen only: both toolbars are revealed together while the pointer
    /// is in the top or bottom edge zone, and hidden again once it moves back
    /// into the canvas.
    fs_bars: bool,
    /// Whether the canvas extends underneath the floating toolbars: true for
    /// the zoomed / long-strip overlay in windowed mode and always in
    /// fullscreen. Used to inset the long-strip scrollbar track so the
    /// toolbars can never cover the scrollbar thumb.
    canvas_under_bars: bool,
    /// Keeps the window-bounds observer alive for as long as the window lives;
    /// the callback saves the window's geometry whenever it changes.
    _window_state_sub: Option<Subscription>,
}

impl Viewer {
    pub(crate) fn new(
        window: &mut Window,
        cx: &mut Context<Self>,
        startup: Option<PathBuf>,
        startup_order: Option<Vec<PathBuf>>,
    ) -> Self {
        let mut viewer = Self {
            focus_handle: cx.focus_handle(),
            files: Vec::new(),
            index: 0,
            image_size: (0, 0),
            zoom: None,
            pan_x: 0.0,
            pan_y: 0.0,
            fit: 1.0,
            canvas_w: 1.0,
            canvas_h: 1.0,
            error: None,
            menu: None,
            info_open: false,
            info_frost_cache: None,
            info_histogram: None,
            strip_open: false,
            slideshow: false,
            slideshow_token: 0,
            toast: None,
            toast_seq: 0,
            confirm_delete: false,
            ops: Vec::new(),
            edit_token: 0,
            display_path: None,
            displayed_ops: Vec::new(),
            editing: false,
            pan_drag: None,
            slider_bounds: Rc::new(Cell::new(Bounds::default())),
            canvas_bounds: Rc::new(Cell::new(Bounds::default())),
            images: HashMap::new(),
            image_access: 0,
            prefetch_token: 0,
            strip_mode: false,
            strip_dims: Vec::new(),
            strip_widest_page: 0,
            strip_dims_ready: false,
            strip_dims_token: 0,
            strip_offsets: Vec::new(),
            strip_total_h: 0.0,
            strip_layout_w: 0.0,
            strip_scroll: 0.0,
            strip_scroll_target: 0.0,
            strip_zoom: None,
            strip_pan_x: 0.0,
            strip_last_tick: None,
            strip_drag: None,
            strip_bar_drag: false,
            strip_bar_alpha: 0.0,
            strip_bar_last_activity: None,
            strip_bar_hover: false,
            strip_bar_last_tick: None,
            strip_bar_inset_top: 0.0,
            strip_bar_inset_bottom: 0.0,
            strip_drag_velocity: 0.0,
            strip_drag_last: None,
            strip_tiles: HashMap::new(),
            strip_access: 0,
            scale_factor: 1.0,
            fs_bars: false,
            canvas_under_bars: false,
            _window_state_sub: None,
        };
        // Remember size / position / maximized state across launches. Observing
        // window bounds while the subscriber lives covers every resize, move
        // and maximize; the close hook flushes the final geometry for closes
        // that bypass the custom title bar (Alt+F4, taskbar, etc.).
        viewer._window_state_sub = Some(cx.observe_window_bounds(window, |_, window, _| {
            window_state::save_window(window);
        }));
        window.on_window_should_close(cx, |window, _| {
            window_state::save_window(window);
            true
        });
        if let Some(path) = startup {
            if path.is_dir() {
                if let Some(first) = first_image_in_dir(&path) {
                    viewer.open(first, cx);
                }
            } else if path.is_file() {
                viewer.open_with_snapshot(path, startup_order, cx);
            } else {
                viewer.error = Some(format!("找不到文件：{}", path.display()));
            }
        }
        viewer
    }
}

mod actions;
mod events;
mod library;
mod pipeline;
mod strip;
mod ui;
