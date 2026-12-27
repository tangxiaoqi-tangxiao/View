use super::*;

mod bottom_bar;
mod canvas;
mod menus;
mod panels;
mod render;
mod strip_canvas;
mod top_bar;

impl Viewer {
    fn top_pill(
        &self,
        id: &'static str,
        label: &'static str,
        icon: Option<Icon>,
        caret: bool,
        active: bool,
        overlay: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let (rest_bg, hover_bg, active_bg): (gpui_kit::Hsla, gpui_kit::Hsla, gpui_kit::Hsla) =
            if overlay {
                (
                    gpui_kit::hsla(0.0, 0.0, 1.0, 0.10),
                    gpui_kit::hsla(0.0, 0.0, 1.0, 0.17),
                    gpui_kit::hsla(0.0, 0.0, 1.0, 0.24),
                )
            } else {
                (
                    rgb(SURFACE).into(),
                    rgb(SURFACE_HOVER).into(),
                    rgb(SURFACE_ACTIVE).into(),
                )
            };
        div()
            .id(id)
            .h(px(36.))
            .px(px(12.))
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(7.))
            .rounded(px(6.))
            .cursor_pointer()
            .bg(if active { active_bg } else { rest_bg })
            .hover(move |style| style.bg(hover_bg))
            .active(move |style| style.bg(active_bg))
            .on_click(on_click)
            .when_some(icon, |el, icon| {
                el.child(icon.size(px(18.)).text_color(rgb(0xFFFFFF)))
            })
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(0xFFFFFF))
                    .child(label),
            )
            .when(caret, |el| {
                el.child(
                    Icon::new(IconName::ChevronDown)
                        .size(px(14.))
                        .text_color(rgb(0xDAD9D8)),
                )
            })
            .into_any_element()
    }

    fn icon_btn(
        &self,
        id: impl Into<gpui_kit::ElementId>,
        icon: IconName,
        tip: &'static str,
        enabled: bool,
        width: f32,
        height: f32,
        icon_size: f32,
        active: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let base = div()
            .id(id)
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx));
        base.when(active, |el| el.bg(rgb(BTN_ACTIVE)))
            .when(enabled, |el| {
                el.cursor_pointer()
                    .hover(|style| style.bg(rgb(BTN_HOVER)))
                    .active(|style| style.bg(rgb(BTN_ACTIVE)))
                    .on_click(on_click)
            })
            .child(
                Icon::new(icon)
                    .size(px(icon_size))
                    .text_color(rgb(if !enabled {
                        TEXT_DISABLED
                    } else if active {
                        0xFFFFFF
                    } else {
                        0xF2F1F0
                    })),
            )
            .into_any_element()
    }

    fn window_button(
        &self,
        id: &'static str,
        area: WindowControlArea,
        icon: IconName,
        close: bool,
        maximize: bool,
        action: fn(&mut Window),
    ) -> AnyElement {
        let el = div()
            .id(id)
            .relative()
            .w(px(WINDOW_BTN_W))
            .h_full()
            .flex()
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .window_control_area(area)
            .cursor_pointer()
            .hover(move |style| {
                if close {
                    style.bg(rgb(0xC42B1C))
                } else {
                    style.bg(rgb(0x2E2E2E))
                }
            })
            .active(move |style| {
                if close {
                    style.bg(rgb(0xB0291C))
                } else {
                    style.bg(rgb(0x3C3C3C))
                }
            })
            .child(
                Icon::new(icon)
                    .size(px(if maximize && icon == IconName::Copy {
                        14.
                    } else {
                        16.
                    }))
                    .text_color(rgb(0xF4F4F4)),
            );
        if cfg!(target_os = "windows") {
            el.into_any_element()
        } else {
            el.on_click(move |_, window, _| action(window))
                .into_any_element()
        }
    }

    fn error_card(&self, error: String, cx: &mut Context<Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(14.))
            .max_w(px(460.))
            .child(
                Icon::new(IconName::ImageOff)
                    .size(px(52.))
                    .text_color(rgb(0x6E6D6C)),
            )
            .child(
                div()
                    .text_size(px(15.))
                    .text_color(rgb(0xE3E2E1))
                    .child(error),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .when(self.files.len() > 1, |el| {
                        el.child(self.action_button(
                            "error-prev",
                            "上一张",
                            false,
                            cx.listener(|this, _, _, cx| this.step(-1, cx)),
                        ))
                        .child(self.action_button(
                            "error-next",
                            "下一张",
                            false,
                            cx.listener(|this, _, _, cx| this.step(1, cx)),
                        ))
                    })
                    .child(self.action_button(
                        "error-open",
                        "打开其他图片",
                        true,
                        cx.listener(|this, _, _, cx| this.pick_file(cx)),
                    )),
            )
            .into_any_element()
    }

    fn action_button(
        &self,
        id: &'static str,
        label: &'static str,
        primary: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let bg = if primary { 0x3A3A3A } else { 0x2E2E2E };
        let hover = if primary { 0x484848 } else { 0x3A3A3A };
        div()
            .id(id)
            .h(px(38.))
            .px(px(20.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .bg(rgb(bg))
            .cursor_pointer()
            .hover(move |style| style.bg(rgb(hover)))
            .active(|style| style.bg(rgb(0x4E4E4E)))
            .on_click(on_click)
            .child(
                div()
                    .text_size(px(14.))
                    .text_color(rgb(0xFFFFFF))
                    .child(label),
            )
            .into_any_element()
    }
}

/// Backdrop of an overlay toolbar. Without `frost` (image still loading) it
/// falls back to a plain translucent dark tint.
fn frosted_backdrop(frost: Option<&BarFrost>, bar_top: f32, bar_height: f32) -> AnyElement {
    let mut layer = div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .right(px(0.))
        .h(px(bar_height))
        .overflow_hidden()
        .bg(gpui_kit::hsla(0.0, 0.0, 0.07, 0.72));
    if let Some(frost) = frost {
        let mut clip = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(frost.canvas_w))
            .h(px(bar_height))
            .overflow_hidden();
        for layer_data in &frost.layers {
            clip = clip.child(
                img(layer_data.image.clone())
                    .absolute()
                    .left(px(layer_data.left))
                    .top(px(layer_data.top_window - bar_top))
                    .w(px(layer_data.width))
                    .h(px(layer_data.height)),
            );
        }
        layer = layer.child(clip).child(
            div()
                .absolute()
                .left(px(0.))
                .top(px(0.))
                .right(px(0.))
                .bottom(px(0.))
                .bg(gpui_kit::hsla(0.0, 0.0, 0.08, 0.66)),
        );
    }
    layer.into_any_element()
}

fn separator() -> AnyElement {
    div()
        .w(px(1.))
        .h(px(15.))
        .mx(px(10.))
        .flex_shrink_0()
        .bg(rgb(SEP))
        .into_any_element()
}

fn info_row(label: &'static str, value: String) -> AnyElement {
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            div()
                .w(px(46.))
                .flex_shrink_0()
                .text_size(px(12.5))
                .text_color(rgb(0x989796))
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w(px(0.))
                .text_size(px(13.))
                .text_color(rgb(0xE4E3E2))
                .child(value),
        )
        .into_any_element()
}
