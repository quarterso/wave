//! Parts in three dimensions, for every Quarter app. A part is read from a file or made from a few numbers, then
//! measured, compared with an older version, and drawn. Nothing here needs a window or a graphics card: the picture is
//! worked out on all cores, so it is the same on every system and can be tested.
//!
//! A mesh is only what a file says: flat triangles. A hole is found by fitting a cylinder to them, and what is said
//! about one is as exact as the triangles are.

pub mod compare;
pub mod draw;
pub mod fast;
pub mod make;
pub mod measure;
pub mod read;
pub mod step;
pub mod vec;

use std::ops::Range;

pub use compare::{Difference, compare};
pub use draw::{Camera, Cut, Layer, Picture, Scene, draw};
pub use measure::{Between, Form, Hole, Surface, between, each_hole, holes, holes_and_rounds, rounds, surface};
pub use read::{read, read_step, reads};
use vec::{V, add, cross, dot, len, mul, sub, unit};

/// Faces that belong together: a part of an assembly, or a part of a rocket.
#[derive(Clone, Debug, PartialEq)]
pub struct Body {
    pub name: String,
    pub colour: Option<[u8; 3]>,
    pub faces: Range<usize>,
}

/// What parts are made of, its density in g/cm³, and where that was read (our own notes, not part of this tree). Only what
/// somebody has read at a source is in here. For anything else the person types the density.
pub const MATERIALS: [(&str, f64, &str); 5] = [
    ("Aluminum 6061", 2.70, "ASM data sheet MA6061T6"),
    ("Aluminum 7075", 2.81, "ASM data sheet MA7075T6"),
    ("Aluminum 5052", 2.68, "ASM data sheet for 5052-H32"),
    ("Steel", 7.85, "ArcelorMittal Orange Book, 7850 kg/m³ for sections"),
    ("Stainless steel 304", 8.00, "ASM data sheet for type 304"),
];

/// Where the size of a model comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    /// The file says its unit. Everything is in millimetres here.
    Said,
    /// The file has no unit (STL, OBJ, or a STEP file that leaves it out), and is taken for millimetres, as is usual.
    Assumed,
}

/// Triangles, in millimetres.
#[derive(Clone, Debug)]
pub struct Model {
    pub points: Vec<V>,
    pub faces: Vec<[u32; 3]>,
    pub bodies: Vec<Body>,
    pub size: Size,
    /// Faces of the file that could not be drawn.
    pub missing: usize,
}

impl Default for Model {
    fn default() -> Model {
        Model { points: vec![], faces: vec![], bodies: vec![], size: Size::Said, missing: 0 }
    }
}

impl Model {
    /// One body more, with its own points.
    pub fn push(&mut self, name: impl Into<String>, colour: Option<[u8; 3]>, points: &[V], faces: &[[u32; 3]]) {
        let (at, from) = (self.points.len() as u32, self.faces.len());
        self.points.extend_from_slice(points);
        self.faces.extend(faces.iter().map(|f| f.map(|i| i + at)));
        self.bodies.push(Body { name: name.into(), colour, faces: from..self.faces.len() });
    }

    /// Corners that lie on the same spot become one, and faces without area go. Files write every triangle on its own.
    pub fn weld(&mut self) {
        let mut seen: fast::Map<[u32; 3], u32> = fast::map(self.points.len() / 4);
        let mut points = Vec::with_capacity(self.points.len() / 4);
        // -0 and 0 are one place.
        let to: Vec<u32> = self.points.iter().map(|p| *seen.entry(p.map(|x| (x + 0.).to_bits())).or_insert_with(|| {
            points.push(*p);
            points.len() as u32 - 1
        })).collect();
        self.points = points;
        let (mut faces, mut bodies) = (Vec::with_capacity(self.faces.len()), Vec::new());
        for b in &self.bodies {
            let from = faces.len();
            faces.extend(self.faces[b.faces.clone()].iter().map(|f| f.map(|i| to[i as usize])).filter(|f| f[0] != f[1] && f[1] != f[2] && f[2] != f[0]));
            bodies.push(Body { faces: from..faces.len(), ..b.clone() });
        }
        (self.faces, self.bodies) = (faces, bodies);
    }

    pub fn corners(&self, f: usize) -> [V; 3] {
        self.faces[f].map(|i| self.points[i as usize])
    }
}

/// An edge of the mesh that a person sees as an edge: the faces beside it meet at an angle, or there is only one.
#[derive(Clone, Copy, Debug)]
pub struct Edge {
    pub a: V,
    pub b: V,
    pub open: bool,
}

/// A model with what drawing and measuring need: which way every face looks, what lies beside it, and the edges.
#[derive(Debug, Default)]
pub struct Shape {
    pub model: Model,
    pub normals: Vec<V>,
    /// The normal at each corner, round over a curve and sharp at an edge.
    pub round: Vec<[V; 3]>,
    /// The face on the other side of each edge of a face: 0-1, 1-2, 2-0. `NONE` when there is none, or more than one.
    pub beside: Vec<[u32; 3]>,
    pub edges: Vec<Edge>,
    pub low: V,
    pub high: V,
    /// Edges with a gap beside them. None in a part that can be printed or cut.
    pub loose: usize,
    /// For each body, whether it has such edges.
    pub gaps: Vec<bool>,
}

pub const NONE: u32 = u32::MAX;
/// Faces that meet at less than this are one curve to the eye.
const CREASE: f32 = 0.82;

impl Shape {
    pub fn new(mut model: Model) -> Shape {
        model.weld();
        let n = model.faces.len();
        let normals: Vec<V> = (0..n).map(|f| { let [a, b, c] = model.corners(f); unit(cross(sub(b, a), sub(c, a))) }).collect();
        let mut sides: fast::Map<(u32, u32), (u32, u32, u32)> = fast::map(n * 3 / 2);
        for (i, f) in model.faces.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                let e = sides.entry((a.min(b), a.max(b))).or_insert((NONE, NONE, 0));
                match e.2 {
                    0 => e.0 = i as u32,
                    1 => e.1 = i as u32,
                    _ => {}
                }
                e.2 += 1;
            }
        }
        let mut beside = vec![[NONE; 3]; n];
        for (i, f) in model.faces.iter().enumerate() {
            for k in 0..3 {
                let (a, b) = (f[k], f[(k + 1) % 3]);
                let e = sides[&(a.min(b), a.max(b))];
                if e.2 == 2 {
                    beside[i][k] = if e.0 == i as u32 { e.1 } else { e.0 };
                }
            }
        }
        let (mut edges, mut loose, mut gaps) = (vec![], 0, vec![false; model.bodies.len()]);
        for (&(a, b), &(f, g, count)) in &sides {
            // Four faces at one edge are two solids that touch there. Each of them is closed.
            let open = count % 2 == 1;
            loose += open as usize;
            if open {
                // Bodies stand in the order of their faces.
                let b = model.bodies.partition_point(|b| b.faces.end <= f as usize);
                if let Some(g) = gaps.get_mut(b) {
                    *g = true;
                }
            }
            if count != 2 || dot(normals[f as usize], normals[g as usize]) < CREASE {
                edges.push(Edge { a: model.points[a as usize], b: model.points[b as usize], open });
            }
        }
        // The faces around each corner, to round the normals of a curve.
        let mut start = vec![0u32; model.points.len() + 1];
        for f in &model.faces {
            for &i in f {
                start[i as usize + 1] += 1;
            }
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let (mut at, mut round_it) = (start.clone(), vec![0u32; n * 3]);
        for (i, f) in model.faces.iter().enumerate() {
            for &p in f {
                round_it[at[p as usize] as usize] = i as u32;
                at[p as usize] += 1;
            }
        }
        let wide: Vec<f32> = (0..n).map(|f| { let [a, b, c] = model.corners(f); len(cross(sub(b, a), sub(c, a))) }).collect();
        let round = model.faces.iter().enumerate().map(|(i, f)| f.map(|p| {
            let near = &round_it[start[p as usize] as usize..start[p as usize + 1] as usize];
            let s = near.iter().filter(|&&g| dot(normals[g as usize], normals[i]) > CREASE).fold([0.; 3], |s, &g| add(s, mul(normals[g as usize], wide[g as usize])));
            if s == [0.; 3] { normals[i] } else { unit(s) }
        })).collect();
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &model.points {
            for k in 0..3 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
        if model.points.is_empty() {
            (low, high) = ([0.; 3], [0.; 3]);
        }
        Shape { model, normals, round, beside, edges, low, high, loose, gaps }
    }

    /// From corner to corner of the box around it.
    pub fn across(&self) -> f32 {
        len(sub(self.high, self.low))
    }

    pub fn sides(&self) -> V {
        sub(self.high, self.low)
    }

    pub fn body_of(&self, face: usize) -> Option<usize> {
        self.model.bodies.iter().position(|b| b.faces.contains(&face))
    }
}
