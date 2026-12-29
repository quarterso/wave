//! What the commands of the second half share (antenna, pattern, compare, spread, zernike, link): a file or two, limits typed
//! in a line (or kept in a .txt file), and the words and exit codes. 0 all held, 2 bad input, 3 a limit failed, 5 not checked.

use serde_json::json;

use super::{fail, fmt, norm, number_and_unit, Outcome};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum V {
    Pass,
    Fail,
    NotChecked,
}

impl V {
    pub fn word(self) -> &'static str {
        match self {
            V::Pass => "PASS",
            V::Fail => "FAIL",
            V::NotChecked => "Not checked",
        }
    }
}

pub struct Item {
    pub tag: String,
    pub what: String,
    pub v: V,
    pub text: String,
}

impl Item {
    pub fn new(what: &str, v: V, text: String) -> Item {
        Item { tag: v.word().to_string(), what: what.to_string(), v, text }
    }
    pub fn tagged(tag: &str, what: &str, v: V, text: String) -> Item {
        Item { tag: tag.to_string(), what: what.to_string(), v, text }
    }
    pub fn nc(what: &str, text: String) -> Item {
        Item::new(what, V::NotChecked, text)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    Ge,
    Le,
}

impl Op {
    pub fn sign(self) -> &'static str {
        match self {
            Op::Ge => ">=",
            Op::Le => "<=",
        }
    }
    /// Does `v` hold against the limit `lim`? A value equal to its limit holds.
    pub fn holds(self, v: f64, lim: f64) -> bool {
        // 10.5 - 7.5 or 11.2 mm out of metres can miss its limit in the 16th digit: that is rounding and not a fault of the part.
        let hair = if v.is_finite() { 1e-12 * v.abs().max(lim.abs()) } else { 0. };
        match self {
            Op::Ge => v >= lim - hair,
            Op::Le => v <= lim + hair,
        }
    }
    /// Distance to the limit: positive when it holds.
    pub fn margin(self, v: f64, lim: f64) -> f64 {
        match self {
            Op::Ge => v - lim,
            Op::Le => lim - v,
        }
    }
}

pub struct Limit {
    pub name: String,
    pub op: Op,
    pub value: f64,
    pub unit: String,
}

/// "return loss >= 10 dB": the name (lower case, words apart), the sign, the number and what stands after it.
pub fn limit(cell: &str) -> Result<Limit, String> {
    let (at, op) = match (cell.find(">="), cell.find("<=")) {
        (Some(i), None) => (i, Op::Ge),
        (None, Some(i)) => (i, Op::Le),
        (None, None) => return Err(format!("\"{}\" has no >= or <= and so no limit", cell.trim())),
        _ => return Err(format!("\"{}\" has two limit signs", cell.trim())),
    };
    let name = norm(&cell[..at]);
    let (value, unit) = number_and_unit(&cell[at + 2..]).ok_or_else(|| format!("\"{}\": a number is needed after the limit sign", cell.trim()))?;
    Ok(Limit { name, op, value, unit })
}

pub fn cells(line: &str) -> Vec<&str> {
    line.split(',').map(str::trim).filter(|c| !c.is_empty()).collect()
}

/// UTF-8, or UTF-16 with its mark, as `wave check` reads: PowerShell writes what a script prints into a file in UTF-16.
pub fn read_text(path: &str) -> Result<String, String> {
    text(path, bytes(path)?)
}

/// The same, with the SHA-256 of the file as it is on the disk. The text of a UTF-16 file has other bytes, and so another sum.
pub fn read_text_and_sum(path: &str) -> Result<(String, String), String> {
    let b = bytes(path)?;
    let sum = quarter_report::sha256(&b);
    Ok((text(path, b)?, sum))
}

fn bytes(path: &str) -> Result<Vec<u8>, String> {
    crate::opened::note(std::path::Path::new(path));
    quarter_report::read_file(path, crate::LARGEST_FILE).map_err(|e| format!("{path}: {e}"))
}

fn text(path: &str, b: Vec<u8>) -> Result<String, String> {
    crate::text_of(path, b).map_err(|e| if e.contains("is not UTF-8 text") { format!("{e}. Save the file again as UTF-8: in Excel as CSV UTF-8, in Notepad with the encoding UTF-8") } else { e })
}

pub struct Cli {
    pub files: Vec<String>,
    pub lines: Vec<String>,
    pub json: bool,
}

/// Whether this reads as the name of a file: "INDEX.csv", and not "wavelength 587.6 nm". `new` stands for a file in some commands.
fn names_a_file(s: &str) -> bool {
    s == "new" || s.rsplit_once('.').is_some_and(|(name, end)| !name.is_empty() && (1..=5).contains(&end.len()) && end.chars().all(|c| c.is_ascii_alphanumeric()) && end.contains(|c: char| c.is_ascii_alphabetic()))
}

/// The files and the cells in one argument, such as "INDEX.csv, wavelength 587.6 nm": what is wrong, and the line as it should be.
/// None when each file has its own argument.
fn one_argument(verb: &str, words: &[&str], nfiles: usize) -> Option<String> {
    let wrong = words.iter().take(nfiles).find(|w| w.trim_end_matches(',').contains(',') && !std::path::Path::new(w).exists())?;
    let quoted = |w: &str| if w.contains(' ') { format!("\"{w}\"") } else { w.to_string() };
    let pieces: Vec<&str> = words.iter().flat_map(|w| cells(w)).collect();
    if pieces.len() < nfiles || !pieces[..nfiles].iter().all(|p| names_a_file(p)) {
        // "a,b.csv" is a name with a comma of a file that is not there, and is said to be missing.
        return (!names_a_file(wrong)).then(|| format!("\"{wrong}\" is not a file name. {verb} takes {nfiles} file name(s) first, each on its own, and then the cells in quotes; see: wave {verb} --help"));
    }
    let (files, rest) = pieces.split_at(nfiles);
    let files = files.iter().map(|f| quoted(f)).collect::<Vec<_>>().join(" ");
    let rest = if rest.is_empty() { String::new() } else { format!(" \"{}\"", rest.join(", ")) };
    Some(format!("\"{wrong}\" holds a file name and more in one pair of quotes. Write each file name on its own, and the cells in quotes: wave {verb} {files}{rest}"))
}

/// `nfiles` file names first, then the limits: typed in the line (all the words are one line), or one .txt file with a line each.
pub fn parse(verb: &str, args: &[String], nfiles: usize) -> Result<Cli, String> {
    let mut json = false;
    let mut words: Vec<&str> = vec![];
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            x if x.starts_with("--") => return Err(format!("unknown option {x}; {verb} takes --json only")),
            x => words.push(x),
        }
    }
    if let Some(e) = one_argument(verb, &words, nfiles) {
        return Err(e);
    }
    if words.len() < nfiles {
        return Err(format!("{verb} needs {nfiles} file name(s) and then its limits; see: wave {verb} --help"));
    }
    let files: Vec<String> = words[..nfiles].iter().map(|w| w.trim_end_matches(',').to_string()).collect();
    let rest = &words[nfiles..];
    let lines: Vec<String> = if rest.len() == 1 && rest[0].to_lowercase().ends_with(".txt") {
        let t = read_text(rest[0])?;
        if !t.ends_with('\n') {
            return Err(format!("{}: the last line has no line end, so a limit on it may be cut (0.35 kept as 0.3). Add a line end if the file is whole", rest[0]));
        }
        t.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !super::is_comment(l)).map(String::from).collect()
    } else if rest.is_empty() {
        vec![]
    } else {
        vec![rest.join(" ").trim_start_matches(',').trim().to_string()]
    };
    Ok(Cli { files, lines, json })
}

/// The reason when one file stands twice among files that are held against each other. A file always agrees with itself, so a PASS from
/// it would say nothing. Two files with the same content are two files.
pub fn one_file_twice(files: &[String]) -> Option<String> {
    for (i, a) in files.iter().enumerate() {
        for b in &files[i + 1..] {
            let same = a == b || matches!((std::fs::canonicalize(a), std::fs::canonicalize(b)), (Ok(x), Ok(y)) if x == y);
            if same {
                return Some(format!("{a} and {b} are one file: a file always agrees with itself, so nothing would be compared. Name the other file"));
            }
        }
    }
    None
}

pub fn finish(head: &str, notes: &[String], items: &[Item], json_out: bool) -> Outcome {
    let code: u8 = if items.iter().any(|i| i.v == V::Fail) {
        3
    } else if items.is_empty() || items.iter().any(|i| i.v == V::NotChecked) {
        5
    } else {
        0
    };
    let mut out = String::new();
    if json_out {
        let it: Vec<_> = items.iter().map(|i| json!({ "result": i.tag, "what": i.what, "text": i.text })).collect();
        out = format!("{}\n", json!({ "head": head, "items": it, "notes": notes, "exit_code": code }));
    } else {
        out.push_str(head);
        out.push('\n');
        for i in items {
            out.push_str(&format!("{} {}: {}\n", i.tag, i.what, i.text));
        }
        for n in notes {
            out.push_str(&format!("Note: {n}\n"));
        }
    }
    Outcome { stdout: out, stderr: String::new(), code }
}

/// The last row of a file without a line end was left out: what it said is not known, so the file as a whole is no PASS.
pub fn lost(rows: &str) -> Item {
    Item::nc("whole file", format!("the last line has no line end, so the file may be cut: its last row was not used, and there may be more {rows}. Add a line end if the file is whole"))
}

pub fn bad(msg: &str) -> Outcome {
    fail(msg)
}

/// Hertz in a unit word: Hz, kHz, MHz, GHz.
pub fn hz(u: &str) -> Option<f64> {
    match u.trim().to_lowercase().as_str() {
        "hz" => Some(1.),
        "khz" => Some(1e3),
        "mhz" => Some(1e6),
        "ghz" => Some(1e9),
        _ => None,
    }
}

pub fn show_hz(f: f64) -> String {
    if f >= 1e9 {
        format!("{} GHz", fmt(f / 1e9))
    } else if f >= 1e6 {
        format!("{} MHz", fmt(f / 1e6))
    } else if f >= 1e3 {
        format!("{} kHz", fmt(f / 1e3))
    } else {
        format!("{} Hz", fmt(f))
    }
}

pub fn d2(v: f64) -> String {
    // A margin of -0.000000000000001 is no "-0.00".
    let v = if v.abs() < 0.005 { 0. } else { v };
    format!("{v:.2}")
}

pub fn d3(v: f64) -> String {
    let v = if v.abs() < 0.0005 { 0. } else { v };
    format!("{v:.3}")
}

/// The last name of a path.
pub fn base(p: &str) -> String {
    p.rsplit(['/', '\\']).next().unwrap_or(p).to_string()
}

/// A margin for a sentence: noise under a part in 10^12 of `scale` is 0; a small real margin is not written as 0 (it keeps its sign, in the exponent form);
/// else the usual number with at most 6 decimals.
pub fn mfmt(v: f64, scale: f64) -> String {
    if v.abs() <= 1e-12 * scale.abs().max(1e-300) {
        "0".into()
    } else if v.abs() < 5e-7 {
        format!("{v:.2e}")
    } else {
        fmt(v)
    }
}

/// What a number has to lie in: "cct 3800 .. 4200 K", "ra >= 80", "rms <= 50 nm". A side without a limit is infinite.
pub struct Span {
    pub name: String,
    pub lo: f64,
    pub hi: f64,
    pub unit: String,
}

pub fn span(cell: &str) -> Result<Span, String> {
    let Some((left, right)) = cell.split_once("..") else {
        let l = limit(cell)?;
        let (lo, hi) = if l.op == Op::Ge { (l.value, f64::INFINITY) } else { (f64::NEG_INFINITY, l.value) };
        return Ok(Span { name: l.name, lo, hi, unit: l.unit });
    };
    let hint = || format!("\"{}\": write a range as name 10 .. 20 unit", cell.trim());
    let (hi, unit) = number_and_unit(right).ok_or_else(hint)?;
    let mut w: Vec<&str> = left.split_whitespace().collect();
    // "10 nm .. 20 nm" and "10 .. 20 nm" are the same; two units are not.
    if w.len() > 1 && w[w.len() - 1] == unit {
        w.pop();
    }
    let lo = w.pop().and_then(|x| x.parse::<f64>().ok()).filter(|v| v.is_finite()).ok_or_else(hint)?;
    if w.is_empty() || !(hi > lo) || cell.contains(">=") || cell.contains("<=") {
        return Err(hint());
    }
    Ok(Span { name: norm(&w.join(" ")), lo, hi, unit })
}

impl Span {
    /// The limits as text, with their unit.
    pub fn show(&self) -> String {
        let u = if self.unit.is_empty() { String::new() } else { format!(" {}", self.unit) };
        match (self.lo.is_finite(), self.hi.is_finite()) {
            (true, true) => format!("{} .. {}{u}", fmt(self.lo), fmt(self.hi)),
            (true, false) => format!(">= {}{u}", fmt(self.lo)),
            _ => format!("<= {}{u}", fmt(self.hi)),
        }
    }
    /// A number that is known to lie from `a` to `b`: it holds when all of that is inside, and fails when all of it is outside.
    pub fn verdict(&self, a: f64, b: f64) -> V {
        if !(a <= b) {
            V::NotChecked
        } else if Op::Ge.holds(a, self.lo) && Op::Le.holds(b, self.hi) {
            V::Pass
        } else if !Op::Ge.holds(b, self.lo) || !Op::Le.holds(a, self.hi) {
            V::Fail
        } else {
            V::NotChecked
        }
    }
}

/// Takes `--to name.csv` out of the words.
pub fn take_to(args: &[String], ending: &str) -> Result<(Option<String>, Vec<String>), String> {
    let (mut to, mut words, mut i) = (None, vec![], 0);
    while i < args.len() {
        if args[i] == "--to" {
            i += 1;
            match args.get(i) {
                Some(p) if to.is_none() && p.to_lowercase().ends_with(ending) => to = Some(p.clone()),
                _ => return Err(format!("--to takes one new file name ending in {ending}")),
            }
        } else {
            words.push(args[i].clone());
        }
        i += 1;
    }
    Ok((to, words))
}

/// Writes a new file. One that is there is never written over.
pub fn write_new(path: &str, text: &str) -> Result<(), String> {
    write_bytes(path, text.as_bytes())
}

pub fn write_bytes(path: &str, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(path).and_then(|mut f| f.write_all(bytes)).map_err(|e| format!("{path} could not be written: {e}"))
}

pub fn wants_help(args: &[String]) -> bool {
    args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h")
}

/// The answer of a command whose work may be refused.
pub fn answered(help: &str, args: &[String], work: fn(&[String]) -> Result<Outcome, String>) -> Outcome {
    if wants_help(args) {
        return Outcome { stdout: help.into(), ..Outcome::default() };
    }
    work(args).unwrap_or_else(|e| bad(&e))
}

/// A part of the rim that a map leaves out, in words. On the circle of radius `reach`, in mm, this is the place that is farthest from its nearest point. It
/// counts when that way is over 1.75 mean steps between the points and over 0.14 of the radius: a whole grid leaves about one step.
/// Even diameters leave more, the same between any two lines. That is no reason to let them through: a square map that stops short of the rim on all four sides
/// looks even in the same way.
pub fn bare_rim(points: &[(f64, f64)], reach: f64) -> Option<String> {
    let step = reach * (std::f64::consts::PI / points.len() as f64).sqrt();
    let mut worst = (0_f64, 0_f64, 0_f64);
    for k in 0..360 {
        let (sin, cos) = f64::from(k).to_radians().sin_cos();
        let (x, y) = (reach * cos, reach * sin);
        let way = points.iter().map(|p| (p.0 - x) * (p.0 - x) + (p.1 - y) * (p.1 - y)).fold(f64::INFINITY, f64::min).sqrt();
        if way > worst.0 {
            worst = (way, x, y);
        }
    }
    let (way, x, y) = worst;
    (way > 1.75 * step && way > 0.14 * reach).then(|| format!("the rim at x {} mm, y {} mm is {} mm away from the nearest point, so a part of the rim is not known", d3(x), d3(y), d3(way)))
}

/// How well points cover the circle of radius `reach`: the squares of a fifth of it that lie inside and hold no point, and all of them.
pub fn holes(points: &[(f64, f64)], reach: f64) -> (usize, usize) {
    let side = reach / 5.;
    let mut held = [[false; 10]; 10];
    for (x, y) in points {
        let (i, j) = ((x / side).floor() + 5., (y / side).floor() + 5.);
        // A point on the outer side of the last square belongs to it.
        let at = |v: f64| if v == 10. { 9. } else { v };
        let (i, j) = (at(i), at(j));
        if (0. ..10.).contains(&i) && (0. ..10.).contains(&j) {
            held[i as usize][j as usize] = true;
        }
    }
    let (mut empty, mut all) = (0, 0);
    for (i, row) in held.iter().enumerate() {
        for (j, h) in row.iter().enumerate() {
            let far = |k: usize| if k < 5 { 5 - k } else { k - 4 };
            if far(i).pow(2) + far(j).pow(2) <= 25 {
                all += 1;
                empty += usize::from(!h);
            }
        }
    }
    (empty, all)
}
