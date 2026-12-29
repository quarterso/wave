//! `wave merit` (row 38) and `wave optimize` (rows 39 and 40): one number for how far a lens is from its targets, and a search for the
//! radii, thicknesses and conics that make it small, inside limits that are typed.
//!
//! Each target has its own scale: r = (value - target) / within, and merit = sqrt(sum w r^2 / sum w). So a merit of 1 means that the
//! targets are missed by about their `within`. The search is damped least squares (Levenberg and Marquardt) on the r, with derivatives
//! by small steps, from the lens as typed and from random starts inside the ranges. A `keep` line enters the search as a residual that
//! grows until the lens obeys it, and the answer is then checked against every one of them: a lens that breaks one is a FAIL.
//!
//! The search finds a good lens near its starts. It does not prove that there is no better one.

use std::f64::consts::PI;
use std::io::Write;

use super::cmd::*;
use super::rays::*;
use super::sensitivity::Rng;
use super::{fmt, number_and_unit, Outcome};

pub const HELP_MERIT: &str = "\
wave merit: one number for how far a lens is from its targets

usage:
  wave merit LENS.csv INDEX.csv, LIGHT, target focal length 50 mm within 0.1 mm, target spot rms 0 um within 10 um weight 2 [, merit <= 1]

LENS.csv, INDEX.csv and LIGHT (wavelength, beam, field, focus) are those of wave rays. Targets, each with its scale and, if wanted, a weight (1):
  target focal length 50 mm within 0.1 mm
  target back focus 40 mm within 1 mm              from the last surface to the paraxial image
  target total track 60 mm within 1 mm             from the first surface to the image plane of the focus that was typed
  target spot rms 0 um within 10 um                at every field, each counts
  target distortion 0 % within 1 %                 at every field but the axis: chief ray height against f tan(field), or against the paraxial
                                                   magnification with a near object
  target geometric mtf 30 lp/mm 1 within 0.2       at every field, the lower of tangential and sagittal, from the rays alone: no diffraction
merit = sqrt(sum of weight x ((value - target) / within)^2, over the sum of the weights). 0 is a lens that meets every target.

exit codes: 0 worked out (and the limit holds), 2 a file or line that cannot be read, 3 the limit failed, 5 not checked
";

pub const HELP_OPTIMIZE: &str = "\
wave optimize: change a lens until it is near its targets

usage:
  wave optimize LENS.csv INDEX.csv, LIGHT, target ..., vary radius 1 30 .. 90 mm, vary thickness 1 2 .. 8 mm, keep edge 1 >= 1 mm
                [, starts 20] [, seed 1] [, merit <= 1] [--to new.csv]

The targets are those of wave merit --help.
  vary radius 1 30 .. 90 mm      what may change, and its range. A range of a radius does not contain 0. Also thickness 1, conic 1 (no unit)
  keep thickness 1 >= 2 mm       limits the lens has to obey, <= or >=: thickness N (glass or air after surface N), edge N (the gap at the smaller
  keep edge 1 >= 1 mm            semi diameter of surface N and the next), total track, ray angle (the largest angle of incidence of any ray
  keep ray angle <= 40 deg       on any surface)
  starts 20                      also search from 20 random lenses inside the ranges (seed 1 when not typed)
Damped least squares. It finds a good lens near its starts and does not prove that there is no better one. A lens that breaks a keep line is a
FAIL and is not written. In the file that is written the image is where the last thickness puts it.

exit codes: 0 done (and all limits hold), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum What {
    Focal,
    Back,
    Track,
    Spot,
    Distortion,
    /// At this many lp/mm.
    Mtf(f64),
}

#[derive(Clone, Debug)]
pub(super) struct Target {
    pub what: What,
    pub goal: f64,
    pub within: f64,
    pub weight: f64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Part {
    Thickness(usize),
    Edge(usize),
    Track,
    Angle,
}

#[derive(Clone, Debug)]
pub(super) struct Keep {
    pub part: Part,
    pub op: Op,
    pub lim: f64,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Knob {
    Radius(usize),
    Thickness(usize),
    Conic(usize),
}

/// What may change, between lo and hi. A radius is searched as its curvature.
#[derive(Clone, Copy, Debug)]
pub(super) struct Vary {
    pub knob: Knob,
    pub lo: f64,
    pub hi: f64,
}

/// "target focal length 50 mm within 0.1 mm weight 2", without the first word.
pub(super) fn target(cell: &str, tail: &str) -> Result<Target, String> {
    let hint = || format!("\"{cell}\": write it as target focal length 50 mm within 0.1 mm, or see: wave merit --help");
    let (rest, weight) = match tail.split_once(" weight ") {
        Some((r, w)) => (r, w.trim().parse::<f64>().ok().filter(|w| *w > 0. && w.is_finite()).ok_or_else(|| format!("\"{cell}\": a weight is a number above 0"))?),
        None => (tail, 1.),
    };
    let (value, within) = rest.split_once(" within ").ok_or_else(hint)?;
    let names = [("focal length ", What::Focal), ("back focus ", What::Back), ("total track ", What::Track), ("spot rms ", What::Spot), ("distortion ", What::Distortion), ("geometric mtf ", What::Mtf(0.))];
    let (name, mut what) = names.into_iter().find(|n| value.starts_with(n.0)).ok_or_else(hint)?;
    let mut value = value[name.len()..].trim();
    if let What::Mtf(_) = what {
        let (f, v) = value.split_once(" lp/mm ").ok_or_else(hint)?;
        what = What::Mtf(f.trim().parse::<f64>().ok().filter(|f| *f > 0. && f.is_finite()).ok_or_else(hint)?);
        value = v.trim();
    }
    let read = |s: &str| match what {
        What::Mtf(_) => number_and_unit(s).filter(|x| x.1.is_empty()).map(|x| x.0),
        What::Distortion => number_and_unit(s).filter(|x| x.1 == "%").map(|x| x.0),
        _ => mm(s),
    };
    let (goal, within) = (read(value).ok_or_else(hint)?, read(within.trim()).filter(|w| *w > 0.).ok_or_else(hint)?);
    Ok(Target { what, goal, within, weight, text: format!("{}{}", name.trim(), if let What::Mtf(f) = what { format!(" {} lp/mm", fmt(f)) } else { String::new() }) })
}

pub(super) fn surface(sys: &Sys, cell: &str, name: Option<&str>) -> Result<usize, String> {
    name.and_then(|n| sys.surfs.iter().position(|s| s.name == n)).ok_or_else(|| format!("\"{cell}\": the lens has no such surface"))
}

pub(super) fn keep(sys: &Sys, cell: &str) -> Result<Keep, String> {
    let l = limit(cell)?;
    let words: Vec<&str> = l.name.split(' ').skip(1).collect();
    let gap = |i: usize| if i + 1 < sys.surfs.len() { Ok(i) } else { Err(format!("\"{cell}\": the last surface has no neighbor after it")) };
    let part = match words.as_slice() {
        ["thickness", n] => Part::Thickness(gap(surface(sys, cell, Some(*n))?)?),
        ["edge", n] => Part::Edge(gap(surface(sys, cell, Some(*n))?)?),
        ["total", "track"] => Part::Track,
        ["ray", "angle"] => Part::Angle,
        _ => return Err(format!("\"{cell}\": keep takes thickness N, edge N, total track or ray angle")),
    };
    let words = format!("{} {}", l.value, l.unit);
    let lim = if part == Part::Angle { degrees(&words) } else { mm(&words) };
    Ok(Keep { part, op: l.op, lim: lim.ok_or_else(|| format!("\"{cell}\": the unit does not fit"))?, text: cell[4..].split(['<', '>']).next().unwrap_or("").trim().to_string() })
}

pub(super) fn vary(sys: &Sys, cell: &str, tail: &str) -> Result<Vary, String> {
    let hint = || format!("\"{cell}\": write it as vary radius 1 30 .. 90 mm, vary thickness 1 2 .. 8 mm or vary conic 1 -2 .. 0");
    let (left, right) = tail.split_once("..").ok_or_else(hint)?;
    let w: Vec<&str> = left.split_whitespace().collect();
    let (b, u) = number_and_unit(right).ok_or_else(hint)?;
    if w.len() < 3 || w.len() > 4 {
        return Err(hint());
    }
    // "30 .. 90 mm" and "30 mm .. 90 mm" are the same.
    let a: f64 = w[2].parse().ok().filter(|a: &f64| a.is_finite()).ok_or_else(hint)?;
    if w.len() == 4 && w[3] != u {
        return Err(hint());
    }
    let i = surface(sys, cell, w.get(1).copied())?;
    let (lo, hi) = (a.min(b), a.max(b));
    if !(hi > lo) {
        return Err(format!("\"{cell}\": the range is empty"));
    }
    if w[0] == "conic" {
        return if u.is_empty() { Ok(Vary { knob: Knob::Conic(i), lo, hi }) } else { Err(hint()) };
    }
    let k = mm(&format!("1 {u}")).ok_or_else(hint)?;
    let (lo, hi) = (lo * k, hi * k);
    match w[0] {
        "thickness" if i + 1 < sys.surfs.len() => Ok(Vary { knob: Knob::Thickness(i), lo, hi }),
        "thickness" => Err(format!("\"{cell}\": the last thickness is set by the focus")),
        "radius" if lo * hi > 0. => Ok(Vary { knob: Knob::Radius(i), lo: 1. / hi, hi: 1. / lo }),
        "radius" => Err(format!("\"{cell}\": a range of a radius does not contain 0")),
        _ => Err(hint()),
    }
}

/// Height of the chief ray at the plane z, for the first wavelength.
fn chief(sys: &Sys, s: &Setup, field: f64, z: f64) -> Result<f64, String> {
    let ns = sys.indices(s.waves[0])?;
    let (p, d) = launch(s, field, pupil(sys, s)?, 0., 0.);
    let (h, v) = sys.trace(&ns, &sys.places().0, p, d).map_err(|l| format!("at {} the chief ray does not arrive: such rays {}", field_name(s, field), l.word()))?;
    Ok(h[1] + (z - h[2]) * v[1] / v[2])
}

/// The value of every target, one for each field where it has fields: (index of the target, name, value).
pub(super) fn values(sys: &Sys, s: &Setup, targets: &[Target], across: usize) -> Result<Vec<(usize, String, f64)>, String> {
    let ns = sys.indices(s.waves[0])?;
    let sp = spots(sys, s, across)?;
    let mut out = vec![];
    for (i, t) in targets.iter().enumerate() {
        let mut one = |v: f64| out.push((i, t.text.clone(), v));
        match t.what {
            What::Focal => one(sys.focal(&ns).ok_or("the lens has no power, so no focal length")?),
            What::Back => one(sys.back(&ns, s.object).ok_or("the lens has no paraxial image")?),
            What::Track => one(sp.z.abs()),
            What::Spot => s.fields.iter().zip(&sp.each).for_each(|(f, e)| out.push((i, format!("{} {}", t.text, field_name(s, *f)), e.0))),
            What::Distortion => {
                let off: Vec<f64> = s.fields.iter().copied().filter(|f| f.abs() > 1e-9).collect();
                if off.is_empty() {
                    return Err("distortion needs a field off the axis".into());
                }
                // An image inside glass is smaller by its index.
                let end = ns[ns.len() - 1];
                for f in off {
                    let ideal = match s.object {
                        None => sys.focal(&ns).ok_or("the lens has no power, so no distortion")? * f.to_radians().tan() / end,
                        Some(d) => {
                            let (_, u) = sys.paraxial(&ns, d, 1., sys.surfs.len());
                            if u.abs() < 1e-12 {
                                return Err("the lens has no paraxial image, so no distortion".into());
                            }
                            f / u / end
                        }
                    };
                    out.push((i, format!("{} {}", t.text, field_name(s, f)), 100. * (chief(sys, s, f, sp.z)? - ideal) / ideal));
                }
            }
            What::Mtf(freq) => {
                for f in &s.fields {
                    let h = shoot(sys, s, *f, sp.z, across)?;
                    let n = h.at.len().max(1) as f64;
                    let along = |k: usize| {
                        let (c, q) = h.at.iter().fold((0_f64, 0_f64), |a, r| {
                            let w = 2. * PI * freq * r[k];
                            (a.0 + w.cos() / n, a.1 + w.sin() / n)
                        });
                        c.hypot(q)
                    };
                    out.push((i, format!("{} {}", t.text, field_name(s, *f)), along(0).min(along(1))));
                }
            }
        }
    }
    Ok(out)
}

/// The largest angle of incidence of any ray, in degrees. The normal lies along n2 d2 - n1 d1 (for a mirror, d2 - d1).
fn steepest(sys: &Sys, s: &Setup) -> Result<f64, String> {
    let zp = pupil(sys, s)?;
    let (zs, _) = sys.places();
    let mut most = 0_f64;
    for w in &s.waves {
        let ns = sys.indices(*w)?;
        for f in &s.fields {
            for i in 0..COARSE {
                for j in 0..COARSE {
                    let (px, py) = (i as f64 / 10. - 1., j as f64 / 10. - 1.);
                    if px * px + py * py > 1. + 1e-12 {
                        continue;
                    }
                    let (mut p, mut d) = launch(s, *f, zp, px * s.beam / 2., py * s.beam / 2.);
                    let mut n1 = 1.;
                    for (k, x) in sys.surfs.iter().enumerate() {
                        let mirror = x.glass == "MIRROR";
                        // A ray that is stopped is not in the picture; that rays are lost was said by the spot.
                        let Ok((_, h, v)) = step(x, zs[k], p, d, n1, if mirror { None } else { Some(ns[k]) }) else { break };
                        let (a, b) = if mirror { (1., 1.) } else { (n1, ns[k]) };
                        let n = [b * v[0] - a * d[0], b * v[1] - a * d[1], b * v[2] - a * d[2]];
                        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                        // Equal indices do not bend a ray and have no angle to speak of.
                        if len > 1e-9 {
                            let c = ((n[0] * d[0] + n[1] * d[1] + n[2] * d[2]) / len).abs().min(1.);
                            most = most.max(c.acos().to_degrees());
                        }
                        (p, d, n1) = (h, v, ns[k]);
                    }
                }
            }
        }
    }
    Ok(most)
}

/// The number that a keep line speaks of.
pub(super) fn kept(sys: &Sys, s: &Setup, k: &Keep) -> Result<f64, String> {
    // After a mirror light runs back and the thickness is negative. A negative thickness without a mirror is short, not long.
    let way = |i: usize| if sys.surfs[..=i].iter().filter(|x| x.glass == "MIRROR").count() % 2 == 1 { -1. } else { 1. };
    match k.part {
        Part::Thickness(i) => Ok(sys.surfs[i].t * way(i)),
        Part::Edge(i) => {
            let (a, b) = (&sys.surfs[i], &sys.surfs[i + 1]);
            let r = a.semi.min(b.semi);
            match (sag(a.c, a.k, r), sag(b.c, b.k, r)) {
                (Some(x), Some(y)) => Ok((a.t + y - x) * way(i)),
                _ => Err("a surface ends before its semi diameter".into()),
            }
        }
        Part::Track => Ok(spots(sys, s, COARSE)?.z.abs()),
        Part::Angle => steepest(sys, s),
    }
}

pub(super) fn put(sys: &Sys, all: &[Vary], x: &[f64]) -> Sys {
    let mut out = sys.clone();
    for (v, x) in all.iter().zip(x) {
        let at = v.lo + x * (v.hi - v.lo);
        match v.knob {
            Knob::Radius(i) => out.surfs[i].c = at,
            Knob::Thickness(i) => out.surfs[i].t = at,
            Knob::Conic(i) => out.surfs[i].k = at,
        }
    }
    out
}

/// The weighted residuals of the targets, then those of the keep lines at the strength `push`. None: the lens has no number.
pub(super) fn residuals(sys: &Sys, s: &Setup, targets: &[Target], keeps: &[Keep], push: f64) -> Option<Vec<f64>> {
    let v = values(sys, s, targets, COARSE).ok()?;
    let total: f64 = v.iter().map(|x| targets[x.0].weight).sum();
    let mut out: Vec<f64> = v.iter().map(|x| (x.2 - targets[x.0].goal) / targets[x.0].within * (targets[x.0].weight / total).sqrt()).collect();
    for k in keeps {
        let scale = k.lim.abs().max(0.1);
        // Aim a hair inside the limit, so that the lens ends inside and not on it.
        let short = -k.op.margin(kept(sys, s, k).ok()?, k.lim) + 1e-4 * scale;
        out.push(if short > 0. { push * short / scale } else { 0. });
    }
    out.iter().all(|r| r.is_finite()).then_some(out)
}

fn size(r: &[f64]) -> f64 {
    r.iter().map(|x| x * x).sum::<f64>()
}

/// Solves a x = b by elimination with pivoting.
pub(super) fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let n = b.len();
    for c in 0..n {
        let p = (c..n).max_by(|i, j| a[*i][c].abs().total_cmp(&a[*j][c].abs()))?;
        if !(a[p][c].abs() > 1e-300) {
            return None;
        }
        a.swap(c, p);
        b.swap(c, p);
        for r in c + 1..n {
            let f = a[r][c] / a[c][c];
            for k in c..n {
                let v = a[c][k];
                a[r][k] -= f * v;
            }
            b[r] -= f * b[c];
        }
    }
    let mut x = vec![0.; n];
    for c in (0..n).rev() {
        let sum: f64 = (c + 1..n).map(|k| a[c][k] * x[k]).sum();
        x[c] = (b[c] - sum) / a[c][c];
    }
    Some(x)
}

/// Damped least squares from x, every x between 0 and 1. Gives back where it ended and the sum of squares there.
pub(super) fn descend(f: &dyn Fn(&[f64]) -> Option<Vec<f64>>, mut x: Vec<f64>) -> Option<(Vec<f64>, f64)> {
    let mut r = f(&x)?;
    let mut now = size(&r);
    let mut damp = 1e-3;
    for _ in 0..100 {
        // One column of derivatives for each variable; the step goes inwards at the upper end of the range.
        let mut jac = vec![];
        for i in 0..x.len() {
            let h = if x[i] > 0.5 { -1e-6 } else { 1e-6 };
            let mut y = x.clone();
            y[i] += h;
            // Rays are lost a hair away: this is as far as the search goes.
            let Some(q) = f(&y) else { return Some((x, now)) };
            jac.push(q.iter().zip(&r).map(|(a, b)| (a - b) / h).collect::<Vec<f64>>());
        }
        let n = x.len();
        let before = now;
        for _ in 0..12 {
            let mut a = vec![vec![0.; n]; n];
            let mut b = vec![0.; n];
            for i in 0..n {
                for j in 0..n {
                    a[i][j] = jac[i].iter().zip(&jac[j]).map(|(p, q)| p * q).sum();
                }
                a[i][i] = a[i][i] * (1. + damp) + 1e-12;
                b[i] = -jac[i].iter().zip(&r).map(|(p, q)| p * q).sum::<f64>();
            }
            let Some(dx) = solve(a, b) else { break };
            let y: Vec<f64> = x.iter().zip(&dx).map(|(x, d)| (x + d).clamp(0., 1.)).collect();
            if let Some(q) = f(&y).filter(|q| size(q) < now) {
                now = size(&q);
                (x, r) = (y, q);
                damp = (damp * 0.2).max(1e-12);
                break;
            }
            damp = (damp * 5.).min(1e12);
        }
        if !(before - now > 1e-12 * before) {
            break;
        }
    }
    Some((x, now))
}

/// The merit from the values.
pub(super) fn merit(targets: &[Target], v: &[(usize, String, f64)]) -> f64 {
    let total: f64 = v.iter().map(|x| targets[x.0].weight).sum();
    (v.iter().map(|x| targets[x.0].weight * ((x.2 - targets[x.0].goal) / targets[x.0].within).powi(2)).sum::<f64>() / total).sqrt()
}

/// A value of a target with its unit.
fn show(t: &Target, v: f64) -> String {
    match t.what {
        What::Spot => format!("{} um", um(v)),
        What::Distortion => format!("{} %", d3(v)),
        What::Mtf(_) => d3(v),
        _ => format!("{} mm", d3(v)),
    }
}

/// The lines of the answer for a lens: its merit against a limit, and each target.
pub(super) fn answer(sys: &Sys, s: &Setup, targets: &[Target], lim: Option<f64>) -> Result<(f64, Vec<Item>), String> {
    let (c, f) = (values(sys, s, targets, COARSE)?, values(sys, s, targets, FINE)?);
    let (mc, mf) = (merit(targets, &c), merit(targets, &f));
    let mut items = vec![];
    if let Some(lim) = lim {
        let text = format!("{} against <= {}", fmt(mf), fmt(lim));
        items.push(match (Op::Le.holds(mc, lim), Op::Le.holds(mf, lim)) {
            (true, true) => Item::new("merit", V::Pass, text),
            (false, false) => Item::new("merit", V::Fail, text),
            _ => Item::nc("merit", format!("{text}; a coarser grid of rays gives {}, so it is too close to call", fmt(mc))),
        });
    }
    for (i, name, v) in &f {
        let t = &targets[*i];
        items.push(Item::tagged("Target", name, V::Pass, format!("{}, wanted {}, off by {} times its scale of {}, weight {}", show(t, *v), show(t, t.goal), d3((v - t.goal) / t.within), show(t, t.within), fmt(t.weight))));
    }
    Ok((mf, items))
}

struct Ask {
    targets: Vec<Target>,
    lim: Option<f64>,
    /// Cells that are neither light nor targets.
    rest: Vec<String>,
}

fn ask(sys: &Sys, all: &[String]) -> Result<(Setup, Ask), String> {
    // A target line has no limit sign and starts with its own word, so the cells of the light are found first.
    let (s, cells) = setup(sys, all)?;
    let mut a = Ask { targets: vec![], lim: None, rest: vec![] };
    for cell in cells {
        let low = cell.to_lowercase();
        if let Some(t) = low.strip_prefix("target ") {
            let t = target(&cell, t.trim())?;
            if a.targets.iter().any(|x| x.what == t.what) {
                return Err(format!("\"{cell}\": this target is given twice"));
            }
            a.targets.push(t);
        } else if low.starts_with("merit") {
            let l = limit(&cell)?;
            if l.name != "merit" || l.op != Op::Le || !l.unit.is_empty() || a.lim.replace(l.value).is_some() {
                return Err(format!("\"{cell}\": write it once, as merit <= 1"));
            }
        } else {
            a.rest.push(cell);
        }
    }
    if a.targets.is_empty() {
        return Err("no target is given: write target focal length 50 mm within 0.1 mm".into());
    }
    Ok((s, a))
}

pub fn run_merit(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP_MERIT.into(), ..Outcome::default() };
    }
    let (sys, all, json) = match start("merit", args) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let (s, a) = match ask(&sys, &all) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    if let Some(c) = a.rest.first() {
        return bad(&format!("\"{c}\" is not read by merit; see: wave merit --help"));
    }
    match answer(&sys, &s, &a.targets, a.lim) {
        Ok((m, items)) => finish(&format!("Merit {}.", fmt(m)), &[], &items, json),
        Err(e) => finish("No merit.", &[], &[Item::nc("merit", e)], json),
    }
}

pub fn run_optimize(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP_OPTIMIZE.into(), ..Outcome::default() };
    }
    let (mut to, mut words) = (None, vec![]);
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--to" {
            i += 1;
            match args.get(i) {
                Some(p) if to.is_none() && p.to_lowercase().ends_with(".csv") => to = Some(p.clone()),
                _ => return bad("--to takes one new file name ending in .csv"),
            }
        } else {
            words.push(args[i].clone());
        }
        i += 1;
    }
    let (sys, all, json) = match start("optimize", &words) {
        Ok(x) => x,
        Err(o) => return o,
    };
    let (s, a) = match ask(&sys, &all) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    let (mut varies, mut keeps): (Vec<Vary>, Vec<Keep>) = (vec![], vec![]);
    let (mut starts, mut seed) = (None, None);
    for cell in &a.rest {
        let low = cell.to_lowercase();
        let (word, tail) = low.split_once(' ').unwrap_or((low.as_str(), ""));
        let done: Result<(), String> = match word {
            "vary" => vary(&sys, cell, tail).and_then(|v| {
                if varies.iter().any(|x| x.knob == v.knob) {
                    return Err(format!("\"{cell}\": this one is given twice"));
                }
                varies.push(v);
                Ok(())
            }),
            "keep" => keep(&sys, cell).map(|k| keeps.push(k)),
            "starts" => match tail.trim().parse::<usize>() {
                Ok(n) if n <= 1000 && starts.replace(n).is_none() => Ok(()),
                _ => Err("starts is a whole number up to 1000, given once".into()),
            },
            "seed" => match tail.trim().parse::<u64>() {
                Ok(n) if seed.replace(n).is_none() => Ok(()),
                _ => Err("seed is a whole number, given once".into()),
            },
            _ => Err(format!("\"{cell}\" is not read by optimize; see: wave optimize --help")),
        };
        if let Err(e) = done {
            return bad(&e);
        }
    }
    if varies.is_empty() {
        return bad("nothing may change: write vary radius 1 30 .. 90 mm. For the number alone use wave merit");
    }
    let mut x0 = vec![];
    for v in &varies {
        let now = match v.knob {
            Knob::Radius(i) => sys.surfs[i].c,
            Knob::Thickness(i) => sys.surfs[i].t,
            Knob::Conic(i) => sys.surfs[i].k,
        };
        x0.push(((now - v.lo) / (v.hi - v.lo)).clamp(0., 1.));
    }
    let (starts, seed) = (starts.unwrap_or(0), seed.unwrap_or(1));
    let mut rng = Rng(seed);
    let mut from = vec![x0];
    from.extend((0..starts).map(|_| varies.iter().map(|_| rng.uniform()).collect::<Vec<f64>>()));
    let obeys = |x: &Sys| keeps.iter().all(|k| kept(x, &s, k).is_ok_and(|v| k.op.holds(v, k.lim)));
    // The best lens so far: whether it obeys, its merit, and the lens.
    let mut found: Option<(bool, f64, Sys)> = None;
    let mut worked = 0;
    for start in from {
        let mut x = start;
        let mut push = 100.;
        let end = loop {
            let f = |x: &[f64]| residuals(&put(&sys, &varies, x), &s, &a.targets, &keeps, push);
            let Some((y, _)) = descend(&f, x) else { break None };
            let lens = put(&sys, &varies, &y);
            if push > 1e8 || obeys(&lens) {
                break Some(lens);
            }
            x = y;
            push *= 10.;
        };
        let Some(lens) = end else { continue };
        let Ok(v) = values(&lens, &s, &a.targets, COARSE) else { continue };
        worked += 1;
        let (ok, m) = (obeys(&lens), merit(&a.targets, &v));
        if found.as_ref().is_none_or(|b| (ok && !b.0) || (ok == b.0 && m < b.1)) {
            found = Some((ok, m, lens));
        }
    }
    let Some((_, _, lens)) = found else {
        return finish("No lens was found.", &[], &[Item::nc("merit", "rays are lost, or the lens has no image, at every start; type a lens that works first, or allow vignetting".into())], json);
    };
    let old = values(&sys, &s, &a.targets, FINE).map_or("no number".to_string(), |v| fmt(merit(&a.targets, &v)));
    let (m, mut items) = match answer(&lens, &s, &a.targets, a.lim) {
        Ok(x) => x,
        Err(e) => return finish("No merit.", &[], &[Item::nc("merit", e)], json),
    };
    for k in &keeps {
        let u = if k.part == Part::Angle { "deg" } else { "mm" };
        items.push(match kept(&lens, &s, k) {
            Ok(v) => Item::new(&k.text, if k.op.holds(v, k.lim) { V::Pass } else { V::Fail }, format!("{} {u} against {} {} {u}", fmt(v), k.op.sign(), fmt(k.lim))),
            Err(e) => Item::nc(&k.text, e),
        });
    }
    let mut notes = vec![];
    for v in &varies {
        let (what, was, is) = match v.knob {
            Knob::Radius(i) => (format!("radius {}", sys.surfs[i].name), 1. / sys.surfs[i].c, 1. / lens.surfs[i].c),
            Knob::Thickness(i) => (format!("thickness {}", sys.surfs[i].name), sys.surfs[i].t, lens.surfs[i].t),
            Knob::Conic(i) => (format!("conic {}", sys.surfs[i].name), sys.surfs[i].k, lens.surfs[i].k),
        };
        let ends = if let Knob::Radius(_) = v.knob { (1. / v.hi, 1. / v.lo) } else { (v.lo, v.hi) };
        let edge = if [ends.0, ends.1].iter().any(|e| (is - e).abs() <= 1e-6 * e.abs().max(1.)) { ", at the end of its range" } else { "" };
        items.push(Item::tagged("Changed", &what, V::Pass, format!("{} to {}{edge}", if was.is_finite() { fmt(was) } else { "inf".into() }, fmt(is))));
    }
    notes.push(format!("Searched from {} lenses ({worked} gave a lens), seed {seed}. There may be a better lens.", starts + 1));
    if let Some(p) = to {
        if items.iter().any(|i| i.v != V::Pass) {
            notes.push(format!("{p} was not written, because a limit does not hold."));
        } else {
            let last = lens.surfs.len() - 1;
            let z = match spots(&lens, &s, FINE) {
                Ok(x) => x.z,
                Err(e) => return bad(&e),
            };
            let end = z - lens.places().0[last];
            let mut text = String::from("surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n");
            for (i, x) in lens.surfs.iter().enumerate() {
                let r = if x.c == 0. { "inf".to_string() } else { format!("{}", 1. / x.c) };
                text.push_str(&format!("{},{r},{},{},{},{}\n", x.name, if i == last { end } else { x.t }, x.glass, x.semi, x.k));
            }
            // create_new: a file that is there is never written over.
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes())) {
                Ok(()) => notes.push(format!("Written to {p}.")),
                Err(e) => return bad(&format!("{p} could not be written: {e}")),
            }
        }
    }
    finish(&format!("Merit {old} before, {} after.", fmt(m)), &notes, &items, json)
}
