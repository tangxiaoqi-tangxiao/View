use super::*;

impl Viewer {
    pub(super) fn render_top_bar(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        floating: bool,
        frost: Option<&BarFrost>,
    ) -> AnyElement {
        let has = self.has_image();
        let can_operate = has && !self.strip_mode;
        let menu = self.menu;
        let maximized = window.is_maximized();
        let fullscreen = window.is_fullscreen();

        let left = div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap(px(2.))
            .pl(px(5.))
            .child(self.top_pill(
                "edit-pill",
                "编辑",
                Some(Icon::empty().data(IMAGE_EDIT_SVG.as_bytes())),
                false,
                menu == Some(MenuKind::Edit),
                cx.listener(|this, _, _, cx| {
                    if this.strip_mode {
                        this.show_toast("长条阅读模式下暂不支持编辑", cx);
                    } else {
                        this.toggle_menu(MenuKind::Edit, cx);
                    }
                }),
            ))
            .child(div().w(px(4.)))
            .child(self.icon_btn(
                "tb-rotate",
                IconName::RotateCw,
                "向右旋转  Ctrl+R",
                has && !self.strip_mode,
                38.,
                36.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.edit_op(EditOp::RotateRight, cx)),
            ))
            .child(self.icon_btn(
                "tb-delete",
                IconName::Trash,
                "删除图片  Delete",
                can_operate,
                38.,
                36.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.request_delete(cx)),
            ))
            .child(self.icon_btn(
                "tb-print",
                IconName::Printer,
                "打印",
                can_operate,
                38.,
                36.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.print_current(cx)),
            ))
            .child(self.icon_btn(
                "tb-share",
                IconName::Share,
                "复制图片路径  Ctrl+C",
                can_operate,
                38.,
                36.,
                18.,
                false,
                cx.listener(|this, _, _, cx| this.copy_path(cx)),
            ))
            .child(self.icon_btn(
                "tb-more",
                IconName::Ellipsis,
                "更多选项",
                true,
                38.,
                36.,
                18.,
                menu == Some(MenuKind::More),
                cx.listener(|this, _, _, cx| this.toggle_menu(MenuKind::More, cx)),
            ));

        let title = if self.strip_mode {
            self.strip_title()
        } else {
            self.filename()
        };
        // In fullscreen the toolbar floats over the picture and the window is
        // already filling the screen, so the title is not a drag handle and
        // the minimize / maximize / close buttons are hidden.
        let center = div()
            .id("title-drag")
            .relative()
            .flex_1()
            .min_w(px(0.))
            .h_full()
            .when(!fullscreen, |el| {
                el.window_control_area(WindowControlArea::Drag)
            })
            .when(!fullscreen && !cfg!(target_os = "windows"), |el| {
                el.on_mouse_down(MouseButton::Left, |_, window, _| {
                    window.start_window_move();
                })
                .on_double_click(|_, window, _| window.zoom_window())
            });

        let mut right =
            div()
                .flex()
                .items_center()
                .flex_shrink_0()
                .h_full()
                .child(div().pr(px(8.)).child(self.top_pill(
                    "openwith-pill",
                    "打开方式",
                    None,
                    true,
                    menu == Some(MenuKind::OpenWith),
                    cx.listener(|this, _, _, cx| this.toggle_menu(MenuKind::OpenWith, cx)),
                )));
        if fullscreen {
            // Exit fullscreen lives in the top-right corner (where the window
            // buttons sit in windowed mode) with the inward-arrows icon.
            right = right.child(
                div()
                    .id("fs-exit")
                    .relative()
                    .w(px(WINDOW_BTN_W))
                    .h_full()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .tooltip(|window, cx| Tooltip::new("退出全屏  F11").build(window, cx))
                    .hover(|style| style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.14)))
                    .active(|style| style.bg(gpui_kit::hsla(0.0, 0.0, 1.0, 0.24)))
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_fullscreen(window, cx)))
                    .child(
                        Icon::new(IconName::Minimize2)
                            .size(px(16.))
                            .text_color(rgb(0xF4F4F4)),
                    ),
            );
        } else {
            right = right
                .child(self.window_button(
                    "wc-min",
                    WindowControlArea::Min,
                    IconName::Minus,
                    false,
                    false,
                    |window| window.minimize_window(),
                ))
                .child(self.window_button(
                    "wc-max",
                    WindowControlArea::Max,
                    if maximized {
                        IconName::Copy
                    } else {
                        IconName::Square
                    },
                    false,
                    true,
                    |window| window.zoom_window(),
                ))
                .child(self.window_button(
                    "wc-close",
                    WindowControlArea::Close,
                    IconName::X,
                    true,
                    false,
                    |window| {
                        // The custom close button removes the window directly
                        // (no WM_CLOSE), so persist the geometry here as well.
                        crate::window_state::save_window(window);
                        window.remove_window();
                    },
                ));
        }

        let mut bar = div()
            .relative()
            .h(px(TOP_H))
            .w_full()
            .flex_shrink_0()
            .flex()
            .items_center()
            .when(floating, |el| {
                el.absolute().top_0().left_0().right_0().occlude()
            })
            // Always keep the solid bar colour underneath; the frosted layer
            // only paints where visible image pixels actually lie behind the
            // toolbar, with no layout or colour switch while zooming.
            .bg(rgb(BG));
        if floating {
            bar = bar.child(frosted_backdrop(frost, 0.0, TOP_H));
        }
        bar.child(left)
            .child(center)
            .child(right)
            .child(
                div()
                    .absolute()
                    .left(px(0.))
                    .right(px(0.))
                    .top(px(0.))
                    .bottom(px(0.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .max_w(px(440.))
                            .truncate()
                            .text_size(px(14.5))
                            .text_color(rgb(0xF2F1F0))
                            .child(title),
                    ),
            )
            .into_any_element()
    }
}
