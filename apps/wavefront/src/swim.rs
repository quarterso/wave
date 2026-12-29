//! `wave swim TABLE.csv, swim <= 3 arcmin` (row 105): pupil swim, the shift of where a displayed point appears when the eye pupil
//! moves, from distortion tables taken at several pupil positions.
//!
//! The file: a heading and one row for each pupil position and field point:
//!   pupil_x_mm, [pupil_y_mm], field_x_deg, [field_y_deg], seen_x_deg (or seen_x_arcmin), [seen_y_deg or seen_y_arcmin]
//! `seen` is where that field point appears, as an angle from the eye axis, with the pupil at that position (a distortion table read as
//! an apparent angle). The y columns come together or not at all: with none, the table is one meridian. Every cell is a number.
//! PARALLAX. When the virtual image lies at a finite distance d, a point that stands still in space is seen under another angle from another pupil
//! position (atan(X / d - p / d) for a point X of the image and the pupil at p): 4 mm of eye movement at 1.5 m is 9.17 arcmin. That is what a real object
//! does and no swim. So the image distance is typed, and each place is first turned into the point of the image that it shows, as seen from the pupil
//! position 0: atan(tan(seen) + p / d), in x and in y. With the image at infinity (or the parallax already taken out of the table) nothing changes. Without
//! the image distance a limit is Not checked: the shift with the parallax in it may be more or less than the swim.
//! For one field point the swim is the largest distance between its apparent places over every two pupil positions of the file
//! (Euclidean in x and y), in arcminutes (1 deg = 60 arcmin); the swim rate divides each such distance by the distance of the two pupil
//! positions in mm. Only pupil positions in the file count: between them nothing is measured. A field point that is missing at one of the
//! pupil positions is never filled in: the swim is judged from the others, and a PASS needs every field point at every position.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave swim: pupil swim from distortion tables at several pupil positions, in arcminutes

usage:
  wave swim TABLE.csv, image distance 1.5 m, swim <= 3 arcmin [, swim rate <= 1.5 arcmin/mm] [--json]
  wave swim TABLE.csv LIMITS.txt            the image distance and one limit for each line

TABLE.csv has one row for each pupil position and field point (made-up example):
  pupil_x_mm,pupil_y_mm,field_x_deg,field_y_deg,seen_x_deg,seen_y_deg
  0,0,10,0,10.020,0.000
  2,0,10,0,10.046,0.010
The pupil position is in mm, the field point in degrees, and where it appears (seen) in degrees or arcminutes, as its heading says.
The y columns come in sets (pupil_y_mm, field_y_deg and seen_y_*) or not at all, for a table along one line.
image distance   from the eye to the virtual image (m, cm or mm), or infinity. A point at 1.5 m is seen 9.17 arcmin further to the left when the eye moves
             4 mm to the right, as any real object is. That parallax is no swim and is taken out. Seen and pupil position count positive to the same
             side. Write image distance infinity for an image at infinity, or when your table has the parallax taken out already. Without it: Not checked.
swim         for each field point the largest distance between its apparent places over every two pupil positions in the file, in arcmin;
             the answer is the largest of them and names the field point and the two pupil positions. Limit unit: arcmin or deg.
swim rate    the same distance divided by the distance of the two pupil positions: arcmin/mm.
Both take <=. At least 2 pupil positions are needed. A field point that is missing at one pupil position, or a pupil position or field point
written twice, is never filled in or averaged: the second is refused with its line; the first leaves a PASS impossible (FAIL if the points
that are there already fail). Only the pupil positions in the file count; the eye between them is not measured.
A last line with no line end is not used, and the answer is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

struct Row {
    pupil: (f64, f64),
    field: (f64, f64),
    seen: (f64, f64),
}

struct Table {
    rows: Vec<Row>,
    two_d: bool,
    dropped: bool,
}

fn read(name: &str, text: &str) -> Result<Table, String> {
    let t = tab::read(name, text)?;
    let known = ["pupil_x_mm", "pupil_y_mm", "field_x_deg", "field_y_deg", "seen_x_deg", "seen_x_arcmin", "seen_y_deg", "seen_y_arcmin"];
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
    let px = pos("pupil_x_mm").ok_or_else(|| format!("{name}: the heading has no pupil_x_mm column"))?;
    let fx = pos("field_x_deg").ok_or_else(|| format!("{name}: the heading has no field_x_deg column"))?;
    let (sxd, sxa) = (pos("seen_x_deg"), pos("seen_x_arcmin"));
    let (sx, sxs) = match (sxd, sxa) {
        (Some(i), None) => (i, 60.),
        (None, Some(i)) => (i, 1.),
        _ => return Err(format!("{name}: the heading needs one of seen_x_deg and seen_x_arcmin")),
    };
    let (py, fy) = (pos("pupil_y_mm"), pos("field_y_deg"));
    let (syd, sya) = (pos("seen_y_deg"), pos("seen_y_arcmin"));
    let seen_y = match (syd, sya) {
        (Some(i), None) => Some((i, 60.)),
        (None, Some(i)) => Some((i, 1.)),
        (None, None) => None,
        _ => return Err(format!("{name}: seen_y stands in degrees and in arcminutes")),
    };
    let two_d = py.is_some();
    if two_d != fy.is_some() || two_d != seen_y.is_some() {
        return Err(format!("{name}: pupil_y_mm, field_y_deg and seen_y_deg (or seen_y_arcmin) come together or not at all"));
    }
    if t.rows.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    let mut rows: Vec<Row> = vec![];
    for (n, cs) in &t.rows {
        let g = |i: usize, what: &str| tab::num(name, *n, what, &cs[i]);
        let pupil = (g(px, "pupil x")?, if let Some(i) = py { g(i, "pupil y")? } else { 0. });
        let field = (g(fx, "field x")?, if let Some(i) = fy { g(i, "field y")? } else { 0. });
        let seen = (g(sx, "seen x")? * sxs, if let Some((i, k)) = seen_y { g(i, "seen y")? * k } else { 0. });
        if rows.iter().any(|r| near(r.pupil, pupil) && near(r.field, field)) {
            return Err(format!("{name}: line {n}: the field point ({}, {}) deg at the pupil position ({}, {}) mm is given twice; nothing is averaged", fmt(field.0), fmt(field.1), fmt(pupil.0), fmt(pupil.1)));
        }
        rows.push(Row { pupil, field, seen });
    }
    Ok(Table { rows, two_d, dropped: t.dropped })
}

fn near(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() <= 1e-9 * (1. + a.0.abs()) && (a.1 - b.1).abs() <= 1e-9 * (1. + a.1.abs())
}

#[derive(Clone, Copy, PartialEq)]
enum Q {
    Swim,
    Rate,
}

/// The limits of a line. An image distance goes into `dist`, in mm.
fn spec(line: &str, dist: &mut Option<f64>) -> Result<Vec<(Q, f64, String)>, String> {
    let mut out: Vec<(Q, f64, String)> = vec![];
    for c in cells(line) {
        if let Some(rest) = c.to_lowercase().strip_prefix("image distance") {
            let d = match rest.trim() {
                "infinity" | "inf" => f64::INFINITY,
                r => match number_and_unit(r).and_then(|(v, u)| super::unit(&u).filter(|k| k.0 == super::Dim::Length).map(|k| v * k.1)) {
                    Some(d) if d > 0. && d.is_finite() => d,
                    _ => return Err(format!("\"{c}\": write image distance 1.5 m (above 0, in m, cm or mm), or image distance infinity")),
                },
            };
            if dist.replace(d).is_some() {
                return Err("the image distance is given twice".into());
            }
            continue;
        }
        let l = limit(c)?;
        if l.op != Op::Le {
            return Err(format!("\"{c}\": a swim takes <= (less shift is better)"));
        }
        if !(l.value >= 0.) {
            return Err(format!("\"{c}\": a swim limit is 0 or more"));
        }
        let u = l.unit.to_lowercase().replace(' ', "");
        let (q, v, t) = match l.name.as_str() {
            "swim" | "pupil swim" => match u.as_str() {
                "arcmin" | "arcmins" | "'" | "arcminutes" | "arcminute" => (Q::Swim, l.value, format!("swim <= {} arcmin", fmt(l.value))),
                "deg" | "°" | "degree" | "degrees" => (Q::Swim, l.value * 60., format!("swim <= {} deg", fmt(l.value))),
                _ => return Err(format!("\"{c}\": a swim is in arcmin or deg: swim <= 3 arcmin")),
            },
            "swim rate" | "pupil swim rate" => match u.as_str() {
                "arcmin/mm" | "'/mm" => (Q::Rate, l.value, format!("swim rate <= {} arcmin/mm", fmt(l.value))),
                "deg/mm" | "°/mm" => (Q::Rate, l.value * 60., format!("swim rate <= {} deg/mm", fmt(l.value))),
                _ => return Err(format!("\"{c}\": a swim rate is in arcmin/mm or deg/mm")),
            },
            other => return Err(format!("\"{other}\" is not a quantity of swim: swim, swim rate")),
        };
        if out.iter().any(|o| o.0 == q) {
            return Err(format!("{} is given twice", if q == Q::Swim { "swim" } else { "swim rate" }));
        }
        out.push((q, v, t));
    }
    Ok(out)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("swim", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("swim needs a limit: swim <= 3 arcmin; see: wave swim --help");
    }
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let mut tb = match read(path, &text) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let mut limits: Vec<(Q, f64, String)> = vec![];
    let mut dist: Option<f64> = None;
    for (i, l) in cli.lines.iter().enumerate() {
        match spec(l, &mut dist) {
            Ok(v) => {
                for x in v {
                    if limits.iter().any(|o| o.0 == x.0) {
                        return bad(&format!("limit line {}: the same limit is given twice", i + 1));
                    }
                    limits.push(x);
                }
            }
            Err(e) => return bad(&format!("limit line {}: {e}", i + 1)),
        }
    }
    if limits.is_empty() {
        return bad("swim needs a limit: swim <= 3 arcmin; see: wave swim --help");
    }
    if let Some(d) = dist.filter(|d| d.is_finite()) {
        // The point of the image that is seen, under the angle from the pupil position 0. Angles in arcmin.
        let still = |seen: f64, p: f64| ((seen / 60.).to_radians().tan() + p / d).atan().to_degrees() * 60.;
        for r in &mut tb.rows {
            if r.seen.0.abs() >= 5400. || r.seen.1.abs() >= 5400. {
                return bad(&format!("{path}: a point is seen at 90 deg or more, where the parallax of an image plane cannot be taken out"));
            }
            r.seen = (still(r.seen.0, r.pupil.0), still(r.seen.1, r.pupil.1));
        }
    }
    // The pupil positions and the field points that the file holds.
    let mut pupils: Vec<(f64, f64)> = vec![];
    let mut fields: Vec<(f64, f64)> = vec![];
    for r in &tb.rows {
        if !pupils.iter().any(|&p| near(p, r.pupil)) {
            pupils.push(r.pupil);
        }
        if !fields.iter().any(|&f| near(f, r.field)) {
            fields.push(r.field);
        }
    }
    let at = |p: (f64, f64), f: (f64, f64)| tb.rows.iter().find(|r| near(r.pupil, p) && near(r.field, f)).map(|r| r.seen);
    let mut missing: Option<((f64, f64), (f64, f64))> = None;
    // Largest shift, and largest rate: (value, field, pupil a, pupil b).
    let mut best: Option<(f64, (f64, f64), (f64, f64), (f64, f64))> = None;
    let mut best_rate: Option<(f64, (f64, f64), (f64, f64), (f64, f64))> = None;
    for &f in &fields {
        for (i, &pa) in pupils.iter().enumerate() {
            for &pb in &pupils[i + 1..] {
                let (Some(sa), Some(sb)) = (at(pa, f), at(pb, f)) else {
                    if missing.is_none() {
                        missing = Some((f, if at(pa, f).is_none() { pa } else { pb }));
                    }
                    continue;
                };
                let d = ((sa.0 - sb.0).powi(2) + (sa.1 - sb.1).powi(2)).sqrt();
                let mm = ((pa.0 - pb.0).powi(2) + (pa.1 - pb.1).powi(2)).sqrt();
                if best.map_or(true, |b| d > b.0) {
                    best = Some((d, f, pa, pb));
                }
                let rate = d / mm;
                if best_rate.map_or(true, |b| rate > b.0) {
                    best_rate = Some((rate, f, pa, pb));
                }
            }
        }
    }
    let pshow = |p: (f64, f64)| if tb.two_d { format!("({}, {}) mm", fmt(p.0), fmt(p.1)) } else { format!("{} mm", fmt(p.0)) };
    let fshow = |f: (f64, f64)| if tb.two_d { format!("({}, {}) deg", fmt(f.0), fmt(f.1)) } else { format!("{} deg", fmt(f.0)) };
    let mut items: Vec<Item> = vec![];
    for (q, lim, text) in &limits {
        let found = if *q == Q::Swim { best } else { best_rate };
        let unit = if *q == Q::Swim { "arcmin" } else { "arcmin/mm" };
        let item = if pupils.len() < 2 {
            Item::nc(text, format!("{} pupil position in the file: swim is a change between at least 2", pupils.len()))
        } else if let Some((v, f, pa, pb)) = found {
            let body = format!("{} {unit} (field point {}, between the pupil positions {} and {}; margin {} {unit}); {} pupil positions and {} field points in the file", d3(v), fshow(f), pshow(pa), pshow(pb), d3(lim - v), pupils.len(), fields.len());
            if dist.is_none() {
                Item::nc(text, format!("the image distance was not typed, so the parallax of a virtual image that is near cannot be told from swim (image distance 1.5 m, or infinity). With it still in: {body}"))
            } else if !Op::Le.holds(v, *lim) {
                Item::new(text, V::Fail, body)
            } else if let Some((mf, mp)) = missing {
                Item::nc(text, format!("every pair that could be compared holds (largest {body}), but the field point {} has no row at the pupil position {}: it is never filled in", fshow(mf), pshow(mp)))
            } else {
                Item::new(text, V::Pass, body)
            }
        } else {
            Item::nc(text, "no field point has a row at two pupil positions".into())
        };
        items.push(item);
    }
    if tb.dropped {
        items.push(lost("rows"));
    }
    let head = format!("wave swim: {} ({} rows, {} pupil positions, {} field points, {})", base(path), tb.rows.len(), pupils.len(), fields.len(), if tb.two_d { "x and y" } else { "one line, x only" });
    let mut notes = vec!["swim is the distance between where one field point appears at two pupil positions of the file, in arcmin (1 deg = 60 arcmin); the eye between those positions is not measured".to_string()];
    match dist {
        Some(d) if d.is_finite() => notes.push(format!("the virtual image is taken as a flat plane {} mm from the eye, and the parallax of the pupil positions to it is taken out; seen and pupil position count positive to the same side", fmt(d))),
        Some(_) => notes.push("no parallax was taken out: the image is at infinity, or the table is without it, as typed".into()),
        None => {}
    }
    if tb.dropped {
        notes.push("the last line has no line end, so its last row may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, cli.json)
}
