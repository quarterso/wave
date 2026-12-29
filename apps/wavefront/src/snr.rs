//! `wave snr spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm,
//! optical efficiency 40 %, quantum efficiency 80 %, dark current 5 e/s, read noise 8 e, integration time 0.5 s, pixels 1, full well 100000 e,
//! snr >= 100` (row 141): the photons that reach one spectral channel of a spectrometer, the electrons they make, the noise, and the verdicts.
//!
//! CHAIN. Photon energy E = h c / wavelength (h = 6.62607015e-34 J s, c = 299792458 m/s, exact in the SI of 2019). The source is either
//!   spectral radiance L (W or photons per s, m2, sr, nm; the source fills the slit and the acceptance cone): photons per second = L / E x G x pixel bandwidth,
//!       with the etendue G = slit width x slit height x Omega, Omega = pi / (1 + 4 N^2) sr for the f number N of the beam (the solid angle of a cone with half
//!       angle atan(1 / (2 N)); pi / (4 N^2) is its small-angle form), or an etendue typed directly (`etendue 1e-9 m2 sr`);
//!   or spectral flux F (W or photons per s and nm, entering the instrument): photons per second = F / E x pixel bandwidth. A flux needs no slit, f number
//!   or etendue, and typing them with a flux is refused.
//! Electrons per second = photons per second x optical efficiency x quantum efficiency. For the integration time t: signal S = rate x t (all of it in `pixels`
//! pixels, shared evenly), dark D = dark current x t x pixels, read noise R rms in each pixel. Noise variance = S + D + pixels R^2 (shot, dark, read; each is
//! the variance of one source; photon and dark shot noise are Poisson). SNR = S / sqrt(S + D + pixels R^2). dB is 20 log10 of the ratio.
//! The noise that LEADS is the largest of the three variances. The charge in one pixel is S / pixels + dark current x t; a pixel at or over the full well is
//! full (clipped): the SNR is then Not checked, and a limit on the fill fails when over. A full well is typed always. The time that an SNR limit needs is
//! solved from S^2 = snr^2 (S + D + pixels R^2), with S and D in proportion to t: a t^2 - b t - c = 0.
//! Not in it: fixed pattern or pixel to pixel gain, the converter's steps, a background, stray light, the slit's image in the pixels, and the change of the
//! source over the pixel's bandwidth.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave snr: signal to noise and throughput of one spectral channel of a spectrometer

usage:
  wave snr spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm,
      optical efficiency 40 %, quantum efficiency 80 %, dark current 5 e/s, read noise 8 e, integration time 0.5 s, pixels 1, full well 100000 e,
      snr >= 100 [, signal >= 5000 e] [, throughput >= 25 %] [, well fill <= 80 %] [--json]
  wave snr spectral flux 2 nW/nm, wavelength 550 nm, pixel bandwidth 0.1 nm, optical efficiency 40 %, ...      the same from a flux

source        spectral radiance (W/(m2 sr nm), mW/, uW/, or per cm2; photons as ph/(s m2 sr nm)), with the slit width, slit height and f number, or an
              etendue typed (etendue 1e-9 m2 sr); or a spectral flux (W/nm, mW/nm, uW/nm, nW/nm, pW/nm or ph/(s nm)), which takes none of them
wavelength    where the photons are counted (one wavelength; the pixel's band is taken as narrow)
pixel bandwidth   the band that one spectral pixel covers (nm or pm)
optical efficiency, quantum efficiency   in %, typed, never assumed (the throughput is their product)
dark current  electrons per second in one pixel (e/s);  read noise  rms electrons in one pixel (e);  full well  electrons in one pixel (e)
f number      gives the solid angle pi / (1 + 4 N^2), of a straight cone. A lens that keeps the sine condition has pi / (4 N^2): 25 % more light at f/1,
              6 % at f/2, 2 % at f/4. A limit that only one of the two holds is Not checked; an etendue that you type has no such doubt
integration time  s, ms or min;  pixels  the whole number of pixels that the signal of one channel is added from (1 for a single pixel); the light is taken
              to share them evenly
limits (all optional, at least one): snr >= 100 (or in dB: snr >= 40 dB, which is 20 log10 of the ratio), signal >= 5000 e, throughput >= 25 %,
              well fill <= 80 % (the charge in one pixel over the full well)
The answer shows photons per second, electrons, each noise term and which one leads; with an snr limit it also gives the integration time that would reach it.
A pixel at or over the full well is full: the snr is then Not checked and a limit on the well fill fails. No fixed pattern noise, gain differences, converter
steps, background or stray light are in it.

exit codes: 0 all held, 2 a line that cannot be read, 3 a limit failed, 5 not checked
";

const H: f64 = 6.626_070_15e-34;
const C: f64 = 299_792_458.;

fn metres(v: f64, u: &str, what: &str) -> Result<f64, String> {
    match u.to_lowercase().as_str() {
        "m" => Ok(v),
        "mm" => Ok(v * 1e-3),
        "um" | "µm" | "μm" => Ok(v * 1e-6),
        _ => Err(format!("{what} is in m, mm or um")),
    }
}

/// A source quantity: (value per second in photons or watts, is it photons, per area and sr?) from "W/(m2 sr nm)" and its relatives.
#[derive(Clone, Copy)]
struct Src {
    /// W or photons per s, m2, sr, nm (radiance), or per s, nm (flux).
    v: f64,
    photons: bool,
    radiance: bool,
}

fn source(kind: &str, v: f64, u: &str) -> Result<Src, String> {
    let t: String = u.to_lowercase().chars().filter(|c| !matches!(c, ' ' | '^' | '(' | ')' | '*' | '·')).collect::<String>().replace("m²", "m2").replace('µ', "u").replace('μ', "u");
    let (num, den) = t.split_once('/').ok_or_else(|| format!("the unit of the spectral {kind} is missing or not known: {kind} 1e-3 W/(m2 sr nm)"))?;
    let den = den.replace('/', "");
    let (scale, photons) = match num {
        "w" => (1., false),
        "mw" => (1e-3, false),
        "uw" => (1e-6, false),
        "nw" => (1e-9, false),
        "pw" => (1e-12, false),
        "ph" | "photon" | "photons" => (1., true),
        _ => return Err(format!("the unit \"{u}\" is not known: W, mW, uW, nW, pW or ph (photons) over what is per second")),
    };
    // Photons are per second: ph/s... ; the s stands first in the denominator.
    let den = if photons { den.strip_prefix('s').ok_or_else(|| format!("photons are counted per second: ph/(s m2 sr nm); \"{u}\" has no s"))?.to_string() } else { den };
    match (kind, den.as_str()) {
        ("radiance", "m2srnm") => Ok(Src { v: v * scale, photons, radiance: true }),
        ("radiance", "cm2srnm") => Ok(Src { v: v * scale * 1e4, photons, radiance: true }),
        ("flux", "nm") => Ok(Src { v: v * scale, photons, radiance: false }),
        _ => Err(format!("the unit \"{u}\" does not fit a spectral {kind}: {}", if kind == "radiance" { "W/(m2 sr nm) or W/(cm2 sr nm)" } else { "W/nm or ph/(s nm)" })),
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("snr", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("snr needs one line of inputs; see: wave snr --help");
    }
    let (mut src, mut wl, mut sw, mut sh, mut fnum, mut eten, mut bw) = (None::<Src>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>);
    let (mut oe, mut qe, mut dark, mut read, mut t, mut pix, mut well) = (None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>, None::<f64>);
    let (mut l_snr, mut l_sig, mut l_thr, mut l_fill): (Option<(f64, bool, Op)>, Option<(f64, Op)>, Option<(f64, Op)>, Option<(f64, Op)>) = (None, None, None, None);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            fn put<T>(slot: &mut Option<T>, v: T, name: &str) -> Result<(), String> {
                if slot.replace(v).is_some() {
                    return Err(format!("{name} is given twice"));
                }
                Ok(())
            }
            if c.contains(">=") || c.contains("<=") {
                let l = limit(c)?;
                let op_ok = |want: Op, name: &str| -> Result<(), String> {
                    if l.op != want {
                        return Err(format!("\"{c}\": {name} takes {}", want.sign()));
                    }
                    Ok(())
                };
                if !(l.value.is_finite() && l.value >= 0.) {
                    return Err(format!("\"{c}\": a limit is 0 or more"));
                }
                return match l.name.as_str() {
                    "snr" => {
                        op_ok(Op::Ge, "snr")?;
                        let (v, db) = match l.unit.to_lowercase().as_str() {
                            "" => (l.value, false),
                            "db" => (10f64.powf(l.value / 20.), true),
                            _ => return Err(format!("\"{c}\": snr is a plain ratio (snr >= 100) or in dB (snr >= 40 dB)")),
                        };
                        if !(v > 0.) {
                            return Err(format!("\"{c}\": the snr limit is above 0"));
                        }
                        put(&mut l_snr, (v, db, l.op), "snr limit")
                    }
                    "signal" => {
                        op_ok(Op::Ge, "signal")?;
                        if l.unit != "e" {
                            return Err(format!("\"{c}\": the signal is in electrons: signal >= 5000 e"));
                        }
                        put(&mut l_sig, (l.value, l.op), "signal limit")
                    }
                    "throughput" => {
                        op_ok(Op::Ge, "throughput")?;
                        if l.unit != "%" || l.value > 100. {
                            return Err(format!("\"{c}\": the throughput is in %, 0 to 100: throughput >= 25 %"));
                        }
                        put(&mut l_thr, (l.value / 100., l.op), "throughput limit")
                    }
                    "well fill" => {
                        op_ok(Op::Le, "well fill")?;
                        if l.unit != "%" {
                            return Err(format!("\"{c}\": the well fill is in %: well fill <= 80 %"));
                        }
                        put(&mut l_fill, (l.value / 100., l.op), "well fill limit")
                    }
                    _ => Err(format!("\"{c}\" is not a limit of snr: snr, signal, throughput, well fill")),
                };
            }
            let num = |word: &str| number_and_unit(c.get(word.len()..).unwrap_or("")).ok_or_else(|| format!("\"{c}\": {word} needs a number and its unit"));
            let pos = |v: f64| -> Result<f64, String> {
                if v > 0. {
                    Ok(v)
                } else {
                    Err(format!("\"{c}\": the value is above 0"))
                }
            };
            let percent = |word: &str| -> Result<f64, String> {
                let (v, u) = num(word)?;
                if u != "%" || !(v > 0. && v <= 100.) {
                    return Err(format!("\"{c}\": {word} is a percent above 0 and up to 100: {word} 40 %"));
                }
                Ok(v / 100.)
            };
            if low.starts_with("spectral radiance") || low.starts_with("spectral flux") {
                let kind = if low.starts_with("spectral radiance") { "radiance" } else { "flux" };
                let word = format!("spectral {kind}");
                let (v, u) = num(&word)?;
                if !(v > 0.) {
                    return Err(format!("\"{c}\": the spectral {kind} is above 0 (a source that gives nothing is not worked out)"));
                }
                put(&mut src, source(kind, v, &u).map_err(|e| format!("\"{c}\": {e}"))?, "the source")
            } else if low.starts_with("wavelength") {
                let (v, u) = num("wavelength")?;
                let v = match u.to_lowercase().as_str() {
                    "nm" => v,
                    "um" | "µm" | "μm" => v * 1000.,
                    _ => return Err(format!("\"{c}\": the wavelength is in nm or um")),
                };
                put(&mut wl, pos(v)?, "wavelength")
            } else if low.starts_with("slit width") {
                let (v, u) = num("slit width")?;
                put(&mut sw, pos(metres(v, &u, "the slit width").map_err(|e| format!("\"{c}\": {e}"))?)?, "slit width")
            } else if low.starts_with("slit height") {
                let (v, u) = num("slit height")?;
                put(&mut sh, pos(metres(v, &u, "the slit height").map_err(|e| format!("\"{c}\": {e}"))?)?, "slit height")
            } else if low.starts_with("f number") {
                let (v, u) = num("f number")?;
                if !u.is_empty() || !(v >= 0.5 && v <= 1000.) {
                    return Err(format!("\"{c}\": the f number is a plain number from 0.5 to 1000"));
                }
                put(&mut fnum, v, "f number")
            } else if low.starts_with("etendue") {
                let (v, u) = num("etendue")?;
                let k = match u.to_lowercase().replace(' ', "").replace('^', "").as_str() {
                    "m2sr" => 1.,
                    "mm2sr" => 1e-6,
                    "cm2sr" => 1e-4,
                    _ => return Err(format!("\"{c}\": the etendue is in m2 sr, cm2 sr or mm2 sr")),
                };
                put(&mut eten, pos(v * k)?, "etendue")
            } else if low.starts_with("pixel bandwidth") {
                let (v, u) = num("pixel bandwidth")?;
                let v = match u.to_lowercase().as_str() {
                    "nm" => v,
                    "pm" => v * 1e-3,
                    _ => return Err(format!("\"{c}\": the pixel bandwidth is in nm or pm")),
                };
                put(&mut bw, pos(v)?, "pixel bandwidth")
            } else if low.starts_with("optical efficiency") {
                put(&mut oe, percent("optical efficiency")?, "optical efficiency")
            } else if low.starts_with("quantum efficiency") {
                put(&mut qe, percent("quantum efficiency")?, "quantum efficiency")
            } else if low.starts_with("dark current") {
                let (v, u) = num("dark current")?;
                if u != "e/s" || v < 0. {
                    return Err(format!("\"{c}\": the dark current is electrons per second, 0 or more: dark current 5 e/s (write 0 e/s for none)"));
                }
                put(&mut dark, v, "dark current")
            } else if low.starts_with("read noise") {
                let (v, u) = num("read noise")?;
                if u != "e" || v < 0. {
                    return Err(format!("\"{c}\": the read noise is rms electrons, 0 or more: read noise 8 e (write 0 e for none)"));
                }
                put(&mut read, v, "read noise")
            } else if low.starts_with("full well") {
                let (v, u) = num("full well")?;
                if u != "e" {
                    return Err(format!("\"{c}\": the full well is in electrons: full well 100000 e"));
                }
                put(&mut well, pos(v)?, "full well")
            } else if low.starts_with("integration time") {
                let (v, u) = num("integration time")?;
                let v = match u.to_lowercase().as_str() {
                    "s" => v,
                    "ms" => v * 1e-3,
                    "min" => v * 60.,
                    _ => return Err(format!("\"{c}\": the integration time is in s, ms or min")),
                };
                put(&mut t, pos(v)?, "integration time")
            } else if low.starts_with("pixels") {
                let (v, u) = num("pixels")?;
                if !(u.is_empty() && v.fract() == 0. && (1. ..=100_000.).contains(&v)) {
                    return Err(format!("\"{c}\": pixels is a whole number of 1 or more (1 when the signal is in one pixel)"));
                }
                put(&mut pix, v, "pixels")
            } else {
                Err(format!("\"{c}\" is not an input of snr: spectral radiance or spectral flux, wavelength, slit width, slit height, f number, etendue, pixel bandwidth, optical efficiency, quantum efficiency, dark current, read noise, full well, integration time, pixels, and the limits snr, signal, throughput, well fill"))
            }
        })();
        if let Err(e) = r {
            return bad(&e);
        }
    }
    let Some(src) = src else { return bad("snr needs the source: spectral radiance 1e-3 W/(m2 sr nm), or spectral flux 2 nW/nm") };
    let missing: Vec<&str> = [("wavelength", wl.is_none()), ("pixel bandwidth", bw.is_none()), ("optical efficiency", oe.is_none()), ("quantum efficiency", qe.is_none()), ("dark current", dark.is_none()), ("read noise", read.is_none()), ("integration time", t.is_none()), ("pixels", pix.is_none()), ("full well", well.is_none())]
        .iter()
        .filter(|x| x.1)
        .map(|x| x.0)
        .collect();
    if !missing.is_empty() {
        return bad(&format!("snr needs {}: nothing is filled in. A noise that is not there is written 0 (dark current 0 e/s, read noise 0 e)", missing.join(", ")));
    }
    if l_snr.is_none() && l_sig.is_none() && l_thr.is_none() && l_fill.is_none() {
        return bad("snr needs at least one limit: snr >= 100, signal >= 5000 e, throughput >= 25 % or well fill <= 80 %");
    }
    let (wl, bw, oe, qe, dark, read, t, pix, well) = (wl.unwrap_or(0.), bw.unwrap_or(0.), oe.unwrap_or(0.), qe.unwrap_or(0.), dark.unwrap_or(0.), read.unwrap_or(0.), t.unwrap_or(0.), pix.unwrap_or(1.), well.unwrap_or(0.));
    // The source into photons per second in the pixel's band.
    let e_ph = H * C / (wl * 1e-9);
    let per = if src.photons { 1. } else { 1. / e_ph };
    let g: Option<(f64, String)> = if src.radiance {
        match (eten, sw, sh, fnum) {
            (Some(e), None, None, None) => Some((e, format!("etendue {} m2 sr, as typed", fmt_e(e)))),
            (None, Some(w), Some(h), Some(n)) => {
                let om = std::f64::consts::PI / (1. + 4. * n * n);
                Some((w * h * om, format!("slit width {} um x height {} um x {} sr (f/{}: pi / (1 + 4 N^2)) = {} m2 sr", fmt(w * 1e6), fmt(h * 1e6), fmt(om), fmt(n), fmt_e(w * h * om))))
            }
            (Some(_), _, _, _) => return bad("an etendue and a slit or an f number are both typed: give the etendue, or the slit width, slit height and f number, not both"),
            _ => return bad("a spectral radiance needs its etendue: etendue 1e-9 m2 sr, or slit width, slit height and f number together"),
        }
    } else {
        if eten.is_some() || sw.is_some() || sh.is_some() || fnum.is_some() {
            return bad("a spectral flux needs no slit, f number or etendue (the flux is the power that enters): leave them out");
        }
        None
    };
    // A lens that keeps the sine condition (corrected for coma) takes in pi / (4 N^2) sr, more than the cone of the thin lens. The line
    // does not say which one the f number is of, so a limit that only one of the two holds is not called.
    let more = match (&g, fnum) {
        (Some(_), Some(n)) => 1. + 1. / (4. * n * n),
        _ => 1.,
    };
    let photons_s = match &g {
        Some((gv, _)) => src.v * per * gv * bw,
        None => src.v * per * bw,
    };
    let thr = oe * qe;
    let rate = photons_s * thr;
    let s = rate * t;
    let d = dark * t * pix;
    let r2 = pix * read * read;
    let var = s + d + r2;
    let snr = s / var.sqrt();
    let charge = s / pix + dark * t;
    let fill = charge / well;
    // The same with the light of the larger solid angle.
    let s_hi = s * more;
    let snr_hi = s_hi / (s_hi + d + r2).sqrt();
    let fill_hi = (s_hi / pix + dark * t) / well;
    let two = |a: String, b: String| format!("{a} with a solid angle of pi / (1 + 4 N^2) and {b} with pi / (4 N^2), and the limit is held by only one of them; which one the beam has is not known from its f number. Type the etendue instead");
    let (leader, lead_v) = if s >= d && s >= r2 { ("photon shot noise", s) } else if d >= r2 { ("dark shot noise", d) } else { ("read noise", r2) };
    let share = |v: f64| format!("{} %", d3(v / var * 100.));
    let db = |r: f64| format!("{} dB", d3(20. * r.log10()));
    let mut items = vec![
        Item::tagged("INFO", "photons", V::Pass, format!("{} per second in one pixel's band of {} nm ({}; photon energy {} J at {} nm){}", fmt_e(photons_s), fmt(bw), if src.radiance { "spectral radiance x etendue" } else { "spectral flux" }, fmt_e(e_ph), fmt(wl), match &g { Some((_, how)) => format!("; {how}"), None => String::new() })),
        Item::tagged("INFO", "throughput", V::Pass, format!("optical {} % x quantum {} % = {} % of the photons become electrons: {} e per second", fmt(oe * 100.), fmt(qe * 100.), d3(thr * 100.), fmt_e(rate))),
        Item::tagged("INFO", "signal", V::Pass, format!("{} e in {} s (in {} pixel(s))", fmt_e(s), fmt(t), fmt(pix))),
        Item::tagged("INFO", "noise", V::Pass, format!("variance {} e2: photon shot {} ({}), dark shot {} ({}), read {} ({}); total {} e rms; leads: {} ({})", fmt_e(var), fmt_e(s), share(s), fmt_e(d), share(d), fmt_e(r2), share(r2), fmt_e(var.sqrt()), leader, share(lead_v))),
        Item::tagged("INFO", "well", V::Pass, format!("{} e in one pixel of the full well {} e: {} % full{}", fmt_e(charge), fmt_e(well), d3(fill * 100.), if fill >= 1. { " (the pixel is full)" } else { "" })),
    ];
    if let Some((v, dbl, _)) = l_snr {
        let what = if dbl { format!("snr >= {} dB", fmt(20. * v.log10())) } else { format!("snr >= {}", fmt(v)) };
        let rate_s = rate;
        // The time that reaches the limit: a t^2 - b t - c = 0.
        let a = rate_s * rate_s;
        let b = v * v * (rate_s + dark * pix);
        let cc = v * v * r2;
        let tn = (b + (b * b + 4. * a * cc).sqrt()) / (2. * a);
        let tn_text = format!("the integration time for an snr of {} is {} s (this signal, dark current and read noise; {} s typed)", fmt(v), fmt_e(tn), fmt(t));
        if fill >= 1. {
            items.push(Item::nc(&what, format!("the pixel is full ({} e of {} e): its signal is clipped and the snr of {} would be false. Shorten the time or spread the light over more pixels", fmt_e(charge), fmt_e(well), db(snr))));
        } else if fill_hi >= 1. || Op::Ge.holds(snr, v) != Op::Ge.holds(snr_hi, v) {
            items.push(Item::nc(&what, if fill_hi >= 1. { two(format!("the pixel is {} % full", d3(fill * 100.)), format!("{} % (it clips)", d3(fill_hi * 100.))) } else { two(format!("snr {}", fmt_e(snr)), fmt_e(snr_hi)) }));
        } else if Op::Ge.holds(snr, v) {
            items.push(Item::new(&what, V::Pass, format!("snr {} ({}), margin {}; {}; {} leads", fmt_e(snr), db(snr), fmt_e(snr - v), tn_text, leader)));
        } else {
            items.push(Item::new(&what, V::Fail, format!("snr {} ({}), margin {}; {}; {} leads", fmt_e(snr), db(snr), fmt_e(snr - v), tn_text, leader)));
        }
    }
    if let Some((v, op)) = l_sig {
        let what = format!("signal >= {} e", fmt(v));
        if fill >= 1. {
            items.push(Item::nc(&what, format!("the pixel is full ({} e of {} e): the signal is clipped", fmt_e(charge), fmt_e(well))));
        } else if fill_hi >= 1. || op.holds(s, v) != op.holds(s_hi, v) {
            items.push(Item::nc(&what, two(format!("signal {} e", fmt_e(s)), format!("{} e{}", fmt_e(s_hi), if fill_hi >= 1. { " (the pixel clips)" } else { "" }))));
        } else if op.holds(s, v) {
            items.push(Item::new(&what, V::Pass, format!("signal {} e (margin {} e)", fmt_e(s), fmt_e(s - v))));
        } else {
            items.push(Item::new(&what, V::Fail, format!("signal {} e (margin {} e)", fmt_e(s), fmt_e(s - v))));
        }
    }
    if let Some((v, op)) = l_thr {
        let what = format!("throughput >= {} %", fmt(v * 100.));
        let verdict = if op.holds(thr, v) { V::Pass } else { V::Fail };
        items.push(Item::new(&what, verdict, format!("throughput {} % (optical x quantum; margin {} %)", d3(thr * 100.), d3((thr - v) * 100.))));
    }
    if let Some((v, op)) = l_fill {
        let what = format!("well fill <= {} %", fmt(v * 100.));
        let ok = |x: f64| x < 1. && op.holds(x, v);
        let verdict = if ok(fill) { V::Pass } else { V::Fail };
        items.push(if ok(fill) != ok(fill_hi) { Item::nc(&what, two(format!("{} % of the full well", d3(fill * 100.)), format!("{} %", d3(fill_hi * 100.)))) } else { Item::new(&what, verdict, format!("{} % of the full well (margin {} %){}", d3(fill * 100.), d3((v - fill) * 100.), if fill >= 1. { "; the pixel is full" } else { "" })) });
    }
    let mut notes = vec![
        "photon and dark shot noise are Poisson (variance = mean); the read noise is added in each pixel that the signal is taken from; fixed pattern and gain differences, the converter, background and stray light are not in it".to_string(),
        "one wavelength stands for the pixel's band; the source is taken as flat over it".to_string(),
    ];
    if more > 1. {
        notes.push(format!("the solid angle is that of the straight cone, pi / (1 + 4 N^2). A lens that keeps the sine condition takes in pi / (4 N^2), {} % more light here. A limit that only one of the two holds is Not checked", d3((more - 1.) * 100.)));
    }
    finish("wave snr: signal to noise and throughput of one spectral channel", &notes, &items, cli.json)
}

/// A number with enough digits for a count and not an exponent for ordinary sizes: 107200.5 stays, 3.4e-12 is written with its exponent.
fn fmt_e(v: f64) -> String {
    if v == 0. {
        "0".into()
    } else if v.abs() >= 1e9 || v.abs() < 1e-3 {
        format!("{v:.4e}")
    } else if v.abs() >= 100. {
        let t = format!("{v:.1}");
        t.strip_suffix(".0").map(String::from).unwrap_or(t)
    } else {
        fmt(v)
    }
}
