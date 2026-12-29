//! Brightness: luminance (cd/m2) and illuminance (lux), at a named point or over the whole field, and the uniformity of
//! either as lowest over highest (min/max) of the measured points.
//!
//! A false PASS is the worst fault here, so everything that cannot be compared is Not checked: a point measured twice, a
//! zero or negative reading, a missing or other unit, a point that is named in two ways, a count of points that was not
//! reached. Luminance and illuminance are never converted into each other.

use quarter_report::{text, Answer, Verdict};

use super::{beside, cut_off, fmt, limit, same, unit, Dim, Kind, Req, Row, Val};

/// How a requirement picks its points.
#[derive(Clone, Debug)]
pub(super) enum Scope {
    /// One named point, and how it is written in the report.
    Point(Pt, String),
    /// Every measured point must hold; the worst decides. With the number of points that the spec asks for, when it says one.
    Whole(Option<usize>),
    /// Lowest over highest of the measured points, and how many distinct points the spec asks for.
    Uniform(Option<usize>),
    /// One number for the whole source, with no point (a luminous flux).
    Total,
}

#[derive(Clone, Debug)]
pub(super) struct Bright {
    /// The kind of the quantity: Luminance or Illuminance.
    pub qdim: Dim,
    pub scope: Scope,
}

/// A point: a field number (with the kind of its unit), or a label.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Pt {
    Num(Option<Dim>, f64),
    Label(String),
}

pub(super) fn same_point(a: &Pt, b: &Pt) -> bool {
    match (a, b) {
        (Pt::Label(x), Pt::Label(y)) => x == y,
        (Pt::Num(k, x), Pt::Num(l, y)) => k == l && same(*x, *y),
        _ => false,
    }
}

pub(super) fn is_head(h: &str) -> bool {
    matches!(h, "luminance" | "illuminance" | "luminance uniformity" | "illuminance uniformity" | "luminous intensity" | "luminous flux")
}

/// A point label as the `field` column may hold it instead of a number: a letter, then letters, digits or _ (P1, C, TL).
/// Not "field 0.7" (the old way of writing a number), and not a spelling of a non-number (nan, inf).
pub(super) fn label(c: &str) -> Option<&str> {
    let c = c.trim();
    let mut ch = c.chars();
    let first = ch.next()?;
    let ok = c.len() <= 16 && first.is_ascii_alphabetic() && ch.all(|x| x.is_ascii_alphanumeric() || x == '_');
    (ok && !c.starts_with("field") && !["nan", "inf", "infinity"].contains(&c.to_lowercase().as_str())).then_some(c)
}

fn cd(d: Dim) -> &'static str {
    match d {
        Dim::Luminance => "cd/m²",
        Dim::Intensity => "cd",
        Dim::Flux => "lm",
        _ => "lx",
    }
}

// ---------------------------------------------------------------- the spec line

/// "9 points": how many distinct points the spec asks for.
pub(super) fn asked_points(c: &str) -> Result<usize, String> {
    let mut it = c.split_whitespace();
    let (n, w, more) = (it.next(), it.next(), it.next());
    let n = n.and_then(|n| n.parse::<usize>().ok()).filter(|n| (2..=100_000).contains(n)).filter(|_| more.is_none() && w.is_some_and(|w| matches!(w.to_lowercase().as_str(), "points" | "point")));
    n.ok_or_else(|| format!("\"{c}\" should read: 9 points (a whole number, 2 or more)"))
}

/// "field 0.7", "point P3" or "whole field".
pub(super) fn scope_of(c: &str) -> Result<Scope, String> {
    let low = c.to_lowercase();
    let mut words = low.split_whitespace();
    match (words.next(), words.next(), words.next()) {
        (Some("whole"), Some("field"), None) | (Some("whole"), None, None) => Ok(Scope::Whole(None)),
        (Some("field" | "point"), _, _) => {
            let rest = c.trim()[c.trim().find(char::is_whitespace).unwrap_or(c.trim().len())..].trim();
            if rest.is_empty() {
                return Err(format!("\"{c}\" should read: field 0.7, point P3 or whole field"));
            }
            match Val::parse(rest) {
                Some(v) if v.raw.is_empty() || v.dim.is_some() => Ok(Scope::Point(Pt::Num(v.kind(), v.base()), format!("field {}", v.show()))),
                Some(v) => Err(format!("the unit \"{}\" of the field is not known", v.raw)),
                None => match label(rest) {
                    Some(l) => Ok(Scope::Point(Pt::Label(l.to_uppercase()), format!("point {}", l.to_uppercase()))),
                    None => Err(format!("\"{rest}\" is not a field number or a point label (a letter, then letters or digits: P3)")),
                },
            }
        }
        _ => Err(format!("\"{c}\" should read: field 0.7, point P3 or whole field")),
    }
}

pub(super) fn parse(head: &str, cells: &[&str]) -> Result<Req, String> {
    let uniform = head.ends_with(" uniformity");
    let quantity = head.trim_end_matches(" uniformity");
    let qdim = match quantity {
        "luminance" => Dim::Luminance,
        "luminous intensity" => Dim::Intensity,
        "luminous flux" => Dim::Flux,
        _ => Dim::Illuminance,
    };
    let example_unit = if qdim == Dim::Luminance { "cd/m2" } else { cd(qdim) };
    if qdim == Dim::Flux {
        if cells.len() != 2 {
            return Err(format!("{} cells found, 2 expected: luminous flux, >= 500 lm. A flux is for the whole source and has no field point", cells.len()));
        }
        let (lo, hi, u) = limit(cells[1])?;
        let Some((_, k)) = unit(&u).filter(|d| d.0 == Dim::Flux) else {
            return Err(format!("the limit of luminous flux needs its unit in lumens (lm), not \"{u}\"; flux, intensity, luminance and illuminance are never converted into each other"));
        };
        let (least, most) = (lo.map(|v| v * k), hi.map(|v| v * k));
        if least.is_some_and(|v| v <= 0.) || most.is_some_and(|v| v <= 0.) {
            return Err("a brightness limit lies above 0".into());
        }
        return Ok(Req { kind: Kind::Bright, name: quantity.into(), freq: None, field: None, least, most, magnitude: false, dim: Some(Dim::Flux), orient: None, span: None, bright: Some(Bright { qdim, scope: Scope::Total }), own: None, focal: None });
    }
    if uniform {
        let looks_like_limit = |c: &str| c.starts_with(['<', '>', '≤', '≥']) || c.contains("..");
        if cells.len() < 3 || looks_like_limit(cells[1]) {
            return Err(format!("\"{}\" needs its definition and a limit: min/max and (max - min) / max style numbers differ, so say which one. Write: {head}, min/max, >= 80 %   (lowest point divided by highest point), optionally with , 9 points. The choice is min/max", cells[0]));
        }
        if cells.len() > 4 {
            return Err(format!("{} cells found, 3 or 4 expected: {head}, min/max, >= 80 %, 9 points", cells.len()));
        }
        let d: String = cells[1].to_lowercase().split_whitespace().collect();
        if d.is_empty() {
            return Err(format!("the definition of {head} is empty: write min/max (lowest point divided by highest point)"));
        }
        if d != "min/max" && d != "lowest/highest" {
            return Err(format!("the definition \"{}\" of {head} is not one Wave uses. Write min/max (lowest point divided by highest point); (max - min) / max, RMS and other definitions give other numbers and are not read", cells[1]));
        }
        let (lo, hi, u) = limit(cells[2])?;
        let (Some(lo), None) = (lo, hi) else { return Err("a uniformity limit is a minimum: >= 80 %".into()) };
        let Some((Dim::Percent, k)) = unit(&u) else { return Err("a uniformity limit needs its unit: % (or fraction)".into()) };
        let least = lo * k;
        if !(least > 0. && least <= 100.) {
            return Err(format!("a uniformity lies above 0 and up to 100 %, not {} %", fmt(least)));
        }
        let asked = match cells.get(3) {
            None => None,
            Some(c) => Some(asked_points(c)?),
        };
        return Ok(Req { kind: Kind::Uniform, name: quantity.into(), freq: None, field: None, least: Some(least), most: None, magnitude: false, dim: Some(Dim::Percent), orient: None, span: None, bright: Some(Bright { qdim, scope: Scope::Uniform(asked) }), own: None, focal: None });
    }
    let whole_with_count = cells.len() == 4 && matches!(scope_of(cells[1]), Ok(Scope::Whole(_)));
    if cells.len() != 3 && !whole_with_count {
        return Err(format!("{} cells found, 3 expected: {head}, field 0, >= 100 {example_unit}   or   {head}, point P3, >= 100 {example_unit}   or   {head}, whole field, >= 100 {example_unit}", cells.len()));
    }
    let mut scope = scope_of(cells[1])?;
    if whole_with_count {
        scope = Scope::Whole(Some(asked_points(cells[3])?));
    }
    let (lo, hi, u) = limit(cells[2])?;
    let Some((d, k)) = unit(&u).filter(|d| d.0 == qdim) else {
        return Err(format!("the limit of {head} needs its unit in {} ({}), not \"{u}\"; luminous intensity, flux, luminance and illuminance are never converted into each other", quantity, match qdim { Dim::Luminance => "cd/m2, nits, fL", Dim::Intensity => "cd, mcd", _ => "lx, lux, fc" }));
    };
    let (least, most) = (lo.map(|v| v * k), hi.map(|v| v * k));
    if least.is_some_and(|v| v <= 0.) || most.is_some_and(|v| v <= 0.) {
        return Err("a brightness limit lies above 0".into());
    }
    Ok(Req { kind: Kind::Bright, name: quantity.into(), freq: None, field: None, least, most, magnitude: false, dim: Some(d), orient: None, span: None, bright: Some(Bright { qdim, scope }), own: None, focal: None })
}

pub(super) fn describe(r: &Req) -> (String, String) {
    let b = r.bright.as_ref().unwrap();
    let cap = |s: &str| s.chars().take(1).flat_map(char::to_uppercase).chain(s.chars().skip(1)).collect::<String>();
    match &b.scope {
        Scope::Point(_, shown) => (cap(&r.name), shown.clone()),
        Scope::Whole(n) => (cap(&r.name), n.map_or("whole field".into(), |n| format!("whole field, {n} points"))),
        Scope::Total => (cap(&r.name), "whole source".into()),
        Scope::Uniform(n) => (format!("{} uniformity", cap(&r.name)), n.map_or("min/max".into(), |n| format!("min/max, {n} points"))),
    }
}

// ---------------------------------------------------------------- the measurements

struct P {
    name: String,
    /// In the base unit: cd/m2 or lx.
    x: f64,
}

pub(super) fn row_point(r: &Row) -> Option<(Pt, String)> {
    match (&r.label, &r.field) {
        (Some(l), _) => Some((Pt::Label(l.clone()), l.clone())),
        (None, Some(f)) => Some((Pt::Num(f.kind(), f.base()), format!("field {}", f.show()))),
        _ => None,
    }
}

/// One reading in the base unit of its quantity, or why it cannot be used.
fn convert(r: &Row, q: &str, qdim: Dim) -> Result<f64, String> {
    let u = r.unit.trim();
    if u.is_empty() {
        return Err(format!("the measured {q} has no unit (line {}); the spec is in {}", r.line, cd(qdim)));
    }
    let x = match unit(u) {
        Some((d, k)) if d == qdim => r.value * k,
        Some(_) => return Err(format!("the measured unit \"{u}\" (line {}) cannot be compared with {}; luminance (cd/m2) and illuminance (lx) are never converted into each other", r.line, cd(qdim))),
        None => return Err(format!("the measured unit \"{u}\" (line {}) is not known", r.line)),
    };
    if !(x.is_finite() && x > 0.) {
        return Err(format!("the measured {q} {} (line {}) is not above 0; a zero or negative brightness is not judged", fmt(r.value), r.line));
    }
    Ok(x)
}

fn gather(req: &Req, b: &Bright, rows: &[Row]) -> Result<Vec<P>, String> {
    let q = req.name.as_str();
    if matches!(b.scope, Scope::Total) {
        return total(q, b.qdim, rows);
    }
    pick(q, &b.scope, rows)?.into_iter().map(|(r, _, name)| Ok(P { name, x: convert(r, q, b.qdim)? })).collect()
}

/// A quantity of the whole source: one row, with no point.
fn total(q: &str, qdim: Dim, rows: &[Row]) -> Result<Vec<P>, String> {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == q).collect();
    if mine.is_empty() {
        return Err(format!("no \"{q}\" in the measured file"));
    }
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut_off(r));
    }
    if let Some(r) = mine.iter().find(|r| r.field.is_some() || r.label.is_some()) {
        return Err(format!("the measured {q} (line {}) names a point and the spec asks for the whole source; a flux at a point is not the flux of the source", r.line));
    }
    match mine.as_slice() {
        [r] => Ok(vec![P { name: "whole source".into(), x: convert(r, q, qdim)? }]),
        [a, b, ..] => Err(format!("the {q} is given twice (line {} and line {}); the file must say which one counts", a.line, b.line)),
        [] => Err(String::new()),
    }
}

/// The rows of one quantity that a requirement is about: the one at its point, or every row, each with a name of its own.
pub(super) fn pick<'a>(q: &str, scope: &Scope, rows: &'a [Row]) -> Result<Vec<(&'a Row, Pt, String)>, String> {
    let mine: Vec<&Row> = rows.iter().filter(|r| r.name == q).collect();
    if mine.is_empty() {
        return Err(format!("no \"{q}\" in the measured file"));
    }
    if let Some(r) = mine.iter().find(|r| r.cut) {
        return Err(cut_off(r));
    }
    // A field with a unit that is not known ("1P") would pass for a plain number: it is no point name.
    if let Some((r, f)) = mine.iter().filter_map(|r| r.field.as_ref().map(|f| (*r, f))).find(|(_, f)| !f.raw.is_empty() && f.dim.is_none()) {
        return Err(format!("the unit \"{}\" of the field (line {}) is not known, so the point is not named; write a number with deg, mm, ... or a label such as P1", f.raw, r.line));
    }
    let points: Vec<(&Row, Pt, String)> = mine.iter().filter_map(|r| row_point(r).map(|(p, n)| (*r, p, n))).collect();
    if let Scope::Point(want, shown) = scope {
        let at: Vec<&(&Row, Pt, String)> = points.iter().filter(|p| same_point(&p.1, want)).collect();
        if at.len() > 1 {
            return Err(format!("{shown} appears twice (line {} and line {}); a repeated point is not judged, the file must say which one counts", at[0].0.line, at[1].0.line));
        }
        let Some(hit) = at.first() else { return Err(missing(q, want, shown, &points)) };
        return Ok(vec![(*hit).clone()]);
    }
    // The whole field, or a uniformity: every row is a point, named one way, once.
    if let Some(r) = mine.iter().find(|r| row_point(r).is_none()) {
        return Err(format!("line {} has no point name (the field column is empty), so the points cannot be told apart; name each point in the field column (P1, P2, ...)", r.line));
    }
    let first = &points[0];
    for p in &points[1..] {
        match (&first.1, &p.1) {
            (Pt::Label(_), Pt::Label(_)) => {}
            (Pt::Num(k, _), Pt::Num(l, _)) if k == l => {}
            (Pt::Num(_, _), Pt::Num(_, _)) => return Err(format!("the fields are in two units (line {}: {}, line {}: {}); no conversion is made", first.0.line, first.2, p.0.line, p.2)),
            _ => return Err(format!("the points are named two ways, a label and a number (line {}: {}, line {}: {}); a label is never matched with a number, name them one way", first.0.line, first.2, p.0.line, p.2)),
        }
    }
    for (i, p) in points.iter().enumerate() {
        if let Some(o) = points[..i].iter().find(|o| same_point(&o.1, &p.1)) {
            return Err(format!("{} appears twice (line {} and line {}); a repeated point is not counted twice, the file must say which one counts", p.2, o.0.line, p.0.line));
        }
    }
    Ok(points)
}

/// Why a named point has no reading.
fn missing(q: &str, want: &Pt, shown: &str, points: &[(&Row, Pt, String)]) -> String {
    if points.is_empty() {
        return format!("the measured {q} rows have no point name, the spec asks for {shown}");
    }
    let names = |keep: &dyn Fn(&Pt) -> bool| -> String {
        let mut n: Vec<String> = vec![];
        for p in points.iter().filter(|p| keep(&p.1)) {
            if !n.contains(&p.2) {
                n.push(p.2.clone());
            }
        }
        n.truncate(12);
        n.join(", ")
    };
    match want {
        Pt::Label(_) => {
            let labels = names(&|p| matches!(p, Pt::Label(_)));
            if labels.is_empty() {
                format!("the spec names {shown} by a label, the measured {q} points are numbers ({}); a label is never matched with a number", names(&|_| true))
            } else {
                format!("no {q} was measured at {shown}; the measured points are {labels}")
            }
        }
        Pt::Num(k, _) => {
            let alike = names(&|p| matches!(p, Pt::Num(l, _) if l == k));
            if alike.is_empty() {
                let others = names(&|_| true);
                if points.iter().all(|p| matches!(p.1, Pt::Label(_))) {
                    format!("the spec asks for {shown}, a number, and the measured {q} points are labels ({others}); a number is never matched with a label")
                } else {
                    format!("the spec asks for {shown}; the measured fields are in another unit ({others}); no conversion is made")
                }
            } else {
                format!("no {q} was measured at {shown}; measured at {alike}; not interpolated")
            }
        }
    }
}

// ---------------------------------------------------------------- judging

/// How many points the spec asks for over the whole field, when fewer were measured.
pub(super) fn short(scope: &Scope, measured: usize) -> Option<usize> {
    match scope {
        Scope::Whole(Some(n)) if measured < *n => Some(*n),
        _ => None,
    }
}

pub(super) fn judge(req: &Req, rows: &[Row]) -> Verdict {
    let b = req.bright.as_ref().unwrap();
    let (place, what) = describe(req);
    let uniform = matches!(b.scope, Scope::Uniform(_));
    let u = if uniform { "%" } else { cd(b.qdim) };
    let mut v = Verdict { place: vec![place], what, value: None, found: "not measured".into(), least: req.least, most: req.most, unit: u.into(), answer: Answer::NotChecked(String::new()) };
    let pts = match gather(req, b, rows) {
        Ok(p) => p,
        Err(why) => {
            v.answer = Answer::NotChecked(why);
            return v;
        }
    };
    let cu = cd(b.qdim);
    match &b.scope {
        Scope::Uniform(asked) => {
            let n = pts.len();
            if n < 2 {
                v.answer = Answer::NotChecked(format!("a uniformity needs at least 2 distinct points and {n} was measured"));
                return v;
            }
            if let Some(a) = asked.filter(|a| n < *a) {
                v.answer = Answer::NotChecked(format!("{n} distinct points were measured, the spec asks for {a}; a uniformity of fewer points is not the one that was asked"));
                return v;
            }
            let lo = pts.iter().fold(&pts[0], |m, p| if p.x < m.x { p } else { m });
            let hi = pts.iter().fold(&pts[0], |m, p| if p.x > m.x { p } else { m });
            let ratio = lo.x / hi.x * 100.;
            v.value = Some(ratio);
            v.found = format!("lowest {} at {}, highest {} at {}, of {n} points: min/max {}", text(lo.x, cu), lo.name, text(hi.x, cu), hi.name, beside(ratio, req.least, None, "%"));
            let least = req.least.unwrap_or(0.);
            let ok = ratio >= least || same(ratio, least);
            match asked.filter(|a| n > *a) {
                Some(a) if ok => {
                    v.found = format!("{}; {n} points were measured, more than the {a} asked, and it holds over all of them", v.found);
                    v.answer = Answer::Held;
                }
                Some(a) => {
                    v.answer = Answer::NotChecked(format!("{n} points were measured and the spec asks for {a}; over all {n} the min/max is {} (lowest {} at {}, highest {} at {}), but the {a} points are not named, so it is not said whether the {a} fail", text(ratio, "%"), text(lo.x, cu), lo.name, text(hi.x, cu), hi.name));
                    v.value = None;
                }
                None => v.answer = if ok { Answer::Held } else { Answer::Crossed },
            }
        }
        _ => {
            let margin = |x: f64| req.least.map_or(f64::INFINITY, |l| x - l).min(req.most.map_or(f64::INFINITY, |m| m - x));
            let worst = pts.iter().fold(&pts[0], |m, p| if margin(p.x) < margin(m.x) { p } else { m });
            let ok = pts.iter().all(|p| req.least.is_none_or(|l| p.x >= l || same(p.x, l)) && req.most.is_none_or(|m| p.x <= m || same(p.x, m)));
            v.value = Some(worst.x);
            v.found = if pts.len() == 1 && matches!(b.scope, Scope::Point(..) | Scope::Total) {
                beside(worst.x, req.least, req.most, cu)
            } else {
                let word = match (req.least.is_some(), req.most.is_some()) {
                    (true, false) => "lowest",
                    (false, true) => "highest",
                    _ => "worst",
                };
                format!("{word} {} at {} of {} measured point{}", beside(worst.x, req.least, req.most, cu), worst.name, pts.len(), if pts.len() == 1 { "" } else { "s" })
            };
            // A point under the limit is a failure however few were measured. One point that holds says nothing of the rest.
            v.answer = if !ok {
                Answer::Crossed
            } else if let Some(n) = short(&b.scope, pts.len()) {
                Answer::NotChecked(format!("{} distinct points were measured, the spec asks for {n}; those that were measured hold", pts.len()))
            } else if pts.len() == 1 && matches!(b.scope, Scope::Whole(_)) {
                Answer::NotChecked(format!("only 1 point ({}) was measured, and one point is not the whole field; measure more, or ask for that point by its name", worst.name))
            } else {
                Answer::Held
            };
        }
    }
    v
}
