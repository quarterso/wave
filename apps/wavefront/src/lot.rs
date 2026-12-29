//! `wave edge FOLDER, ...`: one picture from each camera or lens of a lot, all held against the same limits, one row for each unit and the worst first.
//!
//! A unit has the name of its file without the ending. It passes when every limit holds on it, fails when one fails, and is Not checked otherwise. What would
//! let a unit slip through is told: a picture that cannot be read, the same picture under two names, a picture of another size than the others, a raw file or
//! another picture that is not read and that no picture belongs to, a folder with more pictures or one that was not
//! looked through, and another number of units than the one typed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use quarter_report::{Answer, Cell, Part, Report, Sign, Signer, Source, Table, Verdict, Worst};

use super::cmd::*;
use super::edge::{Files, Job};
use super::edgepage::verdict;
use super::picture::{begins, closed, named, picture};
use super::regions::{self, Field, GROUPS};
use super::sharp::{show, Held};
use super::{fmt, Outcome};

/// The most units of one lot.
const MOST: usize = 10_000;
/// How many warnings are printed. The workbook has them all.
const WARNINGS: usize = 20;
/// How many folders deep a folder in the folder is looked through for pictures.
const DEEP: usize = 3;
/// The folders that Windows makes at the top of a disk or a memory card. No picture of a lot is in them, and not everybody may open them.
const OF_WINDOWS: [&str; 2] = ["System Volume Information", "$RECYCLE.BIN"];

struct Unit {
    name: String,
    file: String,
    /// The SHA-256 of the picture, when it could be read.
    sum: Option<String>,
    /// A sum over its pixels, which is the same after it was saved again.
    pixels: Option<u64>,
    size: Option<(usize, usize)>,
    field: Field,
    held: Vec<Held>,
    notes: Vec<String>,
}

impl Unit {
    /// A failed limit counts more than one that was not checked.
    fn answer(&self) -> V {
        if self.held.iter().any(|h| h.v == V::Fail) {
            V::Fail
        } else if self.held.iter().any(|h| h.v == V::NotChecked) {
            V::NotChecked
        } else {
            V::Pass
        }
    }

    /// The limit that the result comes from: of those with this answer the one that is nearest to its limit, or farthest beyond it.
    fn worst(&self) -> Option<&Held> {
        let v = self.answer();
        self.held.iter().filter(|h| h.v == v).min_by(|a, b| margin(a).total_cmp(&margin(b)))
    }
}

/// How far a value is inside of its limit, in percent of the limit. Negative beyond it. Without a number it is far inside for a limit that holds, such as
/// that of a curve that never falls to 50 %, and least of all for any other.
fn margin(h: &Held) -> f64 {
    let none = if h.v == V::Pass { f64::INFINITY } else { f64::NEG_INFINITY };
    verdict(h).margin().and_then(|m| m.percent).unwrap_or(none)
}

/// "corner mean MTF50".
fn about(h: &Held) -> String {
    [h.place.as_str(), h.what.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

fn many(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// What lies in the folder.
struct Found {
    /// The name of the unit and the path of its picture.
    units: Vec<(String, String)>,
    /// Files that hold a picture and are not read here, with no other picture of the same name, and why they are not read.
    unread: Vec<(String, String)>,
    /// Each folder in the folder that holds a picture of a name that is not beside it, and the first such picture.
    inside: Vec<(String, String)>,
    /// Each other folder in the folder that was not looked through to its end, and why.
    unseen: Vec<(String, String)>,
    /// What is no picture.
    aside: Vec<String>,
    /// How many units these are. Two pictures of one name, such as 7.png and 7.tif, are of one unit.
    count: usize,
}

/// The name of a file without its ending, which is the name of the unit.
fn stem(name: &str) -> &str {
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

/// The names of the pictures in a folder and in the folders in it. What was not looked through goes to `unseen`, with the reason.
fn below(folder: &Path, deep: usize, out: &mut Vec<String>, unseen: &mut Vec<(PathBuf, String)>) {
    let shut = |e: std::io::Error| format!("cannot be opened ({e})");
    super::opened::note(folder);
    let all = match std::fs::read_dir(folder) {
        Ok(all) => all,
        Err(e) => return unseen.push((folder.into(), shut(e))),
    };
    for e in all {
        let e = match e {
            Ok(e) => e,
            Err(e) => return unseen.push((folder.into(), shut(e))),
        };
        let (path, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
        if name.starts_with('.') {
            continue;
        }
        if out.len() > MOST {
            return unseen.push((folder.into(), "holds too many files".into()));
        }
        match std::fs::metadata(&path) {
            Ok(m) if m.is_dir() && deep > 1 => below(&path, deep - 1, out, unseen),
            Ok(m) if m.is_dir() => unseen.push((path, format!("lies more than {DEEP} folders deep"))),
            _ if named(&name) || closed(&name) => out.push(name),
            // It may be a folder. A link to nothing is none.
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => unseen.push((path, shut(e))),
            _ => {}
        }
    }
}

fn look(folder: &str) -> Result<Found, String> {
    let bad = |e: std::io::Error| format!("{folder}: {e}");
    let (mut pictures, mut raw, mut aside, mut folders): (Vec<String>, Vec<(String, String)>, Vec<String>, Vec<String>) = (vec![], vec![], vec![], vec![]);
    super::opened::note(Path::new(folder));
    for e in std::fs::read_dir(folder).map_err(bad)? {
        let e = e.map_err(bad)?;
        let name = e.file_name().to_str().map(String::from).ok_or_else(|| format!("{folder}: the name {:?} cannot be read", e.file_name()))?;
        // The hidden files of an operating system are nobody's picture.
        if name.starts_with('.') || OF_WINDOWS.contains(&name.as_str()) {
            continue;
        }
        let there = std::fs::metadata(e.path());
        // What cannot be looked at may be a folder. A link to nothing is none.
        let shut = matches!(&there, Err(e) if e.kind() != std::io::ErrorKind::NotFound) && !named(&name) && !closed(&name);
        if shut {
            aside.push(format!("{name} (cannot be opened)"));
            folders.push(name);
        } else if there.is_ok_and(|m| m.is_dir()) {
            aside.push(format!("{name} (a folder, whose files were not read)"));
            folders.push(name);
        } else if named(&name) {
            pictures.push(name);
        } else if closed(&name) {
            let why = format!("{name} is a kind of picture that is not read, and no PNG, TIFF or JPEG has its name");
            raw.push((name, why));
        } else if begins(&e.path()) {
            let why = format!("{name} holds a picture, and its name does not end like one that is read. Give it the ending of its kind: .png, .tif or .jpg");
            raw.push((name, why));
        } else {
            aside.push(name);
        }
    }
    pictures.sort();
    raw.sort();
    aside.sort();
    folders.sort();
    if pictures.is_empty() {
        return Err(format!("{folder}: no PNG, TIFF or JPEG lies in this folder"));
    }
    if pictures.len() > MOST {
        return Err(format!("{folder}: {} pictures are more than {MOST}", pictures.len()));
    }
    let mut stems: BTreeMap<String, usize> = BTreeMap::new();
    for n in &pictures {
        *stems.entry(stem(n).to_lowercase()).or_default() += 1;
    }
    let same = |n: &str| stems.get(&stem(n).to_lowercase()).copied().unwrap_or(0);
    // 7.dng belongs to 7.png, and so does a copy that an editor kept as 7.png.bak.
    let alone = |n: &str| same(n) == 0 && !pictures.iter().any(|p| p.eq_ignore_ascii_case(stem(n)));
    let unread: Vec<(String, String)> = raw.into_iter().filter(|(n, _)| alone(n)).collect();
    let (mut inside, mut unseen): (Vec<(String, String)>, Vec<(String, String)>) = (vec![], vec![]);
    for name in folders {
        let (mut more, mut shut) = (vec![], vec![]);
        below(&Path::new(folder).join(&name), DEEP, &mut more, &mut shut);
        more.sort();
        shut.sort();
        if let Some(first) = more.into_iter().find(|n| alone(n)) {
            inside.push((name, first));
        } else if let Some((path, why)) = shut.first() {
            unseen.push((name, format!("{} {why}", path.strip_prefix(folder).unwrap_or(path).display())));
        }
    }
    // Two pictures of one unit are told apart by the whole name of their file.
    let units = pictures.iter().map(|n| (if same(n) > 1 { n.clone() } else { stem(n).to_string() }, Path::new(folder).join(n).to_string_lossy().into_owned())).collect();
    let names: BTreeSet<String> = pictures.iter().chain(unread.iter().map(|u| &u.0)).map(|n| stem(n).to_lowercase()).collect();
    Ok(Found { units, unread, inside, unseen, aside, count: names.len() })
}

/// "units 24" out of the line, and all the other cells.
fn count(lines: &[String]) -> Result<(Option<usize>, Vec<String>), String> {
    let (mut units, mut rest) = (None, vec![]);
    for cell in lines.iter().flat_map(|l| cells(l)) {
        match cell.to_lowercase().strip_prefix("units ") {
            Some(n) => {
                let n = n.trim().parse::<usize>().ok().filter(|n| *n > 0).ok_or_else(|| format!("\"{cell}\": write it as units 24, the number of units in the lot"))?;
                if units.replace(n).is_some() {
                    return Err(format!("\"{cell}\": given twice"));
                }
            }
            None => rest.push(cell.to_string()),
        }
    }
    Ok((units, rest))
}

/// Reads one picture and holds the limits against it. The second answer says why it could not be done.
fn measure(name: &str, path: &str, job: &Job) -> (Unit, Option<String>) {
    let mut u = Unit { name: name.into(), file: base(path), sum: None, pixels: None, size: None, field: Field::default(), held: vec![], notes: vec![] };
    let done = picture(path).and_then(|p| {
        u.sum = Some(p.sum.clone());
        u.pixels = Some(p.pixels());
        u.size = Some((p.w, p.h));
        job.view(&p).and_then(|v| job.judge(&[name.to_string()], vec![v]))
    });
    let why = match done {
        Ok(m) => {
            u.field = regions::field(&m.regions, &job.weights, m.short);
            u.held = m.held;
            u.notes = m.notes;
            None
        }
        Err(why) => {
            u.held.push(regions::open("picture", why.clone()));
            Some(why)
        }
    };
    (u, why)
}

/// What one picture cannot tell and the others can: the same picture twice, and another size.
fn compare(units: &mut [Unit], sizes: bool) {
    // Noise makes the pixels of two pictures differ, also of one unit. So the same pixels are one picture, copied or saved again.
    let mut all: BTreeMap<u64, Vec<(String, String, Option<String>)>> = BTreeMap::new();
    let mut count: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for u in units.iter() {
        if let Some(p) = u.pixels {
            all.entry(p).or_default().push((u.name.clone(), stem(&u.file).to_lowercase(), u.sum.clone()));
        }
        if let Some(s) = u.size {
            *count.entry(s).or_default() += 1;
        }
    }
    let usual = count.iter().max_by_key(|c| *c.1).map(|c| *c.0);
    for u in units.iter_mut() {
        let own = stem(&u.file).to_lowercase();
        let twins: Vec<&(String, String, Option<String>)> = u.pixels.and_then(|p| all.get(&p)).into_iter().flatten().filter(|t| t.1 != own).collect();
        for (file, words) in [(true, "it is the same file as that of"), (false, "it has the same pixels as the picture of")] {
            let names: Vec<&str> = twins.iter().filter(|t| (t.2 == u.sum) == file).map(|t| t.0.as_str()).collect();
            if !names.is_empty() {
                u.held.push(regions::open("picture", format!("{words} {}, so one of the units was not measured", names.join(", "))));
            }
        }
        if let (true, Some((w, h)), Some((uw, uh))) = (sizes, u.size, usual) {
            if (w, h) != (uw, uh) {
                u.held.push(regions::open("picture", format!("it has {w} x {h} pixels and most of the others have {uw} x {uh}, so the regions may lie on something else")));
            }
        }
    }
}

/// One limit over all units.
struct Over {
    about: String,
    unit: String,
    values: Vec<(f64, String)>,
}

fn over(units: &[Unit]) -> Vec<Over> {
    let mut all: Vec<Over> = vec![];
    let mut places: BTreeMap<(String, String), usize> = BTreeMap::new();
    for u in units {
        for h in &u.held {
            let (Some(v), Some(s)) = (h.value, &h.span) else { continue };
            let i = *places.entry((about(h), s.show())).or_insert_with(|| {
                all.push(Over { about: about(h), unit: s.unit.clone(), values: vec![] });
                all.len() - 1
            });
            all[i].values.push((v, u.name.clone()));
        }
    }
    all
}

/// The mean, and the standard deviation of a sample (the sum of the squares over one less than their number).
fn spread(v: &[(f64, String)]) -> (f64, Option<f64>) {
    let n = v.len() as f64;
    let mean = v.iter().map(|x| x.0).sum::<f64>() / n;
    (mean, (v.len() > 1).then(|| (v.iter().map(|x| (x.0 - mean).powi(2)).sum::<f64>() / (n - 1.)).sqrt()))
}

fn table(title: &str, head: &[&str], rows: Vec<Vec<Cell>>) -> Table {
    Table { title: title.into(), head: head.iter().map(|h| h.to_string()).collect(), rows }
}

fn four(v: Option<f64>) -> Cell {
    v.map_or(Cell::Empty, |v| Cell::Shown(v, format!("{v:.4}")))
}

/// A row for one limit on one unit.
fn row(u: &Unit, h: &Held) -> Vec<Cell> {
    let limit = h.span.as_ref().map_or(String::new(), |s| s.show());
    vec![u.name.clone().into(), about(h).into(), h.found.clone().into(), limit.into(), h.v.word().into(), h.why.clone().into()]
}

struct Lot<'a> {
    folder: &'a str,
    /// "24 units".
    all: &'a str,
    job: &'a Job,
    units: &'a [Unit],
    typed: Option<usize>,
    /// What is open about the lot as a whole.
    open: &'a [Held],
    head: &'a str,
    aside: Vec<String>,
    notes: &'a [String],
    warnings: &'a [String],
}

fn report(l: &Lot) -> Report {
    let one = |place: &str, h: &Held| Verdict { place: vec![place.to_string()], what: [h.place.as_str(), verdict(h).what.as_str()].join(" ").trim().to_string(), ..verdict(h) };
    let mut verdicts: Vec<Verdict> = l.open.iter().map(|h| one("the lot", h)).collect();
    verdicts.extend(l.units.iter().filter_map(|u| u.worst().map(|h| one(&u.name, h))));
    // A unit that failed is no longer open, but what was not checked on it still is.
    let skipped = l.units.iter().filter(|u| u.answer() == V::Fail).flat_map(|u| u.held.iter().filter(|h| h.v == V::NotChecked).map(move |h| (format!("{} {}", u.name, about(h)), h.why.clone()))).collect();
    let many = l.job.many();
    let mut head = vec!["Unit", "Result"];
    let more: &[&str] = if many { &["Lowest MTF50 (cy/px)", "Lowest region", "Centre mean", "Part way mean", "Corner mean", "Weighted mean"] } else { &["MTF50 (cy/px)"] };
    head.extend(more);
    head.push("Margin of the worst limit (%)");
    let rows = l.units.iter().map(|u| {
        let mut row: Vec<Cell> = vec![u.name.clone().into(), if l.job.count() == 0 && u.held.is_empty() { "read".into() } else { u.answer().word().into() }];
        row.push(four(u.field.lowest.as_ref().map(|x| x.1)));
        if many {
            row.push(u.field.lowest.as_ref().map_or(Cell::Empty, |x| x.0.clone().into()));
            row.extend(u.field.groups.iter().map(|g| four(*g)));
            row.push(four(u.field.weighted));
        }
        row.push(u.worst().map(margin).filter(|m| m.is_finite()).map_or(Cell::Empty, |m| Cell::Shown(m, format!("{m:+.1}"))));
        row
    });
    let rows = rows.collect();
    let mut parts = vec![Part::Table(table("Units", &head, rows))];
    let wrong: Vec<Vec<Cell>> = l.units.iter().flat_map(|u| u.held.iter().filter(|h| h.v != V::Pass).map(move |h| row(u, h))).collect();
    let columns = ["Unit", "What", "Read", "Limit", "Result", "Why"];
    if !wrong.is_empty() {
        parts.push(Part::Table(table("What failed or was not checked", &columns, wrong)));
    }
    let lot: Vec<Vec<Cell>> = over(l.units)
        .iter()
        .map(|o| {
            let (mean, sd) = spread(&o.values);
            let end = |v: Option<&(f64, String)>| v.map_or(Cell::Empty, |v| Cell::Shown(v.0, format!("{} ({})", show(v.0, &o.unit), v.1)));
            vec![
                o.about.clone().into(),
                Cell::Shown(o.values.len() as f64, o.values.len().to_string()),
                end(o.values.iter().min_by(|a, b| a.0.total_cmp(&b.0))),
                Cell::Shown(mean, show(mean, &o.unit)),
                end(o.values.iter().max_by(|a, b| a.0.total_cmp(&b.0))),
                sd.map_or(Cell::Empty, |s| Cell::Shown(s, show(s, &o.unit))),
            ]
        })
        .collect();
    if !lot.is_empty() {
        parts.push(Part::Table(table("Over the lot", &["What", "Units", "Lowest", "Mean", "Highest", "Standard deviation"], lot)));
    }
    if !l.warnings.is_empty() {
        parts.push(Part::Head("Warnings".into()));
        parts.push(Part::List(l.warnings.iter().take(WARNINGS).cloned().collect()));
        parts.push(Part::Sheet(table("Warnings", &["Warning"], l.warnings.iter().map(|w| vec![w.clone().into()]).collect())));
    }
    parts.push(Part::Sheet(table("Every limit", &columns, l.units.iter().flat_map(|u| u.held.iter().map(move |h| row(u, h))).collect())));
    let worst = verdicts.iter().map(|v| match v.answer { Answer::Crossed => Worst::Crossed, Answer::NotChecked(_) => Worst::Open, Answer::Held => Worst::Held }).max();
    let mut settings = l.job.settings();
    settings.push(("Limits".into(), if l.job.typed.is_empty() { "none".into() } else { l.job.typed.join("; ") }));
    settings.push(("Number of units typed".into(), l.typed.map_or("not typed".into(), |n| n.to_string())));
    let mut sources: Vec<Source> = l.units.iter().filter_map(|u| u.sum.clone().map(|sha256| Source { name: u.file.clone(), sha256 })).collect();
    sources.extend(l.job.list_sum().map(|(name, sha256)| Source { name: base(&name), sha256 }));
    Report {
        title: format!("Sharpness of a lot: {}", base(l.folder.trim_end_matches(['/', '\\']))),
        made_by: format!("Wave {}, MTF from slanted edges", env!("CARGO_PKG_VERSION")),
        date: quarter_report::today(),
        summary: format!("{} read. In the table of limits stands the worst one of each picture.", l.all),
        places: vec!["Unit".into()],
        verdicts,
        margins: true,
        skipped,
        aside: l.aside.clone(),
        parts,
        how: ["Each edge is laid out by its distance from the line of the edge in steps of a quarter of a pixel, and its derivative is transformed into the MTF.".to_string(), "A unit passes when every limit holds on it with the whole of its doubt, and fails when one of them fails with the whole of its doubt.".to_string()].into_iter().chain(l.notes.iter().cloned()).collect(),
        settings,
        sources,
        last_word: "This is about one picture from each unit. It does not know how the chart was lit, focused or printed, or whether a picture is from the unit that its name says.".into(),
        own: worst.filter(|_| l.job.count() > 0).map(|w| (w, l.head.trim_end_matches('.').to_string())),
        sign: Some(Sign { signers: ["Prepared by", "Checked by", "Released by"].iter().map(|r| Signer { role: r.to_string(), ..Signer::default() }).collect() }),
        ..Report::default()
    }
}

fn many_units(n: usize) -> String {
    many(n, "unit")
}

pub fn work(cli: &Cli, to: &Files) -> Result<Outcome, String> {
    let folder = &cli.files[0];
    let (typed, lines) = count(&cli.lines)?;
    let job = Job::read(&lines)?;
    if job.unit.is_some() {
        return Err("unit is for one picture. In a folder each unit has the name of its file".into());
    }
    if to.list.is_some() {
        return Err("--to found.csv is for one picture; a folder takes --to report.html and --to report.xlsx".into());
    }
    let found = look(folder)?;
    let (mut units, mut whys) = (vec![], vec![]);
    for (name, path) in &found.units {
        let (u, why) = measure(name, path, &job);
        units.push(u);
        whys.extend(why);
    }
    if whys.len() == units.len() {
        return Err(format!("none of the {} could be measured. The first one: {}", many(units.len(), "picture"), whys[0]));
    }
    for (name, why) in &found.unread {
        let held = vec![regions::open("picture", why.clone())];
        units.push(Unit { name: name.clone(), file: name.clone(), sum: None, pixels: None, size: None, field: Field::default(), held, notes: vec![] });
    }
    compare(&mut units, !job.whole());
    let rank = |v: V| match v { V::Fail => 0, V::NotChecked => 1, V::Pass => 2 };
    units.sort_by(|a, b| {
        let far = |u: &Unit| u.worst().map_or(f64::INFINITY, margin);
        rank(a.answer()).cmp(&rank(b.answer())).then(far(a).total_cmp(&far(b))).then_with(|| a.name.cmp(&b.name))
    });
    // A unit with two pictures counts once, or it would stand for one that has none.
    let twice = found.count != units.len();
    let all = if twice { format!("{} of {}", many(units.len(), "picture"), many_units(found.count)) } else { many_units(units.len()) };
    let (mut open, mut short) = (vec![], String::new());
    match typed {
        Some(n) if n != found.count => {
            open.push(regions::open("number of units", if twice { format!("{all} lie in the folder and {} were typed", many_units(n)) } else { format!("{all} lie in the folder and {n} were typed") }));
            short = format!(". {} were typed", many_units(n));
        }
        // With the right number typed nothing is missing, and without a limit there is nothing to hold.
        None if job.count() > 0 && !(found.inside.is_empty() && found.unseen.is_empty()) => {
            for (name, first) in &found.inside {
                open.push(regions::open(&format!("folder {name}"), format!("it holds {first}, a picture that was not read, and no picture beside the folder has that name. Put it with the others, or type units {} when the lot is whole without it", found.count)));
            }
            for (name, why) in &found.unseen {
                open.push(regions::open(&format!("folder {name}"), format!("{why}, so a picture in it would be missed. Put all pictures of the lot beside each other, or type units {} when the lot is whole without it", found.count)));
            }
            short = if found.inside.is_empty() { ". A folder beside them was not looked through" } else { ". A folder beside them holds more pictures" }.into();
        }
        _ => {}
    }
    let of = |v: V| units.iter().filter(|u| u.answer() == v).count();
    let (failed, not) = (of(V::Fail), of(V::NotChecked));
    let head = match (failed, not) {
        (0, 0) if job.count() == 0 => format!("{all} read, and no limit was typed{short}."),
        (0, 0) => format!("{all}: no unit failed{short}."),
        (0, n) => format!("{n} of {all} not checked, none failed{short}."),
        (n, 0) => format!("{n} of {all} failed{short}."),
        (n, m) => format!("{n} of {all} failed, {m} not checked{short}."),
    };
    // A note that all units have is said once, and a warning with the units that it is about.
    let mut said: Vec<(String, Vec<String>)> = vec![];
    for u in &units {
        for n in &u.notes {
            match said.iter_mut().find(|s| s.0 == *n) {
                Some(s) => s.1.push(u.name.clone()),
                None => said.push((n.clone(), vec![u.name.clone()])),
            }
        }
    }
    let read = units.iter().filter(|u| !u.notes.is_empty()).count();
    let (general, own): (Vec<_>, Vec<_>) = said.into_iter().partition(|s| s.1.len() == read);
    let mut notes: Vec<String> = general.into_iter().map(|s| s.0).collect();
    let warnings: Vec<String> = own.into_iter().map(|(text, who)| format!("{}: {text}", if who.len() > 5 { format!("{} and {} more units", who[..5].join(", "), who.len() - 5) } else { who.join(", ") })).collect();
    if typed.is_none() {
        notes.push("Nobody typed how many units the lot has. A unit without a picture would be missed: type units 24 with the right number.".into());
    }
    if !found.aside.is_empty() {
        notes.push(format!("Not used, because it is no picture: {}.", found.aside.join(", ")));
    }
    let l = Lot { folder, all: &all, job: &job, units: &units, typed, open: &open, head: &head, aside: found.aside.clone(), notes: &notes, warnings: &warnings };
    let mut written = vec![];
    if to.page.is_some() || to.book.is_some() {
        let r = report(&l);
        if let Some(to) = &to.page {
            write_new(to, &quarter_report::page::page(&r))?;
            written.push(format!("Written to {to}."));
        }
        if let Some(to) = &to.book {
            write_bytes(to, &quarter_report::book::book(&r)?)?;
            written.push(format!("Written to {to}."));
        }
    }
    let mut items: Vec<Item> = open.iter().map(|h| h.item()).collect();
    for u in &units {
        items.push(match u.worst() {
            Some(h) => {
                let more = u.held.iter().filter(|o| o.v == h.v).count() - 1;
                let rest = match h.v {
                    V::Fail if more > 0 => format!(". {} more failed", many(more, "limit")),
                    V::NotChecked if more > 0 => format!(". {} more not checked", many(more, "thing")),
                    V::Pass if margin(h).is_finite() => format!(" ({:+.1} %)", margin(h)),
                    _ => String::new(),
                };
                let i = h.item();
                Item::new(&format!("unit {}", u.name), h.v, format!("{}: {}{rest}", i.what, i.text))
            }
            None => Item::tagged("Unit", &u.name, V::Pass, words(&u.field)),
        });
    }
    for w in warnings.iter().take(WARNINGS) {
        notes.push(w.clone());
    }
    if warnings.len() > WARNINGS {
        notes.push(format!("{} more. The workbook has them all: --to report.xlsx.", many(warnings.len() - WARNINGS, "warning")));
    }
    notes.extend(written);
    Ok(finish(&head, &notes, &items, cli.json))
}

/// "MTF50 0.2101 cy/px at the lowest, in K1; centre mean 0.3201".
fn words(f: &Field) -> String {
    let mut all = vec![f.lowest.as_ref().map_or("MTF50 over 1 cy/px".to_string(), |(n, v)| if n == "edge" { format!("MTF50 {v:.4} cy/px") } else { format!("MTF50 {v:.4} cy/px at the lowest, in {n}") })];
    all.extend(f.groups.iter().zip(GROUPS).filter_map(|(v, g)| v.map(|v| format!("{g} mean {v:.4}"))));
    all.extend(f.weighted.map(|v| format!("weighted mean {}", fmt((v * 1e4).round() / 1e4))));
    all.join("; ")
}
