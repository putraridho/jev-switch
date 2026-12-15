use super::*;

impl TurnoutShell {
    pub(super) fn render_live_chat(
        &self,
        width: f32,
        height: f32,
        p: &Palette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut root = div().size_full().relative().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let show_left = self.left_open && width >= 860.0;
        let show_right = self.right_open && width >= 1040.0;
        let folder_title = live.sidebar.folder.name.clone();
        let elapsed_secs = live.turn_started_at.map(|t| t.elapsed().as_secs());
        let total_stream = live.chat.streaming_text.len();
        let revealed = if !live.chat.busy || cx.reduce_motion() {
            live.revealed_bytes.set(total_stream);
            total_stream
        } else {
            let cur = live.revealed_bytes.get().min(total_stream);
            if cur < total_stream {
                let now = Instant::now();
                let dt = now.saturating_duration_since(live.last_reveal_at.get()).as_secs_f32().clamp(0.001, 0.05);
                live.last_reveal_at.set(now);
                let remaining = total_stream - cur;
                let rate = (remaining as f32 * 14.0).max(90.0);
                let step = ((rate * dt).round() as usize).max(1).min(remaining);
                let mut next = (cur + step).min(total_stream);
                while next < total_stream && !live.chat.streaming_text.is_char_boundary(next) {
                    next += 1;
                }
                live.revealed_bytes.set(next);
                if next < total_stream {
                    window.request_animation_frame();
                }
                next
            } else {
                live.last_reveal_at.set(Instant::now());
                cur
            }
        };
        let mut center_model = center_from_session_state_revealed(
            &live.chat,
            &folder_title,
            &live.draft,
            &live.staged,
            live.popup == Some(OpenPopup::SessionActions),
            live.steps_open,
            elapsed_secs,
            Some(revealed),
        );
        enrich_file_chips(&mut center_model.items, &live.diff.review.files, &live.chat.workspace);
        let session_key = live.current_session_key();
        if let Some(custom) = live.custom_titles.get(&session_key) {
            if let Some(ConversationItem::Heading { title, .. }) = center_model.items.first_mut() {
                *title = custom.clone();
            }
        }
        let context_percent = center_model.composer.percent;

        let transcript = self.render_scrollable_transcript(&center_model.items, p, cx);
        let composer_dock = self.render_interactive_composer(&center_model.composer, window, p, cx);

        let center_col = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if let Some(l) = &mut this.live {
                        if l.popup.take().is_some() {
                            cx.notify();
                        }
                    }
                }),
            )
            .child(transcript)
            .child(composer_dock);

        let mut body = div().flex_1().min_h_0().flex();
        if show_left {
            body = body.child(self.render_live_sessions(p, cx));
        }
        body = body.child(center_col);
        if show_right {
            body = body.child(self.render_live_details(p, cx));
        }

        root = root.child(self.render_live_title_bar(width, p, cx)).child(body);

        if let Some(popup) = live.popup {
            match popup {
                OpenPopup::Commands => {
                    let menu = self
                        .render_interactive_command_menu(p, cx)
                        .with_animation("popup-commands", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let x = if show_left { live.left_width + 24.0 } else { 24.0 };
                    let y = (height - 690.0).clamp(56.0, 220.0);
                    root = root.child(overlay(x, y, menu));
                }
                OpenPopup::Mode => {
                    let menu = self
                        .render_interactive_mode_menu(p, cx)
                        .with_animation("popup-mode", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let x = if show_left { live.left_width + 70.0 } else { 70.0 };
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(x))
                            .bottom(px(62.0))
                            .flex()
                            .flex_col()
                            .child(menu),
                    );
                }
                OpenPopup::Models => {
                    let menu = self
                        .render_interactive_model_menu(p, cx)
                        .with_animation("popup-models", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let x = if show_left { live.left_width + 132.0 } else { 132.0 };
                    root = root.child(
                        div()
                            .absolute()
                            .left(px(x))
                            .bottom(px(62.0))
                            .flex()
                            .flex_col()
                            .child(menu),
                    );
                }
                OpenPopup::SessionActions => {
                    let menu = self
                        .render_interactive_session_menu(context_percent, p, cx)
                        .with_animation("popup-session", smooth_transition(), |el, t| {
                            el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                        });
                    let right_pad = if show_right { live.right_width + 34.0 } else { 36.0 };
                    let x = (width - right_pad - 300.0).max(24.0);
                    root = root.child(overlay(x, 112.0, menu));
                    if let Some(sub) = live.session_submenu {
                        let sub_el = self
                            .render_interactive_session_submenu(sub, p, cx)
                            .with_animation("popup-session-sub", smooth_transition(), |el, t| {
                                el.opacity(t).relative().top(px(4.0 * (1.0 - t)))
                            });
                        let sub_w = 210.0;
                        let sub_x = if x - sub_w - 8.0 >= 16.0 {
                            x - sub_w - 8.0
                        } else {
                            x + 308.0
                        };
                        let sub_y = match sub {
                            SessionSubmenu::Tag => 176.0,
                            SessionSubmenu::Verify => 328.0,
                        };
                        root = root.child(overlay(sub_x, sub_y, sub_el));
                    }
                }
            }
        }
        if let Some(pending) = &live.pending_rewind {
            root = root.child(self.render_rewind_confirm_modal(pending, p, cx));
        }
        if let Some(msg) = &live.toast {
            root = root.child(
                div()
                    .absolute()
                    .bottom(px(20.0))
                    .right(px(if show_right { live.right_width + 20.0 } else { 20.0 }))
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(8.0))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.line_strong)
                    .shadow_md()
                    .font_family(SANS)
                    .text_size(px(12.0))
                    .text_color(p.text)
                    .child(msg.clone()),
            );
        }
        root
    }

    fn render_scrollable_transcript(&self, items: &[ConversationItem], p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let empty_map = HashMap::new();
        let (chat_id, overrides, body_px, copied_key, hovered_rewind) = match &self.live {
            Some(l) => (
                l.chat.chat_id,
                &l.step_overrides,
                f32::from(l.text_size.px()),
                l.copied_key.as_deref(),
                l.hovered_rewind,
            ),
            None => (0, &empty_map, 13.0, None, None),
        };
        let entity_step = cx.entity().downgrade();
        let entity_copy = cx.entity().downgrade();
        let entity_file = cx.entity().downgrade();
        let entity_rewind = cx.entity().downgrade();
        let entity_hover = cx.entity().downgrade();
        let mut inner = render_conversation_interactive_for_chat(
            chat_id,
            items,
            overrides,
            body_px,
            copied_key,
            hovered_rewind,
            TurnActionHandlers {
                on_toggle_step: move |idx: usize, next_open: bool, _: &mut Window, cx: &mut App| {
                    let _ = entity_step.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            l.step_overrides.insert(idx, next_open);
                            cx.notify();
                        }
                    });
                },
                on_copy: move |key: SharedString, text: String, _: &mut Window, cx: &mut App| {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    let _ = entity_copy.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            let expected = key.clone();
                            l.copied_key = Some(key);
                            cx.notify();
                            cx.spawn(async move |weak, cx| {
                                cx.background_executor().timer(Duration::from_millis(1500)).await;
                                let _ = weak.update(cx, |shell, cx| {
                                    if let Some(l) = &mut shell.live {
                                        if l.copied_key.as_ref() == Some(&expected) {
                                            l.copied_key = None;
                                            cx.notify();
                                        }
                                    }
                                });
                            })
                            .detach();
                        }
                    });
                },
                on_open_file: move |path: String, _: &mut Window, cx: &mut App| {
                    let _ = entity_file.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            l.popup = None;
                            l.session_submenu = None;
                            if let Some(idx) = find_diff_file_index(&path, &l.diff.review.files, &l.chat.workspace) {
                                l.select_diff_file(idx);
                            }
                            LiveUiState::spawn_diff_refresh(&l.handle, l.chat.workspace.clone(), Some(path), cx);
                            l.surface = ActiveSurface::Changes;
                            cx.notify();
                        }
                    });
                },
                on_rewind: move |turn_idx: usize, files: Vec<String>, _: &mut Window, cx: &mut App| {
                    let _ = entity_rewind.update(cx, |this, cx| {
                        let toast_msg = if let Some(l) = &mut this.live {
                            l.popup = None;
                            l.session_submenu = None;
                            l.hovered_rewind = None;
                            match user_message_id_for_turn(&l.chat.messages, turn_idx)
                                .and_then(|msg_id| l.handle.rewind_preview(msg_id).map(|res| (msg_id, res)))
                            {
                                Some((message_id, Ok(preview))) => {
                                    let target_files = if preview.files.is_empty() { files } else { preview.files };
                                    l.pending_rewind = Some(PendingRewind {
                                        message_id,
                                        files: target_files,
                                        turns: preview.turns,
                                    });
                                    cx.notify();
                                    None
                                }
                                Some((_, Err(reason))) => Some(format!("Cannot rewind: {reason}")),
                                None => Some("No checkpoint available for this turn".to_owned()),
                            }
                        } else {
                            None
                        };
                        if let Some(msg) = toast_msg {
                            this.show_toast(msg, cx);
                        }
                    });
                },
                on_hover_rewind: move |idx: Option<usize>, _: &mut Window, cx: &mut App| {
                    let _ = entity_hover.update(cx, |this, cx| {
                        if let Some(l) = &mut this.live {
                            if l.hovered_rewind != idx {
                                l.hovered_rewind = idx;
                                cx.notify();
                            }
                        }
                    });
                },
            },
            p,
        );
        if let Some(ConversationItem::Heading { .. }) = items.first() {
            let hover_bg = p.text.opacity(0.10);
            let more_hit = div()
                .id("session-more-btn")
                .absolute()
                .top(px(32.0))
                .right(px(24.0))
                .size(px(28.0))
                .rounded(px(8.0))
                .hover(move |s| s.bg(hover_bg))
                .cursor_pointer()
                .on_hover(cx.listener(|this, over: &bool, _, cx| {
                    this.set_hovered(SharedString::from("session-more-btn"), *over, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        if let Some(l) = &mut this.live {
                            l.popup = if l.popup == Some(OpenPopup::SessionActions) {
                                None
                            } else {
                                Some(OpenPopup::SessionActions)
                            };
                            cx.notify();
                        }
                    }),
                )
                .children(self.hover_sheen("session-more-btn", 8.0, hover_bg));
            inner = inner.relative().child(more_hit);
        }
        let pin_hook = self.live.as_ref().filter(|l| l.pin_to_bottom).map(|l| {
            let scroll = l.transcript_scroll.clone();
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    let max_y = f32::from(scroll.max_offset().y);
                    let scrolled = (-f32::from(scroll.offset().y)).max(0.0);
                    let gap = max_y - scrolled;
                    if max_y > 0.5 && gap > 0.5 {
                        if gap <= 1.5 {
                            scroll.set_offset(point(px(0.0), px(-max_y)));
                        } else {
                            let step = (gap * 0.28).max(1.5).min(gap);
                            scroll.set_offset(point(px(0.0), px(-(scrolled + step))));
                            window.request_animation_frame();
                        }
                    }
                },
            )
            .absolute()
            .inset_0()
            .into_any_element()
        });
        let scroll_el = div()
            .id("turnout-transcript-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .when_some(self.live.as_ref(), |el, l| el.track_scroll(&l.transcript_scroll))
            .on_scroll(cx.listener(|this, ev: &gpui::ScrollEvent, _, _| {
                if ev.delta.pixel_delta(px(20.0)).y > px(0.0) {
                    if let Some(l) = &mut this.live {
                        l.pin_to_bottom = false;
                    }
                }
            }))
            .child(inner.w_full().min_w_0());
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(scroll_el)
            .children(pin_hook)
            .children(self.live.as_ref().map(|l| vertical_scrollbar(&l.transcript_scroll, p)))
            .into_any_element()
    }

    fn render_interactive_composer(
        &self,
        spec: &ComposerSpec,
        window: &mut Window,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Div {
        let Some(live) = &self.live else {
            return div();
        };
        let focused = live.focus.is_focused(window);
        let drag_active = live.drag_over_files && cx.has_active_drag();
        let border = if drag_active {
            p.text
        } else if spec.approval.is_some() {
            Palette::rgba_hex(0xD9A441, 0.40)
        } else if focused {
            p.text2
        } else {
            p.line_strong
        };

        let mut box_el = div()
            .w_full()
            .rounded(px(14.0))
            .border_1()
            .border_color(border)
            .bg(p.surface)
            .overflow_hidden()
            .font_family(SANS)
            .flex()
            .flex_col()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| {
                    if let Some(l) = &this.live {
                        window.focus(&l.focus, cx);
                    }
                }),
            );

        if let Some(perm) = &live.chat.pending_permission {
            let req_allow = perm.request_id.clone();
            let req_deny = perm.request_id.clone();
            let req_always = perm.request_id.clone();
            let bar = div()
                .flex()
                .items_center()
                .gap(px(12.0))
                .py(px(10.0))
                .pl(px(16.0))
                .pr(px(12.0))
                .bg(Palette::rgba_hex(0xD9A441, 0.10))
                .border_b_1()
                .border_color(Palette::rgba_hex(0xD9A441, 0.28))
                .text_size(px(13.0))
                .text_color(p.text)
                .child(status_dot(Status::Needs, p))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_baseline()
                        .gap(px(6.0))
                        .min_w_0()
                        .child(format!("{} wants to run", perm.tool))
                        .child(
                            div()
                                .font_family(MONO)
                                .text_size(px(12.0))
                                .truncate()
                                .child(SharedString::from(perm.summary.clone())),
                        ),
                )
                .children(perm.can_always.then(|| {
                    self.cta_wrap(
                        "approval-always",
                        8.0,
                        p.text.opacity(0.10),
                        button(
                            perm.always_label.clone().unwrap_or_else(|| "Always allow".into()),
                            ButtonVariant::Secondary,
                            None,
                            None,
                            p,
                        ),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.answer_permission(req_always.clone(), ChatDecision::AllowAlways);
                                cx.notify();
                            }
                        }),
                    )
                }))
                .child(
                    self.cta_wrap(
                        "approval-deny",
                        8.0,
                        p.text.opacity(0.10),
                        button("Not now", ButtonVariant::Ghost, None, None, p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.answer_permission(req_deny.clone(), ChatDecision::Deny);
                                cx.notify();
                            }
                        }),
                    ),
                )
                .child(
                    self.cta_wrap(
                        "approval-run",
                        8.0,
                        p.bg.opacity(0.14),
                        button("Run", ButtonVariant::Attention, None, Some("⌘↵"), p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.answer_permission(req_allow.clone(), ChatDecision::Allow);
                                cx.notify();
                            }
                        }),
                    ),
                );
            box_el = box_el.child(bar);
        }

        if !live.chat.queued.is_empty() {
            let mut q_col = div()
                .mx(px(12.0))
                .mt(px(10.0))
                .p(px(4.0))
                .rounded(px(8.0))
                .bg(p.well)
                .border_1()
                .border_color(p.line)
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .py(px(4.0))
                        .px(px(8.0))
                        .text_size(px(12.0))
                        .child(div().text_color(p.text2).font_weight(FontWeight::MEDIUM).child("Queued"))
                        .child(div().text_color(p.faint).child(format!("{}", live.chat.queued.len()))),
                );
            let row_hover = p.raised;
            for (idx, q) in live.chat.queued.iter().enumerate() {
                let qid = q.id;
                let summary = match (q.prompt.trim().is_empty(), q.attachments.len()) {
                    (true, 0) => String::new(),
                    (true, 1) => q.attachments[0].name.clone(),
                    (true, n) => format!("{} + {} more", q.attachments[0].name, n - 1),
                    (false, 0) => q.prompt.clone(),
                    (false, 1) => format!("{} · {}", q.prompt, q.attachments[0].name),
                    (false, n) => format!("{} · {n} files", q.prompt),
                };
                q_col = q_col.child(
                    div()
                        .id(SharedString::from(format!("queued-row-{qid}")))
                        .h(px(32.0))
                        .pl(px(8.0))
                        .pr(px(4.0))
                        .rounded(px(6.0))
                        .hover(move |s| s.bg(row_hover))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .text_size(px(13.0))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.edit_queued_message(qid, window, cx);
                            }),
                        )
                        .child(div().w(px(16.0)).font_family(MONO).text_size(px(12.0)).text_color(p.faint).child(format!("{}", idx + 1)))
                        .child(div().flex_1().min_w_0().truncate().text_color(p.text).child(SharedString::from(summary)))
                        .child(
                            icon_button(IconName::Edit, false, None, p)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, window, cx| {
                                        cx.stop_propagation();
                                        this.edit_queued_message(qid, window, cx);
                                    }),
                                ),
                        )
                        .child(
                            icon_button(IconName::Close, false, None, p)
                                .cursor_pointer()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(l) = &mut this.live {
                                            if l.handle.unqueue(qid) {
                                                l.chat.queued.retain(|m| m.id != qid);
                                                cx.notify();
                                            }
                                        }
                                    }),
                                ),
                        ),
                );
            }
            box_el = box_el.child(q_col);
        }

        if !live.staged.is_empty() {
            let chips = composer_attachments_from_staged(&live.staged);
            let mut row = div().pt(px(12.0)).px(px(12.0)).flex().flex_wrap().gap(px(8.0));
            for (idx, chip) in chips.iter().enumerate() {
                row = row.child(
                    render_composer_attachment(chip, p)
                        .cursor_pointer()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                if let Some(l) = &mut this.live {
                                    if idx < l.staged.len() {
                                        l.staged.remove(idx);
                                        cx.notify();
                                    }
                                }
                            }),
                        ),
                );
            }
            box_el = box_el.child(row);
        }

        let focus = live.focus.clone();
        let entity = cx.entity();
        let ime_canvas = canvas(
            |_, _, _| (),
            move |bounds, _, window, cx| {
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
            },
        )
        .absolute()
        .inset_0();

        let has_text = !spec.text.is_empty();
        let text_size = f32::from(live.text_size.px());
        let line_h = text_size + 7.0;
        let mut text_inner = div()
            .id("composer-text-area")
            .relative()
            .pt(px(12.0))
            .px(px(16.0))
            .pb(px(4.0))
            .min_h(px(44.0))
            .max_h(px(160.0))
            .overflow_y_scroll()
            .text_size(px(text_size))
            .line_height(px(line_h))
            .cursor(CursorStyle::IBeam)
            .text_color(if has_text { p.text } else { p.muted })
            .child(ime_canvas);

        let caret_bar = || {
            div()
                .w(px(1.5))
                .h(px(text_size + 3.0))
                .rounded(px(1.0))
                .bg(p.text)
                .flex_none()
        };

        if has_text {
            let sel = live.selection_range();
            let caret = live.cursor.min(live.draft.len());
            let mut lines_col = div().w_full().min_w_0().flex().flex_col();
            let mut offset = 0_usize;
            for line_str in live.draft.split('\n') {
                let line_start = offset;
                let line_end = line_start + line_str.len();
                let mut line_row = div().w_full().min_w_0().min_h(px(line_h)).flex().flex_wrap().items_center();

                if !sel.is_empty() && sel.start < line_end && sel.end > line_start {
                    let s0 = sel.start.max(line_start) - line_start;
                    let s1 = sel.end.min(line_end) - line_start;
                    if s0 > 0 {
                        line_row = line_row.child(SharedString::from(line_str[..s0].to_owned()));
                    }
                    line_row = line_row.child(
                        div()
                            .bg(p.text.opacity(0.22))
                            .rounded(px(3.0))
                            .child(SharedString::from(line_str[s0..s1].to_owned())),
                    );
                    if s1 < line_str.len() {
                        line_row = line_row.child(SharedString::from(line_str[s1..].to_owned()));
                    }
                } else if focused && sel.is_empty() && caret >= line_start && caret <= line_end {
                    let rel = caret - line_start;
                    if rel > 0 {
                        line_row = line_row.child(SharedString::from(line_str[..rel].to_owned()));
                    }
                    line_row = line_row.child(caret_bar());
                    if rel < line_str.len() {
                        line_row = line_row.child(SharedString::from(line_str[rel..].to_owned()));
                    }
                } else if line_str.is_empty() {
                    line_row = line_row.child(" ");
                } else {
                    line_row = line_row.child(SharedString::from(line_str.to_owned()));
                }
                lines_col = lines_col.child(line_row);
                offset = line_end + 1;
            }
            text_inner = text_inner.child(lines_col);
        } else {
            let mut ph_row = div().flex().items_center().gap(px(2.0));
            if focused {
                ph_row = ph_row.child(caret_bar());
            }
            ph_row = ph_row.child(SharedString::from(spec.placeholder.clone()));
            text_inner = text_inner.child(ph_row);
        }
        box_el = box_el.child(text_inner);

        let attach_btn = self
            .cta_wrap(
                "composer-attach",
                8.0,
                p.text.opacity(0.10),
                div()
                    .size(px(30.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.bg)
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .child(turnout_icon(IconName::Attach, 15.0, p.text2)),
                cx,
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.prompt_attach_files(cx);
                }),
            );

        let mode_btn = self.render_compact_mode_button(&spec.mode, p, cx);

        let model_pill = div()
            .py(px(5.0))
            .px(px(9.0))
            .rounded(px(7.0))
            .bg(p.hover)
            .flex()
            .items_center()
            .gap(px(7.0))
            .text_size(px(12.0))
            .text_color(p.text)
            .flex_none()
            .child(brand_mark(spec.provider, 14.0, p.text))
            .child(SharedString::from(base_model_id(&spec.model).to_owned()))
            .child(div().text_color(p.muted).child(if live.work_for_hours {
                "Work for hours"
            } else {
                live.effort
            }))
            .children(live.chat.orchestrate.then(|| turnout_icon(IconName::Orchestrate, 12.0, p.muted)));

        let model_btn = self
            .cta_wrap("composer-model", 7.0, p.text.opacity(0.10), model_pill, cx)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        if l.popup == Some(OpenPopup::Models) {
                            l.popup = None;
                            l.model_submenu = None;
                        } else {
                            l.popup = Some(OpenPopup::Models);
                            l.model_submenu = match &l.chat.pin {
                                ChatPin::Provider { provider } | ChatPin::Model { provider, .. } => {
                                    Some(ModelSubmenu::Provider(*provider))
                                }
                                ChatPin::Auto => None,
                            };
                        }
                        cx.notify();
                    }
                }),
            );

        let mut controls = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .pt(px(6.0))
            .px(px(10.0))
            .pb(px(10.0))
            .child(attach_btn)
            .child(mode_btn)
            .child(model_btn)
            .child(div().flex_1())
            .child(usage_ring(spec.percent, p))
            .child(div().w(px(8.0)));

        if spec.running {
            let queue_label = if spec.queued > 0 {
                format!("Queue · {}", spec.queued)
            } else {
                "Queue".to_owned()
            };
            controls = controls
                .child(
                    self.cta_wrap(
                        "composer-stop",
                        8.0,
                        p.text.opacity(0.10),
                        button("Stop", ButtonVariant::Secondary, Some(IconName::Stop), Some("Esc"), p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(l) = &mut this.live {
                                l.handle.cancel_turn();
                                cx.notify();
                            }
                        }),
                    ),
                )
                .child(div().w(px(4.0)))
                .child(
                    self.cta_wrap(
                        "composer-queue",
                        8.0,
                        p.bg.opacity(0.14),
                        button(queue_label, ButtonVariant::Primary, Some(IconName::ArrowRight), None, p),
                        cx,
                    )
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.submit_live(cx);
                        }),
                    ),
                );
        } else {
            let ready = has_text || !live.staged.is_empty();
            let send_hover = if ready { p.bg.opacity(0.16) } else { p.text.opacity(0.12) };
            controls = controls.child(
                self.cta_wrap(
                    "composer-send",
                    8.0,
                    send_hover,
                    div()
                        .size(px(30.0))
                        .rounded(px(8.0))
                        .bg(if ready { p.text } else { p.raised })
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(turnout_icon(IconName::ArrowRight, 15.0, if ready { p.bg } else { p.muted })),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        cx.stop_propagation();
                        this.submit_live(cx);
                    }),
                ),
            );
        }
        box_el = box_el.child(controls);
        div().flex().flex_col().px(px(24.0)).pb(px(16.0)).flex_none().child(box_el)
    }

    fn render_compact_mode_button(&self, current: &str, p: &Palette, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let open = self.live.as_ref().is_some_and(|l| l.popup == Some(OpenPopup::Mode));
        let icon = match current {
            "Ask" => IconName::Ask,
            "Edit" => IconName::Edit,
            "Plan" => IconName::Plan,
            _ => IconName::AutoMode,
        };
        let pill = div()
            .py(px(4.0))
            .px(px(8.0))
            .rounded(px(7.0))
            .bg(if open { p.hover } else { gpui::transparent_black() })
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(12.0))
            .text_color(if open { p.text } else { p.text2 })
            .flex_none()
            .child(turnout_icon(icon, 13.0, if open { p.text } else { p.muted }))
            .child(SharedString::from(current.to_owned()));
        self.cta_wrap("composer-mode", 7.0, p.text.opacity(0.10), pill, cx)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    if let Some(l) = &mut this.live {
                        l.model_submenu = None;
                        l.popup = if l.popup == Some(OpenPopup::Mode) {
                            None
                        } else {
                            Some(OpenPopup::Mode)
                        };
                        cx.notify();
                    }
                }),
            )
    }
}
