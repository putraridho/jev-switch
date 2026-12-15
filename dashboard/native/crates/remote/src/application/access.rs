//! Who may use the phone page: the pairing offer on screen and the paired phones. Pairing
//! trades the offer for a fresh token; every later request proves itself with that token, and
//! the computer keeps only the token's hash. Failed tries are throttled.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::ports::{Clock, PhoneStore, Random};
use crate::domain::pairing::{Check, Offer, Pairing, RANDOM_BYTES};
use crate::domain::phones::{phone_name, Phone, PhoneId, Phones};
use crate::domain::secret::{encode, TokenHash, TOKEN_BYTES};
use crate::domain::throttle::Throttle;

/// The offer as Settings › Phone shows it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Shown {
    /// The secret the QR code's link carries.
    pub secret: String,
    /// The short code to type ("WQ7-4KD").
    pub code: String,
    /// Whole seconds left.
    pub seconds_left: u64,
}

/// Why pairing was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PairRefused {
    /// Too many failed tries lately; try again in a minute.
    Throttled,
    /// It didn't match; tries are left.
    Wrong,
    /// No offer is open (none made, used, expired or voided).
    Over,
    /// The random source failed, or the phone couldn't be kept.
    Broken,
}

/// Why a request was refused.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Denied {
    /// Too many failed tries lately.
    Throttled,
    /// No paired phone has this token (it was removed, or never paired).
    Unknown,
}

#[derive(Default)]
struct State {
    phones: Phones,
    pairing: Option<Pairing>,
    throttle: Throttle,
}

/// The pairing offer and the paired phones, shared by the server and Settings.
pub struct Access {
    state: Mutex<State>,
    store: Box<dyn PhoneStore>,
    random: Box<dyn Random>,
    clock: Box<dyn Clock>,
    generation: AtomicU64,
}

impl Access {
    /// Access over the phones `store` keeps.
    pub fn new(store: Box<dyn PhoneStore>, random: Box<dyn Random>, clock: Box<dyn Clock>) -> Self {
        let phones = Phones::new(store.load());
        Self { state: Mutex::new(State { phones, ..State::default() }), store, random, clock, generation: AtomicU64::new(0) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn changed(&self) {
        self.generation.fetch_add(1, Ordering::Release);
    }

    /// A number that moves whenever the offer or the phones change (Settings redraws on it).
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Makes a new offer, replacing any open one; `None` when the random source failed.
    pub fn offer(&self) -> Option<Shown> {
        let mut random = [0_u8; RANDOM_BYTES];
        if !self.random.fill(&mut random) {
            return None;
        }
        let now = self.clock.now_ms();
        self.state().pairing = Some(Pairing::new(&random, now));
        self.changed();
        self.shown()
    }

    /// The open offer, while it is open.
    pub fn shown(&self) -> Option<Shown> {
        let now = self.clock.now_ms();
        let state = self.state();
        let pairing = state.pairing.as_ref().filter(|pairing| pairing.open(now))?;
        Some(Shown { secret: pairing.secret().to_owned(), code: pairing.code(), seconds_left: pairing.seconds_left(now) })
    }

    /// Takes the offer off screen ("Done").
    pub fn withdraw(&self) {
        self.state().pairing = None;
        self.changed();
    }

    /// Pairs the phone whose browser says `user_agent`, if `offer` matches the open offer;
    /// its token, which is shown to it once and kept here only as a hash.
    pub fn pair(&self, offer: &Offer, user_agent: &str) -> Result<String, PairRefused> {
        let now = self.clock.now_ms();
        let mut state = self.state();
        if !state.throttle.allows(now) {
            return Err(PairRefused::Throttled);
        }
        let check = match state.pairing.as_mut() {
            Some(pairing) => pairing.check(offer, now),
            None => Check::Over,
        };
        match check {
            Check::Accepted => {}
            Check::Wrong { .. } => {
                state.throttle.failed(now);
                return Err(PairRefused::Wrong);
            }
            Check::Over => {
                state.throttle.failed(now);
                return Err(PairRefused::Over);
            }
        }
        let mut bytes = [0_u8; TOKEN_BYTES];
        if !self.random.fill(&mut bytes) {
            return Err(PairRefused::Broken);
        }
        let token = encode(&bytes);
        let mut next_phones = state.phones.clone();
        next_phones.add(phone_name(user_agent), TokenHash::of(&token), now);
        self.store.save(next_phones.list()).map_err(|_| PairRefused::Broken)?;
        state.phones = next_phones;
        state.pairing = None;
        drop(state);
        self.changed();
        Ok(token)
    }

    /// The paired phone `token` belongs to.
    /// A token that matches is never throttled, so wrong guesses can't lock a paired phone
    /// out; only failed tries are refused while too many have failed, and counted.
    pub fn phone(&self, token: &str) -> Result<PhoneId, Denied> {
        let now = self.clock.now_ms();
        let mut state = self.state();
        if let Some(found) = state.phones.find(&TokenHash::of(token)) {
            return Ok(found);
        }
        if !state.throttle.allows(now) {
            return Err(Denied::Throttled);
        }
        state.throttle.failed(now);
        Err(Denied::Unknown)
    }

    /// Notes that `id` answered an agent.
    pub fn answered(&self, id: PhoneId) {
        let now = self.clock.now_ms();
        let mut state = self.state();
        state.phones.answered(id, now);
        let _ = self.store.save(state.phones.list());
        drop(state);
        self.changed();
    }

    /// Unpairs `id`: its token stops working at once.
    pub fn remove(&self, id: PhoneId) {
        let mut state = self.state();
        if state.phones.remove(id) {
            let _ = self.store.save(state.phones.list());
        }
        drop(state);
        self.changed();
    }

    /// Every paired phone.
    pub fn phones(&self) -> Vec<Phone> {
        self.state().phones.list().to_vec()
    }

    /// Milliseconds since the epoch, by this access's clock.
    pub fn now_ms(&self) -> u64 {
        self.clock.now_ms()
    }
}

#[cfg(any(test, feature = "testing"))]
pub mod fakes {
    //! In-memory stand-ins for the ports.

    use std::sync::atomic::{AtomicU64, AtomicU8, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;

    /// A store in memory; `saved` is what it holds.
    #[derive(Clone, Default)]
    pub struct MemoryStore {
        /// What it holds.
        pub saved: Arc<Mutex<Vec<Phone>>>,
    }

    impl PhoneStore for MemoryStore {
        fn load(&self) -> Vec<Phone> {
            self.saved.lock().map(|saved| saved.clone()).unwrap_or_default()
        }
        fn save(&self, phones: &[Phone]) -> std::io::Result<()> {
            if let Ok(mut saved) = self.saved.lock() {
                *saved = phones.to_vec();
            }
            Ok(())
        }
    }

    /// Bytes counting up from where it left off: every fill differs.
    #[derive(Default)]
    pub struct Counting(AtomicU8);

    impl Random for Counting {
        fn fill(&self, bytes: &mut [u8]) -> bool {
            for byte in bytes {
                *byte = self.0.fetch_add(1, Ordering::Relaxed);
            }
            true
        }
    }

    /// A clock that stands still until moved.
    #[derive(Clone, Default)]
    pub struct Still(pub Arc<AtomicU64>);

    impl Clock for Still {
        fn now_ms(&self) -> u64 {
            self.0.load(Ordering::Relaxed)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fakes::{Counting, MemoryStore, Still};
    use super::*;
    use crate::domain::throttle::LIMIT;

    fn access() -> (Access, MemoryStore, Still) {
        let (store, clock) = (MemoryStore::default(), Still::default());
        (Access::new(Box::new(store.clone()), Box::new(Counting::default()), Box::new(clock.clone())), store, clock)
    }

    #[test]
    fn pairing_trades_the_offer_for_a_token_kept_only_as_a_hash() {
        let (access, store, _) = access();
        let shown = access.offer().unwrap();
        assert_eq!(shown.seconds_left, 300);
        let token = access.pair(&Offer::Secret(shown.secret.clone()), "iPhone Safari").unwrap();
        assert_eq!(token.len(), 52);
        let saved = store.saved.lock().unwrap().clone();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].hash, TokenHash::of(&token));
        assert_eq!(saved[0].name, "iPhone · Safari");
        assert_eq!(access.phone(&token), Ok(saved[0].id));
        assert_eq!(access.shown(), None);
        assert_eq!(access.pair(&Offer::Secret(shown.secret), "x"), Err(PairRefused::Over));
    }

    #[test]
    fn a_removed_phone_is_refused_at_once() {
        let (access, _, _) = access();
        let shown = access.offer().unwrap();
        let token = access.pair(&Offer::Code(shown.code), "").unwrap();
        let id = access.phone(&token).unwrap();
        access.remove(id);
        assert_eq!(access.phone(&token), Err(Denied::Unknown));
        assert!(access.phones().is_empty());
    }

    #[test]
    fn guessing_is_throttled() {
        let (access, _, clock) = access();
        let shown = access.offer().unwrap();
        for _ in 0..LIMIT {
            assert_eq!(access.phone("guess"), Err(Denied::Unknown));
        }
        assert_eq!(access.phone("guess"), Err(Denied::Throttled));
        assert_eq!(access.pair(&Offer::Code(shown.code.clone()), ""), Err(PairRefused::Throttled));
        clock.0.store(60_000, std::sync::atomic::Ordering::Relaxed);
        assert!(access.pair(&Offer::Code(shown.code), "").is_ok());
    }

    #[test]
    fn wrong_tokens_never_lock_out_a_paired_phone() {
        let (access, _, _) = access();
        let token = access.pair(&Offer::Code(access.offer().unwrap().code), "").unwrap();
        for _ in 0..2 * LIMIT {
            assert!(access.phone("guess").is_err());
        }
        assert_eq!(access.phone("guess"), Err(Denied::Throttled));
        assert!(access.phone(&token).is_ok());
    }

    #[test]
    fn failed_store_save_leaves_phones_and_generation_unchanged() {
        struct FailingStore;
        impl PhoneStore for FailingStore {
            fn load(&self) -> Vec<Phone> {
                Vec::new()
            }
            fn save(&self, _phones: &[Phone]) -> std::io::Result<()> {
                Err(std::io::Error::other("disk full"))
            }
        }
        let access = Access::new(Box::new(FailingStore), Box::new(Counting::default()), Box::new(Still::default()));
        let shown = access.offer().unwrap();
        let gen_before = access.generation();
        assert_eq!(access.pair(&Offer::Code(shown.code), "iPhone Safari"), Err(PairRefused::Broken));
        assert!(access.phones().is_empty());
        assert_eq!(access.generation(), gen_before);
    }
}
