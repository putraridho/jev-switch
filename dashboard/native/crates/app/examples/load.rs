//! The frame probe under load: Chat over a long session whose newest reply streams in while
//! frames are drawn, so the cost of each streamed word on the UI thread shows as frame time.
//!
//! `cargo run --release -p flashboard-native --example load -- [turns] [frames] [WxH]`: a
//! session of `turns` answered turns (the design's long review, rich reply and short answer,
//! repeated) plus one streaming reply that grows by a few words every 16 ms on its own
//! thread, as the chat service's feed does. Prints the probe's report: CPU per frame (render
//! to end of paint) and the gap between frames (everything the UI thread did in between).
//! 200 turns, 300 frames at 1440x900 by default. Needs a display (`Xvfb`).

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use flashboard_agents::interface::screen::Start;
use flashboard_chat::application::ports::{Changed, ConversationFeed};
use flashboard_chat::domain::transcript::{ReplyState, Transcript, Turn, TurnId};
use flashboard_chat::infrastructure::fixture::{transcript, ChatScenario, DesignChat};
use flashboard_native::nav::Page;
use flashboard_native::services::Services;
use flashboard_native::window::{self, Opening, DESIGN_SIZE};
use flashboard_usage::infrastructure::fixture::Scenario;
use tokio::sync::watch;
use waffle::Mode;

const USAGE: &str = "usage: load [turns] [frames] [WxH]";

/// How often the streaming reply grows: the chat service's drain folds a burst into one
/// update a frame.
const TICK: Duration = Duration::from_millis(16);

/// What each tick appends to the streaming reply, in turn: words, a new paragraph, a list.
const CHUNKS: [&str; 6] = [
    "The router keeps the plan's cooldown ",
    "and checks `usage.rs` before it picks ",
    "a worker for the next turn. ",
    "\n\n",
    "- **Planner** reads the brief\n- the worker lands the change\n\n",
    "See _crates/routing/src/domain/pick.rs_ for the rule. ",
];

/// A feed whose transcript a producer thread swaps in, as the live adapter's drain does.
struct Streaming {
    seen: RefCell<watch::Receiver<Arc<Transcript>>>,
}

impl ConversationFeed for Streaming {
    fn transcript(&self) -> Arc<Transcript> {
        Arc::clone(&self.seen.borrow_mut().borrow_and_update())
    }

    fn changed(&self) -> Changed {
        let mut next = self.seen.borrow().clone();
        Box::pin(async move { next.changed().await.is_ok() })
    }
}

/// `count` answered turns from the design's samples, numbered 1 up, then the streaming review.
fn session(count: usize) -> (Transcript, Vec<Turn>) {
    let samples: Vec<Turn> = [ChatScenario::Long, ChatScenario::Rich, ChatScenario::Conversation, ChatScenario::Turns]
        .into_iter()
        .flat_map(|scenario| transcript(scenario).turns().to_vec())
        .filter(|turn| !turn.is_live())
        .collect();
    let streaming = transcript(ChatScenario::Streaming);
    let mut turns: Vec<Turn> = (0..count).map(|n| Turn { id: TurnId(n as u64 + 1), ..samples[n % samples.len()].clone() }).collect();
    let live = streaming.turns().iter().find(|turn| turn.is_live()).cloned().expect("the streaming sample has a live turn");
    turns.push(Turn { id: TurnId(count as u64 + 1), ..live });
    (Transcript::with_turns(streaming.head().clone(), turns.clone()), turns)
}

/// Grows the newest reply every [`TICK`] until the receiver goes.
fn stream(publish: watch::Sender<Arc<Transcript>>, mut turns: Vec<Turn>, head: Transcript) {
    let head = head.head().clone();
    for n in 0usize.. {
        std::thread::sleep(TICK);
        if let Some(reply) = turns.last_mut().and_then(|turn| turn.reply.as_mut()) {
            reply.body.push_str(CHUNKS[n % CHUNKS.len()]);
            if let ReplyState::Streaming { elapsed, .. } = &mut reply.state {
                *elapsed += TICK;
            }
        }
        if publish.send(Arc::new(Transcript::with_turns(head.clone(), turns.clone()))).is_err() {
            return;
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let count: usize = args.next().map_or(Some(200), |n| n.parse().ok()).unwrap_or_else(|| fail());
    let frames: usize = args.next().map_or(Some(300), |n| n.parse().ok()).unwrap_or_else(|| fail());
    let size = args
        .next()
        .map(|size| size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or_else(|| fail()))
        .unwrap_or(DESIGN_SIZE);
    let (first, turns) = session(count);
    let (publish, seen) = watch::channel(Arc::new(first.clone()));
    let mut services = Services::sample(Scenario::Normal);
    let chat = DesignChat::new(ChatScenario::Streaming).with_transcript(first.clone());
    services.chat = chat.ports();
    services.chat.feed = Box::new(Streaming { seen: RefCell::new(seen) });
    std::thread::spawn(move || stream(publish, turns, first));
    let opening = Opening { page: Page::Chat, agents: Start::Chat, provider: None, settings: None, detail: None, size };
    gpui_platform::application().with_assets(waffle::icon::Assets).run(move |cx| {
        if let Err(error) = window::open(cx, services, Some(Mode::Light), opening) {
            eprintln!("load: {error:#}");
            cx.quit();
            return;
        }
        flashboard_native::bench::run(cx, frames);
    });
}

fn fail() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}
