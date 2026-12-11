//! The preview's real browser: a Chrome, Chromium or Edge already on this machine, started
//! headless with its own throwaway profile and driven over the DevTools protocol. Nothing is
//! bundled: without one installed, the pane says so.

mod launch;
mod page;
mod wire;
mod ws;

use std::sync::Arc;

use crate::application::ports::{Browser, Page, PageError, Wake};

pub use launch::find;

/// The installed browser the preview draws pages with, looked for each time a page opens (so
/// one installed while Flashboard runs is found when the pane opens again).
#[derive(Clone, Copy, Debug, Default)]
pub struct ChromeBrowser;

impl Browser for ChromeBrowser {
    fn open(&self, url: &str, wake: Wake) -> Result<Arc<dyn Page>, PageError> {
        let program = find().ok_or(PageError::NoBrowser)?;
        let started = launch::start(&program).map_err(|why| PageError::Failed(why.to_string()))?;
        let page = page::ChromePage::attach(started, wake).map_err(|why| PageError::Failed(why.to_string()))?;
        page.go(url);
        Ok(Arc::new(page))
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::domain::preview::{Server, Width};

    /// A page with a button that logs an error and changes the title colour, and whose address
    /// becomes `/ready` once it has loaded, served on a free port. Each connection gets its own thread: Chromium opens spare connections it may never
    /// send a request on, and a server that waited on one of those would never answer the real
    /// request queued behind it.
    fn serve() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().map_while(Result::ok) {
                std::thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    if !matches!(stream.read(&mut buf), Ok(n) if n > 0) {
                        return;
                    }
                    let body = "<html><body style='margin:0;background:#fff' onload=\"history.replaceState({},'','/ready')\"><button id=b style='width:100%;height:400px' \
                                onclick=\"document.body.style.background='#000';console.error('clicked');history.pushState({},'','/after')\">go</button>\
                                <input id=i autofocus></body></html>";
                    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
                });
            }
        });
        port
    }

    fn until(page: &dyn Page, what: &str, ok: impl Fn(&dyn Page) -> bool) {
        let start = Instant::now();
        while !ok(page) {
            assert!(
                start.elapsed() < Duration::from_secs(20),
                "timed out waiting for {what} (at {}, console {:?}, last frame {:?})",
                page.url(),
                page.console(),
                page.frame().map(|f| (f.width, f.height, f.sequence))
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Drives a real installed browser end to end. Without one on this machine there is nothing
    /// to drive, and the test says so.
    #[test]
    fn a_real_browser_draws_clicks_and_reports() {
        if find().is_none() {
            eprintln!("no Chromium-family browser here; set FLASHBOARD_BROWSER to run this");
            return;
        }
        let port = serve();
        let page = ChromeBrowser.open(&format!("http://127.0.0.1:{port}/"), Arc::new(|| {})).expect("the browser starts");
        page.resize(Width::Fit, (600, 500));
        // The address changes when the page has loaded (its onload): a navigation is reported
        // before the document is parsed, and a click on a page not drawn yet hits nothing.
        until(page.as_ref(), "the page", |p| p.server() == Server::Up && p.url().ends_with("/ready"));
        until(page.as_ref(), "a frame at the new size", |p| p.frame().is_some_and(|f| f.width == 600 && f.height == 500));
        let first = page.frame().unwrap().sequence;

        page.click(0.5, 0.3);
        until(page.as_ref(), "the click's error", |p| p.console().errors == 1);
        until(page.as_ref(), "the pushed address", |p| p.url().ends_with("/after"));
        until(page.as_ref(), "a new frame", |p| p.frame().is_some_and(|f| f.sequence > first));
        assert!(page.console().requests >= 1);

        page.back();
        until(page.as_ref(), "going back", |p| !p.url().ends_with("/after"));

        // A port nothing listens on: the server is down.
        let closed = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        page.go(&format!("http://127.0.0.1:{closed}/"));
        until(page.as_ref(), "the server down", |p| p.server() == Server::Down);
        page.close();
    }
}
