//! ANSI colours fold into the palette: ink, muted, faint, added and alert. Nothing else is
//! drawn, so a program's blues and magentas read as text and only success and failure stand out.

/// A tone of the palette.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tone {
    /// Ordinary text.
    Ink,
    /// Quieter text (dim, bright black).
    Muted,
    /// Success: green.
    Added,
    /// Failure: red.
    Alert,
}

/// A colour as the terminal sets it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ansi {
    /// The terminal's own.
    Default,
    /// One of the 256 indexed colours.
    Index(u8),
    /// A true colour.
    Rgb(u8, u8, u8),
}

/// The tone of the 16 named colours: red and magenta-red fail, green succeeds, bright black is
/// muted.
fn named(index: u8) -> Tone {
    match index {
        1 | 9 => Tone::Alert,
        2 | 10 => Tone::Added,
        8 => Tone::Muted,
        _ => Tone::Ink,
    }
}

/// A true colour's tone, by what dominates it.
fn rgb(r: u8, g: u8, b: u8) -> Tone {
    let (r, g, b) = (i32::from(r), i32::from(g), i32::from(b));
    let top = r.max(g).max(b);
    let low = r.min(g).min(b);
    if top - low < 40 {
        // A grey: dark ones are quiet text.
        return if top < 150 && top > 20 { Tone::Muted } else { Tone::Ink };
    }
    if r == top && r - g.max(b) >= 40 {
        Tone::Alert
    } else if g == top && g - r.max(b) >= 40 {
        Tone::Added
    } else {
        Tone::Ink
    }
}

/// The tone of a foreground colour; `dim` text is muted whatever its colour.
pub fn fold(color: Ansi, dim: bool) -> Tone {
    let tone = match color {
        Ansi::Default => Tone::Ink,
        Ansi::Index(n @ 0..=15) => named(n),
        Ansi::Index(n @ 16..=231) => {
            let n = n - 16;
            let level = |step: u8| if step == 0 { 0 } else { 55 + step * 40 };
            rgb(level(n / 36), level(n % 36 / 6), level(n % 6))
        }
        Ansi::Index(n) => {
            // The 24 greys: dark ones are quiet.
            let value = 8 + (n - 232) * 10;
            rgb(value, value, value)
        }
        Ansi::Rgb(r, g, b) => rgb(r, g, b),
    };
    if dim && tone == Tone::Ink {
        Tone::Muted
    } else {
        tone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_fold_into_four_tones() {
        assert_eq!(fold(Ansi::Default, false), Tone::Ink);
        assert_eq!(fold(Ansi::Index(1), false), Tone::Alert);
        assert_eq!(fold(Ansi::Index(10), false), Tone::Added);
        assert_eq!(fold(Ansi::Index(4), false), Tone::Ink);
        assert_eq!(fold(Ansi::Index(8), false), Tone::Muted);
        assert_eq!(fold(Ansi::Default, true), Tone::Muted);
        assert_eq!(fold(Ansi::Index(196), false), Tone::Alert);
        assert_eq!(fold(Ansi::Index(46), false), Tone::Added);
        assert_eq!(fold(Ansi::Index(244), false), Tone::Muted);
        assert_eq!(fold(Ansi::Index(254), false), Tone::Ink);
        assert_eq!(fold(Ansi::Index(238), false), Tone::Muted);
        assert_eq!(fold(Ansi::Rgb(220, 50, 47), false), Tone::Alert);
        assert_eq!(fold(Ansi::Rgb(40, 200, 60), false), Tone::Added);
        assert_eq!(fold(Ansi::Rgb(100, 100, 100), false), Tone::Muted);
        assert_eq!(fold(Ansi::Rgb(250, 250, 250), false), Tone::Ink);
    }
}
