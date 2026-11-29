//! What you sent, and the row that says where a turn went.

use crate::render::look::{self, Look, GUTTER};
use crate::render::route::{short_reason, RouteFacts};
use crate::render::style::Style;
use crate::render::width::{clamp_width, display_width, truncate_to_width};
use crate::render::wrap::wrap_to_width;

/// The speaker column's word for what you sent.
pub const YOU: &str = "you";

/// The message you sent, as it stays in the scrollback: `you` in the speaker column and your
/// text beside it in ink, with no band or bar behind it; with colour, the time it was sent
/// (`stamp`, `6:27 PM`) faint and flush right. A blank row sets it apart from the turn above;
/// `first` leaves that out.
pub fn sent_block(text: &str, first: bool, stamp: Option<&str>, style: Style, width: usize) -> String {
    let lk = Look::new(style);
    let row_w = clamp_width(width).saturating_sub(1);
    let stamp = stamp.filter(|_| style.enabled).unwrap_or("");
    // Text wraps clear of the stamp: `  6:27 PM` after it.
    let right = if stamp.is_empty() { 0 } else { display_width(stamp) + 2 };
    let avail = row_w.saturating_sub(GUTTER + right).max(1);
    let mut lines: Vec<String> = Vec::new();
    let text = crate::render::clean(text);
    for line in text.split('\n') {
        for part in wrap_to_width(line, avail) {
            let mut row = lk.ink(&part);
            if lines.is_empty() && !stamp.is_empty() {
                let fill = avail.saturating_sub(display_width(&part)) + 2;
                row = format!("{row}{}{}", " ".repeat(fill), lk.faint(stamp));
            }
            lines.push(row);
        }
    }
    let mut out = Vec::new();
    if !first {
        out.push(String::new());
    }
    out.extend(look::gutter(YOU, &lines, row_w, &lk).into_iter().map(|r| r.trim_end().to_string()));
    out.push(String::new());
    out.join("\n")
}

/// Where a turn went, one quiet faint row under an empty speaker column:
/// `       ⇄ claude · sonnet-5-5   feature · switched from codex`. The provider is named, not
/// coloured; `⇄` is the router's mark wherever it shows.
pub fn route_row(f: &RouteFacts, style: Style, width: usize) -> String {
    let lk = Look::new(style);
    let who = if f.model.is_empty() { f.provider.clone() } else { format!("{} · {}", f.provider, f.model) };
    let why = short_reason(&f.reason);
    let why = if why.is_empty() { f.task.clone() } else { why };
    let (who, why) = (jev_shared::domain::text::one_line(&who), jev_shared::domain::text::one_line(&why));
    let line = if why.is_empty() { format!("⇄ {who}") } else { format!("⇄ {who}   {why}") };
    let width = clamp_width(width);
    truncate_to_width(&format!("{}{}", " ".repeat(GUTTER), lk.faint(&line)), width)
}
