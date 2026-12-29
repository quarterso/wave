//! `wave sum m2 WIDTHS.csv, wavelength 1064 nm`: beam quality from the beam diameter at several planes.
//!
//! The square of the diameter is a parabola along the beam: d(z)^2 = d0^2 + theta^2 (z - z0)^2, and
//! M^2 = pi d0 theta / (4 wavelength). Least squares on the relative deviation, as ISO 11146-1 section 9 recommends. The
//! standard was not opened: this and its layout of the planes (10 or more, about half within one Rayleigh length of the
//! waist, about half beyond two) are quoted in the source of the laserbeamsize package by S. Prahl, module m2_fit
//! (laserbeamsize.readthedocs.io, opened 2026-12-21).

use quarter_report::Source;
use std::f64::consts::PI;

use super::optics::{unit, Dim, Out};
use super::sums::{Cells, Done};
use super::{cmd::read_text_and_sum, fmt, norm, same};

pub const HELP: &str = "  m2 WIDTHS.csv, wavelength 1064 nm [, planes 12] [, m2 <= 1.5]
      m2, waist diameter, waist position, rayleigh range, full divergence, fit residual
      WIDTHS.csv has a header that says the units and how the width was measured, then one plane a line:
          position (mm), d4sigma diameter (um)
          70, 712
      At least one plane within one Rayleigh length of the waist and one beyond two are needed.
      planes is how many the file should hold: a file that lost some of its lines is then Not checked.
      A limit that holds is Not checked when it does not hold with any one plane left out: one wrong width could have made it hold.
      The second column is a d4sigma or 1/e2, diameter or radius. The file is looked for from this folder.
";

/// The beam that fits the planes best. Lengths in the unit of the input, the angle in rad.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub d0: f64,
    pub z0: f64,
    pub theta: f64,
    /// Root mean square of (fitted / measured - 1).
    pub residual: f64,
}

impl Fit {
    pub fn rayleigh(&self) -> f64 {
        self.d0 / self.theta
    }
    pub fn m2(&self, wavelength: f64) -> f64 {
        PI * self.d0 * self.theta / (4. * wavelength)
    }
}

/// Fits planes (position, diameter). Needs three different positions.
pub fn fit(planes: &[(f64, f64)]) -> Result<Fit, &'static str> {
    const FLAT: &str = "the planes do not determine a curve: they are too few or too close together";
    let n = planes.len() as f64;
    // Positions around their middle and diameters against the largest: far from the laser z^2 is huge beside its changes.
    let mid = planes.iter().map(|p| p.0 / n).sum::<f64>();
    let far = planes.iter().map(|p| (p.0 - mid).abs()).fold(0., f64::max);
    let wide = planes.iter().map(|p| p.1).fold(0., f64::max);
    if planes.len() < 3 || !far.is_normal() || !wide.is_normal() {
        return Err(FLAT);
    }
    let at: Vec<(f64, f64)> = planes.iter().map(|p| ((p.0 - mid) / far, (p.1 / wide).powi(2))).collect();
    // (a + b t + c t^2) / y should be 1 at every plane: the normal equations, solved by elimination with a pivot.
    let mut m = [[0.; 4]; 3];
    for (t, y) in &at {
        let row = [1. / y, t / y, t * t / y];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            m[i][3] += row[i];
        }
    }
    let size = m.iter().flatten().fold(0_f64, |s, x| s.max(x.abs()));
    for i in 0..3 {
        let p = (i..3).max_by(|a, b| m[*a][i].abs().total_cmp(&m[*b][i].abs())).unwrap_or(i);
        m.swap(i, p);
        let lead = m[i];
        if lead[i].is_nan() || lead[i].abs() <= 1e-13 * size {
            return Err(FLAT);
        }
        for (k, row) in m.iter_mut().enumerate() {
            if k != i {
                let f = row[i] / lead[i];
                for (x, l) in row.iter_mut().zip(lead) {
                    *x -= f * l;
                }
            }
        }
    }
    let [a, b, c] = [m[0][3] / m[0][0], m[1][3] / m[1][1], m[2][3] / m[2][2]];
    if c.is_nan() || c <= 0. {
        return Err("the curve through the squared widths opens downwards or is flat: this is no beam with a waist. Check the numbers and the unit of each column");
    }
    let low = a - b * b / (4. * c);
    if low.is_nan() || low <= 0. {
        return Err("the curve through the squared widths goes below zero: the waist is not determined by these planes");
    }
    let off = at.iter().map(|(t, y)| (((a + b * t + c * t * t).max(0.) / y).sqrt() - 1.).powi(2)).sum::<f64>();
    Ok(Fit { d0: low.sqrt() * wide, z0: mid - b / (2. * c) * far, theta: c.sqrt() * wide / far, residual: (off / n).sqrt() })
}

/// The planes in mm, and whether the widths are second moments (d4sigma).
fn planes(text: &str) -> Result<(Vec<(f64, f64)>, bool), String> {
    const SHAPE: &str = "position (mm), d4sigma diameter (um)";
    let mut head: Option<(f64, f64, bool)> = None;
    let mut wide = None;
    let mut out = vec![];
    for (i, raw) in text.lines().enumerate() {
        let n = i + 1;
        let line = raw.trim().trim_start_matches('\u{feff}').trim();
        if super::is_comment(line) || super::cleared(text, n, line) {
            continue;
        }
        let mut cells: Vec<&str> = line.split(',').map(str::trim).collect();
        super::unpad_rows(&mut cells, 2, &mut wide).map_err(|e| format!("line {n}: {e}"))?;
        let [z, d] = cells[..] else { return Err(format!("line {n}: {} cells found, 2 expected: {SHAPE}", cells.len())) };
        let Some((kz, kd, _)) = head else {
            let named = |c: &str| -> Result<(String, f64), String> {
                let (name, u) = c.strip_suffix(')').and_then(|c| c.split_once('(')).ok_or_else(|| format!("line {n}: \"{c}\" names no unit; the header should read: {SHAPE}"))?;
                match unit(u) {
                    Some((Dim::Length, k)) => Ok((norm(name), k)),
                    _ => Err(format!("line {n}: \"{u}\" is not a unit of length")),
                }
            };
            let (zn, kz) = named(z)?;
            if zn != "position" {
                return Err(format!("line {n}: the first column should be the position, such as: {SHAPE}"));
            }
            let (dn, kd) = named(d)?;
            let twice = if dn.contains("diameter") { 1. } else if dn.contains("radius") { 2. } else { return Err(format!("line {n}: \"{d}\" should say diameter or radius: {SHAPE}")) };
            let moment = dn.contains("d4sigma") || dn.contains("d4σ");
            if !moment && !["1/e2", "1/e^2", "1/e²"].iter().any(|w| dn.contains(w)) {
                return Err(format!("line {n}: \"{d}\" does not say how the width was measured: write d4sigma or 1/e2, such as: {SHAPE}"));
            }
            head = Some((kz, kd * twice, moment));
            continue;
        };
        let num = |c: &str, what: &str, k: f64| c.parse::<f64>().ok().map(|v| v * k).filter(|v| v.is_finite()).ok_or_else(|| format!("line {n}: the {what} \"{c}\" is not a number"));
        let (z, d) = (num(z, "position", kz)?, num(d, "width", kd)?);
        if d <= 0. {
            return Err(format!("line {n}: a width is above 0"));
        }
        out.push((z, d));
    }
    let Some((_, _, moment)) = head else { return Err("the file is empty".into()) };
    if out.is_empty() {
        return Err("no plane under the header".into());
    }
    Ok((out, moment))
}

pub(crate) fn m2(cells: &[&str]) -> Result<Done, String> {
    let is_file = |c: &&str| [".csv", ".txt"].iter().any(|e| c.to_lowercase().ends_with(e));
    let files: Vec<&str> = cells.iter().copied().filter(|c| is_file(c)).collect();
    let [path] = files[..] else { return Err("m2 needs one file of beam widths: m2 widths.csv, wavelength 1064 nm".into()) };
    let rest: Vec<&str> = cells.iter().copied().filter(|c| !is_file(c)).collect();
    let inputs = Cells::read("m2", &["wavelength", "planes"], &rest)?;
    let wl = inputs.above("wavelength", Dim::Length)?;
    let asked = inputs.take("planes", Dim::Plain)?;
    if asked.is_some_and(|n| n < 5. || n.fract() != 0.) {
        return Err("planes is a whole number of 5 or more: how many the file should hold".into());
    }
    let (text, sha256) = read_text_and_sum(path)?;
    let (all, moment) = planes(&text).map_err(|e| format!("{path}: {e}"))?;
    let base = path.rsplit(['/', '\\']).next().unwrap_or(path).to_string();

    let mut places: Vec<f64> = all.iter().map(|p| p.0).collect();
    places.sort_by(f64::total_cmp);
    places.dedup_by(|a, b| same(*a, *b));
    let found = if crate::may_be_cut(&text) {
        Err("the file has no line end after its last width, so that width may be cut (729.4 kept as 72). Export the file again, or add a line end if it is whole".into())
    } else if let Some(n) = asked.filter(|n| (places.len() as f64) < *n) {
        Err(format!("the file has {} planes at different positions and {} were typed: lines are missing", places.len(), fmt(n)))
    } else if places.len() < 5 { Err(format!("{} planes at different positions, 5 or more are needed", places.len())) } else { fit(&all).map_err(String::from) };

    let mut notes = vec![];
    let mut residual = Err("nothing was fitted".to_string());
    let judged = found.and_then(|f| {
        residual = Ok(f.residual * 100.);
        let (m2, zr) = (f.m2(wl), f.rayleigh());
        let away: Vec<f64> = places.iter().map(|z| (z - f.z0).abs() / zr).collect();
        let near = away.iter().filter(|a| **a <= 1.).count();
        let far = away.iter().filter(|a| **a >= 2.).count();
        if near == 0 {
            return Err(format!("no plane lies within one Rayleigh length ({} mm) of the waist at {} mm: the waist would be guessed from the outside", fmt(zr), fmt(f.z0)));
        }
        if near == places.len() {
            return Err(format!("every plane lies within one Rayleigh length ({} mm) of the waist: the beam has not spread enough to give its angle", fmt(zr)));
        }
        if far == 0 {
            return Err(format!("no plane lies beyond two Rayleigh lengths ({} mm each) of the waist: the angle of the beam would be guessed from its waist", fmt(zr)));
        }
        // Ten percent and 0.95 are choices of this app, not of a standard.
        if f.residual > 0.1 {
            return Err(format!("the planes lie {} % off the fitted beam on average, more than 10 %: this is not one beam with one waist", fmt(f.residual * 100.)));
        }
        if m2 < 0.95 {
            return Err(format!("the fit gives an M squared of {}, and no beam has less than 1: check the units, the wavelength and how the width was measured", fmt(m2)));
        }
        notes.push(if places.len() >= 10 && near >= 4 && far >= 4 {
            format!("{} planes, {near} within one Rayleigh length of the waist and {far} beyond two: the layout that ISO 11146-1 asks for (10 or more, about half and half).", places.len())
        } else {
            format!("Not the layout of ISO 11146-1: {} planes, {near} within one Rayleigh length of the waist and {far} beyond two. It asks for 10 or more, about half and half.", places.len())
        });
        Ok((m2, f))
    });
    if !moment {
        notes.push("The widths are 1/e2 and not d4sigma. For a beam that is not Gaussian this M squared is not the one of ISO 11146.".into());
    }
    notes.push("One axis of the beam, in air. The residual is how far the measured widths lie off the fitted beam (root mean square). No error bar is given.".into());

    // The beam again with each plane left out in turn. None: without one of them there is no beam.
    let without: Option<Vec<Fit>> = (0..all.len()).map(|i| fit(&[&all[..i], &all[i + 1..]].concat()).ok()).collect();
    let ends = |v: fn(f64, &Fit) -> f64| match &without {
        Some(fits) => fits.iter().map(|f| v(f.m2(wl), f)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(x), b.max(x))),
        None => (f64::NEG_INFINITY, f64::INFINITY),
    };
    let out = |name: &'static str, dim: Dim, show: &'static str, v: fn(f64, &Fit) -> f64| match &judged {
        Ok((m2, f)) => Out { ends: Some(ends(v)), ..Out::ok(name, v(*m2, f), dim, show) },
        Err(e) => Out::none(name, e, dim, show),
    };
    let outs = vec![
        out("m2", Dim::Plain, "", |m, _| m),
        out("waist diameter", Dim::Length, "um", |_, f| f.d0),
        out("waist position", Dim::Length, "mm", |_, f| f.z0),
        out("rayleigh range", Dim::Length, "mm", |_, f| f.rayleigh()),
        out("full divergence", Dim::Angle, "mrad", |_, f| f.theta),
        Out { name: "fit residual", value: residual, dim: Dim::Percent, show: "%", ends: None },
    ];
    Ok(Done { outs, notes, sources: vec![Source { name: base, sha256 }] })
}
