//! `wave emissions SCAN.csv LIMITS.csv, detector quasi-peak, distance 3 m [, correct distance]` (row 30): a pre-compliance
//! emissions scan against a limit mask that the person brings. It never says "compliant": it is a pre-check.
//!
//! No limit of any standard is written in this program. A segment is flat, or a straight line in the logarithm of the frequency:
//! limit(f) = L1 + (L2 - L1) x ln(f / f1) / ln(f2 / f1). Only the frequencies of the scan are judged; a peak between two points
//! is not seen. A detector other than the limit's is Not checked, except that a peak reading that is under a quasi-peak limit
//! holds (a quasi-peak value is never above the peak value of the same signal; IEC CISPR 16-1-1, not opened here). Distance is
//! corrected only when asked: level + 20 log10(scan distance / limit distance), the far field 1/d rule, for dBuV/m only.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave emissions: a scan of emissions against a limit mask (a pre-check: it never says compliant)

usage:
  wave emissions SCAN.csv LIMITS.csv, detector quasi-peak, distance 3 m [, correct distance] [, bandwidth 120 kHz] [--json]

SCAN.csv has a heading and two columns, with the units in the heading:  frequency_mhz,level_dbuv/m   (Hz, kHz, MHz, GHz; dBuV or dBuV/m)
LIMITS.csv has one frequency segment on each line. You bring the limits: no standard is typed into the program.
  start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m
  30,230,40,40,quasi-peak,10          flat (the two levels are equal)
  230,1000,40,47,quasi-peak,10        a straight line in log frequency
The detector (peak, quasi-peak, average) and the distance of the scan are typed on the command line, never assumed.
For every segment: the worst margin and its frequency, PASS, FAIL with its margin, or Not checked with the reason.
 - A level of another detector than the limit's is Not checked, except a peak reading under a quasi-peak limit, which holds (a
   quasi-peak value is never above the peak). A peak above a quasi-peak limit is Not checked (the quasi-peak value may be lower).
 - A segment that the scan does not reach at both ends, with fewer than 3 points in it, or with a hole (a step of more than
   4 times the middle of the steps around it, in log frequency; this program's own rule), is Not checked.
 - A distance that differs from the limit's is Not checked unless you write: correct distance. Then the level is moved by
   20 log10(scan distance / limit distance), far field, dBuV/m only, and the answer says so.
 - dBuV and dBuV/m are never converted into each other. Only the frequencies of the scan are judged; a peak between points is not seen.

 - With the receiver's bandwidth typed (bandwidth 120 kHz) a segment whose steps are wider than it is Not checked: a narrow line fits
   between two points. Without it the widest step is said. Scan points that no segment covers are counted and said.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

struct Scan {
    f: Vec<f64>,
    l: Vec<f64>,
    unit: String,
    dropped: bool,
}

fn level_unit(u: &str) -> Result<String, String> {
    let u = u.to_lowercase().replace(['µ', 'μ'], "u");
    match u.as_str() {
        "dbuv" | "dbuv/m" => Ok(u),
        _ => Err(format!("the level unit \"{u}\" is not dBuV or dBuV/m (write it in the heading: level_dbuv/m)")),
    }
}

fn fhz(u: &str) -> Result<f64, String> {
    hz(u).ok_or_else(|| format!("the frequency unit \"{u}\" is not Hz, kHz, MHz or GHz (write it in the heading: frequency_mhz)"))
}

fn read_scan(name: &str, text: &str) -> Result<Scan, String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["frequency", "level"])?;
    let fi = tab::need(name, &t.head, "frequency", "frequency_mhz")?;
    let li = tab::need(name, &t.head, "level", "level_dbuv/m")?;
    if t.head.len() != 2 {
        return Err(format!("{name}: a scan has two columns, frequency and level"));
    }
    let fu = fhz(&tab::unit_of(&t.head[fi], "frequency")).map_err(|e| format!("{name}: {e}"))?;
    let unit = level_unit(&tab::unit_of(&t.head[li], "level")).map_err(|e| format!("{name}: {e}"))?;
    let mut p: Vec<(f64, f64)> = vec![];
    for (n, cs) in &t.rows {
        let f = tab::num(name, *n, "frequency", &cs[fi])? * fu;
        let l = tab::num(name, *n, "level", &cs[li])?;
        if !(f > 0.) {
            return Err(format!("{name}: line {n}: a frequency is above 0"));
        }
        if l.abs() > 1000. {
            return Err(format!("{name}: line {n}: a level of {l} is not a level in dBuV"));
        }
        p.push((f, l));
    }
    if p.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    if p.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(format!("{name}: a frequency stands twice; a scan has one level for each frequency"));
    }
    Ok(Scan { f: p.iter().map(|x| x.0).collect(), l: p.iter().map(|x| x.1).collect(), unit, dropped: t.dropped })
}

struct Seg {
    n: usize,
    f1: f64,
    f2: f64,
    l1: f64,
    l2: f64,
    det: Option<String>,
    dist: Option<f64>,
    unit: String,
}

fn detector(s: &str) -> Result<Option<String>, String> {
    let w = s.trim().to_lowercase().replace(['_', ' '], "-");
    Ok(Some(match w.as_str() {
        "" => return Ok(None),
        "peak" | "pk" => "peak".into(),
        "quasi-peak" | "quasipeak" | "qp" => "quasi-peak".into(),
        "average" | "avg" | "av" => "average".into(),
        _ => return Err(format!("the detector \"{s}\" is not peak, quasi-peak or average")),
    }))
}

fn read_limits(name: &str, text: &str) -> Result<(Vec<Seg>, bool), String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["start", "stop", "at_start", "at_stop", "detector", "distance"])?;
    let (a, b) = (tab::need(name, &t.head, "start", "start_mhz")?, tab::need(name, &t.head, "stop", "stop_mhz")?);
    let (c, d) = (tab::need(name, &t.head, "at_start", "at_start_dbuv/m")?, tab::need(name, &t.head, "at_stop", "at_stop_dbuv/m")?);
    let (de, di) = (tab::find(&t.head, "detector"), tab::find(&t.head, "distance"));
    let (fa, fb) = (fhz(&tab::unit_of(&t.head[a], "start")), fhz(&tab::unit_of(&t.head[b], "stop")));
    let (fa, fb) = (fa.map_err(|e| format!("{name}: {e}"))?, fb.map_err(|e| format!("{name}: {e}"))?);
    let (ua, ub) = (level_unit(&tab::unit_of(&t.head[c], "at_start")), level_unit(&tab::unit_of(&t.head[d], "at_stop")));
    let (ua, ub) = (ua.map_err(|e| format!("{name}: {e}"))?, ub.map_err(|e| format!("{name}: {e}"))?);
    if ua != ub {
        return Err(format!("{name}: the two limit columns have two units ({ua}, {ub})"));
    }
    if let Some(i) = di {
        if tab::unit_of(&t.head[i], "distance").to_lowercase() != "m" {
            return Err(format!("{name}: the distance column is in metres: distance_m"));
        }
    }
    let mut segs = vec![];
    for (n, cs) in &t.rows {
        let f1 = tab::num(name, *n, "start", &cs[a])? * fa;
        let f2 = tab::num(name, *n, "stop", &cs[b])? * fb;
        let l1 = tab::num(name, *n, "limit at the start", &cs[c])?;
        let l2 = tab::num(name, *n, "limit at the stop", &cs[d])?;
        if !(f1 > 0. && f2 > f1) {
            return Err(format!("{name}: line {n}: a segment rises from a frequency above 0 to a higher one"));
        }
        let det = match de {
            Some(i) => detector(&cs[i]).map_err(|e| format!("{name}: line {n}: {e}"))?,
            None => None,
        };
        let dist = match di {
            Some(i) if !cs[i].is_empty() => {
                let v = tab::num(name, *n, "distance", &cs[i])?;
                if !(v > 0.) {
                    return Err(format!("{name}: line {n}: a distance is above 0"));
                }
                Some(v)
            }
            _ => None,
        };
        segs.push(Seg { n: *n, f1, f2, l1, l2, det, dist, unit: ua.clone() });
    }
    if segs.is_empty() {
        return Err(format!("{name}: no limit segments"));
    }
    Ok((segs, t.dropped))
}

fn at(g: &Seg, f: f64) -> f64 {
    if g.l1 == g.l2 {
        g.l1
    } else {
        g.l1 + (g.l2 - g.l1) * (f / g.f1).ln() / (g.f2 / g.f1).ln()
    }
}

/// The middle of the (up to six) log steps around step `i`, not counting it.
fn local(steps: &[f64], i: usize) -> f64 {
    let lo = i.saturating_sub(3);
    let hi = (i + 4).min(steps.len());
    let mut v: Vec<f64> = (lo..hi).filter(|&k| k != i).map(|k| steps[k]).collect();
    if v.is_empty() {
        return f64::INFINITY;
    }
    tab::median(&mut v)
}

fn judge(sc: &Scan, sdet: &str, sdist: f64, correct: bool, g: &Seg, steps: &[f64], rbw: Option<f64>) -> Item {
    let what = format!("limit {} to {} (line {})", show_hz(g.f1), show_hz(g.f2), g.n);
    if sc.unit != g.unit {
        return Item::nc(&what, format!("the scan is in {} and the limit in {}; the two are never converted into each other", sc.unit, g.unit));
    }
    let Some(gdet) = g.det.as_deref() else { return Item::nc(&what, "the limit names no detector, so the scan cannot be compared with it".into()) };
    let peak_under_qp = sdet == "peak" && gdet == "quasi-peak";
    if sdet != gdet && !peak_under_qp {
        return Item::nc(&what, format!("the scan was taken with a {sdet} detector and the limit is for {gdet}; the two are not the same number"));
    }
    let Some(gdist) = g.dist else { return Item::nc(&what, "the limit names no distance".into()) };
    let mut corr = 0.;
    let mut said = String::new();
    if (sdist - gdist).abs() > 1e-9 * sdist.max(gdist) {
        if !correct {
            return Item::nc(&what, format!("the scan was taken at {} m and the limit is for {} m; write \"correct distance\" to move the level by 20 log10(scan distance / limit distance)", fmt(sdist), fmt(gdist)));
        }
        if sc.unit != "dbuv/m" {
            return Item::nc(&what, "a distance correction is for a field strength in dBuV/m only".into());
        }
        corr = 20. * (sdist / gdist).log10();
        said = format!("; the level was moved by {} dB for {} m to {} m (far field, 20 log10(d1/d2))", d2(corr), fmt(sdist), fmt(gdist));
    }
    let inb: Vec<usize> = (0..sc.f.len()).filter(|&i| sc.f[i] >= g.f1 * (1. - 1e-9) && sc.f[i] <= g.f2 * (1. + 1e-9)).collect();
    let mut worst: Option<(f64, usize, f64)> = None;
    for &i in &inb {
        let lim = at(g, sc.f[i]);
        let lev = sc.l[i] + corr;
        let m = lim - lev;
        if worst.map_or(true, |w| m < w.0) {
            worst = Some((m, i, lim));
        }
    }
    let mut gap: Option<String> = None;
    if sc.f[0] > g.f1 * (1. + 1e-9) || sc.f[sc.f.len() - 1] < g.f2 * (1. - 1e-9) {
        gap = Some(format!("the scan covers {} to {} only", show_hz(sc.f[0]), show_hz(sc.f[sc.f.len() - 1])));
    } else if inb.len() < 3 {
        gap = Some(format!("only {} scan point(s) lie in the band (at least 3 are needed; this program's own rule)", inb.len()));
    } else {
        for i in 0..sc.f.len() - 1 {
            if sc.f[i + 1] > g.f1 && sc.f[i] < g.f2 && steps[i] > 4. * local(steps, i) {
                gap = Some(format!("the scan has a hole between {} and {} (more than 4 times the steps around it in log frequency)", show_hz(sc.f[i]), show_hz(sc.f[i + 1])));
                break;
            }
        }
    }
    let widest = inb.windows(2).map(|w| sc.f[w[1]] - sc.f[w[0]]).fold(0., f64::max);
    if let (None, Some(b)) = (&gap, rbw) {
        if widest > b * (1. + 1e-6) {
            gap = Some(format!("the scan steps by up to {}, wider than the bandwidth of {}, so a narrow line can lie between two points", show_hz(widest), show_hz(b)));
        }
    }
    // A step over an edge of the band leaves the part inside it without a point, too.
    if let (None, Some(b)) = (&gap, rbw) {
        let bare = sc.f.windows(2).map(|w| (w[0].max(g.f1), w[1].min(g.f2))).find(|(a, z)| z - a > b * (1. + 1e-6));
        gap = bare.map(|(a, z)| format!("nothing is measured from {} to {} in the band, wider than the bandwidth of {}, so a narrow line can lie there", show_hz(a), show_hz(z), show_hz(b)));
    }
    let Some((m, i, lim)) = worst else { return Item::nc(&what, gap.unwrap_or_else(|| "no scan point lies in the band".into())) };
    let lev = sc.l[i] + corr;
    let u = if sc.unit == "dbuv" { "dBuV" } else { "dBuV/m" };
    let at_text = format!("worst margin {} dB at {} (level {} {u}, limit {} {u})", d2(m), show_hz(sc.f[i]), d2(lev), d2(lim));
    let holds = Op::Le.holds(lev, lim);
    if !holds {
        if peak_under_qp {
            return Item::nc(&what, format!("{at_text}: a peak reading above a quasi-peak limit says nothing sure, because the quasi-peak value is lower than the peak; take a quasi-peak reading there"));
        }
        return Item::new(&what, V::Fail, format!("{at_text}{said}{}", gap.map(|g| format!("; also: {g}")).unwrap_or_default()));
    }
    if let Some(gp) = gap {
        return Item::nc(&what, format!("{gp}; the points that were measured hold ({at_text})"));
    }
    let q = if peak_under_qp { "; a peak reading under a quasi-peak limit holds, because a quasi-peak value is never above the peak" } else { "" };
    Item::new(&what, V::Pass, format!("{at_text}, {} points, at most {} apart{q}{said}", inb.len(), show_hz(widest)))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("emissions", args, 2) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("emissions needs one line of settings: detector quasi-peak, distance 3 m; see: wave emissions --help");
    }
    let (mut det, mut dist, mut correct, mut rbw) = (None, None, false, None);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        if low == "correct distance" {
            correct = true;
        } else if low.starts_with("bandwidth") {
            match number_and_unit(c.get(9..).unwrap_or("")).and_then(|(v, u)| hz(&u).map(|f| v * f)) {
                Some(b) if b > 0. => rbw = Some(b),
                _ => return bad(&format!("\"{c}\": the bandwidth is written bandwidth 120 kHz")),
            }
        } else if low.starts_with("detector") {
            match detector(c.get(8..).unwrap_or("")) {
                Ok(Some(d)) => det = Some(d),
                Ok(None) => return bad("detector needs a word: peak, quasi-peak or average"),
                Err(e) => return bad(&e),
            }
        } else if low.starts_with("distance") {
            match number_and_unit(c.get(8..).unwrap_or("")) {
                Some((v, u)) if u.to_lowercase() == "m" && v > 0. => dist = Some(v),
                _ => return bad(&format!("\"{c}\": the distance of the scan is written distance 3 m")),
            }
        } else {
            return bad(&format!("\"{c}\" is not a setting of emissions: detector, distance, correct distance, bandwidth"));
        }
    }
    let (Some(det), Some(dist)) = (det, dist) else { return bad("emissions needs the detector and the distance of the scan, typed: they are never assumed (detector quasi-peak, distance 3 m)") };
    let (st, lt) = match (read_text(&cli.files[0]), read_text(&cli.files[1])) {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return bad(&e),
    };
    let sc = match read_scan(&cli.files[0], &st) {
        Ok(s) => s,
        Err(e) => return bad(&e),
    };
    let (segs, ldrop) = match read_limits(&cli.files[1], &lt) {
        Ok(s) => s,
        Err(e) => return bad(&e),
    };
    let steps: Vec<f64> = sc.f.windows(2).map(|w| (w[1] / w[0]).ln()).collect();
    let mut items = vec![];
    if sc.dropped {
        items.push(lost("scan points"));
    }
    if ldrop {
        items.push(lost("limit segments"));
    }
    for g in &segs {
        items.push(judge(&sc, &det, dist, correct, g, &steps, rbw));
    }
    let mut notes: Vec<String> = vec![
        "this is a pre-check, not a statement of compliance: a laboratory with its own set-up, antenna factors and uncertainty decides that".to_string(),
        "only the frequencies of the scan are judged; a peak between two points is not seen, and the measurement uncertainty is not in the margin".to_string(),
        "the limits are the ones in the file you brought; none is written in this program".to_string(),
    ];
    let bare: Vec<f64> = sc.f.iter().copied().filter(|f| !segs.iter().any(|g| *f >= g.f1 * (1. - 1e-9) && *f <= g.f2 * (1. + 1e-9))).collect();
    if let (Some(a), Some(b)) = (bare.first(), bare.last()) {
        notes.push(format!("{} scan point(s) between {} and {} lie in no limit segment and were not judged", bare.len(), show_hz(*a), show_hz(*b)));
    }
    notes.push(format!("scan: {} points, detector {det}, distance {} m, level in {}", sc.f.len(), fmt(dist), if sc.unit == "dbuv" { "dBuV" } else { "dBuV/m" }));
    finish("wave emissions: pre-compliance scan against a limit mask (a pre-check, never \"compliant\")", &notes, &items, cli.json)
}
