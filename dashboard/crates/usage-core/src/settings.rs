//! The user's settings (DESIGN 7.4, 9.6). The types are frozen; T02 writes `validated` and
//! `apply`.

use crate::ipc::{CommandError, HourCycle, Theme};
use crate::provider::ProviderKey;
use crate::quantity::Percent;
use serde::{Deserialize, Serialize};

/// The version of the settings shape. A stored file with another version yields defaults.
pub const SETTINGS_VERSION: u32 = 1;

/// The warn and critical levels. Invariant: `warn < critical`; the fields are private so a
/// pair that breaks it cannot exist.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Thresholds {
    warn: Percent,
    critical: Percent,
}

impl Thresholds {
    /// `None` unless `warn < critical`.
    pub fn new(warn: Percent, critical: Percent) -> Option<Self> {
        (warn < critical).then_some(Self { warn, critical })
    }

    /// The warn level.
    pub fn warn(self) -> Percent {
        self.warn
    }

    /// The critical level.
    pub fn critical(self) -> Percent {
        self.critical
    }
}

/// The narrowest and widest width a stored panel size may have, in CSS px (Flashboard's
/// splitters clamp further per panel and to the window).
pub const PANEL_WIDTH_RANGE: std::ops::RangeInclusive<u16> = 120..=1_600;

/// One resizable panel's stored layout (Flashboard's splitters, docs/ui-foundation.md).
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct PanelSize {
    /// The width the user dragged it to, in CSS px; `None` means the design's default.
    #[serde(default)]
    pub width: Option<u16>,
    /// The panel is folded away (dragged past its minimum, or Enter on its splitter).
    #[serde(default)]
    pub collapsed: bool,
}

/// The stored sizes of every resizable panel. A panel added later reads as its default.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct PanelSizes {
    /// Chat: the sessions column (wide+).
    #[serde(default)]
    pub chat_sidebar: PanelSize,
    /// Chat: the usage and session rail (wide and up).
    #[serde(default)]
    pub chat_rail: PanelSize,
    /// Settings: the page nav (wide and up).
    #[serde(default)]
    pub settings_nav: PanelSize,
    /// Settings: a workspace item's inline detail (wide+).
    #[serde(default)]
    pub settings_detail: PanelSize,
}

impl PanelSizes {
    fn each(&self) -> [PanelSize; 4] {
        [
            self.chat_sidebar,
            self.chat_rail,
            self.settings_nav,
            self.settings_detail,
        ]
    }

    fn each_mut(&mut self) -> [&mut PanelSize; 4] {
        [
            &mut self.chat_sidebar,
            &mut self.chat_rail,
            &mut self.settings_nav,
            &mut self.settings_detail,
        ]
    }

    /// Every stored width is inside [`PANEL_WIDTH_RANGE`].
    pub fn in_range(&self) -> bool {
        self.each()
            .iter()
            .all(|p| p.width.is_none_or(|w| PANEL_WIDTH_RANGE.contains(&w)))
    }

    /// The same sizes with every width brought into [`PANEL_WIDTH_RANGE`].
    pub fn clamped(mut self) -> Self {
        for panel in self.each_mut() {
            panel.width = panel
                .width
                .map(|w| w.clamp(*PANEL_WIDTH_RANGE.start(), *PANEL_WIDTH_RANGE.end()));
        }
        self
    }
}

/// How the phone page is reached when phone answers are on.
#[derive(Copy, Clone, Eq, PartialEq, Debug, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "snake_case")]
pub enum PhoneNetwork {
    /// The computer's Tailscale address: encrypted, and reachable away from home.
    #[default]
    Tailscale,
    /// The computer's address on the local network: unencrypted.
    Wifi,
    /// Both addresses.
    Both,
}

/// Everything the user can change. Stored as JSON by `io::settings_file`; sent whole over IPC.
#[derive(Clone, Eq, PartialEq, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct Settings {
    /// The shape's version ([`SETTINGS_VERSION`]).
    pub version: u32,
    /// The warn level in basis points.
    pub warn_bp: u16,
    /// The critical level in basis points.
    pub critical_bp: u16,
    /// The master switch for notifications (also the tray checkbox).
    pub notifications: bool,
    /// Notify at the warn level.
    pub notify_warn: bool,
    /// Notify at the critical level.
    pub notify_critical: bool,
    /// Light, dark or the system's choice.
    pub theme: Theme,
    /// 12-hour, 24-hour or the locale's choice.
    pub hour_cycle: HourCycle,
    /// The zoom factor in percent: 100, 125, 150, 175 or 200.
    pub zoom_pct: u16,
    /// Closing the window keeps the app in the tray.
    pub close_to_tray: bool,
    /// Start hidden at login.
    pub autostart: bool,
    /// Single-key shortcuts are on.
    pub shortcuts: bool,
    /// The Claude live check (it spends a small request) is allowed.
    pub claude_live_check: bool,
    /// The first-run note has been shown.
    pub first_run_seen: bool,
    /// Providers the user has hidden.
    pub hidden_providers: Vec<ProviderKey>,
    /// Notify when a chat turn waits for an approval while the window is hidden ("Tell me
    /// when Chat is waiting for me"). Under the `notifications` master switch.
    #[serde(default = "default_true")]
    pub notify_chat_waiting: bool,
    /// Notify when an agent finishes or stops while the window is hidden ("When an agent
    /// finishes or stops"). Under the `notifications` master switch.
    #[serde(default = "default_true")]
    pub notify_agent_finished: bool,
    /// The "still running in the tray" note has been shown (on the first close to the tray).
    #[serde(default)]
    pub close_hint_seen: bool,
    /// Check GitHub for newer Flashboard releases automatically on startup. Off by default.
    #[serde(default)]
    pub auto_update: bool,
    /// The widths of the resizable panels (Chat and Settings splitters).
    #[serde(default)]
    pub panels: PanelSizes,
    /// A paired phone may answer waiting agents ("Let my phone answer agents"). Off by default.
    #[serde(default)]
    pub phone_answers: bool,
    /// Where the phone page listens when phone answers are on.
    #[serde(default)]
    pub phone_network: PhoneNetwork,
}

/// Serde's default for a switch added after the first release that starts on.
fn default_true() -> bool {
    true
}

/// A change to some settings: an absent key means "unchanged". There is no `version`.
#[derive(Clone, Eq, PartialEq, Debug, Default, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct SettingsPatch {
    /// See [`Settings::warn_bp`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub warn_bp: Option<u16>,
    /// See [`Settings::critical_bp`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub critical_bp: Option<u16>,
    /// See [`Settings::notifications`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub notifications: Option<bool>,
    /// See [`Settings::notify_warn`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub notify_warn: Option<bool>,
    /// See [`Settings::notify_critical`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub notify_critical: Option<bool>,
    /// See [`Settings::theme`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub theme: Option<Theme>,
    /// See [`Settings::hour_cycle`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub hour_cycle: Option<HourCycle>,
    /// See [`Settings::zoom_pct`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub zoom_pct: Option<u16>,
    /// See [`Settings::close_to_tray`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub close_to_tray: Option<bool>,
    /// See [`Settings::autostart`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub autostart: Option<bool>,
    /// See [`Settings::shortcuts`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub shortcuts: Option<bool>,
    /// See [`Settings::claude_live_check`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub claude_live_check: Option<bool>,
    /// See [`Settings::first_run_seen`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub first_run_seen: Option<bool>,
    /// See [`Settings::hidden_providers`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub hidden_providers: Option<Vec<ProviderKey>>,
    /// See [`Settings::notify_chat_waiting`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub notify_chat_waiting: Option<bool>,
    /// See [`Settings::notify_agent_finished`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub notify_agent_finished: Option<bool>,
    /// See [`Settings::close_hint_seen`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub close_hint_seen: Option<bool>,
    /// See [`Settings::auto_update`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub auto_update: Option<bool>,
    /// See [`Settings::panels`]. Replaces every panel's size at once.
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub panels: Option<PanelSizes>,
    /// See [`Settings::phone_answers`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub phone_answers: Option<bool>,
    /// See [`Settings::phone_network`].
    #[serde(default)]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub phone_network: Option<PhoneNetwork>,
}

impl Settings {
    /// The settings of a fresh install (DESIGN 1a: autostart on, live check off).
    pub fn defaults() -> Self {
        Self {
            version: SETTINGS_VERSION,
            warn_bp: 8_000,
            critical_bp: 9_500,
            notifications: true,
            notify_warn: true,
            notify_critical: true,
            theme: Theme::System,
            hour_cycle: HourCycle::Auto,
            zoom_pct: 100,
            close_to_tray: true,
            autostart: true,
            shortcuts: true,
            claude_live_check: false,
            first_run_seen: false,
            hidden_providers: Vec::new(),
            notify_chat_waiting: true,
            notify_agent_finished: true,
            close_hint_seen: false,
            auto_update: false,
            panels: PanelSizes::default(),
            phone_answers: false,
            phone_network: PhoneNetwork::Tailscale,
        }
    }

    /// The same settings with every value brought into range (thresholds 50..=100 % with
    /// warn below critical, zoom snapped to a step, a wrong version replaced by defaults).
    pub fn validated(self) -> Self {
        if self.version != SETTINGS_VERSION {
            return Self::defaults();
        }
        let mut result = self;
        result.warn_bp = result.warn_bp.clamp(5_000, 9_999);
        result.critical_bp = result
            .critical_bp
            .clamp(5_000, 10_000)
            .max(result.warn_bp.saturating_add(1));
        result.zoom_pct = [100_u16, 125, 150, 175, 200]
            .into_iter()
            .min_by_key(|step| step.abs_diff(result.zoom_pct))
            .unwrap_or(100);
        result.panels = result.panels.clamped();
        result
    }

    /// These settings with `p` applied; `InvalidArgument` when the result is out of range.
    pub fn apply(&self, p: SettingsPatch) -> Result<Self, CommandError> {
        let mut result = self.clone();
        macro_rules! apply { ($($field:ident),*) => { $(if let Some(value) = p.$field { result.$field = value; })* }; }
        apply!(
            warn_bp,
            critical_bp,
            notifications,
            notify_warn,
            notify_critical,
            theme,
            hour_cycle,
            zoom_pct,
            close_to_tray,
            autostart,
            shortcuts,
            claude_live_check,
            first_run_seen,
            hidden_providers,
            notify_chat_waiting,
            notify_agent_finished,
            close_hint_seen,
            auto_update,
            panels,
            phone_answers,
            phone_network
        );
        if !(5_000..=10_000).contains(&result.warn_bp)
            || !(5_000..=10_000).contains(&result.critical_bp)
            || result.warn_bp >= result.critical_bp
            || ![100, 125, 150, 175, 200].contains(&result.zoom_pct)
            || !result.panels.in_range()
        {
            return Err(CommandError::InvalidArgument);
        }
        Ok(result)
    }

    /// The warn and critical levels as a checked pair.
    pub fn thresholds(&self) -> Thresholds {
        let fallback = Thresholds {
            warn: Percent::from_basis_points(8_000),
            critical: Percent::from_basis_points(9_500),
        };
        Thresholds::new(
            Percent::from_basis_points(u32::from(self.warn_bp)),
            Percent::from_basis_points(u32::from(self.critical_bp)),
        )
        .unwrap_or(fallback)
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_need_warn_below_critical() {
        let (w, c) = (
            Percent::from_basis_points(8_000),
            Percent::from_basis_points(9_500),
        );
        let t = Thresholds::new(w, c).unwrap();
        assert_eq!((t.warn(), t.critical()), (w, c));
        assert_eq!(Thresholds::new(c, w), None);
        assert_eq!(Thresholds::new(w, w), None);
    }

    #[test]
    fn settings_json_has_exactly_the_documented_keys() {
        let json = serde_json::to_string(&Settings::defaults()).unwrap();
        assert_eq!(
            json,
            concat!(
                r#"{"version":1,"warn_bp":8000,"critical_bp":9500,"notifications":true,"notify_warn":true,"#,
                r#""notify_critical":true,"theme":"system","hour_cycle":"auto","zoom_pct":100,"close_to_tray":true,"#,
                r#""autostart":true,"shortcuts":true,"claude_live_check":false,"first_run_seen":false,"#,
                r#""hidden_providers":[],"notify_chat_waiting":true,"notify_agent_finished":true,"close_hint_seen":false,"auto_update":false,"#,
                r#""panels":{"chat_sidebar":{"width":null,"collapsed":false},"#,
                r#""chat_rail":{"width":null,"collapsed":false},"#,
                r#""settings_nav":{"width":null,"collapsed":false},"#,
                r#""settings_detail":{"width":null,"collapsed":false}},"#,
                r#""phone_answers":false,"phone_network":"tailscale"}"#
            )
        );
        assert_eq!(
            serde_json::from_str::<Settings>(&json).unwrap(),
            Settings::defaults()
        );
    }

    #[test]
    fn a_settings_file_from_before_the_chat_switches_still_loads() {
        let old = concat!(
            r#"{"version":1,"warn_bp":8000,"critical_bp":9500,"notifications":true,"notify_warn":true,"#,
            r#""notify_critical":true,"theme":"system","hour_cycle":"auto","zoom_pct":100,"close_to_tray":true,"#,
            r#""autostart":true,"shortcuts":true,"claude_live_check":false,"first_run_seen":false,"#,
            r#""hidden_providers":[]}"#
        );
        assert_eq!(
            serde_json::from_str::<Settings>(old).unwrap(),
            Settings::defaults()
        );
    }

    #[test]
    fn panel_sizes_round_trip_clamp_and_refuse_out_of_range_patches() {
        let mut panels = PanelSizes {
            chat_rail: PanelSize {
                width: Some(320),
                collapsed: true,
            },
            ..PanelSizes::default()
        };
        let next = Settings::defaults()
            .apply(SettingsPatch {
                panels: Some(panels),
                ..SettingsPatch::default()
            })
            .unwrap();
        assert_eq!(next.panels.chat_rail.width, Some(320));
        let json = serde_json::to_string(&next).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), next);

        // A partial object (a panel added later) reads its defaults.
        let partial: PanelSizes = serde_json::from_str(r#"{"chat_rail":{"width":300}}"#).unwrap();
        assert_eq!(partial.chat_rail.width, Some(300));
        assert_eq!(partial.chat_sidebar, PanelSize::default());

        panels.settings_nav.width = Some(10);
        assert_eq!(
            Settings::defaults().apply(SettingsPatch {
                panels: Some(panels),
                ..SettingsPatch::default()
            }),
            Err(CommandError::InvalidArgument)
        );
        let mut stored = Settings::defaults();
        stored.panels.settings_nav.width = Some(10);
        stored.panels.chat_sidebar.width = Some(9_000);
        let fixed = stored.validated().panels;
        assert_eq!(fixed.settings_nav.width, Some(120));
        assert_eq!(fixed.chat_sidebar.width, Some(1_600));
    }

    #[test]
    fn patch_treats_an_absent_key_as_unchanged() {
        assert_eq!(
            serde_json::from_str::<SettingsPatch>("{}").unwrap(),
            SettingsPatch::default()
        );
        let patch: SettingsPatch = serde_json::from_str(
            r#"{"warn_bp":7000,"theme":"dark","hidden_providers":["deepseek"]}"#,
        )
        .unwrap();
        assert_eq!(patch.warn_bp, Some(7_000));
        assert_eq!(patch.theme, Some(Theme::Dark));
        assert_eq!(patch.hidden_providers, Some(vec![ProviderKey::DeepSeek]));
        assert_eq!(patch.critical_bp, None);
        assert_eq!(patch.autostart, None);
    }

    #[test]
    fn patch_refuses_values_outside_the_closed_vocabulary() {
        for bad in [
            r#"{"theme":"neon"}"#,
            r#"{"hidden_providers":["openai"]}"#,
            r#"{"warn_bp":-1}"#,
            r#"{"warn_bp":70000}"#,
            r#"{"autostart":"yes"}"#,
        ] {
            assert!(serde_json::from_str::<SettingsPatch>(bad).is_err(), "{bad}");
        }
    }
}
