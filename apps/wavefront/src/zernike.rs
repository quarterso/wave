//! `wave zernike POINTS.csv, order 4, noll, z4 <= 0.6 nm, z7 <= 0.2 nm` (row 47): a least squares fit of Zernike polynomials
//! to a wavefront measured at points of the pupil, and a limit on the size of single terms.
//!
//! The terms are all (n, m) with n up to the order given, m = -n, -n + 2 ... n. Each is rms normalised first (the ANSI Z80.28 /
//! OSA form: N R_n^|m|(r) cos(|m| t) for m >= 0 and N R_n^|m|(r) sin(|m| t) for m < 0, N = sqrt((2 - [m = 0]) (n + 1)), t counted
//! from the +x axis towards +y), and the fit is the solution of the normal equations. The numbers are then labelled and scaled by
//! the norm that was asked for:
//!   ansi    j = (n (n + 2) + m) / 2, rms normalised: a coefficient is the rms of its term, in the unit of the wavefront.
//!   noll    j by Noll (J. Opt. Soc. Am. 66, 207, 1976): j from n (n + 1) / 2 + 1, even j is the cosine one; the same normalisation.
//!           (Noll's table was not opened; the rule is the one that Wikipedia, "Zernike polynomials", gives, and Z2 = 2 r cos t,
//!           Z4 = sqrt3 (2 r^2 - 1), Z5 = sqrt6 r^2 sin 2t, Z6 = sqrt6 r^2 cos 2t, Z7 = sqrt8 (3 r^3 - 2 r) sin t are checked in a test.)
//!   fringe  University of Arizona: j = (1 + (n + |m|) / 2)^2 - 2 |m| + (1 - sgn m) / 2, not normalised (R_n^m(1) = 1), so its
//!           coefficient is the peak size of the term: the ANSI one times N.
//! The fit is refused when the points are too few (under 3 for each term) or badly spread (the variance of a coefficient is more
//! than 10 times what an even spread over the circle gives, or the points cannot tell two terms apart: a ring, a line).
//! A limit is judged on the size of the coefficient with 2 standard errors added: it holds only when the size plus the doubt is
//! inside, fails only when the size minus the doubt is outside, and is Not checked in between.
//! The doubt is made of the points that are there and knows nothing of a hole between them. So there is a warning when a square inside the pupil holds no
//! point and is at least 2.1 mean steps between the points wide and a fifth of the radius. An opening in the middle of a mirror and points strewn at random
//! give such squares, and the terms are still those of the points, so the limits are judged. A limit that holds is Not checked only when the fit is a guess,
//! and a warning says that beside every answer. It is a guess when
//! all points or none lie in the inner half of the area of the pupil (r <= root(1/2)), or an empty square with a corner at 0.95 of the radius or farther out
//! is at least 0.46 of the radius and more than 4 mean steps wide. Points strewn evenly leave squares of up to about 3 steps at the rim. Points along 8 even
//! lines out from the middle leave squares of up to 0.45 of the radius there, however many lie on a line.
//! It is a guess too when a side of the rim has no points: over 50 degrees, and over 3 mean steps, without one at 0.9 of the radius or farther out (or one mean
//! step inside the rim, when that is less). Eight even lines leave 45 degrees. A side of up to 50 degrees that is gone is not seen: 3 of 36 even lines can go.

use std::f64::consts::PI;

use super::cmd::*;
use super::{fmt, Outcome};

pub const HELP: &str = "\
wave zernike: a Zernike fit of a measured wavefront and a limit on single terms

usage:
  wave zernike POINTS.csv, order 4, noll, z4 <= 0.6 nm, z5 .. z6 <= 0.3 nm [--json]

POINTS.csv has a header and three columns: x, y (the pupil scaled to the unit circle, r <= 1) and the wavefront with its unit in the
header (w_nm, w_um or w_mm; waves, as in w_waves_633_nm, are refused: multiply by the wavelength first). The order (the highest radial order n, 1 to 8) and the norm (noll, fringe or ansi) must be stated:
neither is assumed. Terms are z<j> in the numbering of the norm; a range is z5 .. z8; a limit is on the size of the coefficient
(<=), in nm, um or mm. All terms of order n or less are fitted together.
  ansi    j = (n (n + 2) + m) / 2, rms normalised: a coefficient is the rms of its term.
  noll    Noll's numbering (Z4 defocus, Z5 oblique and Z6 vertical astigmatism, Z7 and Z8 coma), the same normalisation.
  fringe  the University of Arizona numbering, not normalised: a coefficient is the peak size of its term at the edge.
The angle is counted from +x towards +y. Under 3 points for each term, or points that do not spread over the circle, are refused.
Each coefficient is given with its standard error; a limit is judged with 2 standard errors added.
A square inside the pupil without a point gives a warning when it is a little over two steps between the points wide and at least a fifth of the
radius: where the largest one is and how large. The limits are still judged, but the fit says nothing about the wavefront there. An opening in the
middle, as in a mirror telescope, and points strewn at random give this warning. A smaller hole, or a narrow one, is not seen.
A limit that holds is Not checked when so much is empty that the fit is a guess: all points, or none of them, lie within 0.7 of the radius
(half of the area), or an empty square that reaches the rim is at least 0.46 of the radius and more than four steps wide. A warning says this
also when there is no limit or when it fails. The same holds when a side of the rim has no points: over 50 degrees, and over three steps between
the points, without one at 0.9 of the radius or farther out, or less than one step inside the rim when they are far apart. A narrower side can
be gone and a limit still PASS: a file with points every 10 degrees may have lost its last three directions.
The gaps between 8 or more even lines of points out from the middle are not that wide.
A wide opening makes the terms of a high order hard to tell apart: with one of half the radius, order 6 or more is refused as badly spread.

exit codes: 0 all held, 2 a file or a line that cannot be read, 3 a limit failed, 5 not checked (also a refused fit)
";

fn fact(n: u32) -> f64 {
    (1..=n).fold(1., |a, k| a * k as f64)
}

fn radial(n: i32, m: i32, r: f64) -> f64 {
    let m = m.abs();
    let mut s = 0.;
    for k in 0..=((n - m) / 2) {
        let c = fact((n - k) as u32) / (fact(k as u32) * fact(((n + m) / 2 - k) as u32) * fact(((n - m) / 2 - k) as u32));
        s += if k % 2 == 0 { c } else { -c } * r.powi(n - 2 * k);
    }
    s
}

pub(super) fn norm_n(n: i32, m: i32) -> f64 {
    (((if m == 0 { 1 } else { 2 }) * (n + 1)) as f64).sqrt()
}

/// The rms normalised term.
pub(super) fn zern(n: i32, m: i32, x: f64, y: f64) -> f64 {
    let r = x.hypot(y);
    let t = y.atan2(x);
    let a = if m >= 0 { (m as f64 * t).cos() } else { (-m as f64 * t).sin() };
    norm_n(n, m) * radial(n, m, r) * a
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Norm {
    Noll,
    Fringe,
    Ansi,
}

/// Every (n, m) up to the order, with its number j in the norm.
fn terms(order: i32, norm: Norm) -> Vec<(i32, i32, i32)> {
    let mut v = vec![];
    for n in 0..=order {
        let mut k = 0;
        let mut m = n % 2;
        while m <= n {
            match norm {
                Norm::Ansi => {
                    for s in if m == 0 { vec![0] } else { vec![-m, m] } {
                        v.push((n, s, (n * (n + 2) + s) / 2));
                    }
                }
                Norm::Fringe => {
                    for s in if m == 0 { vec![0] } else { vec![-m, m] } {
                        let sg = if s < 0 { 1 } else { 0 };
                        let j = (1 + (n + m) / 2) * (1 + (n + m) / 2) - 2 * m + sg;
                        v.push((n, s, j));
                    }
                }
                Norm::Noll => {
                    let js = n * (n + 1) / 2 + 1;
                    if m == 0 {
                        v.push((n, 0, js + k));
                        k += 1;
                    } else {
                        let j1 = js + k;
                        let (cos_j, sin_j) = if j1 % 2 == 0 { (j1, j1 + 1) } else { (j1 + 1, j1) };
                        v.push((n, m, cos_j));
                        v.push((n, -m, sin_j));
                        k += 2;
                    }
                }
            }
            m += 2;
        }
    }
    v.sort_by_key(|t| t.2);
    v
}

pub(super) fn invert(m: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let t = m.len();
    let mut a: Vec<Vec<f64>> = (0..t)
        .map(|i| {
            let mut r = m[i].clone();
            r.extend((0..t).map(|j| if i == j { 1. } else { 0. }));
            r
        })
        .collect();
    let scale = (0..t).map(|i| m[i][i]).fold(0., f64::max);
    for c in 0..t {
        let mut p = c;
        for r in c + 1..t {
            if a[r][c].abs() > a[p][c].abs() {
                p = r;
            }
        }
        if a[p][c].abs() < 1e-12 * scale || !a[p][c].is_finite() {
            return None;
        }
        a.swap(c, p);
        let d = a[c][c];
        for k in 0..2 * t {
            a[c][k] /= d;
        }
        for r in 0..t {
            if r != c {
                let f = a[r][c];
                if f != 0. {
                    for k in 0..2 * t {
                        let v = a[c][k];
                        a[r][k] -= f * v;
                    }
                }
            }
        }
    }
    Some(a.into_iter().map(|r| r[t..].to_vec()).collect())
}

fn to_nm(u: &str) -> Option<f64> {
    match u.trim().to_lowercase().as_str() {
        "nm" => Some(1.),
        "um" | "µm" | "μm" => Some(1e3),
        "mm" => Some(1e6),
        _ => None,
    }
}

struct Pts {
    xy: Vec<(f64, f64)>,
    w: Vec<f64>,
    unit: String,
    dropped: bool,
}

fn read(name: &str, text: &str) -> Result<Pts, String> {
    let whole = text.ends_with('\n');
    let phys: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let mut unit: Option<(String, f64)> = None;
    let (mut xy, mut w) = (vec![], vec![]);
    let mut dropped = false;
    let mut seen_head = false;
    let mut wide = None;
    for (i, line) in phys.iter().enumerate() {
        let n = i + 1;
        let t = line.trim();
        if super::is_comment(t) || super::cleared(text, n, t) {
            continue;
        }
        let mut cs: Vec<String> = t.split(',').map(|c| c.trim().to_lowercase()).collect();
        // Excel's padding.
        super::unpad_rows(&mut cs, 3, &mut wide).map_err(|e| format!("{name}: line {n}: {e}"))?;
        if !seen_head {
            seen_head = true;
            if cs.len() != 3 || cs[0] != "x" || cs[1] != "y" {
                return Err(format!("{name}: line {n}: the header must be x, y and the wavefront with its unit, such as x,y,w_nm"));
            }
            let toks: Vec<&str> = cs[2].split(|c: char| !c.is_alphanumeric()).filter(|s| !s.is_empty()).collect();
            if !matches!(toks.first().copied(), Some("w" | "wavefront" | "opd")) {
                return Err(format!("{name}: line {n}: the third column is the wavefront: w_nm, w_um or w_mm"));
            }
            // The unit is one word and stands alone: in w_waves_633_nm the nm is that of the wavelength and not of the wavefront.
            let words: Vec<&str> = toks.iter().copied().skip(1).filter(|t| *t != "error").collect();
            let [u] = words.as_slice() else {
                return Err(format!("{name}: line {n}: the wavefront column needs its unit in the header, and nothing beside it: w_nm, w_um or w_mm, not \"{}\" (waves need a wavelength and are not read here)", cs[2]));
            };
            let Some(f) = to_nm(u) else {
                return Err(format!("{name}: line {n}: the wavefront column needs its unit in the header: w_nm, w_um or w_mm, not \"{u}\" (waves need a wavelength and are not read here)"));
            };
            unit = Some((u.to_string(), f));
            continue;
        }
        if i + 1 == phys.len() && !whole {
            dropped = true;
            continue;
        }
        if cs.len() != 3 {
            return Err(format!("{name}: line {n} has {} cells; a row has x, y and w", cs.len()));
        }
        let mut v = [0.; 3];
        for k in 0..3 {
            if cs[k].is_empty() {
                return Err(format!("{name}: line {n}: a blank cell; a blank is never read as 0"));
            }
            v[k] = cs[k].parse::<f64>().ok().filter(|x| x.is_finite() && x.abs() < 1e9).ok_or_else(|| format!("{name}: line {n}: \"{}\" is not a number", cs[k]))?;
        }
        if v[0].hypot(v[1]) > 1. + 1e-9 {
            return Err(format!("{name}: line {n}: the point ({}, {}) lies outside the unit circle (r = {}); scale the pupil to radius 1", fmt(v[0]), fmt(v[1]), fmt(v[0].hypot(v[1]))));
        }
        xy.push((v[0], v[1]));
        w.push(v[2]);
    }
    let Some((u, f)) = unit else { return Err(format!("{name}: no header line")) };
    if xy.is_empty() {
        return Err(format!("{name}: no data rows"));
    }
    Ok(Pts { xy, w: w.iter().map(|x| x * f).collect(), unit: u, dropped })
}

struct Lim {
    lo: i32,
    hi: i32,
    value_nm: f64,
    text: String,
}

fn j_of(s: &str) -> Option<i32> {
    s.strip_prefix('z')?.parse().ok()
}

fn parse_limit(c: &str) -> Result<Lim, String> {
    let l = limit(c)?;
    if l.op != Op::Le {
        return Err(format!("\"{c}\": a limit on a Zernike term is on its size, so <= : z4 <= 0.6 nm"));
    }
    let f = to_nm(&l.unit).ok_or_else(|| format!("\"{c}\": the limit needs nm, um or mm"))?;
    if !(l.value >= 0.) {
        return Err(format!("\"{c}\": a size limit is 0 or more"));
    }
    let nm: String = l.name.split_whitespace().collect();
    let (a, b) = match nm.split_once("..") {
        Some((a, b)) => (a, b),
        None => (nm.as_str(), nm.as_str()),
    };
    let (Some(lo), Some(hi)) = (j_of(a), j_of(b)) else { return Err(format!("\"{c}\": a term is written z4, or a range z5 .. z8")) };
    if lo < 0 || hi < lo {
        return Err(format!("\"{c}\": the terms start at z0 (ANSI piston) or z1, and a range rises"));
    }
    Ok(Lim { lo, hi, value_nm: l.value * f, text: format!("{} <= {} {}", if lo == hi { format!("z{lo}") } else { format!("z{lo} .. z{hi}") }, fmt(l.value), l.unit) })
}

/// An empty square: its middle and its side, as shares of the radius.
#[derive(Clone, Copy, Default)]
struct Empty {
    x: f64,
    y: f64,
    side: f64,
}

/// The largest square inside the pupil that holds no point, and the largest one with a corner at 0.95 of the radius or farther out. The sides lie on
/// lines a hundredth of the radius apart, so a square is found up to 0.02 too small.
fn empties(places: &[(f64, f64)]) -> (Empty, Empty) {
    const R: i32 = 100;
    const N: usize = 200;
    let mut held = vec![[false; N]; N];
    for p in places {
        let (i, j) = ((p.0 * 100.).floor() as i32 + R, (p.1 * 100.).floor() as i32 + R);
        // A point with x or y at 1 lies on the rim and in no square.
        if (0..2 * R).contains(&i) && (0..2 * R).contains(&j) {
            held[i as usize][j as usize] = true;
        }
    }
    let (mut largest, mut rim) = (Empty::default(), Empty::default());
    // How many cells wide the largest empty square is that has its upper right corner at a crossing of the lines.
    let mut wide = vec![[0_i32; N + 1]; N + 1];
    for (i, column) in held.iter().enumerate() {
        for (j, taken) in column.iter().enumerate() {
            let (x, y) = (i as i32 + 1 - R, j as i32 + 1 - R);
            // The farthest corner of a square of k cells, squared.
            let far = |k: i32| x.abs().max((x - k).abs()).pow(2) + y.abs().max((y - k).abs()).pow(2);
            if *taken || far(1) > R * R {
                continue;
            }
            let k = 1 + wide[i][j].min(wide[i][j + 1]).min(wide[i + 1][j]);
            wide[i + 1][j + 1] = k;
            let e = Empty { x: f64::from(2 * x - k) / 200., y: f64::from(2 * y - k) / 200., side: f64::from(k) / 100. };
            if e.side > largest.side {
                largest = e;
            }
            if e.side > rim.side && far(k) >= 95 * 95 {
                rim = e;
            }
        }
    }
    (largest, rim)
}

/// The widest angle, seen from the middle, in which no point lies near the rim, and the direction of its middle from +x towards +y. In degrees.
fn open_side(places: &[(f64, f64)], step: f64) -> (f64, f64) {
    let near = (1. - step).min(0.9);
    let mut at: Vec<f64> = places.iter().filter(|p| p.0.hypot(p.1) >= near).map(|p| p.1.atan2(p.0).to_degrees()).collect();
    at.sort_by(f64::total_cmp);
    let Some(first) = at.first().copied() else { return (360., 0.) };
    at.push(first + 360.);
    at.windows(2).map(|w| (w[1] - w[0], (w[0] + w[1]) / 2.)).fold((0., 0.), |widest, a| if a.0 > widest.0 { a } else { widest })
}

pub fn run(args: &[String]) -> Outcome {
    if args.is_empty() || args.iter().any(|a| a == "--help" || a == "-h") {
        return Outcome { stdout: HELP.into(), ..Outcome::default() };
    }
    let cli = match parse("zernike", args, 1) {
        Ok(c) => c,
        Err(e) => return bad(&e),
    };
    let (mut order, mut norm, mut lims) = (None, None, vec![]);
    for line in &cli.lines {
        for c in cells(line) {
            let low = c.to_lowercase();
            if let Some(rest) = low.strip_prefix("order") {
                match rest.trim().parse::<i32>() {
                    Ok(o) if (1..=8).contains(&o) && order.is_none() => order = Some(o),
                    _ => return bad(&format!("\"{c}\": the order is a whole number from 1 to 8, stated once")),
                }
            } else if matches!(low.as_str(), "noll" | "fringe" | "ansi") {
                if norm.is_some() {
                    return bad("the norm is stated twice");
                }
                norm = Some(match low.as_str() {
                    "noll" => Norm::Noll,
                    "fringe" => Norm::Fringe,
                    _ => Norm::Ansi,
                });
            } else {
                match parse_limit(c) {
                    Ok(l) => lims.push(l),
                    Err(e) => return bad(&e),
                }
            }
        }
    }
    let Some(order) = order else { return bad("state the order of the fit: order 4 (the highest radial order); it is never assumed") };
    let Some(norm) = norm else { return bad("state the norm: noll, fringe or ansi; it is never assumed, and the same wavefront gives other numbers in each") };
    let path = &cli.files[0];
    let text = match read_text(path) {
        Ok(t) => t,
        Err(e) => return bad(&e),
    };
    let pts = match read(path, &text) {
        Ok(p) => p,
        Err(e) => return bad(&e),
    };
    let tl = terms(order, norm);
    let t = tl.len();
    let npts = pts.xy.len();
    let nname = match norm {
        Norm::Noll => "Noll, rms normalised",
        Norm::Fringe => "fringe (University of Arizona), not normalised",
        Norm::Ansi => "ANSI Z80.28, rms normalised",
    };
    let head = format!("wave zernike: {} ({npts} points, order {order}, {t} terms, norm {nname}, wavefront in {})", base(path), pts.unit);
    let mut notes = vec!["the angle is counted from +x towards +y; piston (the constant term) is fitted with the others".to_string()];
    if pts.dropped {
        notes.push("the last line has no line end, so its last number may be cut; it is not used. Add a line end if the file is whole".into());
    }
    let refuse = |why: String, notes: &[String]| {
        let mut items = vec![Item::nc("fit", why.clone())];
        for l in &lims {
            items.push(Item::nc(&l.text, format!("no fit: {why}")));
        }
        finish(&head, notes, &items, cli.json)
    };
    if npts < 3 * t {
        return refuse(format!("{npts} points are too few for {t} terms: at least {} (3 for each term) are needed", 3 * t), &notes);
    }
    // A place given again is no new place: copies fit themselves, and the residual and the doubt of the terms come out as 0.
    let mut places: Vec<(f64, f64)> = pts.xy.iter().map(|p| (p.0 + 0., p.1 + 0.)).collect();
    places.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    places.dedup();
    if places.len() < 3 * t {
        return refuse(format!("the {npts} points stand at only {} different places, too few for {t} terms: at least {} (3 for each term) are needed", places.len(), 3 * t), &notes);
    }
    // The fit, in the rms normalised ANSI basis.
    let basis: Vec<(i32, i32)> = tl.iter().map(|x| (x.0, x.1)).collect();
    let a: Vec<Vec<f64>> = pts.xy.iter().map(|p| basis.iter().map(|b| zern(b.0, b.1, p.0, p.1)).collect()).collect();
    let mut mm = vec![vec![0.; t]; t];
    let mut rhs = vec![0.; t];
    for (row, w) in a.iter().zip(pts.w.iter()) {
        for i in 0..t {
            rhs[i] += row[i] * w;
            for j in 0..t {
                mm[i][j] += row[i] * row[j];
            }
        }
    }
    let Some(inv) = invert(&mm) else {
        return refuse("the points cannot tell the terms apart (all on a ring or a line, or too few places): the equations have no single answer".into(), &notes);
    };
    let nf = npts as f64;
    let worst_vif = (0..t).map(|i| inv[i][i] * nf).fold(0., f64::max);
    if !(worst_vif <= 10.) {
        return refuse(format!("the points are badly spread over the circle: the variance of a coefficient is up to {} times what an even spread would give (10 is the most allowed)", fmt(worst_vif.round())), &notes);
    }
    let c: Vec<f64> = (0..t).map(|i| (0..t).map(|j| inv[i][j] * rhs[j]).sum()).collect();
    let sse: f64 = a.iter().zip(pts.w.iter()).map(|(row, w)| (w - row.iter().zip(c.iter()).map(|(x, y)| x * y).sum::<f64>()).powi(2)).sum();
    let s = (sse / (nf - t as f64)).sqrt();
    let mut items = vec![];
    if pts.dropped {
        items.push(lost("points"));
    }
    let step = (PI / places.len() as f64).sqrt();
    let (largest, rim) = empties(&places);
    let (open, towards) = open_side(&places, step);
    let inner = places.iter().filter(|p| p.0.hypot(p.1) <= 0.5_f64.sqrt()).count();
    // So much is empty that the fit is a guess.
    let guess = if inner == 0 {
        Some("no point lies within 0.7 of the radius from the middle, so more than half of the pupil is empty".to_string())
    } else if inner == places.len() {
        Some("all points lie within 0.71 of the radius from the middle, so about half of the pupil or more is empty".to_string())
    } else if rim.side >= 0.46 && rim.side > 4. * step {
        Some(format!("a square that reaches the rim holds no point: its middle is at x {}, y {} and its side is {} of the radius", d2(rim.x), d2(rim.y), d2(rim.side)))
    } else if open > 50. && open.to_radians() > 3. * step {
        Some(format!("no point lies near the rim over {} degrees of it, around the direction {} degrees from +x towards +y", fmt(open.round()), fmt(towards.rem_euclid(360.).round() + 0.)))
    } else {
        None
    };
    let mut out: Vec<(i32, f64, f64)> = vec![];
    for (i, term) in tl.iter().enumerate() {
        let k = if norm == Norm::Fringe { norm_n(term.0, term.1) } else { 1. };
        let se = s * inv[i][i].max(0.).sqrt();
        out.push((term.2, c[i] * k, se * k));
        items.push(Item::tagged("INFO", &format!("z{} (n {}, m {})", term.2, term.0, term.1), V::Pass, format!("{} +- {} nm", format!("{:.4}", c[i] * k), format!("{:.4}", se * k))));
    }
    notes.push(format!("rms of the residual {} nm over {npts} points; the worst variance against an even spread is {} times", format!("{s:.4}"), format!("{worst_vif:.2}")));
    // A little over two steps: at two, one lost reading on an even grid can leave a square empty.
    if largest.side >= (2.1 * step).max(0.2) {
        notes.push(format!("Warning: a part of the pupil holds no point. The largest empty square has its middle at x {}, y {} and a side of {} of the radius. The fit says nothing about the wavefront there", d2(largest.x), d2(largest.y), d2(largest.side)));
    }
    if let Some(why) = &guess {
        notes.push(format!("Warning: {why}. The fit is a guess there"));
    }
    for l in &lims {
        let hit: Vec<&(i32, f64, f64)> = out.iter().filter(|o| o.0 >= l.lo && o.0 <= l.hi).collect();
        if hit.len() != (l.hi - l.lo + 1) as usize {
            return bad(&format!("{}: z{} to z{} are not all among the {t} terms of order {order}; the highest term of this fit is z{}", l.text, l.lo, l.hi, out.iter().map(|o| o.0).max().unwrap_or(0)));
        }
        let mut worst = hit[0];
        for &h in &hit {
            if h.1.abs() + 2. * h.2 > worst.1.abs() + 2. * worst.2 {
                worst = h;
            }
        }
        let size = |h: &(i32, f64, f64)| format!("z{} {} +- {} nm", h.0, format!("{:.4}", h.1), format!("{:.4}", h.2));
        let holds = hit.iter().all(|h| h.1.abs() + 2. * h.2 <= l.value_nm);
        let fails = hit.iter().any(|h| h.1.abs() - 2. * h.2 > l.value_nm);
        if fails {
            let f = hit.iter().copied().find(|h| h.1.abs() - 2. * h.2 > l.value_nm).expect("one fails");
            items.push(Item::new(&l.text, V::Fail, format!("{} is outside {} nm even after taking off 2 standard errors", size(f), fmt(l.value_nm))));
        } else if let (true, Some(why)) = (holds, &guess) {
            items.push(Item::nc(&l.text, format!("the largest is {}, but {why}. The fit is a guess there", size(worst))));
        } else if holds {
            items.push(Item::new(&l.text, V::Pass, format!("the largest is {}, and its size plus 2 standard errors is inside {} nm", size(worst), fmt(l.value_nm))));
        } else {
            items.push(Item::nc(&l.text, format!("{} lies within its doubt of the limit {} nm (size plus or minus 2 standard errors straddles it)", size(worst), fmt(l.value_nm))));
        }
    }
    finish(&head, &notes, &items, cli.json)
}
