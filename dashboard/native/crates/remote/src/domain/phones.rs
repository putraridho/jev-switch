//! The paired phones: each one a name from its browser and its token's hash. The registry is
//! the one place that decides which phone a token belongs to.

use super::secret::TokenHash;

/// Identifies a paired phone for as long as it stays paired; ids are not reused.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct PhoneId(pub u64);

/// A paired phone.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Phone {
    /// Its identity.
    pub id: PhoneId,
    /// What its browser says it is ("Pixel 9 · Chrome").
    pub name: String,
    /// Its token's hash.
    pub hash: TokenHash,
    /// When it was paired, in ms since the epoch.
    pub paired_ms: u64,
    /// When it last answered an agent.
    pub answered_ms: Option<u64>,
}

/// Every paired phone.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Phones {
    list: Vec<Phone>,
}

impl Phones {
    /// The phones as stored.
    pub fn new(list: Vec<Phone>) -> Self {
        Self { list }
    }

    /// Every phone, oldest pairing first.
    pub fn list(&self) -> &[Phone] {
        &self.list
    }

    /// Pairs a phone named `name` with the token hashed `hash`, at `now_ms`.
    pub fn add(&mut self, name: String, hash: TokenHash, now_ms: u64) -> PhoneId {
        let id = PhoneId(self.list.iter().map(|phone| phone.id.0).max().map_or(1, |last| last + 1));
        self.list.push(Phone { id, name, hash, paired_ms: now_ms, answered_ms: None });
        id
    }

    /// Unpairs `id`; false when it was not paired.
    pub fn remove(&mut self, id: PhoneId) -> bool {
        let before = self.list.len();
        self.list.retain(|phone| phone.id != id);
        self.list.len() != before
    }

    /// The phone whose token hashes to `hash`. Every phone is compared, in constant time, so
    /// the time taken says nothing about which one matched.
    pub fn find(&self, hash: &TokenHash) -> Option<PhoneId> {
        self.list.iter().fold(None, |found, phone| if phone.hash.matches(hash) { Some(phone.id) } else { found })
    }

    /// Notes that `id` answered at `now_ms`.
    pub fn answered(&mut self, id: PhoneId, now_ms: u64) {
        if let Some(phone) = self.list.iter_mut().find(|phone| phone.id == id) {
            phone.answered_ms = Some(now_ms);
        }
    }
}

/// The longest name kept for a phone.
const NAME_MAX: usize = 40;

/// A phone's name from its browser's user agent: the device, then the browser
/// ("Pixel 9 · Chrome", "iPhone · Safari"); "Phone" when it says nothing useful.
pub fn phone_name(user_agent: &str) -> String {
    let device = if user_agent.contains("iPhone") {
        Some("iPhone".to_owned())
    } else if user_agent.contains("iPad") {
        Some("iPad".to_owned())
    } else if let Some(rest) = user_agent.split("Android").nth(1) {
        let model = rest.split(';').nth(1).map(|m| m.split(')').next().unwrap_or(m).split(" Build").next().unwrap_or(m).trim()).filter(|m| !m.is_empty() && *m != "K");
        Some(model.map_or_else(|| "Android".to_owned(), str::to_owned))
    } else {
        None
    };
    let browser = [("EdgA", "Edge"), ("EdgiOS", "Edge"), ("FxiOS", "Firefox"), ("Firefox", "Firefox"), ("CriOS", "Chrome"), ("SamsungBrowser", "Samsung Internet"), ("Chrome", "Chrome"), ("Safari", "Safari")]
        .into_iter()
        .find(|(mark, _)| user_agent.contains(mark))
        .map(|(_, name)| name);
    let name = match (device, browser) {
        (Some(device), Some(browser)) => format!("{device} · {browser}"),
        (Some(device), None) => device,
        (None, Some(browser)) => format!("Phone · {browser}"),
        (None, None) => "Phone".to_owned(),
    };
    let clean: String = name.chars().filter(|c| !c.is_control()).collect();
    clean.chars().take(NAME_MAX).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_finds_its_phone_until_it_is_removed() {
        let mut phones = Phones::default();
        let a = phones.add("A".into(), TokenHash::of("a"), 1);
        let b = phones.add("B".into(), TokenHash::of("b"), 2);
        assert_eq!((a, b), (PhoneId(1), PhoneId(2)));
        assert_eq!(phones.find(&TokenHash::of("b")), Some(b));
        assert_eq!(phones.find(&TokenHash::of("c")), None);
        assert!(phones.remove(b) && !phones.remove(b));
        assert_eq!(phones.find(&TokenHash::of("b")), None);
        phones.answered(a, 9);
        assert_eq!(phones.list()[0].answered_ms, Some(9));
        assert_eq!(phones.add("C".into(), TokenHash::of("c"), 3), PhoneId(2));
    }

    #[test]
    fn a_name_says_the_device_and_the_browser() {
        let pixel = "Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36";
        assert_eq!(phone_name(pixel), "Pixel 9 · Chrome");
        let reduced = "Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36";
        assert_eq!(phone_name(reduced), "Android · Chrome");
        let iphone = "Mozilla/5.0 (iPhone; CPU iPhone OS 18_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Mobile/15E148 Safari/604.1";
        assert_eq!(phone_name(iphone), "iPhone · Safari");
        assert_eq!(phone_name(""), "Phone");
        assert_eq!(phone_name("curl/8"), "Phone");
    }
}
