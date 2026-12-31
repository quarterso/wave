//! `wave zmx LENS.zmx`: a Zemax sequential lens file, read and traced. Layout, spot diagrams, ray fans, first order data and a
//! tolerance run. The rays are those of `wave rays`.
//!
//! What is read: standard surfaces (sphere, conic, flat, mirror), even aspheres, tilted planes and coordinate breaks (see `tilt`), a stop, the wavelengths, field angles, object
//! heights or paraxial image heights, vignetting factors, and the apertures ENPD, FNUM (image space), OBNA (numerical aperture) and FLOA. Anything else that changes a number is named, and no
//! number that depends on it is shown: a surface or a glass stops everything, an aperture or a field stops the rays and leaves the
//! first order data.
//!
//! Semi-diameters of the file are drawn and do not stop rays, unless the surface has a circular or floating aperture.

use std::collections::{BTreeMap, BTreeSet};

use super::cmd::*;
use super::rays::*;
use super::tab;
use super::tolerate::{self, Widths};
use super::zaber;
use super::zdesign;
use super::zwave::{self, Front, Sphere};
use super::{fmt, number_and_unit, unit, Dim, Outcome};

pub mod editor;
mod tilted;

pub const HELP: &str = "\
wave zmx: open a Zemax sequential lens file (.zmx), trace it, and run tolerances

usage:
  wave zmx LENS.zmx [, CELL, CELL ...] [--index INDEX.csv] [--catalog GLASS.agf] [--save-lens LENS.csv] [--save-index INDEX.csv]
           [--save-zmx NEW.zmx] [--to picture.svg] [--json]

Shows the surfaces, focal length, back focus, f-number, pupils, spot size and distortion at each field, the wavefront error and
Strehl ratio at the first wavelength, and the diffraction MTF of all wavelengths. --to draws the layout with rays, a spot diagram
for each field, the ray fans, the wavefront fans and the MTF curves (a new file only).
cells, all of them left out if you like:
  focus as drawn        the image plane of the file (when not typed). Also: focus paraxial, focus best
  spot rms <= 20 um     a limit on the rms spot radius at each field
  mtf 50 lp/mm >= 0.3   a limit on the diffraction MTF at each field, tangential and sagittal. Can be given at several frequencies
  strehl >= 0.8         a limit on the Strehl ratio at each field
  wavefront rms <= 0.07 waves
  distortion <= 2 %     a limit on the size of the chief ray distortion at each field
  ee80 <= 12 um         a limit on the radius that holds 80 % of the rays of each field
  relative illumination >= 50 %
  radius 0.2 %          tolerances, one width for each kind: also radius 0.05 mm, thickness 0.05 mm, tilt 2 arcmin,
                        decenter 30 um, wedge 1 arcmin, index 0.001
  yield >= 90 %         with spot rms <= and tolerances: the share of random lenses inside the limit
  compensate focus      each random lens is refocused
  trials 500, seed 1    used when not typed; both are printed
  aim stop              for a lens with tilts or decentres: the beam of each field is moved so that its middle passes the
                        middle of the stop. Done without being asked when the file has ray aiming on
  target focal length 100 mm within 0.1 mm, vary radius 1 30 .. 90 mm, keep total track <= 120 mm
                        optimization, with the words of wave optimize (see: wave optimize --help). Everything shown is then the
                        changed lens, and --save-zmx writes it as a .zmx file
INDEX.csv   glass,wavelength_nm,index: for a glass that is not built in, or to use your own numbers.
GLASS.agf   a glass catalog of a glass maker (AGF file): the Schott and Sellmeier 1 formulas are read.
--save-lens and --save-index write the two tables that wave rays, optimize, tolerate, ghosts and configs read. New files only.
Built in: N-BK7, N-K5, N-BAK4, F2, N-F2, N-SF5, N-SF11, fused silica (SILICA, F_SILICA) and CAF2.
Coordinate breaks and tilted planes are read: fold mirrors, tilted windows, decentred lenses. Then the focal lengths are given
across x and y from rays close to the axis ray, and the layout is drawn as it is folded. Seidel sums, distortion, tolerances, tables
and optimization are not worked out for such a lens, and the answer says so.
Not read: any surface but a standard one, an even asphere, a tilted plane or a coordinate break, tilts written with a surface
itself (SCBD), model glasses, a vignetting angle, real image height fields, curved or tilted image surfaces (put a coordinate break
before the image instead), fields off the y axis and several configurations. Each is named when the file has it.

exit codes: 0 worked out (and the limits hold), 2 a file or line that cannot be read, 3 a limit failed, 5 something is not checked
";

/// Sellmeier numbers of the glass makers' data sheets and, for silica and calcium fluoride, of Malitson: B1 B2 B3, C1 C2 C3 in um^2.
fn sellmeier(name: &str) -> Option<([f64; 3], [f64; 3])> {
    Some(match name {
        "N-BK7" => ([1.03961212, 0.231792344, 1.01046945], [0.00600069867, 0.0200179144, 103.560653]),
        "N-K5" => ([1.08511833, 0.199562005, 0.930511663], [0.00661099503, 0.024110866, 111.982777]),
        "N-BAK4" => ([1.28834642, 0.132817724, 0.945395373], [0.00779980626, 0.0315631177, 105.965875]),
        "F2" => ([1.34533359, 0.209073176, 0.937357162], [0.00997743871, 0.0470450767, 111.886764]),
        "N-F2" => ([1.39757037, 0.159201403, 1.2686543], [0.00995906143, 0.0546931752, 119.248346]),
        "N-SF5" => ([1.52481889, 0.187085527, 1.42729015], [0.011254756, 0.0588995392, 129.141675]),
        "N-SF11" => ([1.73759695, 0.313747346, 1.89878101], [0.013188707, 0.0623068142, 155.23629]),
        "SILICA" | "F_SILICA" => ([0.6961663, 0.4079426, 0.8974794], [0.0684043 * 0.0684043, 0.1162414 * 0.1162414, 9.896161 * 9.896161]),
        "CAF2" => ([0.5675888, 0.4710914, 3.8484723], [0.050263605 * 0.050263605, 0.1003909 * 0.1003909, 34.64904 * 34.64904]),
        _ => return None,
    })
}

/// The index of a built-in glass against air, at a wavelength in nm from 365 to 2300.
fn catalogue(name: &str, nm: f64) -> Option<f64> {
    let (b, c) = sellmeier(name)?;
    if !(365. ..=2300.).contains(&nm) {
        return None;
    }
    let l2 = (nm / 1000.) * (nm / 1000.);
    Some((1. + (0..3).map(|i| b[i] * l2 / (l2 - c[i])).sum::<f64>()).sqrt())
}

/// One surface as the file has it, in the units of the file.
#[derive(Default)]
struct Raw {
    kind: String,
    curv: f64,
    conic: f64,
    disz: f64,
    glass: Option<String>,
    diam: f64,
    /// The outer radius of a circular aperture, and whether the aperture floats at the semi-diameter.
    clap: Option<f64>,
    float: bool,
    stop: bool,
    /// PARM 1 to 8: of an even asphere the factors of r^2, r^4 and so on; of a coordinate break and a tilted plane see `tilted`.
    parm: [f64; 8],
}

#[derive(Default)]
struct File {
    surfs: Vec<Raw>,
    /// mm in one unit of the file.
    unit: f64,
    enpd: Option<f64>,
    fnum: Option<f64>,
    obna: Option<f64>,
    floa: bool,
    /// The kind of field, the number of fields and of wavelengths.
    field_type: i64,
    fields: usize,
    waves_used: usize,
    xfln: Vec<f64>,
    yfln: Vec<f64>,
    waves: BTreeMap<usize, (f64, f64)>,
    primary: usize,
    /// What stops every number, and what stops the rays only.
    lens_bad: Vec<String>,
    ray_bad: Vec<String>,
    /// VDXN, VDYN, VCXN, VCYN: one number for each field.
    vig: [Vec<f64>; 4],
    /// Whether something is tilted or decentred, and whether the file may ask for ray aiming.
    tilted: bool,
    aim: bool,
    unread: BTreeSet<String>,
    notes: Vec<String>,
}

fn number(word: Option<&&str>, line: usize, what: &str) -> Result<f64, String> {
    word.and_then(|w| w.parse::<f64>().ok()).filter(|v| v.is_finite()).ok_or_else(|| format!("line {line}: {what} needs a number"))
}

fn numbers(words: &[&str], line: usize, what: &str) -> Result<Vec<f64>, String> {
    words.iter().map(|w| number(Some(w), line, what)).collect()
}

fn read(text: &str) -> Result<File, String> {
    let mut f = File { unit: 1., primary: 1, ..File::default() };
    let mut inside = false;
    let (mut unit_seen, mut field_seen) = (false, false);
    for (n, full) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let n = n + 1;
        let w: Vec<&str> = full.split_whitespace().collect();
        let Some(key) = w.first().copied() else { continue };
        let rest = &w[1..];
        if key == "SURF" {
            if rest.first().and_then(|x| x.parse::<usize>().ok()) != Some(f.surfs.len()) {
                return Err(format!("line {n}: the surfaces are not numbered in order from 0"));
            }
            f.surfs.push(Raw { kind: "STANDARD".into(), ..Raw::default() });
            inside = true;
            continue;
        }
        if inside && full.starts_with([' ', '\t']) {
            let at = f.surfs.len() - 1;
            let Some(s) = f.surfs.last_mut() else { continue };
            match key {
                "TYPE" => s.kind = rest.first().map_or(String::new(), |x| x.to_uppercase()),
                "CURV" => s.curv = number(rest.first(), n, "CURV")?,
                "CONI" => s.conic = number(rest.first(), n, "CONI")?,
                "DISZ" => {
                    s.disz = if rest.first().is_some_and(|x| x.eq_ignore_ascii_case("INFINITY")) { f64::INFINITY } else { number(rest.first(), n, "DISZ")? };
                }
                "GLAS" => s.glass = rest.first().map(|x| x.to_uppercase()),
                "DIAM" => s.diam = number(rest.first(), n, "DIAM")?,
                "STOP" => s.stop = true,
                "FLAP" => s.float = true,
                "CLAP" => {
                    let v = numbers(rest.get(..2).unwrap_or(rest), n, "CLAP")?;
                    match v.as_slice() {
                        [inner, outer] if *inner == 0. && *outer > 0. => s.clap = Some(*outer),
                        _ => f.lens_bad.push(format!("surface {at}: a central obstruction or an aperture without a size (CLAP)")),
                    }
                }
                "OBSC" | "SQAP" | "SQOB" | "ELAP" | "ELOB" | "OBDC" | "SPIN" | "UDAD" => f.lens_bad.push(format!("surface {at}: the aperture {key}")),
                "SCBD" => {
                    // The first number is the order of the moves.
                    if rest.iter().skip(1).any(|x| x.parse::<f64>().is_ok_and(|v| v != 0.)) {
                        f.lens_bad.push(format!("surface {at}: a tilted or decentred surface (SCBD)"));
                    }
                }
                // Words that do not change where a ray goes.
                "COMM" | "HIDE" | "MIRR" | "SLAB" | "POPS" | "COAT" | "MEMA" | "PZUP" | "PIKU" | "XDAT" | "TCE" => {}
                "PARM" => {
                    let k = number(rest.first(), n, "PARM")?;
                    let v = number(rest.get(1), n, "PARM")?;
                    if (1. ..=8.).contains(&k) {
                        s.parm[k as usize - 1] = v;
                    }
                }
                _ => {
                    f.unread.insert(key.to_string());
                }
            }
            continue;
        }
        inside = false;
        match key {
            "MODE" => {
                if !rest.first().is_some_and(|x| x.eq_ignore_ascii_case("SEQ")) {
                    f.lens_bad.push("the file is not a sequential lens (MODE)".into());
                }
            }
            "UNIT" => {
                unit_seen = true;
                f.unit = match rest.first().map(|x| x.to_uppercase()).as_deref() {
                    Some("MM") => 1.,
                    Some("CM") => 10.,
                    Some("IN") => 25.4,
                    Some("METER" | "M") => 1000.,
                    _ => return Err(format!("line {n}: the unit of the lens is not MM, CM, IN or METER")),
                };
            }
            "ENPD" => f.enpd = Some(number(rest.first(), n, "ENPD")?),
            "FNUM" | "OBNA" => {
                if rest.get(1).is_some_and(|x| x.parse::<f64>().is_ok_and(|v| v != 0.)) {
                    f.ray_bad.push(format!("the aperture type of this {key} line (paraxial f-number or object cone angle)"));
                } else if key == "FNUM" {
                    f.fnum = Some(number(rest.first(), n, key)?);
                } else {
                    f.obna = Some(number(rest.first(), n, key)?);
                }
            }
            "FLOA" => f.floa = true,
            "FTYP" => {
                let v = numbers(rest, n, "FTYP")?;
                if v.len() < 4 {
                    return Err(format!("line {n}: FTYP needs the field type and the numbers of fields and wavelengths"));
                }
                field_seen = true;
                f.field_type = v[0] as i64;
                f.fields = v[2] as usize;
                f.waves_used = v[3] as usize;
            }
            "XFLN" => f.xfln = numbers(rest, n, "XFLN")?,
            "YFLN" => f.yfln = numbers(rest, n, "YFLN")?,
            "VDXN" => f.vig[0] = numbers(rest, n, key)?,
            "VDYN" => f.vig[1] = numbers(rest, n, key)?,
            "VCXN" => f.vig[2] = numbers(rest, n, key)?,
            "VCYN" => f.vig[3] = numbers(rest, n, key)?,
            "VANN" => {
                if numbers(rest, n, key)?.iter().take(f.fields.max(1)).any(|v| *v != 0.) {
                    f.ray_bad.push("a vignetting angle (VANN)".into());
                }
            }
            "WAVM" => {
                let v = numbers(rest.get(..3).unwrap_or(rest), n, "WAVM")?;
                if v.len() < 3 {
                    return Err(format!("line {n}: WAVM needs a number, a wavelength and a weight"));
                }
                f.waves.insert(v[0] as usize, (v[1], v[2]));
            }
            "PWAV" => f.primary = number(rest.first(), n, "PWAV")? as usize,
            "MNUM" => {
                if rest.first().is_some_and(|x| x.parse::<usize>().is_ok_and(|v| v > 1)) {
                    f.lens_bad.push("several configurations (MNUM): which one the numbers are for is not read".into());
                }
            }
            "RAIM" => {
                if rest.get(1).is_some_and(|x| x.parse::<f64>().is_ok_and(|v| v != 0.)) {
                    f.aim = true;
                }
            }
            _ => {}
        }
    }
    if f.surfs.len() < 3 {
        return Err("this is not a Zemax sequential lens: it needs an object, at least one surface and an image (SURF lines)".into());
    }
    if !unit_seen {
        f.lens_bad.push("no unit of the lens (UNIT)".into());
    }
    if !field_seen {
        f.ray_bad.push("no field type (FTYP)".into());
    }
    let last = f.surfs.len() - 1;
    for (i, s) in f.surfs.iter().enumerate() {
        match s.kind.as_str() {
            "STANDARD" => {}
            "EVENASPH" if s.parm[0] == 0. => {}
            "EVENASPH" => f.lens_bad.push(format!("surface {i}: an even asphere with an r^2 term (PARM 1)")),
            "COORDBRK" => {
                if i == 0 || i == last {
                    f.lens_bad.push(format!("surface {i}: the object or the image is a coordinate break (COORDBRK)"));
                }
                if s.glass.is_some() || s.clap.is_some() {
                    f.lens_bad.push(format!("surface {i}: a glass or an aperture on a coordinate break (COORDBRK)"));
                }
                if s.stop {
                    f.ray_bad.push(format!("surface {i}: a stop on a coordinate break"));
                }
                if let Some(turn) = tilted::turn(s, 1.) {
                    f.tilted = true;
                    if turn.backwards() {
                        f.lens_bad.push(format!("surface {i}: a coordinate break that turns the axes by more than 90 deg"));
                    }
                }
            }
            "TILTSURF" => {
                if s.curv != 0. || s.conic != 0. {
                    f.lens_bad.push(format!("surface {i}: a tilted plane with a curvature"));
                }
                f.tilted |= tilted::slant(s).is_some();
            }
            other => f.lens_bad.push(format!("surface {i}: the surface type {other}")),
        }
        if i > 0 && i < last && !s.disz.is_finite() {
            f.lens_bad.push(format!("surface {i}: an infinite thickness inside the lens"));
        }
    }
    if f.surfs[0].glass.is_some() {
        f.lens_bad.push("a glass at the object".into());
    }
    if f.surfs[last].curv != 0. || (f.surfs[last].kind != "STANDARD" && f.surfs[last].parm != [0.; 8]) {
        f.ray_bad.push("a curved or tilted image surface".into());
    }
    if f.surfs[0].disz.is_finite() && f.surfs[0].kind != "STANDARD" && f.surfs[0].parm != [0.; 8] {
        f.ray_bad.push("a curved or tilted object surface".into());
    }
    if f.aim && !f.tilted {
        f.notes.push("The file may ask for ray aiming. Rays here are aimed at the paraxial entrance pupil.".into());
    }
    Ok(f)
}

/// The index of each glass at each wavelength: from the table of the person first, then from the built-in ones.
fn glasses(f: &File, waves: &[f64], own: Option<&str>, agf: &BTreeMap<String, Glass>) -> Result<(Index, Vec<String>), String> {
    let mut table = Index::new();
    if let Some(path) = own {
        let t = read_text(path).and_then(|x| tab::read(path, &x))?;
        if t.head != ["glass", "wavelength_nm", "index"] {
            return Err(format!("{path}: the heading is glass,wavelength_nm,index"));
        }
        if t.dropped {
            return Err(format!("{path}: the last line has no line end, so the file may be cut"));
        }
        for (n, row) in &t.rows {
            let (w, v) = (tab::num(path, *n, "wavelength", &row[1])?, tab::num(path, *n, "index", &row[2])?);
            if !(w > 0.) || !(1. ..=5.).contains(&v) {
                return Err(format!("{path}: line {n}: a wavelength above 0 nm and an index from 1 to 5"));
            }
            let list = table.entry(row[0].to_uppercase()).or_default();
            if list.iter().any(|p| (p.0 - w).abs() <= 1e-3) {
                return Err(format!("{path}: line {n}: this glass and wavelength is there twice"));
            }
            list.push((w, v));
        }
    }
    let mut out = Index::new();
    let mut unknown = vec![];
    let used: BTreeSet<&String> = f.surfs.iter().filter_map(|s| s.glass.as_ref()).filter(|g| *g != "MIRROR").collect();
    for g in used {
        let mut list = vec![];
        for w in waves {
            let n = match table.get(g) {
                Some(rows) => rows.iter().find(|p| (p.0 - w).abs() <= 1e-3).map(|p| p.1),
                None => match agf.get(g) {
                    Some(glass) => glass.at(*w),
                    None => catalogue(g, *w),
                },
            };
            match n {
                Some(n) => list.push((*w, n)),
                None => {
                    unknown.push(if g == "___BLANK" { "a model glass (___BLANK)".to_string() } else { format!("the glass {g} is not known at {} nm; give it with --index", fmt(*w)) });
                    break;
                }
            }
        }
        out.insert(g.clone(), list);
    }
    Ok((out, unknown))
}

/// One glass of an AGF catalog.
#[derive(Clone, Debug, Default)]
struct Glass {
    formula: u32,
    c: Vec<f64>,
    /// The range of the formula in um.
    range: Option<(f64, f64)>,
}

impl Glass {
    /// The index at a wavelength in nm: formula 1 is Schott's polynomial, 2 is Sellmeier 1. None outside the range.
    fn at(&self, nm: f64) -> Option<f64> {
        let l = nm / 1000.;
        let l2 = l * l;
        if self.range.is_some_and(|(a, b)| l < a || l > b) {
            return None;
        }
        let c = |i: usize| self.c.get(i).copied();
        let n2 = match self.formula {
            1 => c(0)? + c(1)? * l2 + c(2)? / l2 + c(3)? / l2.powi(2) + c(4)? / l2.powi(3) + c(5)? / l2.powi(4),
            2 => 1. + c(0)? * l2 / (l2 - c(1)?) + c(2)? * l2 / (l2 - c(3)?) + c(4)? * l2 / (l2 - c(5)?),
            _ => return None,
        };
        (1. ..=25.).contains(&n2).then(|| n2.sqrt())
    }
}

/// The NM, CD and LD lines of an AGF glass catalog.
fn agf(text: &str) -> Result<BTreeMap<String, Glass>, String> {
    let mut out = BTreeMap::new();
    let mut now: Option<(String, Glass)> = None;
    for (n, line) in text.trim_start_matches('\u{feff}').lines().enumerate() {
        let n = n + 1;
        let w: Vec<&str> = line.split_whitespace().collect();
        match w.first().copied() {
            Some("NM") => {
                if let Some((name, g)) = now.take() {
                    out.insert(name, g);
                }
                let name = w.get(1).ok_or_else(|| format!("line {n}: NM without a name"))?.to_uppercase();
                let formula = number(w.get(2), n, "NM")? as u32;
                now = Some((name, Glass { formula, ..Glass::default() }));
            }
            Some("CD") => {
                if let Some((_, g)) = now.as_mut() {
                    g.c = numbers(&w[1..], n, "CD")?;
                }
            }
            Some("LD") => {
                if let Some((_, g)) = now.as_mut() {
                    g.range = Some((number(w.get(1), n, "LD")?, number(w.get(2), n, "LD")?));
                }
            }
            _ => {}
        }
    }
    if let Some((name, g)) = now {
        out.insert(name, g);
    }
    if out.is_empty() {
        return Err("no glass in this file: an AGF catalog has NM and CD lines".into());
    }
    Ok(out)
}

/// What the cells of the line ask for.
struct Asked {
    /// (lp/mm, least MTF)
    mtf: Vec<(f64, f64)>,
    strehl: Option<f64>,
    wavefront: Option<f64>,
    distortion: Option<f64>,
    /// The radius that holds 80 % of the rays, in mm.
    ee80: Option<f64>,
    /// The least relative illumination, 0 to 1.
    light: Option<f64>,
    focus: Focus,
    lim: Option<f64>,
    want: Option<f64>,
    widths: Widths,
    refocus: bool,
    /// Aim the middle of each beam at the middle of the stop.
    aim: bool,
    trials: usize,
    seed: u64,
    /// The cells of an optimization.
    design: Vec<String>,
}

fn asked(all: &[&str]) -> Result<Asked, String> {
    let (mut focus, mut lim, mut want, mut trials, mut seed, mut refocus) = (None, None, None, None, None, false);
    let mut widths = Widths::default();
    let mut aim = false;
    let (mut at_mtf, mut strehl, mut wavefront): (Vec<(f64, f64)>, Option<f64>, Option<f64>) = (vec![], None, None);
    let (mut distortion, mut ee80, mut light) = (None, None, None);
    let mut design = vec![];
    for cell in all {
        let low = cell.to_lowercase();
        if ["target ", "vary ", "keep "].iter().any(|w| low.starts_with(w)) {
            design.push(cell.to_string());
            continue;
        }
        let (word, tail) = low.split_once(' ').map_or((low.as_str(), ""), |(a, b)| (a, b.trim()));
        let wrong = || format!("\"{cell}\" is not read here; see: wave zmx --help");
        if low.contains(">=") || low.contains("<=") {
            let twice = match limit(cell) {
                Ok(l) if l.name.starts_with("mtf ") => {
                    let f = l.name.strip_prefix("mtf ").and_then(|t| t.strip_suffix("lp/mm")).and_then(|t| t.trim().parse::<f64>().ok()).filter(|f| *f > 0.);
                    match f {
                        Some(f) if l.op == Op::Ge && l.unit.is_empty() && (0. ..=1.).contains(&l.value) && at_mtf.len() < 6 => {
                            let again = at_mtf.iter().any(|x| x.0 == f);
                            at_mtf.push((f, l.value));
                            again
                        }
                        _ => return Err(wrong()),
                    }
                }
                Ok(l) if l.name == "strehl" && l.op == Op::Ge && l.unit.is_empty() && (0. ..=1.).contains(&l.value) => strehl.replace(l.value).is_some(),
                Ok(l) if l.name == "wavefront rms" && l.op == Op::Le && l.unit == "waves" && l.value >= 0. => wavefront.replace(l.value).is_some(),
                Ok(l) if l.name == "distortion" && l.op == Op::Le && l.unit == "%" && l.value >= 0. => distortion.replace(l.value).is_some(),
                Ok(l) if l.name == "ee80" && l.op == Op::Le => ee80.replace(mm(&format!("{} {}", l.value, l.unit)).filter(|v| *v > 0.).ok_or_else(wrong)?).is_some(),
                Ok(l) if l.name == "relative illumination" && l.op == Op::Ge && l.unit == "%" && (0. ..=100.).contains(&l.value) => light.replace(l.value / 100.).is_some(),
                Ok(l) if l.name == "yield" && l.op == Op::Ge && l.unit == "%" && l.value > 0. && l.value < 100. => want.replace(l.value / 100.).is_some(),
                _ => lim.replace(spot_limit(cell, &["spot rms"]).map_err(|_| wrong())?.1).is_some(),
            };
            if twice {
                return Err(format!("\"{cell}\": this limit is given twice"));
            }
            continue;
        }
        let size = || -> Result<(f64, String), String> { number_and_unit(tail).filter(|x| x.0 > 0.).ok_or_else(wrong) };
        let length = || -> Result<f64, String> { mm(tail).filter(|v| *v > 0.).ok_or_else(wrong) };
        let angle = || -> Result<f64, String> { degrees(tail).filter(|v| *v > 0.).map(f64::to_radians).ok_or_else(wrong) };
        let twice = match word {
            "focus" => {
                let v = match tail {
                    "as drawn" => Focus::Drawn,
                    "paraxial" => Focus::Paraxial,
                    "best" => Focus::Best,
                    _ => return Err(wrong()),
                };
                focus.replace(v).is_some()
            }
            "radius" => {
                let (v, u) = size()?;
                let v = if u == "%" {
                    (v, true)
                } else {
                    match unit(&u) {
                        Some((Dim::Length, k)) => (v * k, false),
                        _ => return Err(wrong()),
                    }
                };
                widths.radius.replace(v).is_some()
            }
            "thickness" => widths.thickness.replace(length()?).is_some(),
            "decenter" => widths.decenter.replace(length()?).is_some(),
            "tilt" => widths.tilt.replace(angle()?).is_some(),
            "wedge" => widths.wedge.replace(angle()?).is_some(),
            "index" => {
                let (v, u) = size()?;
                if !u.is_empty() {
                    return Err(wrong());
                }
                widths.index.replace(v).is_some()
            }
            "trials" => trials.replace(tail.parse::<usize>().ok().filter(|n| (100..=100_000).contains(n)).ok_or("trials is a whole number from 100 to 100000")?).is_some(),
            "seed" => seed.replace(tail.parse::<u64>().ok().ok_or("seed is a whole number")?).is_some(),
            "aim" if tail == "stop" => {
                aim = true;
                false
            }
            "compensate" if tail == "focus" => {
                refocus = true;
                false
            }
            _ => return Err(wrong()),
        };
        if twice {
            return Err(format!("\"{cell}\": {word} is given twice"));
        }
    }
    if want.is_some() && (lim.is_none() || !widths.any()) {
        return Err("yield >= needs spot rms <= a length and at least one tolerance, such as radius 0.2 %".into());
    }
    if !(widths.any() && want.is_some()) && (refocus || trials.is_some() || seed.is_some()) {
        return Err("compensate focus, trials and seed go with tolerances, spot rms <= and yield >=".into());
    }
    Ok(Asked { aim, design, mtf: at_mtf, strehl, wavefront, distortion, ee80, light, focus: focus.unwrap_or(Focus::Drawn), lim, want, widths, refocus, trials: trials.unwrap_or(500), seed: seed.unwrap_or(1) })
}

/// The lens for the rays. A surface without an aperture stops no ray.
fn system(f: &File, index: Index) -> Sys {
    let last = f.surfs.len() - 1;
    // What a coordinate break stands in: it has no glass of its own.
    let mut medium = "AIR".to_string();
    let surfs = (1..last)
        .map(|i| {
            let r = &f.surfs[i];
            if r.kind == "COORDBRK" {
                return Surf { name: i.to_string(), c: 0., k: 0., t: r.disz * f.unit, semi: 1e9, glass: medium.clone(), dn: 0., poses: vec![], asph: vec![], turn: tilted::turn(r, f.unit) };
            }
            let glass = r.glass.clone().unwrap_or_else(|| "AIR".into());
            if glass != "MIRROR" {
                medium.clone_from(&glass);
            }
            let semi = match r.clap {
                Some(v) => v * f.unit,
                None if r.float && r.diam > 0. => r.diam * f.unit,
                None => 1e9,
            };
            // A factor of r^(2i) in the units of the file is that factor times unit^(1 - 2i) in mm.
            let mut asph: Vec<f64> = if r.kind == "EVENASPH" { (1..8).map(|k| r.parm[k] * f.unit.powi(1 - 2 * (k as i32 + 1))).collect() } else { vec![] };
            while asph.last() == Some(&0.) {
                asph.pop();
            }
            Surf { name: i.to_string(), c: r.curv / f.unit, k: r.conic, t: r.disz * f.unit, semi, glass, dn: 0., poses: tilted::slant(r).into_iter().collect(), asph, turn: None }
        })
        .collect();
    Sys { surfs, index, tilted: f.tilted }
}

/// The entrance pupil diameter that the aperture of the file gives.
fn beam(f: &File, sys: &Sys, s: &Setup) -> Result<f64, String> {
    let ns = sys.indices(s.waves[0])?;
    let zp = pupil(sys, s)?;
    let given = [f.enpd.is_some(), f.fnum.is_some(), f.obna.is_some(), f.floa].iter().filter(|x| **x).count();
    if given != 1 {
        return Err("the file does not give one aperture that is read here: ENPD, FNUM, OBNA or FLOA".into());
    }
    let beam = if let Some(v) = f.enpd {
        v * f.unit
    } else if let Some(n) = f.fnum {
        sys.focal(&ns).ok_or("the f-number needs a focal length, and the lens has no power")?.abs() / n
    } else if let Some(na) = f.obna {
        let d = s.object.ok_or("a numerical aperture at the object (OBNA) needs an object at a finite distance")?;
        if !(na > 0. && na < 1.) {
            return Err("the numerical aperture at the object is not between 0 and 1".into());
        }
        2. * (d + zp) * na.asin().tan()
    } else {
        let semi = f.surfs[s.stop + 1].diam * f.unit;
        if !(semi > 0.) {
            return Err("the stop has no semi-diameter for the aperture to float by (FLOA)".into());
        }
        match s.object {
            None => {
                let (a, _) = sys.paraxial(&ns, 1., 0., s.stop + 1);
                2. * semi / a[s.stop].abs()
            }
            Some(d) => {
                let (a, _) = sys.paraxial(&ns, d, 1., s.stop + 1);
                2. * (d + zp) * semi / a[s.stop].abs()
            }
        }
    };
    if beam > 0. && beam.is_finite() {
        Ok(beam)
    } else {
        Err("the aperture of the file gives no beam diameter above 0".into())
    }
}

/// The fields as the trace takes them: degrees for an object at infinity, else heights in mm.
fn fields(f: &File, sys: &Sys, s: &Setup) -> Result<(Vec<f64>, Vec<(f64, [f64; 4])>), String> {
    let n = f.fields.max(1);
    if f.yfln.len() < n {
        return Err("the file has fewer field values (YFLN) than fields".into());
    }
    if f.xfln.iter().take(n).any(|v| *v != 0.) {
        return Err("a field off the y axis (XFLN) is not supported".into());
    }
    let zp = pupil(sys, s)?;
    let ns = sys.indices(s.waves[0])?;
    let (mut out, mut vig): (Vec<f64>, Vec<(f64, [f64; 4])>) = (vec![], vec![]);
    for (i, v) in f.yfln.iter().take(n).enumerate() {
        let factors: [f64; 4] = std::array::from_fn(|k| f.vig[k].get(i).copied().unwrap_or(0.));
        if factors[2] >= 1. || factors[3] >= 1. {
            return Err("a vignetting factor that leaves no pupil".into());
        }
        let v = match (f.field_type, s.object) {
            (0, _) if v.abs() >= 89. => return Err("a field angle of 89 deg or more is not supported".into()),
            (0, None) => *v,
            (0, Some(d)) => -(d + zp) * v.to_radians().tan(),
            (1, Some(_)) => v * f.unit,
            (1, None) => return Err("object height fields with an object at infinity".into()),
            (2, None) => (v * f.unit / sys.focal(&ns).ok_or("image height fields need a focal length")?).atan().to_degrees(),
            (2, Some(d)) => {
                // Paraxial: the image height over the object height is one over the slope that leaves for a slope of one from the axis.
                let (_, u) = sys.paraxial(&ns, d, 1., sys.surfs.len());
                let turned = if sys.surfs.iter().filter(|s| s.glass == "MIRROR").count() % 2 == 0 { 1. } else { -1. };
                v * f.unit * u * turned
            }
            _ => return Err("the field type real image height is not supported".into()),
        };
        if !out.iter().any(|x| (x - v).abs() < 1e-9) {
            out.push(v);
            if factors != [0.; 4] {
                vig.push((v, factors));
            }
        }
    }
    Ok((out, vig))
}

/// The ray through (px, py) of the pupil at the plane z0: x, y and the slopes there.
#[allow(clippy::too_many_arguments)]
pub(super) fn land(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, px: f64, py: f64, z0: f64) -> Result<[f64; 4], Lost> {
    let (zs, _) = sys.places();
    let (p, d) = launch(s, field, zp, px * s.beam / 2., py * s.beam / 2.);
    let (h, v) = sys.trace(ns, &zs, p, d)?;
    if v[2].abs() <= 1e-9 {
        return Err(Lost::Missed);
    }
    let (mx, my) = (v[0] / v[2], v[1] / v[2]);
    Ok([h[0] + (z0 - h[2]) * mx, h[1] + (z0 - h[2]) * my, mx, my])
}

/// The spot of one field: where each ray lands, its weight and its wavelength.
struct Cloud {
    hits: Hits,
    weight: Vec<f64>,
    wave: Vec<usize>,
}

impl Cloud {
    /// The weighted centroid, rms radius and farthest ray, after a move of the plane by dz.
    fn spot(&self, dz: f64) -> ((f64, f64), f64, f64) {
        let all: f64 = self.weight.iter().sum();
        let (mut x, mut y) = (0., 0.);
        for (h, w) in self.hits.at.iter().zip(&self.weight) {
            x += w * (h[0] + dz * h[2]) / all;
            y += w * (h[1] + dz * h[3]) / all;
        }
        let (mut sum, mut far) = (0_f64, 0_f64);
        for (h, w) in self.hits.at.iter().zip(&self.weight) {
            let r2 = (h[0] + dz * h[2] - x).powi(2) + (h[1] + dz * h[3] - y).powi(2);
            sum += w * r2 / all;
            far = far.max(r2.sqrt());
        }
        ((x, y), sum.sqrt(), far)
    }
}

/// All rays of one field, `across` in the pupil, at the plane z0.
fn cloud(sys: &Sys, s: &Setup, weights: &[f64], field: f64, z0: f64, across: usize) -> Result<Cloud, String> {
    let zp = pupil(sys, s)?;
    let half = (across - 1) as f64 / 2.;
    let mut out = Cloud { hits: Hits { at: vec![], blocked: 0, lost: None }, weight: vec![], wave: vec![] };
    for (k, w) in s.waves.iter().enumerate() {
        let ns = sys.indices(*w)?;
        for i in 0..across {
            for j in 0..across {
                let (px, py) = (i as f64 / half - 1., j as f64 / half - 1.);
                if px * px + py * py > 1. + 1e-12 {
                    continue;
                }
                match land(sys, s, &ns, zp, field, px, py, z0) {
                    Ok(h) => {
                        out.hits.at.push(h);
                        out.weight.push(weights[k]);
                        out.wave.push(k);
                    }
                    Err(Lost::Blocked) => out.hits.blocked += 1,
                    Err(e) => return Err(format!("at {} rays {}", field_name(s, field), e.word())),
                }
            }
        }
    }
    if out.hits.at.len() < 3 || !(out.weight.iter().sum::<f64>() > 0.) {
        return Err(format!("at {} fewer than 3 rays arrive", field_name(s, field)));
    }
    Ok(out)
}

/// The radius about the centroid that holds `share` of the light of the rays.
fn encircled(c: &Cloud, dz: f64, share: f64) -> f64 {
    let ((x, y), _, _) = c.spot(dz);
    let mut r: Vec<(f64, f64)> = c.hits.at.iter().zip(&c.weight).map(|(h, w)| (f64::hypot(h[0] + dz * h[2] - x, h[1] + dz * h[3] - y), *w)).collect();
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    let all: f64 = c.weight.iter().sum();
    let mut sum = 0_f64;
    for (radius, w) in &r {
        sum += w;
        if sum >= share * all {
            return *radius;
        }
    }
    r.last().map_or(0., |x| x.0)
}

/// The height of the paraxial chief ray at the plane z0.
pub(super) fn paraxial_height(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z0: f64) -> f64 {
    let u = match s.object {
        None => field.to_radians().tan(),
        Some(d) => -field / (d + zp),
    };
    let (ys, slope) = sys.paraxial(ns, -zp * u, u, sys.surfs.len());
    let zs = sys.places().0;
    ys[ys.len() - 1] + slope * (z0 - zs[zs.len() - 1])
}

/// Exit pupil: its place from the last surface and its diameter.
fn exit_pupil(sys: &Sys, s: &Setup, ns: &[f64], zp: f64) -> Option<(f64, f64)> {
    let n = sys.surfs.len();
    let (ys, u) = sys.paraxial(ns, -zp, 1., n);
    if u.abs() < 1e-12 {
        return None;
    }
    let at = -ys[n - 1] / u;
    let (y, slope) = match s.object {
        None => (s.beam / 2., 0.),
        Some(d) => (d * s.beam / 2. / (d + zp), s.beam / 2. / (d + zp)),
    };
    let (ys, u) = sys.paraxial(ns, y, slope, n);
    Some((at, 2. * (ys[n - 1] + u * at).abs()))
}

pub(super) const INK: [&str; 5] = ["#1f5fbf", "#15803d", "#b91c1c", "#7e22ce", "#c2410c"];

pub(super) fn text_at(x: f64, y: f64, words: &str) -> String {
    format!("<text x=\"{x:.1}\" y=\"{y:.1}\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#0f172a\">{words}</text>\n")
}

pub(super) fn box_at(x: f64, y: f64, w: f64, h: f64) -> String {
    format!("<rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{w:.1}\" height=\"{h:.1}\" fill=\"none\" stroke=\"#cbd5e1\"/>\n")
}

fn dot_at(x: f64, y: f64, colour: &str) -> String {
    format!("<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"1.2\" fill=\"{colour}\"/>\n")
}

/// The layout that is given (width, height, SVG), then a spot diagram for each field, then the tangential and sagittal ray fans, as one SVG.
#[allow(clippy::too_many_arguments)]
fn picture(sys: &Sys, s: &Setup, layout: (f64, f64, String), clouds: &[Cloud], waves_of: &[Option<(Sphere, Vec<Front>)>], weights: &[f64], shape: &(String, f64), z0: f64, dz: f64, upright: bool) -> Result<String, String> {
    let (lw, lh, layout) = layout;
    let wide = lw.max(1000.);
    let mut o = layout;
    let mut y = lh + 10.;
    let waves = s.waves.iter().enumerate().map(|(k, w)| format!("<tspan fill=\"{}\">{} nm</tspan>", INK[k % INK.len()], fmt(*w))).collect::<Vec<_>>().join("  ");
    // Spots, all on one scale.
    let reach = clouds.iter().map(|c| c.spot(dz).2).fold(0_f64, f64::max).max(1e-6);
    let airy = airy(sys, s);
    o += &text_at(20., y + 12., &format!("Spot diagrams about the centroid, each box {} um across.  {waves}", um(2. * reach * 1.1)));
    y += 20.;
    let side = 230.;
    for (i, c) in clouds.iter().enumerate() {
        let (x0, y0) = (20. + (i % 4) as f64 * (side + 12.), y + (i / 4) as f64 * (side + 30.));
        let ((mx, my), rms, _) = c.spot(dz);
        let k = side / 2. / (reach * 1.1);
        o += &box_at(x0, y0, side, side);
        if let Some(r) = airy.filter(|r| *r <= reach * 1.1) {
            o += &format!("<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"none\" stroke=\"#64748b\" stroke-dasharray=\"3 3\"/>\n", x0 + side / 2., y0 + side / 2., r * k);
        }
        // A fifth of the rays are enough to see, and keep the file small.
        for (h, w) in c.hits.at.iter().zip(&c.wave).step_by(5) {
            o += &dot_at(x0 + side / 2. + (h[0] + dz * h[2] - mx) * k, y0 + side / 2. - (h[1] + dz * h[3] - my) * k, INK[w % INK.len()]);
        }
        o += &text_at(x0, y0 + side + 16., &format!("{}: rms {} um", field_name(s, s.fields[i]), um(rms)));
    }
    y += clouds.len().div_ceil(4) as f64 * (side + 30.) + 10.;
    // Fans: the error against the chief ray of the first wavelength.
    let zp = pupil(sys, s)?;
    let primary = sys.indices(s.waves[0])?;
    let mut fans: Vec<[Vec<Vec<(f64, f64)>>; 2]> = vec![];
    let mut top = 1e-6_f64;
    for field in &s.fields {
        let chief = land(sys, s, &primary, zp, *field, 0., 0., z0 + dz).ok();
        let mut both: [Vec<Vec<(f64, f64)>>; 2] = [vec![], vec![]];
        for w in &s.waves {
            let ns = sys.indices(*w)?;
            for (axis, fan) in both.iter_mut().enumerate() {
                let mut line = vec![];
                for j in -20..=20 {
                    let p = f64::from(j) / 20.;
                    let (px, py) = if axis == 0 { (0., p) } else { (p, 0.) };
                    if let (Some(c), Ok(h)) = (chief, land(sys, s, &ns, zp, *field, px, py, z0 + dz)) {
                        let e = if axis == 0 { h[1] - c[1] } else { h[0] - c[0] };
                        top = top.max(e.abs());
                        line.push((p, e));
                    }
                }
                fan.push(line);
            }
        }
        fans.push(both);
    }
    let turned = if upright { "" } else { " The image is turned: only the error along y, and along x, is shown." };
    o += &text_at(20., y + 12., &format!("Ray fans: transverse error against the chief ray, +/- {} um, over the pupil from -1 to 1.{turned}  {waves}", um(top)));
    y += 20.;
    let (fw, fh) = (470., 160.);
    for (i, both) in fans.iter().enumerate() {
        for (axis, fan) in both.iter().enumerate() {
            let (x0, y0) = (20. + axis as f64 * (fw + 20.), y + i as f64 * (fh + 30.));
            o += &box_at(x0, y0, fw, fh);
            o += &format!("<path d=\"M{x0:.1} {:.1} H{:.1} M{:.1} {y0:.1} V{:.1}\" stroke=\"#94a3b8\" fill=\"none\"/>\n", y0 + fh / 2., x0 + fw, x0 + fw / 2., y0 + fh);
            for (k, line) in fan.iter().enumerate() {
                let pts = line.iter().map(|(p, e)| format!("{:.2},{:.2}", x0 + (p + 1.) / 2. * fw, y0 + fh / 2. - e / top * fh * 0.48)).collect::<Vec<_>>().join(" ");
                o += &format!("<polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>\n", INK[k % INK.len()]);
            }
            o += &text_at(x0, y0 + fh + 16., &format!("{}, {}", field_name(s, s.fields[i]), if axis == 0 { "tangential (y against py)" } else { "sagittal (x against px)" }));
        }
    }
    y += fans.len() as f64 * (fh + 30.) + 10.;
    y = front_pictures(&mut o, y, sys, s, waves_of, weights, zp, upright)? + 20.;
    o += &format!("<g transform=\"translate(0,{y:.1})\">\n{}</g>\n", shape.0);
    y += shape.1;
    Ok(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{wide:.0}\" height=\"{y:.0}\" viewBox=\"0 0 {wide:.0} {y:.0}\"><rect width=\"100%\" height=\"100%\" fill=\"#fff\"/>\n{o}</svg>\n"))
}

fn length_words(v: f64) -> String {
    if v.is_finite() {
        format!("{} mm", fmt(v))
    } else {
        "infinite".into()
    }
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (to, args) = take_to(args, ".svg")?;
    let (mut own, mut words, mut json, mut i) = (None, vec![], false, 0);
    let (mut glass_file, mut save_lens, mut save_index, mut save_zmx) = (None, None, None, None);
    while i < args.len() {
        match args[i].as_str() {
            "--index" => {
                i += 1;
                match args.get(i) {
                    Some(p) if own.is_none() && p.to_lowercase().ends_with(".csv") => own = Some(p.clone()),
                    _ => return Err("--index takes one file name ending in .csv".into()),
                }
            }
            "--catalog" | "--save-lens" | "--save-index" | "--save-zmx" => {
                let (slot, ending) = match args[i].as_str() {
                    "--catalog" => (&mut glass_file, ".agf"),
                    "--save-lens" => (&mut save_lens, ".csv"),
                    "--save-zmx" => (&mut save_zmx, ".zmx"),
                    _ => (&mut save_index, ".csv"),
                };
                let option = args[i].clone();
                i += 1;
                match args.get(i) {
                    Some(p) if slot.is_none() && p.to_lowercase().ends_with(ending) => *slot = Some(p.clone()),
                    _ => return Err(format!("{option} takes one file name ending in {ending}")),
                }
            }
            "--json" => json = true,
            _ => words.push(args[i].clone()),
        }
        i += 1;
    }
    let cli = parse("zmx", &words, 1)?;
    let path = &cli.files[0];
    let want = asked(&cli.lines.iter().flat_map(|l| cells(l)).collect::<Vec<_>>())?;
    let text = read_text(path)?;
    let f = read(&text).map_err(|e| format!("{path}: {e}"))?;
    let mut notes = f.notes.clone();
    if !f.unread.is_empty() {
        notes.push(format!("Surface lines of the file that are not read: {}.", f.unread.iter().cloned().collect::<Vec<_>>().join(", ")));
    }

    // The wavelengths, the primary one first.
    let used = f.waves_used.max(1);
    let mut list: Vec<(usize, f64, f64)> = f.waves.iter().filter(|w| *w.0 >= 1 && *w.0 <= used).map(|(n, w)| (*n, w.0 * 1000., w.1)).collect();
    list.sort_by_key(|w| (w.0 != f.primary, w.0));
    let mut lens_bad = f.lens_bad.clone();
    if list.first().map(|w| w.0) != Some(f.primary) || list.iter().any(|w| !(w.1 > 0.) || !(w.2 >= 0.)) {
        lens_bad.push("the wavelengths (WAVM, PWAV) are not given in full".into());
    }
    let waves: Vec<f64> = list.iter().map(|w| w.1).collect();
    let weights: Vec<f64> = list.iter().map(|w| w.2).collect();
    let book = match &glass_file {
        Some(p) => agf(&read_text(p)?).map_err(|e| format!("{p}: {e}"))?,
        None => BTreeMap::new(),
    };
    let (index, unknown) = glasses(&f, &waves, own.as_deref(), &book)?;
    lens_bad.extend(unknown);

    let refused = |what: &[String], head: &str, mut items: Vec<Item>, notes: &[String]| {
        items.extend(what.iter().map(|w| Item::nc("not supported", w.clone())));
        finish(head, notes, &items, json)
    };
    if !lens_bad.is_empty() {
        return Ok(refused(&lens_bad, "The lens was not traced. No number is shown.", vec![], &notes));
    }

    let mut sys = system(&f, index);
    let last = f.surfs.len() - 1;
    let mut items = vec![];
    for (i, r) in f.surfs.iter().enumerate().take(last).skip(1) {
        let s = &sys.surfs[i - 1];
        if r.kind == "COORDBRK" {
            items.push(Item::tagged("Surface", &i.to_string(), V::Pass, tilted::words(r, f.unit)));
            continue;
        }
        let radius = if s.c == 0. { if s.poses.is_empty() { "flat".to_string() } else { format!("plane with the tangents {} in x and {} in y", fmt(r.parm[0]), fmt(r.parm[1])) } } else { format!("radius {} mm", fmt(1. / s.c)) };
        let conic = if s.k == 0. { String::new() } else { format!(", conic {}", fmt(s.k)) };
        let semi = if r.diam > 0. { format!(", semi-diameter {} mm", d3(r.diam * f.unit)) } else { String::new() };
        items.push(Item::tagged("Surface", &i.to_string(), V::Pass, format!("{radius}{conic}, thickness {} mm, {}{semi}{}", fmt(s.t), s.glass, if r.stop { ", stop" } else { "" })));
    }

    // First order, from the surfaces alone.
    let ns = sys.indices(waves[0])?;
    let object = Some(f.surfs[0].disz * f.unit).filter(|d| d.is_finite());
    let focal = sys.focal(&ns);
    if sys.tilted {
        items.extend(tilted::first_order(&sys, &ns, waves[0], object));
    } else {
        let mut first = |what: &str, text: String| items.push(Item::tagged("First order", what, V::Pass, text));
        match focal {
            Some(v) => first("focal length", format!("{} mm at {} nm", d3(v), fmt(waves[0]))),
            None => first("focal length", "none: the lens has no power".into()),
        }
        if let Some(b) = sys.back(&ns, object) {
            first("back focus", format!("{} mm from the last surface to the paraxial image", d3(b)));
        }
        let zs = sys.places().0;
        first("image distance", format!("{} mm as drawn, total track {} mm from surface 1", d3(sys.surfs[sys.surfs.len() - 1].t), d3(zs[zs.len() - 1] + sys.surfs[sys.surfs.len() - 1].t)));
        first("object", length_words(object.unwrap_or(f64::INFINITY)));
    }

    let mut ray_bad = f.ray_bad.clone();
    if object.is_some_and(|d| d <= 0.) {
        ray_bad.push("an object at a distance of 0 or less".into());
    }
    if object.is_some() && f.surfs[0].curv != 0. {
        ray_bad.push("a curved object surface".into());
    }
    let stops: Vec<usize> = (0..f.surfs.len()).filter(|i| f.surfs[*i].stop).collect();
    let stop = match stops.as_slice() {
        [i] if *i >= 1 && *i < last => i - 1,
        _ => {
            ray_bad.push("no single stop on a surface of the lens (STOP)".into());
            0
        }
    };
    let head = format!("Zemax lens {}: {} surfaces.", base(path), last - 1);
    if !ray_bad.is_empty() {
        return Ok(refused(&ray_bad, &format!("{head} No ray was traced."), items, &notes));
    }

    let mut s = Setup { waves, beam: 0., object, fields: vec![], stop, focus: want.focus, vignetting: true, vig: vec![] };
    if sys.tilted {
        let tables = save_lens.is_some() || save_index.is_some();
        return tilted::work(tilted::Job { f: &f, text: &text, head: &head, sys, setup: s, weights, want: &want, items, notes, json, to, save_zmx, tables });
    }
    if want.aim {
        items.push(Item::nc("aim stop", "this cell is for a lens with tilts or decentres, and this one has none; the rays were not aimed".into()));
    }
    let ready = beam(&f, &sys, &s).and_then(|b| {
        s.beam = b;
        (s.fields, s.vig) = fields(&f, &sys, &s)?;
        pupil(&sys, &s)
    });
    let zp = match ready {
        Ok(z) => z,
        Err(e) => return Ok(refused(&[e], &format!("{head} No ray was traced."), items, &notes)),
    };
    // An optimization changes the lens, and all that is shown below is the changed one.
    let as_read = sys.clone();
    let (mut ns, mut zp, mut focal) = (ns, zp, focal);
    if !want.design.is_empty() {
        let done = match zdesign::optimize(&sys, &s, &want.design) {
            Ok(d) => d,
            Err(e) => return Ok(refused(&[e], &format!("{head} The lens was not changed."), items, &notes)),
        };
        sys = done.lens;
        items.extend(done.items);
        // The aperture and the fields of the file, for the changed lens.
        let again = beam(&f, &sys, &s).and_then(|b| {
            s.beam = b;
            (s.fields, s.vig) = fields(&f, &sys, &s)?;
            pupil(&sys, &s)
        });
        zp = match again {
            Ok(z) => z,
            Err(e) => return Ok(refused(&[e], &format!("{head} The changed lens was not traced."), items, &notes)),
        };
        ns = sys.indices(s.waves[0])?;
        focal = sys.focal(&ns);
        notes.push("The surfaces listed first are those of the file; all from the entrance pupil on is the changed lens. Solves and pickups of the file are not followed.".to_string());
    }
    let zs = sys.places().0;
    let mut first = |what: &str, text: String| items.push(Item::tagged("First order", what, V::Pass, text));
    first("entrance pupil", format!("diameter {} mm, {} mm from surface 1", d3(s.beam), d3(zp)));
    if let Some((at, d)) = exit_pupil(&sys, &s, &ns, zp) {
        first("exit pupil", format!("diameter {} mm, {} mm from the last surface", d3(d), d3(at)));
    }
    if let Some(v) = focal {
        first("f-number", format!("{} (focal length over entrance pupil)", d3(v.abs() / s.beam)));
    }

    // Where the image plane is.
    let z0 = match plane(&sys, &s) {
        Ok(z) => z,
        Err(e) => return Ok(refused(&[e], &format!("{head} No ray was traced."), items, &notes)),
    };
    let traced: Result<Vec<(Cloud, Cloud)>, String> = s
        .fields
        .iter()
        .map(|v| -> Result<(Cloud, Cloud), String> { Ok((cloud(&sys, &s, &weights, *v, z0, COARSE)?, cloud(&sys, &s, &weights, *v, z0, FINE)?)) })
        .collect();
    let traced = match traced {
        Ok(t) => t,
        Err(e) => return Ok(refused(&[e], &format!("{head} No spot was worked out."), items, &notes)),
    };
    let (coarse, clouds): (Vec<Cloud>, Vec<Cloud>) = traced.into_iter().unzip();
    let dz = if s.focus == Focus::Best {
        let all: Vec<Hits> = clouds.iter().map(|c| Hits { at: c.hits.at.clone(), blocked: 0, lost: None }).collect();
        best(&all)
    } else {
        0.
    };
    for (i, c) in clouds.iter().enumerate() {
        let name = field_name(&s, s.fields[i]);
        let ((_, my), rms, far) = c.spot(dz);
        let out = if c.hits.blocked > 0 { format!("; {} rays stopped by an aperture", c.hits.blocked) } else { String::new() };
        items.push(Item::tagged("Spot", &name, V::Pass, format!("rms radius {} um, farthest ray {} um, centroid at y {} mm{out}", um(rms), um(far), d3(my))));
        let real = land(&sys, &s, &ns, zp, s.fields[i], 0., 0., z0 + dz);
        let ideal = paraxial_height(&sys, &s, &ns, zp, s.fields[i], z0 + dz);
        match real {
            Ok(h) if ideal.abs() > 1e-9 => items.push(Item::tagged("Chief ray", &name, V::Pass, format!("image height {} mm, paraxial {} mm, distortion {} %", d3(h[1]), d3(ideal), d3(100. * (h[1] - ideal) / ideal)))),
            Ok(h) => items.push(Item::tagged("Chief ray", &name, V::Pass, format!("image height {} mm", d3(h[1])))),
            Err(e) => items.push(Item::nc(&format!("chief ray {name}"), format!("it is among the rays that {}", e.word()))),
        }
        let (r50, r80) = (encircled(c, dz, 0.5), encircled(c, dz, 0.8));
        items.push(Item::tagged("Encircled", &name, V::Pass, format!("50 % of the rays within {} um of the centroid, 80 % within {} um", um(r50), um(r80))));
        if let Some(lim) = want.ee80 {
            items.push(judged(&format!("ee80 {name}"), encircled(&coarse[i], dz, 0.8), r80, lim));
        }
        if let Some(lim) = want.lim {
            items.push(judged(&format!("spot rms {name}"), coarse[i].spot(dz).1, rms, lim));
        }
    }
    // The wavefront and the diffraction MTF, on reference spheres about the chief ray of the first wavelength.
    let mut waves_of: Vec<Option<(Sphere, Vec<Front>)>> = vec![];
    let ends = exit_pupil(&sys, &s, &ns, zp).map(|x| zs[zs.len() - 1] + x.0);
    for field in &s.fields {
        let name = field_name(&s, *field);
        let made = sphere(&sys, &s, &ns, zp, *field, z0 + dz, ends).and_then(|ball| {
            let sampled = |grid| s.waves.iter().map(|w| zwave::front(&sys, &s, *w, zp, *field, &ball, grid)).collect::<Result<Vec<Front>, String>>();
            let mut fronts = sampled(zwave::GRID)?;
            if too_steep(&fronts) {
                fronts = sampled(zwave::FINE_GRID)?;
                if !too_steep(&fronts) {
                    notes.push(format!("{name}: the wavefront is steep, so it was sampled on {} rays across the pupil instead of {}.", zwave::FINE_GRID, zwave::GRID));
                }
            }
            Ok((ball, fronts))
        });
        match made {
            Err(e) => {
                items.push(Item::nc(&format!("wavefront {name}"), e));
                waves_of.push(None);
            }
            Ok((ball, fronts)) => {
                judge_front(&mut items, &name, &fronts, &weights, &want, true);
                waves_of.push(Some((ball, fronts)));
            }
        }
    }
    // Relative illumination: the pupil area in direction cosines against that on the axis.
    let on_axis = sphere(&sys, &s, &ns, zp, 0., z0 + dz, ends).and_then(|ball| zwave::front(&sys, &s, s.waves[0], zp, 0., &ball, zwave::GRID)).map(|f| f.solid());
    for (field, made) in s.fields.iter().zip(&waves_of) {
        let name = field_name(&s, *field);
        match (&on_axis, made) {
            (Ok(axis), Some((_, fronts))) if *axis > 0. => {
                let share = fronts[0].solid() / axis;
                items.push(Item::tagged("Illumination", &name, V::Pass, format!("{} % of that on the axis, without losses in the glass and at its surfaces", d3(100. * share))));
                if let Some(lim) = want.light {
                    items.push(Item::new(&format!("relative illumination {name}"), if Op::Ge.holds(share, lim) { V::Pass } else { V::Fail }, format!("{} % against >= {} %", d3(100. * share), fmt(100. * lim))));
                }
            }
            _ => items.push(Item::nc(&format!("relative illumination {name}"), "no wavefront here or on the axis".into())),
        }
    }
    let shape = match zaber::report(&sys, &s, zp, z0 + dz, object, want.distortion) {
        Ok(r) => r,
        Err(o) => return Ok(o),
    };
    items.extend(shape.items);
    notes.push("Seidel sums are third order, at the first wavelength, for the whole pupil and the largest field, without vignetting.".to_string());
    notes.push("Wavefront and Strehl ratio are at the first wavelength, with piston and tilt taken out. MTF is the diffraction MTF of all wavelengths together, scalar theory, even light over the pupil.".to_string());
    notes.push(format!("Image plane {} mm behind the last surface.", d3(z0 + dz - zs[zs.len() - 1])));
    if let Some(r) = airy(&sys, &s) {
        notes.push(format!("Diffraction is not in these numbers. Airy radius on the axis {} um.", um(r)));
    }

    if let Some(p) = &save_zmx {
        if items.iter().any(|i| i.v == V::Fail) {
            notes.push(format!("{p} was not written, because a limit does not hold."));
        } else {
            let mut end = sys.clone();
            let l = end.surfs.len() - 1;
            end.surfs[l].t = z0 + dz - zs[l];
            write_new(p, &zdesign::rewrite(&text, &as_read, &end, f.unit))?;
            notes.push(format!("Lens file written to {p}."));
        }
    }

    if save_lens.is_some() || save_index.is_some() {
        if sys.surfs.iter().any(|x| !x.asph.is_empty()) {
            items.push(Item::nc("tables", "the lens table has no asphere terms, so no table is written".into()));
        } else {
            if let Some(p) = &save_lens {
                let mut text = String::from("surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n");
                for (i, x) in sys.surfs.iter().enumerate() {
                    let diam = f.surfs[i + 1].diam * f.unit;
                    let semi = if x.semi < 1e8 { x.semi } else if diam > 0. { diam * 1.001 } else { s.beam * 0.6 };
                    let radius = if x.c == 0. { "inf".to_string() } else { format!("{}", 1. / x.c) };
                    text.push_str(&format!("{},{radius},{},{},{semi},{}\n", x.name, x.t, x.glass, x.k));
                }
                write_new(p, &text)?;
                notes.push(format!("Lens table written to {p}."));
            }
            if let Some(p) = &save_index {
                let mut text = String::from("glass,wavelength_nm,index\n");
                for (glass, list) in &sys.index {
                    for (w, v) in list {
                        text.push_str(&format!("{glass},{w},{v}\n"));
                    }
                }
                write_new(p, &text)?;
                notes.push(format!("Index table written to {p}."));
            }
        }
    }

    if want.widths.any() {
        // The tolerance run takes the image plane that was chosen.
        let mut at = sys.clone();
        let l = at.surfs.len() - 1;
        at.surfs[l].t = z0 + dz - zs[l];
        let mut light = s.clone();
        light.focus = Focus::Drawn;
        let (more, said) = tolerate::quick(&at, &light, &want.widths, want.lim, want.want, want.refocus, want.trials, want.seed);
        items.extend(more);
        notes.extend(said);
    }

    if let Some(p) = to {
        let mut draw = sys.clone();
        for (i, surf) in draw.surfs.iter_mut().enumerate() {
            let diam = f.surfs[i + 1].diam * f.unit;
            // A little over, so that a ray at the very edge of an automatic semi-diameter is not drawn as stopped.
            surf.semi = if surf.semi < 1e8 { surf.semi } else if diam > 0. { diam * 1.001 } else { s.beam * 0.6 };
        }
        write_new(&p, &picture(&sys, &s, drawing_parts(&draw, &s, Some(z0 + dz))?, &clouds, &waves_of, &weights, &shape.picture, z0, dz, true)?)?;
    }
    Ok(finish(&head, &notes, &items, json))
}

/// The reference sphere of one field: about the chief ray of the first wavelength on the image plane, through the exit pupil.
#[allow(clippy::too_many_arguments)]
fn sphere(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z: f64, pupil_at: Option<f64>) -> Result<Sphere, String> {
    let c = land(sys, s, ns, zp, field, 0., 0., z).map_err(|e| format!("the chief ray is among the rays that {}", e.word()))?;
    let centre = [c[0], c[1], z];
    // An exit pupil at infinity or very far is taken 100 m away, which changes nothing that is shown.
    let at = pupil_at.filter(|v| (z - v).abs() < 1e5).unwrap_or(z - 1e5);
    let away = [centre[0], centre[1], z - at];
    let radius = (away[0] * away[0] + away[1] * away[1] + away[2] * away[2]).sqrt();
    if !(radius > 1e-6) {
        return Err("the exit pupil lies on the image, so there is no reference sphere".into());
    }
    // Along the light: after an odd number of mirrors it runs towards smaller z.
    let way = if sys.surfs.iter().filter(|s| s.glass == "MIRROR").count() % 2 == 0 { 1. } else { -1. };
    Ok(Sphere { centre, radius, before: (z - at) * way > 0. })
}

/// Whether the grid of any of these cannot follow its wavefront, once the best plane is out.
fn too_steep(fronts: &[Front]) -> bool {
    fronts.iter().any(|f| {
        let mut f = f.clone();
        f.level();
        f.steepest() > zwave::STEEPEST
    })
}

/// The lines of one field: wavefront, Strehl ratio and MTF, with the limits that were typed.
fn judge_front(items: &mut Vec<Item>, name: &str, fronts: &[Front], weights: &[f64], want: &Asked, upright: bool) {
    let mut first = fronts[0].clone();
    first.level();
    if too_steep(fronts) {
        items.push(Item::nc(&format!("wavefront {name}"), "the wavefront is steeper than the grid of rays can follow, so neither Strehl ratio nor MTF is worked out. Read the spot size".into()));
        return;
    }
    let (rms, pv, strehl) = first.quality();
    items.push(Item::tagged("Wavefront", name, V::Pass, format!("rms {} waves, peak to valley {} waves, Strehl ratio {}", d3(rms), d3(pv), d3(strehl))));
    let held = |ok: bool| if ok { V::Pass } else { V::Fail };
    if let Some(lim) = want.wavefront {
        items.push(Item::new(&format!("wavefront rms {name}"), held(Op::Le.holds(rms, lim)), format!("{} waves against <= {} waves", d3(rms), fmt(lim))));
    }
    if let Some(lim) = want.strehl {
        items.push(Item::new(&format!("strehl {name}"), held(Op::Ge.holds(strehl, lim)), format!("{} against >= {}", d3(strehl), fmt(lim))));
    }
    if !upright {
        for (f, _) in &want.mtf {
            items.push(Item::nc(&format!("mtf {} lp/mm {name}", fmt(*f)), "the image is turned against the pupil, so tangential and sagittal have no fixed direction".into()));
        }
        return;
    }
    let cut = first.cutoff(true).min(first.cutoff(false));
    let freqs: Vec<(f64, Option<f64>)> = if want.mtf.is_empty() { [0.125_f64, 0.25, 0.5].iter().map(|k| ((k * cut).round(), None)).collect() } else { want.mtf.iter().map(|x| (x.0, Some(x.1))).collect() };
    for (f, lim) in freqs {
        let (t, sag) = (zwave::mtf(fronts, weights, f, true), zwave::mtf(fronts, weights, f, false));
        let text = format!("tangential {}, sagittal {}; a perfect lens gives {}", d3(t), d3(sag), d3(zwave::perfect(f / cut)));
        let what = format!("mtf {} lp/mm {name}", fmt(f));
        match lim {
            Some(l) => items.push(Item::new(&what, held(Op::Ge.holds(t.min(sag), l)), format!("{text}, against >= {}", fmt(l)))),
            None => items.push(Item::tagged("MTF", &format!("{} lp/mm {name}", fmt(f)), V::Pass, text)),
        }
    }
}

/// Wavefront fans and MTF curves below the other pictures, from y down. Gives the height that was used. The MTF is left out
/// when the image is not `upright`: turned against the pupil.
#[allow(clippy::too_many_arguments)]
fn front_pictures(o: &mut String, mut y: f64, sys: &Sys, s: &Setup, waves_of: &[Option<(Sphere, Vec<Front>)>], weights: &[f64], zp: f64, upright: bool) -> Result<f64, String> {
    let (fw, fh) = (470., 160.);
    let mut fans = vec![];
    let mut top = 0.01_f64;
    for (field, made) in s.fields.iter().zip(waves_of) {
        let Some((ball, _)) = made else { continue };
        let mut both: [Vec<Vec<(f64, f64)>>; 2] = [vec![], vec![]];
        for w in &s.waves {
            let ns = sys.indices(*w)?;
            let chief = zwave::path(sys, s, &ns, zp, *field, 0., 0., ball).ok().map(|x| x.0);
            for (axis, fan) in both.iter_mut().enumerate() {
                let mut line = vec![];
                for j in -20..=20 {
                    let p = f64::from(j) / 20.;
                    let (px, py) = if axis == 0 { (0., p) } else { (p, 0.) };
                    if let (Some(c), Ok(r)) = (chief, zwave::path(sys, s, &ns, zp, *field, px, py, ball)) {
                        let e = (c - r.0) / (w * 1e-6);
                        top = top.max(e.abs());
                        line.push((p, e));
                    }
                }
                fan.push(line);
            }
        }
        fans.push((*field, both));
    }
    if fans.is_empty() {
        return Ok(y);
    }
    *o += &text_at(20., y + 12., &format!("Wavefront fans: error against the chief ray, +/- {} waves, over the pupil from -1 to 1.", d3(top)));
    y += 20.;
    for (i, (field, both)) in fans.iter().enumerate() {
        for (axis, fan) in both.iter().enumerate() {
            let (x0, y0) = (20. + axis as f64 * (fw + 20.), y + i as f64 * (fh + 30.));
            *o += &box_at(x0, y0, fw, fh);
            *o += &format!("<path d=\"M{x0:.1} {:.1} H{:.1}\" stroke=\"#94a3b8\" fill=\"none\"/>\n", y0 + fh / 2., x0 + fw);
            for (k, line) in fan.iter().enumerate() {
                let pts = line.iter().map(|(p, e)| format!("{:.2},{:.2}", x0 + (p + 1.) / 2. * fw, y0 + fh / 2. - e / top * fh * 0.48)).collect::<Vec<_>>().join(" ");
                *o += &format!("<polyline points=\"{pts}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.2\"/>\n", INK[k % INK.len()]);
            }
            *o += &text_at(x0, y0 + fh + 16., &format!("{}, {}", field_name(s, *field), if axis == 0 { "tangential" } else { "sagittal" }));
        }
    }
    y += fans.len() as f64 * (fh + 30.) + 10.;
    if upright {
        // MTF: one box, a colour for each field, tangential solid and sagittal dashed, a perfect lens in grey.
        let cut = waves_of.iter().flatten().map(|m| m.1[0].cutoff(true)).fold(0_f64, f64::max);
        let (mw, mh) = (900., 320.);
        *o += &text_at(20., y + 12., &format!("Diffraction MTF from 0 to {} lp/mm (contrast 0 to 1). Solid tangential, dashed sagittal, grey a perfect lens on the axis.", fmt(cut.round())));
        y += 20.;
        *o += &box_at(20., y, mw, mh);
        let line = |values: Vec<(f64, f64)>, colour: &str, dash: &str| {
            let pts = values.iter().map(|(k, v)| format!("{:.2},{:.2}", 20. + k * mw, y + mh - v.clamp(0., 1.) * mh)).collect::<Vec<_>>().join(" ");
            format!("<polyline points=\"{pts}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.4\"{dash}/>\n")
        };
        let steps: Vec<f64> = (0..=40).map(|i| f64::from(i) / 40.).collect();
        *o += &line(steps.iter().map(|k| (*k, zwave::perfect(*k))).collect(), "#94a3b8", "");
        for (i, made) in waves_of.iter().enumerate() {
            let Some((_, fronts)) = made else { continue };
            for tangential in [true, false] {
                let values = steps.iter().map(|k| (*k, zwave::mtf(fronts, weights, k * cut, tangential))).collect();
                *o += &line(values, INK[i % INK.len()], if tangential { "" } else { " stroke-dasharray=\"6 4\"" });
            }
            *o += &text_at(30. + i as f64 * 130., y + mh + 16., &format!("<tspan fill=\"{}\">{}</tspan>", INK[i % INK.len()], field_name(s, s.fields[i])));
        }
        y += mh + 30.;
    }
    // The point spread function of the first wavelength, one square for each field.
    let side = 33;
    *o += &text_at(20., y + 12., "Point spread function at the first wavelength about the chief ray. Darker is more light (square root scale).");
    y += 20.;
    let (cell, box_w) = (6., 198.);
    for (i, made) in waves_of.iter().enumerate() {
        let Some((_, fronts)) = made else { continue };
        let f = &fronts[0];
        let step = f.lambda_mm / (8. * f.na_t.max(f.na_s));
        let (x0, y0) = (20. + (i % 4) as f64 * (box_w + 20.), y + (i / 4) as f64 * (box_w + 30.));
        *o += &box_at(x0, y0, box_w, box_w);
        for (k, v) in f.spread(side, step).iter().enumerate() {
            let dark = v.max(0.).sqrt().min(1.);
            if dark > 0.03 {
                *o += &format!("<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{cell}\" height=\"{cell}\" fill=\"#0f172a\" fill-opacity=\"{dark:.3}\"/>\n", x0 + (k % side) as f64 * cell, y0 + (k / side) as f64 * cell);
            }
        }
        *o += &text_at(x0, y0 + box_w + 16., &format!("{}: {} um across", field_name(s, s.fields[i]), um(step * side as f64)));
    }
    Ok(y + waves_of.len().div_ceil(4) as f64 * (box_w + 30.))
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A biconvex lens of R = 50 mm, 4 mm of N-BK7, written the way the file format writes it.
    const SINGLET: &str = "VERS 1\nMODE SEQ\nUNIT MM X W X CM MR CPMM\nENPD 10\nFTYP 0 0 1 1\nXFLN 0\nYFLN 0\nWAVM 1 0.5875618 1\nPWAV 1\nSURF 0\n  TYPE STANDARD\n  CURV 0\n  DISZ INFINITY\nSURF 1\n  STOP\n  TYPE STANDARD\n  CURV 0.02\n  DISZ 4\n  GLAS N-BK7 0 0 1.5168 64.17\n  DIAM 6\nSURF 2\n  TYPE STANDARD\n  CURV -0.02\n  DISZ 47\n  DIAM 6\nSURF 3\n  TYPE STANDARD\n  CURV 0\n  DISZ 0\n";

    #[test]
    fn the_built_in_glasses_have_their_catalogue_index_at_the_d_line() {
        for (name, nd) in [("N-BK7", 1.51680), ("N-K5", 1.52249), ("N-BAK4", 1.56883), ("F2", 1.62004), ("N-F2", 1.62005), ("N-SF5", 1.67271), ("N-SF11", 1.78472), ("SILICA", 1.45846), ("CAF2", 1.43385)] {
            let n = catalogue(name, 587.5618).unwrap();
            assert!((n - nd).abs() < 5e-5, "{name}: {n} against {nd}");
        }
    }

    #[test]
    fn a_singlet_has_the_focal_length_and_back_focus_of_the_lensmakers_equation() {
        let f = read(SINGLET).unwrap();
        assert!(f.lens_bad.is_empty() && f.ray_bad.is_empty());
        let (index, unknown) = glasses(&f, &[587.5618], None, &BTreeMap::new()).unwrap();
        assert!(unknown.is_empty());
        let sys = system(&f, index);
        let ns = sys.indices(587.5618).unwrap();
        let n = ns[0];
        // 1/f = (n - 1)(1/R1 - 1/R2 + (n - 1) d / (n R1 R2)), and the back focus is f (1 - (n - 1) d / (n R1)).
        let want = 1. / ((n - 1.) * (2. / 50. - (n - 1.) * 4. / (n * 2500.)));
        assert!((sys.focal(&ns).unwrap() - want).abs() < 1e-9);
        assert!((sys.back(&ns, None).unwrap() - want * (1. - (n - 1.) * 4. / (n * 50.))).abs() < 1e-9);
    }

    #[test]
    fn a_parabolic_mirror_puts_all_axial_rays_on_one_point() {
        let text = "MODE SEQ\nUNIT MM\nENPD 20\nFTYP 0 0 1 1\nYFLN 0\nWAVM 1 0.55 1\nPWAV 1\nSURF 0\n  DISZ INFINITY\nSURF 1\n  STOP\n  CURV -0.005\n  CONI -1\n  GLAS MIRROR 0 0\n  DISZ -100\nSURF 2\n  DISZ 0\n";
        let f = read(text).unwrap();
        let sys = system(&f, Index::new());
        let mut s = Setup { waves: vec![550.], beam: 20., object: None, fields: vec![0.], stop: 0, focus: Focus::Drawn, vignetting: true, vig: vec![] };
        s.fields = fields(&f, &sys, &s).unwrap().0;
        let z0 = plane(&sys, &s).unwrap();
        assert!(cloud(&sys, &s, &[1.], 0., z0, FINE).unwrap().spot(0.).1 < 1e-9);
    }

    #[test]
    fn a_sphere_with_the_terms_of_a_parabola_is_a_parabolic_mirror() {
        // A parabola is a sphere less c^3 r^4 / 8, c^5 r^6 / 16 and 5 c^7 r^8 / 128. With c = -0.005: the factors below.
        let text = "MODE SEQ\nUNIT MM\nENPD 20\nFTYP 0 0 1 1\nYFLN 0\nWAVM 1 0.55 1\nPWAV 1\nSURF 0\n  DISZ INFINITY\nSURF 1\n  STOP\n  TYPE EVENASPH\n  CURV -0.005\n  PARM 2 1.5625e-8\n  PARM 3 1.953125e-13\n  PARM 4 3.0517578125e-18\n  GLAS MIRROR 0 0\n  DISZ -100\nSURF 2\n  DISZ 0\n";
        let f = read(text).unwrap();
        assert!(f.lens_bad.is_empty(), "{:?}", f.lens_bad);
        let sys = system(&f, Index::new());
        let s = Setup { waves: vec![550.], beam: 20., object: None, fields: vec![0.], stop: 0, focus: Focus::Drawn, vignetting: true, vig: vec![] };
        let z0 = plane(&sys, &s).unwrap();
        assert!(cloud(&sys, &s, &[1.], 0., z0, FINE).unwrap().spot(0.).1 < 1e-8);
    }

    #[test]
    fn an_optimized_lens_is_written_back_with_its_new_radius() {
        let f = read(SINGLET).unwrap();
        let (index, _) = glasses(&f, &[587.5618], None, &BTreeMap::new()).unwrap();
        let sys = system(&f, index);
        let s = Setup { waves: vec![587.5618], beam: 10., object: None, fields: vec![0.], stop: 0, focus: Focus::Paraxial, vignetting: true, vig: vec![] };
        let cells = vec!["target focal length 60 mm within 0.01 mm".to_string(), "vary radius 1 30 .. 90 mm".to_string()];
        let done = zdesign::optimize(&sys, &s, &cells).unwrap();
        let ns = done.lens.indices(587.5618).unwrap();
        assert!((done.lens.focal(&ns).unwrap() - 60.).abs() < 1e-4);
        let text = zdesign::rewrite(SINGLET, &sys, &done.lens, 1.);
        let again = read(&text).unwrap();
        assert!((again.surfs[1].curv - done.lens.surfs[0].c).abs() < 1e-12 && again.surfs[2].curv == -0.02);
    }

    #[test]
    fn a_glass_of_a_catalog_file_has_its_index() {
        let book = agf("CC test\nNM MYBK 2 517642 1.5168 64.17 0\nCD 1.03961212 0.00600069867 0.231792344 0.0200179144 1.01046945 103.560653\nLD 0.3 2.5\n").unwrap();
        assert!((book["MYBK"].at(587.5618).unwrap() - 1.51680).abs() < 5e-5);
        assert!(book["MYBK"].at(200.).is_none());
    }

    #[test]
    fn what_is_not_supported_is_named() {
        let f = read(&SINGLET.replace("CURV -0.02\n", "CURV -0.02\n  CONI 0\n").replace("  TYPE STANDARD\n  CURV 0.02", "  TYPE COORDBRK\n  CURV 0.02")).unwrap();
        assert!(f.lens_bad.iter().any(|w| w.contains("COORDBRK")), "{:?}", f.lens_bad);
        let f = read(&SINGLET.replace("N-BK7", "XYZ9")).unwrap();
        let (_, unknown) = glasses(&f, &[587.5618], None, &BTreeMap::new()).unwrap();
        assert!(unknown[0].contains("XYZ9"), "{unknown:?}");
        let f = read(&SINGLET.replace("ENPD 10\n", "FNUM 5 1\n")).unwrap();
        assert!(f.ray_bad[0].contains("FNUM"));
    }
}
