//! `wave photometry LAMP.ies, beam angle >= 20 deg, field angle <= 60 deg, peak >= 1000 cd, peak angle <= 5 deg, flux >= 800 lm,
//! flux difference <= 5 %` (row 69): a photometric file (IES LM-63 or EULUMDAT) read whole, and its candela table checked against typed limits.
//!
//! IES LM-63 (.ies): an optional first line IESNA91, IESNA:LM-63-1995, IESNA:LM-63-2002 or IES:LM-63-2019 (a file without one is read as the 1986
//! form and the answer says so), keyword lines, TILT=NONE or TILT=INCLUDE (its block is counted and skipped; a TILT=file is not read and it does not
//! change the table), then the numbers, separated by spaces, commas or line ends: lamps, lumens per lamp (-1: absolute photometry), candela multiplier,
//! number of vertical angles, number of horizontal angles, photometric type (1 C, 2 B, 3 A), units, width, length, height; ballast factor, ballast-lamp
//! photometric factor, input watts; the vertical angles; the horizontal angles; and for each horizontal angle one row of candela, one for each vertical angle.
//! EULUMDAT (.ldt): one value on each of the first 26 lines (symmetry Isym on line 3, planes Mc, angles Ng, downward flux fraction on line 22, light output
//! ratio of the luminaire on line 23, the conversion factor on line 24, the number of lamp sets on line 26), 6 lines for each lamp set (the third is the
//! flux of the set; with more than one set, cd and lm are Not checked), 10 direct ratios, all Mc C angles, the G angles and the intensities in cd per klm of the planes that the symmetry does not give
//! (1, Mc, Mc/2+1 or Mc/4+1 of them; cd = value x lamp flux / 1000). Text is read as UTF-8
//! or, when that fails, as Latin-1.
//! A FILE THAT IS CUT, or has fewer numbers than its own counts say, is refused (exit 2), and so is one with more. A file whose last line has no line end
//! may be cut inside its last number: the answer is Not checked.
//! METHOD, for type C (and every EULUMDAT table): the candela between two vertical angles and between two planes is a straight line. TOTAL FLUX is the
//! integral of I sin(g) dg dc: exact over each straight piece in g, the trapezoid between planes (exact for a straight line), times 2 pi for one plane, and
//! the symmetry that the planes show (0 .. 90 four times, 0 .. 180 and 90 .. 270 twice, 0 .. 360 once). Outside the first and the last vertical angle the
//! intensity is 0, as the files say. BEAM ANGLE (50 %) and FIELD ANGLE (10 %): the full angle between the two directions on either side of the peak, along a
//! plane through the peak, where the candela falls to that share of the PEAK candela of the whole file (found by a straight line between samples). They are given
//! for the two planes at 90 deg to each other that go through the peak (for a table that turns about its axis, one number). A plane in which the candela
//! never falls to the level inside the measured angles has "at least" an angle: it can only pass a >= limit; a plane that never reaches the level is Not checked.
//! Type A and B tables are read, their peak is found, and beam angle and flux are Not checked (their angles are not those of this method).

use super::cmd::*;
use super::{fmt, Outcome};

pub const HELP: &str = "\
wave photometry: a photometric file (IES LM-63 or EULUMDAT) read whole and checked against limits that you type

usage:
  wave photometry LAMP.ies, beam angle >= 20 deg, field angle <= 60 deg, peak >= 1000 cd, peak angle <= 5 deg, flux >= 800 lm,
      flux difference <= 5 % [--json]
  wave photometry LAMP.ldt LIMITS.txt         one limit on each line, # starts a comment

The file is read by its end: .ies (IESNA91, IES LM-63 1995, 2002 and later headings, or the 1986 form without a heading line) or .ldt (EULUMDAT). A file that
is cut, or holds fewer numbers than its own counts say (or more), is refused with the counts; a last line with no line end is Not checked (it may be cut).
beam angle   the full angle where the candela is at 50 % of the peak of the file, along the two planes through the peak that stand at 90 deg to each other
field angle  the same at 10 % of the peak
peak         the highest candela (cd or kcd), and peak angle the vertical angle where it is (type C, EULUMDAT): a peak that stands in more than one place
             (a flat top) gives Not checked for the angle
flux         the total luminous flux worked out from the candela table (lm or klm); flux difference is |table - stated| / stated, where stated is the lamps
             times the lumens per lamp (IES; -1 means absolute photometry and nothing is stated), or the flux of the lamps times the light output ratio of the
             luminaire (EULUMDAT). Ballast factors are not applied: with one other than 1, peak and flux are Not checked.
A beam or field angle that is only \"at least\" can pass a >= limit and nothing else. For type A and B tables, beam angle and flux are Not checked.
The candela between two angles is a straight line, and 0 outside the first and the last vertical angle. Everything is printed with its method.
A table that stops with light at another angle than 90 or 180 deg cannot pass a <= limit on peak, flux or flux difference, nor fail
a >= limit on peak or flux: Not checked.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 one not checked
";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Sym {
    Rot,
    Quad,
    Half0,
    Half90,
    Full,
    Unknown,
}

struct Photo {
    format: String,
    ltype: i32,
    gam: Vec<f64>,
    phi: Vec<f64>,
    sym: Sym,
    sym_note: String,
    /// cd, one row for each plane, one value for each vertical angle.
    cd: Vec<Vec<f64>>,
    /// The table could not be turned into cd: its numbers are still per klm.
    per_klm: bool,
    stated: Option<(f64, String)>,
    /// Why absolute values (cd, lm) cannot be trusted, when they cannot.
    block_abs: Option<String>,
    facts: Vec<String>,
    dropped: bool,
}

fn tokens(name: &str, lines: &[(usize, &str)]) -> Result<Vec<(usize, f64)>, String> {
    let mut v = vec![];
    for (n, l) in lines {
        for w in l.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()) {
            let x: f64 = w.parse().map_err(|_| format!("{name}: line {n}: \"{w}\" is not a number"))?;
            if !x.is_finite() {
                return Err(format!("{name}: line {n}: \"{w}\" is not a finite number"));
            }
            v.push((*n, x));
        }
    }
    Ok(v)
}

fn whole(name: &str, n: usize, what: &str, x: f64, lo: f64, hi: f64) -> Result<usize, String> {
    if x.fract() != 0. || x < lo || x > hi {
        return Err(format!("{name}: line {n}: {what} is a whole number from {} to {} and the file says {}", fmt(lo), fmt(hi), fmt(x)));
    }
    Ok(x as usize)
}

fn rising(name: &str, what: &str, v: &[(usize, f64)], lo: f64, hi: f64) -> Result<Vec<f64>, String> {
    let mut out: Vec<f64> = vec![];
    for (n, x) in v {
        if *x < lo || *x > hi {
            return Err(format!("{name}: line {n}: a {what} angle of {} deg is outside {} .. {} deg", fmt(*x), fmt(lo), fmt(hi)));
        }
        if out.last().is_some_and(|p| *x <= *p) {
            return Err(format!("{name}: line {n}: the {what} angles must rise, and {} deg does not follow {} deg", fmt(*x), fmt(*out.last().unwrap_or(&0.))));
        }
        out.push(*x);
    }
    Ok(out)
}

/// Planes that go round the whole circle: they begin at 0 and the gap that closes the circle is not larger than the largest step.
fn full_ok(phi: &[f64]) -> bool {
    if phi.len() < 3 || phi[0] != 0. {
        return false;
    }
    let last = phi[phi.len() - 1];
    let step = phi.windows(2).map(|w| w[1] - w[0]).fold(0., f64::max);
    last == 360. || (last < 360. && 360. - last <= step * 1.000001)
}

fn sym_of(phi: &[f64]) -> (Sym, String) {
    let (a, b) = (phi[0], phi[phi.len() - 1]);
    if phi.len() == 1 {
        return if a == 0. { (Sym::Rot, "one plane: the table turns about its axis".into()) } else { (Sym::Unknown, format!("one plane, at {} deg, and not at 0: no symmetry is known for it", fmt(a))) };
    }
    if a == 0. && b == 90. {
        (Sym::Quad, "planes 0 .. 90 deg: the quarter is mirrored".into())
    } else if a == 0. && b == 180. {
        (Sym::Half0, "planes 0 .. 180 deg: mirrored about the 0 .. 180 plane".into())
    } else if a == 90. && b == 270. {
        (Sym::Half90, "planes 90 .. 270 deg: mirrored about the 90 .. 270 plane".into())
    } else if full_ok(phi) {
        (Sym::Full, "planes round the whole circle".into())
    } else {
        (Sym::Unknown, format!("planes {} .. {} deg are not a symmetry that this reader knows", fmt(a), fmt(b)))
    }
}

fn read_ies(name: &str, text: &str) -> Result<Photo, String> {
    let dropped = !text.ends_with('\n');
    let all: Vec<(usize, &str)> = text.trim_start_matches('\u{feff}').lines().enumerate().map(|(i, l)| (i + 1, l)).collect();
    let Some(ti) = all.iter().position(|(_, l)| l.trim().to_uppercase().starts_with("TILT=")) else { return Err(format!("{name}: no TILT= line, so this is not an IES LM-63 file (or it is cut inside its heading)")) };
    let first = all.first().map_or("", |x| x.1).trim().to_uppercase();
    let version = if first.starts_with("IESNA") || first.starts_with("IES:") {
        match first.as_str() {
            "IESNA91" | "IESNA:LM-63-1991" => "IESNA91 (1991)".to_string(),
            "IESNA:LM-63-1995" => "IESNA:LM-63-1995".to_string(),
            "IESNA:LM-63-2002" => "IESNA:LM-63-2002".to_string(),
            "IES:LM-63-2019" => "IES:LM-63-2019".to_string(),
            _ => return Err(format!("{name}: line 1: \"{}\" is a heading that this reader does not know (IESNA91, IESNA:LM-63-1995, IESNA:LM-63-2002, IES:LM-63-2019)", all[0].1.trim())),
        }
    } else {
        "no heading line, the 1986 form".to_string()
    };
    let tilt = all[ti].1.trim()[5..].trim().to_uppercase();
    let mut facts = vec![format!("format IES LM-63, {version}")];
    let mut toks = tokens(name, &all[ti + 1..])?;
    if tilt == "INCLUDE" {
        // lamp-to-luminaire geometry, the number of pairs n, n angles, n factors.
        if toks.len() < 2 {
            return Err(format!("{name}: the TILT=INCLUDE block is cut"));
        }
        let n = whole(name, toks[1].0, "the number of tilt angles", toks[1].1, 1., 1000.)?;
        if toks.len() < 2 + 2 * n {
            return Err(format!("{name}: the TILT=INCLUDE block says {n} angles and has fewer numbers than 2 + 2 x {n}: the file is cut"));
        }
        toks.drain(..2 + 2 * n);
        facts.push(format!("a tilt block of {n} angles was skipped"));
    } else if tilt != "NONE" {
        facts.push(format!("TILT={} is a file that is not read; it does not change the candela table", all[ti].1.trim()[5..].trim()));
    }
    if toks.len() < 13 {
        return Err(format!("{name}: the numbers after TILT= are cut: {} where 13 are needed before the angles", toks.len()));
    }
    let h = |k: usize| toks[k].1;
    let ln = |k: usize| toks[k].0;
    let lamps = whole(name, ln(0), "the number of lamps", h(0), 1., 100_000.)?;
    let lpl = h(1);
    if !(lpl == -1. || lpl > 0.) {
        return Err(format!("{name}: line {}: the lumens per lamp are above 0, or -1 for absolute photometry; the file says {}", ln(1), fmt(lpl)));
    }
    let mult = h(2);
    if !(mult > 0.) {
        return Err(format!("{name}: line {}: the candela multiplier is above 0; the file says {}", ln(2), fmt(mult)));
    }
    let nv = whole(name, ln(3), "the number of vertical angles", h(3), 2., 10_000.)?;
    let nh = whole(name, ln(4), "the number of horizontal angles", h(4), 1., 10_000.)?;
    let ltype = whole(name, ln(5), "the photometric type", h(5), 1., 3.)? as i32;
    let units = whole(name, ln(6), "the units type", h(6), 1., 2.)?;
    let need = 13 + nv + nh + nv * nh;
    if toks.len() != need {
        return Err(format!(
            "{name}: the header says {nv} vertical and {nh} horizontal angles, so {need} numbers follow TILT= (13 of header, {nv} + {nh} angles and {} candela), and the file has {}: {}",
            nv * nh,
            toks.len(),
            if toks.len() < need { "it is cut, or a count is wrong" } else { "there are more than the counts say" }
        ));
    }
    let (lo, hi) = if ltype == 1 { (0., 180.) } else { (-90., 90.) };
    let gam = rising(name, "vertical", &toks[13..13 + nv], lo, hi)?;
    let (plo, phi_hi) = if ltype == 1 { (0., 360.) } else { (-180., 180.) };
    let phi = rising(name, "horizontal", &toks[13 + nv..13 + nv + nh], plo, phi_hi)?;
    let mut cd = vec![];
    for k in 0..nh {
        let row = &toks[13 + nv + nh + k * nv..13 + nv + nh + (k + 1) * nv];
        let mut r = vec![];
        for (n, x) in row {
            if *x < 0. {
                return Err(format!("{name}: line {n}: a candela value is 0 or more; the file says {}", fmt(*x)));
            }
            r.push(x * mult);
        }
        cd.push(r);
    }
    facts.push(format!("{lamps} lamp(s), lumens per lamp {}, candela multiplier {}, {} vertical x {} horizontal angles, type {} ({}), units {}", if lpl == -1. { "-1 (absolute photometry)".to_string() } else { fmt(lpl) }, fmt(mult), nv, nh, ltype, ["", "C", "B", "A"][ltype as usize], if units == 1 { "feet" } else { "metres" }));
    // LM-63-2019 gave the second field to the "file generation type", a code and no factor.
    let second = if version == "IES:LM-63-2019" { 1. } else { h(11) };
    let mut block_abs = None;
    if h(10) != 1. || second != 1. {
        facts.push(format!("ballast factor {} and ballast-lamp photometric factor {} are not applied", fmt(h(10)), fmt(second)));
        block_abs = Some(format!("the ballast factor of the file is {} and its ballast-lamp photometric factor {}, and this reader applies neither, so absolute cd and lm are not trusted", fmt(h(10)), fmt(second)));
    }
    let (sym, sym_note) = if ltype == 1 { sym_of(&phi) } else { (Sym::Unknown, "a type A or B table".to_string()) };
    let stated = if lpl > 0. { Some((lamps as f64 * lpl, format!("{lamps} lamp(s) x {} lm", fmt(lpl)))) } else { None };
    Ok(Photo { format: "IES LM-63".into(), ltype, gam, phi, sym, sym_note, cd, per_klm: false, stated, block_abs, facts, dropped })
}

fn read_ldt(name: &str, text: &str) -> Result<Photo, String> {
    let dropped = !text.ends_with('\n');
    let all: Vec<(usize, &str)> = text.trim_start_matches('\u{feff}').lines().enumerate().map(|(i, l)| (i + 1, l)).collect();
    if all.len() < 27 {
        return Err(format!("{name}: {} lines; an EULUMDAT file has at least 26 header lines and the lamp sets: it is cut or it is not EULUMDAT", all.len()));
    }
    let num = |k: usize, what: &str| -> Result<f64, String> {
        let t = all[k].1.trim();
        if t.contains(',') && t.replace(',', ".").parse::<f64>().is_ok() {
            return Err(format!("{name}: line {}: \"{t}\" has a decimal comma ({what}); write a point", all[k].0));
        }
        let x: f64 = t.parse().map_err(|_| format!("{name}: line {}: \"{t}\" is not a number ({what})", all[k].0))?;
        if !x.is_finite() {
            return Err(format!("{name}: line {}: \"{t}\" is not finite ({what})", all[k].0));
        }
        Ok(x)
    };
    let ityp = whole(name, 2, "the type indicator", num(1, "type indicator")?, 0., 3.)?;
    let isym = whole(name, 3, "the symmetry indicator", num(2, "symmetry indicator")?, 0., 4.)?;
    let mc = whole(name, 4, "the number of C planes", num(3, "number of C planes")?, 1., 721.)?;
    let ng = whole(name, 6, "the number of intensities in a plane", num(5, "number of intensities")?, 2., 721.)?;
    let dff = num(21, "downward flux fraction")?;
    let lorl = num(22, "light output ratio")?;
    let conv = num(23, "conversion factor")?;
    let nsets = whole(name, 26, "the number of lamp sets", num(25, "number of lamp sets")?, 1., 20.)?;
    // The file lists all Mc C angles, and the intensities of the planes Mc1 .. Mc2 only: the others are their mirrors
    // (DIAL, "EULUMDAT format", opened 2026-12-23). Symmetry 3 starts at C270 (plane 3 Mc / 4 + 1) and runs through C0.
    let (fits, first, stored) = match isym {
        0 => (mc > 1, 0, mc),
        1 => (true, 0, 1),
        2 => (mc % 2 == 0, 0, mc / 2 + 1),
        3 => (mc % 4 == 0, 3 * mc / 4, mc / 2 + 1),
        _ => (mc % 4 == 0, 0, mc / 4 + 1),
    };
    if !fits {
        return Err(format!("{name}: line 4: {mc} C planes do not go with symmetry {isym} (symmetry 2 needs a count that 2 divides, 3 and 4 one that 4 divides, 0 more than one)"));
    }
    let sets_end = 26 + 6 * nsets;
    if all.len() <= sets_end {
        return Err(format!("{name}: {nsets} lamp sets need {} lines and the file has {}: it is cut", sets_end, all.len()));
    }
    // Lamp sets are other fittings of one luminaire and not lamps to add. With more than one it is not known which is meant.
    let lamp_flux = if nsets == 1 { num(28, "flux of the lamp set")? } else { 0. };
    let toks = tokens(name, &all[sets_end..])?;
    let need = 10 + mc + ng + stored * ng;
    if toks.len() != need {
        return Err(format!(
            "{name}: {mc} C planes, {stored} of them with intensities (symmetry {isym}), and {ng} angles need {need} numbers after the lamp sets (10 direct ratios, {mc} + {ng} angles and {} intensities), and the file has {}: {}",
            stored * ng,
            toks.len(),
            if toks.len() < need { "it is cut, or a count is wrong" } else { "there are more than the counts say" }
        ));
    }
    let gam = rising(name, "G", &toks[10 + mc..10 + mc + ng], 0., 180.)?;
    let all_c = rising(name, "C", &toks[10..10 + mc], 0., 360.)?;
    // The angle of each stored plane, in the order of the intensities.
    let craw: Vec<f64> = (0..stored).map(|k| all_c[(first + k) % mc]).collect();
    // Planes into the domain of their symmetry, ascending.
    let (sym, domain): (Sym, Vec<(f64, usize)>) = match isym {
        1 => (Sym::Rot, vec![(0., 0)]),
        0 => (Sym::Full, craw.iter().cloned().zip(0..).collect()),
        2 => (Sym::Half0, craw.iter().cloned().zip(0..).collect()),
        4 => (Sym::Quad, craw.iter().cloned().zip(0..).collect()),
        _ => {
            let mut d: Vec<(f64, usize)> = craw.iter().enumerate().map(|(i, a)| (if (90. ..=270.).contains(a) { *a } else { (180. - a).rem_euclid(360.) }, i)).collect();
            d.sort_by(|a, b| a.0.total_cmp(&b.0));
            d.dedup_by(|a, b| a.0 == b.0);
            (Sym::Half90, d)
        }
    };
    let phi: Vec<f64> = domain.iter().map(|d| d.0).collect();
    let covered = match sym {
        Sym::Rot => true,
        Sym::Full => full_ok(&phi),
        Sym::Quad => phi[0] == 0. && phi[phi.len() - 1] == 90.,
        Sym::Half0 => phi[0] == 0. && phi[phi.len() - 1] == 180.,
        Sym::Half90 => phi[0] == 90. && phi[phi.len() - 1] == 270.,
        Sym::Unknown => false,
    };
    let sym_note = if covered { format!("symmetry {isym}: the C planes {} .. {} deg", fmt(phi[0]), fmt(phi[phi.len() - 1])) } else { format!("symmetry {isym} wants planes that the file does not have (C angles {} .. {} deg)", fmt(craw[0]), fmt(craw[craw.len() - 1])) };
    let scale = lamp_flux / 1000.;
    let mut block_abs = None;
    if nsets > 1 {
        block_abs = Some(format!("the file has {nsets} lamp sets, which are other fittings and are not added, and this reader does not know which one is meant, so cd per klm is not turned into cd"));
    } else if !(lamp_flux > 0.) {
        block_abs = Some("the flux of the lamps is 0 or less, so cd per klm cannot be turned into cd".to_string());
    } else if conv != 1. {
        block_abs = Some(format!("the conversion factor of the file is {} and it is not applied by this reader, so absolute cd and lm are not trusted", fmt(conv)));
    }
    let mut cd = vec![];
    for (_, idx) in &domain {
        let base = 10 + mc + ng + idx * ng;
        let mut r = vec![];
        for (n, x) in &toks[base..base + ng] {
            if *x < 0. {
                return Err(format!("{name}: line {n}: an intensity is 0 or more; the file says {}", fmt(*x)));
            }
            r.push(x * if block_abs.is_some() && !(lamp_flux > 0.) { 1. } else { scale });
        }
        cd.push(r);
    }
    let mut facts = vec![
        "format EULUMDAT".to_string(),
        format!("type {ityp}, symmetry {isym}, {mc} C planes, {ng} angles; lamp flux {}, light output ratio {} %, downward flux fraction {} %, conversion factor {}", if nsets == 1 { format!("{} lm", fmt(lamp_flux)) } else { format!("not chosen among {nsets} lamp sets") }, fmt(lorl), fmt(dff), fmt(conv)),
    ];
    if !covered {
        facts.push("the planes do not cover what the symmetry needs".into());
    }
    let stated = if lamp_flux > 0. && lorl > 0. && lorl <= 100. { Some((lamp_flux * lorl / 100., format!("lamp flux {} lm x light output ratio {} %", fmt(lamp_flux), fmt(lorl)))) } else { None };
    Ok(Photo { format: "EULUMDAT".into(), ltype: 1, gam, phi, sym: if covered { sym } else { Sym::Unknown }, sym_note, cd, per_klm: !(lamp_flux > 0.), stated, block_abs, facts, dropped })
}

impl Photo {
    /// Candela along vertical angle `g` (deg) in plane `k`: a straight line between samples, 0 outside them.
    fn along(&self, k: usize, g: f64) -> f64 {
        let (xs, vs) = (&self.gam, &self.cd[k]);
        if g < xs[0] || g > xs[xs.len() - 1] {
            return 0.;
        }
        for i in 0..xs.len() - 1 {
            if g >= xs[i] && g <= xs[i + 1] {
                let t = (g - xs[i]) / (xs[i + 1] - xs[i]);
                return vs[i] + t * (vs[i + 1] - vs[i]);
            }
        }
        vs[vs.len() - 1]
    }

    /// The angle that the symmetry maps `ph` to, inside the stored planes.
    fn fold(&self, ph: f64) -> f64 {
        let p = ph.rem_euclid(360.);
        match self.sym {
            Sym::Rot | Sym::Unknown => 0.,
            Sym::Quad => {
                let q = if p > 180. { 360. - p } else { p };
                if q > 90. {
                    180. - q
                } else {
                    q
                }
            }
            Sym::Half0 => {
                if p > 180. {
                    360. - p
                } else {
                    p
                }
            }
            Sym::Half90 => {
                if (90. ..=270.).contains(&p) {
                    p
                } else {
                    (180. - p).rem_euclid(360.)
                }
            }
            Sym::Full => p,
        }
    }

    fn at(&self, g: f64, ph: f64) -> f64 {
        if self.sym == Sym::Rot || self.phi.len() == 1 {
            return self.along(0, g);
        }
        let p = self.fold(ph);
        let n = self.phi.len();
        if self.sym == Sym::Full && p > self.phi[n - 1] {
            // between the last plane and the first plane a turn later
            let (a, b) = (self.phi[n - 1], self.phi[0] + 360.);
            let t = (p - a) / (b - a);
            return self.along(n - 1, g) * (1. - t) + self.along(0, g) * t;
        }
        for k in 0..n - 1 {
            if p >= self.phi[k] && p <= self.phi[k + 1] {
                let t = (p - self.phi[k]) / (self.phi[k + 1] - self.phi[k]);
                return self.along(k, g) * (1. - t) + self.along(k + 1, g) * t;
            }
        }
        self.along(n - 1, g)
    }

    /// The integral of I sin(g) dg over [lo, hi] deg for plane k, in cd (a straight line in g, exact).
    fn zone(&self, k: usize, lo: f64, hi: f64) -> f64 {
        let (xs, vs) = (&self.gam, &self.cd[k]);
        let mut sum = 0.;
        for i in 0..xs.len() - 1 {
            let (a, b) = (xs[i].max(lo), xs[i + 1].min(hi));
            if !(a < b) {
                continue;
            }
            let t = |x: f64| vs[i] + (x - xs[i]) / (xs[i + 1] - xs[i]) * (vs[i + 1] - vs[i]);
            let (va, vb) = (t(a), t(b));
            let (ar, br) = (a.to_radians(), b.to_radians());
            let s0 = ar.cos() - br.cos();
            let s1 = (br.sin() - br * br.cos()) - (ar.sin() - ar * ar.cos());
            sum += va * s0 + (vb - va) / (br - ar) * (s1 - ar * s0);
        }
        sum
    }

    /// Lumens over the vertical angles lo .. hi, all the way round; None when the planes do not make a symmetry that is known.
    fn flux(&self, lo: f64, hi: f64) -> Option<f64> {
        let g: Vec<f64> = (0..self.phi.len()).map(|k| self.zone(k, lo, hi)).collect();
        let trap = |g: &[f64], ph: &[f64]| -> f64 { (0..g.len().saturating_sub(1)).map(|k| (g[k] + g[k + 1]) / 2. * (ph[k + 1] - ph[k]).to_radians()).sum() };
        match self.sym {
            Sym::Rot => Some(2. * std::f64::consts::PI * g[0]),
            Sym::Quad => Some(4. * trap(&g, &self.phi)),
            Sym::Half0 | Sym::Half90 => Some(2. * trap(&g, &self.phi)),
            Sym::Full => {
                let n = self.phi.len();
                let mut t = trap(&g, &self.phi);
                if self.phi[n - 1] < 360. && n > 1 {
                    t += (g[n - 1] + g[0]) / 2. * (360. - self.phi[n - 1] + self.phi[0]).to_radians();
                }
                Some(t)
            }
            Sym::Unknown => None,
        }
    }

    /// Value along the profile through the plane pair (ph, ph + 180): s >= 0 on the first, s < 0 on the other.
    fn profile(&self, s: f64, ph: f64) -> f64 {
        if s >= 0. {
            self.at(s, ph)
        } else {
            self.at(-s, ph + 180.)
        }
    }

    /// The full angle where the profile falls to `level`: (angle, exact). None when the plane never reaches the level.
    fn width(&self, ph: f64, level: f64) -> Option<(f64, bool)> {
        let mut pts: Vec<f64> = vec![];
        for g in &self.gam {
            pts.push(*g);
            pts.push(-*g);
        }
        pts.sort_by(|a, b| a.total_cmp(b));
        pts.dedup();
        let (mut s0, mut best) = (0., f64::NEG_INFINITY);
        for p in &pts {
            let v = self.profile(*p, ph);
            if best == f64::NEG_INFINITY || v > best * (1. + 1e-12) {
                s0 = *p;
                best = v;
            } else if (v - best).abs() <= 1e-12 * best.abs() && p.abs() < f64::abs(s0) {
                s0 = *p;
            }
        }
        if !(best >= level) {
            return None;
        }
        let up: Vec<f64> = std::iter::once(s0).chain(pts.iter().cloned().filter(|p| *p > s0)).collect();
        let dn: Vec<f64> = std::iter::once(s0).chain(pts.iter().rev().cloned().filter(|p| *p < s0)).collect();
        let walk = |seq: &[f64]| -> (f64, bool) {
            for w in seq.windows(2) {
                let (vp, vq) = (self.profile(w[0], ph), self.profile(w[1], ph));
                if vq < level {
                    return (w[0] + (vp - level) / (vp - vq) * (w[1] - w[0]), true);
                }
            }
            (*seq.last().unwrap_or(&s0), false)
        };
        let (a, ea) = walk(&up);
        let (b, eb) = walk(&dn);
        Some((a - b, ea && eb))
    }
}

fn angle_limit(l: &Limit, what: &str) -> Result<f64, String> {
    match l.unit.to_lowercase().as_str() {
        "deg" | "°" | "degree" | "degrees" => Ok(l.value),
        _ => Err(format!("{what} is in degrees: {what} >= 20 deg")),
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("photometry", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    if cli.lines.is_empty() {
        return bad("photometry needs at least one limit: beam angle >= 20 deg, peak >= 1000 cd, ...; see: wave photometry --help");
    }
    let path = cli.files[0].clone();
    crate::opened::note(std::path::Path::new(&path));
    let bytes = match quarter_report::read_file(&path, crate::LARGEST_FILE) {
        Ok(b) => b,
        Err(e) => return bad(&format!("{path}: {e}")),
    };
    let text = String::from_utf8(bytes.clone()).unwrap_or_else(|_| bytes.iter().map(|b| *b as char).collect());
    let low = path.to_lowercase();
    let ph = if low.ends_with(".ies") {
        read_ies(&path, &text)
    } else if low.ends_with(".ldt") {
        read_ldt(&path, &text)
    } else {
        return bad(&format!("{path}: the file must end in .ies (IES LM-63) or .ldt (EULUMDAT)"));
    };
    let ph = match ph {
        Ok(p) => p,
        Err(e) => return bad(&e),
    };
    // The limits.
    struct Lim {
        name: String,
        l: Limit,
        text: String,
    }
    let mut lims: Vec<Lim> = vec![];
    for (i, line) in cli.lines.iter().enumerate() {
        for c in cells(line) {
            let l = match limit(c) {
                Ok(l) => l,
                Err(e) => return bad(&format!("limit line {}: {e}", i + 1)),
            };
            let ok = ["beam angle", "field angle", "peak", "peak candela", "peak angle", "flux", "flux difference"].contains(&l.name.as_str());
            if !ok {
                return bad(&format!("limit line {}: \"{c}\" is not a limit of photometry: beam angle, field angle, peak, peak angle, flux, flux difference", i + 1));
            }
            if lims.iter().any(|x| x.name == l.name && x.l.op == l.op) {
                return bad(&format!("limit line {}: \"{c}\": {} {} is given twice", i + 1, l.name, l.op.sign()));
            }
            if !(l.value.is_finite()) || (l.value < 0.) {
                return bad(&format!("limit line {}: \"{c}\": a limit is 0 or more", i + 1));
            }
            lims.push(Lim { name: l.name.clone(), text: c.to_string(), l });
        }
    }
    let mut items: Vec<Item> = vec![];
    let sig = |v: f64| if v == 0. || v.abs() >= 0.0005 { d3(v) } else { format!("{v:.2e}") };
    for f in &ph.facts {
        items.push(Item::tagged("INFO", "file", V::Pass, f.clone()));
    }
    // Peak.
    let (mut peak, mut at, mut count) = (f64::NEG_INFINITY, (0usize, 0usize), 0usize);
    for (k, row) in ph.cd.iter().enumerate() {
        for (j, v) in row.iter().enumerate() {
            if *v > peak * (1. + 1e-12) {
                peak = *v;
                at = (k, j);
                count = 1;
            } else if (*v - peak).abs() <= 1e-12 * peak.abs() {
                count += 1;
            }
        }
    }
    let (pg, pp) = (ph.gam[at.1], ph.phi[at.0]);
    let where_text = if ph.ltype == 1 { format!("vertical angle {} deg, horizontal angle (C plane) {} deg", fmt(pg), fmt(pp)) } else { format!("vertical angle {} deg, horizontal angle {} deg (type {}; these are not the angles of type C)", fmt(pg), fmt(pp), if ph.ltype == 2 { "B" } else { "A" }) };
    let abs_note = ph.block_abs.clone();
    let cd_word = if ph.per_klm { "cd per klm" } else { "cd" };
    items.push(Item::tagged("INFO", "peak", V::Pass, format!("{} {cd_word} at {}{}", fmt(peak), where_text, if count > 1 { format!("; the same value stands in {count} places of the table") } else { String::new() })));
    let total = if ph.ltype == 1 { ph.flux(0., 180.) } else { None };
    if !(peak > 0.) {
        return bad(&format!("{path}: every candela value is 0: there is no light in the table"));
    }
    // Planes for the beam.
    let beam = |frac: f64| -> Option<[(f64, bool); 2]> {
        if ph.ltype != 1 || ph.sym == Sym::Unknown {
            return None;
        }
        let level = frac * peak;
        let (a, b) = (ph.width(pp, level)?, ph.width(pp + 90., level));
        Some([a, b.unwrap_or((f64::NAN, false))])
    };
    let unseen = quarter_report::gaps::in_sweep(&ph.gam, f64::NEG_INFINITY, f64::INFINITY).map(|h| format!("the table has no vertical angle from {} to {} deg, and one every {} deg elsewhere", fmt(h.from), fmt(h.to), fmt(h.usual))).or_else(|| {
        // Planes that were lost leave the same blind place, in the other direction.
        quarter_report::gaps::in_sweep(&ph.phi, f64::NEG_INFINITY, f64::INFINITY).map(|h| format!("the table has no plane from {} to {} deg, and one every {} deg elsewhere", fmt(h.from), fmt(h.to), fmt(h.usual)))
    });
    // A whole table of type C begins at 0 or 90 deg and ends at 90 or 180. One that stops elsewhere, with light in its last angle, does not say how
    // much light lies beyond it.
    let (g0, g1) = (ph.gam[0], ph.gam[ph.gam.len() - 1]);
    let lit = |j: usize| ph.cd.iter().any(|row| row[j] > 0.);
    let beyond = if ph.ltype != 1 {
        None
    } else if g1 != 90. && g1 != 180. && lit(ph.gam.len() - 1) {
        Some(format!("the table stops at {} deg and there is still light at that angle, so there may be more beyond it", fmt(g1)))
    } else if g0 != 0. && g0 != 90. && lit(0) {
        Some(format!("the table begins at {} deg and there is light at that angle, so there may be more before it", fmt(g0)))
    } else {
        None
    };
    for lim in &lims {
        let l = &lim.l;
        let what = format!("{} {} {}", l.name, l.op.sign(), format!("{} {}", fmt(l.value), l.unit).trim());
        let it = match l.name.as_str() {
            "beam angle" | "field angle" => {
                let v = match angle_limit(l, &l.name) {
                    Ok(v) => v,
                    Err(e) => return bad(&format!("\"{}\": {e}", lim.text)),
                };
                let frac = if l.name == "beam angle" { 0.5 } else { 0.1 };
                if ph.ltype != 1 {
                    Item::nc(&what, format!("a type {} table: its angles are not those of this method, so the {} is not worked out", if ph.ltype == 2 { "B" } else { "A" }, l.name))
                } else if ph.sym == Sym::Unknown {
                    Item::nc(&what, format!("{}, so the planes through the peak cannot be taken", ph.sym_note))
                } else {
                    match beam(frac) {
                        None => Item::nc(&what, format!("the peak plane never reaches {} % of the peak; nothing is worked out", fmt(frac * 100.))),
                        Some([a, b]) => {
                            let planes = if ph.sym == Sym::Rot { vec![("the turning table", a)] } else { vec![("the plane of the peak, C {} deg", a), ("the plane at 90 deg to it", b)] };
                            let mut parts = vec![];
                            let (mut worst_fail, mut undecided): (Option<String>, Option<String>) = (None, None);
                            let mut margin = f64::INFINITY;
                            for (k, (nm, (w, exact))) in planes.iter().enumerate() {
                                let nm = nm.replace("{}", &fmt(pp));
                                if w.is_nan() {
                                    undecided = Some(format!("{nm} never reaches {} % of the peak, so its angle is not defined", fmt(frac * 100.)));
                                    parts.push(format!("{nm}: not defined"));
                                    continue;
                                }
                                let _ = k;
                                parts.push(format!("{nm}: {}{} deg", if *exact { "" } else { "at least " }, d3(*w)));
                                let m = l.op.margin(*w, v);
                                let holds = l.op.holds(*w, v);
                                match (l.op, *exact) {
                                    (_, true) => {
                                        if !holds {
                                            worst_fail = Some(format!("{nm}: {} deg", d3(*w)));
                                            margin = margin.min(m);
                                        } else {
                                            margin = margin.min(m);
                                        }
                                    }
                                    (Op::Ge, false) => {
                                        if !holds {
                                            undecided = Some(format!("{nm} is only \"at least {}\" deg (the candela does not fall to the level inside the measured angles) and that is under the limit", d3(*w)));
                                        } else {
                                            margin = margin.min(m);
                                        }
                                    }
                                    (Op::Le, false) => {
                                        if !holds {
                                            worst_fail = Some(format!("{nm} is at least {} deg", d3(*w)));
                                            margin = margin.min(m);
                                        } else {
                                            undecided = Some(format!("{nm} is only \"at least {}\" deg, so an upper limit cannot be shown to hold", d3(*w)));
                                        }
                                    }
                                }
                            }
                            let body = format!("{} % of the peak {} {cd_word}: {}", fmt(frac * 100.), fmt(peak), parts.join("; "));
                            if let Some(f) = worst_fail {
                                Item::new(&what, V::Fail, format!("{body} ({f}; margin {} deg)", sig(margin)))
                            } else if let Some(u) = undecided {
                                Item::nc(&what, format!("{body}: {u}"))
                            } else {
                                Item::new(&what, V::Pass, format!("{body} (smallest margin {} deg)", sig(margin)))
                            }
                        }
                    }
                }
            }
            "peak" | "peak candela" => {
                let mult = match l.unit.to_lowercase().as_str() {
                    "cd" => 1.,
                    "kcd" => 1000.,
                    _ => return bad(&format!("\"{}\": the peak is in cd or kcd", lim.text)),
                };
                let v = l.value * mult;
                if let Some(why) = &abs_note {
                    Item::nc(&what, format!("{why}; the peak is not checked"))
                } else if l.op.holds(peak, v) {
                    Item::new(&what, V::Pass, format!("peak {} cd (margin {} cd)", fmt(peak), sig(l.op.margin(peak, v))))
                } else {
                    Item::new(&what, V::Fail, format!("peak {} cd (margin {} cd)", fmt(peak), sig(l.op.margin(peak, v))))
                }
            }
            "peak angle" => {
                let v = match angle_limit(l, "peak angle") {
                    Ok(v) => v,
                    Err(e) => return bad(&format!("\"{}\": {e}", lim.text)),
                };
                if ph.ltype != 1 {
                    Item::nc(&what, "a type A or B table: the angle of the peak is not a vertical angle of type C".into())
                } else if count > 1 {
                    Item::nc(&what, format!("the peak value stands in {count} places of the table (a flat top), so there is no single angle; the first is at {pg} deg"))
                } else if l.op.holds(pg, v) {
                    Item::new(&what, V::Pass, format!("the peak is at {} deg from the vertical axis (C plane {} deg; margin {} deg)", fmt(pg), fmt(pp), sig(l.op.margin(pg, v))))
                } else {
                    Item::new(&what, V::Fail, format!("the peak is at {} deg from the vertical axis (C plane {} deg; margin {} deg)", fmt(pg), fmt(pp), sig(l.op.margin(pg, v))))
                }
            }
            "flux" => {
                let mult = match l.unit.to_lowercase().as_str() {
                    "lm" => 1.,
                    "klm" => 1000.,
                    _ => return bad(&format!("\"{}\": the flux is in lm or klm", lim.text)),
                };
                let v = l.value * mult;
                match (total, &abs_note) {
                    (_, Some(why)) => Item::nc(&what, format!("{why}; the flux is not checked")),
                    (None, None) => Item::nc(&what, format!("{}; the flux is not worked out", if ph.ltype != 1 { "a type A or B table".to_string() } else { ph.sym_note.clone() })),
                    (Some(t), None) => {
                        let verdict = if l.op.holds(t, v) { V::Pass } else { V::Fail };
                        Item::new(&what, verdict, format!("flux from the table {} lm (margin {} lm)", d3(t), sig(l.op.margin(t, v))))
                    }
                }
            }
            _ => {
                // flux difference
                if l.op != Op::Le {
                    return bad(&format!("\"{}\": a flux difference takes <=", lim.text));
                }
                let v = match l.unit.to_lowercase().as_str() {
                    "%" => l.value / 100.,
                    "fraction" => l.value,
                    _ => return bad(&format!("\"{}\": the flux difference needs its unit, % or fraction", lim.text)),
                };
                match (total, &ph.stated, &abs_note) {
                    (_, _, Some(why)) => Item::nc(&what, format!("{why}; the flux is not compared")),
                    (None, _, None) => Item::nc(&what, "the flux is not worked out from this table".into()),
                    (Some(_), None, None) => Item::nc(&what, "the file states no flux to compare with (absolute photometry, or a light output ratio of 0)".into()),
                    (Some(t), Some((s, how)), None) => {
                        let d = (t - s).abs() / s;
                        let verdict = if Op::Le.holds(d, v) { V::Pass } else { V::Fail };
                        Item::new(&what, verdict, format!("table {} lm against stated {} lm ({how}): difference {} % (margin {} %)", d3(t), fmt(*s), sig(d * 100.), sig((v - d) * 100.)))
                    }
                }
            }
        };
        // The candela between two angles is a straight line, and over angles that were lost it is a guess.
        let it = match &unseen {
            Some(why) if it.v == V::Pass => Item::nc(&what, format!("{why}; with a straight line over it: {}", it.text)),
            _ => match &beyond {
                // More light can only help a >= limit.
                Some(why) if it.v == V::Pass && l.op == Op::Le && matches!(l.name.as_str(), "flux" | "flux difference" | "peak" | "peak candela") => Item::nc(&what, format!("{why}; without it: {}", it.text)),
                // And a >= limit that is missed may be held with it.
                Some(why) if it.v == V::Fail && l.op == Op::Ge && matches!(l.name.as_str(), "flux" | "peak" | "peak candela") => Item::nc(&what, format!("{why}; without it: {}", it.text)),
                _ => it,
            },
        };
        items.push(it);
    }
    // What the table says about itself, once.
    if let (Some(t), None) = (total, &abs_note) {
        let down = ph.flux(0., 90.).unwrap_or(f64::NAN);
        items.push(Item::tagged("INFO", "flux", V::Pass, format!("{} lm from the table; {} % of it below the horizontal (vertical angles 0 .. 90 deg){}", d3(t), d3(down / t * 100.), match &ph.stated { Some((s, how)) => format!("; stated {} lm ({how})", fmt(*s)), None => "; the file states no flux".to_string() })));
    }
    if ph.dropped {
        items.push(lost("numbers"));
    }
    let head = format!("wave photometry: {} ({}; {})", base(&path), ph.format, ph.sym_note);
    let notes = vec!["the candela between two angles is a straight line, and 0 outside the first and the last vertical angle; flux is integrated over the sphere by the symmetry of the planes; ballast factors are not applied, and with one other than 1 the cd and lm are Not checked".to_string()];
    finish(&head, &notes, &items, cli.json)
}
