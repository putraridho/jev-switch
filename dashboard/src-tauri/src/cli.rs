//! The command line: `--hidden`, `--update`, and `--check-update`.

/// What the command line asks for.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct Args {
    /// Start without a window (the autostart entry passes `--hidden`).
    pub hidden: bool,
    /// Download and install the newest Flashboard release from the terminal, then exit.
    pub update: bool,
    /// Check whether a newer Flashboard release is available from the terminal, then exit.
    pub check_update: bool,
}

/// Parses `--hidden`, `--update` (or `update`), and `--check-update`; unknown arguments are ignored.
pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Args {
    let mut parsed = Args {
        hidden: false,
        update: false,
        check_update: false,
    };
    for arg in args {
        match arg.as_str() {
            "--hidden" => parsed.hidden = true,
            "--update" | "update" => parsed.update = true,
            "--check-update" => parsed.check_update = true,
            _ => {}
        }
    }
    parsed
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::disallowed_types,
    clippy::disallowed_macros
)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Args {
        parse(args.iter().map(|s| (*s).to_owned()))
    }

    #[test]
    fn hidden_anywhere_and_nothing_else_matters() {
        assert_eq!(
            parsed(&[]),
            Args {
                hidden: false,
                update: false,
                check_update: false
            }
        );
        assert_eq!(
            parsed(&["--hidden"]),
            Args {
                hidden: true,
                update: false,
                check_update: false
            }
        );
        assert_eq!(
            parsed(&["--verbose", "x", "--hidden", "y"]),
            Args {
                hidden: true,
                update: false,
                check_update: false
            }
        );
        assert_eq!(
            parsed(&["--Hidden", "-hidden", "hidden", "--hidden=1"]),
            Args {
                hidden: false,
                update: false,
                check_update: false
            }
        );
        assert!(parsed(&["--update"]).update);
        assert!(parsed(&["update"]).update);
        assert!(parsed(&["--check-update"]).check_update);
    }
}
