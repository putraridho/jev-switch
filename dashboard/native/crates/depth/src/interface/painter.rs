//! Paints a [`DrawList`] with GPUI quads and shaped text, in one pass.
//!
//! GPUI snaps every quad to whole device pixels, so a dot smaller than a pixel would vanish
//! or flicker as it moves. The painter snaps each dot itself and gives the snapped box the
//! same coverage the exact dot would have (opacity times area), so the field keeps its
//! brightness and does not shimmer.

use std::sync::Arc;

use gpui::{
    font, point, px, quad, size, App, PathBuilder, Bounds, BorderStyle, Font, FontStyle, FontWeight, Hsla, Pixels, Point, Rgba, ShapedLine,
    SharedString, TextAlign, TextRun, Window,
};
use waffle::theme::face;

use crate::application::{parallel, Measure};
use crate::domain::draw::{Blend, DrawList, Face, Mark};

/// The opacity under which a dot cannot change a pixel (half a step of an 8-bit channel).
const FAINT: f32 = 1.0 / 512.0;

/// The most labels kept shaped between frames (a scene has a dozen).
const SHAPED_CAP: usize = 64;

#[derive(Clone, Debug, PartialEq)]
struct TextKey {
    text: Arc<str>,
    face: Face,
    size: u32,
    color: u32,
}

/// Paints draw lists. Holds the palette and the labels it has shaped, so a frame that shows
/// the same labels shapes nothing.
pub struct Painter {
    palette: Vec<Hsla>,
    rgb: Vec<[f32; 3]>,
    shaped: Vec<(TextKey, ShapedLine)>,
    widths: Vec<(Arc<str>, Face, u32, f32)>,
    culled: usize,
    /// The last frame's dots, ready for GPUI; kept so a frame allocates nothing.
    prepared: Vec<Prepared>,
}

impl Painter {
    /// A painter for `palette` (a draw list's `ink` indexes it).
    pub fn new(palette: Vec<Hsla>) -> Self {
        let rgb = palette.iter().map(|&c| to_rgb(c)).collect();
        Self { palette, rgb, shaped: Vec::new(), widths: Vec::new(), culled: 0, prepared: Vec::new() }
    }

    /// The palette as red, green, blue (0 to 1), for the light pass.
    pub fn rgb(&self) -> &[[f32; 3]] {
        &self.rgb
    }

    /// How many dots the last [`Self::paint`] skipped (off the canvas or too faint to show).
    pub fn culled(&self) -> usize {
        self.culled
    }

    /// The palette it paints with.
    pub fn palette(&self) -> &[Hsla] {
        &self.palette
    }

    /// Changes the palette (a theme change).
    pub fn set_palette(&mut self, palette: Vec<Hsla>) {
        if palette != self.palette {
            self.rgb = palette.iter().map(|&c| to_rgb(c)).collect();
            self.palette = palette;
            self.shaped.clear();
        }
    }

    /// Paints `list` with its (0, 0) at `origin`. The quads are worked out first, on as many
    /// threads as the list is worth; only handing them to GPUI is left to this thread.
    pub fn paint(&mut self, list: &DrawList, origin: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let clip = window.content_mask().bounds;
        let frame = Frame {
            palette: &self.palette,
            rgb: &self.rgb,
            scale: window.scale_factor(),
            origin: (f32::from(origin.x), f32::from(origin.y)),
            zoom: waffle::zoom(),
            clip: (f32::from(clip.origin.x), f32::from(clip.origin.y), f32::from(clip.right()), f32::from(clip.bottom())),
        };
        self.prepared.clear();
        self.prepared.resize(list.len(), Prepared::SKIP);
        parallel::each_run(&mut self.prepared, |start, run| prepare(&frame, list, start, run));
        let transparent = Hsla::transparent_black();
        let mut culled = 0usize;
        // One layer: the dots share one place in GPUI's draw order and are drawn in the order
        // they were painted, so GPUI does not work out each dot's order against all the others
        // (the bulk of a quad's cost; a field of tens of thousands of dots is what layers are for).
        window.paint_layer(|window| {
            for prepared in &self.prepared {
                match prepared.kind {
                    Kind::Skip => culled += 1,
                    Kind::Fill => window.paint_quad(quad(prepared.bounds, prepared.radius, prepared.color, px(0.0), transparent, BorderStyle::Solid)),
                    Kind::Ring => window.paint_quad(quad(prepared.bounds, prepared.radius, transparent, prepared.border, prepared.color, BorderStyle::Solid)),
                    Kind::Triangle => {
                        // `bounds` holds the centre and the size of the mark.
                        let (cx_, cy_, s) = (f32::from(prepared.bounds.origin.x), f32::from(prepared.bounds.origin.y), f32::from(prepared.bounds.size.width));
                        let mut path = PathBuilder::fill();
                        path.move_to(point(px(cx_), px(cy_ - 1.2 * s)));
                        path.line_to(point(px(cx_ + 1.1 * s), px(cy_ + 0.8 * s)));
                        path.line_to(point(px(cx_ - 1.1 * s), px(cy_ + 0.8 * s)));
                        path.close();
                        if let Ok(path) = path.build() {
                            window.paint_path(path, prepared.color);
                        }
                    }
                }
            }
        });
        self.culled = culled;
        for t in &list.texts {
            let Some(&base) = self.palette.get(t.ink as usize) else { continue };
            let color = with_alpha(base, t.alpha);
            let key = TextKey { text: t.text.clone(), face: t.face, size: (t.size * frame.zoom).to_bits(), color: pack(color) };
            let line = match self.shaped.iter().position(|(k, _)| *k == key) {
                Some(found) => &self.shaped[found].1,
                None => {
                    if self.shaped.len() >= SHAPED_CAP {
                        self.shaped.clear();
                    }
                    let shaped = shape(window, &t.text, t.face, t.size * frame.zoom, color);
                    self.shaped.push((key, shaped));
                    &self.shaped[self.shaped.len() - 1].1
                }
            };
            let height = line.ascent + line.descent;
            let at = point(px(frame.origin.0 + t.x * frame.zoom), px(frame.origin.1 + t.y * frame.zoom) - line.ascent);
            // A paint error only means a glyph could not be rasterised; the frame goes on.
            line.paint(at, height, TextAlign::Left, None, window, cx).ok();
        }
    }

    /// A [`Measure`] backed by this painter's width cache and `window`'s text system.
    pub fn measure<'a>(&'a mut self, window: &'a Window) -> impl Measure + 'a {
        Measurer { painter: self, window }
    }
}

struct Measurer<'a> {
    painter: &'a mut Painter,
    window: &'a Window,
}

impl Measure for Measurer<'_> {
    fn width(&mut self, text: &str, face: Face, size: f32) -> f32 {
        let bits = size.to_bits();
        let widths = &mut self.painter.widths;
        if let Some((_, _, _, w)) = widths.iter().find(|(t, f, s, _)| &**t == text && *f == face && *s == bits) {
            return *w;
        }
        // Widths are design pixels: the line is shaped at the zoomed size and measured back.
        let zoom = waffle::zoom();
        let w = f32::from(shape(self.window, text, face, size * zoom, Hsla::black()).width) / zoom;
        if widths.len() >= SHAPED_CAP {
            widths.clear();
        }
        widths.push((Arc::from(text), face, bits, w));
        w
    }
}

/// What a frame's dots are worked out against.
struct Frame<'a> {
    palette: &'a [Hsla],
    rgb: &'a [[f32; 3]],
    /// Device pixels per logical pixel.
    scale: f32,
    /// Where the list's (0, 0) is.
    origin: (f32, f32),
    /// The app's zoom: the list's sizes and offsets are design pixels.
    zoom: f32,
    /// The canvas's box: left, top, right, bottom.
    clip: (f32, f32, f32, f32),
}

/// What a dot is painted as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// Nothing: off the canvas, too faint, or no colour.
    Skip,
    /// A filled quad (square or disc).
    Fill,
    /// A ring: a border and no fill.
    Ring,
    /// Waffle's failure mark, a path.
    Triangle,
}

/// One dot, ready for GPUI.
#[derive(Clone, Copy, Debug)]
struct Prepared {
    kind: Kind,
    bounds: Bounds<Pixels>,
    radius: Pixels,
    border: Pixels,
    /// The fill, or the ring's colour.
    color: Hsla,
}

impl Prepared {
    const SKIP: Self = Self { kind: Kind::Skip, bounds: Bounds { origin: Point { x: Pixels::ZERO, y: Pixels::ZERO }, size: gpui::Size { width: Pixels::ZERO, height: Pixels::ZERO } }, radius: Pixels::ZERO, border: Pixels::ZERO, color: Hsla { h: 0.0, s: 0.0, l: 0.0, a: 0.0 } };
}

/// Works out dots `start..start + out.len()` of `list` into `out`. Pure.
fn prepare(frame: &Frame, list: &DrawList, start: usize, out: &mut [Prepared]) {
    let (scale, (ox, oy), (left, top, right, bottom), z) = (frame.scale, frame.origin, frame.clip, frame.zoom);
    let device = 1.0 / scale;
    let lifted = list.lift.len() == list.len();
    for (k, slot) in out.iter_mut().enumerate() {
        let i = start + k;
        let Some(&base) = frame.palette.get(list.ink[i] as usize) else { continue };
        let base = match (lifted, list.blend[i]) {
            (true, Blend::Add) => lift(frame.rgb[list.ink[i] as usize], list.lift[i]),
            _ => base,
        };
        let (x, y, s) = (ox + list.x[i] * z, oy + list.y[i] * z, list.size[i] * z);
        let stroke = list.stroke[i] * z;
        let mut alpha = list.alpha[i];
        // Off the canvas, or too faint to change one 8-bit channel: not worth a quad.
        let reach = s + stroke;
        if alpha < FAINT || x + reach < left || x - reach > right || y + reach < top || y - reach > bottom {
            continue;
        }
        match list.mark[i] {
            Mark::Ring => {
                let (bounds, w) = snapped(x, y, s, scale);
                let line = (stroke * scale).max(0.01);
                let drawn = line.round().max(1.0);
                alpha *= (line / drawn).min(1.0) * coverage(s * scale, w);
                *slot = Prepared { kind: Kind::Ring, bounds, radius: px(s / 2.0), border: px(drawn * device), color: with_alpha(base, alpha) };
            }
            Mark::Triangle => {
                let bounds = Bounds { origin: point(px(x), px(y)), size: size(px(s), px(s)) };
                *slot = Prepared { kind: Kind::Triangle, bounds, radius: px(0.0), border: px(0.0), color: with_alpha(base, alpha) };
            }
            mark => {
                let (bounds, w) = snapped(x, y, s, scale);
                alpha *= coverage(s * scale, w);
                let radius = if mark == Mark::Disc && w > 1.5 { px(w * device / 2.0) } else { px(0.0) };
                *slot = Prepared { kind: Kind::Fill, bounds, radius, border: px(0.0), color: with_alpha(base, alpha) };
            }
        }
    }
}

fn shape(window: &Window, text: &str, face: Face, size: f32, color: Hsla) -> ShapedLine {
    // `shape_line` takes one line only (a line break panics it), so breaks are drawn as spaces.
    let text = one_line(text);
    let run = TextRun { len: text.len(), font: font_of(face), color, background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(SharedString::from(text), px(size), &[run], None)
}

fn one_line(text: &str) -> String {
    text.replace(['\r', '\n'], " ")
}

fn font_of(face: Face) -> Font {
    let (family, weight, style) = match face {
        Face::SansMedium => (face::SANS, FontWeight::MEDIUM, FontStyle::Normal),
        Face::Serif => (face::SERIF, FontWeight::NORMAL, FontStyle::Normal),
        Face::SerifItalic => (face::SERIF, FontWeight::NORMAL, FontStyle::Italic),
        Face::Mono => (face::MONO, FontWeight::NORMAL, FontStyle::Normal),
    };
    let mut f = font(family);
    f.weight = weight;
    f.style = style;
    f
}

/// The box a dot of diameter `s` centred at (`x`, `y`) covers once snapped to device pixels
/// (at least one), and its width in device pixels.
#[inline]
fn snapped(x: f32, y: f32, s: f32, scale: f32) -> (Bounds<Pixels>, f32) {
    let half = s * scale / 2.0;
    let (dx, dy) = (x * scale, y * scale);
    let mut l = (dx - half).round();
    let mut r = (dx + half).round();
    if r <= l {
        l = dx.floor();
        r = l + 1.0;
    }
    let mut t = (dy - half).round();
    let mut b = (dy + half).round();
    if b <= t {
        t = dy.floor();
        b = t + 1.0;
    }
    let inv = 1.0 / scale;
    (Bounds { origin: point(px(l * inv), px(t * inv)), size: size(px((r - l) * inv), px((b - t) * inv)) }, r - l)
}

/// How much opacity a dot `exact` device pixels across keeps when drawn `drawn` across: the
/// ratio of the areas, so a sub-pixel dot is a faint pixel rather than a bright one.
#[inline]
fn coverage(exact: f32, drawn: f32) -> f32 {
    let k = exact / drawn.max(1.0);
    (k * k).min(1.0)
}

fn to_rgb(c: Hsla) -> [f32; 3] {
    let c = Rgba::from(c);
    [c.r, c.g, c.b]
}

/// A palette colour with light added under it, as an opaque colour.
#[inline]
fn lift(c: [f32; 3], under: [f32; 3]) -> Hsla {
    Rgba { r: (c[0] + under[0]).min(1.0), g: (c[1] + under[1]).min(1.0), b: (c[2] + under[2]).min(1.0), a: 1.0 }.into()
}

#[inline]
fn with_alpha(mut c: Hsla, a: f32) -> Hsla {
    c.a *= a.clamp(0.0, 1.0);
    c
}

fn pack(c: Hsla) -> u32 {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    (q(c.h) << 24) | (q(c.s) << 16) | (q(c.l) << 8) | q(c.a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame<'a>(palette: &'a [Hsla], rgb: &'a [[f32; 3]]) -> Frame<'a> {
        Frame { palette, rgb, scale: 1.0, zoom: 1.0, origin: (0.0, 0.0), clip: (0.0, 0.0, 100.0, 100.0) }
    }

    #[test]
    fn a_label_with_line_breaks_is_shaped_as_one_line() {
        assert_eq!(one_line("a\nb\r\nc"), "a b  c");
    }

    #[test]
    fn faint_and_off_canvas_dots_are_skipped_and_the_rest_filled() {
        let palette = [Hsla::black()];
        let rgb = [[0.0; 3]];
        let mut list = DrawList::default();
        list.dot(50.0, 50.0, 2.0, 0.5, 0, Mark::Disc, 0.0); // shown
        list.dot(50.0, 50.0, 2.0, 0.001, 0, Mark::Disc, 0.0); // too faint
        list.dot(500.0, 50.0, 2.0, 0.5, 0, Mark::Disc, 0.0); // off the canvas
        list.dot(60.0, 60.0, 8.0, 0.5, 0, Mark::Ring, 1.0); // a ring
        let mut out = vec![Prepared::SKIP; list.len()];
        prepare(&frame(&palette, &rgb), &list, 0, &mut out);
        assert_eq!(out.iter().map(|p| p.kind).collect::<Vec<_>>(), [Kind::Fill, Kind::Skip, Kind::Skip, Kind::Ring]);
    }

    #[test]
    fn working_out_two_halves_is_working_out_the_whole() {
        let palette = [Hsla::black()];
        let rgb = [[0.0; 3]];
        let mut list = DrawList::default();
        for i in 0..40 {
            list.dot(i as f32 * 2.5, 30.0 + i as f32, 0.4 + i as f32 * 0.1, 0.05 + i as f32 * 0.02, 0, Mark::Square, 0.0);
        }
        let f = frame(&palette, &rgb);
        let mut whole = vec![Prepared::SKIP; 40];
        prepare(&f, &list, 0, &mut whole);
        let mut halves = vec![Prepared::SKIP; 40];
        let (a, b) = halves.split_at_mut(17);
        prepare(&f, &list, 0, a);
        prepare(&f, &list, 17, b);
        let key = |p: &Prepared| (p.kind, f32::from(p.bounds.origin.x), f32::from(p.bounds.size.width), p.color.a);
        assert_eq!(whole.iter().map(key).collect::<Vec<_>>(), halves.iter().map(key).collect::<Vec<_>>());
    }

    #[test]
    fn tiny_dots_keep_their_coverage() {
        let (b, w) = snapped(10.3, 10.3, 0.5, 1.0);
        assert_eq!(w, 1.0);
        assert_eq!(f32::from(b.size.width), 1.0);
        assert!((coverage(0.5, w) - 0.25).abs() < 1e-6);
        assert_eq!(coverage(3.0, 3.0), 1.0);
    }

    #[test]
    fn snaps_to_device_pixels_on_hidpi() {
        let (b, w) = snapped(10.0, 10.0, 3.0, 2.0);
        assert_eq!(w, 6.0);
        assert_eq!((f32::from(b.origin.x), f32::from(b.size.width)), (8.5, 3.0));
    }
}
