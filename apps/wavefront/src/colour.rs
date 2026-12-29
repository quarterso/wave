//! `wave colour SPECTRUM.csv, ra >= 80, cct 3800 .. 4200 K` (row 72): the colour of a light from its spectrum: chromaticity, correlated
//! colour temperature and colour rendering index.
//!
//! X, Y, Z are sums over the spectrum with the colour matching functions of 1931 (2 degree). The colour temperature is that of the nearest
//! black body in the u, v diagram of 1960 (c2 = 0.014388 m K). The rendering index is the method of CIE 13.3 (1995): 14 samples under the light
//! and under a reference of the same temperature (a black body below 5000 K, daylight from there on), the change of eye by the formula of
//! von Kries, and R = 100 - 4.6 dE in U*V*W*. The tables are equal to the data files of the CIE. The texts of CIE 13.3 and CIE 15 were not opened: the
//! formulas are those of the open package Colour, and they give the published Ra of FL2.
//!
//! Between its steps of 5 nm the observer lies on a cubic through four of them. A straight line there moves x and y of a laser line by up to 0.004; the
//! cubic stays within 0.0003 of the table of the CIE in steps of 1 nm.

use super::cmd::*;
use super::colour_data::{DAYLIGHT, OBSERVER, SAMPLES};
use super::{fmt, tab, Outcome};

pub const HELP: &str = "\
wave colour: chromaticity, colour temperature and colour rendering index from a spectrum

usage:
  wave colour SPECTRUM.csv [, cct 3800 .. 4200 K] [, duv -0.006 .. 0.006] [, ra >= 80] [, r9 >= 0] [, x 0.37 .. 0.39] [--json]

SPECTRUM.csv has the heading wavelength_nm,power: the power for each nm of wavelength (in watt, not in photons), in any unit, from 380 to 780 nm
or wider, in steps of 5 nm or finer. A negative power is refused: take the dark signal off first.
Limits: x, y (1931), u', v' (1976), cct in K, duv (above the black body line is positive), ra, and r1 to r14. Each is >=, <= or a range.
Doubts of this program's own: 0.0005 for x, y, u', v' and duv, 0.2 % for cct, 0.5 for ra and 1 for r1 to r14. A limit inside the doubt is Not checked.
Not checked too: a cct more than 0.05 from the black body line or outside 1000 to 25000 K; a rendering index of a light whose colour is more than
0.0054 from its reference, where the method has no meaning.
The calibration of the spectrometer is not judged.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

type Row3 = [f64; 3];

struct Grid {
    /// Wavelength and its share of the sum.
    w: Vec<(f64, f64)>,
    eye: Vec<Row3>,
    day: Vec<Row3>,
    samples: Vec<[f64; 14]>,
}

/// A row of a table between its steps of 5 nm.
fn between<const N: usize>(t: &[[f64; N]; 81], w: f64) -> [f64; N] {
    let p = ((w - 380.) / 5.).clamp(0., 80.);
    let i = (p.floor() as usize).min(79);
    let f = p - i as f64;
    std::array::from_fn(|k| t[i][k] + f * (t[i + 1][k] - t[i][k]))
}

/// The observer between its steps of 5 nm: the cubic of Lagrange through the four nearest rows.
fn observer(w: f64) -> Row3 {
    let p = ((w - 380.) / 5.).clamp(0., 80.);
    let i = (p.floor() as usize).saturating_sub(1).min(77);
    let u = p - i as f64;
    let part = [-(u - 1.) * (u - 2.) * (u - 3.) / 6., u * (u - 2.) * (u - 3.) / 2., -u * (u - 1.) * (u - 3.) / 2., u * (u - 1.) * (u - 2.) / 6.];
    std::array::from_fn(|k| (0..4).map(|j| part[j] * OBSERVER[i + j][k]).sum::<f64>())
}

impl Grid {
    fn new(w: &[f64]) -> Grid {
        let n = w.len();
        let share = |i: usize| (w[(i + 1).min(n - 1)] - w[i.saturating_sub(1)]) / 2.;
        Grid { w: (0..n).map(|i| (w[i], share(i))).collect(), eye: w.iter().map(|w| observer(*w)).collect(), day: w.iter().map(|w| between(&DAYLIGHT, *w)).collect(), samples: w.iter().map(|w| between(&SAMPLES, *w)).collect() }
    }
    /// X, Y, Z of a light, seen by itself or on a sample.
    fn sum(&self, s: &[f64], sample: Option<usize>) -> Row3 {
        let mut out = [0_f64; 3];
        for (i, v) in s.iter().enumerate() {
            let k = v * self.w[i].1 * sample.map_or(1., |n| self.samples[i][n]);
            for (o, e) in out.iter_mut().zip(&self.eye[i]) {
                *o += k * e;
            }
        }
        out
    }
    fn black(&self, t: f64) -> Vec<f64> {
        const C2: f64 = 1.4388e7;
        self.w.iter().map(|(w, _)| (w / 560.).powi(-5) * ((C2 / (560. * t)).exp() - 1.) / ((C2 / (w * t)).exp() - 1.)).collect()
    }
    fn daylight(&self, t: f64) -> Vec<f64> {
        let x = if t <= 7000. { -4.6070e9 / t.powi(3) + 2.9678e6 / t.powi(2) + 99.11 / t + 0.244063 } else { -2.0064e9 / t.powi(3) + 1.9018e6 / t.powi(2) + 247.48 / t + 0.237040 };
        let y = -3. * x * x + 2.870 * x - 0.275;
        let m = 0.0241 + 0.2562 * x - 0.7341 * y;
        let (a, b) = ((-1.3515 - 1.7703 * x + 5.9114 * y) / m, (0.0300 - 31.4424 * x + 30.0717 * y) / m);
        self.day.iter().map(|d| d[0] + a * d[1] + b * d[2]).collect()
    }
}

/// u, v of 1960.
fn uv(x: Row3) -> (f64, f64) {
    let q = x[0] + 15. * x[1] + 3. * x[2];
    (4. * x[0] / q, 6. * x[1] / q)
}

fn apart(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// The nearest black body: its temperature, and the distance to it with its sign.
fn nearest(g: &Grid, c: (f64, f64)) -> Option<(f64, f64)> {
    let far = |mired: f64| apart(uv(g.sum(&g.black(1e6 / mired), None)), c);
    // 25000 K to 1000 K in even steps of the logarithm.
    let at: Vec<f64> = (0..=200).map(|i| 40. * 25_f64.powf(f64::from(i) / 200.)).collect();
    let d: Vec<f64> = at.iter().map(|m| far(*m)).collect();
    let i = (0..d.len()).min_by(|a, b| d[*a].total_cmp(&d[*b]))?;
    if i == 0 || i == 200 {
        return None;
    }
    let (mut lo, mut hi) = (at[i - 1], at[i + 1]);
    for _ in 0..60 {
        let (a, b) = (lo + (hi - lo) / 3., hi - (hi - lo) / 3.);
        if far(a) < far(b) {
            hi = b;
        } else {
            lo = a;
        }
    }
    let t = 2e6 / (lo + hi);
    let line = uv(g.sum(&g.black(t), None));
    Some((t, apart(line, c).copysign(c.1 - line.1)))
}

/// R1 to R14 against a reference, and the distance of the two colours.
fn rendering(g: &Grid, s: &[f64], reference: &[f64]) -> ([f64; 14], f64) {
    let (white, white_r) = (g.sum(s, None), g.sum(reference, None));
    let (t, r) = (uv(white), uv(white_r));
    let cd = |p: (f64, f64)| ((4. - p.0 - 10. * p.1) / p.1, (1.708 * p.1 + 0.404 - 1.481 * p.0) / p.1);
    let (ct, cr) = (cd(t), cd(r));
    let point = |p: (f64, f64), y: f64| {
        let w = 25. * y.cbrt() - 17.;
        [w, 13. * w * (p.0 - r.0), 13. * w * (p.1 - r.1)]
    };
    let all = std::array::from_fn(|n| {
        let (a, b) = (g.sum(s, Some(n)), g.sum(reference, Some(n)));
        let p = cd(uv(a));
        let (c, d) = (p.0 * cr.0 / ct.0, p.1 * cr.1 / ct.1);
        let q = 16.518 + 1.481 * c - d;
        let one = point(((10.872 + 0.404 * c - 4. * d) / q, 5.520 / q), 100. * a[1] / white[1]);
        let two = point(uv(b), 100. * b[1] / white_r[1]);
        let e: f64 = one.iter().zip(&two).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt();
        100. - 4.6 * e
    });
    (all, apart(t, r))
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

fn read(path: &str) -> Result<(Vec<f64>, Vec<f64>, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["wavelength_nm", "power"] {
        return Err(format!("{path}: the heading is wavelength_nm,power"));
    }
    let mut p: Vec<(f64, f64)> = vec![];
    for (n, row) in &t.rows {
        let (w, v) = (tab::num(path, *n, "wavelength", &row[0])?, tab::num(path, *n, "power", &row[1])?);
        if v < 0. {
            return Err(format!("{path}: line {n}: a power below 0; take the dark signal off first"));
        }
        if p.last().is_some_and(|l| l.0 >= w) {
            return Err(format!("{path}: line {n}: the wavelengths have to rise"));
        }
        p.push((w, v));
    }
    let (Some(a), Some(b)) = (p.first().map(|x| x.0), p.last().map(|x| x.0)) else { return Err(format!("{path}: no rows")) };
    if a > 380. || b < 780. {
        return Err(format!("{path}: the spectrum runs from {} to {} nm; 380 to 780 nm are needed", fmt(a), fmt(b)));
    }
    if let Some(g) = p.windows(2).find(|g| g[1].0 - g[0].0 > 5. + 1e-9 && g[1].0 > 380. && g[0].0 < 780.) {
        return Err(format!("{path}: nothing between {} and {} nm; steps of 5 nm or finer are needed", fmt(g[0].0), fmt(g[1].0)));
    }
    let at: Vec<f64> = p.iter().map(|x| x.0).collect();
    if let Some(h) = quarter_report::gaps::in_sweep(&at, 380., 780.) {
        return Err(format!("{path}: nothing between {} and {} nm, where the file has a row every {} nm: a line of the light may stand there", fmt(h.from), fmt(h.to), fmt(h.usual)));
    }
    p.retain(|x| (380. ..=780.).contains(&x.0));
    if !p.iter().any(|x| x.1 > 0.) {
        return Err(format!("{path}: there is no light in it"));
    }
    let (w, v) = p.into_iter().unzip();
    Ok((w, v, t.dropped))
}

/// A number of the light: its name, its value with the doubt around it, or why there is none.
struct Number {
    name: String,
    at: Result<(f64, f64, f64), String>,
    digits: usize,
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let cli = parse("colour", args, 1)?;
    let (w, s, cut) = read(&cli.files[0])?;
    let g = Grid::new(&w);
    let x = g.sum(&s, None);
    let all: f64 = x.iter().sum();
    let c = uv(x);
    let mut numbers: Vec<Number> = vec![];
    for (name, v) in [("x", x[0] / all), ("y", x[1] / all), ("u'", c.0), ("v'", 1.5 * c.1)] {
        numbers.push(Number { name: name.into(), at: Ok((v, v - 0.0005, v + 0.0005)), digits: 4 });
    }
    let near = nearest(&g, c).ok_or("the colour has no nearest black body between 1000 and 25000 K".to_string()).and_then(|(t, d)| if d.abs() > 0.05 { Err(format!("the colour lies {d:.4} from the black body line; over 0.05 it has no colour temperature")) } else { Ok((t, d)) });
    numbers.push(Number { name: "cct".into(), at: near.clone().map(|(t, _)| (t, t * 0.998, t * 1.002)), digits: 0 });
    numbers.push(Number { name: "duv".into(), at: near.clone().map(|(_, d)| (d, d - 0.0005, d + 0.0005)), digits: 4 });
    let mut kind = "";
    let rendered = near.and_then(|(t, _)| {
        // Where the kind of reference changes, both are worked out and both count.
        let edge = (t - 5000.).abs() <= 0.002 * t;
        let mut out = vec![];
        if t < 5000. || edge {
            out.push(rendering(&g, &s, &g.black(t)));
            kind = "a black body";
        }
        if t >= 5000. || edge {
            out.push(rendering(&g, &s, &g.daylight(t)));
            kind = if edge { "a black body and daylight" } else { "daylight" };
        }
        match out.iter().find(|o| o.1 > 5.4e-3) {
            Some(o) => Err(format!("the colour lies {:.4} from its reference; over 0.0054 the rendering index has no meaning", o.1)),
            None => Ok(out.into_iter().map(|o| o.0).collect::<Vec<[f64; 14]>>()),
        }
    });
    let of = |f: &dyn Fn(&[f64; 14]) -> f64, doubt: f64| {
        rendered.clone().map(|r| {
            let v: Vec<f64> = r.iter().map(f).collect();
            let (lo, hi) = v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |m, v| (m.0.min(*v), m.1.max(*v)));
            (v[0], lo - doubt, hi + doubt)
        })
    };
    numbers.push(Number { name: "ra".into(), at: of(&|r| r[..8].iter().sum::<f64>() / 8., 0.5), digits: 1 });
    for n in 0..14 {
        numbers.push(Number { name: format!("r{}", n + 1), at: of(&|r| r[n], 1.), digits: 1 });
    }
    let show = |n: &Number| match &n.at {
        Ok((v, _, _)) => Ok(format!("{v:.*}{}", n.digits, if n.name == "cct" { " K" } else { "" })),
        Err(e) => Err(e.clone()),
    };
    let mut items = vec![];
    let mut asked: Vec<String> = vec![];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let l = span(cell)?;
        let n = numbers.iter().find(|n| n.name == l.name).ok_or_else(|| format!("\"{cell}\": the limits are on x, y, u', v', cct, duv, ra and r1 to r14"))?;
        let unit = if n.name == "cct" { "K" } else { "" };
        if l.unit != unit {
            return Err(format!("\"{cell}\": cct is in K, and the others have no unit"));
        }
        if asked.contains(&l.name) {
            return Err(format!("\"{cell}\": {} is limited twice; write a range", l.name));
        }
        asked.push(l.name.clone());
        items.push(match (&n.at, show(n)) {
            (Ok((_, a, b)), Ok(text)) => match l.verdict(*a, *b) {
                V::NotChecked => Item::nc(&n.name, format!("{text} against {}; closer than the doubt of the method", l.show())),
                v => Item::new(&n.name, v, format!("{text} against {}", l.show())),
            },
            (_, Err(e)) => Item::nc(&n.name, e),
            (Err(e), Ok(_)) => Item::nc(&n.name, e.clone()),
        });
    }
    for n in numbers.iter().filter(|n| !asked.contains(&n.name)) {
        items.push(match show(n) {
            Ok(t) => Item::tagged("Colour", &n.name, V::Pass, t),
            // A number that nobody asked for and that this light does not have is no open point.
            Err(e) => Item::tagged("None", &n.name, V::Pass, e),
        });
    }
    if cut {
        items.push(lost("wavelengths"));
    }
    let mut notes = vec!["The calibration of the spectrometer is not judged. A light with narrow lines needs a spectrum finer than its lines.".to_string()];
    if !kind.is_empty() {
        notes.push(format!("The reference of the rendering index is {kind}."));
    }
    Ok(finish(&format!("{} wavelengths from 380 to 780 nm.", w.len()), &notes, &items, cli.json))
}
