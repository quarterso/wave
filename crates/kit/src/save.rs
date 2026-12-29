//! Where a save dialog starts and what it writes, the same in every app: it starts next to the file that is open, else in
//! the folder used last, else at home. The ending of the type is always there, and no stray dot.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

fn home() -> PathBuf {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_default()
}

fn kept() -> Option<PathBuf> {
    crate::settings::quarter_dir().map(|d| d.join("last-folder.txt"))
}

/// Where a dialog starts: next to the open file when that is a folder of its own, else where the last file was used.
pub fn start_folder(next_to: Option<&Path>, last_used: Option<&Path>, home: PathBuf) -> PathBuf {
    next_to.filter(|d| d.is_dir() && *d != home).or(last_used.filter(|d| d.is_dir())).map_or(home, Path::to_path_buf)
}

/// The folder of the file that was opened or saved last, in this run or in an earlier one.
pub fn last_used() -> Option<PathBuf> {
    if let Some(p) = LAST.lock().ok().and_then(|l| l.clone()) {
        return Some(p);
    }
    std::fs::read_to_string(kept()?).ok().map(|t| PathBuf::from(t.trim())).filter(|p| p.is_dir())
}

/// Says that a file was opened or saved: the next dialog starts in its folder.
pub fn used(file: &Path) {
    let Some(dir) = file.parent().filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf) else { return };
    if let Some(k) = kept() {
        let _ = k.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(k, dir.to_string_lossy().as_bytes());
    }
    if let Ok(mut l) = LAST.lock() {
        *l = Some(dir);
    }
}

/// The path with the ending of its type. One that already has it, in any case, stays. A dot at the end is not an ending, and
/// a name with another ending, such as "low-pass.v2", gets this one after it.
///
/// The save dialog asked only about the name as it was typed. When the ending is added here and a file of that whole name
/// is already there, it is never written over unasked: the name gets a number, as "report 2.html", and the app says
/// where it saved (audit H8).
pub fn with_extension(path: PathBuf, ext: &str) -> PathBuf {
    let named = add_ending(&path, ext);
    unasked_free(&path, named)
}

fn add_ending(path: &Path, ext: &str) -> PathBuf {
    let name = path.file_name().map(|n| n.to_string_lossy().trim_end_matches('.').to_string()).unwrap_or_default();
    let bare = path.with_file_name(&name);
    if bare.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)) { bare } else { path.with_file_name(format!("{name}.{ext}")) }
}

/// `named` when the dialog asked about it, or when nothing is there; else the first free "name N.ext".
fn unasked_free(asked: &Path, named: PathBuf) -> PathBuf {
    if named == asked || !named.exists() {
        return named;
    }
    let stem = named.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = named.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..10_000).map(|n| named.with_file_name(format!("{stem} {n}{ext}"))).find(|p| !p.exists()).unwrap_or(named)
}

/// Like [`with_extension`] for a type that has more than one ending: one of `all` stays, else `ext` is added.
pub fn with_one_of(path: PathBuf, all: &[&str], ext: &str) -> PathBuf {
    let has = |p: &Path| p.extension().is_some_and(|e| all.iter().any(|a| e.eq_ignore_ascii_case(a)));
    let name = path.file_name().map(|n| n.to_string_lossy().trim_end_matches('.').to_string()).unwrap_or_default();
    let bare = path.with_file_name(&name);
    if has(&bare) { unasked_free(&path, bare) } else { with_extension(path, ext) }
}

/// Where the dialog for a new file starts: next to `next_to`, then in the folder used last, then at home.
pub fn dir(next_to: Option<&Path>) -> PathBuf {
    start_folder(next_to, last_used().as_deref(), home())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dialog_starts_by_the_file_then_by_the_last_one_then_at_home() {
        let (home, dir) = (PathBuf::from("/home/me"), std::env::temp_dir());
        assert_eq!(start_folder(Some(&dir), Some(Path::new("/nowhere-at-all")), home.clone()), dir);
        assert_eq!(start_folder(None, Some(&dir), home.clone()), dir);
        assert_eq!(start_folder(Some(&home), Some(&dir), home.clone()), dir, "home is no place of the file");
        assert_eq!(start_folder(None, None, home.clone()), home);
    }

    #[test]
    fn the_ending_of_the_type_is_always_there_and_no_dot_is_left_over() {
        assert_eq!(with_extension(PathBuf::from("/a/low-pass-2k"), "asc"), PathBuf::from("/a/low-pass-2k.asc"));
        assert_eq!(with_extension(PathBuf::from("/a/low-pass-2k."), "asc"), PathBuf::from("/a/low-pass-2k.asc"));
        assert_eq!(with_extension(PathBuf::from("/a/low-pass.ASC"), "asc"), PathBuf::from("/a/low-pass.ASC"));
        assert_eq!(with_extension(PathBuf::from("/a/low-pass.v2"), "asc"), PathBuf::from("/a/low-pass.v2.asc"));
        assert_eq!(with_one_of(PathBuf::from("/a/x.parquet"), &["csv", "parquet"], "csv"), PathBuf::from("/a/x.parquet"));
        assert_eq!(with_one_of(PathBuf::from("/a/x"), &["csv", "parquet"], "csv"), PathBuf::from("/a/x.csv"));
    }

    /// Audit H8: the dialog asked about "report", the kit added ".html", and an old report.html was written over unasked.
    #[test]
    fn an_added_ending_never_writes_over_a_file_the_dialog_did_not_ask_about() {
        let d = std::env::temp_dir().join(format!("quarter-save-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("report.html"), "old").unwrap();
        std::fs::write(d.join("table.csv"), "old").unwrap();
        let got = with_extension(d.join("report"), "html");
        assert_ne!(got, d.join("report.html"), "the old report would be written over");
        assert!(!got.exists() && got.extension().is_some_and(|e| e == "html"), "{}", got.display());
        assert_ne!(with_one_of(d.join("table"), &["csv", "parquet"], "csv"), d.join("table.csv"));
        // The whole name, typed with its ending, was asked about by the dialog: it stays, and the dialog's yes holds.
        assert_eq!(with_extension(d.join("report.html"), "html"), d.join("report.html"));
        let _ = std::fs::remove_dir_all(&d);
    }
}
