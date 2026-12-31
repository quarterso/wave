//! Reads STEP (ISO 10303-21): the solids of a part or an assembly, as triangles that close.
//!
//! This is a reader for looking and measuring, and no geometry kernel: nothing is joined, cut or rounded here. Every edge
//! is cut into points once, and both faces beside it use the same ones, so the triangles of a solid meet without gaps.
//! What is not read is said: the faces that could not be drawn are counted.

pub mod boxes;
mod curve;
mod face;
mod file;
mod join;
pub mod mass;
mod surface;
mod tree;

use std::collections::HashMap;
use std::sync::Mutex;

use crate::vec::{D, ddot, dsub, f};
use crate::{Model, Size, fast};
use curve::Curve;
use file::{File, P};
pub use file::Frame;
pub use join::join;
pub use mass::{Assembly, Solid, Use, assembly};

/// Turns no larger than this between two points of a curve, in radians: 4 degrees.
const TURN: f64 = 0.07;

/// More triangles than this are not read.
const MOST_FACES: usize = 12_000_000;

/// What reading needs, kept for all faces.
struct Reader<'a> {
    file: &'a File<'a>,
    /// A curve may be this far from its points, in the unit of the file.
    fine: f64,
    angle: f64,
    edges: Mutex<HashMap<u32, Option<std::sync::Arc<Vec<D>>>>>,
}

pub struct Read {
    pub model: Model,
    /// Faces that could not be drawn.
    pub missing: usize,
    pub faces: usize,
    /// Solids whose faces look inward in the file. In the model they are turned round.
    pub turned: usize,
}

pub fn read(text: &str) -> Result<Read, String> {
    read_file(&parsed(text)?)
}

/// The picture and the uses of the parts, from one reading of the file: a large one is not held parsed twice. Each answer
/// is the one that [`read`] and [`assembly`] give.
pub fn both(text: &str) -> (Result<Read, String>, Result<Assembly, String>) {
    match parsed(text) {
        Ok(file) => (read_file(&file), mass::assembly_of(&file)),
        Err(e) => (Err(e.clone()), Err(e)),
    }
}

fn parsed(text: &str) -> Result<File<'_>, String> {
    // The standard ends every file with this line. Without it bodies may be missing, and what is left still reads as a part.
    if !text.rfind("ENDSEC").is_some_and(|at| text[at..].contains("END-ISO-10303-21")) {
        return Err("It ends early: its last line, END-ISO-10303-21, is not there, so parts of it may be missing. Export it again.".into());
    }
    File::parse(text)
}

fn read_file(file: &File) -> Result<Read, String> {
    let places = tree::bodies(file)?;
    if places.is_empty() {
        return Err("There is no solid or surface in it.".into());
    }
    let size = if places.iter().all(|b| b.sure) { Size::Said } else { Size::Assumed };
    let mut out = Read { model: Model { size, ..Model::default() }, missing: 0, faces: 0, turned: 0 };
    // A screw in a machine needs no more detail than the machine shows.
    let whole = {
        let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
        for b in &places {
            for p in corners(file, b.item) {
                let p = b.place.put(p.map(|x| x * b.unit));
                (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
            }
        }
        if lo[0] <= hi[0] { ddot(dsub(hi, lo), dsub(hi, lo)).sqrt() } else { 0. }
    };
    // Each solid is worked out once, also when an assembly has it many times.
    let mut known: HashMap<u32, std::sync::Arc<(Vec<D>, Vec<[u32; 3]>)>> = HashMap::new();
    for b in &places {
        let solid = match known.get(&b.item) {
            Some(s) => s.clone(),
            None => {
                let (points, faces, missing, all, turned) = solid(file, b.item, b.unit, b.angle, whole);
                out.missing += missing;
                out.turned += usize::from(turned);
                out.faces += all;
                let s = std::sync::Arc::new((points, faces));
                known.insert(b.item, s.clone());
                s
            }
        };
        if solid.1.is_empty() {
            continue;
        }
        let points: Vec<_> = solid.0.iter().map(|&p| f(b.place.put(p.map(|x| x * b.unit)))).collect();
        out.model.push(b.name.clone(), b.colour, &points, &solid.1);
        if out.model.faces.len() > MOST_FACES {
            return Err("It has more faces than fit.".into());
        }
    }
    if out.model.faces.is_empty() {
        return Err(format!("None of its {} faces could be drawn.", out.faces));
    }
    Ok(out)
}

/// The faces of a solid or a surface, with whether each is turned around.
fn faces_of(file: &File, item: u32, turned: bool, deep: usize, out: &mut Vec<(u32, bool)>) {
    walk(file, item, turned, deep, out, &mut fast::Set::default());
}

/// Each shell, solid and face is opened once for each way round, so a file whose shells name themselves or each other
/// ends: the walk is never longer than the file (audit: a STEP file under 1 KB made 10^16 calls). A shell that names one
/// face 200,000 times has it once: each copy was cut into triangles and kept (hunt of 23 December).
fn walk(file: &File, item: u32, turned: bool, deep: usize, out: &mut Vec<(u32, bool)>, seen: &mut fast::Set<(u32, bool)>) {
    if deep > 8 {
        return;
    }
    let Some((name, p)) = file.one(item) else { return };
    if !seen.insert((item, turned)) {
        return;
    }
    match name {
        "ADVANCED_FACE" | "FACE_SURFACE" => out.push((item, turned)),
        "ORIENTED_FACE" => {
            if let Some(f) = p.get(2).and_then(P::id) {
                walk(file, f, turned ^ !p.get(3).is_none_or(P::yes), deep + 1, out, seen);
            }
        }
        "ORIENTED_CLOSED_SHELL" | "ORIENTED_OPEN_SHELL" => {
            if let Some(f) = p.get(2).and_then(P::id) {
                walk(file, f, turned ^ !p.get(3).is_none_or(P::yes), deep + 1, out, seen);
            }
        }
        // A solid, its shells and its hollows; a surface model; a shell with its faces.
        _ => p.iter().skip(1).for_each(|x| match x {
            P::Ref(i) => walk(file, *i, turned, deep + 1, out, seen),
            P::List(l) => l.iter().filter_map(P::id).for_each(|i| walk(file, i, turned, deep + 1, out, seen)),
            _ => {}
        }),
    }
}

/// The corners of a solid.
fn corners(file: &File, item: u32) -> Vec<D> {
    let mut faces = vec![];
    faces_of(file, item, false, 0, &mut faces);
    let mut seen = fast::Set::default();
    faces.iter().flat_map(|(f, _)| face::edges(file, *f)).filter(|e| seen.insert(*e)).filter_map(|e| file.one(e)).flat_map(|(_, p)| [1, 2].map(|v| p.get(v).and_then(P::id).and_then(|v| file.vertex(v)))).flatten().collect()
}

/// Its points and triangles, how many of its faces could not be cut, how many it has, and whether it was inside out.
fn solid(file: &File, item: u32, unit: f64, angle: f64, whole: f64) -> (Vec<D>, Vec<[u32; 3]>, usize, usize, bool) {
    let mut faces = vec![];
    faces_of(file, item, false, 0, &mut faces);
    let mut reader = Reader { file, fine: 0., angle, edges: Mutex::new(HashMap::new()) };
    // Its size, from the corners of its faces, says how fine it has to be.
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in corners(file, item) {
        (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
    }
    let across = if lo[0] <= hi[0] { ddot(dsub(hi, lo), dsub(hi, lo)).sqrt() } else { 0. };
    // A single part is measured, so a thin rod in it must not lose its roundness to its length. An assembly is looked at.
    let close = if faces.len() < 400 && across * unit >= whole * 0.99 { 0.2 } else { 1. };
    reader.fine = (across * 2.5e-5).max(whole * 1.5e-5 / unit).max(1e-4 / unit) * close;
    let reader = &reader;
    let cores = std::thread::available_parallelism().map_or(4, |n| n.get()).min(12).min(faces.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Points and triangles are counted while the faces are cut, and past the limit no more are cut. Many faces on one
    // sphere were all kept first and counted after (hunt of 23 December).
    let kept = std::sync::atomic::AtomicUsize::new(0);
    let mut made: Vec<(usize, Option<(Vec<D>, Vec<[u32; 3]>)>)> = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..cores).map(|_| s.spawn(|| {
            let mut out = vec![];
            loop {
                if kept.load(std::sync::atomic::Ordering::Relaxed) > MOST_FACES {
                    break out;
                }
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(&(f, turned)) = faces.get(i) else { break out };
                // A file can hold anything, and one odd face must not take the others with it.
                let one = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| face::mesh(reader, f, turned))).ok().flatten();
                if let Some((p, t)) = &one {
                    kept.fetch_add(p.len().max(t.len()), std::sync::atomic::Ordering::Relaxed);
                }
                out.push((i, one));
            }
        })).collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap_or_default()).collect()
    });
    made.sort_by_key(|m| m.0);
    // The faces that were not cut, because the limit was passed, are not there.
    let (mut points, mut out, mut missing) = (vec![], vec![], faces.len() - made.len());
    for (_, m) in made {
        match m {
            Some((p, t)) => {
                let at = points.len() as u32;
                points.extend(p);
                out.extend(t.iter().map(|t| t.map(|i| i + at)));
            }
            None => missing += 1,
        }
    }
    // A solid that is inside out has all its faces the wrong way.
    let mid = [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.);
    let v: f64 = out.iter().map(|t: &[u32; 3]| { let [a, b, c] = t.map(|i| dsub(points[i as usize], mid)); ddot(a, crate::vec::dcross(b, c)) }).sum();
    let turned = v < 0. && missing == 0;
    if turned {
        out.iter_mut().for_each(|t| t.swap(1, 2));
    }
    (points, out, missing, faces.len(), turned)
}

impl Reader<'_> {
    /// The points of an edge, from its first corner to its last. The same ones for every face that has it.
    fn edge(&self, id: u32) -> Option<std::sync::Arc<Vec<D>>> {
        if let Some(e) = self.edges.lock().ok()?.get(&id) {
            return e.clone();
        }
        let made = self.cut(id).map(std::sync::Arc::new);
        self.edges.lock().ok()?.entry(id).or_insert(made).clone()
    }

    fn cut(&self, id: u32) -> Option<Vec<D>> {
        let (_, p) = self.file.one(id).filter(|e| e.0 == "EDGE_CURVE")?;
        let (a, b) = (self.file.vertex(p.get(1)?.id()?)?, self.file.vertex(p.get(2)?.id()?)?);
        let along = p.get(4).is_none_or(P::yes);
        let same = p.get(1)?.id() == p.get(2)?.id() || ddot(dsub(a, b), dsub(a, b)).sqrt() < self.fine * 1e-2;
        let Some(c) = Curve::read(self.file, p.get(3)?.id()?, 0) else { return (!same).then(|| vec![a, b]) };
        let mut out = c.between(a, b, same, along, self.fine);
        // The corners themselves, so that all edges that meet there meet.
        let n = out.len();
        (out[0], out[n - 1]) = (a, b);
        Some(out)
    }
}

/// Why the bodies that `read` gives may not be all that the file holds: lines that are named and not there, solids of a
/// kind that is not read, uses of a part with no shape, and solids that no body shows. Empty when nothing of this is
/// seen. For a check that would pass on a part that is left out.
pub fn left_out(text: &str) -> Result<Vec<String>, String> {
    let file = File::parse(text)?;
    let mut out: Vec<String> = vec![];
    let mut refs = vec![];
    file.all.values().flatten().for_each(|e| e.1.iter().for_each(|p| p.refs(&mut refs)));
    refs.sort_unstable();
    refs.dedup();
    let gone: Vec<String> = refs.iter().filter(|i| !file.all.contains_key(i)).map(|i| format!("#{i}")).collect();
    if !gone.is_empty() {
        out.push(format!("{} line(s) are named and are not in the file: {}", gone.len(), gone.iter().take(6).cloned().collect::<Vec<_>>().join(", ")));
    }
    for name in file.named.keys() {
        let solid = (name.contains("SOLID") && !name.ends_with("SOLID_ANGLE_UNIT") && !tree::SOLIDS.contains(name)) || *name == "TESSELLATED_SHELL" || matches!(*name, "BOOLEAN_RESULT" | "BLOCK" | "SPHERE" | "TORUS" | "RIGHT_CIRCULAR_CYLINDER" | "RIGHT_CIRCULAR_CONE");
        if solid {
            out.push(format!("it holds {name}, a kind of shape that is not read here"));
        }
    }
    let (shown, dropped) = tree::counted(&file)?;
    let items: fast::Set<u32> = shown.iter().map(|b| b.item).collect();
    for kind in &tree::SOLIDS[..5] {
        for (i, _) in file.each(kind) {
            if !items.contains(&i) {
                out.push(format!("the solid or surface #{i} is in no body"));
            }
        }
    }
    // A walk of its own, use by use.
    match assembly(text) {
        Err(e) => out.push(e),
        Ok(a) => {
            let uses: usize = a.uses.iter().map(|u| u.solids.len()).sum();
            for u in a.uses.iter().filter(|u| !u.doubt.is_empty()) {
                out.push(format!("{}: {}", u.path.join(" / "), u.doubt.join("; ")));
            }
            // The walk use by use also counts those that stand at one place; fewer bodies than that means one is missing.
            if shown.len() > uses || uses > shown.len() + dropped {
                out.push(format!("the assembly holds {uses} solids and {} bodies were read", shown.len()));
            }
        }
    }
    out.truncate(12);
    Ok(out)
}

/// How many times a solid stands again at the very place where it is already, and is one body to `read`. It may be
/// one part named twice by the file, or two parts put one on the other.
pub fn identical(text: &str) -> Result<usize, String> {
    Ok(tree::counted(&File::parse(text)?)?.1)
}

/// What each face of the solids was read as: its number, its kind of surface, and its area, or none when it could
/// not be drawn, and how many pieces of its edges are not there. To hold it against another program, face by face.
pub fn faces(text: &str) -> Result<Vec<(u32, String, Option<f64>, usize)>, String> {
    let file = File::parse(text)?;
    let all = tree::bodies(&file)?;
    let b = all.first().ok_or("There is no solid in it.")?;
    let (mut faces, mut seen) = (vec![], std::collections::HashSet::new());
    all.iter().filter(|b| seen.insert(b.item)).for_each(|b| faces_of(&file, b.item, false, 0, &mut faces));
    let reader = Reader { file: &file, fine: 1e-4 / b.unit, angle: b.angle, edges: Mutex::new(HashMap::new()) };
    Ok(faces.iter().map(|&(f_, turned)| {
        let kind = file.one(f_).and_then(|(_, p)| file.all.get(&p.get(2)?.id()?)).map_or(String::new(), |e| e.iter().map(|x| x.0).find(|n| n.ends_with("SURFACE") || n.ends_with("KNOTS") || *n == "PLANE" || n.starts_with("SURFACE")).unwrap_or("?").to_string());
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| face::mesh(&reader, f_, turned))).ok().flatten();
        // Every piece between two points of an edge has to be the side of a triangle, or the next face does not meet it.
        let key = |p: D| f(p.map(|x| x * b.unit)).map(|x| (x + 0.).to_bits());
        let mut sides = std::collections::HashSet::new();
        if let Some((p, t)) = &made {
            t.iter().for_each(|t| (0..3).for_each(|i| { let (a, b) = (key(p[t[i] as usize]), key(p[t[(i + 1) % 3] as usize])); sides.insert((a.min(b), a.max(b))); }));
        }
        let gone = face::edges(&file, f_).iter().filter_map(|e| reader.edge(*e)).flat_map(|e| e.windows(2).map(|w| (key(w[0]), key(w[1]))).collect::<Vec<_>>()).filter(|(a, b)| a != b && !sides.contains(&(*a.min(b), *a.max(b)))).count();
        // And every other side has a triangle on both sides of it.
        let gone = gone + {
            let mut count: HashMap<_, usize> = HashMap::new();
            if let Some((p, t)) = &made {
                t.iter().map(|t| t.map(|i| key(p[i as usize]))).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).for_each(|t| (0..3).for_each(|i| { let (a, b) = (t[i], t[(i + 1) % 3]); *count.entry((a.min(b), a.max(b))).or_default() += 1; }));
            }
            face::edges(&file, f_).iter().filter_map(|e| reader.edge(*e)).for_each(|e| e.windows(2).for_each(|w| { let (a, b) = (key(w[0]), key(w[1])); count.remove(&(a.min(b), a.max(b))); }));
            count.values().filter(|n| *n % 2 == 1).count()
        };
        let area = made.map(|(p, t)| t.iter().map(|t| { let [a, b, c] = t.map(|i| p[i as usize]); let n = crate::vec::dcross(dsub(b, a), dsub(c, a)); ddot(n, n).sqrt() / 2. }).sum::<f64>() * b.unit * b.unit);
        (f_, kind, area, gone)
    }).collect())
}
