//! Spot diagram, encircled energy, chromatic aberration, field curvature and astigmatism, through-focus MTF, focus shift and
//! binocular alignment, against a written limit.
//!
//! The rules are those of the other checks. A unit is always typed and never guessed. A number is held only at its own field
//! point, wavelength, eye and part: one of them is never the whole, and nothing is interpolated. Where a curve can only rise or
//! has one peak, a number between two samples is bounded by them, and a bound answers only when the bound itself is enough.
//! When the file holds more than one part (a `part` column: two lenses, two builds), every part is judged from its own rows and
//! all of them must hold.

use quarter_report::{text, Answer, Verdict};

use super::bright::{same_point, scope_of, Pt, Scope};
use super::own::{cut, req};
use super::own::Own;
use super::waves::nm;
use super::{beside, deciding_first, fmt, limit, norm, number_and_unit, optics, orient_word, room, same, unit, Dim, Orient, Req, Row, Val};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Axis {
    Wavelength,
    Temperature,
}

#[derive(Clone, Debug)]
pub(super) enum Job {
    /// Field point, wavelength in nm, chief ray as the reference (else the centroid), the number of rays asked.
    Spot { at: Pt, shown: String, wl: f64, chief: bool, rays: usize },
    /// Radius in mm and as written, field point, the wavelength in nm when the spec names one.
    Encircled { radius: f64, rshown: String, at: Pt, shown: String, wl: Option<f64> },
    Lateral { at: Pt, shown: String, a: f64, b: f64 },
    Longitudinal { a: f64, b: f64, other: Option<f64> },
    Curvature { from: Val, to: Val },
    Astigmatism { from: Val, to: Val },
    Best { freq: Val, at: Pt, shown: String, orient: Option<Orient> },
    Depth { freq: Val, at: Pt, shown: String, orient: Option<Orient>, mtf: f64 },
    /// The reference, the range, and the other axis when the spec fixes it. `size`: the limit is on the size of the shift.
    Shift { axis: Axis, reference: f64, from: f64, to: f64, other: Option<f64>, size: bool },
    Binocular { vertical: bool, size: bool },
}

pub(super) fn is_head(h: &str) -> bool {
    matches!(h, "spot rms radius" | "encircled energy" | "chromatic aberration" | "field curvature" | "astigmatism" | "best focus" | "depth of focus" | "focus shift" | "binocular alignment")
}

// ---------------------------------------------------------------- the spec line

fn len_k(u: &str) -> Option<f64> {
    match optics::unit(u) {
        Some((optics::Dim::Length, k)) => Some(k),
        _ => None,
    }
}

fn temp(s: &str) -> Option<f64> {
    let (v, u) = number_and_unit(s)?;
    match u.to_lowercase().replace(' ', "").as_str() {
        "c" | "°c" | "degc" | "celsius" => Some(v),
        "k" => Some(v - 273.15),
        _ => None,
    }
}

fn point(c: &str) -> Result<(Pt, String), String> {
    match scope_of(c)? {
        Scope::Point(p, shown) => Ok((p, shown)),
        _ => Err(format!("\"{c}\" is not one field point: write field 0.7 or point P3. A whole field is not one number, so name each point you need")),
    }
}

/// A limit on a length, in the unit whose factor to mm is `per`: (least, most) in that unit.
fn length_limit(cell: &str, what: &str, per: f64) -> Result<(Option<f64>, Option<f64>), String> {
    if cell.to_lowercase().contains("airy") {
        return Err("the Airy radius is shown beside the spot radius and is never its limit: write a length such as <= 5 um".into());
    }
    let (lo, hi, u) = limit(cell)?;
    let Some(k) = len_k(&u) else { return Err(format!("the limit on {what} needs a length unit (um, mm, ...), not \"{u}\"")) };
    Ok((lo.map(|v| v * k / per), hi.map(|v| v * k / per)))
}

/// A maximum on a size, above 0.
fn size_limit(cell: &str, what: &str, per: f64) -> Result<f64, String> {
    match length_limit(cell, what, per)? {
        (None, Some(m)) if m > 0. => Ok(m),
        _ => Err(format!("a limit on {what} is a maximum above 0: <= 5 um")),
    }
}

fn wl_pair(c: &str) -> Result<(f64, f64), String> {
    let low = c.to_lowercase();
    let (a, b) = low.split_once(" to ").ok_or_else(|| format!("\"{c}\" should read two wavelengths: 486.1 nm to 656.3 nm"))?;
    let (Some(a), Some(b)) = (nm(a), nm(b)) else { return Err(format!("\"{c}\" needs two wavelengths with their unit: 486.1 nm to 656.3 nm")) };
    if same(a, b) {
        return Err("the two wavelengths are the same one: there is no chromatic aberration between a wavelength and itself".into());
    }
    Ok((a, b))
}

fn fields(cell: &str) -> Result<(Val, Val), String> {
    let rest = cell.strip_prefix("fields").ok_or_else(|| format!("\"{cell}\" should read: fields 0 .. 1.0"))?;
    let (a, b) = rest.split_once("..").ok_or_else(|| format!("\"{cell}\" should read: fields 0 .. 1.0"))?;
    let b = Val::parse(b).filter(|b| b.known()).ok_or_else(|| format!("the end of \"{cell}\" is not a field"))?;
    let a = Val::parse(a).filter(|a| a.raw.is_empty() || a.raw.eq_ignore_ascii_case(&b.raw)).ok_or_else(|| format!("the start of \"{cell}\" is not a field in the unit of its end"))?;
    let a = Val { raw: b.raw.clone(), dim: b.dim, ..a };
    if a.base() > b.base() {
        return Err(format!("the fields \"{cell}\" start above their end"));
    }
    Ok((a, b))
}

fn frequency(c: &str) -> Result<Val, String> {
    let f = Val::parse(c).ok_or_else(|| format!("\"{c}\" is not a spatial frequency"))?;
    match f.kind() {
        Some(Dim::FreqMm) => Ok(f),
        Some(Dim::FreqDeg) => Err(format!("\"{c}\": a through-focus curve is measured at a frequency in lp/mm; cycles per degree are not converted here")),
        _ => Err(format!("the frequency \"{c}\" needs a unit: lp/mm")),
    }
}

fn rays(c: &str) -> Result<usize, String> {
    let mut it = c.split_whitespace();
    let (n, w, more) = (it.next(), it.next(), it.next());
    n.and_then(|n| n.parse::<usize>().ok()).filter(|n| (2..=1_000_000).contains(n)).filter(|_| more.is_none() && w.is_some_and(|w| matches!(w.to_lowercase().as_str(), "rays" | "ray")))
        .ok_or_else(|| format!("\"{c}\" should read: 9 rays (a whole number, 2 or more). Without the number nobody can tell that rays are missing"))
}

/// A limit on a position or a width in mm: (least, most). `size`: a plain <= is a size, so it reads as -m .. m.
fn mm_range(cell: &str, what: &str, size_means_both_ways: bool) -> Result<(Option<f64>, Option<f64>), String> {
    let (lo, hi) = length_limit(cell, what, 1.)?;
    Ok(match (lo, hi, size_means_both_ways) {
        (None, Some(m), true) => (Some(-m), Some(m)),
        (l, h, _) => (l, h),
    })
}

fn orient_cell(c: Option<&&str>) -> Result<Option<Orient>, String> {
    match c {
        None => Ok(None),
        Some(c) => orient_word(c),
    }
}

pub(super) fn parse(head: &str, cells: &[&str]) -> Result<Req, String> {
    let n = cells.len();
    let wrong = |shape: &str| Err(format!("{n} cells found: {shape}"));
    match head {
        "spot rms radius" => {
            const SHAPE: &str = "spot rms radius, field 0.7, 550 nm, centroid, 9 rays, <= 5 um   (chief ray instead of centroid when the radius is about the chief ray)";
            if n != 6 {
                return wrong(SHAPE);
            }
            let (at, shown) = point(cells[1])?;
            let wl = nm(cells[2]).ok_or_else(|| format!("\"{}\" is not a wavelength: 550 nm", cells[2]))?;
            let chief = match norm(cells[3]).as_str() {
                "centroid" => false,
                "chief ray" | "chief" => true,
                _ => return Err(format!("\"{}\" does not say what the radius is taken about: write centroid or chief ray", cells[3])),
            };
            let rays = rays(cells[4])?;
            let most = size_limit(cells[5], "a spot radius", 1e-3)?;
            Ok(req("spot rms radius", None, Some(most), Own::Lens(Job::Spot { at, shown, wl, chief, rays })))
        }
        "encircled energy" => {
            const SHAPE: &str = "encircled energy, radius 10 um, field 0.7, >= 80 %   (optional: a wavelength before the limit, 550 nm)";
            if n != 4 && n != 5 {
                return wrong(SHAPE);
            }
            let rv = cells[1].strip_prefix("radius").map(str::trim).and_then(Val::parse).filter(|v| v.v > 0. && len_k(&v.raw).is_some()).ok_or_else(|| format!("\"{}\" should read: radius 10 um (a length above 0, with its unit)", cells[1]))?;
            let radius = rv.v * len_k(&rv.raw).unwrap_or(1.);
            let (at, shown) = point(cells[2])?;
            let wl = if n == 5 { Some(nm(cells[3]).ok_or_else(|| format!("\"{}\" is not a wavelength: 550 nm", cells[3]))?) } else { None };
            let (lo, hi, u) = limit(cells[n - 1])?;
            let k = match u.as_str() {
                "" => 100.,
                _ => match unit(&u) {
                    Some((Dim::Percent, k)) => k,
                    _ => return Err(format!("a limit on encircled energy has no unit (a fraction), or %, not \"{u}\"")),
                },
            };
            let (lo, hi) = (lo.map(|v| v * k), hi.map(|v| v * k));
            if lo.iter().chain(&hi).any(|v| !(0. ..=100.).contains(v)) {
                return Err("an encircled energy lies from 0 to 100 %; a bare number is a fraction up to 1, so write 80 % and not 80".into());
            }
            Ok(req("encircled energy", lo, hi, Own::Lens(Job::Encircled { radius, rshown: rv.show(), at, shown, wl })))
        }
        "chromatic aberration" => {
            let kind = cells.get(1).map(|c| norm(c)).unwrap_or_default();
            match kind.as_str() {
                "lateral" => {
                    if n != 5 {
                        return wrong("chromatic aberration, lateral, field 1.0, 486.1 nm to 656.3 nm, <= 5 um");
                    }
                    let (at, shown) = point(cells[2])?;
                    let (a, b) = wl_pair(cells[3])?;
                    let most = size_limit(cells[4], "lateral chromatic aberration", 1e-3)?;
                    Ok(req("lateral chromatic aberration", None, Some(most), Own::Lens(Job::Lateral { at, shown, a, b })))
                }
                "longitudinal" => {
                    if n != 4 && n != 5 {
                        return wrong("chromatic aberration, longitudinal, 486.1 nm to 656.3 nm, <= 0.1 mm   (optional last cell: at 20 C)");
                    }
                    let (a, b) = wl_pair(cells[2])?;
                    let other = if n == 5 { Some(at_cell(cells[4], Axis::Temperature)?) } else { None };
                    let most = size_limit(cells[3], "longitudinal chromatic aberration", 1.)?;
                    Ok(req("longitudinal chromatic aberration", None, Some(most), Own::Lens(Job::Longitudinal { a, b, other })))
                }
                _ => Err("chromatic aberration needs its kind: write lateral or longitudinal; they are two numbers and one never answers for the other".into()),
            }
        }
        "field curvature" | "astigmatism" => {
            if n != 3 {
                return wrong(&format!("{head}, fields 0 .. 1.0, <= 0.05 mm"));
            }
            let (from, to) = fields(cells[1])?;
            let most = size_limit(cells[2], head, 1.)?;
            let job = if head == "astigmatism" { Job::Astigmatism { from, to } } else { Job::Curvature { from, to } };
            Ok(req(head, None, Some(most), Own::Lens(job)))
        }
        "best focus" => {
            if n != 4 && n != 5 {
                return wrong("best focus, 30 lp/mm, field 0.7, -0.05 .. 0.05 mm   (or <= 0.05 mm; optional 5th cell: tangential or sagittal)");
            }
            let freq = frequency(cells[1])?;
            let (at, shown) = point(cells[2])?;
            let (lo, hi) = mm_range(cells[3], "best focus", true)?;
            if lo.is_none() || hi.is_none() {
                return Err("a limit on best focus is a range, -0.05 .. 0.05 mm, or a size, <= 0.05 mm".into());
            }
            let orient = orient_cell(cells.get(4)).map_err(|e| e.to_string())?;
            Ok(req("best focus", lo, hi, Own::Lens(Job::Best { freq, at, shown, orient })))
        }
        "depth of focus" => {
            if n != 5 && n != 6 {
                return wrong("depth of focus, 30 lp/mm, field 0.7, mtf >= 0.3, >= 0.1 mm   (optional 6th cell: tangential or sagittal)");
            }
            let freq = frequency(cells[1])?;
            let (at, shown) = point(cells[2])?;
            let rest = cells[3].strip_prefix("mtf").ok_or_else(|| format!("\"{}\" should read the MTF limit that the depth is taken at: mtf >= 0.3", cells[3]))?;
            let (lo, hi, u) = limit(rest.trim())?;
            let k = match u.as_str() {
                "" => 1.,
                "%" => 0.01,
                _ => return Err(format!("an MTF limit has no unit, or %, not \"{u}\"")),
            };
            let (Some(m), None) = (lo.map(|v| v * k), hi) else { return Err("the MTF that the depth of focus is taken at is a minimum: mtf >= 0.3".into()) };
            if !(m > 0. && m <= 1.) {
                return Err("an MTF lies above 0 and up to 1".into());
            }
            let (least, most) = length_limit(cells[4], "a depth of focus", 1.)?;
            if least.iter().chain(&most).any(|v| *v < 0.) {
                return Err("a depth of focus is not negative".into());
            }
            let orient = orient_cell(cells.get(5)).map_err(|e| e.to_string())?;
            Ok(req("depth of focus", least, most, Own::Lens(Job::Depth { freq, at, shown, orient, mtf: m })))
        }
        "focus shift" => {
            const SHAPE: &str = "focus shift, wavelength, reference 587.6 nm, 450 nm .. 650 nm, <= 0.05 mm   or   focus shift, temperature, reference 20 C, -20 C .. 60 C, <= 0.05 mm   (optional last cell: the other axis, at 20 C)";
            if n != 5 && n != 6 {
                return wrong(SHAPE);
            }
            let axis = match norm(cells[1]).as_str() {
                "wavelength" => Axis::Wavelength,
                "temperature" => Axis::Temperature,
                _ => return Err(format!("\"{}\" does not say which focus shift: write wavelength or temperature; they are two shifts and one never answers for the other", cells[1])),
            };
            let value = |s: &str| -> Option<f64> { if axis == Axis::Wavelength { nm(s) } else { temp(s) } };
            let ex = if axis == Axis::Wavelength { "587.6 nm" } else { "20 C" };
            let reference = cells[2].strip_prefix("reference").map(str::trim).and_then(value).ok_or_else(|| format!("\"{}\" should read the reference that the shift is counted from, with its unit: reference {ex}", cells[2]))?;
            let (a, b) = cells[3].split_once("..").ok_or_else(|| format!("\"{}\" should read a range: {ex} .. {ex}", cells[3]))?;
            let unit_of_end = number_and_unit(b).map(|x| x.1).unwrap_or_default();
            let a_text = if number_and_unit(a).is_some_and(|x| x.1.is_empty()) { format!("{} {unit_of_end}", a.trim()) } else { a.trim().to_string() };
            let (Some(from), Some(to)) = (value(&a_text), value(b)) else { return Err(format!("the range \"{}\" needs numbers with their unit, such as {ex}", cells[3])) };
            if from > to {
                return Err(format!("the range \"{}\" starts above its end", cells[3]));
            }
            let (lo, hi) = mm_range(cells[4], "a focus shift", false)?;
            if hi.is_none() {
                return Err("a limit on a focus shift is a size, <= 0.05 mm, or a range of the signed shift, -0.05 .. 0.05 mm".into());
            }
            let other = match cells.get(5) {
                Some(c) => Some(at_cell(c, if axis == Axis::Wavelength { Axis::Temperature } else { Axis::Wavelength })?),
                None => None,
            };
            let size = lo.is_none();
            let name = if axis == Axis::Wavelength { "focus shift over wavelength" } else { "focus shift over temperature" };
            Ok(req(name, lo, hi, Own::Lens(Job::Shift { axis, reference, from, to, other, size })))
        }
        "binocular alignment" => {
            if n != 3 {
                return wrong("binocular alignment, vertical, <= 0.1 deg   or   binocular alignment, rotation, -0.5 .. 0.5 deg");
            }
            let vertical = match norm(cells[1]).as_str() {
                "vertical" => true,
                "rotation" => false,
                _ => return Err(format!("\"{}\" does not say which error: write vertical or rotation; they are two numbers and one never answers for the other", cells[1])),
            };
            let (lo, hi, u) = limit(cells[2])?;
            let Some((Dim::Angle, k)) = unit(&u) else { return Err(format!("a binocular error limit needs an angle with its unit (deg, arcmin, mrad), not \"{u}\"")) };
            if hi.is_none() {
                return Err("a limit on a binocular error is a size, <= 0.1 deg, or a range of the signed error, -0.1 .. 0.1 deg".into());
            }
            let size = lo.is_none();
            if size && hi.is_some_and(|m| m <= 0.) {
                return Err("a limit on a size lies above 0".into());
            }
            Ok(req(if vertical { "binocular vertical error" } else { "binocular rotation error" }, lo.map(|v| v * k), hi.map(|v| v * k), Own::Lens(Job::Binocular { vertical, size })))
        }
        _ => Err(format!("\"{head}\" is not known here")),
    }
}

/// "at 20 C" or "at 550 nm": the other axis, held fixed.
fn at_cell(c: &str, axis: Axis) -> Result<f64, String> {
    let rest = c.strip_prefix("at ").map(str::trim);
    let v = rest.and_then(|r| if axis == Axis::Wavelength { nm(r) } else { temp(r) });
    v.ok_or_else(|| format!("\"{c}\" should read: {}", if axis == Axis::Wavelength { "at 550 nm" } else { "at 20 C" }))
}

pub(super) fn describe(j: &Job) -> (String, String) {
    let orient = |o: &Option<Orient>| o.map_or(String::new(), |o| format!(", {}", o.name()));
    match j {
        Job::Spot { shown, wl, chief, rays, .. } => ("Spot rms radius".into(), format!("{shown}, {} nm, about the {}, {rays} rays", fmt(*wl), if *chief { "chief ray" } else { "centroid" })),
        Job::Encircled { rshown, shown, wl, .. } => ("Encircled energy".into(), format!("radius {rshown}, {shown}{}", wl.map_or(String::new(), |w| format!(", {} nm", fmt(w))))),
        Job::Lateral { shown, a, b, .. } => ("Lateral chromatic aberration".into(), format!("{shown}, {} nm to {} nm", fmt(*a), fmt(*b))),
        Job::Longitudinal { a, b, .. } => ("Longitudinal chromatic aberration".into(), format!("{} nm to {} nm", fmt(*a), fmt(*b))),
        Job::Curvature { from, to } => ("Field curvature".into(), format!("fields {} to {}, sagittal and tangential", fmt(from.v), to.show())),
        Job::Astigmatism { from, to } => ("Astigmatism".into(), format!("fields {} to {}, tangential minus sagittal", fmt(from.v), to.show())),
        Job::Best { freq, shown, orient: o, .. } => ("Best focus".into(), format!("{}, {shown}{}", freq.show(), orient(o))),
        Job::Depth { freq, shown, orient: o, mtf, .. } => ("Depth of focus".into(), format!("{}, {shown}, MTF {}{}", freq.show(), fmt(*mtf), orient(o))),
        Job::Shift { axis, reference, from, to, .. } => {
            let (name, u) = if *axis == Axis::Wavelength { ("wavelength", "nm") } else { ("temperature", "°C") };
            (format!("Focus shift over {name}"), format!("reference {} {u}, {} to {} {u}", fmt(*reference), fmt(*from), fmt(*to)))
        }
        Job::Binocular { vertical, .. } => ("Binocular alignment".into(), format!("{} error, right minus left", if *vertical { "vertical" } else { "rotation" })),
    }
}

fn unit_of(j: &Job) -> &'static str {
    match j {
        Job::Spot { .. } | Job::Lateral { .. } => "um",
        Job::Encircled { .. } => "%",
        Job::Binocular { .. } => "°",
        _ => "mm",
    }
}

// ---------------------------------------------------------------- what a core hands back

struct Out {
    ans: Answer,
    value: Option<f64>,
    found: String,
}

fn no(why: impl Into<String>) -> Out {
    Out { ans: Answer::NotChecked(why.into()), value: None, found: String::new() }
}

fn ge(a: f64, b: f64) -> bool {
    a >= b || (a.is_finite() && b.is_finite() && same(a, b))
}

fn le(a: f64, b: f64) -> bool {
    ge(b, a)
}

fn margin(r: &Req, x: f64) -> f64 {
    r.least.map_or(f64::INFINITY, |l| x - l).min(r.most.map_or(f64::INFINITY, |m| m - x))
}

/// A number that lies between `lo` and `hi`: Some(true) when all of that holds, Some(false) when none of it does, None between.
fn span(lo: f64, hi: f64, r: &Req) -> Option<bool> {
    let inside = r.least.is_none_or(|l| ge(lo, l)) && r.most.is_none_or(|m| le(hi, m));
    if inside {
        return Some(true);
    }
    let outside = r.least.is_some_and(|l| !ge(hi, l)) || r.most.is_some_and(|m| !le(lo, m));
    outside.then_some(false)
}

/// A number worked out from samples that lies between `lo` and `hi`. `open` is the reason when the limit cuts through it.
fn decide(lo: f64, hi: f64, r: &Req, found: String, open: String) -> Out {
    match span(lo, hi, r) {
        None => no(open),
        Some(ok) => {
            let (a, b) = (margin(r, lo), margin(r, hi));
            let pick = if ok == (a < b) { lo } else { hi };
            Out { ans: if ok { Answer::Held } else { Answer::Crossed }, value: Some(pick).filter(|v| v.is_finite()), found }
        }
    }
}

fn row_pt(r: &Row) -> Option<Pt> {
    match (&r.label, &r.field) {
        (Some(l), _) => Some(Pt::Label(l.clone())),
        (None, Some(f)) => Some(Pt::Num(f.kind(), f.base())),
        _ => None,
    }
}

fn at_pt(r: &Row, p: &Pt) -> bool {
    row_pt(r).is_some_and(|q| same_point(&q, p))
}

fn row_wl(r: &Row) -> Result<Option<f64>, String> {
    let c = r.col("wavelength").trim();
    if c.is_empty() {
        return Ok(None);
    }
    nm(c).map(Some).ok_or_else(|| format!("the wavelength \"{c}\" (line {}) needs a number and a length unit, such as 550 nm", r.line))
}

fn row_temp(r: &Row) -> Result<Option<f64>, String> {
    let c = r.col("temperature").trim();
    if c.is_empty() {
        return Ok(None);
    }
    temp(c).map(Some).ok_or_else(|| format!("the temperature \"{c}\" (line {}) needs a number and a unit: C or K", r.line))
}

/// A reading in a length, in the unit asked for: `per` is how many mm that unit is.
fn length_of(r: &Row, per: f64, what: &str) -> Result<f64, String> {
    let u = r.unit.trim();
    if u.is_empty() {
        return Err(format!("the {what} (line {}) has no unit: write um or mm in the unit column", r.line));
    }
    match len_k(u) {
        Some(k) => Ok(r.value * k / per),
        None => Err(format!("the unit \"{u}\" of the {what} (line {}) is not a length", r.line)),
    }
}

fn cut_in(rows: &[&Row]) -> Option<String> {
    rows.iter().find(|r| r.cut).map(|r| cut(r))
}

fn named<'a>(rows: &'a [Row], q: &str) -> Vec<&'a Row> {
    rows.iter().filter(|r| r.name == q).collect()
}

/// The first part between `from` and `to` that a sweep lost, as (its start, its end, the usual step).
fn lost_part(x: &[f64], from: f64, to: f64) -> Option<(f64, f64, f64)> {
    quarter_report::gaps::in_sweep(x, from, to).map(|h| (h.from, h.to, h.usual))
}

/// Why the points that were measured do not answer for the part that was not.
fn lost_words(from: &str, to: &str, step: &str) -> String {
    format!("nothing is measured from {from} to {to}, where a point stands every {step} beside it; the points that were measured hold, but what lies in that part is not known")
}

fn signed(v: f64) -> String {
    format!("{}{}", if v >= 0. { "+" } else { "" }, fmt(v))
}

fn list(mut v: Vec<f64>) -> String {
    v.sort_by(f64::total_cmp);
    v.dedup_by(|a, b| same(*a, *b));
    v.iter().map(|x| fmt(*x)).collect::<Vec<_>>().join(", ")
}

// ---------------------------------------------------------------- spot diagram

fn spot(at: &Pt, shown: &str, wl: f64, chief: bool, asked: usize, r: &Req, rows: &[Row]) -> Out {
    let (xs, ys) = (named(rows, "spot x"), named(rows, "spot y"));
    if xs.is_empty() || ys.is_empty() {
        return no("the measured file needs \"spot x\" and \"spot y\" rows, one pair for each ray, with a ray column that names the ray");
    }
    if let Some(w) = cut_in(&xs).or_else(|| cut_in(&ys)) {
        return no(w);
    }
    let pick = |v: &[&Row]| -> Result<Vec<usize>, String> {
        let mut o = vec![];
        for (i, x) in v.iter().enumerate() {
            if at_pt(x, at) && row_wl(x)?.is_some_and(|w| same(w, wl)) {
                o.push(i);
            }
        }
        Ok(o)
    };
    let (ix, iy) = match (pick(&xs), pick(&ys)) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return no(e),
    };
    if ix.is_empty() && iy.is_empty() {
        let mut w = vec![];
        for x in xs.iter().chain(&ys) {
            if let Ok(Some(v)) = row_wl(x) {
                w.push(v);
            }
        }
        return no(format!("no spot rays at {shown} and {} nm; the file has spots at {} nm", fmt(wl), if w.is_empty() { "no named wavelength".into() } else { list(w) }));
    }
    // One entry for each ray: x and y, in um, each from its own row.
    let mut got: Vec<(String, Option<f64>, Option<f64>)> = vec![];
    for (axis, list, idx) in [(0, &xs, &ix), (1, &ys, &iy)] {
        for i in idx {
            let row = list[*i];
            let id = row.col("ray").trim().to_lowercase();
            if id.is_empty() {
                return no(format!("line {} has no ray (the ray column is empty), so the rays cannot be told apart", row.line));
            }
            let v = match length_of(row, 1e-3, "spot coordinate") {
                Ok(v) => v,
                Err(e) => return no(e),
            };
            let at = match got.iter().position(|g| g.0 == id) {
                Some(p) => p,
                None => {
                    got.push((id.clone(), None, None));
                    got.len() - 1
                }
            };
            let slot = if axis == 0 { &mut got[at].1 } else { &mut got[at].2 };
            if slot.replace(v).is_some() {
                return no(format!("ray {id} has its {} twice (line {}); a repeated ray is not counted twice", if axis == 0 { "x" } else { "y" }, row.line));
            }
        }
    }
    if let Some(g) = got.iter().find(|g| g.1.is_none() || g.2.is_none()) {
        return no(format!("ray {} has only its {}; both x and y are needed", g.0, if g.1.is_none() { "y" } else { "x" }));
    }
    let n = got.len();
    if n != asked {
        return no(format!("{n} rays were measured at {shown} and {} nm and the spec asks for {asked}; a radius of other rays is not the one asked", fmt(wl)));
    }
    let pts: Vec<(f64, f64)> = got.iter().map(|g| (g.1.unwrap_or(0.), g.2.unwrap_or(0.))).collect();
    let (cx, cy, about) = if chief {
        let one = |q: &str| -> Result<f64, String> {
            let c = named(rows, q);
            if let Some(w) = cut_in(&c) {
                return Err(w);
            }
            let mut hit = vec![];
            for x in c {
                if at_pt(x, at) && row_wl(x)?.is_some_and(|w| same(w, wl)) {
                    hit.push(x);
                }
            }
            match hit.as_slice() {
                [] => Err(format!("no \"{q}\" at {shown} and {} nm: the radius about the chief ray needs it", fmt(wl))),
                [x] => length_of(x, 1e-3, "chief ray coordinate"),
                [a, b, ..] => Err(format!("the {q} is given twice (line {} and line {})", a.line, b.line)),
            }
        };
        match (one("chief ray x"), one("chief ray y")) {
            (Ok(x), Ok(y)) => (x, y, format!("the chief ray at ({}, {}) um", fmt(x), fmt(y))),
            (Err(e), _) | (_, Err(e)) => return no(e),
        }
    } else {
        let (sx, sy) = pts.iter().fold((0., 0.), |a, p| (a.0 + p.0, a.1 + p.1));
        let (cx, cy) = (sx / n as f64, sy / n as f64);
        (cx, cy, format!("the centroid at ({}, {}) um", fmt(cx), fmt(cy)))
    };
    let mean = pts.iter().map(|p| (p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sum::<f64>() / n as f64;
    let rms = mean.sqrt();
    let mut found = format!("{} about {about}, {n} rays equally weighted", beside(rms, r.least, r.most, "um"));
    // The Airy radius, 1.22 x wavelength x f number, is shown beside the spot and is never the limit.
    let f: Vec<&Row> = named(rows, "f number").into_iter().filter(|x| x.unit.trim().is_empty() && x.value > 0. && x.value.is_finite()).collect();
    if let [x] = f.as_slice() {
        found += &format!("; the Airy radius is {} (1.22 x {} um x f/{}), shown beside it and not the limit", text(1.22 * wl / 1000. * x.value, "um"), fmt(wl / 1000.), fmt(x.value));
    }
    decide(rms, rms, r, found, String::new())
}

// ---------------------------------------------------------------- encircled energy

/// The energy of one row, in percent.
fn percent_of(r: &Row) -> Result<f64, String> {
    let u = r.unit.trim().to_lowercase();
    let v = match u.as_str() {
        "" => {
            if r.value > 1. {
                return Err(format!("the energy {} (line {}) has no unit and is above 1; a bare number is a fraction, so write % in the unit column if it is a percent", fmt(r.value), r.line));
            }
            r.value * 100.
        }
        "%" | "percent" => r.value,
        _ => return Err(format!("the unit \"{}\" of the energy (line {}) is not one for an energy fraction: it has none, or %", r.unit.trim(), r.line)),
    };
    if (0. ..=100. + 1e-9).contains(&v) { Ok(v) } else { Err(format!("an encircled energy of {} (line {}) is not possible: it lies from 0 to 100 %", fmt(r.value), r.line)) }
}

fn encircled(radius: f64, rshown: &str, at: &Pt, shown: &str, wl: Option<f64>, r: &Req, rows: &[Row]) -> Out {
    let mine = named(rows, "encircled energy");
    if mine.is_empty() {
        return no("no \"encircled energy\" in the measured file: it needs the radius column, with its unit, on each row");
    }
    if let Some(w) = cut_in(&mine) {
        return no(w);
    }
    let mut pts: Vec<(f64, f64, usize)> = vec![];
    let mut others: Vec<f64> = vec![];
    for x in mine {
        if !at_pt(x, at) {
            continue;
        }
        let w = match row_wl(x) {
            Ok(w) => w,
            Err(e) => return no(e),
        };
        match (wl, w) {
            (Some(a), Some(b)) if same(a, b) => {}
            (None, None) => {}
            (_, Some(b)) => {
                others.push(b);
                continue;
            }
            (Some(_), None) => continue,
        }
        let rv = match Val::parse(x.col("radius")).filter(|v| v.v > 0.) {
            Some(v) if len_k(&v.raw).is_some() => v.v * len_k(&v.raw).unwrap_or(1.),
            Some(v) if v.raw.is_empty() => return no(format!("the radius (line {}) has no unit; the radius unit is always written, such as 10 um", x.line)),
            _ => return no(format!("the radius \"{}\" (line {}) is not a length above 0 with its unit, such as 10 um", x.col("radius"), x.line)),
        };
        let e = match percent_of(x) {
            Ok(e) => e,
            Err(e) => return no(e),
        };
        if let Some(p) = pts.iter().find(|p| same(p.0, rv)) {
            return no(format!("the radius {} appears twice (line {} and line {}); a repeated radius is not counted twice", fmt(rv), p.2, x.line));
        }
        pts.push((rv, e, x.line));
    }
    if pts.is_empty() {
        return no(match (wl, others.is_empty()) {
            (None, false) => format!("the file has encircled energy at {shown} for {} nm only, and the spec names no wavelength; name one, such as 550 nm, before the limit. A polychromatic row has no wavelength", list(others)),
            (Some(w), _) => format!("no encircled energy at {shown} and {} nm{}", fmt(w), if others.is_empty() { String::new() } else { format!("; the file has {} nm", list(others)) }),
            _ => format!("no encircled energy at {shown}"),
        });
    }
    pts.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(w) = pts.windows(2).find(|w| w[1].1 + 1e-9 < w[0].1) {
        return no(format!("the energy falls from {} % (line {}) to {} % (line {}) while the radius grows: that is no encircled energy, which only rises", fmt(w[0].1), w[0].2, fmt(w[1].1), w[1].2));
    }
    if let Some(p) = pts.iter().find(|p| same(p.0, radius)) {
        return decide(p.1, p.1, r, format!("{} at radius {rshown}", beside(p.1, r.least, r.most, "%")), String::new());
    }
    let below = pts.iter().rfind(|p| p.0 < radius);
    let above = pts.iter().find(|p| p.0 > radius);
    let (lo, hi) = (below.map_or(0., |p| p.1), above.map_or(100., |p| p.1));
    let (low, high) = (beside(lo, r.least, r.most, "%"), beside(hi, r.least, r.most, "%"));
    let how = format!("radius {rshown} was not measured; the energy only rises with the radius, so it lies between {low} (at {}) and {high} (at {}), not interpolated", below.map_or("radius 0".into(), |p| format!("{} mm", fmt(p.0))), above.map_or("any radius, 100 % at most".into(), |p| format!("{} mm", fmt(p.0))));
    decide(lo, hi, r, format!("between {low} and {high}, {how}"), how)
}

// ---------------------------------------------------------------- chromatic aberration

/// The difference of the two named ends is what the spec asks. The colours measured between them can lie further apart than the
/// ends do (an achromat brings the ends together and leaves the middle out), so a difference that holds is only said to hold
/// when the measured colours between them hold too.
fn between_too(ends: Out, a: f64, b: f64, all: &[(f64, f64)], r: &Req, u: &str) -> Out {
    let (low, high) = (a.min(b), a.max(b));
    let inner: Vec<&(f64, f64)> = all.iter().filter(|p| p.0 > low && p.0 < high && !same(p.0, low) && !same(p.0, high)).collect();
    if inner.is_empty() {
        return Out { found: format!("{}; no wavelength between them was measured", ends.found), ..ends };
    }
    let whole = || all.iter().filter(|p| ge(p.0, low) && le(p.0, high));
    let (Some(least), Some(most)) = (whole().min_by(|p, q| p.1.total_cmp(&q.1)), whole().max_by(|p, q| p.1.total_cmp(&q.1))) else { return ends };
    let spread = most.1 - least.1;
    if matches!(ends.ans, Answer::Held) && span(spread, spread, r) != Some(true) {
        return no(format!("the two named wavelengths hold ({}), but the measured wavelengths between them do not: {} {u} between {} nm and {} nm. Name those two in the spec to have them judged", ends.found, fmt(spread), fmt(least.0), fmt(most.0)));
    }
    Out { found: format!("{}; over all {} measured wavelengths from {} to {} nm the spread is {} {u}", ends.found, inner.len() + 2, fmt(low), fmt(high), fmt(spread)), ..ends }
}

fn lateral(at: &Pt, shown: &str, a: f64, b: f64, r: &Req, rows: &[Row]) -> Out {
    let mine = named(rows, "chief ray height");
    if mine.is_empty() {
        return no("no \"chief ray height\" in the measured file: lateral chromatic aberration is the height at one wavelength minus the height at the other, so it needs a row for each, with a wavelength");
    }
    if let Some(w) = cut_in(&mine) {
        return no(w);
    }
    let mut seen = vec![];
    let mut at_wl = |want: f64| -> Result<f64, String> {
        let mut hit: Vec<&Row> = vec![];
        for x in &mine {
            if at_pt(x, at) {
                if let Some(w) = row_wl(x)? {
                    seen.push(w);
                    if same(w, want) {
                        hit.push(*x);
                    }
                }
            }
        }
        match hit.as_slice() {
            [x] => length_of(x, 1e-3, "chief ray height"),
            [] => Err(String::new()),
            [p, q, ..] => Err(format!("the chief ray height at {} nm is given twice (line {} and line {})", fmt(want), p.line, q.line)),
        }
    };
    let (ha, hb) = (at_wl(a), at_wl(b));
    for (h, w) in [(&ha, a), (&hb, b)] {
        match h {
            Err(e) if e.is_empty() => return no(format!("no chief ray height at {shown} and {} nm; the file has {} nm there. A wavelength of the spec that is not in the data is not guessed", fmt(w), if seen.is_empty() { "no wavelength".into() } else { list(seen) })),
            Err(e) => return no(e.clone()),
            _ => {}
        }
    }
    let (Ok(ha), Ok(hb)) = (ha, hb) else { return no("the heights could not be read") };
    let mut all = vec![];
    for x in mine.iter().filter(|x| at_pt(x, at)) {
        match (row_wl(x), length_of(x, 1e-3, "chief ray height")) {
            (Ok(Some(w)), Ok(h)) => all.push((w, h)),
            (Ok(None), _) => {}
            (Err(e), _) | (_, Err(e)) => return no(e),
        }
    }
    let x = hb - ha;
    let ends = decide(x.abs(), x.abs(), r, format!("{} um, the height at {} nm minus the height at {} nm ({} um and {} um); its size {} is held", signed(x), fmt(b), fmt(a), fmt(hb), fmt(ha), fmt(x.abs())), String::new());
    between_too(ends, a, b, &all, r, "um")
}

/// The focus position over one axis: (axis value, position in mm, line), sorted. The other axis must be one value.
fn series(rows: &[Row], axis: Axis, other: Option<f64>) -> Result<Vec<(f64, f64, usize)>, String> {
    let mine = named(rows, "focus position");
    if mine.is_empty() {
        return Err("no \"focus position\" in the measured file: it needs one row for each wavelength or temperature, with its unit, and the focus position in mm as the value".into());
    }
    if let Some(w) = cut_in(&mine) {
        return Err(w);
    }
    let (name, other_name) = if axis == Axis::Wavelength { ("wavelength", "temperature") } else { ("temperature", "wavelength") };
    let mut cand: Vec<(&Row, f64, Option<f64>)> = vec![];
    for x in mine {
        let (own, oth) = if axis == Axis::Wavelength { (row_wl(x)?, row_temp(x)?) } else { (row_temp(x)?, row_wl(x)?) };
        if let Some(v) = own {
            cand.push((x, v, oth));
        }
    }
    if cand.is_empty() {
        return Err(format!("the focus position rows have no {name} (the {name} column is empty), so there is no shift over {name}"));
    }
    match other {
        Some(o) => cand.retain(|c| c.2.is_some_and(|v| same(v, o))),
        None => {
            let vals: Vec<f64> = cand.iter().filter_map(|c| c.2).collect();
            let mixed = vals.len() != cand.len() && !vals.is_empty();
            let mut d = vals.clone();
            d.sort_by(f64::total_cmp);
            d.dedup_by(|a, b| same(*a, *b));
            if mixed || d.len() > 1 {
                return Err(format!("the focus position rows are at more than one {other_name} ({}), so a shift over {name} would mix them; say which with a last cell such as {}", if mixed { "some rows have none".to_string() } else { list(vals) }, if axis == Axis::Wavelength { "at 20 C" } else { "at 550 nm" }));
            }
        }
    }
    if cand.is_empty() {
        return Err(format!("no focus position row has that {other_name}"));
    }
    let mut out: Vec<(f64, f64, usize)> = vec![];
    for (x, v, _) in cand {
        let z = length_of(x, 1., "focus position")?;
        if let Some(p) = out.iter().find(|p| same(p.0, v)) {
            // The same measurement listed in a wavelength sweep and in a temperature sweep changes no answer; another number does.
            if same(p.1, z) {
                continue;
            }
            return Err(format!("the focus position at {} is given twice with two numbers (line {} and line {}); the file must say which one counts", fmt(v), p.2, x.line));
        }
        out.push((v, z, x.line));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

fn longitudinal(a: f64, b: f64, other: Option<f64>, r: &Req, rows: &[Row]) -> Out {
    let s = match series(rows, Axis::Wavelength, other) {
        Ok(s) => s,
        Err(e) => return no(e),
    };
    let at = |w: f64| s.iter().find(|p| same(p.0, w));
    let (Some(pa), Some(pb)) = (at(a), at(b)) else {
        let missing = if at(a).is_none() { a } else { b };
        return no(format!("no focus position at {} nm; the file has {} nm. A wavelength of the spec that is not in the data is not guessed", fmt(missing), list(s.iter().map(|p| p.0).collect())));
    };
    let x = pb.1 - pa.1;
    let ends = decide(x.abs(), x.abs(), r, format!("{} mm, the focus at {} nm minus the focus at {} nm ({} mm and {} mm); its size {} is held", signed(x), fmt(b), fmt(a), fmt(pb.1), fmt(pa.1), fmt(x.abs())), String::new());
    between_too(ends, a, b, &s.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>(), r, "mm")
}

// ---------------------------------------------------------------- focus shift

fn shift(axis: Axis, reference: f64, from: f64, to: f64, other: Option<f64>, size: bool, r: &Req, rows: &[Row]) -> Out {
    let s = match series(rows, axis, other) {
        Ok(s) => s,
        Err(e) => return no(e),
    };
    let u = if axis == Axis::Wavelength { "nm" } else { "°C" };
    let Some(zr) = s.iter().find(|p| same(p.0, reference)).map(|p| p.1) else {
        return no(format!("no focus position at the reference {} {u}; the file has {}. The shift is counted from it, so it must be measured", fmt(reference), list(s.iter().map(|p| p.0).collect())));
    };
    let inside: Vec<&(f64, f64, usize)> = s.iter().filter(|p| ge(p.0, from) && le(p.0, to)).collect();
    if inside.is_empty() {
        return no(format!("no focus position between {} and {} {u}; the file has {}", fmt(from), fmt(to), list(s.iter().map(|p| p.0).collect())));
    }
    let judged = |sh: f64| if size { sh.abs() } else { sh };
    let mut worst: Option<(f64, f64, f64)> = None;
    for p in &inside {
        let sh = p.1 - zr;
        let j = judged(sh);
        if worst.is_none_or(|w| margin(r, j) < margin(r, w.0)) {
            worst = Some((j, sh, p.0));
        }
    }
    let Some((j, sh, at)) = worst else { return no("no focus position in the range") };
    let found = format!("worst {} mm at {} {u}, counted from the reference {} {u}, over {} measured {} from {} to {} {u}; between them it is not measured", signed(sh), fmt(at), fmt(reference), inside.len(), if inside.len() == 1 { "point" } else { "points" }, fmt(from), fmt(to));
    let fails = span(j, j, r) == Some(false);
    let (has_from, has_to) = (inside.iter().any(|p| same(p.0, from)), inside.iter().any(|p| same(p.0, to)));
    if !fails && !(has_from && has_to) {
        return no(format!("the range {} to {} {u} is not covered to its edge: {}; the points that were measured hold, but the rest is not measured", fmt(from), fmt(to), if !has_from && !has_to { "neither end was measured".into() } else if !has_from { format!("{} {u} was not measured", fmt(from)) } else { format!("{} {u} was not measured", fmt(to)) }));
    }
    if !fails && !inside.iter().any(|p| !same(p.0, from) && !same(p.0, to)) {
        return no(format!("only the two ends of the range were measured ({} and {} {u}); they hold, but the focus between them can lie further away than at both. Measure at least one point between", fmt(from), fmt(to)));
    }
    let places: Vec<f64> = s.iter().map(|p| p.0).collect();
    if let Some((a, b, step)) = lost_part(&places, from, to).filter(|_| !fails) {
        return no(lost_words(&fmt(a), &format!("{} {u}", fmt(b)), &format!("{} {u}", fmt(step))));
    }
    Out { ans: if fails { Answer::Crossed } else { Answer::Held }, value: Some(j), found }
}

// ---------------------------------------------------------------- field curvature and astigmatism

fn curvature(astig: bool, from: &Val, to: &Val, r: &Req, rows: &[Row]) -> Out {
    let mine = named(rows, "field curvature");
    if mine.is_empty() {
        return no("no \"field curvature\" in the measured file: it needs the sagittal and the tangential focus at each field, one row each, with the orientation column (S or T) and the focus in mm");
    }
    if let Some(w) = cut_in(&mine) {
        return no(w);
    }
    // (field in its base unit, how it is shown, sagittal, tangential), in mm.
    let mut at: Vec<(f64, String, Option<f64>, Option<f64>)> = vec![];
    for x in mine {
        let Some(f) = &x.field else { return no(format!("line {} has no field number: a range of fields needs numbers, and a point label cannot be placed in it", x.line)) };
        if !f.known() || f.kind() != from.kind() {
            return no(format!("the field \"{}\" (line {}) is in another unit than the spec's \"{}\"; no conversion is made", f.show(), x.line, to.show()));
        }
        if !(ge(f.base(), from.base()) && le(f.base(), to.base())) {
            continue;
        }
        let Some(o) = x.orient else { return no(format!("line {} has no orientation: write sagittal (S) or tangential (T) in the orientation column; one of the two never answers for both", x.line)) };
        let z = match length_of(x, 1., "focus") {
            Ok(z) => z,
            Err(e) => return no(e),
        };
        let i = match at.iter().position(|a| same(a.0, f.base())) {
            Some(i) => i,
            None => {
                at.push((f.base(), f.show(), None, None));
                at.len() - 1
            }
        };
        let slot = if o == Orient::Sagittal { &mut at[i].2 } else { &mut at[i].3 };
        if slot.replace(z).is_some() {
            return no(format!("the {} focus at field {} appears twice (line {}); a repeat is not counted twice", o.name(), f.show(), x.line));
        }
    }
    if at.is_empty() {
        return no(format!("no measured field lies between {} and {}", fmt(from.v), to.show()));
    }
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Each number that can be worked out: its size, how to say it, and where.
    let mut items: Vec<(f64, String)> = vec![];
    let mut missing: Vec<String> = vec![];
    for (_, shown, s, t) in &at {
        if astig {
            if let (Some(s), Some(t)) = (s, t) {
                items.push(((t - s).abs(), format!("{} mm at field {shown} (tangential {} minus sagittal {})", signed(t - s), fmt(*t), fmt(*s))));
            }
        } else {
            if let Some(s) = s {
                items.push((s.abs(), format!("{} mm sagittal at field {shown}", signed(*s))));
            }
            if let Some(t) = t {
                items.push((t.abs(), format!("{} mm tangential at field {shown}", signed(*t))));
            }
        }
        match (s, t) {
            (Some(_), None) => missing.push(format!("only the sagittal focus was measured at field {shown}")),
            (None, Some(_)) => missing.push(format!("only the tangential focus was measured at field {shown}")),
            _ => {}
        }
    }
    let worst = items.iter().min_by(|a, b| margin(r, a.0).total_cmp(&margin(r, b.0)));
    let fails = items.iter().any(|i| span(i.0, i.0, r) == Some(false));
    if let (Some(w), true) = (worst, fails) {
        return Out { ans: Answer::Crossed, value: Some(w.0), found: format!("worst {}, size {} held; over {} measured fields", w.1, fmt(w.0), at.len()) };
    }
    if !missing.is_empty() {
        return no(format!("{}; one of the two never answers for both, so the ones that were measured are not the whole answer", missing.join("; ")));
    }
    let (has_from, has_to) = (at.iter().any(|a| same(a.0, from.base())), at.iter().any(|a| same(a.0, to.base())));
    if !(has_from && has_to) {
        return no(format!("the field range {} to {} is not covered to its edge: {}; the fields that were measured hold, the rest is not measured", fmt(from.v), to.show(), if !has_from && !has_to { "neither end was measured".to_string() } else if !has_from { format!("{} was not measured", fmt(from.v)) } else { format!("{} was not measured", to.show()) }));
    }
    if at.len() < 3 {
        return no(format!("only the two ends of the field range were measured ({} and {}); they hold, but the curve between them can bend further than at both. Measure at least one field between", fmt(from.v), to.show()));
    }
    let places: Vec<f64> = at.iter().map(|a| a.0).collect();
    if let Some((a, b, _)) = lost_part(&places, from.base(), to.base()) {
        let name = |v: f64| at.iter().find(|p| same(p.0, v)).map_or(fmt(v), |p| p.1.clone());
        return no(format!("no field is measured between {} and {}, a longer step than the others; the fields that were measured hold, but the curve can bend further in that part", name(a), name(b)));
    }
    let Some(w) = worst else { return no("nothing to judge") };
    Out { ans: Answer::Held, value: Some(w.0), found: format!("worst {}, size {} held; over {} measured fields from {} to {}; between them it is not measured", w.1, fmt(w.0), at.len(), fmt(from.v), to.show()) }
}

// ---------------------------------------------------------------- through-focus MTF

/// The curve at one point and one orientation: (defocus in mm, MTF, line).
fn curve(rows: &[&Row]) -> Result<Vec<(f64, f64, usize)>, String> {
    let mut out: Vec<(f64, f64, usize)> = vec![];
    for x in rows {
        let d = Val::parse(x.col("defocus")).filter(|v| len_k(&v.raw).is_some()).map(|v| v.v * len_k(&v.raw).unwrap_or(1.));
        let Some(d) = d else { return Err(format!("the defocus \"{}\" (line {}) is not a length with its unit, such as -0.05 mm", x.col("defocus"), x.line)) };
        let m = match x.unit.trim() {
            "" => x.value,
            "%" => x.value / 100.,
            u => return Err(format!("the unit \"{u}\" of the MTF (line {}) is not one for it: it has none, or %", x.line)),
        };
        if !(0. ..=1. + 1e-9).contains(&m) || (x.unit.trim().is_empty() && x.value > 1.) {
            return Err(format!("an MTF of {} (line {}) is not possible: it lies from 0 to 1; a percent needs % in the unit column", fmt(x.value), x.line));
        }
        if let Some(p) = out.iter().find(|p| same(p.0, d)) {
            return Err(format!("the defocus {} mm appears twice (line {} and line {}); a repeat is not counted twice", fmt(d), p.2, x.line));
        }
        out.push((d, m, x.line));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    Ok(out)
}

/// The first and last index of the highest MTF, when the curve has one peak.
fn peak(c: &[(f64, f64, usize)]) -> Result<(usize, usize), String> {
    if c.len() < 3 {
        return Err(format!("{} points are measured through focus; a peak needs at least 3", c.len()));
    }
    let top = c.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    let idx: Vec<usize> = (0..c.len()).filter(|i| same(c[*i].1, top)).collect();
    let (a, z) = (idx[0], idx[idx.len() - 1]);
    let rises = (1..=a).all(|i| c[i].1 >= c[i - 1].1 - 1e-12);
    let flat = (a..=z).all(|i| same(c[i].1, top));
    let falls = (z + 1..c.len()).all(|i| c[i].1 <= c[i - 1].1 + 1e-12);
    if !(rises && flat && falls) {
        return Err("the curve has more than one peak, or a dip beside its top: where the best focus lies, and how wide the region above the limit is, cannot be said from it".into());
    }
    Ok((a, z))
}

fn best_one(c: &[(f64, f64, usize)], r: &Req) -> Out {
    let (a, z) = match peak(c) {
        Ok(p) => p,
        Err(e) => return no(e),
    };
    if a == 0 || z == c.len() - 1 {
        return no(format!("the highest MTF {} is at the edge of the data, at {} mm: the best focus lies at or beyond it, so measure further out", fmt(c[a].1), fmt(c[a].0)));
    }
    let (lo, hi) = (c[a - 1].0, c[z + 1].0);
    let found = format!("best focus between {} and {} mm, the samples beside the highest MTF {} at {} mm; not interpolated", fmt(lo), fmt(hi), fmt(c[a].1), fmt(c[a].0));
    let open = format!("the best focus lies between {} and {} mm (the samples beside the highest MTF {}), and the limit cuts through that: measure it finer", fmt(lo), fmt(hi), fmt(c[a].1));
    let mut o = decide(lo, hi, r, found, open);
    if o.value.is_some() {
        o.value = Some(c[a].0);
    }
    o
}

fn depth_one(c: &[(f64, f64, usize)], level: f64, r: &Req) -> Out {
    let (a, z) = match peak(c) {
        Ok(p) => p,
        Err(e) => return no(e),
    };
    // The samples at or above the level around the peak: at least this wide. The first sample under it on each side: at most as wide as that.
    let (mut i0, mut i1) = (a, z);
    let empty = !ge(c[a].1, level);
    if !empty {
        while i0 > 0 && ge(c[i0 - 1].1, level) {
            i0 -= 1;
        }
        while i1 + 1 < c.len() && ge(c[i1 + 1].1, level) {
            i1 += 1;
        }
    }
    let (lo, hi) = if empty {
        (0., if a > 0 && z + 1 < c.len() { c[z + 1].0 - c[a - 1].0 } else { f64::INFINITY })
    } else {
        (c[i1].0 - c[i0].0, if i0 > 0 && i1 + 1 < c.len() { c[i1 + 1].0 - c[i0 - 1].0 } else { f64::INFINITY })
    };
    let bounded = hi.is_finite();
    let at = format!("MTF {}", fmt(level));
    let open = format!("at {at} the depth of focus is at least {} mm{}; the limit lies between, so it is not said. {}", fmt(lo), if bounded { format!(" and at most {} mm", fmt(hi)) } else { String::new() }, if bounded { "Measure finer to close it" } else { "The curve does not fall below the limit on both sides inside the data, so only a lower bound exists: measure further out" });
    let Some(ok) = span(lo, hi, r) else { return no(open) };
    // Say only the bound that decided, so the words do not change when samples far away are cut off.
    let by_hi = !ok && r.least.is_some_and(|l| !ge(hi, l));
    let by_lo = !ok && !by_hi;
    let (text_, value) = if by_hi {
        (format!("at most {} mm at {at}, the first samples under it on each side", fmt(hi)), hi)
    } else if by_lo {
        (format!("at least {} mm at {at}, the samples at or above it", fmt(lo)), lo)
    } else {
        match (r.least.is_some(), r.most.is_some()) {
            (true, false) => (format!("at least {} mm at {at}, the samples at or above it, which is enough", fmt(lo)), lo),
            (false, true) => (format!("at most {} mm at {at}, the first samples under it on each side, which is enough", fmt(hi)), hi),
            _ => (format!("between {} and {} mm at {at}", fmt(lo), fmt(hi)), if margin(r, lo) < margin(r, hi) { lo } else { hi }),
        }
    };
    Out { ans: if ok { Answer::Held } else { Answer::Crossed }, value: Some(value), found: text_ }
}

/// The curve without the one or two samples that stand alone beyond a long step at either end: a person who sweeps finely round the focus often
/// adds one far out. They are not needed, and the curve reads as if they had not been measured.
fn without_lone_ends(c: &[(f64, f64, usize)]) -> &[(f64, f64, usize)] {
    let mut c = c;
    loop {
        let places: Vec<f64> = c.iter().map(|p| p.0).collect();
        let Some((from, _, _)) = lost_part(&places, f64::NEG_INFINITY, f64::INFINITY) else { return c };
        let before = places.iter().filter(|x| **x <= from).count();
        if before <= 2 {
            c = &c[before..];
        } else if places.len() - before <= 2 {
            c = &c[..before];
        } else {
            return c;
        }
    }
}

fn through(freq: &Val, at: &Pt, shown: &str, orient: Option<Orient>, depth: Option<f64>, r: &Req, rows: &[Row]) -> Out {
    let mine = named(rows, "through focus mtf");
    if mine.is_empty() {
        return no("no \"through focus mtf\" in the measured file: it needs one row for each defocus, with the defocus column (a length with its unit), the frequency and the field");
    }
    if let Some(w) = cut_in(&mine) {
        return no(w);
    }
    let sel: Vec<&Row> = mine.into_iter().filter(|x| at_pt(x, at) && x.freq.as_ref().is_some_and(|f| f.kind() == freq.kind() && same(f.base(), freq.base()))).collect();
    if sel.is_empty() {
        return no(format!("no through-focus MTF at {} and {shown}; not interpolated", freq.show()));
    }
    let kinds: Vec<Option<Orient>> = {
        let mut k: Vec<Option<Orient>> = vec![];
        for x in &sel {
            if orient.is_none_or(|o| x.orient == Some(o)) && !k.contains(&x.orient) {
                k.push(x.orient);
            }
        }
        k
    };
    if kinds.is_empty() {
        return no(format!("no {} through-focus curve at {} and {shown}", orient.map_or("", |o| o.name()), freq.show()));
    }
    if kinds.len() > 1 && kinds.contains(&None) {
        return no("some through-focus rows name an orientation and some do not, so the curves cannot be told apart");
    }
    let mut parts: Vec<(String, Out)> = vec![];
    for k in &kinds {
        let group: Vec<&Row> = sel.iter().copied().filter(|x| orient.is_none_or(|o| x.orient == Some(o)) && x.orient == *k).collect();
        let c = match curve(&group) {
            Ok(c) => c,
            Err(e) => return no(e),
        };
        let judged = |c: &[(f64, f64, usize)]| match depth {
            None => best_one(c, r),
            Some(l) => depth_one(c, l, r),
        };
        let mut o = judged(&c);
        // A dip or a second peak in a part that was lost is not seen.
        let places: Vec<f64> = c.iter().map(|p| p.0).collect();
        if let Some((a, b, step)) = lost_part(&places, f64::NEG_INFINITY, f64::INFINITY).filter(|_| o.ans == Answer::Held) {
            let core = without_lone_ends(&c);
            let near: Vec<f64> = core.iter().map(|p| p.0).collect();
            let whole = lost_part(&near, f64::NEG_INFINITY, f64::INFINITY).is_none();
            let alone = judged(core);
            o = if whole && alone.ans == Answer::Held { alone } else { no(lost_words(&fmt(a), &format!("{} mm", fmt(b)), &format!("{} mm", fmt(step)))) };
        }
        parts.push((k.map_or(String::new(), |o| o.name().to_string()), o));
    }
    // A spec that names no orientation needs both curves; one alone cannot hold for the other.
    if orient.is_none() && kinds.len() == 1 && kinds[0].is_some() {
        let one = kinds[0].map_or("", |o| o.name());
        let other = if kinds[0] == Some(Orient::Tangential) { "sagittal" } else { "tangential" };
        let o = parts.remove(0).1;
        return if o.ans == Answer::Crossed { o } else { no(format!("only the {one} through-focus curve was measured. The spec names no orientation, so the {other} one must hold too; if one is enough, name it in the spec line")) };
    }
    combine(parts, r, "")
}

// ---------------------------------------------------------------- binocular alignment

fn binocular(vertical: bool, size: bool, r: &Req, rows: &[Row]) -> Out {
    let q = if vertical { "vertical alignment" } else { "rotation alignment" };
    let mine = named(rows, q);
    if mine.is_empty() {
        return no(format!("no \"{q}\" in the measured file: it needs one row for each eye, with the eye column (left or right) and an angle with its unit"));
    }
    if let Some(w) = cut_in(&mine) {
        return no(w);
    }
    // The left eye at one field point and the right eye at another give no error between the eyes.
    let one_place = |a: &Row, b: &Row| match (row_pt(a), row_pt(b)) {
        (None, None) => true,
        (Some(p), Some(q)) => same_point(&p, &q),
        _ => false,
    };
    if let Some(x) = mine.iter().find(|x| !one_place(x, mine[0])) {
        return no(format!("the {q} on line {} and on line {} are not at the same field point, so they give no error between the eyes", mine[0].line, x.line));
    }
    let mut eyes: [Option<(f64, usize)>; 2] = [None, None];
    for x in mine {
        let i = match norm(x.col("eye")).as_str() {
            "left" | "l" => 0,
            "right" | "r" => 1,
            "" => return no(format!("line {} has no eye: write left or right in the eye column", x.line)),
            e => return no(format!("the eye \"{e}\" (line {}) is neither left nor right", x.line)),
        };
        let u = x.unit.trim();
        let v = match unit(u) {
            Some((Dim::Angle, k)) => x.value * k,
            _ if u.is_empty() => return no(format!("the {q} (line {}) has no unit: write deg, arcmin or mrad", x.line)),
            _ => return no(format!("the unit \"{u}\" of the {q} (line {}) is not an angle", x.line)),
        };
        if let Some(p) = eyes[i] {
            return no(format!("the {} eye has its {q} twice (line {} and line {}); the file must say which one counts", if i == 0 { "left" } else { "right" }, p.1, x.line));
        }
        eyes[i] = Some((v, x.line));
    }
    let (Some(l), Some(rt)) = (eyes[0], eyes[1]) else {
        let (have, lack) = if eyes[0].is_some() { ("left", "right") } else { ("right", "left") };
        return no(format!("only the {have} eye has a {q}; the {lack} eye is missing, and an error between the eyes needs both"));
    };
    let e = rt.0 - l.0;
    let j = if size { e.abs() } else { e };
    let shown = beside(j, r.least, r.most, "°");
    let sign = if e >= 0. { "+" } else if size { "-" } else { "" };
    let found = format!("{sign}{shown} (right eye {}{} minus left eye {}{}){}", if rt.0 < 0. { "-" } else { "" }, text(rt.0.abs(), "°"), if l.0 < 0. { "-" } else { "" }, text(l.0.abs(), "°"), if size { format!(", size {shown} held") } else { String::new() });
    decide(j, j, r, found, String::new())
}

// ---------------------------------------------------------------- parts and the verdict

/// One answer from the answers of several parts, orientations or curves: any FAIL fails, any open one is open, and all must hold.
fn combine(mut parts: Vec<(String, Out)>, r: &Req, label: &str) -> Out {
    if parts.len() == 1 && parts[0].0.is_empty() {
        return parts.remove(0).1;
    }
    let tag = |n: &str| if n.is_empty() { String::new() } else { format!("{label}{n}: ") };
    let nearest = |want: Answer| (0..parts.len()).filter(|i| parts[*i].1.ans == want).min_by(|a, b| {
        let left = |i: usize| parts[i].1.value.map_or(f64::INFINITY, |x| room(x, r.least, r.most));
        left(*a).total_cmp(&left(*b))
    });
    let kind = if label.is_empty() { "curves" } else { "parts" };
    // The words of the ones that have an answer, with the one that decides first.
    let judged = |first: usize| {
        let known: Vec<usize> = (0..parts.len()).filter(|i| !matches!(parts[*i].1.ans, Answer::NotChecked(_))).collect();
        let at = known.iter().position(|i| *i == first).unwrap_or(0);
        deciding_first(at, &known.iter().map(|i| (tag(&parts[*i].0).trim_end_matches(": ").to_string(), parts[*i].1.found.clone())).collect::<Vec<_>>(), known.len(), kind)
    };
    if let Some(i) = nearest(Answer::Crossed) {
        return Out { ans: Answer::Crossed, value: parts[i].1.value, found: judged(i) };
    }
    let open: Vec<String> = parts.iter().filter_map(|p| if let Answer::NotChecked(w) = &p.1.ans { Some(format!("{}{w}", tag(&p.0))) } else { None }).collect();
    let held = nearest(Answer::Held);
    if !open.is_empty() {
        return no(format!("{}{}", open.join("; "), held.map_or(String::new(), |i| format!(". What was checked holds: {}", judged(i)))));
    }
    Out { ans: Answer::Held, value: held.and_then(|i| parts[i].1.value), found: held.map_or(String::new(), judged) }
}

/// The columns that a job does not read itself. Rows under different conditions are no one curve, spot or difference, so nothing is
/// judged from a mix of them. One condition for all is named beside the result, as the other lines of `wave check` do.
fn conditions(j: &Job, rows: &[Row]) -> Result<String, String> {
    let (names, at, freq, own): (Vec<&str>, Option<&Pt>, Option<&Val>, Vec<&str>) = match j {
        Job::Spot { at, .. } => (vec!["spot x", "spot y", "chief ray x", "chief ray y"], Some(at), None, vec!["wavelength"]),
        Job::Encircled { at, .. } => (vec!["encircled energy"], Some(at), None, vec!["wavelength"]),
        Job::Lateral { at, .. } => (vec!["chief ray height"], Some(at), None, vec!["wavelength"]),
        Job::Longitudinal { .. } | Job::Shift { .. } => (vec!["focus position"], None, None, vec!["wavelength", "temperature"]),
        Job::Curvature { .. } | Job::Astigmatism { .. } => (vec!["field curvature"], None, None, vec![]),
        Job::Best { freq, at, .. } | Job::Depth { freq, at, .. } => (vec!["through focus mtf"], Some(at), Some(freq), vec!["defocus"]),
        Job::Binocular { vertical, .. } => (vec![if *vertical { "vertical alignment" } else { "rotation alignment" }], None, None, vec!["eye"]),
    };
    let mine: Vec<&Row> = rows.iter().filter(|x| names.iter().any(|n| *n == x.name) && at.is_none_or(|p| at_pt(x, p)) && freq.is_none_or(|w| x.freq.as_ref().is_some_and(|f| f.kind() == w.kind() && same(f.base(), w.base())))).collect();
    // The job itself says that the file may be cut.
    if mine.iter().any(|x| x.cut) {
        return Ok(String::new());
    }
    if let Some(x) = mine.iter().find(|x| !own.contains(&"eye") && !x.col("eye").trim().is_empty()) {
        return Err(format!("line {} names an eye, and this requirement is not judged eye by eye; give each eye its own name in the part column (left on one, right on the other) and leave the eye column empty", x.line));
    }
    if let Some(x) = mine.iter().find(|x| !own.contains(&"defocus") && super::out_of_focus(x)) {
        return Err(format!("line {} was measured at a defocus of {}, and the spec asks for the value in focus; keep only the rows in focus (0 mm or an empty cell)", x.line, x.col("defocus").trim()));
    }
    let mut said = vec![];
    for k in ["wavelength", "temperature"] {
        if own.contains(&k) {
            continue;
        }
        let mut seen: Vec<String> = vec![];
        for x in &mine {
            let c = x.col(k).trim();
            let (v, u) = if k == "wavelength" { (nm(c), "nm") } else { (temp(c), "°C") };
            let one = v.map_or_else(|| c.to_lowercase(), |v| format!("{} {u}", fmt(v)));
            if !seen.contains(&one) {
                seen.push(one);
            }
        }
        if seen.len() > 1 {
            return Err(format!("the rows are at more than one {k} ({}), and the spec does not say which; keep the rows of one", seen.iter().map(|s| if s.is_empty() { "none given" } else { s.as_str() }).collect::<Vec<_>>().join(", ")));
        }
        said.extend(seen.into_iter().filter(|s| !s.is_empty()).map(|s| format!("{k} {s}")));
    }
    Ok(if said.is_empty() { String::new() } else { format!(", measured at {}, which the spec does not ask for", said.join(" and ")) })
}

fn core(j: &Job, r: &Req, rows: &[Row]) -> Out {
    let said = match conditions(j, rows) {
        Ok(s) => s,
        Err(e) => return no(e),
    };
    let mut o = work_out(j, r, rows);
    if !matches!(o.ans, Answer::NotChecked(_)) {
        o.found.push_str(&said);
    }
    o
}

fn work_out(j: &Job, r: &Req, rows: &[Row]) -> Out {
    match j {
        Job::Spot { at, shown, wl, chief, rays } => spot(at, shown, *wl, *chief, *rays, r, rows),
        Job::Encircled { radius, rshown, at, shown, wl } => encircled(*radius, rshown, at, shown, *wl, r, rows),
        Job::Lateral { at, shown, a, b } => lateral(at, shown, *a, *b, r, rows),
        Job::Longitudinal { a, b, other } => longitudinal(*a, *b, *other, r, rows),
        Job::Curvature { from, to } => curvature(false, from, to, r, rows),
        Job::Astigmatism { from, to } => curvature(true, from, to, r, rows),
        Job::Best { freq, at, shown, orient } => through(freq, at, shown, *orient, None, r, rows),
        Job::Depth { freq, at, shown, orient, mtf } => through(freq, at, shown, *orient, Some(*mtf), r, rows),
        Job::Shift { axis, reference, from, to, other, size } => shift(*axis, *reference, *from, *to, *other, *size, r, rows),
        Job::Binocular { vertical, size } => binocular(*vertical, *size, r, rows),
    }
}

/// The quantities whose rows decide this job.
pub(super) fn reads(j: &Job) -> &'static [&'static str] {
    match j {
        Job::Spot { chief: true, .. } => &["spot x", "spot y", "chief ray x", "chief ray y"],
        Job::Spot { .. } => &["spot x", "spot y"],
        Job::Encircled { .. } => &["encircled energy"],
        Job::Lateral { .. } => &["chief ray height"],
        Job::Longitudinal { .. } | Job::Shift { .. } => &["focus position"],
        Job::Curvature { .. } | Job::Astigmatism { .. } => &["field curvature"],
        Job::Best { .. } | Job::Depth { .. } => &["through focus mtf"],
        Job::Binocular { vertical: true, .. } => &["vertical alignment"],
        Job::Binocular { .. } => &["rotation alignment"],
    }
}

pub(super) fn judge(r: &Req, j: &Job, rows: &[Row]) -> Verdict {
    let (place, what) = describe(j);
    let u = unit_of(j);
    // Each part of the file (a lens, a build) is judged from its own rows.
    let mut names: Vec<String> = vec![];
    for x in rows {
        let p = x.col("part").trim().to_string();
        if !p.is_empty() && !names.contains(&p) {
            names.push(p);
        }
    }
    let out = if names.is_empty() {
        core(j, r, rows)
    } else if let Some(x) = rows.iter().find(|x| x.col("part").trim().is_empty()) {
        no(format!("the file has a part column and line {} has no part, so its rows cannot be given to a lens or a build; fill the part column on every row", x.line))
    } else {
        let parts: Vec<(String, Out)> = names.iter().map(|n| {
            let mine: Vec<Row> = rows.iter().filter(|x| x.col("part").trim() == n).cloned().collect();
            (n.clone(), core(j, r, &mine))
        }).collect();
        combine(parts, r, "part ")
    };
    Verdict { place: vec![place], what, value: out.value, found: out.found, least: r.least, most: r.most, unit: u.into(), answer: out.ans }
}

/// How the numbers of these requirements were worked out, for the report.
pub(super) fn how(jobs: &[&Job]) -> Vec<String> {
    let has = |f: fn(&Job) -> bool| jobs.iter().any(|j| f(j));
    let mut out = vec![];
    if has(|j| matches!(j, Job::Spot { .. })) {
        out.push("Spot diagram: the rms radius is the square root of the mean of (x - cx)^2 + (y - cy)^2 over the rays that were measured, with every ray weighted the same, about the centroid (the mean of the rays) or the chief ray, as the spec says. The Airy radius, 1.22 x wavelength x f number, is shown beside it when the file has an f number, and is never the limit. The spec states the number of rays: another number is Not checked.".into());
    }
    if has(|j| matches!(j, Job::Encircled { .. })) {
        out.push("Encircled energy only rises with the radius. A radius that was not measured is not interpolated: the energy lies between the two measured ones (0 % below the smallest, 100 % above the largest), and the line passes or fails only when that whole span does; between, it is Not checked. A curve that falls is Not checked.".into());
    }
    if has(|j| matches!(j, Job::Lateral { .. } | Job::Longitudinal { .. })) {
        out.push("Chromatic aberration: lateral is the chief ray height at the second wavelength minus the one at the first, at one field point; longitudinal is the focus position at the second minus the first. Its size is held; its sign is shown. A wavelength of the spec that is not in the data is Not checked.".into());
    }
    if has(|j| matches!(j, Job::Curvature { .. } | Job::Astigmatism { .. })) {
        out.push("Field curvature is the sagittal and the tangential focus, each held; astigmatism is the tangential focus minus the sagittal one. Every measured field in the range is held, and the range must be measured at both ends. Between measured fields nothing is said. One orientation alone never answers for both.".into());
    }
    if has(|j| matches!(j, Job::Best { .. } | Job::Depth { .. })) {
        out.push("Through-focus MTF: the best focus lies between the samples beside the highest one. The depth of focus at an MTF limit is at least the width of the samples at or above it and at most the width between the first samples under it. A curve that does not fall below the limit on a side inside the data has a lower bound only, and the line passes only when that bound is enough. Samples are not interpolated; a curve with more than one peak is Not checked.".into());
    }
    if has(|j| matches!(j, Job::Shift { .. })) {
        out.push("Focus shift: the focus position at each measured wavelength or temperature minus the one at the reference that the spec states. The range must be measured at both ends. A shift over wavelength and one over temperature are two numbers, from rows that carry the one axis and keep the other fixed.".into());
    }
    if has(|j| matches!(j, Job::Binocular { .. })) {
        out.push("Binocular alignment: the error is the right eye's number minus the left eye's, with its sign, in the angle that the file states. Vertical and rotation are two numbers. A missing eye is Not checked.".into());
    }
    out.push("A file with a part column (two lenses, two builds) is judged part by part, each from its own rows, and every part must hold.".into());
    out
}
