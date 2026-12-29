//! `wave iso DRAWING.txt [INSPECTION.csv]` (rows 129 to 135): the indications of an optical drawing as ISO 10110 writes them, read and held
//! against what the inspection found; without an inspection file, whether the drawing has every indication.
//!
//! THE STANDARD ITSELF WAS NOT OPENED (it is sold). The notation, the classes of part 4 and the table of part 11 are from the lecture
//! "Section 5, ISO 10110 Drawings" of the University of Arizona, College of Optical Sciences (opened 2026-12-24), which shows them as pictures
//! of the standard. Where that leaves a rule open, the answer is Not checked with the reason, never PASS:
//!   - bubbles and surface imperfections that sit close together need a line in the inspection that says so or not;
//!   - an area that is over only because of tiny imperfections (a side of 0.16 A or less) is left to a person;
//!   - an edge chip is an area for the lecture and a distance from the edge for others, so both have to be inside;
//!   - more long scratches than allowed, all narrower than allowed, are left to a person;
//!   - polishing grades P1 to P4 count micro-defects only in editions before 2019 (Edmund Optics, "Understanding surface roughness").
//!   - a bare number in 3/ was fringe spacings in the older editions; since 2015 nm is the standard unit and fringe spacings need their wavelength
//!     (abstract of ISO 10110-5). A bare number without a wavelength can FAIL, but it never gives a PASS;
//!   - an angle to a named datum needs an inspection line that names the same datum;
//!   - a dimension without a tolerance has nothing to hold it against: the general table of part 11 is not applied.
//! One fringe spacing is half the wavelength; 546.07 nm is taken when the indication has none.

use std::cell::RefCell;
use std::collections::BTreeSet;

use super::cmd::*;
use super::rays::{degrees, mm};
use super::{fmt, norm, number_and_unit, tab, Outcome};

pub const HELP: &str = "\
wave iso: the ISO 10110 indications of an optical drawing against the inspection, or whether any is missing

usage:
  wave iso DRAWING.txt [, largest dimension 25 mm]     is every indication there? (row 129)
  wave iso DRAWING.txt INSPECTION.csv [--json]         does the part hold what the drawing asks?

DRAWING.txt has one indication on each line: the item, a comma, the indication as the drawing has it (3/3(1/0,5) or 3/3(1/0.5)):
  material, glass N-BK7        surface 1, radius 50 mm          surface 1, 4/3'               part, diameter 25 mm
  material, 0/10               surface 1, 3/3(1/0.5)            surface 1, 5/3x0.16;L1x0.008;E0.1   part, thickness 4 mm
  material, 1/3x0.1            surface 1, 6/25 J/cm2; 1064 nm; 20 ns                          part, chamfer 0.3 mm
  material, 2/1;2              surface 1, texture P Rq 1 nm     surface 1, effective diameter 22 mm
  surface 1, coating R max < 0.5 % 400 .. 700 nm at 0 deg pol avg     (also R average, T min, T average)
  3/3(1/0.5) without a unit or a wavelength never gives a PASS: write 3/3(1/0.5); l = 546.07 nm, or nm behind each number.
  A dimension with its tolerance: diameter 25 mm +0/-0.1 mm, thickness 4 mm +/- 0.1 mm, radius 50 mm +/- 0.2 %, chamfer 0.2 .. 0.4 mm. A plane
  is radius inf (or flat). The datum axis: part, datum A surface 2 (or: part, datum A edge cylinder), and then surface 1, 4/3' A.
  For the drawing alone each dimension needs its tolerance (a radius has one when 3/ limits the sagitta), 4/ needs a datum that is on the
  drawing, and 3/ needs nm or a wavelength. A dimension without a value and unit is not read.
  A dash for a value means that nothing is asked: 3/-(1), 2/-;2, coating none.

INSPECTION.csv has the heading item,what,value,unit. A count of none is written as the value none.
  0/    stress birefringence (nm/cm)
  1/    bubble (mm, the side of a square of its area; or mm2), a line for each; bubble concentration none | found
  2/    index deviation (the largest from the mean, no unit), striae (%)
  3/    sagitta, irregularity, symmetric irregularity, rmst, rmsi, rmsa (nm, um, or fringes at 632.8 nm). For (all diameter 20) the
        name ends in: all 20 mm
  4/    tilt (arcmin, arcsec, deg): the angle between the surface and the datum axis, which is the wedge of a lens whose other surface
        is the datum; decenter (mm). When the drawing names a datum: tilt to datum A, decenter to datum A
  5/    imperfection and coating imperfection (as bubble), imperfection concentration, long scratch (its width in mm), edge chip size
        (as bubble) and edge chip extent (mm from the edge)
  6/    damage threshold, damage wavelength (nm), damage duration (ns, s)
  sizes thickness, diameter, chamfer, radius, effective diameter (mm, um, cm, m): part,thickness,4.02,mm. More lines for one size
        are more places, and all of them have to be inside its tolerance. The sign of a radius is not compared
  texture   rq (nm, um; with a band: rq 0.002 .. 1 mm), micro-defects (count on 10 mm, for texture P3 micro-defects)
  coating   curve: the value is the name of a file for wave coating, beside the inspection file or with its folder
What is asked and not measured is Not checked. What is measured and not asked for is listed. A size without a tolerance on the drawing is
listed as not held when nobody measured it, and Not checked when somebody did (a radius is listed when 3/ limits its sagitta).
The standard itself was not opened; the source is a lecture of the University of Arizona. A person has to accept the part.

exit codes: 0 all held, 2 a file or line that cannot be read, 3 a limit failed or an indication that the maker needs is missing, 5 not checked
";

struct Ind {
    line: usize,
    item: String,
    /// As typed.
    raw: String,
    /// Lower case, one space between words, points for decimal commas.
    text: String,
}

struct Found {
    item: String,
    what: String,
    /// None: the word none (or found, in `word`).
    value: Option<f64>,
    word: String,
    unit: String,
    line: usize,
}

struct Inspection {
    rows: Vec<Found>,
    used: RefCell<BTreeSet<usize>>,
    /// The folder of the file, with its last slash.
    folder: String,
}

impl Inspection {
    fn get(&self, item: &str, what: &str) -> Vec<&Found> {
        let v: Vec<&Found> = self.rows.iter().filter(|r| r.item == item && r.what == what).collect();
        self.used.borrow_mut().extend(v.iter().map(|r| r.line));
        v
    }
}

/// 0,5 is 0.5: a comma between two digits is a decimal comma. Dashes of any length are one.
fn plain(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(char::is_ascii_digit);
    let mut out = String::new();
    for (i, x) in c.iter().enumerate() {
        out.push(match x {
            ',' if i > 0 && digit(i - 1) && digit(i + 1) => '.',
            '\u{2013}' | '\u{2014}' | '\u{2212}' => '-',
            '\u{d7}' => 'x',
            '\u{2032}' | '\u{2019}' => '\'',
            '\u{2033}' | '\u{201d}' => '"',
            '\u{3bb}' => 'l',
            x => *x,
        });
    }
    out.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn drawing(path: &str) -> Result<(Vec<Ind>, bool), String> {
    let text = read_text(path)?;
    let mut out: Vec<Ind> = vec![];
    for (n, l) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let l = l.trim();
        if super::is_comment(l) || super::cleared(&text, n + 1, l) {
            continue;
        }
        let Some((item, raw)) = l.split_once(',') else { return Err(format!("{path}: line {}: write the item, a comma and the indication, such as surface 1, 3/3(1)", n + 1)) };
        // Commas at the end are Excel's padding.
        let (item, raw) = (norm(item), raw.trim_end_matches(|c: char| c == ',' || c.is_whitespace()).trim_start().to_string());
        if !(item == "material" || item == "part" || item.starts_with("surface ")) {
            return Err(format!("{path}: line {}: the item is material, part or surface and its name", n + 1));
        }
        let text = plain(&raw);
        let head = kind(&text);
        if head != "coating" && head != "texture" && out.iter().any(|i| i.item == item && kind(&i.text) == head) {
            return Err(format!("{path}: line {}: {item} has {head} twice", n + 1));
        }
        out.push(Ind { line: n + 1, item, raw, text });
    }
    if out.is_empty() {
        return Err(format!("{path}: no indications"));
    }
    Ok((out, !text.ends_with('\n')))
}

/// "3/" for a code, else the first word ("effective diameter" is one).
fn kind(text: &str) -> String {
    if text.as_bytes().get(1) == Some(&b'/') {
        return text[..2].to_string();
    }
    if text.starts_with("effective diameter") {
        return "effective diameter".into();
    }
    // Each datum is an indication of its own.
    if text.starts_with("datum ") {
        return text.split(' ').take(2).collect::<Vec<_>>().join(" ");
    }
    text.split(' ').next().unwrap_or("").to_string()
}

const SIZES: [&str; 5] = ["effective diameter", "diameter", "thickness", "radius", "chamfer"];

/// A dimension in mm (None: a plane), and the lowest and highest that are allowed when the drawing says so.
struct Size {
    value: Option<f64>,
    limits: Option<(f64, f64)>,
}

/// "25 mm +0/-0.1 mm", "4 mm +/- 0.1 mm", "50 mm +/- 0.2 %", "0.2 .. 0.4 mm", "inf".
fn dimension(i: &Ind, k: &str) -> Result<Size, String> {
    let wrong = |why: &str| format!("drawing line {}: \"{}\": {why}; write it as {k} 25 mm +/- 0.1 mm, +0/-0.1 mm or 24.9 .. 25 mm", i.line, i.raw);
    let text = i.text[k.len()..].replace('\u{b1}', "+/-").replace("+-", "+/-");
    let mut t = text.trim();
    for side in [" cx", " cc", " convex", " concave"] {
        t = t.strip_suffix(side).unwrap_or(t).trim_end();
    }
    // The sign of a radius is a matter of the program that wrote it.
    if k == "radius" {
        t = t.strip_prefix('-').unwrap_or(t).trim_start();
        if super::radius::is_flat(t) {
            return Ok(Size { value: None, limits: None });
        }
    }
    let length = |s: &str| mm(s).filter(|v| *v > 0. && v.is_finite()).ok_or_else(|| wrong("a dimension is a length above 0 with its unit"));
    let inside = |v: f64, lo: f64, hi: f64| if lo > 0. && hi > lo && (lo..=hi).contains(&v) { Ok(Size { value: Some(v), limits: Some((lo, hi)) }) } else { Err(wrong("the tolerance does not fit the dimension")) };
    if let Some((a, b)) = t.split_once("..") {
        let hi = length(b)?;
        // "0.2 .. 0.4 mm" has the unit once.
        let lo = match a.trim().parse::<f64>() {
            Ok(v) => length(&format!("{v} {}", number_and_unit(b).map_or(String::new(), |x| x.1)))?,
            Err(_) => length(a)?,
        };
        return inside((lo + hi) / 2., lo, hi);
    }
    if let Some((a, b)) = t.split_once("+/-") {
        let v = length(a)?;
        let (n, u) = number_and_unit(b).ok_or_else(|| wrong("the tolerance is not a number with a unit"))?;
        let by = if u == "%" { v * n / 100. } else { mm(b).ok_or_else(|| wrong("a tolerance is a length or a percent"))? };
        return inside(v, v - by, v + by);
    }
    // Two limits, each with its sign, the unit behind the last one or behind both.
    if let Some(at) = t.find(" +").or_else(|| t.find(" -")) {
        let v = length(&t[..at])?;
        let words: Vec<String> = t[at..].replace('/', " ").split_whitespace().map(String::from).collect();
        let unit = words.last().filter(|w| w.parse::<f64>().is_err()).ok_or_else(|| wrong("the tolerance has no unit"))?.clone();
        let numbers: Vec<&String> = words.iter().filter(|w| **w != unit).collect();
        let [a, b] = numbers.as_slice() else { return Err(wrong("two limits are needed, such as +0/-0.1 mm")) };
        let off = |s: &str| if s.starts_with(['+', '-']) || s == "0" { mm(&format!("{s} {unit}")).ok_or_else(|| wrong("a limit is a length")) } else { Err(wrong("each limit has its sign")) };
        let (x, y) = (v + off(a)?, v + off(b)?);
        return inside(v, x.min(y), x.max(y));
    }
    Ok(Size { value: Some(length(t)?), limits: None })
}

fn inspection(path: &str) -> Result<(Inspection, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["item", "what", "value", "unit"] {
        return Err(format!("{path}: the heading is item,what,value,unit"));
    }
    let mut rows = vec![];
    for (n, r) in &t.rows {
        let what = norm(&r[1]).replace("micro defects", "micro-defects").replace("decentre", "decenter");
        let word = r[2].to_lowercase();
        let radius = what == "radius";
        let value = if ["none", "found"].contains(&word.as_str()) || what == "curve" || (radius && super::radius::is_flat(&word)) { None } else { Some(tab::num(path, *n, "value", &r[2])?) };
        // The sign of a radius is a matter of the program that wrote it, as on the drawing.
        if !radius && value.is_some_and(|v| v < 0.) {
            return Err(format!("{path}: line {n}: these figures are sizes and never below 0"));
        }
        let value = value.map(f64::abs);
        // The name of a file keeps its capitals.
        let word = if what == "curve" { r[2].clone() } else { word };
        rows.push(Found { item: norm(&r[0]), what, value, word, unit: r[3].clone(), line: *n });
    }
    let folder = path.rfind(['/', '\\']).map_or(String::new(), |i| path[..=i].to_string());
    Ok((Inspection { rows, used: RefCell::new(BTreeSet::new()), folder }, t.dropped))
}

/// Whether 3/ of this surface asks something of the sagitta. That limits its radius, also without a tolerance of its own.
fn sagitta(all: &[Ind], item: &str) -> bool {
    // The first letter behind 3/ is a dash or a bracket when nothing is asked of it.
    all.iter().any(|x| x.item == item && x.text.strip_prefix("3/").is_some_and(|b| b.trim_start().starts_with(|c: char| c.is_ascii_digit() || c == '.')))
}

/// A dimension with its tolerance against every line of the inspection for it, in mm. One that nobody measured, or whose line
/// is no number with a unit of length, is Not checked. One without a tolerance is an item only when it was measured: there is
/// nothing to hold it against. The others are in a note of `run`.
fn size(i: &Ind, k: &str, all: &[Ind], seen: &Inspection) -> Vec<Item> {
    let what = format!("{} {k}", i.item);
    let found = seen.get(&i.item, k);
    let limits = match dimension(i, k) {
        Ok(s) => s.limits,
        Err(e) => return vec![Item::nc(&what, e)],
    };
    let Some((lo, hi)) = limits else {
        let silent = found.is_empty() || (k == "radius" && sagitta(all, &i.item));
        return if silent { vec![] } else { vec![Item::nc(&what, "it was measured, and the drawing has no tolerance for it, so there is nothing to hold it against".into())] };
    };
    let allowed = format!("{} .. {} mm", fmt(lo), fmt(hi));
    let (mut least, mut most, mut unread) = (f64::INFINITY, f64::NEG_INFINITY, None);
    for f in &found {
        match with_unit(f, mm, "mm, um, cm or m") {
            Ok(v) => (least, most) = (least.min(v), most.max(v)),
            Err(e) => unread = Some(e),
        }
    }
    // As many digits as it takes to see on which side of a limit a value is.
    let show = |v: f64| super::digits(v, &fmt(v), Some(lo), Some(hi));
    let text = if most > least { format!("{} .. {} mm against {allowed}", show(least), show(most)) } else { format!("{} mm against {allowed}", show(least)) };
    let read = least.is_finite();
    vec![if read && !(Op::Ge.holds(least, lo) && Op::Le.holds(most, hi)) {
        Item::new(&what, V::Fail, text)
    } else if let Some(e) = unread {
        Item::nc(&what, format!("{e}; allowed {allowed}"))
    } else if !read {
        Item::nc(&what, format!("not in the inspection; allowed {allowed}"))
    } else {
        Item::new(&what, V::Pass, text)
    }]
}

/// The largest of the measured values, in the unit of `conv`, against the most that is allowed. `strict`: the drawing says less than.
fn most(name: &str, found: &[&Found], conv: impl Fn(&Found) -> Result<f64, String>, lim: f64, strict: bool, unit: &str) -> Result<Item, String> {
    let mut top: Option<f64> = None;
    for f in found {
        let v = conv(f)?;
        top = Some(top.map_or(v, |t: f64| t.max(v)));
    }
    let Some(v) = top else { return Ok(Item::nc(name, format!("not in the inspection; allowed {} {unit}", fmt(lim)))) };
    let text = format!("{} {unit} against {} {} {unit}", fmt(v), if strict { "<" } else { "<=" }, fmt(lim));
    if strict && (v - lim).abs() <= 1e-9 * lim.abs() {
        return Ok(Item::nc(name, format!("{text}. Too close to call")));
    }
    Ok(Item::new(name, if Op::Le.holds(v, lim) { V::Pass } else { V::Fail }, text))
}

fn number(f: &Found) -> Result<f64, String> {
    f.value.ok_or_else(|| format!("inspection line {}: {} needs a number", f.line, f.what))
}

fn with_unit(f: &Found, to: fn(&str) -> Option<f64>, hint: &str) -> Result<f64, String> {
    let v = number(f)?;
    to(&format!("{v} {}", f.unit)).ok_or_else(|| format!("inspection line {}: {} is in {hint}", f.line, f.what))
}

/// A height of a surface in nm: a length, or fringes at a stated wavelength.
fn height(f: &Found) -> Result<f64, String> {
    let u = f.unit.to_lowercase();
    if u.starts_with("fringe") {
        let w = u.split_once(" at ").and_then(|(_, w)| mm(w)).ok_or_else(|| format!("inspection line {}: say at which wavelength: fringes at 632.8 nm", f.line))?;
        return Ok(number(f)? * w * 1e6 / 2.);
    }
    with_unit(f, mm, "nm, um or fringes at 632.8 nm").map(|v| v * 1e6)
}

/// The side of the square of the area, in mm.
fn side(f: &Found) -> Result<f64, String> {
    if ["mm2", "mm^2", "mm\u{b2}"].contains(&f.unit.as_str()) {
        return Ok(number(f)?.sqrt());
    }
    with_unit(f, mm, "mm (the side of a square of its area) or mm2")
}

/// "3x0.16"
fn grade(s: &str) -> Option<(f64, f64)> {
    let (n, a) = s.trim().split_once('x')?;
    let (n, a) = (n.trim().parse::<u32>().ok()?, a.trim().trim_end_matches("mm").trim().parse::<f64>().ok()?);
    (n > 0 && a > 0. && a.is_finite()).then_some((n as f64, a))
}

/// Imperfections with an area: none larger than A, and all together no more than N A^2.
fn areas(name: &str, found: &[&Found], (n, a): (f64, f64), close: &[&Found]) -> Result<Item, String> {
    let allowed = format!("{} of {} mm, {} mm2 in all", fmt(n), fmt(a), fmt(n * a * a));
    if found.is_empty() {
        return Ok(Item::nc(name, format!("not in the inspection; write none if there are none. Allowed {allowed}")));
    }
    if found.iter().all(|f| f.word == "none" && f.value.is_none()) {
        return Ok(Item::new(name, V::Pass, format!("none found; allowed {allowed}")));
    }
    let mut sizes = vec![];
    for f in found {
        sizes.push(side(f)?);
    }
    let top = sizes.iter().copied().fold(0., f64::max);
    let sum = |v: &[f64]| v.iter().map(|s| s * s).sum::<f64>();
    let (all, big) = (sum(&sizes), sum(&sizes.iter().copied().filter(|s| *s > 0.16 * a).collect::<Vec<f64>>()));
    let text = format!("{} found, the largest {} mm, {} mm2 in all; allowed {allowed}", sizes.len(), fmt(top), fmt(all));
    let lim = n * a * a;
    if !Op::Le.holds(top, a) || !Op::Le.holds(big, lim) {
        return Ok(Item::new(name, V::Fail, text));
    }
    if !Op::Le.holds(all, lim) {
        return Ok(Item::nc(name, format!("{text}. Only the tiny ones (0.16 x {} mm or less) take it over; whether they count is for a person to say", fmt(a))));
    }
    if close.is_empty() || close.iter().any(|c| c.word != "none") {
        return Ok(Item::nc(name, format!("{text}. Whether they sit close together is not said to be none; write that line in the inspection, or let a person judge")));
    }
    Ok(Item::new(name, V::Pass, text))
}

/// 3/A(B/C) with RMSx < D and a wavelength (row 130).
fn form(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let wrong = |why: &str| format!("drawing line {}: \"{}\": {why}", i.line, i.raw);
    let mut body: String = i.text[2..].split_whitespace().collect();
    let mut suffix = String::new();
    if let Some(at) = body.find("(all") {
        let end = body[at..].find(')').map(|e| at + e).ok_or_else(|| wrong("a bracket is not closed"))?;
        let d = body[at + 4..end].trim_start_matches(|c: char| !c.is_ascii_digit()).trim_end_matches("mm").parse::<f64>().map_err(|_| wrong("the diameter after all is not a number"))?;
        suffix = format!(" all {} mm", fmt(d));
        body.replace_range(at..=end, "");
    }
    let mut wave = 546.07;
    let mut stated = false;
    let mut parts = vec![];
    for p in body.split(';').filter(|p| !p.is_empty()) {
        if let Some(w) = ["l=", "lambda=", "wavelength="].iter().find_map(|k| p.strip_prefix(k)) {
            wave = mm(w).map(|v| v * 1e6).filter(|v| *v > 0.).ok_or_else(|| wrong("the wavelength is not read"))?;
            stated = true;
        } else {
            parts.push(p.to_string());
        }
    }
    let joined = parts.concat();
    let (shape, rms) = joined.split_at(joined.find("rms").unwrap_or(joined.len()));
    // The limit in nm, and whether its unit is open.
    let nm = |s: &str| -> Result<Option<(f64, bool)>, String> {
        let s = s.trim();
        if s == "-" || s.is_empty() {
            return Ok(None);
        }
        let (v, u) = number_and_unit(s).ok_or_else(|| wrong("a tolerance is a number or a dash"))?;
        if !(v > 0.) {
            return Err(wrong("a tolerance is above 0"));
        }
        match u.as_str() {
            "" => Ok(Some((v * wave / 2., !stated))),
            "nm" => Ok(Some((v, false))),
            _ => Err(wrong("a tolerance is in fringe spacings, without a unit, or in nm")),
        }
    };
    let (a, bc) = match shape.split_once('(') {
        Some((a, r)) => (a, r.strip_suffix(')').ok_or_else(|| wrong("a bracket is not closed"))?),
        None => (shape, ""),
    };
    let (b, c) = bc.split_once('/').unwrap_or((bc, ""));
    let mut asked: Vec<(&str, (f64, bool), bool)> = vec![];
    for (name, t) in [("sagitta", a), ("irregularity", b), ("symmetric irregularity", c)] {
        if let Some(v) = nm(t)? {
            asked.push((name, v, false));
        }
    }
    for r in rms.split("rms").filter(|r| !r.is_empty()) {
        let (x, d) = r.split_once('<').ok_or_else(|| wrong("write it as RMSi < 0.05"))?;
        let name = match x {
            "t" => "rmst",
            "i" => "rmsi",
            "a" => "rmsa",
            _ => return Err(wrong("RMS is followed by t, i or a")),
        };
        asked.push((name, nm(d.trim_start_matches('='))?.ok_or_else(|| wrong("an RMS limit is a number"))?, true));
    }
    if asked.is_empty() {
        return Err(wrong("nothing is asked"));
    }
    asked.into_iter().map(|(name, (lim, open), strict)| {
        let what = format!("{name}{suffix}");
        let item = most(&format!("{} 3/ {what}", i.item), &seen.get(&i.item, &what), height, lim, strict, "nm")?;
        // Over the limit in fringe spacings is over it in nm too, so a FAIL stands.
        Ok(if open && item.v == V::Pass {
            Item::nc(&item.what, format!("{}, read as fringe spacings at 546.07 nm. The drawing has no unit and no wavelength, and since 2015 the unit is nm: write l = 546.07 nm, or nm", item.text))
        } else {
            item
        })
    }).collect()
}

/// 0/, 1/ and 2/ (row 131).
fn material(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let wrong = |why: &str| format!("drawing line {}: \"{}\": {why}", i.line, i.raw);
    let body = i.text[2..].trim();
    let name = |s: &str| format!("{} {} {s}", i.item, &i.text[..2]);
    match &i.text[..2] {
        "0/" => {
            let lim = number_and_unit(body).filter(|(v, u)| *v > 0. && (u.is_empty() || u == "nm/cm")).ok_or_else(|| wrong("write it as 0/10, in nm/cm"))?.0;
            let conv = |f: &Found| if f.unit.eq_ignore_ascii_case("nm/cm") { number(f) } else { Err(format!("inspection line {}: stress birefringence is in nm/cm of glass path", f.line)) };
            Ok(vec![most(&name("stress birefringence"), &seen.get(&i.item, "stress birefringence"), conv, lim, false, "nm/cm")?])
        }
        "1/" => {
            let g = grade(body).ok_or_else(|| wrong("write it as 1/3x0.1"))?;
            Ok(vec![areas(&name("bubbles and inclusions"), &seen.get(&i.item, "bubble"), g, &seen.get(&i.item, "bubble concentration"))?])
        }
        _ => {
            let (a, b) = body.split_once(';').ok_or_else(|| wrong("write it as 2/1;2: the class of the index and the class of the striae"))?;
            let class = |s: &str| match s.trim() {
                "-" => Ok(None),
                s => s.parse::<usize>().ok().filter(|c| *c <= 5).map(Some).ok_or_else(|| wrong("a class is 0 to 5, or a dash")),
            };
            let mut out = vec![];
            if let Some(c) = class(a)? {
                let lim = [50., 20., 5., 2., 1., 0.5][c];
                let conv = |f: &Found| if f.unit.is_empty() { Ok(number(f)? * 1e6) } else { Err(format!("inspection line {}: an index deviation has no unit, such as 0.000002", f.line)) };
                out.push(most(&name(&format!("index deviation, class {c}")), &seen.get(&i.item, "index deviation"), conv, lim, false, "x 10^-6")?);
            }
            if let Some(c) = class(b)? {
                let found = seen.get(&i.item, "striae");
                let what = name(&format!("striae, class {c}"));
                match c {
                    0 => return Err(wrong("striae have the classes 1 to 5")),
                    5 => out.push(Item::nc(&what, "class 5 is glass that is extremely free of striae, by a note on the drawing: a person has to compare that note".into())),
                    _ => {
                        let conv = |f: &Found| if f.unit == "%" { number(f) } else { Err(format!("inspection line {}: striae are the share of the area in %", f.line)) };
                        out.push(most(&what, &found, conv, [10., 5., 2., 1.][c - 1], false, "%")?);
                    }
                }
            }
            if out.is_empty() {
                return Err(wrong("nothing is asked"));
            }
            Ok(out)
        }
    }
}

/// The angle in degrees, the decenter in mm and the letters of the datum of a 4/.
fn centre(i: &Ind) -> Result<(f64, Option<f64>, String), String> {
    let wrong = || format!("drawing line {}: \"{}\": write it as 4/3', 4/30\" or 4/3'(0.05), with the datum letter after it if there is one", i.line, i.raw);
    let body: String = i.text[2..].split_whitespace().collect();
    let end = body.find(|c: char| !(c.is_ascii_digit() || c == '.')).ok_or_else(wrong)?;
    let v = body[..end].parse::<f64>().ok().filter(|v| *v > 0.).ok_or_else(wrong)?;
    let rest = &body[end..];
    let (deg, rest) = if let Some(r) = rest.strip_prefix("''").or(rest.strip_prefix('"')).or(rest.strip_prefix("arcsec")) {
        (v / 3600., r)
    } else if let Some(r) = rest.strip_prefix('\'').or(rest.strip_prefix("arcmin")) {
        (v / 60., r)
    } else if let Some(r) = rest.strip_prefix('\u{b0}').or(rest.strip_prefix("deg")) {
        (v, r)
    } else {
        return Err(wrong());
    };
    let (shift, datum) = match rest.strip_prefix('(') {
        Some(r) => {
            let (l, d) = r.split_once(')').ok_or_else(wrong)?;
            (Some(l.trim_end_matches("mm").parse::<f64>().ok().filter(|l| *l > 0.).ok_or_else(wrong)?), d)
        }
        None => (None, rest),
    };
    if !datum.chars().all(|c| c.is_ascii_alphabetic() || c == '-') {
        return Err(wrong());
    }
    Ok((deg, shift, datum.to_uppercase()))
}

/// 4/ (row 133): an angle, a decenter in brackets, and the letters of the datum.
fn centring(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let (deg, shift, datum) = centre(i)?;
    let to = if datum.is_empty() { String::new() } else { format!(" to datum {datum}") };
    let angle = |f: &Found| with_unit(f, degrees, "arcmin, arcsec or deg").map(|d| d * 60.);
    // Measured to a datum that nobody named is not measured to this one.
    let other = |what: &str| (!to.is_empty() && !seen.get(&i.item, what).is_empty()).then(|| format!("the inspection has {what} without its datum; write {what}{to}"));
    let one = |what: &str, item: Item| match other(what) {
        Some(why) if item.v == V::NotChecked => Item::nc(&item.what, why),
        _ => item,
    };
    let key = |what: &str| norm(&format!("{what}{to}"));
    let mut out = vec![one("tilt", most(&format!("{} 4/ tilt{to}", i.item), &seen.get(&i.item, &key("tilt")), angle, deg * 60., false, "arcmin")?)];
    if let Some(l) = shift {
        out.push(one("decenter", most(&format!("{} 4/ decenter{to}", i.item), &seen.get(&i.item, &key("decenter")), |f| with_unit(f, mm, "mm or um"), l, false, "mm")?));
    }
    Ok(out)
}

/// 5/NxA;CNxA;LNxA;EA (row 132).
fn marks(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let wrong = || format!("drawing line {}: \"{}\": write it as 5/3x0.16;C3x0.16;L1x0.008;E0.1", i.line, i.raw);
    let name = |s: &str| format!("{} 5/ {s}", i.item);
    let mut out = vec![];
    let mut had = BTreeSet::new();
    for p in i.text[2..].split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let first = p.chars().next().filter(char::is_ascii_alphabetic);
        if !had.insert(first) {
            return Err(wrong());
        }
        let body = if first.is_some() { &p[1..] } else { p };
        let close = seen.get(&i.item, "imperfection concentration");
        match first {
            None => out.push(areas(&name("surface imperfections"), &seen.get(&i.item, "imperfection"), grade(body).ok_or_else(wrong)?, &close)?),
            Some('c') => out.push(areas(&name("coating imperfections"), &seen.get(&i.item, "coating imperfection"), grade(body).ok_or_else(wrong)?, &close)?),
            Some('l') => {
                let (n, w) = grade(body).ok_or_else(wrong)?;
                let found = seen.get(&i.item, "long scratch");
                let what = name("long scratches");
                if found.is_empty() {
                    out.push(Item::nc(&what, format!("not in the inspection; write none if there are none. Allowed {} of {} mm width", fmt(n), fmt(w))));
                    continue;
                }
                if found.iter().all(|f| f.word == "none" && f.value.is_none()) {
                    out.push(Item::new(&what, V::Pass, "none found".into()));
                    continue;
                }
                let mut top = 0_f64;
                for f in &found {
                    top = top.max(with_unit(f, mm, "mm or um (the width)")?);
                }
                let text = format!("{} found, the widest {} mm; allowed {} of {} mm width", found.len(), fmt(top), fmt(n), fmt(w));
                out.push(if !Op::Le.holds(top, w) {
                    Item::new(&what, V::Fail, text)
                } else if found.len() as f64 > n {
                    Item::nc(&what, format!("{text}. More but narrower scratches are left to a person"))
                } else {
                    Item::new(&what, V::Pass, text)
                });
            }
            Some('e') => {
                let a = body.trim().trim_end_matches("mm").trim().parse::<f64>().ok().filter(|a| *a > 0.).ok_or_else(wrong)?;
                let (size, far) = (seen.get(&i.item, "edge chip size"), seen.get(&i.item, "edge chip extent"));
                let what = name("edge chips");
                let none = |v: &[&Found]| !v.is_empty() && v.iter().all(|f| f.word == "none" && f.value.is_none());
                if none(&size) && (far.is_empty() || none(&far)) || none(&far) && size.is_empty() {
                    out.push(Item::new(&what, V::Pass, "none found".into()));
                    continue;
                }
                if size.is_empty() || far.is_empty() {
                    out.push(Item::nc(&what, format!("both the size and the extent from the edge are needed; allowed {} mm", fmt(a))));
                    continue;
                }
                let (mut s, mut e) = (0_f64, 0_f64);
                for f in &size {
                    s = s.max(side(f)?);
                }
                for f in &far {
                    e = e.max(with_unit(f, mm, "mm or um")?);
                }
                let text = format!("the largest size {} mm, the farthest from the edge {} mm; allowed {} mm", fmt(s), fmt(e), fmt(a));
                out.push(match (Op::Le.holds(s, a), Op::Le.holds(e, a)) {
                    (true, true) => Item::new(&what, V::Pass, text),
                    (false, false) => Item::new(&what, V::Fail, text),
                    _ => Item::nc(&what, format!("{text}. The two do not agree, and which one counts is for a person to say")),
                });
            }
            _ => return Err(wrong()),
        }
    }
    if out.is_empty() {
        return Err(wrong());
    }
    // Found, and the drawing has no figure for it: it may count with the others, so nothing is passed over.
    for (letter, what) in [(None, "imperfection"), (Some('c'), "coating imperfection"), (Some('l'), "long scratch"), (Some('e'), "edge chip size"), (Some('e'), "edge chip extent")] {
        if !had.contains(&letter) && seen.get(&i.item, what).iter().any(|f| f.word != "none") {
            out.push(Item::nc(&name(what), "found, and the drawing has no figure of its own for it".into()));
        }
    }
    Ok(out)
}

/// Seconds.
fn time(s: &str) -> Option<f64> {
    let (v, u) = number_and_unit(s)?;
    Some(v * match u.as_str() {
        "s" => 1.,
        "ms" => 1e-3,
        "us" | "\u{b5}s" | "\u{3bc}s" => 1e-6,
        "ns" => 1e-9,
        "ps" => 1e-12,
        "fs" => 1e-15,
        _ => return None,
    })
}

/// A damage threshold: J/cm2, W/cm2 or W/cm, which are three quantities. (kind, value)
fn power(s: &str) -> Option<(u8, f64)> {
    let (v, u) = number_and_unit(s)?;
    let u = u.to_lowercase().replace(['^', ' '], "").replace('\u{b2}', "2");
    Some(match u.as_str() {
        "j/cm2" => (0, v),
        "mj/cm2" => (0, v * 1e-3),
        "w/cm2" => (1, v),
        "kw/cm2" => (1, v * 1e3),
        "mw/cm2" | "gw/cm2" => return None,
        "w/cm" => (2, v),
        "kw/cm" => (2, v * 1e3),
        _ => return None,
    })
}

/// 6/ (row 134): a threshold at its wavelength and duration.
fn damage(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let wrong = || format!("drawing line {}: \"{}\": write it as 6/25 J/cm2; 1064 nm; 20 ns (J/cm2, W/cm2, kW/cm2, W/cm or kW/cm)", i.line, i.raw);
    let p: Vec<&str> = i.text[2..].split(';').map(str::trim).collect();
    let [h, w, t] = p.as_slice() else { return Err(wrong()) };
    let ((k, h), w, t) = (power(h).filter(|p| p.1 > 0.).ok_or_else(wrong)?, mm(w).filter(|w| *w > 0.).ok_or_else(wrong)?, time(t).filter(|t| *t > 0.).ok_or_else(wrong)?);
    let what = format!("{} 6/ laser damage threshold", i.item);
    let (fh, fw, ft) = (seen.get(&i.item, "damage threshold"), seen.get(&i.item, "damage wavelength"), seen.get(&i.item, "damage duration"));
    let several = fh.len() > 1 || fw.len() > 1 || ft.len() > 1;
    let (Some(fh), Some(fw), Some(ft)) = (fh.first(), fw.first(), ft.first()) else {
        return Ok(vec![Item::nc(&what, "the inspection needs damage threshold, damage wavelength and damage duration".into())]);
    };
    if several {
        return Ok(vec![Item::nc(&what, "more than one test is in the inspection, and which one counts is not said".into())]);
    }
    let (mk, mh) = power(&format!("{} {}", number(fh)?, fh.unit)).ok_or_else(|| format!("inspection line {}: a damage threshold is in J/cm2, W/cm2, kW/cm2, W/cm or kW/cm", fh.line))?;
    let mw = with_unit(fw, mm, "nm or um")?;
    let mt = with_unit(ft, time, "s, ms, us, ns, ps or fs")?;
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b;
    if mk != k || !same(mw, w) || !same(mt, t) {
        return Ok(vec![Item::nc(&what, "the test was made with a different quantity, wavelength or duration, and one is never worked out from the other".into())]);
    }
    let u = ["J/cm2", "W/cm2", "W/cm"][k as usize];
    let text = format!("{} {u} against >= {} {u}", fmt(mh), fmt(h));
    Ok(vec![Item::new(&what, if Op::Ge.holds(mh, h) { V::Pass } else { V::Fail }, text)])
}

/// "texture P3", "texture P Rq 1 nm", "texture G Rq 2 um 0.002 .. 1 mm" (row 134).
fn texture(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let wrong = || format!("drawing line {}: \"{}\": write it as texture P3, texture P Rq 1 nm or texture G Rq 2 um 0.002 .. 1 mm", i.line, i.raw);
    let words = i.text["texture".len()..].trim();
    let (grade, rq) = match words.split_once("rq") {
        Some((g, r)) => (g.trim(), Some(r.trim_start_matches(['<', '=', ' ']))),
        None => (words, None),
    };
    // A bare P3 can be the count of the older editions or the roughness of 2019: only a typed "micro-defects" says which.
    let (grade, counted) = grade.strip_suffix(" micro-defects").map_or((grade, false), |g| (g, true));
    let level = match grade {
        "g" | "p" if !counted => None,
        "p1" => Some((400., 1)),
        "p2" => Some((80., 2)),
        "p3" => Some((16., 3)),
        "p4" => Some((3., 4)),
        _ => return Err(wrong()),
    };
    let mut out = vec![];
    if let Some((most_n, g)) = level {
        let what = format!("{} texture P{g}", i.item);
        let found = seen.get(&i.item, "micro-defects");
        let mut top: Option<f64> = None;
        for f in &found {
            top = Some(number(f)?.max(top.unwrap_or(0.)));
        }
        out.push(match top {
            _ if !counted => Item::nc(&what, format!("P{g} was a count of micro-defects before 2019 (under {} on 10 mm) and is a roughness since. Write texture P{g} micro-defects, or texture P Rq with its value", fmt(most_n))),
            None => Item::nc(&what, format!("not in the inspection; allowed < {} micro-defects on 10 mm", fmt(most_n))),
            Some(n) => Item::new(&what, if n < most_n { V::Pass } else { V::Fail }, format!("{} micro-defects on 10 mm against < {}", fmt(n), fmt(most_n))),
        });
    }
    if let Some(r) = rq {
        let w: Vec<&str> = r.split_whitespace().collect();
        if w.len() < 2 {
            return Err(wrong());
        }
        let lim = mm(&format!("{} {}", w[0], w[1])).filter(|v| *v > 0.).ok_or_else(wrong)? * 1e6;
        let what = if w.len() > 2 { format!("rq {}", w[2..].join(" ")) } else { "rq".to_string() };
        out.push(most(&format!("{} texture {what}", i.item), &seen.get(&i.item, &what), |f| with_unit(f, mm, "nm or um").map(|v| v * 1e6), lim, false, "nm")?);
    } else if level.is_none() {
        // G or P alone says how the surface is made, and there is no number to hold.
        out.push(Item::nc(&format!("{} texture {}", i.item, grade.to_uppercase()), "it has no number; a person has to look at the surface".into()));
    }
    Ok(out)
}

/// "coating R max < 0.5 % 400 .. 700 nm at 0 deg pol avg" (row 135), held by `wave coating` against the measured curve.
fn coating(i: &Ind, seen: &Inspection) -> Result<Vec<Item>, String> {
    let wrong = || format!("drawing line {}: \"{}\": write it as coating R max < 0.5 % 400 .. 700 nm at 0 deg pol avg", i.line, i.raw);
    let words = i.text["coating".len()..].trim();
    if words == "none" {
        return Ok(vec![]);
    }
    let what = format!("{} {}", i.item, i.text);
    let (limit_words, rest) = words.split_once('%').ok_or_else(wrong)?;
    let (band, rest) = rest.split_once(" at ").ok_or_else(wrong)?;
    let (angle, pol) = rest.split_once(" pol ").ok_or_else(wrong)?;
    let lw: Vec<String> = limit_words.replace("<=", "<").replace(">=", ">").replace('<', " <= ").replace('>', " >= ").split_whitespace().map(String::from).collect();
    let [q, how, sign, v] = lw.as_slice() else { return Err(wrong()) };
    let q = match q.as_str() {
        "r" | "\u{3c1}" => "reflectance",
        "t" | "\u{3c4}" => "transmittance",
        _ => return Err(wrong()),
    };
    let files = seen.get(&i.item, "curve");
    let mut curves = vec![];
    for f in &files {
        // A name alone is looked for beside the inspection file.
        let path = if f.word.contains(['/', '\\']) { f.word.clone() } else { format!("{}{}", seen.folder, f.word) };
        // Reflectance and transmittance are two files; the heading tells them apart.
        let text = read_text(&path)?;
        let head = text.trim_start_matches('\u{feff}').lines().find(|l| !super::blank_row(l.trim()) && !super::is_comment(l.trim())).unwrap_or("").to_lowercase();
        if head.contains(q) {
            curves.push(path);
        }
    }
    let [path] = curves.as_slice() else {
        return Ok(vec![Item::nc(&what, if curves.is_empty() { format!("the inspection has no curve of {q}") } else { format!("the inspection has more than one curve of {q}") })]);
    };
    let line = format!("{q} {how} {sign} {v} %, band {}, angle {}, pol {}", band.trim(), angle.trim(), pol.trim());
    let o = super::coating::run(&[path.clone(), line, "--json".to_string()]);
    if o.code == 2 {
        return Err(format!("{}: {}", what, o.stderr.trim().trim_start_matches("wave: ")));
    }
    let said: serde_json::Value = serde_json::from_str(&o.stdout).map_err(|e| format!("{what}: the answer of wave coating could not be read: {e}"))?;
    let strict = !limit_words.contains('=');
    let mut out = vec![];
    for x in said["items"].as_array().into_iter().flatten() {
        let v = match x["result"].as_str() {
            Some("PASS") => V::Pass,
            Some("FAIL") => V::Fail,
            _ => V::NotChecked,
        };
        let text = x["text"].as_str().unwrap_or("").to_string();
        // The drawing may say less than, and a curve that just touches is then not decided.
        let touches = strict && v == V::Pass && (text.contains("margin 0.000") || text.contains("margin -0.000"));
        out.push(if touches { Item::nc(&what, format!("{text}. It touches a limit that says less than")) } else { Item::new(&what, v, text) });
    }
    if out.is_empty() {
        out.push(Item::nc(&what, "wave coating gave no answer".into()));
    }
    Ok(out)
}

/// Is every indication there (row 129)? `most`: the largest dimension of the part in mm, for the table of part 11.
fn complete(all: &[Ind], largest: Option<f64>) -> Vec<Item> {
    let has = |item: &str, k: &str| all.iter().any(|i| i.item == item && kind(&i.text) == k);
    let sized = |item: &str, k: &str| all.iter().find(|i| i.item == item && kind(&i.text) == k).and_then(|i| dimension(i, k).ok());
    let across = sized("part", "diameter").and_then(|s| s.value);
    let size = largest.or(across);
    // What each datum letter stands for.
    let datums: Vec<(String, String)> = all.iter().filter_map(|i| i.text.strip_prefix("datum ")?.split_once(' ').map(|(l, what)| (l.to_uppercase(), what.trim().to_string()))).collect();
    // Part 11, table 1: up to 10, 30, 100 and 300 mm. None: no specification.
    let column = size.and_then(|s| [10., 30., 100., 300.].iter().position(|m| s <= *m));
    let table: [(&str, [&str; 4]); 6] = [
        ("0/", ["0/20", "0/20", "", ""]),
        ("1/", ["1/3x0.16", "1/5x0.25", "1/5x0.4", "1/5x0.63"]),
        ("2/", ["2/1;1", "2/1;1", "", ""]),
        ("3/", ["3/5(1)", "3/10(2)", "3/10(2) (all diameter 30)", "3/10(2) (all diameter 60)"]),
        ("4/", ["4/30'", "4/20'", "4/10'", "4/10'"]),
        ("5/", ["5/3x0.16", "5/5x0.25", "5/5x0.4", "5/5x0.63"]),
    ];
    let silent = |k: &str| match (table.iter().find(|t| t.0 == k), column) {
        (Some(t), Some(c)) if t.1[c].is_empty() => "Without it part 11 of the standard has no requirement at this size".to_string(),
        (Some(t), Some(c)) => format!("Without it part 11 of the standard puts {} there", t.1[c]),
        _ => "Without it the general table of part 11 of the standard applies, by the size of the part, which is not known here or is over 300 mm".to_string(),
    };
    let mut out = vec![];
    let mut look = |item: &str, needed: &[(&str, &str)], codes: &[(&str, &str)]| {
        let mut there = 0;
        for (k, name) in needed {
            if has(item, k) {
                there += 1;
            } else {
                out.push(Item::new(item, V::Fail, format!("{name} is missing, and the part cannot be made without it")));
            }
        }
        for (k, name) in codes {
            if has(item, k) {
                there += 1;
            } else {
                let why = if k.ends_with('/') { silent(k) } else { "Nothing stands for it".to_string() };
                out.push(Item::nc(item, format!("{name} ({k}) is not on the drawing. {why}; write what is wanted")));
            }
        }
        if there == needed.len() + codes.len() {
            out.push(Item::new(item, V::Pass, format!("all {there} indications are there")));
        }
    };
    look("material", &[("glass", "the glass")], &[("0/", "stress birefringence"), ("1/", "bubbles and inclusions"), ("2/", "index and striae")]);
    look("part", &[("diameter", "the diameter"), ("thickness", "the thickness")], &[("chamfer", "the chamfer")]);
    let mut names: Vec<&str> = vec![];
    for i in all.iter().filter(|i| i.item.starts_with("surface ")) {
        if !names.contains(&i.item.as_str()) {
            names.push(&i.item);
        }
    }
    for n in &names {
        let mut codes = vec![("effective diameter", "the effective diameter"), ("3/", "surface form"), ("4/", "centering"), ("5/", "surface imperfections"), ("texture", "the texture"), ("coating", "the coating")];
        // A surface that is the datum itself is centered by definition.
        if datums.iter().any(|d| d.1 == **n) {
            codes.retain(|c| c.0 != "4/");
        }
        look(n, &[("radius", "the radius")], &codes);
    }
    // What stands there has to be enough to make and to measure the part.
    for i in all {
        let k = kind(&i.text);
        let open = |why: &str| Item::nc(&i.item, format!("{k}: {why}"));
        let size = if SIZES.contains(&k.as_str()) { dimension(i, &k).ok() } else { None };
        if let Some(s) = size {
            match (k.as_str(), s.limits) {
                ("effective diameter", _) => {
                    if s.value.zip(across).is_some_and(|(e, d)| e >= d) {
                        out.push(Item::new(&i.item, V::Fail, format!("the effective diameter of {} mm is not inside the part of {} mm", fmt(s.value.unwrap_or(0.)), fmt(across.unwrap_or(0.)))));
                    }
                }
                ("radius", None) if !sagitta(all, &i.item) => out.push(open("it has no tolerance, and 3/ does not limit the sagitta either")),
                ("radius", _) | (_, Some(_)) => {}
                _ => out.push(open("it has no tolerance. Without one the general table of part 11 of the standard applies; write what is wanted")),
            }
        }
        if k == "3/" && !i.text.contains("nm") {
            out.push(open("it has no nm and no wavelength, so the editions of the standard read it in two ways"));
        }
        let letters = if k == "4/" { centre(i).ok().map(|c| c.2) } else { None };
        if let Some(letters) = letters {
            if letters.is_empty() {
                out.push(open("it names no datum, so the axis that it is measured to is not known; write 4/3' A and part, datum A surface 2"));
            }
            for l in letters.split('-').filter(|l| !l.is_empty() && !datums.iter().any(|d| d.0 == *l)) {
                out.push(Item::new(&i.item, V::Fail, format!("4/ is measured to datum {l}, and nothing on the drawing says what that is")));
            }
        }
    }
    if names.len() < 2 {
        out.push(Item::new("surfaces", V::Fail, format!("{} surface on the drawing; a lens has two", names.len())));
    }
    out
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let mut cli = match parse("iso", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    // The second file is the inspection; without it the drawing alone is looked at.
    let typed = args.iter().filter(|a| *a != "--json").nth(1).filter(|a| a.trim_end_matches(',').to_lowercase().ends_with(".csv")).cloned();
    if typed.is_some() {
        cli = match parse("iso", args, 2) {
            Ok(c) => c,
            Err(e) => return bad(&e),
        };
    }
    let (all, cut) = match drawing(&cli.files[0]) {
        Ok(d) => d,
        Err(e) => return bad(&e),
    };
    let more: Vec<&str> = cli.lines.iter().flat_map(|l| cells(l)).collect();
    let source = "The standard itself was not opened. A person has to accept the drawing and the part.".to_string();
    let mut items = vec![];
    if typed.is_none() {
        let mut largest = None;
        for c in more {
            match norm(c).strip_prefix("largest dimension ").and_then(mm) {
                Some(v) if v > 0. && largest.replace(v).is_none() => {}
                _ => return bad(&format!("\"{c}\": the drawing alone takes largest dimension 25 mm, once")),
            }
        }
        // Each indication has to be one that can be read, or it does not count as there.
        let empty = Inspection { rows: vec![], used: RefCell::new(BTreeSet::new()), folder: String::new() };
        for i in &all {
            if let Err(e) = judge(i, &all, &empty) {
                return bad(&e);
            }
            let k = kind(&i.text);
            if SIZES.contains(&k.as_str()) {
                if let Err(e) = dimension(i, &k) {
                    return bad(&e);
                }
            }
        }
        items.extend(complete(&all, largest));
        if cut {
            items.push(lost("indications"));
        }
        return finish(&format!("{} indications on the drawing.", all.len()), &[source], &items, cli.json);
    }
    if let Some(c) = more.first() {
        return bad(&format!("\"{c}\" is not read; iso takes the drawing and the inspection"));
    }
    let (seen, dropped) = match inspection(&cli.files[1]) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    for i in &all {
        match judge(i, &all, &seen) {
            Ok(v) => items.extend(v),
            Err(e) => return bad(&e),
        }
    }
    if items.is_empty() {
        items.push(Item::nc("drawing", "it asks for nothing that an inspection could show".into()));
    }
    if cut || dropped {
        items.push(lost("lines"));
    }
    let used = seen.used.borrow();
    let spare: Vec<String> = seen.rows.iter().filter(|r| !used.contains(&r.line)).map(|r| format!("{} {} (line {})", r.item, r.what, r.line)).collect();
    let mut notes = vec![];
    if !spare.is_empty() {
        notes.push(format!("Measured and not asked for on the drawing: {}.", spare.join(", ")));
    }
    let loose: Vec<String> = all.iter().filter(|i| {
        let k = kind(&i.text);
        SIZES.contains(&k.as_str()) && dimension(i, &k).is_ok_and(|s| s.limits.is_none())
    }).map(|i| format!("{} {}", i.item, i.raw)).collect();
    if !loose.is_empty() {
        notes.push(format!("Without a tolerance on the drawing, so not held: {}.", loose.join(", ")));
    }
    notes.push("The glass and the datums are not held here; use wave reconcile and wave measure.".into());
    notes.push(source);
    finish(&format!("{} indications held against {} lines of the inspection.", all.len(), seen.rows.len()), &notes, &items, cli.json)
}

/// Reads one indication and holds it. `all` are the indications of the drawing. A name has nothing to hold here.
fn judge(i: &Ind, all: &[Ind], seen: &Inspection) -> Result<Vec<Item>, String> {
    let k = kind(&i.text);
    let surface = i.item.starts_with("surface ");
    let place = |ok: bool, where_: &str| if ok { Ok(()) } else { Err(format!("drawing line {}: {k} belongs to {where_}", i.line)) };
    match k.as_str() {
        "0/" | "1/" | "2/" => place(i.item == "material", "the material").and_then(|_| material(i, seen)),
        "3/" => place(surface, "a surface").and_then(|_| form(i, seen)),
        "4/" => place(surface, "a surface").and_then(|_| centring(i, seen)),
        "5/" => place(surface, "a surface").and_then(|_| marks(i, seen)),
        "6/" => place(surface, "a surface").and_then(|_| damage(i, seen)),
        "texture" => place(surface, "a surface").and_then(|_| texture(i, seen)),
        "coating" => place(surface, "a surface").and_then(|_| coating(i, seen)),
        s if s == "glass" || SIZES.contains(&s) => {
            if i.text.len() <= k.len() {
                Err(format!("drawing line {}: {k} has no value", i.line))
            } else if s == "glass" {
                Ok(vec![])
            } else {
                Ok(size(i, s, all, seen))
            }
        }
        d if d.starts_with("datum ") => place(i.item == "part", "the part").and_then(|_| {
            let letter = d.len() == "datum a".len() && d.ends_with(|c: char| c.is_ascii_lowercase());
            if letter && i.text.len() > d.len() + 1 { Ok(vec![]) } else { Err(format!("drawing line {}: write it as part, datum A surface 2", i.line)) }
        }),
        _ => Err(format!("drawing line {}: \"{}\" is not an indication that is read here; see: wave iso --help", i.line, i.raw)),
    }
}
