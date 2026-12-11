//! Settings › Phone: letting a paired phone answer the agents that wait on the person, the
//! network it reaches the computer over, pairing one, and the phones paired. Every sentence
//! the page shows is here; the server itself lives in the remote context.

use jev_usage_core::ipc::Settings;
use jev_usage_core::settings::PhoneNetwork;

use super::status::Health;

/// The switch's label.
pub const ANSWERS_LABEL: &str = "Let my phone answer agents";
/// The switch's help.
pub const ANSWERS_HELP: &str = "Approvals and questions only. Your phone can't start, steer or stop an agent, or see your files.";
/// The network choice's label.
pub const NETWORK_LABEL: &str = "Reach it over";
/// The networks, in the control's order.
pub const NETWORKS: [PhoneNetwork; 3] = [PhoneNetwork::Tailscale, PhoneNetwork::Wifi, PhoneNetwork::Both];

/// A network's name on its segment.
pub fn network_name(network: PhoneNetwork) -> &'static str {
    match network {
        PhoneNetwork::Tailscale => "Tailscale",
        PhoneNetwork::Wifi => "Wi-Fi",
        PhoneNetwork::Both => "Both",
    }
}

/// The network choice's help: what each one costs.
pub fn network_help(network: PhoneNetwork) -> &'static str {
    match network {
        PhoneNetwork::Tailscale => "Tailscale encrypts the way there, and works away from home.",
        PhoneNetwork::Wifi => "Plain Wi-Fi is not encrypted: use it only on a network you trust.",
        PhoneNetwork::Both => "Tailscale is encrypted; plain Wi-Fi is not, so use it only on a network you trust.",
    }
}

/// The nav's summary of the page.
pub fn summary(settings: &Settings) -> String {
    if settings.phone_answers {
        format!("On, over {}", network_name(settings.phone_network))
    } else {
        "Off".to_owned()
    }
}

/// A QR code's modules, row by row from the top left.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Qr {
    /// Modules a side.
    pub width: usize,
    /// `width × width` modules, true for dark.
    pub dark: Vec<bool>,
}

impl Qr {
    /// Whether the module at column `x`, row `y` is dark.
    pub fn at(&self, x: usize, y: usize) -> bool {
        x < self.width && self.dark.get(y * self.width + x).copied().unwrap_or(false)
    }
}

/// Whether the phone page can be reached, and where.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Reach {
    /// The switch is off: nothing listens.
    Off,
    /// Looking for the address and opening the port.
    Starting,
    /// Listening.
    Listening {
        /// Each address with the port ("100.101.2.3:7311").
        addresses: Vec<String>,
        /// One of them is the plain local network.
        plain: bool,
    },
    /// Tailscale was chosen and isn't running.
    NoTailscale,
    /// Wi-Fi was chosen and there is no private local-network address.
    NoNetwork,
    /// The port couldn't be opened.
    Failed,
}

impl Reach {
    /// The status line under the switches.
    pub fn line(&self) -> (Health, String) {
        match self {
            Self::Off => (Health::Off, "Off. Nothing listens for a phone.".to_owned()),
            Self::Starting => (Health::Checking, "Starting…".to_owned()),
            Self::Listening { addresses, plain } => {
                let listening = format!("Listening on {}", addresses.join(" and "));
                (Health::Ok, if *plain { format!("{listening}. Wi-Fi answers travel unencrypted.") } else { format!("{listening}.") })
            }
            Self::NoTailscale => (Health::NeedsYou, "Tailscale isn't running on this computer. Start it, or choose Wi-Fi.".to_owned()),
            Self::NoNetwork => (Health::NeedsYou, "This computer isn't on a private network. Join your Wi-Fi, or choose Tailscale.".to_owned()),
            Self::Failed => (Health::Failed, "Couldn't open port 7311. Another program may be using it.".to_owned()),
        }
    }

    /// Phones can pair and answer.
    pub fn listening(&self) -> bool {
        matches!(self, Self::Listening { .. })
    }
}

/// The pairing offer on screen.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PairingCard {
    /// The link to type ("http://100.101.2.3:7311/pair").
    pub link: String,
    /// The code to type there ("WQ7-4KD").
    pub code: String,
    /// Whole seconds left.
    pub seconds_left: u64,
    /// The QR code, which opens the link with the secret.
    pub qr: Option<Qr>,
    /// The link is the Tailscale address (else the local network's).
    pub tailscale: bool,
}

impl PairingCard {
    /// The line under the code: "New code in 4:31 · the phone has to be on your tailnet."
    pub fn note(&self) -> String {
        let place = if self.tailscale { "your tailnet" } else { "this Wi-Fi" };
        format!("Works for {}:{:02} more · the phone has to be on {place}.", self.seconds_left / 60, self.seconds_left % 60)
    }
}

/// A paired phone, as listed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PairedPhone {
    /// Its identity, for Remove.
    pub id: u64,
    /// "Pixel 9 · Chrome".
    pub name: String,
    /// When it was paired, in ms since the epoch.
    pub paired_ms: u64,
    /// When it last answered.
    pub answered_ms: Option<u64>,
}

impl PairedPhone {
    /// The line under its name at `now_ms`: "Paired today · last answered 12 min ago".
    pub fn line(&self, now_ms: u64) -> String {
        let answered = match self.answered_ms {
            Some(at) => format!("last answered {}", ago(now_ms.saturating_sub(at))),
            None => "never answered".to_owned(),
        };
        format!("Paired {} · {answered}", days_ago(now_ms.saturating_sub(self.paired_ms)))
    }
}

fn ago(ms: u64) -> String {
    let minutes = ms / 60_000;
    match minutes {
        0 => "just now".to_owned(),
        1..=59 => format!("{minutes} min ago"),
        60..=1_439 => format!("{} h ago", minutes / 60),
        _ => days_ago(ms),
    }
}

fn days_ago(ms: u64) -> String {
    match ms / 86_400_000 {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        days => format!("{days} days ago"),
    }
}

/// Everything the page shows that isn't a setting.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PhoneStatus {
    /// Whether and where it listens.
    pub reach: Reach,
    /// The open pairing offer.
    pub pairing: Option<PairingCard>,
    /// The paired phones, oldest first.
    pub phones: Vec<PairedPhone>,
    /// Now, in ms since the epoch, for the phones' lines.
    pub now_ms: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_says_off_or_the_network() {
        let mut settings = Settings::defaults();
        assert_eq!(summary(&settings), "Off");
        settings.phone_answers = true;
        assert_eq!(summary(&settings), "On, over Tailscale");
    }

    #[test]
    fn a_phone_line_says_when_it_paired_and_last_answered() {
        let day = 86_400_000;
        let phone = PairedPhone { id: 1, name: "Pixel 9 · Chrome".into(), paired_ms: 0, answered_ms: Some(3 * day - 12 * 60_000) };
        assert_eq!(phone.line(3 * day), "Paired 3 days ago · last answered 12 min ago");
        assert_eq!(PairedPhone { answered_ms: None, ..phone }.line(1_000), "Paired today · never answered");
    }

    #[test]
    fn the_status_line_warns_about_plain_wifi() {
        let reach = Reach::Listening { addresses: vec!["192.168.1.4:7311".into()], plain: true };
        assert_eq!(reach.line().1, "Listening on 192.168.1.4:7311. Wi-Fi answers travel unencrypted.");
        let card = PairingCard { link: String::new(), code: "WQ7-4KD".into(), seconds_left: 271, qr: None, tailscale: true };
        assert_eq!(card.note(), "Works for 4:31 more · the phone has to be on your tailnet.");
    }
}
