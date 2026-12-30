use super::*;
use gpui_kit::StyledImage;

mod bottom_bar;
mod canvas;
mod menus;
mod panels;
mod render;
mod strip_canvas;

#[derive(PartialEq)]
pub(super) struct InfoFrostKey {
    rect: [f32; 4],
    layers: Vec<(usize, [f32; 4])>,
}
mod top_bar;

impl Viewer {
    fn top_pill(
        &self,
        id: &'static str,
        label: &'static str,
        icon: Option<Icon>,
        caret: bool,
        active: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        // Translucent white pills blend with whatever is behind them: over
        // the solid bar they come out as the usual neutral grey, and over a
        // frosted (image-covered) part of the bar they turn into a warm glass
        // highlight instead of an opaque grey block. Same style at all zoom
        // levels, so nothing switches while the image moves under the bars.
        let (rest_bg, hover_bg, active_bg): (gpui_kit::Hsla, gpui_kit::Hsla, gpui_kit::Hsla) = (
            gpui_kit::hsla(0.0, 0.0, 1.0, 0.06),
            gpui_kit::hsla(0.0, 0.0, 1.0, 0.11),
            gpui_kit::hsla(0.0, 0.0, 1.0, 0.17),
        );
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
        base.when(active, |el| el.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.135)))
            .when(enabled, |el| {
                el.cursor_pointer()
                    .hover(|style| style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.08)))
                    .active(|style| style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.135)))
                    .on_click(on_click)
            })
            .child({
                let color: gpui_kit::Hsla = if !enabled {
                    // Translucent so disabled icons stay readable on both the
                    // solid bar and frosted (bright image) regions.
                    gpui_kit::hsla(0.0, 0.0, 1.0, 0.30)
                } else if active {
                    rgb(0xFFFFFF).into()
                } else {
                    rgb(0xF2F1F0).into()
                };
                Icon::new(icon).size(px(icon_size)).text_color(color)
            })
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
                    style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.07))
                }
            })
            .active(move |style| {
                if close {
                    style.bg(rgb(0xB0291C))
                } else {
                    style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.12))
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

/// Frosted pixels of an overlay toolbar. The toolbar itself keeps its normal
/// solid background; this layer draws the pre-tinted blurred image copy only
/// where the image has visible (non-transparent) pixels behind the bar. Areas
/// without image pixels and transparent image padding therefore keep the
/// solid toolbar colour instead of changing colour with the whole bar.
fn frosted_backdrop(frost: Option<&BarFrost>, bar_top: f32, bar_height: f32) -> AnyElement {
    let mut layer = div()
        .absolute()
        .left(px(0.))
        .top(px(0.))
        .right(px(0.))
        .h(px(bar_height))
        .overflow_hidden();
    if let Some(frost) = frost {
        let mut clip = div()
            .absolute()
            .left(px(0.))
            .top(px(0.))
            .w(px(frost.canvas_w))
            .h(px(bar_height))
            .overflow_hidden();
        for layer_data in &frost.layers {
            let size = layer_data.image.size(0);
            let dx = layer_data.width / (size.width.0 - 2).max(1) as f32;
            let dy = layer_data.height / (size.height.0 - 2).max(1) as f32;
            clip = clip.child(
                div()
                    .absolute()
                    .left(px(layer_data.left))
                    .top(px(layer_data.top_window - bar_top))
                    .w(px(layer_data.width))
                    .h(px(layer_data.height))
                    .overflow_hidden()
                    .child(
                        img(layer_data.image.clone())
                            .absolute()
                            .left(px(-dx))
                            .top(px(-dy))
                            .w(px(layer_data.width + 2. * dx))
                            .h(px(layer_data.height + 2. * dy))
                            .object_fit(gpui_kit::ObjectFit::Fill),
                    ),
            );
        }
        layer = layer.child(clip);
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
