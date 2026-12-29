//! Which solids a file has, where an assembly puts them, and what they are called.

use std::collections::{HashMap, HashSet};

use super::file::{File, Frame, P};

pub struct Placed {
    pub item: u32,
    pub name: String,
    pub colour: Option<[u8; 3]>,
    /// In millimetres.
    pub place: Frame,
    /// Millimetres in one unit of the file, and radians in one unit of an angle.
    pub unit: f64,
    pub angle: f64,
    /// The file says the unit of its length and of its place. Without it the size is a guess, in millimetres.
    pub sure: bool,
}

pub(super) const SOLIDS: [&str; 6] = ["MANIFOLD_SOLID_BREP", "BREP_WITH_VOIDS", "FACETED_BREP", "SHELL_BASED_SURFACE_MODEL", "FACE_BASED_SURFACE_MODEL", "OPEN_SHELL"];
pub(super) const REPS: [&str; 7] = ["ADVANCED_BREP_SHAPE_REPRESENTATION", "SHAPE_REPRESENTATION", "MANIFOLD_SURFACE_SHAPE_REPRESENTATION", "FACETED_BREP_SHAPE_REPRESENTATION", "GEOMETRICALLY_BOUNDED_SURFACE_SHAPE_REPRESENTATION", "SHAPE_REPRESENTATION_WITH_PARAMETERS", "REPRESENTATION"];

pub(super) fn units(file: &File, context: Option<u32>) -> (f64, f64) {
    let scale = |p: &[P]| match p.first() {
        Some(P::Word("MILLI")) => 1e-3,
        Some(P::Word("CENTI")) => 1e-2,
        Some(P::Word("DECI")) => 0.1,
        Some(P::Word("MICRO")) => 1e-6,
        Some(P::Word("NANO")) => 1e-9,
        Some(P::Word("KILO")) => 1e3,
        _ => 1.,
    };
    let (mut length, mut angle) = (1., 1.);
    let list = context.and_then(|c| file.part(c, "GLOBAL_UNIT_ASSIGNED_CONTEXT")).and_then(|p| p.first()?.list()).unwrap_or_default();
    for u in list.iter().filter_map(P::id) {
        let of = |id: u32| file.part(id, "SI_UNIT").map(scale);
        let own = of(u).or_else(|| {
            let m = file.part(u, "CONVERSION_BASED_UNIT")?.get(1)?.id()?;
            let p = &file.all.get(&m)?.iter().find(|e| e.1.len() > 1)?.1;
            Some(p[0].num()? * p[1].id().and_then(of).unwrap_or(1.))
        });
        if file.part(u, "LENGTH_UNIT").is_some() {
            // Down the whole chain: a foot may be 12 inches, and an inch 25.4 mm.
            length = super::mass::named(file, u, 0).map(|n| n.1).or(own).unwrap_or(1e-3) * 1e3;
        } else if file.part(u, "PLANE_ANGLE_UNIT").is_some() {
            angle = own.unwrap_or(1.);
        }
    }
    if list.is_empty() { (1., 1.) } else { (length, angle) }
}

/// The colour that a style leads to.
fn colour(file: &File, from: u32) -> Option<[u8; 3]> {
    let (mut todo, mut seen) = (vec![from], HashSet::new());
    while let Some(i) = todo.pop() {
        if seen.len() > 200 || !seen.insert(i) {
            continue;
        }
        if let Some(p) = file.part(i, "COLOUR_RGB") {
            return Some([1, 2, 3].map(|k| (p.get(k).and_then(P::num).unwrap_or(0.5).clamp(0., 1.) * 255.) as u8));
        }
        if let Some(p) = file.part(i, "DRAUGHTING_PRE_DEFINED_COLOUR") {
            return Some(match p.first()?.text()? { "red" => [220, 50, 47], "green" => [60, 160, 80], "blue" => [66, 133, 244], "yellow" => [230, 190, 60], "magenta" => [200, 80, 170], "cyan" => [60, 180, 200], "black" => [40, 40, 44], _ => [235, 235, 238] });
        }
        file.all.get(&i)?.iter().flat_map(|e| &e.1).for_each(|p| p.refs(&mut todo));
    }
    None
}

/// `\X2\00FC\X0\` is "ü", and `''` is one quote.
pub(super) fn words(s: &str) -> String {
    let (mut out, mut rest) = (String::new(), s);
    while let Some(i) = rest.find("\\X2\\") {
        out += &rest[..i];
        let Some(n) = rest[i + 4..].find("\\X0\\") else { break };
        let code: Vec<u16> = rest[i + 4..i + 4 + n].as_bytes().chunks(4).filter_map(|c| u16::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect();
        out += &String::from_utf16_lossy(&code);
        rest = &rest[i + 8 + n..];
    }
    // `\X\E1` is one letter by its number, and `\S\a` one that is 128 further on.
    let mut all = out + rest;
    while let Some((i, c)) = all.find("\\X\\").and_then(|i| Some((i, u8::from_str_radix(all.get(i + 3..i + 5)?, 16).ok()?))) {
        all.replace_range(i..i + 5, &(c as char).to_string());
    }
    while let Some((i, c)) = all.find("\\S\\").and_then(|i| Some((i, all[i + 3..].chars().next().filter(char::is_ascii)?))) {
        all.replace_range(i..i + 4, &((c as u8 | 0x80) as char).to_string());
    }
    all.replace("''", "'").trim().to_string()
}

/// How many steps the walk through assemblies and mapped items may take. A real file of 20,000 solids needs far fewer;
/// one whose parts hold themselves would take 10^12 and more (audit: STEP, tree.rs).
const STEPS: usize = 500_000;
/// More bodies than this are not read.
const MOST_BODIES: usize = 20_000;
/// The bytes of a product's name that are kept. Each body of it carries the name.
const MOST_NAME: usize = 256;

/// The first `MOST_NAME` bytes of a name, cut between two letters.
pub(super) fn short(mut s: String) -> String {
    if s.len() > MOST_NAME {
        let mut n = MOST_NAME;
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s.truncate(n);
        // The cut name is moved on and kept, so the room for the long one is given back.
        s.shrink_to_fit();
    }
    s
}

pub fn bodies(file: &File) -> Result<Vec<Placed>, String> {
    Ok(counted(file)?.0)
}

/// The bodies, and how many more were the same solid at the same place and so were left out as one and the same.
pub fn counted(file: &File) -> Result<(Vec<Placed>, usize), String> {
    let items = |rep: u32| REPS.iter().find_map(|n| file.part(rep, n).filter(|p| p.len() >= 3)).map(|p| (p[1].list().unwrap_or_default(), p[2].id()));
    // Styles on a solid, or on a face of it.
    let mut styled: HashMap<u32, u32> = HashMap::new();
    for name in ["STYLED_ITEM", "OVER_RIDING_STYLED_ITEM"] {
        for (_, p) in file.each(name) {
            if let (Some(item), Some(s)) = (p.get(2).and_then(P::id), p.get(1).and_then(|l| l.list()?.first()?.id())) {
                styled.entry(item).or_insert(s);
            }
        }
    }
    let paint = |item: u32| {
        styled.get(&item).copied().or_else(|| {
            let mut faces = vec![];
            super::faces_of(file, item, false, 0, &mut faces);
            faces.iter().find_map(|f| styled.get(&f.0).copied())
        }).and_then(|s| colour(file, s))
    };
    // Representations that stand for the same thing.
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
        while at < out.len() {
            for r in same.get(&out[at]).into_iter().flatten() {
                if !out.contains(r) {
                    out.push(*r);
                }
            }
            at += 1;
        }
        out
    };
    // A product's shape: PRODUCT_DEFINITION_SHAPE names the product or the place in an assembly, and is named by these.
    let shape_of: HashMap<u32, u32> = file.each("PRODUCT_DEFINITION_SHAPE").filter_map(|(i, p)| Some((i, p.get(2)?.id()?))).collect();
    let mut reps: HashMap<u32, Vec<u32>> = HashMap::new();
    for (_, p) in file.each("SHAPE_DEFINITION_REPRESENTATION") {
        if let Some((d, r)) = p.first().and_then(P::id).zip(p.get(1).and_then(P::id)) && let Some(d) = shape_of.get(&d) {
            reps.entry(*d).or_default().push(r);
        }
    }
    let product = |pd: u32| {
        let formation = file.one(pd)?.1.get(2)?.id()?;
        let p = file.one(file.one(formation)?.1.get(2)?.id()?)?.1;
        Some(short(words([p.get(1), p.first()].into_iter().flatten().filter_map(|x| x.text()).find(|t| !t.trim().is_empty())?)))
    };
    let mut moves: HashMap<u32, (u32, u32, u32)> = HashMap::new();
    for (_, p) in file.each("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION") {
        let Some((rel, place)) = p.first().and_then(P::id).zip(p.get(1).and_then(P::id)).and_then(|(r, s)| Some((r, *shape_of.get(&s)?))) else { continue };
        let (Some(r), Some(t)) = (file.part(rel, "REPRESENTATION_RELATIONSHIP"), file.part(rel, "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION").and_then(|p| p.first()?.id())) else { continue };
        if let Some((a, b)) = r.get(2).and_then(P::id).zip(r.get(3).and_then(P::id)) {
            moves.insert(place, (a, b, t));
        }
    }
    let frame = |id: u32, unit: f64| file.frame(id).map(|f| Frame { at: f.at.map(|x| x * unit), ..f });
    let mut children: HashMap<u32, Vec<(u32, u32)>> = HashMap::new();
    let mut inside = HashSet::new();
    for (i, p) in file.each("NEXT_ASSEMBLY_USAGE_OCCURRENCE") {
        if let Some((a, b)) = p.get(3).and_then(P::id).zip(p.get(4).and_then(P::id)) {
            children.entry(a).or_default().push((i, b));
            inside.insert(b);
        }
    }
    let mut out: Vec<Placed> = vec![];
    let mut used = HashSet::new();
    // What one representation holds, also through mapped items.
    #[allow(clippy::too_many_arguments)]
    fn hold(file: &File, rep: u32, place: Frame, name: &str, deep: usize, items: &dyn Fn(u32) -> Option<(Vec<u32>, Option<u32>)>, frame: &dyn Fn(u32, f64) -> Option<Frame>, out: &mut Vec<Placed>, used: &mut HashSet<u32>, paint: &dyn Fn(u32) -> Option<[u8; 3]>, left: &mut usize) {
        if *left == 0 {
            return;
        }
        *left -= 1;
        let Some((list, context)) = items(rep).filter(|_| deep < 12) else { return };
        let (unit, angle) = units(file, context);
        let sure = super::mass::length_doubt(file, context).is_none();
        // An item that the list names again stands in the same place, and is the same body. A list of one solid 100,000
        // times made 100,000 bodies first, each with the name (hunt of 23 December).
        let mut once = HashSet::new();
        for i in list {
            if !once.insert(i) || out.len() > MOST_BODIES {
                continue;
            }
            let Some((kind, p)) = file.one(i) else { continue };
            if SOLIDS.contains(&kind) {
                used.insert(i);
                let own = p.first().and_then(|x| x.text()).map(words).map(short).filter(|t| !t.is_empty() && t != "NONE" && t != "None");
                out.push(Placed { item: i, name: if name.is_empty() { own.unwrap_or_default() } else { name.into() }, colour: paint(i), place, unit, angle, sure });
            } else if kind == "MAPPED_ITEM"
                && let Some((map, target)) = p.get(1).and_then(P::id).zip(p.get(2).and_then(P::id))
                && let Some((origin, inner)) = file.one(map).and_then(|(_, m)| m.first()?.id().zip(m.get(1)?.id()))
                && let (Some(a), Some(b)) = (frame(origin, unit), frame(target, unit))
            {
                let (from, step) = (out.len(), b.after(&a.back()));
                hold(file, inner, place.after(&step), name, deep + 1, items, frame, out, used, paint, left);
                if !sure && super::mass::moves_far(&step) {
                    out[from..].iter_mut().for_each(|b| b.sure = false);
                }
            }
        }
    }
    let items_ = |r: u32| items(r).map(|(l, c)| (l.iter().filter_map(P::id).collect::<Vec<_>>(), c));
    let mut todo: Vec<(u32, Frame, usize)> = ["PRODUCT_DEFINITION", "PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS"].iter().flat_map(|n| file.each(n).map(|(i, _)| i).collect::<Vec<_>>()).filter(|i| !inside.contains(i)).map(|i| (i, Frame::STILL, 0)).collect();
    todo.reverse();
    let mut left = STEPS;
    let endless = "Its parts hold each other without end, so it was not read.";
    while let Some((pd, place, deep)) = todo.pop() {
        if left == 0 {
            return Err(endless.into());
        }
        left -= 1;
        if deep > 24 || out.len() > MOST_BODIES {
            continue;
        }
        let own: Vec<u32> = reps.get(&pd).into_iter().flatten().flat_map(|r| closure(*r)).collect();
        let name = product(pd).unwrap_or_default();
        for r in &own {
            hold(file, *r, place, &name, 0, &items_, &frame, &mut out, &mut used, &paint, &mut left);
        }
        for (at, child) in children.get(&pd).into_iter().flatten().rev() {
            let step = moves.get(at).and_then(|&(a, b, t)| {
                let p = file.one(t).filter(|x| x.0 == "ITEM_DEFINED_TRANSFORMATION")?.1;
                let (f1, f2) = (p.get(2)?.id()?, p.get(3)?.id()?);
                let mine: Vec<u32> = reps.get(child).into_iter().flatten().flat_map(|r| closure(*r)).collect();
                let unit = |r: u32| units(file, items(r).and_then(|i| i.1)).0;
                // Mostly the part comes first and the assembly second. Some programs write it the other way.
                let (one, two) = (frame(f1, unit(a))?, frame(f2, unit(b))?);
                Some(if mine.contains(&b) && !mine.contains(&a) { one.after(&two.back()) } else { two.after(&one.back()) })
            });
            todo.push((*child, place.after(&step.unwrap_or(Frame::STILL)), deep + 1));
        }
    }
    // Solids that no product names, as in a file with geometry only.
    if out.is_empty() {
        for n in REPS {
            for (r, _) in file.each(n) {
                hold(file, r, Frame::STILL, "", 0, &items_, &frame, &mut out, &mut used, &paint, &mut left);
            }
        }
    }
    if left == 0 {
        return Err(endless.into());
    }
    if out.is_empty() {
        let context = file.named.get("GLOBAL_UNIT_ASSIGNED_CONTEXT").and_then(|l| l.first()).copied();
        let (unit, angle) = units(file, context);
        let sure = super::mass::length_doubt(file, context).is_none();
        for n in &SOLIDS[..4] {
            out.extend(file.each(n).map(|(i, _)| Placed { item: i, name: String::new(), colour: paint(i), place: Frame::STILL, unit, angle, sure }));
        }
    }
    let mut seen = HashSet::new();
    let all = out.len();
    out.retain(|b| seen.insert((b.item, b.place.at.map(f64::to_bits), b.place.x.map(f64::to_bits), b.place.z.map(f64::to_bits))));
    let dropped = all - out.len();
    Ok((out, dropped))
}

#[cfg(test)]
mod tests {
    /// A body keeps the name it is given, so a cut name must not keep the room of the long one.
    #[test]
    fn a_cut_name_keeps_no_room_for_the_rest() {
        let s = super::short("n".repeat(1 << 20));
        assert!(s.len() == 256 && s.capacity() <= 1024, "{} {}", s.len(), s.capacity());
    }
}
