//! `wave eyebox EYE.csv, reference peak, level 50 %, width >= 10 mm, height >= 8 mm` (row 104): the size of an eyebox from the
//! brightness measured at many eye positions (a camera or a meter moved across the exit pupil), at a stated drop.
//!
//! The file: a heading with `x_mm`, optional `y_mm`, and one brightness column (`luminance_nit`, `luminance_cdm2` or
//! `luminance_relative`), one row for each eye position. All cells are numbers; brightness is 0 or more; a position written twice is refused.
//! The REFERENCE is typed: `reference peak` (the highest sample) or `reference at x 0 mm y 0 mm` (a sample that exists). The LEVEL is typed:
//! `level 50 %` (brightness at least 50 % of the reference) or `drop 3 dB` (at most 3 dB below it). `drop 30 %` is refused, since it can
//! mean 30 % below or 30 % of: write the level.
//! The eyebox WIDTH is the length, along x through the reference position, of the run of samples around the reference that stay at or above
//! the level; the HEIGHT is the same along y. The two ends of the run lie between the last sample inside and the first sample outside, so
//! the width is a bracket (inner = from the last sample inside on one side to the other, outer = from the first outside) with a straight-line
//! figure. A run that reaches the first or the last sample of its line has no outer end: the width is AT LEAST the inner one, and the line
//! cannot fail the limit (a larger eyebox may lie beyond what was measured). PASS needs the inner width to hold the limit; FAIL needs the
//! outer width to miss it. With `reference peak` and the highest sample at the edge of everything measured, the true peak may be higher
//! and the true level higher, so a PASS is not given.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave eyebox: the width and height of an eyebox from brightness measured at eye positions, at a stated drop

usage:
  wave eyebox EYE.csv, reference peak, level 50 %, width >= 10 mm, height >= 8 mm [--json]
  wave eyebox EYE.csv, reference at x 0 mm y 0 mm, drop 3 dB, width >= 10 mm
  wave eyebox EYE.csv LIMITS.txt            the same, as one line in a file

EYE.csv has a heading, with one row for each eye position (made-up example):
  x_mm,y_mm,luminance_nit
  -6,0,40
  -4,0,310
The columns are x_mm, optional y_mm and one of luminance_nit, luminance_cdm2, luminance_relative. Brightness is 0 or more.
reference     peak (the highest sample), or at x 0 mm y 0 mm (a sample that is in the file; leave y out for a table along x only).
level / drop  level 50 %: the eyebox is where brightness is at least 50 % of the reference. drop 3 dB: at most 3 dB below it.
              drop 30 % is refused (30 % below or 30 % of?): write level 70 %.
width, height the length of the run of samples around the reference, along x (width, at the y of the reference) or along y (height, at
              its x), that stay at or above the level. Both take >= and mm. Its two ends are between samples, so it is given as a bracket:
              inner (samples inside) and outer (first samples outside) and a straight-line figure. A line needs at least 5 samples, and a PASS
              needs no step in the run of more than a quarter of it (this program's own rule): a dark band there would not be seen.
A run that reaches the end of what was measured is \"at least\": it may pass, but never fail. With reference peak and the highest sample at
the very edge of everything measured, a PASS is not given (the true peak may be higher). Two samples with the highest value make
reference peak Not checked: name the reference. A last line with no line end is not used, and the answer is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

#[derive(Clone, Copy)]
struct Pt {
    x: f64,
    y: f64,
    v: f64,
}

struct Data {
    pts: Vec<Pt>,
    two_d: bool,
    unit: String,
    dropped: bool,
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * (1. + a.abs().max(b.abs()))
}

fn read(name: &str, text: &str) -> Result<Data, String> {
    let t = tab::read(name, text)?;
    let known = ["x_mm", "y_mm", "luminance_nit", "luminance_cdm2", "luminance_relative"];
    for h in &t.head {
        if !known.contains(&h.as_str()) {
            return Err(format!("{name}: the column \"{h}\" is not one that this command reads ({}); nothing is skipped in silence", known.join(", ")));
        }
    }
    for (k, h) in t.head.iter().enumerate() {
        if t.head[..k].contains(h) {
            return Err(format!("{name}: the column \"{h}\" stands twice"));
        }
    }
    let pos = |h: &str| t.head.iter().position(|c| c == h);
    let xi = pos("x_mm").ok_or_else(|| format!("{name}: the heading has no x_mm column (the eye position in mm)"))?;
    let yi = pos("y_mm");
    let lum: Vec<&str> = known[2..].iter().cloned().filter(|h| pos(h).is_some()).collect();
    if lum.len() != 1 {
        return Err(format!("{name}: the heading needs exactly one brightness column: luminance_nit, luminance_cdm2 or luminance_relative"));
    }
    let vi = pos(lum[0]).unwrap_or(0);
    if t.rows.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    let mut pts: Vec<Pt> = vec![];
    for (n, cs) in &t.rows {
        let x = tab::num(name, *n, "x position", &cs[xi])?;
        let y = if let Some(i) = yi { tab::num(name, *n, "y position", &cs[i])? } else { 0. };
        let v = tab::num(name, *n, "brightness", &cs[vi])?;
        if v < 0. {
            return Err(format!("{name}: line {n}: a brightness of {} is below 0", fmt(v)));
        }
        if pts.iter().any(|p| near(p.x, x) && near(p.y, y)) {
            return Err(format!("{name}: line {n}: the eye position x {} mm, y {} mm is given twice; nothing is averaged", fmt(x), fmt(y)));
        }
        pts.push(Pt { x, y, v });
    }
    Ok(Data { pts, two_d: yi.is_some(), unit: lum[0]["luminance_".len()..].to_string(), dropped: t.dropped })
}

enum Refr {
    Peak,
    At(f64, Option<f64>),
}

struct Spec {
    refr: Refr,
    frac: f64,
    level_text: String,
    width: Option<f64>,
    height: Option<f64>,
}

fn mm(c: &str, body: &str, what: &str) -> Result<f64, String> {
    let (v, u) = number_and_unit(body).ok_or_else(|| format!("\"{c}\": {what} needs a number in mm"))?;
    if u.to_lowercase() != "mm" {
        return Err(format!("\"{c}\": {what} is in mm"));
    }
    Ok(v)
}

fn spec(line: &str) -> Result<Spec, String> {
    let (mut refr, mut level, mut width, mut height): (Option<Refr>, Option<(f64, String)>, Option<f64>, Option<f64>) = (None, None, None, None);
    for c in cells(line) {
        let low = c.to_lowercase();
        if low.starts_with("reference") {
            let rest = low["reference".len()..].trim().to_string();
            let r = if rest == "peak" {
                Refr::Peak
            } else if let Some(body) = rest.strip_prefix("at") {
                let body = body.trim();
                let (xs, ys) = match body.find(" y ") {
                    Some(i) => (&body[..i], Some(&body[i + 3..])),
                    None => (body, None),
                };
                let xs = xs.strip_prefix('x').ok_or_else(|| format!("\"{c}\": the reference is written reference at x 0 mm y 0 mm"))?;
                Refr::At(mm(c, xs, "the x of the reference")?, match ys {
                    Some(y) => Some(mm(c, y, "the y of the reference")?),
                    None => None,
                })
            } else {
                return Err(format!("\"{c}\": the reference is peak, or at x 0 mm y 0 mm: it is never assumed"));
            };
            if refr.replace(r).is_some() {
                return Err("two references in one line".into());
            }
        } else if low.starts_with("level") || low.starts_with("drop") {
            let word = if low.starts_with("level") { "level" } else { "drop" };
            let (v, u) = number_and_unit(&low[word.len()..]).ok_or_else(|| format!("\"{c}\": {word} needs a number and its unit"))?;
            let (frac, text) = if word == "level" {
                if u != "%" || !(v > 0. && v <= 100.) {
                    return Err(format!("\"{c}\": a level is written level 50 % (above 0 and at most 100)"));
                }
                (v / 100., format!("level {} % of the reference", fmt(v)))
            } else {
                if u == "%" {
                    return Err(format!("\"{c}\": drop 30 % can mean 30 % below or 30 % of the reference: write level 70 % (at least 70 % of it) or drop 1.5 dB"));
                }
                if u != "db" || !(v >= 0.) {
                    return Err(format!("\"{c}\": a drop is written drop 3 dB (0 or more)"));
                }
                (10f64.powf(-v / 10.), format!("drop {} dB below the reference", fmt(v)))
            };
            if level.replace((frac, text)).is_some() {
                return Err("two levels in one line".into());
            }
        } else {
            let l = limit(c)?;
            let slot = match l.name.as_str() {
                "width" | "eyebox width" => &mut width,
                "height" | "eyebox height" => &mut height,
                other => return Err(format!("\"{other}\" is not a quantity of eyebox: width, height")),
            };
            if l.op != Op::Ge {
                return Err(format!("\"{c}\": an eyebox takes >= (a larger one is better)"));
            }
            if l.unit.to_lowercase() != "mm" || !(l.value > 0.) {
                return Err(format!("\"{c}\": an eyebox size is a length above 0 in mm"));
            }
            if slot.replace(l.value).is_some() {
                return Err(format!("{} is given twice", l.name));
            }
        }
    }
    let refr = refr.ok_or("the reference is not typed: reference peak, or reference at x 0 mm y 0 mm. It is never assumed")?;
    let (frac, level_text) = level.ok_or("the level is not typed: level 50 %, or drop 3 dB. It is never assumed")?;
    if width.is_none() && height.is_none() {
        return Err("the line has no limit: width >= 10 mm, height >= 8 mm".into());
    }
    Ok(Spec { refr, frac, level_text, width, height })
}

struct Span {
    inner: f64,
    outer: Option<f64>,
    mid: Option<f64>,
    from: f64,
    to: f64,
    n: usize,
    /// The widest step between two samples of the run, and where it begins.
    step: (f64, f64),
}

/// The run of samples around `i` that stay at or above `level`, on a line of (position, brightness) sorted by position.
fn run_of(line: &[(f64, f64)], i: usize, level: f64) -> Span {
    let n = line.len();
    let (mut l, mut r) = (i, i);
    while l > 0 && Op::Ge.holds(line[l - 1].1, level) {
        l -= 1;
    }
    while r + 1 < n && Op::Ge.holds(line[r + 1].1, level) {
        r += 1;
    }
    let inner = line[r].0 - line[l].0;
    let bounded = l > 0 && r + 1 < n;
    let (outer, mid) = if bounded {
        let (pa, va, pb, vb) = (line[l - 1].0, line[l - 1].1, line[l].0, line[l].1);
        let xl = pb - (vb - level) / (vb - va) * (pb - pa);
        let (pc, vc, pd, vd) = (line[r].0, line[r].1, line[r + 1].0, line[r + 1].1);
        let xr = pc + (vc - level) / (vc - vd) * (pd - pc);
        (Some(line[r + 1].0 - line[l - 1].0), Some(xr - xl))
    } else {
        (None, None)
    };
    let step = line[l..=r].windows(2).map(|w| (w[1].0 - w[0].0, w[0].0)).fold((0., line[l].0), |a, b| if b.0 > a.0 { b } else { a });
    Span { inner, outer, mid, from: line[l].0, to: line[r].0, n: r - l + 1, step }
}

fn judge(what: &str, line: Vec<(f64, f64)>, i: usize, level: f64, lim: f64, along: &str, peak_edge: bool, unit: &str) -> Item {
    if line.len() < 5 {
        return Item::nc(what, format!("only {} samples lie on the line along {along} through the reference: at least 5 are needed (this program's own rule)", line.len()));
    }
    let r = run_of(&line, i, level);
    let lvl = format!("level {} {unit}", fmt(level));
    let body = match (r.outer, r.mid) {
        (Some(o), Some(m)) => format!("{} mm by a straight line (between {} mm, the samples inside, and {} mm, the first samples outside; {} samples from {} to {} mm; {lvl})", d2(m), d2(r.inner), d2(o), r.n, fmt(r.from), fmt(r.to)),
        _ => format!("at least {} mm: the run reaches the end of what was measured ({} samples from {} to {} mm; {lvl}), so a larger eyebox may lie beyond it", d2(r.inner), r.n, fmt(r.from), fmt(r.to)),
    };
    if Op::Ge.holds(r.inner, lim) {
        // Bright at the samples says nothing of what lies between two that are far apart.
        if r.step.0 > r.inner / 4. + 1e-9 * r.inner {
            return Item::nc(what, format!("{body}; the samples hold, but nothing is measured for {} mm after {} mm, more than a quarter of the run: a dark band there would not be seen (this program's own rule)", fmt(r.step.0), fmt(r.step.1)));
        }
        let places: Vec<f64> = line.iter().map(|p| p.0).collect();
        if let Some(h) = quarter_report::gaps::in_sweep(&places, r.from, r.to) {
            return Item::nc(what, format!("{body}; the samples hold, but nothing is measured from {} to {} mm, where one comes every {} mm: a dark band there would not be seen", fmt(h.from), fmt(h.to), fmt(h.usual)));
        }
        if peak_edge {
            return Item::nc(what, format!("{body}; the highest sample, taken as the reference, is at the edge of what was measured: the true peak may be higher and the true level higher, so a PASS is not given. Type reference at ..."));
        }
        return Item::new(what, V::Pass, format!("{body}; margin {} mm on the inner width", d2(r.inner - lim)));
    }
    match r.outer {
        Some(o) if !Op::Ge.holds(o, lim) => Item::new(what, V::Fail, format!("{body}; margin {} mm on the outer width", d2(o - lim))),
        Some(_) => Item::nc(what, format!("{body}; the limit of {} mm lies inside the bracket, because the ends are between samples. A finer step would tell", fmt(lim))),
        None => Item::nc(what, format!("{body}; the limit of {} mm is not reached by what was measured, and more may lie beyond", fmt(lim))),
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("eyebox", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("eyebox needs one line: reference peak, level 50 %, width >= 10 mm; see: wave eyebox --help");
    }
    let sp = match spec(&cli.lines[0]) {
        Ok(s) => s,
        Err(e) => return bad(&format!("limit line: {e}")),
    };
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let d = match read(path, &text) {
        Ok(d) => d,
        Err(e) => return bad(&e),
    };
    let head = format!("wave eyebox: {} ({} eye positions, brightness in {}, {})", base(path), d.pts.len(), d.unit, if d.two_d { "x and y" } else { "x only" });
    let (xmin, xmax) = d.pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.x), a.1.max(p.x)));
    let (ymin, ymax) = d.pts.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, p| (a.0.min(p.y), a.1.max(p.y)));
    let mut items: Vec<Item> = vec![];
    let mut notes = vec!["the eyebox is the run of samples around the reference that stay at or above the level; its ends lie between samples, so it is a bracket, and a run that reaches the edge of the measurement is \"at least\"".to_string()];
    // The reference sample.
    let mut peak_edge = false;
    let mut refp: Option<Pt> = None;
    let mut why: Option<String> = None;
    match sp.refr {
        Refr::Peak => {
            let vmax = d.pts.iter().map(|p| p.v).fold(f64::NEG_INFINITY, f64::max);
            let ties: Vec<&Pt> = d.pts.iter().filter(|p| p.v == vmax).collect();
            if ties.len() > 1 {
                why = Some(format!("{} samples share the highest value {}: say which is the reference (reference at x 0 mm y 0 mm)", ties.len(), fmt(vmax)));
            } else {
                let p = *ties[0];
                peak_edge = near(p.x, xmin) || near(p.x, xmax) || (d.two_d && (near(p.y, ymin) || near(p.y, ymax)));
                refp = Some(p);
            }
        }
        Refr::At(x, y) => {
            if d.two_d && y.is_none() {
                why = Some("the file has y_mm: the reference needs its y (reference at x 0 mm y 0 mm)".into());
            } else if !d.two_d && y.is_some() {
                why = Some("the file has no y_mm column, and the reference names a y".into());
            } else {
                match d.pts.iter().find(|p| near(p.x, x) && y.map_or(true, |yy| near(p.y, yy))) {
                    Some(p) => refp = Some(*p),
                    None => why = Some(format!("no sample lies at x {} mm{}: a reference is a measured eye position, and none is picked near it", fmt(x), y.map_or(String::new(), |yy| format!(", y {} mm", fmt(yy))))),
                }
            }
        }
    }
    match (refp, why) {
        (Some(p), _) if p.v <= 0. => {
            for (w, lim) in [("width", sp.width), ("height", sp.height)] {
                if let Some(l) = lim {
                    items.push(Item::nc(&format!("eyebox {w} >= {} mm", fmt(l)), "the reference brightness is 0: there is no level to measure from".into()));
                }
            }
        }
        (Some(p), _) => {
            let level = sp.frac * p.v;
            notes.push(format!("reference: the sample at x {} mm{} with {} {}; {} = {} {}", fmt(p.x), if d.two_d { format!(", y {} mm", fmt(p.y)) } else { String::new() }, fmt(p.v), d.unit, sp.level_text, fmt(level), d.unit));
            if let Some(l) = sp.width {
                let mut line: Vec<(f64, f64)> = d.pts.iter().filter(|q| near(q.y, p.y)).map(|q| (q.x, q.v)).collect();
                line.sort_by(|a, b| a.0.total_cmp(&b.0));
                let i = line.iter().position(|q| near(q.0, p.x)).unwrap_or(0);
                items.push(judge(&format!("eyebox width >= {} mm", fmt(l)), line, i, level, l, "x", peak_edge, &d.unit));
            }
            if let Some(l) = sp.height {
                let what = format!("eyebox height >= {} mm", fmt(l));
                if !d.two_d {
                    items.push(Item::nc(&what, "the file has no y_mm column: a height cannot be measured".into()));
                } else {
                    let mut line: Vec<(f64, f64)> = d.pts.iter().filter(|q| near(q.x, p.x)).map(|q| (q.y, q.v)).collect();
                    line.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let i = line.iter().position(|q| near(q.0, p.y)).unwrap_or(0);
                    items.push(judge(&what, line, i, level, l, "y", peak_edge, &d.unit));
                }
            }
        }
        (None, w) => {
            let w = w.unwrap_or_default();
            for (name, lim) in [("width", sp.width), ("height", sp.height)] {
                if let Some(l) = lim {
                    items.push(Item::nc(&format!("eyebox {name} >= {} mm", fmt(l)), w.clone()));
                }
            }
        }
    }
    if d.dropped {
        items.push(lost("eye positions"));
        notes.push("the last line has no line end, so its last row may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, cli.json)
}
