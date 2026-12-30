use super::*;

impl Render for Viewer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let fullscreen = window.is_fullscreen();
        self.scale_factor = window.scale_factor().max(1.0);
        let viewport = window.viewport_size();
        let vw = f32::from(viewport.width);
        let vh = f32::from(viewport.height);
        let cw = vw.max(1.0);
        if !self.has_image() {
            self.info_open = false;
            self.strip_open = false;
        }
        let strip_visible = !fullscreen && self.strip_open && self.can_show_thumbnails();
        let fit_ch = (vh
            - if fullscreen { 0.0 } else { TOP_H + BOTTOM_H }
            - if strip_visible { STRIP_H } else { 0.0 })
        .max(1.0);
        let fit = if self.has_image() {
            let (w, h) = self.display_size();
            ((cw - 24.0).max(1.0) / w as f32)
                .min((fit_ch - 24.0).max(1.0) / h as f32)
                .min(1.0)
                .max(MIN_ZOOM)
        } else {
            1.0
        };
        // Leaving fullscreen by any route (Esc, F11, system) clears the reveal
        // flag so the bars do not reappear the next time fullscreen is entered.
        if !fullscreen && self.fs_bars {
            self.fs_bars = false;
        }
        let fs_bars = fullscreen && self.fs_bars;
        // Windowed mode always gives the canvas the whole window and lets the
        // toolbars float over it (the only exception is while the bottom
        // thumbnail strip is open, where the canvas sits between the bars).
        // There is no layout switch while zooming: the bars keep their solid
        // colour, and the frosted glass is painted pixel-by-pixel wherever
        // visible image content really lies behind a bar, so it appears and
        // grows continuously as the image is zoomed or panned under them.
        // Fullscreen always has a full-window canvas too; its bars are revealed
        // together by hovering the top or bottom edge.
        let floating = !strip_visible;
        // Keep the long-strip scrollbar clear of the toolbars whenever the
        // canvas runs underneath them (windowed floating layout and fullscreen).
        self.canvas_under_bars = floating;
        // Scrollbar track insets: windowed floating toolbars are always on
        // screen, so reserve them; in fullscreen the bars only exist while
        // revealed by hovering an edge — otherwise the auto-hiding scrollbar
        // runs nearly edge to edge. The solid-bar layout with the thumbnail
        // strip open already puts the canvas between the bars.
        let (bar_inset_top, bar_inset_bottom) = if fullscreen {
            if fs_bars {
                (TOP_H, BOTTOM_H)
            } else {
                (0.0, 0.0)
            }
        } else if self.canvas_under_bars {
            (TOP_H, BOTTOM_H)
        } else {
            (0.0, 0.0)
        };
        self.strip_bar_inset_top = bar_inset_top;
        self.strip_bar_inset_bottom = bar_inset_bottom;
        let ch = if floating { vh.max(1.0) } else { fit_ch };
        if (self.canvas_w - cw).abs() > 0.01
            || (self.canvas_h - ch).abs() > 0.01
            || (self.fit - fit).abs() > 0.0001
        {
            self.canvas_w = cw;
            self.canvas_h = ch;
            self.fit = fit;
            // Keep the absolute zoom (percent) across resizes / image switches,
            // just like long-strip does. Only drop back to the fit state when
            // the user zoom now coincides with the fit zoom, or clamp it to the
            // 2% minimum (zooms below fit are legitimate zoomed-out views).
            if let Some(z) = self.zoom {
                let min_z = MIN_ZOOM;
                if (z - fit).abs() < 0.0005 && fit >= min_z {
                    self.zoom = None;
                } else if z < min_z {
                    self.zoom = Some(min_z);
                }
            }
            self.clamp_pan();
        }

        if self.strip_mode && self.strip_dims_ready {
            // When a resize makes the user zoom coincide with the fit-width
            // zoom, drop back to the fit state ("适合宽度"). Zooms below fit
            // are legitimate (narrower centred pages) and stay as they are.
            let fit = self.strip_fit();
            if self.strip_zoom.is_some_and(|z| (z - fit).abs() < 0.0005) {
                self.strip_zoom = None;
            }
            if (self.strip_layout_w - self.strip_page_width()).abs() > 0.5 {
                self.clamp_strip_pan();
                self.rebuild_strip_layout(false);
            }
        }
        if self.strip_mode {
            self.advance_strip_scroll(window);
            self.advance_strip_bar(window);
        }

        // Frosted-glass toolbar layer: tiny pre-tinted blurred copies of the
        // image, drawn only where visible image pixels are behind the bars.
        let frost: Option<BarFrost> =
            if self.info_open || (!strip_visible && (!fullscreen || fs_bars)) {
                if self.strip_mode {
                    let mut layers: Vec<FrostLayer> = Vec::new();
                    if self.strip_dims_ready && self.strip_offsets.len() == self.files.len() + 1 {
                        let page_w = self.strip_page_width();
                        let page_left = self.strip_page_left();
                        let view_top = self.strip_scroll;
                        let view_bottom = self.strip_scroll + vh;
                        let first = self
                            .strip_offsets
                            .partition_point(|&offset| offset <= view_top)
                            .saturating_sub(1);
                        for index in first..self.files.len() {
                            let top = self.strip_offsets[index];
                            if top > view_bottom {
                                break;
                            }
                            let page_height =
                                (self.strip_offsets[index + 1] - top - STRIP_PAGE_GAP).max(1.0);
                            if top + page_height < view_top {
                                continue;
                            }
                            let blur = self
                                .strip_tiles
                                .get(&self.files[index])
                                .and_then(|entry| entry.blur.clone());
                            if let Some(image) = blur {
                                layers.push(FrostLayer {
                                    image,
                                    left: page_left,
                                    top_window: top - self.strip_scroll,
                                    width: page_w,
                                    height: page_height,
                                });
                            }
                        }
                    }
                    if layers.is_empty() {
                        None
                    } else {
                        Some(BarFrost {
                            layers,
                            canvas_w: cw,
                            window_h: vh,
                        })
                    }
                } else {
                    self.shown_path()
                        .and_then(|path| self.images.get(&path))
                        .and_then(|entry| entry.blur.clone())
                        .map(|blur| {
                            let (w, h) = self.display_size();
                            let z = self.effective_zoom();
                            let width = w as f32 * z;
                            let height = h as f32 * z;
                            let center_x = cw / 2.0 + self.pan_x;
                            let center_y = ch / 2.0 + self.pan_y;
                            BarFrost {
                                layers: vec![FrostLayer {
                                    image: blur,
                                    left: center_x - width / 2.0,
                                    top_window: center_y - height / 2.0,
                                    width,
                                    height,
                                }],
                                canvas_w: cw,
                                window_h: vh,
                            }
                        })
                }
            } else {
                None
            };

        // Once the display gets big enough that the cached proxy would look
        // soft, decode a higher resolution copy in the background.
        if !self.strip_mode && self.has_image() && !self.editing {
            if let Some(shown) = self.shown_path() {
                let zoom = self.effective_zoom();
                let (original_w, original_h) = self.image_size;
                let needed_edge = (original_w as f32 * zoom).max(original_h as f32 * zoom) * 1.12;
                let original_long = original_w.max(original_h);
                // Vectors (SVG) have no fixed pixel resolution: they can be
                // re-rasterized up to MAX_ZOOM × their intrinsic size (capped at
                // HD_MAX_EDGE), so allow HD even when the base raster is larger
                // than the intrinsic size.
                let target_edge = if is_svg_path(&shown) {
                    ((original_long as f32 * MAX_ZOOM).ceil() as u32).clamp(1, HD_MAX_EDGE)
                } else {
                    original_long.min(HD_MAX_EDGE)
                };
                let want_hd = self
                    .images
                    .get(&shown)
                    .and_then(|entry| entry.base.as_ref().map(|base| (entry, base)))
                    .is_some_and(|(entry, base)| {
                        let size = base.size(0);
                        let base_edge = size.width.0.max(size.height.0) as u32;
                        entry.hd.is_none()
                            && !entry.hd_pending
                            && !entry.hd_failed
                            && base_edge + 16 < target_edge
                            && needed_edge > base_edge as f32
                    });
                if want_hd {
                    self.ensure_image(&shown, ImgLevel::Hd, cx);
                }
            }
        }

        let mut root = div()
            .id("viewer-root")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(".SystemUIFont")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_move(cx.listener(Self::on_root_mouse_move))
            .on_mouse_exit(cx.listener(Self::on_root_mouse_exit))
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                if let Some(path) = paths.paths().first().cloned() {
                    this.open_dropped(path, cx);
                }
            }));

        if fullscreen {
            root = root
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .w_full()
                        .relative()
                        .child(self.render_canvas(cx))
                        .when(self.info_open, |el| {
                            el.child(self.render_info_panel(cx, true, cw, ch, frost.as_ref()))
                        }),
                )
                .when(fs_bars, |el| {
                    el.child(self.render_top_bar(window, cx, true, frost.as_ref()))
                })
                .when(fs_bars, |el| {
                    el.child(self.render_bottom_bar(cx, true, frost.as_ref(), true))
                });
        } else if floating {
            root = root
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .w_full()
                        .relative()
                        .child(self.render_canvas(cx))
                        .when(self.info_open, |el| {
                            el.child(self.render_info_panel(cx, true, cw, ch, frost.as_ref()))
                        }),
                )
                .child(self.render_top_bar(window, cx, true, frost.as_ref()))
                .child(self.render_bottom_bar(cx, true, frost.as_ref(), false));
        } else {
            root = root
                .child(self.render_top_bar(window, cx, false, None))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h(px(0.))
                        .w_full()
                        .relative()
                        .child(self.render_canvas(cx))
                        .when(self.info_open, |el| {
                            el.child(self.render_info_panel(cx, false, cw, ch, frost.as_ref()))
                        }),
                )
                .when(strip_visible, |el| el.child(self.render_strip(cx)))
                .child(self.render_bottom_bar(cx, false, None, false));
        }

        if let Some(toast) = self.toast.as_ref() {
            root = root.child(self.render_toast(toast));
        }

        if let Some(kind) = self.menu {
            let backdrop = div()
                .id("menu-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .bottom_0()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                );
            root = root
                .child(backdrop)
                .child(self.render_menu(kind, fullscreen, cx));
        }

        if self.confirm_delete {
            root = root.child(self.render_confirm_delete(cx));
        }

        root
    }
}
