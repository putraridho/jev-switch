use super::*;

impl TurnoutShell {
    pub(super) fn render_live_title_bar(&self, width: f32, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let on_changes = live.surface == ActiveSurface::Changes;
        let on_settings = live.surface == ActiveSurface::Settings;
        let (files, add, del) = (live.diff.file_count, live.diff.added, live.diff.deleted);

        let left_btn = self
            .cta_wrap(
                "title-left-toggle",
                8.0,
                p.text.opacity(0.10),
                icon_button(IconName::PanelLeft, show_left, None, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.left_open = !this.left_open;
                    cx.notify();
                }),
            );

        let right_btn = self
            .cta_wrap(
                "title-right-toggle",
                8.0,
                p.text.opacity(0.10),
                icon_button(IconName::PanelRight, show_right, None, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.right_open = !this.right_open;
                    cx.notify();
                }),
            );

        let settings_btn = self
            .cta_wrap(
                "title-settings",
                8.0,
                p.text.opacity(0.10),
                icon_button(IconName::Settings, on_settings, None, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        l.popup = None;
                        l.surface = if l.surface == ActiveSurface::Settings {
                            ActiveSurface::Chat
                        } else {
                            ActiveSurface::Settings
                        };
                        cx.notify();
                    }
                }),
            );

        let hover_bg = p.text.opacity(0.10);
        let active_bg = p.raised;
        let hover_border = p.line_strong;
        let hover_text = p.text;

        let mut bar = div()
            .h(px(46.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(10.0))
            .pl(px(16.0))
            .pr(px(12.0))
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.line)
            .flex_none()
            .font_family(SANS)
            .text_color(p.text)
            .child(div().w(px(60.0)).flex_none())
            .child(left_btn)
            .child(div().ml(px(6.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Turnout"))
            .child(div().flex_1());

        if files > 0 || on_changes {
            let label = if files == 0 {
                "Clean".to_owned()
            } else if files == 1 {
                "1 file".to_owned()
            } else {
                format!("{files} files")
            };
            bar = bar.child(
                div()
                    .id("title-changes")
                    .relative()
                    .h(px(28.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(if on_changes { p.raised } else { gpui::transparent_black() })
                    .hover(move |s| s.bg(hover_bg).border_color(hover_border).text_color(hover_text))
                    .active(move |s| s.bg(active_bg))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .text_size(px(12.0))
                    .text_color(if on_changes { p.text } else { p.text2 })
                    .cursor_pointer()
                    .on_hover(cx.listener(|this, over: &bool, _, cx| {
                        this.set_hovered(SharedString::from("title-changes"), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.popup = None;
                                LiveUiState::spawn_diff_refresh(&l.handle, l.chat.workspace.clone(), None, cx);
                                l.surface = if l.surface == ActiveSurface::Changes {
                                    ActiveSurface::Chat
                                } else {
                                    ActiveSurface::Changes
                                };
                                cx.notify();
                            }
                        }),
                    )
                    .children(self.hover_sheen("title-changes", 8.0, p.hover.opacity(0.65)))
                    .child(turnout_icon(IconName::Changes, 12.0, p.muted))
                    .child(label)
                    .children((add > 0 || del > 0).then(|| diff_counts(add, del, p))),
            );
        }

        bar.child(settings_btn).child(right_btn)
    }

    pub(super) fn render_live_sessions(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let model = &live.sidebar;
        let active_count: usize = model
            .groups
            .iter()
            .flat_map(|g| g.rows.iter())
            .filter(|r| matches!(r.status, Status::Working | Status::Needs | Status::Failed))
            .count();
        let meta_label = if active_count > 0 {
            format!("{active_count} active")
        } else {
            model.meta.clone()
        };
        let header = div()
            .h(px(44.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .pl(px(16.0))
            .pr(px(8.0))
            .flex_none()
            .text_color(p.text)
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Sessions"))
            .children((!meta_label.is_empty()).then(|| {
                div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(meta_label))
            }))
            .child(div().flex_1())
            .child(
                self.cta_wrap(
                    "sessions-search",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::Search, false, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if let Some(l) = &mut this.live {
                            l.surface = ActiveSurface::Chat;
                            l.popup = Some(OpenPopup::Commands);
                            window.focus(&l.focus, cx);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                self.cta_wrap(
                    "sessions-new",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::Plus, false, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| {
                        if let Some(l) = &mut this.live {
                            l.staged.clear();
                            l.popup = None;
                            l.surface = ActiveSurface::Chat;
                            l.handle.new_session();
                            window.focus(&l.focus, cx);
                            cx.notify();
                        }
                    }),
                ),
            )
            .child(
                self.cta_wrap(
                    "sessions-collapse",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::ChevronsLeft, false, Some(p.muted), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.left_open = false;
                        cx.notify();
                    }),
                ),
            );

        let needs_count: usize = model
            .groups
            .iter()
            .flat_map(|g| g.rows.iter())
            .filter(|r| matches!(r.status, Status::Needs | Status::Failed))
            .count();
        let needs_label = if needs_count > 0 {
            format!("Needs you {needs_count}")
        } else {
            "Needs you".to_owned()
        };
        let mut filter_bar = div().flex().items_center().gap(px(2.0)).px(px(8.0)).pb(px(10.0)).flex_none();
        for (filter, lbl, id) in [
            (SessionFilter::All, "All".to_owned(), "sessions-filter-all"),
            (SessionFilter::NeedsYou, needs_label, "sessions-filter-needs"),
            (SessionFilter::ThisFolder, "This folder".to_owned(), "sessions-filter-folder"),
        ] {
            let on = live.session_filter == filter;
            filter_bar = filter_bar.child(
                self.cta_wrap(
                    id,
                    6.0,
                    p.text.opacity(0.08),
                    div()
                        .py(px(4.0))
                        .px(px(8.0))
                        .rounded(px(6.0))
                        .bg(if on { p.raised } else { gpui::transparent_black() })
                        .text_size(px(12.0))
                        .whitespace_nowrap()
                        .text_color(if on { p.text } else { p.text2 })
                        .child(SharedString::from(lbl)),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.session_filter = filter;
                            cx.notify();
                        }
                    }),
                ),
            );
        }

        let mut list = div()
            .id("turnout-sessions-scroll")
            .track_scroll(&live.sessions_scroll)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .px(px(8.0));

        for group in &model.groups {
            let visible_rows: Vec<_> = group
                .rows
                .iter()
                .filter(|r| match live.session_filter {
                    SessionFilter::All => true,
                    SessionFilter::NeedsYou => matches!(r.status, Status::Needs | Status::Failed) || r.selected,
                    SessionFilter::ThisFolder => r.in_folder,
                })
                .collect();
            if visible_rows.is_empty() {
                continue;
            }
            if let Some(label) = &group.label {
                list = list.child(
                    div()
                        .pt(px(12.0))
                        .pb(px(4.0))
                        .pl(px(22.0))
                        .pr(px(8.0))
                        .text_size(px(12.0))
                        .text_color(p.faint)
                        .child(SharedString::from(label.clone())),
                );
            }
            for row in visible_rows {
                let row_id = row.id.clone();
                let note_color = match row.status {
                    Status::Failed => p.failed,
                    Status::Needs => p.needs,
                    _ => p.muted,
                };
                let mut text_col = div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .line_height(px(20.0))
                                    .font_weight(if row.selected { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                                    .child(SharedString::from(row.title.clone())),
                            )
                            .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(row.time.clone()))),
                    );
                if !row.note.is_empty() {
                    text_col = text_col.child(
                        div()
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(note_color)
                            .truncate()
                            .child(SharedString::from(row.note.clone())),
                    );
                }
                let hover_bg = p.text.opacity(0.08);
                let is_selected = row.selected;
                let row_key = SharedString::from(format!("session-row-{}", row.id));
                let row_hover_key = row_key.clone();
                let sheen = self.hover_sheen(row_key.as_ref(), 8.0, hover_bg);
                list = list.child(
                    div()
                        .id(row_key)
                        .relative()
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .py(px(match live.spacing {
                            Spacing::Compact => 4.0,
                            Spacing::Comfortable => 6.0,
                        }))
                        .px(px(8.0))
                        .rounded(px(8.0))
                        .bg(if is_selected { p.raised } else { gpui::transparent_black() })
                        .hover(move |s| s.bg(hover_bg))
                        .active(|s| s.top(px(1.0)))
                        .text_size(px(13.0))
                        .text_color(p.text)
                        .cursor_pointer()
                        .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                            this.set_hovered(row_hover_key.clone(), *over, cx);
                        }))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                if let Some(l) = &mut this.live {
                                    l.popup = None;
                                    l.surface = ActiveSurface::Chat;
                                    l.handle.open_session(row_id.clone());
                                    window.focus(&l.focus, cx);
                                    cx.notify();
                                }
                            }),
                        )
                        .children(sheen)
                        .child(div().mt(px(7.0)).flex().child(pulsing_status_dot(format!("side-dot-{}", row.id), row.status, p)))
                        .child(text_col),
                );
            }
        }

        let folder_hover_bg = p.hover;
        let folder_hover_border = p.line_strong;
        let folder_active_bg = p.raised;
        let folder_switch = div()
            .id("folder-switch")
            .relative()
            .flex()
            .items_center()
            .gap(px(8.0))
            .py(px(8.0))
            .px(px(10.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .hover(move |s| s.bg(folder_hover_bg).border_color(folder_hover_border))
            .active(move |s| s.bg(folder_active_bg))
            .text_size(px(13.0))
            .text_color(p.text)
            .cursor_pointer()
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                this.set_hovered(SharedString::from("folder-switch"), *over, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.prompt_switch_folder(cx);
                }),
            )
            .children(self.hover_sheen("folder-switch", 8.0, p.hover.opacity(0.65)))
            .child(turnout_icon(IconName::Folder, 13.0, p.muted))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().line_height(px(20.0)).truncate().child(SharedString::from(model.folder.name.clone())))
                    .child(
                        div()
                            .font_family(MONO)
                            .text_size(px(12.0))
                            .line_height(px(18.0))
                            .text_color(p.muted)
                            .truncate()
                            .child(SharedString::from(model.folder.path.clone())),
                    ),
            )
            .child(turnout_icon(IconName::ChevronsUpDown, 13.0, p.muted));

        div()
            .relative()
            .w(px(live.left_width))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_r_1()
            .border_color(p.line)
            .flex_none()
            .child(header)
            .child(filter_bar)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(list)
                    .child(vertical_scrollbar(&live.sessions_scroll, p)),
            )
            .child(div().px(px(8.0)).pt(px(6.0)).pb(px(8.0)).child(folder_switch))
            .child(self.render_resize_handle(ResizeTarget::Left, p, cx))
    }

    pub(super) fn render_live_details(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let model = &live.details;

        let header = div()
            .h(px(44.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .pl(px(16.0))
            .pr(px(8.0))
            .flex_none()
            .text_color(p.text)
            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Details"))
            .child(div().flex_1())
            .child(
                self.cta_wrap(
                    "details-collapse",
                    8.0,
                    p.text.opacity(0.10),
                    icon_button(IconName::ChevronsRight, false, Some(p.muted), p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        this.right_open = false;
                        cx.notify();
                    }),
                ),
            );

        let usage_header = self
            .cta_wrap(
                "details-sec-usage",
                0.0,
                p.text.opacity(0.06),
                section_header(model.usage_title.clone(), live.usage_open, &model.usage_meta, p),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        l.usage_open = !l.usage_open;
                        l.details = l.handle.load_details(l.usage_open, l.diff.file_count);
                        cx.notify();
                    }
                }),
            );

        let mut scroll_body = div().flex().flex_col().child(usage_header);

        if live.usage_open {
            let mut body = div().flex().flex_col().gap(px(12.0)).pt(px(4.0)).px(px(14.0)).pb(px(14.0));
            for entry in &model.usage {
                match entry {
                    UsageEntry::Meter { provider, label, note, percent, sub_note } => {
                        let pct = (*percent).min(100);
                        let tone = p.usage_tone(pct);
                        body = body.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(6.0))
                                .text_size(px(13.0))
                                .text_color(p.text)
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.0))
                                        .child(brand_mark(*provider, 13.0, p.text2))
                                        .child(div().flex_1().child(SharedString::from(label.clone())))
                                        .child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())))
                                        .child(div().font_family(MONO).text_size(px(12.0)).text_color(tone).child(format!("{pct}%"))),
                                )
                                .child(
                                    div()
                                        .h(px(3.0))
                                        .rounded(px(2.0))
                                        .bg(p.line)
                                        .child(div().h(px(3.0)).rounded(px(2.0)).w(gpui::relative(f32::from(pct) / 100.0)).bg(tone)),
                                ),
                        );
                        if let Some(sub) = sub_note {
                            body = body.child(
                                div()
                                    .mt(px(-6.0))
                                    .pl(px(24.0))
                                    .text_size(px(12.0))
                                    .line_height(px(18.0))
                                    .text_color(p.text2)
                                    .child(SharedString::from(sub.clone())),
                            );
                        }
                    }
                    UsageEntry::Row { label, note, percent, value, action } => {
                        let off = !action.is_empty();
                        let mut top = div()
                            .flex()
                            .items_center()
                            .gap(px(8.0))
                            .child(div().w(px(16.0)).flex_none())
                            .child(div().flex_1().child(SharedString::from(label.clone())));
                        if !note.is_empty() {
                            top = top.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(note.clone())));
                        }
                        if let Some(pct) = percent {
                            let clamped = (*pct).min(100);
                            let tone = p.usage_tone(clamped);
                            top = top.child(div().font_family(MONO).text_size(px(12.0)).text_color(tone).child(format!("{clamped}%")));
                        }
                        if !value.is_empty() {
                            let bal_tone = if value.starts_with("$-") || value.starts_with("-$") || value == "$0.00" {
                                p.failed
                            } else {
                                p.text
                            };
                            top = top.child(div().font_family(MONO).text_size(px(12.0)).text_color(bal_tone).child(SharedString::from(value.clone())));
                        }
                        if !action.is_empty() {
                            top = top.child(div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(action.clone())));
                        }
                        let mut item = div()
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .text_size(px(13.0))
                            .text_color(if off { p.muted } else { p.text })
                            .child(top);
                        if let Some(pct) = percent {
                            let clamped = (*pct).min(100);
                            let tone = p.usage_tone(clamped);
                            item = item.child(
                                div()
                                    .h(px(3.0))
                                    .rounded(px(2.0))
                                    .bg(p.line)
                                    .child(div().h(px(3.0)).rounded(px(2.0)).w(gpui::relative(f32::from(clamped) / 100.0)).bg(tone)),
                            );
                        }
                        body = body.child(item);
                    }
                    UsageEntry::Provider { provider, label, note, windows, value, action } => {
                        let card = render_provider_usage(*provider, label, note, windows, value, action, p);
                        if !action.is_empty() {
                            body = body.child(
                                self.cta_wrap(
                                    SharedString::from(format!("details-setup-{label}")),
                                    6.0,
                                    p.text.opacity(0.08),
                                    card,
                                    cx,
                                )
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(l) = &mut this.live {
                                            l.settings_section = SettingsSection::ModelsAndRouting;
                                            l.surface = ActiveSurface::Settings;
                                            cx.notify();
                                        }
                                    }),
                                ),
                            );
                        } else {
                            body = body.child(card);
                        }
                    }
                }
            }
            scroll_body = scroll_body.child(body);
        }

        let session_open = live.files_open || live.workers_open;
        let turns_count = live.chat.messages.iter().filter(|m| m.role == ChatRole::User).count();
        let (add_total, del_total) = live
            .diff
            .review
            .side_files
            .iter()
            .fold((0_u32, 0_u32), |(a, d), f| (a + f.add, d + f.del));
        let session_header = div()
            .border_t_1()
            .border_color(p.line)
            .py(px(9.0))
            .px(px(14.0))
            .flex()
            .items_center()
            .gap(px(6.0))
            .child(turnout_icon(
                if session_open { IconName::ChevronDown } else { IconName::ChevronRight },
                14.0,
                if session_open { p.text2 } else { p.muted },
            ))
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .child("This session"),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(11.5))
                    .text_color(p.text2)
                    .child(format!(
                        "{turns_count} {} ·",
                        if turns_count == 1 { "turn" } else { "turns" }
                    ))
                    .child(diff_counts(add_total, del_total, p)),
            );
        scroll_body = scroll_body.child(
            self.cta_wrap("details-sec-session", 0.0, p.text.opacity(0.06), session_header, cx).on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        let next = !(l.files_open || l.workers_open);
                        l.files_open = next;
                        l.workers_open = next;
                        if next {
                            LiveUiState::spawn_diff_refresh(&l.handle, l.chat.workspace.clone(), None, cx);
                        }
                        cx.notify();
                    }
                }),
            ),
        );

        if session_open {
            let mut s_body = div().flex().flex_col().gap(px(10.0)).pt(px(4.0)).px(px(12.0)).pb(px(14.0));
            if !live.chat.background.is_empty() {
                s_body = s_body.child(div().px(px(2.0)).text_size(px(11.0)).text_color(p.muted).child("Workers"));
                for bg in &live.chat.background {
                    let bg_id = format!("bg-{}", bg.chat_id);
                    let st = if bg.waiting {
                        Status::Needs
                    } else if bg.busy {
                        Status::Working
                    } else {
                        Status::Done
                    };
                    s_body = s_body.child(
                        self.cta_wrap(
                            SharedString::from(format!("details-worker-{}", bg.chat_id)),
                            8.0,
                            p.text.opacity(0.08),
                            div()
                                .py(px(5.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(p.text)
                                .child(status_dot(st, p))
                                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(bg.title.clone()))),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(l) = &mut this.live {
                                    l.handle.open_session(bg_id.clone());
                                    l.surface = ActiveSurface::Chat;
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                }
            }
            if live.diff.review.side_files.is_empty() {
                s_body = s_body.child(
                    div()
                        .px(px(2.0))
                        .text_size(px(12.0))
                        .text_color(p.muted)
                        .child("Working tree clean."),
                );
            } else {
                for (idx, f) in live.diff.review.side_files.iter().enumerate() {
                    let code_color = match f.status {
                        FileStatus::Added => p.added,
                        FileStatus::Deleted => p.failed,
                        FileStatus::Modified => p.text2,
                    };
                    s_body = s_body.child(
                        self.cta_wrap(
                            SharedString::from(format!("details-file-{idx}")),
                            8.0,
                            p.text.opacity(0.08),
                            div()
                                .py(px(5.0))
                                .px(px(8.0))
                                .rounded(px(8.0))
                                .flex()
                                .items_center()
                                .gap(px(8.0))
                                .text_size(px(12.0))
                                .text_color(p.text)
                                .child(div().w(px(12.0)).font_family(MONO).text_color(code_color).child(f.status.code()))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().child(SharedString::from(f.name.clone())))
                                        .children((!f.dir.is_empty()).then(|| {
                                            div()
                                                .font_family(MONO)
                                                .text_size(px(11.0))
                                                .text_color(p.muted)
                                                .truncate()
                                                .child(SharedString::from(f.dir.clone()))
                                        })),
                                )
                                .child(diff_counts(f.add, f.del, p)),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                if let Some(l) = &mut this.live {
                                    l.select_diff_file(idx);
                                    l.surface = ActiveSurface::Changes;
                                    cx.notify();
                                }
                            }),
                        ),
                    );
                }
                s_body = s_body.child(
                    div().pt(px(2.0)).child(
                        self.cta_wrap(
                            "details-review-all",
                            8.0,
                            p.text.opacity(0.10),
                            button("Review all changes", ButtonVariant::Secondary, Some(IconName::Changes), None, p),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                if let Some(l) = &mut this.live {
                                    LiveUiState::spawn_diff_refresh(&l.handle, l.chat.workspace.clone(), None, cx);
                                    l.surface = ActiveSurface::Changes;
                                    cx.notify();
                                }
                            }),
                        ),
                    ),
                );
            }
            scroll_body = scroll_body.child(s_body);
        }

        div()
            .relative()
            .w(px(live.right_width))
            .h_full()
            .flex()
            .flex_col()
            .bg(p.chrome)
            .border_l_1()
            .border_color(p.line)
            .flex_none()
            .child(header)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .id("details-scroll")
                            .track_scroll(&live.details_scroll)
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .child(scroll_body),
                    )
                    .child(vertical_scrollbar(&live.details_scroll, p)),
            )
            .child(self.render_resize_handle(ResizeTarget::Right, p, cx))
    }
}
