//! `wave sum laser, ...`: how far a continuous laser beam stays above the exposure limit of the eye.
//!
//! A wrong number here can blind somebody. So the exposure limit (MPE) and where it is from are typed, never supplied; what
//! the formula does not cover is refused or Not checked; and every answer says that a person has to sign.
//!
//! Formulas, each opened on 2026-12-21:
//! - NOHD = (1/phi) sqrt(4 P / (pi MPE) - a^2): University of Chicago, Office of Research Safety, "Formulas for Calculating
//!   the MPE, NOHD, and NHZ", and A. Augustoni, Sandia report SAND2007-5052, p. 30, which names it as equation B51 of ANSI
//!   Z136.1-2007. Some guides (Trinity College Dublin; miniphysics.com) write (sqrt(4 P / (pi MPE)) - a) / phi, which is
//!   shorter. This is the longer, more careful one.
//! - OD = log10(E / MPE): University of Chicago, the same paper; Sandia p. 23 has it as a ratio of energies.
//! - a and phi are taken where the irradiance is 1/e of its peak, and a 1/e2 value is sqrt(2) times larger: University of
//!   Chicago, the same paper. With the 1/e diameter, 4 P / (pi a^2) is the peak of a Gaussian beam and not its half.
//!
//! The standards themselves (ANSI Z136.1, IEC 60825-1) were not opened.

use std::f64::consts::PI;

use super::fmt;
use super::optics::{input, measure, Dim, Out};
use super::sums::Done;

pub const HELP: &str = "  laser, cw, power 5 W, wavelength 1064 nm, beam diameter 3 mm 1/e2, full divergence 1 mrad 1/e2,
         mpe 50 W/m2 from OUR TABLE [, nohd <= 400 m]
      nohd (nominal ocular hazard distance), irradiance at exit, optical density (of eyewear, at the exit)
      For a continuous beam from 400 to 1400 nm and the unaided eye. You type the exposure limit (MPE) and
      where it is from: Wave has no table of limits. 50 W/m2 above is an example, not a limit to use.
      Say how each width was measured: 1/e or 1/e2 of the peak. Limits are maximums: nohd <= the distance to
      the nearest person, optical density <= what the eyewear has. A laser safety officer has to sign.
";

pub const LAST_WORD: &str = "This is not a laser safety assessment. The exposure limit was typed by a person and not looked up here. A laser safety officer has to check the inputs, the limit and what is not covered, and sign.";

/// Where a width was measured on a Gaussian beam.
#[derive(Clone, Copy)]
enum At {
    E,
    E2,
}

impl At {
    /// The factor to the 1/e width.
    fn to_e(self) -> f64 {
        match self {
            At::E => 1.,
            At::E2 => std::f64::consts::FRAC_1_SQRT_2,
        }
    }
}

/// The distance at which the peak irradiance of a Gaussian beam has fallen to the limit, 0 when it starts below it.
/// Power in W, 1/e diameter in m, full 1/e divergence in rad, limit in W/m2; the result in m. Energy in J against a limit
/// in J/m2 is the same formula.
pub fn hazard_distance(power: f64, a: f64, phi: f64, mpe: f64) -> f64 {
    (4. * power / (PI * mpe) - a * a).max(0.).sqrt() / phi
}

/// Peak irradiance of a Gaussian beam of 1/e diameter `a`.
pub fn peak_irradiance(power: f64, a: f64) -> f64 {
    4. * power / (PI * a * a)
}

/// "beam diameter 3 mm 1/e2" without its last word, and what that word says.
fn width(cell: &str, name: &str) -> Result<(String, Option<At>), String> {
    let mut words: Vec<&str> = cell.split_whitespace().collect();
    let at = match words.last().map(|w| w.to_lowercase()).as_deref() {
        Some("1/e") => Some(At::E),
        Some("1/e2" | "1/e^2" | "1/e²") => Some(At::E2),
        Some(w) if w.contains("fwhm") || w.contains("sigma") || w.contains('σ') || w.contains("1/") || w.contains("13.5") => return Err(format!("{name} is needed at 1/e or 1/e2 of the peak, not \"{w}\"")),
        _ => None,
    };
    if at.is_some() {
        words.pop();
        if words.last().is_some_and(|w| w.eq_ignore_ascii_case("at")) {
            words.pop();
        }
    }
    Ok((words.join(" "), at))
}

/// "mpe 25 W/m2 from IEC 60825-1 table 5": the limit in W/m2, how it was typed, and its source when one is named.
fn limit_of(cell: &str) -> Result<(f64, String, Option<String>), String> {
    // ASCII case only: the bytes stay where they are.
    let low = cell.to_ascii_lowercase();
    let (left, source) = match low.find(" from ").or_else(|| low.strip_suffix(" from").map(str::len)) {
        Some(i) => (&cell[..i], cell.get(i + 6..).unwrap_or("").trim()),
        None => (cell, ""),
    };
    let (n, v, u) = input(left).filter(|i| i.0 == "mpe").ok_or_else(|| format!("\"{cell}\" should read: mpe, a number, W/m2 or mW/cm2, from, and its source"))?;
    if u.to_lowercase().contains('j') {
        return Err("an mpe in joules is a dose, for a pulse or an exposure time; type the limit as an irradiance (W/m2 or mW/cm2) for the exposure time that counts".into());
    }
    let mpe = measure(&n, v, &u, Dim::Irradiance)?;
    if mpe <= 0. {
        return Err("mpe must be above 0".into());
    }
    let named = source.chars().filter(|c| c.is_alphabetic()).count() >= 2;
    Ok((mpe, format!("{} {u}", fmt(v)), named.then(|| source.to_string())))
}

/// Words that say it is another case than the formula is for, with the reason.
fn not_this_case(cell: &str) -> Option<&'static str> {
    let c = cell.to_lowercase();
    let any = |w: &[&str]| w.iter().any(|w| c.contains(w));
    if any(&["puls", "repetition", "prf", "duty", "energy", "switch", "average power", "peak power", "lock"]) {
        Some("a pulsed laser is not covered: its limit depends on one pulse, on the train and on the average, and the average power alone would give a distance that is too short")
    } else if any(&["scan"]) {
        Some("a scanning beam is not covered: its limit depends on how it sweeps over the eye")
    } else if any(&["subtense", "extended", "diffuse", "alpha", "led"]) {
        Some("an extended source is not covered: this is the formula of a point source")
    } else if any(&["lens", "focal", "fibre", "fiber", "aperture na"]) {
        Some("a beam from a fibre or through a lens is not covered: it has formulas of its own")
    } else {
        None
    }
}

pub(crate) fn laser(cells: &[&str]) -> Result<Done, String> {
    const KNOWN: &str = "cw, power, wavelength, beam diameter, full divergence, mpe";
    let mut cw = false;
    let (mut power, mut wl) = (None, None);
    let (mut a, mut phi) = (None, None);
    let mut mpe = None;
    for cell in cells {
        let low = cell.to_lowercase();
        let starts = |w: &str| low.starts_with(w);
        let again = if low == "cw" || low == "continuous wave" {
            std::mem::replace(&mut cw, true)
        } else if starts("mpe") {
            mpe.replace(limit_of(cell)?).is_some()
        } else if let Some(why) = not_this_case(cell) {
            return Err(why.into());
        } else if starts("beam diameter") || starts("full divergence") {
            let (name, dim, slot) = if starts("beam") { ("beam diameter", Dim::Length, &mut a) } else { ("full divergence", Dim::Angle, &mut phi) };
            let (rest, at) = width(cell, name)?;
            let (_, v, u) = input(&rest).filter(|i| i.0 == name).ok_or_else(|| format!("\"{cell}\" should read: {name}, a number, its unit, and 1/e or 1/e2"))?;
            slot.replace((above(name, measure(name, v, &u, dim)?)?, at)).is_some()
        } else if starts("divergence") || starts("half") {
            return Err("give the full divergence, the whole angle of the beam and not half of it: full divergence 1 mrad 1/e2".into());
        } else if starts("beam radius") || starts("waist") {
            return Err("give the beam diameter where the beam leaves the laser: beam diameter 3 mm 1/e2".into());
        } else {
            let (n, v, u) = input(cell).ok_or_else(|| format!("\"{cell}\" is not an input of laser; it takes: {KNOWN}"))?;
            match n.as_str() {
                "power" => power.replace(above(&n, measure(&n, v, &u, Dim::Power)?)?).is_some(),
                "wavelength" => wl.replace(above(&n, measure(&n, v, &u, Dim::Length)?)?).is_some(),
                _ => return Err(format!("\"{n}\" is not an input of laser; it takes: {KNOWN}")),
            }
        };
        if again {
            return Err(format!("\"{cell}\" is given a second time. One beam of one wavelength at a time: several at once add up, and are not covered"));
        }
    }
    let power: f64 = power.ok_or("laser needs power")?;
    let wl: f64 = wl.ok_or("laser needs wavelength: the exposure limit depends on it")?;
    let (a, a_at) = a.ok_or("laser needs beam diameter")?;
    let (phi, phi_at) = phi.ok_or("laser needs full divergence")?;

    // What keeps the numbers from being judged. The beam first, then the limit.
    let mut why: Vec<String> = vec![];
    if !cw {
        why.push("the line does not say cw: this holds for a continuous laser only, and a pulsed one is far more dangerous than its average power says".into());
    }
    if a_at.is_none() || phi_at.is_none() {
        let what = match (a_at, phi_at) { (None, None) => "beam diameter and full divergence do", (None, _) => "beam diameter does", _ => "full divergence does" };
        why.push(format!("{what} not say how the width was measured: add 1/e or 1/e2 (the distance changes by 1.4 between them)"));
    }
    if !(400e-6 * (1. - 1e-9)..=1400e-6 * (1. + 1e-9)).contains(&wl) {
        why.push("the wavelength is outside 400 to 1400 nm, where the limit protects another part of the eye and counts over another opening".into());
    }
    if phi > 0.2 {
        why.push("the full divergence is above 200 mrad: the formula is for narrow beams".into());
    }
    let (a_e, phi_e) = (a * a_at.map_or(1., At::to_e), phi * phi_at.map_or(1., At::to_e));
    // Diameter times divergence of a perfect Gaussian beam, both at 1/e2, is 4 wavelength / pi, and no beam has less
    // (Siegman, M squared). Twice the product at 1/e. A tenth is left for the rounding of a data sheet.
    if a_at.is_some() && phi_at.is_some() && 2. * a_e * phi_e < 0.9 * 4. * wl / PI {
        why.push("no beam is this narrow and this parallel: diameter times divergence is below what diffraction allows. Check the units and the numbers".into());
    }
    let beam = why.join("; ");
    match &mpe {
        None => why.push("no mpe is stated, and Wave never supplies one: add the exposure limit and where it is from (mpe ... W/m2 from ...)".into()),
        Some((_, _, None)) => why.push("the mpe has no source: add from and where the limit is from, such as the table of the standard".into()),
        _ => {}
    }
    let why = why.join("; ");

    let e0 = peak_irradiance(power, a_e / 1000.);
    let names = ("nohd", "irradiance at exit", "optical density");
    let mut outs = vec![];
    let mut notes = vec![];
    if why.is_empty() {
        let (limit, typed, source) = mpe.as_ref().map(|m| (m.0, m.1.as_str(), m.2.as_deref().unwrap_or(""))).unwrap_or((f64::NAN, "", ""));
        let od = (e0 / limit).log10().max(0.);
        outs.push(Out::ok(names.0, hazard_distance(power, a_e / 1000., phi_e, limit) * 1000., Dim::Length, "m"));
        outs.push(Out::ok(names.1, e0, Dim::Irradiance, "W/m2"));
        outs.push(Out::ok(names.2, od, Dim::Plain, ""));
        notes.push(format!("The exposure limit is {typed} from {source}, as typed. It was not looked up here. It counts only for this wavelength and for the exposure time it was read for."));
        if od > 0. {
            notes.push(format!("Eyewear at the exit needs an optical density of {} or more at {} nm (rounded up), and has to survive the beam itself, which this does not say.", od.ceil(), fmt(wl * 1e6)));
        }
    } else {
        outs.push(Out::none(names.0, &why, Dim::Length, "m"));
        outs.push(if beam.is_empty() { Out::ok(names.1, e0, Dim::Irradiance, "W/m2") } else { Out::none(names.1, &beam, Dim::Irradiance, "W/m2") });
        outs.push(Out::none(names.2, &why, Dim::Plain, ""));
    }
    notes.push("Aversion time: a limit for 0.25 s counts on the eye turning away. That does not hold for a beam that cannot be seen (above 700 nm), for staring into it on purpose, or for a person who cannot look away.".into());
    notes.push("Viewing optics: this is for the unaided eye. Binoculars, a telescope or a magnifier collect more light, and the hazard reaches further.".into());
    notes.push("Not covered: pulses, scanning beams, extended sources, several wavelengths at once, beams that are focused or go through more optics, oval beams, hot spots in the beam, reflections, skin and fire.".into());
    notes.push(format!("Not a laser safety assessment: a laser safety officer has to check and sign it. Formula: (1/divergence) sqrt(4 P / (pi MPE) - diameter^2), with both widths at 1/e of the peak{}.", if matches!(a_at, Some(At::E2)) || matches!(phi_at, Some(At::E2)) { " (a 1/e2 width was divided by the root of 2)" } else { "" }));
    Ok(Done { outs, notes, sources: vec![] })
}

fn above(name: &str, v: f64) -> Result<f64, String> {
    if v > 0. { Ok(v) } else { Err(format!("{name} must be above 0")) }
}
