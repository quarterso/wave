//! `wave exclusion CURVE.csv, source sun, exclusion angle <= 30 deg, rejection >= 70 dB, out to 90 deg` (row 65) and
//! `wave glare CURVE.csv, pst <= 1e-6, at 30 deg` (row 61): a MEASURED off-axis curve against limits that the person types.
//! Nothing is traced or computed from a lens: a curve that was not measured is not here (that would need a ray tracer).
//!
//! The curve: a heading with `angle_deg` (off the optical axis, rising, 0 or more) and one of `pst` (point source transmittance, a
//! ratio above 0 and not above 1), `pst_db` (10 log10 of it, 0 or less) or `rejection_db` (minus that, 0 or more). The three are one curve
//! in three forms; inside the program it is the rejection in dB, and PST = 10^(-rejection / 10). At least 3 rows. A zero PST is refused:
//! a detector floor is written as the floor value, which is an upper bound of the PST, so it can only make a PST limit safer, never wrongly met.
//! Between two samples the curve is a straight line in dB. A point or an edge between two samples holds only when BOTH samples hold.
//! A range of angles needs the curve to reach both ends, at least 5 samples in it and no step over a quarter of it (this program's own rule).
//! Veiling glare as a single reading (a dark spot in a bright field) is a ratio of two readings with its own definition; it is in veil.rs.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP_EXCLUSION: &str = "\
wave exclusion: sun or moon exclusion angle and out-of-field rejection, from a measured rejection curve

usage:
  wave exclusion CURVE.csv, source sun, exclusion angle <= 30 deg, rejection >= 70 dB, out to 90 deg [--json]
  wave exclusion CURVE.csv LIMITS.txt            one such line for each source (sun, moon, ...), # starts a comment

CURVE.csv has a heading with angle_deg (the angle of the source off the optical axis, rising) and one of
  rejection_db (larger is better), pst (point source transmittance, a ratio above 0 up to 1) or pst_db (0 or less)
which are the same curve in three forms: rejection = -10 log10 pst. At least 3 rows. A zero is refused (write the floor of the detector).
A line says what the rejection must be, from which angle on, and out to which angle:
  rejection >= 70 dB, exclusion angle <= 30 deg, out to 90 deg      from 30 deg out to 90 deg every point must give at least 70 dB
  source sun                                                     a label for the answer, optional
The three parts are all typed: nothing is assumed, and the curve may end at 90 deg or earlier. Needed: the curve reaches the whole range
from the exclusion angle to the end; a point between two samples holds only when both samples hold. The answer also gives the exclusion
angle that the curve really has for that rejection: the smallest angle from which it stays at or above the level out to the end of the range,
as the two samples that bracket the crossing and a straight-line figure between them.
Whether a source such as the sun or the moon needs 70 dB is not known here: the rejection is yours to type. A range with fewer than 5
samples, or a step of more than a quarter of it, is Not checked (this program's own rule).

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

pub const HELP_GLARE: &str = "\
wave glare: a measured point source transmittance (PST) curve against limits that you type

usage:
  wave glare CURVE.csv, pst <= 1e-6, at 30 deg [--json]
  wave glare CURVE.csv, pst <= -60 dB, over 20 .. 60 deg
  wave glare CURVE.csv, rejection >= 60 dB, over 20 .. 60 deg
  wave glare CURVE.csv LIMITS.txt            one such line for each limit, # starts a comment

CURVE.csv: the same as for wave exclusion (angle_deg and one of pst, pst_db, rejection_db). A PST limit takes <= and is a plain ratio
(1e-6) or in dB (-60 dB); a rejection limit takes >= and is in dB. They are the same limit: 1e-6 is 60 dB of rejection.
at 30 deg    the curve at one angle: an angle that is a sample is judged as it stands; between two samples it holds only when both hold,
             and one that is outside the curve, or in a part that the curve lost, is Not checked.
over 20 .. 60 deg   every sample in the range and both edges; the curve must reach both ends, with at least 5 samples and no step of more than a
             quarter of the range (this program's own rule).
The curve is measured: nothing is worked out from a lens. A veiling glare index (a dark spot in a bright field) is a ratio of two readings
and has its own form: wave glare veiling, spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, veiling glare index <= 1 % (see: wave glare veiling --help). A last line with no line end is not used, and the answer is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

pub struct Curve {
    a: Vec<f64>,
    /// Rejection in dB: larger is better.
    r: Vec<f64>,
    dropped: bool,
}

fn read(name: &str, text: &str) -> Result<Curve, String> {
    let t = tab::read(name, text)?;
    let known = ["angle_deg", "pst", "pst_db", "rejection_db"];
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
    let ai = pos("angle_deg").ok_or_else(|| format!("{name}: the heading has no angle_deg column (degrees off the optical axis)"))?;
    let forms: Vec<usize> = ["pst", "pst_db", "rejection_db"].iter().filter_map(|h| pos(h)).collect();
    if forms.len() != 1 || t.head.len() != 2 {
        return Err(format!("{name}: the heading must have angle_deg and exactly one of pst, pst_db, rejection_db"));
    }
    let vi = forms[0];
    if t.rows.len() < 3 {
        return Err(format!("{name}: {} data rows; a curve needs at least 3", t.rows.len()));
    }
    let (mut a, mut r) = (vec![], vec![]);
    for (n, cs) in &t.rows {
        let x = tab::num(name, *n, "angle", &cs[ai])?;
        if x < 0. {
            return Err(format!("{name}: line {n}: an angle off the axis is 0 or more"));
        }
        if let Some(&last) = a.last() {
            if x <= last {
                return Err(format!("{name}: line {n}: the angle {} does not rise above the one before it (an angle stands twice, or the rows are not in order)", fmt(x)));
            }
        }
        let v = tab::num(name, *n, "value", &cs[vi])?;
        let rej = match t.head[vi].as_str() {
            "pst" => {
                if !(v > 0. && v <= 1.) {
                    return Err(format!("{name}: line {n}: a PST of {v} is not above 0 and at most 1 (write the floor of the detector for a reading of 0)"));
                }
                -10. * v.log10()
            }
            "pst_db" => {
                if v > 0. {
                    return Err(format!("{name}: line {n}: a PST of {} dB is above 0 dB: it is a transmittance, at most 1", fmt(v)));
                }
                -v
            }
            _ => {
                if v < 0. {
                    return Err(format!("{name}: line {n}: a rejection of {} dB is below 0 dB", fmt(v)));
                }
                v
            }
        };
        a.push(x);
        r.push(rej);
    }
    Ok(Curve { a, r, dropped: t.dropped })
}

fn pst(rej: f64) -> String {
    format!("PST {:.3e}", 10f64.powf(-rej / 10.))
}

fn shown(rej: f64) -> String {
    format!("{} dB rejection ({})", d2(rej), pst(rej))
}

enum Res {
    Pass(f64, f64, usize, Vec<String>),
    Fail(f64, f64, usize, usize),
    Nc(String),
}

/// Rejection at least `lim` dB over the angles `lo` .. `hi` (`lo` = `hi` is one angle). `range` asks for the sampling rule.
fn over(c: &Curve, lo: f64, hi: f64, lim: f64, range: bool) -> Res {
    let (a, r) = (&c.a, &c.r);
    let n = a.len();
    let eps = 1e-9 * hi.max(1.);
    if a[0] > lo + eps || a[n - 1] < hi - eps {
        return Res::Nc(format!("the curve covers {} to {} deg and {} is asked: what lies outside it is not measured", fmt(a[0]), fmt(a[n - 1]), if range { format!("{} to {} deg", fmt(lo), fmt(hi)) } else { format!("{} deg", fmt(lo)) }));
    }
    let inside: Vec<usize> = (0..n).filter(|&i| a[i] >= lo - eps && a[i] <= hi + eps).collect();
    let mut worst: Option<usize> = None;
    let mut failing = 0;
    for &i in &inside {
        if !Op::Ge.holds(r[i], lim) {
            failing += 1;
        }
        if worst.map_or(true, |w| r[i] < r[w]) {
            worst = Some(i);
        }
    }
    if let Some(w) = worst {
        if failing > 0 {
            return Res::Fail(r[w], a[w], failing, inside.len());
        }
    }
    let mut notes = vec![];
    let mut low: Option<(f64, f64)> = worst.map(|w| (r[w], a[w]));
    let edges = if range { vec![lo, hi] } else { vec![lo] };
    for edge in edges {
        if inside.iter().any(|&i| (a[i] - edge).abs() <= eps) {
            continue;
        }
        let Some(j) = (0..n - 1).find(|&j| a[j] < edge && edge < a[j + 1]) else { return Res::Nc(format!("{} deg lies between no two samples", fmt(edge))) };
        if !(Op::Ge.holds(r[j], lim) && Op::Ge.holds(r[j + 1], lim)) {
            let bad = if Op::Ge.holds(r[j], lim) { j + 1 } else { j };
            return Res::Nc(format!("{} deg lies between the samples at {} and {} deg, and the one at {} deg gives {} against {} dB; between samples nothing is measured", fmt(edge), fmt(a[j]), fmt(a[j + 1]), fmt(a[bad]), shown(r[bad]), fmt(lim)));
        }
        let m = if r[j] < r[j + 1] { j } else { j + 1 };
        if low.map_or(true, |l| r[m] < l.0) {
            low = Some((r[m], a[m]));
        }
        notes.push(format!("{} deg lies between the samples at {} and {} deg; both hold", fmt(edge), fmt(a[j]), fmt(a[j + 1])));
    }
    if range {
        if inside.len() < 5 {
            return Res::Nc(format!("{} samples in the range: at least 5 are needed (this program's own rule)", inside.len()));
        }
        let marks: Vec<f64> = std::iter::once(lo).chain(inside.iter().map(|&i| a[i])).chain(std::iter::once(hi)).collect();
        let (gap, from) = marks.windows(2).map(|w| (w[1] - w[0], w[0])).fold((0., lo), |x, y| if y.0 > x.0 { y } else { x });
        if gap > (hi - lo) / 4. + eps {
            return Res::Nc(format!("all {} samples hold, but nothing is measured for {} deg after {} deg, more than a quarter of the range: a ghost there would not be seen", inside.len(), fmt(gap), fmt(from)));
        }
        if let Some(h) = quarter_report::gaps::in_sweep(a, lo, hi) {
            return Res::Nc(format!("all {} samples hold, but nothing is measured from {} to {} deg, where the curve has a sample every {} deg: a ghost there would not be seen", inside.len(), fmt(h.from), fmt(h.to), fmt(h.usual)));
        }
    } else if let Some(h) = quarter_report::gaps::in_sweep(a, lo, hi) {
        // One angle in a lost part of the curve: the two samples beside it are far away and say nothing of it.
        return Res::Nc(format!("both samples beside {} deg hold, but nothing is measured from {} to {} deg, where the curve has a sample every {} deg: a ghost there would not be seen", fmt(lo), fmt(h.from), fmt(h.to), fmt(h.usual)));
    }
    let (v, at) = low.unwrap_or((r[0], a[0]));
    Res::Pass(v, at, inside.len(), notes)
}

fn judge_item(what: &str, res: Res, lim: f64) -> Item {
    match res {
        Res::Pass(v, at, n, notes) => {
            let tail = if notes.is_empty() { String::new() } else { format!("; {}", notes.join("; ")) };
            Item::new(what, V::Pass, format!("lowest {} at {} deg (margin {} dB), {} samples inside{}", shown(v), fmt(at), d2(v - lim), n, tail))
        }
        Res::Fail(v, at, f, n) => Item::new(what, V::Fail, format!("lowest {} at {} deg (margin {} dB); {} of {} samples fail", shown(v), fmt(at), d2(v - lim), f, n)),
        Res::Nc(t) => Item::nc(what, t),
    }
}

fn deg(cell: &str, word: &str) -> Result<f64, String> {
    let (v, u) = number_and_unit(cell.get(word.len()..).unwrap_or("")).ok_or_else(|| format!("\"{cell}\": {word} needs an angle, such as {word} 30 deg"))?;
    if !matches!(u.to_lowercase().as_str(), "deg" | "°" | "degree" | "degrees") {
        return Err(format!("\"{cell}\": an angle is in degrees"));
    }
    if v < 0. {
        return Err(format!("\"{cell}\": an angle off the axis is 0 or more"));
    }
    Ok(v)
}

/// A rejection limit in dB, from `rejection >= 70 dB`, or a PST limit `pst <= 1e-6` / `pst <= -60 dB`.
fn rejection_limit(c: &str) -> Result<(f64, String), String> {
    let l = limit(c)?;
    let u = l.unit.to_lowercase();
    match l.name.as_str() {
        "rejection" | "out of field rejection" | "oof rejection" => {
            if l.op != Op::Ge {
                return Err(format!("\"{c}\": a rejection takes >= (more rejection is better)"));
            }
            if u != "db" {
                return Err(format!("\"{c}\": a rejection is in dB"));
            }
            if l.value < 0. {
                return Err(format!("\"{c}\": a rejection is 0 dB or more"));
            }
            Ok((l.value, format!("rejection >= {} dB", fmt(l.value))))
        }
        "pst" | "point source transmittance" => {
            if l.op != Op::Le {
                return Err(format!("\"{c}\": a PST takes <= (less light is better)"));
            }
            match u.as_str() {
                "" => {
                    if !(l.value > 0. && l.value <= 1.) {
                        return Err(format!("\"{c}\": a PST limit as a ratio is above 0 and at most 1"));
                    }
                    Ok((-10. * l.value.log10(), format!("pst <= {}", fmt_sci(l.value))))
                }
                "db" => {
                    if l.value > 0. {
                        return Err(format!("\"{c}\": a PST in dB is 0 or less"));
                    }
                    Ok((-l.value, format!("pst <= {} dB", fmt(l.value))))
                }
                _ => Err(format!("\"{c}\": a PST limit is a plain ratio (1e-6) or in dB (-60 dB)")),
            }
        }
        other => Err(format!("\"{other}\" is not a quantity here: pst, rejection")),
    }
}

fn fmt_sci(v: f64) -> String {
    if v != 0. && (v.abs() < 1e-3 || v.abs() >= 1e6) {
        format!("{v:e}")
    } else {
        fmt(v)
    }
}

fn open(args: &[String], verb: &str, help: &str) -> Result<(String, Curve, Vec<String>, bool), Outcome> {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Err(Outcome { stdout: help.into(), ..Outcome::default() });
    }
    let cli = parse(verb, args, 1).map_err(|e| bad(&e))?;
    if cli.lines.is_empty() {
        return Err(bad(&format!("{verb} needs a limit; see: wave {verb} --help")));
    }
    let path = cli.files[0].clone();
    let text = read_text(&path).map_err(|e| bad(&e))?;
    let c = read(&path, &text).map_err(|e| bad(&e))?;
    Ok((path, c, cli.lines, cli.json))
}

pub fn glare(args: &[String]) -> Outcome {
    if let Some(first) = args.first().filter(|a| a.to_lowercase().starts_with("veiling") && !a.to_lowercase().starts_with("veiling glare")) {
        let mut rest: Vec<String> = args.to_vec();
        rest[0] = first["veiling".len()..].trim_start_matches(|c: char| c == ',' || c.is_whitespace()).to_string();
        rest.retain(|a| !a.is_empty());
        return super::veil::run(&rest);
    }
    let (path, c, lines, json) = match open(args, "glare", HELP_GLARE) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let mut items = vec![];
    for (i, line) in lines.iter().enumerate() {
        let (mut lim, mut at, mut range): (Option<(f64, String)>, Option<f64>, Option<(f64, f64)>) = (None, None, None);
        for cell in cells(line) {
            let low = cell.to_lowercase();
            let r: Result<(), String> = (|| {
                if low.starts_with("at ") || low == "at" {
                    let v = deg(&cell, "at")?;
                    if at.replace(v).is_some() {
                        return Err("two angles in one line".into());
                    }
                } else if low.starts_with("over") {
                    let (x, y) = low[4..].split_once("..").ok_or_else(|| format!("\"{cell}\": a range is written over 20 .. 60 deg"))?;
                    let (p, up) = number_and_unit(x).ok_or_else(|| format!("\"{cell}\": the start of the range is not a number"))?;
                    let (q, uq) = number_and_unit(y).ok_or_else(|| format!("\"{cell}\": the end of the range is not a number"))?;
                    let ok = |u: &str| matches!(u, "deg" | "°" | "degree" | "degrees");
                    if !(ok(&uq) && (up.is_empty() || ok(&up))) {
                        return Err(format!("\"{cell}\": a range is in degrees"));
                    }
                    if !(p >= 0. && q > p) {
                        return Err(format!("\"{cell}\": the range rises from 0 or more to a larger angle"));
                    }
                    if range.replace((p, q)).is_some() {
                        return Err("two ranges in one line".into());
                    }
                } else {
                    let (v, t) = rejection_limit(&cell)?;
                    if lim.replace((v, t)).is_some() {
                        return Err("two limits in one line; write one line for each".into());
                    }
                }
                Ok(())
            })();
            if let Err(e) = r {
                return bad(&format!("limit line {}: {e}", i + 1));
            }
        }
        let Some((rej, t)) = lim else { return bad(&format!("limit line {}: no limit: pst <= 1e-6, at 30 deg", i + 1)) };
        let (res, place) = match (at, range) {
            (Some(x), None) => (over(&c, x, x, rej, false), format!("at {} deg", fmt(x))),
            (None, Some((p, q))) => (over(&c, p, q, rej, true), format!("over {} .. {} deg", fmt(p), fmt(q))),
            _ => return bad(&format!("limit line {}: give the angle: at 30 deg, or over 20 .. 60 deg (the whole curve is never assumed)", i + 1)),
        };
        items.push(judge_item(&format!("{t} {place}"), res, rej));
    }
    if c.dropped {
        items.push(lost("samples"));
    }
    let head = format!("wave glare: {} ({} samples from {} to {} deg off the axis)", base(&path), c.a.len(), fmt(c.a[0]), fmt(c.a[c.a.len() - 1]));
    let mut notes = vec!["measured curve, straight line in dB between samples; a point between samples holds only when both neighbours hold. Nothing is worked out from a lens; a veiling glare index is read by wave glare veiling".to_string()];
    if c.dropped {
        notes.push("the last line has no line end, so its last number may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, json)
}

pub fn exclusion(args: &[String]) -> Outcome {
    let (path, c, lines, json) = match open(args, "exclusion", HELP_EXCLUSION) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let mut items = vec![];
    for (i, line) in lines.iter().enumerate() {
        let (mut source, mut rej, mut from, mut to): (Option<String>, Option<(f64, String)>, Option<f64>, Option<f64>) = (None, None, None, None);
        for cell in cells(line) {
            let low = cell.to_lowercase();
            let r: Result<(), String> = (|| {
                if low.starts_with("source") {
                    let w = cell[6..].trim();
                    if w.is_empty() || source.replace(w.to_string()).is_some() {
                        return Err("a source is named once, such as source sun".into());
                    }
                } else if low.starts_with("exclusion angle") {
                    let l = limit(&cell)?;
                    if l.op != Op::Le || !matches!(l.unit.to_lowercase().as_str(), "deg" | "°" | "degree" | "degrees") || !(l.value >= 0.) {
                        return Err(format!("\"{cell}\": an exclusion angle is written exclusion angle <= 30 deg (a smaller angle is better)"));
                    }
                    if from.replace(l.value).is_some() {
                        return Err("two exclusion angles in one line".into());
                    }
                } else if low.starts_with("out to") {
                    let v = deg(&cell, "out to")?;
                    if to.replace(v).is_some() {
                        return Err("two ends in one line".into());
                    }
                } else {
                    let (v, t) = rejection_limit(&cell)?;
                    if rej.replace((v, t)).is_some() {
                        return Err("two rejections in one line; write one line for each source".into());
                    }
                }
                Ok(())
            })();
            if let Err(e) = r {
                return bad(&format!("limit line {}: {e}", i + 1));
            }
        }
        let n = i + 1;
        let (Some((lim, t)), Some(from), Some(to)) = (rej, from, to) else {
            return bad(&format!("limit line {n}: needs all three of rejection >= 70 dB, exclusion angle <= 30 deg and out to 90 deg: none of them is assumed"));
        };
        if !(to > from) {
            return bad(&format!("limit line {n}: the end (out to {} deg) must be larger than the exclusion angle ({} deg)", fmt(to), fmt(from)));
        }
        let name = source.map_or(String::new(), |s| format!("{s}: "));
        let what = format!("{name}{t} from {} to {} deg", fmt(from), fmt(to));
        items.push(judge_item(&what, over(&c, from, to, lim, true), lim));
        // The exclusion angle that the curve has: the smallest angle from which every sample out to `to` holds.
        let last = (0..c.a.len()).filter(|&k| c.a[k] <= to + 1e-9).last().unwrap_or(0);
        let label = format!("{name}exclusion angle for {} dB", fmt(lim));
        if c.a[c.a.len() - 1] < to - 1e-9 {
            items.push(Item::tagged("INFO", &label, V::Pass, format!("the curve ends at {} deg, before {} deg: not worked out", fmt(c.a[c.a.len() - 1]), fmt(to))));
        } else if !Op::Ge.holds(c.r[last], lim) {
            items.push(Item::tagged("INFO", &label, V::Pass, format!("none: the sample at {} deg gives {} against {} dB", fmt(c.a[last]), shown(c.r[last]), fmt(lim))));
        } else {
            match (0..=last).rev().find(|&k| !Op::Ge.holds(c.r[k], lim)) {
                None => items.push(Item::tagged("INFO", &label, V::Pass, format!("at or below {} deg: every sample from the first, at {} deg, holds", fmt(c.a[0]), fmt(c.a[0])))),
                Some(k) => {
                    let frac = (lim - c.r[k]) / (c.r[k + 1] - c.r[k]);
                    let x = c.a[k] + frac * (c.a[k + 1] - c.a[k]);
                    items.push(Item::tagged("INFO", &label, V::Pass, format!("between {} and {} deg (the last sample that fails is at {} deg, the first that holds from there out is at {} deg); about {} deg by a straight line in dB", fmt(c.a[k]), fmt(c.a[k + 1]), fmt(c.a[k]), fmt(c.a[k + 1]), d2(x))));
                }
            }
        }
    }
    if c.dropped {
        items.push(lost("samples"));
    }
    let head = format!("wave exclusion: {} ({} samples from {} to {} deg off the axis)", base(&path), c.a.len(), fmt(c.a[0]), fmt(c.a[c.a.len() - 1]));
    let mut notes = vec!["measured curve, straight line in dB between samples; a point between samples holds only when both neighbours hold. The rejection a source needs is typed, not known here".to_string()];
    if c.dropped {
        notes.push("the last line has no line end, so its last number may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, json)
}
