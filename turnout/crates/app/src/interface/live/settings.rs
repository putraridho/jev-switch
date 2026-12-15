use super::*;

impl TurnoutShell {
    pub(super) fn render_live_settings(&self, p: &Palette, cx: &mut Context<Self>) -> Div {
        let root = div().size_full().flex().flex_col();
        let Some(live) = &self.live else {
            return root;
        };
        let model = SettingsWindowModel {
            section: live.settings_section,
            whats_new_dot: false,
            text_size: live.text_size,
            code_size_label: "Same as text".into(),
            mode: self.mode,
            spacing: live.spacing,
            releases: live.releases.clone(),
        };

        let header = div()
            .h(px(44.0))
            .w_full()
            .flex()
            .items_center()
            .gap(px(8.0))
            .px(px(16.0))
            .bg(p.chrome)
            .border_b_1()
            .border_color(p.line)
            .flex_none()
            .font_family(SANS)
            .text_color(p.text)
            .child(div().w(px(72.0)).flex_none())
            .child(div().flex_1().flex().justify_center().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Settings"))
            .child(
                self.cta_wrap(
                    "settings-done",
                    8.0,
                    p.text.opacity(0.10),
                    button("Done", ButtonVariant::Secondary, None, Some("Esc"), p),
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

        let mut nav = div()
            .relative()
            .w(px(live.settings_nav_width))
            .h_full()
            .py(px(12.0))
            .px(px(8.0))
            .bg(p.chrome)
            .border_r_1()
            .border_color(p.line)
            .flex()
            .flex_col()
            .gap(px(2.0))
            .flex_none();
        for sec in SettingsSection::ALL {
            let selected = sec == model.section;
            let key = SharedString::from(format!("settings-nav-{}", sec.label()));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.08);
            let hover_fg = p.text;
            let sheen = self.hover_sheen(key.as_ref(), 8.0, hover_bg);
            nav = nav.child(
                div()
                    .id(key)
                    .relative()
                    .h(px(32.0))
                    .px(px(10.0))
                    .rounded(px(8.0))
                    .bg(if selected { p.raised } else { gpui::transparent_black() })
                    .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
                    .active(|s| s.top(px(1.0)))
                    .flex()
                    .items_center()
                    .text_size(px(13.0))
                    .text_color(if selected { p.text } else { p.text2 })
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.settings_section = sec;
                                cx.notify();
                            }
                        }),
                    )
                    .children(sheen)
                    .child(sec.label()),
            );
        }
        nav = nav.child(self.render_resize_handle(ResizeTarget::SettingsNav, p, cx));

        let page: AnyElement = match model.section {
            SettingsSection::Appearance => self.render_settings_appearance(&model, p, cx),
            SettingsSection::ModelsAndRouting => self.render_settings_models(p, cx),
            SettingsSection::Approvals => self.render_settings_approvals(p, cx),
            SettingsSection::Folders => self.render_settings_folders(p, cx),
            SettingsSection::WhatsNew => self.render_settings_whats_new(&model, p),
            SettingsSection::Shortcuts => self.render_settings_shortcuts(p).into_any_element(),
            SettingsSection::About => self.render_settings_about(p, cx),
        };

        let scrolled_page = div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .id("turnout-settings-body-scroll")
                    .track_scroll(&live.settings_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(page),
            )
            .child(vertical_scrollbar(&live.settings_scroll, p));

        root.child(header).child(div().flex_1().min_h_0().flex().child(nav).child(scrolled_page))
    }

    fn render_settings_appearance(&self, model: &SettingsWindowModel, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let mut picker_strip = div()
            .flex()
            .p(px(2.0))
            .gap(px(2.0))
            .rounded(px(8.0))
            .border_1()
            .border_color(p.line)
            .bg(p.chrome);
        for s in TextSize::ALL {
            let on = s == model.text_size;
            let key = SharedString::from(format!("text-size-{}", s.name()));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.08);
            let sheen = self.hover_sheen(key.as_ref(), 6.0, hover_bg);
            picker_strip = picker_strip.child(
                div()
                    .id(key)
                    .relative()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(2.0))
                    .py(px(8.0))
                    .rounded(px(6.0))
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .hover(move |st| st.bg(hover_bg))
                    .active(|st| st.top(px(1.0)))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.text_size = s;
                            }
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .children(sheen)
                    .child(div().text_size(px(f32::from(s.px()))).line_height(px(24.0)).text_color(if on { p.text } else { p.text2 }).child("Aa"))
                    .child(div().text_size(px(12.0)).line_height(px(18.0)).text_color(if on { p.text } else { p.muted }).child(format!("{} · {}", s.name(), s.px()))),
            );
        }

        let mut theme_seg = div().flex().items_center().p(px(2.0)).rounded(px(8.0)).border_1().border_color(p.line).bg(p.bg).flex_none();
        for (lbl, tm) in [
            ("Light", ThemeMode::Light),
            ("Dark", ThemeMode::Dark),
            ("System", ThemeMode::System),
        ] {
            let on = tm == model.mode;
            let key = SharedString::from(format!("theme-{lbl}"));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.10);
            let hover_fg = p.text;
            let sheen = self.hover_sheen(key.as_ref(), 6.0, hover_bg);
            theme_seg = theme_seg.child(
                div()
                    .id(key)
                    .relative()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .hover(move |st| st.bg(hover_bg).text_color(hover_fg))
                    .active(|st| st.top(px(1.0)))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.mode = tm;
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .children(sheen)
                    .child(lbl),
            );
        }

        let mut spacing_seg = div().flex().items_center().p(px(2.0)).rounded(px(8.0)).border_1().border_color(p.line).bg(p.bg).flex_none();
        for (lbl, sp) in [("Compact", Spacing::Compact), ("Comfortable", Spacing::Comfortable)] {
            let on = sp == model.spacing;
            let key = SharedString::from(format!("spacing-{lbl}"));
            let hover_key = key.clone();
            let hover_bg = p.text.opacity(0.10);
            let hover_fg = p.text;
            let sheen = self.hover_sheen(key.as_ref(), 6.0, hover_bg);
            spacing_seg = spacing_seg.child(
                div()
                    .id(key)
                    .relative()
                    .py(px(3.0))
                    .px(px(10.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .line_height(px(18.0))
                    .text_color(if on { p.text } else { p.text2 })
                    .bg(if on { p.hover } else { gpui::transparent_black() })
                    .hover(move |st| st.bg(hover_bg).text_color(hover_fg))
                    .active(|st| st.top(px(1.0)))
                    .cursor_pointer()
                    .on_hover(cx.listener(move |this, over: &bool, _, cx| {
                        this.set_hovered(hover_key.clone(), *over, cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            if let Some(l) = &mut this.live {
                                l.spacing = sp;
                            }
                            this.persist_prefs();
                            cx.notify();
                        }),
                    )
                    .children(sheen)
                    .child(lbl),
            );
        }

        div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child(model.section.label()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Text size"))
                    .child(picker_strip),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .py(px(12.0))
                    .px(px(16.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Preview"))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .flex_wrap()
                            .text_size(px(f32::from(model.text_size.px())))
                            .line_height(px(21.0))
                            .text_color(p.text)
                            .child("Blank input now returns ")
                            .child(code_span("ParseError::EmptyInput", p))
                            .child(" instead of panicking."),
                    ),
            )
            .child(div().h(px(1.0)).bg(p.line).flex_none())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Theme"))
                            .child(div().text_size(px(12.0)).text_color(p.muted).child("Waffle dark or light")),
                    )
                    .child(theme_seg),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child("Spacing"))
                            .child(div().text_size(px(12.0)).text_color(p.muted).child("How tightly lists and the conversation pack")),
                    )
                    .child(spacing_seg),
            )
            .into_any_element()
    }

    fn render_settings_whats_new(&self, model: &SettingsWindowModel, p: &Palette) -> AnyElement {
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("What's new"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Read directly from jev-code's CHANGELOG.md.")),
            );
        for (idx, rel) in model.releases.iter().enumerate() {
            if idx > 0 {
                page = page.child(div().h(px(1.0)).bg(p.line).flex_none());
            }
            let mut block = div()
                .flex()
                .flex_col()
                .gap(px(6.0))
                .child(
                    div()
                        .flex()
                        .items_baseline()
                        .gap(px(10.0))
                        .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(rel.version.clone())))
                        .children((!rel.meta.is_empty()).then(|| {
                            div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(rel.meta.clone()))
                        })),
                );
            for line in &rel.lines {
                block = block.child(div().text_size(px(13.0)).line_height(px(20.0)).text_color(p.text2).child(SharedString::from(line.clone())));
            }
            page = page.child(block);
        }
        page.into_any_element()
    }

    fn render_settings_shortcuts(&self, p: &Palette) -> Div {
        let mut page = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(640.0))
            .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Shortcuts"));
        for (label, key_str) in [
            ("Open Commands menu", "⌘K"),
            ("Start a new session", "⌘N"),
            ("Toggle Sessions sidebar", "⌘B"),
            ("Toggle Details sidebar", "⌘J"),
            ("Review workspace changes", "⌘D"),
            ("Open Settings", "⌘,"),
            ("Approve waiting command", "⌘↵"),
            ("Stop turn or close menu", "Esc"),
            ("Quit Turnout", "⌘Q"),
        ] {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py(px(6.0))
                    .border_b_1()
                    .border_color(p.line)
                    .child(div().text_color(p.text).child(label))
                    .child(kbd(key_str, false, p)),
            );
        }
        page
    }

    pub(super) fn persist_prefs(&self) {
        if let Some(live) = &self.live {
            save_prefs(&TurnoutPrefs {
                theme: self.mode,
                text_size: live.text_size,
                spacing: live.spacing,
                effort: live.effort,
                work_for_hours: live.work_for_hours,
                show_reasoning: live.show_reasoning,
                verify_mode: live.verify_mode,
                left_width: live.left_width,
                right_width: live.right_width,
            });
        }
    }

    fn render_settings_models(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(live) = &self.live else {
            return div().into_any_element();
        };
        let orch = live.chat.orchestrate;
        let orch_switch = div()
            .w(px(28.0))
            .h(px(16.0))
            .rounded(px(8.0))
            .p(px(2.0))
            .bg(if orch { p.text } else { p.line_strong })
            .flex()
            .items_center()
            .justify_end()
            .when(!orch, |el| el.justify_start())
            .flex_none()
            .child(div().size(px(12.0)).rounded(px(6.0)).bg(if orch { p.bg } else { p.muted }));

        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(20.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Models & routing"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Connected provider CLIs and live routing defaults.")),
            );

        let mut prov_card = div()
            .rounded(px(10.0))
            .border_1()
            .border_color(p.line)
            .bg(p.surface)
            .flex()
            .flex_col();
        for (idx, (key, mark, label)) in [
            (ProviderKey::Claude, ProviderMark::Claude, "Claude"),
            (ProviderKey::Codex, ProviderMark::Codex, "Codex"),
            (ProviderKey::Antigravity, ProviderMark::Antigravity, "Antigravity"),
            (ProviderKey::DeepSeek, ProviderMark::DeepSeek, "DeepSeek"),
            (ProviderKey::Grok, ProviderMark::Grok, "Grok"),
        ]
        .into_iter()
        .enumerate()
        {
            let status = live.chat.providers.iter().find(|s| s.provider == key);
            let ready = status.is_some_and(|s| s.ready);
            let detail = status
                .map(|s| s.detail.as_str())
                .filter(|d| !d.is_empty())
                .unwrap_or(if ready { "Ready" } else { "Not configured" });
            let model_count = grouped_provider_models(&live.chat.models, key).len();
            let mut row = div()
                .py(px(10.0))
                .px(px(14.0))
                .flex()
                .items_center()
                .gap(px(10.0))
                .text_size(px(13.0));
            if idx > 0 {
                row = row.border_t_1().border_color(p.line);
            }
            prov_card = prov_card.child(
                row.child(brand_mark(mark, 15.0, if ready { p.text } else { p.muted }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_color(if ready { p.text } else { p.muted }).child(label))
                            .child(div().text_size(px(11.5)).text_color(p.muted).truncate().child(SharedString::from(detail.to_owned()))),
                    )
                    .children((model_count > 0).then(|| {
                        div().text_size(px(11.5)).text_color(p.muted).child(format!("{model_count} models"))
                    }))
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(5.0))
                            .bg(if ready { p.hover } else { gpui::transparent_black() })
                            .border_1()
                            .border_color(if ready { p.line_strong } else { p.line })
                            .text_size(px(11.0))
                            .text_color(if ready { p.text } else { p.muted })
                            .child(if ready { "Connected" } else { "Set up in CLI" }),
                    ),
            );
        }

        page = page
            .child(prov_card)
            .child(div().h(px(1.0)).bg(p.line).flex_none())
            .child(
                self.cta_wrap(
                    "settings-orchestrate-toggle",
                    8.0,
                    p.text.opacity(0.06),
                    div()
                        .py(px(8.0))
                        .px(px(10.0))
                        .rounded(px(8.0))
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("Orchestrate"))
                                .child(div().text_size(px(12.0)).text_color(p.muted).child("Delegate multi-part turns across worker models automatically")),
                        )
                        .child(orch_switch),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            let next = !l.chat.orchestrate;
                            l.chat.orchestrate = next;
                            l.handle.set_orchestrate(next);
                            cx.notify();
                        }
                    }),
                ),
            );
        page.into_any_element()
    }

    fn render_settings_approvals(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(live) = &self.live else {
            return div().into_any_element();
        };
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(16.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Approvals"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Choose when models ask before editing files or running shell commands.")),
            );

        for (mode, label, desc, icon) in [
            (ChatMode::Ask, "Ask", "Ask before every file edit and shell command.", IconName::Ask),
            (ChatMode::Edit, "Edit", "Allow file edits automatically, ask before shell commands.", IconName::Edit),
            (ChatMode::Plan, "Plan", "Read-only exploration and planning; never writes files or runs commands.", IconName::Plan),
            (ChatMode::Auto, "Auto", "Run edits and safe shell commands without pausing.", IconName::AutoMode),
        ] {
            let active = live.chat.mode == mode;
            page = page.child(
                self.cta_wrap(
                    SharedString::from(format!("settings-mode-{label}")),
                    10.0,
                    p.text.opacity(0.06),
                    div()
                        .py(px(12.0))
                        .px(px(14.0))
                        .rounded(px(10.0))
                        .border_1()
                        .border_color(if active { p.text } else { p.line })
                        .bg(if active { p.raised } else { p.surface })
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .child(turnout_icon(icon, 15.0, if active { p.text } else { p.muted }))
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(label))
                                .child(div().text_size(px(12.0)).text_color(p.muted).child(desc)),
                        )
                        .children(active.then(|| turnout_icon(IconName::Done, 14.0, p.text))),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.chat.mode = mode;
                            l.handle.set_mode(mode);
                            cx.notify();
                        }
                    }),
                ),
            );
        }
        page.into_any_element()
    }

    fn render_settings_folders(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let Some(live) = &self.live else {
            return div().into_any_element();
        };
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(720.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("Folders"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Active working directory for live turns and git diffs.")),
            )
            .child(
                div()
                    .py(px(12.0))
                    .px(px(14.0))
                    .rounded(px(10.0))
                    .border_1()
                    .border_color(p.line)
                    .bg(p.surface)
                    .flex()
                    .items_center()
                    .gap(px(12.0))
                    .child(turnout_icon(IconName::Folder, 15.0, p.text2))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("Active workspace"))
                            .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.muted).truncate().child(SharedString::from(live.chat.workspace.clone()))),
                    )
                    .child(
                        self.cta_wrap(
                            "settings-switch-folder",
                            8.0,
                            p.text.opacity(0.10),
                            button("Change…", ButtonVariant::Secondary, None, None, p),
                            cx,
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, _, cx| {
                                this.prompt_switch_folder(cx);
                            }),
                        ),
                    ),
            );

        if !live.chat.other_folders.is_empty() {
            let mut extra = div().flex().flex_col().gap(px(6.0)).child(
                div().text_size(px(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text2).child("Additional session folders"),
            );
            for folder in &live.chat.other_folders {
                extra = extra.child(
                    div()
                        .py(px(8.0))
                        .px(px(12.0))
                        .rounded(px(8.0))
                        .border_1()
                        .border_color(p.line)
                        .font_family(MONO)
                        .text_size(px(12.0))
                        .text_color(p.text2)
                        .child(SharedString::from(folder.clone())),
                );
            }
            page = page.child(extra);
        }
        page.into_any_element()
    }

    fn render_settings_about(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let ready_count = self
            .live
            .as_ref()
            .map_or(0, |l| l.chat.providers.iter().filter(|s| s.ready).count());
        let rows = [
            ("Version", format!("Turnout {}", env!("CARGO_PKG_VERSION"))),
            ("State directory", "~/.local/state/jev-router".to_owned()),
            ("Connected providers", format!("{ready_count}")),
            ("Preferences", "~/.local/state/jev-router/turnout-prefs.conf".to_owned()),
        ];
        let mut page = div()
            .flex()
            .flex_col()
            .gap(px(18.0))
            .py(px(24.0))
            .px(px(32.0))
            .max_w(px(640.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.0))
                    .child(div().font_family(SERIF).text_size(px(26.0)).line_height(px(32.0)).text_color(p.text).child("About Turnout"))
                    .child(div().text_size(px(12.0)).text_color(p.muted).child("Native GPUI desktop shell for jev-code.")),
            );
        for (k, v) in rows {
            page = page.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py(px(8.0))
                    .border_b_1()
                    .border_color(p.line)
                    .child(div().text_size(px(13.0)).text_color(p.text2).child(k))
                    .child(div().font_family(MONO).text_size(px(12.0)).text_color(p.text).child(SharedString::from(v))),
            );
        }
        page = page.child(
            div().pt(px(4.0)).child(
                self.cta_wrap(
                    "settings-about-changelog",
                    8.0,
                    p.text.opacity(0.10),
                    button("View What's new", ButtonVariant::Secondary, None, None, p),
                    cx,
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, _, cx| {
                        if let Some(l) = &mut this.live {
                            l.settings_section = SettingsSection::WhatsNew;
                            cx.notify();
                        }
                    }),
                ),
            ),
        );
        page.into_any_element()
    }
}
