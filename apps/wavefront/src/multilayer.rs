//! `wave multilayer DESIGN.csv MATERIALS.csv, medium air, substrate glass, ..., vary 20 .. 200 nm` (row 79): a coating of many layers
//! (antireflection, bandpass, dichroic): its reflectance and transmittance over bands, and a search for the thicknesses that meet your targets.
//!
//! The characteristic matrix of each layer with the index n - i k: q = sqrt((n - i k)^2 - n0^2 sin^2 t) with its imaginary part not above 0,
//! admittance q for s and (n - i k)^2 / q for p, phase 2 pi d q / wavelength. From the substrate up, [B; C] = M1 ... Mk [1; eta_s],
//! R = |(eta0 B - C) / (eta0 B + C)|^2, T = 4 eta0 Re(eta_s) / |eta0 B + C|^2, and what is missing to 1 is absorbed.
//! The search is the damped least squares of `wave optimize`, from the design as typed or from random thicknesses.
//! A bandpass starts from the textbook filter, a cavity of whole half waves between two quarter wave stacks: the stacks and the cavity whose band
//! is the widest that is no wider than wanted. From there the search moves the two wavelengths at half height to where they are wanted.

use std::f64::consts::PI;

use super::cmd::*;
use super::design::descend;
use super::materials::{self, Table};
use super::rays::{degrees, mm};
use super::sensitivity::Rng;
use super::stack::C;
use super::{fmt, number_and_unit, tab, Outcome};

pub const HELP: &str = "\
wave multilayer: a coating of many layers: antireflection, bandpass or dichroic

usage:
  wave multilayer DESIGN.csv MATERIALS.csv, medium air, substrate N-BK7, incidence 0 deg, polarisation mean, reflectance 450 .. 650 nm <= 1 % [--json]
  wave multilayer new MATERIALS.csv, layers 4 of MgF2 TiO2, medium air, substrate N-BK7, incidence 0 deg, polarisation mean,
      target reflectance 450 .. 650 nm 0 % within 0.5 %, vary 5 .. 200 nm, starts 20, reflectance 450 .. 650 nm <= 1 % --to design.csv
  wave multilayer new MATERIALS.csv, bandpass 550 nm width 10 nm within 0.5 nm of TiO2 SiO2, medium air, substrate N-BK7, incidence 0 deg,
      polarisation mean, transmittance 550 nm >= 90 %, transmittance 590 .. 640 nm <= 6 % --to filter.csv

DESIGN.csv has the heading material,thickness_nm, the first row touching the medium. MATERIALS.csv is the table of wave materials --help; it also
holds the substrate. new with layers 4 of MgF2 TiO2 makes four layers that take turns, the first one touching the medium.
  reflectance 450 .. 650 nm <= 1 %       a limit over a band, or at one wavelength (reflectance 550 nm <= 0.2 %); also transmittance; <= or >=
  target transmittance 440 .. 520 nm 100 % within 5 %     what the search aims at; several, which is how a dichroic is written
  bandpass 550 nm width 10 nm within 0.5 nm of TiO2 SiO2  a filter with one cavity between two quarter wave stacks, the first material touching the
                                         medium. The search then sets its center and its width at half height, and both are held within 0.5 nm.
                                         It takes no layers, vary, starts or seed. For a file, without of ...: its center and its width are checked
  vary 5 .. 200 nm                       the range of every thickness; without it nothing is changed
  starts 20, seed 1                      random starts (20 for new, 0 for a file when not typed)
The answer is worked at normal or slanted incidence for s, p or mean (unpolarised). T is into the substrate: its back side is not in it. The index
between two wavelengths of the table lies on a straight line. Scatter, rough or uneven layers and thickness errors are not in it (for those: wave
sensitivity stack). A bandpass has one cavity, so its band has sloping sides, and beside its stacks it lets light through again: write a limit
for every band that has to be dark. The search does not prove that there is no better coating. A coating that breaks a limit is not written.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

#[derive(Clone)]
struct Light {
    n0: f64,
    theta: f64,
    /// s, p.
    pol: [bool; 2],
}

/// Everything about one wavelength but the thicknesses.
struct Sample {
    w: f64,
    n: Vec<C>,
    base: C,
}

/// R and T.
fn work_out(l: &Light, s: &Sample, d: &[f64]) -> Option<(f64, f64)> {
    let side = (l.n0 * l.theta.sin()).powi(2);
    let one = |n: C, p: bool| {
        let n2 = n.mul(n);
        let z = C::new(n2.re - side, n2.im);
        // The root with a real part of 0 or more; its imaginary part is 0 or less, so that a wave dies out inside.
        let size = z.abs2().sqrt();
        let re = ((size + z.re) / 2.).max(0.).sqrt();
        // Without the difference of two near numbers where that is possible: a small k has to stay.
        let im = if re > 1e-3 { -z.im.abs() / (2. * re) } else { -((size - z.re) / 2.).max(0.).sqrt() };
        let q = if re.hypot(im) < 1e-9 { C::new(1e-9, 0.) } else { C::new(re, im) };
        (q, if p { n2.div(q) } else { q })
    };
    let (mut r, mut t, mut count) = (0_f64, 0_f64, 0_f64);
    for (k, _) in l.pol.iter().enumerate().filter(|x| *x.1) {
        let p = k == 1;
        let e0 = if p { l.n0 / l.theta.cos() } else { l.n0 * l.theta.cos() };
        let end = one(s.base, p).1;
        let (mut b, mut c, mut shrink) = (C::new(1., 0.), end, 1_f64);
        for (n, d) in s.n.iter().zip(d).rev() {
            let (q, e) = one(*n, p);
            let turn = 2. * PI * d / s.w;
            let phase = C::new(q.re * turn, q.im * turn);
            let (cos, sin) = (phase.cos(), phase.sin());
            let i_sin = C::new(-sin.im, sin.re);
            (b, c) = (cos.mul(b).add(i_sin.div(e).mul(c)), i_sin.mul(e).mul(b).add(cos.mul(c)));
            // Metals make the numbers grow without end.
            let big = b.abs2().max(c.abs2()).sqrt();
            if big > 1e50 {
                (b, c) = (C::new(b.re / big, b.im / big), C::new(c.re / big, c.im / big));
                shrink /= big;
            }
        }
        let up = C::new(e0 * b.re - c.re, e0 * b.im - c.im);
        let down = C::new(e0 * b.re + c.re, e0 * b.im + c.im).abs2();
        r += up.abs2() / down;
        t += 4. * e0 * end.re / down * shrink * shrink;
        count += 1.;
    }
    let (r, t) = (r / count, t / count);
    (r.is_finite() && t.is_finite() && r + t <= 1. + 1e-9).then_some((r, t))
}

/// "reflectance 450 .. 650 nm": which, and the two ends in nm.
#[derive(Clone, PartialEq)]
struct Band {
    through: bool,
    lo: f64,
    hi: f64,
}

impl Band {
    fn read(text: &str) -> Option<Band> {
        let (word, rest) = text.trim().split_once(' ')?;
        let through = match word {
            "reflectance" => false,
            "transmittance" => true,
            _ => return None,
        };
        let (lo, hi) = match rest.split_once("..") {
            None => {
                let w = mm(rest)? * 1e6;
                (w, w)
            }
            Some((a, b)) => {
                let (hi, u) = number_and_unit(b)?;
                let (lo, v) = number_and_unit(a)?;
                if !(v.is_empty() || v == u) {
                    return None;
                }
                (mm(&format!("{lo} {u}"))? * 1e6, mm(&format!("{hi} {u}"))? * 1e6)
            }
        };
        (lo > 0. && hi >= lo).then_some(Band { through, lo, hi })
    }
    fn name(&self) -> String {
        let word = if self.through { "transmittance" } else { "reflectance" };
        if self.lo == self.hi {
            format!("{word} {} nm", fmt(self.lo))
        } else {
            format!("{word} {} .. {} nm", fmt(self.lo), fmt(self.hi))
        }
    }
    /// `n` wavelengths, even in 1 / wavelength; one for a band without width.
    fn waves(&self, n: usize) -> Vec<f64> {
        if self.lo == self.hi {
            return vec![self.lo];
        }
        (0..n).map(|i| {
            let f = i as f64 / (n - 1) as f64;
            // The ends are the typed numbers, not a rounding beside them.
            if i == 0 { self.lo } else if i == n - 1 { self.hi } else { 1. / (1. / self.lo + f * (1. / self.hi - 1. / self.lo)) }
        }).collect()
    }
}

/// "550 nm width 10 nm within 0.5 nm of tio2 sio2", in nm: the center, the width at half height, how far off both may be, and the materials.
struct Bandpass {
    center: f64,
    width: f64,
    within: f64,
    of: Option<[String; 2]>,
}

impl Bandpass {
    fn read(text: &str) -> Option<Bandpass> {
        let nm = |s: &str| mm(s).map(|v| v * 1e6).filter(|v| *v > 0. && v.is_finite());
        let (center, rest) = text.split_once(" width ")?;
        let (width, rest) = rest.split_once(" within ")?;
        let (within, of) = match rest.split_once(" of ") {
            None => (rest, None),
            Some((t, names)) => {
                let (a, b) = names.split_once(' ').filter(|(a, b)| a != b && !b.contains(' '))?;
                (t, Some([a.to_uppercase(), b.to_uppercase()]))
            }
        };
        let b = Bandpass { center: nm(center)?, width: nm(width)?, within: nm(within)?, of };
        (b.width < b.center / 2.).then_some(b)
    }
}

/// A bandpass to start from: the coating, its thicknesses and what it is in words.
type Start<'a> = (Coating<'a>, Vec<f64>, String);

/// The filter from the textbook: m pairs of quarter waves, a cavity of k half waves, and the same pairs in mirror image. Of all of them the one whose
/// band is the widest that is not wider than wanted, as a change of its stacks can only make a band wider.
fn cavity<'a>(table: &'a Table, substrate: &str, light: &Light, b: &Bandpass, [first, second]: &[String; 2]) -> Result<Start<'a>, String> {
    let coat = |layers: Vec<String>| Coating { table, layers, substrate: substrate.to_string(), light: light.clone() };
    // A quarter wave at the angle of the light: n d cos t is a quarter of the wavelength.
    let s = coat(vec![first.clone(), second.clone()]).sample(b.center)?;
    let quarter = |n: C| b.center / 4. / (n.re * n.re - (light.n0 * light.theta.sin()).powi(2)).sqrt();
    let (qa, qb) = (quarter(s.n[0]), quarter(s.n[1]));
    if !(qa.is_finite() && qb.is_finite()) {
        return Err("the light does not get into these materials at this incidence".into());
    }
    let mut best: Option<(f64, Start<'a>)> = None;
    for m in 1..=14_usize {
        for half_waves in 1..=3_usize {
            // The cavity is of the first material, or of the second.
            for inner in [0_usize, 1] {
                let side = 2 * m - inner;
                let mut layers = vec![];
                let mut d = vec![];
                for i in (0..=side).chain((0..side).rev()) {
                    let (name, q) = if i % 2 == 0 { (first, qa) } else { (second, qb) };
                    layers.push(name.clone());
                    d.push(if i == side { 2. * half_waves as f64 * q } else { q });
                }
                let words = format!("{side} quarter waves on each side of a cavity of {half_waves} half wave{} of {}", if half_waves == 1 { "" } else { "s" }, if inner == 0 { first } else { second });
                let c = coat(layers);
                let Some((_, from, to)) = c.band(&d, b.center, b.width) else { continue };
                let ratio = (to - from) / b.width;
                let miss = ratio.ln().abs() + if ratio <= 1. { 0. } else { 10. };
                if best.as_ref().is_none_or(|x| miss < x.0 - 1e-9) {
                    best = Some((miss, (c, d, words)));
                }
            }
        }
    }
    best.map(|x| x.1).ok_or_else(|| format!("no stack of {first} and {second} has a band at {} nm that can be measured: their indices are too near to each other, or the table does not reach from {} to {} nm for both and the substrate", fmt(b.center), fmt(b.center - b.width), fmt(b.center + b.width)))
}

struct Coating<'a> {
    table: &'a Table,
    layers: Vec<String>,
    substrate: String,
    light: Light,
}

impl Coating<'_> {
    fn sample(&self, w: f64) -> Result<Sample, String> {
        let of = |name: &String| -> Result<C, String> {
            if name == "AIR" {
                return Ok(C::new(1., 0.));
            }
            let m = self.table.all.get(name).ok_or_else(|| format!("the table has no {name}"))?;
            m.at(name, w).map(|(n, k)| C::new(n, -k))
        };
        Ok(Sample { w, n: self.layers.iter().map(of).collect::<Result<Vec<_>, _>>()?, base: of(&self.substrate)? })
    }
    fn one(&self, through: bool, d: &[f64], w: f64) -> Result<f64, String> {
        let s = self.sample(w)?;
        let (r, t) = work_out(&self.light, &s, d).ok_or_else(|| format!("no answer at {} nm: a layer is too thick for its absorption", fmt(w)))?;
        Ok(if through { t } else { r })
    }
    /// The highest value between `a` and `b` (the lowest for `down`), by thirds. The line of a cavity can be far narrower than the step.
    fn peak(&self, through: bool, d: &[f64], (mut a, mut b): (f64, f64), down: bool) -> Result<f64, String> {
        let sign = if down { -1. } else { 1. };
        for _ in 0..60 {
            let (x, y) = (a + (b - a) / 3., b - (b - a) / 3.);
            if sign * self.one(through, d, x)? > sign * self.one(through, d, y)? {
                b = y;
            } else {
                a = x;
            }
        }
        self.one(through, d, (a + b) / 2.)
    }
    /// The band that lets light through at `center`: its highest transmittance and the two wavelengths where it is half of that. None when the top is
    /// not within `width` of the center, or a side does not fall to half.
    fn band(&self, d: &[f64], center: f64, width: f64) -> Option<(f64, f64, f64)> {
        let t = |w: f64| self.one(true, d, w).ok();
        let at = |i: usize| center + width * (i as f64 / 20. - 1.);
        let mut high = (0, f64::NEG_INFINITY);
        for i in 0..=40 {
            let v = t(at(i))?;
            if v > high.1 {
                high = (i, v);
            }
        }
        if high.0 == 0 || high.0 == 40 {
            return None;
        }
        let (mut a, mut b) = (at(high.0 - 1), at(high.0 + 1));
        for _ in 0..45 {
            let (x, y) = (a + (b - a) / 3., b - (b - a) / 3.);
            if t(x)? > t(y)? {
                b = y;
            } else {
                a = x;
            }
        }
        let peak = (a + b) / 2.;
        let top = t(peak)?;
        let side = |sign: f64| -> Option<f64> {
            let (mut near, mut far) = (0., width * 1e-3);
            while t(peak + sign * far)? >= top / 2. {
                near = far;
                far *= 1.2;
                if far > center / 4. {
                    return None;
                }
            }
            for _ in 0..45 {
                let middle = (near + far) / 2.;
                if t(peak + sign * middle)? >= top / 2. {
                    near = middle;
                } else {
                    far = middle;
                }
            }
            Some(peak + sign * (near + far) / 2.)
        };
        Some((top, side(-1.)?, side(1.)?))
    }
    fn over(&self, b: &Band, d: &[f64], n: usize) -> Result<Vec<f64>, String> {
        b.waves(n).into_iter().map(|w| self.one(b.through, d, w)).collect()
    }
}

fn percent(v: f64) -> String {
    format!("{} %", d3(v * 100.))
}

fn share(s: &str) -> Option<f64> {
    number_and_unit(s).filter(|(v, u)| u == "%" && (0. ..=100.).contains(v)).map(|x| x.0 / 100.)
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn design_file(path: &str) -> Result<(Vec<String>, Vec<f64>, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["material", "thickness_nm"] {
        return Err(format!("{path}: the heading is material,thickness_nm"));
    }
    let (mut names, mut d) = (vec![], vec![]);
    for (n, r) in &t.rows {
        let v = tab::num(path, *n, "thickness", &r[1])?;
        if !(v > 0.) || r[0].is_empty() {
            return Err(format!("{path}: line {n}: a layer has a material and a thickness above 0"));
        }
        names.push(r[0].to_uppercase());
        d.push(v);
    }
    if names.is_empty() {
        return Err(format!("{path}: no layers"));
    }
    Ok((names, d, t.dropped))
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, words) = take_to(args, ".csv")?;
    let cli = parse("multilayer", &words, 2)?;
    let fresh = cli.files[0].eq_ignore_ascii_case("new");
    let (mut names, mut d, mut cut) = if fresh { (vec![], vec![], false) } else { design_file(&cli.files[0])? };
    let table = materials::load(&cli.files[1])?;
    cut |= table.dropped;
    // medium, substrate, incidence, polarisation, layers, vary, starts, seed
    let mut single: [Option<String>; 8] = std::array::from_fn(|_| None);
    let keys = ["medium ", "substrate ", "incidence ", "polarisation ", "layers ", "vary ", "starts ", "seed "];
    let mut targets: Vec<(Band, f64, f64)> = vec![];
    let mut limits: Vec<(Band, Op, f64)> = vec![];
    let mut bandpass: Option<Bandpass> = None;
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        if let Some(i) = keys.iter().position(|k| low.starts_with(k)) {
            if single[i].replace(low[keys[i].len()..].to_string()).is_some() {
                return Err(format!("\"{cell}\": given twice"));
            }
        } else if let Some(t) = low.strip_prefix("bandpass ") {
            let got = Bandpass::read(t).ok_or_else(|| format!("\"{cell}\": write it as bandpass 550 nm width 10 nm within 0.5 nm of TiO2 SiO2, with a width under half of the center"))?;
            if got.of.is_some() != fresh {
                return Err(if fresh { "a new bandpass needs its two materials: bandpass 550 nm width 10 nm within 0.5 nm of TiO2 SiO2" } else { "of and two materials belong to new; the file has its own layers" }.into());
            }
            if bandpass.replace(got).is_some() {
                return Err(format!("\"{cell}\": given twice"));
            }
        } else if let Some(t) = low.strip_prefix("target ") {
            // "reflectance 450 .. 650 nm 0 % within 0.5 %": the band ends after its unit.
            let got = t.split_once(" within ").and_then(|(left, within)| {
                let at = left.find(" nm ")? + 3;
                Some((Band::read(&left[..at])?, share(&left[at..])?, share(within).filter(|w| *w > 0.)?))
            });
            targets.push(got.ok_or_else(|| format!("\"{cell}\": write it as target reflectance 450 .. 650 nm 0 % within 0.5 %"))?);
        } else {
            let (at, op) = match (low.find("<="), low.find(">=")) {
                (Some(i), None) => (i, Op::Le),
                (None, Some(i)) => (i, Op::Ge),
                _ => return Err(format!("\"{cell}\" is not read by multilayer; see: wave multilayer --help")),
            };
            let got = Band::read(&low[..at]).zip(share(&low[at + 2..]));
            let (b, v) = got.ok_or_else(|| format!("\"{cell}\": write it as reflectance 450 .. 650 nm <= 1 %"))?;
            limits.push((b, op, v));
        }
    }
    let [medium, substrate, incidence, polarisation, layers, vary, starts, seed] = single;
    let (Some(medium), Some(substrate), Some(incidence), Some(polarisation)) = (medium, substrate, incidence, polarisation) else {
        return Err("medium, substrate, incidence and polarisation are all needed; nothing is assumed".into());
    };
    let n0 = if medium == "air" { 1. } else { number_and_unit(&medium).filter(|(v, u)| u.is_empty() && (1. ..=5.).contains(v)).map(|x| x.0).ok_or("the medium is air, or its index: medium 1.33")? };
    let theta = degrees(&incidence).filter(|v| (0. ..90.).contains(v)).ok_or("the incidence is an angle from 0 deg to under 90 deg")?.to_radians();
    let pol = match polarisation.as_str() {
        "s" => [true, false],
        "p" => [false, true],
        "mean" => [true, true],
        _ => return Err("the polarisation is s, p or mean".into()),
    };
    let range = match &vary {
        None => None,
        Some(v) => {
            let l = span(&format!("vary {v}"))?;
            match (mm(&format!("{} {}", l.lo, l.unit)), mm(&format!("{} {}", l.hi, l.unit))) {
                (Some(a), Some(b)) if a > 0. && b.is_finite() => Some((a * 1e6, b * 1e6)),
                _ => return Err(format!("\"vary {v}\": write it as vary 5 .. 200 nm")),
            }
        }
    };
    let new_band = bandpass.as_ref().filter(|_| fresh);
    if new_band.is_some() && (layers.is_some() || vary.is_some() || starts.is_some() || seed.is_some()) {
        return Err("a new bandpass works out its own layers: leave out layers, vary, starts and seed".into());
    }
    let whole = |s: &Option<String>, what: &str, most: u64, other: u64| match s {
        None => Ok(other),
        Some(t) => t.parse::<u64>().ok().filter(|n| *n <= most).ok_or_else(|| format!("{what} is a whole number up to {most}")),
    };
    let starts = whole(&starts, "starts", 1000, if fresh && new_band.is_none() { 20 } else { 0 })?;
    let seed = whole(&seed, "seed", u64::MAX, 1)?;
    match (fresh, layers) {
        (false, None) => {}
        (true, None) if new_band.is_some() => {}
        (true, Some(l)) => {
            let w: Vec<&str> = l.split(' ').collect();
            let n = w[0].parse::<usize>().ok().filter(|n| (1..=60).contains(n) && w.len() > 2 && w[1] == "of");
            let n = n.ok_or("write the new coating as layers 4 of MgF2 TiO2, with 1 to 60 layers")?;
            names = (0..n).map(|i| w[2 + i % (w.len() - 2)].to_uppercase()).collect();
            if range.is_none() || starts == 0 {
                return Err("a new coating needs vary 5 .. 200 nm and at least one start".into());
            }
        }
        (true, None) => return Err("a new coating needs its materials: layers 4 of MgF2 TiO2".into()),
        (false, Some(_)) => return Err("layers belongs to new; the file has its own layers".into()),
    }
    if new_band.is_none() && range.is_some() == targets.is_empty() {
        return Err("vary and target belong together: the search needs both".into());
    }
    if to.is_some() && range.is_none() && new_band.is_none() {
        return Err("--to writes the coating that the search found; it needs vary and target".into());
    }
    if cut {
        return Ok(finish("Nothing was worked out.", &[], &[lost("layers or materials")], cli.json));
    }
    let (light, substrate) = (Light { n0, theta, pol }, substrate.to_uppercase());
    let mut notes = vec![];
    let mut range = range;
    let coat = match new_band.and_then(|b| b.of.as_ref().map(|of| (b, of))) {
        None => Coating { table: &table, layers: names, substrate, light },
        Some((b, of)) => {
            let (coat, start, words) = cavity(&table, &substrate, &light, b, of)?;
            // Wide enough for every step of the search, and never a layer without a thickness.
            range = Some((0.1 * start.iter().copied().fold(f64::INFINITY, f64::min), 1.5 * start.iter().copied().fold(0., f64::max)));
            d = start;
            notes.push(format!("Started from {words}, and then every thickness was searched. There may be a better coating."));
            coat
        }
    };
    if let Some((lo, hi)) = range {
        const ACROSS: usize = 41;
        let mut aims: Vec<(Sample, bool, f64, f64)> = vec![];
        for (b, goal, within) in &targets {
            let waves = b.waves(ACROSS);
            let weight = within * (waves.len() as f64).sqrt();
            for w in waves {
                aims.push((coat.sample(w)?, b.through, *goal, weight));
            }
        }
        let thick = |x: &[f64]| x.iter().map(|x| lo + x * (hi - lo)).collect::<Vec<f64>>();
        let miss = |x: &[f64]| -> Option<Vec<f64>> {
            let d = thick(x);
            let mut off = aims.iter().map(|(s, through, goal, weight)| work_out(&coat.light, s, &d).map(|(r, t)| ((if *through { t } else { r }) - goal) / weight)).collect::<Option<Vec<f64>>>()?;
            if let Some(b) = new_band {
                // The wavelengths at half height move evenly with the thicknesses; the transmittance at a fixed wavelength does not.
                let (top, from, to) = coat.band(&d, b.center, b.width)?;
                off.extend([(1. - top) / 0.05, (from - b.center + b.width / 2.) / (0.01 * b.width), (to - b.center - b.width / 2.) / (0.01 * b.width)]);
            }
            Some(off)
        };
        let mut from: Vec<Vec<f64>> = if fresh && new_band.is_none() { vec![] } else { vec![d.iter().map(|d| ((d - lo) / (hi - lo)).clamp(0., 1.)).collect()] };
        let mut rng = Rng(seed);
        from.extend((0..starts).map(|_| coat.layers.iter().map(|_| rng.uniform()).collect::<Vec<f64>>()));
        let tried = from.len();
        let best = from.into_iter().filter_map(|x| descend(&miss, x)).min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((x, size)) = best else { return Err("no start gave a coating that can be worked out".into()) };
        d = thick(&x);
        if new_band.is_none() {
            notes.push(format!("Searched from {tried} coatings, seed {seed}. The targets are missed by {} times their within, as rms. There may be a better coating.", d3((size / targets.len() as f64).sqrt())));
        }
    }
    let mut items = vec![];
    // Enough wavelengths for every ripple: twenty for each half wave of the whole pile, and twice as many again to see the change.
    let index = coat.sample(limits.first().map_or(550., |l| l.0.lo));
    let optical: f64 = index.as_ref().map_or(0., |s| s.n.iter().zip(&d).map(|(n, d)| n.re.max(1.) * d).sum());
    for (b, op, lim) in &limits {
        let what = b.name();
        let n = ((2. * optical * (1. / b.lo - 1. / b.hi)).ceil() * 20.).clamp(200., 20_000.) as usize;
        // Every hill (or valley, for >=) of the samples is climbed to its top.
        let found = coat.over(b, &d, n).and_then(|v| {
            let (w, down) = (b.waves(n), *op == Op::Ge);
            let mut tops = vec![];
            for i in 1..v.len().saturating_sub(1) {
                let top = if down { v[i] <= v[i - 1] && v[i] <= v[i + 1] } else { v[i] >= v[i - 1] && v[i] >= v[i + 1] };
                if top {
                    tops.push(coat.peak(b.through, &d, (w[i - 1], w[i + 1]), down)?);
                }
            }
            // A line between an end of the band and the sample next to it makes no hill in the samples.
            if v.len() > 1 {
                let last = v.len() - 1;
                for ends in [(w[0], w[1]), (w[last - 1], w[last])] {
                    tops.push(coat.peak(b.through, &d, ends, down)?);
                }
            }
            Ok((v, tops))
        });
        let (v, tops) = match found {
            Ok(x) => x,
            Err(e) => {
                items.push(Item::nc(&what, e));
                continue;
            }
        };
        // Between two samples a curve can rise over them by about an eighth of its second difference; twice that is taken.
        let bend = v.windows(3).map(|w| (w[0] - 2. * w[1] + w[2]).abs()).fold(0., f64::max) / 4.;
        let (far, reach) = if *op == Op::Le {
            let m = v.iter().chain(&tops).copied().fold(f64::NEG_INFINITY, f64::max);
            (m, m + bend)
        } else {
            let m = v.iter().chain(&tops).copied().fold(f64::INFINITY, f64::min);
            (m, m - bend)
        };
        let text = format!("{} at worst, against {} {}", percent(far), op.sign(), percent(*lim));
        items.push(match (op.holds(far, *lim), op.holds(reach, *lim)) {
            (true, true) => Item::new(&what, V::Pass, text),
            (false, _) => Item::new(&what, V::Fail, text),
            _ => Item::nc(&what, format!("{text}; too close to call between two wavelengths")),
        });
    }
    if let Some(b) = &bandpass {
        let (center, width) = ("center of the band", "width at half height");
        match coat.band(&d, b.center, b.width) {
            Some((top, from, to)) => {
                for (what, is, wanted) in [(center, (from + to) / 2., b.center), (width, to - from, b.width)] {
                    let v = if Op::Le.holds((is - wanted).abs(), b.within) { V::Pass } else { V::Fail };
                    items.push(Item::new(what, v, format!("{} nm, against {} nm within {} nm", d3(is), fmt(wanted), fmt(b.within))));
                }
                items.push(Item::tagged("Band", "half height", V::Pass, format!("from {} to {} nm, and {} at the top", d3(from), d3(to), percent(top))));
            }
            None => {
                for what in [center, width] {
                    items.push(Item::nc(what, format!("no band with its top within {} nm of {} nm falls to half on both sides, inside the table", fmt(b.width), fmt(b.center))));
                }
            }
        }
        notes.push("One cavity lets light through again beside its stacks. Only the bands with a limit above were looked at.".into());
    }
    for (b, goal, _) in &targets {
        let v = coat.over(b, &d, 201)?;
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        items.push(Item::tagged("Target", &b.name(), V::Pass, format!("{} on average, wanted {}", percent(mean), percent(*goal))));
    }
    let mut used: Vec<&String> = coat.layers.iter().chain([&coat.substrate]).filter(|n| *n != "AIR").collect();
    used.sort();
    used.dedup();
    for name in used {
        if let Some(why) = table.all.get(name).and_then(|m| m.untraced()) {
            items.push(Item::nc(&format!("source of {name}"), format!("the table has {why}")));
        }
    }
    let good = items.iter().all(|i| i.v == V::Pass);
    for (i, (m, d)) in coat.layers.iter().zip(&d).enumerate() {
        items.push(Item::tagged("Layer", &format!("{}", i + 1), V::Pass, format!("{m} {} nm", d3(*d))));
    }
    if limits.is_empty() && targets.is_empty() && bandpass.is_none() {
        return Err("say what is wanted: reflectance 450 .. 650 nm <= 1 %".into());
    }
    if let Some(p) = to {
        if good {
            let mut text = String::from("material,thickness_nm\n");
            for (m, d) in coat.layers.iter().zip(&d) {
                text.push_str(&format!("{m},{d}\n"));
            }
            write_new(&p, &text)?;
            notes.push(format!("Written to {p}."));
        } else {
            notes.push(format!("{p} was not written, because a limit does not hold."));
        }
    }
    notes.push("Thickness errors are not in these numbers; see: wave sensitivity stack --help.".into());
    Ok(finish(&format!("{} layers on {}, {} nm thick in all.", d.len(), coat.substrate, d3(d.iter().sum())), &notes, &items, cli.json))
}
