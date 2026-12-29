//! `wave dispersion chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 10 km, bit rate 10 Gb/s,
//! allowed fraction 0.25` (row 92): the dispersion limit of a fibre link.
//!
//! Chromatic: |D| x L x width, the width being the root sum square of the source width and the signal bandwidth (the width that the
//! bit rate itself gives the light). For a Gaussian pulse without chirp the two add this way: s^2 = s0^2 + (D L s_source)^2 +
//! (D L s_signal)^2 (Agrawal, Fiber-Optic Communication Systems, ch 2; not opened here). A narrow laser is limited by the second one,
//! so a line without the signal bandwidth can FAIL and never pass.
//! The least rms width of the signal: a Gaussian pulse without chirp of rms length s0 has the rms bandwidth 1 / (4 pi s0) in Hz. With
//! s0 at a quarter of the bit period, the longest that fits the rule 4 B s <= 1 of the same book, that is B / pi, or wavelength^2 B /
//! (pi c) in length: 0.0255 nm for 10 Gb/s at 1550 nm. The often quoted wavelength^2 B / c (0.080 nm) is a full width, pi times that.
//! A typed width under half of the least (a code of four levels sends half the pulses) is not believed. One between the two holds only for such a
//! code, which the line does not say: where the least itself would not hold, it is Not checked unless the width is typed as rms.
//! Modal: 0.44 L / BLP, from the bandwidth-length product (BLP) and the rule of thumb for a
//! Gaussian response that a 3 dB bandwidth B goes with a pulse of 0.44 / B (any fibre-optics text, for example Keiser or Agrawal;
//! not opened here). PMD: coefficient x sqrt(L). The terms add by root sum square. The link holds when the total is at most
//! the allowed fraction of the bit period; that fraction is typed and is never assumed.
//! The longest length for a bit rate solves a L^2 + c L = T^2 (a = chromatic and modal slope squared, c = PMD squared, T the allowed
//! time), in the stable form L = 2 T^2 / (c + sqrt(c^2 + 4 a T^2)). The highest bit rate for a length is the allowed fraction over the total.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave dispersion: the dispersion limit of a fibre link (chromatic, modal and PMD, added by root sum square)

usage:
  wave dispersion chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 0.026 nm, modal none, length 10 km, bit rate 10 Gb/s, allowed fraction 0.25 [--json]
  wave dispersion chromatic none, bandwidth length product 500 MHz km, length 2 km, bit rate 1 Gb/s, allowed fraction 0.7, pmd 0.1 ps/sqrt(km)

Every term is typed, or said to be absent: 'chromatic none' and 'modal none'. A term that is left out is an error, not 0.
chromatic   |D| x length x width   (D in ps/(nm km); the width is the root sum square of the source width and the signal bandwidth,
            both in nm or pm and in the same measure as the other terms. An allowed fraction of 0.25 is a rule for rms widths)
signal bandwidth   the rms width that the bit rate itself gives the light. The least is wavelength^2 x bit rate / (pi c): 0.026 nm for 10 Gb/s
            at 1550 nm. The 0.08 nm that wavelength^2 x bit rate / c gives is a full width: write 0.08 nm rms if yours is really that wide.
            Without it a chromatic link is Not checked, or FAIL when the source width alone is too much, and so it is with one that is
            narrower than light at that bit rate can be. It is for the bit rate on the line, or for its own: signal bandwidth 0.026 nm at
            10 Gb/s. It is taken to grow in step with the bit rate. A width between half of the least and the least is one of a code of four
            levels: write 0.0128 nm rms if yours is, or a link that only holds with it is Not checked.
wavelength  only for that least width: 1550 nm unless you type another (wavelength 850 nm).
modal       0.44 x length / (bandwidth length product)   (the product in MHz km or GHz km; 0.44 is the Gaussian rule of thumb)
pmd         PMD coefficient x sqrt(length)               (ps/sqrt(km); only when you give it)
total       the root sum square of the terms, in ps.
The allowed fraction of the bit period (above 0, at most 1) is always typed. With length and bit rate: PASS or FAIL with its margin,
and the longest length and the highest bit rate that the fraction allows. With a bit rate only: the longest length. With a length
only: the highest bit rate. Without the fraction: Not checked. The length and the bit rate are for one fibre, one source and no
amplifier or dispersion compensation. Dispersion slope, temperature and the shape of the pulse are not in it.

exit codes: 0 held, 2 a line that cannot be read, 3 the fraction is exceeded, 5 not checked
";

fn canon(u: &str) -> String {
    let mut s = u.trim().to_lowercase().replace([' ', '·', '*', '.', '-'], "/").replace(['(', ')'], "");
    while s.contains("//") {
        s = s.replace("//", "/");
    }
    s
}

fn rate_bps(u: &str) -> Option<f64> {
    match canon(u).as_str() {
        "gb/s" | "gbit/s" | "gbps" => Some(1e9),
        "mb/s" | "mbit/s" | "mbps" => Some(1e6),
        "kb/s" | "kbit/s" | "kbps" => Some(1e3),
        "b/s" | "bit/s" | "bps" => Some(1.),
        _ => None,
    }
}

const NAMES: [&str; 9] = ["chromatic dispersion", "source width", "signal bandwidth", "wavelength", "bandwidth length product", "pmd", "bit rate", "length", "allowed fraction"];

/// The least rms width in nm that 1 bit/s gives light of this wavelength in nm: wavelength^2 / (pi c).
fn least_width(wavelength: f64) -> f64 {
    wavelength * wavelength * 1e-9 / (std::f64::consts::PI * 299_792_458.)
}

fn show_ps(t: f64) -> String {
    if t >= 1000. {
        format!("{} ns", d3(t / 1000.))
    } else {
        format!("{} ps", d3(t))
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("dispersion", args, 0) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.len() != 1 {
        return bad("dispersion needs one line of inputs; see: wave dispersion --help");
    }
    let (mut d, mut width, mut blp, mut pmd, mut rate, mut len, mut frac) = (None, None, None, None, None, None, None);
    let (mut signal, mut wavelength) = (None, None);
    // The bit rate that the signal bandwidth names itself, and whether the line says that it is an rms width.
    let (mut signal_rate, mut said_rms) = (None, false);
    let (mut no_chrom, mut no_modal) = (false, false);
    for c in cells(&cli.lines[0]) {
        let low = c.to_lowercase();
        if low == "chromatic none" {
            no_chrom = true;
            continue;
        }
        if low == "modal none" {
            no_modal = true;
            continue;
        }
        let Some(name) = NAMES.iter().find(|n| low.starts_with(*n)) else { return bad(&format!("\"{c}\" is not an input of dispersion; it takes: {}, chromatic none, modal none", NAMES.join(", "))) };
        let Some((v, u)) = number_and_unit(c.get(name.len()..).unwrap_or("")) else { return bad(&format!("\"{c}\" should read: {name} and a number with its unit")) };
        let mut ul = u.to_lowercase();
        if *name == "signal bandwidth" {
            if let Some((w, r)) = ul.clone().split_once(" at ") {
                let Some(b) = number_and_unit(r).and_then(|(v, u)| Some(v * rate_bps(&u)?)).filter(|b| *b > 0. && b.is_finite()) else { return bad(&format!("\"{c}\" should read: signal bandwidth 0.026 nm at 10 Gb/s")) };
                signal_rate = Some(b);
                ul = w.trim().to_string();
            }
            if let Some(w) = ul.clone().strip_suffix(" rms") {
                said_rms = true;
                ul = w.trim().to_string();
            }
        }
        let mut put = |slot: &mut Option<f64>, val: f64| -> Result<(), String> {
            if slot.replace(val).is_some() {
                return Err(format!("{name} is given twice"));
            }
            Ok(())
        };
        let r: Result<(), String> = match *name {
            "chromatic dispersion" if canon(&ul) == "ps/nm/km" => put(&mut d, v.abs()),
            "chromatic dispersion" => Err(format!("\"{c}\": the dispersion is in ps/(nm km)")),
            "source width" if ul == "nm" || ul == "pm" => {
                if v < 0. {
                    Err(format!("\"{c}\": a width is 0 or more"))
                } else {
                    put(&mut width, if ul == "pm" { v / 1000. } else { v })
                }
            }
            "source width" => Err(format!("\"{c}\": the source width is in nm or pm")),
            "signal bandwidth" if (ul == "nm" || ul == "pm") && v > 0. => put(&mut signal, if ul == "pm" { v / 1000. } else { v }),
            "signal bandwidth" => Err(format!("\"{c}\": the signal bandwidth is above 0, in nm or pm")),
            "wavelength" => match ul.as_str() {
                "nm" if (400. ..=2500.).contains(&v) => put(&mut wavelength, v),
                "um" | "µm" | "μm" if (0.4..=2.5).contains(&v) => put(&mut wavelength, v * 1000.),
                _ => Err(format!("\"{c}\": the wavelength of a fibre link is from 400 to 2500 nm")),
            },
            "bandwidth length product" if !ul.contains('/') && matches!(canon(&ul).as_str(), "mhz/km" | "ghz/km") => {
                if !(v > 0.) {
                    Err(format!("\"{c}\": the bandwidth length product is above 0"))
                } else {
                    put(&mut blp, v * if canon(&ul) == "ghz/km" { 1e9 } else { 1e6 })
                }
            }
            "bandwidth length product" => Err(format!("\"{c}\": the product is written in MHz km or GHz km (not MHz/km, which is a bandwidth for each km)")),
            "pmd" if matches!(ul.replace(' ', "").as_str(), "ps/sqrt(km)" | "ps/√km" | "ps/√(km)" | "ps/km^0.5" | "ps/km^(1/2)") => {
                if v < 0. {
                    Err(format!("\"{c}\": a PMD coefficient is 0 or more"))
                } else {
                    put(&mut pmd, v)
                }
            }
            "pmd" => Err(format!("\"{c}\": the PMD coefficient is in ps/sqrt(km)")),
            "bit rate" => match rate_bps(&ul) {
                Some(f) if v > 0. => put(&mut rate, v * f),
                _ => Err(format!("\"{c}\": the bit rate is above 0 in Gb/s, Mb/s or kb/s")),
            },
            "length" => match ul.as_str() {
                "km" if v > 0. => put(&mut len, v),
                "m" if v > 0. => put(&mut len, v / 1000.),
                _ => Err(format!("\"{c}\": the length is above 0, in km or m")),
            },
            _ => match ul.as_str() {
                "" if v > 0. && v <= 1. => put(&mut frac, v),
                "%" if v > 0. && v <= 100. => put(&mut frac, v / 100.),
                _ => Err(format!("\"{c}\": the allowed fraction of the bit period is above 0 and at most 1 (or in %)")),
            },
        };
        if let Err(e) = r {
            return bad(&e);
        }
    }
    if d.is_some() != width.is_some() {
        return bad("the chromatic term needs both chromatic dispersion and source width: a blank is not 0");
    }
    if d.is_none() && !no_chrom {
        return bad("dispersion needs the chromatic term, or the words: chromatic none (a blank is not 0)");
    }
    if d.is_some() && no_chrom {
        return bad("chromatic is typed and also said to be none");
    }
    if signal.is_some() && d.is_none() {
        return bad("a signal bandwidth goes with the chromatic term: type the chromatic dispersion and the source width too");
    }
    if signal.is_some() && rate.or(signal_rate).is_none() {
        return bad("a signal bandwidth is that of one bit rate: type the bit rate too, or name it there (signal bandwidth 0.026 nm at 10 Gb/s)");
    }
    if wavelength.is_some() && d.is_none() {
        return bad("a wavelength goes with the chromatic term: type the chromatic dispersion and the source width too");
    }
    if blp.is_none() && !no_modal {
        return bad("dispersion needs the modal term (bandwidth length product 500 MHz km), or the words: modal none (a blank is not 0)");
    }
    if blp.is_some() && no_modal {
        return bad("the modal term is typed and also said to be none");
    }
    if d.is_none() && blp.is_none() && pmd.is_none() {
        return bad("no dispersion term was typed: chromatic, modal or pmd");
    }
    if rate.is_none() && len.is_none() {
        return bad("dispersion needs a length, a bit rate or both");
    }
    // Time slope in ps per km (chromatic, modal) and the PMD coefficient in ps per sqrt(km).
    let (disp, source) = (d.unwrap_or(0.), width.unwrap_or(0.));
    // The signal in nm for each bit/s, and in nm at the bit rate of the line.
    let per_bit = signal.zip(signal_rate.or(rate)).map(|(s, b)| s / b);
    let signal_here = match (signal, signal_rate, rate) {
        (Some(s), None, Some(_)) => Some(s),
        (Some(s), Some(at), Some(b)) => Some(s * (b / at)),
        _ => None,
    };
    let both = source.hypot(signal_here.unwrap_or(0.));
    let chrom = disp * both;
    let colour = wavelength.unwrap_or(1550.);
    let least = least_width(colour);
    // The width that the bit rate gives the light is not known, or is no width that light can have: the chromatic term is then
    // only the least it can be.
    let narrow = per_bit.is_some_and(|s| s < least / 2. * (1. - 1e-9));
    let open = disp > 0. && (signal.is_none() || narrow);
    let why = if narrow {
        let b = signal_rate.or(rate).unwrap_or(1e10);
        format!("the signal bandwidth of {} nm is narrower than light at {} can be: at {} nm the least is about {} nm rms, or half of that with a code of four levels. Check it{}", fmt(signal.unwrap_or(0.)), show_rate(b), fmt(colour), fmt(least * b), if wavelength.is_none() { ", or type the wavelength of the link if it is another one (wavelength 850 nm)" } else { "" })
    } else {
        format!("the signal bandwidth was not typed. The bit rate itself widens the light, and with a narrow source that sets the limit. Type its rms width with the bit rate it is for: signal bandwidth {} nm at 10 Gb/s is about the least at {} nm", d3(least * 1e10), fmt(colour))
    };
    let alone = if narrow { "from the widths as typed" } else { "from the source width alone" };
    let modal = blp.map_or(0., |b| 0.44 / b * 1e12);
    let a = chrom * chrom + modal * modal;
    let c2 = pmd.unwrap_or(0.) * pmd.unwrap_or(0.);
    let total = |l: f64| (a * l * l + c2 * l).sqrt();
    let mut items = vec![];
    let mut notes = vec![
        "one fibre, one source: no dispersion compensation, no amplifier noise, no dispersion slope or temperature; the pulse is taken as Gaussian".to_string(),
        "the widths, the dispersion and the PMD are taken in the measure that was typed (rms or full width); the program does not convert between them. An allowed fraction of 0.25 is a rule for rms widths".to_string(),
        "the length of the pulse before the fibre is not in the total, only what the fibre adds".to_string(),
    ];
    if pmd.is_none() {
        notes.push("no PMD coefficient was typed, so PMD is not in the total; it matters on long links at high bit rates".to_string());
    }
    // Only a code of four levels is that narrow, and nobody said that it is one. A little under the least is rounding.
    let halved = disp > 0. && !open && !said_rms && per_bit.is_some_and(|s| s < least * 0.95);
    if halved {
        notes.push(format!("the signal bandwidth is under the least of a code of two levels, about {} nm rms at 10 Gb/s and {} nm: a length or bit rate worked out from it holds only for a code of four levels", d3(least * 1e10), fmt(colour)));
    }
    if let Some(l) = len {
        let terms = [("chromatic", chrom * l, d.is_some()), ("modal", modal * l, blp.is_some()), ("pmd", pmd.unwrap_or(0.) * l.sqrt(), pmd.is_some())];
        for (n, t, on) in terms {
            if on {
                let how = match n {
                    "chromatic" => format!("|D| x L x width = {} x {} km x {} nm{}", fmt(disp), fmt(l), fmt(both), signal_here.map_or(String::new(), |s| format!(", the root sum square of the source {} nm and the signal {} nm", fmt(source), fmt(s)))),
                    "modal" => format!("0.44 x {} km / {} MHz km", fmt(l), fmt(blp.unwrap_or(0.) / 1e6)),
                    _ => format!("{} ps/sqrt(km) x sqrt({} km)", fmt(pmd.unwrap_or(0.)), fmt(l)),
                };
                items.push(Item::tagged("INFO", &format!("{n} term"), V::Pass, format!("{} ({how})", show_ps(t))));
            }
        }
        let tot = total(l);
        if !tot.is_finite() {
            return bad("the numbers are too large to work out");
        }
        items.push(Item::tagged("INFO", "total", V::Pass, format!("{} (root sum square) for {} km{}", show_ps(tot), fmt(l), if disp > 0. && signal_here.is_none() { ", without the width of the signal itself" } else { "" })));
        match (frac, rate) {
            (Some(f), Some(b)) => {
                let allowed = f * 1e12 / b;
                let what = format!("dispersion <= {} of the bit period at {}", fmt(f), show_rate(b));
                let ok = Op::Le.holds(tot, allowed);
                let text = format!("{} against {} allowed (margin {})", show_ps(tot), show_ps(allowed), show_ps(allowed - tot).replace("-0.000", "0.000"));
                // The width that wavelength^2 x bit rate / c gives is a full one. Taken for an rms it fails links that hold.
                let full = !said_rms && per_bit.is_some_and(|s| (s / (least * std::f64::consts::PI) - 1.).abs() < 0.02);
                let as_rms = (disp * source.hypot(least * b) * l).hypot(modal * l).hypot(c2.sqrt() * l.sqrt());
                items.push(if ok && open {
                    Item::nc(&what, format!("{text} {alone}: {why}"))
                } else if ok && halved && !Op::Le.holds(as_rms, allowed) {
                    Item::nc(&what, format!("{text}, but the signal bandwidth is under the least of a code of two levels, about {} nm rms, and with that the total is {}, which does not hold. Write {} nm rms if the code has four levels", d3(least * b), show_ps(as_rms), fmt(signal.unwrap_or(0.))))
                } else if !ok && full && Op::Le.holds(as_rms, allowed) {
                    Item::nc(&what, format!("{text}, but the signal bandwidth is what wavelength^2 x bit rate / c gives, which is a full width. Its rms is about {} nm, and with that the total is {}, which holds. Type the rms width, or write {} nm rms if it is one", d3(least * b), show_ps(as_rms), fmt(signal.unwrap_or(0.))))
                } else {
                    Item::new(&what, if ok { V::Pass } else { V::Fail }, text)
                });
            }
            (None, _) => items.push(Item::nc("dispersion against the bit period", "no allowed fraction was typed: it is never assumed (allowed fraction 0.25)".into())),
            (Some(_), None) => {}
        }
        if let Some(f) = frac {
            // The signal bandwidth grows with the bit rate B: r + g B^2 = (T / B)^2, solved for B^2 in the stable form.
            let t = f * 1e12;
            let grows = disp * per_bit.unwrap_or(0.) * l;
            let fixed = (disp * source * l).powi(2) + (modal * l).powi(2) + c2 * l;
            let top = t * (2. / (fixed + fixed.hypot(2. * grows * t))).sqrt();
            // Nothing widens the pulse: no bit rate is the highest.
            if top.is_finite() {
                let text = format!("{} for {} km and {} of the bit period", show_rate(top), fmt(l), fmt(f));
                items.push(if open { Item::nc("highest bit rate", format!("under {text}, {alone}: {why}")) } else { Item::tagged("INFO", "highest bit rate", V::Pass, text) });
            }
        }
    }
    if let Some(b) = rate {
        match frac {
            Some(f) => {
                let t = f * 1e12 / b;
                let den = c2 + (c2 * c2 + 4. * a * t * t).sqrt();
                let lmax = 2. * t * t / den;
                if !lmax.is_finite() {
                    return bad("the numbers are too large to work out");
                }
                let text = format!("{} km at {} and {} of the bit period (the total is then {})", d2(lmax), show_rate(b), fmt(f), show_ps(total(lmax)));
                items.push(if open { Item::nc("longest length", format!("under {text}, {alone}: {why}")) } else { Item::tagged("INFO", "longest length", V::Pass, text) });
            }
            None if len.is_none() => items.push(Item::nc("longest length", "no allowed fraction was typed: it is never assumed (allowed fraction 0.25)".into())),
            None => {}
        }
    }
    if rate.is_none() {
        notes.push("no bit rate was typed: the highest bit rate for the length is given".to_string());
    }
    finish("wave dispersion: dispersion limit of a fibre link", &notes, &items, cli.json)
}

fn show_rate(b: f64) -> String {
    if b >= 1e9 {
        format!("{} Gb/s", d3(b / 1e9))
    } else if b >= 1e6 {
        format!("{} Mb/s", d3(b / 1e6))
    } else {
        format!("{} kb/s", d3(b / 1e3))
    }
}
