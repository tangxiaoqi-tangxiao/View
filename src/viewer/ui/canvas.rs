use super::*;

impl Viewer {
    pub(super) fn render_canvas(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let has_image = self.has_image();
        let (disp_w, disp_h) = {
            let (w, h) = self.display_size();
            let z = self.effective_zoom();
            (w as f32 * z, h as f32 * z)
        };
        let pannable = has_image && (disp_w > self.canvas_w + 0.5 || disp_h > self.canvas_h + 0.5);

        let canvas = div()
            .id("canvas")
            .relative()
            .flex_1()
            .min_w(px(0.))
            .min_h(px(0.))
            .h_full()
            .overflow_hidden()
            .bg(rgb(BG))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_canvas_mouse_down))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.pan_drag = None;
                    this.end_strip_drag(cx);
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.pan_drag = None;
                    this.end_strip_drag(cx);
                }),
            )
            .on_double_click(cx.listener(|this, ev: &ClickEvent, _, cx| {
                this.on_canvas_double_click(ev.mouse_position(), cx);
            }))
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                this.on_scroll(ev, cx);
            }))
            .on_pinch(cx.listener(|this, ev: &PinchEvent, _, cx| {
                this.on_pinch(ev, cx);
            }))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first().cloned() {
                    this.open_dropped(path, cx);
                }
            }));

        // Records the canvas rectangle during layout so wheel/double-click and
        // scrollbar positions can be converted into canvas-local coordinates.
        // The probe also registers a hitbox-independent mouse-move listener
        // for every frame: unlike element listeners it is called for mouse
        // moves anywhere in the window and, while a button is held (the OS
        // captures the mouse), outside the window as well. That is what lets
        // scrollbar / content / image drags keep tracking past the window
        // edge instead of freezing until the button is released.
        let canvas_bounds = self.canvas_bounds.clone();
        let on_pointer_move = cx.listener(Self::on_pointer_move);
        let bounds_probe = gpui_kit::canvas(
            move |bounds, _, _| canvas_bounds.set(bounds),
            move |_, _, window, _| {
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble {
                        on_pointer_move(ev, window, cx);
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let canvas = canvas.child(bounds_probe);

        if self.strip_mode {
            return self.render_strip_canvas(canvas, cx);
        }

        if let Some(error) = self.error.clone() {
            return canvas
                .flex()
                .items_center()
                .justify_center()
                .child(self.error_card(error, cx))
                .into_any_element();
        }

        if !has_image {
            return canvas
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            Icon::new(IconName::Image)
                                .size(px(64.))
                                .text_color(rgb(0x575756)),
                        )
                        .child(
                            div()
                                .mt(px(2.))
                                .text_size(px(18.))
                                .text_color(rgb(0xECEBEA))
                                .child("打开图片以开始"),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(0x9A9998))
                                .child("点击「打开方式」选择图片，或把图片拖到这里"),
                        )
                        .child(div().mt(px(8.)).child(self.action_button(
                            "empty-open",
                            "打开图片",
                            true,
                            cx.listener(|this, _, _, cx| this.pick_file(cx)),
                        ))),
                )
                .into_any_element();
        }

        let shown_path = self.shown_path();
        let entry = shown_path.as_ref().and_then(|path| self.images.get(path));
        if let Some(error) = entry.and_then(|entry| entry.error.clone()) {
            return canvas
                .flex()
                .items_center()
                .justify_center()
                .child(self.error_card(format!("无法解码图片：{error}"), cx))
                .into_any_element();
        }
        let proxy = entry.and_then(|entry| entry.hd.clone().or_else(|| entry.base.clone()));
        let Some(proxy) = proxy else {
            return canvas
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            Icon::new(IconName::LoaderCircle)
                                .size(px(28.))
                                .text_color(rgb(0x8A8988)),
                        )
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(rgb(TEXT_MUTED))
                                .child("正在加载图片…"),
                        ),
                )
                .into_any_element();
        };

        let image = div()
            .relative()
            .left(px(self.pan_x))
            .top(px(self.pan_y))
            .flex_shrink_0()
            .child(
                img(proxy)
                    .w(px(disp_w.max(1.0)))
                    .h(px(disp_h.max(1.0)))
                    .flex_shrink_0(),
            );

        let mut view = canvas.flex().items_center().justify_center().child(image);

        if self.editing {
            view = view.child(
                div()
                    .absolute()
                    .top(px(14.))
                    .left(px(0.))
                    .right(px(0.))
                    .flex()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .px(px(14.))
                            .py(px(8.))
                            .rounded(px(8.))
                            .bg(rgb(0x2F2F2F))
                            .border_1()
                            .border_color(rgb(PANEL_BORDER))
                            .child(
                                Icon::new(IconName::LoaderCircle)
                                    .size(px(16.))
                                    .text_color(rgb(0xE8E7E6)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(0xE8E7E6))
                                    .child("正在处理图片…"),
                            ),
                    ),
            );
        }

        if pannable && self.pan_drag.is_some() {
            view = view.cursor_grabbing();
        }

        view.into_any_element()
    }
}
