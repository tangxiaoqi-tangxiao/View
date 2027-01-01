use super::*;

impl Viewer {
    /// Long-strip reading: every image of the folder stacked top to bottom in
    /// one continuous vertical page fitted to the canvas width, separated by
    /// `STRIP_PAGE_GAP`. Only images near the viewport are drawn/decoded; very
    /// tall images are rendered from vertically sliced GPU tiles. The title
    /// stays fixed while scrolling.
    pub(super) fn render_strip_canvas(
        &mut self,
        canvas: gpui_kit::Stateful<gpui_kit::Div>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.files.is_empty() {
            return canvas
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_size(px(15.))
                        .text_color(rgb(TEXT_MUTED))
                        .child("打开图片以开始"),
                )
                .into_any_element();
        }
        if !self.strip_dims_ready || self.strip_offsets.len() != self.files.len() + 1 {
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
                                .child("正在准备长条阅读…"),
                        ),
                )
                .into_any_element();
        }

        let width = self.strip_page_width();
        let page_left = self.strip_page_left();
        let height = self.canvas_h.max(1.0);
        let scale_factor = self.scale_factor.max(1.0);
        let need_px = (width * scale_factor).ceil().max(1.0) as u32;
        let bucket = need_px
            .div_ceil(STRIP_TARGET_BUCKET)
            .saturating_mul(STRIP_TARGET_BUCKET)
            .max(STRIP_TARGET_BUCKET)
            // Zoomed-in pages can be wider than any single GPU texture;
            // tiles stop at this width and are upscaled, the same way normal
            // mode caps its HD proxy at 6144px.
            .min(STRIP_MAX_TILE_W);
        let scroll = self.strip_scroll;
        let overscan = height * 0.75 + 240.0;
        let range_start = (scroll - overscan).max(0.0);
        let range_end = scroll + height + overscan;
        let count = self.files.len();
        let first = self
            .strip_offsets
            .partition_point(|&offset| offset <= range_start)
            .saturating_sub(1);
        let center_index = self.strip_index_at(scroll + height * 0.5);
        let mut center_pending = false;

        // Request tile sets: pages currently on screen first, then look-ahead
        // pages below and above the viewport. The number of concurrent decodes
        // is bounded so worker threads never starve rendering.
        let visible_lo = scroll;
        let visible_hi = scroll + height;
        let vis_start = self
            .strip_offsets
            .partition_point(|&offset| offset <= visible_lo)
            .saturating_sub(1);
        let mut request_list: Vec<usize> = Vec::new();
        let mut probe = vis_start;
        while probe < count {
            let top = self.strip_offsets[probe];
            if top > visible_hi {
                break;
            }
            let bottom = top + (self.strip_offsets[probe + 1] - top - STRIP_PAGE_GAP).max(1.0);
            if bottom >= visible_lo {
                request_list.push(probe);
            }
            probe += 1;
        }
        let visible_requests = request_list.len();
        request_list.sort_by_key(|&index| index.abs_diff(center_index));
        let ahead_hi = scroll + height * (1.0 + STRIP_PREFETCH_AHEAD_SCREENS) + 400.0;
        let mut ahead = probe;
        while ahead < count && self.strip_offsets[ahead] <= ahead_hi {
            request_list.push(ahead);
            ahead += 1;
        }
        let behind_lo = (scroll - height * STRIP_PREFETCH_BEHIND_SCREENS - 300.0).max(0.0);
        let mut behind = vis_start as isize - 1;
        while behind >= 0 {
            let page = behind as usize;
            let top = self.strip_offsets[page];
            let bottom = top + (self.strip_offsets[page + 1] - top - STRIP_PAGE_GAP).max(1.0);
            if bottom < behind_lo {
                break;
            }
            request_list.push(page);
            behind -= 1;
        }
        // Keep the next page ready during continuous scrolling. Dragging the
        // scrollbar can jump arbitrarily, so only decode visible pages then.
        let moving_up = self.strip_scroll_target < scroll || self.strip_drag_velocity < 0.0;
        request_list[visible_requests..].sort_by_key(|&index| {
            let above = index < vis_start;
            (above != moving_up, index.abs_diff(center_index))
        });
        let mut pending_total = self
            .strip_tiles
            .values()
            .filter(|entry| entry.pending)
            .count();
        for (order, index) in request_list.into_iter().enumerate() {
            if self.strip_dims.get(index).copied().flatten().is_none() {
                continue;
            }
            if order < visible_requests {
                if pending_total >= STRIP_MAX_JOBS {
                    continue;
                }
            } else if self.strip_bar_drag || pending_total > 0 {
                continue;
            }
            let path = self.files[index].clone();
            let was_pending = self
                .strip_tiles
                .get(&path)
                .map(|entry| entry.pending)
                .unwrap_or(false);
            self.ensure_strip_tiles(&path, bucket, cx);
            let now_pending = self
                .strip_tiles
                .get(&path)
                .map(|entry| entry.pending)
                .unwrap_or(false);
            if !was_pending && now_pending {
                pending_total += 1;
            }
        }

        let mut view = canvas;
        for index in first..count {
            let top = self.strip_offsets[index];
            if top >= range_end {
                break;
            }
            let page_height = (self.strip_offsets[index + 1] - top - STRIP_PAGE_GAP).max(1.0);
            let y = top - scroll;
            let path = self.files[index].clone();
            let dims = self.strip_dims.get(index).copied().flatten();
            let page: AnyElement = match dims {
                None => div()
                    .absolute()
                    .left(px(page_left))
                    .top(px(y))
                    .w(px(width))
                    .h(px(page_height))
                    .bg(rgb(0x1B1B1A))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                Icon::new(IconName::ImageOff)
                                    .size(px(32.))
                                    .text_color(rgb(0x5A5958)),
                            )
                            .child(
                                div()
                                    .text_size(px(13.))
                                    .text_color(rgb(TEXT_MUTED))
                                    .child("无法读取这张图片"),
                            ),
                    )
                    .into_any_element(),
                Some(_) => {
                    let decoded = self.strip_tiles.get(&path).and_then(|entry| {
                        entry.tiles.as_deref().map(|tiles| (tiles, entry.decoded_w))
                    });
                    match decoded {
                        Some((tiles, decoded_w)) if !tiles.is_empty() => {
                            let tile_scale = width / decoded_w.max(1) as f32;
                            // Page coordinates currently visible on screen (with
                            // a small margin); off-screen tiles are not added to
                            // the element tree, so they are never uploaded.
                            let view_min = -y - 48.0;
                            let view_max = -y + height + 48.0;
                            let mut page = div()
                                .absolute()
                                .left(px(page_left))
                                .top(px(y))
                                .w(px(width))
                                .h(px(page_height))
                                .overflow_hidden()
                                .bg(rgb(0x1B1B1A));
                            let step = (STRIP_TILE_MAX_H as f32 * tile_scale).max(0.5);
                            let first_tile = ((view_min / step).floor() as usize).min(tiles.len());
                            let end_tile = ((view_max / step).floor() as isize + 1)
                                .clamp(0, tiles.len() as isize)
                                as usize;
                            for tile_ix in first_tile..end_tile {
                                let tile_top = tile_ix as f32 * step;
                                let tile_h = if tile_ix + 1 == tiles.len() {
                                    (page_height - tile_top).max(0.5)
                                } else {
                                    step
                                };
                                page = page.child(
                                    img(tiles[tile_ix].clone())
                                        .absolute()
                                        .left(px(0.))
                                        .top(px(tile_top))
                                        .w(px(width))
                                        .h(px(tile_h)),
                                );
                            }
                            page.into_any_element()
                        }
                        _ => {
                            if index == center_index {
                                center_pending = true;
                            }
                            div()
                                .absolute()
                                .left(px(page_left))
                                .top(px(y))
                                .w(px(width))
                                .h(px(page_height))
                                .bg(rgb(0x1B1B1A))
                                .into_any_element()
                        }
                    }
                }
            };
            view = view.child(page);
        }

        let total = self.strip_total_h;
        let bar_alpha = self.strip_bar_alpha;
        if total > height + 0.5 && bar_alpha > 0.01 {
            let theme = gpui_kit::component::Theme::global(cx);
            let mut track_color = theme.scrollbar;
            let (track_top, track_h) = strip_bar_track(
                height,
                self.strip_bar_inset_top,
                self.strip_bar_inset_bottom,
            );
            let hovered = self.strip_bar_hover || self.strip_bar_drag;
            let bar_w = if hovered {
                STRIP_BAR_W_HOVER
            } else {
                STRIP_BAR_W
            };
            if hovered {
                track_color.a *= bar_alpha;
                view = view.child(
                    div()
                        .absolute()
                        .right(px(0.))
                        .top(px(track_top))
                        .w(px(STRIP_BAR_W_HOVER + 2. * STRIP_BAR_RIGHT))
                        .h(px(track_h))
                        .bg(track_color),
                );
            }
            let thumb_h = (height / total * track_h).clamp(28.0, track_h);
            let max_scroll = self.strip_max_scroll();
            let thumb_y = if max_scroll > 0.0 {
                (scroll / max_scroll).clamp(0.0, 1.0) * (track_h - thumb_h)
            } else {
                0.0
            };
            let mut thumb_color = if hovered {
                theme.scrollbar_thumb_hover
            } else {
                theme.scrollbar_thumb
            };
            thumb_color.a *= bar_alpha;
            view = view.child(
                div()
                    .absolute()
                    .right(px(STRIP_BAR_RIGHT))
                    .top(px(track_top + thumb_y))
                    .w(px(bar_w))
                    .h(px(thumb_h))
                    .rounded(theme.radius)
                    .bg(thumb_color),
            );
        }

        if center_pending {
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
                            .py(px(7.))
                            .rounded(px(8.))
                            .bg(rgb(0x2F2F2F))
                            .border_1()
                            .border_color(rgb(PANEL_BORDER))
                            .child(
                                Icon::new(IconName::LoaderCircle)
                                    .size(px(15.))
                                    .text_color(rgb(0xE8E7E6)),
                            )
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .text_color(rgb(0xE8E7E6))
                                    .child(format!("正在加载第 {} 张…", center_index + 1)),
                            ),
                    ),
            );
        }

        if self.strip_drag.is_some() {
            view = view.cursor_grabbing();
        }
        view.into_any_element()
    }
}
