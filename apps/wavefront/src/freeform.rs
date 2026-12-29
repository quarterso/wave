//! `wave freeform SURFACE.csv` (row 87): a freeform surface from its terms: a conic base, an XY polynomial and Zernike terms; its sag at
//! points and as a map. `wave freeform SURFACE.csv MEASURED.csv` (row 88): a measured map against it, after the alignment that is typed.
//!
//!   z(x, y) = c r^2 / (1 + sqrt(1 - (1 + k) c^2 r^2)) + sum a_ij (x / R)^i (y / R)^j + sum b_nm Z_n^m(x / R, y / R)
//!
//! R is the normalization radius. The error is measured - design, along z. The alignment is a least squares fit of the named moves of the
//! part (piston, tilt, shift, clocking) by Gauss-Newton steps; moves that the shape cannot tell apart are refused.

use std::io::Write;

use super::cmd::*;
use super::rays::{mm, sag};
use super::zernike::{norm_n, zern};
use super::{fmt, norm, tab, Outcome};

pub const HELP: &str = "\
wave freeform: a freeform surface from its terms, its sag, and a measured map against it

usage:
  wave freeform SURFACE.csv, at 3 4 mm [, at 0 5 mm] [, grid 21 out to 10 mm --to map.csv] [--json]
  wave freeform SURFACE.csv MEASURED.csv, align piston tilt shift clocking, out to 10 mm, pv <= 2 um, rms <= 0.5 um [--json]

SURFACE.csv has the heading term,value. Lengths are mm:
  radius            base radius; inf or flat for a plane       conic            0 if it is not there
  normalization     radius R that x and y are divided by; needed with any term below
  x2y0, x1y1, ...   coefficients of (x / R)^i (y / R)^j, in mm
  zernike 2 0       coefficients of the Zernike term n m, in mm (m below 0 is the sine). Then also the line
  zernike scale     peak (the term is 1 at the edge) or rms (its rms over the circle is 1)
MEASURED.csv has the heading x_mm,y_mm,sag_um (or sag_mm), at any points. The design is worked out at each of them.
align nothing, or any of piston, tilt, shift (along x and y) and clocking (about z). It must be typed; what was taken out is shown. A move that
the shape cannot tell from the others (the clocking of a round surface) is refused.
out to 10 mm: points farther out are left out, and points must reach 0.9 of it all around (in each of 8 directions) and lie in every square
of a fifth of it that is inside the circle, or it is Not checked. So is a limit that holds when a place on the rim is over 1.75 mean steps between
the points and over 0.14 of the radius away from the nearest point. A map measured along even diameters can be Not checked for that with fewer
than 12 of them: the rim between two lines is not measured.

exit codes: 0 all held, 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

struct Surface {
    c: f64,
    k: f64,
    r: f64,
    /// Powers of x and y, coefficient.
    xy: Vec<(i32, i32, f64)>,
    /// n, m, coefficient of the term as `zern` gives it.
    z: Vec<(i32, i32, f64)>,
}

impl Surface {
    /// Sag in mm; None where the base has no surface or a Zernike term leaves its circle.
    fn at(&self, x: f64, y: f64) -> Option<f64> {
        let mut s = sag(self.c, self.k, x.hypot(y))?;
        let (u, v) = (x / self.r, y / self.r);
        for (i, j, a) in &self.xy {
            s += a * u.powi(*i) * v.powi(*j);
        }
        if !self.z.is_empty() && u.hypot(v) > 1. + 1e-9 {
            return None;
        }
        for (n, m, b) in &self.z {
            s += b * zern(*n, *m, u, v);
        }
        Some(s)
    }
}

/// "x2y0"
fn powers(t: &str) -> Option<(i32, i32)> {
    let (i, j) = t.strip_prefix('x')?.split_once('y')?;
    let one = |s: &str| s.parse::<u8>().ok().filter(|p| *p <= 20).map(i32::from);
    let p = (one(i)?, one(j)?);
    (p != (0, 0)).then_some(p)
}

fn read(path: &str) -> Result<(Surface, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["term", "value"] {
        return Err(format!("{path}: the heading is term,value"));
    }
    let (mut c, mut k, mut r, mut peak) = (None, None, None, None);
    let (mut xy, mut z) = (vec![], vec![]);
    let mut seen: Vec<String> = vec![];
    for (n, row) in &t.rows {
        // The minus sign of a Zernike m has to stay, so norm() is not used.
        let term = row[0].to_lowercase().replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
        if seen.contains(&term) {
            return Err(format!("{path}: line {n}: {term} is there twice"));
        }
        seen.push(term.clone());
        if term == "zernike scale" {
            peak = Some(match row[1].to_lowercase().as_str() {
                "peak" => true,
                "rms" => false,
                _ => return Err(format!("{path}: line {n}: the zernike scale is peak or rms")),
            });
            continue;
        }
        if term == "radius" && super::radius::is_flat(&row[1]) {
            c = Some(0.);
            continue;
        }
        let v = tab::num(path, *n, &term, &row[1])?;
        match term.as_str() {
            "radius" if v != 0. => c = Some(1. / v),
            "conic" => k = Some(v),
            "normalization" if v > 0. => r = Some(v),
            _ => {
                if let Some((i, j)) = powers(&term) {
                    xy.push((i, j, v));
                } else if let Some(nm) = term.strip_prefix("zernike ") {
                    // A word that is no number refuses the line: "zernike 2 0 um" is not in mm.
                    let p: Vec<i32> = nm.split(' ').map(|x| x.parse::<i32>().ok()).collect::<Option<Vec<i32>>>().unwrap_or_default();
                    match p.as_slice() {
                        [a, b] if (0..=12).contains(a) && b.abs() <= *a && (a - b) % 2 == 0 => z.push((*a, *b, v)),
                        _ => return Err(format!("{path}: line {n}: a Zernike term is zernike n m, n up to 12, m from -n to n in steps of 2")),
                    }
                } else {
                    return Err(format!("{path}: line {n}: \"{term}\" with {} is not a term of a freeform surface", row[1]));
                }
            }
        }
    }
    let c = c.ok_or_else(|| format!("{path}: the radius is missing; write inf for a flat base"))?;
    if (!xy.is_empty() || !z.is_empty()) && r.is_none() {
        return Err(format!("{path}: the normalization radius is missing"));
    }
    if !z.is_empty() {
        let peak = peak.ok_or_else(|| format!("{path}: write zernike scale,peak or zernike scale,rms: the same coefficient means two shapes"))?;
        if peak {
            z.iter_mut().for_each(|t| t.2 /= norm_n(t.0, t.1));
        }
    }
    Ok((Surface { c, k: k.unwrap_or(0.), r: r.unwrap_or(1.), xy, z }, t.dropped))
}

/// x, y and sag in mm.
fn map(path: &str) -> Result<(Vec<[f64; 3]>, bool), String> {
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    let k = match t.head.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["x_mm", "y_mm", "sag_um"] => 1e-3,
        ["x_mm", "y_mm", "sag_mm"] => 1.,
        _ => return Err(format!("{path}: the heading is x_mm,y_mm,sag_um or x_mm,y_mm,sag_mm")),
    };
    let mut out = vec![];
    for (n, r) in &t.rows {
        out.push([tab::num(path, *n, "x", &r[0])?, tab::num(path, *n, "y", &r[1])?, tab::num(path, *n, "sag", &r[2])? * k]);
    }
    // A point that stands twice counts twice in the rms, and copies of the good points would pull it down.
    let mut places: Vec<(f64, f64)> = out.iter().map(|q: &[f64; 3]| (q[0] + 0., q[1] + 0.)).collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    if let Some(w) = places.windows(2).find(|w| w[0] == w[1]) {
        return Err(format!("{path}: the point x {} y {} mm is given twice", fmt(w[0].0), fmt(w[0].1)));
    }
    Ok((out, t.dropped))
}

/// The moves of the part: piston, tilt x, tilt y, shift x, shift y, clocking (radian).
type Moves = [f64; 6];

/// Measured less design at each point, with the design moved. None where the design has no surface.
fn errors(s: &Surface, p: &[[f64; 3]], m: &Moves) -> Option<Vec<f64>> {
    let (sin, cos) = m[5].sin_cos();
    p.iter()
        .map(|q| {
            let (x, y) = (q[0] - m[3], q[1] - m[4]);
            // The part is turned by the clocking, so its own frame is turned back.
            s.at(cos * x + sin * y, cos * y - sin * x).map(|z| q[2] - z - m[0] - m[1] * q[0] - m[2] * q[1])
        })
        .collect()
}

/// Least squares over the free moves.
fn fit(s: &Surface, p: &[[f64; 3]], free: &[usize]) -> Result<Moves, String> {
    let gone = || "the design has no surface at some of the points".to_string();
    let mut m: Moves = [0.; 6];
    if free.is_empty() {
        return Ok(m);
    }
    let far = p.iter().map(|q| q[0].hypot(q[1])).fold(0., f64::max).max(1e-6);
    for _ in 0..30 {
        let e = errors(s, p, &m).ok_or_else(gone)?;
        let mut cols: Vec<Vec<f64>> = vec![];
        for i in free {
            // A step inwards and outwards; the size follows the move.
            let h = [1e-6, 1e-6 / far, 1e-6 / far, 1e-4, 1e-4, 1e-5][*i];
            let (mut a, mut b) = (m, m);
            a[*i] += h;
            b[*i] -= h;
            let (a, b) = (errors(s, p, &a).ok_or_else(gone)?, errors(s, p, &b).ok_or_else(gone)?);
            cols.push(a.iter().zip(&b).map(|(a, b)| (a - b) / (2. * h)).collect());
        }
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
        // Columns of length 1, so that the pivots say how far the moves can be told apart.
        let len: Vec<f64> = cols.iter().map(|c| dot(c, c).sqrt()).collect();
        let same = || "the shape cannot tell the named moves apart (the clocking of a round surface, or shift and tilt of a sphere); align fewer".to_string();
        // One micrometer or 1 mrad has to move the surface by more than rounding.
        if len.iter().any(|l| *l < 1e-9) {
            return Err(same());
        }
        let n = free.len();
        let mut a: Vec<Vec<f64>> = (0..n).map(|i| (0..n).map(|j| dot(&cols[i], &cols[j]) / len[i] / len[j]).collect()).collect();
        let mut b: Vec<f64> = (0..n).map(|i| -dot(&cols[i], &e) / len[i]).collect();
        // Elimination in order: with columns of length 1 a pivot is the share of a move that the ones before it do not explain.
        for c in 0..n {
            if a[c][c] < 1e-5 {
                return Err(same());
            }
            for r in c + 1..n {
                let f = a[r][c] / a[c][c];
                for k in c..n {
                    let v = a[c][k];
                    a[r][k] -= f * v;
                }
                b[r] -= f * b[c];
            }
        }
        let mut x = vec![0_f64; n];
        for c in (0..n).rev() {
            let known: f64 = (c + 1..n).map(|k| a[c][k] * x[k]).sum();
            x[c] = (b[c] - known) / a[c][c];
        }
        for (i, k) in free.iter().enumerate() {
            m[*k] += x[i] / len[i];
        }
        let scale = (p.len() as f64).sqrt();
        // The last step moved the surface by less than 0.01 nm rms.
        if x.iter().all(|v| v.abs() / scale < 1e-8) {
            return Ok(m);
        }
    }
    Err("the alignment does not settle; the part may be far from its place, so align it by hand first".into())
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    match work(args) {
        Ok(o) => o,
        Err(e) => bad(&e),
    }
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let (mut to, mut words) = (None, vec![]);
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--to" {
            i += 1;
            match args.get(i) {
                Some(p) if to.is_none() && p.to_lowercase().ends_with(".csv") => to = Some(p.clone()),
                _ => return Err("--to takes one new file name ending in .csv".into()),
            }
        } else {
            words.push(args[i].clone());
        }
        i += 1;
    }
    let second = words.iter().filter(|w| *w != "--json").nth(1).is_some_and(|w| w.trim_end_matches(',').to_lowercase().ends_with(".csv"));
    let cli = parse("freeform", &words, if second { 2 } else { 1 })?;
    let (s, cut) = read(&cli.files[0])?;
    let all: Vec<&str> = cli.lines.iter().flat_map(|l| cells(l)).collect();
    if second {
        if to.is_some() {
            return Err("--to writes the map of the design; leave the measured file out".into());
        }
        return against(&s, cut, &cli, &all);
    }
    let mut items = vec![];
    let mut grid = None;
    for cell in &all {
        let low = cell.to_lowercase();
        let w: Vec<&str> = low.split_whitespace().collect();
        match w.as_slice() {
            ["at", x, y, u] => {
                let (Some(x), Some(y)) = (mm(&format!("{x} {u}")), mm(&format!("{y} {u}"))) else { return Err(format!("\"{cell}\": write it as at 3 4 mm")) };
                let what = format!("sag at {} {} mm", fmt(x), fmt(y));
                items.push(match s.at(x, y) {
                    Some(z) => Item::tagged("Sag", &what, V::Pass, format!("{} mm", fmt(z))),
                    None => Item::nc(&what, "the surface does not reach there".into()),
                });
            }
            ["grid", n, "out", "to", r, u] => {
                let n = n.parse::<usize>().ok().filter(|n| (3..=1001).contains(n)).ok_or_else(|| format!("\"{cell}\": a grid has 3 to 1001 points on a side"))?;
                let r = mm(&format!("{r} {u}")).filter(|r| *r > 0.).ok_or_else(|| format!("\"{cell}\": write it as grid 21 out to 10 mm"))?;
                if grid.replace((n, r)).is_some() {
                    return Err("one grid at a time".into());
                }
            }
            _ => return Err(format!("\"{cell}\" is not read by freeform; see: wave freeform --help")),
        }
    }
    let mut notes = vec![];
    match (grid, to) {
        (Some((n, r)), Some(p)) => {
            let mut text = String::from("x_mm,y_mm,sag_mm\n");
            let mut points = 0;
            for j in 0..n {
                for i in 0..n {
                    let at = |k: usize| r * (2. * k as f64 / (n - 1) as f64 - 1.);
                    let (x, y) = (at(i), at(j));
                    if x.hypot(y) > r * (1. + 1e-9) {
                        continue;
                    }
                    let z = s.at(x, y).ok_or_else(|| format!("the surface does not reach {} {} mm, so no map was written", fmt(x), fmt(y)))?;
                    points += 1;
                    text.push_str(&format!("{x},{y},{z}\n"));
                }
            }
            if cut {
                return Ok(finish("No map.", &[], &[lost("terms")], cli.json));
            }
            // create_new: a file that is there is never written over.
            std::fs::OpenOptions::new().write(true).create_new(true).open(&p).and_then(|mut f| f.write_all(text.as_bytes())).map_err(|e| format!("{p} could not be written: {e}"))?;
            items.push(Item::tagged("Map", "sag", V::Pass, format!("{points} points out to {} mm", fmt(r))));
            notes.push(format!("Written to {p}."));
        }
        (None, None) => {}
        _ => return Err("a grid needs --to map.csv, and --to needs a grid: grid 21 out to 10 mm".into()),
    }
    if items.is_empty() {
        return Err("say where the sag is wanted: at 3 4 mm, or grid 21 out to 10 mm with --to map.csv".into());
    }
    if cut {
        items.push(lost("terms"));
    }
    Ok(finish(&describe(&s), &notes, &items, cli.json))
}

fn describe(s: &Surface) -> String {
    let base = if s.c == 0. { "flat base".to_string() } else { format!("base radius {} mm, conic {}", fmt(1. / s.c), fmt(s.k)) };
    format!("Freeform surface: {base}, {} XY terms, {} Zernike terms.", s.xy.len(), s.z.len())
}

/// A measured map against the design (row 88).
fn against(s: &Surface, cut: bool, cli: &Cli, all: &[&str]) -> Result<Outcome, String> {
    let (mut free, mut reach): (Option<Vec<usize>>, Option<f64>) = (None, None);
    let mut limits: Vec<(String, f64)> = vec![];
    for cell in all {
        let low = norm(cell);
        if let Some(t) = low.strip_prefix("align ") {
            let mut f = vec![];
            for w in t.split(' ') {
                let add: &[usize] = match w {
                    "nothing" if t == "nothing" => &[],
                    "piston" => &[0],
                    "tilt" => &[1, 2],
                    "shift" => &[3, 4],
                    "clocking" => &[5],
                    _ => return Err(format!("\"{cell}\": align nothing, or piston, tilt, shift and clocking")),
                };
                f.extend_from_slice(add);
            }
            f.sort_unstable();
            if f.windows(2).any(|w| w[0] == w[1]) || free.replace(f).is_some() {
                return Err(format!("\"{cell}\": a move is given twice"));
            }
        } else if let Some(t) = low.strip_prefix("out to ") {
            let r = mm(t).filter(|r| *r > 0.).ok_or_else(|| format!("\"{cell}\": write it as out to 10 mm"))?;
            if reach.replace(r).is_some() {
                return Err(format!("\"{cell}\": given twice"));
            }
        } else {
            let l = limit(cell)?;
            match mm(&format!("{} {}", l.value, l.unit)) {
                Some(v) if (l.name == "pv" || l.name == "rms") && l.op == Op::Le && v >= 0. && !limits.iter().any(|x| x.0 == l.name) => limits.push((l.name, v)),
                _ => return Err(format!("\"{cell}\": the limits are pv <= and rms <= a length, each once")),
            }
        }
    }
    let free = free.ok_or("say what may be aligned: align nothing, or align piston tilt shift clocking")?;
    let reach = reach.ok_or("say how far the surface counts: out to 10 mm")?;
    if limits.is_empty() {
        return Err("a limit is needed: pv <= 2 um or rms <= 0.5 um".into());
    }
    let (mut p, dropped) = map(&cli.files[1])?;
    let read = p.len();
    p.retain(|q| q[0].hypot(q[1]) <= reach * (1. + 1e-9));
    if p.len() < 10_usize.max(3 * free.len()) {
        return Err(format!("{} points lie inside {} mm; at least {} are needed", p.len(), fmt(reach), 10_usize.max(3 * free.len())));
    }
    let m = match fit(s, &p, &free) {
        Ok(m) => m,
        Err(e) => return Ok(finish(&describe(s), &[], &[Item::nc("alignment", e)], cli.json)),
    };
    let Some(e) = errors(s, &p, &m) else { return Ok(finish(&describe(s), &[], &[Item::nc("surface", "the design has no surface at some of the points".into())], cli.json)) };
    let n = e.len() as f64;
    let high = e.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let low = e.iter().copied().fold(f64::INFINITY, f64::min);
    let (pv, rms) = (high - low, (e.iter().map(|v| v * v).sum::<f64>() / n).sqrt());
    // Each eighth of the circle needs a point near the edge.
    let mut sides = [false; 8];
    for q in p.iter().filter(|q| q[0].hypot(q[1]) >= 0.9 * reach) {
        let a = q[1].atan2(q[0]).to_degrees() + 360. + 22.5;
        sides[((a / 45.).floor() as usize) % 8] = true;
    }
    let bare = sides.iter().filter(|s| !**s).count();
    let (empty, squares) = holes(&p.iter().map(|q| (q[0], q[1])).collect::<Vec<_>>(), reach);
    let rim = bare_rim(&p.iter().map(|q| (q[0], q[1])).collect::<Vec<_>>(), reach);
    let mut items = vec![];
    for (name, lim) in &limits {
        let v = if name == "pv" { pv } else { rms };
        let text = format!("{} um against <= {} um", d3(v * 1000.), fmt(lim * 1000.));
        let ok = Op::Le.holds(v, *lim);
        items.push(if ok && bare > 0 {
            Item::nc(name, format!("{text}; the points do not reach the edge in {bare} of 8 directions"))
        } else if ok && empty > 0 {
            Item::nc(name, format!("{text}; {empty} of {squares} squares of {} mm inside the circle hold no point", fmt(reach / 5.)))
        } else if let (true, Some(why)) = (ok, &rim) {
            Item::nc(name, format!("{text}; {why}"))
        } else {
            Item::new(name, if ok { V::Pass } else { V::Fail }, text)
        });
    }
    if cut {
        items.push(lost("terms"));
    }
    if dropped {
        items.push(lost("points"));
    }
    let mut out = vec![];
    for i in &free {
        out.push(match i {
            0 => format!("piston {} um", d3(m[0] * 1000.)),
            1 => format!("tilt {} um/mm along x", d3(m[1] * 1000.)),
            2 => format!("tilt {} um/mm along y", d3(m[2] * 1000.)),
            3 => format!("shift {} mm along x", fmt(m[3])),
            4 => format!("shift {} mm along y", fmt(m[4])),
            _ => format!("clocking {} deg", fmt(m[5].to_degrees())),
        });
    }
    let notes = vec![
        if out.is_empty() { "Nothing was aligned.".to_string() } else { format!("Taken out: {}.", out.join(", ")) },
        format!("{} of {read} points lie inside {} mm. The error is along z, and nothing is known between the points.", p.len(), fmt(reach)),
    ];
    Ok(finish(&describe(s), &notes, &items, cli.json))
}
