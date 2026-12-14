//! Pure Turnout application shell domain: canonical screen slugs, window dimensions and `frames.txt` parsing.

pub mod cursor;

/// Default Turnout window dimensions (`1440 × 900` logical px).
pub const DEFAULT_SIZE: (f32, f32) = (1440.0, 900.0);

/// Every canonical screen in `turnout/design/frames.txt` (`Turnout · screens (from parts)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenSlug {
    /// `1.1 · First run`.
    FirstRun,
    /// `1.2 · Session open in the terminal too`.
    SharedTerminal,
    /// `1.3 · Both panels folded`.
    Folded,
    /// `1.4 · Narrow window · 720`.
    Narrow,
    /// `2.1 · Command menu`.
    CommandMenu,
    /// `2.2 · Model, effort and orchestrate menu`.
    ModelMenu,
    /// `2.3 · Attachments in the message box`.
    Attachments,
    /// `2.4 · Attachment types and overflow`.
    AttachmentTypes,
    /// `3.1 · Sent with attachments`.
    SentAttachments,
    /// `3.2 · Attachment preview`.
    AttachmentPreview,
    /// `3.3 · AI working on its turn`.
    Working,
    /// `3.4 · Messages queued while it works`.
    Queued,
    /// `3.5 · Orchestrating helpers`.
    Orchestrating,
    /// `4.1 · Approve a command`.
    ApproveCommand,
    /// `4.2 · AI asks a question`.
    AiQuestion,
    /// `5.1 · Model switched mid-turn`.
    ModelSwitched,
    /// `5.2 · Model switch, details open`.
    ModelSwitchDetails,
    /// `5.3 · Step failed`.
    StepFailed,
    /// `5.4 · No model could finish`.
    NoModelFinished,
    /// `6.1 · Review changes`.
    ReviewChanges,
    /// `6.2 · Message and session actions`.
    Actions,
    /// `7.1 · Settings · Appearance`.
    SettingsAppearance,
    /// `7.2 · Settings · What's new`.
    SettingsWhatsNew,
}

impl ScreenSlug {
    /// All 23 canonical screens in order.
    pub const ALL: [Self; 23] = [
        Self::FirstRun,
        Self::SharedTerminal,
        Self::Folded,
        Self::Narrow,
        Self::CommandMenu,
        Self::ModelMenu,
        Self::Attachments,
        Self::AttachmentTypes,
        Self::SentAttachments,
        Self::AttachmentPreview,
        Self::Working,
        Self::Queued,
        Self::Orchestrating,
        Self::ApproveCommand,
        Self::AiQuestion,
        Self::ModelSwitched,
        Self::ModelSwitchDetails,
        Self::StepFailed,
        Self::NoModelFinished,
        Self::ReviewChanges,
        Self::Actions,
        Self::SettingsAppearance,
        Self::SettingsWhatsNew,
    ];

    /// Parses a `--screen <slug>` argument.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "first-run" => Some(Self::FirstRun),
            "shared-terminal" => Some(Self::SharedTerminal),
            "folded" => Some(Self::Folded),
            "narrow" => Some(Self::Narrow),
            "command-menu" => Some(Self::CommandMenu),
            "model-menu" => Some(Self::ModelMenu),
            "attachments" => Some(Self::Attachments),
            "attachment-types" => Some(Self::AttachmentTypes),
            "sent-attachments" => Some(Self::SentAttachments),
            "attachment-preview" => Some(Self::AttachmentPreview),
            "working" => Some(Self::Working),
            "queued" => Some(Self::Queued),
            "orchestrating" => Some(Self::Orchestrating),
            "approve-command" => Some(Self::ApproveCommand),
            "ai-question" => Some(Self::AiQuestion),
            "model-switched" => Some(Self::ModelSwitched),
            "model-switch-details" => Some(Self::ModelSwitchDetails),
            "step-failed" => Some(Self::StepFailed),
            "no-model-finished" => Some(Self::NoModelFinished),
            "review-changes" => Some(Self::ReviewChanges),
            "actions" => Some(Self::Actions),
            "settings-appearance" => Some(Self::SettingsAppearance),
            "settings-whats-new" => Some(Self::SettingsWhatsNew),
            _ => None,
        }
    }

    /// Canonical CLI slug name.
    pub const fn slug(self) -> &'static str {
        match self {
            Self::FirstRun => "first-run",
            Self::SharedTerminal => "shared-terminal",
            Self::Folded => "folded",
            Self::Narrow => "narrow",
            Self::CommandMenu => "command-menu",
            Self::ModelMenu => "model-menu",
            Self::Attachments => "attachments",
            Self::AttachmentTypes => "attachment-types",
            Self::SentAttachments => "sent-attachments",
            Self::AttachmentPreview => "attachment-preview",
            Self::Working => "working",
            Self::Queued => "queued",
            Self::Orchestrating => "orchestrating",
            Self::ApproveCommand => "approve-command",
            Self::AiQuestion => "ai-question",
            Self::ModelSwitched => "model-switched",
            Self::ModelSwitchDetails => "model-switch-details",
            Self::StepFailed => "step-failed",
            Self::NoModelFinished => "no-model-finished",
            Self::ReviewChanges => "review-changes",
            Self::Actions => "actions",
            Self::SettingsAppearance => "settings-appearance",
            Self::SettingsWhatsNew => "settings-whats-new",
        }
    }

    /// Default logical window dimensions for this screen.
    pub const fn default_size(self) -> (f32, f32) {
        match self {
            Self::Narrow => (720.0, 900.0),
            Self::AttachmentTypes => (1440.0, 1099.0),
            Self::SettingsAppearance | Self::SettingsWhatsNew => (900.0, 620.0),
            _ => DEFAULT_SIZE,
        }
    }
}

/// Parses `"<width>x<height>"` (e.g. `"1440x900"`) into logical pixel dimensions.
pub fn parse_size(raw: &str) -> Option<(f32, f32)> {
    let (w, h) = raw.split_once('x')?;
    let width: f32 = w.parse().ok()?;
    let height: f32 = h.parse().ok()?;
    (width >= 200.0 && height >= 200.0).then_some((width, height))
}

/// One parsed line from `turnout/design/frames.txt`.
#[derive(Clone, Debug, PartialEq)]
pub struct FrameSpec {
    /// Output PNG basename without `.png` (`3-3-working`).
    pub name: String,
    /// Screen slug (`ScreenSlug::Working`).
    pub screen: ScreenSlug,
    /// Logical window dimensions (`(1440.0, 900.0)`).
    pub size: (f32, f32),
}

/// Parses `turnout/design/frames.txt` into ordered `FrameSpec` entries.
pub fn parse_frames_manifest(text: &str) -> Result<Vec<FrameSpec>, String> {
    let mut out = Vec::new();
    for (idx, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (name_raw, opts_raw) = trimmed
            .split_once('|')
            .ok_or_else(|| format!("line {}: missing '|' separator", idx + 1))?;
        let name = name_raw.trim().to_owned();
        let tokens: Vec<&str> = opts_raw.split_whitespace().collect();
        let mut screen: Option<ScreenSlug> = None;
        let mut size: Option<(f32, f32)> = None;
        let mut i = 0;
        while i < tokens.len() {
            match (tokens[i], tokens.get(i + 1).copied()) {
                ("--screen", Some(val)) => {
                    screen = Some(ScreenSlug::parse(val).ok_or_else(|| format!("line {}: unknown screen '{val}'", idx + 1))?);
                    i += 2;
                }
                ("--size", Some(val)) => {
                    size = Some(parse_size(val).ok_or_else(|| format!("line {}: invalid size '{val}'", idx + 1))?);
                    i += 2;
                }
                (other, _) => return Err(format!("line {}: unexpected token '{other}'", idx + 1)),
            }
        }
        let sc = screen.ok_or_else(|| format!("line {}: missing --screen", idx + 1))?;
        out.push(FrameSpec { name, screen: sc, size: size.unwrap_or_else(|| sc.default_size()) });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_screen_slug_roundtrips() {
        for sc in ScreenSlug::ALL {
            assert_eq!(ScreenSlug::parse(sc.slug()), Some(sc));
        }
    }

    #[test]
    fn parses_frames_manifest_lines() {
        let manifest = "# comment\n3-3-working | --screen working --size 1440x900\n7-1-settings | --screen settings-appearance --size 900x620\n";
        let got = parse_frames_manifest(manifest).unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].name, "3-3-working");
        assert_eq!(got[0].screen, ScreenSlug::Working);
        assert_eq!(got[1].size, (900.0, 620.0));
    }
}
