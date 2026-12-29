//! What an engineer hands in, the same for every app.
//!
//! - [`limits`]: limits as people write them, `CH1 highest <= 3.6 V`, and the answers held, crossed or not checked.
//! - [`Report`]: what was found, as tables, facts and curves, with the files it is made of.
//! - [`page`]: the report as one web page that needs nothing else and prints as PDF.
//! - [`book`]: the same as an Excel workbook, with numbers as numbers.
//! - [`gaps`]: samples that are missing from a recording, by one rule for every app.
//! - [`place`]: where a file is, written the same way on every system.
//!
//! Three rules hold for every app. A limit that cannot be judged is never passed. A file that was not read is named. And
//! every page says which files it is made of, by their SHA-256, which version made it, with which settings, and how the
//! numbers were worked out.

pub mod book;
pub mod door;
pub mod gaps;
pub mod limits;
pub mod page;
pub mod place;
pub mod record;
pub mod sign;
pub mod usage;

use sha2::{Digest, Sha256};

pub use limits::{Answer, Margin, Verdict};

/// One cell of a table.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell {
    Text(String),
    /// A number in its plain unit: volts and seconds, never millivolts. The page writes it with a prefix, Excel as it is.
    Value(f64, &'static str),
    /// A number and how the page writes it.
    Shown(f64, String),
    Empty,
}

impl From<&str> for Cell {
    fn from(s: &str) -> Cell {
        if s.is_empty() { Cell::Empty } else { Cell::Text(s.into()) }
    }
}

impl From<String> for Cell {
    fn from(s: String) -> Cell {
        s.as_str().into()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    pub title: String,
    /// For numbers in a plain unit the unit belongs into the name: "Rise (s)".
    pub head: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

/// A curve with its limits as lines, and the facts under it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Curve {
    pub title: String,
    /// Behind the title, quieter.
    pub aside: String,
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub lines: Vec<f64>,
    pub facts: Vec<(String, String)>,
    /// What a person has to know before they believe it.
    pub note: String,
    /// Drawn as a plot with axes, ticks and units, when given. Without it, a small curve as before.
    pub plot: Option<Plot>,
}

/// How a curve is drawn when it has to be read and not only seen: axes with ticks and their units, other curves over it that
/// share its x, and a line at zero.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plot {
    /// "Time" and "s": the axis says "Time (ms)" when the numbers are in thousandths.
    pub x_label: String,
    pub x_unit: String,
    pub y_label: String,
    pub y_unit: String,
    /// What the curve itself is called in the key, and whether it is drawn as dots (measured points) and not as a line.
    pub name: String,
    pub dots: bool,
    /// Curves over it, as lines, with their names. Each has one value for each x.
    pub over: Vec<(String, Vec<f64>)>,
    /// A line at zero, and zero inside the picture.
    pub zero: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    /// On the page and in the workbook.
    Table(Table),
    /// In the workbook only: too wide for a page, or said there in another form.
    Sheet(Table),
    Head(String),
    /// One thing of many, such as a file: its name, a quiet line, and notes.
    Item { title: String, about: String, notes: Vec<String> },
    Curve(Curve),
    Facts(Vec<(String, String)>),
    Text(String),
    List(Vec<String>),
    Code(Code),
}

/// Lines of a source, as they stand in it: with their numbers, their spaces, and one of them marked.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Code {
    /// The file, or where it is from.
    pub title: String,
    /// The number of the first line.
    pub first: u32,
    pub lines: Vec<String>,
    pub marked: Option<u32>,
    /// What a person has to know before they believe it.
    pub note: String,
}

/// A file that the report is made of.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub name: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Report {
    pub title: String,
    /// Whose it is. May be empty.
    pub company: String,
    /// "Voltage 0.0.5".
    pub made_by: String,
    pub date: String,
    /// One line under the title: what was read and what was found.
    pub summary: String,
    /// What stands before a measurement in the table of limits: "File", "Channel".
    pub places: Vec<String>,
    pub verdicts: Vec<Verdict>,
    /// The page and the workbook have a Margin column beside each limit.
    pub margins: bool,
    /// How many limits the verdicts come from, when one limit is held against many things. 0 when each has one.
    pub limits: usize,
    /// Points that a person closed by saying where they were checked, as a sentence each. Nobody checked that here, so a
    /// report with one of them is never green, and its command does not end with 0.
    pub by_word: Vec<String>,
    /// How a place is called in the headline, when its label in the table would read badly there: the label, and the words.
    pub called: Vec<(String, String)>,
    /// Files and things that were not read, with the reason. They count as not checked.
    pub not_read: Vec<String>,
    /// Everything in `not_read` is a file or a line that was not read. The app compares nothing, so the page does not say
    /// "not compared" either.
    pub only_unread: bool,
    /// What stands in `not_read` are sentences about what was not compared, as in a review of changes, and not files. The
    /// list of what was not checked then does not call them files.
    pub sentences: bool,
    /// Lines of the limits that could not be read, by their number. What they ask for was not checked.
    pub lines_unread: Vec<usize>,
    /// Columns, signals, channels or lines that were left out of the numbers, and why: what, then the reason.
    pub skipped: Vec<(String, String)>,
    /// Readers that were not tried on real files, or only on some, and what is missing: the reader, then what is not known.
    pub unproven: Vec<(String, String)>,
    /// What was left aside without harm, such as a picture in a folder of tables.
    pub aside: Vec<String>,
    /// What nobody compared and what is no fault, as a sentence each, such as a supply that was not measured. It does not change
    /// the result, and the report has it where it would say that nothing was left unchecked.
    pub uncompared: Vec<String>,
    pub parts: Vec<Part>,
    /// How the numbers were worked out.
    pub how: Vec<String>,
    pub settings: Vec<(String, String)>,
    pub sources: Vec<Source>,
    /// What the app does not decide, at the foot of the page.
    pub last_word: String,
    /// The result in the app's own words, for a comparison that has no limits. It can only make a report worse: `worst` is
    /// the worse one of this and what the rest of the report gives, and its words count only as long as it is the worst.
    pub own: Option<(Worst, String)>,
    /// What the app found that no limit asks about, as a sentence each. It stands beside the result of the checks in the sign-off
    /// block and in the short text, so that "All 8 checks PASS." is never the only thing said there. It does not change the
    /// result by itself: an app that wants that sets `own`. Empty for an app that finds nothing beside its limits.
    pub also: Vec<String>,
    /// The sign-off block: who signs, and the box for the decision. None for an app that has no such page.
    pub sign: Option<Sign>,
    /// The page is the short one that is handed over. None: the full page, as ever.
    pub brief: Option<Brief>,
}

/// The one page beside the full report. It has the same head, the same result and the same decision box. Checks that passed are
/// a number, and what was not checked for one reason is one row. The verdicts of the report are never shortened for it. What
/// failed is for the app to say in `parts`, each check of it, because the page itself lists no verdict that failed.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Brief {
    /// What stands behind the number of those that passed, such as their names.
    pub after: Vec<Part>,
    /// What a person typed as the next step, and it is marked as that. Empty: a line to write on.
    pub next: String,
}

/// The foot of a page that a person signs and hands in. The page says the result of the checks in the shared words. The
/// decision itself is a box that a person fills: no app fills it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Sign {
    /// Who signs: role, name and date. A name or a date that is not known stays empty, and the page leaves a line to write on.
    pub signers: Vec<Signer>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Signer {
    pub role: String,
    pub name: String,
    pub date: String,
}

/// The three ways to decide, in the order of the box.
pub const DECISIONS: [&str; 3] = ["Go", "No-go", "Go with conditions"];

/// The worst that was found, for the colour of a page and the exit code of a command. The later, the worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Worst {
    /// There was nothing to hold it against.
    NoLimits,
    Held,
    /// All that was checked here held, and the rest is a person's word.
    Word,
    Open,
    Crossed,
}

/// One thing that was not checked: what kind, what, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Open {
    pub kind: &'static str,
    /// Empty when the reason is a whole sentence that needs nothing before it.
    pub what: String,
    pub why: String,
}

/// The kinds that come from `not_read`. Where `only_unread` is set, the last stands in place of the second.
pub(crate) const UNREAD: &str = "File not read";
const NOT_COMPARED: &str = "Not read or compared";
const NOT_READ: &str = "Not read";

impl Open {
    /// In one line: "Limit: b.csv Rise, the file gives no sample interval".
    pub fn line(&self) -> String {
        if self.what.is_empty() { format!("{}: {}", self.kind, self.why) } else { format!("{}: {}, {}", self.kind, self.what, self.why) }
    }
}

impl Report {
    /// Everything that was not checked, in one list for the top of the page and a sheet of the workbook: each limit that is not
    /// checked, each file that was not read, each line of the limits that was not read, each column or signal that was
    /// skipped, and each point that rests on a person's word. All with the reason.
    ///
    /// This list is the one meaning of "not checked": `found` reads the same fields, so a report with a line here is never
    /// green and never ends with 0, and one without a line says "Nothing was left unchecked" (architecture review A3).
    /// A reader that no real file has proven is not in it: that is known of the app, and not of this report. It stands
    /// under a heading of its own (`unproven`). An app that knows a file of this report went through such a reader says
    /// so in `skipped` or in a verdict.
    ///
    /// An app that says in `own` that not everything was checked, and gives no line for it, has its own words here: the list is not empty then.
    pub fn not_checked(&self) -> Vec<Open> {
        let mut all = vec![];
        for v in &self.verdicts {
            if let Answer::NotChecked(why) = &v.answer {
                let what = v.place.iter().map(String::as_str).chain([v.what.as_str()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                all.push(Open { kind: "Limit", what, why: why.clone() });
            }
        }
        let sentence = if self.only_unread { NOT_READ } else { NOT_COMPARED };
        for s in &self.not_read {
            // A sentence without a colon is its own reason. No reason is made up for it, and it is not the name of a file.
            // In a list of sentences, a colon after the first sentence is part of a later one, so nothing is cut there.
            let (kind, what, why) = match s.split_once(": ").filter(|(what, _)| !self.sentences || !what.contains(". ")) {
                Some((what, why)) => (if self.sentences { sentence } else { UNREAD }, what, why),
                None => (sentence, "", s.as_str()),
            };
            all.push(Open { kind, what: what.into(), why: why.into() });
        }
        for n in &self.lines_unread {
            all.push(Open { kind: "Limit not read", what: format!("line {n} of the limits"), why: "the line could not be read, so what it asks for was not checked".into() });
        }
        all.extend(self.skipped.iter().map(|(what, why)| Open { kind: "Skipped", what: what.clone(), why: why.clone() }));
        for s in &self.by_word {
            // It stands before a comma or a period in some places, so it brings no period of its own.
            all.push(Open { kind: "Statement", what: s.trim_end_matches('.').into(), why: "a person's statement, nobody checked it here".into() });
        }
        if let Some((Worst::Open | Worst::Word, words)) = self.own.as_ref().filter(|_| all.is_empty()) {
            all.push(Open { kind: "Result", what: words.trim_end_matches('.').into(), why: "what it is stands in the rest of this report".into() });
        }
        all
    }

    pub fn count(&self, f: impl Fn(&Answer) -> bool) -> usize {
        self.verdicts.iter().filter(|v| f(&v.answer)).count()
    }

    pub fn worst(&self) -> Worst {
        self.own.as_ref().map_or(Worst::NoLimits, |o| o.0).max(self.found())
    }

    /// What the verdicts, the statements and the files that were not read give.
    fn found(&self) -> Worst {
        if self.count(|a| *a == Answer::Crossed) > 0 {
            Worst::Crossed
        } else if !self.not_read.is_empty() || !self.lines_unread.is_empty() || !self.skipped.is_empty() || self.count(|a| matches!(a, Answer::NotChecked(_))) > 0 {
            Worst::Open
        } else if !self.by_word.is_empty() {
            // Also with no limit at all: a person's word is in the list of what was not checked.
            Worst::Word
        } else if self.verdicts.is_empty() {
            Worst::NoLimits
        } else {
            Worst::Held
        }
    }

    /// 0 all held, 3 a limit was crossed, 5 something was not checked: the numbers of every Quarter command.
    pub fn exit_code(&self) -> i32 {
        match self.worst() { Worst::Crossed => 3, Worst::Open | Worst::Word => 5, Worst::Held | Worst::NoLimits => 0 }
    }

    /// Crossed first, then what was not checked, else in the order of the limits.
    pub fn sorted(&self) -> Vec<&Verdict> {
        let mut v: Vec<&Verdict> = self.verdicts.iter().collect();
        v.sort_by_key(|v| match v.answer { Answer::Crossed => 0, Answer::NotChecked(_) => 1, Answer::Held => 2 });
        v
    }

    /// Whether a file is one that this report is made of: by what is in it, whatever it is called by now, or by its
    /// name, when somebody changed it since it was read. Such a file is never written over.
    pub fn made_of(&self, name: &str, bytes: &[u8]) -> bool {
        let last = |n: &str| n.rsplit(['/', '\\']).next().unwrap_or(n).to_lowercase();
        let sum = sha256(bytes);
        self.sources.iter().any(|s| s.sha256 == sum || last(&s.name) == last(name))
    }

    /// What became of the things in `not_read`, as a heading.
    pub fn unread(&self) -> &'static str {
        if self.only_unread { "Not read" } else { "Not read or not compared" }
    }

    /// What stands first: how many failed, how many are open, and the worst of those that failed. "1 of 13 checks failed, 3 not
    /// checked. Worst: board3.csv CH4 max 14.4 V, limit ≤ 3.30 V". Empty without limits.
    pub fn headline(&self) -> String {
        if let Some((_, words)) = self.own.as_ref().filter(|o| o.0 == self.worst()) {
            return words.clone();
        }
        let n = self.verdicts.len();
        let checks = if n == 1 { "check" } else { "checks" };
        let (failed, open) = (self.count(|a| *a == Answer::Crossed), self.count(|a| matches!(a, Answer::NotChecked(_))));
        let mut rest = if open > 0 { format!(", {open} not checked") } else { String::new() };
        if !self.not_read.is_empty() {
            rest += &format!(", {} {}", self.not_read.len(), self.unread().to_lowercase());
        }
        match self.lines_unread.as_slice() {
            [] => {}
            [n] => rest += &format!(", 1 limit not read (line {n})"),
            [most @ .., last] => rest += &format!(", {} limits not read (lines {} and {last})", most.len() + 1, most.iter().map(usize::to_string).collect::<Vec<_>>().join(", ")),
        }
        if !self.skipped.is_empty() {
            rest += &format!(", {} left out", self.skipped.len());
        }
        if self.worst() == Worst::Crossed && !self.by_word.is_empty() {
            rest += &format!(", {} on a person's statement", self.by_word.len());
        }
        match self.worst() {
            Worst::NoLimits => String::new(),
            Worst::Word => format!("{n} {checks} passed. {}", self.words()),
            Worst::Held => if n == 1 { "1 check passed".into() } else { format!("All {n} checks passed") },
            Worst::Open if n == 0 => format!("Not everything was checked: {}", rest.trim_start_matches(", ")),
            Worst::Open => format!("Not everything was checked: {} of {n} {checks} passed{rest}{}", self.count(|a| *a == Answer::Held), if self.by_word.is_empty() { String::new() } else { format!(". {}", self.words()) }),
            Worst::Crossed => {
                let worst = self.verdicts.iter().filter(|v| v.answer == Answer::Crossed).map(|v| (v.beyond(), v)).fold(None::<(f64, &Verdict)>, |best, new| if best.is_some_and(|b| b.0 >= new.0) { best } else { Some(new) });
                let worst = worst.map_or(String::new(), |(_, v)| {
                    let value = v.found.split(", ").next().unwrap_or_default();
                    // "Max" in the table is "max" in a sentence, and RMS stays.
                    let what = if v.what.chars().nth(1).is_some_and(char::is_uppercase) { v.what.clone() } else { v.what.chars().take(1).flat_map(char::to_lowercase).chain(v.what.chars().skip(1)).collect() };
                    let name = v.place.iter().map(|p| self.called.iter().find(|c| c.0 == *p).map_or(p.as_str(), |c| c.1.as_str())).chain([what.as_str()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                    let words = if value.is_empty() { name } else { format!("{name}: {value}") };
                    let limit = v.range();
                    format!(". {} {words}{}", if failed == 1 { "Failed:" } else { "Worst:" }, if limit.is_empty() { String::new() } else { format!(", limit {limit}") })
                });
                format!("{failed} of {n} {checks} failed{rest}{worst}")
            }
        }
    }

    fn words(&self) -> String {
        match self.by_word.len() { 1 => "1 point relies on a person's statement and was not checked here".into(), n => format!("{n} points rely on a person's statement and were not checked here") }
    }

    /// The check with the smallest margin, as a percent of its limit: the one that is closest to failing, or the worst that
    /// failed. None when no check has a margin with a percent.
    pub fn worst_margin(&self) -> Option<&Verdict> {
        self.verdicts.iter().filter_map(|v| Some((v.margin()?.percent?, v))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }

    /// "Worst margin: board3.csv CH4 max, -8.3 % (-300 mV)". Empty without one.
    pub fn worst_margin_line(&self) -> String {
        let Some(v) = self.worst_margin() else { return String::new() };
        let name = v.place.iter().map(String::as_str).chain([v.what.as_str()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        format!("Worst margin: {name}, {}.", v.margin_text())
    }

    /// The result of the day in the shared words, for the line above the decision: "All 8 checks PASS.", or which FAILED and
    /// which were Not checked. A person's statement and a file that was not read are not checked, so they are never a PASS.
    pub fn result(&self) -> String {
        let named = |all: Vec<String>| {
            let more = all.len().saturating_sub(8);
            let mut shown: Vec<String> = all.into_iter().take(8).collect();
            if more > 0 {
                shown.push(format!("and {more} more"));
            }
            shown.join("; ")
        };
        // "Max" in the table is "max" in a sentence, and RMS stays, as in the headline.
        let name = |v: &Verdict| {
            let what: String = if v.what.chars().nth(1).is_some_and(char::is_uppercase) { v.what.clone() } else { v.what.chars().take(1).flat_map(char::to_lowercase).chain(v.what.chars().skip(1)).collect() };
            v.place.iter().map(String::as_str).chain([what.as_str()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ")
        };
        let failed: Vec<String> = self.verdicts.iter().filter(|v| v.answer == Answer::Crossed).map(name).collect();
        let open: Vec<String> = self.not_checked().into_iter().map(|o| if o.what.is_empty() { o.why.trim_end_matches('.').to_string() } else { o.what }).collect();
        let n = self.verdicts.len();
        let mut out = vec![];
        if !failed.is_empty() {
            out.push(format!("{} FAILED: {}.", failed.len(), named(failed)));
        }
        if !open.is_empty() {
            out.push(format!("{} Not checked: {}.", open.len(), named(open)));
        }
        if out.is_empty() {
            return if n == 0 { "No limits were set. Nothing was held against a limit.".into() } else { format!("All {n} {} PASS.", if n == 1 { "check" } else { "checks" }) };
        }
        let passed = self.count(|a| *a == Answer::Held);
        if passed > 0 {
            out.push(format!("{passed} PASS."));
        }
        out.join(" ")
    }

    /// What stands under "Not checked" when that list is empty: `nothing`, or what nobody compared.
    pub(crate) fn none_open(&self, nothing: &str) -> String {
        if self.uncompared.is_empty() { nothing.to_string() } else { self.uncompared.join(" ") }
    }

    /// The sign-off block as plain lines, for a command and for a text: the result in the shared words, what was not checked,
    /// and a line for each signer. A name or a date that is not known is a line to write on, never a made-up one. Empty
    /// without a sign-off block.
    pub fn sign_text(&self) -> Vec<String> {
        let Some(sign) = &self.sign else { return vec![] };
        let fill = |s: &str| if s.is_empty() { "____________________".to_string() } else { s.to_string() };
        let mut out = vec![format!("Result of the checks: {}", self.result())];
        out.extend(self.also.iter().map(|s| format!("Also found, and not covered by a limit: {s}")));
        let open = self.not_checked();
        if open.is_empty() {
            out.push(format!("Not checked: {}", self.none_open("nothing was left unchecked.")));
        } else {
            out.push("Not checked:".into());
            out.extend(open.iter().map(|o| format!("  {}", o.line())));
        }
        out.extend(sign.signers.iter().map(|x| format!("{}: {}  Signature: ____________________  Date: {}", x.role, fill(&x.name), fill(&x.date))));
        out
    }

    /// The result as plain lines, to paste into a message or a ticket: what it is of, the result, each check with its value, limit and
    /// margin (the failed ones first), everything that was not checked with the reason, and what it was made of. Nothing that
    /// makes the result worse is ever left out: a long list of passes is cut, with their number.
    pub fn plain(&self) -> String {
        let mut out = vec![self.title.clone(), if self.verdicts.is_empty() && self.own.is_some() { self.headline() } else { self.result() }];
        if !self.summary.is_empty() {
            out.push(self.summary.clone());
        }
        out.extend(self.also.iter().map(|s| format!("Also found, and not covered by a limit: {s}")));
        let (mut passes, passed) = (0, self.count(|a| *a == Answer::Held));
        for v in self.sorted() {
            if matches!(v.answer, Answer::NotChecked(_)) {
                continue;
            }
            if v.answer == Answer::Held {
                passes += 1;
                if passes > 40 {
                    continue;
                }
            }
            out.push(limit_line(v));
        }
        if passed > 40 {
            out.push(format!("and {} more that PASS", passed - 40));
        }
        out.extend(self.not_checked().iter().map(|o| format!("Not checked  {}{}{}: {}", o.kind, if o.what.is_empty() { "" } else { ", " }, o.what, o.why)));
        for p in &self.parts {
            if let Part::Facts(f) = p {
                out.extend(f.iter().map(|(a, b)| format!("{a}: {b}")));
            }
        }
        out.extend(self.unproven.iter().map(|(a, b)| format!("Not proven on real files  {a}: {b}")));
        if !self.sources.is_empty() {
            out.push(format!("Made from {}", self.sources.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")));
        }
        out.push([self.made_by.as_str(), self.date.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(", "));
        out.retain(|l| !l.trim().is_empty());
        out.join("\n") + "\n"
    }

    /// The whole report as text, for the clipboard: what the saved page says, with nothing cut. [`Report::plain`] is the
    /// short form for a message and leaves the parts out. As on the page, a sheet that is only in the workbook is not in
    /// it. A curve has its title, note and facts, and no picture.
    pub fn whole_text(&self) -> String {
        let cell = |c: &Cell| match c {
            Cell::Text(s) | Cell::Shown(_, s) => s.replace('\n', " "),
            Cell::Value(v, unit) => text(*v, unit),
            Cell::Empty => String::new(),
        };
        let pair = |(a, b): &(String, String)| format!("{a}: {b}");
        let item = |s: &String| format!("- {s}");
        let mut out = vec![self.title.clone(), self.company.clone(), self.date.clone(), self.headline(), self.summary.clone()];
        out.retain(|l| !l.is_empty());
        // What was not checked stands first, as on the page. The files that were not read have their own list.
        section(&mut out, "Not checked", self.not_checked().iter().filter(|o| ![UNREAD, NOT_COMPARED, NOT_READ].contains(&o.kind)).map(|o| format!("- {}, {}: {}", o.kind, o.what, o.why)));
        section(&mut out, self.unread(), self.not_read.iter().map(item));
        section(&mut out, "Not used", self.aside.iter().map(item));
        section(&mut out, "Readers not proven on real files", self.unproven.iter().map(pair));
        section(&mut out, "Limits", self.sorted().into_iter().map(limit_line));
        for p in &self.parts {
            match p {
                Part::Head(h) => out.extend([String::new(), h.clone()]),
                Part::Item { title, about, notes } => {
                    out.extend([String::new(), title.clone()]);
                    out.extend([about].into_iter().chain(notes).filter(|s| !s.is_empty()).cloned());
                }
                Part::Table(t) => {
                    if !t.title.is_empty() {
                        out.extend([String::new(), t.title.clone()]);
                    }
                    out.push(t.head.join(" | "));
                    out.extend(t.rows.iter().map(|r| r.iter().map(cell).collect::<Vec<_>>().join(" | ")));
                }
                Part::Sheet(_) => {}
                Part::Curve(c) => {
                    out.extend([String::new(), format!("{} {}", c.title, c.aside).trim().to_string(), c.note.clone()]);
                    out.extend(c.facts.iter().map(pair));
                }
                Part::Facts(f) => out.extend(f.iter().map(pair)),
                Part::Text(t) => out.push(t.clone()),
                Part::List(l) => out.extend(l.iter().map(item)),
                Part::Code(c) => {
                    out.extend([String::new(), c.title.clone()]);
                    out.extend(c.lines.iter().zip(c.first..).map(|(l, n)| format!("{}{n:>6}  {}", if c.marked == Some(n) { ">" } else { " " }, l.replace('\t', "    "))));
                    out.push(c.note.clone());
                }
            }
        }
        section(&mut out, "Method", self.how.iter().map(item));
        section(&mut out, "Settings", self.settings.iter().map(pair));
        section(&mut out, "Source files (SHA-256)", self.sources.iter().map(|s| format!("{}  {}", s.name, s.sha256)));
        section(&mut out, "Sign-off", self.sign_text().into_iter());
        out.extend([String::new(), self.last_word.clone()]);
        if !self.made_by.is_empty() {
            out.push(format!("Generated by {}.", self.made_by));
        }
        // One empty line between two blocks, and never two.
        out.dedup_by(|a, b| a.is_empty() && b.is_empty());
        // What a log printed can have terminal codes in it: they are not for a paste.
        (out.join("\n") + "\n").replace('\u{a0}', " ").chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect()
    }

    /// "Checks: 3 passed, 4 failed, 1 not checked."
    pub fn score(&self) -> String {
        if self.verdicts.is_empty() {
            return "No limits set.".into();
        }
        format!("Checks: {} passed, {} failed, {} not checked.", self.count(|a| *a == Answer::Held), self.count(|a| *a == Answer::Crossed), self.count(|a| matches!(a, Answer::NotChecked(_))))
    }
}

/// "PASS  board3.csv CH4 Max: 3.30 V, limit ≤ 3.60 V".
fn limit_line(v: &Verdict) -> String {
    let name = v.place.iter().map(String::as_str).chain([v.what.as_str()]).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
    let mut line = format!("{}  {name}: {}", v.answer.word(), v.found);
    for (word, text) in [("limit", v.range()), ("margin", v.margin_text())] {
        if !text.is_empty() {
            line += &format!(", {word} {text}");
        }
    }
    line
}

/// A heading with an empty line over it, and its lines. Nothing when there are no lines.
fn section(out: &mut Vec<String>, head: &str, lines: impl Iterator<Item = String>) {
    let mut lines = lines.peekable();
    if lines.peek().is_some() {
        out.extend([String::new(), head.to_string()]);
        out.extend(lines);
    }
}

pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// [`sha256`] of a file, read a piece at a time, so that a large one is not held in memory.
pub fn sha256_file(path: &std::path::Path) -> std::io::Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut std::fs::File::open(path)?, &mut hash)?;
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Why a file of `size` bytes was not read where `most` is the limit. [`read_file`] and [`door`] say the same.
fn too_large(size: u64, most: u64) -> String {
    format!("it is {} MB, larger than the limit of {} MB. It was not read", size.div_ceil(1 << 20), most >> 20)
}

/// Whether a file of lines ends with the end of a line. Without it the last value may be half of itself, as in a file that was cut
/// off. Where lines end with \r\n, as Windows programs write them, a \r alone at the end is a cut too: more came after it. The first \r of a
/// file says nothing yet: a table cut inside the end of its header looks the same, so that is doubted too.
pub fn ends_its_line(bytes: impl AsRef<[u8]>) -> bool {
    let bytes = bytes.as_ref();
    bytes.ends_with(b"\n") || bytes.ends_with(b"\r") && !bytes.contains(&b'\n') && bytes[..bytes.len() - 1].contains(&b'\r')
}

#[test]
fn a_return_alone_ends_a_line_only_where_all_lines_end_so() {
    for whole in ["a\nb\n", "a\r\nb\r\n", "a\rb\r"] {
        assert!(ends_its_line(whole), "{whole:?}");
    }
    for cut in ["", "a", "a\r", "\r", "a\nb", "a\r\nb\r", "a\rb"] {
        assert!(!ends_its_line(cut), "{cut:?}");
    }
}

/// The whole of a file of at most `most` bytes, as [`std::fs::read`] gives it. A larger one is not read: the error says
/// its size and the limit, so what it would have checked is Not checked. The size is looked at before anything is read.
pub fn read_file(path: impl AsRef<std::path::Path>, most: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let path = path.as_ref();
    let large = |size: u64| std::io::Error::new(std::io::ErrorKind::InvalidData, too_large(size, most));
    let about = std::fs::metadata(path)?;
    let size = if about.is_file() { about.len() } else { 0 };
    if size > most {
        return Err(large(size));
    }
    let mut all = Vec::with_capacity(size as usize + 1);
    std::fs::File::open(path)?.take(most.saturating_add(1)).read_to_end(&mut all)?;
    // It may have grown meanwhile.
    if all.len() as u64 > most {
        return Err(large(all.len() as u64));
    }
    Ok(all)
}

/// Today, where this computer is: 2026-12-15.
pub fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// The time of day, where this computer is, as hours and minutes: 1432.
pub fn clock() -> String {
    chrono::Local::now().format("%H%M").to_string()
}

/// A number with its unit and three digits: 3.28 V, 81.0 µs, 49.9 %. Without a unit, as a plain number.
pub fn text(v: f64, unit: &str) -> String {
    written(v, unit, 3)
}

/// A number as somebody gave it, with as many digits as it has: a limit of 14.25 V is not 14.2 V. At least three, at
/// most nine.
pub fn exact(v: f64, unit: &str) -> String {
    let size = |n: i32| if v == 0. || !v.is_finite() { 0. } else { (round(v, n) / v - 1.).abs() };
    // Up to three digits a percent is written with one place, and a limit of 0.25 % is no 0.3 %.
    let from = if unit == "%" && ((v * 10.).round() / 10. - v).abs() > 1e-9 * v.abs() { 4 } else { 3 };
    written(v, unit, (from..9).find(|n| size(*n) < 1e-9).unwrap_or(9))
}

/// A number with its unit, and as many digits as it needs to differ from what it is held against: 3.6035 V beside a limit
/// of 3.6 V is "3.604 V", and not "3.60 V" again.
pub fn beside(v: f64, limits: &[f64], unit: &str) -> String {
    let same = |n: i32| v != 0. && limits.iter().any(|l| *l != v && (round(v, n) - l).abs() <= 1e-12 * l.abs());
    written(v, unit, if v.is_finite() { (3..9).find(|n| !same(*n)).unwrap_or(9) } else { 3 })
}

/// To this many digits.
fn round(v: f64, n: i32) -> f64 {
    let k = 10f64.powi(n - 1 - v.abs().log10().floor() as i32);
    (v * k).round() / k
}

/// Two limits with one unit: "0.95 to 1.05 kHz". The larger one says the prefix.
pub fn both(a: f64, b: f64, unit: &str) -> String {
    let (one, two) = (exact(a, unit), exact(b, unit));
    let large = if a.abs() > b.abs() { a } else { b };
    let Some((scale, full)) = prefix(large, unit) else {
        // Units that have no prefix: the number alone, and the unit once.
        let bare = one.strip_suffix(unit).map_or(one.as_str(), str::trim_end);
        return format!("{bare} to {two}");
    };
    let plain = |v: f64| { let t = format!("{:.9}", if v == 0. { 0. } else { round(v / scale, 9) }); let t = t.trim_end_matches('0').trim_end_matches('.').to_string(); if t == "-0" { "0".into() } else { t } };
    format!("{} to {} {full}", plain(a), plain(b))
}

/// The least and the most of something that was measured or estimated: "30.5 to 31.2 ns". With three digits, or as many
/// more as tell the two apart, up to five. Two that are the same with five digits are one value: "30.5 ns".
pub fn spread(a: f64, b: f64, unit: &str) -> String {
    let at = |v: f64, n: i32| if v == 0. || !v.is_finite() { v } else { round(v, n) };
    match (3..=5).find(|n| at(a, *n) != at(b, *n)) {
        Some(n) => both(at(a, n), at(b, n), unit),
        None => text(a, unit),
    }
}

/// Whether an engineer writes this unit with a prefix: kHz and mV, but not krpm or mdB. The one list for every app.
pub fn takes_prefix(unit: &str) -> bool {
    !matches!(unit, "%" | "" | "°" | "°C" | "mm" | "g" | "kg" | "min" | "h" | "m/s" | "m/s²" | "m" | "rpm" | "cd/m²" | "lx" | "dB" | "dBc" | "dBc/Hz" | "dBm" | "um" | "nm" | "mrad" | "lp/mm" | "waves" | "ppd" | "K" | "deg" | "e" | "lm/W" | "cd/m2" | "nit/lm") && !has_prefix(unit)
}

/// "ms" and "mW/sr" have one already: a second would make "mms".
fn has_prefix(unit: &str) -> bool {
    let first = unit.split('/').next().unwrap_or(unit);
    ["G", "M", "k", "m", "µ", "μ", "u", "n", "p", "f"].iter().filter_map(|p| first.strip_prefix(p)).any(|base| matches!(base, "s" | "V" | "A" | "W" | "Hz" | "Pa" | "N" | "J" | "F" | "H" | "Ω" | "T" | "C" | "S" | "m" | "g" | "cd" | "lm" | "lx" | "e" | "rad" | "sr" | "B" | "bit"))
}

/// The prefix that goes with a number, as a factor and as it stands before the unit. None for a unit that takes none.
fn prefix(v: f64, unit: &str) -> Option<(f64, String)> {
    if !v.is_finite() || v == 0. || !takes_prefix(unit) {
        return None;
    }
    const P: [(&str, i32); 9] = [("G", 9), ("M", 6), ("k", 3), ("", 0), ("m", -3), ("µ", -6), ("n", -9), ("p", -12), ("f", -15)];
    let v = round(v, 3);
    let (p, k) = P.iter().find(|p| v.abs() >= 10f64.powi(p.1) * 0.999_999).unwrap_or(&P[8]);
    Some((10f64.powi(*k), format!("{p}{unit}")))
}

fn written(v: f64, unit: &str, n: i32) -> String {
    if !v.is_finite() {
        return "not a number".into();
    }
    match unit {
        // With one place, 0.0685 % would stand as 0.1 % beside its limit of 0.06 %.
        "%" if n <= 3 && (1e-6..0.095).contains(&v.abs()) => return format!("{} %", round(v, 2)),
        "%" if n <= 3 => return format!("{v:.1} %"),
        "%" => return format!("{} %", round(v, n)),
        u if !takes_prefix(u) => {
            let digits = (n - (v.abs().max(1e-9).log10().floor() as i32 + 1)).clamp(0, 9) as usize;
            let t = format!("{v:.digits$}");
            let t = if t.contains('.') { t.trim_end_matches('0').trim_end_matches('.') } else { &t };
            let t = if t == "-0" { "0" } else { t };
            // "35°" but "21 °C", NIST SP 811.
            return if unit == "°" { format!("{t}°") } else { format!("{t} {unit}").trim_end().into() };
        }
        _ => {}
    }
    if v == 0. {
        return format!("0 {unit}");
    }
    const P: [(&str, i32); 9] = [("G", 9), ("M", 6), ("k", 3), ("", 0), ("m", -3), ("µ", -6), ("n", -9), ("p", -12), ("f", -15)];
    // Three digits first, so 999.9 becomes 1.00 k and not 1000.
    let v = round(v, n);
    let (p, k) = P.iter().find(|p| v.abs() >= 10f64.powi(p.1) * 0.999_999).unwrap_or(&P[8]);
    let x = v / 10f64.powi(*k);
    let digits = (n - 1 - x.abs().log10().floor() as i32).clamp(0, n - 1) as usize;
    format!("{x:.digits$} {p}{unit}")
}

/// [`read_file`] as text, as [`std::fs::read_to_string`] gives it.
pub fn read_text(path: impl AsRef<std::path::Path>, most: u64) -> std::io::Result<String> {
    String::from_utf8(read_file(path, most)?).map_err(|_| std::io::Error::new(std::io::ErrorKind::InvalidData, "stream did not contain valid UTF-8"))
}

/// The text of a file: UTF-8 with or without a mark at its start, or UTF-16 with its mark, in both byte orders.
pub fn text_of(name: &str, bytes: Vec<u8>) -> Result<String, String> {
    let wide = |of: fn([u8; 2]) -> u16| -> Result<String, String> {
        if bytes.len() % 2 != 0 {
            return Err(format!("{name} is UTF-16 text and ends inside a character, so it may be cut off. Export it again"));
        }
        let units: Vec<u16> = bytes[2..].chunks_exact(2).map(|p| of([p[0], p[1]])).collect();
        String::from_utf16(&units).map_err(|_| format!("{name} starts as UTF-16 text and has characters in it that are not text"))
    };
    if bytes.starts_with(&[0xFF, 0xFE]) {
        return wide(u16::from_le_bytes);
    }
    if bytes.starts_with(&[0xFE, 0xFF]) {
        return wide(u16::from_be_bytes);
    }
    String::from_utf8(bytes).map_err(|_| format!("{name} is not UTF-8 text. UTF-16 text is read only with the mark at its start"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_over_the_limit_is_refused_with_both_numbers() {
        let f = std::env::temp_dir().join(format!("quarter-report-limit-{}", std::process::id()));
        // Sparse: long, and holds nothing.
        std::fs::File::create(&f).unwrap().set_len((2 << 20) + 1).unwrap();
        let why = read_file(&f, 1 << 20).unwrap_err().to_string();
        assert!(why.contains("it is 3 MB") && why.contains("limit of 1 MB"), "{why}");
        std::fs::write(&f, "a,b\n").unwrap();
        assert_eq!(read_file(&f, 4).unwrap(), b"a,b\n");
        assert!(read_file(&f, 3).is_err());
        assert_eq!(sha256_file(&f).unwrap(), sha256(b"a,b\n"));
        std::fs::remove_file(f).unwrap();
    }
}
