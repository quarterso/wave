//! What a part measures: its volume, weight, balance point, flat faces and round ones, and how far two are apart.

use crate::fast::{Map, Set};

use crate::vec::{D, V, add, axes, cross, d, dcross, ddot, dot, dsub, f, len, mix, mul, sub, unit};
use crate::{NONE, Shape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Whole {
    /// mm³. Only for a mesh that is closed.
    pub volume: Option<f64>,
    /// mm².
    pub area: f64,
    /// The middle of its material, when it is the same all through.
    pub centre: Option<D>,
    /// Around the centre, along x, y and z, in mm⁵: times the density (g/mm³) this is g·mm².
    pub inertia: Option<D>,
    /// Bodies that do not close around a volume, and are not in these numbers but for the area.
    pub open: usize,
}

impl Whole {
    /// All bodies together. One that does not close around a volume, such as a lone surface in a drawing, has no
    /// volume and counts only for the area.
    pub fn of(s: &Shape) -> Whole {
        let bodies: Vec<_> = if s.model.bodies.is_empty() { vec![0..s.model.faces.len()] } else { s.model.bodies.iter().map(|b| b.faces.clone()).collect() };
        Whole::of_faces(s, &bodies)
    }

    pub fn of_body(s: &Shape, body: usize) -> Whole {
        s.model.bodies.get(body).map_or(Whole { volume: None, area: 0., centre: None, inertia: None, open: 0 }, |b| Whole::of_faces(s, std::slice::from_ref(&b.faces)))
    }

    /// How hard it is to turn around its centre, along x, y and z, in g·mm², with one density (kg/m³) all through.
    pub fn turns(&self, density: f64) -> Option<D> {
        // 1 kg/m³ is a millionth of a gram in a cubic millimetre.
        self.inertia.map(|i| i.map(|x| x * density * 1e-6))
    }

    fn of_faces(s: &Shape, bodies: &[std::ops::Range<usize>]) -> Whole {
        let mid = d(mix(s.low, s.high, 0.5));
        let (mut v, mut area, mut c, mut sq, mut closed) = (0., 0., [0.; 3], [0.; 3], 0usize);
        for b in bodies {
            let (mut bv, mut ba, mut bc, mut bq, mut gap) = (0., 0., [0.; 3], [0.; 3], [0.; 3]);
            for i in b.clone() {
                let [a, b, e] = s.model.corners(i).map(|p| dsub(d(p), mid));
                let n = dcross(dsub(b, a), dsub(e, a));
                ba += ddot(n, n).sqrt() / 2.;
                let t = ddot(a, dcross(b, e)) / 6.;
                bv += t;
                for k in 0..3 {
                    gap[k] += n[k] / 2.;
                    bc[k] += t * (a[k] + b[k] + e[k]) / 4.;
                    bq[k] += t * (a[k] * a[k] + b[k] * b[k] + e[k] * e[k] + a[k] * b[k] + b[k] * e[k] + e[k] * a[k]) / 10.;
                }
            }
            area += ba;
            // The faces of a closed body, each as an arrow as long as it is large, add up to nothing. What is left is the
            // size of the gap, seen from its front. Hairline cracks between faces do not matter for a volume.
            // Two gaps that look opposite ways cancel in that sum, so each rim is taken by itself as well.
            if bv.abs() > 1e-12 && (s.loose == 0 || ddot(gap, gap).sqrt() < ba * 1e-3 && rims(s, b.clone(), mid) < ba * 1e-3) {
                let turn = bv.signum();
                (v, closed) = (v + bv * turn, closed + 1);
                for k in 0..3 {
                    c[k] += bc[k] * turn;
                    sq[k] += bq[k] * turn;
                }
            }
        }
        if closed == 0 || v < 1e-12 {
            return Whole { volume: None, area, centre: None, inertia: None, open: bodies.len() };
        }
        let c = c.map(|x| x / v);
        let sq = [0, 1, 2].map(|k| sq[k] / v - c[k] * c[k]);
        Whole {
            volume: Some(v),
            area,
            centre: Some([0, 1, 2].map(|k| c[k] + mid[k])),
            inertia: Some([sq[1] + sq[2], sq[0] + sq[2], sq[0] + sq[1]].map(|x| x * v)),
            open: bodies.len() - closed,
        }
    }
}

/// The gaps of a body, each as large as it is seen from its front, added up. A rim is the edges without a face
/// beside them that hang together, and the area it goes around is half of the sum of corner × next corner.
fn rims(s: &Shape, faces: std::ops::Range<usize>, mid: D) -> f64 {
    fn root(of: &mut Map<u32, u32>, from: u32) -> u32 {
        let mut r = from;
        while let Some(&q) = of.get(&r) {
            r = q;
        }
        let mut p = from;
        while p != r {
            p = of.insert(p, r).unwrap_or(r);
        }
        r
    }
    let (mut of, mut open): (Map<u32, u32>, Vec<(u32, u32)>) = (Map::default(), vec![]);
    for i in faces {
        for k in 0..3 {
            if s.beside[i][k] == NONE {
                let (p, q) = (s.model.faces[i][k], s.model.faces[i][(k + 1) % 3]);
                let (a, b) = (root(&mut of, p), root(&mut of, q));
                if a != b {
                    of.insert(a, b);
                }
                open.push((p, q));
            }
        }
    }
    let mut sums: Map<u32, D> = Map::default();
    for (p, q) in open {
        let n = dcross(dsub(d(s.model.points[p as usize]), mid), dsub(d(s.model.points[q as usize]), mid));
        let sum = sums.entry(root(&mut of, p)).or_insert([0.; 3]);
        (0..3).for_each(|k| sum[k] += n[k] / 2.);
    }
    sums.values().map(|n| ddot(*n, *n).sqrt()).sum()
}

/// What a surface is, as far as its triangles show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// A flat face: a point of it, and which way it looks.
    Flat { at: D, out: D },
    /// Part of a cylinder around a line. `hole` when the material is outside of it. `all` when it goes the whole way
    /// around, and not only part of it, as a rounded corner does.
    Round { at: D, along: D, across: f64, long: f64, hole: bool, all: bool },
    /// Neither: a nose cone, a blend, a free shape.
    Free,
}

#[derive(Clone, Debug)]
pub struct Surface {
    pub form: Form,
    pub faces: Vec<u32>,
    /// mm².
    pub area: f64,
}

/// Faces that lie in one plane are this close in direction: the cosine of 0.3 degrees.
const FLAT: f32 = 0.999_986;
/// The sides of a cylinder that is drawn with few of them meet at up to 40 degrees.
const BEND: f32 = 0.765;

/// The faces beside `from` that lie in its plane.
fn plane(s: &Shape, from: u32) -> Vec<u32> {
    let n = s.normals[from as usize];
    let (mut seen, mut out) = (Set::from_iter([from]), vec![from]);
    let mut at = 0;
    while at < out.len() {
        for &g in &s.beside[out[at] as usize] {
            if g != NONE && dot(n, s.normals[g as usize]) > FLAT && seen.insert(g) {
                out.push(g);
            }
        }
        at += 1;
    }
    out
}

struct Cylinder {
    at: D,
    along: D,
    radius: f64,
}

/// The cylinder that goes through the corners of these faces, when there is one.
fn cylinder(s: &Shape, faces: &[u32], slack: f64) -> Option<Cylinder> {
    let mut m = [[0.; 3]; 3];
    for &i in faces {
        let n = d(s.normals[i as usize]);
        for a in 0..3 {
            for b in 0..3 {
                m[a][b] += n[a] * n[b];
            }
        }
    }
    let [(least, along), (second, _), _] = axes(m);
    if least > 1e-5 * faces.len() as f64 || second < 1e-4 * faces.len() as f64 {
        return None;
    }
    let (u, v) = crate::vec::across(f(along));
    let (u, v) = (d(u), d(v));
    let mut points: Vec<u32> = faces.iter().flat_map(|&i| s.model.faces[i as usize]).collect();
    points.sort_unstable();
    points.dedup();
    let o = d(s.model.points[points[0] as usize]);
    let flat: Vec<(f64, f64)> = points.iter().map(|&p| { let q = dsub(d(s.model.points[p as usize]), o); (ddot(q, u), ddot(q, v)) }).collect();
    let (a, b, radius) = circle(&flat)?;
    let worst = flat.iter().map(|&(x, y)| ((x - a).hypot(y - b) - radius).abs()).fold(0., f64::max);
    (worst <= slack.max(radius * 2e-3)).then(|| Cylinder { at: [0, 1, 2].map(|i| o[i] + u[i] * a + v[i] * b), along, radius })
}

fn slack(s: &Shape) -> f64 {
    (s.across() as f64 * 1e-5).max(1e-3)
}

/// The largest part of a turn around a line, in degrees, towards which none of these faces looks. A cylinder that is drawn
/// with few sides has up to 40 degrees, and a strip of a cone or a thread nearly all of the turn.
fn gap(s: &Shape, faces: &[u32], along: D) -> f64 {
    let (u, v) = crate::vec::across(f(along));
    let mut at: Vec<f64> = faces.iter().map(|&i| { let n = s.normals[i as usize]; (dot(n, v) as f64).atan2(dot(n, u) as f64).to_degrees() }).collect();
    at.sort_by(f64::total_cmp);
    let round = at.first().zip(at.last()).map_or(360., |(a, z)| a + 360. - z);
    at.windows(2).map(|w| w[1] - w[0]).fold(round, f64::max)
}

fn covered(s: &Shape, faces: &[u32]) -> f64 {
    faces.iter().map(|&i| { let [a, b, c] = s.model.corners(i as usize); len(cross(sub(b, a), sub(c, a))) as f64 / 2. }).sum()
}

/// The whole surface that a face is part of.
pub fn surface(s: &Shape, face: usize) -> Surface {
    let face = face as u32;
    let flat = plane(s, face);
    let bend = |a: u32, b: u32| { let k = dot(s.normals[a as usize], s.normals[b as usize]); k > BEND && k <= FLAT };
    let room = slack(s);
    // First only with strips that lie along one line, so that a rounded edge does not count. Where that makes no whole
    // cylinder, also with slanted ones: a hole that ends on a slope is filled with such triangles.
    let whole = |x: &Surface| matches!(x.form, Form::Round { all: true, .. });
    let strict = around(s, face, &flat, room, 0.012);
    let best = match strict {
        Some(x) if !whole(&x) => [around(s, face, &flat, room, 2.), Some(x)].into_iter().flatten().max_by(|a, b| whole(a).cmp(&whole(b)).then(a.area.total_cmp(&b.area))),
        x => x,
    };
    if let Some(b) = best {
        return b;
    }
    let curved = flat.iter().any(|&a| s.beside[a as usize].iter().any(|&g| g != NONE && bend(a, g)));
    let area = covered(s, &flat);
    // A small facet among others that bend is a piece of a free shape, and not a face a person made.
    if curved && flat.len() <= 2 {
        let (mut seen, mut faces, mut at) = (Set::from_iter([face]), vec![face], 0);
        while at < faces.len() {
            for g in s.beside[faces[at] as usize] {
                if g != NONE && dot(s.normals[faces[at] as usize], s.normals[g as usize]) > BEND && seen.insert(g) {
                    faces.push(g);
                }
            }
            at += 1;
        }
        return Surface { form: Form::Free, area: covered(s, &faces), faces };
    }
    let at = s.model.corners(face as usize)[0];
    Surface { form: Form::Flat { at: d(at), out: d(s.normals[face as usize]) }, faces: flat, area }
}

/// The cylinder that a flat strip is part of. Grows over the bends at its sides while one cylinder goes through all of it.
/// `slant` is how far a strip may turn away from its line.
fn around(s: &Shape, face: u32, flat: &[u32], room: f64, slant: f32) -> Option<Surface> {
    let bend = |a: u32, b: u32| { let k = dot(s.normals[a as usize], s.normals[b as usize]); k > BEND && k <= FLAT };
    let mut tried = Set::default();
    // Beside a cylinder with a rounded edge there are two ways to go on. The larger surface is the one that is meant.
    let mut best: Option<Surface> = None;
    for start in flat.iter().flat_map(|&a| s.beside[a as usize].iter().filter(move |&&g| g != NONE && bend(a, g))) {
        if !tried.insert(*start) {
            continue;
        }
        let mut faces = flat.to_vec();
        let next = plane(s, *start);
        tried.extend(&next);
        faces.extend(&next);
        let Some(_) = cylinder(s, &faces, room) else { continue };
        // Two strips of a cylinder meet along its line. One that turns away from that is a strip of something else.
        let line = unit(cross(s.normals[face as usize], s.normals[*start as usize]));
        let straight = |g: u32| dot(line, s.normals[g as usize]).abs() < slant;
        let (mut seen, mut strips, mut at): (Set<u32>, usize, usize) = (faces.iter().copied().collect(), 2, 0);
        while at < faces.len() {
            for g in s.beside[faces[at] as usize] {
                if g == NONE || seen.contains(&g) || !bend(faces[at], g) || !straight(g) {
                    continue;
                }
                let more = plane(s, g);
                // Fit to what is near, so a long curve is not tried again and again as a whole.
                let last = faces.len().saturating_sub(24);
                let with: Vec<u32> = faces[..faces.len().min(8)].iter().chain(&faces[last..]).chain(&more).copied().collect();
                if cylinder(s, &with, room).is_some() {
                    seen.extend(&more);
                    faces.extend(more);
                    strips += 1;
                }
            }
            at += 1;
        }
        // Any three lines lie on some circle, so two strips say nothing.
        if strips < 3 {
            continue;
        }
        let Some(c) = cylinder(s, &faces, room) else { continue };
        let first = s.model.corners(faces[0] as usize);
        let middle = d(mul(add(add(first[0], first[1]), first[2]), 1. / 3.));
        let out = dsub(middle, c.at);
        let out = [0, 1, 2].map(|i| out[i] - c.along[i] * ddot(out, c.along));
        let hole = ddot(out, d(s.normals[faces[0] as usize])) < 0.;
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        let mut lines: Map<u32, i32> = Map::default();
        for &i in &faces {
            for (k, p) in s.model.faces[i as usize].iter().enumerate() {
                let t = ddot(dsub(d(s.model.points[*p as usize]), c.at), c.along);
                (lo, hi) = (lo.min(t), hi.max(t));
                // A cylinder that goes all the way around has no side that ends along its line.
                let g = s.beside[i as usize][k];
                if g == NONE || !seen.contains(&g) {
                    let q = s.model.faces[i as usize][(k + 1) % 3];
                    let e = unit(sub(s.model.points[q as usize], s.model.points[*p as usize]));
                    *lines.entry((dot(e, f(c.along)).abs() > 0.99) as u32).or_default() += 1;
                }
            }
        }
        let at = [0, 1, 2].map(|i| c.at[i] + c.along[i] * (lo + hi) / 2.);
        let found = Surface { form: Form::Round { at, along: c.along, across: c.radius * 2., long: hi - lo, hole, all: !lines.contains_key(&1) && gap(s, &faces, c.along) < 45. }, area: covered(s, &faces), faces };
        let whole = matches!(found.form, Form::Round { all: true, .. });
        if best.as_ref().is_none_or(|b| found.area > b.area) {
            best = Some(found);
        }
        if whole {
            break;
        }
    }
    best
}

/// The round holes that go all the way around: how many of each width and depth, in hundredths of a millimetre.
pub fn holes(s: &Shape) -> Vec<(f64, f64, usize)> {
    holes_and_rounds(s)[0].clone()
}

/// The round outsides, such as the steps of a shaft, in the same way. A flat or a keyway may be cut into one, as long as more
/// than half of the turn is left.
pub fn rounds(s: &Shape) -> Vec<(f64, f64, usize)> {
    holes_and_rounds(s)[1].clone()
}

/// Both at once. Not by [`surface`]: that asks every facet of a free shape what it is part of, and a thread has thousands.
/// Here two strips that meet along an edge give a circle, and only strips with all their corners on it belong to it.
pub fn holes_and_rounds(s: &Shape) -> [Vec<(f64, f64, usize)>; 2] {
    counted(&each_round(s))
}

/// Each hole (`true`) and each round outside by itself, with its place. [`counted`] makes the two lists of them, so a caller
/// that needs both searches the part once.
pub fn each_round(s: &Shape) -> Vec<(bool, Hole)> {
    cylinders(s)
}

/// The holes and the round outsides, counted by width and length.
pub fn counted(all: &[(bool, Hole)]) -> [Vec<(f64, f64, usize)>; 2] {
    let mut found: [Map<(i64, i64), usize>; 2] = Default::default();
    all.iter().for_each(|(hole, h)| *found[!hole as usize].entry(((h.across * 100.).round() as i64, (h.long * 100.).round() as i64)).or_default() += 1);
    found.map(|f| {
        let mut out: Vec<_> = f.into_iter().map(|((a, l), n)| (a as f64 / 100., l as f64 / 100., n)).collect();
        out.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
        out
    })
}

/// One round hole: how wide and deep, the middle of it, and which way it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hole {
    pub across: f64,
    pub long: f64,
    pub at: [f64; 3],
    pub along: [f64; 3],
}

/// The holes that [`holes`] counts, each by itself.
pub fn each_hole(s: &Shape) -> Vec<Hole> {
    cylinders(s).into_iter().filter(|c| c.0).map(|c| c.1).collect()
}

/// The one search for both, with `true` for a hole.
fn cylinders(s: &Shape) -> Vec<(bool, Hole)> {
    let n = s.model.faces.len();
    // Triangles in one plane are one strip.
    let mut of = vec![NONE; n];
    let mut strips: Vec<Vec<u32>> = vec![];
    for i in 0..n {
        if of[i] == NONE {
            let all: Vec<u32> = plane(s, i as u32).into_iter().filter(|&f| of[f as usize] == NONE).collect();
            all.iter().for_each(|&f| of[f as usize] = strips.len() as u32);
            strips.push(all);
        }
    }
    let bent = |a: u32, b: u32| { let k = dot(s.normals[a as usize], s.normals[b as usize]); k > BEND && k <= FLAT };
    let point = |i: u32| s.model.points[i as usize];
    // The edges at which each strip meets another one at a small angle: its two ends, and the strip beyond.
    let mut edges: Vec<Vec<(u32, u32, u32)>> = vec![vec![]; strips.len()];
    for (i, f) in s.model.faces.iter().enumerate() {
        for k in 0..3 {
            let g = s.beside[i][k];
            if g != NONE && of[g as usize] != of[i] && bent(i as u32, g) {
                edges[of[i] as usize].push((f[k], f[(k + 1) % 3], of[g as usize]));
            }
        }
    }
    let long = |e: &(u32, u32, u32)| len(sub(point(e.1), point(e.0)));
    let mut starts: Vec<(u32, (u32, u32, u32))> = edges.iter().enumerate().flat_map(|(a, e)| e.iter().filter(move |x| x.2 > a as u32).map(move |x| (a as u32, *x))).collect();
    starts.sort_by(|a, b| long(&b.1).total_cmp(&long(&a.1)));
    let mut used = vec![false; strips.len()];
    let mut found = vec![];
    for (a, e) in starts {
        let b = e.2;
        if used[a as usize] || used[b as usize] {
            continue;
        }
        let along = unit(sub(point(e.1), point(e.0)));
        let (u, v) = crate::vec::across(along);
        let flat = |i: u32| { let q = sub(point(i), point(e.0)); (dot(q, u) as f64, dot(q, v) as f64) };
        // All corners of a strip lie on its cylinder, so the farthest one of each is the second and the third point.
        let far = |x: u32| strips[x as usize].iter().flat_map(|&f| s.model.faces[f as usize]).map(flat).max_by(|p, q| p.0.hypot(p.1).total_cmp(&q.0.hypot(q.1)));
        let (Some(p), Some(q)) = (far(a), far(b)) else { continue };
        let Some(mut c) = circle(&[p, (0., 0.), q]).filter(|c| c.2 * 2. <= s.across() as f64) else { continue };
        // As near as a file that was read finely puts its corners. The first strip of a rounded edge is further off than that.
        let on = |x: u32, c: (f64, f64, f64)| strips[x as usize].iter().flat_map(|&f| s.model.faces[f as usize]).all(|i| { let p = flat(i); ((p.0 - c.0).hypot(p.1 - c.1) - c.2).abs() < c.2 * 6e-5 + s.across() as f64 * 6e-6 });
        let mut mine: Vec<u32> = vec![];
        let mut seen: Set<u32> = Set::default();
        // Two strips tell the circle only roughly, so it is laid again through all that was found.
        loop {
            let before = mine.len();
            let mut ask: Vec<u32> = if before == 0 { vec![a, b] } else { mine.iter().flat_map(|&x| edges[x as usize].iter().map(|o| o.2)).collect() };
            while let Some(x) = ask.pop() {
                if !used[x as usize] && !seen.contains(&x) && on(x, c) {
                    seen.insert(x);
                    mine.push(x);
                    ask.extend(edges[x as usize].iter().map(|o| o.2));
                }
            }
            if mine.len() < 3 || mine.len() == before {
                break;
            }
            let points: Vec<(f64, f64)> = mine.iter().flat_map(|&x| &strips[x as usize]).flat_map(|&f| s.model.faces[f as usize]).map(flat).collect();
            let Some(better) = circle(&points) else { break };
            c = better;
        }
        if mine.len() < 3 {
            continue;
        }
        let faces: Vec<u32> = mine.iter().flat_map(|&x| strips[x as usize].iter().copied()).collect();
        let wide = gap(s, &faces, d(along));
        let first = flat(s.model.faces[faces[0] as usize][0]);
        let way = s.normals[faces[0] as usize];
        let hole = (first.0 - c.0) * dot(way, u) as f64 + (first.1 - c.1) * dot(way, v) as f64 <= 0.;
        if wide >= if hole { 45. } else { 179. } {
            continue;
        }
        mine.iter().for_each(|&x| used[x as usize] = true);
        let (lo, hi) = faces.iter().flat_map(|&f| s.model.faces[f as usize]).map(|i| dot(sub(point(i), point(e.0)), along) as f64).fold((f64::MAX, f64::MIN), |m, t| (m.0.min(t), m.1.max(t)));
        let (o, u, v, along) = (d(point(e.0)), d(u), d(v), d(along));
        found.push((hole, Hole { across: c.2 * 2., long: hi - lo, at: [0, 1, 2].map(|i| o[i] + u[i] * c.0 + v[i] * c.1 + along[i] * (lo + hi) / 2.), along }));
    }
    found
}

/// The circle with the least squares through these points: its middle and radius.
fn circle(flat: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    // x² + y² = 2ax + 2by + c.
    let k = flat.len() as f64;
    let (mx, my) = flat.iter().fold((0., 0.), |m, p| (m.0 + p.0 / k, m.1 + p.1 / k));
    let (mut xx, mut xy, mut yy, mut xz, mut yz) = (0., 0., 0., 0., 0.);
    for &(x, y) in flat {
        let (x, y) = (x - mx, y - my);
        let z = x * x + y * y;
        (xx, xy, yy, xz, yz) = (xx + x * x, xy + x * y, yy + y * y, xz + x * z, yz + y * z);
    }
    let det = xx * yy - xy * xy;
    if det <= 1e-9 * (xx + yy).powi(2) {
        return None;
    }
    let (a, b) = ((xz * yy - yz * xy) / det / 2., (yz * xx - xz * xy) / det / 2.);
    Some((a + mx, b + my, (a * a + b * b + (xx + yy) / k).sqrt()))
}

/// How two surfaces lie to each other.
#[derive(Clone, Debug, PartialEq)]
pub struct Between {
    /// Straight from one to the other, in mm, with what it is measured between. `None` when they are not parallel.
    pub apart: Option<(f64, &'static str)>,
    /// Degrees, when they are not parallel.
    pub angle: Option<f64>,
    /// Between the two spots that were pressed.
    pub spots: f64,
}

pub fn between(a: &Surface, p: V, b: &Surface, q: V) -> Between {
    let spots = len(sub(q, p)) as f64;
    let angle = |u: D, v: D| ddot(u, v).abs().min(1.).acos().to_degrees();
    const SAME: f64 = 0.3;
    let (apart, turn) = match (a.form, b.form) {
        (Form::Flat { at: s, out: n }, Form::Flat { at: t, out: m }) => {
            let w = angle(n, m);
            if w < SAME { (Some((ddot(dsub(t, s), n).abs(), "the two faces")), None) } else { (None, Some(w)) }
        }
        (Form::Round { at: s, along: n, .. }, Form::Round { at: t, along: m, .. }) => {
            let w = angle(n, m);
            let o = dcross(dsub(t, s), n);
            if w < SAME { (Some((ddot(o, o).sqrt(), "the two middles")), None) } else { (None, Some(w)) }
        }
        (Form::Flat { at: s, out: n }, Form::Round { at: t, along: m, .. }) | (Form::Round { at: t, along: m, .. }, Form::Flat { at: s, out: n }) => {
            let w = 90. - angle(n, m);
            if w < SAME { (Some((ddot(dsub(t, s), n).abs(), "the face and the middle")), None) } else { (None, Some(w)) }
        }
        _ => (None, None),
    };
    Between { apart, angle: turn, spots }
}
