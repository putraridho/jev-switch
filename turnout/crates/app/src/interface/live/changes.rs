use super::*;

impl TurnoutShell {
    pub(super) fn render_live_changes(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let root = div().size_full().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let model: &ReviewChangesModel = &live.diff.review;

        let any_closed = model.files.iter().any(|f| !f.open);
        let header = div()
            .h(px(64.0))
            .pl(px(24.0))
            .pr(px(20.0))
            .border_b_1()
            .border_color(p.line)
            .flex()
            .items_center()
            .gap(px(12.0))
            .flex_none()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(30.0)).text_color(p.text).child(SharedString::from(model.title.clone())))
                    .children((!model.sub.is_empty()).then(|| {
                        div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.sub.clone()))
                    })),
            )
            .child(div().flex_1())
            .children(any_closed.then(|| {
                self.cta_wrap(
                    "changes-expand-all",
                    8.0,
                    p.text.opacity(0.10),
                    button("Expand all", ButtonVariant::Secondary, None, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            for df in &mut l.diff.review.files {
                                df.open = true;
                            }
                            cx.notify();
                        }
                    }),
                )
            }))
            .child(
                self.cta_wrap(
                    "changes-refresh",
                    8.0,
                    p.text.opacity(0.10),
                    button("Refresh diff", ButtonVariant::Secondary, None, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.refresh_now(cx);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                self.cta_wrap(
                    "changes-back",
                    8.0,
                    p.bg.opacity(0.14),
                    button("Back to chat", ButtonVariant::Primary, None, Some("Esc"), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.surface = ActiveSurface::Chat;
                            cx.notify();
                        }
                    }),
                ),
            );

        let mut list = div()
            .id("turnout-changes-scroll")
            .track_scroll(&live.changes_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .py(px(20.0))
            .px(px(24.0));

        if model.files.is_empty() {
            list = list.child(
                div()
                    .py(px(24.0))
                    .px(px(20.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_color(p.text2).child("No uncommitted git changes in this workspace right now."))
                    .child(
                        button("Preview 6.1 design fixture", ButtonVariant::Secondary, None, None, p)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    if let Some(l) = &mut this.live {
                                        l.surface = ActiveSurface::Preview(ScreenSlug::ReviewChanges);
                                        cx.notify();
                                    }
                                }),
                            ),
                    ),
            );
        } else {
            for (idx, file) in model.files.iter().enumerate() {
                list = list.child(self.render_live_diff_card(idx, file, p, cx));
            }
        }

        let center = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(vertical_scrollbar(&live.changes_scroll, p)),
            );

        let mut body = div().flex_1().min_h_0().flex();
        if show_left {
            body = body.child(self.render_live_sessions(p, cx));
        }
        body = body.child(center);
        if show_right {
            body = body.child(self.render_live_changes_side(model, p, cx));
        }
        root.child(self.render_live_title_bar(width, p, cx)).child(body)
    }

    fn render_live_diff_card(&self, idx: usize, file: &DiffFile, p: &Palette, cx: &mut Context<Self>) -> Div {
        let hover_bg = p.hover;
        let mut head = div()
            .h(px(40.0))
            .px(px(12.0))
            .bg(p.surface)
            .hover(move |s| s.bg(hover_bg))
            .flex()
            .items_center()
            .gap(px(8.0))
            .text_size(px(12.0))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        if let Some(f) = l.diff.review.files.get_mut(idx) {
                            f.open = !f.open;
                            cx.notify();
                        }
                    }
                }),
            )
            .child(turnout_icon(
                if file.open { IconName::ChevronDown } else { IconName::ChevronRight },
                12.0,
                p.text2,
            ))
            .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(file.path.clone())));
        if file.open {
            head = head.border_b_1().border_color(p.line);
        }
        if file.is_new {
            head = head.child(
                div()
                    .px(px(6.0))
                    .rounded(px(4.0))
                    .border_1()
                    .border_color(Palette::rgba_hex(0x9CCB8A, 0.40))
                    .text_color(p.added)
                    .line_height(px(16.0))
                    .child("new"),
            );
        }
        head = head.child(diff_counts(file.add, file.del, p)).child(div().flex_1());

        let mut card = div()
            .flex()
            .flex_col()
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.well)
            .overflow_hidden()
            .flex_none()
            .child(head);

        if file.open {
            let mut body = div().flex().flex_col().py(px(6.0)).font_family(MONO).text_size(px(12.0)).line_height(px(22.0));
            for item in &file.items {
                match item {
                    DiffItem::Hunk(t) => {
                        body = body.child(
                            div()
                                .flex()
                                .text_color(p.faint)
                                .child(div().w(px(92.0)).pr(px(12.0)).flex().justify_end().flex_none().child("···"))
                                .child(SharedString::from(t.clone())),
                        );
                    }
                    DiffItem::Line { kind, old_no, new_no, text, marked } => {
                        let bg = match kind {
                            DiffLineKind::Add => Palette::rgba_hex(0x9CCB8A, 0.10),
                            DiffLineKind::Del => Palette::rgba_hex(0xE56E52, 0.10),
                            DiffLineKind::Context => gpui::transparent_black(),
                        };
                        let (sign, sign_color, fg) = match kind {
                            DiffLineKind::Add => ("+", p.added, p.text),
                            DiffLineKind::Del => ("−", p.failed, p.text),
                            DiffLineKind::Context => ("", p.text2, p.text2),
                        };
                        body = body.child(
                            div()
                                .relative()
                                .flex()
                                .bg(bg)
                                .children(marked.then(|| {
                                    div().absolute().left_0().top_0().bottom_0().w(px(2.0)).bg(p.text)
                                }))
                                .child(div().w(px(40.0)).flex().justify_end().text_color(p.faint).flex_none().child(SharedString::from(old_no.clone())))
                                .child(div().w(px(40.0)).flex().justify_end().text_color(p.faint).flex_none().child(SharedString::from(new_no.clone())))
                                .child(div().w(px(22.0)).flex().justify_center().text_color(sign_color).flex_none().child(sign))
                                .child(div().text_color(fg).child(SharedString::from(text.clone()))),
                        );
                    }
                    DiffItem::More(t) => {
                        body = body.child(div().pl(px(102.0)).py(px(4.0)).font_family(SANS).text_color(p.muted).child(SharedString::from(t.clone())));
                    }
                    DiffItem::LineNote { .. } => {}
                }
            }
            card = card.child(body);
        }
        card
    }

    fn render_live_changes_side(&self, model: &ReviewChangesModel, p: &Palette, cx: &mut Context<Self>) -> Div {
        let mut files = div()
            .id("turnout-diff-side")
            .when_some(self.live.as_ref(), |el, l| el.track_scroll(&l.changes_files_scroll))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0));
        for (idx, f) in model.side_files.iter().enumerate() {
            let code_color = match f.status {
                FileStatus::Added => p.added,
                FileStatus::Deleted => p.failed,
                FileStatus::Modified => p.text2,
            };
            let is_sel = f.selected;
            files = files.child(
                div().mx(px(8.0)).child(
                    self.cta_wrap(
                        SharedString::from(format!("changes-side-file-{idx}")),
                        8.0,
                        p.text.opacity(0.08),
                        div()
                            .py(px(6.0))
                            .px(px(8.0))
                            .rounded(px(8.0))
                            .bg(if is_sel { p.raised } else { gpui::transparent_black() })
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .text_size(px(13.0))
                            .text_color(p.text)
                            .child(div().w(px(12.0)).font_family(MONO).text_size(px(12.0)).text_color(code_color).child(f.status.code()))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(div().line_height(px(20.0)).truncate().child(SharedString::from(f.name.clone())))
                                    .child(div().font_family(MONO).text_size(px(12.0)).line_height(px(18.0)).text_color(p.muted).truncate().child(SharedString::from(f.dir.clone()))),
                            )
                            .child(diff_counts(f.add, f.del, p)),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.select_diff_file(idx);
                                cx.notify();
                            }
                        }),
                    ),
                ),
            );
        }
        let right_w = self.live.as_ref().map_or(DEFAULT_RIGHT_WIDTH, |l| l.right_width);
        div()
            .relative()
            .w(px(right_w))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_l_1()
            .border_color(p.line)
            .flex_none()
            .child(
                div()
                    .h(px(44.0))
                    .pl(px(16.0))
                    .pr(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .flex_none()
                    .text_color(p.text)
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Files"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.side_meta.clone())))
                    .child(div().flex_1())
                    .child(
                        icon_button(IconName::ChevronsRight, false, Some(p.muted), p)
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|this, _, _, cx| {
                                    this.right_open = false;
                                    cx.notify();
                                }),
                            ),
                    ),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(files)
                    .children(self.live.as_ref().map(|l| vertical_scrollbar(&l.changes_files_scroll, p))),
            )
            .child(div().p(px(16.0)).text_size(px(12.0)).text_color(p.muted).child(SharedString::from(model.side_note.clone())))
            .child(self.render_resize_handle(ResizeTarget::Right, p, cx))
    }
}
