//! `wave figure MAP.csv, wavelength 632.8 nm, out to 10 mm, order 4, irregularity <= 0.5 fringes at 546.07 nm` (rows 114 and 115): the figure of a
//! surface from an interferometer: four pictures of the fringes a quarter step apart, a phase map or a map of heights.
//!
//! Light goes to the surface and back, so a height h is a phase of 4 pi h / wavelength and one fringe is half a wavelength of height.
//! Four steps: I_k = A + B cos(phase + (k - 1) pi / 2), so phase = atan2(I4 - I2, I1 - I3). The phase is known up to whole turns, and is made
//! continuous from the middle outwards over neighbours on the grid; two neighbours that differ by half a turn cannot be put in order.
//!
//! Power is the sphere of the least squares fit of 1, x, y and r^2: its height at the edge over the middle. Irregularity is highest less lowest of
//! what is left. Astigmatism is highest less lowest of the terms x^2 - y^2 and 2 x y, fitted together with the four.
//!
//! With the word `transmitted` the map is the wavefront behind a lens or a window. It is what it is: no light came back from a surface, so
//! nothing is halved or doubled, and a wave is a whole wavelength.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f64::consts::PI;

use super::cmd::*;
use super::design::solve;
use super::rays::mm;
use super::zernike::zern;
use super::{digits, fmt, norm, number_and_unit, same, tab, Outcome};

pub const HELP: &str = "\
wave figure: the figure of a surface from interferometer fringes, or a transmitted wavefront map, in waves and against the drawing

usage:
  wave figure MAP.csv, wavelength 632.8 nm, out to 10 mm [, order 4] [, power <= 3 fringes at 546.07 nm] [, irregularity <= 100 nm]
              [, astigmatism <= 0.5 fringes at 546.07 nm] [, rms <= 20 nm] [--json]
  wave figure MAP.csv, transmitted, wavelength 632.8 nm, out to 10 mm [, order 4] [, rms <= 0.07 waves] [, pv <= 0.25 waves]
              [, power <= 1 waves] [, astigmatism <= 100 nm] [--json]

MAP.csv has x_mm,y_mm and then
  i1,i2,i3,i4      brightness in four pictures of the fringes, the phase moved by a quarter turn from one to the next; points on a square grid
  phase_rad        the phase, already continuous
  height_nm        the height of the surface
wavelength is that of the interferometer; it does not matter for height_nm except to show waves. The test reflects once from the surface.
out to 10 mm is the radius that counts, from x 0, y 0. order 4 also lists the Zernike terms up to n = 4 (rms normalized).
Limits, in nm, um, or fringes at a wavelength (one fringe is half a wavelength of height):
  power          size of the sphere in the surface, at the edge          irregularity   highest less lowest without piston, tilt and power
  astigmatism    highest less lowest of the astigmatism                  rms            rms of the irregularity
Which way the phase was moved is not known, so high and low may be swapped; sizes do not change. Errors of the reference are not taken out.
transmitted: the map is the wavefront behind a lens or a window, not a surface. MAP.csv has x_mm,y_mm and then
  wavefront_waves  in waves at the wavelength of the line          wavefront_nm   in nm
  Piston, tilt and power are removed by least squares, and rms and pv (highest less lowest) are of what is left. Limits are in waves, nm or
  um. The map is for light that went through once: when it went through twice and the instrument did not halve the map, halve it first.
Not checked: fringes too close to be put in order, dim fringes, or points that do not reach 0.9 of the radius in each of 8 directions.
A limit that holds is Not checked too when the map has a hole: a square of two steps between the points, inside the radius, without a point.
The same when a place on the rim is over 1.75 mean steps between the points and over 0.14 of the radius away from the nearest point.
A map measured along even diameters can be Not checked for that with fewer than 12 of them: the rim between two lines is not measured.
A map that has a point twice is refused.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

/// x, y in mm and the height in nm, or why there is none.
fn heights(path: &str, t: &tab::Table, wave: f64, reach: f64, through: bool) -> Result<Result<Vec<[f64; 3]>, String>, String> {
    let head: Vec<&str> = t.head.iter().map(String::as_str).collect();
    let frames = head == ["x_mm", "y_mm", "i1", "i2", "i3", "i4"];
    let k = match head.as_slice() {
        ["x_mm", "y_mm", "wavefront_waves"] if through => wave,
        ["x_mm", "y_mm", "wavefront_nm"] if through => 1.,
        _ if through => return Err(format!("{path}: the heading of a transmitted wavefront is x_mm,y_mm and then wavefront_waves or wavefront_nm. A map of heights or phases is a surface: leave out the cell transmitted")),
        ["x_mm", "y_mm", "wavefront_waves" | "wavefront_nm"] => return Err(format!("{path}: this map is a wavefront and not a surface; add the cell transmitted")),
        ["x_mm", "y_mm", "height_nm"] => 1.,
        ["x_mm", "y_mm", "phase_rad"] => wave / (4. * PI),
        _ if frames => wave / (4. * PI),
        _ => return Err(format!("{path}: the heading is x_mm,y_mm and then height_nm, phase_rad or i1,i2,i3,i4")),
    };
    let mut rows: Vec<Vec<f64>> = vec![];
    for (n, r) in &t.rows {
        let v = r.iter().zip(&head).map(|(c, h)| tab::num(path, *n, h, c)).collect::<Result<Vec<f64>, String>>()?;
        if v[0].hypot(v[1]) <= reach * (1. + 1e-9) {
            rows.push(v);
        }
    }
    // A point that counts twice draws the rms to its side.
    let mut places: Vec<(f64, f64)> = rows.iter().map(|v| (v[0] + 0., v[1] + 0.)).collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    if let Some(w) = places.windows(2).find(|w| w[0] == w[1]) {
        return Err(format!("{path}: the point x {} mm, y {} mm is given twice; each point counts once", fmt(w[0].0), fmt(w[0].1)));
    }
    if rows.len() < 30 {
        return Err(format!("{path}: {} points lie inside the radius; at least 30 are needed", rows.len()));
    }
    if !frames {
        return Ok(Ok(rows.iter().map(|v| [v[0], v[1], v[2] * k]).collect()));
    }
    // The grid: the smallest step between different x and y.
    let pitch = |i: usize| {
        let mut v: Vec<f64> = rows.iter().map(|r| r[i]).collect();
        v.sort_by(f64::total_cmp);
        v.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > 1e-6 * reach).fold(f64::INFINITY, f64::min)
    };
    let step = pitch(0).min(pitch(1));
    if !step.is_finite() {
        return Err(format!("{path}: the points do not make a grid"));
    }
    let mut at: BTreeMap<(i64, i64), usize> = BTreeMap::new();
    let origin = (rows[0][0], rows[0][1]);
    for (n, r) in rows.iter().enumerate() {
        let (a, b) = ((r[0] - origin.0) / step, (r[1] - origin.1) / step);
        if (a - a.round()).abs() > 0.01 || (b - b.round()).abs() > 0.01 {
            return Err(format!("{path}: pictures of fringes need points on a square grid"));
        }
        if at.insert((a.round() as i64, b.round() as i64), n).is_some() {
            return Err(format!("{path}: a point is given twice"));
        }
    }
    let wrapped: Vec<f64> = rows.iter().map(|r| (r[5] - r[3]).atan2(r[2] - r[4])).collect();
    let contrast: Vec<f64> = rows.iter().map(|r| (r[5] - r[3]).hypot(r[2] - r[4]) / 2.).collect();
    let top = contrast.iter().copied().fold(0., f64::max);
    if !(top > 0.) || contrast.iter().any(|c| *c < 0.1 * top) {
        return Ok(Err("some points have fringes with less than a tenth of the best contrast, and their phase is not known".into()));
    }
    let mut phase: Vec<Option<f64>> = vec![None; rows.len()];
    let first = (0..rows.len()).min_by(|a, b| rows[*a][0].hypot(rows[*a][1]).total_cmp(&rows[*b][0].hypot(rows[*b][1]))).unwrap_or(0);
    let place: BTreeMap<usize, (i64, i64)> = at.iter().map(|(p, n)| (*n, *p)).collect();
    phase[first] = Some(wrapped[first]);
    let mut queue = VecDeque::from([first]);
    while let Some(n) = queue.pop_front() {
        let (Some(p), Some((i, j))) = (phase[n], place.get(&n).copied()) else { continue };
        for q in [(i + 1, j), (i - 1, j), (i, j + 1), (i, j - 1)] {
            let Some(m) = at.get(&q).copied() else { continue };
            let turns = ((p - wrapped[m]) / (2. * PI)).round();
            let v = wrapped[m] + 2. * PI * turns;
            match phase[m] {
                None => {
                    phase[m] = Some(v);
                    queue.push_back(m);
                }
                // Another way round gave a different number of turns.
                Some(old) if (old - v).abs() > 1e-6 => return Ok(Err("the fringes cannot be put in order: two ways to a point give different counts. Use finer points or less tilt".into())),
                Some(_) => {}
            }
            if (v - p).abs() > 0.8 * PI {
                return Ok(Err("the fringes are too close: from one point to the next the phase moves by nearly half a turn. Use finer points or less tilt".into()));
            }
        }
    }
    let mut out = vec![];
    for (r, p) in rows.iter().zip(&phase) {
        let Some(p) = p else { return Ok(Err("the points fall into separate patches, and the count of fringes between them is not known".into())) };
        out.push([r[0], r[1], p * k]);
    }
    Ok(Ok(out))
}

/// The squares, two mean steps between the points wide, that lie inside the circle and hold no point, and their side in mm.
fn gaps(p: &[[f64; 3]], reach: f64) -> (usize, f64) {
    let side = 2. * reach * (PI / p.len() as f64).sqrt();
    let held: BTreeSet<(i64, i64)> = p.iter().map(|q| ((q[0] / side).floor() as i64, (q[1] / side).floor() as i64)).collect();
    let n = (reach / side).ceil() as i64;
    let far = |k: i64| (k as f64).abs().max(((k + 1) as f64).abs()) * side;
    let mut empty = 0;
    for i in -n..n {
        for j in -n..n {
            if far(i).hypot(far(j)) <= reach && !held.contains(&(i, j)) {
                empty += 1;
            }
        }
    }
    (empty, side)
}

/// Least squares of the heights over the functions; None when the points cannot tell them apart.
fn fit(rows: &[Vec<f64>], z: &[f64]) -> Option<Vec<f64>> {
    let (n, count) = (rows[0].len(), rows.len() as f64);
    let mut a = vec![vec![0_f64; n]; n];
    let mut b = vec![0_f64; n];
    for (r, z) in rows.iter().zip(z) {
        for i in 0..n {
            for j in 0..n {
                a[i][j] += r[i] * r[j] / count;
            }
            b[i] += r[i] * z / count;
        }
    }
    // The functions are of size 1 on the circle: a combination that is nearly nothing at every point has no coefficient.
    let mut test = a.clone();
    for c in 0..n {
        if test[c][c] < 1e-6 {
            return None;
        }
        for r in c + 1..n {
            let f = test[r][c] / test[c][c];
            for k in c..n {
                let v = test[c][k];
                test[r][k] -= f * v;
            }
        }
    }
    solve(a, b)
}

/// A limit in nm.
fn nanometers(cell: &str, l: &Limit) -> Result<f64, String> {
    if l.unit.to_lowercase().starts_with("fringe") {
        let w = l.unit.split_once(" at ").and_then(|(_, w)| mm(w)).filter(|w| *w > 0.).ok_or_else(|| format!("\"{cell}\": say at which wavelength: 3 fringes at 546.07 nm"))?;
        return Ok(l.value * w * 1e6 / 2.);
    }
    mm(&format!("{} {}", l.value, l.unit)).map(|v| v * 1e6).ok_or_else(|| format!("\"{cell}\": a limit is in nm, um or fringes at a wavelength"))
}

/// A limit of a transmitted wavefront, in nm.
fn path_length(cell: &str, l: &Limit, wave: f64) -> Result<f64, String> {
    let unit = l.unit.to_lowercase();
    let Some(at) = unit.strip_prefix("waves").or_else(|| unit.strip_prefix("wave")).map(str::trim) else {
        return mm(&format!("{} {}", l.value, l.unit)).map(|v| v * 1e6).ok_or_else(|| format!("\"{cell}\": a limit on a transmitted wavefront is in waves, nm or um"));
    };
    if !at.is_empty() {
        let w = at.strip_prefix("at ").and_then(mm).map(|w| w * 1e6).ok_or_else(|| format!("\"{cell}\": write it as 0.07 waves, or 0.07 waves at {} nm", fmt(wave)))?;
        if !same(w, wave) {
            return Err(format!("\"{cell}\": the map was measured at {} nm, and a lens has a different wavefront at {} nm", fmt(wave), fmt(w)));
        }
    }
    Ok(l.value * wave)
}

/// A number with the digits that tell it from its limit.
fn told(v: f64, places: usize, lim: Option<f64>) -> String {
    let t = format!("{v:.places$}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    digits(v, if t == "-0" { "0" } else { t }, None, lim)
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
    let cli = parse("figure", args, 1)?;
    let (mut wave, mut reach, mut order) = (None, None, None);
    let mut asked: Vec<(&str, Limit)> = vec![];
    let mut through = false;
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = norm(cell);
        let twice = if cell.contains("<=") || cell.contains(">=") {
            let l = limit(cell)?;
            let there = asked.iter().any(|x| x.1.name == l.name);
            asked.push((cell, l));
            there
        } else if low == "transmitted" || low == "transmitted wavefront" {
            std::mem::replace(&mut through, true)
        } else if let Some(w) = low.strip_prefix("wavelength ") {
            wave.replace(mm(w).map(|w| w * 1e6).filter(|w| *w > 0.).ok_or_else(|| format!("\"{cell}\": write it as wavelength 632.8 nm"))?).is_some()
        } else if let Some(r) = low.strip_prefix("out to ") {
            reach.replace(mm(r).filter(|r| *r > 0.).ok_or_else(|| format!("\"{cell}\": write it as out to 10 mm"))?).is_some()
        } else if let Some(n) = low.strip_prefix("order ") {
            order.replace(number_and_unit(n).filter(|(v, u)| u.is_empty() && v.fract() == 0. && (2. ..=8.).contains(v)).map(|x| x.0 as i32).ok_or_else(|| format!("\"{cell}\": the order is 2 to 8"))?).is_some()
        } else {
            return Err(format!("\"{cell}\" is not read by figure; see: wave figure --help"));
        };
        if twice {
            return Err(format!("\"{cell}\": given twice"));
        }
    }
    let wave: f64 = wave.ok_or("the wavelength of the interferometer is needed: wavelength 632.8 nm")?;
    let reach: f64 = reach.ok_or("say how far the map counts: out to 10 mm")?;
    let mut limits: Vec<(&str, f64)> = vec![];
    // Highest less lowest of what is left has its own name on a surface.
    let spread = if through { "pv" } else { "irregularity" };
    for (cell, l) in &asked {
        let name = ["power", spread, "astigmatism", "rms"].into_iter().find(|n| *n == l.name).filter(|_| l.op == Op::Le && l.value >= 0.);
        let name = name.ok_or_else(|| format!("\"{cell}\": the limits are power, {spread}, astigmatism and rms, each <= a {}", if through { "size" } else { "height" }))?;
        limits.push((name, if through { path_length(cell, l, wave)? } else { nanometers(cell, l)? }));
    }
    let path = &cli.files[0];
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    let not = |why: String| Ok(finish("No figure.", &[], &[Item::nc("figure", why)], cli.json));
    let p = match heights(path, &t, wave, reach, through)? {
        Ok(p) => p,
        Err(why) => return not(why),
    };
    let z: Vec<f64> = p.iter().map(|q| q[2]).collect();
    let unit: Vec<(f64, f64)> = p.iter().map(|q| (q[0] / reach, q[1] / reach)).collect();
    let few = || "the points do not spread over the circle, so the figure cannot be found".to_string();
    let four: Vec<Vec<f64>> = unit.iter().map(|(x, y)| vec![1., *x, *y, x * x + y * y]).collect();
    let six: Vec<Vec<f64>> = unit.iter().map(|(x, y)| vec![1., *x, *y, x * x + y * y, x * x - y * y, 2. * x * y]).collect();
    let (Some(a), Some(b)) = (fit(&four, &z), fit(&six, &z)) else { return not(few()) };
    let left: Vec<f64> = four.iter().zip(&z).map(|(r, z)| z - r.iter().zip(&a).map(|(r, a)| r * a).sum::<f64>()).collect();
    let pv = left.iter().copied().fold(f64::NEG_INFINITY, f64::max) - left.iter().copied().fold(f64::INFINITY, f64::min);
    let rms = (left.iter().map(|v| v * v).sum::<f64>() / left.len() as f64).sqrt();
    let found = [("power", a[3]), (spread, pv), ("astigmatism", 2. * b[4].hypot(b[5])), ("rms", rms)];
    let mut sides = [false; 8];
    for (x, y) in unit.iter().filter(|(x, y)| x.hypot(*y) >= 0.9) {
        sides[(((y.atan2(*x).to_degrees() + 382.5) / 45.).floor() as usize) % 8] = true;
    }
    let bare = sides.iter().filter(|s| !**s).count();
    let (empty, side) = gaps(&p, reach);
    let rim = bare_rim(&p.iter().map(|q| (q[0], q[1])).collect::<Vec<_>>(), reach);
    let mut items = vec![];
    for (name, v) in found {
        let lim = limits.iter().find(|l| l.0 == name).map(|l| l.1);
        items.push(if through {
            Item::tagged("Wavefront", name, V::Pass, format!("{} waves at {} nm, {} nm", told(v / wave, 4, lim.map(|l| l / wave)), fmt(wave), told(v, 3, lim)))
        } else {
            Item::tagged("Figure", name, V::Pass, format!("{} nm, {} waves, {} fringes at {} nm", d3(v), fmt(v / wave), fmt(2. * v / wave), fmt(wave)))
        });
        if let Some(lim) = &lim {
            let text = if through {
                format!("{} waves against <= {} waves, {} nm against <= {} nm", told(v.abs() / wave, 4, Some(lim / wave)), fmt(lim / wave), told(v.abs(), 3, Some(*lim)), fmt(*lim))
            } else {
                format!("{} nm against <= {} nm", d3(v.abs()), d3(*lim))
            };
            let ok = Op::Le.holds(v.abs(), *lim);
            items.push(if ok && bare > 0 {
                Item::nc(name, format!("{text}; the points do not reach the edge in {bare} of 8 directions"))
            } else if ok && empty > 0 {
                Item::nc(name, format!("{text}; {empty} squares of {} mm inside the circle hold no point, and the {} there is not known", d3(side), if through { "wavefront" } else { "surface" }))
            } else if let (true, Some(why)) = (ok, &rim) {
                Item::nc(name, format!("{text}; {why}"))
            } else {
                Item::new(name, if ok { V::Pass } else { V::Fail }, text)
            });
        }
    }
    if let Some(order) = order {
        let nm: Vec<(i32, i32)> = (0..=order).flat_map(|n| (0..=n).map(move |k| (n, 2 * k - n))).collect();
        if p.len() < 3 * nm.len() {
            items.push(Item::nc("Zernike terms", format!("{} points are too few for {} terms", p.len(), nm.len())));
        } else {
            let rows: Vec<Vec<f64>> = unit.iter().map(|(x, y)| nm.iter().map(|(n, m)| zern(*n, *m, *x, *y)).collect()).collect();
            match fit(&rows, &z) {
                None => items.push(Item::nc("Zernike terms", few())),
                Some(c) => {
                    for ((n, m), c) in nm.iter().zip(&c) {
                        items.push(Item::tagged("Zernike", &format!("{n} {m}"), V::Pass, format!("{} nm rms, {} waves", d3(*c), fmt(c / wave))));
                    }
                }
            }
        }
    }
    if t.dropped {
        items.push(lost("points"));
    }
    let head = format!("{} points out to {} mm.", p.len(), fmt(reach));
    if through {
        let notes = vec!["The wavefront after one pass through the part, as the map gives it. Piston, tilt and power are removed by least squares, and pv, rms and astigmatism are of what is left. Errors of the reference optics are in these numbers.".to_string()];
        return Ok(finish(&format!("Transmitted wavefront. {head}"), &notes, &items, cli.json));
    }
    let notes = vec!["Heights of the surface. The wavefront that comes back is off by twice as much. Errors of the reference surface are in these numbers.".to_string()];
    Ok(finish(&head, &notes, &items, cli.json))
}
