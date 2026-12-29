//! The uses of the parts of an assembly, for a roll-up of its mass: every use of every part, where the file puts it, what
//! its solids hold, and a density where the file gives one.
//!
//! Nothing is taken for granted. A use with no shape, a place that is not a turn and a move, a solid that does not close,
//! or faces that could not be read are said, use by use, and such a use is not counted. A part that is used three times
//! is three uses, each at its own place.

use std::collections::{HashMap, HashSet};

use super::file::{File, Frame, P};
use super::tree::{REPS, SOLIDS, units, short, words};
use crate::vec::{D, dcross, ddot, dsub};
use crate::{Model, Shape};

/// What one solid holds, in millimetres, about its own centre of volume, in the axes it is written in.
#[derive(Clone, Debug)]
pub struct Solid {
    /// mm³.
    pub volume: f64,
    /// mm.
    pub centre: D,
    /// ∫ r rᵀ dV about the centre, in mm⁵. Times a density in kg/mm³ it is in kg·mm².
    pub second: [[f64; 3]; 3],
    /// Why its numbers cannot be used, when they cannot.
    pub doubt: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Use {
    /// From the top of the assembly down to this use: each product by its name, with its number when its assembly has
    /// it more than once.
    pub path: Vec<String>,
    /// The name of the part.
    pub part: String,
    /// Its solids, each with where it stands in the assembly: a turn and a move, in millimetres.
    pub solids: Vec<(usize, Frame)>,
    /// Why this use cannot be counted. Empty when it can.
    pub doubt: Vec<String>,
    /// The density that the file gives for the part, in kg/m³, with where it says it. An error when it gives one that
    /// cannot be used.
    pub density: Option<Result<(f64, String), String>>,
    /// The product definition of the part, by its #id: two products may have one name.
    pub product: u32,
    /// The assemblies above it, from the top: each product definition by its #id, with its own name.
    pub above: Vec<(u32, String)>,
}

pub struct Assembly {
    pub uses: Vec<Use>,
    pub solids: Vec<Solid>,
    /// What holds for the whole file.
    pub notes: Vec<String>,
}

/// More uses than this are refused, and not cut short: a total over part of an assembly is not its total.
pub const MOST: usize = 100_000;
/// More solids than this in all uses together are refused. Twice `MOST`, so that many uses of one solid are still
/// refused for their number.
const MOST_PLACED: usize = 2 * MOST;
/// The doubts that are kept for one use. One is enough to leave it out, and every part under an assembly gets its doubts:
/// 10,000 of them over 10,000 parts were 10^8 strings.
const MOST_SAID: usize = 10;

fn tell(doubt: &mut Vec<String>, why: String) {
    if doubt.len() < MOST_SAID && !doubt.contains(&why) {
        doubt.push(why);
    }
}

/// How many steps the walk may take, as in tree.rs: a file whose parts hold themselves ends.
const STEPS: usize = 1_000_000;

/// The uses of the parts of a STEP file, with what each solid holds. A file that is cut, or that cannot be read as an
/// assembly at all, is refused.
pub fn assembly(text: &str) -> Result<Assembly, String> {
    assembly_of(&super::parsed(text)?)
}

/// [`assembly`] of a file that is parsed already.
pub(super) fn assembly_of(file: &File) -> Result<Assembly, String> {
    let (mut uses, mut notes, found) = walk(file)?;
    if uses.is_empty() {
        return Err("There is no part in it.".into());
    }
    // How large the whole is, for how fine each solid is cut, as the reader does.
    let mut corners: HashMap<u32, Vec<D>> = HashMap::new();
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for u in &uses {
        for (k, place) in &u.solids {
            let (item, unit, _) = found[*k];
            for p in corners.entry(item).or_insert_with(|| super::corners(file, item)).iter() {
                let p = place.put(p.map(|x| x * unit));
                (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
            }
        }
    }
    let whole = if lo[0] <= hi[0] { ddot(dsub(hi, lo), dsub(hi, lo)).sqrt() } else { 0. };
    // The unit is the file's word: one that says inch and means millimetres is 25.4³ times too heavy, so it is told.
    let mut said: Vec<f64> = vec![];
    for &(_, unit, _) in &found {
        if (unit - 1.).abs() > 1e-9 && !said.iter().any(|u| (u / unit - 1.).abs() < 1e-9) {
            said.push(unit);
            notes.push(format!("One unit of length in the file is {} mm, as the file says, and it is read so. A file that says one unit and means another gives a mass that is wrong by the cube of it.", (unit * 1e6).round() / 1e6));
        }
    }
    let solids: Vec<Solid> = found.iter().map(|&(item, unit, angle)| measure(file, item, unit, angle, whole)).collect();
    for u in &mut uses {
        let mut seen = HashSet::new();
        for (k, _) in &u.solids {
            if let Some(d) = &solids[*k].doubt
                && seen.insert(*k)
            {
                tell(&mut u.doubt, d.clone());
            }
        }
    }
    Ok(Assembly { uses, solids, notes })
}

/// A solid cut into triangles once, and its volume, centre and second moments worked from them.
fn measure(file: &File, item: u32, unit: f64, angle: f64, whole: f64) -> Solid {
    let (points, faces, missing, all, _) = super::solid(file, item, unit, angle, whole);
    let points: Vec<D> = points.iter().map(|p| p.map(|x| x * unit)).collect();
    let mut doubt = None;
    if all == 0 {
        doubt = Some(format!("its solid #{item} has no faces"));
    } else if missing > 0 {
        doubt = Some(format!("{missing} of the {all} faces of its solid #{item} could not be read"));
    }
    // Closed or not is told by the same test as on the part page: every edge with a face on both sides.
    let mut m = Model::default();
    m.push("", None, &points.iter().map(|p| crate::vec::f(*p)).collect::<Vec<_>>(), &faces);
    let s = Shape::new(m);
    let w = crate::measure::Whole::of(&s);
    if doubt.is_none() && (w.volume.is_none() || w.open > 0) {
        doubt = Some(format!("its solid #{item} is not closed: {} of its edges have a face on one side only", s.loose));
    }
    // About the middle of its box, for the small digits.
    let (mut lo, mut hi) = ([f64::MAX; 3], [f64::MIN; 3]);
    for p in &points {
        (0..3).for_each(|k| (lo[k], hi[k]) = (lo[k].min(p[k]), hi[k].max(p[k])));
    }
    let mid = if points.is_empty() { [0.; 3] } else { [0, 1, 2].map(|k| (lo[k] + hi[k]) / 2.) };
    let (mut v, mut first, mut sq) = (0., [0.; 3], [[0.; 3]; 3]);
    for t in &faces {
        let [a, b, c] = t.map(|i| dsub(points[i as usize], mid));
        let d = ddot(a, dcross(b, c)) / 6.;
        v += d;
        for i in 0..3 {
            first[i] += d * (a[i] + b[i] + c[i]) / 4.;
            for j in 0..3 {
                sq[i][j] += d / 20. * (2. * (a[i] * a[j] + b[i] * b[j] + c[i] * c[j]) + a[i] * b[j] + a[j] * b[i] + a[i] * c[j] + a[j] * c[i] + b[i] * c[j] + b[j] * c[i]);
            }
        }
    }
    if doubt.is_none() && !(v.is_finite() && v > 0.) {
        doubt = Some(format!("its solid #{item} holds no volume"));
    }
    if v <= 0. || !v.is_finite() {
        return Solid { volume: 0., centre: mid, second: [[0.; 3]; 3], doubt };
    }
    let c = first.map(|x| x / v);
    let second = [0, 1, 2].map(|i| [0, 1, 2].map(|j| sq[i][j] - v * c[i] * c[j]));
    Solid { volume: v, centre: [0, 1, 2].map(|k| c[k] + mid[k]), second, doubt }
}

/// A direction as the file writes it: three numbers, not all 0.
fn direction(file: &File, id: u32) -> Result<D, String> {
    let v = file.part(id, "DIRECTION").ok_or_else(|| format!("#{id} is not a DIRECTION"))?.get(1).map(P::nums).unwrap_or_default();
    if v.len() != 3 || !v.iter().all(|x| x.is_finite()) {
        return Err(format!("the direction #{id} does not have three numbers"));
    }
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l < 1e-12 {
        return Err(format!("the direction #{id} has no length, so it does not say how the part is turned"));
    }
    Ok([v[0] / l, v[1] / l, v[2] / l])
}

/// A place: a turn and a move, with the move in millimetres. Only what is a turn and a move is taken: a place that scales
/// or mirrors, or one whose directions say nothing, is refused with its reason.
fn place(file: &File, id: u32, unit: f64) -> Result<Frame, String> {
    let (name, p) = file.one(id).ok_or_else(|| format!("the place #{id} is not in the file"))?;
    let point = |i: Option<&P>| i.and_then(P::id).and_then(|i| file.point(i)).ok_or_else(|| format!("the place #{id} has no point that can be read"));
    let way = |i: Option<&P>| match i {
        Some(P::Ref(r)) => direction(file, *r).map(Some),
        Some(P::None) | None => Ok(None),
        Some(_) => Err(format!("the place #{id} has a direction that is not a DIRECTION")),
    };
    match name {
        "AXIS2_PLACEMENT_3D" if file.all.get(&id).is_some_and(|e| e.len() == 1) => {
            let at = point(p.get(1))?;
            let (z, x) = (way(p.get(2))?.unwrap_or([0., 0., 1.]), way(p.get(3))?);
            // ISO 10303-42: the x direction is turned to stand at right angles to the axis. Along the axis it says nothing.
            if let Some(x) = x
                && ddot(dcross(z, x), dcross(z, x)) < 1e-12
            {
                return Err(format!("the place #{id} has its x direction along its axis, so it does not say how the part is turned"));
            }
            Ok(Frame::new(at.map(|v| v * unit), z, x))
        }
        "CARTESIAN_TRANSFORMATION_OPERATOR_3D" if file.all.get(&id).is_some_and(|e| e.len() == 1) => {
            // name, [name of the transformation,] description, axis1, axis2, local_origin, scale, axis3: found by what each is.
            let at = p.iter().position(|v| v.id().is_some_and(|i| file.point(i).is_some())).ok_or_else(|| format!("the transform #{id} has no origin that can be read"))?;
            let dirs: Vec<Option<D>> = p[..at].iter().rev().take(2).collect::<Vec<_>>().into_iter().rev().map(|v| way(Some(v))).collect::<Result<_, _>>()?;
            let (a1, a2) = (dirs.first().copied().flatten(), dirs.get(1).copied().flatten());
            let scale = match p.get(at + 1) {
                Some(P::None) | None => 1.,
                Some(v) => v.num().filter(|s| s.is_finite()).ok_or_else(|| format!("the transform #{id} has a scale that is not a number"))?,
            };
            if (scale - 1.).abs() > 1e-9 {
                return Err(format!("the transform #{id} scales the part by {scale}, and only a turn and a move are taken: its size in the assembly is not its size in the file"));
            }
            let z = way(p.get(at + 2))?.unwrap_or([0., 0., 1.]);
            // ISO 10303-42, base_axis: x from axis1 at right angles to z, y from axis2 at right angles to both.
            let x0 = a1.unwrap_or(if z[0].abs() < 0.9 { [1., 0., 0.] } else { [0., 1., 0.] });
            let x = dsub(x0, z.map(|c| c * ddot(x0, z)));
            if ddot(x, x) < 1e-12 {
                return Err(format!("the transform #{id} has its first axis along its third, so it does not say how the part is turned"));
            }
            let f = Frame::new(at_point(file, &p[at])?.map(|v| v * unit), z, Some(x));
            if let Some(y) = a2 {
                let y = dsub(dsub(y, z.map(|c| c * ddot(y, z))), f.x.map(|c| c * ddot(y, f.x)));
                if ddot(y, y) < 1e-12 {
                    return Err(format!("the transform #{id} has its second axis along another, so it does not say how the part is turned"));
                }
                if ddot(y, f.y) < 0. {
                    return Err(format!("the transform #{id} mirrors the part, and only a turn and a move are taken"));
                }
            }
            Ok(f)
        }
        _ if file.all.get(&id).is_some_and(|e| e.len() > 1) => Err(format!("the place #{id} is an entity of several kinds ({}), and only a plain AXIS2_PLACEMENT_3D or CARTESIAN_TRANSFORMATION_OPERATOR_3D is read", short(file.all[&id].iter().map(|e| e.0).collect::<Vec<_>>().join(", ")))),
        _ => Err(format!("the place #{id} is a {}, and a place in space is read from an AXIS2_PLACEMENT_3D or a CARTESIAN_TRANSFORMATION_OPERATOR_3D", short(name.to_string()))),
    }
}

fn at_point(file: &File, v: &P) -> Result<D, String> {
    v.id().and_then(|i| file.point(i)).ok_or_else(|| "a point that cannot be read".to_string())
}

/// A unit of mass or of length, by what one of it is in kg or in m.
pub(super) fn named(file: &File, id: u32, deep: usize) -> Option<(bool, f64)> {
    if deep > 4 {
        return None;
    }
    let mass = if file.part(id, "MASS_UNIT").is_some() { true } else if file.part(id, "LENGTH_UNIT").is_some() { false } else { return None };
    if let Some(p) = file.part(id, "SI_UNIT") {
        let prefix = match p.first() {
            Some(P::Word(w)) => match *w {
                "KILO" => 1e3,
                "HECTO" => 1e2,
                "DECA" => 1e1,
                "DECI" => 1e-1,
                "CENTI" => 1e-2,
                "MILLI" => 1e-3,
                "MICRO" => 1e-6,
                "NANO" => 1e-9,
                _ => return None,
            },
            Some(P::None) | None => 1.,
            _ => return None,
        };
        let base = match (p.get(1), mass) {
            (Some(P::Word("GRAM")), true) => 1e-3,
            (Some(P::Word("METRE")), false) => 1.,
            _ => return None,
        };
        return Some((mass, prefix * base));
    }
    let m = file.part(id, "CONVERSION_BASED_UNIT")?.get(1)?.id()?;
    let q = &file.all.get(&m)?.iter().find(|e| e.1.len() > 1)?.1;
    let (k, f) = named(file, q[1].id()?, deep + 1)?;
    let v = q[0].num().filter(|v| v.is_finite() && *v > 0.)?;
    (k == mass).then_some((mass, v * f))
}

/// Why the length of a representation is not known in mm: its context names no unit of length, or one that is not read. It is then
/// drawn in mm, which is a guess, and a mass goes by the cube of it.
pub(super) fn length_doubt(file: &File, context: Option<u32>) -> Option<String> {
    let list = context.and_then(|c| file.part(c, "GLOBAL_UNIT_ASSIGNED_CONTEXT")).and_then(|p| p.first()?.list()).unwrap_or_default();
    match list.iter().filter_map(P::id).find(|u| file.part(*u, "LENGTH_UNIT").is_some()) {
        None => Some("the file does not say its unit of length, so its size is not known (mm was taken)".into()),
        Some(u) if named(file, u, 0).is_none() => Some(format!("its unit of length #{u} is not read here, so its size is not known")),
        Some(_) => None,
    }
}

/// Whether a place moves anything: a plain turn is the same in every unit of length.
pub(super) fn moves_far(step: &Frame) -> bool {
    step.at.iter().any(|x| x.abs() > 1e-9)
}

/// What one of a density unit is in kg/m³: mass to the power 1 over length to the power 3, and nothing else.
fn per_volume(file: &File, id: u32) -> Option<f64> {
    let list = file.part(id, "DERIVED_UNIT")?.first()?.list()?;
    let (mut mass, mut length, mut f) = (0., 0., 1.);
    for e in list.iter().filter_map(P::id) {
        let p = file.part(e, "DERIVED_UNIT_ELEMENT")?;
        let (is_mass, k) = named(file, p.first()?.id()?, 0)?;
        let x = p.get(1)?.num()?;
        if is_mass { mass += x } else { length += x }
        f *= k.powf(x);
    }
    ((mass - 1.).abs() < 1e-9 && (length + 3.).abs() < 1e-9).then_some(f)
}

/// The densities that the file gives, by product definition: a PROPERTY_DEFINITION of a part whose name says density,
/// with a MEASURE_REPRESENTATION_ITEM in a unit of mass over volume (the CAx-IF practice for material and density).
fn densities(file: &File, shape_of: &HashMap<u32, u32>) -> HashMap<u32, Result<(f64, String), String>> {
    let says = |s: Option<&P>| s.and_then(P::text).is_some_and(|t| t.to_ascii_lowercase().contains("density"));
    let mut material: HashMap<u32, String> = HashMap::new();
    for (_, p) in file.each("MATERIAL_DESIGNATION") {
        // Each use of the part carries the name in where its density is said, so it is cut as a product's name is.
        let name = p.first().and_then(P::text).map(words).map(short).unwrap_or_default();
        for d in p.get(1).and_then(P::list).unwrap_or_default().iter().filter_map(P::id) {
            let pd = shape_of.get(&d).copied().unwrap_or(d);
            material.entry(pd).or_insert(name.clone());
        }
    }
    let mut used: HashMap<u32, Vec<u32>> = HashMap::new();
    for (_, p) in file.each("PROPERTY_DEFINITION_REPRESENTATION") {
        if let (Some(d), Some(r)) = (p.first().and_then(P::id), p.get(1).and_then(P::id)) {
            used.entry(d).or_default().push(r);
        }
    }
    // Each representation is read once, and for each product only the first density and how far the others go are kept:
    // 10,000 lines on one list of 100,000 items were 10^9 strings.
    let mut read: HashMap<(u32, bool), Option<Stated>> = HashMap::new();
    let mut out: HashMap<u32, Stated> = HashMap::new();
    for (prop, p) in file.each("PROPERTY_DEFINITION") {
        let Some(target) = p.get(2).and_then(P::id) else { continue };
        let pd = shape_of.get(&target).copied().unwrap_or(target);
        let named_so = says(p.first()) || says(p.get(1));
        for &r in used.get(&prop).into_iter().flatten() {
            let stated = read.entry((r, named_so)).or_insert_with(|| {
                let rep = REPS.iter().find_map(|n| file.part(r, n));
                let items = rep.and_then(|p| p.get(1)?.list()).unwrap_or_default();
                let named_so = named_so || rep.is_some_and(|p| says(p.first()));
                let (mut all, mut once): (Option<Stated>, _) = (None, HashSet::new());
                for i in items.iter().filter_map(P::id).filter(|i| once.insert(*i)) {
                    let Some(m) = file.part(i, "MEASURE_REPRESENTATION_ITEM") else { continue };
                    if !(says(m.first()) || named_so && items.len() == 1) {
                        continue;
                    }
                    let value = m.get(1).and_then(P::num);
                    let unit = m.get(2).and_then(P::id).and_then(|u| per_volume(file, u));
                    let good = value.zip(unit).map(|(v, k)| v * k).filter(|d| d.is_finite() && *d > 0.);
                    let one = Stated { item: i, value, unit, low: good.unwrap_or(f64::MAX), high: good.unwrap_or(f64::MIN) };
                    all = Some(all.map_or(one, |a| a.with(one)));
                }
                all
            });
            if let Some(s) = *stated {
                out.entry(pd).and_modify(|a| *a = a.with(s)).or_insert(s);
            }
        }
    }
    out.into_iter().map(|(pd, s)| {
        let what = material.get(&pd).map_or(String::new(), |m| format!(" of {m}"));
        let i = s.item;
        let first = match (s.value, s.unit) {
            (Some(v), Some(k)) if v.is_finite() && v * k > 0. => Ok((v * k, format!("the file{what}, #{i}"))),
            (Some(v), Some(k)) => Err(format!("the file gives a density{what} of {} kg/m³ (#{i}), and a density has to be more than 0", v * k)),
            (Some(_), None) => Err(format!("the file gives a density{what} (#{i}) in a unit that is not read here as mass over volume")),
            (None, _) => Err(format!("the file gives a density{what} (#{i}) that is not a number")),
        };
        let two = first.as_ref().is_ok_and(|(f, _)| [s.low, s.high].iter().any(|v| (v / f - 1.).abs() > 1e-9));
        (pd, if two { Err("the file gives two densities for it that differ".into()) } else { first })
    }).collect()
}

/// The first density that is stated, and the lowest and highest of all that can be used.
#[derive(Clone, Copy)]
struct Stated {
    item: u32,
    value: Option<f64>,
    unit: Option<f64>,
    low: f64,
    high: f64,
}

impl Stated {
    fn with(self, next: Stated) -> Stated {
        Stated { low: self.low.min(next.low), high: self.high.max(next.high), ..self }
    }
}

type Found = (u32, f64, f64);

const ENDLESS: &str = "Its parts hold each other without end, or there are too many of them, so it was not read.";

/// The uses of the file, the solids they hold (item, mm in a unit, radians in a unit), and what holds for the whole.
fn walk(file: &File) -> Result<(Vec<Use>, Vec<String>, Vec<Found>), String> {
    let items = |rep: u32| REPS.iter().find_map(|n| file.part(rep, n).filter(|p| p.len() >= 3)).map(|p| (p[1].list().unwrap_or_default().iter().filter_map(P::id).collect::<Vec<u32>>(), p[2].id()));
    // Representations that stand for the same thing, as in tree.rs.
    let mut same: HashMap<u32, Vec<u32>> = HashMap::new();
    for name in ["SHAPE_REPRESENTATION_RELATIONSHIP", "REPRESENTATION_RELATIONSHIP"] {
        for (i, _) in file.each(name) {
            if file.part(i, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION").is_some() {
                continue;
            }
            let p = file.part(i, "REPRESENTATION_RELATIONSHIP").filter(|p| p.len() >= 4).or_else(|| file.part(i, name));
            if let Some((a, b)) = p.and_then(|p| Some((p.get(2)?.id()?, p.get(3)?.id()?))) {
                same.entry(a).or_default().push(b);
                same.entry(b).or_default().push(a);
            }
        }
    }
    let closure = |rep: u32| {
        let (mut out, mut at) = (vec![rep], 0);
        while at < out.len() && out.len() < 1000 {
            for r in same.get(&out[at]).into_iter().flatten() {
                if !out.contains(r) {
                    out.push(*r);
                }
            }
            at += 1;
        }
        out
    };
    let shape_of: HashMap<u32, u32> = file.each("PRODUCT_DEFINITION_SHAPE").filter_map(|(i, p)| Some((i, p.get(2)?.id()?))).collect();
    let mut reps: HashMap<u32, Vec<u32>> = HashMap::new();
    for (_, p) in file.each("SHAPE_DEFINITION_REPRESENTATION") {
        if let Some((d, r)) = p.first().and_then(P::id).zip(p.get(1).and_then(P::id))
            && let Some(d) = shape_of.get(&d)
        {
            reps.entry(*d).or_default().push(r);
        }
    }
    let product = |pd: u32| {
        let formation = file.one(pd)?.1.get(2)?.id()?;
        let p = file.one(file.one(formation)?.1.get(2)?.id()?)?.1;
        Some(short(words([p.get(1), p.first()].into_iter().flatten().filter_map(|x| x.text()).find(|t| !t.trim().is_empty())?)))
    };
    let mut moves: HashMap<u32, Vec<(u32, u32, u32)>> = HashMap::new();
    for (_, p) in file.each("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        let Some((rel, place)) = p.first().and_then(P::id).zip(p.get(1).and_then(P::id)).and_then(|(r, s)| Some((r, *shape_of.get(&s)?))) else { continue };
        let (Some(r), Some(t)) = (file.part(rel, "REPRESENTATION_RELATIONSHIP"), file.part(rel, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION").and_then(|p| p.first()?.id())) else { continue };
        if let Some((a, b)) = r.get(2).and_then(P::id).zip(r.get(3).and_then(P::id)) {
            moves.entry(place).or_default().push((a, b, t));
        }
    }
    let mut children: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    let mut inside = HashSet::new();
    for (i, p) in file.each("NEXT_ASSEMBLY_USAGE_OCCURRENCE") {
        if let Some((a, b)) = p.get(3).and_then(P::id).zip(p.get(4).and_then(P::id)) {
            children.entry(a).or_default().push((i, b));
            inside.insert(b);
        }
    }
    let dens = densities(file, &shape_of);
    let mut found: Vec<Found> = vec![];
    let mut index: HashMap<(u32, u64, u64), usize> = HashMap::new();
    let mut left = STEPS;

    // What one representation holds, also through mapped items: each solid with its place, and why a place is not known.
    struct Hold<'a> {
        file: &'a File<'a>,
        items: &'a dyn Fn(u32) -> Option<(Vec<u32>, Option<u32>)>,
        found: &'a mut Vec<Found>,
        index: &'a mut HashMap<(u32, u64, u64), usize>,
        left: &'a mut usize,
        /// The solids of the use that is being filled, with their places, so each is there once.
        here: HashSet<(usize, [u64; 9])>,
        /// The solids of all uses together.
        placed: usize,
    }
    fn hold(h: &mut Hold, rep: u32, here: Frame, deep: usize, out: &mut Vec<(usize, Frame)>, doubt: &mut Vec<String>) -> Result<(), &'static str> {
        if *h.left == 0 || deep > 12 {
            return Err(ENDLESS);
        }
        *h.left -= 1;
        let Some((list, context)) = (h.items)(rep) else { return Ok(()) };
        let (unit, angle) = units(h.file, context);
        let unsure = length_doubt(h.file, context);
        // An item that the list names again is the same one, as in tree.rs: each copy said its doubt again.
        let mut once = HashSet::new();
        for i in list {
            if !once.insert(i) {
                continue;
            }
            let Some((kind, p)) = h.file.one(i) else {
                tell(doubt, format!("its item #{i} is not in the file, so what it holds is not known"));
                continue;
            };
            // A solid of a kind that is not read here would be left out, and the part would weigh too little.
            let kinds: Vec<&str> = h.file.all.get(&i).map(|e| e.iter().map(|k| k.0).collect()).unwrap_or_default();
            let solid_like = |k: &&str| k.contains("SOLID") || k.ends_with("BREP") || *k == "BOOLEAN_RESULT";
            if !SOLIDS.contains(&kind) && kinds.iter().any(solid_like) {
                tell(doubt, format!("its item #{i} is a {}, a kind of solid that is not read here, so its mass is not known", short(kinds.join(" and "))));
                continue;
            }
            if SOLIDS.contains(&kind) {
                if let Some(why) = &unsure {
                    tell(doubt, why.clone());
                }
                let n = h.found.len();
                let k = *h.index.entry((i, unit.to_bits(), angle.to_bits())).or_insert(n);
                if k == n {
                    h.found.push((i, unit, angle));
                }
                // One solid reached twice through representations that stand for the same thing is one solid.
                let mut at = [0; 9];
                [here.at, here.x, here.z].as_flattened().iter().zip(&mut at).for_each(|(v, b)| *b = (v + 0.).to_bits());
                if h.here.insert((k, at)) {
                    // 10,000 uses of one part with 10,000 solids were 10^8 entries.
                    h.placed += 1;
                    if h.placed > MOST_PLACED {
                        return Err("Its uses of parts hold more than 200000 solids together, which is more than is rolled up here. Nothing was added up.");
                    }
                    out.push((k, here));
                }
            } else if kind == "MAPPED_ITEM" {
                let Some((map, target)) = p.get(1).and_then(P::id).zip(p.get(2).and_then(P::id)) else { continue };
                let Some((origin, inner)) = h.file.part(map, "REPRESENTATION_MAP").and_then(|m| m.first()?.id().zip(m.get(1)?.id())) else {
                    tell(doubt, format!("the mapped item #{i} does not name a representation map that can be read"));
                    continue;
                };
                match (place(h.file, origin, unit), place(h.file, target, unit)) {
                    (Ok(a), Ok(b)) => {
                        let step = b.after(&a.back());
                        // A move in a unit that is not known puts the part, right in itself, at a wrong place.
                        if let Some(why) = unsure.as_ref().filter(|_| moves_far(&step)) {
                            tell(doubt, format!("the place of its mapped item #{i}: {why}"));
                        }
                        hold(h, inner, here.after(&step), deep + 1, out, doubt)?
                    }
                    (Err(e), _) | (_, Err(e)) => {
                        tell(doubt, e);
                        hold(h, inner, here, deep + 1, out, doubt)?
                    }
                }
            }
        }
        Ok(())
    }

    let mut h = Hold { file, items: &items, found: &mut found, index: &mut index, left: &mut left, here: HashSet::new(), placed: 0 };
    let mut uses: Vec<Use> = vec![];
    let mut notes = vec![];
    let pds: Vec<u32> = ["PRODUCT_DEFINITION", "PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS"].iter().flat_map(|n| file.each(n).map(|(i, _)| i).collect::<Vec<_>>()).collect();
    let mut todo: Vec<(u32, Frame, Vec<String>, Vec<String>, usize, Vec<(u32, String)>)> = pds.iter().filter(|i| !inside.contains(*i)).map(|&i| (i, Frame::STILL, vec![product(i).unwrap_or_else(|| format!("product #{i}"))], vec![], 0, vec![])).collect();
    todo.reverse();
    if todo.is_empty() && !pds.is_empty() {
        return Err("Every product in it is a part of another one, so it has no top.".into());
    }
    while let Some((pd, at, path, doubt, deep, above)) = todo.pop() {
        if *h.left == 0 {
            return Err(ENDLESS.into());
        }
        *h.left -= 1;
        if deep > 24 {
            return Err("Its assembly goes more than 24 levels deep, so it was not read.".into());
        }
        let name = product(pd).unwrap_or_else(|| format!("product #{pd}"));
        let under: Vec<(u32, String)> = above.iter().cloned().chain([(pd, name.clone())]).collect();
        let (mut solids, mut more) = (vec![], doubt.clone());
        let own: Vec<u32> = reps.get(&pd).into_iter().flatten().flat_map(|r| closure(*r)).collect();
        h.here.clear();
        for r in &own {
            hold(&mut h, *r, at, 0, &mut solids, &mut more)?;
        }
        let kids = children.get(&pd).cloned().unwrap_or_default();
        // An assembly with no solid of its own is no use. A doubt about its own shape, such as a mapped item that cannot
        // be read, then goes to every use under it: what that item holds would be missing from the total.
        let below: Vec<String> = if !solids.is_empty() || kids.is_empty() { doubt.clone() } else { doubt.iter().cloned().chain(more[doubt.len()..].iter().map(|e| format!("{name}: {e}"))).take(MOST_SAID).collect() };
        if !solids.is_empty() || kids.is_empty() {
            if solids.is_empty() {
                more.push("it has no shape in the file".into());
            }
            uses.push(Use { path: path.clone(), part: name, solids, doubt: more, density: dens.get(&pd).cloned(), product: pd, above: above.clone() });
            if uses.len() > MOST {
                return Err(format!("It has more than {MOST} uses of parts, which is more than is rolled up here. Nothing was added up."));
            }
        }
        let doubt = below;
        let mine = |child: u32| -> Vec<u32> { reps.get(&child).into_iter().flatten().flat_map(|r| closure(*r)).collect() };
        // Uses are numbered by their name, so two products with one name get paths of their own.
        let labels: Vec<String> = kids.iter().map(|(_, c)| product(*c).unwrap_or_else(|| format!("product #{c}"))).collect();
        let mut count: HashMap<&str, usize> = HashMap::new();
        labels.iter().for_each(|l| *count.entry(l.as_str()).or_default() += 1);
        let mut nth: HashMap<&str, usize> = HashMap::new();
        for ((nauo, child), label) in kids.iter().zip(&labels).rev() {
            let k = nth.entry(label.as_str()).or_insert(count[label.as_str()] + 1);
            *k -= 1;
            let label = if count[label.as_str()] > 1 { format!("{label} {k}") } else { label.clone() };
            let step = (|| -> Result<Frame, String> {
                let all = moves.get(nauo).ok_or("the file does not say where it stands in its assembly".to_string())?;
                if all.len() > 1 {
                    return Err("the file says two places for it".to_string());
                }
                let (a, b, t) = all[0];
                let p = file.part(t, "ITEM_DEFINED_TRANSFORMATION").ok_or_else(|| format!("its place #{t} is not an ITEM_DEFINED_TRANSFORMATION"))?;
                let (f1, f2) = (p.get(2).and_then(P::id).ok_or("its place has no first item")?, p.get(3).and_then(P::id).ok_or("its place has no second item")?);
                let context = |r: u32| items(r).and_then(|i| i.1);
                if let Some(why) = length_doubt(file, context(a)).or_else(|| length_doubt(file, context(b))) {
                    return Err(why);
                }
                let unit = |r: u32| units(file, context(r)).0;
                let (one, two) = (place(file, f1, unit(a))?, place(file, f2, unit(b))?);
                let m = mine(*child);
                Ok(if m.contains(&b) && !m.contains(&a) { one.after(&two.back()) } else { two.after(&one.back()) })
            })();
            let mut d = doubt.clone();
            let next = match step {
                Ok(s) => at.after(&s),
                Err(e) => {
                    d.push(format!("{label}: {e}"));
                    at
                }
            };
            let mut p = path.clone();
            p.push(label);
            todo.push((*child, next, p, d, deep + 1, under.clone()));
        }
    }
    // Solids that no product names, as in a file with geometry only: each solid is a part of its own.
    if uses.iter().all(|u| u.solids.is_empty()) && pds.is_empty() {
        uses.clear();
        h.here.clear();
        let mut all = vec![];
        let mut doubt = vec![];
        for n in REPS {
            for (r, _) in file.each(n) {
                hold(&mut h, r, Frame::STILL, 0, &mut all, &mut doubt)?;
            }
        }
        for (k, f) in all {
            let item = h.found[k].0;
            let own = file.one(item).and_then(|(_, p)| p.first()?.text()).map(words).map(short).filter(|t| !t.is_empty() && t != "NONE");
            let name = own.unwrap_or_else(|| format!("solid #{item}"));
            uses.push(Use { path: vec![name.clone()], part: name, solids: vec![(k, f)], doubt: doubt.clone(), density: None, product: item, above: vec![] });
        }
        if !uses.is_empty() {
            notes.push("The file names no products: each solid is a part of its own, where the file puts it.".into());
        }
    }
    Ok((uses, notes, found))
}
