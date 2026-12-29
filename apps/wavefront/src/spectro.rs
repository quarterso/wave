//! `wave spectrometer reflection, lines 600 per mm, incidence 10 deg, order 1, centre wavelength 550 nm, slit width 25 um,
//! collimator focal length 100 mm, camera focal length 100 mm, detector pixels 2048, pixel pitch 14 um, covers 400 .. 700 nm` (row 138): the
//! layout of a grating spectrometer (a crossed or an uncrossed Czerny-Turner is the same sum): wavelength range, dispersion, resolution,
//! orders that do not exist and orders that overlap.
//!
//! Sign convention of `wave grating`: angles from the grating normal, signed, the same sense for both beams;
//! reflection sin(beta) = m lambda / d - sin(alpha); transmission sin(beta) = m lambda / d + sin(alpha). The centre wavelength leaves the grating at
//! beta_c. A flat detector of N pixels at the pitch p, square to the camera axis at the focal length f2, takes the angles beta_c +- atan(N p / (2 f2));
//! the wavelengths at its two ends follow from the same equation. Linear dispersion at the centre is d cos(beta_c) / (|m| f2). The image of the slit
//! (width w, collimator f1) on the detector is w (f2 / f1) cos(alpha) / cos(beta_c) wide; its bandwidth is w d cos(alpha) / (|m| f1). One pixel is
//! p d cos(beta_c) / (|m| f2) of bandwidth. The best case resolution is the larger of the two (two boxes of width a and b give a full width at half
//! maximum of max(a, b)). IT LEAVES OUT every aberration, diffraction at the slit and the grating, coma, the tilt of the true focal plane and the
//! blur of the detector: the real resolution is never better. So a limit `resolution <= X` can FAIL (even the best case is too wide) but never PASS.
//! ORDER OVERLAP: light of wavelength L in order k lands where order m has wavelength m L / k. For a typed source band the orders k that put light
//! of the band on the detector are listed.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave spectrometer: layout of a grating spectrometer: range, dispersion, resolution, orders

usage:
  wave spectrometer reflection, lines 600 per mm, incidence 10 deg, order 1, centre wavelength 550 nm, slit width 25 um,
      collimator focal length 100 mm, camera focal length 100 mm, detector pixels 2048, pixel pitch 14 um,
      covers 400 .. 700 nm, resolution <= 0.8 nm, source band 300 .. 800 nm, order overlap none [--json]

Every input is typed: reflection or transmission, the period (nm, um, mm) or lines (per mm), incidence (deg, from the normal, signed),
order (a whole number, not 0), centre wavelength, slit width, the two focal lengths (mm, cm, m), the number of pixels and the pixel pitch.
Sign convention of wave grating: reflection sin(beta) = m wavelength / period - sin(alpha); transmission with a plus.
The answer gives: the angle of the centre wavelength; whether the order exists over the whole detector (FAIL with the reason if not); the
wavelengths at the two ends of the detector and the range; the linear dispersion (nm/mm and nm/pixel); the slit image on the detector in
pixels; the best case resolution (the larger of the slit bandwidth and one pixel); the orders that exist and that do not at the centre
wavelength; and the angle between the collimator and the camera axes.
covers A .. B nm      PASS when the range includes A to B; FAIL when it does not.
resolution <= X nm    the best case resolution. It leaves out aberrations, diffraction and the blur of the detector, so the real one is worse: FAIL
                      when even the best case is wider than X, and otherwise Not checked, never PASS.
source band A .. B nm the light that arrives: the orders that put light of it on the detector are listed.
order overlap none    PASS when no other order puts light of the source band on the detector; FAIL when one does (it needs the source band).
The method is ideal geometry: a flat detector square to the camera axis, no vignetting, no aberration; the answer says so.

exit codes: 0 all held, 2 a line that cannot be read, 3 a limit failed, 5 one not checked
";

fn len(v: f64, u: &str, what: &str, units: &[&str]) -> Result<f64, String> {
    // Returns the length in mm.
    let k = match u.to_lowercase().as_str() {
        "nm" if units.contains(&"nm") => 1e-6,
        "um" | "µm" | "μm" if units.contains(&"um") => 1e-3,
        "mm" if units.contains(&"mm") => 1.,
        "cm" if units.contains(&"cm") => 10.,
        "m" if units.contains(&"m") => 1000.,
        _ => return Err(format!("{what} is in {}", units.join(", "))),
    };
    if !(v > 0.) {
        return Err(format!("{what} is above 0"));
    }
    Ok(v * k)
}

fn band(c: &str, word: &str) -> Result<(f64, f64), String> {
    let (l, r) = c[word.len()..].split_once("..").ok_or_else(|| format!("\"{c}\": write {word} 400 .. 700 nm"))?;
    let (a, ua) = number_and_unit(l).ok_or_else(|| format!("\"{c}\": the start is not a number"))?;
    let (b, ub) = number_and_unit(r).ok_or_else(|| format!("\"{c}\": the end is not a number"))?;
    let ua = if ua.is_empty() { ub.clone() } else { ua };
    if ua.to_lowercase() != "nm" || ub.to_lowercase() != "nm" {
        return Err(format!("\"{c}\": a wavelength band is in nm"));
    }
    if !(a > 0. && b > a) {
        return Err(format!("\"{c}\": a band rises from a wavelength above 0 to a longer one"));
    }
    Ok((a, b))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("spectrometer", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("spectrometer needs one line of inputs; see: wave spectrometer --help");
    }
    let (mut refl, mut d_nm, mut inc, mut ord, mut wc, mut slit, mut f1, mut f2, mut npx, mut pitch) = (None::<bool>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>);
    let (mut covers, mut res_lim, mut source, mut overlap_none): (Option<(f64, f64)>, Option<f64>, Option<(f64, f64)>, bool) = (None, None, None, false);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            fn put(slot: &mut Option<f64>, v: f64, name: &str) -> Result<(), String> {
                if slot.replace(v).is_some() {
                    return Err(format!("{name} is given twice"));
                }
                Ok(())
            }
            let num = |word: &str| number_and_unit(c.get(word.len()..).unwrap_or("")).ok_or_else(|| format!("\"{c}\": {word} needs a number"));
            if low == "reflection" || low == "transmission" {
                if refl.replace(low == "reflection").is_some() {
                    return Err("reflection or transmission is given twice".into());
                }
            } else if low == "order overlap none" {
                overlap_none = true;
            } else if low.starts_with("period") {
                let (v, u) = num("period")?;
                put(&mut d_nm, len(v, &u, "the period", &["nm", "um", "mm"])? * 1e6, "period / lines")?;
            } else if low.starts_with("lines") {
                let (v, u) = num("lines")?;
                if !(matches!(u.to_lowercase().replace(' ', "").as_str(), "permm" | "/mm" | "lines/mm") && v > 0.) {
                    return Err(format!("\"{c}\": the lines are written lines 600 per mm (above 0)"));
                }
                put(&mut d_nm, 1e6 / v, "period / lines")?;
            } else if low.starts_with("incidence") {
                let (v, u) = num("incidence")?;
                if !(matches!(u.as_str(), "deg" | "°") && v.abs() < 90.) {
                    return Err(format!("\"{c}\": the incidence angle is in deg, from the normal, with |angle| below 90"));
                }
                put(&mut inc, v, "incidence")?;
            } else if low.starts_with("order") {
                let (v, u) = num("order")?;
                if !(u.is_empty() && v.fract() == 0. && v != 0. && v.abs() < 1e6) {
                    return Err(format!("\"{c}\": an order is a whole number other than 0, without a unit (order 0 has no dispersion)"));
                }
                put(&mut ord, v, "order")?;
            } else if low.starts_with("centre wavelength") || low.starts_with("center wavelength") {
                let (v, u) = num("centre wavelength")?;
                put(&mut wc, len(v, &u, "the centre wavelength", &["nm", "um"])? * 1e6, "centre wavelength")?;
            } else if low.starts_with("slit width") {
                let (v, u) = num("slit width")?;
                put(&mut slit, len(v, &u, "the slit width", &["um", "mm"])?, "slit width")?;
            } else if low.starts_with("collimator focal length") {
                let (v, u) = num("collimator focal length")?;
                put(&mut f1, len(v, &u, "the focal length", &["mm", "cm", "m"])?, "collimator focal length")?;
            } else if low.starts_with("camera focal length") {
                let (v, u) = num("camera focal length")?;
                put(&mut f2, len(v, &u, "the focal length", &["mm", "cm", "m"])?, "camera focal length")?;
            } else if low.starts_with("detector pixels") {
                let (v, u) = num("detector pixels")?;
                if !(u.is_empty() && v.fract() == 0. && v >= 1. && v < 1e7) {
                    return Err(format!("\"{c}\": the number of pixels is a whole number, such as detector pixels 2048"));
                }
                put(&mut npx, v, "detector pixels")?;
            } else if low.starts_with("pixel pitch") {
                let (v, u) = num("pixel pitch")?;
                put(&mut pitch, len(v, &u, "the pixel pitch", &["um", "mm"])?, "pixel pitch")?;
            } else if low.starts_with("covers") {
                if covers.replace(band(c, "covers")?).is_some() {
                    return Err("covers is given twice".into());
                }
            } else if low.starts_with("source band") {
                if source.replace(band(c, "source band")?).is_some() {
                    return Err("source band is given twice".into());
                }
            } else if low.starts_with("resolution") {
                let l = limit(c)?;
                if l.op != Op::Le || l.name != "resolution" || l.unit.to_lowercase() != "nm" || !(l.value > 0.) {
                    return Err(format!("\"{c}\": the resolution is written resolution <= 0.8 nm (a smaller one is better)"));
                }
                if res_lim.replace(l.value).is_some() {
                    return Err("resolution is given twice".into());
                }
            } else {
                return Err(format!("\"{c}\" is not an input of spectrometer: reflection or transmission, period or lines, incidence, order, centre wavelength, slit width, collimator focal length, camera focal length, detector pixels, pixel pitch, covers, resolution <= .., source band, order overlap none"));
            }
            Ok(())
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let Some(refl) = refl else { return bad("spectrometer needs the word reflection or transmission: it is never assumed") };
    let (Some(d), Some(al), Some(m), Some(wc), Some(w), Some(f1), Some(f2), Some(n), Some(p)) = (d_nm, inc, ord, wc, slit, f1, f2, npx, pitch) else {
        return bad("spectrometer needs the period (or lines), incidence, order, centre wavelength, slit width, both focal lengths, detector pixels and pixel pitch: nothing is assumed");
    };
    if overlap_none && source.is_none() {
        return bad("order overlap none needs the source band, such as source band 300 .. 800 nm: the light that arrives is never assumed");
    }
    let sgn = if refl { -1. } else { 1. };
    let sa = al.to_radians().sin();
    let ca = al.to_radians().cos();
    let sb = |lam: f64| m * lam / d + sgn * sa;
    let lam_of = |s: f64| d * (s - sgn * sa) / m;
    let ma = m.abs();
    let mut items: Vec<Item> = vec![];
    let sc = sb(wc);
    let what_order = format!("order {} exists over the whole detector", fmt(m));
    if sc.abs() >= 1. - 1e-12 {
        items.push(Item::new(&what_order, V::Fail, format!("at the centre wavelength {} nm, sin(beta) would be {}: the order does not exist (it needs |sin| below 1)", fmt(wc), fmt(sc))));
        return finish("wave spectrometer: layout of a grating spectrometer", &["the centre wavelength has no such order, so nothing else is worked out".to_string()], &items, cli.json);
    }
    let bc = sc.asin();
    let half = n * p / 2.;
    let phi = (half / f2).atan();
    let ends = [bc - phi, bc + phi];
    let ok_end = ends.iter().all(|b| b.abs() < std::f64::consts::FRAC_PI_2 - 1e-9);
    items.push(Item::tagged("INFO", "centre", V::Pass, format!("{} nm leaves at {} deg (order {}, incidence {} deg); the angle between the collimator and camera axes is {} deg", fmt(wc), d2(bc.to_degrees()), fmt(m), fmt(al), d2((al - bc.to_degrees()).abs()))));
    if !ok_end {
        items.push(Item::new(&what_order, V::Fail, format!("the detector, {} mm wide at {} mm from the grating, takes the angles {} to {} deg: beyond 90 deg from the grating normal, order {} does not exist there", d2(2. * half), fmt(f2), d2(ends[0].to_degrees()), d2(ends[1].to_degrees()), fmt(m))));
        return finish("wave spectrometer: layout of a grating spectrometer", &["ideal geometry: a flat detector square to the camera axis".to_string()], &items, cli.json);
    }
    let (la, lb) = (lam_of(ends[0].sin()), lam_of(ends[1].sin()));
    let (lo, hi) = (la.min(lb), la.max(lb));
    if !(lo > 0.) {
        items.push(Item::new(&what_order, V::Fail, format!("the wavelength at one end of the detector would be {} nm: the order does not exist over the whole detector", d2(lo))));
        return finish("wave spectrometer: layout of a grating spectrometer", &["ideal geometry: a flat detector square to the camera axis".to_string()], &items, cli.json);
    }
    items.push(Item::new(&what_order, V::Pass, format!("the detector takes {} to {} deg; |sin| is below 1 over all of it", d2(ends[0].to_degrees()), d2(ends[1].to_degrees()))));
    items.push(Item::tagged("INFO", "wavelength range", V::Pass, format!("{} to {} nm, {} nm wide, on {} pixels of {} um (a flat detector {} mm wide at {} mm from the grating)", d2(lo), d2(hi), d2(hi - lo), fmt(n), fmt(p * 1000.), d2(2. * half), fmt(f2))));
    let disp = d * bc.cos() / (ma * f2);
    items.push(Item::tagged("INFO", "dispersion", V::Pass, format!("{} nm/mm at the centre = {} nm/pixel; {} nm/pixel on average over the detector", d3(disp), d3(disp * p), d3((hi - lo) / n))));
    let slit_bw = w * d * ca / (ma * f1);
    let pix_bw = p * d * bc.cos() / (ma * f2);
    let image = w * (f2 / f1) * ca / bc.cos();
    let best = slit_bw.max(pix_bw);
    items.push(Item::tagged("INFO", "slit image", V::Pass, format!("{} um wide on the detector = {} pixels; its bandwidth is {} nm, one pixel is {} nm", d2(image * 1000.), d2(image / p), d3(slit_bw), d3(pix_bw))));
    items.push(Item::tagged("INFO", "best case resolution", V::Pass, format!("{} nm, the larger of the slit bandwidth and one pixel; aberrations, diffraction and the blur of the detector are left out, so the real resolution is worse", d3(best))));
    // The orders at the centre wavelength.
    let (k_lo, k_hi) = (((-1. - sgn * sa) * d / wc).floor() as i64 - 1, ((1. - sgn * sa) * d / wc).ceil() as i64 + 1);
    if k_hi - k_lo > 100_000 {
        items.push(Item::tagged("INFO", "orders at the centre wavelength", V::Pass, "more than 100000 orders exist: the period is very many wavelengths".to_string()));
    } else {
        let ex: Vec<i64> = (k_lo..=k_hi).filter(|&k| (k as f64 * wc / d + sgn * sa).abs() < 1. - 1e-12).collect();
        match (ex.first(), ex.last()) {
            (Some(a), Some(b)) => items.push(Item::tagged("INFO", "orders at the centre wavelength", V::Pass, format!("orders {} to {} exist ({} in all); every order outside them does not exist, since |sin(beta)| would be 1 or more", a, b, ex.len()))),
            _ => items.push(Item::tagged("INFO", "orders at the centre wavelength", V::Pass, "no order exists".to_string())),
        }
    }
    // Overlap.
    let mut overlaps: Vec<(i64, f64, f64)> = vec![];
    if let Some((s1, s2)) = source {
        let kmax = ((ma * hi / s1).floor() as i64 + 1).min(100_000);
        for k in 1..=kmax {
            if k as f64 == ma {
                continue;
            }
            let (a, b) = ((ma * lo / k as f64).max(s1), (ma * hi / k as f64).min(s2));
            if a <= b {
                overlaps.push((if m < 0. { -k } else { k }, a, b));
            }
        }
        let t = if overlaps.is_empty() { format!("no other order puts light of {} to {} nm on the detector", fmt(s1), fmt(s2)) } else { overlaps.iter().map(|o| format!("order {} puts {} to {} nm on the detector", o.0, d2(o.1), d2(o.2))).collect::<Vec<_>>().join("; ") };
        items.push(Item::tagged("INFO", &format!("order overlap for the source {} to {} nm", fmt(s1), fmt(s2)), V::Pass, t));
    }
    if overlap_none {
        let t = if overlaps.is_empty() { "no other order puts light of the source band on the detector".to_string() } else { format!("{} other order(s) put light of the source band on the detector: filter it, or change the layout", overlaps.len()) };
        items.push(Item::new("order overlap none", if overlaps.is_empty() { V::Pass } else { V::Fail }, t));
    }
    if let Some((a, b)) = covers {
        let what = format!("covers {} .. {} nm", fmt(a), fmt(b));
        let ok = Op::Le.holds(lo, a) && Op::Ge.holds(hi, b);
        items.push(Item::new(&what, if ok { V::Pass } else { V::Fail }, format!("the detector gives {} to {} nm (margin {} nm at the short end, {} nm at the long end); ideal geometry", d2(lo), d2(hi), d2(a - lo), d2(hi - b))));
    }
    if let Some(l) = res_lim {
        let what = format!("resolution <= {} nm", fmt(l));
        if Op::Le.holds(best, l) {
            items.push(Item::nc(&what, format!("the best case, {} nm, is within the limit, but the real resolution is worse than the best case (aberrations, diffraction and the blur of the detector are left out): it cannot be shown to hold", d3(best))));
        } else {
            items.push(Item::new(&what, V::Fail, format!("even the best case, {} nm, is wider than the limit (margin {} nm)", d3(best), d3(l - best))));
        }
    }
    let notes = vec!["ideal geometry: a flat detector square to the camera axis, no vignetting, no aberration; the sign convention is that of wave grating".to_string()];
    finish("wave spectrometer: layout of a grating spectrometer", &notes, &items, cli.json)
}
