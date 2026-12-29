//! `wave sum light, ...`: watts and lumens, and what they become over a cone, a distance and the size of a source.
//!
//! What the eye sees of a watt: K = 683.002 lm/W times V, the curve of the light-adapted eye (CIE 1924). For one wavelength V is
//! read from the curve; for a spectrum it is the mean of V over the power. In between:
//!   flux = intensity x solid angle, 2 pi (1 - cos(cone / 2)) for a cone that is filled evenly
//!   illuminance = intensity / distance^2, in the middle of the beam and square to it
//!   luminance = intensity / area of a round, even source, seen square
//! The curve stands here every 5 nm. Its values are the ones of the tables of the colour-science package (cie-1924 photopic) and,
//! every 10 nm, of HyperPhysics (hyperphysics.gsu.edu, "Luminous Efficacy"): both opened 2026-12-22, and they agree.

use std::f64::consts::PI;

use quarter_report::Source;

use super::cmd::read_text_and_sum;
use super::optics::{input, measure, unit, Dim, Out};
use super::sums::Done;

pub const HELP: &str = "  light, 5 mW, wavelength 532 nm [, cone 30 deg] [, distance 2 m] [, source diameter 1 mm] [, illuminance <= 500 lx]
      starts with one number of light: W, W/sr, W/m2, W/sr/m2, lm, cd, lx or cd/m2 (nit); it gives all the others
      radiant power, radiant intensity, irradiance, radiance, luminous flux, luminous intensity, illuminance, luminance
      From watts to lumens it needs one of: wavelength 532 nm, spectrum LED.csv, efficacy 300 lm/W.
      From flux to intensity it needs cone (the full angle, filled evenly), to lx distance, to cd/m2 source diameter.
      LED.csv has the header wavelength (nm), power and a line for every 10 nm or less, from dark to dark.
";

pub const KM: f64 = 683.002;

/// V from 380 to 780 nm, every 5 nm.
const V: [f64; 81] = [
    3.9e-05, 6.4e-05, 0.00012, 0.000217, 0.000396, 0.00064, 0.00121, 0.00218, 0.004, 0.0073, 0.0116, 0.01684, 0.023, 0.0298, 0.038, 0.048, 0.06, 0.0739, 0.09098, 0.1126, 0.13902, 0.1693, 0.20802, 0.2586, 0.323, 0.4073,
    0.503, 0.6082, 0.71, 0.7932, 0.862, 0.9148501, 0.954, 0.9803, 0.9949501, 1.0, 0.995, 0.9786, 0.952, 0.9154, 0.87, 0.8163, 0.757, 0.6949, 0.631, 0.5668, 0.503, 0.4412, 0.381, 0.321, 0.265, 0.217, 0.175, 0.1382, 0.107,
    0.0816, 0.061, 0.04458, 0.032, 0.0232, 0.017, 0.01192, 0.00821, 0.005723, 0.004102, 0.002929, 0.002091, 0.001484, 0.001047, 0.00074, 0.00052, 0.0003611, 0.0002492, 0.0001719, 0.00012, 8.48e-05, 6e-05, 4.24e-05, 3e-05,
    2.12e-05, 1.499e-05,
];

/// V at a wavelength in nm, 0 outside of 380 to 780 nm. Between two values on a straight line of their logarithms.
pub fn eye(nm: f64) -> f64 {
    let x = (nm - 380.) / 5.;
    if !(0. ..=80.).contains(&x) {
        return 0.;
    }
    let i = (x as usize).min(79);
    let f = x - i as f64;
    (V[i].ln() * (1. - f) + V[i + 1].ln() * f).exp()
}

/// Lumens in a watt of a spectrum: (nm, power). Err: why it cannot be told from this file.
fn of_spectrum(points: &[(f64, f64)]) -> Result<f64, String> {
    let peak = points.iter().map(|p| p.1).fold(0., f64::max);
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return Err("the spectrum has no point".into()) };
    if peak <= 0. {
        return Err("the spectrum is dark everywhere".into());
    }
    if first.1 > 0.02 * peak || last.1 > 0.02 * peak {
        return Err("the spectrum does not begin and end dark (2 % of its peak or less), so some of its power is outside of the file".into());
    }
    let sum = |f: &dyn Fn(&(f64, f64)) -> f64| points.windows(2).map(|w| (w[1].0 - w[0].0) * (f(&w[0]) + f(&w[1])) / 2.).sum::<f64>();
    Ok(KM * sum(&|p| eye(p.0) * p.1) / sum(&|p| p.1))
}

fn read_spectrum(text: &str) -> Result<Vec<(f64, f64)>, String> {
    const SHAPE: &str = "wavelength (nm), power";
    let mut head = false;
    let mut out: Vec<(f64, f64)> = vec![];
    let mut wide = None;
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim().trim_start_matches('\u{feff}').trim();
        if super::is_comment(line) || super::cleared(text, n, line) {
            continue;
        }
        let mut cells: Vec<&str> = line.split(',').map(str::trim).collect();
        super::unpad_rows(&mut cells, 2, &mut wide).map_err(|e| format!("line {n}: {e}"))?;
        let [w, p] = cells[..] else { return Err(format!("line {n}: {} cells found, 2 expected: {SHAPE}", cells.len())) };
        if !head {
            let w = w.to_lowercase();
            if !w.contains("wavelength") || !w.contains("nm") || p.parse::<f64>().is_ok() {
                return Err(format!("line {n}: the header should read: {SHAPE}"));
            }
            head = true;
            continue;
        }
        let num = |c: &str| c.parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("line {n}: \"{c}\" is not a number"));
        let (w, p) = (num(w)?, num(p)?);
        if p < 0. {
            return Err(format!("line {n}: a power is 0 or more; take the dark reading away first and set what is left below 0 to 0"));
        }
        if let Some(l) = out.last() {
            if w <= l.0 {
                return Err(format!("line {n}: the wavelengths have to go up, each only once"));
            }
            if w - l.0 > 10. + 1e-9 {
                return Err(format!("line {n}: the step from {} to {w} nm is wider than 10 nm, too coarse for this curve", l.0));
            }
        }
        if w <= 0. {
            return Err(format!("line {n}: a wavelength is above 0"));
        }
        out.push((w, p));
    }
    if out.len() < 5 {
        return Err(format!("{} points found, 5 or more are needed under the header {SHAPE}", out.len()));
    }
    let at: Vec<f64> = out.iter().map(|p| p.0).collect();
    if let Some(h) = quarter_report::gaps::in_sweep(&at, f64::NEG_INFINITY, f64::INFINITY) {
        return Err(format!("there is no line from {} to {} nm, where one comes every {} nm: the light that was missed there is not known", h.from, h.to, h.usual));
    }
    Ok(out)
}

/// The four places where light is measured: all of it, in a direction, on a surface, of a source.
const RADIANT: [(&str, Dim, &str); 4] = [("radiant power", Dim::Power, "mW"), ("radiant intensity", Dim::RadiantIntensity, "mW/sr"), ("irradiance", Dim::Irradiance, "W/m2"), ("radiance", Dim::Radiance, "W/sr/m2")];
const SEEN: [(&str, Dim, &str); 4] = [("luminous flux", Dim::Flux, "lm"), ("luminous intensity", Dim::Intensity, "cd"), ("illuminance", Dim::Illuminance, "lx"), ("luminance", Dim::Luminance, "cd/m2")];

pub(crate) fn light(cells: &[&str]) -> Result<Done, String> {
    const KNOWN: &str = "wavelength, spectrum, efficacy, cone, distance, source diameter";
    let mut start: Option<(usize, bool, f64)> = None;
    let (mut wl, mut efficacy, mut cone, mut far, mut wide) = (None, None, None, None, None);
    let mut file: Option<&str> = None;
    for cell in cells {
        if let Some(name) = cell.strip_prefix("spectrum ") {
            if file.replace(name.trim()).is_some() {
                return Err("spectrum is given twice".into());
            }
            continue;
        }
        let (n, v, u) = input(cell).ok_or_else(|| format!("\"{cell}\" is not an input of light; it takes a number of light such as 5 mW, and: {KNOWN}"))?;
        let above = |v: f64| if v > 0. { Ok(v) } else { Err(format!("\"{cell}\" has to be above 0")) };
        let again = match n.as_str() {
            "wavelength" => wl.replace(above(measure(&n, v, &u, Dim::Length)?)? * 1e6).is_some(),
            "efficacy" => efficacy.replace(above(measure(&n, v, &u, Dim::Efficacy)?)?).is_some(),
            "cone" => cone.replace(above(measure(&n, v, &u, Dim::Angle)?)?).is_some(),
            "distance" => far.replace(above(measure(&n, v, &u, Dim::Length)?)? / 1000.).is_some(),
            "source diameter" => wide.replace(above(measure(&n, v, &u, Dim::Length)?)? / 1000.).is_some(),
            _ => {
                let dim = unit(&u).map(|d| d.0);
                let at = |t: &[(&str, Dim, &str); 4]| t.iter().position(|q| Some(q.1) == dim);
                let (i, seen) = match (at(&RADIANT), at(&SEEN)) {
                    (Some(i), _) => (i, false),
                    (_, Some(i)) => (i, true),
                    _ => return Err(format!("\"{cell}\" is not a number of light: give it in W, W/sr, W/m2, W/sr/m2, lm, cd, lx or cd/m2")),
                };
                let name = if seen { SEEN[i].0 } else { RADIANT[i].0 };
                if !n.is_empty() && n != name {
                    return Err(format!("\"{n}\" does not fit the unit {u}, which is of {name}"));
                }
                start.replace((i, seen, above(measure(name, v, &u, dim.unwrap_or(Dim::Plain))?)?)).is_some()
            }
        };
        if again {
            return Err(format!("\"{cell}\" is given a second time. Start from one number of light"));
        }
    }
    let (at, seen, value) = start.ok_or("light needs a number to start from, such as 5 mW or 300 lx")?;
    if [wl.is_some(), efficacy.is_some(), file.is_some()].iter().filter(|x| **x).count() > 1 {
        return Err("give one of wavelength, spectrum and efficacy, not several".into());
    }
    if cone.is_some_and(|c| c > 2. * PI * (1. + 1e-12)) {
        return Err("a cone is 360 deg at most, which is light in every direction".into());
    }
    let (mut notes, mut sources) = (vec![], vec![]);
    // Lumens in a watt.
    let k: Result<f64, String> = if let Some(w) = wl {
        if eye(w) == 0. {
            return Err(format!("{w} nm is outside of 380 to 780 nm: the eye sees next to nothing of it, and lumens say nothing there"));
        }
        notes.push(format!("One wavelength, as of a laser: V is {:.4} at {w} nm. An LED or a lamp needs its spectrum.", eye(w)));
        Ok(KM * eye(w))
    } else if let Some(e) = efficacy {
        if e > KM * (1. + 1e-9) {
            return Err("no light gives more than 683 lm/W. An efficacy for the electric power of a lamp is another number".into());
        }
        notes.push("Efficacy is lumens for each watt of light, not of electric power.".into());
        Ok(e)
    } else if let Some(name) = file {
        let (text, sha256) = read_text_and_sum(name)?;
        let points = read_spectrum(&text).map_err(|e| format!("{name}: {e}"))?;
        sources.push(Source { name: name.rsplit(['/', '\\']).next().unwrap_or(name).into(), sha256 });
        if super::may_be_cut(&text) {
            Err(format!("{name} ends without a line end, so it may be cut"))
        } else {
            of_spectrum(&points)
        }
    } else {
        Err("it needs wavelength, spectrum or efficacy".into())
    };
    if let Err(why) = &k {
        notes.push(format!("From watts to lumens and back: {why}."));
    }
    // Everything on the side that was typed first, then the other side by k.
    let angle = cone.map(|c: f64| 2. * PI * (1. - (c / 2.).cos()));
    let area = wide.map(|d: f64| PI * d * d / 4.);
    let near = matches!((far, wide), (Some(f), Some(w)) if f < 5. * w);
    let need = |w: &str| format!("it needs {w}");
    let close = || "the distance is less than 5 times the source: the square of the distance does not hold there".to_string();
    let intensity: Result<f64, String> = match at {
        0 => angle.map(|a| value / a).ok_or_else(|| need("cone")),
        1 => Ok(value),
        2 if near => Err(close()),
        2 => far.map(|d| value * d * d).ok_or_else(|| need("distance")),
        _ => area.map(|a| value * a).ok_or_else(|| need("source diameter")),
    };
    let from = |f: &dyn Fn(f64) -> Result<f64, String>| intensity.clone().and_then(f);
    let mut side = [
        from(&|i| angle.map(|a| i * a).ok_or_else(|| need("cone"))),
        intensity.clone(),
        from(&|i| if near { Err(close()) } else { far.map(|d| i / (d * d)).ok_or_else(|| need("distance")) }),
        from(&|i| area.map(|a| i / a).ok_or_else(|| need("source diameter"))),
    ];
    side[at] = Ok(value);
    let other: Vec<Result<f64, String>> = side.iter().map(|v| match (v, &k) {
        (Err(e), _) | (_, Err(e)) => Err(e.clone()),
        (Ok(v), Ok(k)) => Ok(if seen { v / k } else { v * k }),
    }).collect();
    let (radiant, luminous) = if seen { (other, side.to_vec()) } else { (side.to_vec(), other) };
    let mut outs: Vec<Out> = vec![];
    for (names, values) in [(RADIANT, radiant), (SEEN, luminous)] {
        for ((name, dim, show), v) in names.into_iter().zip(values) {
            outs.push(match v { Ok(v) => Out::ok(name, v, dim, show), Err(why) => Out::none(name, &why, dim, show) });
        }
    }
    outs.push(match k { Ok(k) => Out::ok("efficacy", k, Dim::Efficacy, "lm/W"), Err(why) => Out::none("efficacy", &why, Dim::Efficacy, "lm/W") });
    if cone.is_some() {
        notes.push("The cone is taken as filled evenly and dark outside. A real beam is brighter in its middle.".into());
    }
    if far.is_some() {
        notes.push("Illuminance is in the middle of the beam, on a surface square to it, from a source that is small beside the distance.".into());
    }
    Ok(Done { outs, notes, sources })
}
