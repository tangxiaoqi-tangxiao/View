use super::*;

impl Viewer {
    pub(super) fn toggle_strip_mode(&mut self, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.exit_strip_mode(cx);
        } else {
            self.enter_strip_mode(cx);
        }
    }

    pub(super) fn enter_strip_mode(&mut self, cx: &mut Context<Self>) {
        if self.files.is_empty() {
            self.show_toast("请先打开图片", cx);
            return;
        }
        if self.strip_mode {
            return;
        }
        self.strip_mode = true;
        self.menu = None;
        self.confirm_delete = false;
        self.pan_drag = None;
        self.strip_drag = None;
        self.strip_bar_drag = false;
        // The bottom thumbnail strip and slideshow are not available while
        // reading the continuous long strip.
        self.stop_slideshow(cx);
        self.strip_open = false;
        self.strip_zoom = None;
        self.strip_pan_x = 0.0;
        self.strip_bar_alpha = 0.0;
        self.strip_bar_last_activity = None;
        self.strip_bar_hover = false;
        self.strip_bar_last_tick = None;
        self.zoom = None;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.ops.clear();
        self.display_path = None;
        self.editing = false;
        self.edit_token += 1;
        self.strip_layout_w = 0.0;
        self.strip_total_h = 0.0;
        self.strip_scroll = 0.0;
        self.strip_scroll_target = 0.0;
        self.strip_last_tick = None;
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
        self.show_toast("长条阅读：滚轮上下滚动 · L 或 Esc 退出", cx);
        self.begin_strip(cx);
        cx.notify();
    }

    pub(super) fn exit_strip_mode(&mut self, cx: &mut Context<Self>) {
        if !self.strip_mode {
            return;
        }
        // Leaving long mode shows the image that was in the middle of the screen.
        let focus = if self.strip_dims_ready && !self.files.is_empty() {
            self.strip_index_at(self.strip_scroll + self.canvas_h * 0.5)
        } else {
            self.index.min(self.files.len().saturating_sub(1))
        };
        self.strip_mode = false;
        self.menu = None;
        self.confirm_delete = false;
        self.strip_drag = None;
        self.strip_bar_drag = false;
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
        self.strip_scroll = 0.0;
        self.strip_scroll_target = 0.0;
        self.strip_zoom = None;
        self.strip_pan_x = 0.0;
        self.strip_bar_alpha = 0.0;
        self.strip_bar_last_activity = None;
        self.strip_bar_hover = false;
        self.strip_bar_last_tick = None;
        self.strip_last_tick = None;
        self.strip_total_h = 0.0;
        self.strip_layout_w = 0.0;
        self.strip_dims_ready = false;
        self.strip_dims.clear();
        self.strip_widest_page = 0;
        self.strip_offsets.clear();
        self.strip_dims_token += 1;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.zoom = None;
        self.prune_strip_tiles();
        if self.files.is_empty() {
            self.index = 0;
            self.image_size = (0, 0);
            self.error = None;
            cx.notify();
        } else {
            self.apply_index(focus, cx);
        }
    }

    /// Read the display dimensions of every image in the folder on a worker
    /// thread, then build the continuous strip layout.
    pub(super) fn begin_strip(&mut self, cx: &mut Context<Self>) {
        self.strip_dims_ready = false;
        self.strip_dims.clear();
        self.strip_widest_page = 0;
        self.strip_offsets.clear();
        self.strip_total_h = 0.0;
        self.strip_layout_w = 0.0;
        self.strip_scroll = 0.0;
        self.strip_scroll_target = 0.0;
        self.strip_zoom = None;
        self.strip_pan_x = 0.0;
        self.strip_last_tick = None;
        self.strip_drag = None;
        self.strip_bar_drag = false;
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
        self.strip_dims_token += 1;
        let token = self.strip_dims_token;
        let files = self.files.clone();
        cx.spawn(async move |this, cx| {
            let dims = cx
                .background_spawn(async move {
                    files
                        .iter()
                        .map(|path| read_oriented_dimensions(path).ok())
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.strip_dims_token != token || !this.strip_mode {
                    return;
                }
                this.strip_widest_page = dims.iter().flatten().map(|&(w, _)| w).max().unwrap_or(0);
                this.strip_dims = dims;
                this.strip_dims_ready = true;
                if this.index >= this.files.len() {
                    this.index = 0;
                }
                this.rebuild_strip_layout(true);
                this.prune_strip_tiles();
                cx.notify();
            });
        })
        .detach();
    }

    /// Natural pixel width that defines "100%" for the whole strip: the
    /// widest page in the folder (all pages share one display width, so the
    /// widest one is the natural reference; usually every page has the same
    /// width, e.g. webtoon strips).
    pub(super) fn strip_ref_width(&self) -> f32 {
        let widest = self.strip_widest_page;
        if widest > 0 {
            widest as f32
        } else {
            self.image_size.0.max(1) as f32
        }
    }

    /// Fit-width zoom: canvas width / reference width, capped at 1.0 (small
    /// pages are not upscaled at fit, same as normal mode's "适应窗口").
    pub(super) fn strip_fit(&self) -> f32 {
        strip_fit_zoom(self.canvas_w.max(1.0), self.strip_ref_width())
    }

    /// Effective zoom of long-strip reading, in the same unit as normal mode
    /// (`1.0` = 100% = actual pixels): `strip_zoom` clamped to
    /// `MIN_ZOOM..=MAX_ZOOM`, or the fit-width zoom when `strip_zoom` is
    /// `None`.
    pub(super) fn strip_effective_zoom(&self) -> f32 {
        let fit = self.strip_fit();
        self.strip_zoom
            .map(|z| z.clamp(MIN_ZOOM, MAX_ZOOM))
            .unwrap_or(fit)
    }

    /// Display width of every strip page: `reference width × zoom`.
    pub(super) fn strip_page_width(&self) -> f32 {
        (self.strip_ref_width() * self.strip_effective_zoom()).max(1.0)
    }

    /// Left edge of the strip pages in canvas coordinates. Pages are centred
    /// when narrower than the canvas; when wider, `strip_pan_x` shifts them
    /// between the two extremes (0 = centre).
    pub(super) fn strip_page_left(&self) -> f32 {
        (self.canvas_w - self.strip_page_width()) / 2.0 + self.strip_pan_x
    }

    pub(super) fn clamp_strip_pan(&mut self) {
        let limit = ((self.strip_page_width() - self.canvas_w) / 2.0).max(0.0);
        self.strip_pan_x = self.strip_pan_x.clamp(-limit, limit);
        if self.strip_pan_x.abs() < 0.01 {
            self.strip_pan_x = 0.0;
        }
    }

    /// Change the long-strip zoom (1.0 = 100% = actual pixels, same scale as
    /// normal mode; range `MIN_ZOOM..=MAX_ZOOM`, which allows zooming out
    /// below the fit-width zoom). The page rebuild keeps the point at the
    /// viewport centre anchored.
    pub(super) fn set_strip_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        if !self.strip_mode {
            return;
        }
        let fit = self.strip_fit();
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        // Snap to the fit-width state so the fit menu item / label line up.
        let next = if (zoom - fit).abs() < 0.0005 {
            None
        } else {
            Some(zoom)
        };
        if next == self.strip_zoom {
            return;
        }
        self.strip_zoom = next;
        self.clamp_strip_pan();
        if self.strip_dims_ready {
            self.rebuild_strip_layout(false);
        }
        self.touch_strip_bar();
        cx.notify();
    }

    pub(super) fn strip_zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        let zoom = self.strip_effective_zoom() * factor;
        self.set_strip_zoom(zoom, cx);
    }

    /// Pan a page wider than the canvas horizontally (wheel / Shift+wheel).
    pub(super) fn pan_strip_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        if !self.strip_mode || delta.abs() < f32::EPSILON {
            return;
        }
        let before = self.strip_pan_x;
        self.strip_pan_x += delta;
        self.clamp_strip_pan();
        if (self.strip_pan_x - before).abs() > 0.001 {
            self.touch_strip_bar();
            cx.notify();
        }
    }

    /// Recompute page tops for the continuous strip at the current page
    /// width (`strip_page_width` = reference width × effective zoom). Pages
    /// are fitted to that width and separated by `STRIP_PAGE_GAP`. When the
    /// width changes (resize / zoom) the point under the viewport centre stays
    /// put.
    pub(super) fn rebuild_strip_layout(&mut self, to_current: bool) {
        let width = self.strip_page_width();
        let old_max = self.strip_max_scroll();
        let old_scroll = self.strip_scroll;
        let old_offsets = std::mem::take(&mut self.strip_offsets);
        let old_focus = if old_offsets.len() == self.files.len() + 1 {
            let mut best = 0usize;
            let mut best_dist = f32::MAX;
            let probe = old_scroll + self.canvas_h * 0.5;
            for index in 0..self.files.len() {
                let top = old_offsets[index];
                let bottom = old_offsets[index + 1];
                let dist = if probe < top {
                    top - probe
                } else if probe > bottom {
                    probe - bottom
                } else {
                    0.0
                };
                if dist < best_dist {
                    best_dist = dist;
                    best = index;
                }
            }
            if old_scroll > 0.0 {
                let top = old_offsets[best];
                let span = (old_offsets[best + 1] - top - STRIP_PAGE_GAP).max(1.0);
                Some((best, ((probe - top) / span).clamp(0.0, 1.0)))
            } else {
                None
            }
        } else {
            None
        };
        let (offsets, total) =
            strip_prefix_offsets(&self.strip_dims, self.files.len(), width, STRIP_PAGE_GAP);
        self.strip_offsets = offsets;
        self.strip_total_h = total;
        self.strip_layout_w = width;
        self.clamp_strip_pan();
        if to_current {
            self.strip_scroll = self.strip_offsets.get(self.index).copied().unwrap_or(0.0);
        } else if let Some((focus, fraction)) = old_focus {
            let top = self.strip_offsets.get(focus).copied().unwrap_or(0.0);
            let height =
                (self.strip_offsets.get(focus + 1).copied().unwrap_or(top) - top - STRIP_PAGE_GAP)
                    .max(1.0);
            self.strip_scroll =
                (top + fraction * height - self.canvas_h * 0.5).clamp(0.0, self.strip_max_scroll());
        } else if old_max > 0.0 {
            self.strip_scroll = (old_scroll / old_max).clamp(0.0, 1.0) * self.strip_max_scroll();
        } else {
            self.strip_scroll = 0.0;
        }
        self.strip_scroll = self.strip_scroll.clamp(0.0, self.strip_max_scroll());
        self.strip_scroll_target = self.strip_scroll;
        self.strip_last_tick = None;
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
    }

    pub(super) fn strip_index_at(&self, y: f32) -> usize {
        strip_index_for(&self.strip_offsets, self.strip_total_h, self.files.len(), y)
    }

    /// Scroll to the top of image `index` inside the strip (thumbnail strip
    /// navigation). Stays in long-strip mode; does not change the title.
    pub(super) fn jump_strip_to(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.files.len() || self.strip_offsets.len() != self.files.len() + 1 {
            return;
        }
        self.index = index;
        let target = self.strip_offsets[index];
        self.scroll_strip_to(target, cx);
    }

    /// Scroll to the previous / next image's top edge inside the strip.
    pub(super) fn jump_strip_page(&mut self, delta: isize, cx: &mut Context<Self>) {
        let count = self.files.len();
        if count == 0 || !self.strip_dims_ready {
            return;
        }
        let current = self.strip_index_at(self.strip_scroll + self.canvas_h * 0.5) as isize;
        let target = (current + delta).clamp(0, count as isize - 1) as usize;
        self.jump_strip_to(target, cx);
    }

    pub(super) fn strip_max_scroll(&self) -> f32 {
        (self.strip_total_h - self.canvas_h).max(0.0)
    }

    /// Jump immediately (used while dragging the scrollbar).
    pub(super) fn set_strip_scroll(&mut self, scroll: f32, cx: &mut Context<Self>) {
        let clamped = scroll.clamp(0.0, self.strip_max_scroll());
        self.strip_scroll = clamped;
        self.strip_scroll_target = clamped;
        self.strip_last_tick = None;
        self.touch_strip_bar();
        cx.notify();
    }

    /// Begin or retarget the smooth scroll animation.
    pub(super) fn begin_strip_scroll_animation(&mut self, target: f32) {
        let max = self.strip_max_scroll();
        self.strip_scroll_target = target.clamp(0.0, max);
        if self.strip_last_tick.is_none() {
            // A tiny head start so the very first frame already shows motion.
            self.strip_last_tick = Some(std::time::Instant::now() - Duration::from_millis(8));
        }
        self.touch_strip_bar();
    }

    /// Smoothly scroll by `delta` pixels, like a browser wheel / keyboard step.
    pub(super) fn scroll_strip_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let max = self.strip_max_scroll();
        let target = (self.strip_scroll_target + delta).clamp(0.0, max);
        if (target - self.strip_scroll_target).abs() < 0.01
            && (target - self.strip_scroll).abs() < 0.5
        {
            return;
        }
        self.begin_strip_scroll_animation(target);
        cx.notify();
    }

    /// Smoothly scroll to an absolute position (Home / End, thumbnail jumps).
    pub(super) fn scroll_strip_to(&mut self, target: f32, cx: &mut Context<Self>) {
        let target = target.clamp(0.0, self.strip_max_scroll());
        if (target - self.strip_scroll).abs() < 0.5 {
            self.strip_scroll = target;
            self.strip_scroll_target = target;
            self.strip_last_tick = None;
            cx.notify();
            return;
        }
        self.begin_strip_scroll_animation(target);
        cx.notify();
    }

    /// Advance the smooth scroll once per rendered frame. Called from `render`
    /// before building the element tree; schedules the next animation frame
    /// through the window so motion is locked to the display refresh instead
    /// of a background timer.
    pub(super) fn advance_strip_scroll(&mut self, window: &mut Window) {
        if !self.strip_mode {
            self.strip_last_tick = None;
            return;
        }
        let max = self.strip_max_scroll();
        let target = self.strip_scroll_target.clamp(0.0, max);
        self.strip_scroll_target = target;
        let diff = target - self.strip_scroll;
        if diff.abs() < 0.35 {
            self.strip_scroll = target;
            self.strip_last_tick = None;
            return;
        }
        let now = std::time::Instant::now();
        let dt = self
            .strip_last_tick
            .map(|last| (now - last).as_secs_f32())
            .unwrap_or(1.0 / 60.0);
        self.strip_last_tick = Some(now);
        self.strip_scroll = ease_scroll_toward(self.strip_scroll, target, dt).clamp(0.0, max);
        // Keep the scrollbar visible while the content is still gliding.
        self.touch_strip_bar();
        window.request_animation_frame();
    }

    /// Finish a content drag. A quick flick keeps coasting briefly, the same
    /// way a touch-scrolled web page does.
    pub(super) fn end_strip_drag(&mut self, cx: &mut Context<Self>) {
        self.strip_bar_drag = false;
        self.touch_strip_bar();
        if self.strip_drag.take().is_none() {
            return;
        }
        let stale = self
            .strip_drag_last
            .map(|(time, _)| time.elapsed().as_secs_f32() > 0.08)
            .unwrap_or(true);
        let velocity = if stale { 0.0 } else { self.strip_drag_velocity };
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
        if velocity.abs() > 120.0 && self.strip_mode {
            let target = (self.strip_scroll + velocity * STRIP_DRAG_MOMENTUM)
                .clamp(0.0, self.strip_max_scroll());
            if (target - self.strip_scroll).abs() > 0.5 {
                self.begin_strip_scroll_animation(target);
                cx.notify();
            }
        }
    }

    pub(super) fn scroll_from_stripbar_y(&mut self, y: f32, cx: &mut Context<Self>) {
        let canvas_h = self.canvas_h.max(1.0);
        let (track_top, track_h) = strip_bar_track(
            canvas_h,
            self.strip_bar_inset_top,
            self.strip_bar_inset_bottom,
        );
        let max_scroll = self.strip_max_scroll();
        if max_scroll <= 0.0 || self.strip_total_h <= 0.0 {
            return;
        }
        let thumb_h = (canvas_h / self.strip_total_h * track_h).clamp(28.0, track_h);
        let travel = (track_h - thumb_h).max(1.0);
        let ratio = ((y - track_top - thumb_h / 2.0) / travel).clamp(0.0, 1.0);
        self.set_strip_scroll(ratio * max_scroll, cx);
    }

    /// Mark recent activity on the long strip so the overlay scrollbar fades
    /// in and stays fully visible for `STRIP_BAR_IDLE_DELAY` seconds.
    pub(super) fn touch_strip_bar(&mut self) {
        self.strip_bar_last_activity = Some(std::time::Instant::now());
    }

    /// Advance the overlay scrollbar fade by one frame (called from `render`
    /// before building the element tree). The bar is fully shown while hovered
    /// / dragged or within the idle delay after the last scroll activity, then
    /// fades out completely to 0; animation frames are requested only while
    /// the opacity is changing or the idle delay is still pending.
    pub(super) fn advance_strip_bar(&mut self, window: &mut Window) {
        if !self.strip_mode {
            self.strip_bar_alpha = 0.0;
            self.strip_bar_last_tick = None;
            return;
        }
        let now = std::time::Instant::now();
        let idle_secs = self
            .strip_bar_last_activity
            .map(|time| now.saturating_duration_since(time).as_secs_f32());
        let pinned = self.strip_bar_hover || self.strip_bar_drag;
        let target = strip_bar_target(pinned, idle_secs);
        let waiting_idle = target > 0.5 && !pinned;
        let dt = self
            .strip_bar_last_tick
            .map(|last| now.saturating_duration_since(last).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .clamp(0.0, 0.1);
        let next = ease_strip_bar_alpha(self.strip_bar_alpha, target, dt);
        let fading = (next - target).abs() > 0.0005;
        self.strip_bar_alpha = next;
        if fading || waiting_idle {
            self.strip_bar_last_tick = Some(now);
            window.request_animation_frame();
        } else {
            self.strip_bar_last_tick = None;
        }
    }

    pub(super) fn ensure_strip_tiles(&mut self, path: &Path, bucket: u32, cx: &mut Context<Self>) {
        self.strip_access += 1;
        let stamp = self.strip_access;
        let key = path.to_path_buf();
        let entry = self.strip_tiles.entry(key.clone()).or_default();
        entry.last_used = stamp;
        if entry.pending {
            return;
        }
        if entry.tiles.is_some() && entry.bucket >= bucket {
            return;
        }
        if entry.failed && entry.bucket >= bucket {
            return;
        }
        entry.pending = true;
        entry.failed = false;
        entry.bucket = bucket;
        cx.spawn(async move |this, cx| {
            let job_path = key.clone();
            let result = cx
                .background_spawn(async move { decode_strip_tiles(&job_path, bucket) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.finish_strip_tiles(&key, result, cx);
            });
        })
        .detach();
    }

    pub(super) fn finish_strip_tiles(
        &mut self,
        path: &Path,
        result: Result<StripDecoded, String>,
        cx: &mut Context<Self>,
    ) {
        let entry = self.strip_tiles.entry(path.to_path_buf()).or_default();
        entry.pending = false;
        match result {
            Ok(decoded) => {
                entry.tiles = Some(decoded.tiles);
                entry.decoded_w = decoded.decoded_w;
                entry.blur = decoded.blur;
                entry.failed = false;
            }
            Err(_) => {
                entry.failed = true;
            }
        }
        if self.strip_mode {
            cx.notify();
            self.prune_strip_tiles();
        }
    }

    /// Keep strip tiles near the viewport; other cached images are dropped once
    /// they exceed the extra-cache budget.
    pub(super) fn prune_strip_tiles(&mut self) {
        let count = self.files.len();
        if count == 0 {
            return;
        }
        let mut keep: HashSet<PathBuf> = HashSet::new();
        if self.strip_dims_ready && self.strip_offsets.len() == count + 1 {
            let low =
                (self.strip_scroll - self.canvas_h * (STRIP_PREFETCH_BEHIND_SCREENS + 0.6) - 400.0)
                    .max(0.0);
            let high = self.strip_scroll
                + self.canvas_h * (1.0 + STRIP_PREFETCH_AHEAD_SCREENS + 0.7)
                + 500.0;
            let start = self
                .strip_offsets
                .partition_point(|&offset| offset <= low)
                .saturating_sub(1);
            for index in start..count {
                if self.strip_offsets[index] > high {
                    break;
                }
                keep.insert(self.files[index].clone());
            }
        }
        if let Some(path) = self.current_path() {
            keep.insert(path.clone());
        }
        let mut candidates: Vec<(PathBuf, u64)> = self
            .strip_tiles
            .iter()
            .filter(|(path, entry)| !keep.contains(*path) && !entry.pending)
            .map(|(path, entry)| (path.clone(), entry.last_used))
            .collect();
        candidates.sort_by(|a, b| b.1.cmp(&a.1));
        let mut extra_bytes = 0usize;
        let mut extra_entries = 0usize;
        let mut to_remove = Vec::new();
        for (path, _) in candidates {
            let bytes = self
                .strip_tiles
                .get(&path)
                .map(|entry| entry.bytes())
                .unwrap_or(0);
            if extra_entries < STRIP_EXTRA_ENTRIES
                && extra_bytes + bytes <= STRIP_EXTRA_BUDGET_BYTES
            {
                extra_entries += 1;
                extra_bytes += bytes;
            } else {
                to_remove.push(path);
            }
        }
        for path in to_remove {
            self.strip_tiles.remove(&path);
        }
    }

    pub(super) fn reset_strip_state(&mut self) {
        self.strip_mode = false;
        self.strip_dims_ready = false;
        self.strip_dims.clear();
        self.strip_widest_page = 0;
        self.strip_offsets.clear();
        self.strip_dims_token += 1;
        self.strip_total_h = 0.0;
        self.strip_layout_w = 0.0;
        self.strip_scroll = 0.0;
        self.strip_scroll_target = 0.0;
        self.strip_zoom = None;
        self.strip_pan_x = 0.0;
        self.strip_bar_alpha = 0.0;
        self.strip_bar_last_activity = None;
        self.strip_bar_hover = false;
        self.strip_bar_last_tick = None;
        self.strip_last_tick = None;
        self.strip_drag = None;
        self.strip_bar_drag = false;
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
    }

    /// Fixed title shown while long-strip reading: folder name + image count.
    pub(super) fn strip_title(&self) -> String {
        let count = self.files.len();
        let folder = self
            .current_path()
            .and_then(|path| path.parent())
            .and_then(|dir| dir.file_name())
            .map(|name| name.to_string_lossy().into_owned());
        match folder {
            Some(folder) => format!("{folder} · 长条阅读 · 共 {count} 张"),
            None => format!("长条阅读 · 共 {count} 张"),
        }
    }
}
