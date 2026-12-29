//! Two versions of a part: where the surface moved, and what that did to its size, weight and holes.

use std::sync::Arc;

use crate::measure::{Whole, holes};
use crate::vec::{V, add, cross, dot, len, mix, mul, sub, unit};
use crate::{Model, Shape};

/// The old and the new version, cut finer where that shows better what changed, with one mark for each face.
#[derive(Clone, Debug)]
pub struct Difference {
    pub new: Arc<Shape>,
    /// 1 where a face of the new version is not on the old one.
    pub added: Arc<Vec<u8>>,
    /// The face of the whole new version that each face is a piece of.
    pub new_from: Arc<Vec<u32>>,
    pub old: Arc<Shape>,
    /// 1 where a face of the old version is gone.
    pub gone: Arc<Vec<u8>>,
    pub old_from: Arc<Vec<u32>>,
    pub lines: Vec<Line>,
    /// Surfaces closer than this are the same, in mm.
    pub fine: f32,
}

/// One thing that is not the same: what, before, after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub what: String,
    pub before: String,
    pub after: String,
}

impl Difference {
    pub fn same(&self) -> bool {
        self.lines.is_empty() && !self.added.contains(&1) && !self.gone.contains(&1)
    }
}

/// Which triangles are near a spot.
struct Grid<'a> {
    s: &'a Shape,
    low: V,
    cell: f32,
    n: [usize; 3],
    start: Vec<u32>,
    faces: Vec<u32>,
}

impl<'a> Grid<'a> {
    fn new(s: &'a Shape, fine: f32) -> Grid<'a> {
        let side = s.sides().map(|x| x + fine * 4.);
        let many = (s.model.faces.len() as f32 * 2.).clamp(512., 500_000.);
        let cell = (side[0] * side[1] * side[2] / many).cbrt().max(s.across() / 160.).max(fine * 2.);
        let n = side.map(|x| ((x / cell).ceil() as usize).max(1));
        let low = s.low.map(|x| x - fine * 2.);
        let mut g = Grid { s, low, cell, n, start: vec![0; n[0] * n[1] * n[2] + 1], faces: vec![] };
        let mut at = Vec::with_capacity(s.model.faces.len() * 2);
        for f in 0..s.model.faces.len() {
            let c = s.model.corners(f);
            let (lo, hi) = (g.at(min(c).map(|x| x - fine)), g.at(max(c).map(|x| x + fine)));
            let (normal, reach) = (s.normals[f], cell * 0.87 + fine);
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        let mid = add(g.low, mul([x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5], cell));
                        if dot(sub(mid, c[0]), normal).abs() <= reach {
                            at.push(((x * n[1] + y) * n[2] + z, f as u32));
                        }
                    }
                }
            }
        }
        for a in &at {
            g.start[a.0 + 1] += 1;
        }
        for i in 1..g.start.len() {
            g.start[i] += g.start[i - 1];
        }
        let mut to = g.start.clone();
        g.faces = vec![0; at.len()];
        for a in at {
            g.faces[to[a.0] as usize] = a.1;
            to[a.0] += 1;
        }
        g
    }

    fn at(&self, p: V) -> [usize; 3] {
        [0, 1, 2].map(|k| (((p[k] - self.low[k]) / self.cell).max(0.) as usize).min(self.n[k] - 1))
    }

    /// Whether the surface goes through this spot, looking the same way.
    fn has(&self, p: V, out: V, fine: f32) -> bool {
        if (0..3).any(|k| p[k] < self.low[k] || p[k] > self.low[k] + self.n[k] as f32 * self.cell) {
            return false;
        }
        let c = self.at(p);
        let i = (c[0] * self.n[1] + c[1]) * self.n[2] + c[2];
        self.faces[self.start[i] as usize..self.start[i + 1] as usize].iter().any(|&f| dot(self.s.normals[f as usize], out) > 0.5 && from(p, self.s.model.corners(f as usize)) <= fine)
    }
}

fn min(c: [V; 3]) -> V {
    [0, 1, 2].map(|k| c[0][k].min(c[1][k]).min(c[2][k]))
}
fn max(c: [V; 3]) -> V {
    [0, 1, 2].map(|k| c[0][k].max(c[1][k]).max(c[2][k]))
}

/// How far a spot is from a triangle.
pub fn from(p: V, [a, b, c]: [V; 3]) -> f32 {
    let n = cross(sub(b, a), sub(c, a));
    let inside = [(a, b), (b, c), (c, a)].iter().all(|&(s, t)| dot(cross(sub(t, s), sub(p, s)), n) >= 0.);
    if inside && dot(n, n) > 0. {
        return dot(sub(p, a), unit(n)).abs();
    }
    [(a, b), (b, c), (c, a)].iter().map(|&(s, t)| {
        let e = sub(t, s);
        let k = (dot(sub(p, s), e) / dot(e, e).max(1e-30)).clamp(0., 1.);
        len(sub(p, mix(s, t, k)))
    }).fold(f32::MAX, f32::min)
}

/// Marks what of `s` is not on the other, and cuts large faces where only a part of them changed.
fn mark(s: &Shape, other: &Grid, fine: f32, small: f32) -> (Arc<Shape>, Arc<Vec<u8>>, Arc<Vec<u32>>) {
    let (mut m, mut round, mut normals, mut marks) = (Model { size: s.model.size, ..Model::default() }, vec![], vec![], vec![]);
    let (mut bodies, mut pieces) = (s.model.bodies.clone(), vec![]);
    for b in &mut bodies {
        let from = marks.len();
        for f in b.faces.clone() {
            let out = s.normals[f];
            let mut todo = vec![(s.model.corners(f), s.round[f], 0)];
            while let Some((c, r, deep)) = todo.pop() {
                let side = [0, 1, 2].map(|k| len(sub(c[(k + 1) % 3], c[k])));
                let k = (0..3).max_by(|&a, &b| side[a].total_cmp(&side[b])).unwrap_or(0);
                let middle = mul(add(add(c[0], c[1]), c[2]), 1. / 3.);
                // A little inside, so an edge that is shared with a face that moved does not count.
                let spots = [middle, mix(c[0], middle, 0.1), mix(c[1], middle, 0.1), mix(c[2], middle, 0.1)];
                let on = spots.iter().filter(|&&p| other.has(p, out, fine)).count();
                let large = side[k] > small && deep < 18;
                if large && (on > 0 && on < 4 || on == 0 && side[k] > small * 8. || on == 4 && side[k] > small * 8.) {
                    let (j, l) = ((k + 1) % 3, (k + 2) % 3);
                    let (half, turn) = (mix(c[k], c[j], 0.5), unit(add(r[k], r[j])));
                    todo.push(([c[k], half, c[l]], [r[k], turn, r[l]], deep + 1));
                    todo.push(([half, c[j], c[l]], [turn, r[j], r[l]], deep + 1));
                    continue;
                }
                let at = m.points.len() as u32;
                m.points.extend(c);
                m.faces.push([at, at + 1, at + 2]);
                round.push(r);
                normals.push(out);
                marks.push((on < 2) as u8);
                pieces.push(f as u32);
            }
        }
        b.faces = from..marks.len();
    }
    m.bodies = bodies;
    let beside = vec![[crate::NONE; 3]; m.faces.len()];
    (Arc::new(Shape { model: m, normals, round, beside, edges: s.edges.clone(), low: s.low, high: s.high, loose: s.loose, gaps: s.gaps.clone() }), Arc::new(marks), Arc::new(pieces))
}

/// A length as a person writes it: no more digits than there are.
pub fn mm(x: f64) -> String {
    let s = format!("{x:.2}");
    format!("{} mm", s.trim_end_matches('0').trim_end_matches('.'))
}

pub fn cm3(v: f64) -> String {
    if v < 100. { format!("{v:.2} mm³") } else { format!("{:.3} cm³", v / 1000.) }
}

/// The numbers that are not the same.
pub fn lines(old: &Shape, new: &Shape, fine: f32) -> Vec<Line> {
    let mut out = Vec::new();
    let mut line = |what: String, before: String, after: String| {
        if before != after {
            out.push(Line { what, before, after });
        }
    };
    for (k, axis) in ["Along x", "Along y", "Along z"].into_iter().enumerate() {
        if (old.sides()[k] - new.sides()[k]).abs() > fine {
            line(axis.into(), mm(old.sides()[k] as f64), mm(new.sides()[k] as f64));
        }
    }
    let (a, b) = (Whole::of(old), Whole::of(new));
    match (a.volume, b.volume) {
        (Some(x), Some(y)) if (x - y).abs() > x.max(y) * 1e-4 => line("Volume".into(), cm3(x), format!("{} ({:+.1} %)", cm3(y), (y / x - 1.) * 100.)),
        (Some(_), None) => line("Surface".into(), "closed".into(), "open".into()),
        (None, Some(_)) => line("Surface".into(), "open".into(), "closed".into()),
        _ => {}
    }
    if let (Some(x), Some(y)) = (a.centre, b.centre) {
        let far = [0, 1, 2].map(|k| y[k] - x[k]);
        if (far[0].powi(2) + far[1].powi(2) + far[2].powi(2)).sqrt() > (fine as f64).max(0.05) {
            let say = |p: [f64; 3]| p.map(|x| format!("{:.1}", (x * 10.).round() / 10. + 0.)).join(", ");
            line("Center of mass".into(), say(x), say(y));
        }
    }
    // Holes are told by width, since a person drills by width.
    let count = |s: &Shape| {
        let mut m = std::collections::BTreeMap::new();
        for (w, _, n) in holes(s) {
            *m.entry((w * 100.).round() as i64).or_insert(0usize) += n;
        }
        m
    };
    let (x, y) = (count(old), count(new));
    let say = |n: usize| match n { 0 => "none".into(), n => n.to_string() };
    for w in x.keys().chain(y.keys().filter(|w| !x.contains_key(w))) {
        line(format!("Holes, diameter {}", mm(*w as f64 / 100.)), say(x.get(w).copied().unwrap_or(0)), say(y.get(w).copied().unwrap_or(0)));
    }
    if old.model.bodies.len() != new.model.bodies.len() {
        line("Bodies".into(), old.model.bodies.len().to_string(), new.model.bodies.len().to_string());
    }
    out
}

/// How close two surfaces have to be to count as the same: a fifth of a thousandth of the part, and no less than 5 µm.
pub fn fine(a: &Shape, b: &Shape) -> f32 {
    (a.across().max(b.across()) * 2e-4).max(0.005)
}

pub fn compare(old: &Shape, new: &Shape) -> Difference {
    let fine = fine(old, new);
    let small = old.across().max(new.across()) / 220.;
    let (before, after) = (Grid::new(old, fine), Grid::new(new, fine));
    let ((new_, added, new_from), (old_, gone, old_from)) = std::thread::scope(|s| {
        let a = s.spawn(|| mark(new, &before, fine, small));
        let b = mark(old, &after, fine, small);
        (a.join().unwrap_or_default(), b)
    });
    Difference { lines: lines(old, new, fine), new: new_, added, new_from, old: old_, gone, old_from, fine }
}
