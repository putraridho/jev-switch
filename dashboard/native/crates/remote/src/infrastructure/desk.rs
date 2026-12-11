//! The agents monitor reached across threads: the app publishes the view from its UI thread
//! into a watch channel, and answers travel back to it over a queue, each with a slot for its
//! outcome. The server never touches the monitor itself.

use tokio::sync::{mpsc, oneshot, watch};

use crate::application::ports::{Desk, Later};
use crate::domain::answer::{Outcome, PhoneAnswer};
use crate::domain::view::PhoneView;

/// An answer waiting for the UI thread, and where its outcome goes.
pub struct Asked {
    /// The answer.
    pub answer: PhoneAnswer,
    /// Its outcome.
    pub reply: oneshot::Sender<Outcome>,
}

/// The UI thread's end: publish views, take answers.
pub struct DeskFeed {
    /// Where views go.
    pub views: Views,
    /// The answers to settle, in order.
    pub answers: mpsc::UnboundedReceiver<Asked>,
}

/// Where the UI thread publishes the view.
pub struct Views(watch::Sender<(u64, PhoneView)>);

impl Views {
    /// Publishes `view`. Waiting phones are woken (and the number moves) only when something
    /// besides the clocks changed; a page reads the fresh clocks at its next look.
    pub fn publish(&self, view: PhoneView) {
        self.0.send_if_modified(|(generation, old)| {
            let moved = old.moved(&view);
            *old = view;
            if moved {
                *generation += 1;
            }
            moved
        });
    }
}

impl DeskFeed {
    /// Publishes `view`; see [`Views::publish`].
    pub fn publish(&self, view: PhoneView) {
        self.views.publish(view);
    }
}

/// The server's end.
#[derive(Clone)]
pub struct ChannelDesk {
    view: watch::Receiver<(u64, PhoneView)>,
    answers: mpsc::UnboundedSender<Asked>,
}

/// A connected pair of ends.
pub fn channel() -> (ChannelDesk, DeskFeed) {
    let (view_tx, view_rx) = watch::channel((0, PhoneView::default()));
    let (answer_tx, answer_rx) = mpsc::unbounded_channel();
    (ChannelDesk { view: view_rx, answers: answer_tx }, DeskFeed { views: Views(view_tx), answers: answer_rx })
}

impl Desk for ChannelDesk {
    fn look(&self) -> (u64, PhoneView) {
        self.view.borrow().clone()
    }

    fn changed(&self, seen: u64) -> Later<()> {
        let mut view = self.view.clone();
        Box::pin(async move {
            while view.borrow_and_update().0 <= seen {
                if view.changed().await.is_err() {
                    std::future::pending::<()>().await;
                }
            }
        })
    }

    fn answer(&self, answer: PhoneAnswer) -> Later<Outcome> {
        let (reply, outcome) = oneshot::channel();
        let sent = self.answers.send(Asked { answer, reply }).is_ok();
        Box::pin(async move {
            if !sent {
                return Outcome::TurnEnded;
            }
            outcome.await.unwrap_or(Outcome::TurnEnded)
        })
    }
}
