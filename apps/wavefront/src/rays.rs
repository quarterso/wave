//! `wave rays LENS.csv INDEX.csv, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, spot rms <= 20 um` (row 37): exact rays
//! through a prescription, and the size of the spot. The other commands that need rays (glass-swap, tolerate, ghosts, optimize) use this file.
//!
//! First principles only. A surface is z = c r^2 / (1 + sqrt(1 - (1 + k) c^2 r^2)), c = 1 / radius. In the frame of its vertex a ray
//! (x, y, 0) + t (L, M, N) meets it at t = F / (G + sign(G) sqrt(G^2 - A F)), A = c (1 + k N^2), G = N - c (L x + M y), F = c (x^2 + y^2).
//! Refraction is Snell's law as vectors: d' = m d + (cos t - m cos i) n, m = n1 / n2, cos^2 t = 1 - m^2 (1 - cos^2 i).
//! Lengths are mm, z runs to the right, a radius is positive when its centre lies to the right of the surface.
//!
//! No diffraction: the Airy radius is given beside the spot so that nobody reads a spot of 0 as a perfect picture.

use std::collections::BTreeMap;

use super::cmd::*;
use super::reconcile;
use super::tilt::Turn;
use super::{fmt, number_and_unit, tab, unit, Dim, Outcome};

pub const HELP: &str = "\
wave rays: trace rays through a lens and read the spot size

usage:
  wave rays LENS.csv INDEX.csv, wavelength 587.6 nm, beam 10 mm, field 0 deg, field 5 deg, focus best, spot rms <= 20 um [--json]
           [--to drawing.svg]

--to draws a section of the lens through its axis, to scale, with five rays of each field at the first wavelength. A new file only.

LENS.csv   surface,radius_mm,thickness_mm,glass,semi_diameter_mm and, if wanted, conic. Surfaces in order; inf for a flat one, air for
           an air space, mirror for a mirror (thickness after it is negative). The thickness of the last surface leads to the image.
INDEX.csv  glass,wavelength_nm,index: the index of each glass at each wavelength that is used. Nothing is interpolated.
cells:
  wavelength 587.6 nm      one or more; the first one sets the paraxial focus. All count the same in the spot
  beam 10 mm               diameter of the entrance pupil
  field 5 deg              one or more. With object 200 mm (its distance before the first surface) a field is a height: field 3 mm
  stop 3                   the surface that is the stop; without it, the first surface
  focus as drawn           the image is where the last thickness puts it; focus paraxial, or focus best (least rms over all fields)
  vignetting allowed       rays outside a semi diameter are left out. Without it they make the field Not checked
  spot rms <= 20 um        limit on the rms radius about the centroid; spot radius <= 40 um on the farthest ray
The entrance pupil is found with paraxial rays. The rays fill it in a square grid, 41 across, and again 21 across: a limit between the two
answers is Not checked. Diffraction is not in the spot.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

/// A small move of a surface: turned about the x and y axes through a point on the axis `pivot` mm from the vertex, then shifted.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Pose {
    pub dx: f64,
    pub dy: f64,
    pub ax: f64,
    pub ay: f64,
    pub pivot: f64,
}

#[derive(Clone, Debug)]
pub(super) struct Surf {
    pub name: String,
    pub c: f64,
    pub k: f64,
    pub t: f64,
    pub semi: f64,
    /// Upper case; AIR and MIRROR are words.
    pub glass: String,
    /// Added to the index of the glass behind this surface.
    pub dn: f64,
    pub poses: Vec<Pose>,
    /// Even asphere terms added to the conic: the factor of r^4, r^6, r^8 and so on, in mm. Empty for a plain surface.
    pub asph: Vec<f64>,
    /// A coordinate break: the axes change here, and no ray does. The other numbers but t are then not used.
    pub turn: Option<Turn>,
}

impl Surf {
    /// The sag at r mm from the axis, with the asphere terms. None where the conic has no point.
    pub fn sag(&self, r: f64) -> Option<f64> {
        sag(self.c, self.k, r).map(|z| z + self.asph.iter().enumerate().map(|(i, a)| a * r.powi(2 * i as i32 + 4)).sum::<f64>())
    }

    /// The slope dz/dr. None at and beyond the rim of the conic.
    fn slope(&self, r: f64) -> Option<f64> {
        let q = 1. - (1. + self.k) * self.c * self.c * r * r;
        (q > 0.).then(|| self.c * r / q.sqrt() + self.asph.iter().enumerate().map(|(i, a)| (2 * i + 4) as f64 * a * r.powi(2 * i as i32 + 3)).sum::<f64>())
    }
}

/// Where a ray from (x, y, 0) along v meets an asphere, found by Newton steps from the conic, and the unit normal there.
fn aspheric(s: &Surf, x: f64, y: f64, v: V3, start: f64) -> Result<(V3, V3), Lost> {
    let mut t = start;
    for _ in 0..60 {
        let (px, py) = (x + t * v[0], y + t * v[1]);
        let r = px.hypot(py);
        let (Some(z), Some(m)) = (s.sag(r), s.slope(r)) else { return Err(Lost::Missed) };
        let miss = t * v[2] - z;
        let along = if r > 0. { (px * v[0] + py * v[1]) / r } else { 0. };
        if miss.abs() < 1e-12 {
            let (nx, ny) = if r > 0. { (-m * px / r, -m * py / r) } else { (0., 0.) };
            let len = (nx * nx + ny * ny + 1.).sqrt();
            return Ok(([px, py, t * v[2]], [nx / len, ny / len, 1. / len]));
        }
        let steep = v[2] - m * along;
        if !(steep.abs() > 1e-9) {
            break;
        }
        t -= miss / steep;
    }
    Err(Lost::Missed)
}

pub(super) type Index = BTreeMap<String, Vec<(f64, f64)>>;

#[derive(Clone, Debug)]
pub(super) struct Sys {
    pub surfs: Vec<Surf>,
    pub index: Index,
    /// Whether the lens file has tilts or decentres, so that nothing here may take it as round about one axis.
    pub tilted: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Lost {
    /// Outside a semi diameter.
    Blocked,
    Missed,
    Reflected,
    Crossed,
}

impl Lost {
    pub fn word(self) -> &'static str {
        match self {
            Lost::Blocked => "stopped by a semi diameter",
            Lost::Missed => "miss a surface",
            Lost::Reflected => "are totally reflected",
            Lost::Crossed => "meet two surfaces in the wrong order (the surfaces cross)",
        }
    }
}

pub(super) type V3 = [f64; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Rx(ax) Ry(ay), or its inverse.
fn turn(v: V3, ax: f64, ay: f64, back: bool) -> V3 {
    let (sx, cx) = ax.sin_cos();
    let (sy, cy) = ay.sin_cos();
    if back {
        let a = [v[0], cx * v[1] + sx * v[2], cx * v[2] - sx * v[1]];
        [cy * a[0] - sy * a[2], a[1], sy * a[0] + cy * a[2]]
    } else {
        let a = [cy * v[0] + sy * v[2], v[1], cy * v[2] - sy * v[0]];
        [a[0], cx * a[1] - sx * a[2], sx * a[1] + cx * a[2]]
    }
}

pub(super) fn sag(c: f64, k: f64, r: f64) -> Option<f64> {
    let q = 1. - (1. + k) * c * c * r * r;
    (q >= 0.).then(|| c * r * r / (1. + q.sqrt()))
}

/// One surface: where the ray meets it and how it goes on. `n1` is the index the ray is in, `n2` the one behind; None reflects.
/// `z` is the place of the vertex. The first number of the answer is the distance along the ray.
pub(super) fn step(s: &Surf, z: f64, p: V3, d: V3, n1: f64, n2: Option<f64>) -> Result<(f64, V3, V3), Lost> {
    let mut q = [p[0], p[1], p[2] - z];
    let mut v = d;
    for m in &s.poses {
        q = turn([q[0] - m.dx, q[1] - m.dy, q[2] - m.pivot], m.ax, m.ay, true);
        q[2] += m.pivot;
        v = turn(v, m.ax, m.ay, true);
    }
    if v[2].abs() < 1e-9 {
        return Err(Lost::Missed);
    }
    let t0 = -q[2] / v[2];
    let (x, y) = (q[0] + t0 * v[0], q[1] + t0 * v[1]);
    let a = s.c * (1. + s.k * v[2] * v[2]);
    let g = v[2] - s.c * (v[0] * x + v[1] * y);
    let f = s.c * (x * x + y * y);
    let disc = g * g - a * f;
    let conic = (disc >= 0. && g != 0.).then(|| f / (g + g.signum() * disc.sqrt()));
    let (t1, h, mut n) = if s.asph.is_empty() {
        let Some(t1) = conic else { return Err(Lost::Missed) };
        let h = [x + t1 * v[0], y + t1 * v[1], t1 * v[2]];
        // The other half of an ellipsoid or the other sheet of a hyperboloid is not the surface.
        let up = 1. - s.c * (1. + s.k) * h[2];
        if up <= 0. {
            return Err(Lost::Missed);
        }
        let len = ((s.c * h[0]).powi(2) + (s.c * h[1]).powi(2) + up * up).sqrt();
        (t1, h, [-s.c * h[0] / len, -s.c * h[1] / len, up / len])
    } else {
        let (h, n) = aspheric(s, x, y, v, conic.unwrap_or(0.))?;
        (h[2] / v[2], h, n)
    };
    if h[0].hypot(h[1]) > s.semi * (1. + 1e-12) {
        return Err(Lost::Blocked);
    }
    let mut ci = dot(v, n);
    if ci < 0. {
        n = [-n[0], -n[1], -n[2]];
        ci = -ci;
    }
    let mut w = match n2 {
        None => [v[0] - 2. * ci * n[0], v[1] - 2. * ci * n[1], v[2] - 2. * ci * n[2]],
        Some(n2) => {
            let m = n1 / n2;
            let ct2 = 1. - m * m * (1. - ci * ci);
            if ct2 < 0. {
                return Err(Lost::Reflected);
            }
            let b = ct2.sqrt() - m * ci;
            [m * v[0] + b * n[0], m * v[1] + b * n[1], m * v[2] + b * n[2]]
        }
    };
    let mut h = h;
    for m in s.poses.iter().rev() {
        h = turn([h[0], h[1], h[2] - m.pivot], m.ax, m.ay, false);
        h = [h[0] + m.dx, h[1] + m.dy, h[2] + m.pivot];
        w = turn(w, m.ax, m.ay, false);
    }
    Ok((t0 + t1, [h[0], h[1], h[2] + z], w))
}

/// A point in the frame of the vertex of a surface, after the small moves of that surface.
pub(super) fn posed(s: &Surf, mut h: V3) -> V3 {
    for m in s.poses.iter().rev() {
        h = turn([h[0], h[1], h[2] - m.pivot], m.ax, m.ay, false);
        h = [h[0] + m.dx, h[1] + m.dy, h[2] + m.pivot];
    }
    h
}

impl Sys {
    /// The index behind each surface at a wavelength in nm. A mirror keeps the one before it.
    pub fn indices(&self, wl: f64) -> Result<Vec<f64>, String> {
        let mut out: Vec<f64> = vec![];
        for s in &self.surfs {
            let n = match s.glass.as_str() {
                "AIR" => 1.,
                "MIRROR" => out.last().copied().unwrap_or(1.),
                g => {
                    let row = self.index.get(g).and_then(|v| v.iter().find(|p| (p.0 - wl).abs() <= 1e-6));
                    let Some(p) = row else { return Err(format!("the index table has no {g} at {} nm; nothing is interpolated", fmt(wl))) };
                    p.1 + s.dn
                }
            };
            out.push(n);
        }
        Ok(out)
    }

    /// The place of each vertex, and of the image as drawn.
    pub fn places(&self) -> (Vec<f64>, f64) {
        let mut z = 0.;
        let v = self
            .surfs
            .iter()
            .map(|s| {
                let at = z;
                z += s.t;
                at
            })
            .collect();
        (v, z)
    }

    /// Through all surfaces: a point behind the last one, and the direction there.
    pub fn trace(&self, ns: &[f64], zs: &[f64], mut p: V3, mut d: V3) -> Result<(V3, V3), Lost> {
        let mut n1 = 1.;
        // The vertex of the surface before, in the axes of the ray, and the way from that surface.
        let (mut from, mut way): (Option<V3>, f64) = (None, 0.);
        for (i, s) in self.surfs.iter().enumerate() {
            if let Some(turn) = &s.turn {
                from = from.map(|v| turn.enter(zs[i], v, d).0);
                (p, d) = turn.enter(zs[i], p, d);
                continue;
            }
            let (t, h, w) = step(s, zs[i], p, d, n1, if s.glass == "MIRROR" { None } else { Some(ns[i]) })?;
            way += t;
            // In a tilted lens a plane with the same index on both sides may stand across a tilted surface: it does nothing to a ray.
            let idle = self.tilted && s.glass != "MIRROR" && ns[i] == n1;
            if !idle {
                if way < -1e-9 && from.is_some_and(|v| dot([-v[0], -v[1], zs[i] - v[2]], d) > 0.) {
                    return Err(Lost::Crossed);
                }
                (from, way) = (Some([0., 0., zs[i]]), 0.);
            }
            (p, d, n1) = (h, w, ns[i]);
        }
        Ok((p, d))
    }

    /// A paraxial ray from height y and slope u before the first surface: its height at each of the first `upto` surfaces, then
    /// the slope behind them.
    pub fn paraxial(&self, ns: &[f64], y: f64, u: f64, upto: usize) -> (Vec<f64>, f64) {
        let (mut y, mut u, mut n, mut ys) = (y, u, 1., vec![]);
        for (i, s) in self.surfs.iter().take(upto).enumerate() {
            if i > 0 {
                y += u * self.surfs[i - 1].t;
            }
            ys.push(y);
            if s.glass == "MIRROR" {
                u = -u - 2. * y * s.c;
            } else {
                u = (n * u - y * (ns[i] - n) * s.c) / ns[i];
                n = ns[i];
            }
        }
        (ys, u)
    }

    /// Focal length in the image space, from a parallel paraxial ray. None: no power.
    pub fn focal(&self, ns: &[f64]) -> Option<f64> {
        let (_, u) = self.paraxial(ns, 1., 0., self.surfs.len());
        let mirrors = self.surfs.iter().filter(|s| s.glass == "MIRROR").count();
        (u.abs() > 1e-12).then(|| if mirrors % 2 == 0 { -1. / u } else { 1. / u })
    }

    /// Distance from the last surface to the paraxial image.
    pub fn back(&self, ns: &[f64], object: Option<f64>) -> Option<f64> {
        let (ys, u) = match object {
            None => self.paraxial(ns, 1., 0., self.surfs.len()),
            Some(d) => self.paraxial(ns, d, 1., self.surfs.len()),
        };
        (u.abs() > 1e-12).then(|| -ys[ys.len() - 1] / u)
    }
}

/// Reads the two files. Err is what the command answers.
pub(super) fn load(lens: &str, index: &str) -> Result<Sys, Outcome> {
    let l = reconcile::read(lens).map_err(|e| bad(&e))?;
    let cut = |p: &str| Outcome { stdout: String::new(), stderr: format!("wave: {p}: the last line has no line end, so the file may be cut. Nothing was traced; add a line end if the file is whole\n"), code: 5 };
    if l.dropped {
        return Err(cut(lens));
    }
    let mut surfs = vec![];
    for s in &l.surfaces {
        let [Some(r), Some(t), Some(semi), k] = s.values else { return Err(bad(&format!("{lens}: the column semi_diameter_mm is needed: the aperture of each surface"))) };
        if !t.is_finite() {
            return Err(bad(&format!("{lens}: surface {}: a thickness is a length, not inf", s.name)));
        }
        if !(semi > 0.) {
            return Err(bad(&format!("{lens}: surface {}: a semi diameter is above 0", s.name)));
        }
        let c = if r.is_finite() { 1. / r } else { 0. };
        surfs.push(Surf { name: s.name.clone(), c, k: k.unwrap_or(0.), t, semi, glass: s.glass.clone(), dn: 0., poses: vec![], asph: vec![], turn: None });
    }
    let t = read_text(index).and_then(|x| tab::read(index, &x)).map_err(|e| bad(&e))?;
    if t.head != ["glass", "wavelength_nm", "index"] {
        return Err(bad(&format!("{index}: the heading is glass,wavelength_nm,index")));
    }
    if t.dropped {
        return Err(cut(index));
    }
    let mut table = Index::new();
    for (n, row) in &t.rows {
        let g = row[0].to_uppercase();
        let (w, v) = match (tab::num(index, *n, "wavelength", &row[1]), tab::num(index, *n, "index", &row[2])) {
            (Ok(w), Ok(v)) => (w, v),
            (Err(e), _) | (_, Err(e)) => return Err(bad(&e)),
        };
        if g.is_empty() || !(w > 0.) || !(1. ..=5.).contains(&v) {
            return Err(bad(&format!("{index}: line {n}: a glass, a wavelength above 0 nm and an index from 1 to 5")));
        }
        let list = table.entry(g).or_default();
        if list.iter().any(|p| (p.0 - w).abs() <= 1e-6) {
            return Err(bad(&format!("{index}: line {n}: this glass and wavelength is there twice")));
        }
        list.push((w, v));
    }
    Ok(Sys { surfs, index: table, tilted: false })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Focus {
    Drawn,
    Paraxial,
    Best,
}

/// What light goes in, and where the image is.
#[derive(Clone, Debug)]
pub(super) struct Setup {
    pub waves: Vec<f64>,
    pub beam: f64,
    /// Distance before the first surface; None is infinity.
    pub object: Option<f64>,
    /// Degrees, or mm with a near object.
    pub fields: Vec<f64>,
    pub stop: usize,
    pub focus: Focus,
    pub vignetting: bool,
    /// Vignetting factors of a field, as a lens file gives them: (field, [shift x, shift y, squeeze x, squeeze y]) of the pupil.
    pub vig: Vec<(f64, [f64; 4])>,
}

pub(super) fn mm(s: &str) -> Option<f64> {
    let (v, u) = number_and_unit(s)?;
    if u.eq_ignore_ascii_case("nm") {
        return Some(v * 1e-6);
    }
    unit(&u).and_then(|(d, k)| (d == Dim::Length).then_some(v * k))
}

pub(super) fn degrees(s: &str) -> Option<f64> {
    let (v, u) = number_and_unit(s)?;
    unit(&u).and_then(|(d, k)| (d == Dim::Angle).then_some(v * k))
}

/// Takes the cells of the light and the image; the others are given back.
pub(super) fn setup(sys: &Sys, all: &[String]) -> Result<(Setup, Vec<String>), String> {
    let (mut waves, mut fields, mut rest) = (vec![], vec![], vec![]);
    let (mut beam, mut object, mut stop, mut focus, mut vignetting) = (None, None, None, None, false);
    for cell in all {
        let low = cell.to_lowercase();
        let (word, tail) = low.split_once(' ').map_or((low.as_str(), ""), |(a, b)| (a, b.trim()));
        if cell.contains(">=") || cell.contains("<=") {
            rest.push(cell.clone());
            continue;
        }
        let twice = || format!("{word} is given twice");
        match word {
            "wavelength" => {
                let w = mm(tail).map(|v| v * 1e6).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": write it as wavelength 587.6 nm"))?;
                if waves.iter().any(|x: &f64| (x - w).abs() <= 1e-6) {
                    return Err(format!("\"{cell}\": this wavelength is given twice"));
                }
                waves.push(w);
            }
            "beam" => {
                let v = mm(tail).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": write it as beam 10 mm"))?;
                if beam.replace(v).is_some() {
                    return Err(twice());
                }
            }
            "object" => {
                let v = mm(tail).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": write it as object 200 mm, or leave it out for an object at infinity"))?;
                if object.replace(v).is_some() {
                    return Err(twice());
                }
            }
            "field" => fields.push((cell.clone(), tail.to_string())),
            "stop" => {
                let name = tail.strip_prefix("surface ").unwrap_or(tail);
                let i = sys.surfs.iter().position(|s| s.name == name).ok_or_else(|| format!("\"{cell}\": the lens has no such surface"))?;
                if stop.replace(i).is_some() {
                    return Err(twice());
                }
            }
            "focus" => {
                let f = match tail {
                    "as drawn" => Focus::Drawn,
                    "paraxial" => Focus::Paraxial,
                    "best" => Focus::Best,
                    _ => return Err(format!("\"{cell}\": focus as drawn, focus paraxial or focus best")),
                };
                if focus.replace(f).is_some() {
                    return Err(twice());
                }
            }
            "vignetting" if tail == "allowed" => vignetting = true,
            _ => rest.push(cell.clone()),
        }
    }
    let mut angles = vec![];
    for (cell, tail) in &fields {
        let v = if object.is_some() {
            mm(tail).ok_or_else(|| format!("\"{cell}\": with an object distance a field is a height, such as field 3 mm"))?
        } else {
            degrees(tail).filter(|v| v.abs() < 89.).ok_or_else(|| format!("\"{cell}\": for an object at infinity a field is an angle under 89 deg, such as field 5 deg"))?
        };
        if angles.iter().any(|x: &f64| (x - v).abs() < 1e-9) {
            return Err(format!("\"{cell}\": this field is given twice"));
        }
        angles.push(v);
    }
    let lost: Vec<&str> = [("wavelength", waves.is_empty()), ("beam", beam.is_none()), ("field", angles.is_empty()), ("focus", focus.is_none())].into_iter().filter(|x| x.1).map(|x| x.0).collect();
    let (Some(beam), Some(focus), true) = (beam, focus, lost.is_empty()) else { return Err(format!("not given: {}. Nothing is assumed", lost.join(", "))) };
    for w in &waves {
        sys.indices(*w)?;
    }
    Ok((Setup { waves, beam, object, fields: angles, stop: stop.unwrap_or(0), focus, vignetting, vig: vec![] }, rest))
}

/// The rays of one field at the plane `z0`: x, y and the slopes there.
pub(super) struct Hits {
    pub at: Vec<[f64; 4]>,
    pub blocked: usize,
    pub lost: Option<Lost>,
}

impl Hits {
    /// Centroid after a move of the plane by dz.
    pub fn middle(&self, dz: f64) -> (f64, f64) {
        let n = self.at.len().max(1) as f64;
        self.at.iter().fold((0., 0.), |s, h| (s.0 + (h[0] + dz * h[2]) / n, s.1 + (h[1] + dz * h[3]) / n))
    }
    /// Rms and largest distance from the centroid.
    pub fn spot(&self, dz: f64) -> (f64, f64) {
        let (mx, my) = self.middle(dz);
        let (mut sum, mut far) = (0_f64, 0_f64);
        for h in &self.at {
            let r2 = (h[0] + dz * h[2] - mx).powi(2) + (h[1] + dz * h[3] - my).powi(2);
            sum += r2;
            far = far.max(r2.sqrt());
        }
        ((sum / self.at.len().max(1) as f64).sqrt(), far)
    }
}

/// The first point and direction of the ray through (px, py) of the entrance pupil, at `zp` from the first vertex.
pub(super) fn launch(s: &Setup, field: f64, zp: f64, px: f64, py: f64) -> (V3, V3) {
    let (px, py) = match s.vig.iter().find(|v| v.0 == field) {
        Some((_, [dx, dy, cx, cy])) => (dx * s.beam / 2. + px * (1. - cx), dy * s.beam / 2. + py * (1. - cy)),
        None => (px, py),
    };
    let p = [px, py, zp];
    match s.object {
        None => {
            let a = field.to_radians();
            (p, [0., a.sin(), a.cos()])
        }
        Some(d) => {
            let v = [px, py - field, zp + d];
            let l = dot(v, v).sqrt();
            ([0., field, -d], [v[0] / l, v[1] / l, v[2] / l])
        }
    }
}

/// Place of the entrance pupil from the first vertex.
pub(super) fn pupil(sys: &Sys, s: &Setup) -> Result<f64, String> {
    let ns = sys.indices(s.waves[0])?;
    let (a, _) = sys.paraxial(&ns, 1., 0., s.stop + 1);
    let (b, _) = sys.paraxial(&ns, 0., 1., s.stop + 1);
    if a[s.stop].abs() < 1e-9 {
        return Err("the entrance pupil is at infinity, which this trace does not take".into());
    }
    let zp = b[s.stop] / a[s.stop];
    if s.object.is_some_and(|d| zp + d <= 0.) {
        return Err("the entrance pupil lies before the object, which this trace does not take".into());
    }
    Ok(zp)
}

/// The place of the plane that the focus asks for before any best fit.
pub(super) fn plane(sys: &Sys, s: &Setup) -> Result<f64, String> {
    let (zs, drawn) = sys.places();
    if s.focus == Focus::Drawn {
        return Ok(drawn);
    }
    if sys.tilted && s.focus == Focus::Paraxial {
        return Err("focus paraxial is not supported for a lens with tilts or decentres; use focus as drawn or focus best".into());
    }
    let ns = sys.indices(s.waves[0])?;
    let b = sys.back(&ns, s.object).filter(|b| b.abs() < 1e7).ok_or("the lens has no paraxial image at a finite distance; use focus as drawn")?;
    Ok(zs[zs.len() - 1] + b)
}

/// All rays of one field, `across` in the pupil, at the plane z0.
pub(super) fn shoot(sys: &Sys, s: &Setup, field: f64, z0: f64, across: usize) -> Result<Hits, String> {
    let zp = pupil(sys, s)?;
    let (zs, _) = sys.places();
    let half = (across - 1) as f64 / 2.;
    let mut out = Hits { at: vec![], blocked: 0, lost: None };
    for w in &s.waves {
        let ns = sys.indices(*w)?;
        for i in 0..across {
            for j in 0..across {
                let (px, py) = (i as f64 / half - 1., j as f64 / half - 1.);
                if px * px + py * py > 1. + 1e-12 {
                    continue;
                }
                let (p, d) = launch(s, field, zp, px * s.beam / 2., py * s.beam / 2.);
                match sys.trace(&ns, &zs, p, d) {
                    Ok((h, v)) if v[2].abs() > 1e-9 => {
                        let (mx, my) = (v[0] / v[2], v[1] / v[2]);
                        out.at.push([h[0] + (z0 - h[2]) * mx, h[1] + (z0 - h[2]) * my, mx, my]);
                    }
                    Ok(_) => out.lost = Some(Lost::Missed),
                    Err(Lost::Blocked) => out.blocked += 1,
                    Err(e) => out.lost = Some(e),
                }
            }
        }
    }
    Ok(out)
}

/// The move of the plane that gives the least sum of the squared rms radii of all fields.
pub(super) fn best(all: &[Hits]) -> f64 {
    let (mut b, mut c) = (0_f64, 0_f64);
    for h in all.iter().filter(|h| !h.at.is_empty()) {
        let n = h.at.len() as f64;
        let m = h.at.iter().fold([0_f64; 4], |s, r| [s[0] + r[0] / n, s[1] + r[1] / n, s[2] + r[2] / n, s[3] + r[3] / n]);
        for r in &h.at {
            b += ((r[0] - m[0]) * (r[2] - m[2]) + (r[1] - m[1]) * (r[3] - m[3])) / n;
            c += ((r[2] - m[2]).powi(2) + (r[3] - m[3]).powi(2)) / n;
        }
    }
    if c > 0. {
        -b / c
    } else {
        0.
    }
}

/// Everything about the spots of a lens: the plane, and for each field rms and largest radius in mm.
pub(super) struct Spots {
    pub z: f64,
    pub each: Vec<(f64, f64)>,
    pub middles: Vec<(f64, f64)>,
    pub blocked: Vec<usize>,
    pub rays: usize,
}

/// Err when a ray is lost or, without `vignetting allowed`, blocked: then the lens has no number.
pub(super) fn spots(sys: &Sys, s: &Setup, across: usize) -> Result<Spots, String> {
    let z0 = plane(sys, s)?;
    let mut all = vec![];
    for f in &s.fields {
        let h = shoot(sys, s, *f, z0, across)?;
        let name = field_name(s, *f);
        if let Some(l) = h.lost {
            return Err(format!("at {name} rays {}", l.word()));
        }
        if h.blocked > 0 && !s.vignetting {
            return Err(format!("at {name} {} rays are {}; write vignetting allowed if that is meant", h.blocked, Lost::Blocked.word()));
        }
        if h.at.len() < 3 {
            return Err(format!("at {name} fewer than 3 rays arrive"));
        }
        all.push(h);
    }
    let dz = if s.focus == Focus::Best { best(&all) } else { 0. };
    Ok(Spots { z: z0 + dz, each: all.iter().map(|h| h.spot(dz)).collect(), middles: all.iter().map(|h| h.middle(dz)).collect(), blocked: all.iter().map(|h| h.blocked).collect(), rays: all.iter().map(|h| h.at.len()).sum() })
}

/// The worst rms radius over the fields, in mm.
pub(super) fn worst(sys: &Sys, s: &Setup, across: usize) -> Result<f64, String> {
    Ok(spots(sys, s, across)?.each.iter().map(|e| e.0).fold(0., f64::max))
}

pub(super) fn field_name(s: &Setup, f: f64) -> String {
    format!("field {} {}", fmt(f), if s.object.is_some() { "mm" } else { "deg" })
}

pub(super) const COARSE: usize = 21;
pub(super) const FINE: usize = 41;

pub(super) fn um(v: f64) -> String {
    d3(v * 1000.)
}

/// A limit in um for one of the names. Returns the place of the name and the limit in mm.
pub(super) fn spot_limit(cell: &str, names: &[&str]) -> Result<(usize, f64), String> {
    let l = limit(cell)?;
    let i = names.iter().position(|n| *n == l.name);
    let v = mm(&format!("{} {}", l.value, l.unit));
    match (i, v) {
        (Some(i), Some(v)) if l.op == Op::Le && v >= 0. => Ok((i, v)),
        _ => Err(format!("\"{cell}\" is not read here; limits are {} <= a length", names.join(" or "))),
    }
}

/// The judgment of a number that was worked out with two grids.
pub(super) fn judged(what: &str, coarse: f64, fine: f64, lim: f64) -> Item {
    let text = format!("{} um against <= {} um", um(fine), um(lim));
    let v = match (Op::Le.holds(coarse, lim), Op::Le.holds(fine, lim)) {
        (true, true) => V::Pass,
        (false, false) => V::Fail,
        _ => return Item::nc(what, format!("{text}; a coarser grid of rays gives {} um, so it is too close to call", um(coarse))),
    };
    Item::new(what, v, text)
}

/// The words of a command: two files, then cells.
pub(super) fn start(verb: &str, args: &[String]) -> Result<(Sys, Vec<String>, bool), Outcome> {
    let cli = parse(verb, args, 2).map_err(|e| bad(&e))?;
    let sys = load(&cli.files[0], &cli.files[1])?;
    Ok((sys, cli.lines.iter().flat_map(|l| cells(l)).map(String::from).collect(), cli.json))
}

/// The first-order numbers of a lens, for a headline.
pub(super) fn first_order(sys: &Sys, s: &Setup) -> Result<String, String> {
    let ns = sys.indices(s.waves[0])?;
    let f = sys.focal(&ns).map_or("no power".to_string(), |f| format!("focal length {} mm", d3(f)));
    let b = sys.back(&ns, s.object).map_or(String::new(), |b| format!(", back focus {} mm", d3(b)));
    Ok(format!("{f}{b} at {} nm", fmt(s.waves[0])))
}

/// The Airy radius of the axial cone, in mm. None for a lens with tilts, which has no one cone.
pub(super) fn airy(sys: &Sys, s: &Setup) -> Option<f64> {
    if sys.tilted {
        return None;
    }
    let ns = sys.indices(s.waves[0]).ok()?;
    let zp = pupil(sys, s).ok()?;
    let (y, u) = match s.object {
        None => (s.beam / 2., 0.),
        Some(d) => (d * s.beam / 2. / (zp + d), s.beam / 2. / (zp + d)),
    };
    let (_, u) = sys.paraxial(&ns, y, u, sys.surfs.len());
    // Behind the last surface the wavelength is shorter by the index there.
    (u.abs() > 1e-12).then(|| 1.22 * s.waves[0] * 1e-6 / (2. * u.abs() * ns[ns.len() - 1]))
}

/// The points (z, y) of one meridional ray that enters at height `py` of the entrance pupil, and whether it got through.
pub(super) fn path(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, py: f64, front: f64, image: Option<f64>) -> (Vec<(f64, f64)>, bool) {
    let (zs, _) = sys.places();
    let (mut p, mut d) = launch(s, field, zp, 0., py);
    if d[2].abs() < 1e-9 {
        return (vec![], false);
    }
    let back = (front - p[2]) / d[2];
    let mut pts = vec![(front, p[1] + back * d[1])];
    let mut n1 = 1.;
    for (i, surf) in sys.surfs.iter().enumerate() {
        let Ok((_, h, w)) = step(surf, zs[i], p, d, n1, if surf.glass == "MIRROR" { None } else { Some(ns[i]) }) else { return (pts, false) };
        pts.push((h[2], h[1]));
        (p, d, n1) = (h, w, ns[i]);
    }
    if let Some(z) = image.filter(|_| d[2].abs() > 1e-9) {
        let t = (z - p[2]) / d[2];
        if t > 0. {
            pts.push((z, p[1] + t * d[1]));
        }
    }
    (pts, true)
}

/// A section of the lens through its axis, to scale, as SVG: each surface, the glass between, the image plane and five rays of
/// each field. A ray that does not get through is drawn dashed up to where it ends.
fn drawing(sys: &Sys, s: &Setup, image: Option<f64>) -> Result<String, String> {
    let (wide, high, body) = drawing_parts(sys, s, image)?;
    Ok(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{wide:.0}\" height=\"{high:.0}\" viewBox=\"0 0 {wide:.0} {high:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>\n{body}</svg>\n"))
}

/// The same drawing without its frame, with its width and height, to stand among other pictures.
pub(super) fn drawing_parts(sys: &Sys, s: &Setup, image: Option<f64>) -> Result<(f64, f64, String), String> {
    const INK: [&str; 5] = ["#1f5fbf", "#c2410c", "#15803d", "#7e22ce", "#b91c1c"];
    let ns = sys.indices(s.waves[0])?;
    let zp = pupil(sys, s)?;
    let (zs, drawn) = sys.places();
    let outline = |i: usize| -> Vec<(f64, f64)> {
        let surf = &sys.surfs[i];
        (-20..=20).filter_map(|k| {
            let y = surf.semi * f64::from(k) / 20.;
            surf.sag(y.abs()).map(|x| (zs[i] + x, y))
        }).collect()
    };
    let outlines: Vec<_> = (0..sys.surfs.len()).map(outline).collect();
    let (mut lo, mut hi) = (0_f64, drawn);
    for (z, _) in outlines.iter().flatten() {
        (lo, hi) = (lo.min(*z), hi.max(*z));
    }
    if let Some(z) = image {
        (lo, hi) = (lo.min(z), hi.max(z));
    }
    let front = lo - 0.15 * (hi - lo).max(s.beam);
    let mut rays = vec![];
    for (k, field) in s.fields.iter().enumerate() {
        for j in -2..=2 {
            let (pts, through) = path(sys, s, &ns, zp, *field, f64::from(j) * s.beam / 4., front, image);
            rays.push((k, pts, through));
        }
    }
    let all: Vec<(f64, f64)> = outlines.iter().flatten().chain(rays.iter().flat_map(|r| r.1.iter())).copied().collect();
    let (z0, z1) = all.iter().fold((front, hi), |m, p| (m.0.min(p.0), m.1.max(p.0)));
    let (y0, y1) = all.iter().fold((0_f64, 0_f64), |m, p| (m.0.min(p.1), m.1.max(p.1)));
    if ![z0, z1, y0, y1].iter().all(|v| v.is_finite()) {
        return Err("the lens is too large or too small to draw".into());
    }
    let k = (960. / (z1 - z0).max(1e-9)).min(420. / (y1 - y0).max(1e-9));
    let (wide, high) = ((z1 - z0) * k + 40., (y1 - y0) * k + 70.);
    let at = |p: (f64, f64)| format!("{:.2},{:.2}", 20. + (p.0 - z0) * k, 20. + (y1 - p.1) * k);
    let line = |pts: &[(f64, f64)]| pts.iter().map(|p| at(*p)).collect::<Vec<_>>().join(" ");
    let mut o = String::new();
    for i in 0..sys.surfs.len().saturating_sub(1) {
        if sys.surfs[i].glass != "AIR" && sys.surfs[i].glass != "MIRROR" {
            let mut shape = outlines[i].clone();
            shape.extend(outlines[i + 1].iter().rev());
            o += &format!("<polygon points=\"{}\" fill=\"#dbeafe\"/>\n", line(&shape));
        }
    }
    for p in &outlines {
        o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#334155\" stroke-width=\"1.5\"/>\n", line(p));
    }
    o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#94a3b8\" stroke-dasharray=\"8 4 2 4\"/>\n", line(&[(z0, 0.), (z1, 0.)]));
    if let Some(z) = image {
        o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"2\"/>\n", line(&[(z, y0), (z, y1)]));
    }
    for (i, pts, through) in &rays {
        let dash = if *through { "" } else { " stroke-dasharray=\"4 3\"" };
        o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"{dash}/>\n", line(pts), INK[i % INK.len()]);
    }
    let fields = s.fields.iter().enumerate().map(|(i, f)| format!("<tspan fill=\"{}\">{}</tspan>", INK[i % INK.len()], field_name(s, *f))).collect::<Vec<_>>().join("  ");
    let lost = if rays.iter().any(|r| !r.2) { ". Dashed rays do not get through" } else { "" };
    o += &format!("<text x=\"20\" y=\"{:.0}\" font-family=\"sans-serif\" font-size=\"13\" fill=\"#0f172a\">{fields}  to scale, {} nm{lost}</text>\n", high - 20., fmt(s.waves[0]));
    Ok((wide, high, o))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let (to, args) = match take_to(args, ".svg") {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let (sys, all, json) = match start("rays", &args) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let (s, rest) = match setup(&sys, &all) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let names = ["spot rms", "spot radius"];
    let mut limits: Vec<(usize, f64)> = vec![];
    for cell in &rest {
        match spot_limit(cell, &names) {
            Ok(l) if !limits.iter().any(|x| x.0 == l.0) => limits.push(l),
            Ok(_) => return bad(&format!("\"{cell}\": this limit is given twice")),
            Err(e) => return bad(&e),
        }
    }
    let head = match first_order(&sys, &s) {
        Ok(h) => h,
        Err(e) => return bad(&e),
    };
    let traced = (spots(&sys, &s, COARSE), spots(&sys, &s, FINE));
    // Drawn also when a spot cannot be worked out: the picture shows where the rays end.
    if let Some(path) = &to {
        let image = traced.1.as_ref().map(|b| b.z).ok().or_else(|| plane(&sys, &s).ok());
        match drawing(&sys, &s, image) {
            Ok(svg) => {
                if let Err(e) = write_new(path, &svg) {
                    return bad(&e);
                }
            }
            // A lens that cannot be drawn and gives no spot either keeps its Not checked answer below.
            Err(e) if traced.0.is_ok() && traced.1.is_ok() => return bad(&e),
            Err(_) => {}
        }
    }
    let (a, b) = match traced {
        (Ok(a), Ok(b)) => (a, b),
        (Err(e), _) | (_, Err(e)) => return finish(&head, &[], &[Item::nc("spot", e)], json),
    };
    let mut items = vec![];
    for (i, f) in s.fields.iter().enumerate() {
        let name = field_name(&s, *f);
        let out = if b.blocked[i] > 0 { format!("; {} rays left out by semi diameters", b.blocked[i]) } else { String::new() };
        items.push(Item::tagged("Spot", &name, V::Pass, format!("rms radius {} um, farthest ray {} um, centroid at y {} mm{out}", um(b.each[i].0), um(b.each[i].1), d3(b.middles[i].1))));
        for (k, lim) in &limits {
            let of = |e: (f64, f64)| if *k == 0 { e.0 } else { e.1 };
            items.push(judged(&format!("{} {name}", names[*k]), of(a.each[i]), of(b.each[i]), *lim));
        }
    }
    let last = sys.places().0[sys.surfs.len() - 1];
    let mut notes = vec![format!("Image plane {} mm behind the last surface. {} rays traced to it.", d3(b.z - last), b.rays)];
    if let Some(r) = airy(&sys, &s) {
        notes.push(format!("Diffraction is not in these numbers. Airy radius on the axis {} um.", um(r)));
    }
    // The spot sizes are numbers, not verdicts: with no limit nothing was held against anything.
    let unjudged = if limits.is_empty() { " No limit was given, so nothing was judged." } else { "" };
    finish(&format!("Traced: {head}.{unjudged}"), &notes, &items, json)
}
