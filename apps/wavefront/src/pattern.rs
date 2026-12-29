//! `wave pattern FILE.csv, gain >= 8 dBi, beamwidth <= 70 deg, side lobe level <= -13 dB, front to back >= 15 dB` (row 26):
//! a measured radiation pattern (angle in degrees, gain in dB or dBi) against a spec.
//!
//! The words: GAIN is the highest sample. BEAMWIDTH is the 3 dB width of the main lobe: the angle between the two places where
//! the gain falls to the peak minus 3 dB. The places lie between two samples, so the width is given with its bracket (the
//! samples just inside, and the samples just outside) and the interpolated figure (a straight line in dB between the two
//! neighbours); a limit that lies inside the bracket is Not checked. SIDE LOBE LEVEL is the highest sample outside the main lobe
//! (which ends at the first rise after the 3 dB point, on each side) minus the peak. FRONT TO BACK is the peak minus the gain exactly
//! 180 degrees from it (some specs mean the best gain of the rear half: that is another number).
//! A pattern that is not a full turn gives none of beamwidth, side lobe level or front to back: the peak may lie outside it.

use super::cmd::*;
use super::{fmt, Outcome};

pub const HELP: &str = "\
wave pattern: gain, beamwidth, side lobe level and front to back of a measured radiation pattern

usage:
  wave pattern PATTERN.csv, gain >= 8 dBi, beamwidth <= 70 deg, side lobe level <= -13 dB, front to back >= 15 dB [--json]
  wave pattern PATTERN.csv LIMITS.txt                     one such line for each cut of the pattern
  wave pattern compare SIM.csv MEASURED.csv, window -30 .. 30 deg, gap <= 1 dB     (see: wave pattern compare --help)

PATTERN.csv has a header and two columns, such as: angle_deg,gain_dbi. Degrees only; the unit of the gain stands in its header.
Angles wrap: 0 to 360 and -180 to 180 are the same pattern; 0 and 360 may both stand when their gains are equal.
gain            the highest sample. A limit in dBi needs a column in dBi.
beamwidth       the 3 dB width of the main lobe, in degrees, as a bracket of the two samples around each crossing and a straight
                line in dB between them. A limit inside the bracket is Not checked.
side lobe level the highest sample outside the main lobe, minus the peak, in dB (negative): <= -13 dB.
front to back   the peak minus the gain exactly 180 deg from it: >= 15 dB. A point between two samples is judged only when both hold.
A pattern that is not a full turn, or has a hole that could hide a beam, gives gain only (a PASS on >= is the least that the peak can be). Fewer than 8 samples, two
equal peaks apart, or a step too coarse (fewer than 4 steps across the 3 dB beam) is Not checked.
Samples that an even turn lost (a step over three usual ones) may hide a lobe or the top of the beam: what they could change is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

pub(crate) struct Pat {
    pub(crate) ang: Vec<f64>,
    pub(crate) g: Vec<f64>,
    pub(crate) dbi: bool,
    pub(crate) full: bool,
    pub(crate) dropped: bool,
}

fn first_word(c: &str) -> String {
    c.split('(').next().unwrap_or("").replace('_', " ").split_whitespace().next().unwrap_or("").to_string()
}

pub(crate) fn read(name: &str, text: &str) -> Result<Pat, String> {
    let whole = text.ends_with('\n');
    let phys: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let mut head: Option<(usize, usize, bool)> = None;
    let (mut ang, mut g) = (vec![], vec![]);
    let mut wide = None;
    let mut dropped = false;
    for (i, line) in phys.iter().enumerate() {
        let n = i + 1;
        let t = line.trim();
        if super::is_comment(t) || super::cleared(text, n, t) {
            continue;
        }
        let mut cs: Vec<String> = t.split(',').map(|c| c.trim().to_lowercase()).collect();
        // Excel's padding.
        super::unpad_rows(&mut cs, 2, &mut wide).map_err(|e| format!("{name}: line {n}: {e}"))?;
        let Some((ai, gi, _)) = head else {
            if cs.len() != 2 {
                return Err(format!("{name}: line {n}: the header has {} columns; a pattern has two, such as angle_deg,gain_dbi", cs.len()));
            }
            let a = cs.iter().position(|c| ["angle", "theta", "phi", "azimuth", "az"].contains(&first_word(c).as_str()));
            let gi = cs.iter().position(|c| first_word(c) == "gain");
            let (Some(a), Some(gi)) = (a, gi) else {
                return Err(format!("{name}: line {n}: the header must name an angle column and a gain column with its unit, such as angle_deg,gain_dbi"));
            };
            if cs[a].contains("rad") {
                return Err(format!("{name}: line {n}: the angle is in radians; only degrees are read"));
            }
            if !cs[gi].contains("db") {
                return Err(format!("{name}: line {n}: the gain column needs its unit in the header: gain_dbi or gain_db"));
            }
            head = Some((a, gi, cs[gi].contains("dbi")));
            continue;
        };
        if i + 1 == phys.len() && !whole {
            dropped = true;
            continue;
        }
        if cs.len() != 2 {
            return Err(format!("{name}: line {n} has {} cells; a row has two", cs.len()));
        }
        let num = |k: usize, what: &str| -> Result<f64, String> {
            if cs[k].is_empty() {
                return Err(format!("{name}: line {n}: the {what} is blank; a blank is never read as 0"));
            }
            cs[k].parse::<f64>().ok().filter(|v| v.is_finite() && v.abs() < 1e6).ok_or_else(|| format!("{name}: line {n}: \"{}\" is not a number", cs[k]))
        };
        ang.push(num(ai, "angle")?);
        g.push(num(gi, "gain")?);
    }
    let Some((_, _, dbi)) = head else { return Err(format!("{name}: no header line")) };
    if ang.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    let mut rows: Vec<(f64, f64)> = ang.iter().map(|a| a.rem_euclid(360.)).zip(g.iter().copied()).map(|(a, g)| (if a > 360. - 1e-9 { 0. } else { a }, g)).collect();
    rows.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut keep: Vec<(f64, f64)> = vec![];
    for r in rows {
        if let Some(last) = keep.last() {
            if (r.0 - last.0).abs() < 1e-9 {
                if (r.1 - last.1).abs() > 1e-9 {
                    return Err(format!("{name}: two different gains ({} and {}) at the angle {} deg (360 is the same angle as 0)", fmt(last.1), fmt(r.1), fmt(r.0)));
                }
                continue;
            }
        }
        keep.push(r);
    }
    let (ang, g): (Vec<f64>, Vec<f64>) = keep.into_iter().unzip();
    let n = ang.len();
    let full = if n >= 3 {
        let mut inner: Vec<f64> = (0..n - 1).map(|i| ang[i + 1] - ang[i]).collect();
        inner.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        ang[0] + 360. - ang[n - 1] <= 1.5 * inner[inner.len() / 2]
    } else {
        false
    };
    Ok(Pat { ang, g, dbi, full, dropped })
}

#[derive(Clone, Copy, PartialEq)]
enum Q {
    Gain,
    Beam,
    Sll,
    Fb,
}

struct Spec {
    q: Q,
    op: Op,
    lim: f64,
    unit_dbi: bool,
    text: String,
}

fn spec_cell(c: &str) -> Result<Spec, String> {
    let l = limit(c)?;
    let u = l.unit.to_lowercase();
    let (q, text) = match l.name.as_str() {
        "gain" => {
            if !(u == "dbi" || u == "db") {
                return Err(format!("\"{c}\": a gain limit is in dBi (or dB)"));
            }
            (Q::Gain, format!("gain {} {} {}", l.op.sign(), fmt(l.value), l.unit))
        }
        "beamwidth" | "hpbw" | "3 db beamwidth" | "half power beamwidth" => {
            if !matches!(u.as_str(), "deg" | "degree" | "degrees" | "°") {
                return Err(format!("\"{c}\": a beamwidth is in degrees"));
            }
            if !(l.value > 0. && l.value < 360.) {
                return Err(format!("\"{c}\": a beamwidth lies above 0 and below 360 degrees"));
            }
            (Q::Beam, format!("beamwidth {} {} deg", l.op.sign(), fmt(l.value)))
        }
        "side lobe level" | "sidelobe level" | "sll" => {
            if l.op != Op::Le {
                return Err(format!("\"{c}\": a side lobe level takes <= (a lower side lobe is better): side lobe level <= -13 dB"));
            }
            if u != "db" {
                return Err(format!("\"{c}\": a side lobe level is in dB"));
            }
            if l.value > 0. {
                return Err(format!("\"{c}\": a side lobe level is below the main lobe, so negative: -13 dB"));
            }
            (Q::Sll, format!("side lobe level <= {} dB", fmt(l.value)))
        }
        "front to back" | "front to back ratio" | "f/b" => {
            if l.op != Op::Ge {
                return Err(format!("\"{c}\": front to back takes >= (a larger ratio is better)"));
            }
            if u != "db" {
                return Err(format!("\"{c}\": front to back is in dB"));
            }
            if l.value < 0. {
                return Err(format!("\"{c}\": a front to back ratio is 0 dB or more"));
            }
            (Q::Fb, format!("front to back >= {} dB", fmt(l.value)))
        }
        other => return Err(format!("\"{other}\" is not a quantity of pattern: gain, beamwidth, side lobe level, front to back")),
    };
    Ok(Spec { q, op: l.op, lim: l.value, unit_dbi: u == "dbi", text })
}

/// From the peak outward in one direction to the 3 dB level: the distances (in degrees from the peak) of the last sample at or
/// above it, of the first one below it, and the crossing found by a straight line in dB between them.
fn walk(p: &Pat, peak: usize, dir: isize, t: f64) -> Result<(f64, f64, f64), String> {
    let n = p.ang.len() as isize;
    let side = if dir > 0 { "upper" } else { "lower" };
    let mut prev = peak as isize;
    for _ in 0..n {
        let next = prev + dir;
        if next < 0 || next >= n {
            if !p.full {
                return Err(format!("the data ends before the pattern has fallen 3 dB on the {side} side"));
            }
        }
        let j = next.rem_euclid(n);
        if j == peak as isize {
            return Err("the gain never falls 3 dB below the peak".into());
        }
        let (pj, jj) = (prev as usize, j as usize);
        if p.g[jj] < t {
            let dist = |k: usize| if dir > 0 { (p.ang[k] - p.ang[peak]).rem_euclid(360.) } else { (p.ang[peak] - p.ang[k]).rem_euclid(360.) };
            let (a, b) = (dist(pj), dist(jj));
            let frac = (p.g[pj] - t) / (p.g[pj] - p.g[jj]);
            return Ok((a, b, a + frac * (b - a)));
        }
        prev = j;
    }
    Err("the gain never falls 3 dB below the peak".into())
}

/// The widest step without a sample, and where it begins.
fn widest(p: &Pat) -> (f64, f64) {
    let n = p.ang.len();
    (0..n).map(|i| (if i + 1 < n { p.ang[i + 1] - p.ang[i] } else { p.ang[0] + 360. - p.ang[n - 1] }, p.ang[i])).fold((0., 0.), |a, b| if b.0 > a.0 { b } else { a })
}

/// A step far wider than the others, wide enough to hide half a main beam. The peak itself may stand in it.
fn hole(p: &Pat, peak: usize) -> Option<(f64, f64)> {
    let n = p.ang.len();
    let mut steps: Vec<f64> = (0..n).map(|i| (p.ang[(i + 1) % n] - p.ang[i]).rem_euclid(360.)).collect();
    steps.sort_by(f64::total_cmp);
    let t = p.g[peak] - 3.;
    let beam = match (walk(p, peak, 1, t), walk(p, peak, -1, t)) {
        (Ok(r), Ok(l)) => r.2 + l.2,
        _ => 0.,
    };
    let (gap, from) = widest(p);
    (gap > 1.5 * steps[n / 2] && gap > beam / 2.).then_some((gap, from))
}

/// Where an otherwise even turn lost samples between two angles in 0 .. 360: how wide, the last angle before it, and the usual step.
/// Such a part may be too small to hide a second main lobe and still hide a side lobe, a back lobe or the top of the beam.
pub(crate) fn lost_part(p: &Pat, from: f64, to: f64) -> Option<(f64, f64, f64)> {
    // One turn more on each side, so that a part over 0 deg is seen as well.
    let turns: Vec<f64> = [-360., 0., 360.].iter().flat_map(|t| p.ang.iter().map(move |a| a + t)).collect();
    quarter_report::gaps::in_sweep(&turns, from, to).map(|h| (h.to - h.from, h.from.rem_euclid(360.), h.usual))
}

/// The same inside the 3 dB beam round the highest sample: the true top may stand there, higher and at another angle.
fn lost_in_beam(p: &Pat, pk: usize) -> Option<(f64, f64, f64)> {
    let t = p.g[pk] - 3.;
    match (walk(p, pk, 1, t), walk(p, pk, -1, t)) {
        (Ok(r), Ok(l)) => lost_part(p, p.ang[pk] - l.1, p.ang[pk] + r.1),
        _ => None,
    }
}

fn unseen((gap, from, usual): (f64, f64, f64), what: &str) -> String {
    format!("nothing is measured for {} deg after {} deg, where the file has a sample every {} deg: {what}", fmt(gap), fmt(from), fmt(usual))
}

/// The hole of a pattern that closes the circle, seen from its highest sample: a higher peak may stand in it.
pub(crate) fn peak_hole(p: &Pat) -> Option<(f64, f64)> {
    if !p.full {
        return None;
    }
    let pk = (0..p.g.len()).max_by(|&a, &b| p.g[a].total_cmp(&p.g[b]))?;
    hole(p, pk).or_else(|| lost_part(p, 0., 360.).map(|h| (h.0, h.1)))
}

fn judge(p: &Pat, s: &Spec) -> Item {
    let what = s.text.clone();
    let nc = |t: String| Item::nc(&what, t);
    let n = p.ang.len();
    if n < 8 {
        return nc(format!("{n} samples are too few: a pattern needs at least 8"));
    }
    let gmax = p.g.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let ties: Vec<usize> = (0..n).filter(|&i| p.g[i] == gmax).collect();
    let pk = ties[0];
    let ambiguous = ties.len() > 1 && !ties.windows(2).all(|w| w[1] == w[0] + 1);
    let at = format!("{} dB at {} deg", d2(gmax), fmt(p.ang[pk]));
    let hole = if p.full { hole(p, pk) } else { None };
    if s.q == Q::Gain {
        // The top of the beam may stand between two samples that an even turn lost, so the peak is at least the highest one seen.
        let hole = if p.full { hole.or_else(|| lost_part(p, 0., 360.).map(|h| (h.0, h.1))) } else { None };
        let full = p.full && hole.is_none();
        if s.unit_dbi != p.dbi {
            return nc(format!("the file's gain is in {} and the limit is in {}: dBi is against an isotropic radiator, dB is not, and nothing is converted", if p.dbi { "dBi" } else { "dB" }, if s.unit_dbi { "dBi" } else { "dB" }));
        }
        let m = d2(s.op.margin(gmax, s.lim));
        if full {
            let v = if s.op.holds(gmax, s.lim) { V::Pass } else { V::Fail };
            return Item::new(&what, v, format!("peak {at} (margin {m} dB)"));
        }
        let part = match hole {
            Some((g, a)) => format!("nothing is measured for {} deg after {} deg, so this is the highest sample of what was measured and the true peak is at least this", fmt(g), fmt(a)),
            None => "the pattern is not a full turn, so this is the highest sample of the part given and the true peak is at least this".to_string(),
        };
        return if s.op == Op::Ge && s.op.holds(gmax, s.lim) {
            Item::new(&what, V::Pass, format!("peak {at} (margin {m} dB at least); {part}"))
        } else if s.op == Op::Le && !s.op.holds(gmax, s.lim) {
            Item::new(&what, V::Fail, format!("peak {at} (margin {m} dB); {part}"))
        } else {
            nc(format!("peak {at} in the part given; {part}, so the part left out may decide"))
        };
    }
    if !p.full {
        return nc("the pattern is not a full turn (the angles do not close the circle), so the peak may lie outside it and nothing about lobes can be said".into());
    }
    if let Some((g, a)) = hole {
        return nc(format!("nothing is measured for {} deg after {} deg: a main lobe may stand there unseen", fmt(g), fmt(a)));
    }
    if ambiguous {
        return nc(format!("the highest gain, {} dB, stands at {} samples that do not touch: two main lobes, or a flat top with a dip", d2(gmax), ties.len()));
    }
    if s.q == Q::Fb {
        let target = (p.ang[pk] + 180.).rem_euclid(360.);
        let cyc = |a: f64| {
            let d = (a - target).abs();
            d.min(360. - d)
        };
        let fb = |g: f64| gmax - g;
        // With the top of the beam in a lost part, neither the peak nor the angle behind it is known.
        if let Some(h) = lost_in_beam(p, pk) {
            return nc(unseen(h, "the true peak may stand there, and then the rear is at another angle"));
        }
        if let Some(j) = (0..n).find(|&j| cyc(p.ang[j]) < 1e-6) {
            let v = fb(p.g[j]);
            let m = d2(v - s.lim);
            return Item::new(&what, if s.op.holds(v, s.lim) { V::Pass } else { V::Fail }, format!("{} dB (peak {at}, rear {} dB at {} deg; margin {m} dB)", d2(v), d2(p.g[j]), fmt(p.ang[j])));
        }
        let hi = (0..n).find(|&j| p.ang[j] > target).unwrap_or(0);
        let lo = (hi + n - 1) % n;
        let (va, vb) = (fb(p.g[lo]), fb(p.g[hi]));
        if let Some(h) = lost_part(p, target, target) {
            return nc(format!("{}, 180 deg from the peak, may read otherwise; the two samples around it give {} and {} dB", unseen(h, &format!("the rear, at {} deg", fmt(target))), d2(va), d2(vb)));
        }
        return if s.op.holds(va, s.lim) && s.op.holds(vb, s.lim) {
            Item::new(&what, V::Pass, format!("no sample lies at {} deg; the two around it, at {} and {} deg, give {} and {} dB and both hold (a narrow lobe between them cannot be seen)", fmt(target), fmt(p.ang[lo]), fmt(p.ang[hi]), d2(va), d2(vb)))
        } else {
            nc(format!("no sample lies at {} deg, 180 deg from the peak; the two around it, at {} and {} deg, give {} and {} dB and do not both hold {} dB", fmt(target), fmt(p.ang[lo]), fmt(p.ang[hi]), d2(va), d2(vb), fmt(s.lim)))
        };
    }
    let t = gmax - 3.;
    let (r, l) = match (walk(p, pk, 1, t), walk(p, pk, -1, t)) {
        (Ok(r), Ok(l)) => (r, l),
        (Err(e), _) | (_, Err(e)) => return nc(e),
    };
    let (w_lo, w_hi, w) = (r.0 + l.0, r.1 + l.1, r.2 + l.2);
    let gap = (r.1 - r.0).max(l.1 - l.0);
    if w < 4. * gap {
        return nc(format!("the step is too coarse: the 3 dB beam is about {} deg wide and the samples around its edges are {} deg apart, fewer than 4 steps across it", fmt(w), fmt(gap)));
    }
    let (widest, _) = widest(p);
    if s.q == Q::Beam {
        let (lo, hi) = (w_lo, w_hi);
        let bracket = format!("{} deg (between {} and {} deg from the samples round the 3 dB points; peak {at})", d2(w), fmt(lo), fmt(hi));
        let (holds, fails) = match s.op {
            Op::Le => (s.op.holds(hi, s.lim), !s.op.holds(lo, s.lim)),
            Op::Ge => (s.op.holds(lo, s.lim), !s.op.holds(hi, s.lim)),
        };
        // Inside the beam a lost part may hold its true top, and then the 3 dB level is higher and the beam narrower.
        if let Some(h) = lost_part(p, p.ang[pk] - l.1, p.ang[pk] + r.1).filter(|_| holds) {
            return nc(format!("3 dB beamwidth {bracket}; {}", unseen(h, "the beam cannot be told across it")));
        }
        return if holds {
            Item::new(&what, V::Pass, format!("3 dB beamwidth {bracket}; the limit holds over the whole bracket"))
        } else if fails {
            Item::new(&what, V::Fail, format!("3 dB beamwidth {bracket}; the limit fails over the whole bracket"))
        } else {
            nc(format!("3 dB beamwidth {bracket}; the limit of {} deg lies inside the bracket, because the 3 dB points are between samples. A finer step would tell", fmt(s.lim)))
        };
    }
    // Side lobe level: the main lobe ends at the first rise after the 3 dB point, on each side. A ripple of a few hundredths of a
    // decibel near the peak is not the end of it.
    if w < 4. * widest {
        return nc(format!("the largest step is {} deg and the 3 dB beam is about {} deg: lobes narrower than 4 steps cannot be seen", fmt(widest), fmt(w)));
    }
    for dir in [1, n - 1] {
        let (mut k, mut low) = (pk, gmax);
        for _ in 0..n {
            k = (k + dir) % n;
            if p.g[k] < t {
                break;
            }
            low = low.min(p.g[k]);
            if p.g[k] - low > 0.5 {
                return nc(format!("a second peak, {} dB at {} deg, stands inside the 3 dB beam with a dip of {} dB before it: whether it is a side lobe or a part of the main lobe cannot be told", d2(p.g[k]), fmt(p.ang[k]), d2(p.g[k] - low)));
            }
        }
    }
    let (mut rr, mut ll) = (pk, pk);
    let mut inm = vec![false; n];
    inm[pk] = true;
    for _ in 0..n {
        let nx = (rr + 1) % n;
        if nx == pk || (p.g[rr] < t && p.g[nx] > p.g[rr]) {
            break;
        }
        rr = nx;
        inm[rr] = true;
    }
    for _ in 0..n {
        let nx = (ll + n - 1) % n;
        if nx == pk || (p.g[ll] < t && p.g[nx] > p.g[ll]) {
            break;
        }
        ll = nx;
        inm[ll] = true;
    }
    let mut side: Option<usize> = None;
    for i in (0..n).filter(|&i| !inm[i]) {
        if side.map_or(true, |s| p.g[i] > p.g[s]) {
            side = Some(i);
        }
    }
    let Some(si) = side else { return nc("the gain never rises again after the main lobe, all the way round: no side lobe is seen (a floor of the measurement would hide one)".into()) };
    let v = p.g[si] - gmax;
    let m = d2(s.lim - v);
    if let Some(h) = lost_part(p, 0., 360.).filter(|_| s.op.holds(v, s.lim)) {
        return nc(format!("{}; the highest one seen is {} dB at {} deg", unseen(h, "a side lobe there would not be seen"), d2(v), fmt(p.ang[si])));
    }
    Item::new(&what, if s.op.holds(v, s.lim) { V::Pass } else { V::Fail }, format!("{} dB (highest side lobe sample {} dB at {} deg, peak {at}; main lobe from {} to {} deg; margin {m} dB)", d2(v), d2(p.g[si]), fmt(p.ang[si]), fmt(p.ang[ll]), fmt(p.ang[rr])))
}

pub fn run(args: &[String]) -> Outcome {
    if args.first().is_some_and(|a| a == "compare") {
        return super::patcmp::run(&args[1..]);
    }
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("pattern", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("pattern needs a limit: gain >= 8 dBi, beamwidth <= 70 deg, side lobe level <= -13 dB, front to back >= 15 dB; see: wave pattern --help");
    }
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let pat = match read(path, &text) {
        Ok(p) => p,
        Err(e) => return bad(&e),
    };
    let mut specs = vec![];
    for (i, line) in cli.lines.iter().enumerate() {
        for c in cells(line) {
            match spec_cell(c) {
                Ok(s) => specs.push(s),
                Err(e) => return bad(&format!("limit line {}: {e}", i + 1)),
            }
        }
    }
    let mut items: Vec<Item> = specs.iter().map(|s| judge(&pat, s)).collect();
    if pat.dropped {
        items.push(lost("samples"));
    }
    let head = format!("wave pattern: {} ({} samples, {}, gain in {})", base(path), pat.ang.len(), if pat.full { "a full turn".to_string() } else { format!("NOT a full turn: from {} to {} deg", fmt(pat.ang[0]), fmt(pat.ang[pat.ang.len() - 1])) }, if pat.dbi { "dBi" } else { "dB" });
    let mut notes = vec!["angles are wrapped to 0 .. 360; the 3 dB points are found by a straight line in dB between the two samples round them, and a width is judged only where its whole bracket agrees".to_string()];
    if pat.dropped {
        notes.push("the last line has no line end, so its last number may be cut; it is not used. Add a line end if the file is whole".into());
    }
    finish(&head, &notes, &items, cli.json)
}

/// What a full-turn pattern says about its main lobe and its side lobes, for `pattern compare`: the same reading as `judge`, with
/// the numbers kept. The beam is the 3 dB width as a bracket (the samples inside and outside the two crossings) and a straight line.
pub(crate) struct Lobes {
    /// Inner bracket, outer bracket and straight-line width of the 3 dB beam, in degrees.
    pub bw: (f64, f64, f64),
    /// The highest side lobe sample, in dB below the peak (negative), and where; None when the gain never rises again.
    pub sll: Option<(f64, f64)>,
}

pub(crate) fn lobes(p: &Pat) -> Result<Lobes, String> {
    let n = p.ang.len();
    if n < 8 {
        return Err(format!("{n} samples are too few: a pattern needs at least 8"));
    }
    if !p.full {
        return Err("the pattern is not a full turn, so the peak may lie outside it and nothing about lobes can be said".into());
    }
    let gmax = p.g.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let ties: Vec<usize> = (0..n).filter(|&i| p.g[i] == gmax).collect();
    let pk = ties[0];
    if ties.len() > 1 && !ties.windows(2).all(|w| w[1] == w[0] + 1) {
        return Err(format!("the highest gain, {} dB, stands at {} samples that do not touch: two main lobes, or a flat top with a dip", d2(gmax), ties.len()));
    }
    if let Some((g, a)) = hole(p, pk) {
        return Err(format!("nothing is measured for {} deg after {} deg: a main lobe may stand there unseen", fmt(g), fmt(a)));
    }
    let t = gmax - 3.;
    let (r, l) = match (walk(p, pk, 1, t), walk(p, pk, -1, t)) {
        (Ok(r), Ok(l)) => (r, l),
        (Err(e), _) | (_, Err(e)) => return Err(e),
    };
    let (w_lo, w_hi, w) = (r.0 + l.0, r.1 + l.1, r.2 + l.2);
    let gap = (r.1 - r.0).max(l.1 - l.0);
    if w < 4. * gap {
        return Err(format!("the step is too coarse: the 3 dB beam is about {} deg wide and the samples around its edges are {} deg apart, fewer than 4 steps across it", fmt(w), fmt(gap)));
    }
    let (widest_step, _) = widest(p);
    if w < 4. * widest_step {
        return Err(format!("the largest step is {} deg and the 3 dB beam is about {} deg: lobes narrower than 4 steps cannot be seen", fmt(widest_step), fmt(w)));
    }
    if let Some(h) = lost_in_beam(p, pk) {
        return Err(unseen(h, "the true peak may stand there, so the width of the beam and the lobes below it are not known"));
    }
    for dir in [1, n - 1] {
        let (mut k, mut low) = (pk, gmax);
        for _ in 0..n {
            k = (k + dir) % n;
            if p.g[k] < t {
                break;
            }
            low = low.min(p.g[k]);
            if p.g[k] - low > 0.5 {
                return Err(format!("a second peak, {} dB at {} deg, stands inside the 3 dB beam: whether it is a side lobe or a part of the main lobe cannot be told", d2(p.g[k]), fmt(p.ang[k])));
            }
        }
    }
    let (mut rr, mut ll) = (pk, pk);
    let mut inm = vec![false; n];
    inm[pk] = true;
    for _ in 0..n {
        let nx = (rr + 1) % n;
        if nx == pk || (p.g[rr] < t && p.g[nx] > p.g[rr]) {
            break;
        }
        rr = nx;
        inm[rr] = true;
    }
    for _ in 0..n {
        let nx = (ll + n - 1) % n;
        if nx == pk || (p.g[ll] < t && p.g[nx] > p.g[ll]) {
            break;
        }
        ll = nx;
        inm[ll] = true;
    }
    let mut side: Option<usize> = None;
    for i in (0..n).filter(|&i| !inm[i]) {
        if side.map_or(true, |s| p.g[i] > p.g[s]) {
            side = Some(i);
        }
    }
    Ok(Lobes { bw: (w_lo, w_hi, w), sll: side.map(|si| (p.g[si] - gmax, p.ang[si])) })
}
