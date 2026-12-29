//! `wave sum radius, ...`: the radius of curvature of a surface from what an instrument shows, and how far off it can be.
//!
//! Spherometer. A ring (or the circle through its feet) of radius r stands on the surface, and the middle is h higher or lower:
//! R = (r^2 + h^2) / (2 h). Feet that are balls of radius b touch beside their middle: R is b smaller on a convex surface and b
//! larger on a concave one, since the middles of the balls lie on a sphere of radius R + b or R - b.
//! Interferometer. The surface is moved from the focus of the lens (cat's eye) to where the light meets it square (confocal).
//! The way between them is R.
//! Test plate. N fringes of light with the wavelength w are a gap of N w / 2 at the edge of the aperture D. The sag of the plate,
//! R - sqrt(R^2 - D^2 / 4), and that gap give the radius of the surface. One fringe is half a wavelength (Newton's rings).

use super::optics::{Dim, Out};
use super::sums::{Cells, Done};

/// Whether a radius is written as that of a flat surface: inf, infinity or flat, also plano and plane, in any case. A sign in front
/// and a unit of length behind it say nothing more. Every file and line that takes a radius asks here.
pub(crate) fn is_flat(text: &str) -> bool {
    let t = text.trim().to_lowercase();
    let t = t.trim_start_matches(['-', '+']).trim_start();
    let word = match t.split_once(char::is_whitespace) {
        Some((word, behind)) if super::unit(behind.trim()).is_some_and(|u| u.0 == super::Dim::Length) => word,
        _ => t,
    };
    matches!(word, "inf" | "infinity" | "\u{221e}" | "flat" | "plano" | "plane")
}

pub const HELP: &str = "  radius, spherometer, convex, ring radius 20 mm, sag 0.5 mm, ball diameter 0 mm, ring error 0.005 mm, sag error 0.002 mm
         [, nominal 400 mm] [, deviation <= 1 %]        (or concave; ball diameter 0 mm is a ring with a sharp edge)
  radius, interferometer, cat eye 10 mm, confocal 410.2 mm, position error 0.01 mm [, nominal 400 mm]
  radius, test plate, plate radius 100 mm, aperture 40 mm, fringes 3, wavelength 546 nm
      radius, least radius, largest radius, and with nominal: deviation (the farthest the radius can be from it)
      The errors are the most that a reading can be off, plus or minus. Type 0 mm for one that you leave out.
      A limit on radius has to hold for the least and the largest radius too, or it is Not checked.
      test plate gives radius difference: how far the surface can be from the plate, to either side.
";

/// The radius of a ball that a ring of radius `r` stands on with the sag `h`; `b` is the radius of its feet.
pub fn spherometer(r: f64, h: f64, b: f64, convex: bool) -> f64 {
    (r * r + h * h) / (2. * h) + if convex { -b } else { b }
}

/// How far the radius of a surface is from that of its test plate, when the gap at the edge is `gap`.
pub fn from_plate(plate: f64, aperture: f64, gap: f64) -> f64 {
    let half = aperture / 2.;
    let sag = half * half / (plate + (plate * plate - half * half).sqrt());
    let other = |s: f64| (half * half + s * s) / (2. * s) - plate;
    if gap >= sag { f64::INFINITY } else { other(sag - gap).abs().max(other(sag + gap).abs()) }
}

pub(crate) fn radius(cells: &[&str]) -> Result<Done, String> {
    let word = |w: &str| cells.iter().filter(|c| c.eq_ignore_ascii_case(w)).count();
    let ways = [word("spherometer"), word("interferometer"), word("test plate")];
    let numbers: Vec<&str> = cells.iter().copied().filter(|c| !["spherometer", "interferometer", "test plate", "convex", "concave"].iter().any(|w| c.eq_ignore_ascii_case(w))).collect();
    let (convex, concave) = (word("convex"), word("concave"));
    if ways.iter().sum::<usize>() != 1 {
        return Err("radius needs one of: spherometer, interferometer, test plate".into());
    }
    if ways[0] == 0 && convex + concave > 0 {
        return Err("convex and concave are for a spherometer only".into());
    }
    let mut notes = vec![];
    let (value, least, most, c) = if ways[0] == 1 {
        if convex + concave != 1 {
            return Err("a spherometer needs convex or concave: the balls of its feet count one way or the other".into());
        }
        let c = Cells::read("spherometer", &["ring radius", "sag", "ball diameter", "ring error", "sag error", "nominal"], &numbers)?;
        let (r, h) = (c.above("ring radius", Dim::Length)?, c.above("sag", Dim::Length)?);
        let b = c.from_zero("ball diameter", Dim::Length)? / 2.;
        let (dr, dh) = (c.from_zero("ring error", Dim::Length)?, c.from_zero("sag error", Dim::Length)?);
        if h + dh > r - dr {
            return Err("the sag is larger than the ring radius: no ball fits, check the two numbers and their units".into());
        }
        if dh >= h {
            return Err("the sag error is as large as the sag: this says nothing about the radius. Take a larger ring".into());
        }
        // Below the half ball the radius falls with the sag and rises with the ring, so its ends are at the ends of both.
        let at = |r, h| spherometer(r, h, b, convex == 1);
        let (v, lo, hi) = (at(r, h), at(r - dr, h + dh), at(r + dr, h - dh));
        if lo <= 0. {
            return Err("the balls are larger than the surface they would stand on: check ball diameter".into());
        }
        notes.push(format!("R = (ring^2 + sag^2) / (2 sag){}.", if b == 0. { ", with a sharp ring" } else if convex == 1 { ", less the radius of a ball" } else { ", and the radius of a ball more" }));
        (v, lo, hi, c)
    } else if ways[1] == 1 {
        let c = Cells::read("interferometer", &["cat eye", "confocal", "position error", "nominal"], &numbers)?;
        let way = (c.must("confocal", Dim::Length)? - c.must("cat eye", Dim::Length)?).abs();
        let e = 2. * c.from_zero("position error", Dim::Length)?;
        if way <= e {
            return Err("the two positions are no farther apart than their error: no radius can be told".into());
        }
        notes.push("The radius is the way from the cat's eye to the confocal position. Both positions can be off by the position error, one to each side. A slide that is not in line with the light adds an error that is not in here.".into());
        (way, way - e, way + e, c)
    } else {
        let c = Cells::read("test plate", &["plate radius", "aperture", "fringes", "wavelength"], &numbers)?;
        let (plate, d) = (c.above("plate radius", Dim::Length)?, c.above("aperture", Dim::Length)?);
        let (n, w) = (c.from_zero("fringes", Dim::Plain)?, c.above("wavelength", Dim::Length)?);
        if d > 2. * plate {
            return Err("the aperture is wider than a ball of the plate radius".into());
        }
        let off = from_plate(plate, d, n * w / 2.);
        let why = "so many fringes would make the surface flat or turn it over: a test plate is for a few fringes";
        let outs = vec![
            if off.is_finite() { Out::ok("radius difference", off, Dim::Length, "um") } else { Out::none("radius difference", why, Dim::Length, "um") },
            if off.is_finite() { Out::ok("difference in percent", off / plate * 100., Dim::Percent, "%") } else { Out::none("difference in percent", why, Dim::Percent, "%") },
        ];
        notes.push("The fringes do not say to which side the radius is off: press on the edge and see whether the rings move in or out. The larger of the two differences is given.".into());
        notes.push("The radius of the plate itself is taken as typed. Rings that are not round are irregularity, and that is not in here.".into());
        return Ok(Done { outs, notes, sources: vec![] });
    };
    let mut outs = vec![Out::ok("radius", value, Dim::Length, "mm"), Out::ok("least radius", least, Dim::Length, "mm"), Out::ok("largest radius", most, Dim::Length, "mm")];
    if c.has("nominal") {
        let n = c.above("nominal", Dim::Length)?;
        outs.push(Out::ok("deviation", (least - n).abs().max((most - n).abs()) / n * 100., Dim::Percent, "%"));
        notes.push("Deviation is the farthest that the radius can be from the nominal one, with every error on its bad side.".into());
    }
    Ok(Done { outs, notes, sources: vec![] })
}
