//! `jev-acp`: jev as an Agent Client Protocol agent on stdin and stdout.

#[tokio::main]
async fn main() {
    std::process::exit(jev_router::acp::interface::server::run().await);
}
