//! Aberrations of a lens file, for `wave zmx`: the five Seidel sums surface by surface, the astigmatic field curves, distortion,
//! longitudinal aberration and the two chromatic errors.
//!
//! Seidel sums are those of Welford (Aberrations of Optical Systems), with the index taken negative after each mirror. The field
//! curves are the crossing of two rays close beside the chief ray (in the plane of the field and across it).

use super::cmd::*;
use super::rays::*;
use super::zmx::{box_at, land, paraxial_height, text_at, INK};
use super::{fmt, Outcome};

/// S1 spherical, S2 coma, S3 astigmatism, S4 Petzval, S5 distortion, in mm, of one surface.
pub(super) type Seidel = [f64; 5];

/// The Seidel sums of each surface, for the marginal ray (y, u) and the chief ray (yb, ub) at the first surface. `ns` is the index
/// behind each surface.
pub(super) fn seidel(sys: &Sys, ns: &[f64], mut y: f64, mut u: f64, mut yb: f64, mut ub: f64) -> Vec<Seidel> {
    let mut n = 1_f64;
    let h = n * (ub * y - u * yb);
    let mut out = vec![];
    for (i, s) in sys.surfs.iter().enumerate() {
        if i > 0 {
            let t = sys.surfs[i - 1].t;
            y += u * t;
            yb += ub * t;
        }
        let next = if s.glass == "MIRROR" { -n } else { ns[i] * n.signum() };
        let c = s.c;
        let (a, ab) = (n * (u + y * c), n * (ub + yb * c));
        let (un, ubn) = ((n * u - y * c * (next - n)) / next, (n * ub - yb * c * (next - n)) / next);
        let du = un / next - u / n;
        let (d1, d2) = (1. / next - 1. / n, 1. / (next * next) - 1. / (n * n));
        let mut sum = [-a * a * y * du, -a * ab * y * du, -ab * ab * y * du, -h * h * c * d1, -ab * (ab * ab * y * d2 - (h + ab * y) * yb * c * d1)];
        let bend = (s.k * c * c * c + 8. * s.asph.first().copied().unwrap_or(0.)) * (next - n) * y.powi(4);
        if bend != 0. && y.abs() > 1e-12 {
            let e = yb / y;
            sum[0] += bend;
            sum[1] += bend * e;
            sum[2] += bend * e * e;
            sum[4] += bend * e * e * e;
        }
        out.push(sum);
        (n, u, ub) = (next, un, ubn);
    }
    out
}

/// Where a thin pencil about the chief ray comes to a focus, from the plane z: (tangential, sagittal) in mm.
fn foci(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z: f64) -> Option<(f64, f64)> {
    let e = 1e-3;
    let at = |px: f64, py: f64| land(sys, s, ns, zp, field, px, py, z).ok();
    let (a, b) = (at(0., e)?, at(0., -e)?);
    let (c, d) = (at(e, 0.)?, at(-e, 0.)?);
    let (mt, ms) = (a[3] - b[3], c[2] - d[2]);
    (mt.abs() > 1e-15 && ms.abs() > 1e-15).then(|| (-(a[1] - b[1]) / mt, -(c[0] - d[0]) / ms))
}

/// Distortion of the chief ray in percent; None on the axis.
fn distortion(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z: f64) -> Option<f64> {
    let ideal = paraxial_height(sys, s, ns, zp, field, z);
    let real = land(sys, s, ns, zp, field, 0., 0., z).ok()?;
    (ideal.abs() > 1e-9).then(|| 100. * (real[1] - ideal) / ideal)
}

/// The largest size among the numbers, never 0.
fn span(v: impl Iterator<Item = f64>) -> f64 {
    v.fold(1e-6_f64, |a, x| a.max(x.abs()))
}

/// What is worked out, with the lines to show and the picture.
pub(super) struct Report {
    pub items: Vec<Item>,
    /// SVG below y = 0, and its height.
    pub picture: (String, f64),
}

pub(super) fn report(sys: &Sys, s: &Setup, zp: f64, z: f64, object: Option<f64>, limit_distortion: Option<f64>) -> Result<Report, Outcome> {
    let ns = sys.indices(s.waves[0]).map_err(|e| bad(&e))?;
    let mut items = vec![];
    let most = s.fields.iter().copied().fold(0_f64, |a, f| if f.abs() > a.abs() { f } else { a });

    // Seidel sums, for the marginal ray and the chief ray of the largest field.
    let (u, y) = match object {
        None => (0., s.beam / 2.),
        Some(d) => (s.beam / 2. / (d + zp), d * s.beam / 2. / (d + zp)),
    };
    let ub = match object {
        None => most.to_radians().tan(),
        Some(d) => -most / (d + zp),
    };
    let each = seidel(sys, &ns, y, u, -zp * ub, ub);
    let mut total = [0_f64; 5];
    for (i, v) in each.iter().enumerate() {
        for k in 0..5 {
            total[k] += v[k];
        }
        items.push(Item::tagged("Seidel", &format!("surface {}", sys.surfs[i].name), V::Pass, format!("S1 {:.6}, S2 {:.6}, S3 {:.6}, S4 {:.6}, S5 {:.6} mm", v[0], v[1], v[2], v[3], v[4])));
    }
    let wave = s.waves[0] * 1e-6;
    items.push(Item::tagged("Seidel", "sum", V::Pass, format!("S1 {:.6}, S2 {:.6}, S3 {:.6}, S4 {:.6}, S5 {:.6} mm", total[0], total[1], total[2], total[3], total[4])));
    items.push(Item::tagged("Third order", "waves", V::Pass, format!("W040 {} spherical, W131 {} coma, W222 {} astigmatism, W220 {} field curvature, W311 {} distortion, at {}", d3(total[0] / 8. / wave), d3(total[1] / 2. / wave), d3(total[2] / 2. / wave), d3((total[2] + total[3]) / 4. / wave), d3(total[4] / 2. / wave), field_name(s, most))));

    // Field curves and distortion from the axis to the largest field.
    let steps: Vec<f64> = (0..=20).map(|i| most * f64::from(i) / 20.).collect();
    let curves: Vec<(f64, Option<(f64, f64)>, Option<f64>)> = steps.iter().map(|f| (*f, foci(sys, s, &ns, zp, *f, z), distortion(sys, s, &ns, zp, *f, z))).collect();
    for field in &s.fields {
        let name = field_name(s, *field);
        match foci(sys, s, &ns, zp, *field, z) {
            Some((t, sag)) => items.push(Item::tagged("Field curves", &name, V::Pass, format!("tangential focus {} mm, sagittal {} mm from the image plane, astigmatism {} mm", d3(t), d3(sag), d3(t - sag)))),
            None => items.push(Item::nc(&format!("field curves {name}"), "no thin pencil gets through here".into())),
        }
        if let Some(lim) = limit_distortion {
            if let Some(v) = distortion(sys, s, &ns, zp, *field, z) {
                items.push(Item::new(&format!("distortion {name}"), if Op::Le.holds(v.abs(), lim) { V::Pass } else { V::Fail }, format!("{} % against <= {} %", d3(v), fmt(lim))));
            }
        }
    }

    // Longitudinal aberration on the axis, each wavelength: where each zone of the pupil crosses the axis.
    let mut zones: Vec<Vec<(f64, f64)>> = vec![];
    for w in &s.waves {
        let n = sys.indices(*w).map_err(|e| bad(&e))?;
        zones.push((1..=20).filter_map(|i| {
            let p = f64::from(i) / 20.;
            let h = land(sys, s, &n, zp, 0., 0., p, z).ok()?;
            (h[3].abs() > 1e-12).then(|| (p, -h[1] / h[3]))
        }).collect());
    }
    if let Some(v) = zones.first().and_then(|z| Some((z.first()?.1, z.last()?.1))) {
        items.push(Item::tagged("Spherical", "on the axis", V::Pass, format!("the edge of the pupil focuses {} mm from where the middle does", d3(v.1 - v.0))));
    }
    if s.waves.len() > 1 {
        let back: Vec<(f64, f64)> = s.waves.iter().filter_map(|w| sys.indices(*w).ok().and_then(|n| sys.back(&n, object)).map(|b| (*w, b))).collect();
        let first = back.first().map_or(0., |b| b.1);
        items.push(Item::tagged("Colour", "focus shift", V::Pass, back.iter().map(|(w, b)| format!("{} nm {} mm", fmt(*w), d3(b - first))).collect::<Vec<_>>().join(", ")));
        let low = s.waves.iter().copied().fold(f64::MAX, f64::min);
        let high = s.waves.iter().copied().fold(0_f64, f64::max);
        let height = |w: f64| sys.indices(w).ok().and_then(|n| land(sys, s, &n, zp, most, 0., 0., z).ok()).map(|h| h[1]);
        if let (Some(a), Some(b)) = (height(low), height(high)) {
            items.push(Item::tagged("Colour", "lateral", V::Pass, format!("{} um between {} nm and {} nm at {}", um(b - a), fmt(low), fmt(high), field_name(s, most))));
        }
    }

    // Three plots side by side: longitudinal aberration, field curves, distortion.
    let (side, high) = (290., 260.);
    let mut o = String::new();
    let zmax = span(zones.iter().flatten().map(|p| p.1));
    let fmax = span(curves.iter().filter_map(|c| c.1).flat_map(|f| [f.0, f.1]));
    let dmax = span(curves.iter().filter_map(|c| c.2));
    let titles = [format!("Longitudinal, +/- {} mm, up the pupil", d3(zmax)), format!("Field curves, +/- {} mm: T solid, S dashed", d3(fmax)), format!("Distortion, +/- {} %", d3(dmax))];
    for (i, title) in titles.iter().enumerate() {
        let x0 = 20. + i as f64 * (side + 20.);
        o += &text_at(x0, 12., title);
        o += &box_at(x0, 20., side, high);
        o += &format!("<path d=\"M{:.1} 20 V{:.1}\" stroke=\"#94a3b8\" fill=\"none\"/>\n", x0 + side / 2., 20. + high);
    }
    let line = |i: usize, max: f64, pts: Vec<(f64, f64)>, colour: &str, dash: &str| {
        let x0 = 20. + i as f64 * (side + 20.);
        let p = pts.iter().map(|(v, up)| format!("{:.2},{:.2}", x0 + side / 2. + v / max * side * 0.48, 20. + high - up * high)).collect::<Vec<_>>().join(" ");
        format!("<polyline points=\"{p}\" fill=\"none\" stroke=\"{colour}\" stroke-width=\"1.4\"{dash}/>\n")
    };
    for (k, zone) in zones.iter().enumerate() {
        o += &line(0, zmax, zone.iter().map(|(p, v)| (*v, *p)).collect(), INK[k % INK.len()], "");
    }
    let up = |f: f64| if most == 0. { 0. } else { f / most };
    o += &line(1, fmax, curves.iter().filter_map(|c| c.1.map(|f| (f.0, up(c.0)))).collect(), INK[0], "");
    o += &line(1, fmax, curves.iter().filter_map(|c| c.1.map(|f| (f.1, up(c.0)))).collect(), INK[0], " stroke-dasharray=\"6 4\"");
    o += &line(2, dmax, curves.iter().filter_map(|c| c.2.map(|d| (d, up(c.0)))).collect(), INK[2], "");
    Ok(Report { items, picture: (o, high + 40.) })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn surf(c: f64, k: f64, glass: &str) -> Surf {
        Surf { name: "1".into(), c, k, t: 0., semi: 1e9, glass: glass.into(), dn: 0., poses: vec![], asph: vec![], turn: None }
    }

    #[test]
    fn a_thin_lens_with_the_stop_on_it_has_the_textbook_sums() {
        // Welford: S3 = H^2 K, S4 = H^2 K / n, S5 = 0, where K is the power and H the invariant.
        let sys = Sys { surfs: vec![surf(0.02, 0., "G"), surf(-0.02, 0., "AIR")], index: Index::new(), tilted: false };
        let each = seidel(&sys, &[1.5, 1.], 5., 0., 0., 0.05);
        let sum = |k: usize| each.iter().map(|v| v[k]).sum::<f64>();
        let (h2, power) = ((0.05_f64 * 5.).powi(2), 0.5 * 0.04);
        assert!((sum(2) - h2 * power).abs() < 1e-12, "{}", sum(2));
        assert!((sum(3) - h2 * power / 1.5).abs() < 1e-12, "{}", sum(3));
        assert!(sum(4).abs() < 1e-12, "{}", sum(4));
    }

    #[test]
    fn a_parabolic_mirror_has_no_spherical_aberration() {
        let sys = Sys { surfs: vec![surf(-0.005, -1., "MIRROR")], index: Index::new(), tilted: false };
        assert!(seidel(&sys, &[1.], 10., 0., 0., 0.02)[0][0].abs() < 1e-15);
    }
}
