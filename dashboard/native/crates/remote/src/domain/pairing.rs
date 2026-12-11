//! Pairing a phone: a one-time offer that lasts five minutes. The QR code carries a 128-bit
//! secret; the short code beside it is for typing on the pairing page, and five wrong tries
//! (secret or code) void the offer, so guessing it is out of reach.

use super::secret::{encode, same, SECRET_BYTES};

/// How long an offer lasts.
pub const LASTS_MS: u64 = 5 * 60 * 1_000;
/// Wrong tries that void an offer.
pub const MAX_WRONG: u32 = 5;
/// The letters of the short code: capitals and digits that can't be misread for one another.
const CODE_LETTERS: &[u8; 25] = b"ACDEFGHJKMNPQRTUVWXY34679";
/// Letters in the short code.
pub const CODE_LEN: usize = 6;
/// Random bytes an offer takes: the secret, then four per code letter.
pub const RANDOM_BYTES: usize = SECRET_BYTES + 4 * CODE_LEN;

/// What a phone offers to pair with.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Offer {
    /// The secret from the QR code's link.
    Secret(String),
    /// The short code, typed ("wq7 4kd" reads as "WQ74KD").
    Code(String),
}

/// What became of an offer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Check {
    /// It matches: the phone may pair, and the offer is used up.
    Accepted,
    /// It doesn't match; the offer stays for `left` more tries.
    Wrong {
        /// Tries left.
        left: u32,
    },
    /// The offer is past its five minutes, used, or voided by wrong tries.
    Over,
}

/// The offer on screen in Settings › Phone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pairing {
    secret: String,
    code: String,
    expires_ms: u64,
    wrong: u32,
    used: bool,
}

impl Pairing {
    /// A new offer from `random` (the OS random source's bytes), made at `now_ms`.
    pub fn new(random: &[u8; RANDOM_BYTES], now_ms: u64) -> Self {
        let (secret, rest) = random.split_at(SECRET_BYTES);
        let code = rest
            .as_chunks::<4>()
            .0
            .iter()
            .map(|four| {
                let n = u32::from_be_bytes(*four);
                char::from(CODE_LETTERS[(n % 25) as usize])
            })
            .collect();
        Self { secret: encode(secret), code, expires_ms: now_ms.saturating_add(LASTS_MS), wrong: 0, used: false }
    }

    /// The secret the QR code's link carries.
    pub fn secret(&self) -> &str {
        &self.secret
    }

    /// The short code as shown: "WQ7-4KD".
    pub fn code(&self) -> String {
        let (a, b) = self.code.split_at(CODE_LEN / 2);
        format!("{a}-{b}")
    }

    /// Whether it can still be used at `now_ms`.
    pub fn open(&self, now_ms: u64) -> bool {
        !self.used && self.wrong < MAX_WRONG && now_ms < self.expires_ms
    }

    /// Whole seconds left at `now_ms` (0 once over).
    pub fn seconds_left(&self, now_ms: u64) -> u64 {
        if self.open(now_ms) {
            (self.expires_ms - now_ms).div_ceil(1_000)
        } else {
            0
        }
    }

    /// Checks `offer` at `now_ms`; an accepted offer is used up.
    pub fn check(&mut self, offer: &Offer, now_ms: u64) -> Check {
        if !self.open(now_ms) {
            return Check::Over;
        }
        let fits = match offer {
            Offer::Secret(secret) => same(secret.trim(), &self.secret),
            Offer::Code(code) => {
                let typed: String = code.chars().filter(char::is_ascii_alphanumeric).map(|c| c.to_ascii_uppercase()).collect();
                same(&typed, &self.code)
            }
        };
        if fits {
            self.used = true;
            Check::Accepted
        } else {
            self.wrong += 1;
            match MAX_WRONG - self.wrong {
                0 => Check::Over,
                left => Check::Wrong { left },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer() -> Pairing {
        let mut random = [7_u8; RANDOM_BYTES];
        random[SECRET_BYTES..].copy_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 2, 0, 0, 0, 24, 0, 0, 0, 25, 0, 0, 0, 26]);
        Pairing::new(&random, 1_000)
    }

    #[test]
    fn the_code_is_six_unambiguous_letters_shown_in_two_halves() {
        assert_eq!(offer().code(), "ACD-9AC");
        assert_eq!(offer().secret().len(), 26);
    }

    #[test]
    fn an_offer_works_once() {
        let mut pairing = offer();
        assert_eq!(pairing.check(&Offer::Code("acd 9ac".into()), 2_000), Check::Accepted);
        assert_eq!(pairing.check(&Offer::Code("ACD9AC".into()), 2_000), Check::Over);
        let mut pairing = offer();
        let secret = pairing.secret().to_owned();
        assert_eq!(pairing.check(&Offer::Secret(secret), 2_000), Check::Accepted);
    }

    #[test]
    fn an_offer_lasts_five_minutes() {
        let mut pairing = offer();
        assert_eq!(pairing.seconds_left(1_000), 300);
        assert_eq!(pairing.seconds_left(1_001), 300);
        assert_eq!(pairing.seconds_left(1_000 + LASTS_MS), 0);
        assert_eq!(pairing.check(&Offer::Code("ACD9AC".into()), 1_000 + LASTS_MS), Check::Over);
    }

    #[test]
    fn five_wrong_tries_void_it() {
        let mut pairing = offer();
        for left in (1..MAX_WRONG).rev() {
            assert_eq!(pairing.check(&Offer::Code("AAAAAA".into()), 2_000), Check::Wrong { left });
        }
        assert_eq!(pairing.check(&Offer::Secret("nope".into()), 2_000), Check::Over);
        assert_eq!(pairing.check(&Offer::Code("ACD9AC".into()), 2_000), Check::Over);
        assert!(!pairing.open(2_000));
    }
}
