//! A path that a file names, looked at before the disk is. On Windows only asking whether `\\host\share\x` is there
//! signs this person in at that host. A file that somebody sent must not be able to choose the host, so a name goes
//! through [`near`] before the first call that touches the disk, also before `exists` and `canonicalize`.
//!
//! A link is a name that a file system wrote, so it gets the same look: [`through_links`] reads the text of each link on the
//! way before it follows it.
//!
//! What is written as a drive, a network path, a device or an address is refused on every system, so that a project behaves
//! alike everywhere and the tests on Linux hold it. Only a colon inside a name is different: on Windows it means a stream
//! or a drive and is refused, and on other systems it is a letter, as in "run 14:03.csv".

use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf};

/// The most links that are followed on the way to one file.
const MOST_LINKS: usize = 40;

/// `name`, as a file wrote it, from the folder `base`. None when it is a network path, a device path, or a path on
/// another drive than `base` (a drive letter can stand for a network folder). Nothing here touches the disk, and nothing
/// here says that the path stays inside `base`: who needs that asks it after.
pub fn near(base: &Path, name: &str) -> Option<PathBuf> {
    let n = name.trim().replace('\\', "/");
    // "//host/share", "\\?\UNC\host", "\\.\pipe" and "\??\UNC\host".
    if n.starts_with("//") || n.starts_with("/?") {
        return None;
    }
    let fine = if cfg!(windows) {
        match n.find(':') {
            None => true,
            // "C:/x" on the drive that is being read from anyway. "C:x" is from wherever that drive stands, so it is refused.
            Some(1) => n[2..].starts_with('/') && !n[2..].contains(':') && drive(base).is_some_and(|d| n.starts_with(|c: char| c.eq_ignore_ascii_case(&d))),
            // Another kind of address, or a second stream of a file.
            Some(_) => false,
        }
    } else {
        // A drive or an address. Any other colon is a letter of a name.
        let b = n.as_bytes();
        !(b.first().is_some_and(u8::is_ascii_alphabetic) && b.get(1) == Some(&b':')) && !n.contains("://")
    };
    fine.then(|| base.join(name))
}

/// [`near`] for a place that opens the file next and says itself when that fails. A name that is refused gives a path that no
/// system opens: it has a zero byte, which is an error before the disk or the network is asked.
pub fn beside(base: &Path, name: &str) -> PathBuf {
    near(base, name).unwrap_or_else(|| base.join("\0"))
}

/// Where `path` leads when each link on the way is followed: a path without a link in it. None when the text of a link is one
/// that [`near`] refuses. That is found before the target of the link is asked for, so a link in a project that somebody sent
/// cannot sign this person in at a computer that it chooses. On Windows a project can itself be on a network share, and then a
/// link to a place in the project is followed. An error when something on the way is not there.
///
/// `root` is the real folder of the project. `path` itself is not judged: a name out of a file goes through [`near`] first.
/// Nothing here says that the answer is inside `root`: who needs that asks it after, with the real path of the answer.
pub fn through_links(root: &Path, path: &Path) -> io::Result<Option<PathBuf>> {
    let (mut at, mut todo) = start(root, path)?;
    let mut links = 0;
    while let Some(name) = todo.pop() {
        if name == ".." {
            at.pop();
            continue;
        }
        let next = at.join(&name);
        if !std::fs::symlink_metadata(&next)?.file_type().is_symlink() {
            at = next;
            continue;
        }
        links += 1;
        if links > MOST_LINKS {
            return Err(io::Error::other(format!("more than {MOST_LINKS} links on the way")));
        }
        let to = crate::place::plain(&std::fs::read_link(&next)?);
        let text = unmarked(&to);
        // The project is on this share already, so its host is not a new one.
        let same_share = cfg!(windows) && to.is_absolute() && !text.contains(':') && crate::place::below(root, &to).is_some();
        if near(&at, &text).is_none() && !same_share {
            return Ok(None);
        }
        if to.has_root() {
            let (from, first) = start(root, &at.join(&to))?;
            at = from;
            todo.extend(first);
        } else {
            todo.extend(names(&to));
        }
    }
    Ok(Some(at))
}

/// A folder without a link in it, and the names from there to `path`, the last one first. A path below `root` begins at
/// `root`, so the folders above it are not asked: on a share they can be ones that this person may not read.
fn start(root: &Path, path: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
    let whole = std::path::absolute(path)?;
    if let Ok(rest) = whole.strip_prefix(root) {
        return Ok((root.to_path_buf(), names(rest)));
    }
    let top: PathBuf = whole.components().take_while(|c| matches!(c, Component::Prefix(_) | Component::RootDir)).collect();
    Ok((top, names(&whole)))
}

/// The names of a path, the last one first.
fn names(path: &Path) -> Vec<OsString> {
    path.components().rev().filter(|c| matches!(c, Component::Normal(_) | Component::ParentDir)).map(|c| c.as_os_str().to_os_string()).collect()
}

/// The text of a link as [`near`] reads it. Windows keeps the target of some links as `\\?\C:\x`, which is a plain path on a drive.
fn unmarked(target: &Path) -> String {
    let t = target.to_string_lossy().into_owned();
    let on_a_drive = |rest: &&str| rest.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && rest[1..].starts_with(r":\");
    let short = t.strip_prefix(r"\\?\").filter(on_a_drive).map(str::to_string);
    short.unwrap_or(t)
}

/// The letter of the drive that a folder is on. None on systems without them, and for a folder on the network.
fn drive(base: &Path) -> Option<char> {
    let whole = std::path::absolute(base).unwrap_or_else(|_| base.to_path_buf());
    let s = whole.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s);
    let mut c = s.chars();
    let letter = c.next().filter(char::is_ascii_alphabetic)?;
    (c.next() == Some(':')).then_some(letter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_leads_to_another_computer_is_refused_before_the_disk_is_asked() {
        let base = Path::new("project");
        for name in [
            r"\\host\share\x", "//host/share/x", r"\/host/x", r"/\host\x", r"\\?\UNC\host\share", r"\\.\pipe\x", r"\??\UNC\host\share", "/??/UNC/host", " //host/x", "file://host/x", "smb://host/x", "Z:/x", r"Z:\x", "z:x", " C:x", r"\\host\share\a:b", "//host/share/a:b", r"\\?\C:\x", r"\??\C:\x", r"\\.\C:",
        ] {
            assert_eq!(near(base, name), None, "{name}");
        }
        for name in ["a.lib", "sub/a.lib", r"sub\a.lib", "../a.lib", "/usr/share/a.lib", "./a.lib", "", "é.lib"] {
            assert_eq!(near(base, name), Some(base.join(name)), "{name}");
        }
    }

    /// "run 14:03.csv" is a file on macOS and Linux. On Windows it is a stream or a drive, whatever is written before it.
    #[test]
    fn a_colon_is_refused_only_where_it_can_mean_a_different_place() {
        for name in ["run 14:03.csv", "captures/run 14:03.csv", "/work/run 14:03.csv", "10:30.kicad_sch", "a.lib:stream", r"sub\run 14:03.csv"] {
            assert_eq!(near(Path::new("project"), name), (!cfg!(windows)).then(|| Path::new("project").join(name)), "{name}");
        }
    }

    /// On Unix "//folder/file" is the plain file, so the answer shows whether the link was followed.
    #[test]
    #[cfg(unix)]
    fn a_link_to_a_different_computer_is_refused_before_it_is_followed() {
        use std::os::unix::fs::symlink;
        let d = std::env::temp_dir().join(format!("quarter-reach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("p/sub")).unwrap();
        std::fs::create_dir_all(d.join("out")).unwrap();
        let d = crate::place::real(&d).unwrap();
        let p = d.join("p");
        std::fs::write(p.join("sub/m.lib"), "x").unwrap();
        let whole = p.join("sub/m.lib").display().to_string();
        let link = |to: &str, name: &str| symlink(to, d.join(name)).unwrap();
        // Ordinary links of a project, and one that leads out: whether that is allowed is asked by who calls.
        link("sub/m.lib", "p/near.lib");
        link("../p/sub", "p/folder");
        link(&whole, "p/whole.lib");
        link("near.lib", "p/twice.lib");
        link("../out", "p/out");
        // The text of a network path, right away, behind a second link, and behind one outside of the project.
        link(&format!("/{whole}"), "p/net.lib");
        link("net.lib", "p/behind.lib");
        link(&format!("/{whole}"), "out/net.lib");
        link(r"\\host\share\m.lib", "p/host.lib");
        link("Z:/m.lib", "p/drive.lib");
        link("round", "p/round");
        link("gone.lib", "p/dead.lib");
        let ask = |name: &str| through_links(&p, &p.join(name));
        for name in ["sub/m.lib", "near.lib", "folder/m.lib", "folder/../near.lib", "whole.lib", "twice.lib", "./sub/../sub/m.lib"] {
            assert_eq!(ask(name).unwrap(), Some(p.join("sub/m.lib")), "{name}");
        }
        assert_eq!(ask("out").unwrap(), Some(d.join("out")));
        assert_eq!(through_links(&d.join("out"), Path::new(&whole)).unwrap(), Some(p.join("sub/m.lib")));
        for name in ["net.lib", "behind.lib", "out/net.lib", "host.lib", "drive.lib"] {
            assert_eq!(ask(name).unwrap(), None, "{name}");
        }
        for name in ["gone.lib", "dead.lib"] {
            assert_eq!(ask(name).unwrap_err().kind(), io::ErrorKind::NotFound, "{name}");
        }
        assert!(ask("round").is_err());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_target_of_a_link_on_windows_is_read_without_its_mark() {
        for (kept, read) in [(r"\\?\C:\x\a.", r"C:\x\a."), (r"\\?\UNC\host\share", r"\\?\UNC\host\share"), (r"\\?\Volume{1}\x", r"\\?\Volume{1}\x"), (r"..\a.lib", r"..\a.lib")] {
            assert_eq!(unmarked(Path::new(kept)), read);
        }
    }

    #[test]
    fn a_refused_name_gives_a_path_that_no_system_opens() {
        let base = std::env::temp_dir();
        for name in [r"\\host\share\x", "//host/share/x", "smb://host/x"] {
            let p = beside(&base, name);
            assert!(p.starts_with(&base) && !p.exists() && !p.is_file(), "{name}");
            assert_eq!(std::fs::read(&p).unwrap_err().kind(), std::io::ErrorKind::InvalidInput, "{name}");
        }
        assert_eq!(beside(&base, "sub/a.csv"), base.join("sub/a.csv"));
    }

    #[test]
    #[cfg(windows)]
    fn a_whole_path_on_the_same_drive_is_taken() {
        let base = Path::new(r"C:\work\p");
        assert_eq!(near(base, "c:/work/main/.git/worktrees/p"), Some(PathBuf::from("c:/work/main/.git/worktrees/p")));
        assert_eq!(near(Path::new(r"\\?\C:\work"), r"C:\x"), Some(PathBuf::from(r"C:\x")));
        for name in [r"D:\x", "C:x", r"C:\x:y"] {
            assert_eq!(near(base, name), None, "{name}");
        }
        assert_eq!(near(Path::new(r"\\server\share"), r"C:\x"), None);
    }
}
