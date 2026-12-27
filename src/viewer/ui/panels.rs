use super::*;

impl Viewer {
    pub(super) fn render_info_panel(
        &mut self,
        cx: &mut Context<Self>,
        overlay: bool,
    ) -> AnyElement {
        let has = self.has_image();
        let path = self.current_path().cloned();
        let mut panel = div()
            .w(px(INFO_W))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(rgb(0x252525))
            .border_l_1()
            .border_color(rgb(0x343434))
            .overflow_hidden()
            .when(overlay, |el| el.pt(px(TOP_H)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pl(px(20.))
                    .pr(px(10.))
                    .pt(px(12.))
                    .child(
                        div()
                            .text_size(px(16.))
                            .font_semibold()
                            .text_color(rgb(0xF2F1F0))
                            .child("信息"),
                    )
                    .child(self.icon_btn(
                        "info-close",
                        IconName::X,
                        "关闭信息面板",
                        true,
                        30.,
                        30.,
                        16.,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.info_open = false;
                            cx.notify();
                        }),
                    )),
            );

        if self.strip_mode {
            let folder = self
                .current_path()
                .and_then(|p| p.parent())
                .map(|p| p.display().to_string())
                .unwrap_or_default();
            let count = self.files.len();
            let ready = self.strip_dims_ready;
            let total_h = self.strip_total_h;
            let width = self.strip_page_width();
            let zoom_pct = self.strip_effective_zoom() * 100.0;
            let width_label = if self.strip_zoom.is_none() {
                format!("适合宽度（{zoom_pct:.0}%，每张 {width:.0} 像素宽）")
            } else {
                format!("{zoom_pct:.0}%（每张 {width:.0} 像素宽）")
            };
            let position = if ready && count > 0 {
                format!(
                    "第 {} 张附近",
                    self.strip_index_at(self.strip_scroll + self.canvas_h * 0.5) + 1
                )
            } else {
                "—".to_string()
            };
            panel = panel
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(9.))
                        .px(px(20.))
                        .pt(px(14.))
                        .child(info_row("模式", "长条阅读（连续滚动）".into()))
                        .child(info_row("图片", format!("共 {count} 张")))
                        .child(info_row("位置", position))
                        .child(info_row("宽度", width_label))
                        .child(info_row(
                            "长度",
                            if ready {
                                format!("{total_h:.0} 像素")
                            } else {
                                "正在计算…".into()
                            },
                        ))
                        .child(info_row("间距", format!("{STRIP_PAGE_GAP:.0} 像素")))
                        .child(info_row("文件夹", folder)),
                )
                .child(
                    div()
                        .px(px(20.))
                        .pt(px(16.))
                        .text_size(px(12.5))
                        .text_color(rgb(TEXT_MUTED))
                        .child("滚轮或方向键上下滚动，标题保持固定；按 L 或 Esc 回到普通看图。"),
                );
            return panel.into_any_element();
        }

        if has {
            if let Some(path) = path {
                let (w, h) = self.display_size();
                let bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
                let ext = path
                    .extension()
                    .map(|e| e.to_string_lossy().to_uppercase())
                    .unwrap_or_default();
                let folder = path
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default();
                let position = format!("{} / {}", self.index + 1, self.files.len());
                let zoom = if self.strip_mode {
                    "适合宽度".to_string()
                } else {
                    format!("{:.0}%", self.effective_zoom() * 100.0)
                };
                let preview = self
                    .shown_path()
                    .and_then(|shown| self.images.get(&shown))
                    .and_then(|entry| entry.base.clone().or_else(|| entry.hd.clone()));
                let preview_el: AnyElement = match preview {
                    Some(proxy) => {
                        let size = proxy.size(0);
                        let iw = size.width.0.max(1) as f32;
                        let ih = size.height.0.max(1) as f32;
                        let scale = (268.0 / iw).min(134.0 / ih).min(1.0);
                        img(proxy)
                            .w(px(iw * scale))
                            .h(px(ih * scale))
                            .into_any_element()
                    }
                    None => div()
                        .text_size(px(12.))
                        .text_color(rgb(TEXT_MUTED))
                        .child("正在加载预览…")
                        .into_any_element(),
                };

                panel = panel.child(
                    div()
                        .mx(px(16.))
                        .mt(px(10.))
                        .h(px(150.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(8.))
                        .bg(rgb(0x1B1B1B))
                        .overflow_hidden()
                        .child(preview_el),
                );

                panel = panel
                    .child(
                        div()
                            .px(px(20.))
                            .pt(px(12.))
                            .text_size(px(15.))
                            .font_medium()
                            .text_color(rgb(0xF2F1F0))
                            .child(self.filename()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(9.))
                            .px(px(20.))
                            .pt(px(14.))
                            .child(info_row(
                                "格式",
                                if ext.is_empty() { "未知".into() } else { ext },
                            ))
                            .child(info_row("尺寸", format!("{w} × {h} 像素")))
                            .child(info_row(
                                "大小",
                                format!("{}（{bytes} 字节）", format_bytes(bytes)),
                            ))
                            .child(info_row("缩放", zoom))
                            .child(info_row("位置", position))
                            .child(info_row("文件夹", folder)),
                    );

                if !self.ops.is_empty() {
                    panel = panel.child(
                        div()
                            .mx(px(20.))
                            .mt(px(16.))
                            .px(px(12.))
                            .py(px(9.))
                            .rounded(px(6.))
                            .bg(rgb(0x2E2B24))
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Icon::new(IconName::Pencil)
                                    .size(px(15.))
                                    .text_color(rgb(ACCENT)),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .text_size(px(12.5))
                                    .text_color(rgb(0xE2C9A4))
                                    .child("已有未保存的编辑，使用「编辑 → 另存为」保存。"),
                            ),
                    );
                }
            }
        } else {
            panel = panel.child(
                div()
                    .px(px(20.))
                    .pt(px(16.))
                    .text_size(px(13.))
                    .text_color(rgb(TEXT_MUTED))
                    .child("打开一张图片后，这里会显示它的格式、尺寸、大小和位置。"),
            );
        }

        panel.into_any_element()
    }

    pub(super) fn render_strip(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let count = self.files.len();
        let (start, end) = if count <= 80 {
            (0, count)
        } else {
            let start = self.index.saturating_sub(40);
            (start, (start + 80).min(count))
        };
        let current_ready = self
            .current_path()
            .and_then(|path| self.images.get(path))
            .is_some_and(|entry| entry.base.is_some() || entry.error.is_some());
        let mut inflight = self
            .images
            .values()
            .filter(|entry| entry.thumb_pending)
            .count();
        let mut strip = div()
            .id("thumb-strip")
            .h(px(STRIP_H))
            .w_full()
            .flex_shrink_0()
            .bg(rgb(0x1B1B1A))
            .border_t_1()
            .border_color(rgb(0x343434))
            .overflow_x_scroll()
            .flex()
            .items_center()
            .gap(px(6.))
            .px(px(12.));

        for index in start..end {
            let Some(path) = self.files.get(index).cloned() else {
                continue;
            };
            let state = self
                .images
                .get(&path)
                .map(|entry| {
                    (
                        entry.thumb.is_some(),
                        entry.thumb_pending,
                        entry.thumb_failed,
                    )
                })
                .unwrap_or((false, false, false));
            if !state.0 && !state.1 && !state.2 && current_ready && inflight < MAX_THUMB_JOBS {
                self.ensure_image(&path, ImgLevel::Thumb, cx);
                inflight += 1;
            }
            let thumb = self.images.get(&path).and_then(|entry| entry.thumb.clone());
            let failed = self
                .images
                .get(&path)
                .is_some_and(|entry| entry.thumb_failed);
            let thumb_el: AnyElement = match thumb {
                Some(proxy) => {
                    let size = proxy.size(0);
                    let iw = size.width.0.max(1) as f32;
                    let ih = size.height.0.max(1) as f32;
                    let scale = (82.0 / iw).min(60.0 / ih).min(1.0);
                    img(proxy)
                        .w(px(iw * scale))
                        .h(px(ih * scale))
                        .into_any_element()
                }
                None => div()
                    .flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(if failed {
                            IconName::ImageOff
                        } else {
                            IconName::Image
                        })
                        .size(px(20.))
                        .text_color(rgb(0x4E4D4C)),
                    )
                    .into_any_element(),
            };
            let selected = index == self.index;
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            strip = strip.child(
                div()
                    .id(("thumb", index))
                    .relative()
                    .flex_shrink_0()
                    .w(px(92.))
                    .h(px(70.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(5.))
                    .bg(rgb(if selected { 0x353535 } else { 0x242424 }))
                    .border_2()
                    .border_color(rgb(if selected { ACCENT } else { 0x242424 }))
                    .cursor_pointer()
                    .hover(|style| style.bg(rgb(0x303030)))
                    .tooltip(move |window, cx| Tooltip::new(name.clone()).build(window, cx))
                    .on_click(cx.listener(move |this, _, _, cx| this.go_to(index, cx)))
                    .child(thumb_el),
            );
        }

        strip.into_any_element()
    }

    pub(super) fn render_toast(&self, toast: &Toast) -> AnyElement {
        div()
            .absolute()
            .left(px(0.))
            .right(px(0.))
            .bottom(px(if self.strip_open && self.files.len() > 1 {
                BOTTOM_H + STRIP_H + 16.
            } else {
                BOTTOM_H + 16.
            }))
            .flex()
            .justify_center()
            .child(
                div()
                    .occlude()
                    .px(px(16.))
                    .py(px(9.))
                    .rounded(px(8.))
                    .bg(rgb(0x343434))
                    .border_1()
                    .border_color(rgb(0x4A4A4A))
                    .shadow_lg()
                    .text_size(px(13.))
                    .text_color(rgb(0xF2F1F0))
                    .child(toast.text.clone()),
            )
            .into_any_element()
    }

    pub(super) fn render_confirm_delete(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let name = self.filename();
        let cancel = Button::new("delete-cancel")
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(rgb(0x3A3A3A).into())
                    .hover(rgb(0x4A4A4A).into())
                    .active(rgb(0x555555).into())
                    .foreground(rgb(0xFFFFFF).into()),
            )
            .rounded(px(6.))
            .h(px(34.))
            .px(px(18.))
            .label("取消")
            .on_click(cx.listener(|this, _, _, cx| {
                this.confirm_delete = false;
                cx.notify();
            }));
        let confirm = Button::new("delete-confirm")
            .custom(
                ButtonCustomVariant::new(cx)
                    .color(rgb(0xC42B1C).into())
                    .hover(rgb(0xD43A2A).into())
                    .active(rgb(0xB0261A).into())
                    .foreground(rgb(0xFFFFFF).into()),
            )
            .rounded(px(6.))
            .h(px(34.))
            .px(px(18.))
            .label("删除")
            .on_click(cx.listener(|this, _, _, cx| this.confirm_delete(cx)));

        div()
            .id("delete-backdrop")
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .bottom_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui_kit::hsla(0.0, 0.0, 0.0, 0.55))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.confirm_delete = false;
                    cx.notify();
                }),
            )
            .child(
                div()
                    .occlude()
                    .w(px(400.))
                    .p(px(22.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .rounded(px(10.))
                    .bg(rgb(0x2C2C2C))
                    .border_1()
                    .border_color(rgb(0x444444))
                    .shadow_lg()
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_semibold()
                            .text_color(rgb(0xF4F3F2))
                            .child("删除这张图片？"),
                    )
                    .child(
                        div()
                            .text_size(px(13.5))
                            .text_color(rgb(0xC9C8C7))
                            .child(format!("“{name}”将被永久删除，此操作无法撤销。")),
                    )
                    .child(
                        div()
                            .mt(px(6.))
                            .flex()
                            .justify_end()
                            .gap(px(10.))
                            .child(cancel)
                            .child(confirm),
                    ),
            )
            .into_any_element()
    }
}
