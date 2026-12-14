//! Turnout 5×5 dot-matrix icons (`DotIcon.tsx`) and shortcut keycap tokenization (`TurnoutKbd`).

/// Every dot-matrix icon in Turnout (`DotIcon.tsx`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IconName {
    /// Plus (`+`).
    Plus,
    /// Magnifying glass.
    Search,
    /// Paperclip / attachment.
    Attach,
    /// Upward send arrow.
    Send,
    /// Solid 3×3 stop square.
    Stop,
    /// Automatic routing mark.
    Auto,
    /// Effort bars.
    Effort,
    /// Lead-plus-workers orchestration mark.
    Orchestrate,
    /// Ask mode question glyph.
    Ask,
    /// Pencil / edit glyph.
    Edit,
    /// Plan checklist glyph.
    Plan,
    /// Auto-mode reticle glyph.
    AutoMode,
    /// Working folder glyph.
    Folder,
    /// Settings gear/grid glyph.
    Settings,
    /// Copy overlapping sheets.
    Copy,
    /// Rewind counter-clockwise arrow.
    Rewind,
    /// Diff +/- changes mark.
    Changes,
    /// Helper workers glyph.
    Workers,
    /// Left sidebar toggle.
    PanelLeft,
    /// Horizontal three-dots overflow (`⋯`).
    More,
    /// Pin mark.
    Pin,
    /// Checkmark (`✓`).
    Done,
    /// Cross (`×`) for failure.
    Failed,
    /// Exclamation mark (`!`).
    NeedsYou,
    /// Right details sidebar toggle.
    PanelRight,
    /// Single right chevron.
    ChevronRight,
    /// Single left chevron.
    ChevronLeft,
    /// Single down chevron.
    ChevronDown,
    /// Single up chevron.
    ChevronUp,
    /// Double left collapse chevrons.
    ChevronsLeft,
    /// Double right collapse chevrons.
    ChevronsRight,
    /// Up/down switcher chevrons.
    ChevronsUpDown,
    /// Git branch fork.
    Branch,
    /// Generic code/source file.
    File,
    /// Text/document file with lines.
    FileText,
    /// `@` mention mark.
    At,
    /// Rightward arrow (`→`).
    ArrowRight,
    /// Leftward arrow (`←`).
    ArrowLeft,
    /// Close (`×`).
    Close,
    /// Terminal prompt (`>_`).
    Terminal,
    /// Stacked context layers.
    Layers,
    /// Image / screenshot frame.
    Image,
    /// Video play mark.
    Video,
    /// Log lines glyph.
    Log,
    /// Clipboard paste glyph.
    Clipboard,
    /// External-open arrow.
    Open,
    /// Release / version tag.
    Tag,
    /// Reasoning brain grid.
    Brain,
    /// Download arrow into tray.
    Download,
    /// Archive box.
    Archive,
}

impl IconName {
    /// The 25-cell (`5 × 5`) `#`/`.` bitmap from `DotIcon.tsx`.
    pub const fn bitmap(self) -> &'static str {
        match self {
            Self::Plus => "..#....#..#####..#....#..",
            Self::Search => ".##..#..#.#..#..##......#",
            Self::Attach => "...##..#.#.#.#.#.#..##...",
            Self::Send => "..#...###.#.#.#..#....#..",
            Self::Stop => "......###..###..###......",
            Self::Auto => "#.....#.....###.#...#....",
            Self::Effort => "....#...##..###.#########",
            Self::Orchestrate => "..#....#..######.#.##.#.#",
            Self::Ask => "######...##...#.#.#...#..",
            Self::Edit => "...##..###.###.###..#....",
            Self::Plan => "#.###.....#.###.....#.###",
            Self::AutoMode => "..##..##..#####..##..##..",
            Self::Folder => "##...######...##...######",
            Self::Settings => "#.#.#.###.##.##.###.#.#.#",
            Self::Copy => "###..#.####.#.####.#..###",
            Self::Rewind => ".#...####..#..#....#.###.",
            Self::Changes => ".#...###...#..........###",
            Self::Workers => "..#..######.#.#######...#",
            Self::PanelLeft => "#######..###..###..######",
            Self::More => "..........#.#.#..........",
            Self::Pin => ".###..###.#####..#....#..",
            Self::Done => ".........#...#.#.#...#...",
            Self::Failed => "#...#.#.#...#...#.#.#...#",
            Self::NeedsYou => "..#....#....#.........#..",
            Self::PanelRight => "######..###..###..#######",
            Self::ChevronRight => ".#.....#.....#...#...#...",
            Self::ChevronLeft => "...#...#...#.....#.....#.",
            Self::ChevronDown => ".....#...#.#.#...#.......",
            Self::ChevronUp => ".......#...#.#.#...#.....",
            Self::ChevronsLeft => "..#.#.#.#.#.#...#.#...#.#",
            Self::ChevronsRight => "#.#...#.#...#.#.#.#.#.#..",
            Self::ChevronsUpDown => "..#...#.#.......#.#...#..",
            Self::Branch => "#...##...##..#.#.#..#....",
            Self::File => "###..#..#.#...##...######",
            Self::FileText => "###..#..#.#.#.##...######",
            Self::At => ".###.#...##.####.##..#...",
            Self::ArrowRight => "..#.....#.#####...#...#..",
            Self::ArrowLeft => "..#...#...#####.#.....#..",
            Self::Close => "#...#.#.#...#...#.#.#...#",
            Self::Terminal => "#.....#.....#...#...#.###",
            Self::Layers => "..#...#.#...#..#...#.###.",
            Self::Image => "######..###...##.#.######",
            Self::Video => "#....###..########..#....",
            Self::Log => "#####.....####......###..",
            Self::Clipboard => ".###.#...##.#.##...######",
            Self::Open => "..###...###.#.##....###..",
            Self::Tag => "###..#.##.#...#.#.#...#..",
            Self::Brain => ".#.#.#.#.##.#.##.#.#.#.#.",
            Self::Download => "..#..#.#.#.###...#..#####",
            Self::Archive => "#####.....#.#.##...######",
        }
    }
}

/// One placed circle inside an icon's square bounding box, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DotCircle {
    /// Left offset from the icon box's origin in px.
    pub left: f32,
    /// Top offset from the icon box's origin in px.
    pub top: f32,
    /// Circle diameter in px.
    pub diameter: f32,
    /// Fill opacity (`1.0` for active dots, `0.3` for faint background grid dots).
    pub opacity: f32,
}

/// Computes the circles of `TurnoutIcon` for a box of `box_px` (`1.25 * font_size`), keeping
/// `1/16` of the box clear on every edge (`pad = 20 / 14` in the 20-unit grid).
pub fn turnout_icon_dots(icon: IconName, box_px: f32) -> Vec<DotCircle> {
    let pad = 20.0_f32 / 14.0_f32;
    dots_in_viewbox(icon, box_px, pad, false)
}

/// Computes the circles of `DotIcon` for `size_px` and `inset_px`, optionally including faint off-dots.
pub fn dot_icon_dots(icon: IconName, size_px: f32, inset_px: f32, faint: bool) -> Vec<DotCircle> {
    let draw = (size_px - inset_px * 2.0).max(4.0);
    let pad = (inset_px * 20.0) / draw;
    dots_in_viewbox(icon, size_px, pad, faint)
}

fn dots_in_viewbox(icon: IconName, box_px: f32, pad: f32, faint: bool) -> Vec<DotCircle> {
    let span = 20.0 + pad * 2.0;
    let scale = box_px / span;
    let bytes = icon.bitmap().as_bytes();
    let mut out = Vec::with_capacity(16);
    for (i, &b) in bytes.iter().take(25).enumerate() {
        let on = b == b'#';
        if !on && !faint {
            continue;
        }
        let cx = ((i % 5) as f32) * 4.0 + 2.0 + pad;
        let cy = ((i / 5) as f32) * 4.0 + 2.0 + pad;
        let r = if on { 1.5 } else { 0.6 };
        out.push(DotCircle {
            left: (cx - r) * scale,
            top: (cy - r) * scale,
            diameter: (r * 2.0) * scale,
            opacity: if on { 1.0 } else { 0.3 },
        });
    }
    out
}

/// A special keycap glyph drawn with vector strokes in `TurnoutKbd`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyGlyph {
    /// `⌘` Command clover.
    Command,
    /// `↵` Return arrow.
    Return,
    /// `⇧` Shift arrow.
    Shift,
    /// `⌥` Option switch.
    Option,
    /// `⌃` Control caret.
    Control,
    /// `[` Left bracket.
    LeftBracket,
    /// `]` Right bracket.
    RightBracket,
}

impl KeyGlyph {
    /// Matches a single keycap token to its vector glyph, if it uses one in `Turnout.tsx`.
    pub fn from_token(token: &str) -> Option<Self> {
        match token {
            "⌘" => Some(Self::Command),
            "↵" => Some(Self::Return),
            "⇧" => Some(Self::Shift),
            "⌥" => Some(Self::Option),
            "⌃" => Some(Self::Control),
            "[" => Some(Self::LeftBracket),
            "]" => Some(Self::RightBracket),
            _ => None,
        }
    }
}

/// Splits a shortcut string into individual keycaps using the exact rule of `TurnoutKbd`:
/// multi-character ASCII words (`Esc`, `Enter`, `Tab`) stay whole; single symbols/letters (`⌘↵`, `⌘⇧P`, `↑↓`) split apart, ignoring spaces and `+`.
pub fn split_keys(keys: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = keys.chars().peekable();
    while let Some(c) = chars.next() {
        if c.is_whitespace() || c == '+' {
            continue;
        }
        if c.is_ascii_alphanumeric() {
            let mut word = String::from(c);
            while let Some(&next) = chars.peek() {
                if next.is_ascii_alphanumeric() {
                    word.push(next);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(word);
        } else {
            out.push(String::from(c));
        }
    }
    if out.is_empty() && !keys.is_empty() {
        out.push(keys.to_owned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_bitmap_has_twenty_five_cells() {
        let all = [
            IconName::Plus, IconName::Search, IconName::Attach, IconName::Send, IconName::Stop,
            IconName::Auto, IconName::Effort, IconName::Orchestrate, IconName::Ask, IconName::Edit,
            IconName::Plan, IconName::AutoMode, IconName::Folder, IconName::Settings, IconName::Copy,
            IconName::Rewind, IconName::Changes, IconName::Workers, IconName::PanelLeft, IconName::More,
            IconName::Pin, IconName::Done, IconName::Failed, IconName::NeedsYou, IconName::PanelRight,
            IconName::ChevronRight, IconName::ChevronLeft, IconName::ChevronDown, IconName::ChevronUp,
            IconName::ChevronsLeft, IconName::ChevronsRight, IconName::ChevronsUpDown, IconName::Branch,
            IconName::File, IconName::FileText, IconName::At, IconName::ArrowRight, IconName::ArrowLeft,
            IconName::Close, IconName::Terminal, IconName::Layers, IconName::Image, IconName::Video,
            IconName::Log, IconName::Clipboard, IconName::Open, IconName::Tag, IconName::Brain,
            IconName::Download, IconName::Archive,
        ];
        for icon in all {
            assert_eq!(icon.bitmap().len(), 25, "{icon:?}");
            assert!(!turnout_icon_dots(icon, 16.0).is_empty(), "{icon:?} draws at least one dot");
        }
    }

    #[test]
    fn split_keys_matches_turnout_kbd_examples() {
        assert_eq!(split_keys("⌘↵"), vec!["⌘", "↵"]);
        assert_eq!(split_keys("Esc"), vec!["Esc"]);
        assert_eq!(split_keys("⌘⇧P"), vec!["⌘", "⇧", "P"]);
        assert_eq!(split_keys("↑↓"), vec!["↑", "↓"]);
        assert_eq!(split_keys("⌘="), vec!["⌘", "="]);
        assert_eq!(split_keys("⌘−"), vec!["⌘", "−"]);
    }
}
