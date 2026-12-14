//! `turnout` desktop binary entry point.

use turnout_app::application::parse_cli_args;
use turnout_app::infrastructure::run_text_check_and_exit;
use turnout_app::interface::launch;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let opts = match parse_cli_args(&args) {
        Ok(o) => o,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(2);
        }
    };
    if opts.check_text {
        run_text_check_and_exit();
    }
    launch(opts);
}
