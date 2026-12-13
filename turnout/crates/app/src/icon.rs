//! Turnout's own icons: 5x5 dot glyphs, plus the providers' own marks. Each is served as an SVG
//! from [`Assets`] and tinted with the text colour, so it follows the text it sits beside:
//! the box is 1.25 times the font size and the dots keep 1/16 of it clear on each edge.

use std::borrow::Cow;

use gpui::{svg, AssetSource, Hsla, IntoElement, Pixels, SharedString, Styled, Svg};

/// A dot icon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Icon {
    Plus,
    Search,
    Attach,
    Send,
    Stop,
    Auto,
    Effort,
    Orchestrate,
    Ask,
    Edit,
    Plan,
    AutoMode,
    Folder,
    Settings,
    Copy,
    Rewind,
    Changes,
    Workers,
    PanelLeft,
    More,
    Pin,
    Done,
    Failed,
    NeedsYou,
    PanelRight,
    ChevronRight,
    ChevronLeft,
    ChevronDown,
    ChevronUp,
    ChevronsLeft,
    ChevronsRight,
    ChevronsUpdown,
    Branch,
    File,
    FileText,
    At,
    ArrowRight,
    ArrowLeft,
    Close,
    Terminal,
    Layers,
    Image,
    Video,
    Log,
    Clipboard,
    Open,
    Tag,
    Brain,
    Download,
    Archive,
}

impl Icon {
    /// Every icon.
    pub const ALL: [Icon; 50] = [Icon::Plus, Icon::Search, Icon::Attach, Icon::Send, Icon::Stop, Icon::Auto, Icon::Effort, Icon::Orchestrate, Icon::Ask, Icon::Edit, Icon::Plan, Icon::AutoMode, Icon::Folder, Icon::Settings, Icon::Copy, Icon::Rewind, Icon::Changes, Icon::Workers, Icon::PanelLeft, Icon::More, Icon::Pin, Icon::Done, Icon::Failed, Icon::NeedsYou, Icon::PanelRight, Icon::ChevronRight, Icon::ChevronLeft, Icon::ChevronDown, Icon::ChevronUp, Icon::ChevronsLeft, Icon::ChevronsRight, Icon::ChevronsUpdown, Icon::Branch, Icon::File, Icon::FileText, Icon::At, Icon::ArrowRight, Icon::ArrowLeft, Icon::Close, Icon::Terminal, Icon::Layers, Icon::Image, Icon::Video, Icon::Log, Icon::Clipboard, Icon::Open, Icon::Tag, Icon::Brain, Icon::Download, Icon::Archive];

    /// Its name in the design.
    pub fn name(self) -> &'static str {
        match self {
            Icon::Plus => "plus",
            Icon::Search => "search",
            Icon::Attach => "attach",
            Icon::Send => "send",
            Icon::Stop => "stop",
            Icon::Auto => "auto",
            Icon::Effort => "effort",
            Icon::Orchestrate => "orchestrate",
            Icon::Ask => "ask",
            Icon::Edit => "edit",
            Icon::Plan => "plan",
            Icon::AutoMode => "auto-mode",
            Icon::Folder => "folder",
            Icon::Settings => "settings",
            Icon::Copy => "copy",
            Icon::Rewind => "rewind",
            Icon::Changes => "changes",
            Icon::Workers => "workers",
            Icon::PanelLeft => "panel-left",
            Icon::More => "more",
            Icon::Pin => "pin",
            Icon::Done => "done",
            Icon::Failed => "failed",
            Icon::NeedsYou => "needs-you",
            Icon::PanelRight => "panel-right",
            Icon::ChevronRight => "chevron-right",
            Icon::ChevronLeft => "chevron-left",
            Icon::ChevronDown => "chevron-down",
            Icon::ChevronUp => "chevron-up",
            Icon::ChevronsLeft => "chevrons-left",
            Icon::ChevronsRight => "chevrons-right",
            Icon::ChevronsUpdown => "chevrons-updown",
            Icon::Branch => "branch",
            Icon::File => "file",
            Icon::FileText => "file-text",
            Icon::At => "at",
            Icon::ArrowRight => "arrow-right",
            Icon::ArrowLeft => "arrow-left",
            Icon::Close => "close",
            Icon::Terminal => "terminal",
            Icon::Layers => "layers",
            Icon::Image => "image",
            Icon::Video => "video",
            Icon::Log => "log",
            Icon::Clipboard => "clipboard",
            Icon::Open => "open",
            Icon::Tag => "tag",
            Icon::Brain => "brain",
            Icon::Download => "download",
            Icon::Archive => "archive",
        }
    }

    /// Its 25 dots, row by row: `#` on, `.` off.
    pub fn glyph(self) -> &'static str {
        match self {
            Icon::Plus => "..#....#..#####..#....#..",
            Icon::Search => ".##..#..#.#..#..##......#",
            Icon::Attach => "...##..#.#.#.#.#.#..##...",
            Icon::Send => "..#...###.#.#.#..#....#..",
            Icon::Stop => "......###..###..###......",
            Icon::Auto => "#.....#.....###.#...#....",
            Icon::Effort => "....#...##..###.#########",
            Icon::Orchestrate => "..#....#..######.#.##.#.#",
            Icon::Ask => "######...##...#.#.#...#..",
            Icon::Edit => "...##..###.###.###..#....",
            Icon::Plan => "#.###.....#.###.....#.###",
            Icon::AutoMode => "..##..##..#####..##..##..",
            Icon::Folder => "##...######...##...######",
            Icon::Settings => "#.#.#.###.##.##.###.#.#.#",
            Icon::Copy => "###..#.####.#.####.#..###",
            Icon::Rewind => ".#...####..#..#....#.###.",
            Icon::Changes => ".#...###...#..........###",
            Icon::Workers => "..#..######.#.#######...#",
            Icon::PanelLeft => "#######..###..###..######",
            Icon::More => "..........#.#.#..........",
            Icon::Pin => ".###..###.#####..#....#..",
            Icon::Done => ".........#...#.#.#...#...",
            Icon::Failed => "#...#.#.#...#...#.#.#...#",
            Icon::NeedsYou => "..#....#....#.........#..",
            Icon::PanelRight => "######..###..###..#######",
            Icon::ChevronRight => ".#.....#.....#...#...#...",
            Icon::ChevronLeft => "...#...#...#.....#.....#.",
            Icon::ChevronDown => ".....#...#.#.#...#.......",
            Icon::ChevronUp => ".......#...#.#.#...#.....",
            Icon::ChevronsLeft => "..#.#.#.#.#.#...#.#...#.#",
            Icon::ChevronsRight => "#.#...#.#...#.#.#.#.#.#..",
            Icon::ChevronsUpdown => "..#...#.#.......#.#...#..",
            Icon::Branch => "#...##...##..#.#.#..#....",
            Icon::File => "###..#..#.#...##...######",
            Icon::FileText => "###..#..#.#.#.##...######",
            Icon::At => ".###.#...##.####.##..#...",
            Icon::ArrowRight => "..#.....#.#####...#...#..",
            Icon::ArrowLeft => "..#...#...#####.#.....#..",
            Icon::Close => "#...#.#.#...#...#.#.#...#",
            Icon::Terminal => "#.....#.....#...#...#.###",
            Icon::Layers => "..#...#.#...#..#...#.###.",
            Icon::Image => "######..###...##.#.######",
            Icon::Video => "#....###..########..#....",
            Icon::Log => "#####.....####......###..",
            Icon::Clipboard => ".###.#...##.#.##...######",
            Icon::Open => "..###...###.#.##....###..",
            Icon::Tag => "###..#.##.#...#.#.#...#..",
            Icon::Brain => ".#.#.#.#.##.#.##.#.#.#.#.",
            Icon::Download => "..#..#.#.#.###...#..#####",
            Icon::Archive => "#####.....#.#.##...######",
        }
    }

    fn by_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.name() == name)
    }

    /// The icon at `size` in `color`.
    pub fn view(self, size: Pixels, color: impl Into<Hsla>) -> Svg {
        svg().path(SharedString::from(format!("icon/{}.svg", self.name()))).size(size).flex_none().text_color(color.into())
    }
}

/// A provider's own mark, flat, in the same box as the dot icons. Providers without a mark of
/// their own show the Auto glyph.
pub fn provider(id: &str, size: Pixels, color: impl Into<Hsla>) -> impl IntoElement {
    let path = match id {
        "claude" | "codex" => format!("provider/{id}.svg"),
        _ => format!("icon/{}.svg", Icon::Auto.name()),
    };
    svg().path(SharedString::from(path)).size(size).flex_none().text_color(color.into())
}

const CLAUDE: &str = "M4.709 15.955l4.72-2.647.08-.23-.08-.128H9.2l-.79-.048-2.698-.073-2.339-.097-2.266-.122-.571-.121L0 11.784l.055-.352.48-.321.686.06 1.52.103 2.278.158 1.652.097 2.449.255h.389l.055-.157-.134-.098-.103-.097-2.358-1.596-2.552-1.688-1.336-.972-.724-.491-.364-.462-.158-1.008.656-.722.881.06.225.061.893.686 1.908 1.476 2.491 1.833.365.304.145-.103.019-.073-.164-.274-1.355-2.446-1.446-2.49-.644-1.032-.17-.619a2.97 2.97 0 01-.104-.729L6.283.134 6.696 0l.996.134.42.364.62 1.414 1.002 2.229 1.555 3.03.456.898.243.832.091.255h.158V9.01l.128-1.706.237-2.095.23-2.695.08-.76.376-.91.747-.492.584.28.48.685-.067.444-.286 1.851-.559 2.903-.364 1.942h.212l.243-.242.985-1.306 1.652-2.064.73-.82.85-.904.547-.431h1.033l.76 1.129-.34 1.166-1.064 1.347-.881 1.142-1.264 1.7-.79 1.36.073.11.188-.02 2.856-.606 1.543-.28 1.841-.315.833.388.091.395-.328.807-1.969.486-2.309.462-3.439.813-.042.03.049.061 1.549.146.662.036h1.622l3.02.225.79.522.474.638-.079.485-1.215.62-1.64-.389-3.829-.91-1.312-.329h-.182v.11l1.093 1.068 2.006 1.81 2.509 2.33.127.578-.322.455-.34-.049-2.205-1.657-.851-.747-1.926-1.62h-.128v.17l.444.649 2.345 3.521.122 1.08-.17.353-.608.213-.668-.122-1.374-1.925-1.415-2.167-1.143-1.943-.14.08-.674 7.254-.316.37-.729.28-.607-.461-.322-.747.322-1.476.389-1.924.315-1.53.286-1.9.17-.632-.012-.042-.14.018-1.434 1.967-2.18 2.945-1.726 1.845-.414.164-.717-.37.067-.662.401-.589 2.388-3.036 1.44-1.882.93-1.086-.006-.158h-.055L4.132 18.56l-1.13.146-.487-.456.061-.746.231-.243 1.908-1.312-.006.006z";
const CODEX: &str = "M8.086.457a6.105 6.105 0 013.046-.415c1.333.153 2.521.72 3.564 1.7a.117.117 0 00.107.029c1.408-.346 2.762-.224 4.061.366l.063.03.154.076c1.357.703 2.33 1.77 2.918 3.198.278.679.418 1.388.421 2.126a5.655 5.655 0 01-.18 1.631.167.167 0 00.04.155 5.982 5.982 0 011.578 2.891c.385 1.901-.01 3.615-1.183 5.14l-.182.22a6.063 6.063 0 01-2.934 1.851.162.162 0 00-.108.102c-.255.736-.511 1.364-.987 1.992-1.199 1.582-2.962 2.462-4.948 2.451-1.583-.008-2.986-.587-4.21-1.736a.145.145 0 00-.14-.032c-.518.167-1.04.191-1.604.185a5.924 5.924 0 01-2.595-.622 6.058 6.058 0 01-2.146-1.781c-.203-.269-.404-.522-.551-.821a7.74 7.74 0 01-.495-1.283 6.11 6.11 0 01-.017-3.064.166.166 0 00.008-.074.115.115 0 00-.037-.064 5.958 5.958 0 01-1.38-2.202 5.196 5.196 0 01-.333-1.589 6.915 6.915 0 01.188-2.132c.45-1.484 1.309-2.648 2.577-3.493.282-.188.55-.334.802-.438.286-.12.573-.22.861-.304a.129.129 0 00.087-.087A6.016 6.016 0 015.635 2.31C6.315 1.464 7.132.846 8.086.457zm-.804 7.85a.848.848 0 00-1.473.842l1.694 2.965-1.688 2.848a.849.849 0 001.46.864l1.94-3.272a.849.849 0 00.007-.854l-1.94-3.393zm5.446 6.24a.849.849 0 000 1.695h4.848a.849.849 0 000-1.696h-4.848z";

/// The SVG for a glyph: dots of radius 1.5 on a 4-unit grid in a 20-unit box, padded by 20/14.
pub fn glyph_svg(glyph: &str) -> String {
    let pad = 20.0 / 14.0;
    let side = 20.0 + pad * 2.0;
    let mut out = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}">"#, -pad, -pad, side, side);
    for (i, c) in glyph.chars().enumerate().take(25) {
        if c == '#' {
            out.push_str(&format!(r#"<circle cx="{}" cy="{}" r="1.5" fill="black"/>"#, (i % 5) * 4 + 2, (i / 5) * 4 + 2));
        }
    }
    out.push_str("</svg>");
    out
}

fn mark_svg(path: &str) -> String {
    let pad = 1.7;
    let side = 24.0 + pad * 2.0;
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}"><path d="{}" fill="black" fill-rule="evenodd" clip-rule="evenodd"/></svg>"#,
        -pad, -pad, side, side, path
    )
}

/// Serves the icons to GPUI.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        let svg = if let Some(name) = path.strip_prefix("icon/").and_then(|p| p.strip_suffix(".svg")) {
            Icon::by_name(name).map(|i| glyph_svg(i.glyph()))
        } else {
            match path {
                "provider/claude.svg" => Some(mark_svg(CLAUDE)),
                "provider/codex.svg" => Some(mark_svg(CODEX)),
                _ => None,
            }
        };
        Ok(svg.map(|s| Cow::Owned(s.into_bytes())))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(Vec::new())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_glyph_has_25_dots_and_a_unique_name() {
        let mut names: Vec<_> = Icon::ALL.iter().map(|i| i.name()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), Icon::ALL.len());
        assert!(Icon::ALL.iter().all(|i| i.glyph().len() == 25));
    }

    #[test]
    fn assets_serve_icons_and_marks() {
        let a = Assets;
        assert!(matches!(a.load("icon/plus.svg"), Ok(Some(_))));
        assert!(matches!(a.load("provider/claude.svg"), Ok(Some(_))));
        assert!(matches!(a.load("icon/nope.svg"), Ok(None)));
        assert_eq!(glyph_svg(Icon::Plus.glyph()).matches("<circle").count(), 9);
    }
}
