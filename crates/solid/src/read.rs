//! Reads STL, OBJ, 3MF and STEP.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use crate::vec::V;
use crate::{Model, Size};

/// More than this is not a part a person works on, and would fill the memory.
const MOST: usize = 12_000_000;

/// Whether this file is one that can be shown, by its name.
pub fn reads(name: &str) -> bool {
    matches!(name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str(), "stl" | "obj" | "3mf" | "step" | "stp" | "p21")
}

pub fn read(name: &str, b: &[u8]) -> Result<Model, String> {
    let m = match name.rsplit('.').next().unwrap_or("").to_ascii_lowercase().as_str() {
        "obj" => obj(&String::from_utf8_lossy(b)),
        "3mf" => threemf(b),
        "step" | "stp" | "p21" => {
            let r = crate::step::read(&String::from_utf8_lossy(b))?;
            Ok(Model { missing: r.missing, ..r.model })
        }
        _ => stl(b),
    }?;
    checked(m)
}

/// A STEP file as [`read`] gives it, and the uses of its parts, from one reading of the file.
pub fn read_step(b: &[u8]) -> (Result<Model, String>, Result<crate::step::Assembly, String>) {
    let (picture, uses) = crate::step::both(&String::from_utf8_lossy(b));
    (picture.map(|r| Model { missing: r.missing, ..r.model }).and_then(checked), uses)
}

fn checked(m: Model) -> Result<Model, String> {
    if m.faces.is_empty() {
        return Err("There is no surface in it.".into());
    }
    if m.points.iter().flatten().any(|x| !x.is_finite()) {
        return Err("Some of its points have no place: they are not numbers.".into());
    }
    Ok(m)
}

fn num(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn stl(b: &[u8]) -> Result<Model, String> {
    let mut m = Model { size: Size::Assumed, ..Model::default() };
    let count = b.get(80..84).map(|n| u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize);
    let text = b.trim_ascii_start().get(..5).is_some_and(|s| s.eq_ignore_ascii_case(b"solid"));
    // Some programs write "solid" at the start of a binary file too, so the size decides first.
    if let Some(n) = count && (b.len() == 84 + 50 * n || !text) {
        if n > MOST {
            return Err(format!("It has {n} triangles. That is more than fits."));
        }
        if b.len() < 84 + 50 * n {
            return Err(format!("It ends early: it says {n} triangles, and has {}.", (b.len() - 84) / 50));
        }
        // A whole triangle or more after the last one that is counted would be left out without a word.
        if b.len() >= 84 + 50 * (n + 1) {
            return Err(format!("It says {n} triangles, and holds {}, so it is damaged. Export it again.", (b.len() - 84) / 50));
        }
        let mut points = Vec::with_capacity(n * 3);
        for i in 0..n {
            let at = 84 + 50 * i + 12;
            points.extend((0..3).map(|k| [0, 4, 8].map(|c| num(b, at + 12 * k + c))));
        }
        let name = String::from_utf8_lossy(&b[..80]);
        m.push(name.trim_matches(|c: char| c == '\0' || c.is_whitespace()), None, &points, &(0..n as u32).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect::<Vec<_>>());
        return Ok(m);
    }
    if !text {
        return Err("It is not an STL file.".into());
    }
    let (mut name, mut points): (String, Vec<V>) = (String::new(), vec![]);
    // Three points make a triangle. What is left over is a triangle of which a point was lost.
    let broken = "A triangle of it does not have three points, so it is damaged. Export it again.";
    let done = |name: &str, points: &mut Vec<V>, m: &mut Model| -> Result<(), String> {
        if points.len() % 3 != 0 {
            return Err(broken.into());
        }
        let n = points.len() as u32 / 3;
        if n > 0 {
            m.push(name, None, points, &(0..n).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect::<Vec<_>>());
        }
        points.clear();
        Ok(())
    };
    for (i, line) in String::from_utf8_lossy(b).lines().enumerate() {
        let line = line.trim();
        let mut w = line.split_ascii_whitespace();
        match w.next().map(str::to_ascii_lowercase).as_deref() {
            Some("vertex") => {
                let v: Vec<f32> = w.filter_map(|x| x.parse().ok()).collect();
                points.push(v.try_into().map_err(|_| format!("Line {} is not a point: {line}", i + 1))?);
            }
            Some("solid") => name = line[5..].trim().into(),
            Some("endsolid") => done(&name, &mut points, &mut m)?,
            Some("endloop") if points.len() % 3 != 0 => return Err(broken.into()),
            _ => {}
        }
        if points.len() > MOST * 3 {
            return Err("It has more triangles than fit.".into());
        }
    }
    if !points.is_empty() {
        return Err("It ends early: its last solid has no endsolid line, so triangles may be missing. Export it again.".into());
    }
    Ok(m)
}

fn obj(s: &str) -> Result<Model, String> {
    let mut points: Vec<V> = vec![];
    let (mut name, mut faces): (String, Vec<[u32; 3]>) = (String::new(), vec![]);
    let mut groups: Vec<(String, Vec<[u32; 3]>)> = vec![];
    for (i, line) in s.lines().enumerate() {
        let mut w = line.split_ascii_whitespace();
        match w.next() {
            Some("v") => {
                let v: Vec<f32> = w.take(3).filter_map(|x| x.parse().ok()).collect();
                points.push(v.try_into().map_err(|_| format!("Line {} is not a point: {line}", i + 1))?);
            }
            Some("o" | "g") => {
                if !faces.is_empty() {
                    groups.push((std::mem::take(&mut name), std::mem::take(&mut faces)));
                }
                name = w.collect::<Vec<_>>().join(" ");
            }
            Some("f") => {
                let mut at = Vec::with_capacity(4);
                for x in w {
                    let n: i64 = x.split('/').next().and_then(|x| x.parse().ok()).ok_or_else(|| format!("Line {} is not a face: {line}", i + 1))?;
                    let n = if n < 0 { points.len() as i64 + n } else { n - 1 };
                    if n < 0 || n >= points.len() as i64 {
                        return Err(format!("Line {} names a point that is not there: {line}", i + 1));
                    }
                    at.push(n as u32);
                }
                faces.extend((2..at.len()).map(|k| [at[0], at[k - 1], at[k]]));
                if faces.len() > MOST {
                    return Err("It has more faces than fit.".into());
                }
            }
            _ => {}
        }
    }
    groups.push((name, faces));
    let mut m = Model { size: Size::Assumed, points, ..Model::default() };
    for (name, faces) in groups.into_iter().filter(|g| !g.1.is_empty()) {
        let from = m.faces.len();
        m.faces.extend(faces);
        m.bodies.push(crate::Body { name, colour: None, faces: from..m.faces.len() });
    }
    Ok(m)
}

/// The tags of an XML text, with what stands in each. A model has millions of them, so nothing is kept.
fn tags(s: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut at = 0;
    std::iter::from_fn(move || loop {
        let a = at + s.get(at..)?.find('<')?;
        if s[a..].starts_with("<!--") {
            at = a + s[a..].find("-->")? + 3;
            continue;
        }
        let z = a + s[a..].find('>')?;
        at = z + 1;
        let t = s[a + 1..z].trim_end_matches('/');
        let name = t.split(|c: char| c.is_ascii_whitespace()).next().unwrap_or("");
        let rest = &t[name.len()..];
        // "m:object" and "/m:object" are "object" and "/object".
        let close = name.starts_with('/');
        let bare = name.trim_start_matches('/');
        let bare = bare.rsplit(':').next().unwrap_or(bare);
        return Some((if close { &name[..1] } else { bare }, if close { bare } else { rest }));
    })
}

fn attr<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    let mut at = 0;
    loop {
        let i = at + s.get(at..)?.find(key)?;
        let after = s[i + key.len()..].trim_start();
        at = i + key.len();
        if (i == 0 || s.as_bytes()[i - 1].is_ascii_whitespace()) && let Some(v) = after.strip_prefix('=') {
            let v = v.trim_start();
            // A value stands in quotes. Without one, the first letter was taken for the quote and cut off: inside a letter
            // such as "é" that ended the app (audit: small 3MF).
            let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            return v[1..].split(q).next();
        }
    }
}

type Turn = [f32; 12];
const STAY: Turn = [1., 0., 0., 0., 1., 0., 0., 0., 1., 0., 0., 0.];

/// The place of a part: none is where it was drawn. One that is there and is not 12 numbers would put the part somewhere else.
fn turn(s: Option<&str>) -> Result<Turn, String> {
    let Some(s) = s else { return Ok(STAY) };
    let v: Option<Vec<f32>> = s.split_ascii_whitespace().map(|x| x.parse().ok().filter(|n: &f32| n.is_finite())).collect();
    v.and_then(|v| Turn::try_from(v).ok()).ok_or_else(|| "The place of one of its parts is not 12 numbers, so where the part stands is not known.".to_string())
}
fn put(p: V, t: &Turn) -> V {
    [0, 1, 2].map(|k| p[0] * t[k] + p[1] * t[3 + k] + p[2] * t[6 + k] + t[9 + k])
}
fn after(a: &Turn, b: &Turn) -> Turn {
    let o = put([0.; 3], b);
    let mut out = [0.; 12];
    for r in 0..4 {
        let p = put([a[r * 3], a[r * 3 + 1], a[r * 3 + 2]], b);
        for k in 0..3 {
            out[r * 3 + k] = p[k] - if r < 3 { o[k] } else { 0. };
        }
    }
    out
}

#[derive(Default)]
struct Object {
    name: String,
    points: Vec<V>,
    faces: Vec<[u32; 3]>,
    parts: Vec<(Part, Part, Turn)>,
}

/// The letters of a part's name that are kept. Each placement carries the name, so a name of 1 MB under 100,000
/// components was 100 GB.
const MOST_NAME: usize = 200;
/// What all the model parts of a 3MF may unpack to, together.
const MOST_UNPACKED: u64 = 1 << 30;

/// The file and the number of a part. Shared, since every component and item names one: a name of 65,000 letters
/// copied for each of 1,000,000 components was 65 GB (hunt of 23 December).
type Part = std::rc::Rc<str>;

fn threemf(b: &[u8]) -> Result<Model, String> {
    threemf_within(b, MOST)
}

/// The same, with at most `most` triangles.
fn threemf_within(b: &[u8], most: usize) -> Result<Model, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(b)).map_err(|e| format!("It does not open: {e}"))?;
    let names: Vec<String> = zip.file_names().filter(|n| n.to_ascii_lowercase().ends_with(".model")).map(String::from).collect();
    let (mut objects, mut build, mut scale): (HashMap<(Part, Part), Object>, Vec<(Part, Part, Turn)>, f32) = (HashMap::new(), vec![], 1.);
    let mut room = MOST_UNPACKED;
    for name in names {
        let mut s = String::new();
        let file = zip.by_name(&name).map_err(|e| e.to_string())?;
        // One sum for all parts of the archive, and a part that is longer is refused and not cut off without a word.
        file.take(room + 1).read_to_string(&mut s).map_err(|e| format!("{name} does not read: {e}"))?;
        if s.len() as u64 > room {
            return Err(format!("It unpacks to more than {} MB, which is more than is read.", MOST_UNPACKED >> 20));
        }
        room -= s.len() as u64;
        let here: Part = format!("/{}", name.trim_start_matches('/')).into();
        let mut at: Option<(Part, Object)> = None;
        let mut ended = false;
        for (tag, x) in tags(&s) {
            // Looked for once in the tag, and not once for each of its words.
            let other = |x: &str| attr(&x.replace("p:path", "path"), "path").map(Part::from).unwrap_or_else(|| here.clone());
            match tag {
                "model" => scale = match attr(x, "unit") { Some("micron") => 1e-3, Some("centimeter") => 10., Some("inch") => 25.4, Some("foot") => 304.8, Some("meter") => 1000., _ => 1. },
                "object" => at = Some((Part::from(attr(x, "id").unwrap_or("")), Object { name: attr(x, "name").unwrap_or("").chars().take(MOST_NAME).collect(), ..Object::default() })),
                "vertex" => if let Some((_, o)) = &mut at {
                    let n = |k| attr(x, k).and_then(|v| v.parse().ok());
                    o.points.push([n("x"), n("y"), n("z")].map(|v| v.unwrap_or(f32::NAN)));
                    // A triangle has three corners, so more points than that nothing can use.
                    if o.points.len() > MOST.saturating_mul(3) {
                        return Err("It has more points than fit.".into());
                    }
                },
                "triangle" => if let Some((_, o)) = &mut at {
                    let n = |k| attr(x, k).and_then(|v| v.parse::<u32>().ok()).filter(|v| (*v as usize) < o.points.len());
                    match (n("v1"), n("v2"), n("v3")) {
                        (Some(a), Some(b), Some(c)) => o.faces.push([a, b, c]),
                        _ => return Err("A triangle names a point that is not there.".into()),
                    }
                    if o.faces.len() > MOST {
                        return Err("It has more triangles than fit.".into());
                    }
                },
                "component" => if let Some((_, o)) = &mut at {
                    o.parts.push((other(x), Part::from(attr(x, "objectid").unwrap_or("")), turn(attr(x, "transform"))?));
                },
                "item" => build.push((other(x), Part::from(attr(x, "objectid").unwrap_or("")), turn(attr(x, "transform"))?)),
                "/" if x == "object" => if let Some((id, o)) = at.take() {
                    objects.insert((here.clone(), id), o);
                },
                "/" if x == "model" => ended = true,
                _ => {}
            }
        }
        // Parts that stood behind a cut are gone without a trace, and the rest would look like the whole.
        if !ended {
            return Err(format!("{name} ends early: its model is not closed, so parts can be missing."));
        }
    }
    let mut m = Model::default();
    let mut todo: Vec<(Part, Part, Turn, String, usize)> = build.into_iter().rev().map(|(f, i, t)| (f, i, t, String::new(), 0)).collect();
    let mut placed = 0;
    while let Some((file, id, t, above, deep)) = todo.pop() {
        // Objects made of each other multiply: sixteen levels of ten are 10^16 placements, from a small file.
        placed += 1;
        if placed > 1_000_000 {
            return Err("It places more parts than fit.".into());
        }
        // A part that is named and is not there would leave the rest looking like the whole.
        let Some(o) = objects.get(&(file, id.clone())) else { return Err(format!("It names a part (object {id}) that is not in it, so parts are missing. Export it again.")) };
        // Ten thousand placements of a part of a million triangles stay below that number, and fill the memory.
        if m.faces.len() + o.faces.len() > most {
            return Err(format!("It has more than {most} triangles, which is more than can be shown."));
        }
        // Each placement copies all points of the part, also those that no triangle uses: a million points under one
        // triangle, placed 10,000 times, were 120 GB (hunt of 23 December). Three for each triangle is what can be used.
        if !o.faces.is_empty() && m.points.len() + o.points.len() > most.saturating_mul(3) {
            return Err(format!("It has more than {} points, which is more than can be shown.", most.saturating_mul(3)));
        }
        let name = if o.name.is_empty() { above } else { o.name.clone() };
        if !o.faces.is_empty() {
            let points: Vec<V> = o.points.iter().map(|&p| put(p, &t).map(|x| x * scale)).collect();
            m.push(if name.is_empty() { format!("Part {}", m.bodies.len() + 1) } else { name.clone() }, None, &points, &o.faces);
        }
        // A part that holds itself would never end.
        if deep < 16 && m.faces.len() < most {
            // Everything that waits will be counted, so a list that cannot fit is not made first: a million components
            // of an object in itself asked for it sixteen times over.
            if placed + todo.len() + o.parts.len() > 1_000_000 {
                return Err("It places more parts than fit.".into());
            }
            todo.extend(o.parts.iter().rev().map(|(f, i, p)| (f.clone(), i.clone(), after(p, &t), name.clone(), deep + 1)));
        }
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    /// A part of `n` triangles, placed `times` times side by side.
    fn many(n: usize, times: usize) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
        let points: String = (0..n + 2).map(|i| format!(r#"<vertex x="{i}" y="{}" z="0"/>"#, i % 2)).collect();
        let faces: String = (0..n).map(|i| format!(r#"<triangle v1="{i}" v2="{}" v3="{}"/>"#, i + 1, i + 2)).collect();
        let items = r#"<item objectid="1"/>"#.repeat(times);
        write!(z, r#"<?xml version="1.0"?><model unit="millimeter"><resources><object id="1"><mesh><vertices>{points}</vertices><triangles>{faces}</triangles></mesh></object></resources><build>{items}</build></model>"#).unwrap();
        z.finish().unwrap().into_inner()
    }

    fn packed(model: &str) -> Vec<u8> {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
        z.write_all(model.as_bytes()).unwrap();
        z.finish().unwrap().into_inner()
    }

    /// Audit of 16 December, small 3MF files that ended the app or never ended.
    #[test]
    fn a_small_3mf_that_means_harm_does_none() {
        let mesh = r#"<mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh>"#;
        // A value with no quote before a letter of two bytes: the cut fell inside the letter.
        let m = super::threemf_within(&packed(&format!(r#"<model unit=é><resources><object id="1" name=é>{mesh}</object></resources><build><item objectid="1"/></build></model>"#)), 1000).unwrap();
        assert_eq!(m.faces.len(), 1);
        assert_eq!(super::attr("unit=é x=\"2\"", "unit"), None);
        assert_eq!(super::attr("unit = 'inch'", "unit"), Some("inch"));
        // A name of 1 MB under 20,000 components: every placement carried a copy of it.
        let name = "n".repeat(1 << 20);
        let parts = r#"<component objectid="1"/>"#.repeat(20_000);
        let began = std::time::Instant::now();
        let m = super::threemf_within(&packed(&format!(r#"<model><resources><object id="1">{mesh}</object><object id="2" name="{name}"><components>{parts}</components></object></resources><build><item objectid="2"/></build></model>"#)), 100_000).unwrap();
        assert_eq!(m.faces.len(), 20_000);
        // An item of 200,000 words and no path: the whole tag was copied and searched once for each word.
        let words = "a ".repeat(200_000);
        let m = super::threemf_within(&packed(&format!(r#"<model><resources><object id="1">{mesh}</object></resources><build><item {words} objectid="1"/></build></model>"#)), 1000).unwrap();
        assert_eq!(m.faces.len(), 1);
        assert!(began.elapsed() < std::time::Duration::from_secs(60), "{:?}", began.elapsed());
    }

    /// QA 23 December: a build item with no object was dropped, and the rest passed. So was a place that does not read.
    #[test]
    fn a_missing_part_or_a_place_that_does_not_read_is_refused() {
        let mesh = r#"<mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh>"#;
        let model = |rest: &str| packed(&format!(r#"<model><resources><object id="1">{mesh}</object></resources><build>{rest}</build></model>"#));
        let e = super::threemf(&model(r#"<item objectid="1"/><item objectid="2"/>"#)).unwrap_err();
        assert!(e.contains("object 2"), "{e}");
        for bad in ["1 0 0 0 1 0 0 0 1 5 0", "1 0 0 0 1 0 0 0 1 5 0 x", "1 0 0 0 1 0 0 0 1 5 0 0 x"] {
            let e = super::threemf(&model(&format!(r#"<item objectid="1" transform="{bad}"/>"#))).unwrap_err();
            assert!(e.contains("12 numbers"), "{bad}: {e}");
        }
        // Moved 5 along x: the corner at (1, 0, 0) is at (6, 0, 0).
        let m = super::threemf(&model(r#"<item objectid="1" transform="1 0 0 0 1 0 0 0 1 5 0 0"/>"#)).unwrap();
        assert_eq!(m.points[1], [6., 0., 0.]);
    }

    /// QA 23 December: a damaged STL was read in part without a word.
    #[test]
    fn an_stl_with_triangles_that_are_not_counted_or_not_whole_is_refused() {
        let mut two = vec![0u8; 80];
        two.extend(1u32.to_le_bytes());
        two.extend([0u8; 100]);
        let e = super::stl(&two).unwrap_err();
        assert!(e.contains("says 1 triangles, and holds 2"), "{e}");
        let facet = |points: usize| format!("solid a\nfacet normal 0 0 0\nouter loop\n{}endloop\nendfacet\nendsolid a\n", "vertex 0 0 0\n".repeat(points));
        for points in [2, 4, 5] {
            let e = super::stl(facet(points).as_bytes()).unwrap_err();
            assert!(e.contains("three points"), "{points}: {e}");
        }
        assert_eq!(super::stl(facet(3).as_bytes()).unwrap().faces.len(), 1);
    }

    #[test]
    fn many_placements_of_a_large_part_are_refused_by_their_triangles() {
        // 100 triangles, 1000 times: 100 000 of them, from 1001 placements that are far below the limit for placements.
        let e = super::threemf_within(&many(100, 1000), 50_000).unwrap_err();
        assert!(e.contains("more than 50000 triangles"), "{e}");
        // Up to the limit itself it is read, with every triangle.
        let m = super::threemf_within(&many(100, 500), 50_000).unwrap();
        assert_eq!(m.faces.len(), 50_000);
    }

    /// Hunt of 23 December: every placement copies all points of its part, also the points that no triangle uses.
    #[test]
    fn many_placements_of_a_part_with_many_points_are_refused_by_their_points() {
        // 2,000 points and one triangle, placed twice: 2 triangles, and 4,000 points, more than 3 for each of 1,000.
        let points = r#"<vertex x="0" y="0" z="0"/>"#.repeat(2_000);
        let model = format!(r#"<model><resources><object id="1"><mesh><vertices>{points}</vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources><build><item objectid="1"/><item objectid="1"/></build></model>"#);
        let e = super::threemf_within(&packed(&model), 1000).unwrap_err();
        assert!(e.contains("points"), "{e}");
        // Placed once, it is read.
        let once = model.replace(r#"<item objectid="1"/><item objectid="1"/>"#, r#"<item objectid="1"/>"#);
        assert_eq!(super::threemf_within(&packed(&once), 1000).unwrap().faces.len(), 1);
        // The file of the hunt: a million points, one triangle and 10,000 items. It asked for 10^10 points.
        let points = r#"<vertex x="0" y="0" z="0"/>"#.repeat(1_000_000);
        let items = r#"<item objectid="1"/>"#.repeat(10_000);
        let model = format!(r#"<model><resources><object id="1"><mesh><vertices>{points}</vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh></object></resources><build>{items}</build></model>"#);
        let e = super::threemf_within(&packed(&model), 100_000).unwrap_err();
        assert!(e.contains("points"), "{e}");
    }

    /// Hunt of 23 December: a part file whose name is 65,000 letters long, with a million components that name no file.
    /// Each component kept its own copy of the name, 65 GB in all.
    #[test]
    fn a_long_part_file_name_under_many_components_is_shared() {
        let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        z.start_file(format!("3D/{}.model", "a".repeat(64_990)), zip::write::SimpleFileOptions::default()).unwrap();
        let mesh = r#"<mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/></vertices><triangles><triangle v1="0" v2="1" v3="2"/></triangles></mesh>"#;
        let parts = r#"<component objectid="1"/>"#.repeat(1_000_000);
        write!(z, r#"<model><resources><object id="1">{mesh}</object><object id="2"><components>{parts}</components></object></resources><build><item objectid="2"/></build></model>"#).unwrap();
        let file = z.finish().unwrap().into_inner();
        let began = std::time::Instant::now();
        // A million and one placements are more than are read, and that is said.
        let e = super::threemf(&file).unwrap_err();
        assert!(e.contains("places more parts"), "{e}");
        assert!(began.elapsed() < std::time::Duration::from_secs(120), "{:?}", began.elapsed());
    }
}
