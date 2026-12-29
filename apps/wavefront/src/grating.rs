//! `wave grating reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 2 [, focal length 200 mm]` (row 83, Partly):
//! the angles, the orders that exist, the Littrow angle and the dispersion of a diffraction grating.
//!
//! Sign convention (stated, and the one in the answer): all angles are measured from the grating normal, signed, and counted in the
//! same rotational sense for the incident and the diffracted beam. Reflection: sin(theta_m) = m lambda / d - sin(theta_i), so the zero
//! order is the mirror beam at -theta_i, and Littrow (the beam goes back along the incident one) is theta_m = theta_i, m lambda = 2 d sin(theta_i).
//! Transmission: sin(theta_m) = m lambda / d + sin(theta_i), the zero order is the straight beam at +theta_i. An order exists when
//! |sin(theta_m)| is below 1; at 1 it grazes the surface and is not counted. Angular dispersion d theta / d lambda = m / (d cos theta_m).
//! EFFICIENCY IS NOT WORKED OUT: it needs a measured or given table, or the scalar formula for a stated blaze or lamellar profile (valid only
//! for a period of at least about 10 wavelengths), and neither is in this program. A limit on efficiency is Not checked. The row is Partly.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave grating: angles, orders, Littrow angle and dispersion of a diffraction grating (efficiency is not worked out)

usage:
  wave grating reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 2 [, focal length 200 mm] [--json]
  wave grating transmission, lines 600 per mm, wavelength 633 nm, incidence 0 deg, order 1
  wave grating reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 1, efficiency >= 50 %   (Not checked: see below)

Reflection or transmission is typed, never assumed. The period (nm, um, mm) or the lines (per mm) is typed; so are the wavelength,
the incidence angle (from the normal, signed, |angle| below 90) and the order (a whole number, negative allowed).
Sign convention: angles are measured from the grating normal, signed, in the same rotational sense for both beams.
  reflection    sin(theta_m) = m wavelength / period - sin(theta_i)      zero order at -theta_i; Littrow: theta_m = theta_i
  transmission  sin(theta_m) = m wavelength / period + sin(theta_i)      zero order at +theta_i (straight on)
An order exists when |sin(theta_m)| is below 1 (at 1 it grazes the surface and is not counted). The orders that exist are listed. The
asked order PASSes when it exists and FAILs with its margin (1 - |sin|) when it does not. Littrow angle (reflection) for that order,
angular dispersion m / (period cos(theta_m)) and, with a focal length, the linear dispersion in mm per nm.
Efficiency is NOT worked out: it needs a measured or given table, or the scalar formula for a stated blaze or lamellar profile (valid
for a period of at least about 10 wavelengths), and neither is in this program. A limit on efficiency is Not checked. This row is Partly.

exit codes: 0 held, 2 a line that cannot be read, 3 the order does not exist, 5 not checked
";

fn asin_deg(s: f64) -> f64 {
    s.clamp(-1., 1.).asin().to_degrees()
}

fn len_nm(v: f64, u: &str, what: &str) -> Result<f64, String> {
    match u.to_lowercase().as_str() {
        "nm" => Ok(v),
        "um" | "µm" | "μm" => Ok(v * 1e3),
        "mm" => Ok(v * 1e6),
        _ => Err(format!("{what} is in nm, um or mm")),
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("grating", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("grating needs one line of inputs; see: wave grating --help");
    }
    let (mut refl, mut d, mut wl, mut inc, mut ord, mut focal, mut eff) = (None, None, None, None, None, None, None::<String>);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let mut put = |slot: &mut Option<f64>, v: f64, name: &str| -> Result<(), String> {
            if slot.replace(v).is_some() {
                return Err(format!("{name} is given twice"));
            }
            Ok(())
        };
        let r: Result<(), String> = if low == "reflection" || low == "transmission" {
            if refl.replace(low == "reflection").is_some() {
                Err("reflection or transmission is given twice".into())
            } else {
                Ok(())
            }
        } else if low.starts_with("efficiency") {
            eff = Some(c.to_string());
            Ok(())
        } else {
            let (name, rest) = if low.starts_with("period") {
                ("period", 6)
            } else if low.starts_with("lines") {
                ("lines", 5)
            } else if low.starts_with("wavelength") {
                ("wavelength", 10)
            } else if low.starts_with("incidence") {
                ("incidence", 9)
            } else if low.starts_with("order") {
                ("order", 5)
            } else if low.starts_with("focal length") {
                ("focal length", 12)
            } else {
                return bad(&format!("\"{c}\" is not an input of grating: reflection or transmission, period or lines, wavelength, incidence, order, focal length, efficiency >= .."));
            };
            match number_and_unit(c.get(rest..).unwrap_or("")) {
                None => Err(format!("\"{c}\": {name} needs a number")),
                Some((v, u)) => match name {
                    "period" => len_nm(v, &u, "the period").and_then(|x| if x > 0. { put(&mut d, x, "period / lines") } else { Err("the period is above 0".into()) }),
                    "lines" => {
                        if matches!(u.to_lowercase().replace(' ', "").as_str(), "permm" | "/mm" | "lines/mm") && v > 0. {
                            put(&mut d, 1e6 / v, "period / lines")
                        } else {
                            Err(format!("\"{c}\": the lines are written lines 600 per mm (above 0)"))
                        }
                    }
                    "wavelength" => len_nm(v, &u, "the wavelength").and_then(|x| if x > 0. { put(&mut wl, x, "wavelength") } else { Err("the wavelength is above 0".into()) }),
                    "incidence" => {
                        if matches!(u.as_str(), "deg" | "°") && v.abs() < 90. {
                            put(&mut inc, v, "incidence")
                        } else {
                            Err(format!("\"{c}\": the incidence angle is in deg, from the normal, with |angle| below 90"))
                        }
                    }
                    "order" => {
                        if u.is_empty() && v.fract() == 0. && v.abs() < 1e6 {
                            put(&mut ord, v, "order")
                        } else {
                            Err(format!("\"{c}\": an order is a whole number without a unit"))
                        }
                    }
                    _ => match u.to_lowercase().as_str() {
                        "mm" if v > 0. => put(&mut focal, v, "focal length"),
                        "cm" if v > 0. => put(&mut focal, v * 10., "focal length"),
                        "m" if v > 0. => put(&mut focal, v * 1000., "focal length"),
                        _ => Err(format!("\"{c}\": the focal length is above 0, in mm, cm or m")),
                    },
                },
            }
        };
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let Some(refl) = refl else { return bad("grating needs the word reflection or transmission: it is never assumed") };
    let (Some(d), Some(wl), Some(ti), Some(m)) = (d, wl, inc, ord) else { return bad("grating needs the period (or lines), the wavelength, the incidence angle and the order: nothing is assumed") };
    let sgn = if refl { -1. } else { 1. };
    let si = ti.to_radians().sin();
    let s_of = |k: f64| k * wl / d + sgn * si;
    let mut items = vec![Item::tagged("INFO", "convention", V::Pass, if refl { "reflection: sin(theta_m) = m x wavelength / period - sin(theta_i); angles from the normal, signed, the same sense for both beams; the zero order is at -theta_i".to_string() } else { "transmission: sin(theta_m) = m x wavelength / period + sin(theta_i); angles from the normal, signed, the same sense for both beams; the zero order is straight on, at +theta_i".to_string() })];
    let lo = ((-1. - sgn * si) * d / wl).floor() as i64 - 1;
    let hi = ((1. - sgn * si) * d / wl).ceil() as i64 + 1;
    if hi - lo > 10_000_000 {
        return bad("the period is so many wavelengths that the orders cannot be listed: use a period of fewer than five million wavelengths");
    }
    let mut list: Vec<String> = vec![];
    let mut graze: Vec<String> = vec![];
    for k in lo..=hi {
        let s = s_of(k as f64);
        if s.abs() < 1. - 1e-12 {
            list.push(format!("{k} at {} deg", d2(asin_deg(s))));
        } else if (s.abs() - 1.).abs() <= 1e-12 {
            graze.push(format!("{k}"));
        }
    }
    let shown = if list.len() > 40 { format!("{} orders from {} to {}", list.len(), list[0], list[list.len() - 1]) } else { list.join(", ") };
    items.push(Item::tagged("INFO", "orders that exist", V::Pass, format!("{} ({} in all){}", shown, list.len(), if graze.is_empty() { String::new() } else { format!("; at grazing, not counted: {}", graze.join(", ")) })));
    let s = s_of(m);
    let what = format!("order {} exists", fmt(m));
    if s.abs() < 1. - 1e-12 {
        let tm = asin_deg(s);
        items.push(Item::new(&what, V::Pass, format!("{} at {} deg (sin = {}, margin {})", fmt(m), d2(tm), fmt(s), fmt(1. - s.abs()))));
        let disp = m / (d * tm.to_radians().cos());
        items.push(Item::tagged("INFO", "angular dispersion", V::Pass, format!("m / (period x cos theta) = {} rad/nm = {} deg/nm", fmt(disp), fmt(disp.to_degrees()))));
        if let Some(f) = focal {
            items.push(Item::tagged("INFO", "linear dispersion", V::Pass, format!("{} mm/nm for a focal length of {} mm", fmt(disp * f), fmt(f))));
        }
    } else {
        items.push(Item::new(&what, V::Fail, format!("sin(theta) would be {}, which is {} (margin {})", fmt(s), if s.abs() > 1. + 1e-12 { "beyond 1: the order does not exist" } else { "1: the order grazes the surface and is not counted" }, fmt(1. - s.abs()))));
    }
    if refl {
        let sl = m * wl / (2. * d);
        if sl.abs() < 1. - 1e-12 && sl != 0. {
            items.push(Item::tagged("INFO", "littrow angle", V::Pass, format!("{} deg for order {} at {} nm (m x wavelength = 2 x period x sin theta)", d2(asin_deg(sl)), fmt(m), fmt(wl))));
        } else {
            items.push(Item::tagged("INFO", "littrow angle", V::Pass, format!("none for order {} at {} nm: sin theta would be {} (a Littrow beam needs an order other than 0 and a value between -1 and 1)", fmt(m), fmt(wl), fmt(sl))));
        }
    } else {
        items.push(Item::tagged("INFO", "littrow angle", V::Pass, "not given for a transmission grating".to_string()));
    }
    if let Some(e) = eff {
        items.push(Item::nc(&e, "efficiency is not worked out: it needs a measured or given table, or the scalar formula for a stated blaze or lamellar profile (valid for a period of at least about 10 wavelengths); neither is in this program".into()));
    }
    let notes = vec![
        "efficiency is not in this command: for it you need the table of the maker or a measurement".to_string(),
        format!("the period is {} wavelengths; the scalar theory of efficiency would need at least about 10", fmt(d / wl)),
    ];
    finish("wave grating: orders and angles of a diffraction grating", &notes, &items, cli.json)
}
