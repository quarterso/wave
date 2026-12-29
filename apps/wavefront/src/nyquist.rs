//! `wave nyquist pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, curve LENS.csv` (row 100): does the lens resolve what
//! the pixel pitch can sample?
//!
//! Nyquist = 1 / (2 x pitch). Diffraction cutoff = 1 / (wavelength x f number) (any optics text; Smith, Modern Optical Engineering,
//! Goodman, Introduction to Fourier Optics; not opened here). The best MTF that any lens can reach at a frequency v is the
//! diffraction limited one of a clear circular pupil, in one wavelength: (2 / pi) (acos x - x sqrt(1 - x^2)), x = v / cutoff. A
//! wanted MTF above it cannot be met whatever the lens, which is a FAIL of the design and not of the lens. The MTF of the lens is
//! the number that was stated or a measured curve; between two samples it is bracketed, never taken from one side.
//! A colour filter is only counted when `bayer` is stated: red and blue are then sampled every second pixel (pitch 2 x pitch).

use super::cmd::*;
use super::tab;
use super::{fmt, norm, number_and_unit, Outcome};

pub const HELP: &str = "\
wave nyquist: does the lens resolve what the pixel pitch can sample?

usage:
  wave nyquist pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 0.45 at 100 lp/mm [, bayer] [--json]
  wave nyquist pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, curve LENS.csv [, bayer]

Nyquist = 1 / (2 pixel pitch).   Diffraction cutoff = 1 / (wavelength x f number).   The f number is 0.5 or more (a lens in air).
The wanted MTF at Nyquist is typed (a fraction, or in %); nothing is assumed. The MTF of the lens is stated (mtf 0.45 at 100 lp/mm,
which must be at the Nyquist frequency) or measured: LENS.csv has a heading, frequency_lp/mm,mtf (mtf_% for percent), and the
Nyquist frequency lies between two of its samples or on one. Between two samples the value is bracketed: it holds when both
samples hold and fails when both fail; otherwise it is Not checked. At least 4 samples and a step of at most half the
Nyquist frequency (this program's own rule).
Two answers: the best MTF any lens could reach at Nyquist for this wavelength and f number (a wanted value above it cannot be met
whatever the lens: FAIL), and the MTF of your lens (PASS, FAIL with its margin, or Not checked). An MTF above 0 at or above the cutoff,
or above what diffraction allows, does not fit the numbers typed: Not checked.
bayer   only when you state it: red and blue are sampled every second pixel, so their Nyquist is 1 / (4 pitch). Green is not
        given (it depends on the way the picture is built).

exit codes: 0 all held, 2 a line or file that cannot be read, 3 a limit failed, 5 not checked
";

/// MTF of a perfect lens with a clear circular pupil, as a fraction of its cutoff.
fn ideal(x: f64) -> f64 {
    if x >= 1. {
        0.
    } else {
        2. / std::f64::consts::PI * (x.acos() - x * (1. - x * x).sqrt())
    }
}

fn length_mm(v: f64, u: &str, what: &str) -> Result<f64, String> {
    match u.to_lowercase().as_str() {
        "nm" => Ok(v * 1e-6),
        "um" | "µm" | "μm" => Ok(v * 1e-3),
        "mm" => Ok(v),
        _ => Err(format!("{what} is in nm, um or mm: {what} 5 um")),
    }
}

struct Curve {
    f: Vec<f64>,
    m: Vec<f64>,
    dropped: bool,
}

fn read_curve(name: &str, text: &str) -> Result<Curve, String> {
    let t = tab::read(name, text)?;
    tab::only(name, &t.head, &["frequency", "mtf"])?;
    let fi = tab::need(name, &t.head, "frequency", "frequency_lp/mm")?;
    let mi = tab::need(name, &t.head, "mtf", "mtf or mtf_%")?;
    if t.head.len() != 2 {
        return Err(format!("{name}: a curve has two columns, frequency and mtf"));
    }
    match tab::unit_of(&t.head[fi], "frequency").as_str() {
        "lp/mm" | "cycles/mm" | "c/mm" | "cy/mm" => {}
        u => return Err(format!("{name}: the frequency is in lp/mm (write frequency_lp/mm); \"{u}\" is not converted")),
    }
    let pct = match tab::unit_of(&t.head[mi], "mtf").as_str() {
        "" | "fraction" | "ratio" => false,
        "%" | "percent" => true,
        u => return Err(format!("{name}: the unit of the mtf, \"{u}\", is not % or a fraction")),
    };
    let mut p: Vec<(f64, f64)> = vec![];
    for (n, cs) in &t.rows {
        let f = tab::num(name, *n, "frequency", &cs[fi])?;
        let mut m = tab::num(name, *n, "mtf", &cs[mi])?;
        if pct {
            m /= 100.;
        }
        if f < 0. || !(-1e-12..=1. + 1e-12).contains(&m) {
            return Err(format!("{name}: line {n}: a frequency of 0 or more and an mtf from 0 to 1 are needed (a percent is written mtf_% in the heading)"));
        }
        p.push((f, m));
    }
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    if p.windows(2).any(|w| w[0].0 == w[1].0) {
        return Err(format!("{name}: a frequency stands twice"));
    }
    if p.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    Ok(Curve { f: p.iter().map(|x| x.0).collect(), m: p.iter().map(|x| x.1).collect(), dropped: t.dropped })
}

enum Lens {
    None,
    Stated(f64, f64),
    Curve(String, Curve),
}

fn lens_item(what: &str, nyq: f64, cutoff: f64, best: f64, want: f64, lens: &Lens) -> Item {
    let (value, lo, hi, how) = match lens {
        Lens::None => return Item::nc(what, "no lens MTF was given: type mtf 0.45 at 100 lp/mm or curve LENS.csv".into()),
        Lens::Stated(m, f) => {
            if (f - nyq).abs() > 0.005 * nyq {
                return Item::nc(what, format!("the MTF was stated at {} lp/mm and the Nyquist frequency is {} lp/mm; its value at Nyquist is not known from it", fmt(*f), d2(nyq)));
            }
            (*m, *m, *m, format!("stated {} at {} lp/mm", d3(*m), fmt(*f)))
        }
        Lens::Curve(name, c) => {
            if c.f.len() < 4 {
                return Item::nc(what, format!("{name} has only {} samples (at least 4 are needed; this program's own rule)", c.f.len()));
            }
            let (first, last) = (c.f[0], c.f[c.f.len() - 1]);
            if nyq < first * (1. - 1e-9) || nyq > last * (1. + 1e-9) {
                return Item::nc(what, format!("{name} covers {} to {} lp/mm and the Nyquist frequency, {} lp/mm, lies outside it; the curve is not extended", fmt(first), fmt(last), d2(nyq)));
            }
            match c.f.iter().position(|&f| (f - nyq).abs() <= 1e-9 * nyq) {
                Some(i) => (c.m[i], c.m[i], c.m[i], format!("measured {} at {} lp/mm", d3(c.m[i]), fmt(c.f[i]))),
                None => {
                    let j = c.f.iter().position(|&f| f > nyq).unwrap_or(c.f.len() - 1).max(1);
                    let (a, b) = (j - 1, j);
                    if c.f[b] - c.f[a] > 0.5 * nyq {
                        return Item::nc(what, format!("the samples around Nyquist, {} and {} lp/mm, are more than half the Nyquist frequency apart (this program's own rule)", fmt(c.f[a]), fmt(c.f[b])));
                    }
                    let v = c.m[a] + (c.m[b] - c.m[a]) * (nyq - c.f[a]) / (c.f[b] - c.f[a]);
                    (v, c.m[a].min(c.m[b]), c.m[a].max(c.m[b]), format!("measured, straight line between {} at {} and {} at {} lp/mm", d3(c.m[a]), fmt(c.f[a]), d3(c.m[b]), fmt(c.f[b])))
                }
            }
        }
    };
    if hi > best + 0.01 || (nyq >= cutoff && hi > 1e-6) {
        return Item::nc(what, format!("{how}: more than diffraction allows ({} at most at this f number and wavelength; cutoff {} lp/mm), so the numbers typed do not fit the lens", d3(best), d2(cutoff)));
    }
    let (h_lo, h_hi) = (Op::Ge.holds(lo, want), Op::Ge.holds(hi, want));
    let text = format!("{} at Nyquist {} lp/mm, wanted {} (margin {}); {how}", d3(value), d2(nyq), d3(want), d3(value - want));
    if h_lo && h_hi {
        Item::new(what, V::Pass, text)
    } else if !h_lo && !h_hi {
        Item::new(what, V::Fail, text)
    } else {
        Item::nc(what, format!("the value at Nyquist lies between two samples, {} and {}, with the wanted {} between them; measure at the Nyquist frequency ({})", d3(lo), d3(hi), d3(want), d2(nyq)))
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("nyquist", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("nyquist needs one line: pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 0.45 at 100 lp/mm; see: wave nyquist --help");
    }
    let (mut pitch, mut wl, mut fnum, mut want, mut lens, mut bayer) = (None, None, None, None, Lens::None, false);
    let mut given_lens = false;
    let mut dropped = false;
    let mut seen: Vec<String> = vec![];
    for c in cells(&cli.lines[0]) {
        let n = norm(c);
        // One value for each name: the later of two would win in silence.
        let key = if c.contains(">=") || c.contains("<=") { "the wanted mtf" } else { ["pixel", "wavelength", "f number"].into_iter().find(|k| n.starts_with(k)).unwrap_or("") };
        if !key.is_empty() {
            if seen.iter().any(|s| s == key) {
                return bad(&format!("{key} is given twice"));
            }
            seen.push(key.to_string());
        }
        let r: Result<(), String> = (|| {
            if n == "bayer" || n == "colour filter bayer" || n == "color filter bayer" {
                bayer = true;
            } else if c.contains(">=") || c.contains("<=") {
                let l = limit(c)?;
                if !(l.name == "mtf" || l.name == "mtf at nyquist") || l.op != Op::Ge {
                    return Err(format!("\"{c}\": the wanted value is written mtf >= 0.3 (an MTF is wanted high)"));
                }
                let v = match l.unit.to_lowercase().as_str() {
                    "" | "fraction" => l.value,
                    "%" => l.value / 100.,
                    _ => return Err(format!("\"{c}\": the MTF is a fraction or in %")),
                };
                if !(v > 0. && v <= 1.) {
                    return Err(format!("\"{c}\": a wanted MTF lies above 0 and at most 1 (or 100 %)"));
                }
                want = Some(v);
            } else if n.starts_with("pixel") {
                let b = n.strip_prefix("pixel pitch").or(n.strip_prefix("pixel")).unwrap_or("");
                let (v, u) = number_and_unit(b).ok_or_else(|| format!("\"{c}\": the pixel pitch is written pixel 5 um"))?;
                pitch = Some(length_mm(v, &u, "pixel pitch")?);
            } else if n.starts_with("wavelength") {
                let (v, u) = number_and_unit(&n[10..]).ok_or_else(|| format!("\"{c}\": the wavelength is written wavelength 500 nm"))?;
                wl = Some(length_mm(v, &u, "wavelength")?);
            } else if n.starts_with("f number") {
                let (v, u) = number_and_unit(&n[8..]).ok_or_else(|| format!("\"{c}\": the f number is written f number 4"))?;
                if !u.is_empty() {
                    return Err(format!("\"{c}\": an f number has no unit"));
                }
                fnum = Some(v);
            } else if n.starts_with("mtf ") {
                let (a, b) = n[4..].split_once(" at ").ok_or_else(|| format!("\"{c}\": a stated MTF is written mtf 0.45 at 100 lp/mm"))?;
                let (m, mu) = number_and_unit(a).ok_or_else(|| format!("\"{c}\": the MTF is not a number"))?;
                let m = match mu.as_str() {
                    "" => m,
                    "%" => m / 100.,
                    _ => return Err(format!("\"{c}\": the MTF is a fraction or in %")),
                };
                let (f, fu) = number_and_unit(b).ok_or_else(|| format!("\"{c}\": the frequency is written 100 lp/mm"))?;
                if !matches!(fu.as_str(), "lp/mm" | "cycles/mm" | "cy/mm" | "c/mm") || !(f > 0.) || !(0. ..=1.).contains(&m) {
                    return Err(format!("\"{c}\": a stated MTF is from 0 to 1, at a frequency above 0 in lp/mm"));
                }
                if given_lens {
                    return Err("two lens MTFs were given (stated or a curve); give one".into());
                }
                given_lens = true;
                lens = Lens::Stated(m, f);
            } else if n.starts_with("curve ") {
                if given_lens {
                    return Err("two lens MTFs were given (stated or a curve); give one".into());
                }
                given_lens = true;
                let path = c.get(6..).unwrap_or("").trim();
                let text = read_text(path)?;
                let cv = read_curve(path, &text)?;
                dropped = cv.dropped;
                lens = Lens::Curve(base(path), cv);
            } else {
                return Err(format!("\"{c}\" is not part of a nyquist line: pixel, wavelength, f number, mtf >= .., mtf .. at .. lp/mm, curve FILE, bayer"));
            }
            Ok(())
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let (Some(p), Some(w), Some(nn), Some(want)) = (pitch, wl, fnum, want) else { return bad("nyquist needs pixel, wavelength, f number and the wanted mtf: nothing is assumed (pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3)") };
    if !(p > 0. && w > 0. && nn > 0.) {
        return bad("the pixel pitch, the wavelength and the f number are above 0");
    }
    // A lens in air takes in at most a half sphere: 1 / (2 N) = sin(90 deg) = 1.
    if nn < 0.5 {
        return bad("the f number is 0.5 or more: no lens in air is faster, and nothing in air resolves more than 2 / wavelength");
    }
    let nyq = 1. / (2. * p);
    let cutoff = 1. / (w * nn);
    let best = ideal(nyq / cutoff);
    let mut items = vec![];
    if dropped {
        items.push(lost("curve points"));
    }
    items.push(Item::tagged("INFO", "nyquist", V::Pass, format!("1 / (2 x {} um) = {} lp/mm", fmt(p * 1e3), d2(nyq))));
    items.push(Item::tagged("INFO", "diffraction cutoff", V::Pass, format!("1 / ({} nm x {}) = {} lp/mm", fmt(w * 1e6), fmt(nn), d2(cutoff))));
    items.push(Item::tagged("INFO", "cutoff over nyquist", V::Pass, format!("{} ({})", d2(cutoff / nyq), if cutoff > nyq { "the pixels set the finest detail" } else { "the lens sets the finest detail: nothing above the cutoff reaches the sensor" })));
    if bayer {
        items.push(Item::tagged("INFO", "bayer nyquist", V::Pass, format!("red and blue are sampled every second pixel: 1 / (4 x {} um) = {} lp/mm; green is not given (it depends on the way the picture is built)", fmt(p * 1e3), d2(nyq / 2.))));
    }
    let at = format!("best possible MTF at Nyquist >= {}", d3(want));
    items.push(Item::new(&at, if Op::Ge.holds(best, want) { V::Pass } else { V::Fail }, format!("{} for a perfect lens at this wavelength and f number (margin {}){}", d3(best), d3(best - want), if best >= want { "" } else { ": the wanted value cannot be met whatever the lens" })));
    items.push(lens_item(&format!("lens MTF at Nyquist >= {}", d3(want)), nyq, cutoff, best, want, &lens));
    let notes = vec![
        "the best possible MTF is for a clear circular pupil in one wavelength; a real lens with aberrations, a central stop or several wavelengths gives less".to_string(),
        "the MTF of the lens is not the MTF of the camera: the pixel aperture, the filter in front of the sensor and the picture processing are not in it".to_string(),
    ];
    finish("wave nyquist: lens resolution against pixel pitch", &notes, &items, cli.json)
}
