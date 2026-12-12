//! The preview overlay's place on the Chat screen: what is waiting to open, the overlay while it
//! is open, the layer it draws in (above the window's header when the window draws lifted
//! layers, else over the screen), and what the transcript's pictures look like.

use std::collections::HashMap;
use std::rc::Rc;

use gpui::{prelude::*, AnyElement, Context, Entity, Subscription, Window};

use super::ChatScreen;
use crate::application::media::{self, Appearance, Opening, Services};
use crate::domain::media::{Item, Platform, Preview};
use crate::domain::transcript::TurnId;
use crate::infrastructure::media::system_services;
use crate::interface::conversation::ConversationModel;
use crate::interface::media_row::{Look, Looks, MediaCtx};
use crate::interface::preview::{PreviewEvent, PreviewOverlay};

/// The preview overlay of a Chat screen, and the media of its transcript.
#[derive(Default)]
pub(super) struct MediaSlot {
    overlay: Option<Entity<PreviewOverlay>>,
    pending: Option<(Opening, Services)>,
    _closing: Option<Subscription>,
    /// What each picture in the transcript looks like.
    looks: Looks,
    /// The ports, made when first needed (the samples bring their own).
    services: Option<Services>,
    /// The files each message carried.
    sent: HashMap<TurnId, Rc<[Item]>>,
}

impl MediaSlot {
    /// Opens `opening` on the next frame, reading through `services`.
    pub(super) fn open(&mut self, opening: Opening, services: Services) {
        self.pending = Some((opening, services));
    }

    /// Whether the media preview overlay is currently open.
    pub(super) fn is_open(&self) -> bool {
        self.overlay.is_some()
    }

    /// The samples' ports and what their first message carried.
    pub(super) fn sample(&mut self) {
        crate::infrastructure::media_sample::write();
        self.services = Some(crate::infrastructure::media_sample::services());
        self.sent.insert(TurnId(1), crate::infrastructure::media_sample::sent().into());
    }

    /// Puts each message's files on its turn.
    pub(super) fn attach(&self, model: &mut ConversationModel) {
        for turn in &mut model.turns {
            if let Some(sent) = self.sent.get(&turn.id) {
                turn.sent = Rc::clone(sent);
            }
        }
    }

    fn services(&mut self) -> Services {
        self.services.get_or_insert_with(system_services).clone()
    }
}

impl ChatScreen {
    /// What the transcript's pictures answer to: opening the preview, and how each looks.
    pub(super) fn media_ctx(&self, cx: &mut Context<Self>) -> MediaCtx {
        let this = cx.entity().downgrade();
        MediaCtx {
            looks: self.media.looks.clone(),
            on_open: Rc::new(move |items, index, _, cx| {
                let _ = this.update(cx, |screen, cx| screen.open_media(items, index, cx));
            }),
        }
    }

    /// Opens the preview on `items` at `index`.
    pub(super) fn open_media(&mut self, items: Vec<Item>, index: usize, cx: &mut Context<Self>) {
        let services = self.media.services();
        self.media.open(Opening { items, index, at: 0.0, platform: Platform::current() }, services);
        cx.notify();
    }

    /// Asks the disk what each picture and video of `model` looks like, once each, off the UI
    /// thread; the rows draw what is known and the screen redraws as answers arrive.
    pub(super) fn load_looks(&mut self, model: &ConversationModel, cx: &mut Context<Self>) {
        let mut wanted = Vec::new();
        for turn in &model.turns {
            wanted.extend(self.media.looks.wanted(&turn.sent));
            if let Some(reply) = &turn.reply {
                wanted.extend(self.media.looks.wanted(&reply.media));
            }
        }
        for item in wanted {
            let services = self.media.services();
            let looks = self.media.looks.clone();
            cx.spawn(async move |this, cx| {
                let path = item.path.clone();
                let found = cx.background_spawn(async move { media::appearance(&services, &item) }).await;
                let look = match found {
                    Appearance::Gone => Look::Gone,
                    Appearance::Ready { ratio, poster, seconds } => Look::Ready { ratio, poster: poster.map(|p| std::sync::Arc::new(gpui::Image::from_bytes(
                        match p.format {
                            media::PictureFormat::Png => gpui::ImageFormat::Png,
                            media::PictureFormat::Bmp => gpui::ImageFormat::Bmp,
                        },
                        p.bytes,
                    ))), seconds },
                };
                looks.set(path, look);
                let _ = this.update(cx, |_, cx| cx.notify());
            })
            .detach();
        }
    }

    /// The overlay to draw now, made from what is pending when there is something. `lifted`:
    /// the caller is the window's layer, not the screen's own tree.
    pub(super) fn media_layer(&mut self, lifted: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if let Some((opening, services)) = self.media.pending.take() {
            if let Some(preview) = Preview::open(opening.items, opening.index) {
                let mode = self.mode;
                let overlay = cx.new(|cx| {
                    let mut overlay = PreviewOverlay::new(preview, services, opening.platform, mode, self.lifted, window, cx);
                    overlay.start_at(opening.at);
                    overlay
                });
                self.media._closing = Some(cx.subscribe(&overlay, |screen: &mut Self, _, _: &PreviewEvent, cx| {
                    screen.media.overlay = None;
                    screen.media._closing = None;
                    cx.notify();
                }));
                self.media.overlay = Some(overlay);
            }
        }
        // The window draws the overlay above its header once it asks for lifted layers; the
        // screen draws it itself until then.
        let overlay = self.media.overlay.clone()?;
        (lifted == self.lifted).then(|| {
            overlay.update(cx, |overlay, _| overlay.set_lifted(self.lifted));
            overlay.into_any_element()
        })
    }
}
