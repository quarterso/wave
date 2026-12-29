//! Draws shapes into a picture, straight on as a drawing is, on all cores. First every pixel finds the face in front of
//! it, then each is coloured once. The faces stay in the picture, so a press finds what was pressed.

use std::sync::Arc;

use crate::vec::{V, add, cross, dot, len, mix, mul, sub, unit};
use crate::{NONE, Shape};

/// From where a person looks. Z is up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub at: V,
    /// Around z and up from the ground, in degrees.
    pub turn: f32,
    pub tilt: f32,
    /// How many mm the picture is high.
    pub high: f32,
}

impl Camera {
    /// Sees all of a box, from the front, right and above.
    pub fn around(low: V, high: V) -> Camera {
        Camera { at: mix(low, high, 0.5), turn: -35., tilt: 28., high: (len(sub(high, low)) * 1.08).max(1e-3) }
    }

    /// Right, up, and away from the person.
    pub fn axes(&self) -> (V, V, V) {
        let ((s, c), (t, k)) = (self.turn.to_radians().sin_cos(), self.tilt.to_radians().sin_cos());
        let right = [c, s, 0.];
        let away = [-s * k, c * k, -t];
        (right, cross(right, away), away)
    }

    /// Where a point of the space is in a picture of this size.
    pub fn place(&self, p: V, w: f32, h: f32) -> (f32, f32) {
        let ((r, u, _), p, k) = (self.axes(), sub(p, self.at), h / self.high);
        (w / 2. + dot(p, r) * k, h / 2. - dot(p, u) * k)
    }

    /// Moves with the pointer, in pixels of a picture `h` high.
    pub fn slide(&mut self, dx: f32, dy: f32, h: f32) {
        let ((r, u, _), k) = (self.axes(), self.high / h);
        self.at = add(self.at, add(mul(r, -dx * k), mul(u, dy * k)));
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.turn = (self.turn - dx * 0.4).rem_euclid(360.);
        self.tilt = (self.tilt + dy * 0.4).clamp(-90., 90.);
    }

    /// Closer (`by` under 1) with the spot under the pointer staying where it is.
    pub fn zoom(&mut self, by: f32, x: f32, y: f32, w: f32, h: f32) {
        let by = (self.high * by).clamp(1e-3, 1e7) / self.high;
        let (r, u, _) = self.axes();
        let k = self.high / h * (1. - by);
        self.at = add(self.at, add(mul(r, (x - w / 2.) * k), mul(u, (h / 2. - y) * k)));
        self.high *= by;
    }
}

/// Shows only what is behind a plane: `out` looks to the side that is taken away.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub out: V,
    pub at: f32,
}

#[derive(Clone)]
pub struct Layer {
    pub shape: Arc<Shape>,
    /// A place in `Scene::inks` for each face. Empty for the colours of the bodies.
    pub tint: Arc<Vec<u8>>,
    /// Seen through, in front of what is solid.
    pub ghost: bool,
    /// Faces with this tint only, in a ghost.
    pub only: Option<u8>,
    /// Moved by this much, to take an assembly apart.
    pub shift: V,
    /// For a shape that was cut finer: the one it came from, and the face there of each face here.
    pub whole: Option<(Arc<Shape>, Arc<Vec<u32>>)>,
}

impl Layer {
    pub fn of(shape: Arc<Shape>) -> Layer {
        Layer { shape, tint: Arc::default(), ghost: false, only: None, shift: [0.; 3], whole: None }
    }
}

pub struct Scene<'a> {
    pub layers: &'a [Layer],
    pub inks: &'a [[u8; 3]],
    pub plain: [u8; 3],
    pub back: [u8; 3],
    pub edge: [u8; 3],
    /// The colour of material that is cut open.
    pub open: [u8; 3],
    /// Faces that are pressed: layer, face, colour.
    pub picked: &'a [(usize, u32, [u8; 3])],
    pub cut: Option<Cut>,
    pub edges: bool,
    /// How much of a ghost covers what is behind it, from 0 to 1.
    pub haze: f32,
    /// Grid on the ground, with this many mm between its lines.
    pub ground: Option<(f32, f32, [u8; 3])>,
}

pub struct Picture {
    pub w: usize,
    pub h: usize,
    /// Blue, green, red, and 255.
    pub pixels: Vec<u8>,
    /// Layer and face at each pixel, and how far away.
    front: Vec<(u32, f32)>,
    starts: Vec<u32>,
    camera: Camera,
}

impl Picture {
    /// Layer, face and the spot in space under a pixel.
    pub fn at(&self, x: f32, y: f32) -> Option<(usize, u32, V)> {
        if x < 0. || y < 0. || x as usize >= self.w || y as usize >= self.h {
            return None;
        }
        let (id, far) = self.front[y as usize * self.w + x as usize];
        if id == NONE {
            return None;
        }
        let layer = self.starts.iter().rposition(|&s| s <= id)?;
        let (r, u, a) = self.camera.axes();
        let mm = self.camera.high / self.h as f32;
        let p = add(self.camera.at, add(mul(r, (x - self.w as f32 / 2.) * mm), add(mul(u, (self.h as f32 / 2. - y) * mm), mul(a, far))));
        Some((layer, id - self.starts[layer], p))
    }
}

fn shade(c: [u8; 3], k: f32) -> [f32; 3] {
    c.map(|x| (x as f32 * k).min(255.))
}

/// A picture `w` by `h`. `fine` 2 works it out with four spots for each pixel, for a still one.
pub fn draw(scene: &Scene, camera: &Camera, w: usize, h: usize, fine: usize) -> Picture {
    let (fw, fh) = (w * fine, h * fine);
    let (right, up, away) = camera.axes();
    let k = fh as f32 / camera.high;
    // Every point in the picture: across, down, away, and how far in front of the cut.
    let place = |p: V, shift: V| {
        let q = sub(add(p, shift), camera.at);
        [fw as f32 / 2. + dot(q, right) * k, fh as f32 / 2. - dot(q, up) * k, dot(q, away), scene.cut.map_or(-1., |c| dot(add(p, shift), c.out) - c.at)]
    };
    let picked: std::collections::HashMap<(usize, u32), [u8; 3]> = scene.picked.iter().map(|p| ((p.0, p.1), p.2)).collect();
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, 16);
    let mut starts = Vec::new();
    let mut total = 0u32;
    for l in scene.layers {
        starts.push(total);
        total += l.shape.model.faces.len() as u32;
    }
    let placed: Vec<Vec<[f32; 4]>> = scene.layers.iter().map(|l| {
        let points = &l.shape.model.points;
        let mut out = vec![[0f32; 4]; points.len()];
        let each = points.len().div_ceil(cores).max(4096);
        std::thread::scope(|s| {
            for (from, to) in points.chunks(each).zip(out.chunks_mut(each)) {
                s.spawn(move || from.iter().zip(to).for_each(|(p, o)| *o = place(*p, l.shift)));
            }
        });
        out
    }).collect();
    let mut front = vec![(NONE, f32::MAX); fw * fh];
    let mut pixels = vec![0u8; w * h * 4];
    // More bands than cores, since the part is mostly in the middle.
    let band = h.div_ceil(cores * 3).max(8);
    let light = unit(add(mul(away, -1.), add(mul(right, -0.45), mul(up, 0.7))));
    let fill = unit(add(mul(away, -0.6), mul(right, 0.8)));
    let next = std::sync::Mutex::new(front.chunks_mut(band * fine * fw).zip(pixels.chunks_mut(band * w * 4)).enumerate());
    let (placed, starts_) = (&placed, &starts);
    std::thread::scope(|s| {
        for _ in 0..cores {
            s.spawn(|| {
                loop {
                    let Some((b, (front, pixels))) = next.lock().ok().and_then(|mut n| n.next()) else { break };
                    let top = b * band * fine;
                    let rows = front.len() / fw;
                    let mut lines = vec![0u8; if scene.edges { front.len() } else { 0 }];
                    for (n, l) in scene.layers.iter().enumerate().filter(|(_, l)| !l.ghost) {
                        solid(l, &placed[n], starts_[n], front, fw, top, rows);
                    }
                    if scene.edges {
                        for l in scene.layers.iter().filter(|l| !l.ghost) {
                            for e in &l.shape.edges {
                                stroke(place(e.a, l.shift), place(e.b, l.shift), k, fine, front, &mut lines, fw, top, rows);
                            }
                        }
                    }
                    let mut haze: Vec<(u32, f32)> = vec![];
                    if scene.layers.iter().any(|l| l.ghost) {
                        haze = vec![(NONE, f32::MAX); front.len()];
                        for (n, l) in scene.layers.iter().enumerate().filter(|(_, l)| l.ghost) {
                            solid(l, &placed[n], starts_[n], &mut haze, fw, top, rows);
                        }
                    }
                    let colour = |id: u32, i: usize, j: usize| -> [f32; 3] {
                        let n = starts_.iter().rposition(|&s| s <= id).unwrap_or(0);
                        let (l, f) = (&scene.layers[n], (id - starts_[n]) as usize);
                        let s = &l.shape;
                        let [a, b, c] = s.model.faces[f].map(|p| placed[n][p as usize]);
                        let (x, y) = (i as f32 + 0.5, (j + top) as f32 + 0.5);
                        let whole = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                        let u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / whole;
                        let v = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / whole;
                        let r = s.round[f];
                        let turn = add(mul(r[0], 1. - u - v), add(mul(r[1], u), mul(r[2], v)));
                        // The inside of a closed part is only seen where it is cut open, and is drawn flat, as its material.
                        let inside = dot(s.normals[f], away) > 0.;
                        let closed = || s.loose == 0 || !s.gaps[s.model.bodies.partition_point(|b| b.faces.end <= f).min(s.gaps.len() - 1)];
                        if inside && scene.cut.is_some() && closed() {
                            let hatch = ((i + j + top) / (5 * fine)).is_multiple_of(2);
                            // In an assembly each part keeps its own colour, so a person sees which is which.
                            let own = s.model.bodies.iter().find(|b| b.faces.contains(&f)).and_then(|b| b.colour);
                            let ink = own.map_or(scene.open, |c| [0, 1, 2].map(|m| ((c[m] as u16 * 3 + scene.open[m] as u16) / 4) as u8));
                            return shade(ink, if hatch { 1.04 } else { 0.9 });
                        }
                        let turn = unit(if inside { mul(turn, -1.) } else { turn });
                        let marked = l.tint.get(f).and_then(|&t| scene.inks.get(t as usize).copied());
                        let ink = marked.or_else(|| s.model.bodies.iter().find(|b| b.faces.contains(&f)).and_then(|b| b.colour)).unwrap_or(scene.plain);
                        let ink = if picked.is_empty() { ink } else { picked.get(&(n, f as u32)).copied().unwrap_or(ink) };
                        let k = 0.44 + 0.5 * dot(turn, light).max(0.) + 0.12 * dot(turn, fill).max(0.);
                        let shine = dot(turn, unit(sub(light, away))).max(0.).powi(40) * 26.;
                        shade(ink, k).map(|x| (x + shine).min(255.))
                    };
                    let back = scene.back.map(f32::from);
                    let few = (fine * fine) as f32;
                    for (n, out) in pixels.chunks_exact_mut(4).enumerate() {
                        let (px, py) = (n % w, n / w);
                        let mut sum = [0f32; 3];
                        for j in py * fine..(py + 1) * fine {
                            for i in px * fine..(px + 1) * fine {
                                let at = j * fw + i;
                                let (id, far) = front[at];
                                let mut c = if id == NONE { back } else { colour(id, i, j) };
                                if id == NONE && let Some((step, z, ink)) = scene.ground {
                                    c = ground(c, i, j + top, step, z, ink, camera, fw, fh);
                                }
                                if lines.get(at).is_some_and(|&l| l > 0) {
                                    c = [0, 1, 2].map(|m| c[m] + (scene.edge[m] as f32 - c[m]) * 0.62);
                                }
                                if let Some(&(g, d)) = haze.get(at) && g != NONE && d < far {
                                    let over = colour(g, i, j);
                                    c = [0, 1, 2].map(|m| c[m] * (1. - scene.haze) + over[m] * scene.haze);
                                }
                                for m in 0..3 {
                                    sum[m] += c[m];
                                }
                            }
                        }
                        let c = sum.map(|x| (x / few + 0.5) as u8);
                        out.copy_from_slice(&[c[2], c[1], c[0], 255]);
                    }
                }
            });
        }
    });
    // The finer spots were for the colours. One for each pixel is enough to find what is pressed, and takes a quarter of the memory.
    if fine > 1 {
        for n in 0..w * h {
            front[n] = front[(n / w * fw + n % w) * fine];
        }
        front.truncate(w * h);
        front.shrink_to_fit();
    }
    Picture { w, h, pixels, front, starts, camera: *camera }
}

fn solid(l: &Layer, placed: &[[f32; 4]], first: u32, front: &mut [(u32, f32)], w: usize, top: usize, rows: usize) {
    let (lo, hi) = (top as f32, (top + rows) as f32);
    for (f, face) in l.shape.model.faces.iter().enumerate() {
        let [a, b, c] = face.map(|p| placed[p as usize]);
        let (y0, y1) = (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1]));
        if y1 < lo || y0 >= hi || a[3] > 0. && b[3] > 0. && c[3] > 0. {
            continue;
        }
        if l.only.is_some_and(|o| l.tint.get(f) != Some(&o)) {
            continue;
        }
        let whole = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if whole.abs() < 1e-12 {
            continue;
        }
        let cut = a[3] > 0. || b[3] > 0. || c[3] > 0.;
        let id = first + f as u32;
        // Straight lines: how far away and how far before the cut, for each step across and down.
        let slope = |k: usize| {
            let (p, q) = (b[k] - a[k], c[k] - a[k]);
            ((p * (c[1] - a[1]) - q * (b[1] - a[1])) / whole, (q * (b[0] - a[0]) - p * (c[0] - a[0])) / whole)
        };
        let ((zx, zy), (sx, sy)) = (slope(2), slope(3));
        for y in (y0 - 0.5).ceil().max(lo) as usize..((y1 - 0.5).floor().min(hi - 1.) + 1.).max(0.) as usize {
            let v = y as f32 + 0.5;
            // Where this row goes into and out of the triangle.
            let (mut x0, mut x1) = (f32::MAX, f32::MIN);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                if (p[1] <= v) != (q[1] <= v) {
                    let x = p[0] + (v - p[1]) / (q[1] - p[1]) * (q[0] - p[0]);
                    (x0, x1) = (x0.min(x), x1.max(x));
                }
            }
            if x1 < 0. || x0 > w as f32 || x0 > x1 {
                continue;
            }
            let (from, to) = ((x0 - 0.5).ceil().max(0.) as usize, ((x1 - 0.5).ceil().max(0.) as usize).min(w));
            let row = (y - top) * w;
            for x in from..to {
                let u = x as f32 + 0.5 - a[0];
                if cut && a[3] + sx * u + sy * (v - a[1]) > 0. {
                    continue;
                }
                let z = a[2] + zx * u + zy * (v - a[1]);
                let p = &mut front[row + x];
                if z < p.1 {
                    *p = (id, z);
                }
            }
        }
    }
}

/// An edge, where nothing is in front of it.
#[allow(clippy::too_many_arguments)]
fn stroke(a: [f32; 4], b: [f32; 4], k: f32, fine: usize, front: &[(u32, f32)], out: &mut [u8], w: usize, top: usize, rows: usize) {
    let (lo, hi) = (top as f32 - 2., (top + rows) as f32 + 2.);
    if a[1].max(b[1]) < lo || a[1].min(b[1]) > hi || a[3] > 0. && b[3] > 0. {
        return;
    }
    let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil().clamp(1., 60_000.);
    let (mut s0, mut s1) = (0f32, steps);
    let dy = (b[1] - a[1]) / steps;
    if dy.abs() > 1e-6 {
        let (p, q) = ((lo - a[1]) / dy, (hi - a[1]) / dy);
        (s0, s1) = (s0.max(p.min(q).floor()), s1.min(p.max(q).ceil()));
    }
    // An edge lies on its faces, so it gets a little room, as much as a pixel or two is wide.
    let room = 2.5 / k;
    let mut i = s0;
    while i <= s1 {
        let t = i / steps;
        let [x, y, z, c] = [0, 1, 2, 3].map(|m| a[m] + (b[m] - a[m]) * t);
        i += 1.;
        if c > 0. {
            continue;
        }
        for (dx, dy) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.)].into_iter().take(if fine > 1 { 4 } else { 1 }) {
            let (x, y) = ((x + dx).floor(), (y + dy).floor() - top as f32);
            if x < 0. || y < 0. || x >= w as f32 || y >= rows as f32 {
                continue;
            }
            let at = y as usize * w + x as usize;
            if z <= front[at].1 + room {
                out[at] = 1;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn ground(c: [f32; 3], i: usize, j: usize, step: f32, z: f32, ink: [u8; 3], cam: &Camera, w: usize, h: usize) -> [f32; 3] {
    let (right, up, away) = cam.axes();
    if away[2].abs() < 0.09 {
        return c;
    }
    let mm = cam.high / h as f32;
    let p = add(cam.at, add(mul(right, (i as f32 - w as f32 / 2.) * mm), mul(up, (h as f32 / 2. - j as f32) * mm)));
    let p = add(p, mul(away, (z - p[2]) / away[2]));
    let near = |x: f32, s: f32| ((x / s + 0.5).floor() * s - x).abs();
    // Lines stay about a pixel wide, also when the ground is seen from the side.
    let line = |s: f32| {
        let wide = mm * 0.7 * h as f32 / 1000.;
        near(p[0], s) < wide / away[2].abs().max(0.3) || near(p[1], s) < wide / away[2].abs().max(0.3)
    };
    let far = len(sub(p, cam.at)) / cam.high;
    let k = if line(step * 10.) { 0.5 } else if line(step) { 0.22 } else { 0. } * (1.25 - far).clamp(0., 1.);
    [0, 1, 2].map(|m| c[m] + (ink[m] as f32 - c[m]) * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One flat triangle, seen from above in a picture that is wider than high.
    #[test]
    fn a_fine_picture_keeps_one_spot_for_each_pixel_and_still_finds_the_part() {
        let obj = b"v 0 0 0\nv 90 0 0\nv 0 60 0\nf 1 2 3\n";
        let shape = std::sync::Arc::new(crate::Shape::new(crate::read("a.obj", obj).unwrap()));
        let layers = [Layer::of(shape.clone())];
        let scene = Scene { layers: &layers, inks: &[], plain: [120, 150, 200], back: [255; 3], edge: [0; 3], open: [200, 90, 60], picked: &[], cut: None, edges: false, haze: 0.58, ground: None };
        let mut camera = Camera::around(shape.low, shape.high);
        (camera.turn, camera.tilt) = (0., 90.);
        let (w, h) = (320, 200);
        let p = draw(&scene, &camera, w, h, 2);
        assert_eq!(p.front.len(), w * h);
        assert!(p.front.capacity() < 2 * w * h, "{}", p.front.capacity());
        let mut found = 0;
        for y in 0..h {
            for x in 0..w {
                let white = p.pixels[(y * w + x) * 4..][..3] == [255; 3];
                // What is found at a pixel is what is seen there. A pixel at the rim is part white, and either answer is right.
                if p.at(x as f32 + 0.5, y as f32 + 0.5).is_some() {
                    assert!(!white, "{x} {y}");
                    found += 1;
                }
            }
        }
        let seen = p.pixels.chunks_exact(4).filter(|c| c[..3] != [255; 3]).count();
        assert!(found > 5000 && seen - found < 2 * (w + h), "{found} of {seen}");
    }
}
