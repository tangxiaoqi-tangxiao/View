use super::*;

impl Viewer {
    pub(super) fn can_show_thumbnails(&self) -> bool {
        self.has_image() && !self.strip_mode && self.files.len() > 1
    }

    pub(super) fn toggle_info(&mut self, cx: &mut Context<Self>) {
        if self.has_image() {
            self.info_open = !self.info_open;
            cx.notify();
        }
    }

    pub(super) fn toggle_thumbnails(&mut self, cx: &mut Context<Self>) {
        if self.can_show_thumbnails() {
            self.strip_open = !self.strip_open;
            cx.notify();
        }
    }

    pub(super) fn toggle_menu(&mut self, kind: MenuKind, cx: &mut Context<Self>) {
        self.menu = if self.menu == Some(kind) {
            None
        } else {
            Some(kind)
        };
        cx.notify();
    }

    pub(super) fn show_toast(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.toast_seq += 1;
        let id = self.toast_seq;
        self.toast = Some(Toast {
            id,
            text: text.into(),
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2600))
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.toast.as_ref().is_some_and(|toast| toast.id == id) {
                    this.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn copy_path(&mut self, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.show_toast("请先退出长条阅读再复制图片路径", cx);
            return;
        }
        let Some(path) = self.current_path().cloned() else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(path.display().to_string()));
        self.show_toast("已复制图片路径", cx);
    }

    pub(super) fn toggle_slideshow(&mut self, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.show_toast("请先退出长条阅读再放映幻灯片", cx);
            return;
        }
        if self.slideshow {
            self.stop_slideshow(cx);
            self.show_toast("已停止幻灯片放映", cx);
            return;
        }
        if self.files.len() < 2 {
            let message = if self.files.is_empty() {
                "请先打开图片"
            } else {
                "这个文件夹里只有一张图片"
            };
            self.show_toast(message, cx);
            return;
        }
        self.slideshow = true;
        self.slideshow_token += 1;
        let token = self.slideshow_token;
        self.menu = None;
        self.show_toast("幻灯片放映已开始 · 按 Esc 停止", cx);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let keep_going = this
                    .update(cx, |this, cx| {
                        if !this.slideshow || this.slideshow_token != token {
                            return false;
                        }
                        this.step(1, cx);
                        true
                    })
                    .unwrap_or(false);
                if !keep_going {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn stop_slideshow(&mut self, cx: &mut Context<Self>) {
        if self.slideshow {
            self.slideshow = false;
            self.slideshow_token += 1;
            cx.notify();
        }
    }

    pub(super) fn toggle_fullscreen(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.confirm_delete = false;
        self.fs_bars = false;
        let entering = !window.is_fullscreen();
        window.toggle_fullscreen();
        if entering {
            self.show_toast("按 Esc 或 F11 退出全屏，鼠标移到顶部或底部显示工具栏", cx);
        }
        cx.notify();
    }

    pub(super) fn edit_op(&mut self, op: EditOp, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.show_toast("长条阅读模式下暂不支持编辑", cx);
            return;
        }
        let Some(src) = self.current_path().cloned() else {
            return;
        };
        if !self.has_image() {
            return;
        }
        self.ops.push(op);
        self.menu = None;
        self.start_edit_job(src, cx);
    }

    pub(super) fn reset_edit(&mut self, cx: &mut Context<Self>) {
        if self.ops.is_empty() {
            return;
        }
        self.ops.clear();
        self.display_path = None;
        self.editing = false;
        self.edit_token += 1;
        self.zoom = None;
        self.pan_x = 0.0;
        self.pan_y = 0.0;
        self.menu = None;
        cx.notify();
    }

    pub(super) fn start_edit_job(&mut self, src: PathBuf, cx: &mut Context<Self>) {
        let ops = self.ops.clone();
        self.edit_token += 1;
        let token = self.edit_token;
        let dst = temp_path_for(&src, &ops);
        let proxy = self.images.get(&src).and_then(|entry| entry.base.clone());
        self.editing = true;
        self.menu = None;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let ops_for_job = ops.clone();
            let result = cx
                .background_spawn(async move {
                    edit_preview(&src, proxy.as_deref(), &ops_for_job, BASE_MAX_EDGE, true)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.edit_token != token {
                    return;
                }
                this.editing = false;
                match result {
                    Ok((base, blur)) => {
                        let entry = this.images.entry(dst.clone()).or_default();
                        entry.base = Some(base);
                        entry.blur = blur;
                        this.displayed_ops = ops;
                        this.display_path = Some(dst);
                        this.zoom = None;
                        this.pan_x = 0.0;
                        this.pan_y = 0.0;
                    }
                    Err(err) => {
                        this.ops = if this.display_path.is_some() {
                            this.displayed_ops.clone()
                        } else {
                            Vec::new()
                        };
                        this.show_toast(format!("处理失败：{err}"), cx);
                    }
                }
                this.prune_images();
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn save_as(&mut self, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.show_toast("请先退出长条阅读再另存为", cx);
            return;
        }
        let Some(src) = self.current_path().cloned() else {
            return;
        };
        if !self.has_image() {
            return;
        }
        let dir = src.parent().unwrap_or(Path::new(".")).to_path_buf();
        let stem = src
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "image".into());
        let suggested = format!("{stem}-已编辑.png");
        let ops = self.ops.clone();
        self.menu = None;
        let receiver = cx.prompt_for_new_path(&dir, Some(&suggested));
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(dst))) = receiver.await {
                let src2 = src.clone();
                let ops2 = ops.clone();
                let dst_job = dst.clone();
                let result = cx
                    .background_spawn(async move { save_ops_to_file(&src2, &ops2, &dst_job) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    match result {
                        Ok(()) => {
                            let name = dst
                                .file_name()
                                .map(|n| n.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            this.show_toast(format!("已保存：{name}"), cx);
                        }
                        Err(err) => this.show_toast(format!("保存失败：{err}"), cx),
                    }
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn request_delete(&mut self, cx: &mut Context<Self>) {
        if self.strip_mode {
            self.show_toast("请先退出长条阅读再删除图片", cx);
            return;
        }
        if self.current_path().is_some() {
            self.confirm_delete = true;
            self.menu = None;
            cx.notify();
        }
    }

    pub(super) fn confirm_delete(&mut self, cx: &mut Context<Self>) {
        self.confirm_delete = false;
        let Some(path) = self.current_path().cloned() else {
            return;
        };
        match fs::remove_file(&path) {
            Ok(()) => {
                let name = self.filename();
                self.images.remove(&path);
                self.strip_tiles.remove(&path);
                self.files.remove(self.index);
                if self.files.is_empty() {
                    self.index = 0;
                    self.image_size = (0, 0);
                    self.error = None;
                    self.zoom = None;
                    self.ops.clear();
                    self.display_path = None;
                    self.editing = false;
                    self.edit_token += 1;
                    self.stop_slideshow(cx);
                    self.reset_strip_state();
                } else {
                    if self.index >= self.files.len() {
                        self.index = self.files.len() - 1;
                    }
                    self.apply_index(self.index, cx);
                }
                self.show_toast(format!("已删除：{name}"), cx);
            }
            Err(err) => self.show_toast(format!("删除失败：{err}"), cx),
        }
        cx.notify();
    }

    pub(super) fn print_current(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.current_path().cloned() else {
            self.show_toast("请先打开图片", cx);
            return;
        };
        match print_file(&path) {
            Ok(()) => self.show_toast("已发送到系统打印", cx),
            Err(err) => self.show_toast(format!("打印失败：{err}"), cx),
        }
    }

    pub(super) fn perform_menu_action(
        &mut self,
        action: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.menu = None;
        match action {
            MenuAction::OpenFile => self.pick_file(cx),
            MenuAction::OpenWithSystem => {
                if let Some(path) = self.current_path().cloned() {
                    cx.open_with_system(&path);
                }
            }
            MenuAction::RevealInFolder => {
                if let Some(path) = self.current_path().cloned() {
                    cx.reveal_path(&path);
                }
            }
            MenuAction::CopyPath => self.copy_path(cx),
            MenuAction::RotateRight => self.edit_op(EditOp::RotateRight, cx),
            MenuAction::RotateLeft => self.edit_op(EditOp::RotateLeft, cx),
            MenuAction::FlipH => self.edit_op(EditOp::FlipH, cx),
            MenuAction::FlipV => self.edit_op(EditOp::FlipV, cx),
            MenuAction::SaveAs => self.save_as(cx),
            MenuAction::ResetEdit => self.reset_edit(cx),
            MenuAction::ZoomFit => self.zoom_fit(cx),
            MenuAction::ZoomActual => self.zoom_actual(cx),
            MenuAction::ZoomTo(percent) => self.set_zoom(percent as f32 / 100.0, cx),
            MenuAction::ToggleSlideshow => self.toggle_slideshow(cx),
            MenuAction::ToggleFullscreen => self.toggle_fullscreen(window, cx),
            MenuAction::ToggleInfo => self.toggle_info(cx),
            MenuAction::ToggleStrip => self.toggle_thumbnails(cx),
            MenuAction::ToggleStripMode => self.toggle_strip_mode(cx),
            MenuAction::DeleteFile => self.request_delete(cx),
        }
        cx.notify();
    }
}
