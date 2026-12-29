//! The files that an answer rests on. When one of them changes on disk the answer is no longer about it: it is taken away at
//! once, and the files are read again as soon as nobody is writing them any more.
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// How often a window looks, also while another one is in front: an editor beside the app is the usual case. One look asks for the time and the size of each file and reads none of them.
pub const EVERY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Changed,
    Gone,
    Back,
}

/// A file, and its time and size at one moment. None: it was not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub path: PathBuf,
    pub stamp: Option<(SystemTime, u64)>,
}

impl Seen {
    fn now(path: &Path) -> Seen {
        Seen { path: path.into(), stamp: std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len()))) }
    }
}

/// What is different between two looks at the same files.
pub fn moved(was: &[Seen], now: &[Seen]) -> Vec<(PathBuf, Moved)> {
    was.iter().filter_map(|w| {
        let n = now.iter().find(|n| n.path == w.path)?;
        let how = match (w.stamp, n.stamp) {
            (a, b) if a == b => return None,
            (Some(_), None) => Moved::Gone,
            (None, Some(_)) => Moved::Back,
            _ => Moved::Changed,
        };
        Some((w.path.clone(), how))
    }).collect()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Look {
    /// The answer still belongs to these files.
    Same,
    /// Something changed and may still be written. The answer goes, and nothing is read yet.
    Moving(Vec<(PathBuf, Moved)>),
    /// Nothing moved since the last look: read the files again now. The list is empty when they are as they were at first.
    Settled(Vec<(PathBuf, Moved)>),
}

/// The files behind the answer on the screen.
#[derive(Debug, Clone, Default)]
pub struct Inputs {
    seen: Vec<Seen>,
    waiting: Option<Vec<Seen>>,
}

impl Inputs {
    /// Of files that are about to be read. A change while they are read is then seen as one. A file that is not there may be
    /// named too: it counts when it appears.
    pub fn of<P: AsRef<Path>>(files: impl IntoIterator<Item = P>) -> Inputs {
        let mut seen: Vec<Seen> = vec![];
        for f in files {
            if seen.iter().all(|s| s.path != f.as_ref()) {
                seen.push(Seen::now(f.as_ref()));
            }
        }
        Inputs { seen, waiting: None }
    }

    /// The look of the clock, each [`EVERY`].
    pub fn look(&mut self) -> Look {
        let now: Vec<Seen> = self.seen.iter().map(|s| Seen::now(&s.path)).collect();
        self.judge(now)
    }

    /// The look when the window comes back or before a report is written: it does not wait for a second one.
    pub fn look_now(&mut self) -> Look {
        match self.look() {
            Look::Moving(v) => {
                self.seen = self.waiting.take().unwrap_or_default();
                Look::Settled(v)
            }
            l => l,
        }
    }

    fn judge(&mut self, now: Vec<Seen>) -> Look {
        match self.waiting.take() {
            None if now == self.seen => Look::Same,
            Some(w) if w == now => {
                let v = moved(&self.seen, &now);
                self.seen = now;
                Look::Settled(v)
            }
            _ => {
                let v = moved(&self.seen, &now);
                self.waiting = Some(now);
                Look::Moving(v)
            }
        }
    }
}

/// One line for the person.
pub fn say(moved: &[(PathBuf, Moved)]) -> String {
    let name = |p: &Path| p.file_name().map_or_else(|| p.display().to_string(), |n| n.to_string_lossy().into_owned());
    let of = |k: Moved| moved.iter().filter(|m| m.1 == k).map(|m| name(&m.0)).collect::<Vec<_>>();
    let (gone, new) = (of(Moved::Gone), [of(Moved::Changed), of(Moved::Back)].concat());
    let mut v = vec![];
    if !new.is_empty() {
        v.push(format!("{} changed on disk.", new.join(", ")));
    }
    if !gone.is_empty() {
        v.push(format!("{} {} no longer there.", gone.join(", "), if gone.len() == 1 { "is" } else { "are" }));
    }
    v.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn place(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("quarter-inputs-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn changed_gone_and_back_are_told_apart() {
        let at = |s: u64, len: u64| Some((SystemTime::UNIX_EPOCH + Duration::from_secs(s), len));
        let see = |v: [Option<(SystemTime, u64)>; 4]| v.into_iter().zip(["a", "b", "c", "d"]).map(|(stamp, p)| Seen { path: p.into(), stamp }).collect::<Vec<_>>();
        let was = see([at(1, 5), at(1, 5), at(1, 5), None]);
        assert!(moved(&was, &was).is_empty());
        // The same size with another time is a change too.
        let got = moved(&was, &see([at(1, 5), at(2, 5), None, at(1, 5)]));
        assert_eq!(got, [("b".into(), Moved::Changed), ("c".into(), Moved::Gone), ("d".into(), Moved::Back)]);
        assert_eq!(say(&got), "b, d changed on disk. c is no longer there.");
    }

    #[test]
    fn a_file_is_read_again_only_when_nobody_writes_it_any_more() {
        let d = place("half");
        let f = d.join("spec.txt");
        fs::write(&f, "one").unwrap();
        let mut i = Inputs::of([&f, &f]);
        assert_eq!((i.seen.len(), i.look()), (1, Look::Same));
        fs::write(&f, "one and").unwrap();
        let m = vec![(f.clone(), Moved::Changed)];
        assert_eq!(i.look(), Look::Moving(m.clone()));
        fs::write(&f, "one and two").unwrap();
        assert_eq!(i.look(), Look::Moving(m.clone()), "it is still being written");
        assert_eq!(i.look(), Look::Settled(m.clone()));
        assert_eq!(i.look(), Look::Same);
        // The window came back: no second look is waited for.
        fs::write(&f, "three").unwrap();
        assert_eq!((i.look_now(), i.look()), (Look::Settled(m), Look::Same));
        fs::remove_dir_all(d).unwrap();
    }

    /// The answer was taken away at the first look, so it has to be asked for again also when the file is as it was.
    #[test]
    fn a_file_that_was_away_for_a_moment_is_read_again() {
        let see = |n: u64| vec![Seen { path: "a".into(), stamp: Some((SystemTime::UNIX_EPOCH, n)) }];
        let mut i = Inputs { seen: see(1), waiting: None };
        assert!(matches!(i.judge(see(2)), Look::Moving(_)));
        assert_eq!(i.judge(see(1)), Look::Moving(vec![]));
        assert_eq!(i.judge(see(1)), Look::Settled(vec![]));
        assert_eq!(i.judge(see(1)), Look::Same);
    }

    #[test]
    fn a_file_that_appears_or_goes_counts() {
        let d = place("appears");
        let f = d.join("limits.txt");
        let mut i = Inputs::of([&f]);
        assert_eq!(i.look(), Look::Same);
        fs::write(&f, "x").unwrap();
        assert_eq!(i.look_now(), Look::Settled(vec![(f.clone(), Moved::Back)]));
        fs::remove_file(&f).unwrap();
        assert_eq!(i.look_now(), Look::Settled(vec![(f.clone(), Moved::Gone)]));
        fs::remove_dir_all(d).unwrap();
    }
}
