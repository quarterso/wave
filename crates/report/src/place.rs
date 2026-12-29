//! Where a file is, in the words of a person and of other programs.
//!
//! Asked for the real path, Windows answers with `\\?\C:\work\a.csv`. That is right for Windows itself, but other programs
//! refuse it, and nobody types it. And it writes `flights\a.csv` where a file that is kept, or handed to a colleague with
//! a Mac, has to say `flights/a.csv`. On other systems nothing here changes anything.

use std::io;
use std::path::{Component, Path, PathBuf, Prefix};

/// The real path of what is there, with all links followed, as other programs take it.
pub fn real(p: impl AsRef<Path>) -> io::Result<PathBuf> {
    p.as_ref().canonicalize().map(plain)
}

/// `C:\work` for `\\?\C:\work`, and `\\host\share` for `\\?\UNC\host\share`. A path that means something else without its
/// beginning stays as it is.
pub fn plain(p: impl Into<PathBuf>) -> PathBuf {
    let p = p.into();
    if !cfg!(windows) {
        return p;
    }
    p.to_str().and_then(short).map(PathBuf::from).unwrap_or(p)
}

/// The path of a file from its folder, as [`shown`]. The whole path when it is not in that folder.
pub fn within(p: &Path, folder: &Path) -> String {
    // The folder itself has no path from itself.
    shown(rest(p, folder).filter(|r| !r.as_os_str().is_empty()).unwrap_or(p))
}

/// Whether a path is this folder or lies in it. To ask with paths from [`real`], and not with `starts_with`: [`plain`]
/// leaves a long path as it is, so `\\?\C:\work\...` can lie in `C:\work`, and what holds a file inside a folder must see that.
pub fn lies_in(p: &Path, folder: &Path) -> bool {
    rest(p, folder).is_some()
}

/// What `strip_prefix` gives, with the two ways to write a drive or a share taken for one.
fn rest<'a>(p: &'a Path, folder: &Path) -> Option<&'a Path> {
    let same = |a: Component, b: Component| match (a, b) {
        (Component::Prefix(a), Component::Prefix(b)) => drive(a.kind()) == drive(b.kind()),
        _ => a == b,
    };
    let (mut at, mut of) = (p.components(), folder.components());
    loop {
        let here = at.clone();
        match (at.next(), of.next()) {
            (_, None) => return Some(here.as_path()),
            (Some(a), Some(b)) if same(a, b) => {}
            _ => return None,
        }
    }
}

fn drive(p: Prefix<'_>) -> Prefix<'_> {
    match p {
        Prefix::VerbatimDisk(letter) => Prefix::Disk(letter),
        Prefix::VerbatimUNC(host, share) => Prefix::UNC(host, share),
        p => p,
    }
}

/// A path as it is typed behind a command, for the shell of this system. None when Windows has no safe way: cmd.exe takes
/// only double quotes, and inside of those PowerShell runs what stands in `$(...)`, which can be the name of a folder.
pub fn typed(p: &Path) -> Option<String> {
    let name = p.display().to_string();
    if cfg!(windows) { typed_on_windows(&name) } else { Some(format!("'{}'", name.replace('\'', "'\\''"))) }
}

fn typed_on_windows(name: &str) -> Option<String> {
    // PowerShell takes the curly quotes for straight ones, and cmd.exe puts a value where %NAME% stands.
    if name.contains(['$', '`', '%', '"', '\u{201c}', '\u{201d}', '\u{201e}']) {
        return None;
    }
    // A \ before the last quote would make it a part of the name, as in "D:\".
    let end = if name.ends_with('\\') { "\\" } else { "" };
    Some(format!("\"{name}{end}\""))
}

/// A path to read, to keep in a file and to compare. One that does not begin at a drive has "/" on every system.
pub fn shown(p: &Path) -> String {
    let name = p.to_string_lossy();
    // Elsewhere a file name may have a backslash in it.
    if cfg!(windows) && p.is_relative() { name.replace('\\', "/") } else { name.into_owned() }
}

fn short(p: &str) -> Option<String> {
    let rest = p.strip_prefix(r"\\?\")?;
    let (plain, names) = match rest.strip_prefix(r"UNC\") {
        Some(share) => (format!(r"\\{share}"), share),
        None => {
            let b = rest.as_bytes();
            if b.len() < 3 || !b[0].is_ascii_alphabetic() || b[1] != b':' || b[2] != b'\\' {
                return None;
            }
            (rest.to_string(), &rest[3..])
        }
    };
    // 260 with the zero at its end is what a program takes that was not made for more.
    let fits = plain.encode_utf16().count() < 260;
    (fits && names.split('\\').all(|n| !means_another(n))).then_some(plain)
}

/// Names that Windows reads as another one, or as a device, when they do not stand behind `\\?\`.
fn means_another(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |d: &str| stem.strip_prefix(d).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| matches!(c, '0'..='9' | '¹' | '²' | '³')));
    name.ends_with(['.', ' ']) || name.contains('/') || ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_as_other_programs_take_it() {
        assert_eq!(short(r"\\?\C:\work\größe 1\a.csv").as_deref(), Some(r"C:\work\größe 1\a.csv"));
        assert_eq!(short(r"\\?\C:\").as_deref(), Some(r"C:\"));
        assert_eq!(short(r"\\?\UNC\host\share\a.csv").as_deref(), Some(r"\\host\share\a.csv"));
        // What is plain already, and what has no plain form.
        for p in [r"C:\work", "/work/a.csv", "a.csv", "", r"\\host\share", r"\\?\C:", r"\\?\GLOBALROOT\Device\x", r"\\?\Volume{1}\a"] {
            assert_eq!(short(p), None, "{p}");
        }
    }

    #[test]
    fn a_path_that_would_mean_something_else_stays() {
        for p in [r"\\?\C:\work\a.", r"\\?\C:\work \a", r"\\?\C:\nul", r"\\?\C:\work\com1.txt", r"\\?\C:\Aux.h\a", r"\\?\UNC\host\share\lpt9"] {
            assert_eq!(short(p), None, "{p}");
        }
        assert!(short(r"\\?\C:\work\common\console.c\com12").is_some());
        assert_eq!(short(&format!(r"\\?\C:\{}", "n".repeat(257))), None, "too long for it");
        assert!(short(&format!(r"\\?\C:\{}", "n".repeat(256))).is_some());
    }

    #[test]
    fn a_file_is_named_from_its_folder_with_one_kind_of_slash() {
        let folder = Path::new("work").join("day");
        assert_eq!(within(&folder.join("flights").join("a.ulg"), &folder), "flights/a.ulg");
        assert_eq!(within(&folder.join("a.ulg"), &folder), "a.ulg");
        // Outside of it, and the folder itself, with the whole path.
        assert_eq!(within(Path::new("other"), &folder), "other");
        assert_eq!(within(&folder, &folder), "work/day");
        assert_eq!(shown(Path::new("flights/a.ulg")), "flights/a.ulg");
        #[cfg(windows)]
        assert_eq!((shown(Path::new(r"..\flights\a.ulg")), shown(Path::new(r"C:\a.ulg"))), ("../flights/a.ulg".into(), r"C:\a.ulg".into()));
        #[cfg(not(windows))]
        assert_eq!(within(&folder.join(r"a\b.ulg"), &folder), r"a\b.ulg");
    }

    #[test]
    fn a_path_lies_in_its_folder_however_it_is_written() {
        let folder = Path::new("work").join("day");
        assert!(lies_in(&folder.join("a.ulg"), &folder) && lies_in(&folder, &folder));
        assert!(!lies_in(&Path::new("work").join("day2").join("a.ulg"), &folder) && !lies_in(Path::new("work"), &folder));
        #[cfg(windows)]
        {
            // The long one keeps its beginning, and the folder that it lies in does not.
            for (p, f) in [(r"\\?\C:\work\a\b", r"C:\work"), (r"C:\work\a\b", r"\\?\C:\work"), (r"\\?\UNC\host\share\a\b", r"\\host\share")] {
                assert!(lies_in(Path::new(p), Path::new(f)), "{p} in {f}");
            }
            assert_eq!(within(Path::new(r"\\?\C:\work\a\b"), Path::new(r"C:\work")), "a/b");
            for (p, f) in [(r"\\?\D:\work\a", r"C:\work"), (r"\\?\C:\works\a", r"C:\work"), (r"\\?\UNC\host\other\a", r"\\host\share")] {
                assert!(!lies_in(Path::new(p), Path::new(f)), "{p} not in {f}");
            }
        }
    }

    #[test]
    fn a_folder_is_typed_so_that_no_shell_runs_its_name() {
        assert_eq!(typed_on_windows(r"C:\my work\it's").as_deref(), Some(r#""C:\my work\it's""#));
        assert_eq!(typed_on_windows(r"D:\").as_deref(), Some(r#""D:\\""#));
        for p in [r"C:\$(calc)", r"C:\a`b", r"C:\%PATH%", "C:\\a\u{201d}; calc"] {
            assert_eq!(typed_on_windows(p), None, "{p}");
        }
        #[cfg(not(windows))]
        assert_eq!(typed(Path::new("/my work/it's")).as_deref(), Some(r"'/my work/it'\''s'"));
    }

    #[test]
    fn the_real_path_can_be_opened_and_is_plain() {
        let d = std::env::temp_dir().join(format!("quarter-place-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.txt"), "1").unwrap();
        let at = real(d.join("a.txt")).unwrap();
        assert_eq!(std::fs::read_to_string(&at).unwrap(), "1");
        assert!(at.is_absolute() && !at.to_string_lossy().starts_with(r"\\?\"), "{}", at.display());
        assert!(at.starts_with(real(&d).unwrap()));
        assert!(real(d.join("not there")).is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
