//! Versions of a folder without Git. A person saves one and says what it is; later they see what changed between two,
//! and put one file or all of them back. Everything stands in the folder itself, under `.quarter/versions`, so it goes
//! along when the folder is moved, shared or kept by a cloud.
//!
//! - `parts/ab/…` holds the bytes of files, each once, named by their SHA-256.
//! - `list/…` holds one text file for each version: who, when, what, and the files with their names.
//!
//! Nothing here is ever changed after it was written, and nothing is put back before what stands there now was saved.

mod sum;
mod whole;

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use sum::Sum;
pub use whole::{whole, whole_over};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// SHA-256, as 64 letters.
    pub sum: String,
    pub size: u64,
    /// Nanoseconds since 1970, to know a file again without reading it.
    pub changed: u128,
    /// It can be started as a program. Windows does not know this, and keeps what an earlier version said.
    pub run: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The name of its file in the list: the moment, and a number when two fall together.
    pub id: String,
    /// Seconds since 1970.
    pub when: u64,
    pub who: String,
    pub words: String,
    /// It was made by itself, before something was put back.
    pub by_itself: bool,
    /// With "/" between folders, on every system.
    pub files: BTreeMap<String, File>,
    /// Files that were not saved, and why.
    pub left: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    pub added: Vec<String>,
    pub removed: Vec<String>,
    pub changed: Vec<String>,
    /// From, and to: the same bytes under another name.
    pub moved: Vec<(String, String)>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.changed.is_empty() && self.moved.is_empty()
    }

    /// "2 changed, 1 added"
    pub fn text(&self) -> String {
        let all = [(self.changed.len(), "changed"), (self.added.len(), "added"), (self.removed.len(), "removed"), (self.moved.len(), "moved")];
        let s: Vec<String> = all.iter().filter(|x| x.0 > 0).map(|x| format!("{} {}", x.0, x.1)).collect();
        if s.is_empty() { "nothing changed".into() } else { s.join(", ") }
    }
}

/// Folders that tools fill by themselves, and that no one wants back.
const TOOLS: &[&str] = &[".git", ".quarter", "node_modules", "__pycache__", ".pio", ".svn", ".hg", "$RECYCLE.BIN", "System Volume Information"];
/// Names that a person can give to a folder too. They are left out only when the tool's own mark stands in them or beside
/// them: the folder, the mark, and whether the mark is beside it.
const MARKED: &[(&str, &str, bool)] = &[("target", "Cargo.toml", true), ("target", "pom.xml", true), ("venv", "pyvenv.cfg", false), (".venv", "pyvenv.cfg", false)];
/// Larger files are named and left out: a video is no design.
const MOST: u64 = 4 << 30;

pub struct Store {
    root: PathBuf,
}

/// When a file was changed, as it stands in a version.
fn moment(m: &fs::Metadata) -> u128 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_nanos())
}

#[cfg(unix)]
fn runs(m: &fs::Metadata, _: bool) -> bool {
    use std::os::unix::fs::PermissionsExt;
    m.permissions().mode() & 0o100 != 0
}

#[cfg(not(unix))]
fn runs(_: &fs::Metadata, before: bool) -> bool {
    before
}

fn io(what: &str) -> impl Fn(io::Error) -> String + '_ {
    move |e| format!("{what}: {e}")
}

/// Half written files of other programs, and those that lock something.
fn passing(name: &str) -> bool {
    let n = name.to_lowercase();
    n.starts_with("~$") || n.starts_with(".~lock.") || n.starts_with("._") || n == ".ds_store" || n == "thumbs.db" || n == "desktop.ini" || [".tmp", ".lck", ".swp", ".crdownload"].iter().any(|e| n.ends_with(e))
}

impl Store {
    pub fn new(root: &Path) -> Store {
        Store { root: root.into() }
    }

    fn home(&self) -> PathBuf {
        self.root.join(".quarter").join("versions")
    }

    fn part(&self, sum: &str) -> PathBuf {
        self.home().join("parts").join(&sum[..2]).join(&sum[2..])
    }

    /// Writes a file so that it is there whole or not at all.
    fn whole(&self, to: &Path, from: &mut dyn Read) -> Result<(String, u64), String> {
        let dir = to.parent().ok_or("a file without a folder")?;
        fs::create_dir_all(dir).map_err(io("the folder was not made"))?;
        let half = dir.join(format!(".half-{}-{:x}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
        let out = (|| {
            let mut f = fs::File::create(&half)?;
            let (mut sum, mut b, mut size) = (Sum::new(), vec![0u8; 1 << 18], 0);
            loop {
                let n = from.read(&mut b)?;
                if n == 0 {
                    break;
                }
                sum.add(&b[..n]);
                f.write_all(&b[..n])?;
                size += n as u64;
            }
            f.sync_all()?;
            Ok((sum.end(), size))
        })();
        out.map_err(|e: io::Error| {
            let _ = fs::remove_file(&half);
            format!("{} was not written: {e}", to.display())
        })
        .map(|(sum, size)| (half, sum, size))
        .and_then(|(half, sum, size)| {
            // Who may read or start it stays as it was.
            if let Ok(m) = fs::metadata(to) {
                let _ = fs::set_permissions(&half, m.permissions());
            }
            // Windows does not write over a file that another program holds. Then the old one stays.
            fs::rename(&half, to).map_err(|e| {
                let _ = fs::remove_file(&half);
                format!("{} was not written: {e}", to.display())
            })?;
            Ok((sum, size))
        })
    }

    /// All files of the folder that belong to a version.
    fn walk(&self) -> (Vec<(String, PathBuf, fs::Metadata)>, Vec<String>) {
        let (mut out, mut left, mut todo) = (vec![], vec![], vec![(self.root.clone(), String::new())]);
        while let Some((dir, at)) = todo.pop() {
            let all = match fs::read_dir(&dir) {
                Ok(d) => d,
                Err(e) => {
                    left.push(format!("{at}: {e}"));
                    continue;
                }
            };
            for e in all.flatten() {
                let Some(name) = e.file_name().to_str().map(String::from) else {
                    left.push(format!("{at}{}: its name cannot be written down", e.file_name().to_string_lossy()));
                    continue;
                };
                let path = format!("{at}{name}");
                let Ok(kind) = e.file_type() else { continue };
                if kind.is_dir() {
                    let marked = MARKED.iter().any(|(n, mark, beside)| *n == name && if *beside { dir.join(mark) } else { e.path().join(mark) }.is_file());
                    if !TOOLS.contains(&name.as_str()) && !marked {
                        todo.push((e.path(), format!("{path}/")));
                    }
                } else if kind.is_symlink() {
                    left.push(format!("{path}: it is a link to another place"));
                } else if !passing(&name) && !name.starts_with(".half-") {
                    match e.metadata() {
                        Ok(m) if m.len() > MOST => left.push(format!("{path}: larger than 4 GB")),
                        Ok(m) if path.contains('\n') => _ = (m, left.push(format!("{}: its name has a line break", path.replace('\n', " ")))),
                        Ok(m) => out.push((path, e.path(), m)),
                        Err(e) => left.push(format!("{path}: {e}")),
                    }
                }
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        (out, left)
    }

    /// What stands in the folder now. Files that look as they did in a version are not read again.
    fn now(&self, known: Option<&Version>, keep: bool) -> Result<(BTreeMap<String, File>, Vec<String>), String> {
        let (all, mut left) = self.walk();
        let mut files = BTreeMap::new();
        for (path, at, m) in all {
            let changed = moment(&m);
            let old = known.and_then(|v| v.files.get(&path));
            let run = runs(&m, old.is_some_and(|f| f.run));
            // A file written in the last moments before its version can change again within the same step of a coarse
            // clock (two seconds on FAT) and look the same. Only one that had come to rest by then is known by its look.
            let rested = known.is_some_and(|v| changed.saturating_add(3_000_000_000) <= u128::from(v.when) * 1_000_000_000);
            if let Some(f) = old.filter(|f| rested && changed != 0 && f.changed == changed && f.size == m.len() && (!keep || fs::metadata(self.part(&f.sum)).is_ok_and(|p| p.is_file() && p.len() == f.size))) {
                files.insert(path, File { run, ..f.clone() });
                continue;
            }
            let mut f = match fs::File::open(&at) {
                Ok(f) => f,
                Err(e) => {
                    // Another program holds it. That is no reason not to save the others.
                    left.push(format!("{path}: {e}"));
                    continue;
                }
            };
            let (sum, size) = if keep {
                // Written beside the others first, since its name is known only when all of it was read.
                let room = self.home().join("parts").join("new");
                fs::create_dir_all(&room).map_err(io("the store was not made"))?;
                let half = room.join(format!("{}-{:x}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
                let (sum, size) = self.whole(&half, &mut f)?;
                let to = self.part(&sum);
                // One that is there already stays, but not when it is damaged: here is a good one to take its place.
                if fs::File::open(&to).and_then(|mut x| Sum::of(&mut x)).is_ok_and(|s| s.0 == sum) {
                    let _ = fs::remove_file(&half);
                } else {
                    to.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::rename(&half, &to)).map_err(io("a part was not kept"))?;
                }
                (sum, size)
            } else {
                Sum::of(&mut f).map_err(|e| format!("{path}: {e}"))?
            };
            files.insert(path, File { sum, size, changed, run });
        }
        Ok((files, left))
    }

    /// Saves a version. None when nothing changed since the last one.
    pub fn save(&self, words: &str, who: &str) -> Result<Option<Version>, String> {
        self.keep(words, who, false)
    }

    fn keep(&self, words: &str, who: &str, by_itself: bool) -> Result<Option<Version>, String> {
        let last = self.last();
        // Taken before the files are read: what is written after this moment has a later one than any file known by it.
        let when = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let (files, left) = self.now(last.as_ref(), true)?;
        if files.is_empty() && last.is_none() {
            return Err("There is nothing in this folder yet".into());
        }
        if let Some(l) = last.as_ref().filter(|l| difference(&l.files, &files).is_empty() && l.files.len() == files.len()) {
            let _ = l;
            return Ok(None);
        }
        // Each part has to be there, and to be what its name says, before a version leans on it.
        for (path, f) in &files {
            if last.as_ref().and_then(|l| l.files.get(path)).is_some_and(|o| o.sum == f.sum) {
                continue;
            }
            let got = fs::File::open(self.part(&f.sum)).and_then(|mut x| Sum::of(&mut x)).map_err(|e| format!("{path} was not kept: {e}"))?;
            if got.0 != f.sum {
                return Err(format!("{path} was not kept as it is. Is the disk all right?"));
            }
        }
        let line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut v = Version { id: String::new(), when, who: line(who), words: line(words), by_itself, files, left };
        let dir = self.home().join("list");
        fs::create_dir_all(&dir).map_err(io("the store was not made"))?;
        // In a folder that is in Git too, the two stay apart.
        let quiet = self.home().join(".gitignore");
        if !quiet.exists() {
            let _ = fs::write(quiet, "*\n");
        }
        // After the last one, also when that came from a computer whose clock is ahead.
        let at = when.max(last.as_ref().and_then(|l| l.id.split('-').next()?.parse().ok()).unwrap_or(0));
        // The name is taken by making it, so two windows that save at once never get the same one. Until the list
        // stands in it, it is empty, and an empty one is no version.
        let mut n = 0;
        let name = loop {
            let name = if n == 0 { format!("{at:012}") } else { format!("{at:012}-{n:06}") };
            match fs::File::options().write(true).create_new(true).open(dir.join(&name)) {
                Ok(_) => break name,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(format!("the version was not written: {e}")),
            }
        };
        v.id = name.clone();
        self.whole(&dir.join(&name), &mut v.write().as_bytes()).inspect_err(|_| _ = fs::remove_file(dir.join(&name)))?;
        Ok(Some(v))
    }

    /// All versions, the newest first.
    pub fn all(&self) -> Vec<Version> {
        let mut ids: Vec<String> = fs::read_dir(self.home().join("list")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(|c: char| c.is_ascii_digit())).collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.iter().filter_map(|i| self.version(i)).collect()
    }

    /// Entries of the list that cannot be read as a version: cut off, emptied or damaged.
    pub fn unreadable(&self) -> Vec<String> {
        let mut ids: Vec<String> = fs::read_dir(self.home().join("list")).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(|c: char| c.is_ascii_digit())).collect();
        ids.sort_unstable();
        ids.retain(|i| self.version(i).is_none());
        ids
    }

    fn last(&self) -> Option<Version> {
        let mut ids: Vec<String> = fs::read_dir(self.home().join("list")).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(|c: char| c.is_ascii_digit())).collect();
        ids.sort_unstable_by(|a, b| b.cmp(a));
        ids.iter().find_map(|i| self.version(i))
    }

    pub fn version(&self, id: &str) -> Option<Version> {
        if id.contains(['/', '\\', '.']) {
            return None;
        }
        fs::read_to_string(self.home().join("list").join(id)).ok().and_then(|t| Version::read(id, &t))
    }

    /// What a person did since a version.
    pub fn since(&self, v: &Version) -> Result<Changes, String> {
        Ok(difference(&v.files, &self.now(Some(v), false)?.0))
    }

    /// The bytes of a file as they were.
    pub fn bytes(&self, v: &Version, path: &str) -> Result<Vec<u8>, String> {
        let f = v.files.get(path).ok_or_else(|| format!("{path} was not there then"))?;
        let b = fs::read(self.part(&f.sum)).map_err(io("its part of the store cannot be read"))?;
        if Sum::of(&mut b.as_slice()).is_ok_and(|s| s.0 == f.sum) { Ok(b) } else { Err(format!("{path} is damaged in the store, so it was not used")) }
    }

    /// Puts files back as they were, or all of them. What stands there now is saved first, so this can be taken back in
    /// the same way. Says what was not possible; everything else was done.
    pub fn back(&self, v: &Version, only: Option<&[String]>, who: &str) -> Result<Vec<String>, String> {
        let saved = self.keep(&format!("Before going back to: {}", if v.words.is_empty() { "an older version" } else { &v.words }), who, true)?;
        let now = match saved {
            Some(now) => now,
            // Nothing changed since the last one. A file that was written again with the same bytes has a new moment,
            // and is known by that one. One with other bytes keeps the old moment, so it is left alone below.
            None => {
                let mut last = self.last().ok_or("What stands here now could not be saved, so nothing was changed")?;
                let look = self.now(Some(&last), false)?.0;
                for (path, f) in &mut last.files {
                    if let Some(n) = look.get(path).filter(|n| n.sum == f.sum) {
                        f.changed = n.changed;
                    }
                }
                last
            }
        };
        // Whether what stands at a place is kept, and may go: in the version just saved, and not touched since.
        let kept = |path: &String, to: &Path| match fs::symlink_metadata(to) {
            Err(_) => Ok(()),
            Ok(m) if m.is_dir() => Ok(()),
            Ok(m) => match now.files.get(path) {
                Some(f) if m.is_file() && f.size == m.len() && f.changed == moment(&m) => Ok(()),
                Some(_) => Err(format!("{path} was changed at this moment by another program, so it was left alone")),
                None => Err(format!("{path} could not be saved as it stands now, so it was left alone")),
            },
        };
        let mut wrong = vec![];
        let d = difference(&v.files, &now.files);
        let want = |p: &String| only.is_none_or(|o| o.contains(p));
        // Files that came later go away only when the whole folder goes back, and only those that the new version holds.
        // They go first: one can stand where a folder was.
        if only.is_none() {
            // What that version could not read, a file or a whole folder, stood there then too. How it was is not known.
            let said = |at: &str, l: &String| l.strip_prefix(at).is_some_and(|r| r.starts_with(": "));
            let unread = |path: &String| v.left.iter().any(|l| said(path, l) || path.match_indices('/').any(|(i, _)| said(&path[..=i], l)));
            for path in d.added.iter().chain(d.moved.iter().map(|m| &m.1)) {
                if unread(path) {
                    wrong.push(format!("{path} could not be read when that version was saved, so it was left as it is"));
                    continue;
                }
                if let Err(e) = self.inside(path).and_then(|p| kept(path, &p).map(|()| p)).and_then(|p| fs::remove_file(p).map_err(|e| format!("{path} was not taken away: {e}"))) {
                    wrong.push(e);
                }
            }
        }
        let gone: Vec<&String> = d.removed.iter().chain(d.changed.iter()).chain(d.moved.iter().map(|m| &m.0)).filter(|p| want(p)).collect();
        for path in gone {
            let to = match self.inside(path) {
                Ok(t) => t,
                Err(e) => { wrong.push(e); continue }
            };
            if let Err(e) = kept(path, &to) {
                wrong.push(e);
                continue;
            }
            let fresh = !to.exists();
            // A folder that nothing is left in makes room for the file that stood there. A link to one is no folder.
            if fs::symlink_metadata(&to).is_ok_and(|m| m.is_dir()) {
                empty(&to);
            }
            match self.bytes(v, path).and_then(|b| self.whole(&to, &mut b.as_slice())) {
                Ok((sum, _)) if Some(&sum) == v.files.get(path).map(|f| &f.sum) => {
                    #[cfg(unix)]
                    if fresh && v.files.get(path).is_some_and(|f| f.run) && let Ok(m) = fs::metadata(&to) {
                        use std::os::unix::fs::PermissionsExt;
                        // Started by those who may read it.
                        let mode = m.permissions().mode();
                        let _ = fs::set_permissions(&to, fs::Permissions::from_mode(mode | (mode & 0o444) >> 2));
                    }
                    let _ = fresh;
                }
                Ok(_) => wrong.push(format!("{path} did not arrive whole")),
                Err(e) => wrong.push(e),
            }
        }
        Ok(wrong)
    }

    /// A place in the folder, and never outside of it, whatever the list says.
    fn inside(&self, path: &str) -> Result<PathBuf, String> {
        let p = Path::new(path);
        if path.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
            return Err(format!("{path} is no place in this folder"));
        }
        // Nor through a link that leads out of it.
        let mut at = self.root.clone();
        for c in p.parent().into_iter().flat_map(Path::components) {
            at.push(c);
            if fs::symlink_metadata(&at).is_ok_and(|m| m.file_type().is_symlink()) {
                return Err(format!("{path} lies behind a link to another place"));
            }
        }
        Ok(self.root.join(p))
    }

    /// Reads every part again and says which are damaged or missing.
    pub fn check(&self) -> Vec<String> {
        let mut seen = std::collections::HashSet::new();
        let mut out: Vec<String> = self.unreadable().into_iter().map(|i| format!("the list of version {i}, which cannot be read")).collect();
        for v in self.all() {
            for (path, f) in &v.files {
                if seen.insert(f.sum.clone()) && !fs::File::open(self.part(&f.sum)).and_then(|mut x| Sum::of(&mut x)).is_ok_and(|s| s.0 == f.sum) {
                    out.push(format!("{path} of {}", if v.words.is_empty() { &v.id } else { &v.words }));
                }
            }
        }
        out
    }
}

/// Takes away a folder that holds nothing but empty folders. One with a file in it stays.
fn empty(d: &Path) {
    fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).for_each(|e| empty(&e.path()));
    let _ = fs::remove_dir(d);
}

pub fn difference(a: &BTreeMap<String, File>, b: &BTreeMap<String, File>) -> Changes {
    let mut c = Changes::default();
    for (p, f) in b {
        match a.get(p) {
            None => c.added.push(p.clone()),
            Some(o) if o.sum != f.sum => c.changed.push(p.clone()),
            _ => {}
        }
    }
    c.removed = a.keys().filter(|p| !b.contains_key(*p)).cloned().collect();
    // One that went and one that came with the same bytes is one that moved. Empty files are all alike.
    let mut gone = std::mem::take(&mut c.removed);
    c.added.retain(|n| {
        let f = &b[n];
        match gone.iter().position(|o| f.size > 0 && a[o].sum == f.sum) {
            Some(i) => {
                c.moved.push((gone.remove(i), n.clone()));
                false
            }
            None => true,
        }
    });
    c.removed = gone;
    c
}

const HEAD: &str = "quarter version 1";

impl Version {
    fn write(&self) -> String {
        let mut s = format!("{HEAD}\nwhen {}\nwho {}\nwords {}\n", self.when, self.who, self.words);
        if self.by_itself {
            s += "by itself\n";
        }
        self.left.iter().for_each(|l| s += &format!("left {}\n", l.replace('\n', " ")));
        self.files.iter().for_each(|(p, f)| s += &format!("{} {} {} {p}\n", f.sum, f.size, f.changed));
        self.files.iter().filter(|f| f.1.run).for_each(|(p, _)| s += &format!("run {p}\n"));
        // The last line says that nothing is missing after it.
        s + &format!("end {}\n", self.files.len())
    }

    fn read(id: &str, t: &str) -> Option<Version> {
        let mut l = t.lines();
        (l.next()? == HEAD).then_some(())?;
        let mut v = Version { id: id.into(), when: 0, who: String::new(), words: String::new(), by_itself: false, files: BTreeMap::new(), left: vec![] };
        for x in l {
            let (k, rest) = x.split_once(' ').unwrap_or((x, ""));
            match k {
                "when" => v.when = rest.parse().ok()?,
                "who" => v.who = rest.into(),
                "words" => v.words = rest.into(),
                "by" => v.by_itself = true,
                "left" => v.left.push(rest.into()),
                "run" => if let Some(f) = v.files.get_mut(rest) { f.run = true },
                "end" => return (rest.parse() == Ok(v.files.len())).then_some(v),
                sum if sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit()) => {
                    let (size, rest) = rest.split_once(' ')?;
                    let (changed, path) = rest.split_once(' ')?;
                    v.files.insert(path.into(), File { sum: sum.into(), size: size.parse().ok()?, changed: changed.parse().ok()?, run: false });
                }
                _ => return None,
            }
        }
        // It was cut off, so it cannot be trusted.
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Place(PathBuf);

    impl Place {
        fn new(n: &str) -> Place {
            let d = std::env::temp_dir().join(format!("quarter-versions-{}-{n}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Place(d)
        }
        fn put(&self, p: &str, t: &[u8]) {
            let f = self.0.join(p);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(f, t).unwrap();
        }
        fn get(&self, p: &str) -> Option<Vec<u8>> {
            fs::read(self.0.join(p)).ok()
        }
        fn all(&self) -> BTreeMap<String, Vec<u8>> {
            Store::new(&self.0).walk().0.into_iter().map(|(p, f, _)| (p, fs::read(f).unwrap())).collect()
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_version_is_saved_and_put_back() {
        let p = Place::new("back");
        let s = Store::new(&p.0);
        assert!(s.save("empty", "").is_err());
        p.put("bracket.step", b"one");
        p.put("notes/day 1.txt", b"hello");
        p.put("node_modules/x.js", b"no");
        p.put("~$bracket.docx", b"no");
        let a = s.save("  First\nprint ", "Morgan").unwrap().unwrap();
        assert_eq!((a.words.as_str(), a.who.as_str(), a.files.keys().cloned().collect::<Vec<_>>()), ("First print", "Morgan", vec!["bracket.step".to_string(), "notes/day 1.txt".into()]));
        assert!(s.save("again", "").unwrap().is_none(), "nothing changed");
        p.put("bracket.step", b"two, and longer");
        p.put("new.txt", b"new");
        fs::rename(p.0.join("notes/day 1.txt"), p.0.join("notes/first day.txt")).unwrap();
        let c = s.since(&a).unwrap();
        assert_eq!((c.text(), c.moved[0].1.as_str()), ("1 changed, 1 added, 1 moved".to_string(), "notes/first day.txt"));
        // One file goes back, the others stay.
        assert!(s.back(&a, Some(&["bracket.step".into()]), "").unwrap().is_empty());
        assert_eq!((p.get("bracket.step").unwrap(), p.get("new.txt").unwrap()), (b"one".to_vec(), b"new".to_vec()));
        let before = s.all()[0].clone();
        assert!(before.by_itself && before.words == "Before going back to: First print");
        // And going back can be taken back.
        assert!(s.back(&before, None, "").unwrap().is_empty());
        assert_eq!(p.get("bracket.step").unwrap(), b"two, and longer");
        assert!(s.back(&a, None, "").unwrap().is_empty());
        assert_eq!(p.all().into_iter().collect::<Vec<_>>(), [("bracket.step".to_string(), b"one".to_vec()), ("notes/day 1.txt".into(), b"hello".to_vec())]);
        assert_eq!(p.get("node_modules/x.js").unwrap(), b"no", "what is not ours is not touched");
        assert!(s.check().is_empty());
    }

    #[test]
    fn damage_is_seen_and_never_used() {
        let p = Place::new("damage");
        let s = Store::new(&p.0);
        p.put("a.txt", b"the right words");
        let a = s.save("a", "").unwrap().unwrap();
        p.put("a.txt", b"other");
        s.save("b", "").unwrap();
        fs::write(s.part(&a.files["a.txt"].sum), b"the wrong words").unwrap();
        assert_eq!(s.check(), ["a.txt of a"]);
        let wrong = s.back(&a, None, "").unwrap();
        assert!(wrong.len() == 1 && wrong[0].contains("damaged"), "{wrong:?}");
        assert_eq!(p.get("a.txt").unwrap(), b"other", "the file that is there stays");
        // A list that was cut off is no version, and the others are still there.
        let f = s.home().join("list").join(&s.all()[0].id);
        let t = fs::read_to_string(&f).unwrap();
        fs::write(&f, &t[..t.len() - 8]).unwrap();
        assert_eq!(s.all().len(), 1);
    }

    #[test]
    fn a_list_cannot_lead_out_of_the_folder() {
        let p = Place::new("out/inner");
        let s = Store::new(&p.0);
        p.put("a", b"1");
        let mut v = s.save("a", "").unwrap().unwrap();
        let f = v.files["a"].clone();
        for bad in ["../stolen", "/etc/stolen", "x/../../stolen", ""] {
            v.files.insert(bad.into(), f.clone());
        }
        p.put("a", b"2");
        assert_eq!(s.back(&v, None, "").unwrap().len(), 4);
        assert!(!p.0.parent().unwrap().join("stolen").exists());
        #[cfg(unix)]
        {
            let out = Place::new("other");
            std::os::unix::fs::symlink(&out.0, p.0.join("link")).unwrap();
            v.files.retain(|k, _| k == "a");
            v.files.insert("link/x".into(), f);
            assert!(s.back(&v, None, "").unwrap()[0].contains("behind a link"));
            assert!(!out.0.join("x").exists());
        }
        assert!(s.version("../../x").is_none());
    }

    #[test]
    fn a_name_alone_leaves_nothing_out() {
        let p = Place::new("names");
        let s = Store::new(&p.0);
        // A person's own folder and files, whatever they are called.
        for f in ["target/plate.step", "venv/notes.txt", "Cargo.lock", "door.lock", "code/Cargo.toml", "code/venv/pyvenv.cfg", "code/target/debug/app", "code/venv/lib.py", ".~lock.list.ods#", "~$list.docx"] {
            p.put(f, f.as_bytes());
        }
        let v = s.save("a", "").unwrap().unwrap();
        assert_eq!(v.files.keys().map(String::as_str).collect::<Vec<_>>(), ["Cargo.lock", "code/Cargo.toml", "door.lock", "target/plate.step", "venv/notes.txt"]);
    }

    #[test]
    fn what_could_not_be_saved_is_not_written_over() {
        let p = Place::new("left");
        let s = Store::new(&p.0);
        p.put("code/target/log.csv", b"then");
        p.put("a", b"1");
        let v = s.save("a", "").unwrap().unwrap();
        // The tool's mark came, so this folder is left out now. What stands in it is in no version.
        p.put("code/Cargo.toml", b"[package]");
        p.put("code/target/log.csv", b"now, and only here");
        p.put("a", b"2");
        let wrong = s.back(&v, None, "").unwrap();
        assert!(wrong.len() == 1 && wrong[0].starts_with("code/target/log.csv could not be saved"), "{wrong:?}");
        assert_eq!((p.get("code/target/log.csv").unwrap(), p.get("a").unwrap()), (b"now, and only here".to_vec(), b"1".to_vec()));
    }

    #[test]
    fn a_clock_that_was_ahead_changes_nothing() {
        let p = Place::new("clock");
        let s = Store::new(&p.0);
        p.put("a", b"1");
        let one = s.save("one", "").unwrap().unwrap();
        p.put("a", b"2");
        let two = s.save("two", "").unwrap().unwrap();
        // This one came from a computer that lives in the future.
        let list = s.home().join("list");
        fs::rename(list.join(&two.id), list.join("009999999999")).unwrap();
        p.put("a", b"3");
        assert!(s.back(&one, None, "").unwrap().is_empty());
        assert_eq!(p.get("a").unwrap(), b"1");
        assert_eq!(s.all().iter().map(|v| v.words.as_str()).collect::<Vec<_>>(), ["Before going back to: one", "two", "one"]);
        p.put("a", b"4");
        s.save("four", "").unwrap();
        assert_eq!(s.all()[0].words, "four");
    }

    #[test]
    fn a_damaged_part_is_mended_by_the_same_bytes() {
        let p = Place::new("mend");
        let s = Store::new(&p.0);
        p.put("a", b"the right words");
        let v = s.save("a", "").unwrap().unwrap();
        fs::write(s.part(&v.files["a"].sum), b"the wrong words").unwrap();
        p.put("b", b"the right words");
        s.save("b", "").unwrap().unwrap();
        assert!(s.check().is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_program_can_be_started_after_it_came_back() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let p = Place::new("rights");
        let s = Store::new(&p.0);
        let mode = |f: &str| fs::metadata(p.0.join(f)).unwrap().permissions().mode() & 0o777;
        for f in ["build.sh", "gone.sh", "plain"] {
            p.put(f, b"#!/bin/sh\n");
            fs::set_permissions(p.0.join(f), fs::Permissions::from_mode(if f == "plain" { 0o644 } else { 0o755 })).unwrap();
        }
        let v = s.save("a", "").unwrap().unwrap();
        assert_eq!(s.version(&v.id).unwrap(), v);
        p.put("build.sh", b"#!/bin/sh\necho other\n");
        fs::remove_file(p.0.join("gone.sh")).unwrap();
        fs::remove_file(p.0.join("plain")).unwrap();
        assert!(s.back(&v, None, "").unwrap().is_empty());
        assert!(mode("build.sh") & 0o111 == 0o111 && mode("gone.sh") & 0o100 == 0o100 && mode("plain") & 0o111 == 0);
        // A link stands where the file was: neither the link nor what it leads to is touched.
        let other = Place::new("rights-other");
        fs::create_dir_all(other.0.join("empty")).unwrap();
        fs::remove_file(p.0.join("plain")).unwrap();
        symlink(&other.0, p.0.join("plain")).unwrap();
        let wrong = s.back(&v, None, "").unwrap();
        assert!(wrong.len() == 1 && wrong[0].starts_with("plain could not be saved"), "{wrong:?}");
        assert!(other.0.join("empty").is_dir());
    }

    /// Thousands of random things that people do, and after each way back every byte is as it was.
    #[test]
    fn whatever_is_done_comes_back() {
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut dice = move |n: u64| { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed % n };
        for round in 0..12 {
            let p = Place::new(&format!("random{round}"));
            let s = Store::new(&p.0);
            p.put("start", b"start");
            let mut seen = 0;
            let mut known: Vec<(Version, BTreeMap<String, Vec<u8>>)> = vec![];
            for step in 0..60 {
                let name = |k: u64| ["a", "b.txt", "a/c", "x/y/d é", "x/y/e", "z f.step", "x"][k as usize].to_string();
                let f = p.0.join(name(dice(7)));
                match dice(6) {
                    0 | 1 => { let n = dice(4000) as usize; let b: Vec<u8> = (0..n).map(|i| (i as u64 * 31 + step) as u8).collect(); if fs::create_dir_all(f.parent().unwrap()).is_ok() { let _ = fs::write(&f, b); } }
                    2 => _ = fs::remove_file(&f),
                    3 => { let to = p.0.join(name(dice(7))); if to.parent().unwrap().is_dir() && !to.is_dir() { let _ = fs::rename(&f, to); } }
                    4 => if let Some(v) = s.save(&format!("step {step}"), "").unwrap() { known.push((v, p.all())) },
                    _ => if !known.is_empty() {
                        let (v, was) = known[dice(known.len() as u64) as usize].clone();
                        let wrong = s.back(&v, None, "").unwrap();
                        assert!(wrong.is_empty(), "{wrong:?}");
                        seen += 1;
                        assert_eq!(p.all(), was, "round {round}, step {step}");
                    },
                }
            }
            assert!(s.check().is_empty() && seen > 0);
        }
    }

    /// A disk that keeps time in steps of two seconds (FAT, as on USB sticks and SD cards:
    /// https://learn.microsoft.com/en-us/windows/win32/sysinfo/file-times) gives two writes in one step the same moment,
    /// and a value changed in place keeps the size too. Git calls this racy: https://git-scm.com/docs/racy-git
    #[test]
    fn a_change_in_the_same_tick_of_the_clock_is_seen() {
        let p = Place::new("tick");
        let s = Store::new(&p.0);
        p.put("old", b"1");
        let zero = s.save("zero", "").unwrap().unwrap();
        p.put("board.net", b"R1 10k");
        let at = fs::metadata(p.0.join("board.net")).unwrap().modified().unwrap();
        let one = s.save("one", "").unwrap().unwrap();
        // The second write falls into the same step of that clock.
        p.put("board.net", b"R1 20k");
        fs::File::options().write(true).open(p.0.join("board.net")).unwrap().set_modified(at).unwrap();
        assert_eq!(s.since(&one).unwrap().changed, ["board.net"], "the value changed, and it was said that nothing did");
        // Going back takes the file away. Then a version has to hold what stood in it.
        assert!(s.back(&zero, None, "").unwrap().is_empty());
        assert_eq!(p.get("board.net"), None);
        assert!(s.all().iter().any(|v| s.bytes(v, "board.net").is_ok_and(|b| b == b"R1 20k")), "R1 20k is in no version and no longer in the folder");
    }

    /// A version that could not read a file (another program held it, as Excel does on Windows) does not know that
    /// the file was missing. Going back to it must not take the file away.
    #[cfg(unix)]
    #[test]
    fn a_file_that_could_not_be_read_then_is_not_taken_away() {
        use std::os::unix::fs::PermissionsExt;
        let p = Place::new("held");
        let s = Store::new(&p.0);
        p.put("a", b"1");
        p.put("parts list.xlsx", b"parts");
        p.put("held/log.csv", b"log");
        let may = |f: &str, mode| fs::set_permissions(p.0.join(f), fs::Permissions::from_mode(mode)).unwrap();
        may("parts list.xlsx", 0o000);
        may("held", 0o000);
        assert!(fs::File::open(p.0.join("parts list.xlsx")).is_err(), "this test needs a user who is not root");
        let v = s.save("one", "").unwrap().unwrap();
        assert_eq!((v.files.len(), v.left.len()), (1, 2), "{:?}", v.left);
        may("parts list.xlsx", 0o644);
        may("held", 0o755);
        p.put("a", b"2");
        let wrong = s.back(&v, None, "").unwrap();
        assert_eq!(p.get("a").unwrap(), b"1");
        assert_eq!((p.get("parts list.xlsx"), p.get("held/log.csv")), (Some(b"parts".to_vec()), Some(b"log".to_vec())), "they stood there then too, only unread");
        assert!(wrong.len() == 2 && wrong.iter().all(|w| w.contains("could not be read")), "{wrong:?}");
    }

    /// Two windows on one project, and both save in the same second. Each one that was told its version is saved
    /// must find it in the list.
    #[test]
    fn two_windows_that_save_at_once_both_keep_their_version() {
        use std::sync::{Arc, Barrier};
        let p = Place::new("windows");
        p.put("start", b"start");
        Store::new(&p.0).save("start", "").unwrap();
        let mut said = vec![];
        for round in 0..8 {
            let gate = Arc::new(Barrier::new(6));
            let hands: Vec<_> = (0..6)
                .map(|w| {
                    let (root, gate) = (p.0.clone(), gate.clone());
                    std::thread::spawn(move || {
                        fs::write(root.join(format!("window {w}.txt")), format!("{round}")).unwrap();
                        gate.wait();
                        Store::new(&root).save(&format!("window {w}, round {round}"), "")
                    })
                })
                .collect();
            for h in hands {
                if let Ok(Some(v)) = h.join().unwrap() {
                    said.push(v.words);
                }
            }
        }
        let have: Vec<String> = Store::new(&p.0).all().into_iter().map(|v| v.words).collect();
        let lost: Vec<&String> = said.iter().filter(|w| !have.contains(w)).collect();
        assert!(!said.is_empty() && lost.is_empty(), "{} of {} versions that were said to be saved are gone: {lost:?}", lost.len(), said.len());
    }

    /// A program that writes a file again with the same bytes (a formatter, or Save pressed twice) gives it a new
    /// moment and nothing else. That is no change, and no reason not to go back.
    #[test]
    fn a_file_written_again_with_the_same_bytes_can_still_go_back() {
        let p = Place::new("again");
        let s = Store::new(&p.0);
        p.put("a", b"1");
        let one = s.save("one", "").unwrap().unwrap();
        p.put("a", b"2");
        s.save("two", "").unwrap().unwrap();
        let f = p.0.join("a");
        let later = fs::metadata(&f).unwrap().modified().unwrap() + std::time::Duration::from_secs(60);
        p.put("a", b"2");
        fs::File::options().write(true).open(&f).unwrap().set_modified(later).unwrap();
        let wrong = s.back(&one, None, "").unwrap();
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(p.get("a").unwrap(), b"1");
    }
}
