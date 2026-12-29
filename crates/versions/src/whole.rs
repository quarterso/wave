//! Writes a file so that a full disk, a crash or a power cut leaves the old one or the new one, never half of one.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// Writes `bytes` to a file beside it and then swaps it in. A link stays a link, and the rights of the file stay.
/// A read-only file is refused. What is no plain file, such as `/dev/stdout`, is written as it is, and so is a file in a
/// folder that lets nothing be added: the only way there is, and the same as before.
pub fn whole(path: &Path, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    swap(path, bytes.as_ref(), |f, b| f.write_all(b).and_then(|()| f.sync_all()))
}

/// The same, but only while the file still holds `was`, or is still not there when that is nothing. It is looked at before
/// each try to replace it: who held it can have saved it. What stands in the file is never written anew in place. In a folder
/// that lets nothing be added, `bytes` has to begin with `was`, and only the rest is put behind it.
pub fn whole_over(path: &Path, was: Option<&[u8]>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    over(path, was, bytes.as_ref(), |f, b| f.write_all(b).and_then(|()| f.sync_all()))
}

fn over(path: &Path, was: Option<&[u8]>, bytes: &[u8], put: impl FnOnce(&mut File, &[u8]) -> io::Result<()>) -> io::Result<()> {
    let same = || -> io::Result<()> {
        let now = match fs::read(path) {
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            read => Some(read?),
        };
        if now.as_deref() == was { Ok(()) } else { Err(changed()) }
    };
    swap_if(path, bytes, put, &same, |real, denied| match was.and_then(|w| Some((w.len(), bytes.strip_prefix(w)?))) {
        Some((end, more)) => same().and_then(|()| add(real, end as u64, more)),
        None => Err(denied),
    })
}

fn changed() -> io::Error {
    io::Error::other("another program changed it after it was read, so nothing was added. Run it again")
}

/// Puts more behind the end of a file. When that fails, it is taken away again.
fn add(real: &Path, end: u64, more: &[u8]) -> io::Result<()> {
    let mut f = OpenOptions::new().write(true).open(real)?;
    if f.seek(SeekFrom::End(0))? != end {
        return Err(changed());
    }
    f.write_all(more).and_then(|()| f.sync_all()).inspect_err(|_| _ = f.set_len(end))
}

fn swap(path: &Path, bytes: &[u8], put: impl FnOnce(&mut File, &[u8]) -> io::Result<()>) -> io::Result<()> {
    swap_if(path, bytes, put, || Ok(()), |real, _| fs::write(real, bytes))
}

/// `same` is asked before each try whether the file may still be replaced. `in_place` is for a file that cannot be.
fn swap_if(
    path: &Path,
    bytes: &[u8],
    put: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    same: impl Fn() -> io::Result<()>,
    in_place: impl FnOnce(&Path, io::Error) -> io::Result<()>,
) -> io::Result<()> {
    let (real, is) = match there(path).or_else(|_| fs::symlink_metadata(path).map(|is| (path.to_path_buf(), is))) {
        // A link to a file that is not there yet: the file is made, and the link stays.
        Ok((_, is)) if is.is_symlink() => return same().and_then(|()| fs::write(path, bytes)),
        // Also a file whose real path Windows does not tell, as on some RAM disks: it is swapped like any other.
        Ok(found) => found,
        Err(_) => return beside(path, None, bytes, put, same),
    };
    if !is.is_file() {
        return same().and_then(|()| fs::write(&real, bytes));
    }
    if is.permissions().readonly() {
        return Err(io::Error::new(ErrorKind::PermissionDenied, "the file is read-only"));
    }
    match beside(&real, Some(is.permissions()), bytes, put, same) {
        Err(e) if e.kind() == ErrorKind::PermissionDenied => in_place(&real, e),
        done => done,
    }
}

/// The real path of what is there, and what it is.
///
/// On Windows someone else can take the place of the file at this moment. Then it cannot be opened, or what was opened is
/// the old file, which Windows moves to a folder of its own until nobody has it open: nothing may be written there.
fn there(path: &Path) -> io::Result<(PathBuf, fs::Metadata)> {
    let mut left = if cfg!(windows) { 50 } else { 0 };
    loop {
        let found = fs::canonicalize(path).and_then(|real| fs::metadata(&real).map(|is| (real, is)));
        let moved = |real: &Path| real.components().any(|c| c.as_os_str() == "$Extend");
        // A link to nothing is no file, and is not waited for.
        let is_file = || fs::symlink_metadata(path).is_ok_and(|m| m.is_file());
        match found {
            Ok((real, _)) if cfg!(windows) && moved(&real) => {
                if left == 0 {
                    return Err(ErrorKind::NotFound.into());
                }
                left -= 1;
            }
            Err(_) if left > 0 && is_file() => left -= 1,
            done => return done,
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}

fn beside(
    real: &Path,
    rights: Option<fs::Permissions>,
    bytes: &[u8],
    put: impl FnOnce(&mut File, &[u8]) -> io::Result<()>,
    same: impl Fn() -> io::Result<()>,
) -> io::Result<()> {
    // A short name, since the name of the file itself can be as long as the disk allows.
    let half = real.with_file_name(format!(".quarter-{}-{}.tmp", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    let mut f = OpenOptions::new().write(true).create_new(true).open(&half)?;
    // The rights first: what only its owner may read is never open to others, not even for a moment.
    let done = rights.map_or(Ok(()), |r| f.set_permissions(r)).and_then(|()| put(&mut f, bytes));
    drop(f);
    done.and_then(|()| swap_in(&half, real, same)).inspect_err(|_| _ = fs::remove_file(&half))
}

/// On Windows a virus scanner or the search of the system can hold a file for a moment, and nothing takes its place then.
fn swap_in(half: &Path, real: &Path, same: impl Fn() -> io::Result<()>) -> io::Result<()> {
    let mut left = if cfg!(windows) { 25 } else { 0 };
    loop {
        match same().and_then(|()| fs::rename(half, real)) {
            Err(e) if left > 0 && matches!(e.raw_os_error(), Some(5 | 32 | 33)) => left -= 1,
            done => return done,
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Room(PathBuf);
    impl Room {
        fn new(name: &str) -> Room {
            let d = std::env::temp_dir().join(format!("quarter-whole-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Room(d)
        }
        fn names(&self) -> Vec<String> {
            let mut v: Vec<_> = fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_disk_that_fills_up_leaves_the_old_file_and_nothing_else() {
        let r = Room::new("full");
        let f = r.0.join("notes.txt");
        fs::write(&f, "the old text").unwrap();
        let e = swap(&f, b"a new and longer text", |f, b| f.write_all(&b[..5]).and(Err(io::Error::from(ErrorKind::StorageFull)))).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::StorageFull);
        assert_eq!(fs::read_to_string(&f).unwrap(), "the old text");
        assert_eq!(r.names(), ["notes.txt"]);
        // And a new file that could not be written is not there at all.
        assert!(swap(&r.0.join("new.txt"), b"text", |_, _| Err(io::Error::from(ErrorKind::StorageFull))).is_err());
        assert_eq!(r.names(), ["notes.txt"]);
    }

    #[test]
    fn a_new_file_an_old_one_and_a_very_long_name() {
        let r = Room::new("names");
        let long = "n".repeat(250);
        for n in ["a.txt", "größe 1.txt", long.as_str()] {
            whole(&r.0.join(n), "one").unwrap();
            whole(&r.0.join(n), "two").unwrap();
            assert_eq!(fs::read_to_string(r.0.join(n)).unwrap(), "two");
        }
        assert_eq!(r.names().len(), 3);
        assert!(whole(&r.0.join("no folder/a.txt"), "x").is_err());
        assert!(whole(&r.0, "x").is_err(), "a folder is no file");
    }

    #[test]
    fn a_read_only_file_is_refused_and_stays() {
        let r = Room::new("shut");
        let f = r.0.join("a.txt");
        fs::write(&f, "kept").unwrap();
        let open = fs::metadata(&f).unwrap().permissions();
        let mut shut = open.clone();
        shut.set_readonly(true);
        fs::set_permissions(&f, shut).unwrap();
        assert_eq!(whole(&f, "lost").unwrap_err().kind(), ErrorKind::PermissionDenied);
        assert_eq!(fs::read_to_string(&f).unwrap(), "kept");
        assert_eq!(r.names(), ["a.txt"]);
        fs::set_permissions(&f, open).unwrap();
    }

    #[test]
    fn many_at_once_leave_one_whole_text() {
        let r = Room::new("many");
        let f = r.0.join("a.txt");
        std::thread::scope(|s| (0..8u8).for_each(|n| { let f = &f; s.spawn(move || (0..20).for_each(|_| whole(f, vec![b'a' + n; 5000]).unwrap())); }));
        let b = fs::read(&f).unwrap();
        assert!(b.len() == 5000 && b.iter().all(|x| *x == b[0]));
        assert_eq!(r.names(), ["a.txt"]);
    }

    #[test]
    fn a_save_that_comes_in_between_stays() {
        let r = Room::new("over");
        let f = r.0.join("log.csv");
        whole_over(&f, None, "1\n").unwrap();
        whole_over(&f, Some(b"1\n"), "1\n2\n").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "1\n2\n");
        // Somebody saves when the new text lies beside the file and was not yet put in its place.
        let e = over(&f, Some(b"1\n2\n"), b"1\n2\n3\n", |h, b| h.write_all(b).and_then(|()| fs::write(&f, "1\ntheirs\n"))).unwrap_err();
        assert!(e.to_string().contains("another program changed it"), "{e}");
        assert_eq!(fs::read_to_string(&f).unwrap(), "1\ntheirs\n");
        // A file that came, and one that went away.
        assert!(whole_over(&f, None, "new\n").is_err());
        assert_eq!(fs::read_to_string(&f).unwrap(), "1\ntheirs\n");
        assert_eq!(r.names(), ["log.csv"]);
        fs::remove_file(&f).unwrap();
        assert!(whole_over(&f, Some(b"1\ntheirs\n"), "1\ntheirs\n3\n").is_err());
        assert!(r.names().is_empty());
    }

    /// A spreadsheet that lets others read its file and not replace it, as only Windows has them, saves while this one waits.
    #[cfg(windows)]
    #[test]
    fn a_save_between_two_tries_stays() {
        use std::os::windows::fs::OpenOptionsExt;
        let r = Room::new("held");
        let f = r.0.join("log.csv");
        fs::write(&f, "1\n").unwrap();
        let mut other = OpenOptions::new().write(true).share_mode(1).open(&f).unwrap();
        let writes = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(200));
            other.set_len(0).unwrap();
            other.write_all(b"1, filled in\n").unwrap();
        });
        assert!(whole_over(&f, Some(b"1\n"), "1\n2\n").is_err());
        writes.join().unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "1, filled in\n");
        assert_eq!(r.names(), ["log.csv"]);
    }

    #[cfg(unix)]
    #[test]
    fn links_rights_and_what_is_no_plain_file() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let r = Room::new("links");
        let (f, l, open) = (r.0.join("a.txt"), r.0.join("l.txt"), r.0.join("later.txt"));
        fs::write(&f, "1").unwrap();
        fs::set_permissions(&f, fs::Permissions::from_mode(0o600)).unwrap();
        symlink("a.txt", &l).unwrap();
        whole(&l, "2").unwrap();
        assert!(fs::symlink_metadata(&l).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&f).unwrap(), "2");
        assert_eq!(fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600);
        // A link to a file that is not there yet.
        symlink("made.txt", &open).unwrap();
        whole(&open, "3").unwrap();
        assert!(fs::symlink_metadata(&open).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(r.0.join("made.txt")).unwrap(), "3");
        whole(Path::new("/dev/null"), "x").unwrap();
        assert!(!fs::metadata("/dev/null").unwrap().is_file());
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_takes_no_new_file_still_lets_its_file_be_saved() {
        use std::os::unix::fs::PermissionsExt;
        let r = Room::new("closed");
        let f = r.0.join("a.txt");
        fs::write(&f, "1").unwrap();
        fs::set_permissions(&r.0, fs::Permissions::from_mode(0o555)).unwrap();
        let done = whole(&f, "2");
        fs::set_permissions(&r.0, fs::Permissions::from_mode(0o755)).unwrap();
        done.unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "2");
        assert_eq!(r.names(), ["a.txt"]);
    }

    /// The old lines are not written anew there, so a crash cannot take them, and a save of somebody else stays.
    #[cfg(unix)]
    #[test]
    fn a_line_goes_behind_the_others_in_a_folder_that_takes_no_new_file() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let r = Room::new("behind");
        let f = r.0.join("log.csv");
        fs::write(&f, "1\n").unwrap();
        let file = fs::metadata(&f).unwrap().ino();
        fs::set_permissions(&r.0, fs::Permissions::from_mode(0o555)).unwrap();
        // The administrator can put a file into every folder.
        let shut = fs::write(r.0.join("x"), "").is_err();
        let late = whole_over(&f, Some(b"0\n"), "0\n2\n");
        let other = if shut { whole_over(&f, Some(b"1\n"), "a text of its own\n") } else { Err(changed()) };
        let done = whole_over(&f, Some(b"1\n"), "1\n2\n");
        fs::set_permissions(&r.0, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(late.is_err() && other.is_err());
        done.unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "1\n2\n");
        assert!(!shut || fs::metadata(&f).unwrap().ino() == file);
        assert!(add(&f, 2, b"3\n").is_err(), "it is longer by now");
        assert_eq!(fs::read_to_string(&f).unwrap(), "1\n2\n");
    }
}
