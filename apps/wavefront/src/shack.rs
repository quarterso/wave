//! `wave shack SPOTS.csv, focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 4, remove tilt, rms <= 50 nm` (row 118): the wavefront
//! from the spots of a Shack-Hartmann sensor.
//!
//! A spot that moved by d in the focal plane of its lenslet means a mean slope of d / sqrt(f^2 + d^2) of the wavefront over that lenslet. W is
//! the optical path: a spot moves towards +x where W grows with x. W is a sum of Zernike terms over the pupil; the mean slope of each term over
//! a square lenslet is the difference of the term between two opposite sides, summed along the side (Gauss, 5 points, exact for these orders).
//! The coefficients come from least squares.
//!
//! What the terms leave over is not forgotten: a wavefront W on a circle of radius R has rms(W) <= R rms(slope) / 1.8412 (the smallest
//! eigenvalue of the Laplace operator with a free edge, the first zero of J1'). So the slopes that are left bound the part that was not fitted.

use std::collections::BTreeSet;

use super::cmd::*;
use super::rays::mm;
use super::zernike::{invert, zern};
use super::{fmt, tab, Outcome};

pub const HELP: &str = "\
wave shack: the wavefront from the spots of a Shack-Hartmann sensor

usage:
  wave shack SPOTS.csv, focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 4, remove tilt [, rms <= 50 nm] [, term 2 0 <= 20 nm] [--json]

SPOTS.csv has the heading x_mm,y_mm,ref_x_um,ref_y_um,spot_x_um,spot_y_um: the middle of each lenslet, counted from the middle of the pupil; the
centroid of its spot with the reference wave, and with the wave that is measured. The lenslets are square and lie on a square grid of the pitch.
  focal length   from the lenslets to the camera          order 4   the highest order n of the Zernike terms, 1 to 8
  remove nothing | tilt | tilt defocus   what does not count in the rms. It must be typed. Piston cannot be seen by such a sensor
  rms <= 50 nm         the wavefront over the pupil      term N M <= 20 nm   the size of one term, as its rms over the pupil (M below 0: the sine)
The rms is judged with twice the standard error and with the most that the slopes outside the terms can stand for. The peak to valley is that of
the terms alone, so it is shown and not judged. What is finer than a lenslet, or lies outside the whole lenslets, is not seen.
Lenslets that reach over the edge of the pupil are left out. Not checked: a lenslet inside the pupil without a spot, a spot that moved by more
than half a pitch (it may belong to the neighbor), or too few lenslets for the order.

exit codes: 0 all held (or no limits), 2 a file or line that cannot be read, 3 a limit failed, 5 not checked
";

/// Places and weights of Gauss on -1/2 .. 1/2.
const GAUSS: [(f64, f64); 5] = [(0., 0.284_444_444_444_444_4), (0.269_234_655_052_841_5, 0.239_314_335_249_683_2), (-0.269_234_655_052_841_5, 0.239_314_335_249_683_2), (0.453_089_922_969_332, 0.118_463_442_528_094_5), (-0.453_089_922_969_332, 0.118_463_442_528_094_5)];

/// The mean slopes of a term over a square of side `p` around (x, y), all in units of the pupil radius.
fn slopes(n: i32, m: i32, x: f64, y: f64, p: f64) -> (f64, f64) {
    let h = p / 2.;
    GAUSS.iter().fold((0., 0.), |s, (t, w)| {
        let u = t * p;
        (s.0 + w * (zern(n, m, x + h, y + u) - zern(n, m, x - h, y + u)) / p, s.1 + w * (zern(n, m, x + u, y + h) - zern(n, m, x + u, y - h)) / p)
    })
}

struct Spot {
    x: f64,
    y: f64,
    /// Mean slopes of the wavefront.
    sx: f64,
    sy: f64,
}

pub fn run(args: &[String]) -> Outcome {
    answered(HELP, args, work)
}

enum What {
    Rms,
    Term(i32, i32),
}

fn work(args: &[String]) -> Result<Outcome, String> {
    let cli = parse("shack", args, 1)?;
    let mut lengths: [Option<f64>; 3] = [None; 3];
    let names = ["focal length ", "pitch ", "pupil radius "];
    let (mut order, mut gone): (Option<i32>, Option<i32>) = (None, None);
    let mut limits: Vec<(What, Span, String)> = vec![];
    for cell in cli.lines.iter().flat_map(|l| cells(l)) {
        let low = cell.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
        let twice = || format!("\"{cell}\": given twice");
        if low.contains("<=") {
            // The minus sign of m has to stay, so the name is read here.
            let name: Vec<&str> = low.split("<=").next().unwrap_or("").split_whitespace().collect();
            let what = match name.as_slice() {
                ["rms"] => What::Rms,
                ["term", n, m] => match (n.parse::<i32>(), m.parse::<i32>()) {
                    (Ok(n), Ok(m)) => What::Term(n, m),
                    _ => return Err(format!("\"{cell}\": write it as term 2 0 <= 20 nm")),
                },
                _ => return Err(format!("\"{cell}\": the limits are rms <= and term N M <=")),
            };
            let mut l = span(&low)?;
            l.hi = mm(&format!("{} {}", l.hi, l.unit)).filter(|v| *v >= 0.).ok_or_else(|| format!("\"{cell}\": the limit is a length, such as 50 nm"))? * 1e6;
            l.unit = "nm".into();
            limits.push((what, l, name.join(" ")));
        } else if let Some(t) = low.strip_prefix("order ") {
            let o = t.parse::<i32>().ok().filter(|o| (1..=8).contains(o)).ok_or_else(|| format!("\"{cell}\": the order is a whole number from 1 to 8"))?;
            if order.replace(o).is_some() {
                return Err(twice());
            }
        } else if let Some(t) = low.strip_prefix("remove ") {
            let g = match t {
                "nothing" => 0,
                "tilt" => 1,
                "tilt defocus" | "tilt and defocus" => 2,
                _ => return Err(format!("\"{cell}\": remove nothing, remove tilt or remove tilt defocus")),
            };
            if gone.replace(g).is_some() {
                return Err(twice());
            }
        } else if let Some(i) = names.iter().position(|n| low.starts_with(n)) {
            let v = mm(&low[names[i].len()..]).filter(|v| *v > 0.).ok_or_else(|| format!("\"{cell}\": a length above 0 with its unit"))?;
            if lengths[i].replace(v).is_some() {
                return Err(twice());
            }
        } else {
            return Err(format!("\"{cell}\" is not read by shack; see: wave shack --help"));
        }
    }
    let ([Some(f), Some(pitch), Some(radius)], Some(order), Some(gone)) = (lengths, order, gone) else {
        return Err("focal length, pitch, pupil radius, order and remove are all needed; nothing is assumed".into());
    };
    let terms: Vec<(i32, i32)> = (1..=order).flat_map(|n| (0..=n).map(move |k| (n, 2 * k - n))).collect();
    for (w, _, name) in &limits {
        if let What::Term(n, m) = w {
            if !terms.contains(&(*n, *m)) {
                return Err(format!("{name}: there is no such term up to order {order}"));
            }
        }
    }
    let path = &cli.files[0];
    let t = read_text(path).and_then(|x| tab::read(path, &x))?;
    if t.head != ["x_mm", "y_mm", "ref_x_um", "ref_y_um", "spot_x_um", "spot_y_um"] {
        return Err(format!("{path}: the heading is x_mm,y_mm,ref_x_um,ref_y_um,spot_x_um,spot_y_um"));
    }
    let mut spots: Vec<Spot> = vec![];
    let (mut outside, mut jumped) = (0, 0);
    let mut places: BTreeSet<(i64, i64)> = BTreeSet::new();
    let mut first: Option<(f64, f64)> = None;
    for (n, row) in &t.rows {
        let mut v = [0_f64; 6];
        for (k, c) in row.iter().enumerate() {
            v[k] = tab::num(path, *n, &t.head[k], c)?;
        }
        let o = *first.get_or_insert((v[0], v[1]));
        let (i, j) = ((v[0] - o.0) / pitch, (v[1] - o.1) / pitch);
        if (i - i.round()).abs() > 0.05 || (j - j.round()).abs() > 0.05 {
            return Err(format!("{path}: line {n}: this lenslet does not lie on a grid of {} mm with the first one", fmt(pitch)));
        }
        let place = (i.round() as i64, j.round() as i64);
        if !places.insert(place) {
            return Err(format!("{path}: line {n}: this lenslet is there twice"));
        }
        if !inside(v[0], v[1], pitch, radius) {
            outside += 1;
            continue;
        }
        let (dx, dy) = ((v[4] - v[2]) / 1000., (v[5] - v[3]) / 1000.);
        if dx.abs().max(dy.abs()) > pitch / 2. {
            jumped += 1;
        }
        let long = (f * f + dx * dx + dy * dy).sqrt();
        spots.push(Spot { x: v[0] / radius, y: v[1] / radius, sx: dx / long, sy: dy / long });
    }
    let Some(o) = first else { return Err(format!("{path}: no rows")) };
    // Places of the grid inside the pupil that have no spot.
    let reach = (radius / pitch).ceil() as i64 + 1;
    let (ci, cj) = ((-o.0 / pitch).round() as i64, (-o.1 / pitch).round() as i64);
    if reach > 1000 {
        return Err("the pupil is more than 2000 lenslets wide; look at the units of the pitch and the pupil radius".into());
    }
    let mut missing = 0;
    for i in ci - reach..=ci + reach {
        for j in cj - reach..=cj + reach {
            if inside(o.0 + i as f64 * pitch, o.1 + j as f64 * pitch, pitch, radius) && !places.contains(&(i, j)) {
                missing += 1;
            }
        }
    }
    let head = format!("{} lenslets inside a pupil of radius {} mm, {} Zernike terms up to order {order}.", spots.len(), fmt(radius), terms.len());
    let none = |why: String| Ok(finish(&head, &[], &[Item::nc("wavefront", why)], cli.json));
    if spots.len() < 2 * terms.len() {
        return none(format!("{} lenslets are too few for {} terms: at least {} are needed", spots.len(), terms.len(), 2 * terms.len()));
    }
    let p = pitch / radius;
    // One row for each slope. The slope of W in nm for each pupil radius is the slope times the radius in nm.
    let mut rows: Vec<Vec<f64>> = vec![];
    let mut want: Vec<f64> = vec![];
    for s in &spots {
        let both: Vec<(f64, f64)> = terms.iter().map(|(n, m)| slopes(*n, *m, s.x, s.y, p)).collect();
        rows.push(both.iter().map(|b| b.0).collect());
        rows.push(both.iter().map(|b| b.1).collect());
        want.push(s.sx * radius * 1e6);
        want.push(s.sy * radius * 1e6);
    }
    let k = terms.len();
    let mut a = vec![vec![0_f64; k]; k];
    let mut b = vec![0_f64; k];
    for (r, w) in rows.iter().zip(&want) {
        for i in 0..k {
            b[i] += r[i] * w;
            for j in 0..k {
                a[i][j] += r[i] * r[j];
            }
        }
    }
    let Some(inv) = invert(&a) else { return none("the lenslets cannot tell the terms apart; lower the order".into()) };
    let c: Vec<f64> = (0..k).map(|i| (0..k).map(|j| inv[i][j] * b[j]).sum()).collect();
    let left: Vec<f64> = rows.iter().zip(&want).map(|(r, w)| w - r.iter().zip(&c).map(|(x, y)| x * y).sum::<f64>()).collect();
    let sse: f64 = left.iter().map(|e| e * e).sum();
    let s2 = sse / (rows.len() - k) as f64;
    let error = |i: usize| (s2 * inv[i][i].max(0.)).sqrt();
    // The mean of |slope|^2 that is left, for each pupil radius, and what it can stand for.
    let rest = (sse / spots.len() as f64).sqrt() / 1.8412;
    let counts = |t: (i32, i32)| match gone {
        0 => true,
        1 => t.0 > 1,
        _ => t.0 > 1 && t != (2, 0),
    };
    let kept: Vec<usize> = (0..k).filter(|i| counts(terms[*i])).collect();
    let rms = kept.iter().map(|i| c[*i] * c[*i]).sum::<f64>().sqrt();
    let doubt = 2. * kept.iter().map(|i| error(*i).powi(2)).sum::<f64>().sqrt();
    let (mut high, mut low) = (f64::NEG_INFINITY, f64::INFINITY);
    for i in -50..=50 {
        for j in -50..=50 {
            let (x, y) = (f64::from(i) / 50., f64::from(j) / 50.);
            if x.hypot(y) <= 1. {
                let w: f64 = kept.iter().map(|i| c[*i] * zern(terms[*i].0, terms[*i].1, x, y)).sum();
                (high, low) = (high.max(w), low.min(w));
            }
        }
    }
    let mut items = vec![];
    if missing > 0 {
        items.push(Item::nc("lenslets", format!("{missing} lenslets inside the pupil have no spot, and the wavefront there is not known")));
    }
    if jumped > 0 {
        items.push(Item::nc("spots", format!("{jumped} spots moved by more than half a pitch and may belong to the neighbor")));
    }
    items.push(Item::tagged("Wavefront", "rms", V::Pass, format!("{} +- {} nm in the terms, at most {} nm beside them", d3(rms), d3(doubt), d3(rest))));
    items.push(Item::tagged("Wavefront", "peak to valley of the terms", V::Pass, format!("{} nm", d3(high - low))));
    for (i, (n, m)) in terms.iter().enumerate() {
        items.push(Item::tagged("Term", &format!("{n} {m}"), V::Pass, format!("{} +- {} nm", d3(c[i]), d3(2. * error(i)))));
    }
    for (w, l, name) in &limits {
        let (value, from, to) = match w {
            // What is left may point the same way as the terms, so it is added in full.
            What::Rms => (rms, (rms - doubt - rest).max(0.), rms + doubt + rest),
            What::Term(n, m) => {
                let i = terms.iter().position(|t| t == &(*n, *m)).unwrap_or(0);
                let (v, e) = (c[i].abs(), 2. * error(i));
                (v, (v - e).max(0.), v + e)
            }
        };
        let text = format!("{} nm (from {} to {} nm) against {}", d3(value), d3(from), d3(to), l.show());
        items.push(match l.verdict(from, to) {
            V::NotChecked => Item::nc(name, format!("{text}; too close to call")),
            V::Pass if missing > 0 || jumped > 0 || t.dropped => Item::nc(name, format!("{text}, from the lenslets that can be used; the others are not known")),
            v => Item::new(name, v, text),
        });
    }
    if t.dropped {
        items.push(lost("lenslets"));
    }
    let taken = ["Nothing was taken out", "Tilt was taken out", "Tilt and defocus were taken out"][gone as usize];
    let notes = vec![format!("{taken}. {outside} lenslets reach over the edge of the pupil and were left out."), "What is finer than a lenslet, or lies outside the whole lenslets at the edge, is not seen. Each term is given as its rms over the pupil. W is the optical path: a spot moves towards +x where W grows with x.".to_string()];
    Ok(finish(&head, &notes, &items, cli.json))
}

/// Does the whole square lenslet lie in the pupil?
fn inside(x: f64, y: f64, pitch: f64, radius: f64) -> bool {
    (x.abs() + pitch / 2.).hypot(y.abs() + pitch / 2.) <= radius * (1. + 1e-9)
}
