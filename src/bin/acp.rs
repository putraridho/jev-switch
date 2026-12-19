//! `kael-acp`: Kael as an Agent Client Protocol agent on stdin and stdout.

#[tokio::main]
async fn main() {
    jev_router::shared::infrastructure::env_file::apply_kael_names();
    std::process::exit(jev_router::acp::interface::server::run().await);
}
