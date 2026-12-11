//! Secrets the phone holds: the pairing secret in the QR code and the token it gets for it.
//! Both are random bytes written in a lower-case alphabet with no look-alike letters; the
//! computer keeps only a token's hash, and compares hashes in constant time.

use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

/// The letters a secret is written in: 32 of them, 5 bits each, without `l`, `o`, `0` and `1`.
const ALPHABET: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";

/// How many random bytes a pairing secret has (128 bits).
pub const SECRET_BYTES: usize = 16;
/// How many random bytes a phone's token has (256 bits).
pub const TOKEN_BYTES: usize = 32;

/// `bytes` written 5 bits a letter, high bits first (the last letter padded with zeros).
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 8 / 5 + 1);
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out.push(letter(buffer >> bits));
        }
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        out.push(letter(buffer << (5 - bits)));
    }
    out
}

fn letter(index: u32) -> char {
    char::from(ALPHABET[(index & 31) as usize])
}

/// A token's SHA-256: what the computer stores instead of the token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TokenHash(pub [u8; 32]);

impl TokenHash {
    /// The hash of `token` as the phone sends it.
    pub fn of(token: &str) -> Self {
        Self(Sha256::digest(token.as_bytes()).into())
    }

    /// Whether this is `other`, compared in constant time.
    pub fn matches(&self, other: &Self) -> bool {
        self.0.ct_eq(&other.0).into()
    }

    /// Its 64 hex digits, for the token file.
    pub fn hex(&self) -> String {
        self.0.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    /// The hash written as [`Self::hex`] writes it; `None` for anything else.
    pub fn from_hex(hex: &str) -> Option<Self> {
        if hex.len() != 64 || !hex.is_ascii() {
            return None;
        }
        let mut out = [0_u8; 32];
        for (index, byte) in out.iter_mut().enumerate() {
            *byte = u8::from_str_radix(hex.get(index * 2..index * 2 + 2)?, 16).ok()?;
        }
        Some(Self(out))
    }
}

/// Whether two secrets as written are the same, in time that depends only on their lengths.
pub fn same(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_secret_is_written_five_bits_a_letter() {
        assert_eq!(encode(&[0; SECRET_BYTES]).len(), 26);
        assert_eq!(encode(&[0xff; TOKEN_BYTES]).len(), 52);
        assert_eq!(encode(&[0b0000_1000, 0b0100_0000]), "bbaa");
        assert!(encode(&[0x5a; 20]).chars().all(|c| ALPHABET.contains(&(c as u8))));
    }

    #[test]
    fn a_hash_round_trips_through_hex_and_matches_only_itself() {
        let hash = TokenHash::of("token");
        assert_eq!(TokenHash::from_hex(&hash.hex()), Some(hash));
        assert!(hash.matches(&TokenHash::of("token")));
        assert!(!hash.matches(&TokenHash::of("token2")));
        assert_eq!(TokenHash::from_hex("zz"), None);
        assert!(same("abc", "abc") && !same("abc", "abd") && !same("abc", "ab"));
    }
}
