//! Keeping the approval mode between sessions.

use std::path::Path;

use crate::domain::mode::{self, Mode};
use jev_shared::application::host::Host;

/// Keep `mode` for the next session when it [`carries over`](mode::carries_over); `auto`
/// leaves the last kept mode as it is. Whole-file replace, so a crash never leaves half a word.
pub fn save(host: &dyn Host, state_dir: &Path, mode: Mode) -> std::io::Result<()> {
    if !mode::carries_over(mode) {
        return Ok(());
    }
    host.write_private(&mode::saved_path(state_dir), mode.name())
}
