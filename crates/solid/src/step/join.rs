//! Writes an assembly as STEP from the STEP files of its parts. Nothing of a part is worked out again: its entities are
//! taken as they are, with other numbers, once for each part, and each use of it is placed by a turn and a move. So a
//! solid in the assembly is exactly the one of its own file.

use std::fmt::Write as _;

use super::file::{File, Frame, P};
use super::tree::REPS;

/// The statements between DATA and ENDSEC, each with every number of an entity moved on by `by`. Texts and remarks may
/// hold a `#` or a `;` of their own.
fn moved(text: &str, by: u32) -> Result<(String, u32), String> {
    let b = text.as_bytes();
    let (mut out, mut most, mut data, mut from, mut i) = (String::with_capacity(text.len()), 0u32, false, 0, 0);
    let mut line = String::new();
    while i < b.len() {
        match b[i] {
            b'\'' | b'"' => {
                let end = b[i + 1..].iter().position(|c| *c == b[i]).ok_or("A text in it has no end.")?;
                i += end + 2;
            }
            b'/' if b.get(i + 1) == Some(&b'*') => {
                line += &text[from..i];
                i = text[i..].find("*/").map_or(b.len(), |n| i + n + 2);
                from = i;
            }
            b'#' if b.get(i + 1).is_some_and(u8::is_ascii_digit) => {
                line += &text[from..=i];
                let n = b[i + 1..].iter().take_while(|c| c.is_ascii_digit()).count();
                let id: u32 = text[i + 1..i + 1 + n].parse().map_err(|_| "It has a number that is too large.")?;
                let id = id.checked_add(by).ok_or("The parts together have more entities than fit.")?;
                most = most.max(id);
                _ = write!(line, "{id}");
                i += 1 + n;
                from = i;
            }
            b';' => {
                line += &text[from..i];
                i += 1;
                from = i;
                let s = line.trim();
                if s == "ENDSEC" {
                    data = false;
                } else if data {
                    out += s;
                    out += ";\n";
                } else if s == "DATA" || s.starts_with("DATA(") || s.starts_with("DATA (") {
                    data = true;
                }
                line.clear();
            }
            _ => i += 1,
        }
    }
    Ok((out, most))
}

/// A text as STEP holds it: letters beyond ASCII by their numbers.
fn quoted(s: &str) -> String {
    let mut out = String::from("'");
    for c in s.chars() {
        match c {
            '\'' => out += "''",
            '\\' => out += "\\\\",
            ' '..='~' => out.push(c),
            c if (c as u32) < 0x20 => out.push(' '),
            c => {
                out += "\\X2\\";
                c.encode_utf16(&mut [0; 2]).iter().for_each(|u| _ = write!(out, "{u:04X}"));
                out += "\\X0\\";
            }
        }
    }
    out + "'"
}

/// A number as STEP has it: always with a point.
fn real(v: f64) -> String {
    let v = (v * 1e12).round() / 1e12 + 0.;
    let s = format!("{v}");
    if s.contains('.') { s } else { s + "." }
}

/// The top products of a file, each with the representation of its shape and with an axis system of that which stands at
/// its origin, if there is one.
fn tops(file: &File) -> Vec<(u32, u32, Option<u32>)> {
    let inside: Vec<u32> = file.each("NEXT_ASSEMBLY_USAGE_OCCURRENCE").filter_map(|(_, p)| p.get(4)?.id()).collect();
    let shape: Vec<(u32, u32)> = file.each("PRODUCT_DEFINITION_SHAPE").filter_map(|(i, p)| Some((i, p.get(2)?.id()?))).collect();
    let origin = |rep: u32| {
        let items = REPS.iter().find_map(|n| file.part(rep, n).filter(|p| p.len() >= 3))?[1].list()?;
        items.iter().filter_map(P::id).find(|i| {
            file.part(*i, "AXIS2_PLACEMENT_3D").is_some() && file.frame(*i).is_some_and(|f| (f.at, f.x, f.z) == (Frame::STILL.at, Frame::STILL.x, Frame::STILL.z))
        })
    };
    ["PRODUCT_DEFINITION", "PRODUCT_DEFINITION_WITH_ASSOCIATED_DOCUMENTS"].iter().flat_map(|n| file.each(n)).filter(|(i, _)| !inside.contains(i)).filter_map(|(pd, _)| {
        let rep = file.each("SHAPE_DEFINITION_REPRESENTATION").find_map(|(_, p)| {
            let d = p.first()?.id()?;
            shape.iter().any(|s| *s == (d, pd)).then(|| p.get(1)?.id())?
        })?;
        Some((pd, rep, origin(rep)))
    }).collect()
}

/// One assembly from the STEP texts of its parts. `placed` says which part, what this use of it is called, and where it
/// stands, in millimetres.
pub fn join(name: &str, parts: &[(String, &str)], placed: &[(usize, String, Frame)]) -> Result<String, String> {
    if placed.is_empty() {
        return Err("There is no part in the assembly.".into());
    }
    let mut out = format!("ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME({},'',(''),(''),'Statics','Statics','');\nFILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {{ 1 0 10303 442 1 1 4 }}'));\nENDSEC;\nDATA;\n", quoted(name));
    let (mut last, mut found) = (0u32, vec![]);
    for (i, (part, text)) in parts.iter().enumerate() {
        if !placed.iter().any(|p| p.0 == i) {
            found.push(vec![]);
            continue;
        }
        let file = super::parsed(text).map_err(|e| format!("{part}: {e}"))?;
        let mine: Vec<(u32, u32, Option<u32>)> = tops(&file).into_iter().map(|(a, b, c)| (a + last, b + last, c.map(|c| c + last))).collect();
        if mine.is_empty() {
            return Err(format!("{part}: its STEP file names no product, so it cannot be put into an assembly file."));
        }
        let (body, most) = moved(text, last).map_err(|e| format!("{part}: {e}"))?;
        out += &body;
        last = most;
        found.push(mine);
    }
    let mut put = |s: String| {
        last += 1;
        _ = writeln!(out, "#{last}={s};");
        last
    };
    let app = put("APPLICATION_CONTEXT('managed model based 3d engineering')".into());
    put(format!("APPLICATION_PROTOCOL_DEFINITION('international standard','ap242_managed_model_based_3d_engineering',2014,#{app})"));
    let (pc, dc) = (put(format!("PRODUCT_CONTEXT('',#{app},'mechanical')")), put(format!("PRODUCT_DEFINITION_CONTEXT('part definition',#{app},'design')")));
    let mm = put("(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))".into());
    let rad = put("(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.))".into());
    let sr = put("(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())".into());
    let near = put(format!("UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(1.E-5),#{mm},'distance_accuracy_value','confusion accuracy')"));
    let context = put(format!("(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#{near}))GLOBAL_UNIT_ASSIGNED_CONTEXT((#{mm},#{rad},#{sr}))REPRESENTATION_CONTEXT('Assembly','3D'))"));
    let mut axes = |f: &Frame| {
        let v = |v: [f64; 3]| v.map(real).join(",");
        let (at, z, x) = (put(format!("CARTESIAN_POINT('',({}))", v(f.at))), put(format!("DIRECTION('',({}))", v(f.z))), put(format!("DIRECTION('',({}))", v(f.x))));
        put(format!("AXIS2_PLACEMENT_3D('',#{at},#{z},#{x})"))
    };
    let origin = axes(&Frame::STILL);
    let places: Vec<u32> = placed.iter().map(|p| axes(&p.2)).collect();
    let product = put(format!("PRODUCT({0},{0},'',(#{pc}))", quoted(if name.trim().is_empty() { "Assembly" } else { name })));
    let formation = put(format!("PRODUCT_DEFINITION_FORMATION('','',#{product})"));
    let whole = put(format!("PRODUCT_DEFINITION('design','',#{formation},#{dc})"));
    let shape = put(format!("PRODUCT_DEFINITION_SHAPE('','',#{whole})"));
    let items: Vec<String> = std::iter::once(origin).chain(places.iter().copied()).map(|i| format!("#{i}")).collect();
    let rep = put(format!("SHAPE_REPRESENTATION({},({}),#{context})", quoted(name), items.join(",")));
    put(format!("SHAPE_DEFINITION_REPRESENTATION(#{shape},#{rep})"));
    let mut count = 0;
    for ((part, called, _), place) in placed.iter().zip(&places) {
        for (pd, theirs, zero) in found.get(*part).into_iter().flatten() {
            count += 1;
            let n = quoted(called);
            let of = put(format!("NEXT_ASSEMBLY_USAGE_OCCURRENCE('{count}',{n},'',#{whole},#{pd},$)"));
            let at = put(format!("PRODUCT_DEFINITION_SHAPE('Placement',{n},#{of})"));
            let go = put(format!("ITEM_DEFINED_TRANSFORMATION('','',#{},#{place})", zero.unwrap_or(origin)));
            let rel = put(format!("(REPRESENTATION_RELATIONSHIP('','',#{theirs},#{rep})REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION(#{go})SHAPE_REPRESENTATION_RELATIONSHIP())"));
            put(format!("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION(#{rel},#{at})"));
        }
    }
    put(format!("PRODUCT_RELATED_PRODUCT_CATEGORY('assembly','',(#{product}))"));
    Ok(out + "ENDSEC;\nEND-ISO-10303-21;\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const BRACKET: &str = include_str!("../../tests/step/bracket.step");

    #[test]
    fn only_the_numbers_of_entities_are_moved() {
        let t = "ISO-10303-21;\nHEADER;\nFILE_NAME('a;#1');\nENDSEC;\nDATA;\n#1=PRODUCT('it''s #1; no','',(#2,#30)); /* #4; */\n#2 = A();\nENDSEC;\nEND-ISO-10303-21;\n";
        assert_eq!(moved(t, 100).unwrap(), ("#101=PRODUCT('it''s #1; no','',(#102,#130));\n#102 = A();\n".into(), 130));
        assert_eq!((quoted("Träger's"), real(8.), real(-0.25)), ("'Tr\\X2\\00E4\\X0\\ger''s'".into(), "8.".into(), "-0.25".into()));
    }

    /// The bracket twice: as it is, and turned by a quarter around z and moved. Both solids are read back whole, once each
    /// where they were put, and the box of the second is that of the first with x and y changed over.
    #[test]
    fn a_part_that_is_used_twice_stands_at_both_places() {
        let turned = Frame::new([200., 0., 10.], [0., 0., 1.], Some([0., 1., 0.]));
        let text = join("Two brackets", &[("Bracket".into(), BRACKET)], &[(0, "left".into(), Frame::STILL), (0, "right".into(), turned)]).unwrap();
        let one = crate::Shape::new(super::super::read(BRACKET).unwrap().model);
        let both = super::super::read(&text).unwrap();
        assert_eq!((both.model.bodies.len(), both.missing), (2, 0));
        let s = crate::Shape::new(both.model);
        let (a, b, c) = (crate::measure::Whole::of(&one), crate::measure::Whole::of_body(&s, 0), crate::measure::Whole::of_body(&s, 1));
        let v = a.volume.unwrap();
        assert!([b, c].iter().all(|w| (w.volume.unwrap() / v - 1.).abs() < 1e-3), "{v} {b:?} {c:?}");
        // x to y, y to -x, and moved.
        let (p, q) = (a.centre.unwrap(), c.centre.unwrap());
        let want = [200. - p[1], p[0], p[2] + 10.];
        assert!((0..3).all(|k| (q[k] - want[k]).abs() < 0.02), "{q:?} is not {want:?}");
        let uses = super::super::assembly(&text).unwrap();
        assert_eq!(uses.uses.len(), 2);
        assert!(uses.uses.iter().all(|u| u.doubt.is_empty()), "{:?}", uses.uses.iter().map(|u| &u.doubt).collect::<Vec<_>>());
        assert_eq!(super::super::left_out(&text).unwrap(), Vec::<String>::new());
    }
}
