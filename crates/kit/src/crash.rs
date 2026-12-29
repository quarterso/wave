//! When an app stops by a mistake of its own: what happened goes into a file on this computer, and the next start
//! says so. Nothing is sent anywhere.

use std::path::{Path, PathBuf};

/// Writes the next crash into `dir/crash.txt`. Call it first thing.
pub fn watch(dir: PathBuf, app: &'static str, version: &'static str) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or_default();
        let trace = std::backtrace::Backtrace::force_capture();
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("crash.txt"), format!("{app} {version} on {} {}\nseconds since 1970: {at}\n{info}\n\n{trace}\n", std::env::consts::OS, std::env::consts::ARCH));
        before(info);
    }));
}

/// The report of the last run, if it ended in a crash. It is told once: the file gets another name.
pub fn last(dir: &Path) -> Option<PathBuf> {
    let (now, kept) = (dir.join("crash.txt"), dir.join("last-crash.txt"));
    if !now.is_file() {
        return None;
    }
    let _ = std::fs::remove_file(&kept);
    std::fs::rename(&now, &kept).ok()?;
    Some(kept)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_told_once() {
        let d = std::env::temp_dir().join(format!("quarter-crash-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(last(&d), None);
        std::fs::write(d.join("crash.txt"), "x").unwrap();
        assert_eq!(last(&d), Some(d.join("last-crash.txt")));
        assert_eq!(last(&d), None);
        std::fs::remove_dir_all(d).unwrap();
    }
}
