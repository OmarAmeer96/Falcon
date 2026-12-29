//! Notices when Falcon keeps failing at the start, so that the next start can leave out whatever
//! might be the cause (running downloads, the browser).

use std::path::{Path, PathBuf};

/// This many starts in a row that never got going make the next one a safe start.
pub const TOO_MANY: u32 = 2;

fn file(dir: &Path) -> PathBuf {
    dir.join("starting")
}

/// Call first thing. True when the last starts crashed or hung: start with everything paused.
pub fn begin(dir: &Path) -> bool {
    let failed = std::fs::read_to_string(file(dir)).ok().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
    // if this can't be written, Falcon just doesn't notice
    let _ = std::fs::write(file(dir), failed.saturating_add(1).to_string());
    failed >= TOO_MANY
}

/// Call once Falcon has run well for a while, and when it's closed properly.
pub fn went_well(dir: &Path) {
    let _ = std::fs::remove_file(file(dir));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_failed_starts_make_a_safe_one() {
        let d = tempfile::tempdir().unwrap();
        assert!(!begin(d.path()));
        went_well(d.path());
        assert!(!begin(d.path())); // crashes
        assert!(!begin(d.path())); // crashes again
        assert!(begin(d.path()));
        assert!(begin(d.path()), "until one goes well");
        went_well(d.path());
        assert!(!begin(d.path()));
        std::fs::write(file(d.path()), "what?").unwrap();
        assert!(!begin(d.path()));
        assert!(!begin(&d.path().join("missing")));
    }
}
