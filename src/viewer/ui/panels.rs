use super::*;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::{Div, ObjectFit, StyledImage, hsla, relative};

impl Viewer {
    pub(super) fn render_info_panel(
        &mut self,
        cx: &mut Context<Self>,
        overlay: bool,
        canvas_width: f32,
        canvas_height: f32,
        frost: Option<&BarFrost>,
    ) -> AnyElement {
        let path = self.current_path().cloned();
        let can_copy = path.is_some() && !self.strip_mode;
        let mut body = div()
            .flex_shrink_0()
            .px(px(20.))
            .pb(px(20.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .py(px(9.))
                    .child(info_action(
                        "info-copy",
                        IconName::Copy,
                        "复制路径",
                        can_copy,
                        cx.listener(|this, _, _, cx| this.copy_path(cx)),
                    ))
                    .child(info_action(
                        "info-location",
                        IconName::FolderOpen,
                        "打开位置",
                        path.is_some(),
                        cx.listener(|this, _, _, cx| {
                            if let Some(path) = this.current_path().cloned() {
                                cx.reveal_path(&path);
                            }
                        }),
                    )),
            )
            .child(div().h(px(1.)).flex_shrink_0().bg(hsla(0., 0., 1., 0.09)));

        if self.strip_mode {
            body = body.child(info_section(
                "长条阅读",
                format!(
                    "共 {} 张 · {:.0}%",
                    self.files.len(),
                    self.strip_effective_zoom() * 100.
                ),
            ));
        }
        if let Some(path) = path {
            let metadata = path.metadata().ok();
            let (w, h) = self.display_size();
            let filename = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            body = body.child(info_section("文件名", filename));
            if let Some(date) = metadata
                .as_ref()
                .and_then(|m| m.modified().ok())
                .and_then(|time| jiff::Timestamp::try_from(time).ok())
            {
                let local = date.to_zoned(jiff::tz::TimeZone::system());
                body = body.child(info_section(
                    "修改日期和时间",
                    local.strftime("%Y年%m月%d日  %H:%M").to_string(),
                ));
            }
            let mut size = div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(info_heading("大小信息"));
            if w > 0 && h > 0 && !self.strip_mode {
                size = size.child(div().text_size(px(13.)).child(format!("{w} × {h} 像素")));
            }
            if let Some(metadata) = metadata {
                size = size.child(div().text_size(px(13.)).child(format_bytes(metadata.len())));
            }
            body = body.child(size);
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(info_heading("源和文件夹位置"))
                    .child(
                        div()
                            .text_size(px(13.))
                            .text_color(rgb(TEXT_MUTED))
                            .child("此电脑"),
                    )
                    .child(
                        div().text_size(px(13.)).text_color(rgb(ACCENT)).child(
                            path.parent()
                                .map(|dir| dir.display().to_string())
                                .unwrap_or_default(),
                        ),
                    )
                    .child(
                        div().text_size(px(13.)).text_color(rgb(ACCENT)).child(
                            path.file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                        ),
                    ),
            );

            if !self.strip_mode {
                let source = self
                    .shown_path()
                    .and_then(|shown| self.images.get(&shown))
                    .and_then(|entry| entry.base.clone().or_else(|| entry.hd.clone()));
                let chart = source.and_then(|source| {
                    if self
                        .info_histogram
                        .as_ref()
                        .is_none_or(|(cached, _)| !std::sync::Arc::ptr_eq(cached, &source))
                    {
                        self.info_histogram = Some((source.clone(), rgb_histogram(&source)?));
                    }
                    self.info_histogram.as_ref().map(|(_, chart)| chart.clone())
                });
                body = body.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(info_heading("颜色直方图"))
                        .child(
                            div()
                                .h(px(120.))
                                .flex_shrink_0()
                                .rounded(px(6.))
                                .overflow_hidden()
                                .bg(hsla(0., 0., 1., 0.05))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(match chart {
                                    Some(chart) => img(chart)
                                        .size_full()
                                        .object_fit(ObjectFit::Fill)
                                        .into_any_element(),
                                    None => div()
                                        .text_size(px(12.))
                                        .text_color(rgb(TEXT_MUTED))
                                        .child("暂无颜色数据")
                                        .into_any_element(),
                                }),
                        ),
                );
            }
            if !self.ops.is_empty() {
                body = body.child(info_section("编辑", "有未保存的更改".into()));
            }
        } else {
            body = body.child(info_section("图片", "打开图片后查看文件详情".into()));
        }

        let top = if overlay { TOP_H + 10. } else { 10. };
        let bottom = if overlay { BOTTOM_H + 10. } else { 10. };
        let width = INFO_W.min(canvas_width * 0.92);
        let height = (canvas_height - top - bottom).max(1.);
        let left = canvas_width - 8. - width;
        // An absolutely positioned Img keeps its intrinsic size unless sized explicitly.
        let frost_width = (width - 2.).max(1.);
        let frost_height = (height - 2.).max(1.);
        let frost_rect = [left + 1., top + 1., frost_width, frost_height];
        // Reuse the last backdrop during scrolling. Sampling the blur on
        // the UI thread would otherwise create a new atlas image each frame.
        let moving = self.strip_mode
            && (self.strip_last_tick.is_some() || self.strip_drag.is_some() || self.strip_bar_drag);
        let backdrop = if moving {
            self.info_frost_cache
                .as_ref()
                .filter(|(key, _)| key.rect == frost_rect)
                .and_then(|(_, image)| image.clone())
        } else {
            frost.and_then(|frost| {
                let key = InfoFrostKey {
                    rect: frost_rect,
                    layers: frost
                        .layers
                        .iter()
                        .map(|layer| {
                            (
                                layer.image.id.0,
                                [layer.left, layer.top_window, layer.width, layer.height],
                            )
                        })
                        .collect(),
                };
                if self
                    .info_frost_cache
                    .as_ref()
                    .is_none_or(|(cached, _)| *cached != key)
                {
                    let [x, y, w, h] = frost_rect;
                    let previous = self
                        .info_frost_cache
                        .replace((key, info_frost(frost, x, y, w, h)));
                    if let Some((_, Some(image))) = previous {
                        cx.drop_image(image, None);
                    }
                }
                self.info_frost_cache
                    .as_ref()
                    .and_then(|(_, image)| image.clone())
            })
        };
        let solid = backdrop.is_none();
        div()
            .absolute()
            .right(px(8.))
            .top(px(top))
            .bottom(px(bottom))
            .w(px(INFO_W))
            .max_w(relative(0.92))
            .occlude()
            .flex()
            .flex_col()
            .rounded(px(10.))
            .bg(rgb(if solid { 0x252525 } else { 0x242424 }))
            .overflow_hidden()
            .when_some(backdrop, |panel, backdrop| {
                let size = backdrop.size(0);
                let dx = frost_width / (size.width.0 - 2) as f32;
                let dy = frost_height / (size.height.0 - 2) as f32;
                panel.child(
                    div()
                        .absolute()
                        .top(px(1.))
                        .left(px(1.))
                        .w(px(frost_width))
                        .h(px(frost_height))
                        .overflow_hidden()
                        .child(
                            img(backdrop)
                                .absolute()
                                .left(px(-dx))
                                .top(px(-dy))
                                .w(px(frost_width + 2. * dx))
                                .h(px(frost_height + 2. * dy))
                                .object_fit(ObjectFit::Fill),
                        ),
                )
            })
            .child(
                div()
                    .relative()
                    .rounded_t(px(9.))
                    .mx(px(1.))
                    .mt(px(1.))
                    .h(px(48.))
                    .flex_shrink_0()
                    .px(px(14.))
                    .bg(hsla(0., 0., 1., 0.05))
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .pl(px(6.))
                            .text_size(px(17.))
                            .font_semibold()
                            .child("信息"),
                    )
                    .child(self.icon_btn(
                        "info-close",
                        IconName::X,
                        "关闭信息面板",
                        true,
                        28.,
                        28.,
                        15.,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.info_open = false;
                            this.info_frost_cache = None;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h(px(0.))
                    .mx(px(3.))
                    .mb(px(4.))
                    .flex()
                    .flex_col()
                    .child(body)
                    .overflow_y_scrollbar()
                    .scroll_bounce(false)
                    .id("info-content"),
            )
            .into_any_element()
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
                    .hover(|style| style.bg(hsla(0., 0., 1., 0.05)))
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

fn info_heading(label: &'static str) -> Div {
    div()
        .text_size(px(14.))
        .font_semibold()
        .text_color(rgb(0xF2F1F0))
        .child(label)
}

fn info_section(label: &'static str, value: String) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .child(info_heading(label))
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgb(0xD5D3D0))
                .child(value),
        )
}

fn info_action(
    id: &'static str,
    icon: IconName,
    label: &'static str,
    enabled: bool,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    div()
        .id(id)
        .flex_1()
        .py(px(7.))
        .rounded(px(6.))
        .flex()
        .flex_col()
        .items_center()
        .gap(px(5.))
        .text_size(px(12.))
        .when(enabled, |el| {
            el.cursor_pointer()
                .hover(|s| s.bg(hsla(0., 0., 1., 0.09)))
                .on_click(handler)
        })
        .when(!enabled, |el| el.text_color(rgb(TEXT_MUTED)))
        .child(Icon::new(icon).size(px(16.)))
        .child(label)
        .into_any_element()
}

fn rgb_histogram(source: &RenderImage) -> Option<std::sync::Arc<RenderImage>> {
    let bytes = source.as_bytes(0)?;
    let mut bins = [[0u64; 256]; 4];
    for pixel in bytes
        .chunks_exact(4)
        .step_by((bytes.len() / 4 / 150_000).max(1))
    {
        let luma =
            (54 * u32::from(pixel[2]) + 183 * u32::from(pixel[1]) + 19 * u32::from(pixel[0])) / 256;
        bins[3][luma as usize] += u64::from(pixel[3]);
        for channel in 0..3 {
            bins[channel][pixel[2 - channel] as usize] += u64::from(pixel[3]);
        }
    }
    const WIDTH: u32 = 512;
    const HEIGHT: u32 = 220;
    const WEIGHTS: [f32; 5] = [1., 2., 3., 2., 1.];
    let curves = bins.map(|channel| {
        std::array::from_fn::<_, 256, _>(|index| {
            WEIGHTS
                .iter()
                .enumerate()
                .map(|(tap, weight)| {
                    let neighbor = (index as isize + tap as isize - 2).clamp(0, 255) as usize;
                    channel[neighbor] as f32 * weight
                })
                .sum::<f32>()
                / 9.
        })
    });
    let peak = curves.iter().flatten().copied().fold(1., f32::max);
    let colors = [
        [239, 87, 79],
        [106, 217, 119],
        [59, 166, 249],
        [169, 169, 169],
    ];
    let order = [3, 0, 1, 2];
    let mut chart = image::RgbaImage::new(WIDTH, HEIGHT);
    let baseline = HEIGHT as f32 - 3.;
    for x in 0..WIDTH {
        let sample = x as f32 * 255. / (WIDTH - 1) as f32;
        let bin = sample as usize;
        let fraction = sample.fract();
        let heights: [f32; 4] = std::array::from_fn(|channel| {
            let curve = &curves[channel];
            let level = curve[bin] * (1. - fraction) + curve[(bin + 1).min(255)] * fraction;
            // A large white or black peak should not flatten the remaining bins.
            (level / peak).sqrt() * (baseline - 8.)
        });
        for y in 0..HEIGHT {
            let mut alpha = if y as f32 == baseline { 0.20 } else { 0. };
            let mut color = [170. * alpha; 3];
            for outline in [false, true] {
                for channel in order {
                    let height = heights[channel];
                    if height == 0. {
                        continue;
                    }
                    let distance = y as f32 - (baseline - height);
                    let opacity = if outline {
                        (1.6 - distance.abs()).clamp(0., 1.) * 0.86
                    } else {
                        (distance + 0.5).clamp(0., 1.) * 0.22
                    } * height.min(1.);
                    for (value, source) in color.iter_mut().zip(colors[channel]) {
                        *value = *value * (1. - opacity) + source as f32 * opacity;
                    }
                    alpha = alpha * (1. - opacity) + opacity;
                }
            }
            if alpha > 0. {
                let [r, g, b] = color.map(|value| (value / alpha).round() as u8);
                chart.put_pixel(x, y, image::Rgba([r, g, b, (alpha * 255.).round() as u8]));
            }
        }
    }
    Some(dynamic_to_render_image(image::DynamicImage::ImageRgba8(
        chart,
    )))
}

fn info_frost(
    frost: &BarFrost,
    left: f32,
    top: f32,
    width: f32,
    height: f32,
) -> Option<std::sync::Arc<RenderImage>> {
    let mut chart = image::RgbaImage::from_pixel(
        (width / 4.).ceil() as u32,
        (height / 4.).ceil() as u32,
        image::Rgba([37, 37, 37, 255]),
    );
    let step_x = width / chart.width() as f32;
    let step_y = height / chart.height() as f32;
    let (columns, rows) = (chart.width() as usize, chart.height() as usize);
    let mut visible = false;
    for layer in &frost.layers {
        let bytes = layer.image.as_bytes(0)?;
        let size = layer.image.size(0);
        let stride = size.width.0 as usize;
        let (sw, sh) = (
            stride.saturating_sub(2),
            (size.height.0 as usize).saturating_sub(2),
        );
        if sw == 0 || sh == 0 || layer.width <= 0. || layer.height <= 0. {
            continue;
        }
        let sample_bound = |edge: f32, origin: f32, step: f32, limit: usize| {
            (((edge - origin) / step - 0.5).ceil() as usize).min(limit)
        };
        let x0 = sample_bound(layer.left, left, step_x, columns);
        let x1 = sample_bound(layer.left + layer.width, left, step_x, columns);
        let y0 = sample_bound(layer.top_window, top, step_y, rows);
        let y1 = sample_bound(layer.top_window + layer.height, top, step_y, rows);
        if x0 >= x1 || y0 >= y1 {
            continue;
        }
        let samples = chart
            .enumerate_rows_mut()
            .skip(y0)
            .take(y1 - y0)
            .flat_map(|(_, row)| row.skip(x0).take(x1 - x0));
        for (x, y, pixel) in samples {
            let u = (left + (x as f32 + 0.5) * step_x - layer.left) / layer.width;
            let v = (top + (y as f32 + 0.5) * step_y - layer.top_window) / layer.height;
            let sx = (u * sw as f32 - 0.5).clamp(0., (sw - 1) as f32);
            let sy = (v * sh as f32 - 0.5).clamp(0., (sh - 1) as f32);
            let (x0, y0) = (sx as usize, sy as usize);
            let fx = sx - x0 as f32;
            let fy = sy - y0 as f32;
            let mut alpha = 0.;
            let mut rgb = [0.; 3];
            for (row, wy) in [(y0, 1. - fy), ((y0 + 1).min(sh - 1), fy)] {
                for (col, wx) in [(x0, 1. - fx), ((x0 + 1).min(sw - 1), fx)] {
                    let offset = ((row + 1) * stride + col + 1) * 4;
                    if let Some(sample) = bytes.get(offset..offset + 4) {
                        let weight = wx * wy * f32::from(sample[3]) / 255.;
                        alpha += weight;
                        for channel in 0..3 {
                            rgb[channel] += f32::from(sample[2 - channel]) * weight;
                        }
                    }
                }
            }
            visible |= alpha > 0.;
            for channel in 0..3 {
                pixel[channel] =
                    (f32::from(pixel[channel]) * (1. - alpha) + rgb[channel]).round() as u8;
            }
        }
    }
    visible.then(|| {
        // Duplicate edge texels so linear filtering at the clip boundary
        // cannot sample another sprite in the shared Windows texture atlas.
        let (w, h) = chart.dimensions();
        let radius = 9.0_f32.min(width / 2.).min(height / 2.);
        let padded = image::RgbaImage::from_fn(w + 2, h + 2, |x, y| {
            let sx = x.saturating_sub(1).min(w - 1);
            let sy = y.saturating_sub(1).min(h - 1);
            let mut pixel = *chart.get_pixel(sx, sy);
            let cx = (sx as f32 + 0.5) * step_x;
            let cy = (sy as f32 + 0.5) * step_y;
            let dx = (radius - cx.min(width - cx)).max(0.);
            let dy = (radius - cy.min(height - cy)).max(0.);
            let coverage = (0.5 + (radius - dx.hypot(dy)) / step_x.max(step_y)).clamp(0., 1.);
            pixel[3] = (255. * coverage).round() as u8;
            pixel
        });
        dynamic_to_render_image(image::DynamicImage::ImageRgba8(padded))
    })
}
