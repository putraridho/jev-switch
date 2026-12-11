//! Flashboard's phone answers: a phone paired once by QR code answers the agents waiting on
//! the person (allow once, deny with a note, answer a question) from a small page Flashboard
//! serves on Tailscale or the local network. Nothing goes through a server in between.
//!
//! Layers follow `docs/architecture/DDD.md`: `domain` is pure (pairing codes, paired phones,
//! the page's view of the waiting agents, what an answer may be), `application` holds the
//! ports and the access rules over them, `infrastructure` the HTTP server, the token file, the
//! OS random source and the address lookup, `interface` the Settings › Phone ports.
//!
//! The phone answers only what waits now, through the agents monitor's own control: it can't
//! start, steer or stop an agent, read files or always-allow a command.

pub mod application;
pub mod domain;
pub mod infrastructure;
pub mod interface;
