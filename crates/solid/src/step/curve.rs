//! The curves of edges and of swept surfaces, and cutting them into points.

use std::f64::consts::TAU;

use super::TURN;
use super::file::{File, Frame, P, norm};
use crate::vec::{D, ddot, dsub};

/// One more than the highest degree that is read. Programs write up to 25.
pub const N: usize = 26;

pub fn away(a: D, b: D) -> f64 {
    ddot(dsub(a, b), dsub(a, b)).sqrt()
}

/// A spline of any degree: its knots are written out, each as often as it counts.
#[derive(Clone, Debug)]
pub struct Spline {
    pub degree: usize,
    pub knots: Vec<f64>,
    /// With the weight as the fourth value, and the others times it.
    pub points: Vec<[f64; 4]>,
}

pub fn spread(knots: &[f64], times: &[f64]) -> Vec<f64> {
    knots.iter().zip(times).flat_map(|(k, n)| std::iter::repeat_n(*k, (*n).clamp(0., 64.) as usize)).collect()
}

/// Knots for the kinds that do not write them.
pub fn plain_knots(kind: &str, n: usize, degree: usize) -> Vec<f64> {
    // A degree that is not read anyway gets no knots: the file says it, and memory for it would be asked for here before
    // anything looks at it (audit: a degree of 10^11 asked for 800 GB, and 0 divided by zero).
    if degree == 0 || degree >= N || n <= degree {
        return vec![];
    }
    match kind {
        "UNIFORM" => (0..n + degree + 1).map(|i| i as f64 - degree as f64).collect(),
        "BEZIER" => {
            let spans = ((n - 1) / degree).max(1);
            let mut k = vec![0.; degree + 1];
            (1..=spans).for_each(|s| k.extend(std::iter::repeat_n(s as f64, if s == spans { degree + 1 } else { degree })));
            k
        }
        _ => {
            let inner = (n + 1).saturating_sub(degree + 1);
            let mut k = vec![0.; degree + 1];
            k.extend((1..inner).map(|i| i as f64));
            k.extend(std::iter::repeat_n(inner as f64, degree + 1));
            k
        }
    }
}

/// The knot span of `t`, and how much of each of its points is in the result, with how that changes.
pub fn basis(knots: &[f64], degree: usize, n: usize, t: f64) -> (usize, [f64; N], [f64; N]) {
    let p = degree.min(N - 1);
    let (lo, hi) = (knots[p], knots[n]);
    let t = t.clamp(lo, hi);
    let mut s = knots.partition_point(|k| *k <= t).saturating_sub(1).clamp(p, n - 1);
    while s > p && knots[s] >= knots[s + 1] {
        s -= 1;
    }
    let (mut v, mut less) = ([0.; N], [0.; N]);
    v[0] = 1.;
    for j in 1..=p {
        if j == p {
            less = v;
        }
        let mut keep = 0.;
        for r in 0..j {
            let (right, left) = (knots[s + r + 1], knots[s + 1 + r - j]);
            let k = if right > left { v[r] / (right - left) } else { 0. };
            v[r] = keep + (right - t) * k;
            keep = (t - left) * k;
        }
        v[j] = keep;
    }
    if p == 0 {
        return (s, v, [0.; N]);
    }
    let mut slope = [0.; N];
    for r in 0..=p {
        let span = |i: usize| { let w = knots[i + p] - knots[i]; if w > 0. { p as f64 / w } else { 0. } };
        let i = s + r - p;
        slope[r] = if r > 0 { less[r - 1] * span(i) } else { 0. } - if r < p { less[r] * span(i + 1) } else { 0. };
    }
    (s, v, slope)
}

impl Spline {
    pub fn good(&self) -> bool {
        self.degree >= 1 && self.degree < N && self.points.len() > self.degree && self.knots.len() == self.points.len() + self.degree + 1 && self.knots.windows(2).all(|w| w[0] <= w[1]) && self.range().1 > self.range().0
    }

    pub fn range(&self) -> (f64, f64) {
        (self.knots[self.degree], self.knots[self.points.len()])
    }

    pub fn at(&self, t: f64) -> D {
        let (s, v, _) = basis(&self.knots, self.degree, self.points.len(), t);
        let mut q = [0.; 4];
        for r in 0..=self.degree {
            let p = self.points[s + r - self.degree];
            (0..4).for_each(|k| q[k] += v[r] * p[k]);
        }
        [q[0] / q[3], q[1] / q[3], q[2] / q[3]]
    }
}

#[derive(Clone, Debug)]
pub enum Curve {
    Line { at: D, way: D },
    /// A circle or an ellipse.
    Round { frame: Frame, a: f64, b: f64 },
    Spline(Spline),
    Hyperbola { frame: Frame, a: f64, b: f64 },
    Parabola { frame: Frame, focus: f64 },
    /// Points that are cut already.
    Points(Vec<D>),
}

impl Curve {
    pub fn read(file: &File, id: u32, deep: usize) -> Option<Curve> {
        if deep > 8 {
            return None;
        }
        if let Some(s) = spline(file, id) {
            return s.good().then_some(Curve::Spline(s));
        }
        let (name, p) = file.one(id)?;
        let frame = || file.frame(p.get(1)?.id()?);
        let num = |i: usize| p.get(i).and_then(P::num);
        Some(match name {
            "LINE" => Curve::Line { at: file.point(p.get(1)?.id()?)?, way: file.direction(file.part(p.get(2)?.id()?, "VECTOR")?.get(1)?.id()?)? },
            "CIRCLE" => Curve::Round { frame: frame()?, a: num(2)?, b: num(2)? },
            "ELLIPSE" => Curve::Round { frame: frame()?, a: num(2)?, b: num(3)? },
            "HYPERBOLA" => Curve::Hyperbola { frame: frame()?, a: num(2)?, b: num(3)? },
            "PARABOLA" => Curve::Parabola { frame: frame()?, focus: num(2)? },
            "POLYLINE" => Curve::Points(p.get(1)?.list()?.iter().filter_map(|x| file.point(x.id()?)).collect()),
            "SURFACE_CURVE" | "SEAM_CURVE" | "INTERSECTION_CURVE" | "TRIMMED_CURVE" => Curve::read(file, p.get(1)?.id()?, deep + 1)?,
            _ => return None,
        })
    }

    pub fn at(&self, t: f64) -> D {
        match self {
            Curve::Line { at, way } => [0, 1, 2].map(|k| at[k] + way[k] * t),
            Curve::Round { frame, a, b } => frame.put([a * t.cos(), b * t.sin(), 0.]),
            Curve::Spline(s) => s.at(t),
            Curve::Hyperbola { frame, a, b } => frame.put([a * t.cosh(), b * t.sinh(), 0.]),
            Curve::Parabola { frame, focus } => frame.put([focus * t * t, 2. * focus * t, 0.]),
            Curve::Points(p) => {
                let i = (t.max(0.) as usize).min(p.len().saturating_sub(2));
                let k = t - i as f64;
                [0, 1, 2].map(|c| p[i][c] + (p[(i + 1).min(p.len() - 1)][c] - p[i][c]) * k)
            }
        }
    }

    /// From where to where it goes, for one that ends by itself.
    pub fn range(&self) -> Option<(f64, f64)> {
        match self {
            Curve::Spline(s) => Some(s.range()),
            Curve::Points(p) => Some((0., p.len() as f64 - 1.)),
            Curve::Round { .. } => Some((0., TAU)),
            _ => None,
        }
    }

    /// The place on the curve that is nearest to a point.
    pub fn near(&self, p: D) -> f64 {
        match self {
            Curve::Line { at, way } => ddot(dsub(p, *at), *way),
            Curve::Round { frame, a, b } => { let q = frame.of(p); (q[1] / b).atan2(q[0] / a) }
            Curve::Hyperbola { frame, b, .. } => (frame.of(p)[1] / b).asinh(),
            Curve::Parabola { frame, focus } => frame.of(p)[1] / (2. * focus),
            _ => {
                let (a, b) = self.range().unwrap_or((0., 1.));
                // An end is an end, also when the curve comes close to itself.
                for t in [a, b] {
                    if away(self.at(t), p) < 1e-7 * (b - a).abs().max(1e-3) {
                        return t;
                    }
                }
                let n = match self { Curve::Spline(s) => (s.points.len() * 4).clamp(24, 4000), Curve::Points(p) => p.len() * 2, _ => 100 };
                let far = |t: f64| away(self.at(t), p);
                let step = (b - a) / n as f64;
                let (mut best, mut d) = (a, f64::MAX);
                for i in 0..=n {
                    let t = a + step * i as f64;
                    let e = far(t);
                    if e < d {
                        (best, d) = (t, e);
                    }
                }
                let (mut lo, mut hi) = ((best - step).max(a), (best + step).min(b));
                for _ in 0..60 {
                    let (x, y) = (lo + (hi - lo) * 0.382, lo + (hi - lo) * 0.618);
                    if far(x) < far(y) { hi = y } else { lo = x }
                }
                (lo + hi) / 2.
            }
        }
    }

    /// The points from one corner to the other: `along` the way the curve runs, or against it.
    pub fn between(&self, a: D, b: D, same: bool, along: bool, fine: f64) -> Vec<D> {
        let (mut t0, mut t1) = (self.near(a), self.near(b));
        match self {
            Curve::Line { .. } => return vec![a, b],
            Curve::Round { .. } => {
                if same {
                    t1 = t0 + if along { TAU } else { -TAU };
                } else if along {
                    t1 = t0 + (t1 - t0).rem_euclid(TAU);
                } else {
                    t1 = t0 - (t0 - t1).rem_euclid(TAU);
                }
            }
            Curve::Spline(_) | Curve::Points(_) => {
                let (lo, hi) = self.range().unwrap_or((0., 1.));
                let closed = away(self.at(lo), self.at(hi)) < fine;
                if same {
                    (t0, t1) = if along { (lo, hi) } else { (hi, lo) };
                } else if closed && along && t1 <= t0 {
                    // It starts before the place where the curve closes, and goes on after it.
                    if (hi - t0).abs() < 1e-9 * (hi - lo) { t0 = lo } else {
                        let mut out = self.cut(t0, hi, fine);
                        out.pop();
                        out.extend(self.cut(lo, t1, fine));
                        return out;
                    }
                } else if closed && !along && t1 >= t0 {
                    if (t0 - lo).abs() < 1e-9 * (hi - lo) { t0 = hi } else {
                        let mut out = self.cut(t0, lo, fine);
                        out.pop();
                        out.extend(self.cut(hi, t1, fine));
                        return out;
                    }
                }
            }
            _ => {}
        }
        self.cut(t0, t1, fine)
    }

    pub fn cut(&self, t0: f64, t1: f64, fine: f64) -> Vec<D> {
        self.places(t0, t1, fine).iter().map(|t| self.at(*t)).collect()
    }

    /// Where to cut, so that straight pieces stay close to the curve.
    pub fn places(&self, t0: f64, t1: f64, fine: f64) -> Vec<f64> {
        match self {
            Curve::Line { .. } => vec![t0, t1],
            Curve::Round { a, b, .. } => {
                let n = ((t1 - t0).abs() / step(a.max(*b), fine) - 1e-9).ceil().max(2.) as usize;
                (0..=n).map(|i| t0 + (t1 - t0) * i as f64 / n as f64).collect()
            }
            Curve::Points(_) => {
                let (lo, hi) = (t0.min(t1), t0.max(t1));
                let mut out = vec![lo];
                out.extend((lo.floor() as usize + 1..hi.ceil() as usize).map(|i| i as f64));
                out.push(hi);
                if t1 < t0 {
                    out.reverse();
                }
                out
            }
            _ => {
                // Each span of a spline is smooth, so it is halved until it is straight enough.
                let (lo, hi) = (t0.min(t1), t0.max(t1));
                let mut marks = vec![lo];
                if let Curve::Spline(s) = self {
                    marks.extend(s.knots.iter().copied().filter(|k| *k > lo + 1e-9 * (hi - lo) && *k < hi - 1e-9 * (hi - lo)));
                    marks.dedup();
                } else {
                    marks.extend((1..8).map(|i| lo + (hi - lo) * i as f64 / 8.));
                }
                marks.push(hi);
                let mut out = vec![lo];
                for w in marks.windows(2) {
                    self.halve(w[0], w[1], self.at(w[0]), self.at(w[1]), fine, 0, &mut out);
                }
                if t1 < t0 {
                    out.reverse();
                }
                out
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn halve(&self, a: f64, b: f64, p: D, q: D, fine: f64, deep: usize, out: &mut Vec<f64>) {
        let m = (a + b) / 2.;
        let mid = self.at(m);
        let off = |r: D| {
            let (e, v) = (dsub(q, p), dsub(r, p));
            let k = (ddot(v, e) / ddot(e, e).max(1e-300)).clamp(0., 1.);
            away(r, [0, 1, 2].map(|i| p[i] + e[i] * k))
        };
        let bend = ddot(norm(dsub(mid, p)), norm(dsub(q, mid)));
        let long = away(p, q) + away(p, mid);
        let quarter = off(self.at((a * 3. + b) / 4.)).max(off(self.at((a + b * 3.) / 4.)));
        // A bent piece has a point between its ends, or a face beside it could have no area.
        if deep == 0 && off(mid) > long * 1e-7 || deep < 10 && long > fine * 0.1 && (off(mid).max(quarter) > fine || bend < (TURN * 1.2).cos() && off(mid) > fine * 0.05) {
            self.halve(a, m, p, mid, fine, deep + 1, out);
            self.halve(m, b, mid, q, fine, deep + 1, out);
        } else {
            out.push(b);
        }
    }
}

/// How far a circle may turn between two points: never more than a few degrees, and less where it is large.
pub fn step(radius: f64, fine: f64) -> f64 {
    if radius <= fine {
        return TAU / 8.;
    }
    (2. * (1. - fine / radius).clamp(-1., 1.).acos()).clamp(TURN, TURN * 3.).min(TAU / 16.)
}

fn spline(file: &File, id: u32) -> Option<Spline> {
    let e = file.all.get(&id)?;
    let of = |n: &str| file.part(id, n);
    let (shape, start) = match of("B_SPLINE_CURVE") {
        Some(p) => (p, 0),
        None => (e.iter().find(|x| x.0.ends_with("_CURVE") || x.0 == "B_SPLINE_CURVE_WITH_KNOTS").filter(|x| x.0.contains("B_SPLINE") || x.0.contains("UNIFORM_CURVE") || x.0.contains("BEZIER_CURVE"))?.1.as_slice(), 1),
    };
    let degree = shape.get(start)?.num()? as usize;
    let points: Vec<D> = shape.get(start + 1)?.list()?.iter().filter_map(|x| file.point(x.id()?)).collect();
    let knots = match of("B_SPLINE_CURVE_WITH_KNOTS") {
        Some(p) => { let i = if start == 0 { 0 } else { 6 }; spread(&p.get(i + 1)?.nums(), &p.get(i)?.nums()) }
        None => plain_knots(if of("UNIFORM_CURVE").is_some() { "UNIFORM" } else if of("BEZIER_CURVE").is_some() { "BEZIER" } else { "" }, points.len(), degree),
    };
    // Multiplicities stand before the knots.
    let weights = of("RATIONAL_B_SPLINE_CURVE").and_then(|p| Some(p.first()?.nums())).filter(|w| w.len() == points.len());
    Some(Spline { degree, knots, points: points.iter().enumerate().map(|(i, p)| { let w = weights.as_ref().map_or(1., |w| w[i]); [p[0] * w, p[1] * w, p[2] * w, w] }).collect() })
}

#[cfg(test)]
mod tests {
    use super::plain_knots;

    #[test]
    fn a_degree_of_zero_gets_no_knots_and_does_not_divide_by_it() {
        for kind in ["BEZIER", "UNIFORM", ""] {
            assert!(plain_knots(kind, 2, 0).is_empty(), "{kind}");
        }
    }

    /// Before, this asked for 16 TB. It is not run against the old code, which would fill the memory of the computer.
    #[test]
    fn a_degree_no_program_writes_asks_for_no_memory() {
        for kind in ["BEZIER", "UNIFORM", ""] {
            assert!(plain_knots(kind, 4, 1 << 40).is_empty(), "{kind}");
            assert!(plain_knots(kind, 2, 2).is_empty(), "{kind}: fewer points than the degree needs");
        }
        assert_eq!(plain_knots("BEZIER", 4, 3), [0., 0., 0., 0., 1., 1., 1., 1.]);
    }
}
