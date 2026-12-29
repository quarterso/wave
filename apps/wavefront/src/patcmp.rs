//! `wave pattern compare SIM.csv MEASURED.csv, window -30 .. 30 deg, gap <= 1 dB, gain difference <= 0.5 dB` (row 28): a simulated
//! antenna pattern against a measured one. Both files are read as `wave pattern` reads them (angle in degrees, gain in dB or dBi,
//! angles wrapped to 0 .. 360).
//!
//! GAP: at every angle of either file inside the window (and at the two ends of the window) the gain of each pattern is taken: its own
//! sample, or a straight line in dB between its own two neighbouring samples. A file is never read outside its own points (not past
//! its first or last angle unless it is a full turn), and never across a step wider than three times its median step: that angle is
//! Not checked. The worst gap is the largest |simulated - measured|. A gap over the limit at any angle is FAIL; an angle that could
//! not be compared makes the rest Not checked.
//! GAIN DIFFERENCE is the difference of the two peaks. BEAMWIDTH DIFFERENCE compares the two 3 dB widths as brackets (a limit that lies
//! inside the range of possible differences is Not checked). SIDE LOBE DIFFERENCE is the difference of the two side lobe levels,
//! each below its own peak. All three need a full turn in both files, as `wave pattern` does.
//! Two files in different gain units (dB and dBi) are not compared by gain or gap; `normalised` compares each minus its own peak.

use super::cmd::*;
use super::pattern::{self, Pat};
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave pattern compare: a simulated antenna pattern against a measured one

usage:
  wave pattern compare SIM.csv MEASURED.csv, window -30 .. 30 deg, gap <= 1 dB, gain difference <= 0.5 dB, beamwidth difference <= 5 deg, side lobe difference <= 3 dB [, normalised] [--json]
  wave pattern compare SIM.csv MEASURED.csv LIMITS.txt          the same, as one line in a file

Both files are read like wave pattern: a heading such as angle_deg,gain_dbi, angles in degrees (wrapped, 0 to 360 and -180 to 180
are the same), the unit of the gain in its heading. The two files need not use the same angles.
gap                 the largest |simulated - measured| in dB over the window. Both patterns are read at every angle of either file inside
                    the window and at its two ends: at a sample as it stands, between two samples by a straight line in dB between
                    the neighbours of that file only. A file is never read outside its own angles (a full turn wraps), and not across
                    a step of more than three times its median step: that angle is Not checked. Needs a window. A PASS needs at least 5
                    samples of each file in it, and no step of more than a quarter of it (this program's own rule).
gain difference     |peak of simulated - peak of measured|. Both must be full turns, and in the same unit (dB or dBi).
beamwidth difference  |3 dB width of simulated - of measured|, from the widths as brackets (see wave pattern); a limit inside the range of
                    possible differences is Not checked.
side lobe difference  |side lobe level of simulated - of measured|, each in dB below its own peak.
normalised          each pattern minus its own peak before the gap; the gain difference is then not asked.
Every limit is typed; none is assumed. A last line without a line end is not used and makes the answer Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

#[derive(Clone, Copy, PartialEq)]
enum Q {
    Gap,
    Gain,
    Beam,
    Side,
}

struct Spec {
    q: Q,
    lim: f64,
    text: String,
}

fn spec(line: &str) -> Result<(Vec<Spec>, Option<(f64, f64)>, bool), String> {
    let (mut specs, mut window, mut normalised) = (vec![], None, false);
    for c in cells(line) {
        let low = c.to_lowercase();
        if low == "normalised" || low == "normalized" {
            normalised = true;
        } else if low.starts_with("window") {
            let (a, b) = low[6..].split_once("..").ok_or_else(|| format!("\"{c}\": a window is written window -30 .. 30 deg"))?;
            let (x, ux) = number_and_unit(a).ok_or_else(|| format!("\"{c}\": the start of the window is not a number"))?;
            let (y, uy) = number_and_unit(b).ok_or_else(|| format!("\"{c}\": the end of the window is not a number"))?;
            let ok = |u: &str| matches!(u, "deg" | "°" | "degree" | "degrees");
            if !(ok(&uy) && (ux.is_empty() || ok(&ux))) {
                return Err(format!("\"{c}\": a window is in degrees"));
            }
            if !(y > x && y - x <= 360.) {
                return Err(format!("\"{c}\": the window rises from a start to a larger end and is at most 360 degrees wide"));
            }
            if window.replace((x, y)).is_some() {
                return Err("two windows in one line".into());
            }
        } else {
            let l = limit(c)?;
            let u = l.unit.to_lowercase();
            if l.op != Op::Le {
                return Err(format!("\"{c}\": a difference or a gap takes <= (a smaller one is better)"));
            }
            if !(l.value >= 0.) {
                return Err(format!("\"{c}\": a limit on a difference is 0 or more"));
            }
            let (q, want, name) = match l.name.as_str() {
                "gap" | "worst gap" => (Q::Gap, "db", "gap"),
                "gain difference" => (Q::Gain, "db", "gain difference"),
                "beamwidth difference" | "beam width difference" => (Q::Beam, "deg", "beamwidth difference"),
                "side lobe difference" | "sidelobe difference" => (Q::Side, "db", "side lobe difference"),
                other => return Err(format!("\"{other}\" is not a quantity of pattern compare: gap, gain difference, beamwidth difference, side lobe difference")),
            };
            let unit_ok = if want == "deg" { matches!(u.as_str(), "deg" | "°" | "degree" | "degrees") } else { u == "db" };
            if !unit_ok {
                return Err(format!("\"{c}\": the {name} is in {}", if want == "deg" { "degrees" } else { "dB" }));
            }
            if specs.iter().any(|s: &Spec| s.q == q) {
                return Err(format!("{name} is given twice"));
            }
            specs.push(Spec { q, lim: l.value, text: format!("{name} <= {} {}", fmt(l.value), if want == "deg" { "deg" } else { "dB" }) });
        }
    }
    Ok((specs, window, normalised))
}

enum Why {
    Outside,
    Wide(f64),
}

fn median_step(p: &Pat) -> f64 {
    let n = p.ang.len();
    let mut s: Vec<f64> = (0..n - 1).map(|i| p.ang[i + 1] - p.ang[i]).collect();
    if p.full {
        s.push(p.ang[0] + 360. - p.ang[n - 1]);
    }
    if s.is_empty() {
        return 360.;
    }
    s.sort_by(|a, b| a.total_cmp(b));
    s[s.len() / 2]
}

/// The gain at angle `x` (any real, degrees): a sample as it stands, or a straight line in dB between the two neighbours.
/// The bool is true when the value is between samples.
fn at(p: &Pat, x: f64) -> Result<(f64, bool), Why> {
    let n = p.ang.len();
    let xr = x.rem_euclid(360.);
    if let Some(i) = (0..n).find(|&i| (p.ang[i] - xr).abs() < 1e-9 || (p.ang[i] - xr).abs() > 360. - 1e-9) {
        return Ok((p.g[i], false));
    }
    let hi = (0..n).find(|&i| p.ang[i] > xr);
    let (a, ga, b, gb) = match hi {
        Some(0) => {
            if !p.full {
                return Err(Why::Outside);
            }
            (p.ang[n - 1] - 360., p.g[n - 1], p.ang[0], p.g[0])
        }
        Some(h) => (p.ang[h - 1], p.g[h - 1], p.ang[h], p.g[h]),
        None => {
            if !p.full {
                return Err(Why::Outside);
            }
            (p.ang[n - 1], p.g[n - 1], p.ang[0] + 360., p.g[0])
        }
    };
    let step = b - a;
    if step > 3. * median_step(p) + 1e-9 {
        return Err(Why::Wide(step));
    }
    Ok((ga + (gb - ga) * (xr - a) / step, true))
}

fn gap_item(s: &Pat, m: &Pat, win: Option<(f64, f64)>, normalised: bool, lim: f64, text: &str) -> Item {
    let Some((lo, hi)) = win else { return Item::nc(text, "no window was typed: the angles to compare are never assumed (window -30 .. 30 deg)".into()) };
    let what = format!("{text}, window {} .. {} deg", fmt(lo), fmt(hi));
    if !normalised && s.dbi != m.dbi {
        return Item::nc(&what, format!("the simulated gain is in {} and the measured in {}: dBi is against an isotropic radiator, dB is not, and nothing is converted. Type normalised to compare the shapes", if s.dbi { "dBi" } else { "dB" }, if m.dbi { "dBi" } else { "dB" }));
    }
    let (mut off_s, mut off_m) = (0., 0.);
    if normalised {
        for (p, which, off) in [(s, "simulated", &mut off_s), (m, "measured", &mut off_m)] {
            if !p.full {
                return Item::nc(&what, format!("the {which} pattern is not a full turn, so its peak may lie outside it and cannot be taken away"));
            }
            if let Some((g, a)) = pattern::peak_hole(p) {
                return Item::nc(&what, format!("nothing is measured for {} deg after {} deg in the {which} file, so its peak may stand there and cannot be taken away", fmt(g), fmt(a)));
            }
            *off = p.g.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        }
    }
    let mut xs: Vec<f64> = vec![lo, hi];
    for p in [s, m] {
        for &a in &p.ang {
            for k in -2..=2 {
                let x = a + 360. * k as f64;
                if x >= lo - 1e-9 && x <= hi + 1e-9 {
                    xs.push(x);
                }
            }
        }
    }
    xs.sort_by(|a, b| a.total_cmp(b));
    xs.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
    let (mut worst, mut fails, mut unknown, mut interp): (Option<(f64, f64, f64, f64)>, usize, Option<String>, usize) = (None, 0, None, 0);
    for &x in &xs {
        let (vs, vm) = (at(s, x), at(m, x));
        match (vs, vm) {
            (Ok((a, ia)), Ok((b, ib))) => {
                let (a, b) = (a - off_s, b - off_m);
                if ia || ib {
                    interp += 1;
                }
                let g = (a - b).abs();
                if worst.map_or(true, |w| g > w.0) {
                    worst = Some((g, x, a, b));
                }
                if !Op::Le.holds(g, lim) {
                    fails += 1;
                }
            }
            (e1, e2) => {
                if unknown.is_none() {
                    let which = if e1.is_err() { ("simulated", e1.err()) } else { ("measured", e2.err()) };
                    let why = match which.1 {
                        Some(Why::Wide(w)) => format!("the {} file has a step of {} deg around {} deg, wider than three times its median step: a straight line across it would be a guess", which.0, fmt(w), fmt(x)),
                        _ => format!("the {} file has no points at {} deg and is never read outside its own angles", which.0, fmt(x)),
                    };
                    unknown = Some(why);
                }
            }
        }
    }
    let tail = |w: (f64, f64, f64, f64)| format!("worst gap {} dB at {} deg (simulated {} dB, measured {} dB; margin {} dB); {} angles compared, {} of them between samples", d2(w.0), fmt(w.1), d2(w.2), d2(w.3), d2(lim - w.0), xs.len(), interp);
    match (worst, fails, unknown) {
        (Some(w), f, _) if f > 0 => Item::new(&what, V::Fail, format!("{}; {} angles are over the limit", tail(w), f)),
        (_, _, Some(u)) => Item::nc(&what, format!("{u}{}", worst.map_or(String::new(), |w| format!("; the angles that could be compared hold: {}", tail(w))))),
        (Some(w), _, None) => {
            // A straight line between two far samples agrees with anything: each file needs samples of its own in the window.
            for (p, which) in [(s, "simulated"), (m, "measured")] {
                let mut own: Vec<f64> = vec![];
                for &a in &p.ang {
                    own.extend((-2..=2).map(|k| a + 360. * k as f64).filter(|x| *x >= lo - 1e-9 && *x <= hi + 1e-9));
                }
                own.sort_by(|a, b| a.total_cmp(b));
                if own.len() < 5 {
                    return Item::nc(&what, format!("the {which} file has {} samples in the window: at least 5 are needed (this program's own rule); {}", own.len(), tail(w)));
                }
                let marks: Vec<f64> = std::iter::once(lo).chain(own).chain(std::iter::once(hi)).collect();
                let (gap, from) = marks.windows(2).map(|w| (w[1] - w[0], w[0])).fold((0., lo), |a, b| if b.0 > a.0 { b } else { a });
                if gap > (hi - lo) / 4. + 1e-9 {
                    return Item::nc(&what, format!("the {which} file has nothing for {} deg after {} deg, more than a quarter of the window: a lobe there would not be seen (this program's own rule); {}", fmt(gap), fmt(from), tail(w)));
                }
            }
            Item::new(&what, V::Pass, tail(w))
        }
        (None, _, None) => Item::nc(&what, "no angle could be compared".into()),
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("pattern compare", args, 2) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("pattern compare needs one line of limits: window -30 .. 30 deg, gap <= 1 dB; see: wave pattern compare --help");
    }
    let (specs, window, normalised) = match spec(&cli.lines[0]) {
        Ok(x) => x,
        Err(e) => return bad(&format!("limit line: {e}")),
    };
    if specs.is_empty() {
        return bad("pattern compare needs a limit: gap <= 1 dB, gain difference <= 0.5 dB, beamwidth difference <= 5 deg, side lobe difference <= 3 dB");
    }
    if let Some(e) = one_file_twice(&cli.files) {
        return bad(&e);
    }
    let mut pats = vec![];
    for path in &cli.files {
        let text = match read_text(path) {
            Ok(t) => t,
            Err(e) => return bad(&e),
        };
        match pattern::read(path, &text) {
            Ok(p) => pats.push(p),
            Err(e) => return bad(&e),
        }
    }
    let (s, m) = (&pats[0], &pats[1]);
    let (ls, lm) = (pattern::lobes(s), pattern::lobes(m));
    let mut items: Vec<Item> = vec![];
    for sp in &specs {
        let item = match sp.q {
            Q::Gap => gap_item(s, m, window, normalised, sp.lim, &sp.text),
            Q::Gain => {
                if normalised {
                    Item::nc(&sp.text, "normalised: each pattern is taken minus its own peak, so the gain is not compared".into())
                } else if s.dbi != m.dbi {
                    Item::nc(&sp.text, "the two files give the gain in different units (dB and dBi); nothing is converted".into())
                } else if !(s.full && m.full) {
                    Item::nc(&sp.text, "a pattern that is not a full turn may have its peak outside it: the peaks cannot be compared".into())
                } else {
                    let (a, b) = (s.g.iter().cloned().fold(f64::NEG_INFINITY, f64::max), m.g.iter().cloned().fold(f64::NEG_INFINITY, f64::max));
                    let d = (a - b).abs();
                    let text = format!("{} dB (simulated peak {} dB, measured peak {} dB; margin {} dB)", d2(d), d2(a), d2(b), d2(sp.lim - d));
                    // Beside a hole the highest sample is only the least that the peak can be. A failure stands only when the
                    // holed file is already over the limit above the other, which more data cannot undo.
                    let (holed_s, holed_m) = (pattern::peak_hole(s), pattern::peak_hole(m));
                    let sure = match (holed_s, holed_m) {
                        (None, None) => true,
                        (Some(_), None) => !Op::Le.holds(a - b, sp.lim),
                        (None, Some(_)) => !Op::Le.holds(b - a, sp.lim),
                        (Some(_), Some(_)) => false,
                    };
                    match holed_s.map(|h| ("simulated", h)).or(holed_m.map(|h| ("measured", h))) {
                        Some((which, (gap, from))) if !sure => Item::nc(&sp.text, format!("nothing is measured for {} deg after {} deg in the {which} file, so its peak may be higher than its highest sample; the samples alone give {text}", fmt(gap), fmt(from))),
                        _ => Item::new(&sp.text, if Op::Le.holds(d, sp.lim) { V::Pass } else { V::Fail }, text),
                    }
                }
            }
            Q::Beam => match (&ls, &lm) {
                (Ok(a), Ok(b)) => {
                    let (min_d, max_d) = (if a.bw.0 > b.bw.1 { a.bw.0 - b.bw.1 } else if b.bw.0 > a.bw.1 { b.bw.0 - a.bw.1 } else { 0. }, (a.bw.1 - b.bw.0).max(b.bw.1 - a.bw.0));
                    let t = format!("simulated {} deg (between {} and {}), measured {} deg (between {} and {}); the difference lies between {} and {} deg", d2(a.bw.2), fmt(a.bw.0), fmt(a.bw.1), d2(b.bw.2), fmt(b.bw.0), fmt(b.bw.1), d2(min_d), d2(max_d));
                    if Op::Le.holds(max_d, sp.lim) {
                        Item::new(&sp.text, V::Pass, format!("{t}; the limit holds over the whole range"))
                    } else if !Op::Le.holds(min_d, sp.lim) {
                        Item::new(&sp.text, V::Fail, format!("{t}; the limit fails over the whole range"))
                    } else {
                        Item::nc(&sp.text, format!("{t}; the limit of {} deg lies inside it, because the 3 dB points are between samples. A finer step would tell", fmt(sp.lim)))
                    }
                }
                (Err(e), _) => Item::nc(&sp.text, format!("simulated: {e}")),
                (_, Err(e)) => Item::nc(&sp.text, format!("measured: {e}")),
            },
            Q::Side => match (&ls, &lm) {
                (Ok(a), Ok(b)) => match (a.sll, b.sll) {
                    (Some((sa, aa)), Some((sb, ab))) => {
                        let d = (sa - sb).abs();
                        let holes = [("simulated", s), ("measured", m)].into_iter().find_map(|(which, p)| pattern::lost_part(p, 0., 360.).map(|h| (which, h)));
                        if let Some((which, (gap, from, usual))) = holes.filter(|_| Op::Le.holds(d, sp.lim)) {
                            Item::nc(&sp.text, format!("nothing is measured for {} deg after {} deg in the {which} file, where it has a sample every {} deg: a side lobe there would not be seen; the samples alone give {} dB", fmt(gap), fmt(from), fmt(usual), d2(d)))
                        } else {
                            Item::new(&sp.text, if Op::Le.holds(d, sp.lim) { V::Pass } else { V::Fail }, format!("{} dB (simulated {} dB at {} deg, measured {} dB at {} deg, each below its own peak; margin {} dB)", d2(d), d2(sa), fmt(aa), d2(sb), fmt(ab), d2(sp.lim - d)))
                        }
                    }
                    _ => Item::nc(&sp.text, "the gain never rises again after the main lobe in one of the files: no side lobe is seen there (a floor of the measurement would hide one)".into()),
                },
                (Err(e), _) => Item::nc(&sp.text, format!("simulated: {e}")),
                (_, Err(e)) => Item::nc(&sp.text, format!("measured: {e}")),
            },
        };
        items.push(item);
    }
    if s.dropped || m.dropped {
        items.push(lost("samples"));
    }
    let head = format!("wave pattern compare: {} ({} samples) against {} ({} samples)", base(&cli.files[0]), s.ang.len(), base(&cli.files[1]), m.ang.len());
    let mut notes = vec!["each pattern is read only at its own samples and by a straight line in dB between its own neighbours; a file is never read outside its angles".to_string()];
    if s.dropped || m.dropped {
        notes.push("the last line of a file has no line end, so its last number may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, cli.json)
}
