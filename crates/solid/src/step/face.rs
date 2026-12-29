//! One face: its edges laid out flat, the inside cut into triangles, and those put back on the surface.

use spade::{ConstrainedDelaunayTriangulation, Point2, Triangulation};

use super::Reader;
use super::curve::away;
use super::file::{File, P};
use super::surface::Surface;
use crate::vec::D;

/// The edges of a face.
pub fn edges(file: &File, face: u32) -> Vec<u32> {
    let (mut out, mut walked, mut used) = (vec![], std::collections::HashSet::new(), std::collections::HashSet::new());
    for b in file.one(face).and_then(|(_, p)| p.get(1)?.list()).unwrap_or_default().iter().filter_map(P::id) {
        // A loop bounds a face once. One face that listed a bound 100,000 times walked 10^9 points.
        let Some(l) = file.one(b).and_then(|(_, p)| p.get(1)?.id()).filter(|l| walked.insert(*l)) else { continue };
        let Some(list) = file.part(l, "EDGE_LOOP").and_then(|p| p.get(1)?.list()) else { continue };
        out.extend(list.iter().filter_map(|o| {
            let o = file.part(o.id()?, "ORIENTED_EDGE")?;
            Some(o.get(3)?.id()?).filter(|&e| used.insert((e, o.get(4).is_none_or(P::yes))))
        }));
    }
    out
}

/// A corner of the flat drawing, and the point in space that it stands for. They are kept together, so that a point
/// that two faces share stays one point.
type Spot = ([f64; 2], D);

struct Loop {
    at: Vec<Spot>,
    /// How often it goes around the surface, in u and in v.
    round: [i32; 2],
}

/// How far a point is from a line.
fn off(p: D, a: D, b: D) -> f64 {
    let (e, v) = (crate::vec::dsub(b, a), crate::vec::dsub(p, a));
    let n = crate::vec::dcross(e, v);
    (crate::vec::ddot(n, n) / crate::vec::ddot(e, e).max(1e-300)).sqrt()
}

fn area(l: &[Spot]) -> f64 {
    (0..l.len()).map(|i| { let (a, b) = (l[i].0, l[(i + 1) % l.len()].0); a[0] * b[1] - b[0] * a[1] }).sum::<f64>() / 2.
}

fn inside(l: &[Spot], p: [f64; 2]) -> bool {
    let mut odd = false;
    for i in 0..l.len() {
        let (a, b) = (l[i].0, l[(i + 1) % l.len()].0);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            odd = !odd;
        }
    }
    odd
}

/// The points of each bound of the face, the way the file runs around it.
fn bounds(r: &Reader, p: &[P]) -> Option<(Vec<Vec<D>>, bool)> {
    let (mut out, mut all) = (vec![], true);
    let mut walked = std::collections::HashSet::new();
    // A face uses an edge at most once each way. A loop that listed one edge 1,000,000 times made 10^8 points.
    let mut used = std::collections::HashSet::new();
    for b in p.get(1)?.list()?.iter().filter_map(P::id) {
        let (_, b) = r.file.one(b)?;
        let id = b.get(1)?.id()?;
        if !walked.insert(id) {
            continue;
        }
        let (kind, l) = r.file.one(id)?;
        let mut points: Vec<D> = vec![];
        match kind {
            "EDGE_LOOP" => {
                for o in l.get(1)?.list()?.iter().filter_map(P::id) {
                    let o = r.file.part(o, "ORIENTED_EDGE")?;
                    let (id, forward) = (o.get(3)?.id()?, o.get(4).is_none_or(P::yes));
                    if !used.insert((id, forward)) {
                        continue;
                    }
                    let e = r.edge(id)?;
                    if forward {
                        points.extend(&e[..e.len() - 1]);
                    } else {
                        points.extend(e[1..].iter().rev());
                    }
                }
            }
            "POLY_LOOP" => points.extend(l.get(1)?.list()?.iter().filter_map(|x| r.file.point(x.id()?))),
            // A single corner: the tip of a cone, or a ball that has no edge at all.
            _ => {
                all = false;
                continue;
            }
        }
        points.dedup_by(|a, b| a == b);
        while points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if b.get(2).is_some_and(|x| !x.yes()) {
            points.reverse();
        }
        if points.len() >= 2 {
            out.push(points);
        }
    }
    Some((out, all))
}

pub fn mesh(r: &Reader, id: u32, turned: bool) -> Option<(Vec<D>, Vec<[u32; 3]>)> {
    let (_, p) = r.file.one(id)?;
    let surface = Surface::read(r.file, p.get(2)?.id()?, r.angle, 0)?;
    let sense = p.get(3).is_none_or(P::yes);
    let (loops, _) = bounds(r, p)?;
    let wrap = surface.wrap();
    let poles = surface.poles();
    let tips = poles.map(|v| v.map(|v| surface.at(0., v)));
    let laid: Vec<Loop> = loops.iter().map(|l| lay(&surface, l, wrap, poles, tips, sense, r.fine)).collect();
    let (mut round, mut flat): (Vec<Loop>, Vec<Loop>) = laid.into_iter().partition(|l| l.round != [0, 0]);
    let size = |l: &Loop| { let (a, b) = reach(&l.at); ((b[0] - a[0]) * (b[1] - a[1])).abs() };
    // A seam that only goes there and back has nothing inside: the face is the whole surface.
    flat.retain(|l| l.at.len() > 2 && area(&l.at).abs() > 1e-7 * size(l).max(1e-300) || matches!(surface, Surface::Plane(_)));
    let mut parts: Vec<Vec<Vec<Spot>>> = vec![];
    if round.is_empty() {
        let big = (0..flat.len()).max_by(|&a, &b| area(&flat[a].at).abs().total_cmp(&area(&flat[b].at).abs()));
        let outer = big.filter(|&i| {
            // Run the other way, it is a hole in a surface that closes on itself.
            (area(&flat[i].at) > 0.) == sense || surface.whole().is_none() || wrap == [None, None]
        });
        match outer {
            Some(i) => {
                let o = flat.swap_remove(i).at;
                parts.push(vec![o]);
            }
            None => parts.push(vec![everything(&surface, flat.first(), wrap, r.fine)?]),
        }
    } else {
        let k = if round[0].round[0] != 0 { 0 } else { 1 };
        round.retain(|l| l.round[k].abs() == 1);
        parts = belts(&surface, round, k, wrap, poles, sense, r.fine)?;
    }
    // Holes, moved by whole turns to where the face was laid out.
    for h in flat {
        let turns = |w: Option<f64>| if w.is_some() { vec![0., 1., -1., 2., -2.] } else { vec![0.] };
        'find: for a in turns(wrap[0]) {
            for b in turns(wrap[1]) {
                let by = [a * wrap[0].unwrap_or(0.), b * wrap[1].unwrap_or(0.)];
                let q = h.at[0].0;
                let mid = { let n = h.at[h.at.len() / 2].0; [(q[0] + n[0]) / 2. + by[0], (q[1] + n[1]) / 2. + by[1]] };
                if let Some(p) = parts.iter_mut().find(|p| inside(&p[0], [q[0] + by[0], q[1] + by[1]]) || inside(&p[0], mid)) {
                    p.push(h.at.iter().map(|s| ([s.0[0] + by[0], s.0[1] + by[1]], s.1)).collect());
                    break 'find;
                }
            }
        }
    }
    let (mut points, mut faces) = (vec![], vec![]);
    for p in &parts {
        let Some((q, t)) = fill(&surface, p, r.fine) else { continue };
        let at = points.len() as u32;
        points.extend(q);
        faces.extend(t.iter().map(|t| t.map(|i| i + at)));
    }
    if sense == turned {
        faces.iter_mut().for_each(|t| t.swap(1, 2));
    }
    // A sliver as thin as a line has nothing to show, and nothing is missing.
    let thin = || loops.iter().all(|l| l.len() < 3 || { let (a, b) = (l[0], l[l.len() / 2]); l.iter().all(|p| off(*p, a, b) < r.fine) });
    (!faces.is_empty() || !loops.is_empty() && thin()).then_some((points, faces))
}

fn reach(l: &[Spot]) -> ([f64; 2], [f64; 2]) {
    l.iter().fold(([f64::MAX; 2], [f64::MIN; 2]), |(a, b), p| ([0, 1].map(|k| a[k].min(p.0[k])), [0, 1].map(|k| b[k].max(p.0[k]))))
}

/// Lays a loop out flat, going on over the seam of a surface that closes on itself.
fn lay(s: &Surface, l: &[D], wrap: [Option<f64>; 2], poles: [Option<f64>; 2], tips: [Option<D>; 2], sense: bool, fine: f64) -> Loop {
    let pole = |p: D| (0..2).find(|&k| tips[k].is_some_and(|t| away(t, p) < fine * 0.5)).and_then(|k| poles[k]);
    // Begin where u is known.
    let from = l.iter().position(|p| pole(*p).is_none()).unwrap_or(0);
    let mut last: Option<(f64, f64)> = None;
    let mut out: Vec<Spot> = vec![];
    let mut cuts: Vec<usize> = vec![];
    for i in 0..l.len() {
        let p = l[(from + i) % l.len()];
        if let (Some(v), Some((u, _))) = (pole(p), last) {
            // At a tip every u is the same point: it comes in with one u and leaves with another.
            let next = l[(from + i + 1) % l.len()];
            let (w, _) = s.of(next, Some((u, v)));
            out.push(([u, v], p));
            cuts.push(out.len());
            out.push(([w, v], p));
            last = Some((w, v));
            continue;
        }
        let q = s.of(p, last);
        last = Some(q);
        out.push(([q.0, q.1], p));
    }
    let round = match (out.first(), last) {
        (Some(f), Some(l)) => {
            let q = s.of(f.1, Some(l));
            let q = if pole(f.1).is_some() { (f.0[0], f.0[1]) } else { q };
            [(q.0 - f.0[0], wrap[0]), (q.1 - f.0[1], wrap[1])].map(|(d, w)| w.map_or(0, |w| (d / w).round() as i32))
        }
        _ => [0, 0],
    };
    // Through a tip, the short way around is not always the right one: what is inside lies at the left.
    if let (Some(w), Some(&a), true) = (wrap[0], cuts.first(), round == [0, 0]) && (area(&out) > 0.) != sense && area(&out).abs() > 0. {
        let b = cuts.get(1).copied().unwrap_or(out.len());
        let side = |k: f64| { let mut o = out.clone(); o[a..b].iter_mut().for_each(|s| s.0[0] += k * w); o };
        if let Some(o) = [side(1.), side(-1.)].into_iter().find(|o| (area(o) > 0.) == sense) && cuts.len() > 1 {
            out = o;
        }
    }
    Loop { at: out, round }
}

/// A straight line in the drawing from one spot to another, with points where the surface bends under it.
fn seam(s: &Surface, a: Spot, b: Spot, fine: f64) -> Vec<Spot> {
    let (lo, hi) = ([0, 1].map(|k| a.0[k].min(b.0[k])), [0, 1].map(|k| a.0[k].max(b.0[k])));
    let step = s.steps([(lo[0], hi[0]), (lo[1], hi[1])], fine);
    let n = [0, 1].map(|k| ((hi[k] - lo[k]) / step[k] - 1e-6).ceil()).into_iter().fold(1., f64::max).min(400.) as usize;
    (0..=n).map(|i| match i {
        0 => a,
        i if i == n => b,
        i => { let t = i as f64 / n as f64; let q = [0, 1].map(|k| a.0[k] + (b.0[k] - a.0[k]) * t); (q, s.at(q[0], q[1])) }
    }).collect()
}

/// The whole of a surface without an edge, cut open along its seams. With a hole in it, the seams go around the hole.
fn everything(s: &Surface, hole: Option<&Loop>, wrap: [Option<f64>; 2], fine: f64) -> Option<Vec<Spot>> {
    let mut r = s.whole()?;
    if let Some(h) = hole {
        let (a, b) = reach(&h.at);
        for k in 0..2 {
            if let Some(w) = wrap[k] {
                let m = (a[k] + b[k]) / 2.;
                r[k] = (m - w / 2., m + w / 2.);
            }
        }
    }
    let at = |u: f64, v: f64| ([u, v], s.at(u, v));
    let (a, b) = (at(r[0].0, r[1].0), at(r[0].1, r[1].0));
    let (c, d) = (at(r[0].1, r[1].1), at(r[0].0, r[1].1));
    let shut = |w: Option<f64>, one: Vec<Spot>, two: &mut Vec<Spot>| if w.is_some() {
        // Both sides of a seam are the same points.
        let n = one.len();
        two.iter_mut().enumerate().for_each(|(i, p)| p.1 = one[n - 1 - i].1);
    };
    let (mut bottom, mut right) = (seam(s, a, b, fine), seam(s, b, c, fine));
    let (mut top, mut left) = (seam(s, c, d, fine), seam(s, d, a, fine));
    // A tip is one point, whatever u is there. Worked out for each u it would differ in the last digit.
    let tips = s.poles().map(|p| p.is_some());
    if tips[0] {
        let p = a.1;
        bottom.iter_mut().chain(left.last_mut()).chain(right.first_mut()).for_each(|s| s.1 = p);
    }
    if tips[1] {
        let p = c.1;
        top.iter_mut().chain(left.first_mut()).chain(right.last_mut()).for_each(|s| s.1 = p);
    }
    shut(wrap[1], bottom.clone(), &mut top);
    shut(wrap[0], right.clone(), &mut left);
    Some([bottom, right, top, left].iter().flat_map(|l| l[..l.len() - 1].to_vec()).collect())
}

/// Faces that go around the surface, such as the side of a cylinder: between two loops, or from one loop to the tip.
fn belts(s: &Surface, mut loops: Vec<Loop>, k: usize, wrap: [Option<f64>; 2], poles: [Option<f64>; 2], sense: bool, fine: f64) -> Option<Vec<Vec<Vec<Spot>>>> {
    let (j, w) = (1 - k, wrap[k]?);
    let middle = |l: &Loop| l.at.iter().map(|p| p.0[j]).sum::<f64>() / l.at.len() as f64;
    // What is inside lies at the left of a loop, seen from the outside of the face.
    let up = |l: &Loop| (l.round[k] > 0) == (sense == (k == 0));
    if let Some(v) = wrap[j] {
        for l in &mut loops {
            let by = -(middle(l) / v).floor() * v;
            l.at.iter_mut().for_each(|p| p.0[j] += by);
        }
    }
    loops.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
    if let Some(v) = wrap[j] && loops.len() == 2 && !up(&loops[0]) {
        // The part that goes over the other seam.
        loops[0].at.iter_mut().for_each(|p| p.0[j] += v);
        loops.swap(0, 1);
    }
    let mut out = vec![];
    while !loops.is_empty() {
        let low = loops.remove(0);
        let (mut a, forward) = (low.at, low.round[k] > 0);
        let high = if loops.is_empty() { None } else { Some(loops.remove(0)) };
        if !forward {
            a.reverse();
        }
        let shift = |p: Spot, by: f64| { let mut q = p; q.0[k] += by; q };
        let first = a[0];
        let tip = |v: f64, u: f64| { let mut q = [0.; 2]; (q[k], q[j]) = (u, v); (q, s.at(q[0], q[1])) };
        let mut poly = a.clone();
        let end = shift(first, w);
        let b: Vec<Spot> = match high {
            Some(h) => {
                let mut b = h.at;
                if h.round[k] > 0 {
                    b.reverse();
                }
                // Both begin at the same side, so the cut between them is short.
                let near = |p: &Spot| { let d = p.0[k] - first.0[k]; (d - (d / w).round() * w).abs() };
                let i = (0..b.len()).min_by(|x, y| near(&b[*x]).total_cmp(&near(&b[*y])))?;
                let start = b[i].0[k];
                let by = first.0[k] + w - start;
                let by = (by / w).round() * w;
                let mut c: Vec<Spot> = b[i..].iter().chain(&b[..i]).copied().collect();
                // Each goes on from the one before, down by one turn in all.
                let mut last = start;
                for p in &mut c {
                    p.0[k] += ((last - p.0[k]) / w).round() * w;
                    last = p.0[k];
                    p.0[k] += by;
                }
                let back = shift(c[0], -w);
                c.push(back);
                c
            }
            None => {
                if k != 0 {
                    return None;
                }
                let above = up(&Loop { at: vec![], round: if forward { [1, 0] } else { [-1, 0] } });
                let v = if above { poles[1] } else { poles[0] }?;
                let one = tip(v, end.0[k]);
                vec![one, (tip(v, first.0[k]).0, one.1)]
            }
        };
        // One point for both, where they are the same.
        let side = seam(s, end, b[0], fine);
        poly.push(end);
        poly.extend(&side[1..side.len() - 1]);
        poly.extend(&b);
        poly.extend(side[1..side.len() - 1].iter().rev().map(|p| shift(*p, -w)));
        out.push(vec![poly]);
    }
    Some(out)
}

/// Cuts the inside of the loops into triangles, with points between where the surface bends.
fn fill(s: &Surface, loops: &[Vec<Spot>], fine: f64) -> Option<(Vec<D>, Vec<[u32; 3]>)> {
    let (lo, hi) = reach(&loops[0]);
    let range = [(lo[0], hi[0]), (lo[1], hi[1])];
    let wide = [hi[0] - lo[0], hi[1] - lo[1]];
    if !wide.iter().all(|w| w.is_finite() && *w > 0.) {
        return None;
    }
    let mut step = s.steps(range, fine);
    let many = wide[0] / step[0] * (wide[1] / step[1]);
    if many > 60_000. {
        step = step.map(|x| x * (many / 60_000.).sqrt());
    }
    if matches!(s, Surface::Plane(_)) {
        step = [wide[0].max(wide[1]); 2];
    }
    let flat = |p: [f64; 2]| Point2::new((p[0] - lo[0]) / step[0], (p[1] - lo[1]) / step[1]);
    let mut net = ConstrainedDelaunayTriangulation::<Point2<f64>>::new();
    let mut points: Vec<D> = vec![];
    // A slit is an edge that is there twice, and has the face on both its sides.
    let mut uses = std::collections::HashMap::new();
    let keep = |h: spade::handles::FixedVertexHandle, p: D, points: &mut Vec<D>| if h.index() == points.len() { points.push(p) };
    for l in loops {
        let mut ring = Vec::with_capacity(l.len());
        for p in l {
            let h = net.insert(spade::mitigate_underflow(flat(p.0))).ok()?;
            keep(h, p.1, &mut points);
            ring.push(h);
        }
        for i in 0..ring.len() {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            if a != b {
                net.try_add_constraint(a, b);
                *uses.entry((a.index().min(b.index()), a.index().max(b.index()))).or_insert(0usize) += 1;
            }
        }
    }
    // Rows of points inside, not too near to an edge.
    let cells = [0, 1].map(|k| (wide[k] / step[k] - 1e-6).ceil().max(1.) as usize);
    let edges: Vec<(Point2<f64>, Point2<f64>)> = loops.iter().flat_map(|l| (0..l.len()).map(|i| (flat(l[i].0), flat(l[(i + 1) % l.len()].0)))).collect();
    let cross = |y: f64| {
        let mut x: Vec<f64> = edges.iter().filter(|(a, b)| (a.y > y) != (b.y > y)).map(|(a, b)| a.x + (y - a.y) / (b.y - a.y) * (b.x - a.x)).collect();
        x.sort_by(f64::total_cmp);
        x
    };
    let most = [wide[0] / step[0], wide[1] / step[1]];
    if cells[0] > 1 && cells[1] > 1 {
        for j in 1..cells[1] {
            let y = most[1] * j as f64 / cells[1] as f64;
            let rows = [cross(y - 0.3), cross(y), cross(y + 0.3)];
            // Every other row stands between the points of the one before, which gives better triangles.
            let half = if j % 2 == 1 { 0.5 } else { 0. };
            for i in 0..=cells[0] {
                let x = most[0] * (i as f64 + half) / cells[0] as f64;
                let ok = rows.iter().all(|r| { let n = r.partition_point(|c| *c < x); n % 2 == 1 && x - r[n - 1] > 0.3 && r.get(n).is_none_or(|c| c - x > 0.3) });
                if ok {
                    let (u, v) = (lo[0] + x * step[0], lo[1] + y * step[1]);
                    let h = net.insert(spade::mitigate_underflow(Point2::new(x, y))).ok()?;
                    keep(h, s.at(u, v), &mut points);
                }
            }
        }
    }
    // From the outside in: over an edge of the face, outside becomes inside. Seen so, it does not matter how thin a
    // triangle is.
    let mut side: Vec<Option<bool>> = vec![None; net.num_all_faces()];
    side[net.outer_face().index()] = Some(false);
    let mut todo = std::collections::VecDeque::new();
    let turns = |e: &spade::handles::DirectedEdgeHandle<'_, _, _, _, _>| {
        let (a, b) = (e.from().index(), e.to().index());
        net.is_constraint_edge(e.as_undirected().fix()) && uses.get(&(a.min(b), a.max(b))).copied().unwrap_or(1) % 2 == 1
    };
    for e in net.convex_hull() {
        for e in [e, e.rev()] {
            if let Some(f) = e.face().as_inner() && side[f.index()].is_none() {
                side[f.index()] = Some(turns(&e));
                todo.push_back(f);
            }
        }
    }
    while let Some(f) = todo.pop_front() {
        let is_in = side[f.index()] == Some(true);
        for e in f.adjacent_edges() {
            if let Some(g) = e.rev().face().as_inner() && side[g.index()].is_none() {
                side[g.index()] = Some(is_in ^ turns(&e));
                todo.push_back(g);
            }
        }
    }
    // Where the edges of a file cross each other, that goes wrong, and each triangle is asked on its own. The way that
    // gives the area of the drawing is the right one.
    let under = |f: &spade::handles::FaceHandle<'_, spade::handles::InnerTag, _, _, _, _>| {
        let q = f.positions();
        let mid = [(q[0].x + q[1].x + q[2].x) / 3., (q[0].y + q[1].y + q[2].y) / 3.];
        edges.iter().filter(|(a, b)| (a.y > mid[1]) != (b.y > mid[1]) && mid[0] < a.x + (mid[1] - a.y) / (b.y - a.y) * (b.x - a.x)).count() % 2 == 1
    };
    let should = (area(&loops[0]).abs() - loops[1..].iter().map(|l| area(l).abs()).sum::<f64>()) / (step[0] * step[1]);
    let flood: Vec<_> = net.inner_faces().filter(|f| side[f.index()] == Some(true)).collect();
    let size = |l: &[_]| l.iter().map(|f: &spade::handles::FaceHandle<'_, spade::handles::InnerTag, _, _, _, _>| f.area()).sum::<f64>();
    let wrong = (size(&flood) - should).abs();
    let chosen = if wrong > should.abs() * 1e-6 {
        let asked: Vec<_> = net.inner_faces().filter(under).collect();
        if (size(&asked) - should).abs() < wrong { asked } else { flood }
    } else {
        flood
    };
    let out = chosen.iter().map(|f| f.vertices().map(|v| v.index() as u32)).collect();
    Some((points, out))
}

#[cfg(test)]
mod tests {
    use super::super::file::File;

    #[test]
    fn a_loop_that_a_face_names_many_times_is_walked_once() {
        let bounds = vec!["#2"; 1_000].join(",");
        let text = format!("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=ADVANCED_FACE('',({bounds}),#9,.T.);\n#2=FACE_BOUND('',#3,.T.);\n#3=EDGE_LOOP('',(#4,#5));\n#4=ORIENTED_EDGE('',*,*,#6,.T.);\n#5=ORIENTED_EDGE('',*,*,#7,.F.);\nENDSEC;\nEND-ISO-10303-21;\n");
        assert_eq!(super::edges(&File::parse(&text).unwrap(), 1), [6, 7]);
    }

    #[test]
    fn an_edge_that_a_face_lists_many_times_is_taken_once() {
        let list = vec!["#10,#11,#12"; 1_000].join(",");
        let mut text = format!("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=ADVANCED_FACE('',(#2,#3),#9,.T.);\n#2=FACE_BOUND('',#4,.T.);\n#3=FACE_BOUND('',#5,.T.);\n#4=EDGE_LOOP('',({list}));\n#5=EDGE_LOOP('',({list}));\n");
        for (i, at) in ["0.,0.,0.", "1.,0.,0.", "0.,1.,0."].iter().enumerate() {
            let (v, p, e, o) = (20 + i, 30 + i, 40 + i, 10 + i);
            text += &format!("#{p}=CARTESIAN_POINT('',({at}));\n#{v}=VERTEX_POINT('',#{p});\n#{e}=EDGE_CURVE('',#{v},#{},#99,.T.);\n#{o}=ORIENTED_EDGE('',*,*,#{e},.T.);\n", 20 + (i + 1) % 3);
        }
        text += "ENDSEC;\nEND-ISO-10303-21;\n";
        let file = File::parse(&text).unwrap();
        assert_eq!(super::edges(&file, 1), [40, 41, 42]);
        let reader = super::Reader { file: &file, fine: 1e-3, angle: 1., edges: Default::default() };
        let (loops, _) = super::bounds(&reader, file.one(1).unwrap().1).unwrap();
        assert_eq!(loops.iter().map(Vec::len).collect::<Vec<_>>(), [3]);
    }
}
