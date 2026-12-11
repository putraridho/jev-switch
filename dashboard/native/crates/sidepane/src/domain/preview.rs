//! The page and who uses it: the dev server's state, the width the page is drawn at, the log
//! of what happened on it, and the rule that Claude and you use it one at a time.

/// The dev server behind the page, as the address bar marks it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Server {
    /// No server is known for this session.
    #[default]
    None,
    /// Started, not answering yet: ○.
    Starting,
    /// Running and answering: ●.
    Up,
    /// It stopped: ✗, and the last picture stays hatched.
    Down,
}

/// Who uses the page now.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Actor {
    /// Claude, through the preview tool.
    #[default]
    Claude,
    /// You, after taking over.
    You,
}

/// The width the page is drawn at.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Width {
    /// The pane's width (scaled down, never up).
    #[default]
    Fit,
    /// A desktop window, 1280 × 800.
    Desktop,
    /// A phone, 390 × 844, with touch events.
    Phone,
}

impl Width {
    /// The three, in the order the switch shows them.
    pub const ALL: [Width; 3] = [Width::Fit, Width::Desktop, Width::Phone];

    /// The page's size in CSS pixels, or `None` to follow the pane.
    pub fn size(self) -> Option<(u32, u32)> {
        match self {
            Self::Fit => None,
            Self::Desktop => Some((1280, 800)),
            Self::Phone => Some((390, 844)),
        }
    }

    /// Where it sits in [`Width::ALL`].
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|w| *w == self).unwrap_or(0)
    }
}

/// What an action on the page did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verb {
    /// Opened an address.
    Open,
    /// Clicked something.
    Click,
    /// Typed into something.
    Type,
    /// Scrolled.
    Scroll,
    /// Took a screenshot.
    Shot,
    /// Read the console or the page's text.
    Read,
}

/// Where an action stands.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    /// Done.
    Done,
    /// Being done now (one at a time).
    Now,
    /// Planned, not started.
    Planned,
}

/// One row of "What happened": a tool call from Claude, or one of yours.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    /// Its step number, from 1.
    pub step: usize,
    /// What it did.
    pub verb: Verb,
    /// What it did it to: an address, an element in words, a file name, an error.
    pub what: String,
    /// A short fact after it (how long it took, the picture's size, where an error is).
    pub meta: Option<String>,
    /// Who did it.
    pub by: Actor,
    /// Where it stands.
    pub stage: Stage,
    /// It failed (a console error, a click that found nothing).
    pub failed: bool,
    /// A screenshot's picture, by the index the page port gave it.
    pub shot: Option<usize>,
}

/// The console's counts, as the log's heading says them.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Console {
    /// Errors logged since the page opened.
    pub errors: usize,
    /// Requests the page made.
    pub requests: usize,
}

/// Why the page refused an action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refused {
    /// You have the page; Claude waits until you hand it back.
    YouHaveIt,
}

/// The page of one session and what happened on it. The root: who may act is decided here.
#[derive(Clone, Debug, Default)]
pub struct Preview {
    /// The address the page shows.
    pub url: String,
    /// The dev server's state.
    pub server: Server,
    /// The dev command, when one is known ("pnpm dev").
    pub command: Option<String>,
    /// The width the page is drawn at.
    pub width: Width,
    driver: Actor,
    log: Vec<Action>,
    /// The console's counts.
    pub console: Console,
    /// Where Claude last clicked, as fractions of the page (shown as a numbered ring a moment).
    pub click: Option<(f32, f32, usize)>,
}

impl Preview {
    /// A page at `url`, Claude driving, nothing logged.
    pub fn at(url: &str) -> Self {
        Self { url: url.to_owned(), ..Self::default() }
    }

    /// Who uses the page now.
    pub fn driver(&self) -> Actor {
        self.driver
    }

    /// Every action, oldest first.
    pub fn log(&self) -> &[Action] {
        &self.log
    }

    /// The action being done now.
    pub fn current(&self) -> Option<&Action> {
        self.log.iter().find(|a| a.stage == Stage::Now)
    }

    /// The step number the next action gets.
    fn next_step(&self) -> usize {
        self.log.iter().filter(|a| a.stage != Stage::Planned).count() + 1
    }

    /// Records an action by whoever drives. Claude's are refused while you have the page; yours
    /// are always taken. The action is now the current one and the one before it is done; it
    /// takes the place of the first planned row, so the steps keep their numbers.
    pub fn record(&mut self, by: Actor, verb: Verb, what: &str, meta: Option<&str>) -> Result<usize, Refused> {
        if by == Actor::Claude && self.driver == Actor::You {
            return Err(Refused::YouHaveIt);
        }
        for action in &mut self.log {
            if action.stage == Stage::Now {
                action.stage = Stage::Done;
            }
        }
        let step = self.next_step();
        let action = Action { step, verb, what: what.to_owned(), meta: meta.map(str::to_owned), by, stage: Stage::Now, failed: false, shot: None };
        match self.log.iter().position(|a| a.stage == Stage::Planned) {
            Some(at) if by == Actor::Claude => {
                self.log[at] = action;
            }
            Some(at) => {
                self.log.insert(at, action);
                self.renumber();
            }
            None => self.log.push(action),
        }
        Ok(step)
    }

    /// Adds what Claude plans to do next, greyed until it happens.
    pub fn plan(&mut self, verb: Verb, what: &str) {
        let step = self.log.len() + 1;
        self.log.push(Action { step, verb, what: what.to_owned(), meta: None, by: Actor::Claude, stage: Stage::Planned, failed: false, shot: None });
    }

    fn renumber(&mut self) {
        for (i, action) in self.log.iter_mut().enumerate() {
            action.step = i + 1;
        }
    }

    /// The current action failed (`meta` says where).
    pub fn fail_current(&mut self, meta: Option<&str>) {
        if let Some(action) = self.log.iter_mut().find(|a| a.stage == Stage::Now) {
            action.failed = true;
            if let Some(meta) = meta {
                action.meta = Some(meta.to_owned());
            }
        }
    }

    /// Gives the current action its screenshot.
    pub fn attach_shot(&mut self, picture: usize, size: Option<&str>) {
        if let Some(action) = self.log.iter_mut().find(|a| a.stage == Stage::Now) {
            action.shot = Some(picture);
            if let Some(size) = size {
                action.meta = Some(size.to_owned());
            }
        }
    }

    /// You click the page: you have it, Claude waits, and its planned steps stay planned.
    /// Returns whether that changed anything.
    pub fn take_over(&mut self) -> bool {
        let changed = self.driver != Actor::You;
        self.driver = Actor::You;
        self.click = None;
        changed
    }

    /// Hand back: Claude carries on from its next step.
    pub fn hand_back(&mut self) -> bool {
        let changed = self.driver != Actor::Claude;
        self.driver = Actor::Claude;
        changed
    }

    /// Claude finished checking: every action is done and nothing is planned.
    pub fn finish(&mut self) {
        self.log.retain(|a| a.stage != Stage::Planned);
        for action in &mut self.log {
            action.stage = Stage::Done;
        }
        self.click = None;
    }

    /// How many steps the check has, done and planned (the driver strip's "step 4 of 6").
    pub fn steps(&self) -> usize {
        self.log.len()
    }

    /// The number of screenshots taken.
    pub fn shots(&self) -> usize {
        self.log.iter().filter(|a| a.verb == Verb::Shot && a.stage != Stage::Planned).count()
    }

    /// The number of clicks made.
    pub fn clicks(&self) -> usize {
        self.log.iter().filter(|a| a.verb == Verb::Click && a.stage != Stage::Planned).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn checking() -> Preview {
        let mut page = Preview::at("http://localhost:5173/settings");
        page.record(Actor::Claude, Verb::Open, "localhost:5173/settings", Some("0.4 s")).unwrap();
        page.plan(Verb::Click, "“Dark” in Theme");
        page.plan(Verb::Shot, "appearance-dark.png");
        page
    }

    #[test]
    fn claudes_actions_fill_the_planned_rows_in_order() {
        let mut page = checking();
        assert_eq!(page.record(Actor::Claude, Verb::Click, "“Dark” in Theme", None), Ok(2));
        assert_eq!(page.current().map(|a| a.verb), Some(Verb::Click));
        assert_eq!(page.log()[0].stage, Stage::Done);
        assert_eq!(page.log()[2].stage, Stage::Planned);
        assert_eq!(page.steps(), 3);
        assert_eq!(page.clicks(), 1);
    }

    #[test]
    fn while_you_have_the_page_claude_waits_and_yours_are_marked() {
        let mut page = checking();
        assert!(page.take_over());
        assert!(!page.take_over());
        assert_eq!(page.record(Actor::Claude, Verb::Click, "x", None), Err(Refused::YouHaveIt));
        assert_eq!(page.record(Actor::You, Verb::Click, "“Text size” slider", None), Ok(2));
        assert_eq!(page.log()[1].by, Actor::You);
        // Claude's plan moves down a step and keeps its order.
        assert_eq!(page.log()[2].what, "“Dark” in Theme");
        assert_eq!(page.log()[2].step, 3);
        assert!(page.hand_back());
        assert_eq!(page.record(Actor::Claude, Verb::Click, "“Dark” in Theme", None), Ok(3));
    }

    #[test]
    fn finishing_drops_the_plan_and_counts_what_was_done() {
        let mut page = checking();
        page.record(Actor::Claude, Verb::Shot, "a.png", None).unwrap();
        page.attach_shot(0, Some("1280 × 800"));
        page.fail_current(None);
        page.finish();
        assert_eq!(page.steps(), 2);
        assert_eq!(page.shots(), 1);
        assert!(page.current().is_none());
        assert_eq!(page.log()[1].meta.as_deref(), Some("1280 × 800"));
        assert!(page.log()[1].failed);
    }

    #[test]
    fn widths_say_their_size() {
        assert_eq!(Width::Fit.size(), None);
        assert_eq!(Width::Phone.size(), Some((390, 844)));
        assert_eq!(Width::Desktop.index(), 1);
    }
}
