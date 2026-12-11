//! The states the design's frames open Chat in (a menu open, files hovering over the window,
//! a card waiting), for the samples: [`open`] reads the [`Preview`] the ports carry and puts
//! the composer and the sessions list in it. What it opens answers to the same keys and
//! clicks as when you open it yourself; the live gateway never sets a preview.

use std::time::Instant;

use gpui::{Context, Entity, Window};

use super::approval::{samples, ApprovalCard};
use super::composer::Composer;
use super::sessions::SessionsPanel;
use crate::application::ports::{Preview, SendError};
use crate::infrastructure::attachments::{sample_tray, sample_tray_refused, sample_tray_wide};

/// The draft the attachment frames show.
const ATTACH_DRAFT: &str = "Make dark mode match this screenshot. Tokens and the old spec are attached.";

/// The draft the "Attachment errors" frames show.
const REFUSED_DRAFT: &str = "Here's the recording and the build. Why does the toggle flicker?";

/// The next message the "Queued" frame has typed while a turn runs.
const QUEUED_DRAFT: &str = "Use the same toggle in the tray window";

/// The Hebrew draft of the "Right-to-left text" frame.
const RTL_DRAFT: &str = "תוסיף את אותו מתג גם לחלון המגש, בבקשה.";

/// The message the "Send error" frames have back in the box.
const SEND_ERROR_DRAFT: &str = "Now add the same toggle to the tray window.";

/// The search the "Session search" frame has typed.
const SEARCH: &str = "dark";

/// What a preview leaves for the screen to show: the overlays and a card the transcript
/// does not hold.
#[derive(Debug, Default)]
pub struct Opened {
    /// The sessions drawer is open.
    pub sessions: bool,
    /// The session search is open (a sheet at compact, else the drawer).
    pub search: bool,
    /// The usage sheet is open.
    pub usage: bool,
    /// The working-folder picker is open.
    pub folder: bool,
    /// A card waiting for approval.
    pub approval: Option<ApprovalCard>,
    /// The message that could not be sent, whose alert shows over the box.
    pub send_error: Option<SendError>,
}

/// Puts `composer` and `sessions` in `preview`'s state and says what else is open.
pub fn open<V: 'static>(
    preview: Preview,
    composer: &Entity<Composer>,
    sessions: &Entity<SessionsPanel>,
    window: &mut Window,
    cx: &mut Context<V>,
) -> Opened {
    let mut opened = Opened::default();
    match preview {
        Preview::Worktree(_) | Preview::Media(_) | Preview::Live | Preview::Approval | Preview::AttachDropping | Preview::AttachSent | Preview::Question | Preview::NoScene | Preview::Pickers | Preview::Loading => {}
        Preview::SendError => {
            composer.update(cx, |c, cx| c.set_draft(SEND_ERROR_DRAFT, window, cx));
            opened.send_error = Some(SendError::AttachmentMoved);
        }
        Preview::AttachRefused => composer.update(cx, |c, cx| {
            c.load_tray(sample_tray_refused(), cx);
            c.set_draft(REFUSED_DRAFT, window, cx);
        }),
        // The outline's frames are opened by the screen, which owns the outline.
        Preview::Turns | Preview::TurnsOpen | Preview::TurnsHover | Preview::TurnsSheet => {}
        Preview::AttachMenu => composer.update(cx, |c, cx| c.toggle_menu(cx)),
        Preview::AttachTray => composer.update(cx, |c, cx| {
            c.load_tray(sample_tray_wide(), cx);
            c.set_draft(ATTACH_DRAFT, window, cx);
        }),
        Preview::AttachTrayFour => composer.update(cx, |c, cx| {
            c.load_tray(sample_tray(), cx);
            c.set_draft(ATTACH_DRAFT, window, cx);
        }),
        Preview::ApprovalEdit => opened.approval = Some(samples::edit(Instant::now())),
        Preview::ApprovalLong => opened.approval = Some(samples::long_command(Instant::now())),
        Preview::SessionsDrawer => opened.sessions = true,
        Preview::SessionSearch => {
            opened.search = true;
            sessions.update(cx, |panel, cx| panel.search(SEARCH, window, cx));
        }
        Preview::FolderPicker => opened.folder = true,
        Preview::UsageSheet => opened.usage = true,
        Preview::Queued => composer.update(cx, |c, cx| c.set_draft(QUEUED_DRAFT, window, cx)),
        Preview::Rtl => composer.update(cx, |c, cx| c.set_draft(RTL_DRAFT, window, cx)),
    }
    opened
}
