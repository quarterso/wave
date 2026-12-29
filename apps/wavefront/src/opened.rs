//! The files and folders that a command opens, for the window: it keeps the answer on the page, and an answer goes when one of them
//! changes. What a command read is noted where it is read, so nobody has to guess from the text of a plan which files belong to it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use super::picture::{closed, named};
use super::Outcome;

/// The first word after `--cli` with which the window asks for [`run_and_say`].
pub const SAY: &str = "--say-opened";

/// The time and size of a file. For a folder: its names, and how many. None when it is not there.
pub type Stamp = Option<(u64, u64)>;

/// Each path with its stamp from right before it was opened for the first time.
pub type Opened = BTreeMap<String, Stamp>;

thread_local! {
    static OPENED: RefCell<Option<Opened>> = const { RefCell::new(None) };
}

pub fn stamp(path: &Path) -> Stamp {
    let is = std::fs::metadata(path).ok()?;
    if is.is_dir() {
        return names(path);
    }
    let at = is.modified().ok()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    Some((at, is.len()))
}

/// The names in a folder that can change an answer: pictures, folders, and files without an ending. A page or a text that was saved
/// there is no change.
fn names(folder: &Path) -> Stamp {
    let mut all: Vec<String> = vec![];
    for e in std::fs::read_dir(folder).ok()? {
        let e = e.ok()?;
        let name = e.file_name().to_string_lossy().into_owned();
        if !name.starts_with('.') && (named(&name) || closed(&name) || !name.contains('.') || !e.path().is_file()) {
            all.push(name);
        }
    }
    all.sort();
    let mut h = DefaultHasher::new();
    all.hash(&mut h);
    Some((h.finish(), all.len() as u64))
}

/// Called right before a file or a folder is read. It does nothing when nobody asked.
pub(crate) fn note(path: &Path) {
    OPENED.with(|o| {
        if let (Some(all), Some(p)) = (o.borrow_mut().as_mut(), path.to_str()) {
            all.entry(p.to_string()).or_insert_with(|| stamp(path));
        }
    });
}

/// The command as [`super::run`] does it, with what it opened as one line of JSON before its errors.
pub fn run_and_say(args: &[String]) -> Outcome {
    OPENED.with(|o| *o.borrow_mut() = Some(Opened::new()));
    let out = super::run(args);
    let opened = OPENED.with(|o| o.borrow_mut().take()).unwrap_or_default();
    Outcome { stderr: format!("{}\n{}", serde_json::json!(opened), out.stderr), ..out }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn room(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("wave-opened-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// The limits stand in a file of their own, which is only a word of the command.
    #[test]
    fn a_command_says_every_file_that_it_opened_and_its_answer_is_the_same() {
        let d = room("words");
        let file = |name: &str, text: &str| {
            std::fs::write(d.join(name), text).unwrap();
            d.join(name).to_string_lossy().into_owned()
        };
        let s1p = file("a.s1p", "# GHz S MA R 50\n2.4 0.2 0\n2.425 0.2 0\n2.45 0.2 0\n2.475 0.2 0\n2.5 0.2 0\n");
        let limits = file("limits.txt", "return loss >= 10 dB, band 2.4 .. 2.5 GHz\n");
        let args = ["antenna".to_string(), s1p.clone(), limits.clone()];
        let (plain, said) = (crate::run(&args), run_and_say(&args));
        assert_eq!((said.code, &said.stdout), (0, &plain.stdout), "{}", said.stderr);
        let (first, rest) = said.stderr.split_once('\n').unwrap();
        assert_eq!(rest, plain.stderr);
        let opened: Opened = serde_json::from_str(first).unwrap();
        assert_eq!(opened.keys().collect::<Vec<_>>(), [&s1p, &limits]);
        assert!(opened.iter().all(|(p, was)| was.is_some() && stamp(Path::new(p)) == *was));
        file("limits.txt", "return loss >= 100 dB, band 2.4 .. 2.5 GHz\n");
        assert_ne!(stamp(Path::new(&limits)), opened[&limits]);
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_folder_changes_with_its_pictures_and_folders_and_not_with_a_page_that_is_saved_in_it() {
        let d = room("folder");
        std::fs::write(d.join("1.png"), "x").unwrap();
        let was = stamp(&d);
        for name in ["lot.html", "lot.xlsx", "result.txt", ".DS_Store", "Thumbs.db"] {
            std::fs::write(d.join(name), "x").unwrap();
        }
        assert!(was.is_some() && stamp(&d) == was);
        std::fs::write(d.join("2.dng"), "x").unwrap();
        let two = stamp(&d);
        std::fs::create_dir(d.join("more")).unwrap();
        assert!(two != was && stamp(&d) != two);
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(stamp(&d), None);
    }
}
