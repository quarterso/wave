//! `quarter result 1`: the one file every Quarter app writes for a result, and the one reader of it.
//!
//! What it is, field by field, is set by the record spec. This
//! first part has what Voltage writes for one board: the header with product, serial, revision and the condition as
//! words, the files, and the rows with the requirements each row is offered as proof for. Still to come from the spec:
//! `stage`, `method`, `attempt`, `measured-at`, `firmware`, named `condition` lines, `instrument`, `supersedes`, `fact`
//! lines, and the other apps writing it.
//!
//! Plain UTF-8, one fact on a line, a tab between fields, the keyword first. The verdict is the sender's: a reader never
//! works it out again. Not checked is never a pass. A reader that meets another major version, a cut-off file, a sum that
//! does not fit, or a `!` keyword it does not know, reads the whole record as Not checked.

use sha2::{Digest, Sha256};

/// The major version this crate writes and reads.
pub const VERSION: u32 = 1;
const FIRST: &str = "quarter result ";
/// Why a record whose body sum does not fit counts for nothing.
pub const EDITED: &str = "The sum in its end line does not fit: it was edited by hand, or two were merged. No row counts.";
/// The columns of a row, in the order they are written. A reader finds a cell by its column name.
pub const COLUMNS: [&str; 13] = ["item", "quantity", "place", "from", "verdict", "value", "unit", "low", "high", "doubt", "flags", "requirement", "why"];
/// The flags of version 1. A flag a reader does not know makes its row Not checked.
pub const FLAGS: [&str; 4] = ["unit-given", "seen-part", "worst-edge", "carried"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    Pass,
    Fail,
    NotChecked,
}

impl Said {
    pub fn word(self) -> &'static str {
        match self {
            Said::Pass => "pass",
            Said::Fail => "fail",
            Said::NotChecked => "not-checked",
        }
    }
}

/// Who made it: the app, its version and the commit of its build, `unknown` when nobody named it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct By {
    pub app: String,
    pub version: String,
    pub commit: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub sha256: String,
    /// The sum of the file with CR LF read as LF.
    pub sha256_lf: String,
    /// `data`, `limits`, `record`, `image`, `design`, `log`.
    pub role: String,
    pub path: String,
}

/// A file that was not read (`unread`, which makes the record Not checked) or is not of the kind read (`skipped`).
#[derive(Debug, Clone, PartialEq)]
pub struct Other {
    pub sha256: Option<String>,
    pub path: String,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub path: String,
    pub samples: u64,
    pub interval: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub item: String,
    pub quantity: String,
    pub place: String,
    pub from: String,
    pub verdict: Said,
    pub value: Option<f64>,
    pub unit: String,
    pub low: Option<f64>,
    pub high: Option<f64>,
    pub doubt: Option<f64>,
    pub flags: Vec<String>,
    /// The requirements this row is offered as proof for, such as "PWR-001". Sorted. It proves none by itself.
    pub requirement: Vec<String>,
    pub why: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Record {
    pub what: String,
    pub by: By,
    pub for_app: Option<String>,
    /// What the user calls the thing. A label, never a key.
    pub unit_name: String,
    /// The product the serial belongs to. A board is product plus serial.
    pub product: Option<String>,
    /// Never taken from a folder or file name: no serial given is no serial line.
    pub serial: Option<String>,
    pub revision: Option<String>,
    /// The condition as free words.
    pub condition_note: Option<String>,
    pub sources: Vec<Source>,
    pub unread: Vec<Other>,
    pub skipped: Vec<Other>,
    pub captures: Vec<Capture>,
    pub rows: Vec<Row>,
    pub notes: Vec<(String, String)>,
}

/// A record as read, with what made it Not checked as a whole and what this reader did not know.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Read {
    pub record: Record,
    /// Why the whole record is Not checked. Empty when it can be trusted as written.
    pub not_checked: Vec<String>,
    /// Keywords and columns this reader does not know. They change no verdict.
    pub not_read: Vec<String>,
    /// The body sum does not fit: edited by hand, or two merged. The rows may be shown; none counts.
    pub edited: bool,
}

/// Letters, digits, `.`, `_` and `-`, starting with a letter or digit, at most 64 long.
pub fn requirement_ok(id: &str) -> bool {
    id.len() <= 64 && id.chars().next().is_some_and(|c| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c))
}

fn sum(b: &[u8]) -> String {
    Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect()
}

fn is_sum(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn put_text(s: &str) -> String {
    match s {
        "" => "-".into(),
        "-" => "\\-".into(),
        _ => s.chars().fold(String::new(), |mut o, c| {
            match c {
                '\\' => o += "\\\\",
                '\t' => o += "\\t",
                '\n' => o += "\\n",
                '\r' => o += "\\r",
                c => o.push(c),
            }
            o
        }),
    }
}

fn get_text(s: &str) -> Result<String, String> {
    match s {
        "-" => return Ok(String::new()),
        "\\-" => return Ok("-".into()),
        _ => {}
    }
    let (mut o, mut it) = (String::new(), s.chars());
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        match it.next() {
            Some('\\') => o.push('\\'),
            Some('t') => o.push('\t'),
            Some('n') => o.push('\n'),
            Some('r') => o.push('\r'),
            other => return Err(format!("\"\\{}\" is no escape", other.map(String::from).unwrap_or_default())),
        }
    }
    Ok(o)
}

fn put_number(v: Option<f64>, what: &str) -> Result<String, String> {
    match v {
        None => Ok("-".into()),
        Some(v) if v == 0. => Ok("0".into()),
        Some(v) if v.is_finite() => Ok(format!("{v}")),
        Some(v) => Err(format!("{what} is {v}, which is no number a record can hold")),
    }
}

fn get_number(s: &str) -> Result<Option<f64>, String> {
    if s == "-" {
        return Ok(None);
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some).ok_or_else(|| format!("\"{s}\" is not a number"))
}

fn list(v: &[String]) -> String {
    if v.is_empty() { "-".into() } else { v.iter().map(|x| put_text(x)).collect::<Vec<_>>().join(",") }
}

/// The record as text. The same facts give the same bytes. Refused when a number is no number, a sum is no SHA-256, or a
/// requirement id is not one.
pub fn text(r: &Record) -> Result<String, String> {
    if r.what.is_empty() || r.by.app.is_empty() || r.by.version.is_empty() || r.unit_name.is_empty() {
        return Err("a record needs what, by and unit-name".into());
    }
    if r.sources.is_empty() {
        return Err("a record needs at least one source".into());
    }
    let mut r = r.clone();
    r.sources.sort_by(|a, b| a.path.cmp(&b.path));
    r.unread.sort_by(|a, b| a.path.cmp(&b.path));
    r.skipped.sort_by(|a, b| a.path.cmp(&b.path));
    r.captures.sort_by(|a, b| a.path.cmp(&b.path));
    for row in &mut r.rows {
        row.flags.sort();
        row.requirement.sort();
        row.requirement.dedup();
        if let Some(bad) = row.requirement.iter().find(|x| !requirement_ok(x)) {
            return Err(format!("\"{bad}\" is no requirement id: letters, digits, . _ and - only, starting with a letter or digit"));
        }
    }
    r.rows.sort_by(|a, b| (&a.item, &a.quantity, &a.from, &a.place).cmp(&(&b.item, &b.quantity, &b.from, &b.place)));
    r.notes.sort();
    for s in r.sources.iter().flat_map(|s| [&s.sha256, &s.sha256_lf]).chain(r.unread.iter().chain(&r.skipped).filter_map(|s| s.sha256.as_ref())) {
        if !is_sum(s) {
            return Err(format!("\"{s}\" is not a SHA-256"));
        }
    }
    let mut out = format!("{FIRST}{VERSION}\n");
    let mut line = |fields: Vec<String>| {
        out += &fields.join("\t");
        out.push('\n');
    };
    let t = |s: &str| put_text(s);
    line(vec!["what".into(), t(&r.what)]);
    let commit = if r.by.commit.is_empty() { "unknown".to_string() } else { r.by.commit.clone() };
    line(vec!["by".into(), t(&r.by.app), t(&r.by.version), t(&commit)]);
    if let Some(f) = &r.for_app {
        line(vec!["for".into(), t(f)]);
    }
    line(vec!["unit-name".into(), t(&r.unit_name)]);
    for (key, v) in [("product", &r.product), ("serial", &r.serial), ("revision", &r.revision), ("condition-note", &r.condition_note)] {
        if let Some(v) = v.as_ref().filter(|v| !v.is_empty()) {
            line(vec![key.into(), t(v)]);
        }
    }
    for s in &r.sources {
        line(vec!["source".into(), s.sha256.clone(), s.sha256_lf.clone(), t(&s.role), t(&s.path)]);
    }
    for (key, all) in [("unread", &r.unread), ("skipped", &r.skipped)] {
        for s in all {
            line(vec![key.into(), s.sha256.clone().unwrap_or_else(|| "-".into()), t(&s.path), t(&s.why)]);
        }
    }
    for c in &r.captures {
        line(vec!["capture".into(), t(&c.path), c.samples.to_string(), put_number(c.interval, "the interval of a capture")?]);
    }
    line(std::iter::once("columns".to_string()).chain(COLUMNS.iter().map(|c| c.to_string())).collect());
    for x in &r.rows {
        let what = format!("{} {}", x.item, x.quantity);
        line(vec![
            "row".into(), t(&x.item), t(&x.quantity), t(&x.place), t(&x.from), x.verdict.word().into(), put_number(x.value, &what)?, t(&x.unit),
            put_number(x.low, &what)?, put_number(x.high, &what)?, put_number(x.doubt, &what)?, list(&x.flags), list(&x.requirement), t(&x.why),
        ]);
    }
    for (path, note) in &r.notes {
        line(vec!["note".into(), t(path), t(note)]);
    }
    let not = r.rows.iter().filter(|x| x.verdict == Said::NotChecked).count();
    let body = sum(out.as_bytes());
    Ok(out + &format!("end\t{} rows\t{not} not checked\t{} unread\t{} skipped\tbody {body}\n", r.rows.len(), r.unread.len(), r.skipped.len()))
}

/// Whether a text is a result record of any version: its first line.
pub fn is_record(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').starts_with(FIRST)
}

fn count(s: Option<&str>, what: &str) -> Option<usize> {
    s?.strip_suffix(what)?.trim().parse().ok()
}

/// Reads a record. Refused only when it is no result record at all. Anything that makes it untrustworthy reads as Not
/// checked, with the reason, in [`Read::not_checked`].
pub fn parse(text: &str) -> Result<Read, String> {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let first = text.lines().next().unwrap_or_default();
    let Some(major) = first.strip_prefix(FIRST) else { return Err("This is not a Quarter result record".into()) };
    let mut read = Read::default();
    if major.trim() != VERSION.to_string() {
        read.not_checked.push(format!("Made by a newer Quarter (result {}). This app reads result {VERSION}. Update this app.", major.trim()));
        return Ok(read);
    }
    let at = text.trim_end_matches('\n').rfind('\n').map_or(0, |i| i + 1);
    let last = &text[at..];
    if !last.starts_with("end\t") || !text.ends_with('\n') {
        read.not_checked.push("The file was cut off: it has no end line.".into());
        return Ok(read);
    }
    let end: Vec<&str> = last.trim_end().split('\t').collect();
    if end.get(5).and_then(|b| b.strip_prefix("body ")) != Some(sum(text[..at].as_bytes()).as_str()) {
        read.edited = true;
        read.not_checked.push(EDITED.into());
    }
    let (r, mut columns, mut seen) = (&mut read.record, None::<Vec<String>>, std::collections::BTreeSet::new());
    let (mut whole, mut not_read) = (vec![], vec![]);
    for (i, l) in text[..at].lines().enumerate().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        let bad = |why: String| format!("Line {}: {why}", i + 1);
        let need = |n: usize| if f.len() == n { Ok(()) } else { Err(bad(format!("{} has {} fields, and {n} are needed", f[0], f.len()))) };
        let one = |n: usize| get_text(f[n]).map_err(&bad);
        let once = ["what", "by", "for", "unit-name", "product", "serial", "revision", "condition-note", "columns"];
        if once.contains(&f[0]) && !seen.insert(f[0].to_string()) {
            whole.push(bad(format!("{} stands twice", f[0])));
            continue;
        }
        let step = (|| -> Result<(), String> {
            match f[0] {
                "what" | "for" | "unit-name" | "product" | "serial" | "revision" | "condition-note" => {
                    need(2)?;
                    let v = one(1)?;
                    match f[0] {
                        "what" => r.what = v,
                        "for" => r.for_app = Some(v),
                        "unit-name" => r.unit_name = v,
                        "product" => r.product = Some(v),
                        "serial" => r.serial = Some(v),
                        "revision" => r.revision = Some(v),
                        _ => r.condition_note = Some(v),
                    }
                }
                "by" => {
                    need(4)?;
                    r.by = By { app: one(1)?, version: one(2)?, commit: one(3)? };
                }
                "source" => {
                    need(5)?;
                    if !is_sum(f[1]) || !is_sum(f[2]) {
                        return Err(bad("a source needs two SHA-256 sums".into()));
                    }
                    r.sources.push(Source { sha256: f[1].into(), sha256_lf: f[2].into(), role: one(3)?, path: one(4)? });
                }
                "unread" | "skipped" => {
                    need(4)?;
                    let sha256 = (f[1] != "-").then(|| f[1].to_string());
                    if sha256.as_deref().is_some_and(|s| !is_sum(s)) {
                        return Err(bad("the sum of a file is not a SHA-256".into()));
                    }
                    let o = Other { sha256, path: one(2)?, why: one(3)? };
                    if f[0] == "unread" { r.unread.push(o) } else { r.skipped.push(o) }
                }
                "capture" => {
                    need(4)?;
                    let samples = f[2].parse().map_err(|_| bad(format!("\"{}\" is not a number of samples", f[2])))?;
                    r.captures.push(Capture { path: one(1)?, samples, interval: get_number(f[3]).map_err(&bad)? });
                }
                "columns" => {
                    let names: Vec<String> = f[1..].iter().map(|c| c.to_string()).collect();
                    if let Some(c) = COLUMNS.iter().find(|c| !names.iter().any(|n| n == *c)) {
                        return Err(bad(format!("the column {c} is missing")));
                    }
                    for n in names.iter().filter(|n| !COLUMNS.contains(&n.as_str())) {
                        if n.starts_with('!') {
                            return Err(bad(format!("the column {n} must be understood, and this app does not know it")));
                        }
                        not_read.push(format!("column {n}"));
                    }
                    columns = Some(names);
                }
                "row" => {
                    let names = columns.as_ref().ok_or_else(|| bad("a row comes before the columns line".into()))?;
                    need(names.len() + 1)?;
                    let cell = |c: &str| f[1 + names.iter().position(|n| n == c).expect("checked above")];
                    let txt = |c: &str| get_text(cell(c)).map_err(&bad);
                    let num = |c: &str| get_number(cell(c)).map_err(&bad);
                    let words = |c: &str| -> Result<Vec<String>, String> { match cell(c) { "-" => Ok(vec![]), w => w.split(',').map(get_text).collect::<Result<_, _>>().map_err(&bad) } };
                    let verdict = match cell("verdict") {
                        "pass" => Said::Pass,
                        "fail" => Said::Fail,
                        "not-checked" => Said::NotChecked,
                        v => return Err(bad(format!("\"{v}\" is no verdict of result {VERSION}"))),
                    };
                    let requirement = words("requirement")?;
                    if let Some(x) = requirement.iter().find(|x| !requirement_ok(x)) {
                        return Err(bad(format!("\"{x}\" is no requirement id")));
                    }
                    let mut row = Row { item: txt("item")?, quantity: txt("quantity")?, place: txt("place")?, from: txt("from")?, verdict, value: num("value")?, unit: txt("unit")?, low: num("low")?, high: num("high")?, doubt: num("doubt")?, flags: words("flags")?, requirement, why: txt("why")? };
                    // A missing field can take a pass away, never a fail.
                    let unknown_flag = row.flags.iter().find(|x| !FLAGS.contains(&x.as_str())).cloned();
                    let short = row.verdict == Said::Pass && (row.value.is_none() || (row.unit.is_empty() && !row.flags.iter().any(|x| x == "unit-given")) || (row.low.is_none() && row.high.is_none()) || row.doubt.is_none());
                    if row.verdict != Said::Fail {
                        if let Some(fl) = unknown_flag {
                            (row.verdict, row.why) = (Said::NotChecked, format!("It has the flag {fl}, which this app does not know."));
                        } else if short {
                            (row.verdict, row.why) = (Said::NotChecked, "It is written as a pass, with its value, unit, limit or doubt missing.".into());
                        } else if row.verdict == Said::NotChecked && row.why.is_empty() {
                            row.why = "No reason given by the file.".into();
                        }
                    }
                    r.rows.push(row);
                }
                "note" => {
                    need(3)?;
                    r.notes.push((one(1)?, one(2)?));
                }
                "end" => return Err(bad("an end line stands before the end".into())),
                other if other.starts_with('!') => return Err(bad(format!("{other} must be understood, and this app does not know it"))),
                other => {
                    if !not_read.iter().any(|n| n == other) {
                        not_read.push(other.to_string());
                    }
                }
            }
            Ok(())
        })();
        if let Err(e) = step {
            whole.push(e);
        }
    }
    if r.what.is_empty() || r.by.app.is_empty() || r.unit_name.is_empty() || r.sources.is_empty() {
        whole.push("A needed line is missing: what, by, unit-name, or a source.".into());
    }
    let (rows, not, unread, skipped) = (count(end.get(1).copied(), "rows"), count(end.get(2).copied(), "not checked"), count(end.get(3).copied(), "unread"), count(end.get(4).copied(), "skipped"));
    if rows != Some(r.rows.len()) || unread != Some(r.unread.len()) || skipped != Some(r.skipped.len()) || not.is_none() {
        whole.push("The counts in its end line do not fit its lines.".into());
    }
    if !r.unread.is_empty() {
        whole.push(format!("Files that should have been read were not: {}.", r.unread.iter().map(|u| format!("{} ({})", u.path, u.why)).collect::<Vec<_>>().join(", ")));
    }
    read.not_checked.extend(whole);
    read.not_read = not_read;
    Ok(read)
}

/// One answer for many rows: any fail is fail, else any Not checked is Not checked, and only all passes are a pass. No
/// rows, or a record that is Not checked as a whole, is Not checked.
pub fn rollup(r: &Read) -> Said {
    if r.record.rows.iter().any(|x| x.verdict == Said::Fail) && r.not_checked.is_empty() {
        Said::Fail
    } else if r.not_checked.is_empty() && !r.record.rows.is_empty() && r.record.rows.iter().all(|x| x.verdict == Said::Pass) {
        Said::Pass
    } else {
        Said::NotChecked
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "1db34783e089b8ed7119e4259b49c27cec1b93f43f1980ebff6bf8631aa6d946";

    fn row(item: &str, verdict: Said, requirement: &[&str]) -> Row {
        Row { item: item.into(), quantity: "mean".into(), place: "CH1".into(), from: "rail.csv".into(), verdict, value: Some(3.291), unit: "V".into(), low: Some(3.25), high: Some(3.35), doubt: Some(0.008), flags: vec![], requirement: requirement.iter().map(|x| x.to_string()).collect(), why: if verdict == Said::NotChecked { "No complete edge found.".into() } else { String::new() } }
    }

    fn record() -> Record {
        Record {
            what: "measured".into(),
            by: By { app: "Voltage".into(), version: "0.0.5".into(), commit: "9bb5e8d".into() },
            for_app: Some("Entropy".into()),
            unit_name: "board-03".into(),
            product: Some("flight-computer".into()),
            serial: Some("SN-0003".into()),
            revision: Some("C".into()),
            condition_note: Some("25 C, 5.0 V in".into()),
            sources: vec![Source { sha256: A.into(), sha256_lf: A.into(), role: "data".into(), path: "rail.csv".into() }],
            rows: vec![row("CH1", Said::Pass, &["PWR-001"]), row("CH2", Said::NotChecked, &[])],
            ..Record::default()
        }
    }

    /// The serial, the product and the requirement of each row go in, and come back as they were.
    #[test]
    fn serial_and_requirements_go_in_and_come_back() {
        let t = text(&record()).unwrap();
        assert!(t.starts_with("quarter result 1\n"));
        assert!(t.contains("\nproduct\tflight-computer\n") && t.contains("\nserial\tSN-0003\n"), "{t}");
        assert!(t.contains("\tPWR-001\t") && t.contains("columns\titem\tquantity\tplace\tfrom\tverdict\tvalue\tunit\tlow\thigh\tdoubt\tflags\trequirement\twhy\n"), "{t}");
        let r = parse(&t).unwrap();
        assert!(r.not_checked.is_empty(), "{:?}", r.not_checked);
        assert_eq!(r.record, Record { rows: { let mut x = record().rows; x.sort_by(|a, b| a.item.cmp(&b.item)); x }, ..record() });
        assert_eq!(text(&r.record).unwrap(), t, "the same facts give the same bytes");
        assert_eq!(rollup(&r), Said::NotChecked);
    }

    /// No serial given is no serial line. Nothing is taken from the folder's name.
    #[test]
    fn no_serial_given_is_no_serial_line() {
        let t = text(&Record { serial: None, product: None, ..record() }).unwrap();
        assert!(!t.contains("\nserial\t") && !t.contains("\nproduct\t"), "{t}");
        assert_eq!(parse(&t).unwrap().record.serial, None);
    }

    #[test]
    fn a_requirement_id_is_checked_both_ways() {
        let mut r = record();
        r.rows[0].requirement = vec!["PWR 001".into()];
        assert!(text(&r).unwrap_err().contains("no requirement id"));
        assert!(requirement_ok("R-112") && requirement_ok("sys.pwr_3") && !requirement_ok("-x") && !requirement_ok(&"a".repeat(65)));
    }

    /// Another major version, a cut-off file, an edit, and an unknown `!` keyword: Not checked, never a pass.
    #[test]
    fn what_cannot_be_trusted_is_not_checked() {
        let t = text(&Record { rows: vec![row("CH1", Said::Pass, &[])], ..record() }).unwrap();
        assert_eq!(rollup(&parse(&t).unwrap()), Said::Pass);
        let newer = parse(&t.replacen("quarter result 1", "quarter result 2", 1)).unwrap();
        assert!(newer.not_checked[0].contains("newer Quarter") && newer.record.rows.is_empty() && rollup(&newer) == Said::NotChecked);
        let cut = parse(&t[..t.len() - 10]).unwrap();
        assert!(cut.not_checked[0].contains("cut off"));
        assert_eq!(rollup(&parse(&t.replace("3.291", "3.292")).unwrap()), Said::NotChecked, "edited by hand");
        let must = t.replacen("\ncolumns", "\n!weight\t2\ncolumns", 1);
        assert!(parse(&must).unwrap().not_checked.iter().any(|w| w.contains("must be understood")));
        let plain = t.replacen("\ncolumns", "\nweather\tsunny\ncolumns", 1);
        assert_eq!(parse(&plain).unwrap().not_read, ["weather"]);
        assert!(parse("quarter handover 1\n").is_err(), "no result record");
    }

    /// A missing field can take a pass away, never a fail.
    #[test]
    fn a_short_pass_is_not_checked_and_a_short_fail_stays_fail() {
        let mut r = record();
        r.rows = vec![Row { doubt: None, ..row("CH1", Said::Pass, &[]) }, Row { value: None, ..row("CH2", Said::Fail, &[]) }];
        let read = parse(&text(&r).unwrap()).unwrap();
        assert_eq!(read.record.rows.iter().map(|x| x.verdict).collect::<Vec<_>>(), [Said::NotChecked, Said::Fail]);
        assert_eq!(rollup(&read), Said::Fail);
    }
}
