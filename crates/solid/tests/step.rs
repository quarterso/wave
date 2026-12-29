//! STEP files, held against what OpenCASCADE 8.0 says of them. Both files were made for this test with it: a bracket
//! with a drilled and countersunk hole, rounded corners, a ball and a ring on it, and an assembly of such brackets.

use quarter_solid::measure::Whole;
use quarter_solid::{Form, Shape, compare, read, rounds, surface};

const BRACKET: &str = include_str!("step/bracket.step");
const STANDS: &str = include_str!("step/stands.step");

fn near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= b.abs() * part, "{a} is not {b}");
}

fn part(text: &str) -> Shape {
    let m = read("part.step", text.as_bytes()).unwrap();
    assert_eq!(m.missing, 0);
    Shape::new(m)
}

#[test]
fn a_bracket_measures_what_opencascade_says() {
    let s = part(BRACKET);
    assert_eq!((s.loose, s.model.bodies.len()), (0, 1));
    let w = Whole::of(&s);
    near(w.volume.unwrap(), 7955.429991, 5e-4);
    near(w.area, 3121.528114, 1e-3);
    let c = w.centre.unwrap();
    near(c[0], 20.890961, 1e-3);
    near(c[1], 12., 1e-3);
    near(c[2], 4.238330, 1e-3);
    let i = w.inertia.unwrap();
    near(i[0], 421966.507, 1e-3);
    near(i[1], 1061102.371, 1e-3);
    near(i[2], 1362289.755, 1e-3);
    assert_eq!(s.sides().map(|x| (x * 10.).round() / 10.), [40., 24., 15.5]);
}

#[test]
fn the_drilled_hole_is_found_with_its_width() {
    let s = part(BRACKET);
    let round: Vec<(f64, bool)> = (0..s.model.faces.len()).step_by(7).filter_map(|f| if let Form::Round { across, hole, all, .. } = surface(&s, f).form { Some((across, hole && all)) } else { None }).collect();
    assert!(round.iter().any(|(a, hole)| *hole && (a - 5.).abs() < 0.01), "the 5 mm hole");
    assert!(round.iter().any(|(a, hole)| !hole && (a - 8.).abs() < 0.02), "the corners of radius 4");
}

#[test]
fn an_assembly_stands_where_it_is_put() {
    let s = part(STANDS);
    assert_eq!(s.model.bodies.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Bracket", "Bracket", "Rod", "Bracket", "Bracket", "Rod"]);
    assert_eq!(s.model.bodies[0].colour.map(|c| c[2] > c[0]), Some(true), "it is blue");
    let w = Whole::of(&s);
    near(w.volume.unwrap(), 34177.914, 5e-4);
    let c = w.centre.unwrap();
    for (a, b) in c.iter().zip([70.140, -10.973, 22.973]) {
        assert!((a - b).abs() < 0.02, "{c:?}");
    }
}

#[test]
fn it_is_the_same_part_after_it_is_moved_or_written_again() {
    // The size of a number, the order of the entities and the name of the program do not matter.
    let other = BRACKET.replace("Open CASCADE", "Another program").replace("24.", "2.4E1");
    assert!(compare(&part(BRACKET), &part(&other)).same());
}

#[test]
fn what_is_no_step_file_is_refused_and_nothing_breaks() {
    for bad in ["", "ISO-10303-21;", "ISO-10303-21;\nDATA;\n#1=;", "solid x", "ISO-10303-21;DATA;#1=CARTESIAN_POINT('',(0.,0.,0.));ENDSEC;"] {
        assert!(read("x.stp", bad.as_bytes()).is_err(), "{bad}");
    }
    // Cut off anywhere, or with a number gone, it is refused or read in part, and never stops the program.
    for cut in (0..BRACKET.len()).step_by(1301) {
        let _ = read("x.stp", &BRACKET.as_bytes()[..cut]);
    }
    for k in 0..40 {
        let _ = read("x.stp", BRACKET.replace(&format!("#{}", 20 + k * 13), "#7").as_bytes());
    }
}

/// A rod of 6 mm, 300 mm long, as a program writes it: its volume is 300·π·9, and it is 6 mm wide from every side.
#[test]
fn a_long_thin_rod_is_as_thick_as_it_is() {
    let s = part(ROD);
    let (w, n) = (Whole::of(&s), s.sides());
    near(w.volume.unwrap(), 300. * std::f64::consts::PI * 9., 1e-3);
    assert!((n[0] - 6.).abs() < 5e-3 && (n[1] - 6.).abs() < 5e-3 && (n[2] - 300.).abs() < 1e-3, "{n:?}");
    assert_eq!(rounds(&s), [(6., 300., 1)]);
}

const ROD: &str = "ISO-10303-21;
HEADER;
FILE_DESCRIPTION((''),'2;1');
FILE_NAME('rod','',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));
ENDSEC;
DATA;
#1=CARTESIAN_POINT('',(0.,0.,0.));
#2=DIRECTION('',(0.,0.,1.));
#3=DIRECTION('',(1.,0.,0.));
#4=AXIS2_PLACEMENT_3D('',#1,#2,#3);
#5=CYLINDRICAL_SURFACE('',#4,3.);
#6=CARTESIAN_POINT('',(0.,0.,300.));
#7=AXIS2_PLACEMENT_3D('',#6,#2,#3);
#8=PLANE('',#4);
#9=PLANE('',#7);
#10=CARTESIAN_POINT('',(3.,0.,0.));
#11=CARTESIAN_POINT('',(3.,0.,300.));
#12=VERTEX_POINT('',#10);
#13=VERTEX_POINT('',#11);
#14=CIRCLE('',#4,3.);
#15=CIRCLE('',#7,3.);
#16=EDGE_CURVE('',#12,#12,#14,.T.);
#17=EDGE_CURVE('',#13,#13,#15,.T.);
#18=VECTOR('',#2,1.);
#19=LINE('',#10,#18);
#20=EDGE_CURVE('',#12,#13,#19,.T.);
#21=ORIENTED_EDGE('',*,*,#16,.T.);
#22=ORIENTED_EDGE('',*,*,#17,.F.);
#23=ORIENTED_EDGE('',*,*,#20,.T.);
#24=ORIENTED_EDGE('',*,*,#20,.F.);
#25=EDGE_LOOP('',(#21,#23,#22,#24));
#26=FACE_BOUND('',#25,.T.);
#27=ADVANCED_FACE('',(#26),#5,.T.);
#28=ORIENTED_EDGE('',*,*,#16,.F.);
#29=EDGE_LOOP('',(#28));
#30=FACE_BOUND('',#29,.T.);
#31=ADVANCED_FACE('',(#30),#8,.F.);
#32=ORIENTED_EDGE('',*,*,#17,.T.);
#33=EDGE_LOOP('',(#32));
#34=FACE_BOUND('',#33,.T.);
#35=ADVANCED_FACE('',(#34),#9,.T.);
#36=CLOSED_SHELL('',(#27,#31,#35));
#37=MANIFOLD_SOLID_BREP('rod',#36);
#38=(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.));
#39=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));
#40=(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT());
#41=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#38,#39,#40))REPRESENTATION_CONTEXT('',''));
#42=ADVANCED_BREP_SHAPE_REPRESENTATION('',(#4,#37),#41);
ENDSEC;
END-ISO-10303-21;
";

/// What reading says, or nothing when it takes longer than a person waits.
fn read_in_time(text: String) -> Option<Result<(), String>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read("x.step", text.as_bytes()).map(|_| ()));
    });
    rx.recv_timeout(std::time::Duration::from_secs(30)).ok()
}

const HEAD: &str = "ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n";
const FOOT: &str = "ENDSEC;\nEND-ISO-10303-21;\n";

/// Audit of 16 December: a shell that lists itself was walked 8 deep along every path, 10^16 calls for 100 names.
#[test]
fn a_shell_that_lists_itself_is_refused_and_does_not_hang() {
    let own = vec!["#2"; 100].join(",");
    let text = format!("{HEAD}#1=MANIFOLD_SOLID_BREP('',#2);\n#2=CLOSED_SHELL('',({own}));\n{FOOT}");
    assert!(read_in_time(text).expect("reading it does not end").is_err());
    // Two shells that list each other.
    let (a, b) = (vec!["#3"; 60].join(","), vec!["#2"; 60].join(","));
    let text = format!("{HEAD}#1=MANIFOLD_SOLID_BREP('',#2);\n#2=CLOSED_SHELL('',({a}));\n#3=CLOSED_SHELL('',({b}));\n{FOOT}");
    assert!(read_in_time(text).expect("reading it does not end").is_err());
}

/// A representation whose mapped items lead back to itself: 10 of them were 10^12 calls.
#[test]
fn a_representation_that_maps_to_itself_is_refused_and_does_not_hang() {
    let rest = "#12=REPRESENTATION_MAP(#13,#10);\n#13=AXIS2_PLACEMENT_3D('',#15,#16,#17);\n#15=CARTESIAN_POINT('',(0.,0.,0.));\n#16=DIRECTION('',(0.,0.,1.));\n#17=DIRECTION('',(1.,0.,0.));\n#30=(GEOMETRIC_REPRESENTATION_CONTEXT(3)REPRESENTATION_CONTEXT('',''));\n";
    // Ten items of their own: each is followed, so only the limit on steps ends it.
    let ten: Vec<_> = (41..51).map(|i| format!("#{i}")).collect();
    let items: String = ten.iter().map(|i| format!("{i}=MAPPED_ITEM('',#12,#13);\n")).collect();
    let text = format!("{HEAD}#10=SHAPE_REPRESENTATION('',({}),#30);\n{items}{rest}{FOOT}", ten.join(","));
    let said = read_in_time(text).expect("reading it does not end").expect_err("it has no solid");
    assert!(said.contains("without end"), "{said}");
    // One item named ten times is followed once.
    let maps = vec!["#11"; 10].join(",");
    let text = format!("{HEAD}#10=SHAPE_REPRESENTATION('',({maps}),#30);\n#11=MAPPED_ITEM('',#12,#13);\n{rest}{FOOT}");
    assert!(read_in_time(text).expect("reading it does not end").is_err());
}

/// An assembly whose part is placed in itself four times: 4^24 steps before.
#[test]
fn an_assembly_that_holds_itself_is_refused_and_does_not_hang() {
    let mut text = format!("{HEAD}#20=PRODUCT_DEFINITION('','',$,$);\n#21=PRODUCT_DEFINITION('','',$,$);\n#22=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','','',#20,#21,$);\n");
    for i in 0..4 {
        text += &format!("#{}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','','',#21,#21,$);\n", 23 + i);
    }
    text += FOOT;
    let said = read_in_time(text).expect("reading it does not end").expect_err("it has no solid");
    assert!(said.contains("without end"), "{said}");
}

/// Half of an assembly read as a smaller one, with a volume and no word: seen on a public file on 21 December.
#[test]
fn a_step_file_that_was_cut_off_is_refused_wherever_it_was_cut() {
    let whole = include_str!("step/stands.step");
    assert!(read("a.step", whole.as_bytes()).is_ok());
    let end = whole.rfind("END-ISO-10303-21").unwrap();
    for n in (0..60).map(|i| end * i / 60).chain([end, end + 5]) {
        let said = read("a.step", &whole.as_bytes()[..n]).err().unwrap_or_else(|| panic!("cut at {n} of {}: it was read", whole.len()));
        assert!(n < 100 || said.contains("ends early"), "cut at {n}: {said}");
    }
}

#[test]
fn a_text_stl_that_was_cut_off_is_refused() {
    let one = "facet normal 0 0 1\nouter loop\nvertex 0 0 0\nvertex 1 0 0\nvertex 0 1 0\nendloop\nendfacet\n";
    let whole = format!("solid a\n{one}{one}endsolid a\n");
    assert_eq!(read("a.stl", whole.as_bytes()).unwrap().faces.len(), 2);
    for n in 0..whole.rfind("endsolid").unwrap() + 8 {
        assert!(read("a.stl", &whole.as_bytes()[..n]).is_err(), "cut at {n}");
    }
}

/// Hunt of 23 December: a shell may name one face any number of times, and each copy was cut into triangles and kept.
#[test]
fn a_face_that_a_shell_names_many_times_is_drawn_once() {
    let once = read("rod.step", ROD.as_bytes()).unwrap();
    let many = ROD.replace("#36=CLOSED_SHELL('',(#27,#31,#35));", &format!("#36=CLOSED_SHELL('',({},#31,#35));", vec!["#27"; 200].join(",")));
    let m = read("rod.step", many.as_bytes()).unwrap();
    assert_eq!(m.faces.len(), once.faces.len());
}

/// The products of the rod: one product whose name is `name`, with a representation that names the solid `times` times.
fn rod_named(name: &str, times: usize) -> String {
    let list = vec!["#37"; times].join(",");
    let products = format!(
        "#50=PRODUCT('{name}','{name}','',(#51));\n#51=PRODUCT_CONTEXT('',#52,'mechanical');\n#52=APPLICATION_CONTEXT('');\n#53=PRODUCT_DEFINITION_FORMATION('','',#50);\n#54=PRODUCT_DEFINITION('design','',#53,#55);\n#55=PRODUCT_DEFINITION_CONTEXT('part definition',#52,'design');\n#56=PRODUCT_DEFINITION_SHAPE('','',#54);\n#57=SHAPE_REPRESENTATION('',({list}),#41);\n#58=SHAPE_DEFINITION_REPRESENTATION(#56,#57);\n"
    );
    ROD.replace("ENDSEC;\nEND-ISO", &format!("{products}ENDSEC;\nEND-ISO"))
}

/// Hunt of 23 December: a product name of 1 MB over a representation that names its solid many times. Every copy of
/// the solid carried its own copy of the name.
#[test]
fn a_long_product_name_is_cut() {
    let m = read("rod.step", rod_named(&"n".repeat(1 << 20), 200).as_bytes()).unwrap();
    assert_eq!(m.bodies.len(), 1);
    assert!(m.bodies[0].name.len() <= 256, "{}", m.bodies[0].name.len());
    // A short name stays as it is.
    assert_eq!(read("rod.step", rod_named("Rod", 1).as_bytes()).unwrap().bodies[0].name, "Rod");
}

/// The file of the hunt: a shell that names one sphere 200,000 times, about 600 KB. It asked for about 38 GB.
#[test]
fn a_shell_that_names_one_face_200000_times_ends_and_does_no_harm() {
    let faces = vec!["#3"; 200_000].join(",");
    let text = format!("{HEAD}#1=MANIFOLD_SOLID_BREP('',#2);\n#2=CLOSED_SHELL('',({faces}));\n#3=ADVANCED_FACE('',(),#4,.T.);\n#4=SPHERICAL_SURFACE('',#5,10.);\n#5=AXIS2_PLACEMENT_3D('',#6,$,$);\n#6=CARTESIAN_POINT('',(0.,0.,0.));\n{FOOT}");
    let _ = read_in_time(text).expect("reading it does not end");
    // Many faces that differ, on one sphere, are cut only until the limit is passed.
    let many: String = (0..3_000).map(|i| format!("#{}=ADVANCED_FACE('',(),#4,.T.);\n", 10 + i)).collect();
    let list = (0..3_000).map(|i| format!("#{}", 10 + i)).collect::<Vec<_>>().join(",");
    let text = format!("{HEAD}#1=MANIFOLD_SOLID_BREP('',#2);\n#2=CLOSED_SHELL('',({list}));\n{many}#4=SPHERICAL_SURFACE('',#5,10.);\n#5=AXIS2_PLACEMENT_3D('',#6,$,$);\n#6=CARTESIAN_POINT('',(0.,0.,0.));\n{FOOT}");
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(read("x.step", text.as_bytes()).map(|m| m.faces.len()));
    });
    let said = rx.recv_timeout(std::time::Duration::from_secs(300)).expect("reading it does not end");
    assert!(!matches!(said, Ok(n) if n > 12_000_000), "{said:?}");
}

/// The file of the hunt: a product name of 1 MB over a representation that names its solid 100,000 times. The copies
/// of the name alone were about 100 GB.
#[test]
fn a_solid_that_a_representation_names_100000_times_under_a_long_name_does_no_harm() {
    read_in_time(rod_named(&"n".repeat(1 << 20), 100_000)).expect("reading it does not end").expect("the rod is read");
}

/// The reader for mass carries the name of a product in each use of it and in each path under it.
#[test]
fn the_assembly_reader_cuts_a_long_product_name() {
    let a = quarter_solid::step::assembly(&rod_named(&"n".repeat(1 << 20), 1)).unwrap();
    assert!(!a.uses.is_empty());
    assert!(a.uses.iter().all(|u| u.part.len() <= 256 && u.path.iter().all(|p| p.len() <= 300)));
}
