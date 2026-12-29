//! `wave calc ...`: closed-form first-order optics, Gaussian beams and fibres, each result optionally held against a
//! required value. Field job list rows 94 (Gaussian beam), 95 (ABCD train, with row 34's first-order layout), 90 (fibre
//! NA, V number, cutoff) and 89 (fibre coupling). Paraxial and closed-form only: nothing here traces a real ray.
//!
//! Sign conventions (stated once, used everywhere):
//! - Light runs left to right. A train starts at its start plane (the object, and the beam waist when one is given).
//! - `space d` moves right by d. A leading space is the object distance: positive for a real object left of the first
//!   element.
//! - `lens f`: a thin lens, f > 0 converges, f < 0 diverges, f = 0 is refused.
//! - `surface R to n`: refraction into index n at a sphere of radius R, R > 0 when its centre is to the right (Hecht,
//!   Optics 5th ed, sec 5.2 and 6.2). `surface flat to n` is a plane.
//! - Image distance is measured from the last lens or surface (a space after it does not count): positive is a real image to its right, negative a virtual image
//!   to its left. Magnification is negative for an inverted image.
//! - Ray vector (height y, angle u) with real angles; element matrices as in Hecht 6.2 and Saleh and Teich, Fundamentals
//!   of Photonics 2nd ed, sec 1.4.

use quarter_report::{Answer, Cell, Part, Report, Source, Table, Verdict};
use serde_json::{json, Value};
use std::f64::consts::PI;

use super::{beside, fail, fmt, limit, norm, number_and_unit, same, Outcome};

pub const HELP: &str = "\
wave calc: first-order optics, Gaussian beams and fibres, closed form

usage:
  wave calc KIND, INPUT, INPUT, ... [, QUANTITY >= LIMIT]   one line, the results printed
  wave calc DESIGN.csv [--json] [--to report.html|.xlsx]     one such line per row, each limit checked

kinds and inputs (units required on lengths and angles):
  beam, wavelength 1064 nm, waist 0.5 mm [, m2 1.3] [, index 1] [, at 1 m]
      rayleigh range, depth of focus, divergence (half angle), full divergence;
      with at: beam radius, beam diameter, wavefront radius at that distance from the waist
  train, [wavelength 1064 nm, waist 1 mm, m2 1.0,] [aperture 25 mm,] space 300 mm, lens 100 mm,
         space 5 mm, surface 50 mm to 1.5168, space 4 mm, surface -50 mm to 1, ...
      efl, bfd, ffd, image distance, virtual image distance, magnification;
      ffd is from the front focal point to the first lens or surface, bfd from the last one to the back focal point;
      image distance, exit pupil position and waist distance are from the last one too: a space after it moves none of them;
      with aperture: f number, working f number, numerical aperture;
      with stop 10 mm at its place in the line (the aperture stop, a diameter; instead of aperture):
      entrance pupil position (from the first lens or surface), entrance pupil diameter,
      exit pupil position (from the last one), exit pupil diameter; positive is to the right;
      the f numbers are then those of the stop;
      with wavelength and waist (waist at the start plane, thin lenses and spaces only):
      waist after, waist distance, beam radius at end
  fibre, core index 1.4682, cladding index 1.4629, core radius 4.1 um, wavelength 1550 nm
      numerical aperture, acceptance angle, v number, cutoff wavelength,
      mode field radius, mode field diameter (Marcuse, only for v number 1.2 to 2.4)
  coupling, mode radius 5.2 um [, second mode radius 4.6 um] [, offset 1 um] [, tilt 0.5 deg,
            wavelength 1550 nm] [, index 1]
      efficiency (%), loss (dB)
  display, pixels 2064, field of view 96 deg      average pixels per degree
  display, pixel 24 um, focal length 22 mm        centre pixels per degree
      both sets of inputs in one line give both; the field of view is the full angle that these pixels fill

A line without a leading space has its object at infinity: the image is then at bfd, and image
distance has no value.

A last cell such as `rayleigh range >= 500 mm`, `efl 99 .. 101 mm` or `v number <= 2.405` is a
requirement: PASS, FAIL with its margin, or Not checked when the quantity has no finite value
(image at infinity, afocal system, waist inside a glass). A value equal to its limit holds.

A virtual image shows a negative image distance, and a limit on it is Not checked: a screen or a
sensor cannot stand there. When a virtual image is what you want (a magnifier), ask for its size
to the left of the last element: `virtual image distance 95 .. 105 mm`, or write negative limits.

The aperture is the beam diameter at the first element. With a leading space the object is at a
finite distance: the cone at the image is then the working f number, f (1 - m) / D for a thin
lens, and the numerical aperture is that of this cone. f / D alone is not held against a limit.
A line whose f number comes out under 0.5 is refused: no lens in air is that fast.

Conventions: light runs left to right; a leading space is the object distance; a lens f > 0
converges; a surface radius R > 0 has its centre to the right, and inf or flat is a flat surface; image distance > 0 is a real
image right of the last element, < 0 a virtual image. Paraxial only: no aberrations.

--json and --to report.html|.xlsx work for one line and for a file.

exit codes: 0 all held (or no limits), 2 a line that cannot be read, 3 a limit failed, 5 one not checked
";

// ---------------------------------------------------------------- units

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dim {
    /// Base: millimetre.
    Length,
    /// Base: radian.
    Angle,
    /// Base: percent.
    Percent,
    /// Base: decibel.
    Db,
    /// A pure number: index, M squared, V number, NA, f-number, magnification.
    Plain,
    /// Base: watt.
    Power,
    /// Base: watt per square metre.
    Irradiance,
    /// Base: electron.
    Electrons,
    /// Base: photon.
    Photons,
    /// Base: line pair per millimetre.
    LinePairs,
    /// Base: pixel per degree.
    PixDeg,
    /// Base: second.
    Time,
    /// Base: electron per second.
    ElectronRate,
    /// Base: watt per steradian.
    RadiantIntensity,
    /// Base: watt per steradian and square metre.
    Radiance,
    /// Base: lumen.
    Flux,
    /// Base: candela.
    Intensity,
    /// Base: lux.
    Illuminance,
    /// Base: candela per square metre.
    Luminance,
    /// Base: lumen per watt.
    Efficacy,
    /// Base: one per kelvin.
    Expansion,
    /// Base: degree Celsius.
    Celsius,
}

/// The kind of a unit and its factor to the base of that kind.
pub fn unit(u: &str) -> Option<(Dim, f64)> {
    // A megawatt is not a milliwatt: the one letter whose size counts, so it is read before the case is dropped.
    if u.trim().starts_with("MW") || u.trim().starts_with("Mw") {
        return match u.trim() {
            "MW" => Some((Dim::Power, 1e6)),
            _ => None,
        };
    }
    let u = u.trim().to_lowercase().replace('²', "2").replace("^2", "2");
    Some(match u.as_str() {
        "" => (Dim::Plain, 1.),
        "nm" => (Dim::Length, 1e-6),
        "um" | "µm" | "μm" | "micron" => (Dim::Length, 1e-3),
        "mm" => (Dim::Length, 1.),
        "cm" => (Dim::Length, 10.),
        "m" => (Dim::Length, 1000.),
        "rad" => (Dim::Angle, 1.),
        "mrad" => (Dim::Angle, 1e-3),
        "urad" | "µrad" | "μrad" => (Dim::Angle, 1e-6),
        "deg" | "degree" | "degrees" | "°" => (Dim::Angle, PI / 180.),
        "arcmin" => (Dim::Angle, PI / 180. / 60.),
        "arcsec" => (Dim::Angle, PI / 180. / 3600.),
        "%" | "percent" => (Dim::Percent, 1.),
        "fraction" => (Dim::Percent, 100.),
        "db" => (Dim::Db, 1.),
        "w" => (Dim::Power, 1.),
        "kw" => (Dim::Power, 1e3),
        "mw" => (Dim::Power, 1e-3),
        "uw" | "µw" | "μw" => (Dim::Power, 1e-6),
        "w/m2" => (Dim::Irradiance, 1.),
        "w/cm2" => (Dim::Irradiance, 1e4),
        "mw/cm2" => (Dim::Irradiance, 10.),
        "uw/cm2" | "µw/cm2" | "μw/cm2" => (Dim::Irradiance, 1e-2),
        "mw/m2" => (Dim::Irradiance, 1e-3),
        "e" | "e-" | "electrons" => (Dim::Electrons, 1.),
        "ke" | "ke-" => (Dim::Electrons, 1e3),
        "photons" | "ph" => (Dim::Photons, 1.),
        "lp/mm" | "cycles/mm" => (Dim::LinePairs, 1.),
        "ppd" | "pixels/degree" => (Dim::PixDeg, 1.),
        "s" => (Dim::Time, 1.),
        "ms" => (Dim::Time, 1e-3),
        "us" | "µs" | "μs" => (Dim::Time, 1e-6),
        "e/s" | "e-/s" => (Dim::ElectronRate, 1.),
        "ke/s" | "ke-/s" => (Dim::ElectronRate, 1e3),
        "w/sr" => (Dim::RadiantIntensity, 1.),
        "mw/sr" => (Dim::RadiantIntensity, 1e-3),
        "w/sr/m2" => (Dim::Radiance, 1.),
        "mw/sr/m2" => (Dim::Radiance, 1e-3),
        "lm" | "lumen" | "lumens" => (Dim::Flux, 1.),
        "cd" | "candela" => (Dim::Intensity, 1.),
        "mcd" => (Dim::Intensity, 1e-3),
        "lx" | "lux" => (Dim::Illuminance, 1.),
        "cd/m2" | "nit" | "nits" => (Dim::Luminance, 1.),
        "lm/w" => (Dim::Efficacy, 1.),
        "ppm/k" | "um/m/k" | "µm/m/k" | "μm/m/k" => (Dim::Expansion, 1e-6),
        "1/k" => (Dim::Expansion, 1.),
        "c" | "°c" | "degc" => (Dim::Celsius, 1.),
        _ => return None,
    })
}

// ---------------------------------------------------------------- results

/// One computed quantity. `value` is in the base unit of `dim`; it is shown in `show` (a unit from `unit`).
#[derive(Clone, Debug, PartialEq)]
pub struct Out {
    pub name: &'static str,
    /// Err: why it has no finite value.
    pub value: Result<f64, String>,
    pub dim: Dim,
    pub show: &'static str,
    /// The least and the most that it is when one of the readings is left out, where a calculator looks at that. Infinite: without one there is no answer.
    pub ends: Option<(f64, f64)>,
}

impl Out {
    pub(crate) fn ok(name: &'static str, value: f64, dim: Dim, show: &'static str) -> Out {
        Out { name, value: Ok(value), dim, show, ends: None }
    }
    pub(crate) fn none(name: &'static str, why: &str, dim: Dim, show: &'static str) -> Out {
        Out { name, value: Err(why.into()), dim, show, ends: None }
    }
    /// The value in the unit it is shown in.
    pub fn shown(&self) -> Option<f64> {
        let k = unit(self.show).map_or(1., |d| d.1);
        self.value.as_ref().ok().map(|v| v / k)
    }
    /// The value with its unit, or why there is none.
    fn said(&self) -> String {
        match &self.value {
            Ok(_) => format!("{}{}{}", fmt(self.shown().unwrap_or(f64::NAN)), if self.show.is_empty() { "" } else { " " }, self.show),
            Err(why) => format!("none: {why}"),
        }
    }
    fn line(&self) -> String {
        format!("{:<22} {}", self.name, self.said())
    }
}

/// Every quantity a line names, then the requirement if it has one.
#[derive(Clone, Debug)]
pub struct Line {
    pub kind: String,
    pub outs: Vec<Out>,
    pub req: Option<Need>,
    /// What a reader has to know beside the numbers: what was typed and is only repeated, and what is not covered.
    pub notes: Vec<String>,
    /// Files that the line reads.
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug)]
pub struct Need {
    pub name: String,
    /// In the base unit.
    pub least: Option<f64>,
    pub most: Option<f64>,
}

impl Line {
    pub fn get(&self, name: &str) -> Option<&Out> {
        self.outs.iter().find(|o| o.name == name)
    }
    /// The value of a quantity in the unit it is shown in, if it has one.
    pub fn value(&self, name: &str) -> Option<f64> {
        self.get(name).and_then(Out::shown)
    }
}

// ---------------------------------------------------------------- reading a line

/// "waist 0.5 mm" -> ("waist", 0.5, "mm"). "lens -50 mm" -> ("lens", -50, "mm"). "m2 1.3" -> ("m2", 1.3, "").
pub(crate) fn input(cell: &str) -> Option<(String, f64, String)> {
    let toks: Vec<&str> = cell.split_whitespace().collect();
    let at = toks.iter().position(|t| t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) && number_and_unit(t).is_some())?;
    let name = norm(&toks[..at].join(" "));
    let (v, u) = number_and_unit(&toks[at..].join(" "))?;
    Some((name, v, u))
}

/// The byte where the first word that is a number starts: "efl 99 .. 101 mm" -> 4.
fn first_number_at(s: &str) -> Option<usize> {
    let mut prev_space = true;
    for (i, ch) in s.char_indices() {
        if prev_space && !ch.is_whitespace() && s[i..].split_whitespace().next().is_some_and(|t| t.parse::<f64>().is_ok()) {
            return Some(i);
        }
        prev_space = ch.is_whitespace();
    }
    None
}

pub(crate) fn measure(name: &str, v: f64, u: &str, want: Dim) -> Result<f64, String> {
    match unit(u) {
        Some((d, k)) if d == want && (v * k).is_finite() => Ok(v * k),
        Some((d, _)) if d == want => Err(format!("{name} is too large a number")),
        Some((Dim::Plain, _)) => Err(format!("{name} needs a unit")),
        _ => Err(format!("the unit \"{u}\" does not fit {name}")),
    }
}

pub enum Elem {
    Space(f64),
    Lens(f64),
    /// Radius (infinite for flat), index after.
    Surface(f64, f64),
}

type M = [[f64; 2]; 2];

/// The matrix of elements that start in a medium of index n1, and the index they end in.
fn system(elems: &[Elem], mut n1: f64) -> (M, f64) {
    let mut m: M = [[1., 0.], [0., 1.]];
    for e in elems {
        let e_m: M = match *e {
            Elem::Space(d) => [[1., d], [0., 1.]],
            Elem::Lens(f) => [[1., 0.], [-1. / f, 1.]],
            Elem::Surface(r, n2) => {
                let p = if r.is_infinite() { 0. } else { -(n2 - n1) / (n2 * r) };
                let e = [[1., 0.], [p, n1 / n2]];
                n1 = n2;
                e
            }
        };
        m = mul(e_m, m);
    }
    (m, n1)
}

fn mul(a: M, b: M) -> M {
    [[a[0][0] * b[0][0] + a[0][1] * b[1][0], a[0][0] * b[0][1] + a[0][1] * b[1][1]], [a[1][0] * b[0][0] + a[1][1] * b[1][0], a[1][0] * b[0][1] + a[1][1] * b[1][1]]]
}

/// The requirement, taken off the end: the last cell when it carries a limit, as its quantity and the limit.
pub(crate) fn take_need(body: &mut Vec<&str>) -> Option<(String, String)> {
    let last = *body.last()?;
    let op = ["<=", ">=", "≤", "≥"].iter().filter_map(|o| last.find(o)).min();
    let at = op.or_else(|| if last.contains("..") { first_number_at(last) } else { None })?;
    body.pop();
    let (n, l) = last.split_at(at);
    Some((norm(n), l.trim().to_string()))
}

/// The requirement in the unit of the quantity it names.
pub(crate) fn bind_need(kind: &str, outs: &[Out], need: Option<(String, String)>) -> Result<Option<Need>, String> {
    let Some((name, lim)) = need else { return Ok(None) };
    let Some(o) = outs.iter().find(|o| o.name == name) else {
        return Err(format!("\"{name}\" is not a result of {kind}; it gives: {}", outs.iter().map(|o| o.name).collect::<Vec<_>>().join(", ")));
    };
    let (lo, hi, u) = limit(&lim)?;
    let k = match unit(&u) {
        Some((d, k)) if d == o.dim => k,
        _ if u.is_empty() => return Err(format!("the limit of {name} needs a unit such as {}", o.show)),
        _ => return Err(format!("the unit \"{u}\" does not fit {name} (shown in {})", if o.show.is_empty() { "a plain number" } else { o.show })),
    };
    let (least, most) = (lo.map(|v| v * k), hi.map(|v| v * k));
    if least.iter().chain(&most).any(|v| !v.is_finite()) {
        return Err(format!("the limit of {name} is too large a number"));
    }
    Ok(Some(Need { name, least, most }))
}

/// A number that ran over the largest a computer holds is no result, and must not pass a ">=" limit. An f number or a pupil
/// of 0 ran under the smallest, and must not pass a "<=" limit.
pub(crate) fn finite(mut outs: Vec<Out>) -> Vec<Out> {
    for o in &mut outs {
        let above_0 = matches!(o.name, "f number" | "working f number" | "numerical aperture" | "entrance pupil diameter" | "exit pupil diameter");
        if o.value.as_ref().is_ok_and(|v| !v.is_finite() || (above_0 && *v <= 0.)) {
            o.value = Err("the inputs are too large or too small to calculate with".into());
        }
    }
    outs
}

/// Parse one design line into its results. Errors name what is wrong; a caller adds the line number.
pub fn calc_line(line: &str) -> Result<Line, String> {
    let cells: Vec<&str> = line.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
    let Some(head) = cells.first() else { return Err("an empty line".into()) };
    let kind = norm(head);
    let mut body: Vec<&str> = cells[1..].to_vec();
    let need = take_need(&mut body);
    let mut inputs: Vec<(String, f64, String)> = vec![];
    let mut elems: Vec<Elem> = vec![];
    // Before which element the stop stands, and its diameter.
    let mut stop: Option<(usize, f64)> = None;
    let mut medium = 1.0_f64;
    for c in &body {
        // Not norm(): it would turn the sign of "surface -50 mm" into a space.
        let lc = c.trim().to_lowercase();
        if kind == "train" && lc.starts_with("surface") {
            let rest = lc.strip_prefix("surface").unwrap().trim();
            let (r, n) = rest.split_once(" to ").ok_or_else(|| format!("\"{c}\" should read: surface 50 mm to 1.5168 (or surface inf to 1 for a flat one)"))?;
            let n: f64 = n.trim().parse().ok().filter(|n: &f64| n.is_finite() && *n >= 1.).ok_or_else(|| format!("the index after \"to\" in \"{c}\" must be a number of 1 or more"))?;
            let r = if super::radius::is_flat(r) {
                f64::INFINITY
            } else {
                let (v, u) = number_and_unit(r).ok_or_else(|| format!("the radius in \"{c}\" is not a number; a flat surface is inf or flat"))?;
                let r = measure("a surface radius", v, &u, Dim::Length)?;
                if r == 0. {
                    return Err(format!("\"{c}\": a radius of 0 is not a surface"));
                }
                r
            };
            elems.push(Elem::Surface(r, n));
            medium = n;
            continue;
        }
        let (name, v, u) = input(c).ok_or_else(|| format!("\"{c}\" should read: a name and a number, such as waist 0.5 mm"))?;
        if name.is_empty() {
            return Err(format!("\"{c}\" is a number with no name before it. A decimal comma splits a number in two: write 0.5 and not 0,5"));
        }
        if kind == "train" && name == "stop" {
            let d = measure(&name, v, &u, Dim::Length)?;
            if d <= 0. {
                return Err("stop is a diameter and must be above 0".into());
            }
            if stop.is_some() {
                return Err("stop is given twice: one opening limits the light on the axis".into());
            }
            stop = Some((elems.len(), d));
            continue;
        }
        if kind == "train" && (name == "space" || name == "lens") {
            let d = measure(&name, v, &u, Dim::Length)?;
            if name == "lens" {
                if d == 0. {
                    return Err("a lens of focal length 0 is not a lens".into());
                }
                elems.push(Elem::Lens(d));
            } else {
                elems.push(Elem::Space(d));
            }
            continue;
        }
        if inputs.iter().any(|i| i.0 == name) {
            return Err(format!("{name} is given twice"));
        }
        inputs.push((name, v, u));
    }
    let take = |name: &str, d: Dim| -> Result<Option<f64>, String> {
        match inputs.iter().find(|i| i.0 == name) {
            None => Ok(None),
            Some((n, v, u)) => {
                let x = measure(n, *v, u, d)?;
                if d == Dim::Plain && !u.is_empty() {
                    return Err(format!("{n} is a plain number, without \"{u}\""));
                }
                Ok(Some(x))
            }
        }
    };
    let positive = |name: &str, x: Option<f64>| -> Result<Option<f64>, String> {
        match x {
            Some(v) if v <= 0. => Err(format!("{name} must be above 0")),
            _ => Ok(x),
        }
    };
    let known: &[&str] = match kind.as_str() {
        "beam" => &["wavelength", "waist", "m2", "index", "at"],
        "train" => &["wavelength", "waist", "m2", "aperture"],
        "fibre" | "fiber" => &["core index", "cladding index", "core radius", "wavelength"],
        "coupling" => &["mode radius", "second mode radius", "offset", "tilt", "wavelength", "index"],
        "display" => &["pixels", "field of view", "pixel", "focal length"],
        _ => return Err(format!("\"{head}\" is not a kind Wave calculates: beam, train, fibre, coupling, display")),
    };
    if let Some(i) = inputs.iter().find(|i| !known.contains(&i.0.as_str())) {
        return Err(format!("\"{}\" is not an input of {kind}; it takes: {}", i.0, known.join(", ")));
    }
    let m2 = take("m2", Dim::Plain)?.unwrap_or(1.);
    if m2 < 1. {
        return Err("m2 (beam quality) is 1 or more".into());
    }
    let index = take("index", Dim::Plain)?.unwrap_or(1.);
    if index < 1. {
        return Err("index must be 1 or more".into());
    }
    let wl = positive("wavelength", take("wavelength", Dim::Length)?)?;
    let outs = match kind.as_str() {
        "beam" => {
            let must = |x: Option<f64>, n: &str| x.ok_or_else(|| format!("beam needs {n}"));
            let wl = must(wl, "wavelength")?;
            let w0 = must(positive("waist", take("waist", Dim::Length)?)?, "waist")?;
            beam(wl, w0, m2, index, take("at", Dim::Length)?)
        }
        "train" => {
            if elems.is_empty() {
                return Err("a train needs at least one space, lens or surface".into());
            }
            let w0 = positive("waist", take("waist", Dim::Length)?)?;
            let ap = positive("aperture", take("aperture", Dim::Length)?)?;
            if stop.is_some() && ap.is_some() {
                return Err("give stop or aperture, not both: aperture is the beam at the first element, stop is the opening at its place in the line".into());
            }
            if stop.is_some() && elems.iter().all(|e| matches!(e, Elem::Space(_))) {
                return Err("a stop needs a lens or a surface in the line".into());
            }
            train(&elems, medium, wl, w0, m2, ap, stop)
        }
        "fibre" | "fiber" => {
            let n1 = take("core index", Dim::Plain)?.ok_or("fibre needs core index")?;
            let n2 = take("cladding index", Dim::Plain)?.ok_or("fibre needs cladding index")?;
            let a = positive("core radius", take("core radius", Dim::Length)?)?.ok_or("fibre needs core radius")?;
            let wl = wl.ok_or("fibre needs wavelength")?;
            if n2 < 1. || n1 <= n2 {
                return Err("the core index must be above the cladding index, and both 1 or more".into());
            }
            fibre(n1, n2, a, wl)
        }
        "display" => {
            let deg = 180. / PI;
            let px = take("pixels", Dim::Plain)?;
            let fov = positive("field of view", take("field of view", Dim::Angle)?)?.map(|a| a * deg);
            let pitch = positive("pixel", take("pixel", Dim::Length)?)?;
            let f = positive("focal length", take("focal length", Dim::Length)?)?;
            if px.is_some_and(|p| p < 1. || p.fract() != 0.) {
                return Err("pixels is a whole number of 1 or more: how many lie across the field of view".into());
            }
            if fov.is_some_and(|a| a > 360.) {
                return Err("field of view is at most 360 deg".into());
            }
            if px.is_some() != fov.is_some() {
                return Err(format!("display needs {} too: average pixels per degree is pixels over field of view", if px.is_some() { "field of view" } else { "pixels" }));
            }
            if pitch.is_some() != f.is_some() {
                return Err(format!("display needs {} too: centre pixels per degree comes from pixel and focal length", if pitch.is_some() { "focal length" } else { "pixel" }));
            }
            if px.is_none() && pitch.is_none() {
                return Err("display needs pixels and field of view, or pixel and focal length".into());
            }
            ppd(px.zip(fov), pitch.zip(f))
        }
        _ => {
            let w1 = positive("mode radius", take("mode radius", Dim::Length)?)?.ok_or("coupling needs mode radius")?;
            let w2 = positive("second mode radius", take("second mode radius", Dim::Length)?)?.unwrap_or(w1);
            let d = take("offset", Dim::Length)?.unwrap_or(0.);
            let t = take("tilt", Dim::Angle)?.unwrap_or(0.);
            if t != 0. && wl.is_none() {
                return Err("a tilt needs the wavelength".into());
            }
            coupling(w1, w2, d, t, wl.unwrap_or(1.), index)
        }
    };
    let outs = finite(outs);
    // As in `nyquist` and `snr`. 0.5 itself is taken, with a rounding step.
    if kind == "train" {
        if let Some((o, v)) = outs.iter().filter(|o| matches!(o.name, "f number" | "working f number")).find_map(|o| o.value.as_ref().ok().filter(|v| **v < 0.5 * (1. - 1e-9)).map(|v| (o, *v))) {
            return Err(format!("the {} would be {}, and it is 0.5 or more: no lens in air is faster. Check the aperture and the focal lengths", o.name, fmt(v)));
        }
    }
    let aperture_of_cone = kind == "train" && outs.iter().any(|o| o.name == "numerical aperture" && o.value.is_ok());
    let req = bind_need(&kind, &outs, need)?;
    let mut notes = vec![];
    if stop.is_some() {
        notes.push("The stop is taken as the one opening that limits the light on the axis. The edges of the lenses were not typed and nobody checked that they are wide enough.".to_string());
    }
    if aperture_of_cone {
        notes.push("The numerical aperture is sin(atan(1 / (2 N))), from the straight edge ray of the thin lens. A lens corrected for coma (the sine condition of Abbe) has 1 / (2 N), which is more: 0.8 % at f/4, 3 % at f/2 and 12 % at f/1. A limit that lies between the two is Not checked.".to_string());
    }
    if kind == "display" {
        notes.push("The average is spread evenly over the field of view. A lens with distortion has more pixels per degree at one place and fewer at another, so an average says nothing about the centre. The centre value takes the display to lie in the focal plane.".to_string());
    }
    Ok(Line { kind, outs, req, notes, sources: vec![] })
}

// ---------------------------------------------------------------- the formulas

/// Pixels per degree. Over the field: pixels / field of view (VR/AR Wiki, "Pixels per degree", opened 2026-12-21, with the
/// example 2000 pixels over 100 deg = 20). At the centre: a pixel of width p in the focal plane fills 2 atan(p / 2f)
/// (Wikipedia, "Angle of view (photography)", opened 2026-12-21, alpha = 2 arctan(d / 2f)), so there are 1 over that.
fn ppd(field: Option<(f64, f64)>, centre: Option<(f64, f64)>) -> Vec<Out> {
    let show = |name, v: Option<f64>, why| v.map_or_else(|| Out::none(name, why, Dim::PixDeg, "ppd"), |v| Out::ok(name, v, Dim::PixDeg, "ppd"));
    vec![
        show("average pixels per degree", field.map(|(n, a)| n / a), "it needs pixels and field of view"),
        show("centre pixels per degree", centre.map(|(p, f)| PI / 180. / (2. * (p / (2. * f)).atan())), "it needs pixel and focal length"),
    ]
}

/// Gaussian beam with a waist w0 (1/e^2 radius) in a medium of index n, wavelength wl in vacuum, beam quality m2.
/// Siegman, Lasers (1986), sec 17.1 and 17.5 (M squared as an embedded Gaussian); Saleh and Teich 2nd ed, eq 3.1-11 to
/// 3.1-21:
///   z_R = pi n w0^2 / (M^2 wl)        theta = M^2 wl / (pi n w0)   (far-field half angle)
///   w(z) = w0 sqrt(1 + (z/z_R)^2)     R(z) = z (1 + (z_R/z)^2)
pub fn beam(wl: f64, w0: f64, m2: f64, n: f64, at: Option<f64>) -> Vec<Out> {
    let zr = PI * n * w0 * w0 / (m2 * wl);
    let th = m2 * wl / (PI * n * w0);
    let mut o = vec![
        Out::ok("rayleigh range", zr, Dim::Length, "mm"),
        Out::ok("depth of focus", 2. * zr, Dim::Length, "mm"),
        Out::ok("divergence", th, Dim::Angle, "mrad"),
        Out::ok("full divergence", 2. * th, Dim::Angle, "mrad"),
    ];
    if let Some(z) = at {
        let w = w0 * (1. + (z / zr).powi(2)).sqrt();
        o.push(Out::ok("beam radius", w, Dim::Length, "mm"));
        o.push(Out::ok("beam diameter", 2. * w, Dim::Length, "mm"));
        o.push(if z == 0. { Out::none("wavefront radius", "the wavefront is flat at the waist", Dim::Length, "mm") } else { Out::ok("wavefront radius", z * (1. + (zr / z).powi(2)), Dim::Length, "mm") });
    }
    o
}

/// A train of spaces, thin lenses and refracting surfaces, from the start plane to just after the last element.
/// Matrices (real angles): space [[1,d],[0,1]]; thin lens [[1,0],[-1/f,1]]; surface from n1 into n2 with radius R
/// [[1,0],[-(n2-n1)/(n2 R), n1/n2]] (Hecht 6.2; Saleh and Teich 1.4). The system M = Mk ... M1.
/// The spaces after the last lens or surface are not in M, so image distance, bfd, exit pupil and waist distance are counted
/// from that element, wherever the line ends. Only the beam radius at the end takes them.
/// With the object at the start plane: image distance s' = -B/D, magnification m = det(M)/D. Focal lengths need the
/// first and last medium to be the same (det = 1): efl = -1/C, back focal distance bfd = -A/C from the last element,
/// front focal distance ffd = -D/C before the start plane, plus the leading spaces: it is counted
/// from the first lens or surface, wherever the object stands. Thick lens check: Hecht eq 6.2 (lensmaker's, thick).
/// Gaussian beam: q' = (A q + B)/(C q + D) with q = i z_R at the start plane (Siegman sec 20.1; Saleh and Teich 3.2).
pub fn train(elems: &[Elem], end_medium: f64, wl: Option<f64>, w0: Option<f64>, m2: f64, ap: Option<f64>, stop: Option<(usize, f64)>) -> Vec<Out> {
    let has_surface = elems.iter().any(|e| matches!(e, Elem::Surface(..)));
    // Distances behind the train are counted from the last lens or surface: the spaces after it are left out of the matrix.
    let end = elems.iter().rposition(|e| !matches!(e, Elem::Space(_))).map_or(elems.len(), |i| i + 1);
    let trail: f64 = elems[end..].iter().map(|e| if let Elem::Space(d) = e { *d } else { 0. }).sum();
    let (m, _) = system(&elems[..end], 1.);
    // A leading space is the distance of the object. A line that starts with the stop has its object at infinity too.
    let near = matches!(elems.first(), Some(Elem::Space(_))) && stop.is_none_or(|s| s.0 > 0);
    let [[a, b], [c, d]] = m;
    let same_medium = (end_medium - 1.).abs() < 1e-12;
    let tiny = 1e-12;
    let mut o = vec![];
    let focal = |name: &'static str, v: f64| {
        if !same_medium {
            Out::none(name, "the train ends in another medium than it starts; focal lengths are given only for the same medium at both ends", Dim::Length, "mm")
        } else if c.abs() < tiny {
            Out::none(name, "the train is afocal (C = 0): no focal point", Dim::Length, "mm")
        } else {
            Out::ok(name, v, Dim::Length, "mm")
        }
    };
    o.push(focal("efl", -1. / c));
    o.push(focal("bfd", -a / c));
    let lead: f64 = elems.iter().map_while(|e| if let Elem::Space(d) = e { Some(d) } else { None }).sum();
    o.push(focal("ffd", lead - d / c));
    if !near {
        let why = "the line has no leading space, so the object is at infinity: its image is at bfd. For a near object start with its distance: space 300 mm";
        o.push(Out::none("image distance", why, Dim::Length, "mm"));
        o.push(Out::none("virtual image distance", why, Dim::Length, "mm"));
        o.push(Out::none("magnification", why, Dim::Plain, ""));
    } else if d.abs() < tiny {
        o.push(Out::none("image distance", "the object sits at the front focal point: the image is at infinity", Dim::Length, "mm"));
        o.push(Out::none("virtual image distance", "the image is at infinity", Dim::Length, "mm"));
        o.push(Out::none("magnification", "the image is at infinity", Dim::Plain, ""));
    } else {
        o.push(Out::ok("image distance", -b / d, Dim::Length, "mm"));
        o.push(if is_virtual(-b / d) { Out::ok("virtual image distance", b / d, Dim::Length, "mm") } else { Out::none("virtual image distance", "the image is real", Dim::Length, "mm") });
        o.push(Out::ok("magnification", (a * d - b * c) / d, Dim::Plain, ""));
    }
    if let Some(ap) = ap {
        let s: f64 = elems.iter().map_while(|e| if let Elem::Space(d) = e { Some(d) } else { None }).sum();
        // The slope of the edge ray from the object on the axis, and the width of the beam from infinity.
        let slope = if s > 0. { Ok(ap / (2. * s)) } else { Err("the object is not in front of the first element") };
        o.extend(cone(near, m, same_medium, Ok(ap), slope));
    }
    if let Some((at, wide)) = stop {
        o.extend(pupils(elems, m, same_medium, near, at, wide, trail));
    }
    if let (Some(wl), Some(w0)) = (wl, w0) {
        let names = ["waist after", "waist distance", "beam radius at end"];
        if has_surface {
            for n in names {
                o.push(Out::none(n, "the beam is followed through thin lenses and spaces in air only, not through surfaces", Dim::Length, "mm"));
            }
        } else {
            let lam = m2 * wl;
            let zr = PI * w0 * w0 / lam;
            // q = i zr; q' = (A q + B) / (C q + D), complex division by hand, at the end of the line with all its spaces.
            let [[a, b], [c, d]] = system(elems, 1.).0;
            let (nr, ni) = (b, a * zr);
            let (dr, di) = (d, c * zr);
            let den = dr * dr + di * di;
            let (qr, qi) = ((nr * dr + ni * di) / den, (ni * dr - nr * di) / den);
            let w_after = (qi * lam / PI).sqrt();
            o.push(Out::ok("waist after", w_after, Dim::Length, "mm"));
            o.push(Out::ok("waist distance", trail - qr, Dim::Length, "mm"));
            o.push(Out::ok("beam radius at end", w_after * (1. + (qr / qi).powi(2)).sqrt(), Dim::Length, "mm"));
        }
    }
    o
}

/// Left of the last element by more than a rounding step.
fn is_virtual(image_distance: f64) -> bool {
    image_distance < -1e-9
}

/// f-number and numerical aperture, for a beam of diameter `ap` at the first element.
/// No leading space: the object is at infinity, N = f / D and NA = sin(atan(D / 2f)).
/// A leading space s: the object is at a finite distance, and the cone at the image is another one. The edge ray leaves
/// the object with the slope (D/2)/s and arrives with d times that slope (the ray vector (0, u) through the matrix), so
/// the working f-number is 1 / (2 |u'|) and NA = sin(atan |u'|). For one thin lens this is f (1 - m) / D, the working
/// f-number of Edmund Optics, "Lens Iris Aperture Setting", eq 2 (opened 2026-12-21; its m is the size of the
/// magnification) and of Wikipedia, "F-number" (opened 2026-12-21), where the factor is 1 + |m| / P with the pupil
/// magnification P: here the pupil is the first element, so P needs no guess.
///
/// `wide` is the width of the beam that enters from infinity, `slope` the slope of the edge ray from an object on the axis.
fn cone(near: bool, m: M, same_medium: bool, wide: Result<f64, &'static str>, slope: Result<f64, &'static str>) -> Vec<Out> {
    let names = ["f number", "working f number", "numerical aperture"];
    let none = |why: [&str; 3]| -> Vec<Out> { names.iter().zip(why).map(|(n, w)| Out::none(n, w, Dim::Plain, "")).collect() };
    let [[_, b], [c, d]] = m;
    if !same_medium || c.abs() < 1e-12 {
        return none(["no finite focal length in air"; 3]);
    }
    if !near {
        let f = (-1. / c).abs();
        return match wide {
            Ok(ap) => vec![Out::ok(names[0], f / ap, Dim::Plain, ""), Out::ok(names[1], f / ap, Dim::Plain, ""), Out::ok(names[2], (ap / (2. * f)).atan().sin(), Dim::Plain, "")],
            Err(why) => none([why; 3]),
        };
    }
    let far = "the object is at a finite distance, so f / D is not the cone at the image; use working f number, or leave out the leading space for an object at infinity";
    let bad = match slope {
        Err(why) => why,
        Ok(_) if d.abs() < 1e-12 => "the image is at infinity: there is no cone at an image",
        Ok(_) if is_virtual(-b / d) => "virtual image: no cone of light arrives at it",
        Ok(s) => {
            let u = (d * s).abs();
            return vec![Out::none(names[0], far, Dim::Plain, ""), Out::ok(names[1], 1. / (2. * u), Dim::Plain, ""), Out::ok(names[2], u.atan().sin(), Dim::Plain, "")];
        }
    };
    none([far, bad, bad])
}

/// The pupils of a stop of diameter `wide` that stands before element `at`, and the cone that it lets through.
///
/// The entrance pupil is the image of the stop by the elements in front of it, the exit pupil the image by those behind it
/// (Wikipedia, "Entrance pupil" and "Exit pupil", opened 2026-12-21; with no lens in front, the entrance pupil is the stop).
/// With [[a,b],[c,d]] from the start plane to the stop, a point z to the right of the start plane is imaged on the stop when
/// b - a z = 0, so z = b / a, and the height there is 1 / a of the height at the stop. With the matrix from the stop to the
/// end, the image lies at -b / d behind the last element with the size det / d (as for any object, see `train`).
///
/// `trail` is the length of the spaces after the last lens or surface: the exit pupil is counted from that element.
fn pupils(elems: &[Elem], m: M, same_medium: bool, near: bool, at: usize, wide: f64, trail: f64) -> Vec<Out> {
    let (front, n) = system(&elems[..at], 1.);
    let ([[a, b], _], tiny) = (front, 1e-12);
    let lead: f64 = elems.iter().map_while(|e| if let Elem::Space(d) = e { Some(d) } else { None }).sum();
    let place = |name| -> [&'static str; 2] { if name == 0 { ["entrance pupil position", "entrance pupil diameter"] } else { ["exit pupil position", "exit pupil diameter"] } };
    let both = |which, r: Result<(f64, f64), &str>| -> Vec<Out> {
        let names = place(which);
        match r {
            Ok((z, w)) => vec![Out::ok(names[0], z, Dim::Length, "mm"), Out::ok(names[1], w, Dim::Length, "mm")],
            Err(why) => names.iter().map(|n| Out::none(n, why, Dim::Length, "mm")).collect(),
        }
    };
    let far = "the stop sits at a focal point of the elements in front of it: the entrance pupil is at infinity";
    let mut o = both(0, if a.abs() < tiny { Err(far) } else { Ok((b / a - lead, (wide / a).abs())) });
    let [[a2, b2], [c2, d2]] = system(&elems[at..], n).0;
    o.extend(both(1, if d2.abs() < tiny { Err("the stop sits at a focal point of the elements behind it: the exit pupil is at infinity") } else { Ok((trail - b2 / d2 + 0., (wide * (a2 * d2 - b2 * c2) / d2).abs())) }));
    let slope = if b.abs() < tiny { Err("the object or its image sits on the stop: the stop does not limit its light") } else { Ok((wide / (2. * b)).abs()) };
    o.extend(cone(near, m, same_medium, if a.abs() < tiny { Err(far) } else { Ok((wide / a).abs()) }, slope));
    o
}

/// Step-index fibre. NA = sqrt(n1^2 - n2^2); acceptance half angle asin(NA) in air; V = 2 pi a NA / wl; single mode
/// below V = 2.405 so the cutoff wavelength is 2 pi a NA / 2.405 (Saleh and Teich 2nd ed, sec 9.1 and 9.2, eq 9.1-4,
/// 9.2-5 and 9.2-9). Mode field radius by Marcuse's fit w/a = 0.65 + 1.619 V^-1.5 + 2.879 V^-6 (D. Marcuse, Bell Syst.
/// Tech. J. 56, 703 (1977)), good to about 1 % for 1.2 < V < 2.4 and given only there.
pub fn fibre(n1: f64, n2: f64, a: f64, wl: f64) -> Vec<Out> {
    let na = (n1 * n1 - n2 * n2).sqrt();
    let v = 2. * PI * a * na / wl;
    // NA = n0 sin(theta) is at most 1 in air: above that, sqrt(n1^2 - n2^2) is only the fibre parameter of V, not an NA.
    let mut o = vec![if na <= 1. { Out::ok("numerical aperture", na, Dim::Plain, "") } else { Out::none("numerical aperture", "sqrt(n1^2 - n2^2) is above 1: in air an NA is at most 1, and every ray is accepted", Dim::Plain, "") }];
    o.push(if na <= 1. { Out::ok("acceptance angle", na.asin(), Dim::Angle, "deg") } else { Out::none("acceptance angle", "NA above 1: every ray from air is accepted", Dim::Angle, "deg") });
    o.push(Out::ok("v number", v, Dim::Plain, ""));
    o.push(Out::ok("cutoff wavelength", 2. * PI * a * na / 2.405, Dim::Length, "nm"));
    if (1.2..=2.4).contains(&v) {
        let w = a * (0.65 + 1.619 * v.powf(-1.5) + 2.879 * v.powi(-6));
        o.push(Out::ok("mode field radius", w, Dim::Length, "um"));
        o.push(Out::ok("mode field diameter", 2. * w, Dim::Length, "um"));
    } else {
        for n in ["mode field radius", "mode field diameter"] {
            o.push(Out::none(n, "the Marcuse fit is given only for v number 1.2 to 2.4", Dim::Length, "um"));
        }
    }
    o
}

/// Power coupled between two Gaussian modes (radii w1, w2) at one plane, with a lateral offset d and a tilt t in a medium
/// of index n (Marcuse 1977, eq 31 to 37; Saleh and Teich problem 9.2): the overlap integral gives
///   eta = (2 w1 w2 / (w1^2 + w2^2))^2 exp(-2 d^2 / (w1^2 + w2^2)) exp(-2 (pi n t w1 w2)^2 / (wl^2 (w1^2 + w2^2)))
/// and loss = -10 log10(eta) dB. With w1 = w2 = w the tilt term is exp(-(pi n w t / wl)^2) as in Marcuse.
pub fn coupling(w1: f64, w2: f64, d: f64, t: f64, wl: f64, n: f64) -> Vec<Out> {
    let s = w1 * w1 + w2 * w2;
    let eta = (2. * w1 * w2 / s).powi(2) * (-2. * d * d / s).exp() * (-2. * (PI * n * t * w1 * w2).powi(2) / (wl * wl * s)).exp();
    vec![Out::ok("efficiency", eta * 100., Dim::Percent, "%"), Out::ok("loss", -10. * eta.log10(), Dim::Db, "dB")]
}

// ---------------------------------------------------------------- the verdict

/// Why a negative distance is not held against this limit. A limit such as "<= 500 mm" is written for a real image or a
/// converging lens, and -100 mm would pass it. Limits that are negative themselves ask for the other side, and are judged.
fn wrong_side(name: &str, x: f64, need: &Need) -> Option<String> {
    if !is_virtual(x) {
        return None;
    }
    let real = need.least.is_some_and(|v| v >= 0.) || need.most.is_some_and(|v| v >= 0.);
    let only_most = need.least.is_none() && need.most.is_some_and(|v| v > 0.);
    match name {
        "image distance" if real => Some("virtual image: it lies to the left of the last element, where no screen or sensor can stand. Its distance is \"virtual image distance\"".into()),
        "waist distance" if real => Some("virtual waist: the beam already spreads when it leaves the last element, and there is no waist after it".into()),
        "efl" if only_most => Some("the focal length is negative: the train diverges, and the limit is written for one that converges. Give a range, such as -60 .. -40 mm, when that is meant".into()),
        "entrance pupil position" | "exit pupil position" if only_most => Some("the pupil lies to the left of the element it is measured from (the position is negative), and the limit does not say that this is meant. Give a range for that".into()),
        "bfd" | "ffd" if only_most => Some("the focal point lies on the other side (the distance is negative), and the limit does not say that this is meant. Give a range for that".into()),
        _ => None,
    }
}

/// A line's requirement held against its value, in the unit it is shown in. None without a requirement.
pub fn verdict(n: usize, line: &Line) -> Option<Verdict> {
    let need = line.req.as_ref()?;
    let o = line.get(&need.name)?;
    let k = unit(o.show).map_or(1., |d| d.1);
    let mut v = Verdict { place: vec![format!("{n} {}", line.kind)], what: need.name.clone(), value: None, found: String::new(), least: need.least.map(|x| x / k), most: need.most.map(|x| x / k), unit: o.show.into(), answer: Answer::NotChecked(String::new()) };
    match &o.value {
        Err(why) => {
            v.found = "no finite value".into();
            v.answer = Answer::NotChecked(why.clone());
        }
        Ok(x) => {
            // A value equal to its limit holds, also when a unit left it one rounding step away. It is then the limit.
            let at = need.least.iter().chain(&need.most).copied().find(|l| same(*x, *l));
            // The edge ray of a thin lens and the sine condition give two apertures for one f number. Which of them the lens has is
            // not known from the line, so a limit between them is not called.
            let sine = if line.kind == "train" && need.name == "numerical aperture" { (*x / (1. - x.powi(2)).sqrt()).min(1.) } else { *x };
            let holds = |x: f64| need.least.is_none_or(|l| x >= l || same(x, l)) && need.most.is_none_or(|m| x <= m || same(x, m));
            let turned = wrong_side(&need.name, *x, need).or_else(|| (holds(*x) != holds(sine)).then(|| format!("it is {} by the straight edge ray of a thin lens and {} for a lens that keeps the sine condition, and the limit lies between them; the line does not say which lens it is", fmt(*x), fmt(sine))));
            // A radius that was measured lies anywhere between its ends, by the errors that were typed. The limit has to hold for both.
            let end = |name: &str| line.get(name).and_then(|o| o.value.clone().ok());
            let ends = if line.kind == "radius" && need.name == "radius" { end("least radius").zip(end("largest radius")) } else { None };
            let turned = turned.or_else(|| ends.filter(|(a, b)| holds(*a) != holds(*x) || holds(*b) != holds(*x)).map(|(a, b)| format!("with the errors as typed the radius lies between {} and {} {}, and the limit is among them", fmt(a / k), fmt(b / k), o.show)));
            // One wrong width can pull the fit of a beam under a limit. What holds has to hold without any one of them too.
            let turned = turned.or_else(|| {
                o.ends.filter(|(a, b)| holds(*x) && !(holds(*a) && holds(*b))).map(|(a, b)| {
                    if a.is_finite() && b.is_finite() {
                        format!("it holds only with every reading: with one of them left out it goes from {} to {}, so one wrong reading may have made it hold", beside(a / k, None, None, o.show), beside(b / k, None, None, o.show))
                    } else {
                        "it rests on one reading: without it the others give no answer".into()
                    }
                })
            });
            let x = at.unwrap_or(*x) / k;
            v.value = Some(x);
            v.found = beside(x, v.least, v.most, o.show);
            let held = v.least.is_none_or(|l| x >= l) && v.most.is_none_or(|m| x <= m);
            v.answer = match turned {
                Some(why) => Answer::NotChecked(why),
                None if held => Answer::Held,
                None => Answer::Crossed,
            };
        }
    }
    Some(v)
}

/// A command that reads lines like these: how it reads one, and what its report says around the numbers.
pub(crate) struct Tool {
    pub verb: &'static str,
    pub help: &'static str,
    pub read: fn(&str) -> Result<Line, String>,
    pub dress: fn(&mut Report, &[(usize, Line)]),
}

const CALC: Tool = Tool { verb: "calc", help: HELP, read: calc_line, dress };

pub fn design(name: &str, text: &str) -> Result<(Report, Vec<(usize, Line)>), String> {
    design_with(&CALC, name, text)
}

pub(crate) fn design_with(tool: &Tool, name: &str, text: &str) -> Result<(Report, Vec<(usize, Line)>), String> {
    let mut lines = vec![];
    // Each line as it was typed, for the report.
    let mut typed = vec![];
    for (i, raw) in text.lines().enumerate() {
        let l = raw.trim().trim_start_matches('\u{feff}');
        if crate::is_comment(l) || crate::cleared(text, i + 1, l) {
            continue;
        }
        lines.push((i + 1, (tool.read)(l).map_err(|e| format!("{name}: line {}: {e}", i + 1))?));
        // Without the commas that Excel adds at the end.
        typed.push(l.trim_end_matches(|c: char| c == ',' || c.is_whitespace()));
    }
    if lines.is_empty() {
        return Err(format!("{name}: no line to calculate"));
    }
    let verdicts: Vec<Verdict> = lines.iter().filter_map(|(n, l)| verdict(*n, l)).collect();
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name).to_string();
    let mut r = Report {
        date: quarter_report::today(),
        summary: format!("{} {} read from {base}, {} with a required value.", lines.len(), if lines.len() == 1 { "line" } else { "lines" }, verdicts.len()),
        places: vec!["Line".into()],
        verdicts,
        margins: true,
        sources: vec![Source { name: base.clone(), sha256: quarter_report::sha256(text.as_bytes()) }],
        title: base,
        ..Report::default()
    };
    (tool.dress)(&mut r, &lines);
    // Each line as typed and all that came of it, as the window shows it. The page and the copied text read the facts. A
    // workbook has no facts, and gets the same as a sheet, with its numbers as numbers.
    r.parts.push(Part::Head("Each line and its values".into()));
    let mut sheet = vec![];
    for ((n, l), typed) in lines.iter().zip(typed) {
        let row = |what: &str, value: Cell, unit: &str, why: &str| vec![Cell::Value(*n as f64, ""), what.into(), value, unit.into(), why.into()];
        let mut facts = vec![(format!("Line {n} as typed"), typed.to_string())];
        sheet.push(row("as typed", typed.into(), "", ""));
        for o in &l.outs {
            facts.push((format!("Line {n} {}", o.name), o.said()));
            sheet.push(row(o.name, o.shown().map_or(Cell::Empty, |v| Cell::Shown(v, fmt(v))), o.show, o.value.as_ref().err().map_or("", String::as_str)));
        }
        for t in &l.notes {
            facts.push((format!("Line {n} note"), t.clone()));
            sheet.push(row("note", t.as_str().into(), "", ""));
        }
        r.parts.push(Part::Facts(facts));
        for s in &l.sources {
            if !r.sources.contains(s) {
                r.sources.push(s.clone());
            }
        }
    }
    r.parts.push(Part::Sheet(Table { title: "Values".into(), head: ["Line", "Quantity", "Value", "Unit", "Why there is no value"].map(String::from).into(), rows: sheet }));
    if lines.iter().any(|(_, l)| l.req.is_none()) {
        r.uncompared.push("A line without a limit has its values only: nothing there was held against anything.".into());
    }
    Ok((r, lines))
}

fn dress(r: &mut Report, _: &[(usize, Line)]) {
    r.title = format!("Optics calculation: {}", r.title);
    r.made_by = format!("Wave {}, first-order optics, beams and fibres", env!("CARGO_PKG_VERSION"));
    r.how = vec![
        "Each value is closed-form paraxial optics: thin lenses, spherical surfaces and spaces as 2 by 2 matrices (Hecht, Optics, sec 6.2), Gaussian beams with M squared (Siegman, Lasers, ch 17 and 20), step-index fibres and Gaussian mode overlap (Saleh and Teich, ch 9; Marcuse 1977).".into(),
        "Light runs left to right. A leading space is the object distance. A lens f > 0 converges. A surface radius is positive with its centre to the right. Image distance is from the last element: negative is a virtual image.".into(),
        "A quantity with no finite value (image at infinity, afocal train, mode field outside the range of its fit) is Not checked, with the reason. So is a limit on the distance of a real image when the image is virtual.".into(),
        "With an aperture and an object at a finite distance, the cone at the image is the working f number, f (1 - m) / D for a thin lens. The aperture is the beam diameter at the first element.".into(),
        "With a stop, the entrance pupil is its image by the elements in front of it and the exit pupil its image by those behind it. Positions are from the first and the last lens or surface, positive to the right.".into(),
        "Pixels per degree: over the field, pixels divided by field of view. At the centre, one over the angle 2 atan(pixel / 2f) of one pixel.".into(),
        "Margin is the distance to the nearer limit: positive when it holds, negative when it fails. A value equal to its limit holds.".into(),
    ];
    r.last_word = "Paraxial and closed form: no aberrations, no real ray trace, no diffraction beyond the Gaussian beam. A design that passes here can still fail on a bench.".into();
    r.unproven = vec![("Results against a design tool".into(), "no Zemax or CODE V first-order report was compared yet; the tests use textbook cases".into())];
}

pub fn run(args: &[String]) -> Outcome {
    run_with(&CALC, args)
}

pub(crate) fn run_with(tool: &Tool, args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: tool.help.into(), ..Outcome::default() };
    }
    let mut want_json = false;
    let mut to: Vec<&str> = vec![];
    let mut words: Vec<&str> = vec![];
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => want_json = true,
            "--to" => {
                i += 1;
                match args.get(i) {
                    Some(p) if [".html", ".htm", ".xlsx"].iter().any(|e| p.to_lowercase().ends_with(e)) => to.push(p),
                    _ => return fail("--to takes a file name ending in .html or .xlsx"),
                }
            }
            // A minus sign starts a number here ("lens -50 mm"), two of them an option.
            a if a.starts_with("--") => return fail(&format!("unknown option {a}; {} takes --json and --to", tool.verb)),
            a => words.push(a),
        }
        i += 1;
    }
    let Some(&head) = words.first() else { return fail(&format!("{} needs a line or a file; see: wave {} --help", tool.verb, tool.verb)) };
    let file = [".csv", ".txt"].iter().any(|e| head.to_lowercase().ends_with(e));
    let (name, text, sum) = if file {
        if words.len() > 1 {
            return fail(&format!("{} DESIGN.csv takes only --json and --to, not \"{}\"", tool.verb, words[1]));
        }
        match super::cmd::read_text_and_sum(head) {
            Ok((t, sum)) => (head, t, Some(sum)),
            Err(e) => return fail(&e),
        }
    } else {
        // One line on the command line: the words joined, then read as a design line.
        let first = head.trim_end_matches(',');
        let rest = words[1..].join(" ");
        ("the line as typed", if rest.trim().is_empty() { first.to_string() } else { format!("{first}, {}", rest.trim_start_matches(',').trim()) }, None)
    };
    if !file && text.lines().count() != 1 {
        return fail("one line at a time; put several in a file");
    }
    let (mut report, lines) = match design_with(tool, name, &text) {
        Ok(x) => x,
        // The line is in front of the person who typed it: its number says nothing.
        Err(e) => return fail(e.strip_prefix("the line as typed: line 1: ").unwrap_or(&e)),
    };
    crate::put_hashes(&mut report, &[sum.as_deref()]);
    // The last line of a file that may be cut: its limit, or a number the result comes from, may be another one.
    if file && crate::may_be_cut(&text) && lines.last().is_some_and(|(_, l)| l.req.is_some()) {
        if let Some(v) = report.verdicts.last_mut() {
            v.answer = Answer::NotChecked("this is the last line of the file and it has no line end, so a number in it may be cut (0.95 kept as 0.9). Export the file again, or add a line end if it is whole".into());
        }
    }
    for t in &to {
        let bytes: Result<Vec<u8>, String> = if t.to_lowercase().ends_with(".xlsx") { quarter_report::book::book(&report) } else { Ok(quarter_report::page::page(&report).into_bytes()) };
        if let Err(e) = bytes.and_then(|b| quarter_versions::whole(std::path::Path::new(t), b).map_err(|e| e.to_string())) {
            return fail(&format!("{t} could not be written: {e}"));
        }
    }
    let code = report.exit_code() as u8;
    let mut out = String::new();
    if want_json {
        let res: Vec<Value> = lines
            .iter()
            .map(|(n, l)| json!({ "line": n, "kind": l.kind, "results": l.outs.iter().map(|o| json!({ "name": o.name, "value": o.shown(), "unit": o.show, "reason": o.value.as_ref().err() })).collect::<Vec<_>>(), "notes": l.notes }))
            .collect();
        let checks: Vec<Value> = report.verdicts.iter().map(|v| json!({ "line": v.place.join(" "), "quantity": v.what, "result": v.answer.word(), "value": v.value, "least": v.least, "most": v.most, "unit": v.unit, "margin": v.margin().map(|m| m.amount), "reason": v.answer.why() })).collect();
        out = format!("{}\n", json!({ "summary": report.headline(), "exit_code": report.exit_code(), "lines": res, "checks": checks, "last_word": report.last_word }));
    } else {
        if file {
            out = format!("{}\n{}\n\n", if report.headline().is_empty() { "No required values".into() } else { report.headline() }, report.score());
        }
        for (n, l) in &lines {
            out.push_str(&if file { format!("line {n}: {}\n", l.kind) } else { format!("{}\n", l.kind) });
            for o in &l.outs {
                out.push_str(&format!("  {}\n", o.line()));
            }
            for t in &l.notes {
                out.push_str(&format!("  Note: {t}\n"));
            }
        }
        for v in &report.verdicts {
            let what = if file { format!("line {} {}", v.place.join(" "), v.what) } else { v.what.clone() };
            out.push_str(&match &v.answer {
                Answer::NotChecked(why) => format!("Not checked  {what}: {why}\n"),
                a => format!("{:<12} {what}: {}, limit {}, margin {}\n", a.word(), v.found, v.range(), v.margin_text()),
            });
        }
    }
    Outcome { stdout: out, stderr: String::new(), code }
}
