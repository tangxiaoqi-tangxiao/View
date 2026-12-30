use super::*;

impl Viewer {
    pub(super) fn menu_rows(&self, kind: MenuKind) -> Vec<MenuRow> {
        let has = self.has_image();
        let editable = has && !self.strip_mode;
        let mut rows = Vec::new();
        match kind {
            MenuKind::Edit => {
                rows.push(
                    item(
                        "向右旋转",
                        Some("Ctrl+R"),
                        Some(IconName::RotateCw),
                        MenuAction::RotateRight,
                    )
                    .disabled(!editable),
                );
                rows.push(
                    item(
                        "向左旋转",
                        Some("Ctrl+Shift+R"),
                        Some(IconName::RotateCcw),
                        MenuAction::RotateLeft,
                    )
                    .disabled(!editable),
                );
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        "水平翻转",
                        None,
                        Some(IconName::FlipHorizontal2),
                        MenuAction::FlipH,
                    )
                    .disabled(!editable),
                );
                rows.push(
                    item(
                        "垂直翻转",
                        None,
                        Some(IconName::FlipVertical2),
                        MenuAction::FlipV,
                    )
                    .disabled(!editable),
                );
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        "另存为…",
                        Some("Ctrl+S"),
                        Some(IconName::Save),
                        MenuAction::SaveAs,
                    )
                    .disabled(!editable),
                );
                rows.push(
                    item(
                        "重置编辑",
                        None,
                        Some(IconName::Undo2),
                        MenuAction::ResetEdit,
                    )
                    .disabled(self.ops.is_empty()),
                );
            }
            MenuKind::OpenWith => {
                rows.push(item(
                    "打开图片…",
                    Some("Ctrl+O"),
                    Some(IconName::FolderOpen),
                    MenuAction::OpenFile,
                ));
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        "用默认应用打开",
                        None,
                        Some(IconName::ExternalLink),
                        MenuAction::OpenWithSystem,
                    )
                    .disabled(!has),
                );
                rows.push(
                    item(
                        "在文件夹中显示",
                        None,
                        Some(IconName::Folder),
                        MenuAction::RevealInFolder,
                    )
                    .disabled(!has),
                );
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        "复制文件路径",
                        Some("Ctrl+C"),
                        Some(IconName::Copy),
                        MenuAction::CopyPath,
                    )
                    .disabled(!has),
                );
            }
            MenuKind::More => {
                rows.push(
                    item(
                        "适应窗口",
                        Some("Ctrl+0"),
                        Some(IconName::Scan),
                        MenuAction::ZoomFit,
                    )
                    .checked(self.zoom.is_none() && editable)
                    .disabled(!editable),
                );
                rows.push(
                    item(
                        "实际大小",
                        Some("Ctrl+1"),
                        Some(IconName::Image),
                        MenuAction::ZoomActual,
                    )
                    .checked(editable && self.zoom.is_some_and(|z| (z - 1.0).abs() < 0.005))
                    .disabled(!editable),
                );
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        if self.slideshow {
                            "停止幻灯片放映"
                        } else {
                            "幻灯片放映"
                        },
                        Some("F5"),
                        Some(IconName::SquarePlay),
                        MenuAction::ToggleSlideshow,
                    )
                    .disabled(self.files.len() < 2 || self.strip_mode),
                );
                rows.push(item(
                    "全屏显示",
                    Some("F11"),
                    Some(IconName::Maximize2),
                    MenuAction::ToggleFullscreen,
                ));
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        "信息面板",
                        None,
                        Some(IconName::Info),
                        MenuAction::ToggleInfo,
                    )
                    .checked(has && self.info_open)
                    .disabled(!has),
                );
                rows.push(
                    item(
                        "缩略图条",
                        None,
                        Some(IconName::GalleryThumbnails),
                        MenuAction::ToggleStrip,
                    )
                    .checked(self.strip_open && self.can_show_thumbnails())
                    .disabled(!self.can_show_thumbnails()),
                );
                rows.push(
                    item(
                        if self.strip_mode {
                            "退出长条阅读"
                        } else {
                            "长条阅读"
                        },
                        Some("L"),
                        Some(IconName::GalleryVerticalEnd),
                        MenuAction::ToggleStripMode,
                    )
                    .checked(self.strip_mode)
                    .disabled(self.files.is_empty()),
                );
                rows.push(MenuRow::Separator);
                rows.push(
                    item(
                        "删除图片",
                        Some("Delete"),
                        Some(IconName::Trash),
                        MenuAction::DeleteFile,
                    )
                    .danger()
                    .disabled(!has),
                );
            }
            MenuKind::Zoom => {
                // Same zoom scale and range in both modes: 100% = actual
                // pixels; both can go below their fit zoom down to 2%
                // (smaller centred image / pages, dark margins around).
                let min_zoom = MIN_ZOOM;
                let current = if self.strip_mode {
                    self.strip_zoom
                } else {
                    self.zoom
                };
                rows.push(
                    item(
                        if self.strip_mode {
                            "适合宽度"
                        } else {
                            "适应窗口"
                        },
                        Some("Ctrl+0"),
                        Some(IconName::Scan),
                        MenuAction::ZoomFit,
                    )
                    .checked(has && current.is_none())
                    .disabled(!has),
                );
                rows.push(MenuRow::Separator);
                for percent in [25u32, 50, 75, 100, 150, 200, 400, 800] {
                    let value = percent as f32 / 100.0;
                    rows.push(
                        item(
                            format!("{percent}%"),
                            None,
                            None,
                            MenuAction::ZoomTo(percent),
                        )
                        .checked(has && current.is_some_and(|z| (z - value).abs() < 0.005))
                        .disabled(!has || value < min_zoom - 0.0005),
                    );
                }
            }
        }
        rows
    }

    pub(super) fn render_menu(
        &mut self,
        kind: MenuKind,
        fullscreen: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let rows = self.menu_rows(kind);
        let (left, right, top, bottom, width) = match kind {
            MenuKind::Edit => (Some(8.), None, Some(TOP_H + 4.), None, 268.),
            MenuKind::More => (Some(248.), None, Some(TOP_H + 4.), None, 264.),
            MenuKind::OpenWith => (
                None,
                Some(if fullscreen {
                    8.
                } else {
                    3. * WINDOW_BTN_W + 6.
                }),
                Some(TOP_H + 4.),
                None,
                244.,
            ),
            // In fullscreen the bottom bar has no fullscreen button (and its
            // separator), so the zoom pill sits 51px closer to the right edge.
            MenuKind::Zoom => (
                None,
                Some(if fullscreen { 201. } else { 252. }),
                None,
                Some(BOTTOM_H + 6.),
                190.,
            ),
        };

        let mut panel = div()
            .occlude()
            .absolute()
            .w(px(width))
            .flex()
            .flex_col()
            .py(px(6.))
            .bg(rgb(PANEL_BG))
            .rounded(px(8.))
            .border_1()
            .border_color(rgb(PANEL_BORDER))
            .shadow_lg();
        if let Some(left) = left {
            panel = panel.left(px(left));
        }
        if let Some(right) = right {
            panel = panel.right(px(right));
        }
        if let Some(top) = top {
            panel = panel.top(px(top));
        }
        if let Some(bottom) = bottom {
            panel = panel.bottom(px(bottom));
        }

        for (ix, row) in rows.into_iter().enumerate() {
            match row {
                MenuRow::Separator => {
                    panel = panel.child(div().h(px(1.)).mx(px(8.)).my(px(5.)).bg(rgb(0x3B3B3B)));
                }
                MenuRow::Item {
                    label,
                    shortcut,
                    icon,
                    checked,
                    disabled,
                    danger,
                    action,
                } => {
                    let color = if disabled {
                        TEXT_DISABLED
                    } else if danger {
                        0xF2776B
                    } else {
                        0xEDECEB
                    };
                    let leading: Option<AnyElement> = if checked {
                        Some(
                            Icon::new(IconName::Check)
                                .size(px(16.))
                                .text_color(rgb(ACCENT))
                                .into_any_element(),
                        )
                    } else {
                        icon.map(|icon| {
                            Icon::new(icon)
                                .size(px(16.))
                                .text_color(rgb(if disabled { TEXT_DISABLED } else { 0xCFCECD }))
                                .into_any_element()
                        })
                    };
                    let row_el = div()
                        .id(("menu-item", ix))
                        .h(px(34.))
                        .mx(px(4.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .rounded(px(5.))
                        .when(!disabled, |el| {
                            el.cursor_pointer()
                                .hover(|style| style.bg(rgb(MENU_HOVER)))
                                .active(|style| style.bg(rgb(0x484848)))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.perform_menu_action(action, window, cx);
                                }))
                        })
                        .child(
                            div()
                                .w(px(18.))
                                .h(px(18.))
                                .flex()
                                .flex_shrink_0()
                                .items_center()
                                .justify_center()
                                .when_some(leading, |el, icon| el.child(icon)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w(px(0.))
                                .truncate()
                                .text_size(px(13.5))
                                .text_color(rgb(color))
                                .child(label),
                        )
                        .when_some(shortcut, |el, shortcut| {
                            el.child(
                                div()
                                    .flex_shrink_0()
                                    .text_size(px(12.))
                                    .text_color(rgb(if disabled { 0x555555 } else { 0x969594 }))
                                    .child(shortcut),
                            )
                        });
                    panel = panel.child(row_el);
                }
            }
        }

        panel.into_any_element()
    }
}
