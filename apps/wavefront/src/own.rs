//! Quantities with a measure of their own: pixels per degree, colour (`display`), wavefront error and Strehl ratio (`waves`).
//! This file holds what they share: how a spec line names its place, and how points with a doubt are held against a limit.
//!
//! A value here is a span, from the least to the most it can be. It holds only when the whole span holds, and fails only when
//! the whole span fails. Anything between is Not checked.

use quarter_report::{text, Answer, Verdict};

use super::bright::{asked_points, scope_of, short, Scope};
use super::{beside, display, lens, limit, meter, same, waves, Kind, Req, Row};

#[derive(Clone, Debug)]
pub(super) enum Own {
    Ppd(Scope),
    White(display::Space, [f64; 2], Scope),
    /// The space, the point that all others are held against (None: every pair), and the number of points.
    Colour(display::Space, Option<Scope>, usize),
    Temperature(display::Formula, Scope),
    Wave(waves::Wave),
    Strehl(Scope),
    /// Strehl ratio from the rms wavefront error, at this wavelength in nm.
    StrehlFromRms(f64, Scope),
    Lens(lens::Job),
    /// A number with a limit, judged in `meter`.
    Meter(meter::Meter),
}

/// One judged number: where, the number as it is shown, the least and the most it can be, and what to say beside it.
pub(super) struct P {
    pub name: String,
    pub x: f64,
    pub lo: f64,
    pub hi: f64,
    pub say: String,
}

impl P {
    pub fn exact(name: String, x: f64, say: String) -> P {
        P { name, x, lo: x, hi: x, say }
    }
}

/// The points of a requirement, and when it is about a number of points as a group: how many were measured and asked.
pub(super) type Got = Result<(Vec<P>, Option<(usize, usize)>), String>;

/// One name for the spellings that files carry.
pub(super) fn canon(n: String) -> String {
    let n = n.replace(['\u{2019}', '\u{2032}'], "'");
    let turned = |n: &str| -> Option<String> {
        let half = n.starts_with("half ");
        let rest = n.trim_start_matches("half ").replace("fov", "field of view");
        let side = ["horizontal", "vertical", "diagonal"].into_iter().find(|s| rest == format!("{s} field of view") || rest == format!("field of view {s}"));
        let base = if half { "half field of view" } else { "field of view" };
        match side {
            Some(s) => Some(format!("{base} {s}")),
            None => (rest == "field of view").then(|| base.to_string()),
        }
    };
    let one = match n.as_str() {
        "angular resolution" => "pixels per degree",
        "color uniformity" => "colour uniformity",
        "cct" | "color temperature" | "correlated color temperature" | "correlated colour temperature" => "colour temperature",
        "cie x" => "chromaticity x",
        "cie y" => "chromaticity y",
        "cie u'" => "chromaticity u'",
        "cie v'" => "chromaticity v'",
        "strehl" => "strehl ratio",
        // The illuminance at a field point as a part of the one on the axis: optics has both words for it.
        "relative illuminance" => "relative illumination",
        "rms wavefront error" | "wavefront error root mean square" => "wavefront error rms",
        "wavefront error pv" | "wavefront error p v" | "wavefront error ptv" | "wavefront error p to v" | "pv wavefront error" | "peak to valley wavefront error" => "wavefront error peak to valley",
        _ => return turned(&n).unwrap_or(n),
    };
    one.to_string()
}

/// A place and, over the whole field, how many points: without that number a file that lost its last rows would pass.
pub(super) fn place(cell: &str, count: Option<&&str>) -> Result<Scope, String> {
    match (scope_of(cell)?, count) {
        (Scope::Whole(_), Some(c)) => Ok(Scope::Whole(Some(asked_points(c)?))),
        (Scope::Whole(_), None) => Err("over the whole field this needs the number of points as its last cell, such as 9 points: without it nobody can tell that a point is missing".into()),
        (_, Some(c)) => Err(format!("\"{c}\" is one cell too many: a number of points goes with the whole field")),
        (s, None) => Ok(s),
    }
}

pub(super) fn place_text(s: &Scope) -> String {
    match s {
        Scope::Point(_, shown) => shown.clone(),
        Scope::Whole(Some(n)) => format!("whole field, {n} points"),
        _ => "whole field".into(),
    }
}

/// A maximum with a plain number, above 0.
pub(super) fn at_most(cell: &str, what: &str) -> Result<(f64, String), String> {
    match limit(cell)? {
        (None, Some(m), u) if m > 0. => Ok((m, u)),
        (None, Some(_), _) => Err(format!("a limit on {what} lies above 0")),
        _ => Err(format!("a limit on {what} is a maximum: <=")),
    }
}

pub(super) fn req(name: &str, least: Option<f64>, most: Option<f64>, own: Own) -> Req {
    Req { kind: Kind::Own, name: name.into(), freq: None, field: None, least, most, magnitude: false, dim: None, orient: None, span: None, bright: None, own: Some(own), focal: None }
}

/// None when the line is about something else.
pub(super) fn parse(head: &str, cells: &[&str]) -> Option<Result<Req, String>> {
    Some(match head {
        "pixels per degree" => display::parse_ppd(cells),
        "white point" => display::parse_white(cells),
        "colour uniformity" => display::parse_colour(cells),
        "colour temperature" => display::parse_temperature(cells),
        "wavefront error" => waves::parse_wave(cells),
        "strehl ratio" => waves::parse_strehl(cells),
        h if lens::is_head(h) => lens::parse(h, cells),
        h if meter::is_head(h) => meter::parse(h, cells),
        _ => return None,
    })
}

pub(super) fn describe(r: &Req) -> (String, String) {
    match r.own.as_ref() {
        Some(Own::Ppd(s)) => ("Pixels per degree".into(), place_text(s)),
        Some(Own::White(space, at, s)) => ("White point".into(), format!("{} {} ({}), {}", super::fmt(at[0]), super::fmt(at[1]), space.name(), place_text(s))),
        Some(Own::Colour(space, from, n)) => ("Colour uniformity".into(), format!("{}, {}, {n} points", space.name(), from.as_ref().map_or("largest pair".into(), |s| format!("from {}", place_text(s))))),
        Some(Own::Temperature(f, s)) => ("Colour temperature".into(), format!("{}, {}", f.name(), place_text(s))),
        Some(Own::Wave(w)) => ("Wavefront error".into(), w.describe()),
        Some(Own::Strehl(s)) => ("Strehl ratio".into(), place_text(s)),
        Some(Own::StrehlFromRms(wl, s)) => ("Strehl ratio".into(), format!("Marechal at {} nm, {}", super::fmt(*wl), place_text(s))),
        Some(Own::Lens(j)) => lens::describe(j),
        Some(Own::Meter(m)) => meter::describe(m),
        None => (r.name.clone(), String::new()),
    }
}

/// Why a file that may be cut inside this row is not used.
pub(super) fn cut(r: &Row) -> String {
    format!("line {} is the last of the file and has no line end, so the file may be cut off inside it; export the file again, or add a line end if it is whole", r.line)
}

pub(super) fn judge(req: &Req, rows: &[Row]) -> Verdict {
    if let Some(Own::Lens(j)) = req.own.as_ref() {
        return lens::judge(req, j, rows);
    }
    let (at, what) = describe(req);
    let mut v = Verdict { place: vec![at], what, value: None, found: "not measured".into(), least: req.least, most: req.most, unit: String::new(), answer: Answer::NotChecked("nothing to judge".into()) };
    let whole = Scope::Whole(None);
    let (unit, scope, got): (&str, &Scope, Got) = match req.own.as_ref() {
        None | Some(Own::Lens(_)) => return v,
        Some(Own::Ppd(s)) => ("ppd", s, display::ppd(s, rows)),
        Some(Own::White(space, at, s)) => ("", s, display::white(*space, *at, s, rows)),
        Some(Own::Colour(space, from, n)) => ("", &whole, display::uniformity(*space, from.as_ref(), *n, rows)),
        Some(Own::Temperature(f, s)) => ("K", s, display::temperature(*f, s, rows)),
        Some(Own::Wave(w)) => (w.unit(), w.scope.as_ref().unwrap_or(&whole), waves::wave(w, rows)),
        Some(Own::Strehl(s)) => ("", s, waves::strehl(s, rows)),
        Some(Own::StrehlFromRms(wl, s)) => ("", s, waves::strehl_from_rms(*wl, s, rows)),
        Some(Own::Meter(m)) => (m.unit, &m.scope, meter::values(m, rows)),
    };
    v.unit = unit.into();
    let (pts, group) = match got {
        Ok(g) => g,
        Err(why) => {
            v.answer = Answer::NotChecked(why);
            return v;
        }
    };
    let margin = |x: f64| req.least.map_or(f64::INFINITY, |l| x - l).min(req.most.map_or(f64::INFINITY, |m| m - x));
    let under = |x: f64| req.least.is_some_and(|l| x < l && !same(x, l));
    let over = |x: f64| req.most.is_some_and(|m| x > m && !same(x, m));
    let fails = |p: &P| under(p.hi) || over(p.lo);
    let bad = pts.iter().any(fails);
    // When a point fails, the worst is one that fails and not one that is only too close to call.
    let Some(worst) = pts.iter().filter(|p| !bad || fails(p)).min_by(|a, b| margin(a.x).total_cmp(&margin(b.x))) else { return v };
    let open = pts.iter().find(|p| under(p.lo) || over(p.hi));
    v.value = Some(worst.x);
    let say = if worst.say.is_empty() { String::new() } else { format!(", {}", worst.say) };
    let shown = beside(worst.x, req.least, req.most, unit);
    v.found = match scope {
        Scope::Whole(Some(_)) => format!("worst {shown} at {} of {} measured points{say}", worst.name, pts.len()),
        _ => format!("{shown}{say}"),
    };
    v.answer = if let Some((have, asked)) = group.filter(|g| bad && g.0 > g.1) {
        Answer::NotChecked(format!("{have} points were measured and the spec asks for {asked}; over all {have} it is {}{say}, but the {asked} points are not named, so it is not said whether they fail", text(worst.x, unit)))
    } else if bad {
        Answer::Crossed
    } else if let Some(p) = open {
        Answer::NotChecked(format!("{} is too close to the limit to call: it can lie between {} and {}{}", text(p.x, unit), text(p.lo, unit), text(p.hi, unit), if p.say.is_empty() { String::new() } else { format!(" ({})", p.say) }))
    } else if let Some(n) = short(scope, pts.len()) {
        Answer::NotChecked(format!("{} distinct points were measured, the spec asks for {n}; those that were measured hold", pts.len()))
    } else if let Some((have, asked)) = group.filter(|g| g.0 < g.1) {
        Answer::NotChecked(format!("{have} distinct points were measured, the spec asks for {asked}; over those that were measured it is {}{say}", text(worst.x, unit)))
    } else {
        Answer::Held
    };
    if matches!(v.answer, Answer::NotChecked(_)) {
        v.value = None;
    }
    v
}

/// How the numbers of these requirements were worked out, for the report.
pub(super) fn how(reqs: &[Req]) -> Vec<String> {
    let has = |f: fn(&Own) -> bool| reqs.iter().filter_map(|r| r.own.as_ref()).any(f);
    let mut out: Vec<String> = vec![];
    if has(|o| matches!(o, Own::White(..) | Own::Colour(..) | Own::Temperature(..))) {
        out.push("Colour: u' = 4x / (-2x + 12y + 3) and v' = 9y / (-2x + 12y + 3) turn CIE 1931 xy into CIE 1976 u'v' (Wikipedia, CIELUV). A colour difference is the straight distance in the space that the spec names. Both are for the 2 degree observer.".into());
    }
    if has(|o| matches!(o, Own::Temperature(..))) {
        out.push("Colour temperature: McCamy's cubic (2856 to 6504 K, error under 2 K, as Wikipedia quotes it) or the formula of Hernandez-Andres, Lee and Romero 1999 (3000 to 50000 K, error under 1.74 % on daylight), whichever the spec names. The nearest point of the Planckian locus (Krystek's approximation, 1000 to 15000 K) is worked out beside it: the larger of the stated error and the difference between the two is the doubt. More than 0.05 from the locus in CIE 1960 uv there is no colour temperature. The rounding of x and y in the file is not in the doubt.".into());
    }
    if has(|o| matches!(o, Own::Wave(..) | Own::StrehlFromRms(..))) {
        out.push("Wavefront error: nm = waves x wavelength. Waves at one wavelength are not held against waves at another: a lens has another wavefront error at each.".into());
    }
    if has(|o| matches!(o, Own::StrehlFromRms(..))) {
        out.push("Strehl ratio from the rms wavefront error s in waves: Marechal's formula (1 - (2 pi s)^2 / 2)^2, for an evenly lit pupil (Mahajan, J. Opt. Soc. Am. 72, 1258 (1982), eq 8). It reads low and never high, by less than 10 % while the ratio is above 0.6, so a limit up to that much above it is Not checked, and so is anything at 0.6 or below.".into());
    }
    if has(|o| matches!(o, Own::Meter(..))) {
        out.push(meter::how());
    }
    let jobs: Vec<&lens::Job> = reqs.iter().filter_map(|r| if let Some(Own::Lens(j)) = r.own.as_ref() { Some(j) } else { None }).collect();
    if !jobs.is_empty() {
        out.extend(lens::how(&jobs));
    }
    out
}
