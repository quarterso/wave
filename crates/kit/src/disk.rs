//! A text file that is open in one of the small editors. It is written back as it was found: with the same line ends,
//! and with the mark at its beginning when it had one. A file that somebody else changed meanwhile, such as an agent, is
//! not written over without asking, and one that is no UTF-8 is shown but never written, since that would spoil it.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The door for large files of the person, for work in a [`crate::work`] job: summed while read, told and stopped.
pub use quarter_report::door::{NO_LIMIT, Opened, Print, STOPPED, open, print};

#[derive(Debug, Clone, PartialEq)]
pub struct OnDisk {
    pub path: PathBuf,
    crlf: bool,
    mark: bool,
    /// It holds bytes that are no text as we know it.
    pub foreign: bool,
    /// When it was changed, and how long it is: as it was read or written last.
    seen: Option<(SystemTime, u64)>,
}

/// Why a file was not written.
#[derive(Debug, Clone, PartialEq)]
pub enum No {
    /// Somebody changed it since. The second time it is written over: the person was told.
    Changed,
    Foreign,
    Failed(String),
}

impl std::fmt::Display for No {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            No::Changed => f.write_str("It changed on disk since you opened it. Save again to write over it"),
            No::Foreign => f.write_str("It is not written as UTF-8, and saving it here would spoil it. Change it in the program that made it"),
            No::Failed(e) => write!(f, "It was not saved: {e}"),
        }
    }
}

/// The most that a window reads at once of a part, of a sheet or drawing, and of a table.
pub const LARGEST_PART: u64 = 1 << 30;
pub const LARGEST_SHEET: u64 = 64 << 20;
pub const LARGEST_TABLE: u64 = 2 << 30;

/// The whole of a file that is not longer than `most` bytes. The size is looked at before anything is read: a file of
/// many GB would fill the memory, and what is not saved would be lost with the window.
pub fn read_whole(path: &Path, most: u64) -> Result<Vec<u8>, String> {
    let say = |e: io::Error| e.to_string();
    let large = |size: u64| format!("it is larger than {} MB, the limit: it is {} MB", most >> 20, size.div_ceil(1 << 20));
    let meta = fs::metadata(path).map_err(say)?;
    // Looked at before it is opened: opening a pipe would wait for ever.
    if !meta.is_file() {
        return Err("it is not a file".into());
    }
    if meta.len() > most {
        return Err(large(meta.len()));
    }
    let mut all = vec![];
    fs::File::open(path).map_err(say)?.take(most + 1).read_to_end(&mut all).map_err(say)?;
    // It may have grown meanwhile.
    if all.len() as u64 > most {
        return Err(large(all.len() as u64));
    }
    Ok(all)
}

fn stamp(p: &Path) -> Option<(SystemTime, u64)> {
    let m = fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len()))
}

impl OnDisk {
    /// The file, and its text with plain line ends.
    pub fn read(path: &Path) -> io::Result<(OnDisk, String)> {
        // Looked at before it is read: a change in between is then seen as one.
        let seen = stamp(path);
        let b = fs::read(path)?;
        let (mark, b) = match b.strip_prefix(b"\xef\xbb\xbf") { Some(r) => (true, r.to_vec()), None => (false, b) };
        let (text, foreign) = match String::from_utf8(b) { Ok(t) => (t, false), Err(e) => (String::from_utf8_lossy(e.as_bytes()).into_owned(), true) };
        // The kind of line end that most lines have.
        let (all, long) = (text.matches('\n').count(), text.matches("\r\n").count());
        let crlf = long * 2 > all;
        Ok((OnDisk { path: path.into(), crlf, mark, foreign, seen }, text.replace("\r\n", "\n")))
    }

    /// The text in hand was made from an older file than this one, as a brought back draft can be: the next write is
    /// refused once, as after a change.
    pub fn behind(&mut self) {
        self.seen = None;
    }

    /// Whether it is another file now than the one that was read.
    pub fn changed(&self) -> bool {
        stamp(&self.path) != self.seen
    }

    pub fn write(&mut self, text: &str) -> Result<(), No> {
        if self.foreign {
            return Err(No::Foreign);
        }
        if self.changed() {
            self.seen = stamp(&self.path);
            return Err(No::Changed);
        }
        let text = text.replace("\r\n", "\n");
        let body = if self.crlf { text.replace('\n', "\r\n") } else { text };
        let mut b = if self.mark { vec![0xef, 0xbb, 0xbf] } else { vec![] };
        b.extend(body.as_bytes());
        quarter_versions::whole(&self.path, b).map_err(|e| No::Failed(e.to_string()))?;
        self.seen = stamp(&self.path);
        Ok(())
    }
}

/// The file of the document in front, for an app that writes it in its own way. It knows whether somebody else changed
/// the file, so that a version that was put back is shown, and nothing is written over without a word.
#[derive(Debug, Clone, Default)]
pub struct Watch {
    path: Option<PathBuf>,
    seen: Option<(SystemTime, u64)>,
}

/// Said when a file was changed by somebody else.
pub const CHANGED: &str = "It changed on disk since you opened it. Save again to write over it.";

impl Watch {
    /// Of a file that is about to be read.
    pub fn of(path: &Path) -> Watch {
        Watch { path: Some(path.to_path_buf()), seen: stamp(path) }
    }

    /// Takes the file as it is now. Call it right before the file is read, and after it was written.
    pub fn set(&mut self, path: Option<&Path>) {
        (self.path, self.seen) = (path.map(Path::to_path_buf), path.and_then(stamp));
    }

    /// As [`OnDisk::behind`].
    pub fn behind(&mut self) {
        self.seen = None;
    }

    pub fn changed(&self, path: &Path) -> bool {
        self.path.as_deref() == Some(path) && stamp(path) != self.seen
    }

    /// Whether the file may be written now. The first time after somebody else changed it, it may not: the person is
    /// told, and then it may.
    pub fn may_write(&mut self, path: &Path) -> bool {
        if !self.changed(path) {
            return true;
        }
        self.seen = stamp(path);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-disk-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_file_is_written_back_as_it_was_found() {
        let d = place("same");
        for text in ["a\r\nb\r\n", "a\nb\n", "\u{feff}a\r\nb", "", "one line", "\tx = 8'hff; // \u{b5}s\r\n"] {
            let f = d.join("x.v");
            fs::write(&f, text).unwrap();
            let (mut o, t) = OnDisk::read(&f).unwrap();
            assert!(!t.contains('\r') && !t.starts_with('\u{feff}'));
            o.write(&t).unwrap();
            assert_eq!(fs::read_to_string(&f).unwrap(), text);
        }
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn what_another_program_wrote_is_not_lost_without_a_word() {
        let d = place("other");
        let f = d.join("x.v");
        fs::write(&f, "mine").unwrap();
        let (mut o, _) = OnDisk::read(&f).unwrap();
        o.write("mine, longer").unwrap();
        assert!(!o.changed());
        fs::write(&f, "by the agent").unwrap();
        assert!(o.changed());
        assert_eq!(o.write("mine again"), Err(No::Changed));
        assert_eq!(fs::read_to_string(&f).unwrap(), "by the agent");
        // Told once, the person may insist.
        o.write("mine again").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "mine again");
        // A file that is gone is a change too.
        fs::remove_file(&f).unwrap();
        assert_eq!(o.write("back"), Err(No::Changed));
        o.write("back").unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "back");
        assert_eq!(fs::read_dir(&d).unwrap().count(), 1, "nothing is left lying around");
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn the_document_in_front_is_watched() {
        let d = place("watch");
        let (f, g) = (d.join("a.part"), d.join("b.part"));
        fs::write(&f, "one").unwrap();
        let mut w = Watch::default();
        // Another file is no business of this one: the dialog asked for it.
        assert!(!w.changed(&f) && w.may_write(&f));
        w.set(Some(&f));
        assert!(!w.changed(&f));
        fs::write(&f, "one and more").unwrap();
        assert!(w.changed(&f) && !w.changed(&g) && w.may_write(&g));
        assert!(!w.may_write(&f), "told first");
        assert!(w.may_write(&f), "then it may");
        w.set(Some(&f));
        fs::remove_file(&f).unwrap();
        assert!(w.changed(&f));
        fs::remove_dir_all(d).unwrap();
    }

    /// Security review L4: a window read a file of any size into memory. The file here is sparse: long, and holds nothing.
    #[test]
    fn a_file_over_the_limit_is_refused_before_it_is_read() {
        let d = place("large");
        let f = d.join("x.step");
        fs::File::create(&f).unwrap().set_len((1 << 20) + 1).unwrap();
        let why = read_whole(&f, 1 << 20).unwrap_err();
        assert!(why.contains("larger than 1 MB") && why.contains("it is 2 MB"), "{why}");
        fs::File::create(&f).unwrap().set_len(1 << 20).unwrap();
        assert_eq!(read_whole(&f, 1 << 20).unwrap().len(), 1 << 20);
        assert!(read_whole(&d, 1 << 20).unwrap_err().contains("not a file"));
        fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_file_that_is_no_utf8_is_shown_and_never_written() {
        let d = place("foreign");
        let f = d.join("x.v");
        let old = b"// 10 \xb5s\nmodule x;\n";
        fs::write(&f, old).unwrap();
        let (mut o, t) = OnDisk::read(&f).unwrap();
        assert!(o.foreign && t.contains("module x;"));
        assert_eq!(o.write(&t), Err(No::Foreign));
        assert_eq!(fs::read(&f).unwrap(), old);
        fs::remove_dir_all(d).unwrap();
    }
}
