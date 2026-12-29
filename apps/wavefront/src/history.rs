//! `wave history add DESIGN.log LENS.csv, revision B, by Ana Ruiz, why thinner front` (row 147): the revisions of an optical design, each kept
//! whole in one text file, with who, when and why, and what changed from one to the next.
//!
//! The file is only ever added to. Each revision carries the SHA-256 of its own text and of everything that stands before it, so a line that was changed
//! later is found. That is a guard against accidents, and not against somebody who works out all the sums again.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};

use super::cmd::*;
use super::reconcile::{self, Lens};
use super::{fmt, Outcome};

pub const HELP: &str = "\
wave history: the revisions of an optical design

usage:
  wave history add DESIGN.log LENS.csv, revision B, by Ana Ruiz, why thinner front element    keeps LENS.csv as revision B
  wave history show DESIGN.log                       every revision: who, when, why, and what changed from the one before
  wave history diff DESIGN.log, from A, to C         two revisions, surface by surface
  wave history get DESIGN.log, revision B --to lens.csv      the file as it was
  wave history check DESIGN.log LENS.csv             is this file the newest revision?

DESIGN.log is made by the first add. LENS.csv is a prescription (surface,radius_mm,thickness_mm,glass and, if wanted, semi_diameter_mm and conic). revision,
by and why are all needed; a revision name is used once, and a lens that did not change is not added again. A comma ends the words of why.
The date is that of this computer. Every command first checks the file: a revision that was changed or cut makes it Not checked, and nothing is added.
A file that lost whole revisions at its end looks like an older history and is not found out: show and check say where the history ends.

exit codes: 0 done (or this is the newest revision), 2 a file or line that cannot be read, 3 LENS.csv is not the newest revision, 5 the history was changed or cut
";

const FIRST: &str = "wave history 1";

struct Revision {
    name: String,
    by: String,
    date: String,
    why: String,
    text: String,
}

enum Broken {
    /// No history at all.
    Refused(String),
    /// A history that was changed or cut.
    Changed(String),
}

fn seal(before: &str, body: &str) -> String {
    quarter_report::sha256(format!("{before}\n{body}").as_bytes())
}

/// What stands between two seals.
fn body(r: &Revision) -> String {
    let mut t = format!("revision {}\nby {}\ndate {}\nwhy {}\nlines {}\n", r.name, r.by, r.date, r.why, r.text.lines().count());
    for l in r.text.lines() {
        t.push_str(&format!("| {l}\n"));
    }
    t
}

/// The revisions, and the last seal.
fn read(path: &str) -> Result<(Vec<Revision>, String), Broken> {
    let t = read_text(path).map_err(Broken::Refused)?;
    let mut lines = t.lines();
    if lines.next() != Some(FIRST) {
        return Err(Broken::Refused(format!("{path} is not a file that wave history writes")));
    }
    let mut all: Vec<Revision> = vec![];
    let mut last = seal("", FIRST);
    loop {
        let Some(head) = lines.next() else { break };
        let n = all.len() + 1;
        let cut = || Broken::Changed(format!("revision number {n} is cut or was changed"));
        let mut take = |word: &str| lines.next().and_then(|l| l.strip_prefix(word)).map(String::from).ok_or_else(cut);
        let name = head.strip_prefix("revision ").ok_or_else(cut)?.to_string();
        let (by, date, why) = (take("by ")?, take("date ")?, take("why ")?);
        let count = take("lines ")?.parse::<usize>().map_err(|_| cut())?;
        let mut text = String::new();
        for _ in 0..count {
            text.push_str(&take("| ")?);
            text.push('\n');
        }
        let r = Revision { name, by, date, why, text };
        let want = seal(&last, &body(&r));
        if take("seal ")? != want {
            return Err(Broken::Changed(format!("revision {} (number {n}) or one before it was changed after it was added", r.name)));
        }
        last = want;
        all.push(r);
    }
    if all.is_empty() || !t.ends_with('\n') {
        return Err(Broken::Changed("the end of the file is missing".into()));
    }
    Ok((all, last))
}

/// Stands beside the history while a revision is added. Two adds at one moment would both start from the same history, and the seal of the
/// later one would not fit. None for a history in a folder that lets nothing new be made in it.
struct Adding(Option<std::path::PathBuf>);

impl Adding {
    fn to(path: &str) -> Result<Adding, String> {
        let mut lock = std::fs::canonicalize(path).unwrap_or_else(|_| path.into()).into_os_string();
        lock.push(".lock");
        let lock = std::path::PathBuf::from(lock);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&lock) {
            Ok(_) => Ok(Adding(Some(lock))),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(format!("another revision is being added to {path}, so nothing was added. Add it again. If this stays, an add was stopped half way: delete {} beside it", base(&lock.to_string_lossy()))),
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && std::path::Path::new(path).exists() => Ok(Adding(None)),
            Err(e) => Err(format!("nothing was added: {} could not be made: {e}", lock.display())),
        }
    }
}

impl Drop for Adding {
    fn drop(&mut self) {
        if let Some(lock) = &self.0 {
            let _ = std::fs::remove_file(lock);
        }
    }
}

/// Adds `end` to the end of the history. The older revisions are not touched, and the file keeps its owner, its group and its rights.
/// When it fails half way, as on a full disk, the file gets its old length back: a cut revision would shut every one before it.
fn append(path: &str, end: &str, put: impl FnOnce(&mut File, &[u8]) -> io::Result<()>) -> io::Result<()> {
    let mut f = OpenOptions::new().append(true).open(path)?;
    let was = f.metadata()?.len();
    // Windows cuts no file that is open for adding only, so it is opened once more.
    put(&mut f, end.as_bytes()).inspect_err(|_| _ = OpenOptions::new().write(true).open(path).and_then(|f| f.set_len(was)))
}

/// A lens from its text.
fn lens(name: &str, text: &str) -> Result<Lens, String> {
    reconcile::read_from(name, text)
}

/// What changed from one lens to the next, in words.
fn changes(a: &Lens, b: &Lens) -> Vec<String> {
    let show = |v: Option<f64>| v.map_or("not given".to_string(), |v| if v.is_infinite() { "inf".into() } else { format!("{v}") });
    let mut out = vec![];
    for s in &a.surfaces {
        let Some(o) = b.surfaces.iter().find(|o| o.name == s.name) else {
            out.push(format!("surface {} was removed", s.name));
            continue;
        };
        for (i, what) in ["radius", "thickness", "semi diameter", "conic"].into_iter().enumerate() {
            let (x, y) = (s.values[i], o.values[i]);
            // A conic that is not written is 0.
            let (p, q) = if i == 3 { (Some(x.unwrap_or(0.)), Some(y.unwrap_or(0.))) } else { (x, y) };
            if p != q {
                let by = match (p, q) {
                    (Some(p), Some(q)) if p.is_finite() && q.is_finite() => format!(" ({}{})", if q > p { "+" } else { "" }, mfmt(q - p, p.abs().max(q.abs()))),
                    _ => String::new(),
                };
                out.push(format!("surface {} {what} {} to {}{by}", s.name, show(p), show(q)));
            }
        }
        if s.glass != o.glass {
            out.push(format!("surface {} glass {} to {}", s.name, s.glass, o.glass));
        }
    }
    for o in &b.surfaces {
        if !a.surfaces.iter().any(|s| s.name == o.name) {
            out.push(format!("surface {} was added", o.name));
        }
    }
    let order = |l: &Lens, other: &Lens| l.surfaces.iter().filter(|s| other.surfaces.iter().any(|o| o.name == s.name)).map(|s| s.name.clone()).collect::<Vec<_>>();
    if order(a, b) != order(b, a) {
        out.push("the surfaces stand in another order".into());
    }
    out
}

/// Whole revisions that are gone from the end leave no trace, so the reader is told what the end is.
fn ends(all: &[Revision]) -> Vec<String> {
    all.last().map(|r| format!("The history ends with revision {} of {}. Newer ones that were cut off whole would not be seen.", r.name, r.date)).into_iter().collect()
}

fn said(c: Vec<String>) -> String {
    if c.is_empty() {
        "nothing changed".into()
    } else {
        c.join("; ")
    }
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = take_to(args, ".csv")?;
    let verb = words[..].first().map(|v| v.to_lowercase()).unwrap_or_default();
    let files = match verb.as_str() {
        "add" | "check" => 2,
        "show" | "diff" | "get" => 1,
        _ => return Err("history is add, show, diff, get or check; see: wave history --help".into()),
    };
    let cli = parse(&format!("history {verb}"), &words[1..], files)?;
    if to.is_some() != (verb == "get") {
        return Err("get takes --to lens.csv, and the others do not".into());
    }
    // revision, by, why, from, to
    let mut said_so: [Option<String>; 5] = std::array::from_fn(|_| None);
    let keys = ["revision ", "by ", "why ", "from ", "to "];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let i = keys.iter().position(|k| cell.to_lowercase().starts_with(k)).ok_or_else(|| format!("\"{cell}\" is not read by history; see: wave history --help"))?;
        // The keys are plain letters, so the bytes of the cell and of its small letters agree up to there.
        let text = cell[keys[i].len()..].trim().to_string();
        if text.is_empty() || said_so[i].replace(text).is_some() {
            return Err(format!("\"{cell}\": empty, or given twice"));
        }
    }
    let [revision, by, why, from, until] = said_so;
    let path = &cli.files[0];
    // From before the history is read until the new revision is in it.
    let _adding = if verb == "add" { Some(Adding::to(path)?) } else { None };
    let known = if verb == "add" && !std::path::Path::new(path).exists() { Ok((vec![], seal("", FIRST))) } else { read(path) };
    let (all, last) = match known {
        Ok(x) => x,
        Err(Broken::Refused(e)) => return Err(e),
        Err(Broken::Changed(e)) => return Ok(finish(&format!("{} was changed.", base(path)), &["Nothing was added or read. Take the file from a backup.".to_string()], &[Item::nc("history", e)], cli.json)),
    };
    let find = |n: &Option<String>, what: &str| -> Result<usize, String> {
        let n = n.as_ref().ok_or_else(|| format!("say which: {what} B"))?;
        all.iter().position(|r| r.name.eq_ignore_ascii_case(n)).ok_or_else(|| format!("there is no revision {n}"))
    };
    let unused = |list: &[&Option<String>]| if list.iter().any(|x| x.is_some()) { Err(format!("a cell does not belong to {verb}; see: wave history --help")) } else { Ok(()) };
    match verb.as_str() {
        "add" => {
            unused(&[&from, &until])?;
            let (Some(name), Some(by), Some(why)) = (revision, by, why) else { return Err("revision, by and why are all needed: a change without a reason is of no use later".into()) };
            if all.iter().any(|r| r.name.eq_ignore_ascii_case(&name)) {
                return Err(format!("the revision {name} is there already"));
            }
            let text = read_text(&cli.files[1])?;
            let new = lens(&cli.files[1], &text)?;
            if new.dropped {
                return Ok(finish("Nothing was added.", &[], &[lost("surfaces")], cli.json));
            }
            let change = match all.last() {
                None => "the first revision".to_string(),
                Some(r) => {
                    let c = changes(&lens(&r.name, &r.text)?, &new);
                    if c.is_empty() {
                        return Err(format!("this is the same lens as revision {}", r.name));
                    }
                    c.join("; ")
                }
            };
            // Lines are kept without the line ends of Windows and without the mark at the start of the file.
            let text: String = text.trim_start_matches('\u{feff}').lines().map(|l| format!("{l}\n")).collect();
            let r = Revision { name, by, date: quarter_report::today(), why, text };
            let b = body(&r);
            let end = format!("{b}seal {}\n", seal(&last, &b));
            if all.is_empty() {
                write_new(path, &format!("{FIRST}\n{end}"))?;
            } else {
                // Another program may have written into the file since it was read.
                if !matches!(read(path), Ok((_, now)) if now == last) {
                    return Err(format!("{path} changed while the revision was being added, so nothing was added. Add it again"));
                }
                // The end is written in UTF-8, so a history that was saved in UTF-16 is refused.
                std::fs::read_to_string(path).map_err(|e| format!("nothing was added: {path} could not be read as UTF-8: {e}"))?;
                append(path, &end, |f, b| f.write_all(b).and_then(|()| f.sync_all())).map_err(|e| format!("{path} could not be written: {e}"))?;
            }
            Ok(finish(&format!("Revision {} was added to {}.", r.name, base(path)), &[], &[Item::tagged("Changed", &format!("revision {}", r.name), V::Pass, change)], cli.json))
        }
        "show" => {
            unused(&[&revision, &by, &why, &from, &until])?;
            let mut items = vec![];
            for (i, r) in all.iter().enumerate() {
                let change = if i == 0 { "the first revision".to_string() } else { said(changes(&lens(&all[i - 1].name, &all[i - 1].text)?, &lens(&r.name, &r.text)?)) };
                items.push(Item::tagged("Revision", &r.name, V::Pass, format!("{}, by {}: {}. Changed: {change}", r.date, r.by, r.why)));
            }
            Ok(finish(&format!("{} revisions in {}.", all.len(), base(path)), &ends(&all), &items, cli.json))
        }
        "diff" => {
            unused(&[&revision, &by, &why])?;
            let (a, b) = (find(&from, "from")?, find(&until, "to")?);
            let c = changes(&lens(&all[a].name, &all[a].text)?, &lens(&all[b].name, &all[b].text)?);
            Ok(finish(&format!("Revision {} to {}.", all[a].name, all[b].name), &[], &[Item::tagged("Changed", "lens", V::Pass, said(c))], cli.json))
        }
        "get" => {
            unused(&[&by, &why, &from, &until])?;
            let r = &all[find(&revision, "revision")?];
            let p = to.unwrap_or_default();
            write_new(&p, &r.text)?;
            Ok(finish(&format!("Revision {} was written to {p}.", r.name), &[], &[Item::tagged("Revision", &r.name, V::Pass, format!("{}, by {}: {}", r.date, r.by, r.why))], cli.json))
        }
        _ => {
            unused(&[&revision, &by, &why, &from, &until])?;
            let now = reconcile::read(&cli.files[1])?;
            if now.dropped {
                return Ok(finish("The file may be cut.", &[], &[lost("surfaces")], cli.json));
            }
            let Some(newest) = all.last() else { return Err("the history is empty".into()) };
            let mut same = None;
            for r in all.iter().rev() {
                if changes(&lens(&r.name, &r.text)?, &now).is_empty() {
                    same = Some(r);
                    break;
                }
            }
            let item = match same {
                Some(r) if r.name == newest.name => Item::new("newest revision", V::Pass, format!("the file is revision {} of {}", r.name, r.date)),
                Some(r) => Item::new("newest revision", V::Fail, format!("the file is the old revision {}; the newest is {}: {}", r.name, newest.name, said(changes(&now, &lens(&newest.name, &newest.text)?)))),
                None => Item::new("newest revision", V::Fail, format!("the file is none of the revisions; from {} it differs by: {}", newest.name, said(changes(&lens(&newest.name, &newest.text)?, &now)))),
            };
            Ok(finish(&format!("{} revisions in {}.", fmt(all.len() as f64), base(path)), &ends(&all), &[item], cli.json))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_disk_that_fills_up_half_way_leaves_the_old_history() {
        let file = std::env::temp_dir().join(format!("wave-history-full-{}.log", std::process::id()));
        let path = file.to_string_lossy().into_owned();
        std::fs::write(&file, "the old lines\n").unwrap();
        let e = append(&path, "a new line\n", |f, b| f.write_all(&b[..5]).and(Err(io::ErrorKind::StorageFull.into()))).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::StorageFull);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "the old lines\n");
        append(&path, "a new line\n", |f, b| f.write_all(b)).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "the old lines\na new line\n");
        std::fs::remove_file(&file).unwrap();
    }
}
