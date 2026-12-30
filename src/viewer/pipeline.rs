use super::*;

impl Viewer {
    /// Make sure a decoded level of `path` is cached or being decoded.
    pub(super) fn ensure_image(&mut self, path: &Path, level: ImgLevel, cx: &mut Context<Self>) {
        self.image_access += 1;
        let stamp = self.image_access;
        let key = path.to_path_buf();
        let edit_source = if self.display_path.as_deref() == Some(path) {
            self.current_path()
                .cloned()
                .map(|src| (src, self.displayed_ops.clone()))
        } else {
            None
        };
        let entry = self.images.entry(key.clone()).or_default();
        entry.last_used = stamp;
        let skip = match level {
            ImgLevel::Base => entry.base.is_some() || entry.base_pending || entry.error.is_some(),
            ImgLevel::Hd => entry.hd.is_some() || entry.hd_pending || entry.hd_failed,
            ImgLevel::Thumb => entry.thumb.is_some() || entry.thumb_pending || entry.thumb_failed,
        };
        if skip {
            return;
        }
        match level {
            ImgLevel::Base => entry.base_pending = true,
            ImgLevel::Hd => entry.hd_pending = true,
            ImgLevel::Thumb => entry.thumb_pending = true,
        }
        let max_edge = match level {
            ImgLevel::Thumb => THUMB_MAX_EDGE,
            ImgLevel::Base => BASE_MAX_EDGE,
            ImgLevel::Hd => HD_MAX_EDGE,
        };
        cx.spawn(async move |this, cx| {
            let job_path = key.clone();
            let want_blur = level == ImgLevel::Base;
            let result = cx
                .background_spawn(async move {
                    if let Some((src, ops)) = edit_source {
                        edit_preview(&src, None, &ops, max_edge, want_blur)
                    } else {
                        decode_image_for_display(&job_path, Some(max_edge), want_blur)
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.finish_image_load(&key, level, result, cx);
            });
        })
        .detach();
    }

    pub(super) fn finish_image_load(
        &mut self,
        path: &Path,
        level: ImgLevel,
        result: Result<(Arc<RenderImage>, Option<Arc<RenderImage>>), String>,
        cx: &mut Context<Self>,
    ) {
        let is_shown = self.shown_path().as_deref() == Some(path);
        let entry = self.images.entry(path.to_path_buf()).or_default();
        match level {
            ImgLevel::Base => {
                entry.base_pending = false;
                match result {
                    Ok((image, blur)) => {
                        entry.base = Some(image);
                        entry.blur = blur;
                        entry.error = None;
                    }
                    Err(err) => {
                        entry.error = Some(err);
                    }
                }
            }
            ImgLevel::Hd => {
                entry.hd_pending = false;
                match result {
                    Ok((image, _)) => entry.hd = Some(image),
                    Err(_) => entry.hd_failed = true,
                }
            }
            ImgLevel::Thumb => {
                entry.thumb_pending = false;
                match result {
                    Ok((image, _)) => entry.thumb = Some(image),
                    Err(_) => entry.thumb_failed = true,
                }
            }
        }
        if is_shown || (self.strip_open && level == ImgLevel::Thumb) {
            cx.notify();
        }
        self.prune_images();
    }

    /// Drop cached proxies that are no longer near the current image.
    pub(super) fn prune_images(&mut self) {
        let mut keep: HashSet<PathBuf> = HashSet::new();
        if let Some(path) = self.current_path() {
            keep.insert(path.clone());
        }
        if let Some(path) = &self.display_path {
            keep.insert(path.clone());
        }
        let count = self.files.len();
        if count > 0 {
            for delta in [-1isize, 1] {
                let idx = (self.index as isize + delta).rem_euclid(count as isize) as usize;
                if let Some(path) = self.files.get(idx) {
                    keep.insert(path.clone());
                }
            }
        }

        let mut heavy_others: Vec<(PathBuf, u64)> = self
            .images
            .iter()
            .filter(|(path, entry)| !keep.contains(*path) && entry.heavy())
            .map(|(path, entry)| (path.clone(), entry.last_used))
            .collect();
        heavy_others.sort_by(|a, b| b.1.cmp(&a.1));
        let allowed_others = MAX_CACHED_IMAGES.saturating_sub(keep.len());
        for (ix, (path, _)) in heavy_others.into_iter().enumerate() {
            if ix < allowed_others {
                continue;
            }
            let drop_entry = match self.images.get_mut(&path) {
                Some(entry) if !entry.busy() => {
                    if entry.thumb.is_some() || entry.thumb_pending {
                        entry.base = None;
                        entry.hd = None;
                        entry.error = None;
                        entry.hd_failed = false;
                        false
                    } else {
                        true
                    }
                }
                _ => false,
            };
            if drop_entry {
                self.images.remove(&path);
            }
        }

        if self.images.len() > MAX_IMAGE_ENTRIES {
            let mut candidates: Vec<(PathBuf, u64)> = self
                .images
                .iter()
                .filter(|(path, entry)| {
                    !keep.contains(*path)
                        && !entry.busy()
                        && entry.base.is_none()
                        && entry.hd.is_none()
                })
                .map(|(path, entry)| (path.clone(), entry.last_used))
                .collect();
            candidates.sort_by(|a, b| a.1.cmp(&b.1));
            let excess = self.images.len().saturating_sub(MAX_IMAGE_ENTRIES);
            for (path, _) in candidates.into_iter().take(excess) {
                self.images.remove(&path);
            }
        }
    }

    /// Prefetch neighbours once the user has settled on the current image.
    pub(super) fn schedule_prefetch(&mut self, cx: &mut Context<Self>) {
        self.prefetch_token += 1;
        let token = self.prefetch_token;
        let path = self.current_path().cloned();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(90))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.prefetch_token != token || this.current_path() != path.as_ref() {
                    return;
                }
                this.prefetch_neighbors(cx);
            });
        })
        .detach();
    }

    pub(super) fn prefetch_neighbors(&mut self, cx: &mut Context<Self>) {
        let count = self.files.len();
        if count < 2 || self.current_path().is_none() {
            return;
        }
        for delta in [1isize, -1] {
            let idx = (self.index as isize + delta).rem_euclid(count as isize) as usize;
            if idx == self.index {
                continue;
            }
            if let Some(path) = self.files.get(idx).cloned() {
                self.ensure_image(&path, ImgLevel::Base, cx);
            }
        }
    }
}
