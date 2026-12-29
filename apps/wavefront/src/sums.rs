//! `wave sensor ...` and `wave sum ...`: calculators beside first-order optics, one line each, in the same form as
//! `wave calc`. `KINDS` is the table: a new calculator is one line there and a file of its own.
//!
//! What a line does not say is never made up: a missing input stops the line, or gives Not checked with the reason.

use quarter_report::{Report, Sign, Signer, Source};

use super::optics::{bind_need, finite, input, measure, run_with, take_need, Dim, Line, Out, Tool};
use super::{exposure, fmt, housing, laser, light, m2, norm, polar, radius, Outcome};

const HEAD: &str = "\
wave sensor, wave sum: detector and exposure, laser hazard distance, beam quality, light units, polarisation,
radius of curvature, glass in a metal housing

usage:
  wave sensor KIND, INPUT, INPUT, ... [, QUANTITY >= LIMIT] [--json] [--to report.html|.xlsx]
  wave sum KIND, INPUT, INPUT, ... [, QUANTITY <= LIMIT]     the same
  wave sum LINES.csv [--json] [--to report.html|.xlsx]       one such line per row

kinds and inputs (units required):
  snr, signal 5000 e, read noise 3 e, dark 20 e, background 100 e, pixels 1 [, full well 10000 e]
      or: signal 8000 photons, quantum efficiency 60 %, ...
      snr (dB), snr ratio, noise; with full well: best snr, dynamic range
      signal is all light of the object over all pixels; read noise, dark, background and full well are for one
      pixel and one exposure. Nothing is filled in: write background 0 e or dark 0 e when there is none, and
      pixels 1 when the signal falls on one pixel.
  match, pixel 3.45 um, wavelength 550 nm, f number 2.8
      nyquist, lens cutoff, cutoff over nyquist, airy diameter, airy over pixel
      f number is the working f number: see train in wave calc --help
";

const FOOT: &str = "
A last cell with a limit gives PASS, FAIL with its margin, or Not checked with the reason.

exit codes: 0 all held (or no limits), 2 a line that cannot be read, 3 a limit failed, 5 one not checked
";

/// A calculator: the word a line starts with, and how it reads the cells between that word and the requirement.
pub(crate) struct Kind {
    pub name: &'static str,
    /// Every result is the worse the larger it is, so a ">=" limit would pass what is dangerous: it is refused.
    pub only_most: bool,
    pub read: fn(&[&str]) -> Result<Done, String>,
}

/// The table.
const KINDS: &[Kind] = &[
    Kind { name: "snr", only_most: false, read: snr },
    Kind { name: "match", only_most: false, read: lens_match },
    Kind { name: "laser", only_most: true, read: laser::laser },
    Kind { name: "m2", only_most: false, read: m2::m2 },
    Kind { name: "exposure", only_most: false, read: exposure::exposure },
    Kind { name: "light", only_most: false, read: light::light },
    Kind { name: "retarder", only_most: false, read: polar::retarder },
    Kind { name: "polarisation", only_most: false, read: polar::chain },
    Kind { name: "radius", only_most: false, read: radius::radius },
    Kind { name: "housing", only_most: false, read: housing::housing },
];

/// Cells that are each a name and a number.
pub(crate) struct Cells {
    kind: &'static str,
    inputs: Vec<(String, f64, String)>,
}

/// What a calculator gives back.
pub(crate) struct Done {
    pub outs: Vec<Out>,
    pub notes: Vec<String>,
    pub sources: Vec<Source>,
}

impl Cells {
    /// Refuses a name that is not in `known`, and one that is given twice.
    pub fn read(kind: &'static str, known: &[&str], cells: &[&str]) -> Result<Cells, String> {
        let mut c = Cells { kind, inputs: vec![] };
        for cell in cells {
            let (n, v, u) = input(cell).ok_or_else(|| format!("\"{cell}\" should read: a name and a number, such as {} ...", known[0]))?;
            if !known.contains(&n.as_str()) {
                return Err(format!("\"{n}\" is not an input of {kind}; it takes: {}", known.join(", ")));
            }
            if c.has(&n) {
                return Err(format!("{n} is given twice"));
            }
            c.inputs.push((n, v, u));
        }
        Ok(c)
    }
    pub fn has(&self, name: &str) -> bool {
        self.inputs.iter().any(|i| i.0 == name)
    }
    /// The number behind a name, in the base unit of its kind.
    pub fn take(&self, name: &str, d: Dim) -> Result<Option<f64>, String> {
        let Some((n, v, u)) = self.inputs.iter().find(|i| i.0 == name) else { return Ok(None) };
        if d == Dim::Plain && !u.is_empty() {
            return Err(format!("{n} is a plain number, without \"{u}\""));
        }
        measure(n, *v, u, d).map(Some)
    }
    pub fn must(&self, name: &str, d: Dim) -> Result<f64, String> {
        self.take(name, d)?.ok_or_else(|| format!("{} needs {name}", self.kind))
    }
    /// A number that has to be above 0.
    pub fn above(&self, name: &str, d: Dim) -> Result<f64, String> {
        over(name, self.must(name, d)?)
    }
    /// A number of 0 or more: 0 has to be typed.
    pub fn from_zero(&self, name: &str, d: Dim) -> Result<f64, String> {
        let v = self.must(name, d)?;
        if v < 0. { Err(format!("{name} is 0 or more")) } else { Ok(v) }
    }
    pub fn unit_of(&self, name: &str) -> &str {
        self.inputs.iter().find(|i| i.0 == name).map_or("", |i| &i.2)
    }
}

fn over(name: &str, v: f64) -> Result<f64, String> {
    if v > 0. { Ok(v) } else { Err(format!("{name} must be above 0")) }
}

/// Reads one line of any kind in the table.
pub fn calc_line(line: &str) -> Result<Line, String> {
    let cells: Vec<&str> = line.split(',').map(str::trim).filter(|c| !c.is_empty()).collect();
    let Some(&head) = cells.first() else { return Err("an empty line".into()) };
    // "m2 widths.csv" in one cell: the file is an input like the others.
    let (head, file) = match head.split_once(char::is_whitespace) {
        Some((h, f)) if norm(h) == "m2" => (h, Some(f.trim())),
        _ => (head, None),
    };
    let name = norm(head);
    let Some(kind) = KINDS.iter().find(|k| k.name == name) else {
        return Err(format!("\"{head}\" is not a kind of this command: {}", KINDS.iter().map(|k| k.name).collect::<Vec<_>>().join(", ")));
    };
    let mut body: Vec<&str> = file.into_iter().chain(cells[1..].iter().copied()).collect();
    let need = take_need(&mut body);
    let done = (kind.read)(&body)?;
    let outs = finite(done.outs);
    let req = bind_need(kind.name, &outs, need)?;
    if let Some(r) = req.as_ref().filter(|r| kind.only_most && r.least.is_some()) {
        return Err(format!("{} takes a maximum only (<=): more of it is worse, and a value above a minimum would pass. Write nohd <= the distance to the nearest person, or optical density <= what the eyewear has", r.name));
    }
    Ok(Line { kind: kind.name.into(), outs, req, notes: done.notes, sources: done.sources })
}

// ---------------------------------------------------------------- the sensor

/// Signal to noise of one spot of light. Everything in electrons, for one exposure:
///   noise = sqrt(S + n (B + D + R^2))      SNR = S / noise      in dB: 20 log10(SNR)
/// S: the signal over all n pixels. B, D: background and dark electrons in one pixel, whose shot noise stays when their
/// mean is taken away. R: the read noise of one pixel (rms). The CCD equation, V. Dhillon, University of Sheffield, PHY217
/// (vikdhillon.staff.shef.ac.uk/teaching/phy217/detectors/phy217_det_ccdeqn.html), and EMVA 1288 Release 4.0 Linear, eq
/// 21 for one pixel; dB as in its section 8 ("20 log10 SNR"). Both opened 2026-12-21.
///
/// With the full well F: the best SNR is sqrt(F) (EMVA 1288 eq 55), and the dynamic range is F over the smallest signal
/// with an SNR of 1, sqrt(R^2 + D + 1/4) + 1/2 electrons (eq 27, 28 and 30). A data sheet that divides F by the read noise
/// alone gives a larger number.
fn snr(cells: &[&str]) -> Result<Done, String> {
    let c = Cells::read("snr", &["signal", "quantum efficiency", "read noise", "dark", "background", "full well", "pixels"], cells)?;
    let qe = c.take("quantum efficiency", Dim::Percent)?;
    let s = match (super::optics::unit(c.unit_of("signal")).map(|u| u.0), qe) {
        (Some(Dim::Photons), Some(q)) if q > 0. && q <= 100. => c.above("signal", Dim::Photons)? * q / 100.,
        (Some(Dim::Photons), Some(_)) => return Err("quantum efficiency lies above 0 and up to 100 %".into()),
        (Some(Dim::Photons), None) => return Err("a signal in photons needs quantum efficiency".into()),
        (Some(Dim::Electrons), Some(_)) => return Err("a signal in electrons has its quantum efficiency in it; give photons, or leave quantum efficiency out".into()),
        (_, _) if !c.has("signal") => return Err("snr needs signal".into()),
        (Some(Dim::Electrons), None) => c.above("signal", Dim::Electrons)?,
        _ => return Err("signal is a count of e or photons: signal 5000 e".into()),
    };
    // Each of these only lowers the SNR. One that is filled in with its best value would pass a limit on a number that is too good.
    let missing: Vec<&str> = ["read noise", "dark", "background", "pixels"].into_iter().filter(|n| !c.has(n)).collect();
    if let Some((last, rest)) = missing.split_last() {
        let list = if rest.is_empty() { last.to_string() } else { format!("{} and {last}", rest.join(", ")) };
        return Err(format!("snr needs {list}: nothing is filled in. Write 0 e for a noise that is not there, such as background 0 e, and pixels 1 when the signal falls on one pixel"));
    }
    let read = c.from_zero("read noise", Dim::Electrons)?;
    let dark = c.from_zero("dark", Dim::Electrons)?;
    let back = c.from_zero("background", Dim::Electrons)?;
    let pixels = c.must("pixels", Dim::Plain)?;
    if pixels < 1. || pixels.fract() != 0. {
        return Err("pixels is a whole number of 1 or more".into());
    }
    let well = if c.has("full well") { Some(c.above("full well", Dim::Electrons)?) } else { None };

    let noise = (s + pixels * (back + dark + read * read)).sqrt();
    let in_one = s / pixels + back + dark;
    let mut o = vec![];
    if let Some(f) = well.filter(|f| in_one > *f) {
        let why = format!("the pixel is full: {} e in one pixel, the full well is {} e", fmt(in_one), fmt(f));
        o.push(Out::none("snr", &why, Dim::Db, "dB"));
        o.push(Out::none("snr ratio", &why, Dim::Plain, ""));
        o.push(Out::none("noise", &why, Dim::Electrons, "e"));
    } else {
        o.push(Out::ok("snr", 20. * (s / noise).log10(), Dim::Db, "dB"));
        o.push(Out::ok("snr ratio", s / noise, Dim::Plain, ""));
        o.push(Out::ok("noise", noise, Dim::Electrons, "e"));
    }
    if let Some(f) = well {
        o.push(Out::ok("best snr", 10. * f.log10(), Dim::Db, "dB"));
        o.push(Out::ok("dynamic range", 20. * (f / ((read * read + dark + 0.25).sqrt() + 0.5)).log10(), Dim::Db, "dB"));
    } else {
        for n in ["best snr", "dynamic range"] {
            o.push(Out::none(n, "it needs full well", Dim::Db, "dB"));
        }
    }
    let mut notes = vec!["dB is 20 log10 of the ratio (EMVA 1288). Shot, dark and read noise only: pixels that differ in gain (PRNU) and the steps of the converter are left out, and they lower the SNR of a bright picture.".to_string()];
    if well.is_none() {
        notes.push("No full well was typed, so nobody checked that the pixel can hold this signal.".into());
    } else {
        notes.push("Dynamic range is the full well over the smallest signal with an SNR of 1 (EMVA 1288). A data sheet that divides by the read noise alone says more.".into());
    }
    Ok(Done { outs: o, notes, sources: vec![] })
}

/// A sensor and a lens that diffraction alone limits, both in the plane of the sensor:
///   Nyquist = 1 / (2 pitch)     cutoff = 1 / (wavelength N)     Airy diameter = 2.44 wavelength N
/// Edmund Optics, "Limitations on Resolution and Contrast: The Airy Disk", eq 1 and 2, and "Sensors and Lenses", eq 2 (both
/// opened 2026-12-21). The cutoff is where the contrast of a perfect lens is 0, so a sensor needs less than that.
fn lens_match(cells: &[&str]) -> Result<Done, String> {
    let c = Cells::read("match", &["pixel", "wavelength", "f number"], cells)?;
    let pitch = c.above("pixel", Dim::Length)?;
    let wl = c.above("wavelength", Dim::Length)?;
    let n = c.above("f number", Dim::Plain)?;
    // In air no cone is wider than a half sphere: NA = 1 is N = 0.5.
    if n < 0.5 {
        return Err("f number is 0.5 or more in air".into());
    }
    let (nyq, cut, airy) = (1. / (2. * pitch), 1. / (wl * n), 2.44 * wl * n);
    let outs = vec![
        Out::ok("nyquist", nyq, Dim::LinePairs, "lp/mm"),
        Out::ok("lens cutoff", cut, Dim::LinePairs, "lp/mm"),
        Out::ok("cutoff over nyquist", cut / nyq, Dim::Plain, ""),
        Out::ok("airy diameter", airy, Dim::Length, "um"),
        Out::ok("airy over pixel", airy / pitch, Dim::Plain, ""),
    ];
    let one = |v: f64| format!("{v:.1}");
    let words = if cut >= nyq {
        format!("The lens cutoff of {} lp/mm is above the Nyquist frequency of the sensor, {} lp/mm, by {} lp/mm ({:.2} times): the pixels set the finest detail. Detail between the two folds into false patterns.", one(cut), one(nyq), one(cut - nyq), cut / nyq)
    } else {
        format!("The lens cutoff of {} lp/mm is below the Nyquist frequency of the sensor, {} lp/mm, by {} lp/mm ({:.2} times): the lens sets the finest detail, and smaller pixels show no more of it.", one(cut), one(nyq), one(nyq - cut), cut / nyq)
    };
    let notes = vec![words, "This is the best any lens can do at this f number (the working one, close up). A real lens is below it, and at the cutoff itself no contrast is left. A colour (Bayer) sensor takes each colour at a coarser pitch than its pixel.".into()];
    Ok(Done { outs, notes, sources: vec![] })
}

// ---------------------------------------------------------------- the command

const TOOL: Tool = Tool { verb: "sum", help: HEAD, read: calc_line, dress };

fn dress(r: &mut Report, lines: &[(usize, Line)]) {
    let has = |k: &str| lines.iter().any(|l| l.1.kind == k);
    r.title = format!("Optics calculation: {}", r.title);
    r.made_by = format!("Wave {}, one-line optics calculations", env!("CARGO_PKG_VERSION"));
    if has("snr") {
        r.how.push("SNR: S / sqrt(S + pixels (background + dark + read noise squared)), all in electrons (the CCD equation; EMVA 1288 Release 4.0 Linear for one pixel).".into());
    }
    if has("match") {
        r.how.push("Lens match: Nyquist 1 / (2 pitch), diffraction cutoff 1 / (wavelength N), Airy diameter 2.44 wavelength N (Edmund Optics application notes).".into());
    }
    r.how.push("Margin is the distance to the nearer limit: positive when it holds, negative when it fails. A value equal to its limit holds.".into());
    if has("m2") {
        r.how.push("M squared: least squares of d^2 = d0^2 + theta^2 (z - z0)^2 on the relative deviation, M squared = pi d0 theta / (4 wavelength).".into());
    }
    r.last_word = "Closed form, from the numbers that were typed. Nothing was measured here.".into();
    if has("laser") {
        r.how.push("Laser hazard distance: (1/divergence) sqrt(4 P / (pi MPE) - diameter^2), widths at 1/e of the peak (University of Chicago laser safety formulas; Sandia report SAND2007-5052, from ANSI Z136.1-2007). The standard itself was not opened.".into());
        r.last_word = laser::LAST_WORD.into();
        r.sign = Some(Sign { signers: vec![Signer { role: "Laser safety officer".into(), ..Signer::default() }] });
    }
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: [HEAD, exposure::HELP, laser::HELP, m2::HELP, light::HELP, polar::HELP, radius::HELP, housing::HELP, FOOT].concat(), ..Outcome::default() };
    }
    run_with(&TOOL, args)
}
