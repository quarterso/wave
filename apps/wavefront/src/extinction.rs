//! `wave extinction parallel 5.2 mW, crossed 0.0021 mW, dark 0.001 mW, noise 0.0004 mW, extinction ratio >= 30 dB` or
//! `wave extinction TABLE.csv, dark .., noise .., extinction ratio >= ..` (row 76): the extinction ratio of a polariser or a
//! beam splitter, the most power through divided by the least power through (a power ratio; dB is 10 log10).
//!
//! The dark reading is subtracted from every reading. The noise (typed, never assumed) goes into the doubt: with s the signal minus
//! dark, the ratio is s_max / s_min and lies between (s_max - noise) / (s_min + noise) and (s_max + noise) / (s_min - noise). A crossed
//! reading at or under the noise (s_min <= noise) gives only "at least (s_max - noise) / (s_min + noise)", never a number. From a table the true minimum can
//! lie between two samples, which only makes the true ratio larger: the table gives a lower limit, judged for PASS only.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave extinction: the extinction ratio of a polariser or a beam splitter

usage:
  wave extinction parallel 5.2 mW, crossed 0.0021 mW, dark 0.001 mW, noise 0.0004 mW, extinction ratio >= 30 dB [--json]
  wave extinction TABLE.csv, dark 0.001 mW, noise 0.0004 mW, extinction ratio >= 1000:1

TABLE.csv is the power through the polariser against its angle, a heading and two columns:  angle_deg,power_mw  (W, mW, uW or nW).
Power units mix freely between the typed readings. The dark reading is subtracted from every reading; the dark and the noise are
always typed (0 mW is a typed zero), never assumed. The limit is a ratio (1000 or 1000:1) or in dB (10 log10 of the power ratio).
extinction ratio = (most - dark) / (least - dark), in the same units.
 - A crossed reading that, after the dark, is at or under the noise gives 'at least' the lower figure below and never a number; that
   holds a limit that it reaches and is Not checked below it.
 - Above the noise the ratio is given with its doubt: between (most - noise) / (least + noise) and (most + noise) / (least - noise).
   PASS when the lower figure holds, FAIL when the upper one does not, Not checked when the limit lies between them.
 - From a table (at least 12 samples over at least 180 degrees; this program's own rule) the lowest sample is not the true null: the
   ratio is a lower limit, judged for PASS only, and never a FAIL.
 - Parallel and crossed readings are taken to be at the best alignment of the two. With no signal above the noise: Not checked.

exit codes: 0 held, 2 a line or file that cannot be read, 3 the ratio is below the limit, 5 not checked
";

fn mw(u: &str) -> Option<f64> {
    match u.to_lowercase().replace(['µ', 'μ'], "u").as_str() {
        "w" => Some(1000.),
        "mw" => Some(1.),
        "uw" => Some(1e-3),
        "nw" => Some(1e-6),
        _ => None,
    }
}

fn db(r: f64) -> String {
    format!("{} dB", d2(10. * r.log10()))
}

fn read_table(name: &str, text: &str) -> Result<(Vec<f64>, Vec<f64>, bool), String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["angle", "power"])?;
    let ai = tab::need(name, &t.head, "angle", "angle_deg")?;
    let pi = tab::need(name, &t.head, "power", "power_mw")?;
    if t.head.len() != 2 || tab::unit_of(&t.head[ai], "angle") != "deg" {
        return Err(format!("{name}: a table has two columns, angle_deg and power_mw (degrees only)"));
    }
    let f = mw(&tab::unit_of(&t.head[pi], "power")).ok_or_else(|| format!("{name}: the power unit is W, mW, uW or nW (write it in the heading: power_mw)"))?;
    let (mut ang, mut pw): (Vec<f64>, Vec<f64>) = (vec![], vec![]);
    for (n, cs) in &t.rows {
        let a = tab::num(name, *n, "angle", &cs[ai])?;
        let p = tab::num(name, *n, "power", &cs[pi])? * f;
        if p < 0. {
            return Err(format!("{name}: line {n}: a power is 0 or more (the dark is subtracted here, not in the file)"));
        }
        ang.push(a);
        pw.push(p);
    }
    if ang.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    let mut sorted = ang.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    if sorted.windows(2).any(|w| w[0] == w[1]) {
        return Err(format!("{name}: an angle stands twice"));
    }
    Ok((ang, pw, t.dropped))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("extinction", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("extinction needs one line of inputs; see: wave extinction --help");
    }
    let (mut par, mut cro, mut dark, mut noise, mut lim) = (None, None, None, None, None);
    let mut table: Option<(String, Vec<f64>, Vec<f64>, bool)> = None;
    for (k, c) in cells(&cli.lines[0]).into_iter().enumerate() {
        let low = c.to_lowercase();
        if k == 0 && low.ends_with(".csv") {
            let text = match read_text(c) {
                Ok(t) => t,
                Err(e) => return bad(&e),
            };
            match read_table(c, &text) {
                Ok((a, p, d)) => table = Some((base(c), a, p, d)),
                Err(e) => return bad(&e),
            }
            continue;
        }
        if low.contains(">=") || low.contains("<=") {
            let l = match limit(c) {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            if l.name != "extinction ratio" || l.op != Op::Ge {
                return bad(&format!("\"{c}\": the limit of an extinction ratio is written extinction ratio >= 1000 (or >= 30 dB); a larger ratio is better"));
            }
            let r = match l.unit.to_lowercase().as_str() {
                "" | ":1" => l.value,
                "db" => 10f64.powf(l.value / 10.),
                _ => return bad(&format!("\"{c}\": the limit is a ratio (1000 or 1000:1) or in dB")),
            };
            if !(r > 0. && r.is_finite()) {
                return bad(&format!("\"{c}\": the limit is above 0"));
            }
            if lim.replace((r, c.to_string())).is_some() {
                return bad("two limits in one line");
            }
            continue;
        }
        let (name, slot): (&str, &mut Option<f64>) = if low.starts_with("parallel") {
            ("parallel", &mut par)
        } else if low.starts_with("crossed") {
            ("crossed", &mut cro)
        } else if low.starts_with("dark") {
            ("dark", &mut dark)
        } else if low.starts_with("noise") {
            ("noise", &mut noise)
        } else {
            return bad(&format!("\"{c}\" is not an input of extinction: a table file, parallel, crossed, dark, noise, extinction ratio >= .."));
        };
        let Some((v, u)) = number_and_unit(c.get(name.len()..).unwrap_or("")) else { return bad(&format!("\"{c}\": {name} is a power with its unit, such as {name} 0.5 mW")) };
        let Some(f) = mw(&u) else { return bad(&format!("\"{c}\": {name} is in W, mW, uW or nW")) };
        if v < 0. {
            return bad(&format!("\"{c}\": a power is 0 or more"));
        }
        if slot.replace(v * f).is_some() {
            return bad(&format!("{name} is given twice"));
        }
    }
    let (Some(dark), Some(noise)) = (dark, noise) else { return bad("extinction needs the dark reading and the noise, typed: they are never assumed (dark 0.001 mW, noise 0.0004 mW; 0 mW is a typed zero)") };
    if !(noise > 0.) {
        return bad("the noise is above 0: a reading is never noise free");
    }
    let (smax, smin, from_table, nsamp, lost_row, src) = match (&table, par, cro) {
        (Some(_), Some(_), _) | (Some(_), _, Some(_)) => return bad("give a table or parallel and crossed readings, not both"),
        (Some((n, a, p, d)), None, None) => {
            let mx = p.iter().copied().fold(f64::NEG_INFINITY, f64::max) - dark;
            let mn = p.iter().copied().fold(f64::INFINITY, f64::min) - dark;
            let span = a.iter().copied().fold(f64::NEG_INFINITY, f64::max) - a.iter().copied().fold(f64::INFINITY, f64::min);
            if p.len() < 12 || span < 180. {
                let mut items = vec![];
                if *d {
                    items.push(lost("table rows"));
                }
                items.push(Item::nc("extinction ratio", format!("{n} has {} samples over {} degrees; at least 12 samples over at least 180 degrees are needed (this program's own rule)", p.len(), fmt(span))));
                return finish("wave extinction: extinction ratio", &[], &items, cli.json);
            }
            (mx, mn, true, p.len(), *d, n.clone())
        }
        (None, Some(a), Some(b)) => (a - dark, b - dark, false, 2, false, "readings".to_string()),
        _ => return bad("extinction needs a table file, or both parallel and crossed readings (a missing one is not 0)"),
    };
    let mut items = vec![];
    if lost_row {
        items.push(lost("table rows"));
    }
    items.push(Item::tagged("INFO", "readings after the dark", V::Pass, format!("most {} mW, least {} mW (dark {} mW, noise {} mW; {src}, {nsamp} reading(s))", fmt(smax), fmt(smin), fmt(dark), fmt(noise))));
    let (lim, ltext) = match lim {
        Some(l) => l,
        None => {
            items.push(Item::nc("extinction ratio", "no limit was typed: extinction ratio >= 30 dB".into()));
            return finish("wave extinction: extinction ratio", &[], &items, cli.json);
        }
    };
    let what = ltext.replace("  ", " ");
    if smax <= noise {
        items.push(Item::nc(&what, "the most power through, after the dark, is not above the noise: there is no signal to take a ratio of".into()));
        return finish("wave extinction: extinction ratio", &[], &items, cli.json);
    }
    let mut notes = vec!["the ratio is a power ratio: dB is 10 log10 of it".to_string()];
    if smin < -noise * (1. + 1e-9) {
        items.push(Item::nc(&what, format!("the least reading lies {} mW below the dark reading, more than the noise of {} mW: the dark is not the dark of these readings", fmt(-smin), fmt(noise))));
        return finish("wave extinction: extinction ratio", &[], &items, cli.json);
    }
    if smin <= noise {
        // The true least power can be as much as the noise above what was read.
        let b = (smax - noise) / (smin.max(0.) + noise);
        let text = format!("at least {} ({}): the least reading, {} mW after the dark, is at or under the noise of {} mW, so no number is given", fmt(b), db(b), fmt(smin), fmt(noise));
        if Op::Ge.holds(b, lim) {
            items.push(Item::new(&what, V::Pass, format!("{text}; it reaches the limit of {} ({})", fmt(lim), db(lim))));
        } else {
            items.push(Item::nc(&what, format!("{text}; that is below the limit of {} ({}), and the true ratio is not known", fmt(lim), db(lim))));
        }
    } else {
        let nominal = smax / smin;
        let low = (smax - noise) / (smin + noise);
        let high = (smax + noise) / (smin - noise);
        let text = if from_table {
            format!("{} ({}) from the samples; at least {} ({}) for the noise; the true null can lie between two samples, so only the lower figure is judged", fmt(nominal), db(nominal), fmt(low), db(low))
        } else {
            format!("{} ({}), between {} and {} for a noise of {} mW (margin {} dB)", fmt(nominal), db(nominal), fmt(low), fmt(high), fmt(noise), d2(10. * (nominal / lim).log10()))
        };
        if Op::Ge.holds(low, lim) {
            items.push(Item::new(&what, V::Pass, text));
        } else if !from_table && high < lim && !Op::Ge.holds(high, lim) {
            items.push(Item::new(&what, V::Fail, text));
        } else if from_table {
            items.push(Item::nc(&what, format!("{text}; the lower figure is below the limit of {} ({}) and a table can only give a lower limit", fmt(lim), db(lim))));
        } else {
            items.push(Item::nc(&what, format!("{text}; the limit of {} ({}) lies inside the doubt", fmt(lim), db(lim))));
        }
        notes.push("the noise is carried into the doubt at both readings".to_string());
    }
    finish("wave extinction: extinction ratio", &notes, &items, cli.json)
}
