//! The real place of a file, written so that other programs can read it, and a place as a person reads it.
//!
//! On Windows `std::fs::canonicalize` gives `\\?\C:\work`. Git, GCC, cmd and most other programs refuse that form, a file that
//! holds it cannot be read by them, and Rust does not take it for the same place as `C:\work`. So every place that asks
//! where something really is asks [`real`]. On other systems it is `canonicalize` and nothing more.

use std::io;
use std::path::{Path, PathBuf};

/// Where a file or folder really is, with links resolved. An error when it is not there.
pub fn real(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    std::fs::canonicalize(path).map(|p| plain(&p))
}

/// `C:\work` for `\\?\C:\work`, and `\\server\share` for `\\?\UNC\server\share`. A path that means something else without the
/// mark stays as it is, and so does every path of another system.
pub fn plain(path: &Path) -> PathBuf {
    path.to_str().and_then(unmarked).map_or_else(|| path.to_path_buf(), PathBuf::from)
}

fn unmarked(path: &str) -> Option<String> {
    let rest = path.strip_prefix(r"\\?\")?;
    let (short, names) = match rest.as_bytes() {
        [letter, b':', b'\\', ..] if letter.is_ascii_alphabetic() => (rest.to_string(), &rest[3..]),
        _ => {
            let share = rest.strip_prefix(r"UNC\")?;
            (format!(r"\\{share}"), share)
        }
    };
    names.split('\\').filter(|n| !n.is_empty()).all(keeps_its_name).then_some(short)
}

/// Whether Windows takes this name as it is written. Without the mark it drops a dot or a space at the end, and `NUL` or
/// `com1.txt` is a device.
fn keeps_its_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end().to_ascii_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|d| stem.strip_prefix(d).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c))));
    !(name.ends_with(['.', ' ']) || name.contains('/') || numbered || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str()))
}

/// A path inside a project as a person and Git write it, `src/main.c`, on every system. A whole path, `C:\work\main.c`, stays
/// as its system writes it.
pub fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    if cfg!(windows) && path.is_relative() { text.replace('\\', "/") } else { text }
}

/// The path of `file` inside the folder `root`, as [`shown`] writes it: empty for the folder itself, and None when it is
/// outside. By the names alone, so that it also answers for a file that is gone. On Windows one place can be written in
/// many ways (`C:\p`, `c:/p`, `\\?\C:\p`), and all of them count.
pub fn below(root: &Path, file: &Path) -> Option<String> {
    if cfg!(windows) { windows_below(&root.to_string_lossy(), &file.to_string_lossy()) } else { file.strip_prefix(root).ok().map(shown) }
}

fn windows_below(root: &str, file: &str) -> Option<String> {
    let one = |p: &str| {
        let p = p.replace('/', "\\");
        match p.strip_prefix(r"\\?\UNC\") {
            Some(share) => format!(r"\\{share}"),
            None => p.strip_prefix(r"\\?\").unwrap_or(&p).to_string(),
        }
    };
    let (root, file) = (one(root), one(file));
    // `\\server\p` is not `\server\p`, which is on this drive.
    let start = |p: &str| p.len() - p.trim_start_matches('\\').len();
    if start(&root) != start(&file) {
        return None;
    }
    let names = |p: &str| p.split('\\').filter(|n| !n.is_empty() && *n != ".").map(String::from).collect::<Vec<String>>();
    let (root, file) = (names(&root), names(&file));
    let same = file.len() >= root.len() && root.iter().zip(&file).all(|(a, b)| a.to_lowercase() == b.to_lowercase());
    same.then(|| file[root.len()..].join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_of_windows_is_taken_off_where_the_path_stays_the_same() {
        for (marked, short) in [
            (r"\\?\C:\work\a b.c", r"C:\work\a b.c"),
            (r"\\?\c:\", r"c:\"),
            (r"\\?\UNC\server\share\x.c", r"\\server\share\x.c"),
            (r"\\?\C:\console\com10\nul_test.c", r"C:\console\com10\nul_test.c"),
        ] {
            assert_eq!(plain(Path::new(marked)), PathBuf::from(short), "{marked}");
        }
        // Without the mark these are another file, a device, or nothing.
        for stays in [
            r"\\?\C:\work\a.", r"\\?\C:\work\a \b.c", r"\\?\C:\work\nul", r"\\?\C:\work\Com1.txt", r"\\?\C:\work\aux .c", r"\\?\C:", r"\\?\Volume{1}\a", r"\\.\pipe\x", r"C:\work", r"\\server\share", "/home/a", "a.c", "",
        ] {
            assert_eq!(plain(Path::new(stays)), PathBuf::from(stays), "{stays}");
        }
    }

    #[test]
    fn the_real_place_is_the_same_place_and_no_program_refuses_it() {
        let d = std::env::temp_dir().join(format!("quarter-place-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("sub/a.c"), "x").unwrap();
        let a = real(d.join("sub/../sub/a.c")).unwrap();
        assert!(a.is_absolute() && !a.to_string_lossy().starts_with(r"\\?\"), "{}", a.display());
        assert_eq!(a.canonicalize().unwrap(), d.join("sub/a.c").canonicalize().unwrap());
        assert_eq!(below(&real(&d).unwrap(), &a).as_deref(), Some("sub/a.c"));
        assert!(real(d.join("gone")).is_err());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn one_place_of_windows_written_in_many_ways_is_one_place() {
        for (root, file, is) in [
            (r"C:\w\p", r"C:\w\p\src\a.c", Some("src/a.c")),
            (r"\\?\C:\w\p", r"C:\w\p\src\a.c", Some("src/a.c")),
            (r"C:\w\p", r"\\?\C:\w\p\src\a.c", Some("src/a.c")),
            (r"C:\w\p\", "c:/W/p/src/A.c", Some("src/A.c")),
            (r"C:\w\p", r"C:\w\p", Some("")),
            (r"\\?\UNC\server\share", r"\\server\share\a.c", Some("a.c")),
            (r"C:\w\p", r"C:\w\pq\a.c", None),
            (r"C:\w\p", r"D:\w\p\a.c", None),
            (r"C:\w\p", r"C:\w", None),
            (r"\\server\share", r"\server\share\a.c", None),
        ] {
            assert_eq!(windows_below(root, file).as_deref(), is, "{root} {file}");
        }
    }

    #[test]
    fn a_path_is_shown_as_git_writes_it() {
        assert_eq!(shown(&Path::new("src").join("a.c")), "src/a.c");
        let whole = std::env::temp_dir().join("a.c");
        assert_eq!(shown(&whole), whole.display().to_string());
        assert_eq!(below(Path::new("/w/p"), Path::new("/w/p/src/a.c")).as_deref(), Some("src/a.c"));
        assert_eq!(below(Path::new("/w/p"), Path::new("/w/pq/a.c")), None);
    }
}
