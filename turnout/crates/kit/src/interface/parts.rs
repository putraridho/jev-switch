//! Shared GPUI primitives matching `Turnout.tsx` (`TurnoutIcon`, `TurnoutKbd`, `TurnoutButton`, `TitleBar`, `Menu`, etc.).

use std::time::Duration;

use gpui::{div, prelude::*, px, svg, Animation, AnimationExt, AnyElement, Div, FontWeight, Hsla, SharedString};

use crate::domain::icons::{dot_icon_dots, split_keys, turnout_icon_dots, IconName, KeyGlyph};
use crate::domain::tokens::{ButtonVariant, ProviderMark, Status};
use crate::infrastructure::assets::{key_svg_path, provider_svg_path, ring_arc_path, RING_TRACK_PATH};
use crate::interface::theme::{Palette, MONO, SANS};

/// Draws a `TurnoutIcon` sized at `1.25 * font_px` (`16.25 px` beside `13 px` text, `15 px` beside `12 px` text).
pub fn turnout_icon(icon: IconName, font_px: f32, color: Hsla) -> Div {
    let box_px = font_px * 1.25;
    let dots = turnout_icon_dots(icon, box_px);
    let mut root = div().relative().flex_none().size(px(box_px));
    for d in dots {
        root = root.child(
            div()
                .absolute()
                .left(px(d.left))
                .top(px(d.top))
                .size(px(d.diameter))
                .rounded_full()
                .bg(color.opacity(d.opacity)),
        );
    }
    root
}

/// Draws a `DotIcon` with explicit `size_px`, `inset_px` and optional `faint` off-dots.
pub fn dot_icon(icon: IconName, size_px: f32, inset_px: f32, color: Hsla, faint: bool) -> Div {
    let dots = dot_icon_dots(icon, size_px, inset_px, faint);
    let mut root = div().relative().flex_none().size(px(size_px));
    for d in dots {
        root = root.child(
            div()
                .absolute()
                .left(px(d.left))
                .top(px(d.top))
                .size(px(d.diameter))
                .rounded_full()
                .bg(color.opacity(d.opacity)),
        );
    }
    root
}

/// Draws a provider brand mark (`ProviderLogo` / `TurnoutBrandMark`) in a `1.25 * font_px` box.
pub fn brand_mark(mark: ProviderMark, font_px: f32, color: Hsla) -> AnyElement {
    let box_px = font_px * 1.25;
    match provider_svg_path(mark) {
        Some(path) => svg().path(path).size(px(box_px)).flex_none().text_color(color).into_any_element(),
        None => turnout_icon(IconName::Auto, font_px, color).into_any_element(),
    }
}

/// Draws a `6 × 6 px` status indicator dot (`StatusDot`).
pub fn status_dot(status: Status, p: &Palette) -> Div {
    div().size(px(6.0)).rounded(px(3.0)).flex_none().bg(p.status_dot(status))
}

/// Draws `+add −del` monospace line counts (`TurnoutDiff`).
pub fn diff_counts(add: u32, del: u32, p: &Palette) -> Div {
    let mut row = div().flex().items_center().gap(px(4.0)).font_family(MONO).text_size(px(12.0));
    if add > 0 {
        row = row.child(div().text_color(p.added).child(format!("+{add}")));
    }
    if del > 0 {
        row = row.child(div().text_color(p.failed).child(format!("−{del}")));
    }
    row
}

/// Draws shortcut keycaps (`TurnoutKbd`). `on_dark` styles keycaps sitting inside a filled primary/attention button.
pub fn kbd(keys: &str, on_dark: bool, p: &Palette) -> Div {
    let parts = split_keys(keys);
    let ink = if on_dark { Palette::rgba_hex(0x1B1B1E, 0.75) } else { p.text2 };
    let bg = if on_dark { Palette::rgba_hex(0x1B1B1E, 0.10) } else { p.raised };
    let border = if on_dark { Palette::rgba_hex(0x1B1B1E, 0.25) } else { p.line_strong };
    let mut row = div().flex().items_center().gap(px(2.0)).flex_none();
    for part in parts {
        let cap_inner: AnyElement = if let Some(glyph) = KeyGlyph::from_token(&part) {
            svg().path(key_svg_path(glyph)).size(px(12.0)).flex_none().text_color(ink).into_any_element()
        } else {
            let label = if part.chars().count() == 1 { part.to_uppercase() } else { part };
            div()
                .font_family(MONO)
                .text_size(px(11.0))
                .line_height(px(11.0))
                .text_color(ink)
                .child(label)
                .into_any_element()
        };
        row = row.child(
            div()
                .min_w(px(18.0))
                .h(px(18.0))
                .px(px(4.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.0))
                .bg(bg)
                .border_1()
                .border_color(border)
                .child(cap_inner),
        );
    }
    row
}

/// Draws a `28 × 28 px` icon button (`IconButton`).
pub fn icon_button(icon: IconName, active: bool, color: Option<Hsla>, p: &Palette) -> Div {
    let ink = color.unwrap_or(if active { p.text } else { p.text2 });
    let hover_bg = p.hover;
    let text_color = p.text;
    div()
        .size(px(28.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .justify_center()
        .flex_none()
        .bg(if active { p.raised } else { gpui::transparent_black() })
        .hover(move |s| s.bg(hover_bg).text_color(text_color))
        .child(turnout_icon(icon, 13.0, ink))
}

/// Draws a `28 px`-tall `TurnoutButton` with optional leading icon and trailing shortcut keycaps.
pub fn button(
    label: impl Into<SharedString>,
    variant: ButtonVariant,
    icon: Option<IconName>,
    shortcut: Option<&str>,
    p: &Palette,
) -> Div {
    let (bg, fg, border, weight, on_dark) = match variant {
        ButtonVariant::Primary => (p.text, p.bg, gpui::transparent_black(), FontWeight::SEMIBOLD, true),
        ButtonVariant::Attention => (p.needs, p.bg, gpui::transparent_black(), FontWeight::SEMIBOLD, true),
        ButtonVariant::Secondary => (gpui::transparent_black(), p.text, p.line_strong, FontWeight::MEDIUM, false),
        ButtonVariant::Ghost => (gpui::transparent_black(), p.text2, gpui::transparent_black(), FontWeight::MEDIUM, false),
        ButtonVariant::Danger => (gpui::transparent_black(), p.failed, Palette::rgba_hex(0xE56E52, 0.40), FontWeight::MEDIUM, false),
    };
    let hover_bg = match variant {
        ButtonVariant::Primary => p.text.opacity(0.88),
        ButtonVariant::Attention => p.needs.opacity(0.88),
        ButtonVariant::Danger => Palette::rgba_hex(0xE56E52, 0.14),
        ButtonVariant::Secondary | ButtonVariant::Ghost => p.hover,
    };
    let hover_fg = match variant {
        ButtonVariant::Ghost => p.text,
        _ => fg,
    };
    let mut el = div()
        .h(px(28.0))
        .px(px(12.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_none()
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_size(px(13.0))
        .font_weight(weight)
        .text_color(fg)
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg));
    if let Some(ic) = icon {
        el = el.child(turnout_icon(ic, 13.0, fg));
    }
    el = el.child(label.into());
    if let Some(keys) = shortcut {
        el = el.child(kbd(keys, on_dark, p));
    }
    el
}

/// Draws a segmented pill control (`Segmented`, e.g. `Ask | Edit | Plan | Auto`).
pub fn segmented(options: &[&str], value: &str, p: &Palette) -> Div {
    let mut bar = div()
        .flex()
        .items_center()
        .p(px(2.0))
        .rounded(px(8.0))
        .border_1()
        .border_color(p.line)
        .bg(p.bg)
        .flex_none();
    for &opt in options {
        let on = opt == value;
        bar = bar.child(
            div()
                .py(px(3.0))
                .px(px(10.0))
                .rounded(px(6.0))
                .text_size(px(12.0))
                .line_height(px(18.0))
                .text_color(if on { p.text } else { p.text2 })
                .bg(if on { p.hover } else { gpui::transparent_black() })
                .child(SharedString::from(opt.to_owned())),
        );
    }
    bar
}

/// Draws a changed-file chip (`FileChip`) with path and `+add −del` counts.
pub fn file_chip(path: impl Into<SharedString>, add: u32, del: u32, icon: IconName, truncate: bool, p: &Palette) -> Div {
    let mut chip = div()
        .h(px(28.0))
        .px(px(10.0))
        .rounded(px(8.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.line)
        .flex()
        .items_center()
        .gap(px(8.0))
        .flex_none();
    if truncate {
        chip = chip.max_w(px(180.0));
    }
    let mut label = div().font_family(MONO).text_size(px(12.0)).text_color(p.text).min_w_0();
    if truncate {
        label = label.truncate();
    }
    let mut chip = chip
        .child(turnout_icon(icon, 12.0, p.muted))
        .child(label.child(path.into()));
    if add > 0 || del > 0 {
        chip = chip.child(diff_counts(add, del, p));
    }
    chip
}

/// Draws the context fullness ring and percentage (`UsageRing`).
pub fn usage_ring(percent: u8, p: &Palette) -> Div {
    let clamped = percent.min(100);
    let tone = if clamped == 0 { p.text2 } else { p.usage_tone(clamped) };
    let arc_path = ring_arc_path(clamped);
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(if clamped >= 75 { tone } else { p.text2 })
        .flex_none()
        .child(
            div()
                .relative()
                .size(px(20.0))
                .flex_none()
                .child(svg().path(RING_TRACK_PATH).size(px(20.0)).absolute().top_0().left_0().text_color(p.line))
                .child(svg().path(arc_path).size(px(20.0)).absolute().top_0().left_0().text_color(tone)),
        )
        .child(format!("{clamped}%"))
}

/// Draws the model picker trigger in the composer (`ModelTrigger`).
pub fn model_trigger(mark: ProviderMark, label: impl Into<SharedString>, p: &Palette) -> Div {
    let hover_bg = p.hover;
    let hover_fg = p.text;
    div()
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(8.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(12.0))
        .text_color(p.text2)
        .flex_none()
        .hover(move |s| s.bg(hover_bg).text_color(hover_fg))
        .child(brand_mark(mark, 12.0, p.text2))
        .child(label.into())
        .child(turnout_icon(IconName::ChevronDown, 12.0, p.muted))
}

/// Smooth `150 ms` cubic ease-out animation curve for hover highlights and floating menus.
pub fn smooth_transition() -> Animation {
    Animation::new(Duration::from_millis(150)).with_easing(|t| {
        let inv = 1.0 - t.clamp(0.0, 1.0);
        1.0 - inv * inv * inv
    })
}

/// Crisp `200 ms` ease-out entrance curve (`cubic-bezier(0.2, 0, 0, 1)` approximation) for new turns and cards.
pub fn enter_animation() -> Animation {
    Animation::new(Duration::from_millis(200)).with_easing(|t| {
        let inv = 1.0 - t.clamp(0.0, 1.0);
        1.0 - inv * inv * inv * inv
    })
}

/// Calm `2.0 s` breathing pulse animation for live working indicators.
pub fn pulse_animation() -> Animation {
    Animation::new(Duration::from_millis(2000)).repeat()
}

/// `1.06 s` repeating blink cycle for the composer block cursor.
pub fn caret_blink_animation() -> Animation {
    Animation::new(Duration::from_millis(1060)).repeat()
}

/// Draws a `6 px` status dot that gently breathes while [`Status::Working`].
pub fn pulsing_status_dot(id: impl Into<SharedString>, status: Status, p: &Palette) -> AnyElement {
    let dot = status_dot(status, p);
    if status == Status::Working {
        dot.with_animation(id.into(), pulse_animation(), |el, t| {
            let breath = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
            el.opacity(0.40 + 0.60 * breath)
        })
        .into_any_element()
    } else {
        dot.into_any_element()
    }
}

/// Draws a monospace tooltip chip (`TurnoutTooltip`).
pub fn tooltip(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .py(px(4.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .bg(p.hover)
        .border_1()
        .border_color(p.line_strong)
        .font_family(MONO)
        .text_size(px(12.0))
        .text_color(p.text)
        .child(text.into())
}

/// Draws an inline code badge (`TurnoutCode`).
pub fn code_span(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .py(px(1.0))
        .px(px(5.0))
        .rounded(px(4.0))
        .bg(p.raised)
        .font_family(MONO)
        .text_size(px(12.0))
        .text_color(p.text)
        .child(text.into())
}

/// Draws a `24 × 14 px` toggle pill (`TurnoutSwitch` when `bright`, `TurnoutMenuToggle` otherwise).
pub fn switch_pill(on: bool, bright: bool, p: &Palette) -> Div {
    let track = if on {
        if bright { p.text } else { p.text2 }
    } else {
        p.line_strong
    };
    let knob = if on { p.bg } else { p.muted };
    let mut bar = div()
        .w(px(24.0))
        .h(px(14.0))
        .p(px(2.0))
        .rounded(px(7.0))
        .flex()
        .items_center()
        .flex_none()
        .bg(track);
    bar = if on { bar.justify_end() } else { bar.justify_start() };
    bar.child(div().size(px(10.0)).rounded(px(5.0)).bg(knob))
}

/// Draws the three `12 × 12 px` macOS window control dots in Turnout's chrome.
pub fn traffic_lights(p: &Palette) -> Div {
    let dot = || div().size(px(12.0)).rounded(px(6.0)).bg(p.traffic_dot);
    div().flex().items_center().gap(px(8.0)).child(dot()).child(dot()).child(dot())
}

/// Draws the `44 px` main `TitleBar` with panel toggles, title, optional diff pill and settings icon.
pub fn title_bar(
    title: impl Into<SharedString>,
    files: u32,
    add: u32,
    del: u32,
    left_open: bool,
    right_open: bool,
    p: &Palette,
) -> Div {
    let mut bar = div()
        .h(px(44.0))
        .w_full()
        .flex()
        .items_center()
        .gap(px(8.0))
        .pl(px(16.0))
        .pr(px(12.0))
        .bg(p.chrome)
        .border_b_1()
        .border_color(p.line)
        .flex_none()
        .font_family(SANS)
        .text_color(p.text)
        .child(div().mr(px(8.0)).child(traffic_lights(p)))
        .child(icon_button(IconName::PanelLeft, left_open, None, p))
        .child(div().ml(px(4.0)).text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(title.into()))
        .child(div().flex_1());
    if files > 0 {
        bar = bar.child(
            div()
                .h(px(28.0))
                .px(px(10.0))
                .rounded(px(8.0))
                .border_1()
                .border_color(p.line)
                .flex()
                .items_center()
                .gap(px(8.0))
                .text_size(px(12.0))
                .text_color(p.text2)
                .child(turnout_icon(IconName::Changes, 12.0, p.muted))
                .child(format!("{files} files"))
                .child(diff_counts(add, del, p)),
        );
    }
    bar.child(icon_button(IconName::Settings, false, None, p))
        .child(icon_button(IconName::PanelRight, right_open, None, p))
}

/// Draws the `44 px` centred-title header of `TurnoutPlainWindow` (`Settings` and `First run`).
pub fn plain_title_bar(title: impl Into<SharedString>, p: &Palette) -> Div {
    div()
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
        .child(div().w(px(52.0)).flex_none().child(traffic_lights(p)))
        .child(
            div()
                .flex_1()
                .flex()
                .justify_center()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(div().w(px(52.0)).flex_none())
}

/// Wraps a Turnout window shell (`12 px` radius, `#34332F` border, `bg` fill) around `header`, `body` and floating `overlays`.
pub fn window_shell(width: f32, height: f32, header: AnyElement, body: Div, overlays: Vec<AnyElement>, p: &Palette) -> Div {
    let mut root = div()
        .w(px(width))
        .h(px(height))
        .relative()
        .overflow_hidden()
        .flex()
        .flex_col()
        .bg(p.bg)
        .border_1()
        .border_color(p.window_border)
        .rounded(px(12.0))
        .font_family(SANS)
        .text_size(px(13.0))
        .text_color(p.text)
        .child(header)
        .child(body.flex_1().min_h_0().flex());
    for layer in overlays {
        root = root.child(layer);
    }
    root
}

/// Draws a `44 px` sidebar `PaneHeader` (`Sessions` on the left, `Details` on the right).
pub fn pane_header(title: impl Into<SharedString>, meta: &str, is_left: bool, p: &Palette) -> Div {
    let mut row = div()
        .h(px(44.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .pl(px(16.0))
        .pr(px(8.0))
        .flex_none()
        .text_color(p.text)
        .child(div().text_size(px(13.0)).font_weight(FontWeight::SEMIBOLD).child(title.into()));
    if !meta.is_empty() {
        row = row.child(div().text_size(px(12.0)).text_color(p.muted).child(SharedString::from(meta.to_owned())));
    }
    row = row.child(div().flex_1());
    if is_left {
        row = row
            .child(icon_button(IconName::Search, false, None, p))
            .child(icon_button(IconName::Plus, false, None, p));
    }
    let collapse = if is_left { IconName::ChevronsLeft } else { IconName::ChevronsRight };
    row.child(icon_button(collapse, false, Some(p.muted), p))
}

/// Draws a `36 px` collapsible `SectionHeader` (`Usage`, `Workers`, `Files`) in the Details rail.
pub fn section_header(title: impl Into<SharedString>, open: bool, meta: &str, p: &Palette) -> Div {
    let chev = if open { IconName::ChevronDown } else { IconName::ChevronRight };
    let chev_color = if open { p.text2 } else { p.muted };
    let mut row = div()
        .h(px(36.0))
        .px(px(14.0))
        .border_t_1()
        .border_color(p.line)
        .flex()
        .items_center()
        .gap(px(6.0))
        .text_size(px(13.0))
        .text_color(p.text)
        .flex_none()
        .child(turnout_icon(chev, 13.0, chev_color))
        .child(div().flex_1().font_weight(FontWeight::MEDIUM).child(title.into()));
    if !meta.is_empty() {
        row = row.child(div().text_size(px(12.0)).text_color(p.text2).child(SharedString::from(meta.to_owned())));
    }
    row
}

/// Draws an absolutely positioned floating `Overlay` at `(x, y)` from the window's top-left.
pub fn overlay(x: f32, y: f32, child: impl IntoElement) -> Div {
    div().absolute().left(px(x)).top(px(y)).flex().flex_col().child(child)
}

/// Draws a full-window dimmed `Scrim` centring `child`.
pub fn scrim(child: impl IntoElement) -> Div {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .bg(Palette::rgba_hex(0x0A0A0C, 0.60))
        .child(child)
}

/// Draws a floating `Menu` container (`width` px, `10 px` radius, `surface` fill).
pub fn menu_box(width: f32, children: Vec<AnyElement>, p: &Palette) -> Div {
    div()
        .w(px(width))
        .p(px(4.0))
        .rounded(px(10.0))
        .bg(p.surface)
        .border_1()
        .border_color(p.line_strong)
        .flex()
        .flex_col()
        .gap(px(1.0))
        .font_family(SANS)
        .children(children)
}

/// Draws a `MenuLabel` group heading inside a `Menu`.
pub fn menu_label(label: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .pt(px(6.0))
        .pb(px(2.0))
        .px(px(8.0))
        .text_size(px(12.0))
        .text_color(p.faint)
        .child(label.into())
}

/// Draws a `1 px` `MenuDivider` inside a `Menu`.
pub fn menu_divider(p: &Palette) -> Div {
    div().h(px(1.0)).my(px(4.0)).bg(p.line)
}

/// Options for a `MenuItem` row inside a `Menu`.
#[derive(Clone, Debug, Default)]
pub struct MenuRowSpec {
    /// Row label text.
    pub label: SharedString,
    /// Optional dot-matrix leading icon.
    pub icon: Option<IconName>,
    /// Optional provider brand mark (takes precedence over `icon`).
    pub provider: Option<ProviderMark>,
    /// Optional trailing muted hint text.
    pub hint: SharedString,
    /// Optional trailing shortcut keycaps.
    pub shortcut: SharedString,
    /// Shows a checkmark at the end.
    pub checked: bool,
    /// Shows a right chevron at the end.
    pub submenu: bool,
    /// Draws the row hovered/active.
    pub active: bool,
    /// Draws the row in destructive red.
    pub danger: bool,
}

/// Draws a `28 px` `MenuItem` row from `spec`.
pub fn menu_item(spec: &MenuRowSpec, p: &Palette) -> Div {
    let fg = if spec.danger { p.failed } else { p.text };
    let hover_bg = p.hover;
    let mut row = div()
        .h(px(28.0))
        .px(px(8.0))
        .rounded(px(6.0))
        .bg(if spec.active { p.hover } else { gpui::transparent_black() })
        .hover(move |s| s.bg(hover_bg))
        .flex()
        .items_center()
        .gap(px(8.0))
        .text_size(px(13.0))
        .text_color(fg);
    if let Some(mark) = spec.provider {
        row = row.child(brand_mark(mark, 13.0, p.text2));
    } else if let Some(icon) = spec.icon {
        row = row.child(turnout_icon(icon, 13.0, if spec.danger { p.failed } else { p.text2 }));
    }
    row = row.child(div().flex_1().whitespace_nowrap().child(spec.label.clone()));
    if !spec.hint.is_empty() {
        row = row.child(div().text_size(px(12.0)).text_color(p.muted).child(spec.hint.clone()));
    }
    if !spec.shortcut.is_empty() {
        row = row.child(kbd(&spec.shortcut, false, p));
    }
    if spec.checked {
        row = row.child(turnout_icon(IconName::Done, 13.0, p.text));
    }
    if spec.submenu {
        row = row.child(turnout_icon(IconName::ChevronRight, 13.0, p.muted));
    }
    row
}

/// Paints a sleek floating vertical scrollbar thumb for any scrollable container tracked by `handle`.
/// Draws nothing when the content fits inside the viewport.
pub fn vertical_scrollbar(handle: &gpui::ScrollHandle, p: &Palette) -> AnyElement {
    let scroll = handle.clone();
    let thumb_color = p.text.opacity(0.28);
    let track_color = p.text.opacity(0.06);
    gpui::canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let max_y = f32::from(scroll.max_offset().y);
            if max_y <= 1.0 {
                return;
            }
            let view_h = f32::from(bounds.size.height);
            if view_h <= 16.0 {
                return;
            }
            let pad = 4.0_f32;
            let track_h = (view_h - pad * 2.0).max(1.0);
            let content_h = view_h + max_y;
            let thumb_h = (track_h * (view_h / content_h)).clamp(24.0, track_h);
            let scrolled = (-f32::from(scroll.offset().y)).clamp(0.0, max_y);
            let ratio = scrolled / max_y;
            let thumb_y = pad + ratio * (track_h - thumb_h);
            let track_x = bounds.origin.x + bounds.size.width - px(6.0);
            let track_bounds = gpui::Bounds::new(
                gpui::point(track_x, bounds.origin.y + px(pad)),
                gpui::size(px(4.0), px(track_h)),
            );
            window.paint_quad(gpui::fill(track_bounds, track_color).corner_radii(px(2.0)));
            let thumb_bounds = gpui::Bounds::new(
                gpui::point(track_x, bounds.origin.y + px(thumb_y)),
                gpui::size(px(4.0), px(thumb_h)),
            );
            window.paint_quad(gpui::fill(thumb_bounds, thumb_color).corner_radii(px(2.0)));
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .right_0()
    .w(px(10.0))
    .into_any_element()
}

/// Keeps a scrollable container pinned to its post-layout bottom, easing smoothly unless
/// `reduce_motion` is set. Place as a sibling after the `.track_scroll(handle)` element.
pub fn bottom_pin_scroll(handle: &gpui::ScrollHandle, reduce_motion: bool) -> AnyElement {
    let scroll = handle.clone();
    gpui::canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let max_y = f32::from(scroll.max_offset().y);
            let scrolled = (-f32::from(scroll.offset().y)).max(0.0);
            let gap = max_y - scrolled;
            if max_y > 0.5 && gap > 0.5 {
                let next = if reduce_motion || gap <= 1.5 {
                    max_y
                } else {
                    scrolled + (gap * 0.28).max(1.5).min(gap)
                };
                scroll.set_offset(gpui::point(px(0.0), px(-next)));
                window.request_animation_frame();
            }
        },
    )
    .absolute()
    .inset_0()
    .into_any_element()
}
