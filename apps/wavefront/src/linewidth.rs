//! `wave linewidth SPECTRUM.csv, background none, fwhm <= 0.5 nm, resolving power >= 10000` (row 139): the full width at half
//! maximum of a line in a measured spectrum, and the resolving power, against a spec.
//!
//! The line is the highest sample after the background. Half maximum is half of that height. Each crossing lies between the last sample
//! at or above it and the first below it, and is placed by a straight line between the two; the width is also given with its bracket:
//! the samples just inside (narrowest) and just outside (widest). A limit inside the bracket is Not checked. Resolving power = centre /
//! FWHM, the centre being the middle of the two crossings, with the bracket of the width carried over.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave linewidth: the full width at half maximum of a line in a measured spectrum, and the resolving power

usage:
  wave linewidth SPECTRUM.csv, background none, fwhm <= 0.5 nm, resolving power >= 10000 [--json]
  wave linewidth SPECTRUM.csv, background 0.02, fwhm <= 0.5 nm
  wave linewidth SPECTRUM.csv, background minimum, resolving power >= 5000

SPECTRUM.csv has a heading and two columns, the wavelength with its unit and the signal:  wavelength_nm,intensity  (nm, um or pm).
The background is always stated, never assumed: none (the raw line), a number (taken off every sample, in the unit of the signal), or
minimum (the lowest sample of the file is taken off, which is only right when the file reaches the floor beside the line).
The line is the highest sample after the background; half maximum is half of its height. The two crossings are found between samples
by a straight line; the width is given with a bracket (the samples just inside, and the samples just outside). PASS when the whole
bracket holds, FAIL when none of it does, Not checked when the limit lies inside it. Resolving power = centre / FWHM.
One sample that reads too high makes the line look narrow. So a limit that holds has to hold too for the width at half of the higher sample beside
the highest one, or it is Not checked.
Not checked: fewer than 5 samples at or above half maximum (this program's own rule), a line that the edge of the file cuts (the signal
does not fall below half maximum on a side), a second line that reaches half maximum, a height that is not above 0 after the background.
A last line with no line end is not used, and the file is Not checked.

exit codes: 0 held, 2 a file or a line that cannot be read, 3 a limit failed, 5 not checked
";

fn read(name: &str, text: &str) -> Result<(Vec<f64>, Vec<f64>, bool), String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["wavelength", "intensity", "signal", "counts"])?;
    let wi = tab::need(name, &t.head, "wavelength", "wavelength_nm")?;
    let ii = tab::find(&t.head, "intensity").or(tab::find(&t.head, "signal")).or(tab::find(&t.head, "counts")).ok_or_else(|| format!("{name}: the heading has no intensity column"))?;
    if t.head.len() != 2 {
        return Err(format!("{name}: a spectrum has two columns, the wavelength and the intensity"));
    }
    let f = match tab::unit_of(&t.head[wi], "wavelength").as_str() {
        "nm" => 1.,
        "um" | "µm" | "μm" => 1000.,
        "pm" => 0.001,
        u => return Err(format!("{name}: the wavelength unit \"{u}\" is not nm, um or pm (write it in the heading: wavelength_nm)")),
    };
    let mut p: Vec<(f64, f64)> = vec![];
    for (n, cs) in &t.rows {
        let w = tab::num(name, *n, "wavelength", &cs[wi])? * f;
        let v = tab::num(name, *n, "intensity", &cs[ii])?;
        if !(w > 0.) {
            return Err(format!("{name}: line {n}: a wavelength is above 0"));
        }
        p.push((w, v));
    }
    if p.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    if p.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(format!("{name}: a wavelength stands twice"));
    }
    Ok((p.iter().map(|x| x.0).collect(), p.iter().map(|x| x.1).collect(), t.dropped))
}

enum Bg {
    None,
    Level(f64),
    Minimum,
}

struct Lim {
    text: String,
    rp: bool,
    op: Op,
    val: f64,
}

/// A crossing at `h` between the sample `i` (at or above) and `j` (below): its place by a straight line.
fn cross(x: &[f64], y: &[f64], i: usize, j: usize, h: f64) -> f64 {
    x[i] + (x[j] - x[i]) * (y[i] - h) / (y[i] - y[j])
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "-h" || a == "--help") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("linewidth", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("linewidth needs one line: background none, fwhm <= 0.5 nm; see: wave linewidth --help");
    }
    let mut bg: Option<Bg> = None;
    let mut lims: Vec<Lim> = vec![];
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        if low.starts_with("background") {
            let rest = low[10..].trim().to_string();
            let b = match rest.as_str() {
                "none" => Bg::None,
                "minimum" | "min" => Bg::Minimum,
                other => match number_and_unit(other) {
                    Some((v, u)) if u.is_empty() => Bg::Level(v),
                    _ => return bad(&format!("\"{c}\": the background is none, minimum, or a number: background 0.02")),
                },
            };
            if bg.replace(b).is_some() {
                return bad("the background is given twice");
            }
        } else if c.contains(">=") || c.contains("<=") {
            let l = match limit(c) {
                Ok(l) => l,
                Err(e) => return bad(&e),
            };
            match l.name.as_str() {
                "fwhm" | "full width at half maximum" | "linewidth" => {
                    let f = match l.unit.to_lowercase().as_str() {
                        "nm" => 1.,
                        "um" | "µm" | "μm" => 1000.,
                        "pm" => 0.001,
                        _ => return bad(&format!("\"{c}\": a fwhm is in nm, um or pm")),
                    };
                    if !(l.value > 0.) {
                        return bad(&format!("\"{c}\": a fwhm limit is above 0"));
                    }
                    lims.push(Lim { text: format!("fwhm {} {} nm", l.op.sign(), fmt(l.value * f)), rp: false, op: l.op, val: l.value * f });
                }
                "resolving power" | "resolution" => {
                    if !l.unit.is_empty() || !(l.value > 0.) {
                        return bad(&format!("\"{c}\": a resolving power is a plain number above 0: resolving power >= 10000"));
                    }
                    lims.push(Lim { text: format!("resolving power {} {}", l.op.sign(), fmt(l.value)), rp: true, op: l.op, val: l.value });
                }
                other => return bad(&format!("\"{other}\" is not a quantity of linewidth: fwhm, resolving power")),
            }
        } else {
            return bad(&format!("\"{c}\" is not an input of linewidth: background, fwhm <= .., resolving power >= .."));
        }
    }
    let Some(bg) = bg else { return bad("linewidth needs the background, stated: background none, background minimum, or background 0.02 (it is never assumed)") };
    let text = match read_text(&cli.files[0]) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let (x, raw, dropped) = match read(&cli.files[0], &text) {
        Ok(r) => r,
        Err(e) => return bad(&e),
    };
    let mut items = vec![];
    if dropped {
        items.push(lost("spectrum rows"));
    }
    let (off, bgtext) = match bg {
        Bg::None => (0., "none: the raw line".to_string()),
        Bg::Level(v) => (v, format!("{} taken off every sample", fmt(v))),
        Bg::Minimum => {
            let m = raw.iter().copied().fold(f64::INFINITY, f64::min);
            (m, format!("the lowest sample, {}, taken off every sample", fmt(m)))
        }
    };
    let y: Vec<f64> = raw.iter().map(|v| v - off).collect();
    let n = x.len();
    let pk = (0..n).fold(0, |b, i| if y[i] > y[b] { i } else { b });
    let height = y[pk];
    let notes = vec![format!("background {bgtext}; {n} samples; half maximum is half of the height of the highest sample after the background")];
    let what = "line";
    if !(height > 0.) {
        items.push(Item::nc(what, format!("the highest sample is {} after the background: there is no line above it", fmt(height))));
        return finish("wave linewidth: line width of a spectrum", &notes, &items, cli.json);
    }
    let h = height / 2.;
    // Walk out from the peak on each side to the first sample below half maximum.
    let mut right = pk;
    while right + 1 < n && y[right + 1] >= h {
        right += 1;
    }
    let mut left = pk;
    while left > 0 && y[left - 1] >= h {
        left -= 1;
    }
    if right + 1 >= n || left == 0 {
        items.push(Item::nc(what, format!("the line is cut by the edge of the file: the signal does not fall below half maximum ({}) on the {} side", fmt(h), if left == 0 { "short-wavelength" } else { "long-wavelength" })));
        return finish("wave linewidth: line width of a spectrum", &notes, &items, cli.json);
    }
    if (0..n).any(|i| (i > right + 1 || i + 1 < left) && y[i] >= h) {
        items.push(Item::nc(what, format!("another line reaches half maximum ({}) away from the main line at {} nm: the file holds two lines or a blended one", fmt(h), fmt(x[pk]))));
        return finish("wave linewidth: line width of a spectrum", &notes, &items, cli.json);
    }
    // A higher line, or the end of this one, may stand where nothing was measured.
    if let Some(h) = quarter_report::gaps::in_sweep(&x, f64::NEG_INFINITY, f64::INFINITY) {
        items.push(Item::nc(what, format!("nothing is measured from {} to {} nm, where the file has a sample every {} nm: a higher line there would not be seen", fmt(h.from), fmt(h.to), fmt(h.usual))));
        return finish("wave linewidth: line width of a spectrum", &notes, &items, cli.json);
    }
    let inside = right - left + 1;
    let (xl, xr) = (cross(&x, &y, left, left - 1, h), cross(&x, &y, right, right + 1, h));
    let (fw, narrow, wide) = (xr - xl, x[right] - x[left], x[right + 1] - x[left - 1]);
    let centre = (xl + xr) / 2.;
    items.push(Item::tagged("INFO", "line", V::Pass, format!("height {} at {} nm, half maximum {}, {} samples at or above it", fmt(height), fmt(x[pk]), fmt(h), inside)));
    items.push(Item::tagged("INFO", "fwhm", V::Pass, format!("{} nm (between {} and {} nm); centre {} nm; resolving power {} (between {} and {})", fmt(fw), fmt(narrow), fmt(wide), fmt(centre), fmt(centre / fw), fmt(centre / wide), fmt(centre / narrow))));
    if inside < 5 {
        items.push(Item::nc("fwhm", format!("only {inside} samples at or above half maximum (at least 5 are needed; this program's own rule): the width is not given from so few")));
        return finish("wave linewidth: line width of a spectrum", &notes, &items, cli.json);
    }
    if lims.is_empty() {
        items.push(Item::nc("limit", "no limit was typed: fwhm <= 0.5 nm or resolving power >= 10000".into()));
    }
    // The highest sample may be a hot one, and all of the height rests on it. The width at half of the higher sample beside it, to the samples just outside.
    let second = y[pk - 1].max(y[pk + 1]) / 2.;
    let outside = (0..pk).rev().find(|i| y[*i] < second).zip((pk + 1..n).find(|i| y[*i] < second)).map_or(f64::INFINITY, |(a, b)| x[b] - x[a]);
    for l in &lims {
        // Bracket of the quantity.
        let (lo, hi, mid) = if l.rp { (centre / wide, centre / narrow, centre / fw) } else { (narrow, wide, fw) };
        let unit = if l.rp { "" } else { " nm" };
        let t = format!("{}{unit} (between {} and {}{unit})", fmt(mid), fmt(lo), fmt(hi));
        let (a, b) = (l.op.holds(lo, l.val), l.op.holds(hi, l.val));
        if a && b && !l.op.holds(if l.rp { centre / outside } else { outside }, l.val) {
            let wide = if outside.is_finite() { format!("up to {} nm wide", fmt(outside)) } else { "wider than the file".to_string() };
            items.push(Item::nc(&l.text, format!("{t}; this rests on the highest sample alone, which may be a hot one: at half of the sample beside it the line is {wide}, and the limit does not hold")));
        } else if a && b {
            items.push(Item::new(&l.text, V::Pass, format!("{t}; the whole bracket holds (margin at least {}{unit})", fmt(l.op.margin(if l.op == Op::Le { hi } else { lo }, l.val)))));
        } else if !a && !b {
            items.push(Item::new(&l.text, V::Fail, format!("{t}; none of the bracket holds (margin {}{unit} at best)", fmt(l.op.margin(if l.op == Op::Le { lo } else { hi }, l.val)))));
        } else {
            items.push(Item::nc(&l.text, format!("{t}; the limit lies inside the bracket, which a finer step would narrow")));
        }
    }
    finish("wave linewidth: line width of a spectrum", &notes, &items, cli.json)
}
