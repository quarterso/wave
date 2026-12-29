//! One solid at one place is one body however it is reached, and how often it was left out is counted. And the triangles of a drawn note (PMI) are
//! not a shape that was left out.

use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
use quarter_solid::step::{identical, left_out, read};

fn piece() -> [Piece<'static>; 1] {
    [Piece { name: "B", size: [10., 10., 10.], density: None }]
}

/// The number of the first line that begins its entity with `what`.
fn id(text: &str, what: &str) -> String {
    let line = text.lines().find(|l| l.split_once('=').is_some_and(|x| x.1.starts_with(what))).unwrap_or_else(|| panic!("no {what}"));
    line.split_once('=').expect("an entity").0.to_string()
}

/// `item` joins the list of the representation on the line that begins with `rep`, and `more` the data.
fn add(text: &str, rep: &str, item: &str, more: &str) -> String {
    let line = text.lines().find(|l| l.split_once('=').is_some_and(|x| x.1.starts_with(rep))).expect("the representation");
    let joined = line.replacen("',(#", &format!("',({item},#"), 1);
    text.replace(line, &format!("{joined}\n{more}"))
}

#[test]
fn a_solid_reached_twice_is_one_body() {
    // B is a product of its own, and the assembly A shows it by a mapped item that does not move it.
    let text = boxes(&piece(), &[Group { name: "A", puts: vec![] }]);
    let (own, of_b) = (id(&text, "AXIS2_PLACEMENT_3D('origin of B'"), id(&text, "ADVANCED_BREP_SHAPE_REPRESENTATION('B'"));
    let mapped = add(&text, "SHAPE_REPRESENTATION('A'", "#9001", &format!("#9000=REPRESENTATION_MAP({own},{of_b});\n#9001=MAPPED_ITEM('',#9000,{own});"));
    assert_eq!(read(&mapped).expect("read").model.bodies.len(), 1);
    // One product that holds its solid and also maps a representation of it.
    let solid = id(&text, "MANIFOLD_SOLID_BREP(");
    let ctx = text.lines().find(|l| l.contains("ADVANCED_BREP_SHAPE_REPRESENTATION('B'")).and_then(|l| l.rsplit_once(',')).expect("its context").1.trim_end_matches(");").to_string();
    let both = add(&text, "ADVANCED_BREP_SHAPE_REPRESENTATION('B'", "#9001", &format!("#9002=SHAPE_REPRESENTATION('',({solid}),{ctx});\n#9000=REPRESENTATION_MAP({own},#9002);\n#9001=MAPPED_ITEM('',#9000,{own});"));
    assert_eq!(read(&both).expect("read").model.bodies.len(), 1);
}

#[test]
fn two_uses_at_one_place_are_one_body_and_are_counted() {
    let put = || Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] };
    let text = boxes(&piece(), &[Group { name: "A", puts: vec![put(), put()] }]);
    assert_eq!(read(&text).expect("read").model.bodies.len(), 1);
    assert_eq!(identical(&text).expect("read"), 1);
}

#[test]
fn a_part_in_a_sub_assembly_that_also_maps_it_is_one_body() {
    let put = |piece: usize| Put { piece, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] };
    let text = boxes(&piece(), &[Group { name: "S", puts: vec![put(0)] }, Group { name: "R", puts: vec![put(1)] }]);
    let (own, of_b) = (id(&text, "AXIS2_PLACEMENT_3D('origin of B'"), id(&text, "ADVANCED_BREP_SHAPE_REPRESENTATION('B'"));
    let mapped = add(&text, "SHAPE_REPRESENTATION('S'", "#9001", &format!("#9000=REPRESENTATION_MAP({own},{of_b});\n#9001=MAPPED_ITEM('',#9000,{own});"));
    assert_eq!(read(&mapped).expect("read").model.bodies.len(), 1);
}

#[test]
fn drawn_notes_are_no_missing_shape() {
    let text = boxes(&piece(), &[Group { name: "A", puts: vec![Put { piece: 0, at: [0.; 3], z: [0., 0., 1.], x: [1., 0., 0.] }] }]);
    let noted = text.replacen("DATA;\n", "DATA;\n#9000=TESSELLATED_GEOMETRIC_SET('',(#9001));\n#9001=TESSELLATED_CURVE_SET('',$,((1,2)));\n", 1);
    assert_eq!(left_out(&noted).expect("read"), Vec::<String>::new());
    let shell = text.replacen("DATA;\n", "DATA;\n#9000=TESSELLATED_SHELL('',(),$);\n", 1);
    assert_eq!(left_out(&shell).expect("read").len(), 1);
}
