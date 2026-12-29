//! One file that one app hands to another: what it found, from which files, and what it could not decide.
//!
//! `quarter handover 1` is plain UTF-8 text, one fact on a line, a tab between the fields. It stands beside the files it
//! was made of, as `NAME.quarter.txt`, so that a person can commit it and Git shows what changed. It is [`told`] grown up:
//! many sources, a unit with every value, rows with their verdict and their doubt, and what was not checked.
//!
//! ```text
//! quarter handover 1
//! what       measured
//! by         Voltage 0.0.5
//! for        Entropy
//! unit-name  board-03
//! serial     SN-0003
//! revision   B
//! condition  25 C, 5.0 V in
//! source     SHA-256  SHA-256-OF-LF  rail.csv
//! skipped    SHA-256  scope.png  not a CSV or TSV file
//! capture    rail.csv  2000  0.00001
//! columns    signal  quantity  channel  from  verdict  value  unit  low  high  doubt  flags  why
//! row        CH1  mean  CH1  rail.csv  held  3.291  V  3.2  3.4  0.08  -  -
//! note       rail.csv  The last row has no line break. It is left out.
//! note       rail.csv  Before you trust a pass: CH1 stays flat at its highest value. ...
//! end        1 rows  0 not checked  1 skipped  body SHA-256
//! ```
//!
//! The rules, which hold for every reader:
//!
//! 1. Line 1 says the major version. A file of a newer one is refused in words. A line whose first word a reader does not
//!    know is skipped and named, never passed over in silence. A change in the meaning of a line is a new major.
//! 2. Every file the facts come from is a `source`, by its SHA-256 and its path from this file. The reader sums each again.
//!    The second sum is of the file with CR LF read as LF: a checkout on Windows changes line endings and nothing else.
//! 3. The verdict is the sender's. A reader reports it and never works it out again from value and limits; it may use
//!    value and limits for the margin and the order. `doubt` is how far the value may be off, as the sender knew it.
//! 4. Every row carries its unit, as the sender measured it. Nothing is converted. A number comes back to the last digit.
//!    NaN and infinity are refused when the file is written. `-` is an empty number, or an empty text.
//! 5. Not checked is never a pass: rows with the verdict `not-checked`, `skipped` files, and flags a reader does not know.
//! 6. The same facts give the same bytes: sorted, with no time in them. An unchanged file is not written again.
//! 7. The `end` line counts the rows and holds the SHA-256 of all lines above it. Without it the file was cut off; with a
//!    sum that does not fit, somebody edited it by hand or Git merged two of them.
//!
//! [`told`]: crate::told

use std::path::{Path, PathBuf};

use quarter_versions::Sum;

/// The major version this crate writes and reads.
pub const VERSION: u32 = 1;
/// How the name of a handover file ends.
pub const ENDING: &str = ".quarter.txt";
const FIRST: &str = "quarter handover ";
/// The columns of a row in version 1, in the order they are written. A reader finds them by the `columns` line.
pub const COLUMNS: [&str; 12] = ["signal", "quantity", "channel", "from", "verdict", "value", "unit", "low", "high", "doubt", "flags", "why"];
/// Optional columns of version 1, written only when a row has one: then a file without them is byte for byte as before.
/// `requirement` is the id of the requirement a limit checks, as the limits name it: "PWR-001".
pub const OPTIONAL: [&str; 1] = ["requirement"];
/// The flags of version 1. A flag that a reader does not know makes its row not checked.
pub const FLAGS: [&str; 3] = [
    // The unit was set by a person in the limits. The file did not give one.
    "unit-given",
    // The value is only what was seen: the curve goes on beyond the screen or the file, and can only be further out.
    "seen-part",
    // One of several edges: the one that is worst for this limit.
    "worst-edge",
];

/// How a note begins that says what a person has to look at before a row that was held is trusted: see [`Handover::warnings`].
/// It changes no verdict. A reader that does not know it keeps it with the other notes.
pub const WARNING: &str = "Before you trust a pass: ";

/// The quantities of version 1, by their key in a row, with the name both apps show for them. One list, so that Voltage
/// and Entropy say the same words for the same measurement. The last five came later: an older reader shows their key.
pub const QUANTITIES: [(&str, &str); 16] = [
    ("highest", "Max"),
    ("lowest", "Min"),
    ("peak_to_peak", "Peak to peak"),
    ("mean", "Mean"),
    ("rms", "RMS"),
    ("high_level", "High level"),
    ("low_level", "Low level"),
    ("frequency", "Frequency"),
    ("period", "Period"),
    ("duty", "Duty cycle"),
    ("rise", "Rise time"),
    ("fall", "Fall time"),
    ("positive_width", "Positive width"),
    ("negative_width", "Negative width"),
    ("overshoot", "Overshoot"),
    ("undershoot", "Undershoot"),
];

/// "Peak to peak" for "peak_to_peak". A key this version does not know keeps its own words.
pub fn quantity_name(key: &str) -> String {
    QUANTITIES.iter().find(|q| q.0 == key).map_or_else(|| key.replace('_', " "), |q| q.1.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Held,
    Crossed,
    NotChecked,
}

impl Verdict {
    pub fn word(self) -> &'static str {
        match self {
            Verdict::Held => "held",
            Verdict::Crossed => "crossed",
            Verdict::NotChecked => "not-checked",
        }
    }
}

/// One fact: a limit held against one signal of one unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// What was measured, by the name the limits give it: "CH1", or "rail*.csv: CH1". Not only the scope's input.
    pub signal: String,
    /// "mean", "frequency", "rise": the name that does not change when the words on a page do.
    pub quantity: String,
    /// The scope's input the value came from.
    pub channel: String,
    /// The source file the value came from, empty when there is none.
    pub from: String,
    pub verdict: Verdict,
    pub value: Option<f64>,
    /// "V", "Hz", "s", "%", or empty when nobody knows it.
    pub unit: String,
    pub low: Option<f64>,
    pub high: Option<f64>,
    /// How far the value may be off. Closer to a limit than that, the sender did not call it.
    pub doubt: Option<f64>,
    pub flags: Vec<String>,
    /// Why it is not checked, as a sentence.
    pub why: String,
    /// The requirement this limit checks, such as "PWR-001", when the limits name one.
    pub requirement: Option<String>,
}

/// A file the facts came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    /// From the folder of the handover file, with `/`.
    pub path: String,
    pub sha256: String,
    /// Of the same bytes with every CR LF read as LF.
    pub sha256_lf: String,
}

/// A file beside the sources that was not used, and why. It is summed too, so that a changed one is seen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub path: String,
    /// None for a folder.
    pub sha256: Option<String>,
    pub why: String,
}

/// How a capture was taken, so that a reader knows what a value of it stands for.
#[derive(Debug, Clone, PartialEq)]
pub struct Capture {
    pub path: String,
    pub samples: u64,
    /// Seconds from one sample to the next. None when the file gives no time.
    pub interval: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Handover {
    /// What kind of facts: "measured".
    pub what: String,
    /// "Voltage 0.0.5".
    pub by: String,
    /// The app it is for: "Entropy".
    pub for_app: String,
    /// The name of the thing measured, such as the folder of one board.
    pub unit_name: Option<String>,
    /// The board design, such as "flight-computer": a serial is unique only inside one product.
    pub product: Option<String>,
    pub serial: Option<String>,
    /// Of the design: "B", "Rev C".
    pub revision: Option<String>,
    /// Under what it was measured: "25 C, 5.0 V in".
    pub condition: Option<String>,
    pub sources: Vec<Source>,
    pub skipped: Vec<Skipped>,
    pub captures: Vec<Capture>,
    pub rows: Vec<Row>,
    /// A path, and what was noted about it.
    pub notes: Vec<(String, String)>,
}

impl Handover {
    pub fn not_checked(&self) -> usize {
        self.rows.iter().filter(|r| r.verdict == Verdict::NotChecked).count()
    }

    /// What to look at before the rows that were held are trusted: the file, and the words without [`WARNING`].
    pub fn warnings(&self) -> impl Iterator<Item = (&str, &str)> {
        self.notes.iter().filter_map(|(path, n)| Some((path.as_str(), n.strip_prefix(WARNING)?)))
    }
}

/// What a file says, before its sources are looked at.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    pub handover: Handover,
    /// Lines and columns this reader does not know, by their first word or their name.
    pub not_read: Vec<String>,
    /// The sum in the end line does not fit the lines above it.
    pub edited: bool,
}

/// Whether the facts still belong to the files beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Every source is there and the same.
    Fresh,
    /// A source changed, went, or a file came that was not there. Not trusted.
    Old,
    /// None of the sources is here, as when the file was sent alone. Not checkable, and never a pass.
    Absent,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub handover: Handover,
    pub not_read: Vec<String>,
    pub edited: bool,
    pub state: State,
    pub changed: Vec<String>,
    pub missing: Vec<String>,
    /// Files beside it that are neither a source nor skipped.
    pub new: Vec<String>,
    /// Sources that differ only in their line endings.
    pub endings: Vec<String>,
}

impl Read {
    /// Why it is not fresh, as sentences.
    pub fn reasons(&self) -> Vec<String> {
        let mut w = vec![];
        if self.edited {
            w.push("The file was edited after it was written, or two versions were merged: its sum does not fit its lines.".to_string());
        }
        if self.state == State::Absent {
            w.push("Its source files are not beside it, so it cannot be checked.".into());
            return w;
        }
        // Of the setup of Voltage only the serial is looked at: see `read`.
        let setup = |f: &str| f == SETUP && self.handover.by.starts_with("Voltage");
        w.extend(self.changed.iter().map(|f| if setup(f) { format!("{f} has another serial than the handover.") } else { format!("{f} changed after it was measured.") }));
        w.extend(self.missing.iter().map(|f| format!("{f} is not there any more.")));
        w.extend(self.new.iter().map(|f| format!("{f} came after the handover and was not measured.")));
        w
    }
}

/// Whether a file is a handover file, by its name.
pub fn named(path: &Path) -> bool {
    path.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_ascii_lowercase().ends_with(ENDING))
}

fn sum(bytes: &[u8]) -> String {
    let mut s = Sum::new();
    s.add(bytes);
    s.end()
}

/// The same bytes with every CR LF as LF.
fn lf(bytes: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(bytes.len());
    for (i, b) in bytes.iter().enumerate() {
        if !(*b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
            o.push(*b);
        }
    }
    o
}

/// The SHA-256 of a file, and of the same bytes with CR LF read as LF.
pub fn file_sums(path: &Path) -> Result<(String, String), String> {
    let b = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((sum(&b), sum(&lf(&b))))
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
            x => return Err(format!("\"\\{}\" is no escape that is known", x.map(String::from).unwrap_or_default())),
        }
    }
    Ok(o)
}

fn put_number(v: Option<f64>, what: &str) -> Result<String, String> {
    match v {
        None => Ok("-".into()),
        // Rust writes the shortest digits that read back as the same number.
        Some(v) if v.is_finite() => Ok(format!("{v}")),
        Some(v) => Err(format!("{what} is {v}, which is not a number that can be handed over")),
    }
}

fn get_number(s: &str) -> Result<Option<f64>, String> {
    if s == "-" {
        return Ok(None);
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some).ok_or_else(|| format!("\"{s}\" is not a number"))
}

fn is_sum(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}")
}

/// The file as text. Refused when a number is not a number, or a sum is not a SHA-256.
pub fn text(h: &Handover) -> Result<String, String> {
    if h.what.is_empty() || h.by.is_empty() || h.for_app.is_empty() {
        return Err("a handover needs what, by and for".into());
    }
    let mut h = h.clone();
    h.sources.sort_by(|a, b| a.path.cmp(&b.path));
    h.skipped.sort_by(|a, b| a.path.cmp(&b.path));
    h.captures.sort_by(|a, b| a.path.cmp(&b.path));
    h.rows.sort_by(|a, b| (&a.signal, &a.quantity, &a.from, &a.channel).cmp(&(&b.signal, &b.quantity, &b.from, &b.channel)));
    h.notes.sort();
    for s in h.sources.iter().flat_map(|s| [&s.sha256, &s.sha256_lf]).chain(h.skipped.iter().filter_map(|s| s.sha256.as_ref())) {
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
    line(vec!["what".into(), t(&h.what)]);
    line(vec!["by".into(), t(&h.by)]);
    line(vec!["for".into(), t(&h.for_app)]);
    for (key, v) in [("unit-name", &h.unit_name), ("product", &h.product), ("serial", &h.serial), ("revision", &h.revision), ("condition", &h.condition)] {
        if let Some(v) = v {
            line(vec![key.into(), t(v)]);
        }
    }
    for s in &h.sources {
        line(vec!["source".into(), s.sha256.clone(), s.sha256_lf.clone(), t(&s.path)]);
    }
    for s in &h.skipped {
        line(vec!["skipped".into(), s.sha256.clone().unwrap_or_else(|| "-".into()), t(&s.path), t(&s.why)]);
    }
    for c in &h.captures {
        line(vec!["capture".into(), t(&c.path), c.samples.to_string(), put_number(c.interval, "the interval of a capture")?]);
    }
    let named = h.rows.iter().any(|r| r.requirement.is_some());
    line(std::iter::once("columns".to_string()).chain(COLUMNS.iter().map(|c| c.to_string())).chain(named.then(|| OPTIONAL[0].to_string())).collect());
    for r in &h.rows {
        let flags = if r.flags.is_empty() { "-".to_string() } else { r.flags.iter().map(|f| t(f)).collect::<Vec<_>>().join(",") };
        let what = format!("{} {}", r.signal, r.quantity);
        line(vec![
            "row".into(), t(&r.signal), t(&r.quantity), t(&r.channel), t(&r.from), r.verdict.word().into(),
            put_number(r.value, &what)?, t(&r.unit), put_number(r.low, &what)?, put_number(r.high, &what)?, put_number(r.doubt, &what)?, flags, t(&r.why),
        ].into_iter().chain(named.then(|| t(r.requirement.as_deref().unwrap_or("")))).collect());
    }
    for (path, note) in &h.notes {
        line(vec!["note".into(), t(path), t(note)]);
    }
    let body = sum(out.as_bytes());
    let end = format!("end\t{} rows\t{} not checked\t{} skipped\tbody {body}\n", h.rows.len(), h.not_checked(), h.skipped.len());
    Ok(out + &end)
}

/// "3 rows" as 3.
fn count(field: Option<&str>, word: &str) -> Option<usize> {
    field?.strip_suffix(word)?.trim().parse().ok()
}

/// Reads the text of a file. Refused when it is no handover, of a newer version, or cut off.
pub fn parse(text: &str) -> Result<Parsed, String> {
    if quarter_report::record::is_record(text) {
        return from_result(text);
    }
    let text = text.strip_prefix('\u{feff}').unwrap_or(text).replace("\r\n", "\n");
    let first = text.lines().next().unwrap_or_default();
    let version: u32 = first.strip_prefix(FIRST).and_then(|v| v.trim().parse().ok()).filter(|v| *v > 0).ok_or("This is not a Quarter handover file: its first line is not \"quarter handover\" with a version.")?;
    if version > VERSION {
        return Err(format!("This file was made by a newer Quarter (handover {version}). This app reads handover {VERSION}. Update this app."));
    }
    // The end line is the last one, and everything above it is in its sum.
    let at = text.trim_end_matches('\n').rfind('\n').map_or(0, |i| i + 1);
    let last = &text[at..];
    if !last.starts_with("end\t") || !text.ends_with('\n') {
        return Err("The file was cut off: it has no end line.".into());
    }
    let end: Vec<&str> = last.trim_end().split('\t').collect();
    let edited = end.get(4).and_then(|b| b.strip_prefix("body ")) != Some(sum(text[..at].as_bytes()).as_str());
    let (mut h, mut not_read, mut columns) = (Handover::default(), Vec::<String>::new(), None::<Vec<String>>);
    let mut note = |w: String| if !not_read.contains(&w) { not_read.push(w) };
    for (i, l) in text[..at].lines().enumerate().skip(1) {
        let f: Vec<&str> = l.split('\t').collect();
        let bad = |why: String| format!("Line {}: {why}", i + 1);
        let need = |n: usize| if f.len() == n { Ok(()) } else { Err(bad(format!("{} has {} fields, and {n} are needed", f[0], f.len()))) };
        let one = |n: usize| get_text(f[n]).map_err(&bad);
        match f[0] {
            "what" | "by" | "for" | "unit-name" | "product" | "serial" | "revision" | "condition" => {
                need(2)?;
                let v = one(1)?;
                match f[0] {
                    "what" => h.what = v,
                    "by" => h.by = v,
                    "for" => h.for_app = v,
                    "unit-name" => h.unit_name = Some(v),
                    "product" => h.product = Some(v),
                    "serial" => h.serial = Some(v),
                    "revision" => h.revision = Some(v),
                    _ => h.condition = Some(v),
                }
            }
            "source" => {
                need(4)?;
                if !is_sum(f[1]) || !is_sum(f[2]) {
                    return Err(bad("a source needs two SHA-256 sums".into()));
                }
                h.sources.push(Source { path: one(3)?, sha256: f[1].into(), sha256_lf: f[2].into() });
            }
            "skipped" => {
                need(4)?;
                let sha256 = (f[1] != "-").then(|| f[1].to_string());
                if sha256.as_deref().is_some_and(|s| !is_sum(s)) {
                    return Err(bad("the sum of a skipped file is not a SHA-256".into()));
                }
                h.skipped.push(Skipped { path: one(2)?, sha256, why: one(3)? });
            }
            "capture" => {
                need(4)?;
                let samples = f[2].parse().map_err(|_| bad(format!("\"{}\" is not a number of samples", f[2])))?;
                h.captures.push(Capture { path: one(1)?, samples, interval: get_number(f[3]).map_err(&bad)? });
            }
            "columns" => {
                let names: Vec<String> = f[1..].iter().map(|c| c.to_string()).collect();
                if let Some(c) = COLUMNS.iter().find(|c| !names.iter().any(|n| n == *c)) {
                    return Err(bad(format!("the column {c} is missing")));
                }
                names.iter().filter(|n| !COLUMNS.contains(&n.as_str()) && !OPTIONAL.contains(&n.as_str())).for_each(|n| note(format!("column {n}")));
                columns = Some(names);
            }
            "row" => {
                let names = columns.as_ref().ok_or_else(|| bad("a row comes before the columns line".into()))?;
                need(names.len() + 1)?;
                let cell = |c: &str| f[1 + names.iter().position(|n| n == c).expect("checked above")];
                let txt = |c: &str| get_text(cell(c)).map_err(&bad);
                let num = |c: &str| get_number(cell(c)).map_err(&bad);
                let verdict = match cell("verdict") {
                    "held" => Verdict::Held,
                    "crossed" => Verdict::Crossed,
                    "not-checked" => Verdict::NotChecked,
                    v => return Err(bad(format!("\"{v}\" is no verdict of handover {VERSION}"))),
                };
                let flags = match cell("flags") {
                    "-" => vec![],
                    f => f.split(',').map(get_text).collect::<Result<_, _>>().map_err(&bad)?,
                };
                let requirement = match names.iter().position(|n| n == "requirement") {
                    Some(i) => Some(get_text(f[1 + i]).map_err(&bad)?).filter(|r| !r.is_empty()),
                    None => None,
                };
                h.rows.push(Row { signal: txt("signal")?, quantity: txt("quantity")?, channel: txt("channel")?, from: txt("from")?, verdict, value: num("value")?, unit: txt("unit")?, low: num("low")?, high: num("high")?, doubt: num("doubt")?, flags, why: txt("why")?, requirement });
            }
            "note" => {
                need(3)?;
                h.notes.push((one(1)?, one(2)?));
            }
            "end" => return Err(bad("an end line stands before the end".into())),
            other => note(other.to_string()),
        }
    }
    let (rows, not, skipped) = (count(end.get(1).copied(), "rows"), count(end.get(2).copied(), "not checked"), count(end.get(3).copied(), "skipped"));
    if rows != Some(h.rows.len()) || not != Some(h.not_checked()) || skipped != Some(h.skipped.len()) {
        return Err(format!(
            "The file was cut off or lines were taken out: its end line counts {}, {} not checked and {} skipped, and the file has {}, {} not checked and {} skipped.",
            plural(rows.unwrap_or(0), "rows"), not.unwrap_or(0), skipped.unwrap_or(0), plural(h.rows.len(), "rows"), h.not_checked(), h.skipped.len()
        ));
    }
    if h.what.is_empty() || h.by.is_empty() || h.for_app.is_empty() {
        return Err("The file does not say what it is, who made it, or for whom.".into());
    }
    Ok(Parsed { handover: h, not_read, edited })
}

/// The build commit as the result record takes it: 7 to 40 lower-case hex digits, `+dirty` behind it for a changed tree,
/// or `unknown`. The room names a changed tree `-dirty`.
pub fn commit_word(commit: &str) -> String {
    let (hex, dirty) = match commit.strip_suffix("-dirty").or_else(|| commit.strip_suffix("+dirty")) {
        Some(h) => (h, true),
        None => (commit, false),
    };
    if (7..=40).contains(&hex.len()) && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        format!("{hex}{}", if dirty { "+dirty" } else { "" })
    } else {
        "unknown".into()
    }
}

/// A handover as `quarter result 1`: what Voltage writes now. The serial, the product and each row's requirements go in.
/// A capture that was refused is `unread`, which makes the whole record Not checked; a file of another kind, or a folder,
/// is `skipped`.
pub fn result(h: &Handover, commit: &str) -> quarter_report::record::Record {
    use quarter_report::record::{By, Capture as C, Other, Record, Row as R, Said, Source as S};
    let (app, version) = h.by.rsplit_once(' ').unwrap_or((h.by.as_str(), "unknown"));
    let other = |s: &Skipped| Other { sha256: s.sha256.clone(), path: s.path.clone(), why: s.why.clone() };
    let plain = |s: &Skipped| s.path.ends_with('/') || s.why == "not a CSV or TSV file";
    Record {
        what: h.what.clone(),
        by: By { app: app.into(), version: version.into(), commit: commit_word(commit) },
        for_app: Some(h.for_app.clone()).filter(|f| !f.is_empty()),
        unit_name: h.unit_name.clone().unwrap_or_else(|| "-".into()),
        product: h.product.clone(),
        serial: h.serial.clone(),
        revision: h.revision.clone(),
        condition_note: h.condition.clone(),
        sources: h.sources.iter().map(|s| S { sha256: s.sha256.clone(), sha256_lf: s.sha256_lf.clone(), role: if s.path == "limits.txt" { "limits" } else { "data" }.into(), path: s.path.clone() }).collect(),
        unread: h.skipped.iter().filter(|s| !plain(s)).map(other).collect(),
        skipped: h.skipped.iter().filter(|s| plain(s)).map(other).collect(),
        captures: h.captures.iter().map(|c| C { path: c.path.clone(), samples: c.samples, interval: c.interval }).collect(),
        rows: h.rows.iter().map(|r| R {
            item: r.signal.clone(),
            quantity: r.quantity.clone(),
            place: r.channel.clone(),
            from: r.from.clone(),
            verdict: match r.verdict { Verdict::Held => Said::Pass, Verdict::Crossed => Said::Fail, Verdict::NotChecked => Said::NotChecked },
            value: r.value,
            unit: r.unit.clone(),
            low: r.low,
            high: r.high,
            doubt: r.doubt,
            flags: r.flags.clone(),
            requirement: r.requirement.iter().flat_map(|x| x.split(',').map(|y| y.trim().to_string())).filter(|y| !y.is_empty()).collect(),
            why: r.why.clone(),
        }).collect(),
        notes: h.notes.clone(),
    }
}

/// Reads `quarter result 1` into the handover Entropy knows. A record that is Not checked as a whole is refused with its
/// reasons, so Entropy counts it as one board not checked. One whose sum does not fit is read, marked edited: no row counts.
fn from_result(text: &str) -> Result<Parsed, String> {
    use quarter_report::record::{parse, Said, EDITED};
    let read = parse(text)?;
    let whole: Vec<&String> = read.not_checked.iter().filter(|w| w.as_str() != EDITED).collect();
    if !whole.is_empty() {
        return Err(whole.iter().map(|w| w.as_str()).collect::<Vec<_>>().join(" "));
    }
    let r = read.record;
    let skipped = |o: &quarter_report::record::Other| Skipped { path: o.path.clone(), sha256: o.sha256.clone(), why: o.why.clone() };
    let mut h = Handover {
        what: r.what,
        by: format!("{} {}", r.by.app, r.by.version),
        for_app: r.for_app.unwrap_or_default(),
        unit_name: Some(r.unit_name),
        product: r.product,
        serial: r.serial,
        revision: r.revision,
        condition: r.condition_note,
        sources: r.sources.iter().map(|s| Source { path: s.path.clone(), sha256: s.sha256.clone(), sha256_lf: s.sha256_lf.clone() }).collect(),
        skipped: r.skipped.iter().chain(&r.unread).map(skipped).collect(),
        captures: r.captures.iter().map(|c| Capture { path: c.path.clone(), samples: c.samples, interval: c.interval }).collect(),
        rows: r.rows.into_iter().map(|x| Row {
            signal: x.item,
            quantity: x.quantity,
            channel: x.place,
            from: x.from,
            verdict: match x.verdict { Said::Pass => Verdict::Held, Said::Fail => Verdict::Crossed, Said::NotChecked => Verdict::NotChecked },
            value: x.value,
            unit: x.unit,
            low: x.low,
            high: x.high,
            doubt: x.doubt,
            flags: x.flags,
            why: x.why,
            requirement: Some(x.requirement.join(",")).filter(|q| !q.is_empty()),
        }).collect(),
        notes: r.notes,
    };
    h.skipped.sort_by(|a, b| a.path.cmp(&b.path));
    if h.for_app.is_empty() {
        h.for_app = r.by.app;
    }
    Ok(Parsed { handover: h, not_read: read.not_read, edited: read.edited })
}

/// Writes `quarter result 1` through a half file and a rename. False when it was the same already and was left alone.
pub fn write_result(file: &Path, h: &Handover, commit: &str) -> Result<bool, String> {
    let t = quarter_report::record::text(&result(h, commit))?;
    put(file, &t)
}

/// Writes the file, through a half file and a rename. False when it was the same already and was left alone.
pub fn write(file: &Path, h: &Handover) -> Result<bool, String> {
    put(file, &text(h)?)
}

fn put(file: &Path, t: &str) -> Result<bool, String> {
    if std::fs::read(file).is_ok_and(|b| b == t.as_bytes()) {
        return Ok(false);
    }
    let half = file.with_extension("half");
    std::fs::write(&half, &t).and_then(|()| std::fs::rename(&half, file)).map_err(|e| {
        std::fs::remove_file(&half).ok();
        format!("{}: {e}", file.display())
    })?;
    Ok(true)
}

/// The file beside the captures in which Voltage keeps the equipment, the operator and the serial of the board.
const SETUP: &str = "setup.txt";

/// The serial in that file: its last line `Unit: ...` or `Serial: ...`, as Voltage reads it. None when it is blank or missing.
fn setup_serial(text: &str) -> Option<String> {
    let of = |line: &str| line.split_once(':').filter(|(key, _)| ["unit", "serial"].contains(&key.trim().to_lowercase().as_str())).map(|(_, v)| v.trim().to_string());
    text.trim_start_matches('\u{feff}').lines().rev().find_map(of).filter(|v| !v.is_empty())
}

/// Reads a file and looks again at every source beside it.
pub fn read(file: &Path) -> Result<Read, String> {
    let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let text = String::from_utf8(bytes).map_err(|_| format!("{} is not UTF-8 text", file.display()))?;
    let Parsed { handover, not_read, edited } = parse(&text)?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let (mut changed, mut missing, mut endings, mut there) = (vec![], vec![], vec![], 0);
    let summed = handover.sources.iter().map(|s| (&s.path, Some((&s.sha256, &s.sha256_lf)))).chain(handover.skipped.iter().map(|s| (&s.path, s.sha256.as_ref().map(|x| (x, x)))));
    for (path, sums) in summed {
        let at = dir.join(path);
        if at.symlink_metadata().is_err() {
            missing.push(path.clone());
            continue;
        }
        there += 1;
        let Some((raw, plain)) = sums else { continue };
        match file_sums(&at) {
            Ok((r, _)) if r == *raw => {}
            Ok((_, l)) if l == *plain => endings.push(path.clone()),
            _ => changed.push(path.clone()),
        }
    }
    // Every file beside it is a source, or was skipped, or came later.
    let known: Vec<&str> = handover.sources.iter().map(|s| s.path.as_str()).chain(handover.skipped.iter().map(|s| s.path.as_str())).map(|p| p.split('/').next().unwrap_or(p)).collect();
    let mut new = vec![];
    for e in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let small = name.to_ascii_lowercase();
        // Voltage writes `setup.txt` beside the captures, with who measured. It is never measured, so it is no new file.
        if name.starts_with('.') || small.ends_with(ENDING) || small.ends_with(".quarter.half") || (name == SETUP && handover.by.starts_with("Voltage")) {
            continue;
        }
        if !known.contains(&name.as_str()) && !known.contains(&format!("{name}/").as_str()) {
            new.push(name);
        }
    }
    new.sort();
    // It names the board too. When a person corrected the serial there, the handover is of the wrong board.
    if handover.by.starts_with("Voltage")
        && let Some(serial) = handover.serial.as_deref()
        && let Ok(b) = quarter_report::read_file(dir.join(SETUP), 1 << 20)
        && setup_serial(&String::from_utf8_lossy(&b)).is_some_and(|s| s != serial.trim())
        && !changed.iter().any(|c| c == SETUP)
    {
        changed.push(SETUP.into());
    }
    let state = if edited {
        State::Old
    } else if there == 0 && !(handover.sources.is_empty() && handover.skipped.is_empty()) {
        State::Absent
    } else if changed.is_empty() && missing.is_empty() && new.is_empty() {
        State::Fresh
    } else {
        State::Old
    };
    if state == State::Absent {
        (missing, new) = (vec![], vec![]);
    }
    Ok(Read { handover, not_read, edited, state, changed, missing, new, endings })
}

/// The files that [`read`] looks at: the handover, each source and each skipped file, and the setup. Its folder too, whose time
/// changes when a new file comes into it. A window looks at them later and reads the handover again when one is another one.
pub fn rests_on(file: &Path) -> Vec<PathBuf> {
    let dir = file.parent().unwrap_or(Path::new("."));
    let h = std::fs::read_to_string(file).ok().and_then(|t| parse(&t).ok()).map(|p| p.handover).unwrap_or_default();
    let beside = h.sources.iter().map(|s| dir.join(&s.path)).chain(h.skipped.iter().map(|s| dir.join(&s.path)));
    [file.to_path_buf(), dir.to_path_buf(), dir.join(SETUP)].into_iter().chain(beside).collect()
}

/// Where the handover of a folder goes: `FOLDER/WHAT.quarter.txt`.
pub fn place(folder: &Path, what: &str) -> PathBuf {
    folder.join(format!("{what}{ENDING}"))
}

/// Where the folder of the boards last handed over is kept: beside the apps' cards, for every Quarter app.
pub fn boards_memory(cards: &Path) -> PathBuf {
    cards.parent().unwrap_or(cards).join("last-boards.txt")
}

/// Remembers the folder that holds one folder per board, so Entropy opens there next. Not kept is not a fault.
pub fn remember_boards(cards: &Path, parent: &Path) {
    let file = boards_memory(cards);
    if let Some(d) = file.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(file, parent.to_string_lossy().as_bytes());
}

/// The folder of the boards last handed over, if it is still there.
pub fn last_boards(cards: &Path) -> Option<PathBuf> {
    let text = std::fs::read_to_string(boards_memory(cards)).ok()?;
    Some(PathBuf::from(text.trim())).filter(|p| p.is_absolute() && p.is_dir())
}

#[cfg(test)]
mod boards_memory_tests {
    use super::*;

    /// Voltage remembers the parent of the board it handed over; Entropy opens there, while it is still there.
    #[test]
    fn the_folder_of_the_boards_is_remembered_for_the_next_app() {
        let d = std::env::temp_dir().join(format!("quarter-boards-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (cards, boards) = (d.join("Quarter/apps"), d.join("my boards"));
        std::fs::create_dir_all(&boards).unwrap();
        assert_eq!(last_boards(&cards), None);
        remember_boards(&cards, &boards);
        assert_eq!(last_boards(&cards), Some(boards.clone()));
        std::fs::remove_dir_all(&boards).unwrap();
        assert_eq!(last_boards(&cards), None, "a folder that went is not opened");
        let _ = std::fs::remove_dir_all(&d);
    }
}
