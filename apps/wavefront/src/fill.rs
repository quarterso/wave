//! `wave fill MEASURED.csv, mtf, frequency 30 lp/mm, field 0.35` (row 10): a value between two measured field points, by a
//! straight line, and said to be FILLED. It takes no limit: a filled value is an estimate and is never a PASS. Nothing is filled
//! outside the measured points.

use super::cmd::*;
use super::tab;
use super::{fmt, norm, number_and_unit, Outcome};

pub const HELP: &str = "\
wave fill: a value between two measured field points, clearly marked as filled

usage:
  wave fill MEASURED.csv, mtf, frequency 30 lp/mm, field 0.35 [, orientation tangential] [--json]

MEASURED.csv has the heading quantity,frequency,field,value,unit (frequency may be left out, orientation may be added).
Frequency and field are written as in the file. The value comes from the nearest measured point below and above, by a
straight line. It is not a measurement, takes no limit, and nothing is filled outside the measured points.

exit codes: 0 told, 2 a file or line that cannot be read, 5 nothing can be filled
";

fn point(s: &str) -> Option<(f64, String)> {
    number_and_unit(s).map(|(v, u)| (v, u.to_lowercase()))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("fill", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let (mut quantity, mut freq, mut field, mut orient) = (None, None, None, None);
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase();
        if let Some(r) = low.strip_prefix("frequency ") {
            match point(r) {
                Some(p) if freq.is_none() => freq = Some(p),
                _ => return bad(&format!("\"{cell}\": one frequency, a number with its unit as in the file")),
            }
        } else if let Some(r) = low.strip_prefix("field ") {
            match point(r) {
                Some(p) if field.is_none() => field = Some(p),
                _ => return bad(&format!("\"{cell}\": one field, a number")),
            }
        } else if let Some(r) = low.strip_prefix("orientation ") {
            orient = Some(r.trim().to_string());
        } else if quantity.is_none() && !cell.contains(['<', '>']) {
            quantity = Some(norm(cell));
        } else {
            return bad(&format!("\"{cell}\" is not read; fill takes a quantity, frequency, field and orientation, and no limit"));
        }
    }
    let (Some(quantity), Some((x, xu))) = (quantity, field) else { return bad("fill needs a quantity and a field: mtf, frequency 30 lp/mm, field 0.35") };
    let path = &cli.files[0];
    let t = match read_text(path).and_then(|t| tab::read(path, &t)) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    for (k, h) in t.head.iter().enumerate() {
        if !["quantity", "frequency", "field", "value", "unit", "orientation"].contains(&h.as_str()) || t.head[..k].contains(h) {
            return bad(&format!("{path}: the column \"{h}\" is not one that fill reads, or stands twice; it could tell rows apart, so nothing is filled"));
        }
    }
    let pos = |h: &str| t.head.iter().position(|c| c == h);
    let (Some(cq), Some(cf), Some(cv), Some(cu)) = (pos("quantity"), pos("field"), pos("value"), pos("unit")) else {
        return bad(&format!("{path}: the heading needs quantity, field, value and unit"));
    };
    let (cfr, co) = (pos("frequency"), pos("orientation"));
    let mut points: Vec<(f64, f64, String)> = vec![];
    let mut named = 0;
    let mut other_unit = false;
    for (n, row) in &t.rows {
        if norm(&row[cq]) != quantity {
            continue;
        }
        let f = cfr.map_or("", |i| row[i].as_str());
        match (&freq, f.is_empty()) {
            (None, true) => {}
            (None, false) => return bad(&format!("{path}: line {n}: this quantity has a frequency; type it: frequency {f}")),
            (Some(_), true) => continue,
            (Some(want), false) => {
                if point(f).as_ref() != Some(want) {
                    continue;
                }
            }
        }
        let o = co.map_or(String::new(), |i| row[i].to_lowercase());
        match &orient {
            Some(w) if *w != o => continue,
            None if !o.is_empty() => return bad(&format!("{path}: line {n}: this row has an orientation; type it: orientation {o}")),
            _ => {}
        }
        let Some((px, pu)) = point(&row[cf]) else {
            named += 1;
            continue;
        };
        if pu != xu {
            other_unit = true;
            continue;
        }
        let v = match tab::num(path, *n, "value", &row[cv]) {
            Ok(v) => v,
            Err(e) => return bad(&e),
        };
        points.push((px, v, row[cu].to_lowercase()));
    }
    let what = format!("{quantity} at field {} {xu}", fmt(x)).trim_end().to_string();
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.);
    let exact: Vec<_> = points.iter().filter(|p| same(p.0, x)).collect();
    let below = points.iter().filter(|p| p.0 < x && !same(p.0, x)).max_by(|a, b| a.0.total_cmp(&b.0));
    let above = points.iter().filter(|p| p.0 > x && !same(p.0, x)).min_by(|a, b| a.0.total_cmp(&b.0));
    let twice = |a: f64| points.iter().filter(|p| same(p.0, a)).count() > 1;
    let item = if other_unit {
        Item::nc(&what, "rows of this quantity give the field in another unit; write all of them and yours in one unit".into())
    } else if exact.len() > 1 {
        Item::nc(&what, "this field point is measured more than once".into())
    } else if let Some(p) = exact.first() {
        Item::tagged("MEASURED", &what, V::Pass, format!("{} {}, a measured point; nothing was filled", fmt(p.1), p.2).trim_end().to_string())
    } else {
        match (below, above) {
            (Some(a), Some(b)) if twice(a.0) || twice(b.0) => Item::nc(&what, "a neighbouring field point is measured more than once".into()),
            (Some(a), Some(b)) if a.2 != b.2 => Item::nc(&what, format!("the two neighbours are in different units (\"{}\" and \"{}\")", a.2, b.2)),
            (Some(a), Some(b)) => {
                let v = a.1 + (x - a.0) / (b.0 - a.0) * (b.1 - a.1);
                let u = &a.2;
                Item::tagged("FILLED", &what, V::Pass, format!("{} {u} FILLED by a straight line between field {} ({} {u}) and field {} ({} {u}). It is not a measurement", fmt(v), fmt(a.0), fmt(a.1), fmt(b.0), fmt(b.1)))
            }
            _ => Item::nc(&what, "there is no measured point on both sides; nothing is filled outside the measured points".into()),
        }
    };
    let mut items = vec![item];
    if t.dropped {
        items.push(lost("field points"));
    }
    let mut notes = vec![];
    if named > 0 {
        notes.push(format!("{named} row(s) of this quantity have no field number and were not used."));
    }
    finish("A value between measured field points.", &notes, &items, cli.json)
}
