//! `wave antenna gain FILE.csv, gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz` (row 27): the gain, the
//! efficiency and the axial ratio of an antenna over frequency, from a measured or simulated table, against limits that the person types.
//!
//! The file: a heading, one frequency column (frequency_hz, _khz, _mhz or _ghz), and any of gain_dbi, efficiency_pct (or
//! efficiency_fraction) and axial_ratio_db, one row per frequency, rising. Every cell is a number: a blank, a word, NaN or a decimal
//! comma refuses the file with its line. Efficiency is 0 to 100 % and the axial ratio is 0 dB or more; a value outside that is refused.
//! Between two points nothing is measured. A band edge between two points holds only when BOTH points hold (a straight line between two
//! values is never worse than the worse end); a narrow dip between points is not seen, and a step of more than a quarter of the band is
//! Not checked. Nothing is converted between gain, efficiency and axial ratio, and no limit is assumed.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave antenna gain: gain, efficiency and axial ratio over frequency, against limits that you type

usage:
  wave antenna gain FILE.csv, gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz [--json]
  wave antenna gain FILE.csv LIMITS.txt          one such line for each band, # starts a comment

FILE.csv has a heading with one frequency column (frequency_hz, frequency_khz, frequency_mhz or frequency_ghz) and any of
  gain_dbi, efficiency_pct (or efficiency_fraction), axial_ratio_db
one row for each frequency, rising. Efficiency is from 0 to 100 %; an axial ratio is 0 dB or more.
A limit line names its band: the whole file is never assumed. gain takes >= or <=, efficiency takes >=, axial ratio takes <=.
Every sample in the band is judged. A band edge between two samples holds only when both samples hold. A band that the file does not
reach at both ends, a step of more than a quarter of the band, or fewer than 5 samples in the band is Not checked (this program's own
rule). A limit on a column that the file does not have is Not checked. Nothing is worked out from another column.
A last line with no line end is not used, and the answer is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

struct Data {
    f: Vec<f64>,
    gain: Option<Vec<f64>>,
    eff: Option<Vec<f64>>,
    ar: Option<Vec<f64>>,
    dropped: bool,
}

fn read(name: &str, text: &str) -> Result<Data, String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["frequency_", "gain_dbi", "efficiency_pct", "efficiency_fraction", "axial_ratio_db"])?;
    let fi: Vec<usize> = (0..t.head.len()).filter(|&i| t.head[i].starts_with("frequency_")).collect();
    if fi.len() != 1 {
        return Err(format!("{name}: the heading needs exactly one frequency column: frequency_hz, frequency_khz, frequency_mhz or frequency_ghz"));
    }
    let fi = fi[0];
    let scale = hz(&t.head[fi]["frequency_".len()..]).ok_or_else(|| format!("{name}: the frequency column \"{}\" must end in _hz, _khz, _mhz or _ghz", t.head[fi]))?;
    let pos = |h: &str| t.head.iter().position(|c| c == h);
    let (gi, pi, qi, ai) = (pos("gain_dbi"), pos("efficiency_pct"), pos("efficiency_fraction"), pos("axial_ratio_db"));
    if pi.is_some() && qi.is_some() {
        return Err(format!("{name}: efficiency stands twice, in % and as a fraction"));
    }
    if gi.is_none() && pi.is_none() && qi.is_none() && ai.is_none() {
        return Err(format!("{name}: the heading has no gain_dbi, efficiency_pct or axial_ratio_db column"));
    }
    if t.rows.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    let (mut f, mut g, mut e, mut a): (Vec<f64>, Vec<f64>, Vec<f64>, Vec<f64>) = (vec![], vec![], vec![], vec![]);
    for (n, cs) in &t.rows {
        let fv = tab::num(name, *n, "frequency", &cs[fi])? * scale;
        if !(fv >= 0.) {
            return Err(format!("{name}: line {n}: a frequency is 0 or more"));
        }
        if let Some(&last) = f.last() {
            if fv <= last {
                return Err(format!("{name}: line {n}: the frequency {} does not rise above the one before it (a frequency stands twice, or the rows are not in order)", show_hz(fv)));
            }
        }
        f.push(fv);
        if let Some(i) = gi {
            g.push(tab::num(name, *n, "gain", &cs[i])?);
        }
        if let Some(i) = pi {
            let v = tab::num(name, *n, "efficiency", &cs[i])?;
            if !(0. ..=100.).contains(&v) {
                return Err(format!("{name}: line {n}: an efficiency of {} % is not between 0 and 100", fmt(v)));
            }
            e.push(v);
        }
        if let Some(i) = qi {
            let v = tab::num(name, *n, "efficiency", &cs[i])?;
            if !(0. ..=1.).contains(&v) {
                return Err(format!("{name}: line {n}: an efficiency fraction of {} is not between 0 and 1", fmt(v)));
            }
            e.push(v * 100.);
        }
        if let Some(i) = ai {
            let v = tab::num(name, *n, "axial ratio", &cs[i])?;
            if v < 0. {
                return Err(format!("{name}: line {n}: an axial ratio of {} dB is below 0 dB: it is 0 dB (circular) or more", fmt(v)));
            }
            a.push(v);
        }
    }
    Ok(Data { f, gain: gi.map(|_| g), eff: (pi.is_some() || qi.is_some()).then_some(e), ar: ai.map(|_| a), dropped: t.dropped })
}

struct Spec {
    quantity: &'static str,
    op: Op,
    lim: f64,
    unit: &'static str,
}

fn spec(line: &str) -> Result<(Vec<Spec>, (f64, f64)), String> {
    let (mut specs, mut band): (Vec<Spec>, Option<(f64, f64)>) = (vec![], None);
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
            continue;
        }
        let l = limit(c)?;
        let u = l.unit.to_lowercase();
        let s = match l.name.as_str() {
            "gain" => {
                if u != "dbi" {
                    return Err(format!("\"{c}\": a gain limit is in dBi (the file's column is gain_dbi); dB is not converted"));
                }
                Spec { quantity: "gain", op: l.op, lim: l.value, unit: "dBi" }
            }
            "efficiency" => {
                if l.op != Op::Ge {
                    return Err(format!("\"{c}\": an efficiency takes >= (a higher one is better)"));
                }
                let v = match u.as_str() {
                    "%" => l.value,
                    "fraction" => l.value * 100.,
                    _ => return Err(format!("\"{c}\": the efficiency needs its unit, % or fraction")),
                };
                if !(0. ..=100.).contains(&v) {
                    return Err(format!("\"{c}\": an efficiency limit is from 0 to 100 %"));
                }
                Spec { quantity: "efficiency", op: l.op, lim: v, unit: "%" }
            }
            "axial ratio" => {
                if l.op != Op::Le {
                    return Err(format!("\"{c}\": an axial ratio takes <= (1 dB is better than 3 dB)"));
                }
                if u != "db" {
                    return Err(format!("\"{c}\": an axial ratio is in dB"));
                }
                if l.value < 0. {
                    return Err(format!("\"{c}\": an axial ratio limit is 0 dB or more"));
                }
                Spec { quantity: "axial ratio", op: l.op, lim: l.value, unit: "dB" }
            }
            other => return Err(format!("\"{other}\" is not a quantity of antenna gain: gain, efficiency, axial ratio")),
        };
        if specs.iter().any(|x| x.quantity == s.quantity) {
            return Err(format!("{} is given twice in one line; write one line for each band", s.quantity));
        }
        specs.push(s);
    }
    let band = band.ok_or("a limit needs its band, such as band 2.4 .. 2.5 GHz; the whole file is not assumed")?;
    if specs.is_empty() {
        return Err("the line has no limit: gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB".into());
    }
    Ok((specs, band))
}

fn judge(f: &[f64], v: Option<&Vec<f64>>, s: &Spec, lo: f64, hi: f64) -> Item {
    let what = format!("{} {} {} {} over {} to {}", s.quantity, s.op.sign(), fmt(s.lim), s.unit, show_hz(lo), show_hz(hi));
    let nc = |t: String| Item::nc(&what, t);
    let Some(v) = v else { return nc(format!("the file has no {} column", s.quantity)) };
    let eps = 1e-9 * hi.max(1.);
    if f[0] > lo + eps || f[f.len() - 1] < hi - eps {
        return nc(format!("the file covers {} to {} and the band is {} to {}: what lies outside the file is not known", show_hz(f[0]), show_hz(f[f.len() - 1]), show_hz(lo), show_hz(hi)));
    }
    let inside: Vec<usize> = (0..f.len()).filter(|&i| f[i] >= lo - eps && f[i] <= hi + eps).collect();
    let mut worst: Option<usize> = None;
    let mut failing = 0;
    for &i in &inside {
        if !s.op.holds(v[i], s.lim) {
            failing += 1;
        }
        if worst.map_or(true, |w| s.op.margin(v[i], s.lim) < s.op.margin(v[w], s.lim)) {
            worst = Some(i);
        }
    }
    let show = |x: f64| format!("{} {}", d2(x), s.unit);
    let marg = |x: f64| if s.unit == "%" { format!("{} % points", d2(s.op.margin(x, s.lim))) } else { format!("{} dB", d2(s.op.margin(x, s.lim))) };
    if let Some(w) = worst {
        if failing > 0 {
            return Item::new(&what, V::Fail, format!("worst {} at {} (margin {}); {} of {} samples in the band fail", show(v[w]), show_hz(f[w]), marg(v[w]), failing, inside.len()));
        }
    }
    if inside.len() < 5 {
        return nc(format!("{} samples in the band: at least 5 are needed (this program's own rule)", inside.len()));
    }
    let mut edge_notes = vec![];
    for (edge, which) in [(lo, "start"), (hi, "end")] {
        if inside.iter().any(|&i| (f[i] - edge).abs() <= eps) {
            continue;
        }
        let Some(j) = (0..f.len() - 1).find(|&j| f[j] < edge && edge < f[j + 1]) else { return nc(format!("the {which} of the band, {}, lies between no two samples of the file", show_hz(edge))) };
        if !(s.op.holds(v[j], s.lim) && s.op.holds(v[j + 1], s.lim)) {
            let bad = if s.op.holds(v[j], s.lim) { j + 1 } else { j };
            return nc(format!("the {which} of the band, {}, lies between the samples {} and {}, and the sample at {} is {} against the limit of {}; the edge itself is not measured", show_hz(edge), show_hz(f[j]), show_hz(f[j + 1]), show_hz(f[bad]), show(v[bad]), show(s.lim)));
        }
        edge_notes.push(format!("the {which} of the band lies between the samples {} and {}; both hold, and a straight line between two values is never worse than the worse one", show_hz(f[j]), show_hz(f[j + 1])));
    }
    let marks: Vec<f64> = std::iter::once(lo).chain(inside.iter().map(|&i| f[i])).chain(std::iter::once(hi)).collect();
    let (gap, from) = marks.windows(2).map(|w| (w[1] - w[0], w[0])).fold((0., lo), |a, b| if b.0 > a.0 { b } else { a });
    if gap > (hi - lo) / 4. + eps {
        return nc(format!("all {} samples hold, but nothing is measured for {} after {}, more than a quarter of the band: a narrow dip there would not be seen", inside.len(), show_hz(gap), show_hz(from)));
    }
    if let Some(h) = quarter_report::gaps::in_frequency(f, lo, hi) {
        return nc(format!("all {} samples hold, but nothing is measured from {} to {}, where the file has a sample every {}: a narrow dip there would not be seen", inside.len(), show_hz(h.from), show_hz(h.to), show_hz(h.usual)));
    }
    let w = worst.expect("five samples at least");
    let tail = if edge_notes.is_empty() { String::new() } else { format!("; {}", edge_notes.join("; ")) };
    Item::new(&what, V::Pass, format!("worst {} at {} (margin {}), all {} samples in the band hold{}", show(v[w]), show_hz(f[w]), marg(v[w]), inside.len(), tail))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("antenna gain", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("antenna gain needs a limit and a band: gain >= 5 dBi, band 2.4 .. 2.5 GHz; see: wave antenna gain --help");
    }
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let d = match read(path, &text) {
        Ok(d) => d,
        Err(e) => return bad(&e),
    };
    let mut items = vec![];
    for (i, line) in cli.lines.iter().enumerate() {
        let (specs, (lo, hi)) = match spec(line) {
            Ok(x) => x,
            Err(e) => return bad(&format!("limit line {}: {e}", i + 1)),
        };
        for s in &specs {
            let col = match s.quantity {
                "gain" => d.gain.as_ref(),
                "efficiency" => d.eff.as_ref(),
                _ => d.ar.as_ref(),
            };
            items.push(judge(&d.f, col, s, lo, hi));
        }
    }
    if d.dropped {
        items.push(lost("samples"));
    }
    let head = format!("wave antenna gain: {} ({} samples from {} to {}; columns: {})", base(path), d.f.len(), show_hz(d.f[0]), show_hz(d.f[d.f.len() - 1]), [d.gain.as_ref().map(|_| "gain"), d.eff.as_ref().map(|_| "efficiency"), d.ar.as_ref().map(|_| "axial ratio")].iter().flatten().cloned().collect::<Vec<_>>().join(", "));
    let mut notes = vec!["between two samples nothing is measured: a band edge there holds only when both samples hold, and a narrow dip is not seen".to_string()];
    if d.dropped {
        notes.push("the last line has no line end, so its last number may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, cli.json)
}
