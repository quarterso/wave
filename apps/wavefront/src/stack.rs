//! `wave sensitivity stack STACK.csv, medium index 1, substrate index 1.52, design wavelength 550 nm, incidence 30 deg, polarisation p,
//! layers 5, reflectance <= 2 %, yield >= 95 %, confidence 95 %` (row 81): a stack of layers, each with its own thickness error, under random trials.
//!
//! STACK.csv: a heading with `index` (real, 1 to 100), `thickness_nm` or `thickness_um` (a number, or the word quarter: a quarter wave at the
//! design wavelength at normal incidence, wavelength / (4 index)) and `error` (normal sigma 1.5 nm, uniform 3 nm, or the same in %), one row for each
//! layer, the first row touching the medium. An optional `name` column. `layers N` is typed too: a file with another number of rows is refused, so a
//! file cut at a line end cannot pass.
//! Method: the characteristic matrix of each layer (Macleod, Thin-Film Optical Filters; Born and Wolf; not opened here). With the angle t0 in the medium,
//! Snell's law n0 sin t0 = nj sin tj, cos tj = sqrt(1 - (n0 sin t0 / nj)^2) (imaginary beyond the critical angle: an evanescent layer),
//! eta = n cos t for s and n / cos t for p, delta = 2 pi n d cos t / wavelength, M = [[cos d, i sin d / eta], [i eta sin d, cos d]],
//! [B; C] = M1 M2 ... Mk [1; eta_s], r = (eta0 B - C) / (eta0 B + C), R = |r|^2, T = 4 eta0 Re(eta_s) / |eta0 B + C|^2.
//! Real indices have no absorption, so R + T must be 1: it is worked out in every answer and a deviation over 1e-9 makes the answer Not checked.
//! Absorbing layers are not worked out: the energy balance of those (R + T + A = 1) needs the absorption worked out apart from the matrix, and it is not.
//! `polarisation mean` is (Rs + Rp) / 2, unpolarised light. Each trial draws one error for each layer, in the order of the file, from the typed
//! distributions with the splitmix64 of wave sensitivity; the yield is judged by its Wilson interval, as there. Only the design wavelength is judged.

use super::cmd::*;
use super::sensitivity::{z_of, Rng};
use super::tab;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave sensitivity stack: a stack of thin layers, each with its own thickness error, at an angle and a polarisation

usage:
  wave sensitivity stack STACK.csv, medium index 1, substrate index 1.52, design wavelength 550 nm, incidence 30 deg, polarisation p,
      layers 5, reflectance <= 2 %, yield >= 95 %, confidence 95 % [, trials 20000] [, seed 7] [--json]

STACK.csv has a heading and one row for each layer, the first row touching the medium (made-up example):
  index,thickness_nm,error
  2.35,58.511,normal sigma 1.5 nm
  1.38,99.638,uniform 3 nm
  2.35,quarter,normal sigma 1 %
index is real, 1 to 100 (no absorption: a column k or extinction is refused). thickness_nm (or thickness_um) is a number or the word quarter,
which is design wavelength / (4 index). error is typed for every layer and never assumed: normal sigma 1.5 nm, uniform 3 nm (from -3 to +3), or the
same in % of that layer. A normal sigma must be under a fifth of the thickness, a uniform half width under the thickness. An optional name column.
layers 5 must equal the number of rows: a file that lost a row is refused. incidence (0 deg or more, under 90) and polarisation (s, p or mean, which is
(Rs + Rp) / 2) are typed; the answer says that R and T of the nominal stack add to 1 (a deviation over 1e-9 makes it Not checked).
Each trial draws an error for every layer and works out the reflectance at the design wavelength; the yield and its Wilson interval are as in
wave sensitivity (confidence 90, 95, 99 or 99.9 %; trials 10000 and seed 1 when not typed, both printed; splitmix64). Beyond the critical angle a
layer is evanescent and is worked out as such. The answer also gives the change of reflectance per nm of each layer at the nominal stack.
Not worked out: absorbing layers, dispersion (the indices are the same at every wavelength), a band of wavelengths, scatter, a back surface.

exit codes: 0 held, 2 a file or line that cannot be read, 3 the yield fails, 5 not checked
";

#[derive(Clone, Copy)]
pub(super) struct C {
    pub re: f64,
    pub im: f64,
}

impl C {
    pub fn new(re: f64, im: f64) -> C {
        C { re, im }
    }
    pub fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
    pub fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
    pub fn div(self, o: C) -> C {
        let d = o.re * o.re + o.im * o.im;
        C::new((self.re * o.re + self.im * o.im) / d, (self.im * o.re - self.re * o.im) / d)
    }
    pub fn abs2(self) -> f64 {
        self.re * self.re + self.im * self.im
    }
    pub fn cos(self) -> C {
        C::new(self.re.cos() * self.im.cosh(), -self.re.sin() * self.im.sinh())
    }
    pub fn sin(self) -> C {
        C::new(self.re.sin() * self.im.cosh(), self.re.cos() * self.im.sinh())
    }
}

#[derive(Clone, Copy)]
enum Pol {
    S,
    P,
    Mean,
}

#[derive(Clone, Copy)]
enum Kind {
    Normal,
    Uniform,
}

struct Layer {
    n: f64,
    d: f64,
    quarter: bool,
    kind: Kind,
    size: f64,
    pct: bool,
}

struct Setup {
    n0: f64,
    ns: f64,
    wl: f64,
    theta: f64,
    pol: Pol,
}

fn cos_t(n0: f64, theta: f64, n: f64) -> C {
    let x = 1. - (n0 * theta.sin() / n).powi(2);
    if x >= 0. {
        C::new(x.sqrt(), 0.)
    } else {
        C::new(0., (-x).sqrt())
    }
}

fn eta(n: f64, c: C, p: bool) -> C {
    if p {
        C::new(n, 0.).div(c)
    } else {
        C::new(n * c.re, n * c.im)
    }
}

/// (R, T) for one polarisation, from the characteristic matrix.
fn rt_one(s: &Setup, layers: &[(f64, f64)], p: bool) -> (f64, f64) {
    let e0 = eta(s.n0, cos_t(s.n0, s.theta, s.n0), p);
    let es = eta(s.ns, cos_t(s.n0, s.theta, s.ns), p);
    let (mut b, mut c) = (C::new(1., 0.), es);
    for &(n, d) in layers.iter().rev() {
        let ct = cos_t(s.n0, s.theta, n);
        let e = eta(n, ct, p);
        let k = 2. * std::f64::consts::PI * n * d / s.wl;
        let delta = C::new(k * ct.re, k * ct.im);
        let (cd, sd) = (delta.cos(), delta.sin());
        let i = C::new(0., 1.);
        let nb = cd.mul(b).add(i.mul(sd).div(e).mul(c));
        let nc = i.mul(e).mul(sd).mul(b).add(cd.mul(c));
        b = nb;
        c = nc;
    }
    let eb = e0.mul(b);
    let den = eb.add(c);
    let num = eb.add(C::new(-c.re, -c.im));
    let r = num.div(den).abs2();
    let t = 4. * e0.re * es.re / den.abs2();
    (r, t)
}

fn rt(s: &Setup, layers: &[(f64, f64)]) -> (f64, f64) {
    match s.pol {
        Pol::S => rt_one(s, layers, false),
        Pol::P => rt_one(s, layers, true),
        Pol::Mean => {
            let (a, b) = (rt_one(s, layers, false), rt_one(s, layers, true));
            ((a.0 + b.0) / 2., (a.1 + b.1) / 2.)
        }
    }
}

fn read_err(name: &str, n: usize, cell: &str) -> Result<(Kind, f64, bool), String> {
    let low = cell.to_lowercase();
    let low = low.trim();
    let (kind, body) = if let Some(b) = low.strip_prefix("normal sigma") {
        (Kind::Normal, b)
    } else if let Some(b) = low.strip_prefix("uniform") {
        (Kind::Uniform, b)
    } else {
        return Err(format!("{name}: line {n}: the error \"{cell}\" is written normal sigma 1.5 nm, or uniform 3 nm (nm, um or %); it is never assumed"));
    };
    let (v, u) = number_and_unit(body).ok_or_else(|| format!("{name}: line {n}: the error \"{cell}\" needs a number and its unit (nm, um or %)"))?;
    let (v, pct) = match u.as_str() {
        "%" => (v, true),
        "nm" => (v, false),
        "um" | "µm" | "μm" => (v * 1000., false),
        _ => return Err(format!("{name}: line {n}: the error \"{cell}\" needs its unit: nm, um or %")),
    };
    if !(v > 0.) {
        return Err(format!("{name}: line {n}: the size of the error \"{cell}\" is above 0"));
    }
    Ok((kind, v, pct))
}

fn read_stack(name: &str, text: &str, wl: f64) -> Result<(Vec<Layer>, bool), String> {
    let t = tab::read(name, text)?;
    for h in &t.head {
        if h == "k" || h.starts_with("extinction") || h.starts_with("kappa") || h.starts_with("imag") {
            return Err(format!("{name}: the column \"{h}\" holds an absorbing layer, which is not worked out here (the indices are real)"));
        }
    }
    tab::only(name, &t.head, &["index", "thickness", "error", "name"])?;
    let ix = tab::need(name, &t.head, "index", "the real index of each layer")?;
    let tx = tab::need(name, &t.head, "thickness", "thickness_nm or thickness_um")?;
    let ex = tab::need(name, &t.head, "error", "an error for every layer: normal sigma 1.5 nm")?;
    let unit = tab::unit_of(&t.head[tx], "thickness");
    let scale = match unit.as_str() {
        "nm" => 1.,
        "um" | "µm" | "μm" => 1000.,
        _ => return Err(format!("{name}: the thickness column is thickness_nm or thickness_um; its unit is asked for, never guessed")),
    };
    if t.rows.is_empty() {
        return Err(format!("{name}: no layers"));
    }
    if t.rows.len() > 200 {
        return Err(format!("{name}: more than 200 layers"));
    }
    let mut out = vec![];
    for (n, cs) in &t.rows {
        let idx = tab::num(name, *n, "index", &cs[ix])?;
        if !(1. ..100.).contains(&idx) {
            return Err(format!("{name}: line {n}: an index is a plain real number from 1 to 100 (a complex index is not worked out)"));
        }
        let (d, quarter) = if cs[tx].eq_ignore_ascii_case("quarter") {
            (wl / (4. * idx), true)
        } else {
            let v = tab::num(name, *n, "thickness", &cs[tx])? * scale;
            if !(v > 0.) {
                return Err(format!("{name}: line {n}: a thickness is above 0"));
            }
            (v, false)
        };
        let (kind, size, pct) = read_err(name, *n, &cs[ex])?;
        let sz = if pct { size / 100. * d } else { size };
        match kind {
            Kind::Normal if sz * 5. >= d => return Err(format!("{name}: line {n}: a normal sigma of {} nm is not below a fifth of the thickness, {} nm: the thickness could reach 0 or less", fmt(sz), fmt(d))),
            Kind::Uniform if sz >= d => return Err(format!("{name}: line {n}: a uniform half width of {} nm is not below the thickness, {} nm", fmt(sz), fmt(d))),
            _ => {}
        }
        out.push(Layer { n: idx, d, quarter, kind, size, pct });
    }
    Ok((out, t.dropped))
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("sensitivity stack", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("sensitivity stack needs one line of inputs; see: wave sensitivity stack --help");
    }
    let (mut n0, mut ns, mut wl, mut theta, mut pol, mut count) = (None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<Pol>, None::<f64>);
    let (mut rlim, mut yreq, mut conf, mut trials, mut seed) = (None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            fn put<T>(slot: &mut Option<T>, v: T, name: &str) -> Result<(), String> {
                if slot.replace(v).is_some() {
                    return Err(format!("{name} is given twice"));
                }
                Ok(())
            }
            let num = |word: &str| number_and_unit(c.get(word.len()..).unwrap_or("")).ok_or_else(|| format!("\"{c}\": {word} needs a number"));
            let index = |word: &str| -> Result<f64, String> {
                let (v, u) = num(word)?;
                if !u.is_empty() || !(v >= 1. && v < 100.) {
                    return Err(format!("\"{c}\": an index is a plain real number from 1 to 100 (a complex index is not worked out)"));
                }
                Ok(v)
            };
            if low.starts_with("medium index") {
                put(&mut n0, index("medium index")?, "medium index")
            } else if low.starts_with("substrate index") {
                put(&mut ns, index("substrate index")?, "substrate index")
            } else if low.starts_with("design wavelength") {
                let (v, u) = num("design wavelength")?;
                let v = match u.to_lowercase().as_str() {
                    "nm" => v,
                    "um" | "µm" | "μm" => v * 1000.,
                    _ => return Err(format!("\"{c}\": design wavelength is in nm or um: design wavelength 550 nm")),
                };
                if !(v > 0.) {
                    return Err(format!("\"{c}\": design wavelength is above 0"));
                }
                put(&mut wl, v, "design wavelength")
            } else if low.starts_with("incidence") {
                let (v, u) = num("incidence")?;
                if !matches!(u.to_lowercase().as_str(), "deg" | "°" | "degree" | "degrees") {
                    return Err(format!("\"{c}\": the angle needs its unit: incidence 30 deg"));
                }
                if !(0. ..90.).contains(&v) {
                    return Err(format!("\"{c}\": the incidence angle is from 0 up to, not including, 90 deg"));
                }
                put(&mut theta, v, "incidence")
            } else if low.starts_with("polarisation") || low.starts_with("polarization") {
                let w = low["polarisation".len()..].trim();
                let p = match w {
                    "s" => Pol::S,
                    "p" => Pol::P,
                    "mean" => Pol::Mean,
                    _ => return Err(format!("\"{c}\": the polarisation is s, p or mean (unpolarised, (Rs + Rp) / 2)")),
                };
                put(&mut pol, p, "polarisation")
            } else if low.starts_with("layers") {
                let (v, u) = num("layers")?;
                if !(u.is_empty() && v.fract() == 0. && (1. ..=200.).contains(&v)) {
                    return Err(format!("\"{c}\": layers is the whole number of rows of the file, 1 to 200"));
                }
                put(&mut count, v, "layers")
            } else if low.starts_with("reflectance") || low.starts_with("yield") {
                let l = limit(c)?;
                let v = match l.unit.to_lowercase().as_str() {
                    "%" => l.value / 100.,
                    "fraction" => l.value,
                    _ => return Err(format!("\"{c}\": the limit needs its unit, % or fraction")),
                };
                if !(0. ..=1.).contains(&v) {
                    return Err(format!("\"{c}\": a limit is from 0 to 100 %"));
                }
                if low.starts_with("reflectance") {
                    if l.op != Op::Le {
                        return Err(format!("\"{c}\": the limit of a trial is its reflectance, written reflectance <= 2 %"));
                    }
                    put(&mut rlim, v, "reflectance limit")
                } else {
                    if l.op != Op::Ge {
                        return Err(format!("\"{c}\": a yield takes >=: yield >= 95 %"));
                    }
                    put(&mut yreq, v, "yield")
                }
            } else if low.starts_with("confidence") {
                let (v, u) = num("confidence")?;
                if u != "%" || z_of(v).is_none() {
                    return Err(format!("\"{c}\": the confidence is 90 %, 95 %, 99 % or 99.9 %"));
                }
                put(&mut conf, v, "confidence")
            } else if low.starts_with("trials") {
                let (v, u) = num("trials")?;
                if !(u.is_empty() && v.fract() == 0. && (100. ..=5_000_000.).contains(&v)) {
                    return Err(format!("\"{c}\": the trials are a whole number from 100 to 5000000"));
                }
                put(&mut trials, v, "trials")
            } else if low.starts_with("seed") {
                let (v, u) = num("seed")?;
                if !(u.is_empty() && v.fract() == 0. && (0. ..=9_007_199_254_740_991.).contains(&v)) {
                    return Err(format!("\"{c}\": the seed is a whole number from 0 to 9007199254740991"));
                }
                put(&mut seed, v, "seed")
            } else if low.starts_with("band") || low.starts_with("step") {
                Err(format!("\"{c}\": a stack is judged at the design wavelength only; a band is not worked out here (use wave sensitivity for one layer over a band)"))
            } else {
                Err(format!("\"{c}\" is not an input of sensitivity stack: medium index, substrate index, design wavelength, incidence, polarisation, layers, reflectance <= .., yield >= .., confidence, trials, seed"))
            }
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let (Some(n0), Some(ns), Some(wl), Some(theta)) = (n0, ns, wl, theta) else { return bad("sensitivity stack needs medium index, substrate index, design wavelength and incidence (0 deg is typed too): nothing is assumed") };
    let Some(count) = count else { return bad("sensitivity stack needs layers N, the number of rows of the file, so that a file that lost a row is found") };
    let (Some(rlim), Some(yreq), Some(conf)) = (rlim, yreq, conf) else { return bad("sensitivity stack needs reflectance <= .. , yield >= .. and confidence .. %: none of them is assumed") };
    if theta > 0. && pol.is_none() {
        return bad("an oblique incidence needs its polarisation: polarisation s, p or mean");
    }
    let path = cli.files[0].clone();
    let text = match read_text(&path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let (layers, dropped) = match read_stack(&path, &text, wl) {
        Ok(x) => x,
        Err(e) => return bad(&e),
    };
    if layers.len() as f64 != count {
        return bad(&format!("{path}: the file has {} layers and layers {} was typed: a row is missing or too many (a cut file is never passed)", layers.len(), fmt(count)));
    }
    let pol_typed = pol;
    let pol = pol.unwrap_or(Pol::S);
    let pol_name = match pol_typed {
        None => "none typed (normal incidence: s and p are the same)",
        Some(Pol::S) => "s",
        Some(Pol::P) => "p",
        Some(Pol::Mean) => "mean of s and p",
    };
    let setup = Setup { n0, ns, wl, theta: theta.to_radians(), pol };
    let z = z_of(conf).unwrap_or(1.959963984540054);
    let (n_trials, seed) = (trials.unwrap_or(10_000.) as usize, seed.unwrap_or(1.) as u64);
    let nominal: Vec<(f64, f64)> = layers.iter().map(|l| (l.n, l.d)).collect();
    let (r0, t0) = rt(&setup, &nominal);
    let balance = (r0 + t0 - 1.).abs();
    let pct = |v: f64| format!("{} %", d3(v * 100.));
    let mut per_layer = vec![];
    for k in 0..layers.len() {
        let (mut up, mut dn) = (nominal.clone(), nominal.clone());
        up[k].1 += 0.001;
        dn[k].1 -= 0.001;
        per_layer.push(format!("layer {}: {} per nm", k + 1, pct((rt(&setup, &up).0 - rt(&setup, &dn).0) / 0.002)));
    }
    let describe: Vec<String> = layers
        .iter()
        .enumerate()
        .map(|(k, l)| {
            let size = if l.pct { l.size / 100. * l.d } else { l.size };
            let e = match l.kind {
                Kind::Normal => format!("normal, sigma {} nm", fmt(size)),
                Kind::Uniform => format!("uniform, from -{} to +{} nm", fmt(size), fmt(size)),
            };
            format!("layer {}: index {}, thickness {} nm{}, error {}", k + 1, fmt(l.n), d3(l.d), if l.quarter { " (a quarter wave)" } else { "" }, e)
        })
        .collect();
    let mut items = vec![
        Item::tagged("INFO", "stack", V::Pass, format!("{} layers from the medium (index {}) to the substrate (index {}); design wavelength {} nm; incidence {} deg, polarisation {}", layers.len(), fmt(n0), fmt(ns), fmt(wl), fmt(theta), pol_name)),
        Item::tagged("INFO", "layers", V::Pass, describe.join("; ")),
    ];
    if !(balance <= 1e-9) {
        items.push(Item::nc("energy balance", format!("R + T = {:.12} for the nominal stack, which is not 1 within 1e-9: the matrix result is not trusted, so nothing is judged", r0 + t0)));
        return finish("wave sensitivity stack: a stack under random errors of its layer thicknesses", &[], &items, cli.json);
    }
    items.push(Item::tagged("INFO", "nominal", V::Pass, format!("reflectance {}, transmittance {}; R + T = {:.9} (no absorption, so 1 within 1e-9)", pct(r0), pct(t0), r0 + t0)));
    items.push(Item::tagged("INFO", "sensitivity", V::Pass, format!("change of reflectance per nm of thickness at the nominal stack: {}", per_layer.join("; "))));
    let mut rng = Rng(seed);
    let (mut pass, mut sum, mut top) = (0usize, 0., 0f64);
    let mut cur = nominal.clone();
    for _ in 0..n_trials {
        for (k, l) in layers.iter().enumerate() {
            let size = if l.pct { l.size / 100. * l.d } else { l.size };
            let e = match l.kind {
                Kind::Normal => size * rng.normal(),
                Kind::Uniform => size * (2. * rng.uniform() - 1.),
            };
            cur[k].1 = l.d + e;
        }
        let r = rt(&setup, &cur).0;
        sum += r;
        top = top.max(r);
        if Op::Le.holds(r, rlim) {
            pass += 1;
        }
    }
    let nn = n_trials as f64;
    let p = pass as f64 / nn;
    let denom = 1. + z * z / nn;
    let centre = (p + z * z / (2. * nn)) / denom;
    let half = z * (p * (1. - p) / nn + z * z / (4. * nn * nn)).sqrt() / denom;
    let (wlo, whi) = ((centre - half).max(0.), (centre + half).min(1.));
    items.push(Item::tagged("INFO", "random trials", V::Pass, format!("{} trials, seed {}; one error drawn for each layer in each trial, in the order of the file; reflectance at the design wavelength", n_trials, seed)));
    items.push(Item::tagged("INFO", "trials", V::Pass, format!("mean reflectance {}; the highest seen in the trials {} (the highest seen is not a bound); {} of {} trials within {}", pct(sum / nn), pct(top), pass, n_trials, pct(rlim))));
    let what = format!("yield >= {} (reflectance <= {}) at {} % confidence", pct(yreq), pct(rlim), fmt(conf));
    let body = format!("yield {} ({} of {}), sampling interval {} to {} at {} % confidence (seed {})", pct(p), pass, n_trials, pct(wlo), pct(whi), fmt(conf), seed);
    if Op::Ge.holds(wlo, yreq) {
        items.push(Item::new(&what, V::Pass, format!("{body}; the whole interval is at or above the required yield (margin {} on its lower end)", pct(wlo - yreq))));
    } else if !Op::Ge.holds(whi, yreq) {
        items.push(Item::new(&what, V::Fail, format!("{body}; the whole interval is below the required yield (margin {} on its upper end)", pct(whi - yreq))));
    } else {
        items.push(Item::nc(&what, format!("{body}; the required yield lies inside the interval: the number of trials is too small to tell. More trials narrow it")));
    }
    if dropped {
        items.push(lost("layers"));
    }
    let notes = vec![
        "characteristic matrix of each layer, real indices as typed and the same at every wavelength; no absorption, dispersion, scatter or back surface; the design wavelength only".to_string(),
        format!("random numbers: splitmix64 from the seed {seed}; the same seed and trials give the same answer"),
    ];
    finish("wave sensitivity stack: a stack under random errors of its layer thicknesses", &notes, &items, cli.json)
}
