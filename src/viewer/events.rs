use super::*;

impl Viewer {
    pub(super) fn on_key_down(
        &mut self,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keystroke = &ev.keystroke;
        let key = keystroke.key.as_str();
        let ctrl = keystroke.modifiers.control || keystroke.modifiers.platform;
        let shift = keystroke.modifiers.shift;

        if key == "escape" {
            if self.menu.is_some() {
                self.menu = None;
            } else if self.confirm_delete {
                self.confirm_delete = false;
            } else if window.is_fullscreen() {
                self.menu = None;
                self.fs_bars = false;
                window.toggle_fullscreen();
            } else if self.slideshow {
                self.stop_slideshow(cx);
                self.show_toast("已停止幻灯片放映", cx);
            } else if self.info_open {
                self.info_open = false;
            } else if self.strip_mode {
                self.exit_strip_mode(cx);
                return;
            }
            cx.notify();
            return;
        }

        if self.confirm_delete {
            return;
        }

        if ctrl && key.eq_ignore_ascii_case("o") {
            self.pick_file(cx);
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("s") {
            self.save_as(cx);
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("c") {
            self.copy_path(cx);
            return;
        }
        if ctrl && key.eq_ignore_ascii_case("r") {
            let op = if shift {
                EditOp::RotateLeft
            } else {
                EditOp::RotateRight
            };
            self.edit_op(op, cx);
            return;
        }
        if key == "f11" {
            self.toggle_fullscreen(window, cx);
            return;
        }
        if key == "f5" {
            self.toggle_slideshow(cx);
            return;
        }
        if !ctrl && key.eq_ignore_ascii_case("l") {
            self.toggle_strip_mode(cx);
            return;
        }

        if self.strip_mode {
            let page = (self.canvas_h * 0.88).max(120.0);
            match key {
                "up" => {
                    self.scroll_strip_by(-140.0, cx);
                    return;
                }
                "down" => {
                    self.scroll_strip_by(140.0, cx);
                    return;
                }
                "pageup" | "prior" => {
                    self.scroll_strip_by(-page, cx);
                    return;
                }
                "pagedown" | "next" => {
                    self.scroll_strip_by(page, cx);
                    return;
                }
                "space" => {
                    self.scroll_strip_by(if shift { -page } else { page }, cx);
                    return;
                }
                "home" => {
                    self.scroll_strip_to(0.0, cx);
                    return;
                }
                "end" => {
                    let max = self.strip_max_scroll();
                    self.scroll_strip_to(max, cx);
                    return;
                }
                "left" => {
                    self.jump_strip_page(-1, cx);
                    return;
                }
                "right" => {
                    self.jump_strip_page(1, cx);
                    return;
                }
                "delete" => {
                    self.show_toast("请先退出长条阅读再删除图片", cx);
                    return;
                }
                "tab" => {
                    self.info_open = !self.info_open;
                    cx.notify();
                    return;
                }
                // Width controls in long-strip reading.
                "0" => {
                    self.zoom_fit(cx);
                    return;
                }
                "1" => {
                    self.zoom_actual(cx);
                    return;
                }
                "=" | "+" => {
                    self.zoom_by(1.25, cx);
                    return;
                }
                "-" | "_" => {
                    self.zoom_by(0.8, cx);
                    return;
                }
                _ => return,
            }
        }

        match key {
            "left" | "up" => {
                if !self.files.is_empty() {
                    self.step(-1, cx);
                }
            }
            "right" | "down" => {
                if !self.files.is_empty() {
                    self.step(1, cx);
                }
            }
            "home" => self.go_to(0, cx),
            "end" => {
                if !self.files.is_empty() {
                    self.go_to(self.files.len() - 1, cx);
                }
            }
            "space" => {
                if self.files.len() > 1 {
                    self.step(if shift { -1 } else { 1 }, cx);
                }
            }
            "delete" => self.request_delete(cx),
            "0" => self.zoom_fit(cx),
            "1" => self.zoom_actual(cx),
            "=" | "+" => self.zoom_by(1.25, cx),
            "-" | "_" => self.zoom_by(0.8, cx),
            "tab" => {
                self.info_open = !self.info_open;
                cx.notify();
            }
            _ => {}
        }
    }

    pub(super) fn on_canvas_mouse_down(
        &mut self,
        ev: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle, cx);
        if self.strip_mode {
            let (lx, ly) = self.canvas_local(ev.position);
            if self.strip_max_scroll() > 0.0 && lx >= self.canvas_w - STRIP_BAR_HIT_W {
                self.strip_bar_drag = true;
                self.strip_bar_hover = true;
                self.touch_strip_bar();
                self.strip_drag = None;
                self.scroll_from_stripbar_y(ly, cx);
            } else {
                // Stop any running scroll animation where it currently is and
                // start dragging the content directly under the pointer.
                self.strip_scroll_target = self.strip_scroll;
                self.strip_last_tick = None;
                self.strip_drag = Some((ev.position, self.strip_scroll, self.strip_pan_x));
                self.strip_drag_velocity = 0.0;
                self.strip_drag_last = Some((std::time::Instant::now(), self.strip_scroll));
            }
            return;
        }
        if !self.has_image() {
            return;
        }
        let (w, h) = self.display_size();
        let z = self.effective_zoom();
        let pannable = w as f32 * z > self.canvas_w + 0.5 || h as f32 * z > self.canvas_h + 0.5;
        if pannable {
            self.pan_drag = Some((ev.position, self.pan_x, self.pan_y));
        }
    }

    /// Hover-to-reveal in fullscreen. Listening on the root (rather than only
    /// the canvas) means the bars also hide when the pointer moves over the
    /// info panel, and stay put while a menu is open so the menu is not
    /// orphaned under a hidden toolbar.
    pub(super) fn on_root_mouse_move(
        &mut self,
        ev: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.menu.is_some() {
            return;
        }
        if window.is_fullscreen() {
            // Dragging the scrollbar keeps the toolbar state frozen so the
            // track cannot jump under the pointer.
            if self.strip_mode && self.strip_bar_drag {
                return;
            }
            let vh = f32::from(window.viewport_size().height);
            let y = f32::from(ev.position.y);
            let x = f32::from(ev.position.x);
            // The right-edge scrollbar hot zone takes precedence over the
            // toolbar reveal zones: grabbing the thumb near the top / bottom
            // edge must not summon a toolbar over it.
            let scrollbar_zone = self.strip_mode
                && self.strip_max_scroll() > 0.0
                && x >= self.canvas_w - STRIP_BAR_HIT_W
                && x <= self.canvas_w + 1.0;
            let show = if scrollbar_zone {
                self.fs_bars
            } else {
                // Either edge reveals both toolbars together; the middle hides
                // both again.
                y <= TOP_H || y >= vh - BOTTOM_H
            };
            if show != self.fs_bars {
                self.fs_bars = show;
                cx.notify();
            }
        } else if self.fs_bars {
            self.fs_bars = false;
            cx.notify();
        }
    }

    /// The pointer left the window: drop the scrollbar hover so the bar can
    /// fade out instead of staying pinned by a stale hover state.
    pub(super) fn on_root_mouse_exit(
        &mut self,
        _ev: &MouseExitEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.strip_bar_hover = false;
        if self.strip_mode {
            self.touch_strip_bar();
            cx.notify();
        }
    }

    /// Window-wide pointer move handler for active drags (strip scrollbar,
    /// strip content, zoomed-image pan). Registered through
    /// `Window::on_mouse_event`, i.e. it is not tied to any hitbox, so an
    /// in-progress drag keeps following the pointer even when it leaves the
    /// window or passes over a floating toolbar / the info panel. A regular
    /// `on_mouse_move` only fires while its own hitbox is hovered, which made
    /// drags freeze as soon as the pointer left the window.
    pub(super) fn on_pointer_move(
        &mut self,
        ev: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.strip_mode {
            // Hovering the right-edge hot zone reveals and widens the overlay
            // scrollbar; leaving it lets the bar fade after the idle delay.
            // Only the actual track range counts, so the right end of a
            // floating toolbar does not keep the bar visible underneath it.
            let (lx, ly) = self.canvas_local(ev.position);
            let (track_top, track_h) = strip_bar_track(
                self.canvas_h.max(1.0),
                self.strip_bar_inset_top,
                self.strip_bar_inset_bottom,
            );
            let hover = self.strip_max_scroll() > 0.0
                && lx >= self.canvas_w - STRIP_BAR_HIT_W
                && lx <= self.canvas_w + 1.0
                && ly >= track_top - 2.0
                && ly <= track_top + track_h + 2.0;
            if hover != self.strip_bar_hover {
                self.strip_bar_hover = hover;
                self.touch_strip_bar();
                cx.notify();
            }
            if ev.pressed_button != Some(MouseButton::Left) {
                self.strip_drag = None;
                self.strip_bar_drag = false;
                return;
            }
            if self.strip_bar_drag {
                let (_, ly) = self.canvas_local(ev.position);
                self.scroll_from_stripbar_y(ly, cx);
                return;
            }
            if let Some((start, start_scroll, start_pan)) = self.strip_drag {
                let target = start_scroll - f32::from(ev.position.y - start.y);
                let clamped = target.clamp(0.0, self.strip_max_scroll());
                let now = std::time::Instant::now();
                if let Some((last_time, last_scroll)) = self.strip_drag_last {
                    let dt = (now - last_time).as_secs_f32();
                    if dt > 0.002 {
                        let instant = (clamped - last_scroll) / dt;
                        self.strip_drag_velocity = self.strip_drag_velocity * 0.55 + instant * 0.45;
                        self.strip_drag_last = Some((now, clamped));
                    }
                }
                self.strip_scroll = clamped;
                self.strip_scroll_target = clamped;
                // Drag horizontally too when the page is wider than the canvas.
                let limit = ((self.strip_page_width() - self.canvas_w) / 2.0).max(0.0);
                if limit > 0.0 {
                    self.strip_pan_x =
                        (start_pan + f32::from(ev.position.x - start.x)).clamp(-limit, limit);
                }
                self.strip_last_tick = None;
                cx.notify();
            }
            return;
        }
        let Some((start, pan_x, pan_y)) = self.pan_drag else {
            return;
        };
        if ev.pressed_button != Some(MouseButton::Left) {
            self.pan_drag = None;
            return;
        }
        self.pan_x = pan_x + f32::from(ev.position.x - start.x);
        self.pan_y = pan_y + f32::from(ev.position.y - start.y);
        self.clamp_pan();
        cx.notify();
    }

    pub(super) fn on_canvas_double_click(
        &mut self,
        position: Option<Point<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        if self.strip_mode {
            return;
        }
        if !self.has_image() {
            self.pick_file(cx);
            return;
        }
        if self.zoom.is_none() && (self.fit - 1.0).abs() < 0.0005 {
            return;
        }
        if self.zoom.is_none() {
            let anchor = position.map(|position| self.canvas_local(position));
            self.set_zoom_around(1.0, anchor, cx);
        } else {
            self.zoom_fit(cx);
        }
    }

    pub(super) fn on_scroll(&mut self, ev: &ScrollEvent, cx: &mut Context<Self>) {
        if self.strip_mode {
            if self.menu.is_some() {
                return;
            }
            let delta = ev.delta.pixel_delta(px(40.));
            let dx = f32::from(delta.x);
            let dy = f32::from(delta.y);
            if ev.modifiers.control || ev.modifiers.platform {
                // Ctrl + wheel zooms exactly like a plain wheel in normal
                // mode: same percentage scale, same step size.
                if dy.abs() > f32::EPSILON {
                    let steps = (dy.abs() / 50.0).clamp(0.35, 3.0);
                    let factor = 1.14_f32.powf(steps);
                    let old = self.strip_effective_zoom();
                    let new = if dy > 0.0 { old * factor } else { old / factor };
                    self.set_strip_zoom(new, cx);
                }
                return;
            }
            if ev.modifiers.shift && dx.abs() < f32::EPSILON {
                // Shift + wheel pans a page wider than the canvas sideways.
                if dy.abs() > f32::EPSILON {
                    self.pan_strip_by(dy, cx);
                }
                return;
            }
            if dx.abs() > f32::EPSILON {
                // Horizontal wheel / trackpad swipe.
                self.pan_strip_by(-dx, cx);
            }
            if dy.abs() > f32::EPSILON {
                // Same direction and distance as a web page: wheel down scrolls
                // toward the bottom, one notch ≈ 120px, animated smoothly.
                self.scroll_strip_by(-dy, cx);
            }
            return;
        }
        if !self.has_image() || self.menu.is_some() {
            return;
        }
        let delta = ev.delta.pixel_delta(px(40.));
        let dy = f32::from(delta.y);
        if dy.abs() < f32::EPSILON {
            return;
        }
        let steps = (dy.abs() / 50.0).clamp(0.35, 3.0);
        let factor = 1.14_f32.powf(steps);
        let old = self.effective_zoom();
        let new = if dy > 0.0 { old * factor } else { old / factor };
        // Anchor the zoom at the pointer so the pixel under the cursor stays put.
        let anchor = Some(self.canvas_local(ev.position));
        self.set_zoom_around(new, anchor, cx);
    }

    pub(super) fn on_pinch(&mut self, ev: &PinchEvent, cx: &mut Context<Self>) {
        if !self.has_image() || self.menu.is_some() {
            return;
        }
        let factor = (1.0 + ev.delta).clamp(0.5, 2.0);
        let old = self.effective_zoom();
        if self.strip_mode {
            // Pinch zooms the long strip on the same percentage scale.
            self.set_strip_zoom(old * factor, cx);
            return;
        }
        let anchor = Some(self.canvas_local(ev.position));
        self.set_zoom_around(old * factor, anchor, cx);
    }
}
