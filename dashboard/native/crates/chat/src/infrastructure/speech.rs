//! Speech engines: none (this build has no engine, so the mic is not drawn), and a scripted
//! one for the design's frames and the tests, which "hears" the design's sentence a few words
//! at a time and behaves as the real engine's contract says.

use std::cell::Cell;
use std::rc::Rc;

use crate::application::dictation::{Fetch, Listening, Speech};
use crate::domain::dictation::{Availability, Heard};

/// No speech engine: dictation is off and the mic is not drawn.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSpeech;

impl Speech for NoSpeech {
    fn availability(&self) -> Availability {
        Availability::Off
    }

    fn fetch(&self) -> Fetch {
        Box::pin(async { Err(String::from("This build has no speech engine.")) })
    }

    fn start(&self) -> Result<Box<dyn Listening>, String> {
        Err(String::from("This build has no speech engine."))
    }
}

/// The design's sentence, as the scripted engine hears it.
pub const SENTENCE: [&str; 15] = ["Now", "add", "the", "same", "toggle", "to", "the", "tray", "menu,", "and", "keep", "System", "as", "the", "default"];

/// A scripted engine: available as `availability` says (a fetch makes it ready); each take
/// hears one more word of [`SENTENCE`] per call, the last two still a tail.
#[derive(Clone, Debug)]
pub struct ScriptedSpeech {
    availability: Rc<Cell<Availability>>,
}

impl ScriptedSpeech {
    /// An engine in `availability`.
    pub fn new(availability: Availability) -> Self {
        Self { availability: Rc::new(Cell::new(availability)) }
    }
}

impl Speech for ScriptedSpeech {
    fn availability(&self) -> Availability {
        self.availability.get()
    }

    fn fetch(&self) -> Fetch {
        self.availability.set(Availability::Ready);
        Box::pin(async { Ok(()) })
    }

    fn start(&self) -> Result<Box<dyn Listening>, String> {
        match self.availability.get() {
            Availability::Ready => Ok(Box::new(ScriptedTake::default())),
            Availability::Blocked(blocked) => Err(blocked.title().to_owned()),
            Availability::NeedsModel(_) => Err(String::from("The speech model isn't here yet.")),
            Availability::Off => Err(String::from("This build has no speech engine.")),
        }
    }
}

/// One scripted take.
#[derive(Debug, Default)]
struct ScriptedTake {
    words: usize,
    stopped: bool,
    over: bool,
}

impl Listening for ScriptedTake {
    fn heard(&mut self) -> Vec<Heard> {
        if self.over {
            return Vec::new();
        }
        if self.stopped {
            self.over = true;
            return vec![Heard::Done];
        }
        self.words = (self.words + 1).min(SENTENCE.len());
        let settled = self.words.saturating_sub(2);
        vec![
            Heard::Level(if self.words.is_multiple_of(3) { 40 } else { 70 }),
            Heard::Words { settled: SENTENCE[..settled].join(" "), tail: SENTENCE[settled..self.words].join(" ") },
        ]
    }

    fn stop(&mut self) {
        self.stopped = true;
    }

    fn cancel(&mut self) {
        self.over = true;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::domain::dictation::{Blocked, Take};

    #[test]
    fn a_scripted_take_hears_words_then_settles_on_stop() {
        let speech = ScriptedSpeech::new(Availability::Ready);
        let mut listening = speech.start().unwrap();
        let mut take = Take::new();
        for _ in 0..4 {
            for heard in listening.heard() {
                take.hear(heard);
            }
        }
        assert_eq!((take.settled.as_str(), take.tail.as_str()), ("Now add", "the same"));
        listening.stop();
        let over = listening.heard().into_iter().any(|heard| take.hear(heard));
        assert!(over);
        assert_eq!(take.words(), "Now add the same");
        assert!(listening.heard().is_empty(), "nothing after the end");
    }

    #[test]
    fn a_blocked_or_missing_engine_refuses_to_start() {
        assert!(ScriptedSpeech::new(Availability::Blocked(Blocked::NoMicrophone)).start().is_err());
        assert!(NoSpeech.start().is_err());
        assert_eq!(NoSpeech.availability(), Availability::Off);
    }

    #[test]
    fn fetching_the_model_makes_it_ready() {
        let speech = ScriptedSpeech::new(Availability::NeedsModel(148));
        assert!(speech.start().is_err());
        drop(speech.fetch());
        assert!(speech.start().is_ok());
    }
}
