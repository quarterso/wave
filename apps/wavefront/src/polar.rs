//! `wave sum polarisation, ...`: light through a chain of polarising parts, with Stokes vectors and Mueller matrices.
//! `wave sum retarder, ...`: how thick a waveplate is, and what is left of it when it is not quite right.
//!
//! The four numbers of Stokes: all the light; along x less along y; along +45 less along -45 degrees; right less left circular.
//! Angles turn from x to y, looking towards the source. Right circular turns clockwise so seen (Hecht, Optics). The fast axis of
//! a retarder lies at its angle, and what is polarised along it comes out first.
//! For light that is wholly polarised the same state is told as a Jones vector: the two amplitudes and the phase between them.

use std::f64::consts::PI;

use super::fmt;
use super::optics::{input, measure, Dim, Out};
use super::sums::{Cells, Done};

pub const HELP: &str = "  polarisation, light linear 0 deg, polariser 45 deg, retarder 90 deg at 20 deg, rotator 10 deg, depolariser 5 %
         [, transmission >= 40 %]        the parts in the order in which the light meets them
      transmission, degree of polarisation, azimuth, ellipticity, s1, s2, s3; wholly polarised: amplitude x, amplitude y,
      phase of y before x (the Jones vector)
      light is: linear 0 deg, unpolarised, right circular, left circular, or stokes 1 0.2 0 0.5
      polariser 45 deg extinction 1000 lets 1/1000 of the crossed light through; without it the polariser is perfect
  retarder, quarter, wavelength 633 nm, birefringence 0.00902, thickness 17.5 um, thickness tolerance 0.1 um
         (or half; order 0 in place of thickness finds it) [, second wavelength 650 nm, second birefringence 0.009]
  retarder, half, retardance 178 deg, retardance tolerance 1 deg [, leakage <= 0.1 %]        one that was measured
      retardance, retardance error (the worst within the tolerance), thickness, thickness for 1 degree
      quarter: min over max (linear light at 45 deg, behind a turning polariser; 100 % is circular)
      half: leakage (what gets through a polariser that should be crossed)
";

type M = [[f64; 4]; 4];

fn mul(a: &M, b: &M) -> M {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..4).map(|k| a[i][k] * b[k][j]).sum()))
}

/// A part at an angle: the frame is turned to it, and back.
fn turned(m: &M, angle: f64) -> M {
    mul(&mul(&rotator(angle), m), &rotator(-angle))
}

/// Turns every linear state by `a`.
fn rotator(a: f64) -> M {
    let (s, c) = (2. * a).sin_cos();
    [[1., 0., 0., 0.], [0., c, -s, 0.], [0., s, c, 0.], [0., 0., 0., 1.]]
}

fn polariser(crossed: f64) -> M {
    let (p, m, r) = ((1. + crossed) / 2., (1. - crossed) / 2., crossed.sqrt());
    [[p, m, 0., 0.], [m, p, 0., 0.], [0., 0., r, 0.], [0., 0., 0., r]]
}

/// Fast axis along x.
fn retards(d: f64) -> M {
    let (s, c) = d.sin_cos();
    [[1., 0., 0., 0.], [0., 1., 0., 0.], [0., 0., c, s], [0., 0., -s, c]]
}

fn angle(cell: &str, text: &str) -> Result<f64, String> {
    let (n, v, u) = input(text).ok_or_else(|| format!("\"{cell}\" needs an angle, such as 45 deg"))?;
    if !n.is_empty() {
        return Err(format!("\"{cell}\" is not understood at \"{n}\""));
    }
    measure(cell, v, &u, Dim::Angle)
}

fn state(cell: &str) -> Result<[f64; 4], String> {
    let rest = cell.get(5..).unwrap_or("").trim().to_lowercase();
    Ok(match rest.as_str() {
        "unpolarised" | "unpolarized" => [1., 0., 0., 0.],
        "right circular" => [1., 0., 0., 1.],
        "left circular" => [1., 0., 0., -1.],
        r if r.starts_with("linear") => {
            let (s, c) = (2. * angle(cell, r[6..].trim())?).sin_cos();
            [1., c, s, 0.]
        }
        r if r.starts_with("stokes") => {
            let v: Vec<f64> = r[6..].split_whitespace().map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite())).collect::<Option<_>>().ok_or_else(|| format!("\"{cell}\" should read: light stokes and four numbers"))?;
            let [a, b, c, d] = v[..] else { return Err(format!("\"{cell}\" has {} numbers, 4 are needed", v.len())) };
            if a <= 0. || (b * b + c * c + d * d).sqrt() > a * (1. + 1e-9) {
                return Err("no light has these Stokes numbers: the first is above 0 and at least as large as the other three together (their root sum square)".into());
            }
            [a, b, c, d]
        }
        _ => return Err(format!("\"{cell}\" is not a state of light: linear 0 deg, unpolarised, right circular, left circular, or stokes and four numbers")),
    })
}

fn part(cell: &str) -> Result<M, String> {
    let low = cell.to_lowercase();
    let (word, rest) = low.split_once(char::is_whitespace).unwrap_or((low.as_str(), ""));
    Ok(match word {
        "polariser" | "polarizer" => {
            let (a, ext) = rest.split_once("extinction").map_or((rest, None), |(a, e)| (a, Some(e.trim())));
            let crossed = match ext {
                None => 0.,
                Some(e) => 1. / e.trim_end_matches(":1").trim().parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 1.).ok_or_else(|| format!("\"{cell}\": extinction is a number of 1 or more, such as extinction 1000"))?,
            };
            turned(&polariser(crossed), angle(cell, a)?)
        }
        "retarder" => {
            let (d, a) = rest.split_once(" at ").ok_or_else(|| format!("\"{cell}\" should read: retarder 90 deg at 20 deg, the retardance and where its fast axis lies"))?;
            turned(&retards(angle(cell, d)?), angle(cell, a)?)
        }
        "rotator" => rotator(angle(cell, rest)?),
        "depolariser" | "depolarizer" => {
            let (n, v, u) = input(rest).ok_or_else(|| format!("\"{cell}\" should read: depolariser 5 %"))?;
            let p = measure(word, v, &u, Dim::Percent)? / 100.;
            if !n.is_empty() || !(0. ..=1.).contains(&p) {
                return Err(format!("\"{cell}\": a depolariser takes 0 to 100 %"));
            }
            let k = 1. - p;
            [[1., 0., 0., 0.], [0., k, 0., 0.], [0., 0., k, 0.], [0., 0., 0., k]]
        }
        _ => return Err(format!("\"{cell}\" is not a part: polariser, retarder, rotator or depolariser")),
    })
}

pub(crate) fn chain(cells: &[&str]) -> Result<Done, String> {
    let Some((first, parts)) = cells.split_first().filter(|c| c.0.to_lowercase().starts_with("light")) else {
        return Err("polarisation starts with the light, such as: light linear 0 deg".into());
    };
    if parts.is_empty() {
        return Err("no part behind the light: add a polariser, retarder, rotator or depolariser".into());
    }
    let s0 = state(first)?;
    let mut all = rotator(0.);
    for p in parts {
        all = mul(&part(p)?, &all);
    }
    let s: [f64; 4] = std::array::from_fn(|i| (0..4).map(|k| all[i][k] * s0[k]).sum());
    let through = (s[0] / s0[0]).max(0.);
    let mut outs = vec![Out::ok("transmission", through * 100., Dim::Percent, "%")];
    let dark = "no light is left behind the chain";
    let n: Option<[f64; 3]> = (through > 1e-12).then(|| std::array::from_fn(|i| s[i + 1] / s[0]));
    let dop = n.map(|n| n.iter().map(|x| x * x).sum::<f64>().sqrt());
    let mut push = |name, v: Result<f64, &str>, d, show| outs.push(match v { Ok(v) => Out::ok(name, v, d, show), Err(why) => Out::none(name, why, d, show) });
    push("degree of polarisation", dop.map(|d| d * 100.).ok_or(dark), Dim::Percent, "%");
    let lin = n.map(|n| n[0].hypot(n[1]));
    push("azimuth", match (n, lin) { (Some(n), Some(l)) if l > 1e-9 => Ok(n[1].atan2(n[0]) / 2.), (None, _) => Err(dark), _ => Err("no direction stands out: the light is circular or unpolarised") }, Dim::Angle, "deg");
    push("ellipticity", match (n, dop) { (Some(n), Some(d)) if d > 1e-9 => Ok((n[2] / d).clamp(-1., 1.).asin() / 2.), (None, _) => Err(dark), _ => Err("the light is unpolarised") }, Dim::Angle, "deg");
    for (i, name) in ["s1", "s2", "s3"].into_iter().enumerate() {
        push(name, n.map(|n| n[i]).ok_or(dark), Dim::Plain, "");
    }
    let whole = dop.is_some_and(|d| d > 1. - 1e-9);
    let not = if n.is_none() { dark } else { "the light is only partly polarised, and a Jones vector is for light that is wholly polarised" };
    let (ax, ay) = n.map_or((0., 0.), |n| (((1. + n[0]) / 2.).max(0.).sqrt(), ((1. - n[0]) / 2.).max(0.).sqrt()));
    push("amplitude x", if whole { Ok(ax) } else { Err(not) }, Dim::Plain, "");
    push("amplitude y", if whole { Ok(ay) } else { Err(not) }, Dim::Plain, "");
    push("phase of y before x", match n { Some(n) if whole && ax.min(ay) > 1e-5 => Ok(n[2].atan2(n[1])), Some(_) if whole => Err("the light lies along one axis"), _ => Err(not) }, Dim::Angle, "deg");
    let rows: Vec<String> = all.iter().map(|r| r.iter().map(|x| format!("{:.4}", if x.abs() < 5e-5 { 0. } else { *x })).collect::<Vec<_>>().join(" ")).collect();
    let notes = vec![
        format!("Mueller matrix of the whole chain: [{}].", rows.join("; ")),
        "Angles turn from x to y, looking towards the source. Ellipticity goes from -45 deg (left circular) over 0 (linear) to 45 deg (right circular). The azimuth is given from -90 to 90 deg.".into(),
        "Parts are thin and lose nothing by reflection. Light that comes back between them, and other wavelengths than the one the retardances are for, are not covered.".into(),
    ];
    Ok(Done { outs, notes, sources: vec![] })
}

/// How far a retardance in degrees is from the nearest one that does the job: 90, 270, ... for a quarter, 180, 540, ... for a half.
fn off(deg: f64, quarter: bool) -> f64 {
    let (first, step) = if quarter { (90., 180.) } else { (180., 360.) };
    (deg - first - step * ((deg - first) / step).round()).abs()
}

pub(crate) fn retarder(cells: &[&str]) -> Result<Done, String> {
    let is = |c: &str, w: &str| c.eq_ignore_ascii_case(w);
    let (q, h) = (cells.iter().filter(|c| is(c, "quarter")).count(), cells.iter().filter(|c| is(c, "half")).count());
    if q + h != 1 {
        return Err("retarder needs quarter or half: what the plate is for".into());
    }
    let quarter = q == 1;
    let numbers: Vec<&str> = cells.iter().copied().filter(|c| !is(c, "quarter") && !is(c, "half")).collect();
    let c = Cells::read("retarder", &["wavelength", "birefringence", "thickness", "thickness tolerance", "order", "second wavelength", "second birefringence", "retardance", "retardance tolerance"], &numbers)?;
    let (goal, limit) = if quarter { (0.25, 90.) } else { (0.5, 180.) };
    let mut outs = vec![];
    let mut notes = vec![];
    let (deg, tol) = if c.has("retardance") {
        if let Some(n) = ["wavelength", "birefringence", "thickness", "thickness tolerance", "order", "second wavelength", "second birefringence"].iter().find(|n| c.has(n)) {
            return Err(format!("a retardance that was measured stands alone: leave {n} out"));
        }
        (c.above("retardance", Dim::Angle)?.to_degrees(), c.from_zero("retardance tolerance", Dim::Angle)?.to_degrees())
    } else {
        let (w, b) = (c.above("wavelength", Dim::Length)?, c.must("birefringence", Dim::Plain)?.abs());
        if !(1e-6..=1.).contains(&b) {
            return Err("birefringence is the difference of the two indices, above 0 and below 1: 0.009 for quartz, about".into());
        }
        let per = 360. * b / w;
        let t = match (c.has("thickness"), c.has("order")) {
            (true, false) => c.above("thickness", Dim::Length)?,
            (false, true) => {
                let m = c.from_zero("order", Dim::Plain)?;
                if m.fract() != 0. {
                    return Err("order is a whole number, 0 for the thinnest plate".into());
                }
                (m + goal) * w / b
            }
            _ => return Err("retarder needs thickness, or order (0 for the thinnest plate) to find it".into()),
        };
        let tol = c.from_zero("thickness tolerance", Dim::Length)?;
        if tol >= t {
            return Err("the thickness tolerance is as large as the thickness".into());
        }
        outs.push(Out::ok("thickness", t, Dim::Length, "um"));
        outs.push(Out::ok("thickness for 1 degree", 1. / per, Dim::Length, "um"));
        match (c.has("second wavelength"), c.has("second birefringence")) {
            (false, false) => {}
            (true, true) => {
                let (w2, b2) = (c.above("second wavelength", Dim::Length)?, c.must("second birefringence", Dim::Plain)?.abs());
                let e = (off(360. * b2 * t / w2, quarter) + 360. * b2 * tol / w2).min(limit);
                outs.push(Out::ok("error at second wavelength", e.to_radians(), Dim::Angle, "deg"));
            }
            _ => return Err("a second wavelength needs its second birefringence, and the other way round: it is not the same at every wavelength".into()),
        }
        (per * t, per * tol)
    };
    let e = (off(deg, quarter) + tol).min(limit);
    outs.push(Out::ok("retardance", deg.to_radians(), Dim::Angle, "deg"));
    outs.push(Out::ok("retardance error", e.to_radians(), Dim::Angle, "deg"));
    let r = e * PI / 180.;
    if quarter {
        outs.push(Out::ok("min over max", (1. - r.sin()) / (1. + r.sin()) * 100., Dim::Percent, "%"));
        if ((deg - 90.) / 180.).round().rem_euclid(2.) == 1. {
            notes.push("The nearest one is three quarters of a wave (270 deg): it makes circular light too, turning the other way.".into());
        }
    } else {
        outs.push(Out::ok("leakage", (r / 2.).sin().powi(2) * 100., Dim::Percent, "%"));
    }
    let order = (deg / 360. + 1e-9).floor();
    notes.push(format!("The plate is of order {}: {} waves. A plate of a higher order changes faster with wavelength, temperature and tilt.", fmt(order), fmt(deg / 360.)));
    notes.push("The error is the worst within the tolerance. The light goes straight through, and the axis lies where it should. The birefringence is taken as typed, for this wavelength and temperature.".into());
    Ok(Done { outs, notes, sources: vec![] })
}
