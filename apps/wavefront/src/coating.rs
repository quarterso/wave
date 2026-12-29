//! `wave coating CURVE.csv, reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s` (row 80): a measured coating curve
//! against a spec of limits (max, min or average over a band, at an angle and a polarisation).
//!
//! The average is an integral over the wavelength (trapezoids on the straight line between samples), never the mean of the
//! points: samples that are not evenly spaced weigh by the width that they stand for. A band edge that is not a sample is
//! bracketed: the edge value lies between its two neighbours, and an average whose verdict depends on it is Not checked.
//! An angle or a polarisation that is not in the file is Not checked; the nearest one is never used in its place.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave coating: a coating curve against a spec over a band, at an angle and a polarisation

usage:
  wave coating CURVE.csv, reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s [--json]
  wave coating CURVE.csv SPEC.txt            one such line for each limit, # starts a comment

CURVE.csv has a heading; the unit of the value (% or fraction) and of the wavelength (nm or um) stand in it:
  wavelength_nm,angle_deg,polarisation,reflectance_%         (or transmittance_%, or reflectance_fraction)
  550,0,s,0.35
The polarisation is s, p or avg (an unpolarised measurement); avg is never worked out from s and p. Reflectance and
transmittance are never worked out from each other (scatter and absorption are not known).
A limit line: reflectance max <= 1 %, or min >= 98 %, or average <= 0.5 % (the limit sign is needed, and the unit % or fraction).
It names its band, its angle and its polarisation: nothing is assumed.
max     every sample in the band must hold; a band edge between two samples holds only when the sample outside holds too
min     the same, the other way
average the integral of the curve over the band divided by the width of the band (trapezoids), not the mean of the samples
An angle or a polarisation that is not in the file is Not checked (the nearest is never used). So is a band that the curve does
not reach at both ends, one with fewer than 5 samples in it, or one with a step of more than a quarter of the band (this
program's own rule). So is an average that holds, but not when the change that comes from leaving out every other sample is held against it: the
samples are then too far apart for the curve. With fewer than 8 samples in the band the curve may also jump anywhere between two samples, and
that is held against it too. A sample that fails stays a FAIL. A last line with no line end is not used, and the file is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

struct Curve {
    q: String,
    pct: bool,
    /// Wavelength in nm, angle, polarisation, value as a fraction.
    rows: Vec<(f64, f64, &'static str, f64)>,
    dropped: bool,
}

fn pol_word(s: &str) -> Option<&'static str> {
    match s.trim().to_lowercase().as_str() {
        "s" | "te" => Some("s"),
        "p" | "tm" => Some("p"),
        "avg" | "average" | "mean" | "u" | "unpolarised" | "unpolarized" => Some("avg"),
        _ => None,
    }
}

fn read(name: &str, text: &str) -> Result<Curve, String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["wavelength", "angle", "pol", "reflectance", "transmittance"])?;
    let w = tab::need(name, &t.head, "wavelength", "wavelength_nm")?;
    let a = tab::need(name, &t.head, "angle", "angle_deg")?;
    let p = tab::need(name, &t.head, "pol", "polarisation")?;
    let (r, tr) = (tab::find(&t.head, "reflectance"), tab::find(&t.head, "transmittance"));
    let (vi, q, pre) = match (r, tr) {
        (Some(i), None) => (i, "reflectance", "reflectance"),
        (None, Some(i)) => (i, "transmittance", "transmittance"),
        (Some(_), Some(_)) => return Err(format!("{name}: both reflectance and transmittance stand in the file; use one file for each")),
        (None, None) => return Err(format!("{name}: the heading has no reflectance or transmittance column")),
    };
    let wf = match tab::unit_of(&t.head[w], "wavelength").as_str() {
        "nm" => 1.,
        "um" | "µm" | "μm" => 1000.,
        u => return Err(format!("{name}: the wavelength unit \"{u}\" is not nm or um (write it in the heading: wavelength_nm)")),
    };
    if tab::unit_of(&t.head[a], "angle") != "deg" {
        return Err(format!("{name}: the angle is in degrees: angle_deg"));
    }
    let pct = match tab::unit_of(&t.head[vi], pre).as_str() {
        "%" | "percent" => true,
        "fraction" | "ratio" => false,
        u => return Err(format!("{name}: the unit of the value is \"{u}\"; say % or fraction in the heading: {q}_% or {q}_fraction")),
    };
    let mut rows = vec![];
    let mut seen = std::collections::HashSet::new();
    for (n, cs) in &t.rows {
        let wl = tab::num(name, *n, "wavelength", &cs[w])? * wf;
        let an = tab::num(name, *n, "angle", &cs[a])?;
        let po = pol_word(&cs[p]).ok_or_else(|| format!("{name}: line {n}: the polarisation \"{}\" is not s, p or avg (a blank is never taken for one of them)", cs[p]))?;
        let mut v = tab::num(name, *n, "value", &cs[vi])?;
        if pct {
            v /= 100.;
        }
        if !(wl > 0.) {
            return Err(format!("{name}: line {n}: a wavelength is above 0"));
        }
        if !(-1e-12..=1. + 1e-12).contains(&v) {
            return Err(format!("{name}: line {n}: a {q} of {} {} is outside 0 to {}", fmt(if pct { v * 100. } else { v }), if pct { "%" } else { "" }, if pct { "100 %" } else { "1" }));
        }
        if !seen.insert((wl.to_bits(), (an + 0.).to_bits(), po)) {
            return Err(format!("{name}: line {n}: the wavelength {} nm stands twice at angle {} and polarisation {po}", fmt(wl), fmt(an)));
        }
        rows.push((wl, an, po, v));
    }
    if rows.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    Ok(Curve { q: q.to_string(), pct, rows, dropped: t.dropped })
}

#[derive(Clone, Copy, PartialEq)]
enum Stat {
    Max,
    Min,
    Avg,
}

struct Spec {
    q: String,
    stat: Stat,
    op: Op,
    lim: f64,
    lim_text: String,
    lo: f64,
    hi: f64,
    ang: f64,
    pol: &'static str,
}

fn spec(line: &str) -> Result<Spec, String> {
    let (mut head, mut band, mut ang, mut pol) = (None, None, None, None);
    for c in cells(line) {
        let low = c.to_lowercase();
        if low.starts_with("band") {
            let body = low[4..].trim().to_string();
            let (l, r) = body.split_once("..").ok_or_else(|| format!("\"{c}\": a band is written band 450 .. 650 nm"))?;
            let (a, ua) = number_and_unit(l).ok_or_else(|| format!("\"{c}\": the start of the band is not a number"))?;
            let (b, ub) = number_and_unit(r).ok_or_else(|| format!("\"{c}\": the end of the band is not a number"))?;
            let f = |u: &str| match u {
                "nm" => Some(1.),
                "um" | "µm" | "μm" => Some(1000.),
                _ => None,
            };
            let ua = if ua.is_empty() { ub.clone() } else { ua };
            let (Some(fa), Some(fb)) = (f(&ua), f(&ub)) else { return Err(format!("\"{c}\": the band needs its unit, nm or um")) };
            let (lo, hi) = (a * fa, b * fb);
            if !(lo > 0. && hi > lo) {
                return Err(format!("\"{c}\": the band rises from a wavelength above 0 to a longer one"));
            }
            if band.replace((lo, hi)).is_some() {
                return Err("two bands in one line; write one line for each".into());
            }
        } else if low.starts_with("angle") {
            match number_and_unit(&low[5..]) {
                Some((v, u)) if u == "deg" || u == "°" => {
                    if ang.replace(v).is_some() {
                        return Err("two angles in one line".into());
                    }
                }
                _ => return Err(format!("\"{c}\": an angle is written angle 45 deg")),
            }
        } else if low.starts_with("pol") {
            let w = low.split_once(char::is_whitespace).map_or("", |x| x.1);
            let p = pol_word(w).ok_or_else(|| format!("\"{c}\": the polarisation is s, p or avg: pol s"))?;
            if pol.replace(p).is_some() {
                return Err("two polarisations in one line".into());
            }
        } else if c.contains(">=") || c.contains("<=") {
            if head.is_some() {
                return Err("two limits in one line; write one line for each".into());
            }
            head = Some(limit(c)?);
        } else {
            return Err(format!("\"{c}\" is not a part of a coating line: a limit, band, angle, pol"));
        }
    }
    let l = head.ok_or("the line has no limit: reflectance max <= 1 %")?;
    let mut w = l.name.split(' ');
    let (q, st) = (w.next().unwrap_or(""), w.next().unwrap_or(""));
    if w.next().is_some() || !(q == "reflectance" || q == "transmittance") {
        return Err(format!("\"{}\": a limit is written reflectance max <= 1 % (or transmittance, min, average)", l.name));
    }
    let stat = match st {
        "max" | "maximum" => Stat::Max,
        "min" | "minimum" => Stat::Min,
        "average" | "avg" | "mean" => Stat::Avg,
        _ => return Err(format!("\"{}\": the statistic is max, min or average", l.name)),
    };
    if (stat == Stat::Max && l.op != Op::Le) || (stat == Stat::Min && l.op != Op::Ge) {
        return Err(format!("\"{}\": a max takes <= and a min takes >=", l.name));
    }
    let lim = match l.unit.to_lowercase().as_str() {
        "%" | "percent" => l.value / 100.,
        "fraction" => l.value,
        _ => return Err(format!("\"{}\": the limit needs its unit, % or fraction (a bare number is not guessed)", l.name)),
    };
    let (Some((lo, hi)), Some(ang), Some(pol)) = (band, ang, pol) else { return Err("a limit needs its band, angle and pol: nothing is assumed (band 450 .. 650 nm, angle 0 deg, pol s)".into()) };
    Ok(Spec { q: q.to_string(), stat, op: l.op, lim, lim_text: format!("{} {}", fmt(l.value), l.unit.to_lowercase()), lo, hi, ang, pol })
}

fn p(v: f64) -> String {
    format!("{} %", d3(v * 100.))
}

/// Integral of the straight line through the samples, from the first to the last.
fn trapezoid(pts: &[(f64, f64)]) -> f64 {
    // Kahan's sum: 300 000 steps of equal size lose no digits.
    let (mut sum, mut c) = (0.0_f64, 0.0_f64);
    for w in pts.windows(2) {
        let y = (w[1].0 - w[0].0) * (w[0].1 + w[1].1) / 2. - c;
        let t = sum + y;
        c = (t - sum) - y;
        sum = t;
    }
    sum
}

fn judge(c: &Curve, s: &Spec) -> Item {
    let word = match s.stat {
        Stat::Max => "max",
        Stat::Min => "min",
        Stat::Avg => "average",
    };
    let what = format!("{} {word} {} {} over {} .. {} nm at {} deg, {}", s.q, s.op.sign(), s.lim_text, fmt(s.lo), fmt(s.hi), fmt(s.ang), s.pol);
    if c.q != s.q {
        return Item::nc(&what, format!("the file holds {}, not {}; one is never worked out from the other (scatter and absorption are not known)", c.q, s.q));
    }
    let mut sel: Vec<(f64, f64)> = c.rows.iter().filter(|r| (r.1 - s.ang).abs() <= 1e-9 * s.ang.abs().max(1.) && r.2 == s.pol).map(|r| (r.0, r.3)).collect();
    if sel.is_empty() {
        let mut have: Vec<f64> = c.rows.iter().filter(|r| r.2 == s.pol).map(|r| r.1).collect();
        have.sort_by(|a, b| a.total_cmp(b));
        have.dedup();
        let list = if have.is_empty() { format!("the file has no rows with polarisation {}", s.pol) } else { format!("polarisation {} is in the file at {} deg", s.pol, have.iter().map(|a| fmt(*a)).collect::<Vec<_>>().join(", ")) };
        return Item::nc(&what, format!("no rows at {} deg with polarisation {}; {list}; a neighbour is never used", fmt(s.ang), s.pol));
    }
    sel.sort_by(|a, b| a.0.total_cmp(&b.0));
    let tol = 1e-9 * s.hi;
    let inb: Vec<(f64, f64)> = sel.iter().copied().filter(|x| x.0 >= s.lo - tol && x.0 <= s.hi + tol).collect();
    let mut gap: Option<String> = None;
    if sel[0].0 > s.lo + tol || sel[sel.len() - 1].0 < s.hi - tol {
        gap = Some(format!("the curve covers {} to {} nm only", fmt(sel[0].0), fmt(sel[sel.len() - 1].0)));
    } else if inb.len() < 5 {
        gap = Some(format!("only {} sample(s) lie in the band (at least 5 are needed; this program's own rule)", inb.len()));
    } else {
        for w in sel.windows(2) {
            let width = w[1].0.min(s.hi) - w[0].0.max(s.lo);
            if width > 0.25 * (s.hi - s.lo) + tol {
                gap = Some(format!("a step from {} to {} nm is wider than a quarter of the band (this program's own rule)", fmt(w[0].0), fmt(w[1].0)));
                break;
            }
        }
        // A scan that lost points: all the others are much closer than the ones beside the hole.
        if gap.is_none() {
            let at: Vec<f64> = sel.iter().map(|x| x.0).collect();
            gap = quarter_report::gaps::in_sweep(&at, s.lo, s.hi).map(|h| format!("nothing is measured from {} to {} nm, where the curve has a sample every {} nm", fmt(h.from), fmt(h.to), fmt(h.usual)));
        }
    }
    if s.stat == Stat::Avg {
        if let Some(g) = gap {
            return Item::nc(&what, g);
        }
        let below = sel.iter().copied().filter(|x| x.0 < s.lo - tol).last();
        let above = sel.iter().copied().find(|x| x.0 > s.hi + tol);
        let (f, l) = (inb[0], inb[inb.len() - 1]);
        // The average, and how far off it may be: what it moves by when every other sample is left out, both ends of the band kept. With few samples also what
        // it moves by when the curve jumps from one sample to the next right beside one of them.
        let ends = |lo_v: Option<f64>, hi_v: Option<f64>| -> (f64, f64) {
            let mut pts: Vec<(f64, f64)> = vec![];
            if let Some(v) = lo_v {
                pts.push((s.lo, v));
            }
            pts.extend(inb.iter().copied());
            if let Some(v) = hi_v {
                pts.push((s.hi, v));
            }
            let last = pts.len() - 1;
            let other: Vec<(f64, f64)> = pts.iter().enumerate().filter(|(i, _)| i % 2 == 0 || *i == last).map(|(_, x)| *x).collect();
            let average = trapezoid(&pts) / (s.hi - s.lo);
            let mut rough = (average - trapezoid(&other) / (s.hi - s.lo)).abs();
            if inb.len() < 8 {
                let jumps: f64 = pts.windows(2).map(|w| (w[1].0 - w[0].0) * (w[1].1 - w[0].1).abs() / 2.).sum();
                rough = rough.max(jumps / (s.hi - s.lo));
            }
            (average, rough)
        };
        let lo_r = if f.0 - s.lo > tol { below.map(|b| (b.1.min(f.1), b.1.max(f.1))) } else { None };
        let hi_r = if s.hi - l.0 > tol { above.map(|b| (b.1.min(l.1), b.1.max(l.1))) } else { None };
        let (a_min, rough_min) = ends(lo_r.map(|x| x.0), hi_r.map(|x| x.0));
        let (a_max, rough_max) = ends(lo_r.map(|x| x.1), hi_r.map(|x| x.1));
        let (lo_v, hi_v) = (a_min.min(a_max), a_min.max(a_max));
        let (h1, h2) = (s.op.holds(lo_v, s.lim), s.op.holds(hi_v, s.lim));
        let rough = rough_min.max(rough_max);
        if h1 && h2 && !(s.op.holds(lo_v - rough, s.lim) && s.op.holds(hi_v + rough, s.lim)) {
            return Item::nc(&what, format!("average {} over {} samples by integration, but what the curve does between them can move it by {}, and with that against it the limit does not hold: the samples are too far apart for this curve", p(if s.op == Op::Le { hi_v } else { lo_v }), inb.len(), p(rough)));
        }
        if (a_max - a_min).abs() <= 1e-12 * a_max.abs().max(1e-300) {
            let ok = s.op.holds(a_min, s.lim);
            return Item::new(&what, if ok { V::Pass } else { V::Fail }, format!("average {} over {} samples by integration (margin {})", p(a_min), inb.len(), p(s.op.margin(a_min, s.lim))));
        }
        if h1 && h2 {
            return Item::new(&what, V::Pass, format!("average between {} and {} (the band edge lies between samples), {} samples, by integration", p(lo_v), p(hi_v), inb.len()));
        }
        if !h1 && !h2 {
            return Item::new(&what, V::Fail, format!("average between {} and {} (the band edge lies between samples), {} samples, by integration", p(lo_v), p(hi_v), inb.len()));
        }
        return Item::nc(&what, format!("a band edge lies between two samples and the average is between {} and {}, which is on both sides of the limit", p(lo_v), p(hi_v)));
    }
    // max or min: every sample in the band, the one that decides is named.
    let mut worst = inb.first().copied();
    for x in &inb {
        let better = match s.stat {
            Stat::Max => x.1 > worst.map_or(f64::NEG_INFINITY, |w| w.1),
            _ => x.1 < worst.map_or(f64::INFINITY, |w| w.1),
        };
        if better {
            worst = Some(*x);
        }
    }
    let Some(w) = worst else { return Item::nc(&what, gap.unwrap_or_else(|| "no sample lies in the band".into())) };
    let text = format!("{word} {} at {} nm (margin {}), {} samples", p(w.1), fmt(w.0), p(s.op.margin(w.1, s.lim)), inb.len());
    if !s.op.holds(w.1, s.lim) {
        return Item::new(&what, V::Fail, format!("{text}{}", gap.map(|g| format!("; also: {g}")).unwrap_or_default()));
    }
    if let Some(g) = gap {
        return Item::nc(&what, format!("{g}; the samples that were measured hold ({text})"));
    }
    // A band edge between two samples: the sample just outside must hold too.
    let below = sel.iter().copied().filter(|x| x.0 < s.lo - tol).last();
    let above = sel.iter().copied().find(|x| x.0 > s.hi + tol);
    for e in [below, above].into_iter().flatten() {
        let near_edge = (inb[0].0 - s.lo > tol && e.0 < s.lo) || (s.hi - inb[inb.len() - 1].0 > tol && e.0 > s.hi);
        if near_edge && !s.op.holds(e.1, s.lim) {
            return Item::nc(&what, format!("a band edge lies between two samples and the sample outside it, {} at {} nm, does not hold; the edge value is not measured ({text})", p(e.1), fmt(e.0)));
        }
    }
    Item::new(&what, V::Pass, text)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("coating", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("coating needs its limits: reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s; see: wave coating --help");
    }
    let text = match read_text(&cli.files[0]) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let curve = match read(&cli.files[0], &text) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let mut specs = vec![];
    for (i, l) in cli.lines.iter().enumerate() {
        match spec(l) {
            Ok(s) => specs.push(s),
            Err(e) => return bad(&if cli.lines.len() > 1 { format!("limit {}: {e}", i + 1) } else { e }),
        }
    }
    let mut items = vec![];
    if curve.dropped {
        items.push(lost("curve rows"));
    }
    for s in &specs {
        items.push(judge(&curve, s));
    }
    let notes = vec![
        format!("{}: {} rows, values in {}; angles and polarisations are matched exactly, never from a neighbour", base(&cli.files[0]), curve.rows.len(), if curve.pct { "%" } else { "fraction" }),
        "between two samples the curve is not measured: a max or min holds only for the samples, an average uses straight lines between them".to_string(),
    ];
    finish("wave coating: a coating curve against a spec", &notes, &items, cli.json)
}
