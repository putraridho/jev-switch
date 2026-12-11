//! The browser for a real run until the DevTools adapter lands: it says no browser is there, and
//! the pane says so in words instead of drawing a page.

use std::sync::Arc;

use crate::application::ports::{Browser, Page, PageError, Wake};

/// No browser to draw pages with.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoBrowser;

impl Browser for NoBrowser {
    fn open(&self, _: &str, _: Wake) -> Result<Arc<dyn Page>, PageError> {
        Err(PageError::NoBrowser)
    }
}
