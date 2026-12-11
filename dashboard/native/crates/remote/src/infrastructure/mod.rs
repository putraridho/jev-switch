//! The adapters: the HTTP server and its page, the token file, the OS random source and
//! clock, the addresses to listen on, the QR code, and the channel to the agents monitor.

pub mod address;
pub mod desk;
pub mod qr;
pub mod server;
pub mod store;
pub mod system;
mod wire;
