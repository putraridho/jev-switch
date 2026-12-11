//! Where the phone page listens: the computer's Tailscale address (`tailscale ip -4`), its
//! address on the local network, or both, and never every address at once. A local-network
//! address must be a private one, so the page is never put on a public address.

use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::process::Command;

use jev_usage_core::settings::PhoneNetwork;

/// The port the phone page listens on.
pub const PORT: u16 = 7311;

/// An address to listen on, and the network it is on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Place {
    /// The address.
    pub ip: IpAddr,
    /// It is the Tailscale address (encrypted) rather than the local network's (plain).
    pub tailscale: bool,
}

/// Why nothing can listen.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NoPlace {
    /// Tailscale was chosen and isn't running here.
    NoTailscale,
    /// Wi-Fi was chosen and this computer has no private local-network address.
    NoNetwork,
}

/// The addresses `network` asks for, found now (this runs a command: call it off the UI thread).
pub fn places(network: PhoneNetwork) -> Result<Vec<Place>, NoPlace> {
    let tailscale = || tailscale_ip().map(|ip| Place { ip, tailscale: true });
    let lan = || lan_ip().map(|ip| Place { ip, tailscale: false });
    match network {
        PhoneNetwork::Tailscale => tailscale().map(|p| vec![p]).ok_or(NoPlace::NoTailscale),
        PhoneNetwork::Wifi => lan().map(|p| vec![p]).ok_or(NoPlace::NoNetwork),
        PhoneNetwork::Both => {
            let found: Vec<Place> = [tailscale(), lan()].into_iter().flatten().collect();
            if found.is_empty() {
                Err(NoPlace::NoTailscale)
            } else {
                Ok(found)
            }
        }
    }
}

/// This computer's Tailscale IPv4 address, when Tailscale runs.
fn tailscale_ip() -> Option<IpAddr> {
    let out = Command::new("tailscale").args(["ip", "-4"]).output().ok().filter(|out| out.status.success())?;
    String::from_utf8_lossy(&out.stdout).lines().find_map(|line| line.trim().parse::<Ipv4Addr>().ok()).filter(is_tailscale).map(IpAddr::V4)
}

/// Tailscale gives addresses in 100.64.0.0/10.
fn is_tailscale(ip: &Ipv4Addr) -> bool {
    let [a, b, ..] = ip.octets();
    a == 100 && (64..128).contains(&b)
}

/// The private address this computer would use on its local network. Connecting a UDP socket
/// sends nothing; it only asks the system which address the route out would use.
fn lan_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Some(IpAddr::V4(ip)),
        _ => None,
    }
}

/// This computer's name as people know it ("ridho-desktop"), for the phone page's header.
pub fn host_name() -> String {
    let named = Command::new("hostname").output().ok().filter(|out| out.status.success()).map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned());
    match named.as_deref().and_then(|name| name.split('.').next()).filter(|name| !name.is_empty()) {
        Some(name) => name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(63).collect(),
        None => "this computer".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tailscale_range_counts_as_tailscale() {
        assert!(is_tailscale(&Ipv4Addr::new(100, 101, 2, 3)));
        assert!(!is_tailscale(&Ipv4Addr::new(100, 128, 0, 1)));
        assert!(!is_tailscale(&Ipv4Addr::new(192, 168, 1, 2)));
    }
}
