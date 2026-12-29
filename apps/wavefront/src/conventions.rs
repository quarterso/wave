//! `wave conventions FILE.csv FILE.csv ...` (row 148): do the files mean the same by a quantity? The kind of unit, how a field
//! point is written, the kind of spatial frequency and the wavelengths, across measured files and spec files.
//!
//! Two kinds in one quantity are a FAIL. A unit, a point or a wavelength that one file gives and another leaves out is Not
//! checked. No number is compared and nothing is converted.

use std::collections::{BTreeMap, BTreeSet};

use super::cmd::*;
use super::bright::{Pt, Scope};
use super::own::Own;
use super::{fmt, may_be_cut, names, norm, parse_measured, parse_spec, unit, Dim, Kind, Outcome, Val};

pub const HELP: &str = "\
wave conventions: do two or more files write units, field points and wavelengths the same way

usage:
  wave conventions FILE.csv FILE.csv [FILE.csv ...] [--json]

A file is a measured file (a heading with quantity and value) or a spec. For each quantity that two files have:
  unit         length, angle, percent or ratio, luminance, ... (mm and um are one kind; lp/mm and cycles/degree are two)
  field point  a plain number (normalized), an angle, a length or a label such as P1
  frequency    lp/mm or cycles/degree
  wavelength   the wavelength column of measured files
Two kinds are a FAIL. A unit, point or wavelength that is in one file and missing in a second one is Not checked, and so is a
plain field number above 1, which may be degrees or mm without its unit, a unit that no file gives, and a quantity whose name
has one or two wrong letters (distorsion). A spec line for a lens quantity, colour, Strehl
ratio or pixels per degree is Not checked here. Values are not compared; wave check does that.

exit codes: 0 the files agree, 2 a file or line that cannot be read, 3 they differ, 5 it cannot be told
";

#[derive(Default)]
struct Seen {
    units: BTreeSet<String>,
    fields: BTreeSet<String>,
    freqs: BTreeSet<String>,
    waves: BTreeSet<String>,
    /// A spec line whose unit, field point and wavelength are not read here.
    unread: bool,
}

/// quantity, then the number of the file.
type Facts = BTreeMap<String, BTreeMap<usize, Seen>>;

fn word(d: Dim) -> &'static str {
    match d {
        Dim::Length => "length",
        Dim::Angle => "angle",
        Dim::FreqMm => "lp/mm",
        Dim::FreqDeg => "cycles/degree",
        Dim::Percent => "percent or ratio",
        Dim::Luminance => "luminance",
        Dim::Illuminance => "illuminance",
        Dim::PixDeg => "pixels per degree",
        Dim::Intensity => "intensity",
        Dim::Flux => "flux",
    }
}

/// The kind of a unit as it is typed. A unit that is not known stands for itself.
fn unit_kind(u: &str) -> String {
    let t = u.trim().to_lowercase();
    if t.is_empty() {
        "no unit".into()
    } else if let Some((d, _)) = unit(&t) {
        word(d).into()
    } else if super::waves::nm(&format!("1 {t}")).is_some() {
        "length".into()
    } else {
        t
    }
}

fn point_kind(v: &Val) -> String {
    if v.raw.is_empty() {
        "plain number".into()
    } else {
        v.kind().map_or_else(|| format!("unit {}", v.raw), |d| word(d).into())
    }
}

/// Spellings and units of one kind that `wave check` treats as one.
fn one_kind(name: &str, kind: String) -> String {
    match kind.as_str() {
        "kg" => "g".into(),
        "waves" if name == "retardance" => word(Dim::Angle).into(),
        ":1" if name == "contrast ratio" => "no unit".into(),
        "nits/lm" | "cd/m2/lm" | "cd/m^2/lm" | "cd/m²/lm" => "nit/lm".into(),
        _ => kind,
    }
}

/// The kind of a spec line's place. A place that is the whole field says nothing of how a point is written.
fn scope_kind(s: &Scope) -> Option<String> {
    match s {
        Scope::Point(Pt::Label(_), _) => Some("label".into()),
        Scope::Point(Pt::Num(None, _), _) => Some("plain number".into()),
        Scope::Point(Pt::Num(Some(d), _), _) => Some(word(*d).into()),
        Scope::Total => Some("no point".into()),
        _ => None,
    }
}

/// A surface is often named by its number, so a number above 1 there is no field.
fn of_a_surface(name: &str) -> bool {
    matches!(name, "diattenuation" | "retardance") || name.starts_with("seidel ")
}

/// The quantities that have a unit in every file that `wave check` reads. A number of one of them without a unit is two sizes at once:
/// a distortion of -0.012 is -1.2 % or -0.012 %.
fn needs_a_unit(name: &str) -> bool {
    ["distortion", "lateral color", "luminance", "illuminance", "eyebox ", "eye relief", "field of view", "half field of view", "wavefront error", "spot ", "encircled energy", "retardance", "focal length", "total track", "outer diameter", "field curvature", "chief ray height", "luminous "].iter().any(|n| name.starts_with(n))
}

/// Reads one file into the facts. Returns the notes of what may be wrong with the file itself.
fn read(n: usize, path: &str, text: &str, facts: &mut Facts, big: &mut Vec<(String, String)>, close: &mut Vec<(String, String)>) -> Result<Vec<String>, String> {
    let first = text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !super::blank_row(l) && !super::is_comment(l)).unwrap_or("");
    let head: Vec<String> = first.split(',').map(norm).collect();
    let mut wrong = vec![];
    if head.iter().any(|c| c == "quantity") && head.iter().any(|c| c == "value") {
        let rows = parse_measured(text).map_err(|e| format!("{path}: {e}"))?;
        // A misspelled name leaves its rows out of the quantity that was meant, so neither of the two is a PASS.
        for (name, meant, told) in names::close(&rows, &base(path)) {
            close.extend(meant.into_iter().chain([name]).map(|q| (q, told.clone())));
        }
        for r in rows {
            if r.cut {
                wrong.push(format!("line {} has no line end and may be cut", r.line));
            }
            let seen = facts.entry(r.name.clone()).or_default().entry(n).or_default();
            // MTF and diattenuation are ratios: no unit and % are one convention.
            let mut kind = unit_kind(&r.unit);
            if kind == "no unit" && matches!(r.name.as_str(), "mtf" | "diattenuation") {
                kind = word(Dim::Percent).into();
            }
            // "waves at 550 nm" is a length, and it names its wavelength.
            let typed = r.unit.trim().to_lowercase();
            let in_waves = typed.strip_prefix("waves at ").or_else(|| typed.strip_prefix("wave at ")).filter(|_| r.name.starts_with("wavefront error")).and_then(super::waves::nm);
            if in_waves.is_some() {
                kind = word(Dim::Length).into();
            }
            seen.units.insert(one_kind(&r.name, kind));
            seen.fields.insert(match (&r.label, &r.field) {
                (Some(_), _) => "label".to_string(),
                (None, Some(f)) => point_kind(f),
                (None, None) => "no point".to_string(),
            });
            if let Some(f) = &r.freq {
                seen.freqs.insert(f.kind().map_or_else(|| "no unit".into(), |d| word(d).to_string()));
            }
            let w = r.col("wavelength").trim();
            if let Some(x) = in_waves {
                seen.waves.insert(format!("{} nm", fmt(x)));
            }
            if !w.is_empty() {
                seen.waves.insert(super::waves::nm(w).map_or_else(|| w.to_string(), |x| format!("{} nm", fmt(x))));
            } else if in_waves.is_none() {
                seen.waves.insert("none".into());
            }
            if let Some(f) = r.field.as_ref().filter(|f| f.raw.is_empty() && f.v.abs() > 1. && !of_a_surface(&r.name)) {
                big.push((r.name.clone(), format!("{} line {}: field {}", base(path), r.line, fmt(f.v))));
            }
        }
    } else {
        let (reqs, _) = parse_spec(text).map_err(|e| format!("{path}: {e}"))?;
        if may_be_cut(text) {
            wrong.push("the last line has no line end and may be cut".into());
        }
        for q in &reqs {
            let seen = facts.entry(q.name.clone()).or_default().entry(n).or_default();
            // A uniformity is a percent of readings that are not.
            if let Some(d) = q.dim.filter(|_| q.kind != Kind::Uniform) {
                seen.units.insert(word(d).into());
            }
            if let Some(f) = q.field.as_ref().or(q.span.as_ref().map(|s| &s.1)) {
                seen.fields.insert(point_kind(f));
            }
            if let Some(k) = q.bright.as_ref().and_then(|b| scope_kind(&b.scope)) {
                seen.fields.insert(k);
            }
            match &q.own {
                None => {}
                Some(Own::Meter(m)) => {
                    let kind = if m.unit.is_empty() { "no unit".to_string() } else { unit_kind(m.unit) };
                    seen.units.insert(one_kind(&q.name, kind));
                    seen.fields.extend(scope_kind(&m.scope));
                    if let Some(x) = m.at {
                        seen.waves.insert(format!("{} nm", fmt(x)));
                    }
                }
                Some(Own::Wave(w)) => {
                    // A limit in waves or in nm is a length either way.
                    seen.units.insert(word(Dim::Length).into());
                    seen.fields.extend(w.scope.as_ref().and_then(scope_kind));
                    if let Some(x) = w.at() {
                        seen.waves.insert(format!("{} nm", fmt(x)));
                    }
                }
                Some(_) => seen.unread = true,
            }
            if let Some(d) = q.freq.as_ref().and_then(Val::kind) {
                seen.freqs.insert(word(d).into());
            }
        }
    }
    Ok(wrong)
}

fn units_of(s: &Seen) -> &BTreeSet<String> {
    &s.units
}
fn fields_of(s: &Seen) -> &BTreeSet<String> {
    &s.fields
}
fn freqs_of(s: &Seen) -> &BTreeSet<String> {
    &s.freqs
}
fn waves_of(s: &Seen) -> &BTreeSet<String> {
    &s.waves
}

fn listed(by: &BTreeMap<usize, Seen>, names: &[String], of: fn(&Seen) -> &BTreeSet<String>) -> String {
    by.iter().filter(|(_, s)| !of(s).is_empty()).map(|(n, s)| format!("{} has {}", names[*n], of(s).iter().cloned().collect::<Vec<_>>().join(" and "))).collect::<Vec<_>>().join("; ")
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (mut json, mut files) = (false, vec![]);
    for a in args {
        match a.as_str() {
            "--json" => json = true,
            x if x.starts_with("--") => return bad(&format!("unknown option {x}; conventions takes --json only")),
            x => files.push(x.to_string()),
        }
    }
    if files.len() < 2 {
        return bad("conventions needs two files or more");
    }
    if let Some(e) = one_file_twice(&files) {
        return bad(&e);
    }
    // Two files of one name in different folders keep their paths.
    let mut names: Vec<String> = files.iter().map(|f| base(f)).collect();
    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
        names = files.clone();
    }
    let (mut facts, mut big, mut close, mut items) = (Facts::new(), vec![], vec![], vec![]);
    for (n, path) in files.iter().enumerate() {
        let text = match read_text(path) {
            Ok(t) => t,
            Err(e) => return bad(&e),
        };
        match read(n, path, &text, &mut facts, &mut big, &mut close) {
            Ok(wrong) => items.extend(wrong.into_iter().map(|w| Item::nc(&names[n], w))),
            Err(e) => return bad(&e),
        }
    }
    let mut shared = 0;
    let mut alone = vec![];
    for (q, by) in &facts {
        if by.len() < 2 {
            alone.push(q.clone());
        } else {
            shared += 1;
        }
        let all = |of: fn(&Seen) -> &BTreeSet<String>| by.values().flat_map(|s| of(s).iter().cloned()).collect::<BTreeSet<String>>();
        let (mut fail, mut open) = (vec![], vec![]);
        let mut same = vec![];
        for (what, of, none) in [("unit", units_of as fn(&Seen) -> &BTreeSet<String>, "no unit"), ("field point", fields_of, "no point"), ("frequency", freqs_of, "no unit")] {
            let mut kinds = all(of);
            let missing = kinds.remove(none);
            if kinds.len() > 1 {
                fail.push(format!("{what} differs: {}", listed(by, &names, of)));
            } else if missing && !kinds.is_empty() {
                open.push(format!("{what} is given in one place and missing elsewhere: {}", listed(by, &names, of)));
            } else if missing && by.len() > 1 && (what == "frequency" || (what == "unit" && needs_a_unit(q))) {
                open.push(format!("{what} is missing in every file, so nothing says that the numbers mean the same"));
            } else if let Some(k) = kinds.first() {
                same.push(format!("{what} {k}"));
            }
        }
        let waves: Vec<&BTreeSet<String>> = by.values().map(|s| &s.waves).filter(|w| !w.is_empty()).collect();
        if let Some(first) = waves.first() {
            if waves.iter().any(|w| w != first) {
                let says = listed(by, &names, waves_of);
                if waves.iter().any(|w| w.contains("none")) {
                    open.push(format!("wavelength is given in one place and missing elsewhere: {says}"));
                } else if first.iter().any(|x| waves.iter().all(|w| w.contains(x))) {
                    open.push(format!("wavelengths are not the same in every file: {says}"));
                } else {
                    fail.push(format!("wavelength differs: {says}"));
                }
            } else if !first.contains("none") {
                same.push(format!("wavelength {}", first.iter().cloned().collect::<Vec<_>>().join(", ")));
            }
        }
        if by.values().any(|s| s.unread) {
            open.push("the unit, field point and wavelength of this spec line are not compared here; run wave check".to_string());
        }
        open.extend(close.iter().filter(|c| c.0 == *q).map(|c| c.1.clone()));
        let numbers: Vec<&str> = big.iter().filter(|b| b.0 == *q).map(|b| b.1.as_str()).take(3).collect();
        if !numbers.is_empty() {
            open.push(format!("a plain field number above 1 may be degrees or mm without its unit ({})", numbers.join(", ")));
        }
        if !fail.is_empty() {
            fail.extend(open);
            items.push(Item::new(q, V::Fail, fail.join(". ")));
        } else if !open.is_empty() {
            items.push(Item::nc(q, open.join(". ")));
        } else if by.len() > 1 {
            items.push(Item::new(q, V::Pass, format!("the same in {} files{}{}", by.len(), if same.is_empty() { "" } else { ": " }, same.join(", "))));
        }
    }
    if shared == 0 {
        items.push(Item::nc("files", "no quantity is in two files, so nothing was compared".into()));
    }
    let notes = if alone.is_empty() { vec![] } else { vec![format!("In one file only, so not compared: {}.", alone.join(", "))] };
    finish(&format!("{shared} quantities are in two or more of the {} files.", files.len()), &notes, &items, json)
}
