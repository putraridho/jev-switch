//! The arithmetic behind the Waffle additions (December 2026), in plain numbers so it is
//! tested without a window: the notched card outline, the unavailable hatch and the safe
//! polygon. Coordinates are px with y pointing down, as on screen.

/// A point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    /// Across, left to right.
    pub x: f32,
    /// Down, top to bottom.
    pub y: f32,
}

/// Shorthand for a [`Pt`].
pub const fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

/// A rectangle by its top-left corner and size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    /// The top-left corner.
    pub origin: Pt,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// The four corners, clockwise from the top left.
    pub fn corners(&self) -> [Pt; 4] {
        let Pt { x, y } = self.origin;
        [pt(x, y), pt(x + self.width, y), pt(x + self.width, y + self.height), pt(x, y + self.height)]
    }

    /// Whether `p` is inside or on the edge.
    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.origin.x
            && p.y >= self.origin.y
            && p.x <= self.origin.x + self.width
            && p.y <= self.origin.y + self.height
    }
}

/// One piece of an outline, drawn from wherever the last one ended.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    /// A straight line to the point.
    Line(Pt),
    /// A circular arc of `radius` to the point, clockwise on screen or not; always the short
    /// way round.
    Arc {
        /// The circle's radius.
        radius: f32,
        /// Clockwise on screen (SVG's sweep flag).
        clockwise: bool,
        /// Where the arc ends.
        to: Pt,
    },
}

/// A closed outline: a start point and the segments back to it.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    /// Where the outline starts.
    pub start: Pt,
    /// The pieces, in order; the last one ends at `start`.
    pub segments: Vec<Segment>,
}

/// The notch's two tokens and what follows from them (additions sheet, 01).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notch {
    /// The state mark's box.
    pub mark: f32,
    /// The even gap between the mark and the hairline.
    pub gap: f32,
    /// The mark's centre, this far from the outer corner on both axes.
    pub centre: f32,
    /// The card's corner radius.
    pub corner: f32,
    /// The small fillets where the notch meets the straight edges.
    pub fillet: f32,
}

impl Notch {
    /// The Waffle notch: mark 14, gap 4, centre 8 from the corner, corners 10, fillets 4.
    pub const WAFFLE: Self = Self { mark: 14.0, gap: 4.0, centre: 8.0, corner: 10.0, fillet: 4.0 };

    /// The clearance radius round the mark's centre: half the mark plus the gap (11).
    pub fn clearance(&self) -> f32 {
        self.mark / 2.0 + self.gap
    }

    /// Where the notch leaves the top edge (and, by symmetry, the left edge), and where the
    /// fillet meets the notch's arc: `(along the edge, on the arc)`.
    fn joins(&self) -> (f32, Pt) {
        let r = self.clearance();
        let reach = r + self.fillet;
        let drop = self.centre - self.fillet;
        let along = self.centre + (reach * reach - drop * drop).max(0.0).sqrt();
        let scale = r / reach;
        let on_arc = pt(self.centre + (along - self.centre) * scale, self.centre + (self.fillet - self.centre) * scale);
        (along, on_arc)
    }

    /// The card's outline with the notch in its top-left corner, for a card `width` × `height`
    /// whose top-left corner is the origin. One path: straight edges, three rounded corners,
    /// one concave arc round the mark and a fillet on each side of it.
    pub fn outline(&self, width: f32, height: f32) -> Outline {
        let (along, on_arc) = self.joins();
        let (r, f, c) = (self.clearance(), self.fillet, self.corner);
        let arc = |radius: f32, clockwise: bool, to: Pt| Segment::Arc { radius, clockwise, to };
        Outline {
            start: pt(along, 0.0),
            segments: vec![
                Segment::Line(pt(width - c, 0.0)),
                arc(c, true, pt(width, c)),
                Segment::Line(pt(width, height - c)),
                arc(c, true, pt(width - c, height)),
                Segment::Line(pt(c, height)),
                arc(c, true, pt(0.0, height - c)),
                Segment::Line(pt(0.0, along)),
                arc(f, true, pt(on_arc.y, on_arc.x)),
                arc(r, false, on_arc),
                arc(f, true, pt(along, 0.0)),
            ],
        }
    }
}

/// The unavailable hatch (additions sheet, 02): 1 px lines at 45°, every `spacing` px apart
/// (measured square to the lines), clipped to `area`. Each line runs from bottom left to top
/// right and comes back as its two ends.
pub fn hatch_lines(area: Rect, spacing: f32) -> Vec<(Pt, Pt)> {
    if spacing <= 0.0 || area.width <= 0.0 || area.height <= 0.0 {
        return Vec::new();
    }
    let step = spacing * std::f32::consts::SQRT_2;
    let (w, h) = (area.width, area.height);
    let mut lines = Vec::new();
    // Lines x + y = k for k from just above 0 to w + h, in the area's own coordinates.
    let mut k = step;
    while k < w + h {
        let start = if k <= h { pt(0.0, k) } else { pt(k - h, h) };
        let end = if k <= w { pt(k, 0.0) } else { pt(w, k - w) };
        let shift = |p: Pt| pt(p.x + area.origin.x, p.y + area.origin.y);
        lines.push((shift(start), shift(end)));
        k += step;
    }
    lines
}

/// The safe polygon (additions sheet, 03): the pointer joined to all four corners of an open
/// popup. A pointer that moves from `from` to a point inside it is heading for the popup, so
/// the popup stays open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SafeArea {
    /// Where the pointer was.
    pub from: Pt,
    /// The open popup.
    pub popup: Rect,
}

impl SafeArea {
    /// Whether `p` is inside the area (the popup included).
    pub fn contains(&self, p: Pt) -> bool {
        if self.popup.contains(p) {
            return true;
        }
        let mut points: Vec<Pt> = self.popup.corners().to_vec();
        points.push(self.from);
        let hull = convex_hull(&points);
        inside_convex(&hull, p)
    }
}

/// What the pointer's latest move means for an open popup.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Hover {
    /// Still on its way to the popup, or in it: keep it open.
    Keep,
    /// Turned away: close the popup at once (there is no close delay).
    Close,
    /// Rested inside the area long enough: the item under the pointer takes hover.
    HandOver,
}

/// Follows the pointer for one open popup: the area is redrawn from each new position, and a
/// rest of [`SafeHover::REST_MS`] hands hover over. Time comes in as milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SafeHover {
    popup: Rect,
    last: Pt,
    moved_at_ms: f64,
}

impl SafeHover {
    /// How long a resting pointer waits before the item under it takes hover: 50 ms, below
    /// people's ~55 ms threshold, so it never feels slow.
    pub const REST_MS: f64 = 50.0;

    /// Starts following a popup that opened while the pointer was at `pointer`.
    pub fn new(popup: Rect, pointer: Pt, now_ms: f64) -> Self {
        Self { popup, last: pointer, moved_at_ms: now_ms }
    }

    /// The pointer moved to `to`.
    pub fn moved(&mut self, to: Pt, now_ms: f64) -> Hover {
        let area = SafeArea { from: self.last, popup: self.popup };
        self.last = to;
        self.moved_at_ms = now_ms;
        if area.contains(to) {
            Hover::Keep
        } else {
            Hover::Close
        }
    }

    /// Time passed without a move.
    pub fn tick(&self, now_ms: f64) -> Hover {
        if now_ms - self.moved_at_ms >= Self::REST_MS {
            Hover::HandOver
        } else {
            Hover::Keep
        }
    }
}

fn cross(o: Pt, a: Pt, b: Pt) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

/// The convex hull of `points`, by the monotone chain.
fn convex_hull(points: &[Pt]) -> Vec<Pt> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let mut hull: Vec<Pt> = Vec::with_capacity(sorted.len() * 2);
    for pass in 0..2 {
        let start = hull.len();
        let ordered: Box<dyn Iterator<Item = &Pt>> =
            if pass == 0 { Box::new(sorted.iter()) } else { Box::new(sorted.iter().rev()) };
        for &p in ordered {
            while hull.len() >= start + 2 && cross(hull[hull.len() - 2], hull[hull.len() - 1], p) <= 0.0 {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    hull
}

/// Whether `p` is inside (or on) the convex polygon `hull`, wound either way.
fn inside_convex(hull: &[Pt], p: Pt) -> bool {
    if hull.len() < 3 {
        return false;
    }
    let mut sign = 0.0_f32;
    for (index, &a) in hull.iter().enumerate() {
        let b = hull[(index + 1) % hull.len()];
        let side = cross(a, b, p);
        if side != 0.0 {
            if sign != 0.0 && side.signum() != sign {
                return false;
            }
            sign = side.signum();
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn the_notch_follows_from_its_two_tokens() {
        let notch = Notch::WAFFLE;
        assert!(near(notch.clearance(), 11.0));
        let (along, on_arc) = notch.joins();
        // The fillet's centre sits 15 (11 + 4) from the mark's centre and 4 below the edge.
        assert!(near((along - 8.0).powi(2) + (4.0_f32 - 8.0).powi(2), 225.0));
        // The join lies on the clearance circle.
        assert!(near(((on_arc.x - 8.0).powi(2) + (on_arc.y - 8.0).powi(2)).sqrt(), 11.0));
    }

    #[test]
    fn the_outline_is_closed_and_symmetric_about_the_diagonal() {
        let outline = Notch::WAFFLE.outline(300.0, 200.0);
        let Some(Segment::Arc { to: last, .. }) = outline.segments.last() else { panic!("ends in a fillet") };
        assert_eq!(*last, outline.start);
        let (along, on_arc) = Notch::WAFFLE.joins();
        assert!(outline.segments.contains(&Segment::Line(pt(0.0, along))));
        assert!(outline.segments.contains(&Segment::Arc { radius: 4.0, clockwise: true, to: pt(on_arc.y, on_arc.x) }));
        // The concave arc is the only anticlockwise piece.
        let anticlockwise = outline.segments.iter().filter(|s| matches!(s, Segment::Arc { clockwise: false, .. })).count();
        assert_eq!(anticlockwise, 1);
    }

    #[test]
    fn hatch_lines_are_square_to_45_degrees_and_stay_in_the_area() {
        let area = Rect { origin: pt(10.0, 20.0), width: 60.0, height: 30.0 };
        let lines = hatch_lines(area, 6.0);
        assert_eq!(lines.len(), ((60.0_f32 + 30.0) / (6.0 * std::f32::consts::SQRT_2)).floor() as usize);
        for (a, b) in &lines {
            assert!(area.contains(*a) && area.contains(*b));
            assert!(near((b.x - a.x).abs(), (b.y - a.y).abs()), "45°");
            assert!(b.y <= a.y, "bottom left to top right");
        }
        assert!(hatch_lines(area, 0.0).is_empty());
    }

    #[test]
    fn heading_for_the_popup_keeps_it_open_and_turning_away_closes_it() {
        let popup = Rect { origin: pt(200.0, 0.0), width: 150.0, height: 120.0 };
        let mut hover = SafeHover::new(popup, pt(150.0, 60.0), 0.0);
        // A straight path toward the popup's far corner stays inside.
        assert_eq!(hover.moved(pt(170.0, 40.0), 10.0), Hover::Keep);
        assert_eq!(hover.moved(pt(190.0, 20.0), 20.0), Hover::Keep);
        // Doubling back down and away leaves it.
        assert_eq!(hover.moved(pt(150.0, 200.0), 30.0), Hover::Close);
    }

    #[test]
    fn a_rest_of_50_ms_hands_hover_over() {
        let popup = Rect { origin: pt(200.0, 0.0), width: 150.0, height: 120.0 };
        let mut hover = SafeHover::new(popup, pt(150.0, 60.0), 0.0);
        hover.moved(pt(160.0, 60.0), 100.0);
        assert_eq!(hover.tick(149.0), Hover::Keep);
        assert_eq!(hover.tick(150.0), Hover::HandOver);
    }

    #[test]
    fn inside_the_popup_counts_as_inside() {
        let area = SafeArea { from: pt(0.0, 0.0), popup: Rect { origin: pt(10.0, 10.0), width: 5.0, height: 5.0 } };
        assert!(area.contains(pt(12.0, 12.0)));
        assert!(!area.contains(pt(20.0, 0.0)));
    }
}
