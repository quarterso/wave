//! `wave align PLAN.csv, rows 5, rss <= 22 um, worst case <= 40 um, measured rss <= 10 um` (row 128): an alignment plan. A tolerance on the tilt or the
//! decentre of each element, what each does to the whole (a sensitivity), and what was measured, against a total that is typed.
//!
//! PLAN.csv: a heading with `element` (a name), `kind` (tilt or decentre), `tolerance` (a number and a unit: an angle for a tilt, a length for a decentre),
//! `sensitivity` (a number and a unit written effect/error: `1.5 um/arcmin` for a tilt, `0.4 um/um` for a decentre: what one unit of the error does to the total),
//! and optionally `measured` (a number and a unit; a blank cell means "not measured" and is told). One row for each (element, kind): a pair twice is refused.
//! `rows N` is typed, and must equal the number of rows: a file that lost a row is refused.
//! The effect of a row is |sensitivity| x |error| (the same unit of effect for all rows and for the limits: a length, or an angle). Planned: the tolerance. Measured: the
//! measured value. WORST CASE is the sum of the effects (every error at its limit, in the worst direction for every other). RSS is sqrt(sum of squares), the sum of independent
//! random errors; it is a statistical figure and is NOT a bound. The limits are typed: `rss <= 22 um` and `worst case <= 40 um` judge the PLAN, `measured rss` and
//! `measured worst case` judge what was MEASURED. The sensitivities are taken as linear and independent (a small error: the effect is proportional), and are the person's.
//! Each measured value is also held against its own tolerance: |measured| <= tolerance (PASS, FAIL with the margin; a blank is Not checked).

use super::cmd::*;
use super::measure::{dim_words, unit_of, Dim};
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave align: an alignment plan against a total, by root sum square and by worst case

usage:
  wave align PLAN.csv, rows 5, rss <= 22 um, worst case <= 40 um, measured rss <= 10 um, measured worst case <= 19.2 um [--json]

PLAN.csv has a heading and one row for each tilt or decentre (made-up example):
  element,kind,tolerance,sensitivity,measured
  L1,tilt,2 arcmin,1.5 um/arcmin,1.2 arcmin
  L1,decentre,30 um,0.4 um/um,-10 um
  M1,tilt,1 arcmin,6 um/arcmin,
kind is tilt (a tolerance in deg, arcmin, arcsec, mrad, urad or rad) or decentre (mm, um, cm or m). sensitivity is what one unit of that error does to the total,
written effect/error: um/arcmin, um/um, mrad/mm. All the sensitivities and all the limits have the same kind of effect (all lengths or all angles).
measured is optional; a blank cell is \"not measured\" (never 0). A pair (element, kind) twice is refused. rows 5 is typed and must be the number of rows.
effect of a row = |sensitivity| x |error|.  worst case = the sum of the effects, rss = the root of the sum of their squares.
rss <= 22 um and worst case <= 40 um judge the plan (the tolerances); measured rss and measured worst case judge the measured values (every row must have one).
Each measured value is also held against its own tolerance. RSS is the sum of independent random errors: it is not a bound; the worst case is.
The sensitivities are linear and are yours; nothing about the optics is worked out.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 not checked
";

struct Row {
    line: usize,
    element: String,
    tilt: bool,
    /// Tolerance and measured in base units (rad or m), and the unit of the error as typed.
    tol: f64,
    meas: Option<f64>,
    err_unit: String,
    err_k: f64,
    tol_typed: String,
    sens: f64,
    sens_typed: String,
    /// Effect in the base unit of the effect (m or rad).
    eff_dim: Dim,
}

fn read(name: &str, text: &str) -> Result<(Vec<Row>, bool, bool), String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["element", "kind", "tolerance", "sensitivity", "measured"])?;
    let ei = tab::need(name, &t.head, "element", "a name for each element")?;
    let ki = tab::need(name, &t.head, "kind", "tilt or decentre")?;
    let ti = tab::need(name, &t.head, "tolerance", "a number and a unit")?;
    let si = tab::need(name, &t.head, "sensitivity", "the effect of one unit of the error")?;
    let mi = tab::find(&t.head, "measured");
    if t.rows.is_empty() {
        return Err(format!("{name}: no rows"));
    }
    let mut rows: Vec<Row> = vec![];
    for (n, cs) in &t.rows {
        let element = cs[ei].clone();
        if element.is_empty() {
            return Err(format!("{name}: line {n}: the element has no name"));
        }
        let tilt = match cs[ki].to_lowercase().as_str() {
            "tilt" => true,
            "decentre" | "decenter" => false,
            other => return Err(format!("{name}: line {n}: the kind \"{other}\" is tilt or decentre")),
        };
        if rows.iter().any(|r| r.element == element && r.tilt == tilt) {
            return Err(format!("{name}: line {n}: {element} {} stands twice", cs[ki]));
        }
        let dim = if tilt { Dim::Ang } else { Dim::Len };
        let val = |what: &str, c: &str| -> Result<(f64, f64, String), String> {
            if c.is_empty() {
                return Err(format!("{name}: line {n}: the {what} is blank; a blank is never read as 0"));
            }
            let (v, u) = number_and_unit(c).ok_or_else(|| format!("{name}: line {n}: \"{c}\" is not a number and a unit ({what})"))?;
            if u.is_empty() {
                return Err(format!("{name}: line {n}: the {what} \"{c}\" needs its unit, {}", dim_words(dim)));
            }
            let k = unit_of(dim, &u).ok_or_else(|| format!("{name}: line {n}: \"{u}\" is not {} ({what})", dim_words(dim)))?;
            Ok((v, k, u))
        };
        let (tv, k, u) = val("tolerance", &cs[ti])?;
        if !(tv > 0.) {
            return Err(format!("{name}: line {n}: a tolerance is above 0"));
        }
        let meas = match mi {
            Some(i) if !cs[i].is_empty() => {
                let (mv, mk, _) = val("measured value", &cs[i])?;
                Some(mv * mk)
            }
            _ => None,
        };
        // The sensitivity: effect unit / error unit.
        let (sv, su) = number_and_unit(&cs[si]).ok_or_else(|| format!("{name}: line {n}: \"{}\" is not a number and a unit (sensitivity, such as 1.5 um/arcmin)", cs[si]))?;
        let (eu, du) = su.split_once('/').ok_or_else(|| format!("{name}: line {n}: the sensitivity \"{}\" is written effect/error, such as 1.5 um/arcmin", cs[si]))?;
        let dk = unit_of(dim, du.trim()).ok_or_else(|| format!("{name}: line {n}: the sensitivity is per \"{}\", which is not {} like the tolerance", du.trim(), dim_words(dim)))?;
        let (eff_dim, ek) = if let Some(k) = unit_of(Dim::Len, eu.trim()) {
            (Dim::Len, k)
        } else if let Some(k) = unit_of(Dim::Ang, eu.trim()) {
            (Dim::Ang, k)
        } else {
            return Err(format!("{name}: line {n}: the effect \"{}\" in the sensitivity is not a length or an angle", eu.trim()));
        };
        if !sv.is_finite() {
            return Err(format!("{name}: line {n}: the sensitivity is not finite"));
        }
        rows.push(Row { line: *n, element, tilt, tol: tv * k, meas, err_unit: u, err_k: k, tol_typed: cs[ti].clone(), sens: sv * ek / dk, sens_typed: cs[si].clone(), eff_dim });
    }
    if rows.iter().any(|r| r.eff_dim != rows[0].eff_dim) {
        return Err(format!("{name}: the sensitivities do not all have the same kind of effect (a length in one, an angle in another)"));
    }
    Ok((rows, t.dropped, mi.is_some()))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("align", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("align needs one line of inputs after the file: rows 5, rss <= 22 um; see: wave align --help");
    }
    let mut count: Option<f64> = None;
    // (name, limit in base, unit as typed, scale to base, op)
    let mut lims: Vec<(String, f64, String, f64, Op)> = vec![];
    let mut kind: Option<Dim> = None;
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            if low.starts_with("rows") {
                let (v, u) = number_and_unit(&c[4..]).ok_or_else(|| format!("\"{c}\": rows needs the number of rows of the file"))?;
                if !(u.is_empty() && v.fract() == 0. && (1. ..=10_000.).contains(&v)) {
                    return Err(format!("\"{c}\": rows is the whole number of rows of the file"));
                }
                if count.replace(v).is_some() {
                    return Err("rows is given twice".into());
                }
                return Ok(());
            }
            let l = limit(c)?;
            if !["rss", "worst case", "measured rss", "measured worst case"].contains(&l.name.as_str()) {
                return Err(format!("\"{c}\" is not a limit of align: rss, worst case, measured rss, measured worst case"));
            }
            if l.op != Op::Le {
                return Err(format!("\"{c}\": a total error takes <=: {} <= 22 um", l.name));
            }
            if !(l.value >= 0.) {
                return Err(format!("\"{c}\": a limit is 0 or more"));
            }
            let (d, k) = if let Some(k) = unit_of(Dim::Len, &l.unit) {
                (Dim::Len, k)
            } else if let Some(k) = unit_of(Dim::Ang, &l.unit) {
                (Dim::Ang, k)
            } else {
                return Err(format!("\"{c}\": the limit needs its unit, a length (um, mm) or an angle (arcmin, arcsec, mrad)"));
            };
            if kind.is_some_and(|x| x != d) {
                return Err(format!("\"{c}\": the limits are not all lengths or all angles"));
            }
            kind = Some(d);
            if lims.iter().any(|x| x.0 == l.name) {
                return Err(format!("\"{c}\": {} is given twice", l.name));
            }
            lims.push((l.name.clone(), l.value * k, l.unit.clone(), k, l.op));
            Ok(())
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let Some(count) = count else { return bad("align needs rows N, the number of rows of the file, so that a file that lost a row is found") };
    if lims.is_empty() {
        return bad("align needs at least one limit: rss <= 22 um, worst case <= 40 um, measured rss <= .., measured worst case <= ..");
    }
    let path = cli.files[0].clone();
    let text = match read_text(&path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let (rows, dropped, has_meas) = match read(&path, &text) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    if rows.len() as f64 != count {
        return bad(&format!("{path}: the file has {} rows and rows {} was typed: a row is missing or too many (a cut file is never passed)", rows.len(), fmt(count)));
    }
    if kind != Some(rows[0].eff_dim) {
        return bad(&format!("{path}: the sensitivities give {} and the limits {}: both are lengths or both are angles", if rows[0].eff_dim == Dim::Len { "a length" } else { "an angle" }, if kind == Some(Dim::Len) { "a length" } else { "an angle" }));
    }
    // Display unit of the effect: the unit of the first limit.
    let (du, dk) = (lims[0].2.clone(), lims[0].3);
    let eff = |v: f64| format!("{} {du}", fmt(v / dk));
    let mut items: Vec<Item> = vec![];
    let planned: Vec<f64> = rows.iter().map(|r| (r.sens * r.tol).abs()).collect();
    let measured: Vec<Option<f64>> = rows.iter().map(|r| r.meas.map(|m| (r.sens * m).abs())).collect();
    for (i, r) in rows.iter().enumerate() {
        let kindw = if r.tilt { "tilt" } else { "decentre" };
        let what = format!("{} {kindw}", r.element);
        items.push(Item::tagged("INFO", &what, V::Pass, format!("tolerance {} x sensitivity {} = {} (planned effect)", r.tol_typed, r.sens_typed, eff(planned[i]))));
        if has_meas {
            match r.meas {
                None => items.push(Item::nc(&format!("{what} measured"), format!("line {}: no measured value (a blank is never 0)", r.line))),
                Some(m) => {
                    let ok = Op::Le.holds(m.abs(), r.tol);
                    let margin = (r.tol - m.abs()) / r.err_k;
                    items.push(Item::new(&format!("{what} within its tolerance"), if ok { V::Pass } else { V::Fail }, format!("measured {} {} against the tolerance ± {} (margin {} {}); its effect is {}", fmt(m / r.err_k), r.err_unit, r.tol_typed, mfmt(margin, r.tol / r.err_k), r.err_unit, eff(measured[i].unwrap_or(0.)))));
                }
            }
        }
    }
    let sums = |v: &[f64]| (v.iter().sum::<f64>(), v.iter().map(|x| x * x).sum::<f64>().sqrt());
    let (pw, pr) = sums(&planned);
    let lead = planned.iter().enumerate().fold((0usize, 0f64), |a, (i, x)| if *x > a.1 { (i, *x) } else { a });
    let rs: f64 = planned.iter().map(|x| x * x).sum();
    items.push(Item::tagged(
        "INFO",
        "plan",
        V::Pass,
        format!(
            "{} rows: worst case {}, rss {}; the largest effect is {} {} at {} ({} % of the rss variance)",
            rows.len(),
            eff(pw),
            eff(pr),
            rows[lead.0].element,
            if rows[lead.0].tilt { "tilt" } else { "decentre" },
            eff(lead.1),
            fmt((lead.1 * lead.1 / rs * 100. * 1000.).round() / 1000.)
        ),
    ));
    let all_meas = has_meas && measured.iter().all(|m| m.is_some());
    let mvals: Vec<f64> = measured.iter().flatten().cloned().collect();
    let (mw, mr) = sums(&mvals);
    if all_meas {
        items.push(Item::tagged("INFO", "measured", V::Pass, format!("worst case {}, rss {}", eff(mw), eff(mr))));
    }
    for (name, lim, unit, k, _) in &lims {
        let what = format!("{name} <= {} {unit}", fmt(lim / k));
        let (val, need_meas) = match name.as_str() {
            "rss" => (pr, false),
            "worst case" => (pw, false),
            "measured rss" => (mr, true),
            _ => (mw, true),
        };
        if need_meas && !all_meas {
            let why = if !has_meas { "the file has no measured column".to_string() } else { format!("{} of {} rows have no measured value", measured.iter().filter(|m| m.is_none()).count(), rows.len()) };
            items.push(Item::nc(&what, format!("{why}: a total of what was measured needs every row")));
            continue;
        }
        let margin = (lim - val) / k;
        let text = format!("{} {unit} (margin {} {unit})", fmt(val / k), mfmt(margin, lim / k));
        if Op::Le.holds(val, *lim) {
            items.push(Item::new(&what, V::Pass, text));
        } else {
            items.push(Item::new(&what, V::Fail, text));
        }
    }
    if dropped {
        items.push(lost("rows"));
    }
    let head = format!("wave align: {} ({} rows)", base(&path), rows.len());
    let notes = vec!["rss is the sum of independent random errors and is not a bound; the worst case adds every effect; the sensitivities are the ones typed and are taken as linear".to_string()];
    finish(&head, &notes, &items, cli.json)
}
