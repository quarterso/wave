//! `wave calibrate LINES.csv, order 2, max residual <= 0.05 nm, use pixels 0 .. 2047` (row 140): a wavelength calibration of a
//! spectrometer from lines of known wavelength: a polynomial fit of wavelength against pixel, its residuals, a line that does not belong,
//! and a warning where the fit is extrapolated.
//!
//! The file: a heading with `pixel` (where the line was found, in pixels, 0 or more) and one of `wavelength_nm`, `wavelength_um` (the
//! known wavelength of the line), one row for each line. A pixel or a wavelength written twice is refused. The ORDER is typed (1 to 5).
//! The fit is least squares of wavelength on the pixel, solved by the normal equations on the pixel scaled to -1 .. 1 (Gauss, partial
//! pivoting). Residual = known wavelength - fitted. `rms residual` is sqrt(sum r^2 / (n - order - 1)), the scatter that the fit leaves; with
//! n = order + 1 the curve passes through every line, the residuals are 0 by construction and say nothing: the limits are Not checked.
//! A LINE THAT DOES NOT BELONG is looked for by leaving each line out in turn, fitting the others and predicting it (this program's own
//! rule): with e the prediction error, s the scatter of the fit without it and h its leverage, the line is flagged when |e| / (s sqrt(1 + h))
//! is over 10 (or, when the others fit exactly, when e is not zero). It needs n - 1 - (order + 1) >= 2 degrees of freedom. It finds one bad
//! line, not two that hide each other; the residual limit decides the rest.
//! EXTRAPOLATION: a pixel outside the first and the last line is not covered by any line; the residuals say nothing there. With a typed
//! `use pixels A .. B` outside that span the answer is Not checked, and says how far.

use super::cmd::*;
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave calibrate: wavelength calibration of a spectrometer from lines of known wavelength

usage:
  wave calibrate LINES.csv, order 2, max residual <= 0.05 nm, rms residual <= 0.03 nm, use pixels 0 .. 2047 [--json]

LINES.csv has a heading and one row for each known line (made-up example):
  pixel,wavelength_nm
  120.4,404.656
  455.1,435.833
pixel is where the line was found (0 or more), wavelength_nm (or wavelength_um) its known wavelength. A pixel or a wavelength that stands twice
is refused. order 1 to 5 is typed: it is never assumed. The fit is least squares of wavelength on pixel; the answer gives the polynomial in pixels,
each residual (known minus fitted) and:
max residual   the largest |residual| of the lines, in nm (um and pm also read)    takes <=
rms residual   sqrt(sum of squares / (n - order - 1)), the scatter that the fit leaves, in nm    takes <=
A line that does not belong: each line is left out in turn and predicted by the fit of the others; a line far off (this program's own rule: more than
10 times the expected error) is named and the answer is FAIL. It needs at least order + 4 lines, finds one bad line and not two that hide each other.
With n = order + 1 lines the curve passes through every line and the residuals are 0 by construction: the limits are Not checked.
use pixels A .. B   the pixels that you will use. Outside the first and the last line the fit is extrapolated and no residual covers it: Not checked,
                    with how far. Without it the answer only says that pixels outside the lines are extrapolated.
A fit that turns back (a wavelength that is not one-to-one with the pixel) over the lines or the pixels in use is a FAIL.
A last line with no line end is not used, and the answer is Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

struct Lines {
    p: Vec<f64>,
    w: Vec<f64>,
    dropped: bool,
}

fn read(name: &str, text: &str) -> Result<Lines, String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["pixel", "wavelength_nm", "wavelength_um"])?;
    let pos = |h: &str| t.head.iter().position(|c| c == h);
    let pi = pos("pixel").ok_or_else(|| format!("{name}: the heading has no pixel column"))?;
    let (wn, wu) = (pos("wavelength_nm"), pos("wavelength_um"));
    let (wi, scale) = match (wn, wu) {
        (Some(i), None) => (i, 1.),
        (None, Some(i)) => (i, 1000.),
        _ => return Err(format!("{name}: the heading needs one of wavelength_nm and wavelength_um")),
    };
    if t.head.len() != 2 {
        return Err(format!("{name}: the heading has pixel and one wavelength column only"));
    }
    let mut ls = Lines { p: vec![], w: vec![], dropped: t.dropped };
    for (n, cs) in &t.rows {
        let p = tab::num(name, *n, "pixel", &cs[pi])?;
        let w = tab::num(name, *n, "wavelength", &cs[wi])? * scale;
        if p < 0. {
            return Err(format!("{name}: line {n}: a pixel is 0 or more"));
        }
        if !(w > 0.) {
            return Err(format!("{name}: line {n}: a wavelength is above 0"));
        }
        if ls.p.iter().any(|&q| (q - p).abs() <= 1e-9 * (1. + p)) {
            return Err(format!("{name}: line {n}: two lines at the pixel {}", fmt(p)));
        }
        if ls.w.iter().any(|&q| (q - w).abs() <= 1e-9 * w) {
            return Err(format!("{name}: line {n}: the wavelength {} nm is given twice (the same line twice)", fmt(w)));
        }
        ls.p.push(p);
        ls.w.push(w);
    }
    Ok(ls)
}

/// Gauss with partial pivoting. None for a singular system.
fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let piv = (c..n).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        if a[piv][c].abs() < 1e-13 {
            return None;
        }
        a.swap(c, piv);
        b.swap(c, piv);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                let v = a[c][k];
                a[r][k] -= f * v;
            }
            let v = b[c];
            b[r] -= f * v;
        }
    }
    let mut x = vec![0.; n];
    for c in (0..n).rev() {
        let s: f64 = (c + 1..n).map(|k| a[c][k] * x[k]).sum();
        x[c] = (b[c] - s) / a[c][c];
    }
    Some(x)
}

fn powers(x: f64, m: usize) -> Vec<f64> {
    let mut v = vec![1.; m + 1];
    for k in 1..=m {
        v[k] = v[k - 1] * x;
    }
    v
}

fn normal(xs: &[f64], m: usize) -> Vec<Vec<f64>> {
    let mut a = vec![vec![0.; m + 1]; m + 1];
    for &x in xs {
        let v = powers(x, m);
        for i in 0..=m {
            for j in 0..=m {
                a[i][j] += v[i] * v[j];
            }
        }
    }
    a
}

fn fit(xs: &[f64], ys: &[f64], m: usize) -> Option<Vec<f64>> {
    let mut b = vec![0.; m + 1];
    for (&x, &y) in xs.iter().zip(ys) {
        let v = powers(x, m);
        for i in 0..=m {
            b[i] += v[i] * y;
        }
    }
    solve(normal(xs, m), b)
}

fn eval(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0., |acc, &k| acc * x + k)
}

fn binom(n: usize, k: usize) -> f64 {
    (0..k).fold(1., |acc, i| acc * (n - i) as f64 / (i + 1) as f64)
}

struct Spec {
    order: usize,
    max_res: Option<f64>,
    rms: Option<f64>,
    use_px: Option<(f64, f64)>,
}

fn spec(line: &str) -> Result<Spec, String> {
    let mut sp = Spec { order: 0, max_res: None, rms: None, use_px: None };
    let mut order: Option<usize> = None;
    for c in cells(line) {
        let low = c.to_lowercase();
        if low.starts_with("order") {
            let (v, u) = number_and_unit(&low[5..]).ok_or_else(|| format!("\"{c}\": the order is a whole number, such as order 2"))?;
            if !u.is_empty() || v.fract() != 0. || !(1. ..=5.).contains(&v) {
                return Err(format!("\"{c}\": the order is a whole number from 1 to 5"));
            }
            if order.replace(v as usize).is_some() {
                return Err("two orders in one line".into());
            }
        } else if low.starts_with("use pixels") {
            let (x, y) = low[10..].split_once("..").ok_or_else(|| format!("\"{c}\": the pixels in use are written use pixels 0 .. 2047"))?;
            let (a, ua) = number_and_unit(x).ok_or_else(|| format!("\"{c}\": the first pixel is not a number"))?;
            let (b, ub) = number_and_unit(y).ok_or_else(|| format!("\"{c}\": the last pixel is not a number"))?;
            let ok = |u: &str| matches!(u, "" | "px" | "pixel" | "pixels");
            if !(ok(&ua) && ok(&ub)) {
                return Err(format!("\"{c}\": the pixels in use are plain numbers (or in px)"));
            }
            if !(a >= 0. && b > a) {
                return Err(format!("\"{c}\": the pixels in use rise from 0 or more to a larger one"));
            }
            if sp.use_px.replace((a, b)).is_some() {
                return Err("two ranges of pixels in one line".into());
            }
        } else {
            let l = limit(c)?;
            if l.op != Op::Le {
                return Err(format!("\"{c}\": a residual takes <= (a smaller one is better)"));
            }
            let k = match l.unit.to_lowercase().as_str() {
                "nm" => 1.,
                "um" | "µm" | "μm" => 1000.,
                "pm" => 0.001,
                _ => return Err(format!("\"{c}\": a residual is in nm, um or pm")),
            };
            if !(l.value >= 0.) {
                return Err(format!("\"{c}\": a residual limit is 0 or more"));
            }
            let slot = match l.name.as_str() {
                "max residual" | "maximum residual" => &mut sp.max_res,
                "rms residual" | "rms" => &mut sp.rms,
                other => return Err(format!("\"{other}\" is not a quantity of calibrate: max residual, rms residual")),
            };
            if slot.replace(l.value * k).is_some() {
                return Err(format!("{} is given twice", l.name));
            }
        }
    }
    sp.order = order.ok_or("the order of the fit is not typed: order 2. It is never assumed")?;
    Ok(sp)
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("calibrate", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("calibrate needs one line: order 2, max residual <= 0.05 nm; see: wave calibrate --help");
    }
    let sp = match spec(&cli.lines[0]) {
        Ok(s) => s,
        Err(e) => return bad(&format!("limit line: {e}")),
    };
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let mut ls = match read(path, &text) {
        Ok(l) => l,
        Err(e) => return bad(&e),
    };
    let (n, m) = (ls.p.len(), sp.order);
    if n < m + 1 {
        return bad(&format!("{path}: order {m} needs at least {} lines and the file has {n}", m + 1));
    }
    let mut idx: Vec<usize> = (0..n).collect();
    idx.sort_by(|&a, &b| ls.p[a].total_cmp(&ls.p[b]));
    ls = Lines { p: idx.iter().map(|&i| ls.p[i]).collect(), w: idx.iter().map(|&i| ls.w[i]).collect(), dropped: ls.dropped };
    let (pmin, pmax) = (ls.p[0], ls.p[n - 1]);
    let (c0, h) = ((pmin + pmax) / 2., (pmax - pmin) / 2.);
    let xs: Vec<f64> = ls.p.iter().map(|&p| (p - c0) / h).collect();
    let span = ls.w.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - ls.w.iter().cloned().fold(f64::INFINITY, f64::min);
    let Some(a) = fit(&xs, &ls.w, m) else { return bad(&format!("{path}: the lines do not fix a polynomial of order {m} (the pixels are too few or too close together)")) };
    let wl = |p: f64| eval(&a, (p - c0) / h);
    // The polynomial in the pixel itself.
    let mut raw = vec![0.; m + 1];
    for k in 0..=m {
        let q = a[k] / h.powi(k as i32);
        for j in 0..=k {
            raw[j] += q * binom(k, j) * (-c0).powi((k - j) as i32);
        }
    }
    let res: Vec<f64> = (0..n).map(|i| ls.w[i] - wl(ls.p[i])).collect();
    let max_r = res.iter().fold(0f64, |a, r| a.max(r.abs()));
    let dof = n as isize - m as isize - 1;
    let rms = if dof > 0 { Some((res.iter().map(|r| r * r).sum::<f64>() / dof as f64).sqrt()) } else { None };
    let mut items: Vec<Item> = vec![];
    let poly: Vec<String> = raw.iter().enumerate().map(|(k, c)| format!("{:+.9e} p^{k}", c)).collect();
    items.push(Item::tagged("INFO", "fit", V::Pass, format!("wavelength in nm = {} (p in pixels), order {m}, {n} lines from pixel {} to {}", poly.join(" "), fmt(pmin), fmt(pmax))));
    let table: Vec<String> = (0..n).map(|i| format!("pixel {}: {:+.4} nm", fmt(ls.p[i]), res[i])).collect();
    items.push(Item::tagged("INFO", "residuals (known minus fitted)", V::Pass, table.join("; ")));
    for (name, lim, val) in [("max residual", sp.max_res, Some(max_r)), ("rms residual", sp.rms, rms)] {
        let Some(l) = lim else { continue };
        let what = format!("{name} <= {} nm", fmt(l));
        if dof <= 0 {
            items.push(Item::nc(&what, format!("{n} lines for an order {m} fit: the curve passes through every line, the residuals are 0 by construction and say nothing. Add lines")));
            continue;
        }
        let v = val.unwrap_or(0.);
        items.push(Item::new(&what, if Op::Le.holds(v, l) { V::Pass } else { V::Fail }, format!("{:.4} nm (margin {:.4} nm; {} lines, {} degrees of freedom)", v, l - v, n, dof)));
    }
    // A line that does not belong.
    let ow = "line that does not belong";
    if dof < 3 {
        items.push(Item::nc(ow, format!("{n} lines for an order {m} fit: at least {} are needed to test a line by leaving it out (2 degrees of freedom are left)", m + 4)));
    } else {
        let mut flagged: Vec<(usize, f64, f64)> = vec![];
        for i in 0..n {
            let (xo, yo): (Vec<f64>, Vec<f64>) = (0..n).filter(|&j| j != i).map(|j| (xs[j], ls.w[j])).unzip();
            let Some(co) = fit(&xo, &yo, m) else { continue };
            let e = ls.w[i] - eval(&co, xs[i]);
            let rss: f64 = xo.iter().zip(&yo).map(|(&x, &y)| (y - eval(&co, x)).powi(2)).sum();
            let s = (rss / (n as f64 - 1. - m as f64 - 1.)).sqrt();
            let xv = powers(xs[i], m);
            let hlev = match solve(normal(&xo, m), xv.clone()) {
                Some(v) => v.iter().zip(&xv).map(|(a, b)| a * b).sum::<f64>(),
                None => 0.,
            };
            let scale = s * (1. + hlev).sqrt();
            let bad_line = if scale <= 1e-12 * span.max(1e-300) { e.abs() > 1e-9 * span } else { (e / scale).abs() > 10. };
            if bad_line {
                flagged.push((i, e, scale));
            }
        }
        if flagged.is_empty() {
            items.push(Item::new(ow, V::Pass, format!("no line stands out: each, left out and predicted by the fit of the others, lies within 10 times the expected error ({n} lines, a coarse test that finds one bad line)")));
        } else {
            for (i, e, s) in flagged {
                items.push(Item::new(ow, V::Fail, format!("the line at pixel {} with the known wavelength {} nm: the other lines predict it {:+.4} nm away{}. Leave it out and run again", fmt(ls.p[i]), fmt(ls.w[i]), e, if s > 0. { format!(", {:.1} times the expected error", (e / s).abs()) } else { ", and they fit each other exactly".to_string() })));
            }
        }
    }
    // The pixels in use, and the extrapolation.
    let (ulo, uhi) = sp.use_px.unwrap_or((pmin, pmax));
    let (lo, hi) = (ulo.min(pmin), uhi.max(pmax));
    // A fit that turns back: the slope changes sign.
    let mut sign = 0i32;
    let mut turn: Option<f64> = None;
    for k in 0..=2000 {
        let p = lo + (hi - lo) * k as f64 / 2000.;
        let x = (p - c0) / h;
        let d: f64 = (1..=m).map(|j| j as f64 * a[j] * x.powi(j as i32 - 1)).sum();
        let s = if d > 0. { 1 } else if d < 0. { -1 } else { 0 };
        if s != 0 {
            if sign != 0 && s != sign && turn.is_none() {
                turn = Some(p);
            }
            sign = s;
        }
    }
    match turn {
        Some(p) => items.push(Item::new("fit is one-to-one", V::Fail, format!("the fitted wavelength turns back near pixel {}: one wavelength then stands for two pixels", d2(p)))),
        None => items.push(Item::new("fit is one-to-one", V::Pass, format!("the fitted wavelength rises or falls all the way over pixel {} to {}", fmt(lo), fmt(hi)))),
    }
    let ends = format!("{} nm at pixel {}, {} nm at pixel {}", d3(wl(ulo)), fmt(ulo), d3(wl(uhi)), fmt(uhi));
    match sp.use_px {
        Some((a0, b0)) => {
            if a0 < pmin || b0 > pmax {
                let below = (pmin - a0).max(0.);
                let above = (b0 - pmax).max(0.);
                let share = (below + above) / (b0 - a0) * 100.;
                items.push(Item::nc("pixels in use", format!("{} to {} reach {} px below the first line (pixel {}) and {} px above the last (pixel {}), {} % of the pixels in use: the fit is extrapolated there and no residual covers it ({ends})", fmt(a0), fmt(b0), fmt(below), fmt(pmin), fmt(above), fmt(pmax), d2(share))));
            } else {
                items.push(Item::new("pixels in use", V::Pass, format!("{} to {} lie between the first line (pixel {}) and the last (pixel {}): no extrapolation ({ends})", fmt(a0), fmt(b0), fmt(pmin), fmt(pmax))));
            }
        }
        None => items.push(Item::tagged("INFO", "extrapolation", V::Pass, format!("no pixels in use were typed: any pixel below {} or above {} is extrapolated, with no residual to cover it (use pixels 0 .. 2047 to ask)", fmt(pmin), fmt(pmax)))),
    }
    if ls.dropped {
        items.push(lost("lines"));
    }
    let head = format!("wave calibrate: {} ({} lines, order {} fit)", base(path), n, m);
    let mut notes = vec!["least squares of wavelength on pixel; a line is tested for not belonging by leaving it out, a coarse test of this program's own".to_string()];
    if ls.dropped {
        notes.push("the last line has no line end, so its last row may be cut; it is not used".into());
    }
    finish(&head, &notes, &items, cli.json)
}
