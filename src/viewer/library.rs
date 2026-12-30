use super::*;

impl Viewer {
    pub(super) fn current_path(&self) -> Option<&PathBuf> {
        self.files.get(self.index)
    }

    pub(super) fn has_image(&self) -> bool {
        self.current_path().is_some() && self.image_size.0 > 0 && self.image_size.1 > 0
    }

    pub(super) fn rotation_is_odd(&self) -> bool {
        self.display_path.is_some()
            && self
                .displayed_ops
                .iter()
                .filter(|op| matches!(op, EditOp::RotateRight | EditOp::RotateLeft))
                .count()
                % 2
                == 1
    }

    pub(super) fn display_size(&self) -> (u32, u32) {
        let (w, h) = self.image_size;
        if self.rotation_is_odd() {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// Path whose decoded pixels should currently be shown.
    pub(super) fn shown_path(&self) -> Option<PathBuf> {
        if self.ops.is_empty() {
            self.current_path().cloned()
        } else {
            self.display_path
                .clone()
                .or_else(|| self.current_path().cloned())
        }
    }

    pub(super) fn open(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if read_oriented_dimensions(&path).is_err() {
            self.files.clear();
            self.index = 0;
            self.image_size = (0, 0);
            self.error = Some(format!("无法读取图片：{}", path.display()));
            self.stop_slideshow(cx);
            self.menu = None;
            self.confirm_delete = false;
            self.reset_strip_state();
            cx.notify();
            return;
        }

        let dir = path.parent().unwrap_or(Path::new("."));
        let mut files: Vec<PathBuf> = fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|entry| entry.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .and_then(|ext| ext.to_str())
                        .is_some_and(is_image)
            })
            .collect();
        files.sort_by_key(|p| {
            p.file_name()
                .map(|n| n.to_string_lossy().to_lowercase())
                .unwrap_or_default()
        });
        let index = files
            .iter()
            .position(|p| p == &path)
            .or_else(|| files.iter().position(|p| p.file_name() == path.file_name()))
            .unwrap_or_else(|| {
                files.insert(0, path.clone());
                0
            });
        self.files = files;
        self.stop_slideshow(cx);
        if self.strip_mode {
            self.index = index;
            self.zoom = None;
            self.pan_x = 0.0;
            self.pan_y = 0.0;
            self.ops.clear();
            self.display_path = None;
            self.editing = false;
            self.edit_token += 1;
            self.menu = None;
            self.confirm_delete = false;
            self.pan_drag = None;
            match read_oriented_dimensions(&path) {
                Ok((w, h)) => {
                    self.image_size = (w, h);
                    self.error = None;
                }
                Err(_) => {
                    self.image_size = (0, 0);
                    self.error = Some(format!("无法读取图片：{}", path.display()));
                }
            }
            self.begin_strip(cx);
            cx.notify();
        } else {
            self.apply_index(index, cx);
        }
    }

    pub(super) fn open_dropped(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path.is_dir() {
            if let Some(first) = first_image_in_dir(&path) {
                self.open(first, cx);
            } else {
                self.show_toast("这个文件夹里没有支持的图片", cx);
            }
        } else {
            self.open(path, cx);
        }
    }

    pub(super) fn apply_index(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(path) = self.files.get(index).cloned() else {
            self.index = 0;
            self.image_size = (0, 0);
            self.error = None;
            cx.notify();
            return;
        };
        self.index = index;
        self.zoom = None;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.ops.clear();
        self.display_path = None;
        self.editing = false;
        self.edit_token += 1;
        self.menu = None;
        self.confirm_delete = false;
        self.pan_drag = None;
        self.strip_drag = None;
        self.strip_bar_drag = false;
        self.strip_drag_velocity = 0.0;
        self.strip_drag_last = None;
        self.strip_scroll = 0.0;
        self.strip_scroll_target = 0.0;
        self.strip_last_tick = None;
        self.strip_total_h = 0.0;
        self.strip_layout_w = 0.0;
        match read_oriented_dimensions(&path) {
            Ok((w, h)) => {
                self.image_size = (w, h);
                self.error = None;
                self.ensure_image(&path, ImgLevel::Base, cx);
                self.schedule_prefetch(cx);
            }
            Err(_) => {
                self.image_size = (0, 0);
                self.error = Some(format!("无法读取图片：{}", path.display()));
            }
        }
        self.prune_images();
        cx.notify();
    }

    pub(super) fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.files.is_empty() {
            return;
        }
        let n = self.files.len();
        let index = (self.index as isize + delta).rem_euclid(n as isize) as usize;
        if index != self.index {
            self.apply_index(index, cx);
        }
    }

    pub(super) fn go_to(&mut self, index: usize, cx: &mut Context<Self>) {
        if index >= self.files.len() {
            return;
        }
        if self.strip_mode {
            self.jump_strip_to(index, cx);
        } else if index != self.index {
            self.apply_index(index, cx);
        }
    }

    pub(super) fn pick_file(&mut self, cx: &mut Context<Self>) {
        let selection = cx.prompt_for_paths(gpui_kit::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("打开图片".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = selection.await {
                if let Some(path) = paths.into_iter().next() {
                    let _ = this.update(cx, |this, cx| this.open(path, cx));
                }
            }
        })
        .detach();
    }

    pub(super) fn filename(&self) -> String {
        self.current_path()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "View".into())
    }

    /// Lowest zoom of the current mode: 10% of actual pixels (`min_user_zoom`),
    /// which is below the fit zoom so both normal mode and long-strip reading
    /// can zoom out past "适应窗口 / 适合宽度" and show the image / pages
    /// smaller, centred with dark margins. For extremely large images whose
    /// fit zoom is already below 10%, fit itself stays the minimum.
    pub(super) fn min_zoom(&self) -> f32 {
        if self.strip_mode {
            min_user_zoom(self.strip_fit())
        } else {
            min_user_zoom(self.fit)
        }
    }

    pub(super) fn effective_zoom(&self) -> f32 {
        if !self.has_image() {
            return 1.0;
        }
        if self.strip_mode {
            // Long-strip reading uses the same percentage scale as normal
            // mode: 1.0 = 100% = actual pixels, fit = fit-width zoom.
            return self.strip_effective_zoom();
        }
        // Same scale as long-strip: 1.0 = 100% = actual pixels, allowed to go
        // below fit down to min_zoom().
        self.zoom
            .map(|z| z.clamp(self.min_zoom().max(MIN_ZOOM), MAX_ZOOM))
            .unwrap_or(self.fit)
    }

    pub(super) fn clamp_pan(&mut self) {
        if !self.has_image() {
            self.pan_x = 0.0;
            self.pan_y = 0.0;
            return;
        }
        let (w, h) = self.display_size();
        let z = self.effective_zoom();
        let max_x = ((w as f32 * z - self.canvas_w) / 2.0).max(0.0);
        let max_y = ((h as f32 * z - self.canvas_h) / 2.0).max(0.0);
        self.pan_x = self.pan_x.clamp(-max_x, max_x);
        self.pan_y = self.pan_y.clamp(-max_y, max_y);
        if self.pan_x.abs() < 0.01 {
            self.pan_x = 0.0;
        }
        if self.pan_y.abs() < 0.01 {
            self.pan_y = 0.0;
        }
    }

    pub(super) fn set_zoom(&mut self, zoom: f32, cx: &mut Context<Self>) {
        if self.strip_mode {
            // In long-strip reading the same controls adjust the page width.
            self.set_strip_zoom(zoom, cx);
            return;
        }
        self.set_zoom_around(zoom, None, cx);
    }

    /// Convert a window position into canvas-local coordinates.
    pub(super) fn canvas_local(&self, position: Point<Pixels>) -> (f32, f32) {
        let bounds = self.canvas_bounds.get();
        (
            f32::from(position.x) - f32::from(bounds.origin.x),
            f32::from(position.y) - f32::from(bounds.origin.y),
        )
    }

    /// Cursor-anchored zoom (focal-point-preserving zoom): change the zoom so
    /// that the image point currently under `anchor` (canvas-local pixels)
    /// stays at the same screen position. `None` zooms about the canvas centre.
    pub(super) fn set_zoom_around(
        &mut self,
        zoom: f32,
        anchor: Option<(f32, f32)>,
        cx: &mut Context<Self>,
    ) {
        if !self.has_image() || self.strip_mode {
            return;
        }
        let old = self.effective_zoom();
        // Zooming out below "适应窗口" (down to min_zoom) is allowed: the image
        // shrinks below the canvas and is centred (clamp_pan zeroes the pan).
        let zoom = zoom.clamp(self.min_zoom().max(MIN_ZOOM), MAX_ZOOM);
        if old > 0.0 {
            let ratio = zoom / old;
            match anchor {
                Some((ax, ay)) => {
                    let dx = ax - self.canvas_w / 2.0;
                    let dy = ay - self.canvas_h / 2.0;
                    self.pan_x = anchored_pan(self.pan_x, dx, ratio);
                    self.pan_y = anchored_pan(self.pan_y, dy, ratio);
                }
                None => {
                    self.pan_x *= ratio;
                    self.pan_y *= ratio;
                }
            }
        }
        self.zoom = if (zoom - self.fit).abs() < 0.0005 {
            None
        } else {
            Some(zoom)
        };
        self.clamp_pan();
        cx.notify();
    }

    pub(super) fn zoom_by(&mut self, factor: f32, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.strip_zoom_by(factor, cx);
            return;
        }
        let zoom = self.effective_zoom() * factor;
        self.set_zoom(zoom, cx);
    }

    pub(super) fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        if self.strip_mode {
            // Reset the long-strip zoom to fit the canvas width ("适合宽度").
            let fit = self.strip_fit();
            self.set_strip_zoom(fit, cx);
            return;
        }
        self.zoom = None;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        cx.notify();
    }

    pub(super) fn zoom_actual(&mut self, cx: &mut Context<Self>) {
        // 100% = actual pixels in both modes (strip: widest page's natural
        // width → all pages displayed at their original pixel width).
        self.set_zoom(1.0, cx);
    }

    pub(super) fn set_zoom_from_x(&mut self, x: Pixels, cx: &mut Context<Self>) {
        if !self.has_image() {
            return;
        }
        let bounds = self.slider_bounds.get();
        let width = f32::from(bounds.size.width);
        if width <= KNOB {
            return;
        }
        let left = f32::from(bounds.origin.x) + KNOB / 2.0;
        let travel = width - KNOB;
        let t = ((f32::from(x) - left) / travel).clamp(0.0, 1.0);
        // Slider spans the full zoom range of the current mode: left end =
        // its minimum (10% of actual pixels, below fit), right end = MAX_ZOOM.
        let zoom_min = self.min_zoom();
        let zoom = zoom_min + t * (MAX_ZOOM - zoom_min);
        self.set_zoom(zoom, cx);
    }
}
