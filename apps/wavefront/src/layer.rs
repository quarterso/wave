//! `wave layer medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650 nm, step 50 nm,
//! reflectance <= 2 %` (row 78): a single thin layer at normal incidence: its quarter-wave thickness and its reflectance.
//!
//! The characteristic matrix of the layer (Born and Wolf, Principles of Optics, ch 1.6; Macleod, Thin-Film Optical Filters; not opened
//! here): with delta = 2 pi n1 d / wavelength, [B; C] = [[cos d, i sin d / n1], [i n1 sin d, cos d]] [1; ns], r = (n0 B - C) / (n0 B + C),
//! R = |r|^2. At a quarter wave (delta = pi / 2) R = ((n0 ns - n1^2) / (n0 ns + n1^2))^2, zero when n1^2 = n0 ns.
//! The indices are real, and as typed: the same number at every wavelength (no dispersion), and the answer says so.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave layer: the quarter-wave thickness and the reflectance of one thin layer at normal incidence

usage:
  wave layer medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650 nm, step 50 nm, reflectance <= 2 % [--json]
  wave layer medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness 99.64 nm, reflectance <= 2 %

thickness   a quarter wave, wavelength / (4 layer index), is given. Without a thickness typed, the layer is a quarter wave at the design
            wavelength. With one (thickness 200 nm) that thickness is used.
reflectance at the design wavelength, and at every wavelength of the band (lowest, then every step up to the highest, which the step must
            reach exactly), by the characteristic matrix of the layer. The reflectance limit is typed; PASS, FAIL with its margin, or Not
            checked. A band of fewer than 5 wavelengths is Not checked (this program's own rule); the turning points of the curve between the steps are
            worked out as well, so the worst of the whole band is judged.
The three indices are real and are used as typed, the same at every wavelength: no dispersion. An absorbing layer (a complex index) is not
worked out. One layer, normal incidence, no scatter, no absorption, no back surface of the substrate.

exit codes: 0 held, 2 a line that cannot be read, 3 the limit is exceeded, 5 not checked
";

fn nm(v: f64, u: &str, what: &str) -> Result<f64, String> {
    match u.to_lowercase().as_str() {
        "nm" => Ok(v),
        "um" | "µm" | "μm" => Ok(v * 1000.),
        _ => Err(format!("{what} is in nm or um: {what} 550 nm")),
    }
}

/// Reflectance (a fraction) of one layer of index `n1` and thickness `d` (nm) at wavelength `wl` (nm), between index `n0` and `ns`.
pub(crate) fn reflectance(n0: f64, n1: f64, ns: f64, d: f64, wl: f64) -> f64 {
    let delta = 2. * std::f64::consts::PI * n1 * d / wl;
    let (cd, sd) = (delta.cos(), delta.sin());
    let (nr, ni) = ((n0 - ns) * cd, (n0 * ns / n1 - n1) * sd);
    let (dr, di) = ((n0 + ns) * cd, (n0 * ns / n1 + n1) * sd);
    (nr * nr + ni * ni) / (dr * dr + di * di)
}

fn pct(r: f64) -> String {
    format!("{} %", d3(r * 100.))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("layer", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("layer needs one line of inputs; see: wave layer --help");
    }
    let mut quarter_typed = false;
    let (mut n0, mut n1, mut ns, mut design, mut thick, mut band, mut step, mut lim) = (None, None, None, None, None, None, None, None);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            if c.contains("<=") || c.contains(">=") {
                let l = limit(c)?;
                if l.name != "reflectance" || l.op != Op::Le {
                    return Err(format!("\"{c}\": the limit of a layer is its reflectance, written reflectance <= 2 %"));
                }
                let v = match l.unit.to_lowercase().as_str() {
                    "%" => l.value / 100.,
                    "fraction" => l.value,
                    _ => return Err(format!("\"{c}\": the limit needs its unit, % or fraction")),
                };
                if !(0. ..=1.).contains(&v) {
                    return Err(format!("\"{c}\": a reflectance limit is from 0 to 100 %"));
                }
                if lim.replace(v).is_some() {
                    return Err("two limits in one line".into());
                }
                return Ok(());
            }
            let index = |name: &str, slot: &mut Option<f64>| -> Result<(), String> {
                let (v, u) = number_and_unit(c.get(name.len()..).unwrap_or("")).ok_or_else(|| format!("\"{c}\": {name} is a plain real number, such as {name} 1.38 (a complex index is not worked out)"))?;
                if !u.is_empty() || !(v >= 1. && v < 100.) {
                    return Err(format!("\"{c}\": an index is a plain real number from 1 to 100 (a complex index is not worked out)"));
                }
                if slot.replace(v).is_some() {
                    return Err(format!("{name} is given twice"));
                }
                Ok(())
            };
            if low.starts_with("medium index") {
                index("medium index", &mut n0)
            } else if low.starts_with("layer index") {
                index("layer index", &mut n1)
            } else if low.starts_with("substrate index") {
                index("substrate index", &mut ns)
            } else if low.starts_with("design wavelength") || low.starts_with("thickness") || low.starts_with("step") {
                let (name, slot) = if low.starts_with("design") { ("design wavelength", &mut design) } else if low.starts_with("thickness") { ("thickness", &mut thick) } else { ("step", &mut step) };
                if low.starts_with("thickness") && low.contains("quarter") {
                    // Only one quarter wave is the default thickness. "3 quarter waves" is another layer and is never read as one.
                    let words = low["thickness".len()..].replace('-', " ");
                    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
                    if !matches!(words.as_str(), "quarter" | "quarter wave" | "a quarter wave" | "one quarter wave" | "1 quarter wave") {
                        return Err(format!("\"{c}\": the only thickness in words is thickness quarter wave (one quarter wave at the design wavelength); type any other as a length, such as thickness 298.9 nm"));
                    }
                    quarter_typed = true;
                    return Ok(());
                }
                let (v, u) = number_and_unit(c.get(name.len()..).unwrap_or("")).ok_or_else(|| format!("\"{c}\": {name} is a length, such as {name} 550 nm"))?;
                let v = nm(v, &u, name)?;
                if !(v > 0.) {
                    return Err(format!("\"{c}\": {name} is above 0"));
                }
                if slot.replace(v).is_some() {
                    return Err(format!("{name} is given twice"));
                }
                Ok(())
            } else if low.starts_with("band") {
                let (a, b) = low[4..].split_once("..").ok_or_else(|| format!("\"{c}\": a band is written band 450 .. 650 nm"))?;
                let (x, ux) = number_and_unit(a).ok_or_else(|| format!("\"{c}\": the start of the band is not a number"))?;
                let (y, uy) = number_and_unit(b).ok_or_else(|| format!("\"{c}\": the end of the band is not a number"))?;
                let ux = if ux.is_empty() { uy.clone() } else { ux };
                let (x, y) = (nm(x, &ux, "the band")?, nm(y, &uy, "the band")?);
                if !(x > 0. && y > x) {
                    return Err(format!("\"{c}\": the band rises from a wavelength above 0 to a longer one"));
                }
                if band.replace((x, y)).is_some() {
                    return Err("two bands in one line".into());
                }
                Ok(())
            } else {
                Err(format!("\"{c}\" is not an input of layer: medium index, layer index, substrate index, design wavelength, thickness, band, step, reflectance <= .."))
            }
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let (Some(n0), Some(n1), Some(ns), Some(wl0)) = (n0, n1, ns, design) else { return bad("layer needs medium index, layer index, substrate index and design wavelength: nothing is assumed (a blank is not 1)") };
    if quarter_typed && thick.is_some() {
        return bad("the thickness is given twice, as a quarter wave and as a length: keep one");
    }
    if band.is_some() != step.is_some() {
        return bad("a band needs its step, and a step its band: band 450 .. 650 nm, step 50 nm");
    }
    let d_quarter = wl0 / (4. * n1);
    let d = thick.unwrap_or(d_quarter);
    let mut items = vec![
        Item::tagged("INFO", "quarter-wave thickness", V::Pass, format!("{} nm / (4 x {}) = {} nm", fmt(wl0), fmt(n1), d3(d_quarter))),
        Item::tagged("INFO", "thickness used", V::Pass, if thick.is_some() { format!("{} nm, as typed ({} quarter waves)", d3(d), d3(d / d_quarter)) } else { format!("{} nm, a quarter wave at the design wavelength (none was typed)", d3(d)) }),
        Item::tagged("INFO", "bare substrate", V::Pass, format!("{} (no layer)", pct(reflectance(n0, ns, ns, 0., wl0)))),
        Item::tagged("INFO", "index of a perfect quarter-wave layer", V::Pass, format!("sqrt({} x {}) = {}", fmt(n0), fmt(ns), d3((n0 * ns).sqrt()))),
    ];
    let r0 = reflectance(n0, n1, ns, d, wl0);
    items.push(Item::tagged("INFO", "reflectance at the design wavelength", V::Pass, pct(r0)));
    let Some(lim) = lim else {
        items.push(Item::nc("reflectance limit", "no reflectance limit was typed: it is never assumed (reflectance <= 2 %)".into()));
        return finish("wave layer: one thin layer at normal incidence", &["the three indices are used as typed, the same at every wavelength".to_string()], &items, cli.json);
    };
    let lt = format!("{} %", fmt(lim * 100.));
    items.push(Item::new(&format!("reflectance at {} nm <= {lt}", fmt(wl0)), if Op::Le.holds(r0, lim) { V::Pass } else { V::Fail }, format!("{} (margin {})", pct(r0), pct(lim - r0))));
    let mut points = 0usize;
    if let (Some((lo, hi)), Some(st)) = (band, step) {
        let n = ((hi - lo) / st).round();
        if !(n >= 1. && n <= 2_000_000.) || (lo + n * st - hi).abs() > 1e-9 * hi {
            return bad("the step does not reach the end of the band exactly (and at most 2 000 000 wavelengths): the band is 450 .. 650 nm in steps of 50 nm");
        }
        let n = n as usize;
        points = n + 1;
        let what = format!("reflectance over {} .. {} nm <= {lt}", fmt(lo), fmt(hi));
        let mut worst = (f64::NEG_INFINITY, lo);
        for k in 0..=n {
            let w = lo + k as f64 * st;
            let r = reflectance(n0, n1, ns, d, w);
            if r > worst.0 {
                worst = (r, w);
            }
        }
        // Between the steps the reflectance turns only where the layer is a whole number of quarter waves thick. Two neighbours in the band
        // give both of its extremes.
        let quarter = 4. * n1 * d;
        let first = (quarter / hi).ceil().max(1.);
        for k in [first, first + 1.] {
            let w = quarter / k;
            if w >= lo && w <= hi {
                let r = reflectance(n0, n1, ns, d, w);
                if r > worst.0 * (1. + 1e-12) {
                    worst = (r, w);
                }
            }
        }
        let text = format!("worst {} at {} nm (margin {}), {} wavelengths in steps of {} nm", pct(worst.0), fmt(worst.1), pct(lim - worst.0), points, fmt(st));
        if !Op::Le.holds(worst.0, lim) {
            items.push(Item::new(&what, V::Fail, text));
        } else if points < 5 {
            items.push(Item::nc(&what, format!("only {points} wavelengths in the band (at least 5 are needed; this program's own rule); {text}")));
        } else {
            items.push(Item::new(&what, V::Pass, text));
        }
    }
    let mut notes = vec!["the three indices are used as typed, the same at every wavelength: no dispersion; one layer, normal incidence, no scatter or absorption".to_string()];
    if points > 0 {
        notes.push("the turning points between the steps are worked out too (whole numbers of quarter waves), so the worst is that of the whole band".to_string());
    }
    finish("wave layer: one thin layer at normal incidence", &notes, &items, cli.json)
}
