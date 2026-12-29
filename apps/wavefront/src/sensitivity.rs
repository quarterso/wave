//! `wave sensitivity medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness error normal sigma 1.5 nm,
//! reflectance <= 2 %, yield >= 95 %, confidence 95 %, trials 10000, seed 7` (row 81): how a thin layer's reflectance stands up to errors of
//! its thickness, by random trials through the characteristic matrix of `wave layer`.
//!
//! One layer, normal incidence, indices real and the same at every wavelength, as in `wave layer`. Each trial draws a thickness error from
//! the typed distribution (normal with a standard deviation, or uniform with a half width; in nm or in % of the thickness) and works out the
//! reflectance at the design wavelength (and the highest over a typed band, including the turning points of the curve between its steps). A trial
//! passes when the reflectance is within the typed limit. The YIELD is passes / trials. Its sampling error is part of the verdict: the Wilson interval
//! of the yield at the typed confidence (90, 95, 99 or 99.9 %); `yield >= Y` is PASS only when the whole interval is at or above Y, FAIL only when it is
//! all below, and Not checked in between (more trials narrow it).
//! THE RANDOM NUMBERS are splitmix64 from the typed seed (printed; 1 when none is typed), uniform u = ((x >> 11) + 0.5) / 2^53, a normal by Box-Muller
//! sqrt(-2 ln u1) cos(2 pi u2). The same seed and trials give the same answer on every machine. The highest reflectance seen in the trials is shown
//! as that and is NOT a bound.

use super::cmd::*;
use super::layer::reflectance;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave sensitivity: reflectance of one thin layer under random errors of its thickness

usage:
  wave sensitivity medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness error normal sigma 1.5 nm,
      reflectance <= 2 %, yield >= 95 %, confidence 95 % [, thickness 99.64 nm] [, band 450 .. 650 nm, step 50 nm] [, trials 20000] [, seed 7] [--json]

For a stack of layers, with an angle and a polarisation, each layer with its own error: wave sensitivity stack --help

The layer is the one of wave layer: three real indices as typed (no dispersion), normal incidence. Without a thickness it is a quarter
wave at the design wavelength. The error of the thickness is typed, never assumed:
  thickness error normal sigma 1.5 nm      a normal distribution with this standard deviation (nm, or % of the thickness)
  thickness error uniform 3 nm             uniform from -3 to +3 nm (nm, or %)
Each trial draws an error, works out the reflectance at the design wavelength (or the highest over the band, with the turning points between the steps), and
passes when it is within the limit. reflectance <= 2 % is the limit of one trial; yield >= 95 % is the share of the trials that must pass; confidence 95 %
(90, 95, 99 or 99.9) sets the width of the sampling error. The yield is judged by its Wilson interval: PASS only when the whole interval is at or above the
required yield, FAIL only when it is all below, Not checked in between: use more trials. trials is 10000 and seed is 1 when not typed; both are printed.
The random numbers are splitmix64 from the seed, so the answer repeats on any machine. An error that could make the thickness 0 or less is refused (a normal
sigma must be below a fifth of the thickness, a uniform half width below the thickness).
The answer also gives the nominal reflectance, the change of reflectance per nm of thickness at the nominal, and the mean and the highest reflectance
that the trials gave (the highest seen is not a bound). More trials than 5000000 are refused.

exit codes: 0 held, 2 a line that cannot be read, 3 the yield fails, 5 not checked
";

pub(crate) struct Rng(pub u64);

impl Rng {
    pub(crate) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub(crate) fn uniform(&mut self) -> f64 {
        ((self.next() >> 11) as f64 + 0.5) / 9_007_199_254_740_992.
    }
    pub(crate) fn normal(&mut self) -> f64 {
        let (u1, u2) = (self.uniform(), self.uniform());
        (-2. * u1.ln()).sqrt() * (2. * std::f64::consts::PI * u2).cos()
    }
}

#[derive(Clone, Copy)]
enum Dist {
    Normal(f64),
    Uniform(f64),
}

/// The error as a size in nm, or in % of the thickness: (value, is a percent).
struct Err1 {
    dist_normal: bool,
    value: f64,
    pct: bool,
}

fn nm(v: f64, u: &str, what: &str) -> Result<f64, String> {
    match u.to_lowercase().as_str() {
        "nm" => Ok(v),
        "um" | "µm" | "μm" => Ok(v * 1000.),
        _ => Err(format!("{what} is in nm or um: {what} 550 nm")),
    }
}

pub(crate) fn z_of(conf: f64) -> Option<f64> {
    [(90., 1.6448536269514722), (95., 1.959963984540054), (99., 2.5758293035489004), (99.9, 3.2905267314919255)].iter().find(|(c, _)| (c - conf).abs() < 1e-9).map(|x| x.1)
}

pub fn run(args: &[String]) -> Outcome {
    if args.first().is_some_and(|a| a == "stack") {
        return super::stack::run(&args[1..]);
    }
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("sensitivity", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("sensitivity needs one line of inputs; see: wave sensitivity --help");
    }
    let (mut n0, mut n1, mut ns, mut design, mut thick, mut band, mut step) = (None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<(f64, f64)>, None::<f64>);
    let (mut err, mut rlim, mut yreq, mut conf, mut trials, mut seed): (Option<Err1>, Option<f64>, Option<f64>, Option<f64>, Option<f64>, Option<f64>) = (None, None, None, None, None, None);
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
                put(&mut n0, index("medium index")?, "medium index")?;
            } else if low.starts_with("layer index") {
                put(&mut n1, index("layer index")?, "layer index")?;
            } else if low.starts_with("substrate index") {
                put(&mut ns, index("substrate index")?, "substrate index")?;
            } else if low.starts_with("design wavelength") || low.starts_with("thickness error") || low.starts_with("thickness") || low.starts_with("step") {
                if low.starts_with("thickness error") {
                    let rest = low["thickness error".len()..].trim();
                    let (normal, body) = if let Some(b) = rest.strip_prefix("normal sigma") {
                        (true, b)
                    } else if let Some(b) = rest.strip_prefix("uniform") {
                        (false, b)
                    } else {
                        return Err(format!("\"{c}\": the error is written thickness error normal sigma 1.5 nm, or thickness error uniform 3 nm"));
                    };
                    let (v, u) = number_and_unit(body).ok_or_else(|| format!("\"{c}\": the error needs a number and its unit (nm, um or %)"))?;
                    let (value, pct) = if u == "%" { (v, true) } else { (nm(v, &u, "the error")?, false) };
                    if !(value > 0.) {
                        return Err(format!("\"{c}\": the size of the error is above 0"));
                    }
                    put(&mut err, Err1 { dist_normal: normal, value, pct }, "thickness error")?;
                } else {
                    let (name, slot): (&str, &mut Option<f64>) = if low.starts_with("design") { ("design wavelength", &mut design) } else if low.starts_with("thickness") { ("thickness", &mut thick) } else { ("step", &mut step) };
                    let (v, u) = num(name)?;
                    let v = nm(v, &u, name)?;
                    if !(v > 0.) {
                        return Err(format!("\"{c}\": {name} is above 0"));
                    }
                    put(slot, v, name)?;
                }
            } else if low.starts_with("band") {
                let (a, b) = low[4..].split_once("..").ok_or_else(|| format!("\"{c}\": a band is written band 450 .. 650 nm"))?;
                let (x, ux) = number_and_unit(a).ok_or_else(|| format!("\"{c}\": the start of the band is not a number"))?;
                let (y, uy) = number_and_unit(b).ok_or_else(|| format!("\"{c}\": the end of the band is not a number"))?;
                let ux = if ux.is_empty() { uy.clone() } else { ux };
                let (x, y) = (nm(x, &ux, "the band")?, nm(y, &uy, "the band")?);
                if !(x > 0. && y > x) {
                    return Err(format!("\"{c}\": the band rises from a wavelength above 0 to a longer one"));
                }
                put(&mut band, (x, y), "band")?;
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
                        return Err(format!("\"{c}\": the limit of a layer is its reflectance, written reflectance <= 2 %"));
                    }
                    put(&mut rlim, v, "reflectance limit")?;
                } else {
                    if l.op != Op::Ge {
                        return Err(format!("\"{c}\": a yield takes >= (a larger share passing is better): yield >= 95 %"));
                    }
                    put(&mut yreq, v, "yield")?;
                }
            } else if low.starts_with("confidence") {
                let (v, u) = num("confidence")?;
                if u != "%" || z_of(v).is_none() {
                    return Err(format!("\"{c}\": the confidence is 90 %, 95 %, 99 % or 99.9 %"));
                }
                put(&mut conf, v, "confidence")?;
            } else if low.starts_with("trials") {
                let (v, u) = num("trials")?;
                if !(u.is_empty() && v.fract() == 0. && v >= 100. && v <= 5_000_000.) {
                    return Err(format!("\"{c}\": the trials are a whole number from 100 to 5000000"));
                }
                put(&mut trials, v, "trials")?;
            } else if low.starts_with("seed") {
                let (v, u) = num("seed")?;
                if !(u.is_empty() && v.fract() == 0. && (0. ..=9_007_199_254_740_991.).contains(&v)) {
                    return Err(format!("\"{c}\": the seed is a whole number from 0 to 9007199254740991"));
                }
                put(&mut seed, v, "seed")?;
            } else {
                return Err(format!("\"{c}\" is not an input of sensitivity: medium index, layer index, substrate index, design wavelength, thickness, thickness error, band, step, reflectance <= .., yield >= .., confidence, trials, seed"));
            }
            Ok(())
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let (Some(n0), Some(n1), Some(ns), Some(wl0)) = (n0, n1, ns, design) else { return bad("sensitivity needs medium index, layer index, substrate index and design wavelength: nothing is assumed") };
    let Some(err) = err else { return bad("sensitivity needs the error of the thickness: thickness error normal sigma 1.5 nm, or thickness error uniform 3 nm. It is never assumed") };
    let (Some(rlim), Some(yreq), Some(conf)) = (rlim, yreq, conf) else { return bad("sensitivity needs reflectance <= .. (the limit of one trial), yield >= .. (the share that must pass) and confidence .. %: none of them is assumed") };
    if band.is_some() != step.is_some() {
        return bad("a band needs its step, and a step its band: band 450 .. 650 nm, step 50 nm");
    }
    let z = z_of(conf).unwrap_or(1.959963984540054);
    let (n_trials, seed) = (trials.unwrap_or(10_000.) as usize, seed.unwrap_or(1.) as u64);
    let d_quarter = wl0 / (4. * n1);
    let d = thick.unwrap_or(d_quarter);
    let size = if err.pct { err.value / 100. * d } else { err.value };
    let dist = if err.dist_normal { Dist::Normal(size) } else { Dist::Uniform(size) };
    match dist {
        Dist::Normal(s) if s * 5. >= d => return bad(&format!("a normal sigma of {} nm is not below a fifth of the thickness, {} nm: the thickness could reach 0 or less", fmt(s), fmt(d))),
        Dist::Uniform(h) if h >= d => return bad(&format!("a uniform half width of {} nm is not below the thickness, {} nm: the thickness could reach 0 or less", fmt(h), fmt(d))),
        _ => {}
    }
    // Wavelengths to judge in each trial: the design wavelength alone, or the stepped band (and the turning points, which depend on the thickness).
    let mut stepped: Vec<f64> = vec![wl0];
    if let (Some((lo, hi)), Some(st)) = (band, step) {
        let k = ((hi - lo) / st).round();
        if !(k >= 1. && k <= 2_000_000.) || (lo + k * st - hi).abs() > 1e-9 * hi {
            return bad("the step does not reach the end of the band exactly (and at most 2 000 000 wavelengths): the band is 450 .. 650 nm in steps of 50 nm");
        }
        stepped = (0..=k as usize).map(|i| lo + i as f64 * st).collect();
        stepped.push(wl0);
    }
    let worst_of = |dd: f64| -> f64 {
        let mut w = stepped.iter().map(|&l| reflectance(n0, n1, ns, dd, l)).fold(0., f64::max);
        if let Some((lo, hi)) = band {
            let quarter = 4. * n1 * dd;
            let first = (quarter / hi).ceil().max(1.);
            for k in [first, first + 1.] {
                let l = quarter / k;
                if l >= lo && l <= hi {
                    w = f64::max(w, reflectance(n0, n1, ns, dd, l));
                }
            }
        }
        w
    };
    let nominal = worst_of(d);
    let slope = (reflectance(n0, n1, ns, d + 0.001, wl0) - reflectance(n0, n1, ns, d - 0.001, wl0)) / 0.002;
    let mut rng = Rng(seed);
    let (mut pass, mut sum, mut top) = (0usize, 0., 0f64);
    for _ in 0..n_trials {
        let e = match dist {
            Dist::Normal(s) => s * rng.normal(),
            Dist::Uniform(h) => h * (2. * rng.uniform() - 1.),
        };
        let r = worst_of(d + e);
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
    let pct = |v: f64| format!("{} %", d3(v * 100.));
    let spec = match dist {
        Dist::Normal(s) => format!("normal, sigma {} nm", fmt(s)),
        Dist::Uniform(h) => format!("uniform, from -{} to +{} nm", fmt(h), fmt(h)),
    };
    let mut items = vec![
        Item::tagged("INFO", "layer", V::Pass, format!("medium {}, layer {}, substrate {}; thickness {} nm ({}); quarter wave at {} nm is {} nm", fmt(n0), fmt(n1), fmt(ns), d3(d), if thick.is_some() { "as typed" } else { "a quarter wave, none was typed" }, fmt(wl0), d3(d_quarter))),
        Item::tagged("INFO", "random trials", V::Pass, format!("{} trials, seed {}, thickness error {}; {}", n_trials, seed, spec, if band.is_some() { "highest reflectance over the band in each trial" } else { "reflectance at the design wavelength in each trial" })),
        Item::tagged("INFO", "nominal", V::Pass, format!("reflectance {} at the nominal thickness; the change per nm of thickness at the design wavelength is {} per nm", pct(nominal), pct(slope))),
        Item::tagged("INFO", "trials", V::Pass, format!("mean reflectance {}; the highest seen in the trials {} (the highest seen is not a bound); {} of {} trials within {}", pct(sum / nn), pct(top), pass, n_trials, pct(rlim))),
    ];
    let what = format!("yield >= {} (reflectance <= {}) at {} % confidence", pct(yreq), pct(rlim), fmt(conf));
    let body = format!("yield {} ({} of {}), sampling interval {} to {} at {} % confidence (seed {})", pct(p), pass, n_trials, pct(wlo), pct(whi), fmt(conf), seed);
    if Op::Ge.holds(wlo, yreq) {
        items.push(Item::new(&what, V::Pass, format!("{body}; the whole interval is at or above the required yield (margin {} on its lower end)", pct(wlo - yreq))));
    } else if !Op::Ge.holds(whi, yreq) {
        items.push(Item::new(&what, V::Fail, format!("{body}; the whole interval is below the required yield (margin {} on its upper end)", pct(whi - yreq))));
    } else {
        items.push(Item::nc(&what, format!("{body}; the required yield lies inside the interval: the number of trials is too small to tell. More trials narrow it")));
    }
    let notes = vec![
        "one layer, normal incidence, indices as typed and the same at every wavelength (the matrix of wave layer); no scatter, absorption or error of the index".to_string(),
        format!("random numbers: splitmix64 from the seed {seed}; the same seed and trials give the same answer"),
    ];
    finish("wave sensitivity: one thin layer under random errors of its thickness", &notes, &items, cli.json)
}
