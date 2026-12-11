//! The desktop side: the chats Flashboard runs itself, through the same chat service the
//! Tauri app drives (`jev_chat_io`), steered with the same calls its Chat tab makes.

use jev_chat_core::ipc::{ChatDecision, ChatEvent, ChatPermissionReply, ChatPin, ChatSessionState};
use jev_chat_io::service::ChatServiceHandle;
use tokio::sync::broadcast;

use crate::application::ports::Decision;

/// What the monitor needs from the desktop chat service. A trait so the steering logic can
/// be tested against a fake; [`ServiceChats`] is the real one.
pub trait DesktopChats: Send + Sync {
    /// The front chat's full state, with the chats behind it listed.
    fn state(&self) -> ChatSessionState;
    /// The service's live events; each one means its state may have changed.
    fn subscribe(&self) -> broadcast::Receiver<ChatEvent>;
    /// Brings chat `chat_id` to the front; false when it is not open.
    fn show(&self, chat_id: u32) -> bool;
    /// Settles the front chat's pending approval `request_id`; false when it no longer waits.
    fn settle(&self, request_id: &str, decision: Decision) -> bool;
    /// Stops the front chat's turn.
    fn cancel(&self);
    /// Sends `prompt` in the front chat (queued after a running turn).
    fn send(&self, prompt: String);
    /// Routes the front chat on Auto, then sends `prompt` again.
    fn send_on_auto(&self, prompt: String);
}

/// The chat service, with the runtime its async calls run on.
#[derive(Clone)]
pub struct ServiceChats {
    service: ChatServiceHandle,
    runtime: tokio::runtime::Handle,
}

impl ServiceChats {
    /// The monitor's view of `service`, running its async calls on `runtime`.
    pub fn new(service: ChatServiceHandle, runtime: tokio::runtime::Handle) -> Self {
        Self { service, runtime }
    }
}

/// The chat service's word for a decision.
fn chat_decision(decision: Decision) -> ChatDecision {
    match decision {
        Decision::AllowOnce => ChatDecision::Allow,
        Decision::AllowAlways => ChatDecision::AllowAlways,
        Decision::Deny => ChatDecision::Deny,
    }
}

impl DesktopChats for ServiceChats {
    fn state(&self) -> ChatSessionState {
        self.service.state()
    }

    fn subscribe(&self) -> broadcast::Receiver<ChatEvent> {
        self.service.subscribe()
    }

    fn show(&self, chat_id: u32) -> bool {
        self.service.show(chat_id).is_ok()
    }

    fn settle(&self, request_id: &str, decision: Decision) -> bool {
        let reply = ChatPermissionReply { request_id: request_id.to_owned(), decision: chat_decision(decision) };
        self.service.answer_permission(reply).is_ok()
    }

    fn cancel(&self) {
        let _ = self.service.cancel_turn();
    }

    fn send(&self, prompt: String) {
        let service = self.service.clone();
        self.runtime.spawn(async move {
            let _ = service.send_prompt(prompt, Vec::new()).await;
        });
    }

    fn send_on_auto(&self, prompt: String) {
        let service = self.service.clone();
        self.runtime.spawn(async move {
            if service.set_pin(ChatPin::Auto).await.is_ok() {
                let _ = service.send_prompt(prompt, Vec::new()).await;
            }
        });
    }
}
