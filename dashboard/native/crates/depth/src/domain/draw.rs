//! A frame's draw list: every dot and label in screen space, in paint order. Structs of
//! arrays, cleared and refilled each frame without giving their memory back.

use std::sync::Arc;

/// How a dot is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// A filled square of side `size` (small dots: cheaper than a disc and the same to the eye).
    Square,
    /// A filled disc of diameter `size`.
    Disc,
    /// A ring of diameter `size`, its line `stroke` wide.
    Ring,
    /// Waffle's failure mark, an upward triangle: apex `1.2 * size` above the centre, base
    /// `0.8 * size` below it and `2.2 * size` wide.
    Triangle,
}

/// How a dot combines with what is under it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Blend {
    /// Paints over (normal blending).
    #[default]
    Over,
    /// Adds its light to what is under it, so overlapping dots add up to brightness (the
    /// dark theme's look). GPUI only blends over, so [`super::light::Light`] works out the
    /// colour each such dot must have to land where adding would.
    Add,
}

/// A type face a label uses. The painter maps each to the app's fonts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// The sans at weight 500 (names).
    SansMedium,
    /// The serif (numbers).
    Serif,
    /// The serif's italic (words like "not set up").
    SerifItalic,
    /// The mono (counts).
    Mono,
}

/// A label: one run of text whose baseline starts at (`x`, `y`).
#[derive(Clone, Debug, PartialEq)]
pub struct Text {
    /// Pixels from the left to the start of the text.
    pub x: f32,
    /// Pixels from the top to the baseline.
    pub y: f32,
    /// The words.
    pub text: Arc<str>,
    /// The face.
    pub face: Face,
    /// The size, in pixels.
    pub size: f32,
    /// The palette entry.
    pub ink: u8,
    /// The opacity, 0 to 1.
    pub alpha: f32,
}

/// Everything a frame paints, in order. Columns share an index: dot `i` is at (`x[i]`,
/// `y[i]`), `size[i]` across, and so on. Labels paint after the dots.
#[derive(Clone, Debug, Default)]
pub struct DrawList {
    /// Centres, pixels from the left.
    pub x: Vec<f32>,
    /// Centres, pixels from the top.
    pub y: Vec<f32>,
    /// Diameters (or sides), in pixels.
    pub size: Vec<f32>,
    /// Opacity, 0 to 1.
    pub alpha: Vec<f32>,
    /// A ring's line width (0 for filled marks).
    pub stroke: Vec<f32>,
    /// Palette entries.
    pub ink: Vec<u8>,
    /// Shapes.
    pub mark: Vec<Mark>,
    /// How each dot blends.
    pub blend: Vec<Blend>,
    /// Light to add to each dot's palette colour (red, green, blue, 0 to 1), filled by
    /// [`super::light::Light`] when some dots add; empty otherwise.
    pub lift: Vec<[f32; 3]>,
    /// The blend new dots get (see [`DrawList::set_blend`]).
    pub mode: Blend,
    /// Labels, painted over the dots.
    pub texts: Vec<Text>,
}

impl DrawList {
    /// An empty list with room for `dots` dots.
    pub fn with_capacity(dots: usize) -> Self {
        Self {
            x: Vec::with_capacity(dots),
            y: Vec::with_capacity(dots),
            size: Vec::with_capacity(dots),
            alpha: Vec::with_capacity(dots),
            stroke: Vec::with_capacity(dots),
            ink: Vec::with_capacity(dots),
            mark: Vec::with_capacity(dots),
            blend: Vec::with_capacity(dots),
            lift: Vec::with_capacity(dots),
            mode: Blend::Over,
            texts: Vec::new(),
        }
    }

    /// Empties the list, keeping its memory for the next frame.
    pub fn clear(&mut self) {
        self.x.clear();
        self.y.clear();
        self.size.clear();
        self.alpha.clear();
        self.stroke.clear();
        self.ink.clear();
        self.mark.clear();
        self.blend.clear();
        self.lift.clear();
        self.mode = Blend::Over;
        self.texts.clear();
    }

    /// How many dots.
    pub fn len(&self) -> usize {
        self.x.len()
    }

    /// Whether there are no dots and no labels.
    pub fn is_empty(&self) -> bool {
        self.x.is_empty() && self.texts.is_empty()
    }

    /// Adds a dot.
    #[inline]
    #[allow(clippy::too_many_arguments)]
    pub fn dot(&mut self, x: f32, y: f32, size: f32, alpha: f32, ink: u8, mark: Mark, stroke: f32) {
        self.x.push(x);
        self.y.push(y);
        self.size.push(size);
        self.alpha.push(alpha);
        self.stroke.push(stroke);
        self.ink.push(ink);
        self.mark.push(mark);
        self.blend.push(self.mode);
    }

    /// Sets how the dots added from now on blend.
    pub fn set_blend(&mut self, mode: Blend) {
        self.mode = mode;
    }

    /// Whether any dot adds its light.
    pub fn adds(&self) -> bool {
        self.blend.contains(&Blend::Add)
    }

    /// Moves every dot of `other` onto the end of this list (blends and lifts as they are),
    /// leaving `other` empty with its memory kept. Labels stay where they are.
    pub fn append(&mut self, other: &mut DrawList) {
        self.x.append(&mut other.x);
        self.y.append(&mut other.y);
        self.size.append(&mut other.size);
        self.alpha.append(&mut other.alpha);
        self.stroke.append(&mut other.stroke);
        self.ink.append(&mut other.ink);
        self.mark.append(&mut other.mark);
        self.blend.append(&mut other.blend);
    }

    /// Adds a label.
    pub fn text(&mut self, text: Text) {
        self.texts.push(text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_moves_the_dots_in_order() {
        let (mut a, mut b) = (DrawList::default(), DrawList::default());
        a.dot(1.0, 0.0, 1.0, 1.0, 0, Mark::Square, 0.0);
        b.set_blend(Blend::Add);
        b.dot(2.0, 0.0, 1.0, 1.0, 1, Mark::Disc, 0.0);
        a.append(&mut b);
        assert_eq!((a.x.clone(), a.blend.clone(), a.ink.clone()), (vec![1.0, 2.0], vec![Blend::Over, Blend::Add], vec![0, 1]));
        assert!(b.is_empty());
    }

    #[test]
    fn clear_keeps_memory() {
        let mut list = DrawList::with_capacity(4);
        for i in 0..100 {
            list.dot(i as f32, 0.0, 1.0, 1.0, 0, Mark::Square, 0.0);
        }
        let cap = list.x.capacity();
        list.clear();
        assert!(list.is_empty() && list.x.capacity() == cap);
    }
}
