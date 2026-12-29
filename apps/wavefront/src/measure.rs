//! `wave measure focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm` (rows 119, 120 and 122): one measured value, with the
//! uncertainty of the measurement, against a spec. Focal length, back focal length and flange distance; wedge, runout (total indicator runout) and
//! beam deviation; decentre; the reading of an autocollimator, the tilt of a mirror and the angle of a goniometer.
//!
//! THE DECISION RULE (printed in every answer). The value v has an uncertainty u (typed, always: a value without one is refused, and 0 is refused). For a
//! limit L let d be the distance of v from L, positive inside. d >= u: PASS (the whole interval v - u .. v + u is inside); d <= -u: FAIL (the whole interval
//! is outside); in between the value is nearer to its limit than the uncertainty and the answer is Not checked. A value exactly u from its limit passes
//! on the inside and fails on the outside. A band (nominal and tolerance) is two limits: FAIL when either fails, PASS when both pass, else Not checked
//! (a band narrower than 2 u can never pass). The uncertainty is taken as it is typed: this program does not know its coverage factor.
//! Lengths: m, cm, mm, um. Angles: deg, arcmin, arcsec, mrad, urad, rad.
//! SIZES (wedge, runout, beam deviation, decentre, mirror tilt, autocollimator reading) are judged by their size, |v|, and take <= only; a reading of exactly 0 is
//! Not checked (an instrument that did not move reads 0 as well). TARGETS (focal length, back focal length, flange distance, goniometer angle) are signed and take
//! nominal and tolerance, or >= and <=.
//! AUTOCOLLIMATOR: the beam turns by twice the tilt of a plane mirror. Some instruments show the angle of the beam (tilt = reading / 2, and its uncertainty is
//! half) and many are calibrated to show the tilt of the mirror itself. Nothing in the number tells the two apart, so it is typed (`reading is beam angle` or
//! `reading is mirror tilt`), and without it a limit on the mirror tilt is Not checked, unless both give one answer. Which reading it is must be typed (autocollimator reading, mirror tilt, goniometer angle): a plain "angle" is refused. A prism, a window or a corner
//! cube does not follow this rule and is not covered.
//! WEDGE. From a runout (total indicator runout of a face turned about its axis, read at the rim, with the diameter D): wedge = runout / D radians (small angle),
//! with u_w = w sqrt((u_T / T)^2 + (u_D / D)^2) (the diameter's own uncertainty is typed or is taken as 0 and said). BEAM DEVIATION of a thin wedge: (n - 1) x wedge,
//! u^2 = (n - 1)^2 u_w^2 + w^2 u_n^2 (the index's uncertainty is typed or taken as 0 and said); only for a wedge of 5 deg or less (beyond that the thin-wedge form is
//! Not checked). A measured beam deviation with an index gives the wedge the other way.

use super::cmd::*;
use super::{fmt, number_and_unit, Outcome};

pub const HELP: &str = "\
wave measure: one measured value, with its uncertainty, against a spec

usage:
  wave measure focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm [--json]
  wave measure back focal length 38.2 mm, uncertainty 0.05 mm, back focal length >= 38 mm
  wave measure flange distance 17.53 mm, uncertainty 0.01 mm, nominal 17.526 mm, tolerance 0.02 mm
  wave measure runout 0.008 mm, diameter 25 mm, index 1.5168, uncertainty 0.001 mm, wedge <= 3 arcmin, beam deviation <= 2 arcmin
  wave measure wedge 2.1 arcmin, uncertainty 0.2 arcmin, wedge <= 3 arcmin
  wave measure autocollimator reading 12 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin
  wave measure goniometer angle 90.0021 deg, uncertainty 5 arcsec, nominal 90 deg, tolerance 30 arcsec
  wave measure FILE.txt          one such line for each measurement; # starts a comment

One measured quantity on a line, and its uncertainty (always typed; a number and a unit, or 2 % of the reading; 0 is refused).
  targets   focal length, back focal length, flange distance (mm, cm, m, um), goniometer angle (deg, arcmin, arcsec, mrad, urad, rad): signed. The spec is
            nominal 50 mm, tolerance 0.1 mm (a band), or the limits focal length >= 49.9 mm and focal length <= 50.1 mm.
  sizes     wedge, runout, beam deviation, decentre, autocollimator reading, mirror tilt: judged by their size, only <= (wedge <= 3 arcmin). A reading of exactly 0
            is Not checked (a dead instrument reads 0 too).
  the beam in an autocollimator turns by twice the tilt of a plane mirror. Say what yours shows (its manual tells): reading is beam angle (12 arcmin is then a mirror
            tilt of 6 arcmin, with half the uncertainty) or reading is mirror tilt (12 arcmin is 12 arcmin). Without it the mirror tilt is Not checked, unless
            both ways of reading the number give one answer. Which angle it is must be typed: a plain \"angle\" is refused. Prisms, windows and corner cubes do not follow this rule.
  runout    with diameter 25 mm: wedge = runout / diameter (small angle). diameter uncertainty 0.05 mm is optional (else the diameter is taken as exact).
  index     index 1.5168 (and index uncertainty 0.0002) gives the beam deviation of a thin wedge, (n - 1) x wedge, and a measured beam deviation gives the wedge. Only up
            to a wedge of 5 deg: beyond that it is Not checked.
Decision rule: with d the distance of the value from a limit (positive inside) and u its uncertainty, d >= u is PASS, d <= -u is FAIL, and in between the value is
nearer to its limit than the uncertainty and the answer is Not checked. The uncertainty is taken as typed (its coverage is not known here).

exit codes: 0 all held, 2 a line that cannot be read, 3 a limit failed, 5 not checked
";

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Dim {
    Len,
    Ang,
}

/// (name in the line, dimension, a size (judged by |v|), may have nominal and tolerance)
const QUANTITIES: [(&str, Dim, bool, bool); 10] = [
    ("back focal length", Dim::Len, false, true),
    ("focal length", Dim::Len, false, true),
    ("flange distance", Dim::Len, false, true),
    ("autocollimator reading", Dim::Ang, true, false),
    ("mirror tilt", Dim::Ang, true, false),
    ("goniometer angle", Dim::Ang, false, true),
    ("beam deviation", Dim::Ang, true, false),
    ("decentre", Dim::Len, true, false),
    ("runout", Dim::Len, true, false),
    ("wedge", Dim::Ang, true, false),
];

pub(crate) fn unit_of(dim: Dim, u: &str) -> Option<f64> {
    let l = u.to_lowercase();
    match dim {
        Dim::Len => match l.as_str() {
            "m" => Some(1.),
            "cm" => Some(1e-2),
            "mm" => Some(1e-3),
            "um" | "µm" | "μm" => Some(1e-6),
            _ => None,
        },
        Dim::Ang => match l.as_str() {
            "deg" | "°" | "degree" | "degrees" => Some(std::f64::consts::PI / 180.),
            "arcmin" | "'" | "arcminute" | "arcminutes" | "amin" => Some(std::f64::consts::PI / 10_800.),
            "arcsec" | "\"" | "arcsecond" | "arcseconds" | "asec" => Some(std::f64::consts::PI / 648_000.),
            "mrad" => Some(1e-3),
            "urad" | "µrad" | "μrad" => Some(1e-6),
            "rad" => Some(1.),
            _ => None,
        },
    }
}

pub(crate) fn dim_words(d: Dim) -> &'static str {
    match d {
        Dim::Len => "a length: m, cm, mm or um",
        Dim::Ang => "an angle: deg, arcmin, arcsec, mrad, urad or rad",
    }
}

/// A value and its unit in the base unit (m or rad), with the unit as typed.
fn quantity(cell: &str, word: &str, dim: Dim) -> Result<(f64, f64, String), String> {
    let rest = cell.get(word.len()..).unwrap_or("");
    let (v, u) = number_and_unit(rest).ok_or_else(|| format!("\"{cell}\": {word} needs a number and its unit"))?;
    if u.is_empty() {
        return Err(format!("\"{cell}\": the unit is asked for, never guessed: {word} is {}", dim_words(dim)));
    }
    let k = unit_of(dim, &u).ok_or_else(|| format!("\"{cell}\": \"{u}\" is not {}", dim_words(dim)))?;
    Ok((v * k, k, u))
}

struct Val {
    /// In m or rad.
    v: f64,
    u: f64,
    /// The name of the quantity, and its dimension.
    name: String,
    dim: Dim,
    size: bool,
}

fn shown(x: f64, k: f64) -> String {
    mfmt(x / k, 1.)
}

/// The verdict of one limit: d is the distance inside, u the uncertainty.
fn side(d: f64, u: f64, scale: f64) -> V {
    let hair = 1e-12 * scale;
    if d >= u - hair {
        V::Pass
    } else if d <= -u + hair {
        V::Fail
    } else {
        V::NotChecked
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    // One line on the command line, or the lines of a .txt file (parse reads it as limit lines, which is what it is here: whole lines).
    let (lines, json): (Vec<String>, bool) = {
        let mut json = false;
        let mut words: Vec<&str> = vec![];
        for a in args {
            match a.as_str() {
                "--json" => json = true,
                x if x.starts_with("--") => return bad(&format!("unknown option {x}; measure takes --json only")),
                x => words.push(x),
            }
        }
        if words.len() == 1 && words[0].to_lowercase().ends_with(".txt") {
            let t = match read_text(words[0]) {
                Ok(t) => t,
                Err(e) => return bad(&e),
            };
            if !t.ends_with('\n') {
                return bad(&format!("{}: the last line has no line end, so it may be cut (0.35 kept as 0.3). Add a line end if the file is whole", words[0]));
            }
            (t.trim_start_matches('\u{feff}').lines().map(str::trim).filter(|l| !l.is_empty() && !super::is_comment(l)).map(String::from).collect(), json)
        } else {
            (vec![words.join(" ")], json)
        }
    };
    if lines.is_empty() || lines.iter().all(|l| l.trim().is_empty()) {
        return bad("measure needs a measured value: wave measure focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm");
    }
    let mut items: Vec<Item> = vec![];
    for (ln, line) in lines.iter().enumerate() {
        match one(line, ln + 1, lines.len() > 1) {
            Ok(mut it) => items.append(&mut it),
            Err(e) => return bad(&e),
        }
    }
    let notes = vec!["the uncertainty is used as typed (its coverage is not known here); PASS needs the whole interval inside the limit, FAIL needs the whole interval outside, and nearer than the uncertainty is Not checked".to_string()];
    finish("wave measure: a measured value, with its uncertainty, against a spec", &notes, &items, json)
}

fn one(line: &str, ln: usize, many: bool) -> Result<Vec<Item>, String> {
    let pre = if many { format!("line {ln}: ") } else { String::new() };
    let e = |m: String| -> String { format!("{pre}{m}") };
    let mut prim: Option<(usize, Val, f64, String)> = None;
    let (mut unc, mut nominal, mut tol, mut diam, mut diam_u, mut index, mut index_u): (Option<(f64, bool, String)>, Option<(f64, f64, String)>, Option<(f64, f64, String)>, Option<(f64, f64, String)>, Option<(f64, f64)>, Option<f64>, Option<f64>) = (None, None, None, None, None, None, None);
    // What the autocollimator shows: true for the angle of the beam, false for the tilt of the mirror.
    let mut shows_beam: Option<bool> = None;
    // Limits: (name, op, value in base, scale, unit, text)
    let mut lims: Vec<(String, Op, f64, f64, String, String)> = vec![];
    for c in cells(line) {
        let low = c.to_lowercase();
        let r: Result<(), String> = (|| {
            if c.contains(">=") || c.contains("<=") {
                let l = limit(c)?;
                let (qi, _) = QUANTITIES.iter().enumerate().find(|(_, q)| q.0 == l.name).map(|(i, q)| (i, q)).ok_or_else(|| format!("\"{c}\": \"{}\" is not a quantity that measure knows: focal length, back focal length, flange distance, wedge, runout, beam deviation, decentre, autocollimator reading, mirror tilt, goniometer angle", l.name))?;
                let q = QUANTITIES[qi];
                let k = unit_of(q.1, &l.unit).ok_or_else(|| format!("\"{c}\": the limit needs its unit, {}", dim_words(q.1)))?;
                if !l.value.is_finite() || (q.2 && l.value < 0.) {
                    return Err(format!("\"{c}\": a size limit is 0 or more"));
                }
                if q.2 && l.op != Op::Le {
                    return Err(format!("\"{c}\": {} is a size and takes <= only", q.0));
                }
                if lims.iter().any(|x| x.0 == l.name && x.1 == l.op) {
                    return Err(format!("\"{c}\": {} {} is given twice", l.name, l.op.sign()));
                }
                lims.push((l.name.clone(), l.op, l.value * k, k, l.unit.clone(), c.to_string()));
                return Ok(());
            }
            if low.starts_with("uncertainty") {
                let (v, u) = number_and_unit(&c["uncertainty".len()..]).ok_or_else(|| format!("\"{c}\": uncertainty needs a number and its unit, or a percent"))?;
                if !(v > 0.) {
                    return Err(format!("\"{c}\": the uncertainty is above 0 (a measurement with no uncertainty does not exist)"));
                }
                if unc.replace((v, u == "%", u)).is_some() {
                    return Err("uncertainty is given twice".into());
                }
                return Ok(());
            }
            if low.starts_with("nominal") || low.starts_with("tolerance") {
                let w = if low.starts_with("nominal") { "nominal" } else { "tolerance" };
                let (v, u) = number_and_unit(&c[w.len()..]).ok_or_else(|| format!("\"{c}\": {w} needs a number and its unit"))?;
                if u.is_empty() {
                    return Err(format!("\"{c}\": {w} needs its unit"));
                }
                if w == "tolerance" && !(v > 0.) {
                    return Err(format!("\"{c}\": the tolerance is above 0"));
                }
                let slot = if w == "nominal" { &mut nominal } else { &mut tol };
                if slot.replace((v, 0., u)).is_some() {
                    return Err(format!("{w} is given twice"));
                }
                return Ok(());
            }
            if low.starts_with("diameter uncertainty") || low.starts_with("diameter") {
                let un = low.starts_with("diameter uncertainty");
                let w = if un { "diameter uncertainty" } else { "diameter" };
                let (v, k, u) = quantity(c, w, Dim::Len)?;
                if !(v > 0.) {
                    return Err(format!("\"{c}\": the {w} is above 0"));
                }
                if un {
                    if diam_u.replace((v, k)).is_some() {
                        return Err("diameter uncertainty is given twice".into());
                    }
                } else if diam.replace((v, k, u)).is_some() {
                    return Err("diameter is given twice".into());
                }
                return Ok(());
            }
            if low.starts_with("index") {
                let un = low.starts_with("index uncertainty");
                let w = if un { "index uncertainty" } else { "index" };
                let (v, u) = number_and_unit(&c[w.len()..]).ok_or_else(|| format!("\"{c}\": {w} needs a number"))?;
                if !u.is_empty() {
                    return Err(format!("\"{c}\": {w} is a plain number"));
                }
                if un {
                    if !(v > 0. && v < 0.1) {
                        return Err(format!("\"{c}\": the uncertainty of the index is above 0 and under 0.1"));
                    }
                    if index_u.replace(v).is_some() {
                        return Err("index uncertainty is given twice".into());
                    }
                } else {
                    if !(v > 1. && v < 5.) {
                        return Err(format!("\"{c}\": the index of a glass is above 1 and under 5"));
                    }
                    if index.replace(v).is_some() {
                        return Err("index is given twice".into());
                    }
                }
                return Ok(());
            }
            if let Some(w) = low.strip_prefix("reading is") {
                let beam = match w.trim() {
                    "beam angle" => true,
                    "mirror tilt" => false,
                    _ => return Err(format!("\"{c}\": write reading is beam angle, or reading is mirror tilt")),
                };
                if shows_beam.replace(beam).is_some() {
                    return Err("what the reading is, is given twice".into());
                }
                return Ok(());
            }
            if low == "angle" || low.starts_with("angle ") || low.starts_with("tilt") || low.starts_with("reading") {
                return Err(format!("\"{c}\": which angle is it? Type autocollimator reading, mirror tilt or goniometer angle"));
            }
            for (i, q) in QUANTITIES.iter().enumerate() {
                if low.starts_with(q.0) {
                    let (v, k, u) = quantity(c, q.0, q.1)?;
                    // A diverging lens has a focal length and a back focal length below 0. A flange distance has not, and 0 is
                    // no length of any of them.
                    if !q.2 && q.1 == Dim::Len && (v == 0. || (q.0 == "flange distance" && v < 0.)) {
                        return Err(format!("\"{c}\": a {} is above 0{}", q.0, if q.0 == "flange distance" { "" } else { ", or below it for a diverging lens" }));
                    }
                    if q.2 && q.0 != "mirror tilt" && q.0 != "autocollimator reading" && v < 0. {
                        return Err(format!("\"{c}\": a {} is a size, 0 or more", q.0));
                    }
                    if prim.is_some() {
                        return Err("one measured value on a line: a second one is on its own line".into());
                    }
                    prim = Some((i, Val { v, u: 0., name: q.0.to_string(), dim: q.1, size: q.2 }, k, u));
                    return Ok(());
                }
            }
            Err(format!("\"{c}\" is not an input of measure: a measured quantity, uncertainty, nominal, tolerance, diameter, index, or a limit such as wedge <= 3 arcmin"))
        })();
        if let Err(m) = r {
            return Err(e(m));
        }
    }
    let Some((qi, mut val, k, unit)) = prim else { return Err(e("no measured value: focal length, back focal length, flange distance, wedge, runout, beam deviation, decentre, autocollimator reading, mirror tilt or goniometer angle".into())) };
    let Some((uv, rel, uu)) = unc else { return Err(e("every measured value needs its uncertainty: uncertainty 0.03 mm (or 2 %). It is never assumed".into())) };
    val.u = if rel {
        if uu != "%" || uv >= 100. {
            return Err(e("a relative uncertainty is under 100 %".into()));
        }
        (val.v * uv / 100.).abs()
    } else {
        uv * unit_of(val.dim, &uu).ok_or_else(|| e(format!("the uncertainty's unit \"{uu}\" is not {}", dim_words(val.dim))))?
    };
    if rel && val.v == 0. {
        return Err(e("2 % of a reading of 0 is 0: type the uncertainty as a number and a unit".into()));
    }
    let q = QUANTITIES[qi];
    if (nominal.is_some() || tol.is_some()) && !q.3 {
        return Err(e(format!("nominal and tolerance are for focal length, back focal length, flange distance and goniometer angle; {} takes a limit: {} <= 3 {}", q.0, q.0, if q.1 == Dim::Len { "mm" } else { "arcmin" })));
    }
    if nominal.is_some() != tol.is_some() {
        return Err(e("nominal and tolerance go together: nominal 50 mm, tolerance 0.1 mm".into()));
    }
    let mut items = vec![];
    // What this measurement gives: (name, value, uncertainty, dim, size) for each quantity that a limit can name.
    let mut gives: Vec<Val> = vec![];
    let mut helps: Vec<String> = vec![];
    let p_what = format!("{} {} {} ± {} {}", val.name, shown(val.v, k), unit, shown(val.u, k), unit);
    helps.push(format!("{p_what}{}", if rel { format!(" ({} % of the reading)", fmt(uv)) } else { String::new() }));
    // Derived quantities.
    let arcmin = std::f64::consts::PI / 10_800.;
    let n = index;
    let mut wedge: Option<(f64, f64)> = None;
    let mut dev_from_wedge = |w: (f64, f64), helps: &mut Vec<String>, gives: &mut Vec<Val>| -> Result<(), String> {
        if let Some(n) = n {
            if w.0.abs() > 5f64.to_radians() {
                helps.push(format!("the wedge of {} deg is over 5 deg: the thin-wedge beam deviation (n - 1) x wedge is not worked out", fmt(w.0.to_degrees())));
                return Ok(());
            }
            let un = index_u.unwrap_or(0.);
            let d = (n - 1.) * w.0;
            let ud = ((n - 1.) * w.1).hypot(w.0 * un);
            helps.push(format!("beam deviation of a thin wedge = (n - 1) x wedge = ({} - 1) x {} arcmin = {} arcmin ± {} arcmin{}", fmt(n), shown(w.0, arcmin), shown(d, arcmin), shown(ud, arcmin), if index_u.is_some() { String::new() } else { " (the index is taken as exact: no index uncertainty typed)".to_string() }));
            gives.push(Val { v: d, u: ud, name: "beam deviation".into(), dim: Dim::Ang, size: true });
        }
        Ok(())
    };
    match val.name.as_str() {
        "autocollimator reading" => {
            if let Some(beam) = shows_beam {
                let (t, ut) = if beam { (val.v / 2., val.u / 2.) } else { (val.v, val.u) };
                let how = if beam { "reading / 2" } else { "reading" };
                let why = if beam { "the reading is the angle of the beam, which turns by twice the tilt of a plane mirror; its uncertainty is halved too" } else { "the instrument shows the tilt of the mirror, as typed" };
                helps.push(format!("mirror tilt = {how} = {} {unit} ± {} {unit} ({why})", shown(t, k), shown(ut, k)));
                gives.push(Val { v: t, u: ut, name: "mirror tilt".into(), dim: Dim::Ang, size: true });
            }
            gives.push(Val { v: val.v, u: val.u, name: val.name.clone(), dim: val.dim, size: true });
        }
        "runout" => {
            let Some((d, dk, du)) = diam.clone() else { return Err(e("a runout needs the diameter it was read on: diameter 25 mm. It is never assumed".into())) };
            let (ud, note) = match diam_u {
                Some((u, _)) => (u, String::new()),
                None => (0., " (the diameter is taken as exact: no diameter uncertainty typed)".to_string()),
            };
            if val.v == 0. {
                helps.push("a runout of exactly 0 is not used: an instrument that did not turn reads 0 as well".into());
            } else {
                let w = val.v.abs() / d;
                let uw = w * ((val.u / val.v).powi(2) + (ud / d).powi(2)).sqrt();
                helps.push(format!("wedge = runout / diameter = {} {unit} / {} {du} = {} mrad = {} arcmin ± {} arcmin{note}", shown(val.v.abs(), k), shown(d, dk), fmt(w * 1e3), shown(w, arcmin), shown(uw, arcmin)));
                wedge = Some((w, uw));
                gives.push(Val { v: w, u: uw, name: "wedge".into(), dim: Dim::Ang, size: true });
            }
            gives.push(Val { v: val.v, u: val.u, name: val.name.clone(), dim: val.dim, size: true });
        }
        "wedge" => {
            wedge = Some((val.v, val.u));
            gives.push(Val { v: val.v, u: val.u, name: val.name.clone(), dim: val.dim, size: true });
        }
        "beam deviation" => {
            gives.push(Val { v: val.v, u: val.u, name: val.name.clone(), dim: val.dim, size: true });
            if let Some(n) = n {
                let un = index_u.unwrap_or(0.);
                let w = val.v / (n - 1.);
                let uw = ((val.u / (n - 1.)).powi(2) + (val.v * un / (n - 1.).powi(2)).powi(2)).sqrt();
                helps.push(format!("wedge = deviation / (n - 1) = {} arcmin / {} = {} arcmin ± {} arcmin (thin wedge{})", shown(val.v, arcmin), fmt(n - 1.), shown(w, arcmin), shown(uw, arcmin), if index_u.is_some() { "" } else { "; the index is taken as exact" }));
                if w.abs() <= 5f64.to_radians() {
                    gives.push(Val { v: w, u: uw, name: "wedge".into(), dim: Dim::Ang, size: true });
                } else {
                    helps.push("the wedge that follows is over 5 deg: the thin-wedge form is not used".into());
                }
            }
        }
        _ => gives.push(Val { v: val.v, u: val.u, name: val.name.clone(), dim: val.dim, size: val.size }),
    }
    if shows_beam.is_some() && val.name != "autocollimator reading" {
        return Err(e("\"reading is\" is for an autocollimator reading".into()));
    }
    // The tilt behind a reading is not known until it is said what the instrument shows.
    let unsaid = |name: &str| name == "mirror tilt" && val.name == "autocollimator reading" && shows_beam.is_none();
    if val.name != "runout" && (diam.is_some() || diam_u.is_some()) {
        return Err(e("a diameter is for a runout: runout 0.008 mm, diameter 25 mm".into()));
    }
    if n.is_some() && !["wedge", "runout", "beam deviation"].contains(&val.name.as_str()) {
        return Err(e("an index is for a wedge, a runout or a beam deviation".into()));
    }
    if index_u.is_some() && n.is_none() {
        return Err(e("an index uncertainty needs the index".into()));
    }
    if let Some(w) = wedge {
        if val.name != "beam deviation" {
            dev_from_wedge(w, &mut helps, &mut gives)?;
        }
    }
    // Wedge from a measured wedge: the deviation (done above). A wedge from a deviation needs nothing else.
    for l in &lims {
        if !unsaid(&l.0) && !gives.iter().any(|g| g.name == l.0) {
            return Err(e(format!("\"{}\": this measurement does not give a {}{}", l.5, l.0, if l.0 == "beam deviation" { " (it needs the index: index 1.5168)" } else if l.0 == "wedge" || l.0 == "runout" { " (a wedge comes from a wedge, a runout with its diameter, or a beam deviation with its index)" } else { "" })));
        }
    }
    if lims.is_empty() && nominal.is_none() {
        return Err(e("the spec is missing: nominal and tolerance, or a limit such as wedge <= 3 arcmin. It is never assumed".into()));
    }
    for h in helps {
        items.push(Item::tagged("INFO", "measured", V::Pass, h));
    }
    // The band.
    if let (Some((nv, _, nu)), Some((tv, _, tu))) = (&nominal, &tol) {
        let kn = unit_of(val.dim, nu).ok_or_else(|| e(format!("the nominal's unit \"{nu}\" is not {}", dim_words(val.dim))))?;
        let kt = unit_of(val.dim, tu).ok_or_else(|| e(format!("the tolerance's unit \"{tu}\" is not {}", dim_words(val.dim))))?;
        let (nb, tb) = (nv * kn, tv * kt);
        let (lo, hi) = (nb - tb, nb + tb);
        let (dl, dh) = (val.v - lo, hi - val.v);
        let scale = val.v.abs().max(lo.abs()).max(hi.abs()).max(val.u);
        let (vl, vh) = (side(dl, val.u, scale), side(dh, val.u, scale));
        let v = if vl == V::Fail || vh == V::Fail { V::Fail } else if vl == V::NotChecked || vh == V::NotChecked { V::NotChecked } else { V::Pass };
        let what = format!("{} within {} ± {} {}", val.name, fmt(nv * kn / k), fmt(tb / k), unit);
        let head = format!("{} {} ± {} {unit} against {} .. {} {unit} ({} .. {} {unit})", shown(val.v, k), unit, shown(val.u, k), shown(lo, k), shown(hi, k), shown(lo, k), shown(hi, k));
        let _ = head;
        let (m_pass, m_fail) = (dl.min(dh) - val.u, dl.min(dh) + val.u);
        let body = format!("{} {unit} ± {} {unit}, band {} .. {} {unit}: {} {unit} above the lower end, {} {unit} below the upper end", shown(val.v, k), shown(val.u, k), shown(lo, k), shown(hi, k), shown(dl, k), shown(dh, k));
        items.push(match v {
            V::Pass => Item::new(&what, V::Pass, format!("{body}; margin {} {unit} after the uncertainty", shown(m_pass, k))),
            V::Fail => Item::new(&what, V::Fail, format!("{body}; the whole interval is outside one end (margin {} {unit} at the best end of the uncertainty)", shown(m_fail, k))),
            V::NotChecked => Item::nc(&what, format!("{body}: {}", if hi - lo < 2. * val.u { format!("the band is {} {unit} wide and the uncertainty ± {} {unit}: the value can never be shown to be inside", shown(hi - lo, k), shown(val.u, k)) } else { format!("the value is nearer to an end of the band than the uncertainty ± {} {unit}", shown(val.u, k)) })),
        });
    }
    for l in &lims {
        if unsaid(&l.0) {
            let what = format!("{} {} {} {}", l.0, l.1.sign(), fmt(l.2 / l.3), l.4);
            // Both readings of the number, half of it and all of it, may give one answer: then it does not matter which it is.
            let (half, full) = (val.v.abs() / 2., val.v.abs());
            let on = |m: f64, u: f64| side(if l.1 == Op::Le { l.2 - m } else { m - l.2 }, u, m.max(l.2.abs()).max(u));
            let (a, b) = (on(half, val.u / 2.), on(full, val.u));
            if a == b && a != V::NotChecked && full > 0. {
                let text = format!("{} {unit} ± {} {unit} when the instrument shows the angle of the beam, and {} {unit} ± {} {unit} when it shows the tilt of the mirror: both are {} the limit, so it does not matter that the line does not say which", shown(half, k), shown(val.u / 2., k), shown(full, k), shown(val.u, k), if a == V::Pass { "inside" } else { "outside" });
                items.push(Item::new(&what, a, text));
                continue;
            }
            items.push(Item::nc(&what, format!("the tilt is {} {unit} when the instrument shows the angle of the beam, and {} {unit} when it shows the tilt of the mirror. Say which: reading is beam angle, or reading is mirror tilt", shown((val.v / 2.).abs(), k), shown(val.v.abs(), k))));
            continue;
        }
        let g = gives.iter().find(|g| g.name == l.0).ok_or_else(|| e("internal: a limit without its value".into()))?;
        let lk = l.3;
        let m = if g.size { g.v.abs() } else { g.v };
        let d = if l.1 == Op::Le { l.2 - m } else { m - l.2 };
        let scale = m.abs().max(l.2.abs()).max(g.u);
        let unit_l = &l.4;
        let what = format!("{} {} {} {}", l.0, l.1.sign(), fmt(l.2 / lk), unit_l);
        let body = format!("{}{} {unit_l} ± {} {unit_l}", if g.size && g.v < 0. { "size of " } else { "" }, shown(m, lk), shown(g.u, lk));
        let tag = if g.size && g.v == 0. {
            V::NotChecked
        } else {
            side(d, g.u, scale)
        };
        items.push(match tag {
            V::Pass => Item::new(&what, V::Pass, format!("{body}: {} {unit_l} inside the limit, {} {unit_l} to spare after the uncertainty", shown(d, lk), shown(d - g.u, lk))),
            V::Fail => Item::new(&what, V::Fail, format!("{body}: {} {unit_l} outside the limit, and {} {unit_l} outside even at the best end of the uncertainty", shown(-d, lk), shown(-(d + g.u), lk))),
            V::NotChecked => {
                if g.size && g.v == 0. {
                    Item::nc(&what, format!("{body}: a reading of exactly 0 is not used (an instrument that did not move or did not read gives 0); the least it can show is its uncertainty"))
                } else {
                    Item::nc(&what, format!("{body}: the value is {} {unit_l} {} the limit, nearer than the uncertainty ± {} {unit_l}", shown(d.abs(), lk), if d >= 0. { "inside" } else { "outside" }, shown(g.u, lk)))
                }
            }
        });
    }
    Ok(items)
}
