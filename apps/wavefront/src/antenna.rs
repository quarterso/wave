//! `wave antenna FILE.s1p, return loss >= 10 dB, band 2.4 .. 2.5 GHz` (row 25): return loss or VSWR of a measured
//! Touchstone file against a limit over a band.
//!
//! Return loss is -20 log10 |S11|, and the VSWR is (1 + |S11|) / (1 - |S11|) (any antenna text; see Pozar, Microwave
//! Engineering, ch 2). The file is read as it is and nothing is converted between reference impedances.
//!
//! Between two measured points nothing is measured. A band edge that lies between two points is covered only when BOTH of
//! those points hold the limit: the straight line between two S11 values in the complex plane never reaches farther from 0
//! than the farther of the two ends (the norm is convex), so the edge cannot do worse than they do. Under that reading only,
//! the edge is called held. A narrow dip or peak that the step cannot see is still not seen. When either neighbour fails, the
//! edge is Not checked, never PASS.

use super::cmd::*;
use super::touch::{self, Ts};
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave antenna: return loss or VSWR of a Touchstone file against a limit over a band

usage:
  wave antenna FILE.s1p, return loss >= 10 dB, band 2.4 .. 2.5 GHz [, reference 50 ohm] [--json]
  wave antenna FILE.s2p, vswr <= 2, band 2.4 .. 2.5 GHz
  wave antenna FILE.s1p LIMITS.txt          one such line for each limit (a mask), # starts a comment
  wave antenna gain FILE.csv, gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz   (see: wave antenna gain --help)

The file is Touchstone version 1, .s1p or .s2p (S11 is judged). Frequency in Hz, kHz, MHz or GHz; numbers as RI, MA or DB; the
reference resistance is the R of the option line. A limit needs its band: the whole file is never assumed.
Return loss is -20 log10 |S11| and takes >= (a larger return loss is better); VSWR is (1 + |S11|) / (1 - |S11|) and takes <=.
A band that the file does not cover to both ends is Not checked, and so is one with a step of more than a quarter of it (this
program's own rule: at least 5 points, evenly spread). A band edge between two measured points holds only when both
points hold; it is never measured, and a narrow dip or peak between points cannot be seen. A point where S11 is exactly 0 is
Not checked (analysers write 0 for what they did not measure). A last line without a line end is not used, and
the answer as a whole is then Not checked: the file may be cut.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

struct Spec {
    rl: bool,
    lim: f64,
    lim_text: String,
    lo: f64,
    hi: f64,
    reference: Option<f64>,
}

fn spec(line: &str) -> Result<Spec, String> {
    let (mut q, mut band, mut reference) = (None, None, None);
    for c in cells(line) {
        let low = c.to_lowercase();
        if low.starts_with("band") {
            let body = c[4..].trim();
            let (l, r) = body.split_once("..").ok_or_else(|| format!("\"{c}\": a band is written band 2.4 .. 2.5 GHz"))?;
            let (a, ua) = number_and_unit(l).ok_or_else(|| format!("\"{c}\": the start of the band is not a number"))?;
            let (b, ub) = number_and_unit(r).ok_or_else(|| format!("\"{c}\": the end of the band is not a number"))?;
            let ua = if ua.is_empty() { ub.clone() } else { ua };
            let (fa, fb) = (hz(&ua).ok_or_else(|| format!("\"{c}\": the band needs its unit: Hz, kHz, MHz or GHz"))?, hz(&ub).ok_or_else(|| format!("\"{c}\": the band needs its unit: Hz, kHz, MHz or GHz"))?);
            let (lo, hi) = (a * fa, b * fb);
            if !(lo >= 0. && hi > lo && hi.is_finite()) {
                return Err(format!("\"{c}\": the band must rise from 0 or more to a larger frequency"));
            }
            if band.replace((lo, hi)).is_some() {
                return Err("two bands in one line; write one line for each".into());
            }
        } else if low.starts_with("reference") {
            let (v, u) = number_and_unit(&c[9..]).ok_or_else(|| format!("\"{c}\": reference needs a number, such as reference 50 ohm"))?;
            if !matches!(u.to_lowercase().as_str(), "ohm" | "ohms") || v <= 0. {
                return Err(format!("\"{c}\": the reference is a resistance above 0 in ohm"));
            }
            reference = Some(v);
        } else {
            let l = limit(c)?;
            if q.is_some() {
                return Err("two limits in one line; write one line for each".into());
            }
            let u = l.unit.to_lowercase();
            match l.name.as_str() {
                "return loss" => {
                    if l.op != Op::Ge {
                        return Err(format!("\"{c}\": a return loss takes >= (10 dB is better than 6 dB); for VSWR write vswr <= 2"));
                    }
                    if u != "db" {
                        return Err(format!("\"{c}\": a return loss is in dB"));
                    }
                    if l.value < 0. {
                        return Err(format!("\"{c}\": a return loss limit is 0 dB or more; S11 of -10 dB is a return loss of 10 dB"));
                    }
                    q = Some((true, l.value, format!("{} dB", fmt(l.value))));
                }
                "vswr" => {
                    if l.op != Op::Le {
                        return Err(format!("\"{c}\": a VSWR takes <= (1.5 is better than 3)"));
                    }
                    if !(u.is_empty() || u == ":1") {
                        return Err(format!("\"{c}\": a VSWR is a plain number or n:1"));
                    }
                    if l.value < 1. {
                        return Err(format!("\"{c}\": a VSWR is never below 1"));
                    }
                    q = Some((false, l.value, fmt(l.value)));
                }
                other => return Err(format!("\"{other}\" is not a quantity of antenna: return loss, vswr")),
            }
        }
    }
    let (rl, lim, lim_text) = q.ok_or("the line has no limit: return loss >= 10 dB, or vswr <= 2")?;
    let (lo, hi) = band.ok_or("a limit needs its band, such as band 2.4 .. 2.5 GHz; the whole file is not assumed")?;
    Ok(Spec { rl, lim, lim_text, lo, hi, reference })
}

fn value(ts: &Ts, i: usize, rl: bool) -> Result<f64, String> {
    if rl {
        return Ok(ts.rl[i]);
    }
    let g = ts.mag[i];
    if g >= 1. {
        Ok(f64::INFINITY)
    } else if 1. - g < 1e-9 {
        Err(format!("|S11| is 1 to within 1e-9 at {}: 1 - |S11| has no digits left, and the VSWR cannot be told", show_hz(ts.freq[i])))
    } else {
        Ok((1. + g) / (1. - g))
    }
}

fn judge(ts: &Ts, s: &Spec) -> Item {
    let op = if s.rl { Op::Ge } else { Op::Le };
    let what = format!("{} {} {} over {} to {}", if s.rl { "return loss" } else { "vswr" }, op.sign(), s.lim_text, show_hz(s.lo), show_hz(s.hi));
    let nc = |t: String| Item::nc(&what, t);
    if let Some(r) = s.reference {
        if (r - ts.z0).abs() > 1e-9 * r {
            return nc(format!("the limit says {} ohm and the file is normalised to {} ohm; nothing is converted", fmt(r), fmt(ts.z0)));
        }
    }
    let eps = 1e-9 * s.hi.max(1.);
    let (f0, f1) = (ts.freq[0], ts.freq[ts.freq.len() - 1]);
    if f0 > s.lo + eps || f1 < s.hi - eps {
        return nc(format!("the file covers {} to {} and the band is {} to {}: what lies outside the file is not known{}", show_hz(f0), show_hz(f1), show_hz(s.lo), show_hz(s.hi), if ts.dropped { " (the last line was not used)" } else { "" }));
    }
    let inside: Vec<usize> = (0..ts.freq.len()).filter(|&i| ts.freq[i] >= s.lo - eps && ts.freq[i] <= s.hi + eps).collect();
    if inside.len() < 2 {
        return nc(format!("{} measured point(s) lie in the band: the step is too coarse to say anything about it", inside.len()));
    }
    if let Some(&z) = inside.iter().find(|&&i| ts.mag[i] == 0.) {
        return nc(format!("S11 is exactly 0 at {}: no reflection at all is no real measurement, and analysers write 0 for what they did not measure", show_hz(ts.freq[z])));
    }
    let mut worst: Option<(usize, f64)> = None;
    let mut failing = 0;
    for &i in &inside {
        let v = match value(ts, i, s.rl) {
            Ok(v) => v,
            Err(e) => return nc(e),
        };
        if !op.holds(v, s.lim) {
            failing += 1;
        }
        if worst.map_or(true, |(_, w)| if s.rl { v < w } else { v > w }) {
            worst = Some((i, v));
        }
    }
    let (wi, wv) = worst.expect("two points at least");
    let shown = |v: f64| {
        if v.is_infinite() {
            "infinite".to_string()
        } else if s.rl {
            format!("{} dB", d2(v))
        } else {
            d3(v)
        }
    };
    let lim_show = if s.rl { format!("{} dB", fmt(s.lim)) } else { fmt(s.lim) };
    if failing > 0 {
        return Item::new(&what, V::Fail, format!("worst {} at {}, {}the limit of {}; {} of {} points in the band fail", shown(wv), show_hz(ts.freq[wi]), if wv.is_infinite() { "beyond ".to_string() } else { format!("{} beyond ", d2(op.margin(wv, s.lim).abs())) }, lim_show, failing, inside.len()));
    }
    let mut edge_notes = vec![];
    for (edge, which) in [(s.lo, "start"), (s.hi, "end")] {
        if inside.iter().any(|&i| (ts.freq[i] - edge).abs() <= eps) {
            continue;
        }
        let j = (0..ts.freq.len() - 1).find(|&j| ts.freq[j] < edge && edge < ts.freq[j + 1]).expect("covered, so a pair stands round the edge");
        let (va, vb) = match (value(ts, j, s.rl), value(ts, j + 1, s.rl)) {
            (Ok(a), Ok(b)) => (a, b),
            (Err(e), _) | (_, Err(e)) => return nc(e),
        };
        if !(op.holds(va, s.lim) && op.holds(vb, s.lim)) {
            let bad = if op.holds(va, s.lim) { j + 1 } else { j };
            return nc(format!("the {which} of the band, {}, lies between the measured points {} and {}, and the point at {} is {} against the limit of {}; the edge itself is not measured", show_hz(edge), show_hz(ts.freq[j]), show_hz(ts.freq[j + 1]), show_hz(ts.freq[bad]), shown(if bad == j { va } else { vb }), lim_show));
        }
        edge_notes.push(format!("the {which} of the band lies between the measured points {} and {}; both hold, and the straight line between two S11 values cannot be worse than the worse of them", show_hz(ts.freq[j]), show_hz(ts.freq[j + 1])));
    }
    // What is measured at a few places is not known between them.
    let marks: Vec<f64> = std::iter::once(s.lo).chain(inside.iter().map(|&i| ts.freq[i])).chain(std::iter::once(s.hi)).collect();
    let (gap, from) = marks.windows(2).map(|w| (w[1] - w[0], w[0])).fold((0., s.lo), |a, b| if b.0 > a.0 { b } else { a });
    if gap > (s.hi - s.lo) / 4. + eps {
        return nc(format!("all {} measured points hold, but nothing is measured for {} after {}, more than a quarter of the band: a narrow peak of reflection there would not be seen. Measure with a finer step", inside.len(), show_hz(gap), show_hz(from)));
    }
    // A sweep that lost points: finer than a quarter of the band is not enough when all of the others are much closer.
    if let Some(h) = quarter_report::gaps::in_frequency(&ts.freq, s.lo, s.hi) {
        return nc(format!("all {} measured points hold, but nothing is measured from {} to {}, where the file has a point every {}: a narrow peak of reflection there would not be seen", inside.len(), show_hz(h.from), show_hz(h.to), show_hz(h.usual)));
    }
    let tail = if edge_notes.is_empty() { String::new() } else { format!("; {}", edge_notes.join("; ")) };
    Item::new(&what, V::Pass, format!("worst {} at {} (margin {}), all {} points in the band hold{}", shown(wv), show_hz(ts.freq[wi]), if s.rl { format!("{} dB", d2(op.margin(wv, s.lim))) } else { d3(op.margin(wv, s.lim)) }, inside.len(), tail))
}

pub fn run(args: &[String]) -> Outcome {
    if args.first().is_some_and(|a| a == "gain") {
        return super::antgain::run(&args[1..]);
    }
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("antenna", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("antenna needs a limit: return loss >= 10 dB, band 2.4 .. 2.5 GHz; see: wave antenna --help");
    }
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let ts = match touch::read(path, &text) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let mut specs = vec![];
    for (i, l) in cli.lines.iter().enumerate() {
        match spec(l) {
            Ok(s) => specs.push(s),
            Err(e) => return bad(&format!("limit {}: {e}", i + 1)),
        }
    }
    let mut items: Vec<Item> = specs.iter().map(|s| judge(&ts, s)).collect();
    if ts.dropped {
        items.push(lost("points"));
    }
    let head = format!("wave antenna: {} ({} port, {} points from {} to {}, S11 as {}, reference {} ohm)", base(path), ts.ports, ts.freq.len(), show_hz(ts.freq[0]), show_hz(ts.freq[ts.freq.len() - 1]), ts.format, fmt(ts.z0));
    let mut notes = ts.notes.clone();
    notes.push("return loss is -20 log10 |S11| and the VSWR is (1 + |S11|) / (1 - |S11|), both against the reference resistance of the file".into());
    finish(&head, &notes, &items, cli.json)
}
