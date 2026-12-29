//! The surfaces of faces: from two numbers to a point, and back.

use std::f64::consts::{FRAC_PI_2, TAU};

use super::curve::{Curve, N, away, basis, plain_knots, spread, step};
use super::file::{File, Frame, P};
use crate::vec::{D, ddot, dsub};

pub enum Surface {
    Plane(Frame),
    /// `slope` is how much wider it gets for each unit along: 0 for a cylinder.
    Cone { frame: Frame, radius: f64, slope: f64 },
    Ball { frame: Frame, radius: f64 },
    Ring { frame: Frame, large: f64, small: f64 },
    /// A curve that moves along a line.
    Pushed { curve: Curve, way: D },
    /// A curve that turns around a line.
    Turned { curve: Curve, frame: Frame },
    Spline(Net),
}

/// A spline in two directions.
pub struct Net {
    pu: usize,
    pv: usize,
    ku: Vec<f64>,
    kv: Vec<f64>,
    nu: usize,
    nv: usize,
    /// Along v first, with weights.
    points: Vec<[f64; 4]>,
    wrap: [bool; 2],
    /// A few spots of it, to begin a search from.
    spots: Vec<(f64, f64, D)>,
}

impl Net {
    fn at(&self, u: f64, v: f64) -> (D, D, D) {
        let fold = |t: f64, k: &[f64], p: usize, n: usize, wrap: bool| if wrap { let (a, b) = (k[p], k[n]); if t < a || t > b { a + (t - a).rem_euclid(b - a) } else { t } } else { t };
        let (u, v) = (fold(u, &self.ku, self.pu, self.nu, self.wrap[0]), fold(v, &self.kv, self.pv, self.nv, self.wrap[1]));
        let (su, a, da) = basis(&self.ku, self.pu, self.nu, u);
        let (sv, b, db) = basis(&self.kv, self.pv, self.nv, v);
        let (mut s, mut su_, mut sv_) = ([0.; 4], [0.; 4], [0.; 4]);
        for i in 0..=self.pu {
            let row = (su + i - self.pu) * self.nv + sv - self.pv;
            let (mut q, mut dq) = ([0.; 4], [0.; 4]);
            for j in 0..=self.pv {
                let p = self.points[row + j];
                for k in 0..4 {
                    q[k] += b[j] * p[k];
                    dq[k] += db[j] * p[k];
                }
            }
            for k in 0..4 {
                s[k] += a[i] * q[k];
                su_[k] += da[i] * q[k];
                sv_[k] += a[i] * dq[k];
            }
        }
        let p = [0, 1, 2].map(|k| s[k] / s[3]);
        (p, [0, 1, 2].map(|k| (su_[k] - su_[3] * p[k]) / s[3]), [0, 1, 2].map(|k| (sv_[k] - sv_[3] * p[k]) / s[3]))
    }

    fn range(&self) -> [(f64, f64); 2] {
        [(self.ku[self.pu], self.ku[self.nu]), (self.kv[self.pv], self.kv[self.nv])]
    }

    /// Goes to the nearest spot from a guess. Gives the place and how far off it is.
    fn seek(&self, p: D, mut u: f64, mut v: f64) -> (f64, f64, f64) {
        let [(u0, u1), (v0, v1)] = self.range();
        let keep = |t: f64, a: f64, b: f64, wrap: bool| if wrap { t } else { t.clamp(a, b) };
        let (mut s, mut a, mut b) = self.at(u, v);
        let mut far = away(s, p);
        for _ in 0..40 {
            let r = dsub(p, s);
            let (aa, ab, bb, ar, br) = (ddot(a, a), ddot(a, b), ddot(b, b), ddot(a, r), ddot(b, r));
            // A little held back, so it also moves where the surface closes to a point.
            let (aa, bb) = (aa * (1. + 1e-9) + 1e-30, bb * (1. + 1e-9) + 1e-30);
            let det = aa * bb - ab * ab;
            let (mut du, mut dv) = if det > 1e-14 * aa * bb { ((ar * bb - br * ab) / det, (br * aa - ar * ab) / det) } else { (ar / aa, br / bb) };
            let mut moved = false;
            for _ in 0..8 {
                let (x, y) = (keep(u + du, u0, u1, self.wrap[0]), keep(v + dv, v0, v1, self.wrap[1]));
                let t = self.at(x, y);
                let d = away(t.0, p);
                if d < far {
                    moved = (x - u).abs() > 1e-13 * (u1 - u0) || (y - v).abs() > 1e-13 * (v1 - v0);
                    (u, v, s, a, b, far) = (x, y, t.0, t.1, t.2, d);
                    break;
                }
                (du, dv) = (du / 4., dv / 4.);
            }
            if !moved {
                break;
            }
        }
        (u, v, far)
    }
}

impl Surface {
    pub fn read(file: &File, id: u32, angle: f64, deep: usize) -> Option<Surface> {
        if deep > 4 {
            return None;
        }
        if let Some(n) = net(file, id) {
            return Some(Surface::Spline(n));
        }
        let (name, p) = file.one(id)?;
        let frame = || file.frame(p.get(1)?.id()?);
        let num = |i: usize| p.get(i).and_then(P::num);
        Some(match name {
            "PLANE" => Surface::Plane(frame()?),
            "CYLINDRICAL_SURFACE" => Surface::Cone { frame: frame()?, radius: num(2)?, slope: 0. },
            "CONICAL_SURFACE" => Surface::Cone { frame: frame()?, radius: num(2)?, slope: (num(3)? * angle).tan() },
            "SPHERICAL_SURFACE" => Surface::Ball { frame: frame()?, radius: num(2)? },
            "TOROIDAL_SURFACE" | "DEGENERATE_TOROIDAL_SURFACE" => Surface::Ring { frame: frame()?, large: num(2)?, small: num(3)? },
            "SURFACE_OF_LINEAR_EXTRUSION" => {
                let v = file.part(p.get(2)?.id()?, "VECTOR")?;
                Surface::Pushed { curve: Curve::read(file, p.get(1)?.id()?, 0)?, way: file.direction(v.get(1)?.id()?)? }
            }
            "SURFACE_OF_REVOLUTION" => {
                let a = file.part(p.get(2)?.id()?, "AXIS1_PLACEMENT")?;
                let (at, z) = (file.point(a.get(1)?.id()?)?, a.get(2).and_then(P::id).and_then(|i| file.direction(i)).unwrap_or([0., 0., 1.]));
                Surface::Turned { curve: Curve::read(file, p.get(1)?.id()?, 0)?, frame: Frame::new(at, z, None) }
            }
            "RECTANGULAR_TRIMMED_SURFACE" | "CURVE_BOUNDED_SURFACE" => Surface::read(file, p.get(1)?.id()?, angle, deep + 1)?,
            _ => return None,
        })
    }

    pub fn at(&self, u: f64, v: f64) -> D {
        match self {
            Surface::Plane(f) => f.put([u, v, 0.]),
            Surface::Cone { frame, radius, slope } => { let r = radius + v * slope; frame.put([r * u.cos(), r * u.sin(), v]) }
            Surface::Ball { frame, radius } => frame.put([radius * v.cos() * u.cos(), radius * v.cos() * u.sin(), radius * v.sin()]),
            Surface::Ring { frame, large, small } => { let r = large + small * v.cos(); frame.put([r * u.cos(), r * u.sin(), small * v.sin()]) }
            Surface::Pushed { curve, way } => { let p = curve.at(u); [0, 1, 2].map(|k| p[k] + way[k] * v) }
            Surface::Turned { curve, frame } => {
                let (q, (s, c)) = (frame.of(curve.at(v)), u.sin_cos());
                frame.put([q[0] * c - q[1] * s, q[0] * s + q[1] * c, q[2]])
            }
            Surface::Spline(n) => n.at(u, v).0,
        }
    }

    /// How far u and v go before they are where they began.
    pub fn wrap(&self) -> [Option<f64>; 2] {
        let round = |c: &Curve| match c {
            Curve::Round { .. } => Some(TAU),
            Curve::Spline(_) | Curve::Points(_) => c.range().filter(|r| away(c.at(r.0), c.at(r.1)) < 1e-7 * away(c.at(r.0), c.at((r.0 + r.1) / 2.)).max(1e-9)).map(|r| r.1 - r.0),
            _ => None,
        };
        match self {
            Surface::Plane(_) => [None, None],
            Surface::Cone { .. } | Surface::Ball { .. } => [Some(TAU), None],
            Surface::Ring { .. } => [Some(TAU), Some(TAU)],
            Surface::Pushed { curve, .. } => [round(curve), None],
            Surface::Turned { curve, .. } => [Some(TAU), round(curve)],
            Surface::Spline(n) => { let r = n.range(); [0, 1].map(|k| n.wrap[k].then(|| r[k].1 - r[k].0)) }
        }
    }

    /// The ends of v where the surface closes to a point, below and above.
    pub fn poles(&self) -> [Option<f64>; 2] {
        match self {
            Surface::Ball { .. } => [Some(-FRAC_PI_2), Some(FRAC_PI_2)],
            Surface::Cone { radius, slope, .. } if *slope > 1e-12 => [Some(-radius / slope), None],
            Surface::Cone { radius, slope, .. } if *slope < -1e-12 => [None, Some(-radius / slope)],
            Surface::Turned { curve, frame } => match curve.range().filter(|_| !matches!(curve, Curve::Round { .. })) {
                Some((a, b)) => [a, b].map(|t| { let q = frame.of(curve.at(t)); (q[0].hypot(q[1]) < 1e-7 * (1. + q[2].abs())).then_some(t) }),
                None => [None, None],
            },
            Surface::Spline(n) => {
                let [(u0, u1), (v0, v1)] = n.range();
                [v0, v1].map(|v| { let p = n.at(u0, v).0; (1..5).all(|i| away(n.at(u0 + (u1 - u0) * i as f64 / 4.5, v).0, p) < 1e-7 * (1. + away(p, n.at(u0, (v0 + v1) / 2.).0))).then_some(v) })
            }
            _ => [None, None],
        }
    }

    /// The whole of u and v, for a face without an edge.
    pub fn whole(&self) -> Option<[(f64, f64); 2]> {
        match self {
            Surface::Ball { .. } => Some([(0., TAU), (-FRAC_PI_2, FRAC_PI_2)]),
            Surface::Ring { .. } => Some([(0., TAU), (0., TAU)]),
            Surface::Turned { curve, .. } => Some([(0., TAU), curve.range()?]),
            Surface::Spline(n) => Some(n.range()),
            _ => None,
        }
    }

    /// Where a point of the surface is in u and v, near to where the one before it was.
    pub fn of(&self, p: D, last: Option<(f64, f64)>) -> (f64, f64) {
        let (mut u, mut v) = match self {
            Surface::Plane(f) => { let q = f.of(p); (q[0], q[1]) }
            Surface::Cone { frame, .. } => { let q = frame.of(p); (q[1].atan2(q[0]), q[2]) }
            Surface::Ball { frame, .. } => { let q = frame.of(p); (q[1].atan2(q[0]), q[2].atan2(q[0].hypot(q[1]))) }
            Surface::Ring { frame, large, small } => {
                let q = frame.of(p);
                // A ring that goes through its own middle has an inner side as well.
                let r = q[0].hypot(q[1]);
                if large < small && away(self.at(q[1].atan2(q[0]) + TAU / 2., q[2].atan2(-r - large)), p) < away(self.at(q[1].atan2(q[0]), q[2].atan2(r - large)), p) {
                    (q[1].atan2(q[0]) + TAU / 2., q[2].atan2(-r - large))
                } else {
                    (q[1].atan2(q[0]), q[2].atan2(r - large))
                }
            }
            Surface::Pushed { curve, way } => {
                // Along the line until it is level with the curve: seen from that direction, curve and point lie in a plane.
                let flat = |q: D| { let k = ddot(q, *way); [0, 1, 2].map(|i| q[i] - way[i] * k) };
                let u = match curve {
                    Curve::Line { at, way: w } => { let w2 = flat(*w); ddot(dsub(flat(p), flat(*at)), w2) / ddot(w2, w2).max(1e-30) }
                    _ => near_flat(curve, &flat, p, last.map(|l| l.0)),
                };
                (u, ddot(dsub(p, curve.at(u)), *way))
            }
            Surface::Turned { curve, frame } => {
                let q = frame.of(p);
                let side = |r: D| { let r = frame.of(r); [r[0].hypot(r[1]), r[2], 0.] };
                let v = near_flat(curve, &side, p, last.map(|l| l.1));
                let c = frame.of(curve.at(v));
                (q[1].atan2(q[0]) - c[1].atan2(c[0]), v)
            }
            Surface::Spline(n) => {
                let close = last.map(|(u, v)| n.seek(p, u, v));
                let size = n.spots.iter().map(|s| away(s.2, n.spots[0].2)).fold(0., f64::max);
                match close {
                    Some((u, v, far)) if far < size * 1e-5 => (u, v),
                    _ => {
                        let mut start: Vec<&(f64, f64, D)> = n.spots.iter().collect();
                        start.sort_by(|a, b| away(a.2, p).total_cmp(&away(b.2, p)));
                        let found = start.iter().take(6).map(|s| n.seek(p, s.0, s.1)).chain(close).min_by(|a, b| a.2.total_cmp(&b.2));
                        found.map_or((0., 0.), |f| (f.0, f.1))
                    }
                }
            }
        };
        if let Some((a, b)) = last {
            let w = self.wrap();
            let near = |t: f64, to: f64, w: Option<f64>| w.map_or(t, |w| t + ((to - t) / w).round() * w);
            (u, v) = (near(u, a, w[0]), near(v, b, w[1]));
        }
        (u, v)
    }

    /// How far u and v may go between two points of the mesh, over this part of it.
    pub fn steps(&self, r: [(f64, f64); 2], fine: f64) -> [f64; 2] {
        let wide = [r[0].1 - r[0].0, r[1].1 - r[1].0].map(|x| x.max(1e-12));
        let along = |c: &Curve, a: f64, b: f64| match c {
            Curve::Line { .. } => b - a,
            Curve::Round { a: p, b: q, .. } => step(p.max(*q), fine),
            _ => (b - a) / (c.places(a, b, fine).len() as f64 - 1.).clamp(1., 400.),
        };
        match self {
            Surface::Plane(_) => wide,
            Surface::Cone { radius, slope, .. } => [step((radius + slope * r[1].0).abs().max((radius + slope * r[1].1).abs()), fine), wide[1]],
            Surface::Ball { radius, .. } => [step(*radius, fine); 2],
            Surface::Ring { large, small, .. } => [step(large + small, fine), step(*small, fine)],
            Surface::Pushed { curve, .. } => [along(curve, r[0].0, r[0].1), wide[1]],
            Surface::Turned { curve, frame } => {
                let far = (0..=8).map(|i| { let q = frame.of(curve.at(r[1].0 + wide[1] * i as f64 / 8.)); q[0].hypot(q[1]) }).fold(0., f64::max);
                [step(far, fine), along(curve, r[1].0, r[1].1)]
            }
            Surface::Spline(_) => [0, 1].map(|k| {
                // As many pieces as the most bent of a few lines across needs.
                let many = (0..5).map(|i| {
                    let other = r[1 - k].0 + wide[1 - k] * (i as f64 + 0.5) / 5.;
                    let at = |t: f64| if k == 0 { self.at(t, other) } else { self.at(other, t) };
                    let mut n = 1usize;
                    while n < 256 {
                        let h = wide[k] / n as f64;
                        let bad = (0..n).any(|j| {
                            let a = r[k].0 + h * j as f64;
                            let (p, m, q) = (at(a), at(a + h / 2.), at(a + h));
                            let off = away(m, [0, 1, 2].map(|c| (p[c] + q[c]) / 2.));
                            let bend = ddot(super::file::norm(dsub(m, p)), super::file::norm(dsub(q, m)));
                            off > fine && (off > fine * 4. || bend < 0.9995)
                        });
                        if !bad {
                            break;
                        }
                        n *= 2;
                    }
                    n
                }).max().unwrap_or(1);
                wide[k] / many as f64
            }),
        }
    }
}

/// The place on a curve that is nearest to a point, when both are seen the same way.
fn near_flat(c: &Curve, see: &dyn Fn(D) -> D, p: D, last: Option<f64>) -> f64 {
    let to = see(p);
    let far = |t: f64| away(see(c.at(t)), to);
    let (a, b) = match c {
        Curve::Line { .. } | Curve::Hyperbola { .. } | Curve::Parabola { .. } => {
            // It has no ends: begin near the point itself.
            let t = last.unwrap_or_else(|| c.near(p));
            let w = 1. + away(c.at(t), p).max(far(t)) * 4.;
            (t - w, t + w)
        }
        _ => c.range().unwrap_or((0., 1.)),
    };
    let n = match c { Curve::Spline(s) => (s.points.len() * 4).clamp(32, 2000), Curve::Points(p) => p.len() * 2, _ => 64 };
    let h = (b - a) / n as f64;
    let mut best = (0..=n).map(|i| a + h * i as f64).min_by(|x, y| far(*x).total_cmp(&far(*y))).unwrap_or(a);
    if let Some(l) = last && far(l) < far(best) {
        best = l;
    }
    let closed = c.range().is_some_and(|(a, b)| away(c.at(a), c.at(b)) < 1e-9);
    let (mut lo, mut hi) = if closed && matches!(c, Curve::Round { .. }) || c.range().is_none() { (best - h, best + h) } else { ((best - h).max(a), (best + h).min(b)) };
    for _ in 0..70 {
        let (x, y) = (lo + (hi - lo) * 0.382, lo + (hi - lo) * 0.618);
        if far(x) < far(y) { hi = y } else { lo = x }
    }
    (lo + hi) / 2.
}

fn net(file: &File, id: u32) -> Option<Net> {
    let e = file.all.get(&id)?;
    let of = |n: &str| file.part(id, n);
    let (shape, start) = match of("B_SPLINE_SURFACE") {
        Some(p) => (p, 0),
        None => (e.iter().find(|x| x.0 == "B_SPLINE_SURFACE_WITH_KNOTS" || x.0 == "BEZIER_SURFACE" || x.0.ends_with("UNIFORM_SURFACE"))?.1.as_slice(), 1),
    };
    let (pu, pv) = (shape.get(start)?.num()? as usize, shape.get(start + 1)?.num()? as usize);
    let rows: Vec<Vec<D>> = shape.get(start + 2)?.list()?.iter().map(|r| r.list().unwrap_or_default().iter().filter_map(|x| file.point(x.id()?)).collect()).collect();
    let (nu, nv) = (rows.len(), rows.first()?.len());
    let kind = if of("UNIFORM_SURFACE").is_some() { "UNIFORM" } else if of("BEZIER_SURFACE").is_some() { "BEZIER" } else { "" };
    let (ku, kv) = match of("B_SPLINE_SURFACE_WITH_KNOTS") {
        Some(p) => { let i = if start == 0 { 0 } else { 8 }; (spread(&p.get(i + 2)?.nums(), &p.get(i)?.nums()), spread(&p.get(i + 3)?.nums(), &p.get(i + 1)?.nums())) }
        None => (plain_knots(kind, nu, pu), plain_knots(kind, nv, pv)),
    };
    let ok = |k: &[f64], p: usize, n: usize| (1..N).contains(&p) && n > p && k.len() == n + p + 1 && k.windows(2).all(|w| w[0] <= w[1]) && k[n] > k[p];
    if rows.iter().any(|r| r.len() != nv) || !ok(&ku, pu, nu) || !ok(&kv, pv, nv) {
        return None;
    }
    let weights: Option<Vec<Vec<f64>>> = of("RATIONAL_B_SPLINE_SURFACE").and_then(|p| Some(p.first()?.list()?.iter().map(P::nums).collect()));
    let points = rows.iter().enumerate().flat_map(|(i, r)| r.iter().enumerate().map(|(j, p)| { let w = weights.as_ref().and_then(|w| w.get(i)?.get(j).copied()).unwrap_or(1.); [p[0] * w, p[1] * w, p[2] * w, w] }).collect::<Vec<_>>()).collect();
    let mut n = Net { pu, pv, ku, kv, nu, nv, points, wrap: [false; 2], spots: vec![] };
    let [(u0, u1), (v0, v1)] = n.range();
    let (su, sv) = ((nu * 2).clamp(8, 40), (nv * 2).clamp(8, 40));
    n.spots = (0..=su).flat_map(|i| (0..=sv).map(move |j| (u0 + (u1 - u0) * i as f64 / su as f64, v0 + (v1 - v0) * j as f64 / sv as f64))).map(|(u, v)| (u, v, n.at(u, v).0)).collect();
    let size = n.spots.iter().map(|s| away(s.2, n.spots[0].2)).fold(0., f64::max).max(1e-12);
    // It closes on itself when both ends are the same line, and that line is not where it began by chance.
    let shut = |f: &dyn Fn(f64, f64) -> (D, D, D)| (0..9).all(|i| { let k = i as f64 / 8.; away(f(k, 0.).0, f(k, 1.).0) < size * 1e-6 }) && (0..9).any(|i| { let k = i as f64 / 8.; away(f(k, 0.).0, f(k, 0.5).0) > size * 1e-3 });
    n.wrap = [shut(&|k, e| n.at(u0 + (u1 - u0) * e, v0 + (v1 - v0) * k)), shut(&|k, e| n.at(u0 + (u1 - u0) * k, v0 + (v1 - v0) * e))];
    Some(n)
}
