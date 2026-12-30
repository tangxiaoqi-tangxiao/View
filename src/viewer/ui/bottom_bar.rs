use super::*;

impl Viewer {
    pub(super) fn render_bottom_bar(
        &mut self,
        cx: &mut Context<Self>,
        floating: bool,
        frost: Option<&BarFrost>,
        fullscreen: bool,
    ) -> AnyElement {
        let strip_mode = self.strip_mode;
        let has = self.has_image();
        // Same percentage scale in both modes: 100% = actual pixels; the fit
        // baseline is "适应窗口" (normal) or "适合宽度" (long strip).
        let zoom = self.effective_zoom();
        let zoom_label = format!("{:.0}%", zoom * 100.0);
        let zoom_controls = has;
        let menu = self.menu;
        // Translucent white like the top-bar pills: neutral grey over the
        // solid bar, warm glass highlight over a frosted (image-covered) part
        // of the bar, with no style switch while zooming.
        let zoom_pill_bg: gpui_kit::Hsla = if menu == Some(MenuKind::Zoom) {
            gpui_kit::hsla(0.0, 0.0, 1.0, 0.17)
        } else {
            gpui_kit::hsla(0.0, 0.0, 1.0, 0.06)
        };

        let (format, dims, file_size) = match (self.current_path(), has) {
            (Some(path), true) => {
                let (w, h) = self.display_size();
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_uppercase())
                    .unwrap_or_default();
                let bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
                (
                    if ext.is_empty() {
                        "图片".to_string()
                    } else {
                        ext
                    },
                    format!("{w} × {h}"),
                    format_bytes(bytes),
                )
            }
            _ => (String::new(), String::new(), String::new()),
        };

        let mut left = div()
            .flex()
            .items_center()
            .gap(px(2.))
            .pl(px(6.))
            .child(self.icon_btn(
                "bb-strip",
                IconName::GalleryThumbnails,
                "缩略图条（长条阅读时不可用）",
                !strip_mode && self.files.len() > 1,
                34.,
                32.,
                18.,
                self.strip_open && !strip_mode,
                cx.listener(|this, _, _, cx| {
                    if this.strip_mode {
                        return;
                    }
                    this.strip_open = !this.strip_open;
                    cx.notify();
                }),
            ))
            .child(self.icon_btn(
                "bb-slideshow",
                IconName::SquarePlay,
                if strip_mode {
                    "幻灯片放映（长条阅读时不可用）"
                } else if self.slideshow {
                    "停止幻灯片放映  F5"
                } else {
                    "幻灯片放映  F5"
                },
                !strip_mode && self.files.len() > 1,
                34.,
                32.,
                18.,
                self.slideshow && !strip_mode,
                cx.listener(|this, _, _, cx| this.toggle_slideshow(cx)),
            ))
            .child(self.icon_btn(
                "bb-longstrip",
                IconName::GalleryVerticalEnd,
                "长条阅读  L",
                !self.files.is_empty(),
                34.,
                32.,
                18.,
                strip_mode,
                cx.listener(|this, _, _, cx| this.toggle_strip_mode(cx)),
            ));

        if strip_mode {
            left = left.child(
                div()
                    .ml(px(10.))
                    .text_size(px(13.5))
                    .text_color(rgb(TEXT_DIM))
                    .child(format!("长条阅读 · 共 {} 张图片", self.files.len())),
            );
        } else if has {
            left = left
                .child(
                    div()
                        .ml(px(10.))
                        .text_size(px(13.5))
                        .text_color(rgb(TEXT_DIM))
                        .child(SharedString::from(format)),
                )
                .child(separator())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            Icon::new(IconName::Image)
                                .size(px(16.))
                                .text_color(rgb(0xC9C8C7)),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .text_color(rgb(TEXT_DIM))
                                .child(SharedString::from(dims)),
                        ),
                )
                .child(separator())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            Icon::new(IconName::Save)
                                .size(px(16.))
                                .text_color(rgb(0xC9C8C7)),
                        )
                        .child(
                            div()
                                .text_size(px(13.5))
                                .text_color(rgb(TEXT_DIM))
                                .child(SharedString::from(file_size)),
                        ),
                );
        } else {
            left = left.child(
                div()
                    .ml(px(10.))
                    .text_size(px(13.))
                    .text_color(rgb(TEXT_MUTED))
                    .child("未打开图片"),
            );
        }

        let center = div()
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .top(px(0.))
            .bottom(px(0.))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(2.))
            .child(self.icon_btn(
                "bb-info",
                IconName::Info,
                "信息  Tab",
                has,
                34.,
                32.,
                18.,
                self.info_open,
                cx.listener(|this, _, _, cx| {
                    this.info_open = !this.info_open;
                    cx.notify();
                }),
            ))
            .child(self.icon_btn(
                "bb-ocr",
                IconName::ScanText,
                "文字识别（暂未支持）",
                true,
                34.,
                32.,
                18.,
                false,
                cx.listener(|this, _, _, cx| {
                    this.show_toast("文字识别（OCR）暂未接入", cx);
                }),
            ));

        // Slider spans the whole zoom range of the current mode: left end is
        // its minimum (10% of actual pixels, below fit), right end is 800%.
        let zoom_min = self.min_zoom();
        let ratio = if zoom_controls {
            ((zoom - zoom_min) / (MAX_ZOOM - zoom_min).max(0.0001)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let knob_left = ratio * (SLIDER_W - KNOB);
        let slider_bounds = self.slider_bounds.clone();
        let slider_bounds_paint = slider_bounds.clone();
        let slider = div()
            .id("zoom-slider")
            .relative()
            .w(px(SLIDER_W))
            .h(px(30.))
            .flex_shrink_0()
            .when(zoom_controls, |el| {
                el.cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, ev: &MouseDownEvent, _, cx| {
                            this.set_zoom_from_x(ev.position.x, cx);
                        }),
                    )
                    .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                        if ev.pressed_button == Some(MouseButton::Left) {
                            this.set_zoom_from_x(ev.position.x, cx);
                        }
                    }))
            })
            .child(
                canvas(
                    move |bounds, _, _| slider_bounds.set(bounds),
                    move |_, _, _, _| {
                        let _ = &slider_bounds_paint;
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .left(px(KNOB / 2.0))
                    .right(px(KNOB / 2.0))
                    .top(px(13.5))
                    .h(px(3.))
                    .rounded(px(1.5))
                    .bg(rgb(if zoom_controls { TRACK } else { 0x5A5A5A })),
            )
            .child(
                div()
                    .absolute()
                    .top(px(4.))
                    .left(px(knob_left))
                    .size(px(KNOB))
                    .rounded(px(KNOB / 2.0))
                    .bg(rgb(if zoom_controls { KNOB_BG } else { 0x3A3A3A }))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(10.))
                            .rounded(px(5.))
                            .bg(rgb(if zoom_controls { ACCENT } else { 0x6A6A6A })),
                    ),
            );

        let mut right = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(2.))
            .pr(px(4.))
            .child(self.icon_btn(
                "bb-fit",
                IconName::Scan,
                if strip_mode {
                    "适合宽度  Ctrl+0"
                } else {
                    "适应窗口  Ctrl+0"
                },
                zoom_controls,
                34.,
                32.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.zoom_fit(cx)),
            ))
            .child(
                div().id("zoom-pill-wrap").flex().items_center().child(
                    div()
                        .id("zoom-pill")
                        .h(px(28.))
                        .min_w(px(84.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .rounded(px(6.))
                        .bg(zoom_pill_bg)
                        .when(zoom_controls, |el| {
                            el.cursor_pointer()
                                .hover(|style| style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.11)))
                                .active(|style| style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.17)))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_menu(MenuKind::Zoom, cx)
                                }))
                        })
                        .child(
                            div()
                                .text_size(px(13.5))
                                .text_color(rgb(if has { 0xF0EFEE } else { TEXT_DISABLED }))
                                .child(zoom_label),
                        )
                        .child(
                            Icon::new(IconName::ChevronDown)
                                .size(px(13.))
                                .text_color(rgb(if has { 0xD5D4D3 } else { TEXT_DISABLED })),
                        ),
                ),
            )
            .child(self.icon_btn(
                "bb-zoom-out",
                IconName::ZoomOut,
                "缩小  -",
                zoom_controls,
                34.,
                32.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.zoom_by(0.8, cx)),
            ))
            .child(div().px(px(4.)).child(slider))
            .child(self.icon_btn(
                "bb-zoom-in",
                IconName::ZoomIn,
                "放大  +",
                zoom_controls,
                34.,
                32.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.zoom_by(1.25, cx)),
            ));
        // In fullscreen the exit-fullscreen button sits in the top-right corner
        // of the top toolbar instead of the bottom bar.
        if !fullscreen {
            right = right
                .child(div().w(px(1.)).h(px(18.)).mx(px(8.)).bg(rgb(SEP)))
                .child(self.icon_btn(
                    "bb-fullscreen",
                    IconName::Maximize2,
                    "全屏  F11",
                    true,
                    34.,
                    32.,
                    18.,
                    false,
                    cx.listener(|this, _, window, cx| this.toggle_fullscreen(window, cx)),
                ));
        }

        let mut bar = div()
            .relative()
            .h(px(BOTTOM_H))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .when(floating, |el| {
                el.absolute().left_0().right_0().bottom_0().occlude()
            })
            // Always keep the solid bar colour underneath; the frosted layer
            // only paints where visible image pixels actually lie behind the
            // toolbar, with no layout or colour switch while zooming.
            .bg(rgb(BOTTOM_BG));
        if floating {
            let bar_top = frost.map(|f| f.window_h - BOTTOM_H).unwrap_or(0.0);
            bar = bar.child(frosted_backdrop(frost, bar_top, BOTTOM_H));
        }
        bar.child(left)
            .child(center)
            .child(right)
            .into_any_element()
    }
}
