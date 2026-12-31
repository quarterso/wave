//! Lenses with tilts and decentres: the change of axes at a coordinate break, and what follows from it for folded systems. Used by
//! `wave zmx`.
//!
//! A ray is traced in the axes of the surface it goes to. A coordinate break only changes the axes: the ray itself stays the same line.
//! The axes behind the last break are those of the image, so an image point is given in the plane of the image.
//!
//! Tilts turn by the right hand rule, about x, then the new y, then the newest z: the new axes are the columns of Rx Ry Rz. With the
//! order flag 0 the decentre comes first; with another flag the turns come first, z then y then x, and the decentre is along the new axes.
//!
//! First order data are those of light close to the axis ray: the ray that enters along the z axis of the object. Two directions
//! across that ray are carried along with it, turned with it at each glass surface and mirrored with it at each mirror.

use super::rays::*;
use super::zmx::land;
use super::fmt;

type M3 = [V3; 3];

fn dot(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// a + k b
fn along(a: V3, b: V3, k: f64) -> V3 {
    [a[0] + k * b[0], a[1] + k * b[1], a[2] + k * b[2]]
}

fn of(m: &M3, v: V3) -> V3 {
    [dot(m[0], v), dot(m[1], v), dot(m[2], v)]
}

fn flip(m: &M3) -> M3 {
    [[m[0][0], m[1][0], m[2][0]], [m[0][1], m[1][1], m[2][1]], [m[0][2], m[1][2], m[2][2]]]
}

fn times(a: &M3, b: &M3) -> M3 {
    let columns = flip(b);
    [of(&columns, a[0]), of(&columns, a[1]), of(&columns, a[2])]
}

/// The change of axes at a coordinate break.
#[derive(Clone, Copy, Debug)]
pub(super) struct Turn {
    /// The new axes, one in each row, in the old ones.
    rows: M3,
    shift: V3,
}

impl Turn {
    /// Decentres in mm, turns about x, y and z in degrees, and whether the turns come before the decentres.
    pub fn new(dx: f64, dy: f64, degrees: V3, turns_first: bool) -> Turn {
        let [(sx, cx), (sy, cy), (sz, cz)] = degrees.map(|a| a.to_radians().sin_cos());
        let x = [[1., 0., 0.], [0., cx, -sx], [0., sx, cx]];
        let y = [[cy, 0., sy], [0., 1., 0.], [-sy, 0., cy]];
        let z = [[cz, -sz, 0.], [sz, cz, 0.], [0., 0., 1.]];
        let to = [-dx, -dy, 0.];
        if turns_first {
            Turn { rows: flip(&times(&times(&z, &y), &x)), shift: to }
        } else {
            let rows = flip(&times(&times(&x, &y), &z));
            Turn { rows, shift: of(&rows, to) }
        }
    }

    /// Whether the new z axis points against the old one.
    pub fn backwards(&self) -> bool {
        self.rows[2][2] < -1e-9
    }

    /// A point and a direction in the new axes. The break stands at z.
    pub fn enter(&self, z: f64, p: V3, d: V3) -> (V3, V3) {
        let q = of(&self.rows, [p[0], p[1], p[2] - z]);
        ([q[0] + self.shift[0], q[1] + self.shift[1], q[2] + self.shift[2] + z], of(&self.rows, d))
    }

    /// A point of the new axes in the old ones.
    fn leave(&self, z: f64, p: V3) -> V3 {
        let q = of(&flip(&self.rows), [p[0] - self.shift[0], p[1] - self.shift[1], p[2] - self.shift[2] - z]);
        [q[0], q[1], q[2] + z]
    }
}

/// Where the axes of a surface stand in the axes of the object, whose origin is where surface 1 of the file stands.
#[derive(Clone, Copy, Debug)]
pub(super) struct Frame {
    m: M3,
    o: V3,
}

impl Frame {
    pub fn point(&self, p: V3) -> V3 {
        along(of(&self.m, p), self.o, 1.)
    }
    pub fn way(&self, d: V3) -> V3 {
        of(&self.m, d)
    }
}

/// The axes that hold at each surface. The last ones are also those of the image.
pub(super) fn frames(sys: &Sys) -> Vec<Frame> {
    let zs = sys.places().0;
    let mut now = Frame { m: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]], o: [0.; 3] };
    let mut out = vec![];
    for (s, z) in sys.surfs.iter().zip(&zs) {
        if let Some(turn) = &s.turn {
            now = Frame { o: now.point(turn.leave(*z, [0.; 3])), m: times(&now.m, &flip(&turn.rows)) };
        }
        out.push(now);
    }
    out
}

/// The same lens with surfaces that stop no ray.
pub(super) fn open(sys: &Sys) -> Sys {
    let mut out = sys.clone();
    for s in &mut out.surfs {
        s.semi = 1e9;
    }
    out
}

/// The axis ray behind the last surface, in the axes of the image.
#[derive(Clone, Copy, Debug)]
pub(super) struct Axis {
    /// Where it leaves the last surface, its direction, and the two directions across it that x and y of the object became.
    pub p: V3,
    pub d: V3,
    pub across: [V3; 2],
    /// The way in mm from surface 1 to p.
    pub long: f64,
}

/// `sys` has open apertures (see `open`).
pub(super) fn axis(sys: &Sys, ns: &[f64]) -> Result<Axis, Lost> {
    let zs = sys.places().0;
    let (mut p, mut d, mut long, mut n1) = ([0.; 3], [0., 0., 1.], 0., 1.);
    let mut across = [[1., 0., 0.], [0., 1., 0.]];
    for (i, s) in sys.surfs.iter().enumerate() {
        if let Some(turn) = &s.turn {
            across = across.map(|e| turn.enter(0., [0.; 3], e).1);
            (p, d) = turn.enter(zs[i], p, d);
            continue;
        }
        let mirror = s.glass == "MIRROR";
        let (t, h, w) = step(s, zs[i], p, d, n1, if mirror { None } else { Some(ns[i]) })?;
        across = if mirror {
            let n = along(d, w, -1.);
            across.map(|e| along(e, n, -2. * dot(e, n) / dot(n, n)))
        } else {
            // The smallest turn that takes the old direction to the new one.
            let k = cross(d, w);
            across.map(|e| {
                let once = cross(k, e);
                along(along(e, once, 1.), cross(k, once), 1. / (1. + dot(d, w)))
            })
        };
        long += t;
        (p, d, n1) = (h, w, ns[i]);
    }
    Ok(Axis { p, d, across, long })
}

/// What a bundle about the axis ray does: place and slope across the ray, for each of the two ways to move at the start.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pencil {
    pub place: [[f64; 2]; 2],
    pub slope: [[f64; 2]; 2],
}

/// Whether one direction acts on the other.
fn skew(m: &[[f64; 2]; 2]) -> bool {
    m[0][1].abs() + m[1][0].abs() > 1e-5 * (m[0][0].abs() + m[1][1].abs()) + 1e-9
}

/// Close to the axis ray: parallel light (per mm of height), or light from the point at z on the axis before surface 1 (per unit of slope).
pub(super) fn pencil(sys: &Sys, ns: &[f64], axis: &Axis, from: Option<f64>) -> Result<Pencil, Lost> {
    let zs = sys.places().0;
    let h = from.map_or(1e-3, |z| 1e-5_f64.min(1e-3 / z.abs().max(1e-9)));
    let mut out = Pencil { place: [[0.; 2]; 2], slope: [[0.; 2]; 2] };
    for k in 0..2 {
        let shoot = |s: f64| -> Result<([f64; 2], [f64; 2]), Lost> {
            let (mut p, mut d) = ([0., 0., from.unwrap_or(0.)], [0., 0., 1.]);
            if from.is_none() {
                p[k] = s;
            } else {
                d[k] = s;
                let len = dot(d, d).sqrt();
                d = d.map(|v| v / len);
            }
            let (q, w) = sys.trace(ns, &zs, p, d)?;
            let c = dot(w, axis.d);
            if !(c.abs() > 1e-9) {
                return Err(Lost::Missed);
            }
            let gap = along(axis.p, q, -1.);
            let there = along(along(q, w, dot(gap, axis.d) / c), axis.p, -1.);
            Ok((axis.across.map(|e| dot(there, e)), axis.across.map(|e| dot(w, e) / c)))
        };
        let (up, down) = (shoot(h)?, shoot(-h)?);
        for j in 0..2 {
            out.place[j][k] = (up.0[j] - down.0[j]) / (2. * h);
            out.slope[j][k] = (up.1[j] - down.1[j]) / (2. * h);
        }
    }
    Ok(out)
}

impl Pencil {
    /// Whether x and y act on each other, so that no number belongs to x or y alone.
    pub fn skew(&self) -> bool {
        skew(&self.place) || skew(&self.slope)
    }

    /// The focal lengths across x and across y; None: no power. With `skew` they are the two extremes, without their sign.
    pub fn focal(&self) -> [Option<f64>; 2] {
        let c = &self.slope;
        let one = |v: f64| (v.abs() > 1e-10).then(|| -1. / v);
        if !skew(c) {
            return [one(c[0][0]), one(c[1][1])];
        }
        let all = c.iter().flatten().map(|v| v * v).sum::<f64>();
        let det = c[0][0] * c[1][1] - c[0][1] * c[1][0];
        let root = (all * all - 4. * det * det).max(0.).sqrt();
        [(all + root) / 2., (all - root) / 2.].map(|v| one(-v.max(0.).sqrt()))
    }

    /// The distances behind the start at which the bundle narrows to a line: first across x, then across y; with `skew` in no order.
    pub fn foci(&self) -> [Option<f64>; 2] {
        let (a, c) = (&self.place, &self.slope);
        if !self.skew() {
            return [0, 1].map(|k| (c[k][k].abs() > 1e-10).then(|| -a[k][k] / c[k][k]));
        }
        let det = |m: &[[f64; 2]; 2]| m[0][0] * m[1][1] - m[0][1] * m[1][0];
        let (two, none) = (det(c), det(a));
        let one = a[0][0] * c[1][1] + a[1][1] * c[0][0] - a[0][1] * c[1][0] - a[1][0] * c[0][1];
        let disc = one * one - 4. * two * none;
        if disc < -1e-4 * (one * one + (4. * two * none).abs()) {
            return [None; 2];
        }
        let q = -(one + one.signum() * disc.max(0.).sqrt()) / 2.;
        [q / two, none / q].map(|v| Some(v).filter(|v| v.is_finite() && v.abs() < 1e10))
    }
}

/// Where a thin bundle about the chief ray of a field narrows to a line, from the plane z along its normal, as `Pencil::foci`. The
/// second answer is whether the two belong to x and y.
pub(super) fn lines(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z: f64) -> Option<([f64; 2], bool)> {
    let e = 1e-3;
    let mut out = Pencil { place: [[0.; 2]; 2], slope: [[0.; 2]; 2] };
    for (k, way) in [(e, 0.), (0., e)].into_iter().enumerate() {
        let up = land(sys, s, ns, zp, field, way.0, way.1, z).ok()?;
        let down = land(sys, s, ns, zp, field, -way.0, -way.1, z).ok()?;
        for j in 0..2 {
            out.place[j][k] = (up[j] - down[j]) / (e * s.beam);
            out.slope[j][k] = (up[j + 2] - down[j + 2]) / (e * s.beam);
        }
    }
    let [Some(a), Some(b)] = out.foci() else { return None };
    Some(([a, b], !out.skew()))
}

/// The chief ray of a field: where it meets the plane z of the image, and its direction.
pub(super) fn chief(sys: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, z: f64) -> Result<(V3, V3), Lost> {
    let (p, d) = launch(s, field, zp, 0., 0.);
    let (h, v) = sys.trace(ns, &sys.places().0, p, d)?;
    if v[2].abs() <= 1e-9 {
        return Err(Lost::Missed);
    }
    Ok((along(h, v, (z - h[2]) / v[2]), v))
}

/// Where the ray aimed at (x, y) mm of the entrance pupil passes the stop, from its middle. Vignetting factors are left out.
fn at_stop(open: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64, x: f64, y: f64) -> Result<[f64; 2], Lost> {
    let part = Sys { surfs: open.surfs[..=s.stop].to_vec(), index: Index::new(), tilted: open.tilted };
    let bare = Setup { vig: vec![], ..s.clone() };
    let (p, d) = launch(&bare, field, zp, x, y);
    let (h, _) = part.trace(ns, &part.places().0, p, d)?;
    Ok([h[0], h[1]])
}

/// How far from the middle of the stop the chief ray passes, and the radius of the beam there, in mm.
pub(super) fn stop_miss(open: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64) -> Result<(f64, f64), Lost> {
    let at = |x: f64, y: f64| at_stop(open, s, ns, zp, field, x, y);
    let middle = at(0., 0.)?;
    let r = s.beam / 2.;
    let wide = |a: [f64; 2], b: [f64; 2]| f64::hypot(a[0] - b[0], a[1] - b[1]) / 2.;
    Ok((f64::hypot(middle[0], middle[1]), wide(at(r, 0.)?, at(-r, 0.)?).min(wide(at(0., r)?, at(0., -r)?))))
}

/// The point of the entrance pupil, in mm, whose ray passes the middle of the stop.
pub(super) fn aim(open: &Sys, s: &Setup, ns: &[f64], zp: f64, field: f64) -> Option<[f64; 2]> {
    let (mut x, mut y) = (0., 0.);
    let e = 1e-4;
    for _ in 0..30 {
        let at = |x: f64, y: f64| at_stop(open, s, ns, zp, field, x, y).ok();
        let g = at(x, y)?;
        if f64::hypot(g[0], g[1]) < 1e-9 {
            return Some([x, y]);
        }
        let (a, b, c, d) = (at(x + e, y)?, at(x - e, y)?, at(x, y + e)?, at(x, y - e)?);
        let m = [[(a[0] - b[0]) / (2. * e), (c[0] - d[0]) / (2. * e)], [(a[1] - b[1]) / (2. * e), (c[1] - d[1]) / (2. * e)]];
        let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
        if !(det.abs() > 1e-12) {
            return None;
        }
        x -= (m[1][1] * g[0] - m[0][1] * g[1]) / det;
        y -= (m[0][0] * g[1] - m[1][0] * g[0]) / det;
    }
    None
}

/// One drawn ray.
struct Drawn {
    field: usize,
    pts: Vec<V3>,
    through: bool,
}

/// The layout to scale: the plane of y and z of the object, and below it that of x and z when the light leaves the first plane.
/// `semis` are the semi-diameters to draw, 0 where the file gives none. Rays are stopped by the apertures of `sys`.
pub(super) fn drawing(sys: &Sys, s: &Setup, semis: &[f64], image: f64) -> Result<(f64, f64, String), String> {
    const INK: [&str; 5] = ["#1f5fbf", "#c2410c", "#15803d", "#7e22ce", "#b91c1c"];
    let ns = sys.indices(s.waves[0])?;
    let zp = pupil(sys, s)?;
    let zs = sys.places().0;
    let places = frames(sys);
    let end = places[places.len() - 1];
    let mut corners: Vec<V3> = places.iter().zip(&zs).map(|(f, z)| f.point([0., 0., *z])).collect();
    corners.push(end.point([0., 0., image]));
    let size = corners.iter().flatten().fold(s.beam, |m, v| m.max(v.abs()));
    let lead = s.object.map_or(0.15 * size, |d| d.min(0.15 * size));
    // How far from its middle each surface is used, and the image.
    let mut reach = vec![0_f64; sys.surfs.len()];
    let mut wide = 0_f64;
    let mut run = |sys: &Sys, field: usize, mut p: V3, mut d: V3| -> Drawn {
        let mut out = Drawn { field, pts: vec![along(p, d, (-lead - p[2]) / d[2])], through: false };
        let mut n1 = 1.;
        for (i, surf) in sys.surfs.iter().enumerate() {
            if let Some(turn) = &surf.turn {
                (p, d) = turn.enter(zs[i], p, d);
                continue;
            }
            let Ok((_, h, w)) = step(surf, zs[i], p, d, n1, if surf.glass == "MIRROR" { None } else { Some(ns[i]) }) else { return out };
            reach[i] = reach[i].max(h[0].hypot(h[1]));
            out.pts.push(places[i].point(h));
            (p, d, n1) = (h, w, ns[i]);
        }
        if d[2].abs() > 1e-9 {
            let q = along(p, d, (image - p[2]) / d[2]);
            wide = wide.max(q[0].hypot(q[1]));
            out.pts.push(end.point(q));
        }
        out.through = true;
        out
    };
    let mut rays = vec![];
    for (k, field) in s.fields.iter().enumerate() {
        for j in -2..=2 {
            let (p, d) = launch(s, *field, zp, 0., f64::from(j) * s.beam / 4.);
            rays.push(run(sys, k, p, d));
        }
    }
    let middle = run(&open(sys), 0, [0.; 3], [0., 0., 1.]);
    let flat = rays.iter().flat_map(|r| &r.pts).chain(&middle.pts).chain(&corners).all(|p| p[0].abs() < 1e-6 * size) && places.iter().all(|f| (f.m[0][0].abs() - 1.).abs() < 1e-9);
    if !flat {
        for (k, field) in s.fields.iter().enumerate() {
            for j in [-2, -1, 1, 2] {
                let (p, d) = launch(s, *field, zp, f64::from(j) * s.beam / 4., 0.);
                rays.push(run(sys, k, p, d));
            }
        }
    }
    // The curves of each surface: its section along y, and out of the plane also that along x and the rim.
    let curves = |i: usize| -> Vec<Vec<V3>> {
        let surf = &sys.surfs[i];
        if surf.turn.is_some() {
            return vec![];
        }
        let semi = if semis[i] > 0. { semis[i] } else if reach[i] > 0. { reach[i] * 1.1 } else { s.beam * 0.6 };
        let at = |x: f64, y: f64| surf.sag(x.hypot(y)).map(|z| { let q = posed(surf, [x, y, z]); places[i].point([q[0], q[1], q[2] + zs[i]]) });
        let steps = || (-20..=20).map(move |k| semi * f64::from(k) / 20.);
        let mut out = vec![steps().filter_map(|u| at(0., u)).collect()];
        if !flat {
            out.push(steps().filter_map(|u| at(u, 0.)).collect());
            out.push((0..=40).filter_map(|k| { let (sin, cos) = (f64::from(k) * 9.).to_radians().sin_cos(); at(semi * cos, semi * sin) }).collect());
        }
        out
    };
    let shapes: Vec<Vec<Vec<V3>>> = (0..sys.surfs.len()).map(curves).collect();
    let half = (wide * 1.1).max(s.beam * 0.05);
    let mut screens = vec![[end.point([0., -half, image]), end.point([0., half, image])]];
    if !flat {
        screens.push([end.point([-half, 0., image]), end.point([half, 0., image])]);
    }
    let all: Vec<V3> = shapes.iter().flatten().flatten().chain(rays.iter().flat_map(|r| &r.pts)).chain(&middle.pts).chain(screens.iter().flatten()).copied().collect();
    if all.iter().flatten().any(|v| !v.is_finite()) {
        return Err("the lens is too large or too small to draw".into());
    }
    let (mut o, mut top, mut full) = (String::new(), 0., 0_f64);
    for up in if flat { vec![1] } else { vec![1, 0] } {
        let (z0, z1) = all.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p[2]), m.1.max(p[2])));
        let (y0, y1) = all.iter().fold((f64::MAX, f64::MIN), |m, p| (m.0.min(p[up]), m.1.max(p[up])));
        let k = (960. / (z1 - z0).max(1e-9)).min(420. / (y1 - y0).max(1e-9));
        let line = |pts: &[V3]| pts.iter().map(|p| format!("{:.2},{:.2}", 20. + (p[2] - z0) * k, top + 20. + (y1 - p[up]) * k)).collect::<Vec<_>>().join(" ");
        if flat {
            // The glass between two surfaces, whichever way round the second one is drawn.
            let mut medium = "AIR";
            let real: Vec<usize> = (0..sys.surfs.len()).filter(|i| sys.surfs[*i].turn.is_none()).collect();
            for pair in real.windows(2) {
                if sys.surfs[pair[0]].glass != "MIRROR" {
                    medium = &sys.surfs[pair[0]].glass;
                }
                let (a, b) = (&shapes[pair[0]][0], &shapes[pair[1]][0]);
                let (Some(a0), Some(a1), Some(b0), Some(b1)) = (a.first(), a.last(), b.first(), b.last()) else { continue };
                if medium == "AIR" {
                    continue;
                }
                let far = |p: &V3, q: &V3| { let g = along(*p, *q, -1.); dot(g, g).sqrt() };
                let mut shape = a.clone();
                if far(a0, b0) + far(a1, b1) <= far(a0, b1) + far(a1, b0) {
                    shape.extend(b.iter().rev());
                } else {
                    shape.extend(b.iter());
                }
                o += &format!("<polygon points=\"{}\" fill=\"#dbeafe\"/>\n", line(&shape));
            }
        }
        for curve in shapes.iter().flatten() {
            o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#334155\" stroke-width=\"1.5\"/>\n", line(curve));
        }
        o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#94a3b8\" stroke-dasharray=\"8 4 2 4\"/>\n", line(&middle.pts));
        for screen in &screens {
            o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"#0f172a\" stroke-width=\"2\"/>\n", line(screen));
        }
        for r in &rays {
            let dash = if r.through { "" } else { " stroke-dasharray=\"4 3\"" };
            o += &format!("<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"1\"{dash}/>\n", line(&r.pts), INK[r.field % INK.len()]);
        }
        let high = (y1 - y0) * k + 70.;
        let fields = s.fields.iter().enumerate().map(|(i, f)| format!("<tspan fill=\"{}\">{}</tspan>", INK[i % INK.len()], field_name(s, *f))).collect::<Vec<_>>().join("  ");
        let lost = if rays.iter().any(|r| !r.through) { ". Dashed rays do not get through" } else { "" };
        o += &format!("<text x=\"20\" y=\"{:.0}\" font-family=\"sans-serif\" font-size=\"13\" fill=\"#0f172a\">{fields}  {} up, z to the right, to scale, {} nm{lost}</text>\n", top + high - 20., if up == 1 { "y" } else { "x" }, fmt(s.waves[0]));
        top += high;
        full = full.max((z1 - z0) * k + 40.);
    }
    Ok((full, top, o))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V3, b: V3) -> bool {
        a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-12)
    }

    fn surf(c: f64, k: f64, t: f64, glass: &str) -> Surf {
        Surf { name: "1".into(), c, k, t, semi: 1e9, glass: glass.into(), dn: 0., poses: vec![], asph: vec![], turn: None }
    }

    fn change(dx: f64, dy: f64, degrees: V3, t: f64) -> Surf {
        Surf { turn: Some(Turn::new(dx, dy, degrees, false)), ..surf(0., 0., t, "AIR") }
    }

    fn lens(surfs: Vec<Surf>) -> Sys {
        Sys { surfs, index: Index::new(), tilted: true }
    }

    /// The published matrix of the tilts: R13 = sin Y, R23 = -sin X cos Y, R33 = cos X cos Y; R12 = -cos Y sin Z.
    #[test]
    fn the_new_axes_are_the_columns_of_the_published_matrix() {
        let t = Turn::new(0., 0., [10., 20., 30.], false);
        let ([sx, sy, sz], [cx, cy, cz]) = ([10_f64, 20., 30.].map(|a| a.to_radians().sin()), [10_f64, 20., 30.].map(|a| a.to_radians().cos()));
        assert!(close(t.rows[2], [sy, -sx * cy, cx * cy]), "{:?}", t.rows);
        assert!(close(t.rows[1], [-cy * sz, cx * cz - sx * sy * sz, sx * cz + cx * sy * sz]), "{:?}", t.rows);
        // 90 deg about x: the new z axis is -y.
        assert!(close(Turn::new(0., 0., [90., 0., 0.], false).rows[2], [0., -1., 0.]));
    }

    #[test]
    fn a_break_with_the_order_turned_round_and_all_signs_changed_takes_the_first_one_back() {
        let (p, d) = ([1., -2., 7.], [0.6, 0., 0.8]);
        let (q, w) = Turn::new(3., 4., [10., -20., 30.], false).enter(5., p, d);
        let (q, w) = Turn::new(-3., -4., [-10., 20., -30.], true).enter(5., q, w);
        assert!(close(p, q) && close(d, w), "{q:?} {w:?}");
        let t = Turn::new(3., 4., [10., -20., 30.], false);
        assert!(close(t.leave(5., t.enter(5., p, d).0), p));
        // The decentre is along the old axes: the new origin stands at (3, 4).
        assert!(close(t.leave(5., [0., 0., 5.]), [3., 4., 5.]));
    }

    /// A flat mirror at 45 deg: z turns to +y. 50 mm to the mirror and 30 mm on: the image stands at (0, 30, 50), the way is 80 mm.
    #[test]
    fn a_flat_fold_mirror_turns_the_axis_by_a_right_angle() {
        let sys = lens(vec![surf(0., 0., 50., "AIR"), change(0., 0., [45., 0., 0.], 0.), surf(0., 0., 0., "MIRROR"), change(0., 0., [45., 0., 0.], -30.)]);
        let end = frames(&sys)[3];
        let (_, drawn) = sys.places();
        assert!(close(end.point([0., 0., drawn]), [0., 30., 50.]));
        let a = axis(&sys, &[1.; 4]).unwrap();
        assert!(close(a.d, [0., 0., -1.]) && close(end.way(a.d), [0., 1., 0.]), "{a:?}");
        assert!((a.long - 50.).abs() < 1e-12);
        assert_eq!(pencil(&sys, &[1.; 4], &a, None).unwrap().focal(), [None, None]);
    }

    /// Coddington for a spherical mirror of R 200 mm at 30 deg: 100 cos 30 = 86.602540 mm in the plane, 100 / cos 30 = 115.470054 mm across.
    #[test]
    fn a_tilted_spherical_mirror_has_the_two_foci_of_coddington() {
        let sys = lens(vec![change(0., 0., [30., 0., 0.], 0.), surf(-0.005, 0., 0., "MIRROR"), change(0., 0., [30., 0., 0.], -100.)]);
        let a = axis(&sys, &[1.; 3]).unwrap();
        let light = pencil(&sys, &[1.; 3], &a, None).unwrap();
        assert!(!light.skew());
        for got in [light.foci(), light.focal()] {
            assert!((got[0].unwrap() - 115.470054).abs() < 1e-4 && (got[1].unwrap() - 86.602540).abs() < 1e-4, "{got:?}");
        }
    }

    /// The same mirror turned about the direction (1, 1): x and y act on each other, and the two foci are the same.
    #[test]
    fn a_mirror_tilted_about_a_diagonal_has_the_same_two_foci() {
        let sys = lens(vec![change(0., 0., [0., 0., 45.], 0.), change(0., 0., [30., 0., 0.], 0.), surf(-0.005, 0., 0., "MIRROR"), change(0., 0., [30., 0., 0.], -100.)]);
        let light = pencil(&sys, &[1.; 4], &axis(&sys, &[1.; 4]).unwrap(), None).unwrap();
        assert!(light.skew());
        for got in [light.foci(), light.focal()] {
            let (a, b) = (got[0].unwrap().abs(), got[1].unwrap().abs());
            assert!((a.min(b) - 86.602540).abs() < 1e-3 && (a.max(b) - 115.470054).abs() < 1e-3, "{got:?}");
        }
    }

    /// A paraboloid of focal length f = 100 mm used h = 20 mm off its axis: every focus is f + h^2 / (4 f) = 101 mm from the axis ray's
    /// place on the mirror, and that is its focal length too, in both directions.
    #[test]
    fn a_decentred_paraboloid_has_the_focal_length_of_an_off_axis_paraboloid() {
        let sys = lens(vec![change(0., 20., [0.; 3], 0.), surf(-0.005, -1., -100., "MIRROR")]);
        let a = axis(&sys, &[1.; 2]).unwrap();
        let light = pencil(&sys, &[1.; 2], &a, None).unwrap();
        for v in light.foci().into_iter().chain(light.focal()) {
            assert!((v.unwrap() - 101.).abs() < 1e-4, "{light:?}");
        }
        let at = along(a.p, a.d, 101.);
        assert!(at[0].abs() < 1e-9 && at[1].abs() < 1e-9 && (at[2] + 100.).abs() < 1e-9, "{at:?}");
    }

    /// The stop 5 mm to the side of the axis: the aimed ray enters 5 mm to the side.
    #[test]
    fn a_ray_is_aimed_at_the_middle_of_a_decentred_stop() {
        let sys = lens(vec![change(0., 5., [0.; 3], 0.), surf(0., 0., 10., "AIR")]);
        let s = Setup { waves: vec![550.], beam: 10., object: None, fields: vec![0.], stop: 1, focus: Focus::Drawn, vignetting: true, vig: vec![] };
        let (miss, radius) = stop_miss(&sys, &s, &[1.; 2], 0., 0.).unwrap();
        assert!((miss - 5.).abs() < 1e-12 && (radius - 5.).abs() < 1e-12);
        let to = aim(&sys, &s, &[1.; 2], 0., 0.).unwrap();
        assert!(to[0].abs() < 1e-9 && (to[1] - 5.).abs() < 1e-9, "{to:?}");
    }
}
