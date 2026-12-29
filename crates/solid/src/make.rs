//! Simple solids from a few numbers: turned ones (a nose cone, a tube) and flat ones cut from a sheet (a fin, an arm).

use crate::vec::{V, add, cross, mul, unit};
use crate::{Model, Shape};

/// Turns a closed outline around the x axis. `outline` is (along, from the axis), and goes around the material with it
/// at the left. Points on the axis close the end.
pub fn turn(outline: &[(f32, f32)], steps: usize) -> (Vec<V>, Vec<[u32; 3]>) {
    let (n, mut points, mut faces) = (outline.len(), Vec::new(), Vec::new());
    for k in 0..steps {
        let (s, c) = (k as f32 / steps as f32 * std::f32::consts::TAU).sin_cos();
        points.extend(outline.iter().map(|&(x, r)| [x, r * c, r * s]));
    }
    for k in 0..steps {
        let (a, b) = (k * n, (k + 1) % steps * n);
        for i in 0..n {
            let j = (i + 1) % n;
            let (p, q) = (outline[i].1 > 0., outline[j].1 > 0.);
            if p {
                faces.push([a + i, b + i, a + j].map(|x| x as u32));
            }
            if q {
                faces.push([a + j, b + i, b + j].map(|x| x as u32));
            }
        }
    }
    (points, faces)
}

/// A tube around the x axis. With `inner` at 0 it is a rod.
pub fn tube(from: f32, to: f32, outer: f32, inner: f32, steps: usize) -> (Vec<V>, Vec<[u32; 3]>) {
    turn(&[(from, inner), (from, outer), (to, outer), (to, inner)], steps)
}

fn area(p: &[(f32, f32)]) -> f32 {
    (0..p.len()).map(|i| { let (a, b) = (p[i], p[(i + 1) % p.len()]); a.0 * b.1 - b.0 * a.1 }).sum::<f32>() / 2.
}

/// A flat sheet with holes, cut into triangles. The outline may turn either way.
fn cut(outline: &[(f32, f32)], holes: &[Vec<(f32, f32)>]) -> (Vec<(f32, f32)>, Vec<[usize; 3]>) {
    let mut points = outline.to_vec();
    if area(&points) < 0. {
        points.reverse();
    }
    let mut ring: Vec<usize> = (0..points.len()).collect();
    let mut inner: Vec<Vec<(f32, f32)>> = holes.iter().map(|h| { let mut h = h.clone(); if area(&h) > 0. { h.reverse(); } h }).collect();
    let right = |h: &Vec<(f32, f32)>| h.iter().fold(f32::MIN, |m, p| m.max(p.0));
    inner.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for h in inner {
        // Join the hole to the outline with a cut between two corners that see each other.
        let (at, first) = (points.len(), h.iter().enumerate().max_by(|a, b| a.1.0.total_cmp(&b.1.0)).map_or(0, |x| x.0));
        points.extend(&h);
        let p = h[first];
        let crosses = |a: (f32, f32), b: (f32, f32)| {
            let side = |p: (f32, f32), q: (f32, f32), r: (f32, f32)| (q.0 - p.0) * (r.1 - p.1) - (q.1 - p.1) * (r.0 - p.0);
            let meets = |c: (f32, f32), d: (f32, f32)| ![a, b].contains(&c) && ![a, b].contains(&d) && side(a, b, c) * side(a, b, d) <= 0. && side(c, d, a) * side(c, d, b) <= 0.;
            // The hole itself can be in the way too.
            (0..ring.len()).any(|i| meets(points[ring[i]], points[ring[(i + 1) % ring.len()]])) || (0..h.len()).any(|i| meets(h[i], h[(i + 1) % h.len()]))
        };
        let far = |q: (f32, f32)| (q.0 - p.0).powi(2) + (q.1 - p.1).powi(2);
        let mut near: Vec<usize> = (0..ring.len()).collect();
        near.sort_by(|&a, &b| far(points[ring[a]]).total_cmp(&far(points[ring[b]])));
        let to = near.iter().copied().find(|&i| !crosses(p, points[ring[i]])).unwrap_or(near[0]);
        let joined: Vec<usize> = (0..=h.len()).map(|k| at + (first + k) % h.len()).chain([ring[to]]).collect();
        ring.splice(to + 1..to + 1, joined);
    }
    let mut out = Vec::new();
    let turn = |a: usize, b: usize, c: usize| { let (a, b, c) = (points[a], points[b], points[c]); (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0) };
    while ring.len() > 3 {
        let n = ring.len();
        // Of the corners that can be cut off, the one with the best shape, so a plate is not all needles.
        let ear = (0..n).filter_map(|i| {
            let (a, b, c) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let t = turn(a, b, c);
            if t <= 0. || ring.iter().any(|&p| points[p] != points[a] && points[p] != points[b] && points[p] != points[c] && turn(a, b, p) >= 0. && turn(b, c, p) >= 0. && turn(c, a, p) >= 0.) {
                return None;
            }
            let side = |p: usize, q: usize| (points[p].0 - points[q].0).powi(2) + (points[p].1 - points[q].1).powi(2);
            Some((i, t / (side(a, b) + side(b, c) + side(c, a))))
        }).max_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0);
        // Only corners on one line are left: they have no area.
        let i = ear.or_else(|| (0..n).find(|&i| turn(ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]).abs() < 1e-9)).unwrap_or(0);
        if ear.is_some() {
            out.push([ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]]);
        }
        ring.remove(i);
    }
    if ring.len() == 3 && turn(ring[0], ring[1], ring[2]) > 0. {
        out.push([ring[0], ring[1], ring[2]]);
    }
    (points, out)
}

/// A sheet cut from `outline`, standing at `at` with its drawing along `right` and `up`, and `thick` around the middle.
pub fn sheet(outline: &[(f32, f32)], holes: &[Vec<(f32, f32)>], at: V, right: V, up: V, thick: f32) -> (Vec<V>, Vec<[u32; 3]>) {
    let out = unit(cross(right, up));
    let (flat, tops) = cut(outline, holes);
    let n = flat.len();
    let place = |p: (f32, f32), k: f32| add(at, add(mul(right, p.0), add(mul(up, p.1), mul(out, k * thick / 2.))));
    let mut points: Vec<V> = flat.iter().map(|&p| place(p, 1.)).collect();
    points.extend(flat.iter().map(|&p| place(p, -1.)));
    let mut faces: Vec<[u32; 3]> = Vec::new();
    for t in &tops {
        faces.push(t.map(|x| x as u32));
        faces.push([t[2] + n, t[1] + n, t[0] + n].map(|x| x as u32));
    }
    let mut from = 0;
    for size in std::iter::once(outline.len()).chain({
        let mut h: Vec<_> = holes.iter().collect();
        let right = |h: &Vec<(f32, f32)>| h.iter().fold(f32::MIN, |m, p| m.max(p.0));
        h.sort_by(|a, b| right(b).total_cmp(&right(a)));
        h.into_iter().map(Vec::len).collect::<Vec<_>>()
    }) {
        for i in 0..size {
            let (a, b) = (from + i, from + (i + 1) % size);
            faces.push([a, a + n, b].map(|x| x as u32));
            faces.push([b, a + n, b + n].map(|x| x as u32));
        }
        from += size;
    }
    (points, faces)
}

/// The corners of a circle, for a hole or a round end.
pub fn circle(x: f32, y: f32, across: f32, steps: usize) -> Vec<(f32, f32)> {
    (0..steps).map(|i| { let (s, c) = (i as f32 / steps as f32 * std::f32::consts::TAU).sin_cos(); (x + across / 2. * c, y + across / 2. * s) }).collect()
}

/// A binary STL file, in millimetres.
pub fn stl(s: &Shape, name: &str) -> Vec<u8> {
    let mut out = vec![0u8; 80];
    let name: Vec<u8> = name.bytes().filter(u8::is_ascii).take(79).collect();
    out[..name.len()].copy_from_slice(&name);
    out.extend((s.model.faces.len() as u32).to_le_bytes());
    for i in 0..s.model.faces.len() {
        for v in std::iter::once(s.normals[i]).chain(s.model.corners(i)) {
            out.extend(v.iter().flat_map(|x| x.to_le_bytes()));
        }
        out.extend([0, 0]);
    }
    out
}

pub fn one(name: &str, (points, faces): (Vec<V>, Vec<[u32; 3]>)) -> Shape {
    let mut m = Model::default();
    m.push(name, None, &points, &faces);
    Shape::new(m)
}
