//! The pairing link as a QR code's modules.

use flashboard_settings::domain::phone::Qr;
use qrcode::{Color, EcLevel, QrCode};

/// `link` as a QR code (medium error correction); `None` if it can't be encoded.
pub fn qr(link: &str) -> Option<Qr> {
    let code = QrCode::with_error_correction_level(link.as_bytes(), EcLevel::M).ok()?;
    Some(Qr { width: code.width(), dark: code.to_colors().into_iter().map(|color| color == Color::Dark).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pairing_link_fits_a_small_code() {
        let qr = qr("http://100.101.2.3:7311/pair#abcdefghijkmnpqrstuvwxyz23").unwrap();
        assert_eq!(qr.dark.len(), qr.width * qr.width);
        assert!(qr.width <= 33);
    }
}
