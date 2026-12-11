//! The history chart (`UChart`): rule-coloured value lines with their words on the left, the
//! soft chip fill under each run, the ink step line, the dashed critical (alert) and warn
//! (stale) lines with their words at the right, and the times along the bottom. One canvas
//! draws the lines; the words are laid out around it, so they use the app's own type.

use gpui::{canvas, div, point, prelude::*, Bounds, Div, Hsla, PathBuilder, Pixels, Window};
use waffle::px;
use waffle::geometry::Pt;
use waffle::Waffle;

use crate::domain::history::{Chart, Level};

/// The plot's margins inside the chart box: room for the value words on the left and the
/// times below.
const LEFT: f32 = 40.0;
const RIGHT: f32 = 8.0;
const TOP: f32 = 12.0;
const BOTTOM: f32 = 24.0;
/// The axis words: 11 px on a 16 px line.
const WORD: f32 = 11.0;
const WORD_LINE: f32 = 16.0;

struct Colors {
    rule: Hsla,
    chip: Hsla,
    band: Hsla,
    ink: Hsla,
    alert: Hsla,
    stale: Hsla,
    }

/// The chart, `height` px tall, as wide as its container.
pub fn chart(chart: Chart, height: f32, t: &Waffle) -> Div {
    let plot = height - TOP - BOTTOM;
    let y_at = |at: f32| TOP + at * plot;
    let colors = Colors { rule: t.rule, chip: t.chip, band: t.selected, ink: t.ink, alert: t.alert, stale: t.stale };
    let words = || div().absolute().text_size(px(WORD)).line_height(px(WORD_LINE)).whitespace_nowrap();
    let y_words: Vec<Div> = chart.y_ticks.iter().map(|tick| {
        words().left_0().w(px(LEFT - 8.0)).flex().justify_end().top(px(y_at(tick.at) - WORD_LINE / 2.0)).text_color(t.muted).child(tick.label.clone())
    }).collect();
    let level_words: Vec<Div> = chart.thresholds.iter().map(|line| {
        let color = match line.level {
            Level::Critical => t.alert,
            Level::Warn => t.stale,
        };
        words().right(px(RIGHT)).top(px(y_at(line.at) - WORD_LINE)).text_color(color).child(line.label.clone())
    }).collect();
    let times = div()
        .absolute()
        .left(px(LEFT))
        .right(px(RIGHT))
        .bottom_0()
        .h(px(BOTTOM))
        .flex()
        .items_end()
        .justify_between()
        .pb(px(2.0))
        .text_size(px(WORD))
        .line_height(px(WORD_LINE))
        .text_color(t.muted)
        .children(chart.x_ticks.iter().map(|tick| div().whitespace_nowrap().child(tick.label.clone())));
    let lines = canvas(|_, _, _| (), move |bounds, (), window, _| paint(&chart, &colors, bounds, window)).absolute().inset_0();
    div().relative().w_full().h(px(height)).flex_none().child(lines).children(y_words).children(level_words).child(times)
}

fn paint(chart: &Chart, c: &Colors, bounds: Bounds<Pixels>, window: &mut Window) {
    // The margins are design pixels; the bounds come from GPUI in device pixels.
    let zoomed = |n: f32| f32::from(px(n));
    let left = f32::from(bounds.origin.x) + zoomed(LEFT);
    let top = f32::from(bounds.origin.y) + zoomed(TOP);
    let width = f32::from(bounds.size.width) - zoomed(LEFT) - zoomed(RIGHT);
    let height = f32::from(bounds.size.height) - zoomed(TOP) - zoomed(BOTTOM);
    let at = |p: Pt| point(px(left + p.x * width), px(top + p.y * height));
    let across = |y: f32, builder: PathBuilder, color: Hsla, window: &mut Window| {
        let mut path = builder;
        path.move_to(point(px(left), px(top + y * height)));
        path.line_to(point(px(left + width), px(top + y * height)));
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    for tick in &chart.y_ticks {
        across(tick.at, PathBuilder::stroke(px(1.0)), c.rule, window);
    }
    let shape = |points: &[Pt], builder: PathBuilder, closed: bool, color: Hsla, window: &mut Window| {
        if points.len() < 2 {
            return;
        }
        let mut path = builder;
        let placed: Vec<_> = points.iter().map(|&p| at(p)).collect();
        path.add_polygon(&placed, closed);
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    };
    for run in &chart.runs {
        shape(&run.area(), PathBuilder::fill(), true, c.chip, window);
        if let Some(band) = &run.band {
            shape(band, PathBuilder::fill(), true, c.band, window);
        }
    }
    for run in &chart.runs {
        shape(&run.line, PathBuilder::stroke(px(1.5)), false, c.ink, window);
    }
    for line in &chart.thresholds {
        let color = match line.level {
            Level::Critical => c.alert,
            Level::Warn => c.stale,
        };
        across(line.at, PathBuilder::stroke(px(1.0)).dash_array(&[px(4.0), px(3.0)]), color, window);
    }
}
