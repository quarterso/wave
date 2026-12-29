//! `wave spread PARTS.csv, eyebox width >= 10 mm` (row 21): one measured value from many units of the same product: which
//! unit is the worst, how far the values spread, and whether they drift with the order of making.
//!
//! Few units are not a spread: under 5 parts the worst part is named (of those measured) and the limit is judged for them, and
//! the spread and the trend are Not checked. The standard deviation is the sample one (n - 1) and its own doubt, about
//! 1 / sqrt(2 (n - 1)) of itself, is printed. A trend needs an `order` column (the serial number, the date, the build number: the
//! order of the file is not taken for it), and it is called seen only when the slope of the least squares line is more than
//! 3 standard errors from 0; the standard error is s / sqrt(Sxx) with s the rms residual on n - 2 degrees.

use super::cmd::*;
use super::{fmt, unit, Dim, Outcome};

pub const HELP: &str = "\
wave spread: the worst unit, the spread and the trend across many measured units

usage:
  wave spread PARTS.csv, eyebox width >= 10 mm [--json]

PARTS.csv has the columns part, value, unit and, for a trend, order (a number: serial, date or build):
  part,order,value,unit
  SN001,1,11.2,mm
Every unit of one kind (mm, um and cm may mix; they are converted). A blank is never 0. A part may stand once.
The limit is judged for every part; the worst part is named. A <= limit on a distortion, a lateral color or a tolerance is on the size,
as in wave check; a value below 0 of another quantity whose size is over the limit is Not checked. Fewer than 5 parts are not a spread, and the spread and the trend are
Not checked; the worst part is then the worst of those measured, and says so. The trend is called seen when the slope of the
least squares line is more than 3 standard errors from 0.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a part failed, 5 something not checked
";

struct Part {
    name: String,
    /// In the base unit of its kind.
    v: f64,
    order: Option<f64>,
}

fn read(name: &str, text: &str) -> Result<(Vec<Part>, Dim, bool), String> {
    let whole = text.ends_with('\n');
    let phys: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let mut cols: Option<Vec<String>> = None;
    let mut wide = None;
    let mut parts: Vec<Part> = vec![];
    let mut dim: Option<Dim> = None;
    let mut dropped = false;
    for (i, line) in phys.iter().enumerate() {
        let n = i + 1;
        let t = line.trim();
        if super::is_comment(t) || super::cleared(text, n, t) {
            continue;
        }
        let mut cs: Vec<String> = t.split(',').map(|c| c.trim().to_string()).collect();
        // Excel's padding.
        super::unpad_rows(&mut cs, cols.as_ref().map_or(1, Vec::len), &mut wide).map_err(|e| format!("{name}: line {n}: {e}"))?;
        if cols.is_none() {
            let low: Vec<String> = cs.iter().map(|c| c.to_lowercase()).collect();
            for c in &low {
                if !["part", "order", "value", "unit"].contains(&c.as_str()) {
                    return Err(format!("{name}: line {n}: the column \"{c}\" is not one that spread reads (part, order, value, unit); nothing is skipped in silence"));
                }
            }
            for need in ["part", "value", "unit"] {
                if !low.iter().any(|c| c == need) {
                    return Err(format!("{name}: line {n}: the header has no {need} column"));
                }
            }
            if low.iter().enumerate().any(|(k, c)| low[..k].contains(c)) {
                return Err(format!("{name}: line {n}: a column is named twice"));
            }
            cols = Some(low);
            continue;
        }
        if i + 1 == phys.len() && !whole {
            dropped = true;
            continue;
        }
        let h = cols.as_ref().expect("header read");
        if cs.len() != h.len() {
            return Err(format!("{name}: line {n} has {} cells, the header has {}", cs.len(), h.len()));
        }
        let cell = |w: &str| cs[h.iter().position(|c| c == w).expect("column checked")].clone();
        let pname = cell("part");
        if pname.is_empty() {
            return Err(format!("{name}: line {n}: the part has no name"));
        }
        if parts.iter().any(|p| p.name == pname) {
            return Err(format!("{name}: line {n}: the part {pname} stands twice"));
        }
        let vs = cell("value");
        if vs.is_empty() {
            return Err(format!("{name}: line {n}: the value of {pname} is blank; a blank is never read as 0"));
        }
        let v: f64 = vs.parse().ok().filter(|v: &f64| v.is_finite()).ok_or_else(|| format!("{name}: line {n}: \"{vs}\" is not a number"))?;
        let us = cell("unit");
        let (d, f) = unit(&us).ok_or_else(|| format!("{name}: line {n}: the unit \"{us}\" of {pname} is missing or not known"))?;
        if let Some(prev) = dim {
            if prev != d {
                return Err(format!("{name}: line {n}: the unit {us} is not of the same kind as the units before it; one file holds one quantity"));
            }
        }
        dim = Some(d);
        let order = if h.iter().any(|c| c == "order") {
            let o = cell("order");
            Some(o.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("{name}: line {n}: the order of {pname} (\"{o}\") is blank or not a number"))?)
        } else {
            None
        };
        parts.push(Part { name: pname, v: v * f, order });
    }
    if cols.is_none() {
        return Err(format!("{name}: no header line"));
    }
    let Some(dim) = dim else { return Err(format!("{name}: no parts{}", if dropped { " (the only row has no line end, so it may be cut)" } else { "" })) };
    if parts.iter().any(|p| p.order.is_some()) {
        let mut o: Vec<f64> = parts.iter().filter_map(|p| p.order).collect();
        o.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        if o.windows(2).any(|w| w[0] == w[1]) {
            return Err(format!("{name}: two parts have the same order; a trend needs each part in its own place"));
        }
    }
    Ok((parts, dim, dropped))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("spread", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let cs: Vec<&str> = cli.lines.iter().flat_map(|l| cells(l)).collect();
    if cs.len() != 1 {
        return bad("spread needs one limit: eyebox width >= 10 mm; see: wave spread --help");
    }
    let lim = match limit(cs[0]) {
        Ok(l) => l,
        Err(e) => return bad(&e),
    };
    let Some((ld, lf)) = unit(&lim.unit) else { return bad(&format!("\"{}\": the limit needs its unit (mm, um, deg, %, ...)", cs[0])) };
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let (parts, dim, dropped) = match read(path, &text) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let ushow = lim.unit.trim().to_string();
    let n = parts.len();
    let head = format!("wave spread: {} ({n} parts)", base(path));
    let mut notes = vec![];
    if dropped {
        notes.push("the last line has no line end, so its last number may be cut; it is not used. Add a line end if the file is whole".to_string());
    }
    let what = format!("{} {} {}", lim.name, lim.op.sign(), fmt(lim.value) + " " + &ushow);
    if ld != dim {
        return finish(&head, &notes, &[Item::nc(&what, "the limit and the file are not the same kind of unit; nothing is converted between them".into())], cli.json);
    }
    let vals: Vec<(String, f64)> = parts.iter().map(|p| (p.name.clone(), p.v / lf)).collect();
    let mut items = vec![];
    if dropped {
        items.push(lost("parts"));
    }
    // The sign of these is a direction, so a <= limit is on their size, as in `wave check`.
    let sized = lim.op == Op::Le && (lim.name.contains("distortion") || super::lateral_alias(lim.name.clone()) == "lateral color" || lim.name.starts_with("tolerance "));
    let size = |v: f64| if sized { v.abs() } else { v };
    if sized && vals.iter().any(|v| v.1 < 0.) {
        notes.push(format!("The limit on {} is on its size: a value below 0 counts without its sign.", lim.name));
    }
    // The limit, for every part, and the worst one.
    let mut worst = 0;
    for (i, (_, v)) in vals.iter().enumerate() {
        let w = vals[worst].1;
        if (lim.op == Op::Ge && *v < w) || (lim.op == Op::Le && size(*v) > size(w)) {
            worst = i;
        }
    }
    let failing: Vec<&str> = vals.iter().filter(|(_, v)| !lim.op.holds(size(*v), lim.value)).map(|(p, _)| p.as_str()).collect();
    // Far below 0 keeps a <= limit, and nobody said whether the size counts.
    let turned: Vec<&str> = vals.iter().filter(|(_, v)| !sized && lim.op == Op::Le && lim.value >= 0. && *v < 0. && !lim.op.holds(v.abs(), lim.value)).map(|(p, _)| p.as_str()).collect();
    let (wn, wv) = (&vals[worst].0, vals[worst].1);
    let few = if n < 5 { format!("; only {n} part(s): this is the worst of those measured, and says nothing of the units not measured") } else { String::new() };
    if failing.is_empty() && !turned.is_empty() {
        items.push(Item::nc(&what, format!("the value of {} is below 0 and its size is over the limit; if the sign is a direction it fails, and the name does not say so", turned.join(", "))));
    } else if failing.is_empty() {
        items.push(Item::new(&what, V::Pass, format!("all {n} parts hold; worst part {wn} {} {ushow} (margin {} {ushow}){few}", fmt(wv), fmt(lim.op.margin(size(wv), lim.value)))));
    } else {
        items.push(Item::new(&what, V::Fail, format!("{} of {n} parts fail ({}); worst part {wn} {} {ushow} (margin {} {ushow}){few}", failing.len(), failing.join(", "), fmt(wv), fmt(lim.op.margin(size(wv), lim.value)))));
    }
    // The spread.
    let nf = n as f64;
    let mean = vals.iter().map(|v| v.1).sum::<f64>() / nf;
    let (lo, hi) = vals.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(v.1), a.1.max(v.1)));
    if n < 5 {
        items.push(Item::nc("spread", format!("{n} part(s) are not a spread: at least 5 are needed for a standard deviation worth printing (the range of those measured is {} to {} {ushow})", fmt(lo), fmt(hi))));
    } else {
        let sd = (vals.iter().map(|v| (v.1 - mean) * (v.1 - mean)).sum::<f64>() / (nf - 1.)).sqrt();
        items.push(Item::tagged("INFO", "spread", V::Pass, format!("mean {} {ushow}, standard deviation {} {ushow} (sample, n - 1; itself known to about {:.0} %), range {} to {} {ushow} ({} wide), {n} parts", fmt(mean), format!("{sd:.4}"), 100. / (2. * (nf - 1.)).sqrt(), fmt(lo), fmt(hi), fmt(hi - lo))));
    }
    // The trend.
    let ord: Vec<(f64, f64)> = parts.iter().zip(vals.iter()).filter_map(|(p, v)| p.order.map(|o| (o, v.1))).collect();
    if ord.is_empty() {
        items.push(Item::nc("trend", "the file has no order column, and the order of its rows is not taken for the order of making: add a column order (serial, date or build number)".into()));
    } else if n < 5 {
        items.push(Item::nc("trend", format!("{n} part(s) are too few for a trend: at least 5 are needed")));
    } else {
        let xm = ord.iter().map(|o| o.0).sum::<f64>() / nf;
        let ym = ord.iter().map(|o| o.1).sum::<f64>() / nf;
        let sxx: f64 = ord.iter().map(|o| (o.0 - xm) * (o.0 - xm)).sum();
        let sxy: f64 = ord.iter().map(|o| (o.0 - xm) * (o.1 - ym)).sum();
        let b = sxy / sxx;
        let sse: f64 = ord.iter().map(|o| (o.1 - ym - b * (o.0 - xm)).powi(2)).sum();
        let se = (sse / (nf - 2.)).sqrt() / sxx.sqrt();
        let span = ord.iter().fold(f64::NEG_INFINITY, |a, o| a.max(o.0)) - ord.iter().fold(f64::INFINITY, |a, o| a.min(o.0));
        // Values that are all equal still give a slope in the 16th digit.
        let seen = b.abs() * span > 1e-12 * ym.abs() && b.abs() > 3. * se;
        let words = format!("slope {} {ushow} per order step, standard error {} (the slope is {} 3 standard errors from 0); over the order span of {} the line changes by {} {ushow}", format!("{b:.4}"), format!("{se:.4}"), if seen { "more than" } else { "within" }, fmt(span), fmt(b * span));
        if seen {
            items.push(Item::tagged("TREND", "trend", V::Pass, format!("seen: {words}")));
        } else {
            items.push(Item::tagged("INFO", "trend", V::Pass, format!("none beyond its doubt: {words}")));
        }
    }
    finish(&head, &notes, &items, cli.json)
}
