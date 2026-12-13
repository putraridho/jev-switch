//! The pieces both Usage views use: a provider's name line, its notice with the command to
//! copy and Retry, a balance, a quiet line.

use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, AnyElement, ClipboardItem, Div, FontWeight, SharedString, Stateful};
use waffle::px;
use jev_usage_core::ipc::ProviderKey;
use waffle::button::{button, icon_label_button, small_button, Look};
use waffle::icon::Icon;
use waffle::Waffle;

use super::meter::big;
use crate::application::ports::UsageActions;
use crate::domain::model::{Banner, Provider, Why};

/// A 13 px muted line.
pub fn muted_line(text: &str, t: &Waffle) -> Div {
    div().text_size(px(13.0)).line_height(px(20.0)).text_color(t.muted).child(text.to_owned())
}

/// A balance: the amount as a big number `size` px, its caption below.
pub fn balance_block(amount: &str, caption: &str, low: bool, size: f32, t: &Waffle) -> Div {
    div().flex().flex_col().gap(px(8.0)).child(big(amount, "", size, low, t)).child(muted_line(caption, t))
}

/// The plan, as the design writes it beside a name: 12 px medium, tracked, uppercase, muted.
pub fn plan_tag(plan: &str, t: &Waffle) -> Div {
    waffle::text::tracked(plan, 12.0, 0.48, t.muted).font_weight(FontWeight::MEDIUM)
}

/// "Claude  MAX 5X": the name 14/600 and the plan on one baseline.
pub fn name_line(p: &Provider, t: &Waffle) -> Div {
    div()
        .flex()
        .items_end()
        .gap(px(8.0))
        .h(px(20.0))
        .min_w_0()
        .child(div().flex_none().text_size(px(14.0)).font_weight(FontWeight::SEMIBOLD).child(p.name))
        // A long plan is cut at the column's edge rather than pushing past it.
        .children(p.plan.as_ref().map(|plan| plan_tag(plan, t).pb(px(1.0)).flex_shrink_1().min_w_0().overflow_hidden()))
}

/// Retry for one provider.
pub fn retry_button(key: ProviderKey, actions: &Rc<dyn UsageActions>, t: &Waffle) -> AnyElement {
    retry(key, actions, button(retry_id(key), "Retry", None, Look::Outline, t))
}

/// The small Retry beside a provider's banner line.
pub fn small_retry_button(key: ProviderKey, actions: &Rc<dyn UsageActions>, t: &Waffle) -> AnyElement {
    retry(key, actions, small_button(retry_id(key), "Retry", Look::Outline, t))
}

fn retry_id(key: ProviderKey) -> SharedString {
    SharedString::from(format!("retry-{key:?}"))
}

/// `button`, retrying `key` when pressed.
fn retry(key: ProviderKey, actions: &Rc<dyn UsageActions>, button: Stateful<Div>) -> AnyElement {
    let actions = Rc::clone(actions);
    button.on_click(move |_, _, _| actions.retry(key)).into_any_element()
}

/// `button`, putting `text` on the clipboard when pressed.
pub fn copy_button(button: Stateful<Div>, text: String) -> Stateful<Div> {
    button.on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(text.clone())))
}

/// How long a Copy button reads "Copied" after it is pressed.
pub const COPIED_FOR: Duration = Duration::from_secs(2);

/// The Copy button pressed last, and when.
static COPIED: Mutex<Option<(SharedString, Instant)>> = Mutex::new(None);

/// Whether the Copy button `id` was pressed less than [`COPIED_FOR`] before `now`.
fn copied(id: &SharedString, now: Instant) -> bool {
    COPIED.lock().ok().and_then(|last| last.clone()).is_some_and(|(last, at)| last == *id && now.saturating_duration_since(at) < COPIED_FOR)
}

/// The label a Copy button shows: its own, or "Copied" with a check for two seconds after it
/// is pressed.
fn copy_face(id: &SharedString, label: &'static str, icon: Option<Icon>, now: Instant) -> (&'static str, Option<Icon>) {
    if copied(id, now) {
        ("Copied", icon.map(|_| Icon::Check))
    } else {
        (label, icon)
    }
}

/// A Copy button `id` (`label`, after `icon`), putting `text` on the clipboard; it reads
/// "✓ Copied" for two seconds after it is pressed, as the design's Copy does.
pub fn copying_button(id: impl Into<SharedString>, label: &'static str, icon: Option<Icon>, look: Look, text: String, t: &Waffle) -> Stateful<Div> {
    let id = id.into();
    let (shown, icon) = copy_face(&id, label, icon, Instant::now());
    let pressed = id.clone();
    icon_label_button(id, icon, shown, None, look, t).on_click(move |_, window, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string(text.clone()));
        if let Ok(mut last) = COPIED.lock() {
            *last = Some((pressed.clone(), Instant::now()));
        }
        window.refresh();
        window
            .spawn(cx, async move |cx| {
                cx.background_executor().timer(COPIED_FOR).await;
                let _ = cx.update(|window, _| window.refresh());
            })
            .detach();
    })
}

/// A command in a mono chip, with Copy beside it.
pub fn command(command: &'static str, t: &Waffle) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(8.0))
        .child(
            div()
                .px(px(12.0))
                .h(px(32.0))
                .flex()
                .items_center()
                .rounded(px(6.0))
                .bg(t.chip)
                .font_family(waffle::face::MONO)
                .text_size(px(13.0))
                .whitespace_nowrap()
                .child(command),
        )
        .child(copying_button(format!("copy-{command}"), "Copy", Some(Icon::Copy), Look::Outline, command.to_owned(), t))
}

/// The height of a banner's line (a small button's height).
pub const BANNER_LINE: f32 = 28.0;

/// "Hide in Settings": a quiet underlined action (13/500 muted), `link` already wired.
pub fn hide_link(id: impl Into<SharedString>, t: &Waffle) -> Stateful<Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .h(px(32.0))
        .px(px(12.0))
        .text_size(px(13.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.muted)
        .underline()
        .cursor_pointer()
        .child("Hide in Settings")
}

/// A provider's stale or failure line, with Retry when it helps, "Hide in Settings" when it
/// is offered (`hide`, from [`hide_link`]) and the command to copy.
pub fn banner(key: ProviderKey, banner: &Banner, hide: Option<AnyElement>, actions: &Rc<dyn UsageActions>, t: &Waffle) -> Div {
    let stale = banner.why == Why::Stale;
    let color = if stale { t.stale } else { t.alert };
    div()
        .flex()
        .flex_col()
        .gap(px(8.0))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.0))
                .min_h(px(BANNER_LINE))
                .text_size(px(13.0))
                .line_height(px(20.0))
                .text_color(color)
                // The words wrap in a narrow page rather than run past its edge, the mark
                // beside their first line.
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.0))
                        .min_w_0()
                        .child(div().pt(px(3.0)).child(if stale { Icon::Clock } else { Icon::Warn }.draw(14.0, color)))
                        .child(div().min_w_0().child(banner.notice.text.clone())),
                )
                .when(banner.retry, |line| line.child(div().ml(px(4.0)).child(small_retry_button(key, actions, t))))
                .children(hide),
        )
        .children(banner.notice.command.map(|c| command(c, t)))
}
