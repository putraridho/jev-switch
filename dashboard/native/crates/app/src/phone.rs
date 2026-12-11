//! Phone answers in the running app: the server follows the switch and the network setting,
//! the agents monitor's view is published to it, and each answer from a phone is settled on
//! the UI thread through the monitor's own control, as a click in Flashboard would be.

use std::rc::Rc;

use flashboard_agents::interface::screen::AgentsScreen;
use gpui::{App, Entity};
use remote::domain::answer::{resolve, Outcome};
use remote::domain::view::PhoneView;
use remote::infrastructure::desk::{Asked, DeskFeed};
use remote::interface::phones::PhoneAnswers;

use crate::tray::TrayPorts;

/// Phone answers and the monitor's end of its channel.
pub struct Phone {
    /// The server and the paired phones.
    pub answers: PhoneAnswers,
    /// Where the monitor publishes its view and takes answers.
    pub feed: DeskFeed,
}

/// Settles one answer from a phone against what waits now.
fn settle(screen: &mut AgentsScreen, asked: &Asked, cx: &mut gpui::Context<AgentsScreen>) -> Outcome {
    let view = PhoneView::of(&screen.monitor.rail());
    match resolve(&view, &asked.answer) {
        Ok((id, reply)) => screen.reply(id, &reply, cx).map_or(Outcome::AnsweredElsewhere, Outcome::of),
        Err(outcome) => outcome,
    }
}

/// Runs phone answers for as long as the app runs.
pub fn follow(cx: &mut App, phone: Phone, agents: &Entity<AgentsScreen>, ports: Rc<TrayPorts>) {
    let Phone { answers, feed } = phone;
    let DeskFeed { views, answers: mut asked } = feed;
    let settings = Rc::clone(&ports);
    cx.spawn(async move |_| loop {
        let now = settings.feed.settings();
        let changed = settings.feed.changed();
        answers.follow(now.phone_answers, now.phone_network);
        if !changed.await {
            return;
        }
    })
    .detach();
    let publish = move |agents: &Entity<AgentsScreen>, cx: &mut App| {
        if ports.feed.settings().phone_answers {
            views.publish(PhoneView::of(&agents.read(cx).monitor.rail()));
        }
    };
    publish(agents, cx);
    cx.observe(agents, move |agents, cx| publish(&agents, cx)).detach();
    let agents = agents.clone();
    cx.spawn(async move |cx| {
        while let Some(one) = asked.recv().await {
            let outcome = cx.update(|cx| agents.update(cx, |screen, cx| settle(screen, &one, cx)));
            let _ = one.reply.send(outcome);
        }
    })
    .detach();
}
