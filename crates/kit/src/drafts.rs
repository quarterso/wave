//! Text that was typed and not saved, kept beside the settings until it is. A crash, a flat battery or a closed
//! window then costs at most the last second. Files that hold secrets are never copied here. Kernel keeps and finds
//! its editors' text itself; a window of the other apps says what is unsaved, and a [`Keeper`] does the rest.
//!
//! Two windows of one app can be open at once. Each has a mark of its own: a file beside the drafts that it keeps locked, and that
//! the system frees when the window or its program ends, however it ends. The mark stands in each draft that the window keeps. A
//! draft whose mark is locked belongs to a window that is alive, and no other window finds it, writes over it or removes it. A
//! draft without a mark, as an older version wrote it, or with one that nobody locks is what was left from last time. On a drive
//! that locks nothing no window has a mark, and all drafts are anybody's, as they were before there were marks.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use gpui::{App, Context};
use serde_json::json;
use sha2::{Digest, Sha256};

/// A text larger than this is not kept.
pub const MOST: usize = 8 * 1024 * 1024;

/// How long after a change it is kept.
const SOON: Duration = Duration::from_secs(1);

/// How long a window waits while another one changes the drafts. That takes far less than this.
const TURN: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub text: String,
    /// The file on disk is no longer the one that was being changed.
    pub moved_on: bool,
    /// The SHA-256 of what the file held when the text was kept. Empty when the draft does not say.
    was: String,
}

impl Draft {
    /// Whether the file held this text when the draft was kept.
    pub fn made_from(&self, text: &str) -> bool {
        self.was == hex(text.as_bytes())
    }

    /// Whether the text is another one than the file held. One that is not was kept only because its file was gone, and nobody typed it.
    pub fn typed(&self) -> bool {
        !self.made_from(&self.text)
    }
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn place(dir: &Path, file: &Path) -> PathBuf {
    dir.join("drafts").join(format!("{}.json", &hex(file.to_string_lossy().as_bytes())[..32]))
}

/// So many drafts of one file can stand above the first one. More than one is there only where an older one could not be read, and its
/// text not be written to a file of its own: the newer work is kept above it then, and neither takes the place of the other.
const ABOVE: usize = 9;

/// The place of the draft `n` of a file. The first one, 0, is at [`place`].
fn place_of(dir: &Path, file: &Path, n: usize) -> PathBuf {
    let first = place(dir, file);
    if n == 0 { first } else { first.with_extension(format!("{n}.json")) }
}

/// The file that a window keeps locked as long as it is alive.
fn lock_of(dir: &Path, mark: &str) -> PathBuf {
    dir.join("drafts").join(format!("{mark}.lock"))
}

/// Only such a word is a mark. It becomes a part of a path, and a draft can be changed by hand.
fn is_mark(word: &str) -> bool {
    word.len() == 32 && word.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The mark in a draft. It stands first in the file, so a large text is not read for it.
fn by(at: &Path) -> Option<String> {
    use std::io::Read;
    let mut start = Vec::new();
    File::open(at).ok()?.take(64).read_to_end(&mut start).ok()?;
    let word = std::str::from_utf8(start.strip_prefix(br#"{"by":""#)?.get(..32)?).ok()?;
    is_mark(word).then(|| word.to_string())
}

/// Whether the window with this mark is still there. A lock that nobody holds is cleared away: a mark is never used again.
fn alive(dir: &Path, mark: &str) -> bool {
    let at = lock_of(dir, mark);
    let file = match File::options().read(true).write(true).open(&at) {
        Ok(f) => f,
        // One that cannot be looked at now is left in peace. Its work is not lost, and is found when it can.
        Err(e) => return e.kind() != std::io::ErrorKind::NotFound,
    };
    match file.try_lock() {
        Err(TryLockError::WouldBlock) => true,
        Ok(()) => {
            let _ = std::fs::remove_file(&at);
            false
        }
        Err(TryLockError::Error(_)) => false,
    }
}

/// The mark of a window that is alive.
struct Mark {
    word: String,
    at: PathBuf,
    /// Open and locked until the window goes. The system closes it when the program ends.
    _held: File,
}

impl Mark {
    /// None where files cannot be locked, or no file can be made.
    fn new(dir: &Path) -> Option<Mark> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        std::fs::create_dir_all(dir.join("drafts")).ok()?;
        // Locks of windows that ended without a word.
        for old in std::fs::read_dir(dir.join("drafts")).ok()?.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|e| e == "lock")) {
            if let Some(word) = old.file_stem().and_then(|w| w.to_str()).filter(|w| is_mark(w)) {
                alive(dir, word);
            }
        }
        for _ in 0..3 {
            // A process number is used again some day, so the time is in it too.
            let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
            let word = hex(format!("{} {now} {}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)).as_bytes())[..32].to_string();
            let at = lock_of(dir, &word);
            let held = File::options().read(true).write(true).create_new(true).open(&at).ok()?;
            // It has to look alive to others. It does not when another window cleared it away just before the lock, and then there is
            // another try, nor on a drive whose locks keep nobody out.
            if held.try_lock().is_ok() && alive(dir, &word) {
                return Some(Mark { word, at, _held: held });
            }
            let _ = std::fs::remove_file(&at);
        }
        None
    }
}

impl Drop for Mark {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.at);
    }
}

/// Whose a draft is, for a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    Mine,
    /// Left from last time, or let out of the hand.
    Nobody,
    /// Of another window that is alive.
    Other,
}

/// Keeps what is in the editor now. `on_disk` is the file as it was read or saved last.
pub fn keep(dir: &Path, file: &Path, text: &str, on_disk: &str) -> std::io::Result<()> {
    keep_as(dir, file, 0, text, on_disk, None)
}

/// [`keep`] as the draft `n` of the file, with the mark of the window whose it is.
fn keep_as(dir: &Path, file: &Path, n: usize, text: &str, on_disk: &str, by: Option<&str>) -> std::io::Result<()> {
    // A link is judged by the file it leads to too (test plan C3).
    let target = std::fs::canonicalize(file).ok().map(|t| t.to_string_lossy().replace('\\', "/"));
    if quarter_settings::is_secret(&file.to_string_lossy().replace('\\', "/")) || target.is_some_and(|t| quarter_settings::is_secret(&t)) {
        return Ok(());
    }
    // One that grew too large leaves no older half of itself behind.
    if text.len() > MOST {
        let _ = std::fs::remove_file(place_of(dir, file, n));
        return Ok(());
    }
    std::fs::create_dir_all(dir.join("drafts"))?;
    write(&place_of(dir, file, n), &marked(json!({"file": file.to_string_lossy(), "was": hex(on_disk.as_bytes()), "text": text}), by))
}

/// The draft with this mark, or with none. The mark comes first, see [`by`].
fn marked(draft: serde_json::Value, by: Option<&str>) -> serde_json::Value {
    let mut out = serde_json::Map::new();
    if let Some(by) = by {
        out.insert("by".into(), json!(by));
    }
    if let serde_json::Value::Object(old) = draft {
        out.extend(old.into_iter().filter(|(k, _)| k != "by"));
    }
    serde_json::Value::Object(out)
}

/// Gives a draft another mark, or takes it away.
fn mark_as(at: &Path, by: Option<&str>) -> std::io::Result<()> {
    read(at).map_or(Ok(()), |draft| write(at, &marked(draft, by)))
}

/// A draft, whole or not at all.
fn write(at: &Path, draft: &serde_json::Value) -> std::io::Result<()> {
    let half = at.with_extension(format!("{}.tmp", std::process::id()));
    write_private(&half, draft.to_string().as_bytes())?;
    std::fs::rename(half, at)
}

fn read(at: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(at).ok()?).ok()
}

/// Gives the draft at `from` another name and mark. Nothing happens when it cannot be read.
fn move_to(dir: &Path, from: &Path, to: &Path, by: Option<&str>) -> std::io::Result<()> {
    let Some(mut draft) = read(from) else { return Ok(()) };
    draft["file"] = json!(to.to_string_lossy());
    let at = (0..=ABOVE).map(|n| place_of(dir, to, n)).find(|at| !at.exists()).ok_or_else(|| std::io::Error::other("no room for one more draft"))?;
    write(&at, &marked(draft, by))?;
    let _ = std::fs::remove_file(from);
    Ok(())
}

/// A new file that only its owner may read. The file whose text it keeps may be closed to the others on this computer, and
/// the settings folder is not closed everywhere.
fn write_private(at: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let _ = std::fs::remove_file(at);
    let mut open = std::fs::OpenOptions::new();
    open.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut open, 0o600);
    open.open(at)?.write_all(bytes)
}

/// The text is saved, or the person let go of it.
pub fn drop(dir: &Path, file: &Path) {
    let _ = std::fs::remove_file(place(dir, file));
}

/// What was not saved last time, if it differs from the file. A window with a [`Keeper`] only looks with this. What it puts on
/// the screen it takes with [`Keeper::find`], or its next [`Keeper::put`] would hold that for the work of somebody else.
/// Of several drafts of one file the newest comes first.
pub fn find(dir: &Path, file: &Path, on_disk: &str) -> Option<Draft> {
    (0..=ABOVE).rev().find_map(|n| find_at(&place_of(dir, file, n), file, on_disk))
}

fn find_at(at: &Path, file: &Path, on_disk: &str) -> Option<Draft> {
    let v = read(at)?;
    let text = v["text"].as_str()?;
    let found = differs(&v, text, file, on_disk);
    if found.is_none() {
        let _ = std::fs::remove_file(at);
    }
    found
}

/// The draft, when it is of this file and holds something else than the file.
fn differs(v: &serde_json::Value, text: &str, file: &Path, on_disk: &str) -> Option<Draft> {
    let other = text != on_disk && v["file"].as_str() == Some(&*file.to_string_lossy());
    let was = v["was"].as_str().unwrap_or_default().to_string();
    other.then(|| Draft { text: text.to_string(), moved_on: was != hex(on_disk.as_bytes()), was })
}

/// One piece of work that is in no file yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    /// The file it belongs to. Work that has no file yet has a name of its own: [`unfiled`].
    pub file: PathBuf,
    pub text: String,
    /// The file as it was read or saved last, in the same form as `text`. Empty when there is none.
    pub was: String,
}

const UNFILED: &str = "unfiled:";

/// The name of work that belongs to no file, such as a new drawing.
pub fn unfiled(name: &str) -> PathBuf {
    PathBuf::from(format!("{UNFILED}{name}"))
}

pub fn is_unfiled(file: &Path) -> bool {
    file.to_str().is_some_and(|f| f.starts_with(UNFILED))
}

/// The name of work without a file, and the number under which it waits behind newer work: 0 when it does not.
fn round(file: &Path) -> Option<(PathBuf, usize)> {
    let name = file.to_str().filter(|_| is_unfiled(file))?;
    Some(match name.rsplit_once('#') {
        Some((name, n)) => (name.into(), n.parse().ok()?),
        None => (name.into(), 0),
    })
}

/// The name of such work when it is of the run `n`: the name itself for 0.
fn of_run(name: &Path, n: usize) -> PathBuf {
    if n == 0 { name.into() } else { format!("{}#{n}", name.display()).into() }
}

/// A draft that lies there.
struct Kept {
    at: PathBuf,
    /// As it says itself, so with the number of its run.
    file: PathBuf,
    whose: Whose,
}

/// A draft of work without a file: its name and the number of its run.
struct New {
    at: PathBuf,
    name: PathBuf,
    n: usize,
    whose: Whose,
}

/// The drafts of one window.
#[derive(Default)]
pub struct Keeper {
    /// Where they are kept. None: nothing is kept, as in a test that does not ask for it.
    pub dir: Option<PathBuf>,
    /// What this window has kept or brought back, with its text.
    held: BTreeMap<PathBuf, String>,
    /// Files whose newest draft is not this window's: its text could not be read, nor put into a file of its own. Nothing is written over
    /// it and it is not dropped. What this window has for the same file is kept above it.
    stay: std::collections::BTreeSet<PathBuf>,
    waits: bool,
    /// Whether this window has a mark, or gets one with its first draft. One that is put together by hand has none.
    marked: bool,
    mark: Option<Mark>,
    /// The number under which this window keeps its work without a file, see [`round`]. 0 unless another window has that.
    run: usize,
}

impl Keeper {
    /// In the settings folder of the app, such as "Voltage".
    pub fn new(app: &str) -> Keeper {
        crate::settings::quarter_dir().map_or_else(Keeper::default, |d| Keeper::in_folder(d.join(app)))
    }

    /// The same in any folder: the drafts of this window are its own as long as it is there.
    pub fn in_folder(dir: PathBuf) -> Keeper {
        Keeper { dir: Some(dir), marked: true, ..Keeper::default() }
    }

    /// The mark of this window, made when it is needed first. Whether it can have one is decided then, and stays so.
    fn mark(&mut self, dir: &Path) -> Option<String> {
        if self.marked && self.mark.is_none() {
            self.mark = Mark::new(dir);
            self.marked = self.mark.is_some();
        }
        self.mark.as_ref().map(|m| m.word.clone())
    }

    /// Waits until no other window changes the drafts, and keeps the others out until it is dropped. On a drive that locks nothing, or
    /// when one hangs, it goes on without.
    fn turn(&self, dir: &Path) -> Option<File> {
        if !self.marked {
            return None;
        }
        let file = File::options().create(true).read(true).append(true).open(dir.join("drafts").join("turn")).ok()?;
        let begun = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Some(file),
                Err(TryLockError::WouldBlock) if begun.elapsed() < TURN => std::thread::sleep(Duration::from_millis(5)),
                Err(_) => return None,
            }
        }
    }

    fn whose(&self, dir: &Path, at: &Path) -> Whose {
        match by(at) {
            None => Whose::Nobody,
            Some(word) if self.mark.as_ref().is_some_and(|m| m.word == word) => Whose::Mine,
            Some(word) if alive(dir, &word) => Whose::Other,
            Some(_) => Whose::Nobody,
        }
    }

    /// The name under which the work is kept.
    fn name(&self, file: &Path) -> PathBuf {
        match round(file) {
            Some((name, 0)) => of_run(&name, self.run),
            _ => file.into(),
        }
    }

    /// The newest draft of this name that is not of another window.
    fn newest(&self, dir: &Path, name: &Path) -> Option<usize> {
        (0..=ABOVE).rev().find(|n| {
            let at = place_of(dir, name, *n);
            at.exists() && self.whose(dir, &at) != Whose::Other
        })
    }

    /// The newest draft of this name that this window made or took. Without a mark that is the newest one.
    fn mine(&self, dir: &Path, name: &Path) -> Option<usize> {
        if self.mark.is_none() {
            return self.newest(dir, name);
        }
        (0..=ABOVE).rev().find(|n| self.whose(dir, &place_of(dir, name, *n)) == Whose::Mine)
    }

    /// All drafts that can be read, by name.
    fn kept(&self) -> Vec<Kept> {
        let Some(dir) = self.dir.as_deref() else { return vec![] };
        let Ok(all) = std::fs::read_dir(dir.join("drafts")) else { return vec![] };
        let mut kept: Vec<Kept> = all
            .flatten()
            .map(|f| f.path())
            .filter(|at| at.extension().is_some_and(|e| e == "json"))
            .filter_map(|at| {
                let file = PathBuf::from(read(&at)?["file"].as_str()?);
                Some(Kept { whose: self.whose(dir, &at), file, at })
            })
            .collect();
        kept.sort_by(|a, b| (&a.file, &a.at).cmp(&(&b.file, &b.at)));
        kept
    }

    /// Those of work without a file.
    fn new_work(&self) -> Vec<New> {
        let of = |k: Kept| round(&k.file).map(|(name, n)| New { at: k.at, name, n, whose: k.whose });
        self.kept().into_iter().filter_map(of).collect()
    }

    /// Whether this window has work without a file, so that the number of its run stays.
    fn holds_new(&self) -> bool {
        self.held.keys().any(|f| round(f).is_some_and(|r| r.1 == 0))
    }

    /// What was not saved last time. From now on it is this window's, and goes once it is saved or let go. Of work that has no
    /// file the newest comes first. What waits behind it comes when that is saved, all of one run together: a drawing never
    /// comes back with the limits of another one. What another window that is alive has is not found.
    pub fn find(&mut self, file: &Path, on_disk: &str) -> Option<Draft> {
        let dir = self.dir.clone()?;
        let _turn = self.turn(&dir);
        if round(file).is_some_and(|r| r.1 == 0) {
            self.take_run(&dir)?;
        }
        let name = self.name(file);
        let found = (0..=ABOVE).rev().map(|n| place_of(&dir, &name, n)).filter(|at| self.whose(&dir, at) != Whose::Other).find_map(|at| Some((find_at(&at, &name, on_disk)?, at)));
        let Some((draft, at)) = found else {
            // Another window works on this file. A save here does not remove what that one keeps, also when it is gone by then.
            if !is_unfiled(file) && (0..=ABOVE).any(|n| self.whose(&dir, &place_of(&dir, &name, n)) == Whose::Other) {
                self.stay.insert(file.into());
            }
            return None;
        };
        if self.whose(&dir, &at) != Whose::Mine
            && let Some(by) = self.mark(&dir)
        {
            // On a full disk it stays as it is, and is found once more the next time.
            let _ = mark_as(&at, Some(&by));
        }
        self.stay.remove(file);
        self.held.insert(file.to_path_buf(), draft.text.clone());
        Some(draft)
    }

    /// What [`Keeper::find`] would bring back, without taking it: it stays what it is, and this window may not let go of it. Work without
    /// a file is looked for in the run of this window, or else under its plain name, and not in the runs that wait behind it.
    pub fn look(&self, file: &Path, on_disk: &str) -> Option<Draft> {
        let dir = self.dir.as_deref()?;
        let own = self.name(file);
        let name = if self.holds_new() || self.mine(dir, &own).is_some() { own } else { file.to_path_buf() };
        (0..=ABOVE).rev().map(|n| place_of(dir, &name, n)).filter(|at| self.whose(dir, at) != Whose::Other).find_map(|at| {
            let v = read(&at)?;
            differs(&v, v["text"].as_str()?, &name, on_disk)
        })
    }

    /// Chooses the run whose work without a file comes back, unless this window has such work already, and makes all of that run its own.
    /// None: it could not be moved.
    fn take_run(&mut self, dir: &Path) -> Option<()> {
        if self.holds_new() {
            return Some(());
        }
        let all = self.new_work();
        // Chosen before, and not all of it was asked for yet.
        if all.iter().any(|k| k.n == self.run && k.whose == Whose::Mine) {
            return Some(());
        }
        let free: Vec<&New> = all.iter().filter(|k| k.whose != Whose::Other).collect();
        let Some(last) = free.iter().map(|k| k.n).max() else { return Some(()) };
        let run = if free.iter().any(|k| k.n == 0) { 0 } else { last };
        // It has its plain names again, unless another window works under those.
        let to = if all.iter().any(|k| k.n == 0) { run } else { 0 };
        let by = self.mark(dir);
        self.run = to;
        for k in free.iter().filter(|k| k.n == run) {
            if to != run {
                move_to(dir, &k.at, &of_run(&k.name, to), by.as_deref()).ok()?;
            } else if k.whose != Whose::Mine && by.is_some() {
                let _ = mark_as(&k.at, by.as_deref());
            }
        }
        Some(())
    }

    /// `now` is all that is unsaved. What was kept before and is no longer in it goes.
    pub fn put(&mut self, now: Vec<Work>) {
        let Some(dir) = self.dir.clone() else { return };
        if now.is_empty() && self.held.is_empty() {
            return;
        }
        let _turn = self.turn(&dir);
        let gone: Vec<PathBuf> = self.held.keys().filter(|file| !now.iter().any(|w| &w.file == *file)).cloned().collect();
        for file in gone {
            self.let_go(&dir, &file);
        }
        for w in now {
            // Written only when it is another text, so what a restored draft was made from stays known.
            if self.held.get(&w.file) == Some(&w.text) && self.mine(&dir, &self.name(&w.file)).is_some() {
                continue;
            }
            if self.write_down(&dir, &w) {
                self.held.insert(w.file, w.text);
            }
        }
    }

    /// Keeps this work in the place of what this window kept of the same file, or above a draft that has to stay. False: it could not.
    fn write_down(&mut self, dir: &Path, w: &Work) -> bool {
        let by = self.mark(dir);
        if !self.make_room(dir, &w.file) {
            return false;
        }
        let name = self.name(&w.file);
        let Some(n) = self.place_for(dir, &w.file, &name) else { return false };
        if keep_as(dir, &name, n, &w.text, &w.was, by.as_deref()).is_err() {
            return false;
        }
        if place_of(dir, &name, n).exists() {
            self.stay.remove(&w.file);
        } else if n > 0 {
            // Too large, so it is not kept, and what stands below is the newest again.
            self.stay.insert(w.file.clone());
        }
        true
    }

    /// Which draft of the name this window writes: its own, or a new one above all that it may not write over.
    fn place_for(&self, dir: &Path, file: &Path, name: &Path) -> Option<usize> {
        if !self.stay.contains(file)
            && let Some(n) = self.mine(dir, name)
        {
            return Some(n);
        }
        let from = self.newest(dir, name).map_or(0, |n| n + 1);
        (from..=ABOVE).find(|n| !place_of(dir, name, *n).exists())
    }

    /// The newest draft of this file goes, unless it has to stay. Any other is not this window's, and stays.
    fn let_go(&mut self, dir: &Path, file: &Path) {
        self.held.remove(file);
        if self.stay.contains(file) {
            return;
        }
        let name = self.name(file);
        let Some(n) = self.mine(dir, &name).or_else(|| self.newest(dir, &name)) else { return };
        let _ = std::fs::remove_file(place_of(dir, &name, n));
        if n > 0 || (0..=ABOVE).any(|other| other != n && place_of(dir, &name, other).exists()) {
            self.stay.insert(file.into());
        }
    }

    /// Every new drawing has the same name. Work of an earlier run that this window did not bring back, as when it was started
    /// with a file, is not written over: it waits behind the new one. Where another window that is alive has the plain names, this one
    /// gets a number for its own. False: that could not be done, and it stays as it is.
    fn make_room(&mut self, dir: &Path, file: &Path) -> bool {
        if !is_unfiled(file) || self.held.contains_key(file) {
            return true;
        }
        let all = self.new_work();
        let next = 1 + all.iter().map(|k| k.n).max().unwrap_or(0);
        if !self.holds_new() {
            self.run = if all.iter().any(|k| k.n == 0 && k.whose == Whose::Other) { next } else { 0 };
        }
        let mut old = all.iter().filter(|k| k.n == self.run && k.whose != Whose::Other && !self.held.contains_key(&k.name));
        old.all(|k| move_to(dir, &k.at, &of_run(&k.name, next), None).is_ok())
    }

    /// Whether this window has shown this work or made it, so that it may let go of it.
    pub fn holds(&self, file: &Path) -> bool {
        self.held.contains_key(file)
    }

    /// Saved, or let go: at once, so that opening the file again does not bring it back. Work without a file goes only when it
    /// is this window's: that of an earlier run, which nobody has seen yet, stays.
    pub fn done(&mut self, file: &Path) {
        if !self.held.contains_key(file) && is_unfiled(file) {
            return;
        }
        match self.dir.clone() {
            Some(dir) => {
                let _turn = self.turn(&dir);
                self.let_go(&dir, file);
            }
            None => _ = self.held.remove(file),
        }
    }

    /// The page of this work goes and the person was not asked, as when a reading is stopped: it is kept for the next time
    /// that its file is opened, in any window, and is no more this window's to drop.
    pub fn leave(&mut self, w: Work) {
        let Some(dir) = self.dir.clone() else { return };
        let _turn = self.turn(&dir);
        if self.held.get(&w.file) != Some(&w.text) {
            self.write_down(&dir, &w);
        }
        if self.mark.is_some() && !self.stay.contains(&w.file) {
            let name = self.name(&w.file);
            if let Some(n) = self.mine(&dir, &name) {
                let _ = mark_as(&place_of(&dir, &name, n), None);
            }
        }
        self.held.remove(&w.file);
    }

    /// What was found cannot be read by the app any more. Its text goes into a text file of its own, for the person to look
    /// into, and is no more this window's to drop. The path of that file, or None when it could not be written: then the
    /// draft stays, and what this window has for the same file is kept beside it. That is found first the next time, and the draft
    /// again when it is saved or let go.
    pub fn unread(&mut self, file: &Path) -> Option<PathBuf> {
        let dir = self.dir.clone();
        let _turn = dir.as_ref().and_then(|d| self.turn(d));
        let to = self.as_text(file);
        // Work without a file has room beside it.
        if !is_unfiled(file) && dir.as_ref().is_some_and(|d| self.newest(d, file).is_some()) {
            self.stay.insert(file.into());
        } else {
            self.stay.remove(file);
        }
        to
    }

    fn as_text(&mut self, file: &Path) -> Option<PathBuf> {
        let dir = self.dir.clone()?;
        self.held.remove(file);
        let name = self.name(file);
        let at = place_of(&dir, &name, self.mine(&dir, &name).or_else(|| self.newest(&dir, &name))?);
        let draft = read(&at)?;
        let to = (1..).map(|n| place(&dir, &name).with_extension(format!("{n}.txt"))).find(|f| !f.exists())?;
        if write_private(&to, draft["text"].as_str()?.as_bytes()).is_err() {
            // On a full disk a part of it can be there.
            let _ = std::fs::remove_file(&to);
            return None;
        }
        let _ = std::fs::remove_file(at);
        Some(to)
    }

    /// Don't save: all that this window kept goes.
    pub fn forget(&mut self) {
        let held = std::mem::take(&mut self.held);
        let Some(dir) = self.dir.clone().filter(|_| !held.is_empty()) else { return };
        let _turn = self.turn(&dir);
        for file in held.into_keys() {
            self.let_go(&dir, &file);
        }
    }

    /// The names of all work that was not saved, from this run or an earlier one. That of another window which is alive is not in it.
    pub fn left(&self) -> Vec<PathBuf> {
        let own = |k: Kept| match round(&k.file) {
            // Its own work has the name that this window gave it.
            Some((name, n)) if n == self.run && k.whose == Whose::Mine => name,
            _ => k.file,
        };
        let mut files: Vec<PathBuf> = self.kept().into_iter().filter(|k| k.whose != Whose::Other).map(own).collect();
        files.sort();
        // A file can have more than one, see `ABOVE`.
        files.dedup();
        files
    }
}

/// What is said when unsaved work came back, and whether it is good news.
pub fn said(what: &str, moved_on: bool) -> (String, bool) {
    if moved_on {
        (format!("What you had not saved in {what} is back. The file changed on disk since then, so look before you save."), false)
    } else {
        (format!("What you had not saved in {what} is back. It is not saved yet."), true)
    }
}

/// Said at the start: the files that have unsaved work, which comes back when they are opened. None when there is none.
pub fn waiting(left: &[PathBuf]) -> Option<String> {
    let names: Vec<String> = left
        .iter()
        .filter(|f| !is_unfiled(f) && f.parent().is_some_and(Path::is_dir))
        .map(|f| f.display().to_string())
        .collect();
    (!names.is_empty()).then(|| format!("Not saved last time: {}. Open it to get it back.", names.join(", ")))
}

/// Said at a start with a file, when work of an earlier run that is in no file yet waits. A start without a file brings it back.
pub fn unfiled_waits(app: &str, left: &[PathBuf]) -> Option<String> {
    left.iter().any(|f| is_unfiled(f)).then(|| format!("New work from last time that is in no file yet is kept. Start {app} without a file to get it back."))
}

/// Call once, when the window is made. After a change, and at most once a second, `work` says what is unsaved, and
/// that is kept.
pub fn follow<T: 'static>(cx: &mut Context<T>, keeper: fn(&mut T) -> &mut Keeper, work: fn(&T, &App) -> Vec<Work>) {
    cx.observe_self(move |this, cx| {
        let k = keeper(this);
        if k.dir.is_none() || std::mem::replace(&mut k.waits, true) {
            return;
        }
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SOON).await;
            this.update(cx, |t, cx| {
                let now = work(t, cx);
                let k = keeper(t);
                k.waits = false;
                k.put(now);
            })
            .ok();
        })
        .detach();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_not_saved_comes_back_once() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = Path::new("/work/a.c");
        assert_eq!(find(&d, f, "x"), None);
        keep(&d, f, "new text", "old").unwrap();
        assert_eq!(find(&d, f, "old"), Some(Draft { text: "new text".into(), moved_on: false, was: hex(b"old") }));
        assert_eq!(find(&d, f, "someone else's"), Some(Draft { text: "new text".into(), moved_on: true, was: hex(b"old") }));
        assert_eq!(find(&d, Path::new("/work/b.c"), "old"), None);
        assert_eq!(find(&d, f, "new text"), None, "it was saved after all");
        assert_eq!(find(&d, f, "old"), None, "and so it is gone");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A text that is kept because its file was gone is told from one that somebody typed. A draft that does not say counts as typed.
    #[test]
    fn a_draft_knows_whether_anything_was_typed() {
        let d = empty("typed");
        let f = Path::new("/work/a.asc");
        for (text, was, typed) in [("as it was", "as it was", false), ("changed", "as it was", true), ("new", "", true)] {
            keep(&d, f, text, was).unwrap();
            let found = find(&d, f, "of another program").unwrap();
            assert_eq!((found.typed(), found.made_from(was), found.moved_on), (typed, true, true), "{text}");
        }
        write(&place(&d, f), &json!({"file": "/work/a.asc", "text": "an hour of work"})).unwrap();
        let found = find(&d, f, "of another program").unwrap();
        assert!(found.typed() && found.moved_on);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_draft_is_closed_to_the_other_people_of_this_computer() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("quarter-drafts-closed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = Path::new("/work/a.c");
        for text in ["one", "two"] {
            keep(&d, f, text, "old").unwrap();
            assert_eq!(std::fs::metadata(place(&d, f)).unwrap().permissions().mode() & 0o077, 0);
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_window_keeps_what_is_unsaved_and_drops_the_rest() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-keeper-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut k = Keeper { dir: Some(d.clone()), ..Keeper::default() };
        let (f, new) = (d.join("a.part"), unfiled("part"));
        let work = |file: &Path, text: &str| Work { file: file.into(), text: text.into(), was: "old".into() };
        k.put(vec![work(&f, "typed"), work(&new, "new")]);
        assert_eq!(k.left().len(), 2);
        assert!(waiting(&k.left()).is_some_and(|t| t.contains("a.part") && !t.contains("unfiled")));
        k.put(vec![work(&new, "new")]);
        assert_eq!(k.left(), [new.clone()], "what was saved is gone");
        // Another window finds it, and once it is done it stays gone.
        let mut next = Keeper { dir: Some(d.clone()), ..Keeper::default() };
        assert_eq!(next.find(&new, "old"), Some(Draft { text: "new".into(), moved_on: false, was: hex(b"old") }));
        next.leave(work(&new, "newer"));
        next.put(vec![]);
        next.forget();
        assert_eq!(next.find(&new, "old").map(|d| d.text).as_deref(), Some("newer"), "nobody let go of it");
        next.done(&new);
        assert_eq!(next.left(), Vec::<PathBuf>::new());
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A new drawing was never saved and the app crashed. The next start is with a file, so nothing brings the drawing back, and
    /// there each save removed it and each other new drawing was written over it.
    #[test]
    fn new_work_that_nobody_brought_back_is_not_lost() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-behind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let window = || Keeper { dir: Some(d.clone()), ..Keeper::default() };
        let new = unfiled("drawing");
        let work = |text: &str| Work { file: new.clone(), text: text.into(), was: "empty".into() };
        let got = |k: &mut Keeper| k.find(&new, "empty").map(|d| (d.text, d.moved_on));
        let limits = unfiled("limits");
        window().put(vec![work("first"), Work { file: limits.clone(), text: "of the first".into(), was: String::new() }]);
        let mut second = window();
        second.done(&new);
        assert_eq!(second.left(), [new.clone(), limits.clone()], "a save of something else let go of it");
        assert!(unfiled_waits("Voltage", &second.left()).is_some());
        second.put(vec![work("second")]);
        second.put(vec![work("second, longer")]);
        window().leave(work("third"));
        // They come back one after the other, the newest first, and each goes when it is saved.
        for text in ["third", "second, longer", "first"] {
            let mut next = window();
            assert_eq!(got(&mut next), Some((text.to_string(), false)));
            assert_eq!(next.find(&limits, "").map(|d| d.text).as_deref(), (text == "first").then_some("of the first"), "the limits came with {text}");
            next.done(&new);
            next.done(&limits);
        }
        assert_eq!(got(&mut window()), None);
        assert_eq!((window().left(), unfiled_waits("Voltage", &[])), (vec![], None));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// With no room for the text file the draft stays whole: what is typed meanwhile does not take its place.
    #[cfg(unix)]
    #[test]
    fn a_draft_whose_text_could_not_be_written_is_not_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("quarter-drafts-stay-{}", std::process::id()));
        let f = d.join("a.csv");
        keep(&d, &f, "all of it", "").unwrap();
        let rights = |m| std::fs::set_permissions(d.join("drafts"), std::fs::Permissions::from_mode(m)).unwrap();
        let mut k = Keeper { dir: Some(d.clone()), ..Keeper::default() };
        rights(0o500);
        assert_eq!(k.unread(&f), None);
        rights(0o700);
        k.put(vec![Work { file: f.clone(), text: "a part of it".into(), was: String::new() }]);
        k.put(vec![]);
        k.done(&f);
        assert_eq!(find(&d, &f, "").unwrap().text, "all of it");
        // Now there is room: the text goes into its file, and what is typed is kept again.
        assert_eq!(std::fs::read_to_string(k.unread(&f).unwrap()).unwrap(), "all of it");
        k.put(vec![Work { file: f.clone(), text: "new".into(), was: String::new() }]);
        assert_eq!(find(&d, &f, "").unwrap().text, "new");
        let _ = std::fs::remove_dir_all(d);
    }

    /// An old draft that cannot be read stayed, as there was no room for its text, and from then on nothing that was typed in the same file
    /// was kept: a crash took all of it. Now both are kept, and both are found again.
    #[test]
    fn new_work_is_kept_beside_a_draft_that_has_to_stay() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-beside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let f = d.join("amp.asc");
        let work = |text: &str| vec![Work { file: f.clone(), text: text.into(), was: "disk".into() }];
        let window = || Keeper { dir: Some(d.clone()), ..Keeper::default() };
        keep(&d, &f, "of another version", "disk").unwrap();
        let mut k = window();
        // What `unread` does when the text file could not be written.
        k.stay.insert(f.clone());
        k.put(work("an hour"));
        k.put(work("two hours"));
        // Too large to be kept: the old one is not touched for it.
        k.put(work(&"x".repeat(MOST + 1)));
        k.put(work("three hours"));
        // The app stops. The next window finds the newest work first, and one name for both.
        let mut next = window();
        assert_eq!(next.left(), [f.clone()]);
        assert_eq!(next.find(&f, "disk"), Some(Draft { text: "three hours".into(), moved_on: false, was: hex(b"disk") }));
        next.put(work("four hours"));
        next.done(&f);
        next.put(vec![]);
        next.forget();
        // It was saved. The old one is there still, and what comes now does not take its place.
        next.put(work("five hours"));
        next.leave(work("six hours").remove(0));
        let mut last = window();
        assert_eq!(last.find(&f, "disk").map(|d| d.text).as_deref(), Some("six hours"));
        last.done(&f);
        assert_eq!(last.find(&f, "disk").map(|d| d.text).as_deref(), Some("of another version"));
        assert_eq!(std::fs::read_to_string(last.unread(&f).unwrap()).unwrap(), "of another version");
        assert_eq!(last.left(), Vec::<PathBuf>::new());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_draft_that_cannot_be_read_any_more_is_kept_as_text() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut k = Keeper { dir: Some(d.clone()), ..Keeper::default() };
        let f = d.join("a.plane");
        assert_eq!(k.unread(&f), None);
        k.put(vec![Work { file: f.clone(), text: "an hour of work".into(), was: "old".into() }]);
        let to = k.unread(&f).unwrap();
        k.put(vec![]);
        assert_eq!(std::fs::read_to_string(to).unwrap(), "an hour of work");
        assert_eq!(k.left(), Vec::<PathBuf>::new());
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn a_link_to_a_secret_is_not_copied() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("p")).unwrap();
        std::fs::write(d.join("p/.env"), "KEY=1\n").unwrap();
        std::os::unix::fs::symlink(d.join("p/.env"), d.join("p/notes.txt")).unwrap();
        keep(&d.join("data"), &d.join("p/notes.txt"), "KEY=2\n", "KEY=1\n").unwrap();
        assert!(!d.join("data/drafts").exists(), "the text of .env was copied through a link to it");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn secrets_are_never_copied() {
        let d = std::env::temp_dir().join(format!("quarter-drafts-secret-{}", std::process::id()));
        for f in ["/a/.env", "/a/.env.local", "/a/server.key", "/a/credentials.json", "/a/id_rsa"] {
            keep(&d, Path::new(f), "KEY=1", "").unwrap();
            assert_eq!(find(&d, Path::new(f), ""), None, "{f}");
        }
        assert!(!d.exists());
    }

    // Windows of one app that are open at once. `in_folder` is what `new` makes, and `std::mem::drop` is the end of a window.

    fn empty(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-drafts-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn new(name: &str, text: &str) -> Work {
        Work { file: unfiled(name), text: text.into(), was: String::new() }
    }

    fn text(k: &mut Keeper, file: &Path) -> Option<String> {
        k.find(file, "").map(|d| d.text)
    }

    fn files(d: &Path, ending: &str) -> usize {
        std::fs::read_dir(d.join("drafts")).map_or(0, |all| all.flatten().filter(|f| f.path().extension().is_some_and(|e| e == ending)).count())
    }

    /// The window ends as in a crash: its lock file stays, and nobody holds it.
    fn crash(k: Keeper) {
        let at = k.mark.as_ref().expect("it kept something, so it has a mark").at.clone();
        std::mem::drop(k);
        File::create(at).unwrap();
    }

    /// The second window took the drawing of the first one for one of last time, wrote its own over it, and the first did not write
    /// again, as its text was the same. A power cut then took an hour of work.
    #[test]
    fn two_windows_that_are_open_keep_their_new_work_apart() {
        let d = empty("two");
        let drawing = unfiled("drawing");
        let (mut a, mut b) = (Keeper::in_folder(d.clone()), Keeper::in_folder(d.clone()));
        a.put(vec![new("drawing", "first")]);
        assert_eq!(b.left(), Vec::<PathBuf>::new(), "it is not from last time");
        assert_eq!(text(&mut b, &drawing), None);
        b.put(vec![new("drawing", "second")]);
        a.put(vec![new("drawing", "first")]);
        assert_eq!((a.left(), b.left()), (vec![drawing.clone()], vec![drawing.clone()]), "each has its own, under the name that it gave");
        crash(a);
        crash(b);
        let mut next = Keeper::in_folder(d.clone());
        let mut back = vec![];
        while let Some(t) = text(&mut next, &drawing) {
            back.push(t);
            next.done(&drawing);
        }
        back.sort();
        assert_eq!(back, ["first", "second"]);
        assert_eq!(files(&d, "json"), 0);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn dont_save_in_one_window_leaves_the_work_of_the_other() {
        let d = empty("dont-save");
        let drawing = unfiled("drawing");
        let (mut a, mut b) = (Keeper::in_folder(d.clone()), Keeper::in_folder(d.clone()));
        a.put(vec![new("drawing", "first"), new("limits", "of the first")]);
        text(&mut b, &drawing);
        b.forget();
        b.put(vec![new("drawing", "second")]);
        b.put(vec![]);
        b.put(vec![new("drawing", "third")]);
        b.done(&drawing);
        b.put(vec![new("drawing", "fourth")]);
        b.forget();
        crash(a);
        let mut next = Keeper::in_folder(d.clone());
        assert_eq!(text(&mut next, &drawing).as_deref(), Some("first"));
        assert_eq!(text(&mut next, &unfiled("limits")).as_deref(), Some("of the first"));
        assert_eq!(files(&d, "json"), 2);
        std::fs::remove_dir_all(d).unwrap();
    }

    /// One window is alive and has the plain names. Another one crashed: its drawing and its limits come back together, with nothing
    /// of the first window among them, and a third start does not get them a second time.
    #[test]
    fn work_of_a_crash_comes_back_whole_beside_a_window_that_is_alive() {
        let d = empty("whole");
        let (drawing, limits) = (unfiled("drawing"), unfiled("limits"));
        let (mut a, mut b) = (Keeper::in_folder(d.clone()), Keeper::in_folder(d.clone()));
        a.put(vec![new("drawing", "first")]);
        b.put(vec![new("drawing", "second"), new("limits", "of the second")]);
        a.put(vec![new("drawing", "first"), new("lab table", "of the first")]);
        crash(b);
        let mut c = Keeper::in_folder(d.clone());
        assert_eq!(c.look(&drawing, ""), None, "looked at under its plain name, which is that of the first window");
        assert_eq!(text(&mut c, &drawing).as_deref(), Some("second"));
        assert_eq!(c.look(&limits, "").map(|d| d.text).as_deref(), Some("of the second"));
        assert_eq!(c.left(), [drawing.clone(), limits.clone()]);
        let mut e = Keeper::in_folder(d.clone());
        assert_eq!((text(&mut e, &drawing), text(&mut e, &limits), e.left()), (None, None, vec![]));
        assert_eq!(text(&mut c, &limits).as_deref(), Some("of the second"));
        assert_eq!(text(&mut c, &unfiled("lab table")), None, "that is of the first window");
        c.put(vec![new("drawing", "second, longer"), new("limits", "of the second")]);
        c.done(&drawing);
        c.done(&limits);
        assert_eq!(a.left(), [drawing.clone(), unfiled("lab table")]);
        assert_eq!(files(&d, "json"), 2);
        std::fs::remove_dir_all(d).unwrap();
    }

    /// The same file is open in two windows. A save in one does not remove what is typed in the other, also when that has crashed by then.
    #[test]
    fn two_windows_keep_what_is_typed_in_the_same_file() {
        let d = empty("same-file");
        let f = d.join("amp.asc");
        let typed = |text: &str| Work { file: f.clone(), text: text.into(), was: "disk".into() };
        let (mut a, mut b) = (Keeper::in_folder(d.clone()), Keeper::in_folder(d.clone()));
        a.put(vec![typed("in the first")]);
        assert_eq!(b.find(&f, "disk"), None);
        b.done(&f);
        b.put(vec![typed("in the second")]);
        b.put(vec![typed("in the second, longer")]);
        b.done(&f);
        crash(a);
        b.done(&f);
        b.put(vec![typed("once more")]);
        b.put(vec![]);
        let mut next = Keeper::in_folder(d.clone());
        assert_eq!(next.left(), [f.clone()]);
        assert_eq!(next.find(&f, "saved by the second"), Some(Draft { text: "in the first".into(), moved_on: true, was: hex(b"disk") }));
        next.done(&f);
        assert_eq!((next.find(&f, "disk"), files(&d, "json")), (None, 0));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Drafts of a version that knew no marks are found, and are this window's from then on.
    #[test]
    fn a_draft_of_an_older_version_is_found_and_taken() {
        let d = empty("older");
        let (drawing, f) = (unfiled("drawing"), d.join("amp.asc"));
        keep(&d, &drawing, "an hour of work", "").unwrap();
        keep(&d, &unfiled("drawing#1"), "of the day before", "").unwrap();
        keep(&d, &f, "typed", "disk").unwrap();
        let mut k = Keeper::in_folder(d.clone());
        assert_eq!(k.left(), [f.clone(), drawing.clone(), unfiled("drawing#1")]);
        assert_eq!(text(&mut k, &drawing).as_deref(), Some("an hour of work"));
        assert_eq!(k.find(&f, "disk"), Some(Draft { text: "typed".into(), moved_on: false, was: hex(b"disk") }), "what it was made from stays known");
        assert!(by(&place(&d, &drawing)).is_some() && by(&place(&d, &f)).is_some());
        // A window that comes now gets only what still waits.
        let mut next = Keeper::in_folder(d.clone());
        assert_eq!((next.find(&f, "disk"), text(&mut next, &drawing).as_deref()), (None, Some("of the day before")));
        // The first one ends without a save, and all of it is there for the next.
        crash(k);
        assert_eq!(text(&mut Keeper::in_folder(d.clone()), &drawing).as_deref(), Some("an hour of work"));
        assert_eq!(next.left(), [f, drawing], "one name for its own and for what waits");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A page that goes leaves its text for whoever opens the file next, also in another window.
    #[test]
    fn what_a_page_leaves_is_nobodys() {
        let d = empty("leave");
        let f = d.join("limits.txt");
        let typed = || Work { file: f.clone(), text: "typed".into(), was: String::new() };
        let (mut a, mut b) = (Keeper::in_folder(d.clone()), Keeper::in_folder(d.clone()));
        a.put(vec![typed()]);
        assert_eq!(text(&mut b, &f), None);
        a.leave(typed());
        a.put(vec![]);
        assert_eq!(text(&mut b, &f).as_deref(), Some("typed"));
        assert_eq!(text(&mut a, &f), None, "it is of the second window now");
        b.done(&f);
        a.leave(typed());
        assert_eq!(text(&mut a, &f).as_deref(), Some("typed"), "the same window opens the file again");
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Text that cannot be read goes to a file of its own from the draft of this window, and not from that of another one.
    #[test]
    fn only_the_own_draft_is_put_aside_as_text() {
        let d = empty("aside");
        let f = d.join("a.plane");
        let (mut a, mut b) = (Keeper::in_folder(d.clone()), Keeper::in_folder(d.clone()));
        b.put(vec![Work { file: f.clone(), text: "of the second".into(), was: String::new() }]);
        a.put(vec![Work { file: f.clone(), text: "of the first".into(), was: String::new() }]);
        assert_eq!(std::fs::read_to_string(b.unread(&f).unwrap()).unwrap(), "of the second");
        assert_eq!((files(&d, "json"), a.left()), (1, vec![f.clone()]));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// A window without a mark, as on a drive that locks nothing, takes what it finds, but nothing of a window that has one.
    #[test]
    fn a_window_without_a_mark_leaves_a_living_one_in_peace() {
        let d = empty("no-mark");
        let drawing = unfiled("drawing");
        let mut a = Keeper::in_folder(d.clone());
        a.put(vec![new("drawing", "first")]);
        let mut plain = Keeper { dir: Some(d.clone()), ..Keeper::default() };
        assert_eq!(text(&mut plain, &drawing), None);
        plain.put(vec![new("drawing", "second")]);
        plain.put(vec![new("drawing", "second, longer")]);
        plain.forget();
        crash(a);
        assert_eq!(text(&mut plain, &drawing).as_deref(), Some("first"));
        assert_eq!(files(&d, "json"), 1);
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_mark_is_new_each_time_and_a_dead_one_is_cleared_away() {
        let d = empty("marks");
        let (a, b) = (Mark::new(&d).unwrap(), Mark::new(&d).unwrap());
        assert!(a.word != b.word && is_mark(&a.word) && alive(&d, &a.word) && alive(&d, &b.word), "two windows of one process");
        let (dead, at) = (a.word.clone(), a.at.clone());
        std::mem::drop(a);
        assert!(!at.exists() && !alive(&d, &dead));
        // After a crash the file is still there. The next window clears it, and leaves the one that is alive.
        std::fs::write(&at, "").unwrap();
        std::fs::write(d.join("drafts/notes.lock"), "").unwrap();
        let c = Mark::new(&d).unwrap();
        assert!(!at.exists() && alive(&d, &b.word) && alive(&d, &c.word) && d.join("drafts/notes.lock").exists());
        std::fs::remove_dir_all(d).unwrap();
    }

    /// The mark becomes a part of a path, so what somebody wrote into a draft by hand is no mark.
    #[test]
    fn a_mark_is_read_from_the_start_of_a_draft_and_only_when_it_is_one() {
        let d = empty("by");
        std::fs::create_dir_all(&d).unwrap();
        let (at, word) = (d.join("x.json"), "0123456789abcdef0123456789abcdef");
        write(&at, &marked(json!({"file": "/a", "was": "", "text": "x".repeat(100_000)}), Some(word))).unwrap();
        assert_eq!(by(&at).as_deref(), Some(word));
        mark_as(&at, None).unwrap();
        assert_eq!((by(&at), read(&at).unwrap()["text"].as_str().map(str::len)), (None, Some(100_000)));
        for text in ["", "{", r#"{"by":"#, r#"{"by":"short"}"#, r#"{"by":"../../../../../../../../../../a"}"#, r#"{"file":"/a","text":""}"#] {
            std::fs::write(&at, text).unwrap();
            assert_eq!(by(&at), None, "{text}");
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Not a test of its own: the other window of the next one, in a process of its own.
    #[test]
    fn a_window_in_another_process() {
        let Some(d) = std::env::var_os("QUARTER_TEST_DRAFTS") else { return };
        let mut k = Keeper::in_folder(d.into());
        k.put(vec![new("drawing", "an hour of work")]);
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn the_system_frees_the_mark_of_a_window_that_is_killed() {
        let d = empty("killed");
        let drawing = unfiled("drawing");
        let mut other = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "drafts::tests::a_window_in_another_process"])
            .env("QUARTER_TEST_DRAFTS", &d)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let until = Instant::now() + Duration::from_secs(30);
        while files(&d, "json") == 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(10));
        }
        let (kept, while_alive) = (files(&d, "json"), text(&mut Keeper::in_folder(d.clone()), &drawing));
        other.kill().unwrap();
        other.wait().unwrap();
        assert_eq!((kept, while_alive), (1, None), "it belongs to a window that is alive");
        // Windows may take a moment to let go of the locks of a process that ended.
        let mut back = None;
        while back.is_none() && Instant::now() < until {
            back = text(&mut Keeper::in_folder(d.clone()), &drawing);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(back.as_deref(), Some("an hour of work"));
        std::fs::remove_dir_all(d).unwrap();
    }
}
