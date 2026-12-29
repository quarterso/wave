//! Numbers that a person measured or exported and that have a written limit, one a point or one for the whole design: the
//! limits on the design itself (f number, focal length, total track, outer diameter, mass, the ends of the wavelength band);
//! contrast ratio, ghost level and stray light; the mismatch of chief ray angles and pixel crosstalk; diattenuation and
//! retardance of a surface or of the whole system; the five Seidel aberration coefficients per surface and their sum; the efficiency of a waveguide combiner in nits per lumen.
//!
//! A false PASS is the worst fault here: a missing row, a row given twice, a missing or different unit, a value that cannot
//! exist and a file that may be cut are Not checked. Nothing is filled in.

use super::bright::{pick, same_point, scope_of, Pt, Scope};
use super::own::{cut, place, place_text, req, Got, Own, P};
use super::{fmt, limit, same, unit, Dim, Req, Row};

#[derive(Clone, Debug)]
pub(super) struct Meter {
    /// The quantity as the files name it.
    pub name: &'static str,
    pub scope: Scope,
    /// The unit of the limit and of the judged number.
    pub unit: &'static str,
    /// Only the rows at this wavelength, in nm.
    pub at: Option<f64>,
    /// A `<=` limit on a signed number limits its size.
    size: bool,
}

fn is_design(h: &str) -> Option<(&'static str, &'static str)> {
    [("f number", ""), ("focal length", "mm"), ("total track", "mm"), ("outer diameter", "mm"), ("mass", "g"), ("shortest wavelength", "nm"), ("longest wavelength", "nm")].into_iter().find(|d| d.0 == h)
}

/// A quantity of a point: its name, the unit that is judged, and whether its limit is a maximum (else a minimum).
fn is_point(h: &str) -> Option<(&'static str, &'static str, bool)> {
    [("contrast ratio", "", false), ("ghost level", "%", true), ("stray light", "%", true), ("chief ray angle mismatch", "deg", true), ("pixel crosstalk", "%", true), ("waveguide efficiency", "nit/lm", false)].into_iter().find(|p| p.0 == h)
}

/// A quantity of a surface or of the whole system.
fn is_surface(h: &str) -> Option<&'static str> {
    ["diattenuation", "retardance", "seidel spherical", "seidel coma", "seidel astigmatism", "seidel field curvature", "seidel distortion"].into_iter().find(|s| *s == h)
}

pub(super) fn is_head(h: &str) -> bool {
    is_design(h).is_some() || is_point(h).is_some() || is_surface(h).is_some()
}

/// The labels of rows that are no surface of the lens: totals, the object and the image.
const NO_SURFACE: [&str; 12] = ["SUM", "SUMS", "TOT", "TOTAL", "TOTALS", "SYS", "SYSTEM", "ALL", "OBJ", "OBJECT", "IMA", "IMAGE"];

/// True for a row that is not counted over each surface. Surface 0 is the object.
fn no_surface(r: &Row) -> bool {
    r.label.as_deref().is_some_and(|l| NO_SURFACE.contains(&l)) || r.field.as_ref().is_some_and(|f| f.raw.is_empty() && f.v == 0.)
}

/// True for the name of one surface: a whole number, a name with a number such as S3, M1 or L1, or the stop.
fn a_surface(r: &Row) -> bool {
    match (&r.label, &r.field) {
        // A numbered total (TOT1) is not one.
        (Some(l), _) => l == "STO" || l == "STOP" || (l.chars().any(|c| c.is_ascii_digit()) && !["SUM", "TOT", "SYS"].iter().any(|t| l.starts_with(t))),
        (None, Some(f)) => f.raw.is_empty() && f.v >= 1. && f.v.fract() == 0.,
        // A row with no name is told by the reader of the points.
        (None, None) => true,
    }
}

/// "surface S3", "system", "sum" or "each surface" with "6 surfaces".
fn surface_scope(place: &str, count: Option<&&str>) -> Result<Scope, String> {
    let words: String = place.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    if words == "each surface" {
        let Some(c) = count else { return Err("each surface needs the number of surfaces as the last cell, such as 6 surfaces: without it a missing surface cannot be seen".into()) };
        let w: Vec<&str> = c.split_whitespace().collect();
        let n = match w.as_slice() {
            [n, word] if word.eq_ignore_ascii_case("surfaces") || word.eq_ignore_ascii_case("surface") => n.parse::<usize>().ok().filter(|n| (2..=100_000).contains(n)),
            _ => None,
        };
        return n.map(|n| Scope::Whole(Some(n))).ok_or_else(|| format!("\"{c}\" should read: 6 surfaces (a whole number, 2 or more)"));
    }
    if let Some(c) = count {
        return Err(format!("\"{c}\" is one cell too many: a number of surfaces goes with each surface"));
    }
    if words == "system" || words == "sum" {
        return Ok(Scope::Point(Pt::Label(words.to_uppercase()), words));
    }
    let Some(name) = words.strip_prefix("surface ") else { return Err(format!("\"{place}\" should read: surface S3, system, sum or each surface")) };
    match scope_of(&format!("point {name}"))? {
        Scope::Point(p, _) => Ok(Scope::Point(p, format!("surface {}", name.to_uppercase()))),
        _ => Err(format!("\"{place}\" is not one surface")),
    }
}

/// One `u` of retardance in the judged unit. Degrees and waves are one phase (1 wave = 360 deg); nm is a path length.
fn retardance_scale(out: &str, u: &str) -> Option<f64> {
    let t = u.trim().to_lowercase();
    let waves = t == "waves" || t == "wave";
    let deg = unit(&t).filter(|d| d.0 == Dim::Angle).map(|d| d.1);
    match out {
        "deg" => if waves { Some(360.) } else { deg },
        "waves" => if waves { Some(1.) } else { deg.map(|k| k / 360.) },
        _ => super::waves::nm(&format!("1 {t}")),
    }
}

/// One `u` of a Seidel coefficient in the judged unit. No unit, waves and a length are three things; none becomes another.
fn seidel_scale(out: &str, u: &str) -> Option<f64> {
    let t = u.trim().to_lowercase();
    match out {
        "" => t.is_empty().then_some(1.),
        "waves" => (t == "waves" || t == "wave").then_some(1.),
        _ => Some(super::waves::nm(&format!("1 {t}"))? / super::waves::nm(&format!("1 {out}"))?),
    }
}

/// "diattenuation, surface S2, <= 2 %", "retardance, system, 550 nm, 89 .. 91 deg".
fn parse_surface(name: &'static str, cells: &[&str]) -> Result<Req, String> {
    let shape = format!("{name}, surface S2, <= 2 {}   (or system, or each surface with 6 surfaces at the end; a wavelength such as 550 nm may stand before the limit)", if name == "retardance" { "deg" } else { "%" });
    if cells.len() < 3 {
        return Err(format!("{} cells found, 3 expected: {shape}", cells.len()));
    }
    let is_limit = |c: &str| c.starts_with(['<', '>', '≤', '≥']) || c.contains("..");
    let (at, i) = if is_limit(cells[2]) {
        (None, 2)
    } else {
        let w = super::waves::nm(cells[2]).ok_or_else(|| format!("\"{}\" is not a wavelength or a limit: {shape}", cells[2]))?;
        (Some(w), 3)
    };
    if cells.len() != i + 1 && cells.len() != i + 2 {
        return Err(format!("{} cells found: {shape}", cells.len()));
    }
    let scope = surface_scope(cells[1], cells.get(i + 1))?;
    let (lo, hi, u) = limit(cells[i])?;
    let seidel = name.starts_with("seidel ");
    let (out, k): (&'static str, f64) = if seidel {
        let out = match u.to_lowercase().as_str() {
            "" => "",
            "waves" | "wave" => "waves",
            "mm" => "mm",
            "um" | "µm" | "μm" => "um",
            "nm" => "nm",
            _ => return Err(format!("a limit on {name} is a plain number, waves, mm, um or nm, not \"{u}\"")),
        };
        if hi.is_none() {
            return Err(format!("a limit on {name} is <= (its size) or a range such as -0.01 .. 0.02"));
        }
        (out, 1.)
    } else if name == "diattenuation" {
        match u.as_str() {
            "" => ("%", 100.),
            _ => match unit(&u) {
                Some((Dim::Percent, k)) => ("%", k),
                _ => return Err(format!("a limit on diattenuation is a ratio or a %, not \"{u}\"")),
            },
        }
    } else {
        let t = u.to_lowercase();
        let out = if t == "waves" || t == "wave" {
            "waves"
        } else if t == "nm" {
            "nm"
        } else if unit(&t).is_some_and(|d| d.0 == Dim::Angle) {
            "deg"
        } else {
            return Err(format!("a limit on retardance needs deg, waves or nm, not \"{u}\""));
        };
        (out, retardance_scale(out, &t).ok_or_else(|| format!("the unit \"{u}\" is not known"))?)
    };
    let (least, most) = (lo.map(|v| v * k), hi.map(|v| v * k));
    if name == "diattenuation" && least.iter().chain(&most).any(|v| !(0. ..=100.).contains(v)) {
        return Err("a diattenuation is from 0 to 100 %".into());
    }
    Ok(req(name, least, most, Own::Meter(Meter { name, scope, unit: out, at, size: least.is_none() })))
}

/// How many of the judged unit one `u` is, for this quantity.
fn scale(name: &str, u: &str) -> Option<f64> {
    let t = u.trim().to_lowercase();
    match name {
        "f number" => t.is_empty().then_some(1.),
        "contrast ratio" => (t.is_empty() || t == ":1").then_some(1.),
        "ghost level" | "stray light" | "pixel crosstalk" => unit(&t).filter(|d| d.0 == Dim::Percent).map(|d| d.1),
        "waveguide efficiency" => ["nit/lm", "nits/lm", "cd/m2/lm", "cd/m^2/lm", "cd/m²/lm"].contains(&t.as_str()).then_some(1.),
        "chief ray angle mismatch" => unit(&t).filter(|d| d.0 == Dim::Angle).map(|d| d.1),
        "mass" => match t.as_str() {
            "g" => Some(1.),
            "kg" => Some(1000.),
            _ => None,
        },
        "shortest wavelength" | "longest wavelength" => super::waves::nm(&format!("1 {t}")),
        _ => unit(&t).filter(|d| d.0 == Dim::Length).map(|d| d.1),
    }
}

/// "ghost level, field 0, <= 0.5 %" or "..., whole field, <= 0.5 %, 9 points".
fn parse_point(name: &'static str, out: &'static str, maximum: bool, cells: &[&str]) -> Result<Req, String> {
    let sign = if maximum { "<=" } else { ">=" };
    let shape = format!("{name}, field 0, {sign} 1{}{out}   or   {name}, whole field, {sign} 1{}{out}, 9 points", if out.is_empty() { "" } else { " " }, if out.is_empty() { "" } else { " " });
    if !(3..=4).contains(&cells.len()) {
        return Err(format!("{} cells found, 3 expected: {shape}", cells.len()));
    }
    let scope = place(cells[1], cells.get(3))?;
    let (lo, hi, u) = limit(cells[2])?;
    let Some(k) = scale(name, &u) else {
        return Err(if out.is_empty() { format!("a limit on {name} is a plain number, not \"{u}\"") } else { format!("a limit on {name} needs its unit, {out}, not \"{u}\"") });
    };
    let (least, most) = (lo.map(|v| v * k), hi.map(|v| v * k));
    if maximum != (least.is_none() && most.is_some()) || (!maximum && most.is_some()) {
        return Err(format!("a limit on {name} is {sign}: {shape}"));
    }
    if least.iter().chain(&most).any(|v| !(*v > 0. && v.is_finite())) {
        return Err(format!("a limit on {name} must be above 0"));
    }
    Ok(req(name, least, most, Own::Meter(Meter { name, scope, unit: out, at: None, size: false })))
}

pub(super) fn parse(head: &str, cells: &[&str]) -> Result<Req, String> {
    if let Some(name) = is_surface(head) {
        return parse_surface(name, cells);
    }
    if let Some((name, out, maximum)) = is_point(head) {
        return parse_point(name, out, maximum, cells);
    }
    let Some((name, out)) = is_design(head) else { return Err(format!("\"{head}\" is not a quantity Wave knows")) };
    if cells.len() != 2 {
        return Err(format!("{} cells found, 2 expected, such as: f number, <= 2.8   or   total track, <= 30 mm. It is one number for the whole design", cells.len()));
    }
    let (lo, hi, u) = limit(cells[1])?;
    let Some(k) = scale(name, &u) else {
        return Err(match name {
            "f number" => format!("a limit on the f number is a plain number, such as <= 2.8, not \"{u}\""),
            "mass" => format!("a limit on mass needs g or kg, not \"{u}\""),
            _ => format!("a limit on {name} needs a length unit ({}), not \"{u}\"", if out == "nm" { "nm, um" } else { "mm, cm, um" }),
        });
    };
    let (least, most) = (lo.map(|v| v * k), hi.map(|v| v * k));
    if least.iter().chain(&most).any(|v| !(*v > 0. && v.is_finite())) {
        return Err(format!("a limit on {name} must be above 0"));
    }
    Ok(req(name, least, most, Own::Meter(Meter { name, scope: Scope::Total, unit: out, at: None, size: false })))
}

pub(super) fn describe(m: &Meter) -> (String, String) {
    let cap: String = m.name.chars().take(1).flat_map(char::to_uppercase).chain(m.name.chars().skip(1)).collect();
    let mut at = match m.scope {
        Scope::Total => "whole design".to_string(),
        Scope::Whole(Some(n)) if is_surface(m.name).is_some() => format!("each surface, {n} surfaces"),
        _ => place_text(&m.scope),
    };
    if let Some(w) = m.at {
        at = format!("{at}, at {} nm", fmt(w));
    }
    (cap, at)
}

/// The one row of a quantity of the whole design: no point, once.
fn single<'a>(q: &str, rows: &'a [Row]) -> Result<&'a Row, String> {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == q).collect();
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut(r));
    }
    if let Some(r) = mine.iter().find(|r| r.field.is_some() || r.label.is_some()) {
        return Err(format!("the measured {q} (line {}) names a point, and this is one number for the whole design", r.line));
    }
    match mine.as_slice() {
        [] => Err(format!("no \"{q}\" in the measured file")),
        [r] => Ok(*r),
        [a, b, ..] => Err(format!("the {q} is given twice (line {} and line {}); the file must say which one counts", a.line, b.line)),
    }
}

/// A row of the quantity `name` in the judged unit, above 0.
fn positive(r: &Row, name: &str) -> Result<f64, String> {
    let u = r.unit.trim();
    let Some(k) = scale(name, u) else {
        return Err(if u.is_empty() { format!("the measured {name} has no unit (line {})", r.line) } else { format!("the measured unit \"{u}\" (line {}) cannot be used for {name}", r.line) });
    };
    let x = r.value * k;
    if !(x > 0. && x.is_finite()) {
        return Err(format!("the measured {name} {} (line {}) is not above 0", fmt(r.value), r.line));
    }
    Ok(x)
}

/// A luminance in cd/m2, above 0.
fn luminance(r: &Row) -> Result<f64, String> {
    match unit(r.unit.trim()) {
        Some((Dim::Luminance, k)) if r.value * k > 0. => Ok(r.value * k),
        Some((Dim::Luminance, _)) => Err(format!("the {} {} (line {}) is not above 0; a reading of 0 may be below what the meter resolves, so no ratio is formed", r.name, fmt(r.value), r.line)),
        _ => Err(format!("the {} (line {}) needs a luminance unit (cd/m2, nits, fL), not \"{}\"", r.name, r.line, r.unit.trim())),
    }
}

/// Each reading of `a` with the reading of `b` at the same point. Both must have the same points.
fn pairs<'a>(a: &str, b: &str, scope: &Scope, rows: &'a [Row]) -> Result<Vec<(&'a Row, &'a Row, String)>, String> {
    let (x, y) = (pick(a, scope, rows)?, pick(b, scope, rows)?);
    if x.len() != y.len() {
        return Err(format!("{} {a} points and {} {b} points: each point needs both", x.len(), y.len()));
    }
    x.into_iter().map(|(r, p, n)| y.iter().find(|q| same_point(&q.1, &p)).map(|q| (r, q.0, n.clone())).ok_or_else(|| format!("{a} was measured at {n} and {b} was not"))).collect()
}

/// True when the file has rows of the quantity.
fn has(rows: &[Row], q: &str) -> bool {
    rows.iter().any(|r| r.name == q)
}

/// The readings that were given as the quantity itself.
fn direct(m: &Meter, rows: &[Row]) -> Result<Vec<P>, String> {
    pick(m.name, &m.scope, rows)?.into_iter().map(|(r, _, name)| {
        let x = positive(r, m.name)?;
        if m.unit == "%" && x > 100. {
            return Err(format!("{} {} % (line {}) is above 100 %; check the unit", m.name, fmt(x), r.line));
        }
        if m.name == "contrast ratio" && x < 1. {
            return Err(format!("a contrast ratio of {} (line {}) is below 1: white would be darker than black; check which is which", fmt(x), r.line));
        }
        Ok(P::exact(name, x, String::new()))
    }).collect()
}

/// Contrast ratio is white over black, ghost level is ghost over image: the two luminances at each point.
fn from_two(m: &Meter, top: &str, bottom: &str, rows: &[Row]) -> Result<Vec<P>, String> {
    pairs(top, bottom, &m.scope, rows)?.into_iter().map(|(a, b, name)| {
        let (t, u) = (luminance(a)?, luminance(b)?);
        let x = t / u * if m.unit == "%" { 100. } else { 1. };
        if m.unit == "%" && x > 100. {
            return Err(format!("at {name} the {top} is brighter than the {bottom}; check which is which"));
        }
        if m.name == "contrast ratio" && x < 1. {
            return Err(format!("at {name} the {top} is darker than the {bottom}; check which is which"));
        }
        Ok(P::exact(name, x, format!("{top} {} cd/m², {bottom} {} cd/m²", fmt(t), fmt(u))))
    }).collect()
}

/// A chief ray angle in degrees. Its sign is a direction, so it may be below 0.
fn ray_angle(r: &Row) -> Result<f64, String> {
    match unit(r.unit.trim()) {
        Some((Dim::Angle, k)) if (r.value * k).abs() < 90. => Ok(r.value * k),
        Some((Dim::Angle, k)) => Err(format!("a chief ray angle of {} deg (line {}) is not possible: it must be within 90 deg", fmt(r.value * k), r.line)),
        _ => Err(format!("the {} (line {}) needs an angle unit (deg, arcmin), not \"{}\"", r.name, r.line, r.unit.trim())),
    }
}

/// The luminance at each point for one lumen that was put into the waveguide.
fn per_lumen(m: &Meter, rows: &[Row]) -> Result<Vec<P>, String> {
    let into = single("input flux", rows)?;
    let flux = match unit(into.unit.trim()) {
        Some((Dim::Flux, k)) if into.value * k > 0. => into.value * k,
        Some((Dim::Flux, _)) => return Err(format!("the input flux {} (line {}) is not above 0", fmt(into.value), into.line)),
        _ => return Err(format!("the input flux (line {}) needs the unit lm, not \"{}\"", into.line, into.unit.trim())),
    };
    pick("luminance", &m.scope, rows)?.into_iter().map(|(r, _, name)| {
        let l = luminance(r)?;
        Ok(P::exact(name, l / flux, format!("luminance {} cd/m² for {} lm", fmt(l), fmt(flux))))
    }).collect()
}

/// The size of the lens angle less the sensor angle at each point.
fn mismatch(m: &Meter, rows: &[Row]) -> Result<Vec<P>, String> {
    pairs("lens chief ray angle", "sensor chief ray angle", &m.scope, rows)?.into_iter().map(|(a, b, name)| {
        let (lens, sensor) = (ray_angle(a)?, ray_angle(b)?);
        Ok(P::exact(name, (lens - sensor).abs(), format!("lens {} deg, sensor {} deg", fmt(lens), fmt(sensor))))
    }).collect()
}

fn point_values(m: &Meter, rows: &[Row]) -> Result<Vec<P>, String> {
    if m.name == "waveguide efficiency" && has(rows, "input flux") {
        if has(rows, m.name) {
            return Err(format!("the file gives {} both as itself and as an input flux; one of the two must be left out", m.name));
        }
        return per_lumen(m, rows);
    }
    if m.name == "chief ray angle mismatch" {
        return mismatch(m, rows);
    }
    let two = match m.name {
        "contrast ratio" => Some(("white luminance", "black luminance")),
        "ghost level" => Some(("ghost luminance", "image luminance")),
        _ => None,
    };
    if let Some((top, bottom)) = two {
        let lead = if m.name == "contrast ratio" { has(rows, top) || has(rows, bottom) } else { has(rows, top) };
        if lead && has(rows, m.name) {
            return Err(format!("the file gives {} both as itself and as luminances; one of the two must be left out", m.name));
        }
        if lead {
            return from_two(m, top, bottom, rows);
        }
    }
    direct(m, rows)
}

/// The rows of a surface quantity that the requirement is about: at its wavelength, and over each surface without the rows
/// of the whole system.
fn surface_rows(m: &Meter, rows: &[Row]) -> Result<Vec<Row>, String> {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == m.name).collect();
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut(r));
    }
    let wavelength = |r: &Row| super::waves::nm(r.col("wavelength"));
    if m.at.is_some() {
        if let Some(r) = mine.iter().find(|r| wavelength(r).is_none()) {
            return Err(format!("the spec names a wavelength and the {} on line {} has none with its unit in the wavelength column", m.name, r.line));
        }
    } else {
        let mut seen: Vec<String> = mine.iter().map(|r| wavelength(r).map_or_else(|| r.col("wavelength").trim().to_string(), fmt)).collect();
        seen.sort();
        seen.dedup();
        if seen.len() > 1 {
            return Err(format!("the {} rows are at different wavelengths, and it changes with the wavelength: name one in the spec line, such as 550 nm", m.name));
        }
    }
    let whole = matches!(m.scope, Scope::Whole(_));
    let out: Vec<Row> = mine
        .iter()
        .filter(|r| m.at.is_none_or(|a| wavelength(r).is_some_and(|w| same(w, a))))
        .filter(|r| !(whole && no_surface(r)))
        .map(|r| (*r).clone())
        .collect();
    // A total under a name that is not known would be counted as a surface and hide a missing one.
    if let Some(r) = out.iter().find(|r| whole && !a_surface(r)) {
        return Err(format!("line {}: the {} row is not named as a surface (a number, S3, M1 or STO) or as a total (SUM, TOT, TOTAL), so the surfaces cannot be counted", r.line, m.name));
    }
    match m.at {
        Some(a) if out.is_empty() && !mine.is_empty() => Err(format!("no {} was measured at {} nm", m.name, fmt(a))),
        _ => Ok(out),
    }
}

/// One surface reading in the judged unit.
fn surface_reading(m: &Meter, r: &Row) -> Result<f64, String> {
    let u = r.unit.trim();
    if m.name.starts_with("seidel ") {
        return match seidel_scale(m.unit, u) {
            Some(k) => Ok(r.value * k),
            None => Err(format!("the {} unit \"{u}\" (line {}) cannot be compared with the spec's {}", m.name, r.line, if m.unit.is_empty() { "plain number" } else { m.unit })),
        };
    }
    if m.name == "diattenuation" {
        let x = match unit(u) {
            Some((Dim::Percent, k)) => r.value * k,
            None if u.is_empty() && r.value <= 1. => r.value * 100.,
            _ if u.is_empty() => return Err(format!("diattenuation {} (line {}) has no unit and is above 1; if it is a percent, write % in the unit column", fmt(r.value), r.line)),
            _ => return Err(format!("the diattenuation unit \"{u}\" (line {}) is not % or a plain ratio", r.line)),
        };
        if !(0. ..=100.).contains(&x) {
            return Err(format!("diattenuation {} % (line {}) is not possible: it is from 0 to 100 %", fmt(x), r.line));
        }
        return Ok(x);
    }
    match retardance_scale(m.unit, u) {
        Some(k) => Ok(r.value * k),
        None => Err(format!("the retardance unit \"{u}\" (line {}) cannot be compared with {}; nm and a phase (deg, waves) are not converted into each other", r.line, m.unit)),
    }
}

fn surface_values(m: &Meter, rows: &[Row]) -> Result<Vec<P>, String> {
    let mine = surface_rows(m, rows)?;
    let picked = pick(m.name, &m.scope, &mine)?;
    picked.into_iter().map(|(r, _, name)| {
        let x = surface_reading(m, r)?;
        Ok(if m.size && x < 0. { P::exact(name, -x, format!("value {} {}, size compared", fmt(x), m.unit)) } else { P::exact(name, x, String::new()) })
    }).collect()
}

pub(super) fn values(m: &Meter, rows: &[Row]) -> Got {
    if is_surface(m.name).is_some() {
        return Ok((surface_values(m, rows)?, None));
    }
    if is_point(m.name).is_some() {
        return Ok((point_values(m, rows)?, None));
    }
    let x = positive(single(m.name, rows)?, m.name)?;
    Ok((vec![P::exact("whole design".into(), x, String::new())], None))
}

pub(super) fn how() -> String {
    "A limit on the design itself (f number, focal length, total track, outer diameter, mass, shortest and longest wavelength) is checked against the one row of that name, which has no point. The numbers are the ones in the file; none is worked out. Contrast ratio is the row of that name, or white luminance over black luminance at the same point. Ghost level is the row of that name, or ghost luminance over image luminance. A reading of 0 is not judged, and no black level or noise is subtracted. Chief ray angle mismatch is the size of the lens chief ray angle less the sensor chief ray angle at the same point; both files must use one sign convention. Pixel crosstalk is the percent in the row of that name. Diattenuation and retardance are the rows of that name, with the surface in the field column; over each surface a surface is a number, a name with a number such as S3 or M1, or STO; rows such as SUM, TOT, TOTAL, SYSTEM, OBJ and IMA are not surfaces, and any other name is Not checked. 1 wave of retardance is 360 deg; nm is not turned into a phase. A <= limit on retardance limits its size. Seidel coefficients are the numbers that the design tool wrote, one row a surface and a row SUM for the total; they are not worked out, and SUM is not added up here. A <= limit on one limits its size. Waveguide efficiency is the row of that name, or luminance at the point divided by the one row of input flux, the flux that was put into the waveguide.".into()
}
