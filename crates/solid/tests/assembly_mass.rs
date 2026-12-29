//! The uses of the parts of an assembly, for the roll-up of its mass (job 21): every use at its own place, what each solid
//! holds, and the densities that a file gives. The boxes are made up, and their numbers are worked out by hand here.

use quarter_solid::step::boxes::{Group, Piece, Put, boxes};
use quarter_solid::step::{Assembly, assembly};

const UP: [f64; 3] = [0., 0., 1.];
const X: [f64; 3] = [1., 0., 0.];

/// Box A, 100 × 50 × 20 mm, at the origin. Box B, 40 × 40 × 40 mm, its corner at (200, 0, 0), turned 90° about z: its x
/// goes along y, and its y along -x.
fn two(density: Option<(f64, &str)>) -> String {
    let pieces = [Piece { name: "A", size: [100., 50., 20.], density }, Piece { name: "B", size: [40., 40., 40.], density: None }];
    boxes(&pieces, &[Group { name: "two boxes", puts: vec![Put { piece: 0, at: [0.; 3], z: UP, x: X }, Put { piece: 1, at: [200., 0., 0.], z: UP, x: [0., 1., 0.] }] }])
}

fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by * b.abs().max(1.), "{a} is not {b}");
}

/// The volume, centre (in the assembly) and the second moments about the centre of a use with one solid.
fn of(a: &Assembly, k: usize) -> (f64, [f64; 3], [[f64; 3]; 3]) {
    let (s, f) = a.uses[k].solids[0];
    let s = &a.solids[s];
    (s.volume, f.put(s.centre), s.second)
}

#[test]
fn two_boxes_stand_where_the_file_puts_them() {
    let a = assembly(&two(None)).unwrap();
    assert_eq!(a.uses.iter().map(|u| (u.path.join(" / "), u.part.as_str())).collect::<Vec<_>>(), [("two boxes / A".to_string(), "A"), ("two boxes / B".to_string(), "B")]);
    assert!(a.uses.iter().all(|u| u.doubt.is_empty() && u.solids.len() == 1), "{:?}", a.uses.iter().map(|u| &u.doubt).collect::<Vec<_>>());
    // A: 100·50·20 = 100 000 mm³, its centre at half of each side.
    let (v, c, j) = of(&a, 0);
    near(v, 100_000., 1e-9);
    for (x, y) in c.iter().zip([50., 25., 10.]) {
        near(*x, y, 1e-9);
    }
    // About its centre: V·a²/12 along each side, and nothing across.
    near(j[0][0], 100_000. * 100. * 100. / 12., 1e-9);
    near(j[1][1], 100_000. * 50. * 50. / 12., 1e-9);
    near(j[2][2], 100_000. * 20. * 20. / 12., 1e-9);
    assert!(j[0][1].abs() < 1e-3 && j[1][2].abs() < 1e-3 && j[0][2].abs() < 1e-3, "{j:?}");
    // B: 40³ = 64 000 mm³. Its own centre (20, 20, 20) goes to (200, 0, 0) + 20·(0, 1, 0) + 20·(-1, 0, 0) + 20·(0, 0, 1).
    let (v, c, _) = of(&a, 1);
    near(v, 64_000., 1e-9);
    for (x, y) in c.iter().zip([180., 20., 20.]) {
        near(*x, y, 1e-9);
    }
}

#[test]
fn a_part_used_three_times_counts_three_times_at_its_own_places() {
    let p = [Piece { name: "B", size: [40., 40., 40.], density: None }];
    let puts = (0..3).map(|k| Put { piece: 0, at: [100. * k as f64, 0., 0.], z: UP, x: X }).collect();
    let a = assembly(&boxes(&p, &[Group { name: "row", puts }])).unwrap();
    assert_eq!(a.uses.len(), 3);
    assert_eq!(a.solids.len(), 1, "one solid, worked out once");
    assert_eq!(a.uses.iter().map(|u| u.path.join(" / ")).collect::<Vec<_>>(), ["row / B 1", "row / B 2", "row / B 3"]);
    let xs: Vec<f64> = (0..3).map(|k| of(&a, k).1[0]).collect();
    for (x, y) in xs.iter().zip([20., 120., 220.]) {
        near(*x, y, 1e-9);
    }
}

#[test]
fn an_assembly_in_an_assembly_puts_its_parts_through_both_places() {
    // "pair": B at 0, and B at 100 along x. The top: the pair at (0, 0, 500), turned 90° about z.
    let p = [Piece { name: "B", size: [40., 40., 40.], density: None }];
    let pair = Group { name: "pair", puts: vec![Put { piece: 0, at: [0.; 3], z: UP, x: X }, Put { piece: 0, at: [100., 0., 0.], z: UP, x: X }] };
    let top = Group { name: "top", puts: vec![Put { piece: 1, at: [0., 0., 500.], z: UP, x: [0., 1., 0.] }] };
    let a = assembly(&boxes(&p, &[pair, top])).unwrap();
    assert_eq!(a.uses.iter().map(|u| u.path.join(" / ")).collect::<Vec<_>>(), ["top / pair / B 1", "top / pair / B 2"]);
    // In the pair the centres are (20, 20, 20) and (120, 20, 20). Turned, x goes to y and y to -x; then up 500.
    for (k, want) in [[-20., 20., 520.], [-20., 120., 520.]].iter().enumerate() {
        let c = of(&a, k).1;
        for (x, y) in c.iter().zip(want) {
            near(*x, *y, 1e-9);
        }
    }
}

#[test]
fn a_density_in_the_file_is_read_with_its_unit() {
    let a = assembly(&two(Some((7.85, "Steel")))).unwrap();
    let (d, at) = a.uses[0].density.clone().unwrap().unwrap();
    // 7.85 g/cm³ is 7850 kg/m³.
    near(d, 7850., 1e-12);
    assert!(at.contains("the file") && at.contains("Steel"), "{at}");
    assert!(a.uses[1].density.is_none(), "B has none in the file");
}

#[test]
fn a_density_of_zero_less_or_in_a_unit_not_read_is_no_density() {
    for (bad, word) in [("POSITIVE_RATIO_MEASURE(0.)", "more than 0"), ("POSITIVE_RATIO_MEASURE(-7.85)", "more than 0")] {
        let t = two(Some((7.85, "Steel"))).replace("POSITIVE_RATIO_MEASURE(7.85)", bad);
        let e = assembly(&t).unwrap().uses[0].density.clone().unwrap().unwrap_err();
        assert!(e.contains(word), "{bad}: {e}");
    }
    // g/cm² is no density.
    let t = two(Some((7.85, "Steel"))).replace(",-3.)", ",-2.)");
    let e = assembly(&t).unwrap().uses[0].density.clone().unwrap().unwrap_err();
    assert!(e.contains("not read here as mass over volume"), "{e}");
}

/// The text of one entity, found by what it holds.
fn line_with(t: &str, has: &str) -> String {
    t.lines().find(|l| l.contains(has)).unwrap_or_else(|| panic!("no line with {has}")).to_string()
}

fn id_of(line: &str) -> String {
    line.split('=').next().unwrap().to_string()
}

#[test]
fn a_use_with_no_shape_is_said() {
    let t = two(None);
    let rep = id_of(&line_with(&t, "ADVANCED_BREP_SHAPE_REPRESENTATION('B'"));
    let sdr = line_with(&t, &format!(",{rep});")).to_string();
    assert!(sdr.contains("SHAPE_DEFINITION_REPRESENTATION"));
    let a = assembly(&t.replace(&format!("{sdr}\n"), "")).unwrap();
    assert!(a.uses[0].doubt.is_empty());
    assert!(a.uses[1].solids.is_empty() && a.uses[1].doubt.iter().any(|d| d.contains("no shape")), "{:?}", a.uses[1].doubt);
}

#[test]
fn a_place_that_is_not_a_turn_and_a_move_is_said() {
    let t = two(None);
    let place = line_with(&t, "AXIS2_PLACEMENT_3D('use 2 in two boxes'");
    let refs: Vec<&str> = place.split('#').skip(2).map(|r| r.trim_end_matches([')', ';', ','])).map(|r| r.split(',').next().unwrap()).collect();
    let (p, z, x) = (refs[0], refs[1], refs[2]);
    let id = id_of(&place);
    let with = |e: &str| assembly(&t.replace(&place, &format!("{id}={e};"))).unwrap();
    // Scaled by 2: the box would be 8 times as large.
    let a = with(&format!("CARTESIAN_TRANSFORMATION_OPERATOR_3D('use 2',$,#{x},$,#{p},2.,#{z})"));
    assert!(a.uses[1].doubt.iter().any(|d| d.contains("scales the part by 2")), "{:?}", a.uses[1].doubt);
    // Use 2 has z along z and x along y, so its y is z × x = (-1, 0, 0). Given as (1, 0, 0) it mirrors the box.
    let operator = |y: &str| t.replace("ENDSEC;\nEND-ISO", &format!("#99999=DIRECTION('',{y});\nENDSEC;\nEND-ISO")).replace(&place, &format!("{id}=CARTESIAN_TRANSFORMATION_OPERATOR_3D('use 2',$,#{x},#99999,#{p},1.,#{z});"));
    let a = assembly(&operator("(1.,0.,0.)")).unwrap();
    assert!(a.uses[1].doubt.iter().any(|d| d.contains("mirrors")), "{:?}", a.uses[1].doubt);
    // With y the right way and a scale of 1 it is a turn and a move, and the box stands where it stood.
    let a = assembly(&operator("(-1.,0.,0.)")).unwrap();
    assert!(a.uses[1].doubt.is_empty(), "{:?}", a.uses[1].doubt);
    for (x, y) in of(&a, 1).1.iter().zip([180., 20., 20.]) {
        near(*x, y, 1e-9);
    }
    // A direction of no length, and an x along the axis, say nothing of how it is turned.
    let zero = t.replace("DIRECTION('z of use 2 in two boxes',(0.,0.,1.))", "DIRECTION('z of use 2 in two boxes',(0.,0.,0.))");
    let a = assembly(&zero).unwrap();
    assert!(a.uses[1].doubt.iter().any(|d| d.contains("no length")), "{:?}", a.uses[1].doubt);
    let along = t.replace("DIRECTION('x of use 2 in two boxes',(0.,1.,0.))", "DIRECTION('x of use 2 in two boxes',(0.,0.,3.))");
    let a = assembly(&along).unwrap();
    assert!(a.uses[1].doubt.iter().any(|d| d.contains("along its axis")), "{:?}", a.uses[1].doubt);
    // A place that is some other thing.
    let a = with("CARTESIAN_POINT('use 2',(1.,2.,3.))");
    assert!(!a.uses[1].doubt.is_empty());
    assert!(a.uses[0].doubt.is_empty(), "A is still where it is");
}

#[test]
fn a_use_whose_place_the_file_does_not_say_is_said() {
    let t = two(None);
    let cdsr: Vec<String> = t.lines().filter(|l| l.contains("CONTEXT_DEPENDENT_SHAPE_REPRESENTATION")).map(str::to_string).collect();
    assert_eq!(cdsr.len(), 2);
    let a = assembly(&t.replace(&format!("{}\n", cdsr[1]), "")).unwrap();
    assert!(a.uses[1].doubt.iter().any(|d| d.contains("does not say where it stands")), "{:?}", a.uses[1].doubt);
    assert!(a.uses[0].doubt.is_empty());
}

#[test]
fn a_solid_that_does_not_close_is_said() {
    let t = two(None);
    let shell = line_with(&t, "CLOSED_SHELL");
    let first = shell.split("(#").nth(1).unwrap().split(',').next().unwrap();
    let less = shell.replacen(&format!("(#{first},"), "(", 1);
    let a = assembly(&t.replacen(&shell, &less, 1)).unwrap();
    assert!(a.uses[0].doubt.iter().any(|d| d.contains("not closed")), "{:?}", a.uses[0].doubt);
    assert!(a.uses[1].doubt.is_empty());
}

#[test]
fn a_file_that_is_cut_is_refused() {
    let t = two(None);
    for at in [t.len() / 3, t.len() / 2, t.len() - 30] {
        let e = assembly(&t[..at]).err().expect("a cut file is refused");
        assert!(e.contains("ends early"), "{e}");
    }
    assert!(assembly("").is_err() && assembly("ISO-10303-21;\nDATA;\nENDSEC;\nEND-ISO-10303-21;\n").is_err());
}

#[test]
fn a_huge_assembly_is_refused_whole_and_a_large_one_is_read() {
    let p = [Piece { name: "B", size: [1., 1., 1.], density: None }];
    let ten = |piece: usize| (0..10).map(|k| Put { piece, at: [2. * k as f64, 0., 0.], z: UP, x: X }).collect::<Vec<_>>();
    // 1000 uses of one box: read in full.
    let groups: Vec<Group> = (0..3).map(|g| Group { name: ["g0", "g1", "g2"][g], puts: ten(g) }).collect();
    let started = std::time::Instant::now();
    let a = assembly(&boxes(&p, &groups)).unwrap();
    assert_eq!((a.uses.len(), a.solids.len()), (1000, 1));
    // A small file that asks for 200 000 uses: refused, and not cut short.
    let names = ["h0", "h1", "h2", "h3", "h4", "h5"];
    let mut groups: Vec<Group> = (0..5).map(|g| Group { name: names[g], puts: ten(g) }).collect();
    groups.push(Group { name: names[5], puts: vec![Put { piece: 5, at: [0.; 3], z: UP, x: X }, Put { piece: 5, at: [0., 50., 0.], z: UP, x: X }] });
    let e = assembly(&boxes(&p, &groups)).err().expect("refused");
    assert!(e.contains("more than 100000 uses"), "{e}");
    assert!(started.elapsed().as_secs() < 60, "{:?}", started.elapsed());
}

#[test]
fn an_assembly_that_holds_itself_is_refused() {
    let t = two(None);
    // NEXT_ASSEMBLY_USAGE_OCCURRENCE('use 2','B','',#TOP,#B,$)
    let nauo = line_with(&t, "NEXT_ASSEMBLY_USAGE_OCCURRENCE('use 2'");
    let ids: Vec<&str> = nauo.split('#').skip(2).map(|r| r.split(',').next().unwrap()).collect();
    let (top, b) = (ids[0], ids[1]);
    let with = |line: String| assembly(&t.replace("ENDSEC;\nEND-ISO", &format!("{line}\nENDSEC;\nEND-ISO")));
    // B holds the top: every product is part of another one.
    let e = with(format!("#99999=NEXT_ASSEMBLY_USAGE_OCCURRENCE('loop','','',#{b},#{top},$);")).err().expect("refused");
    assert!(e.contains("no top"), "{e}");
    // B holds itself: the walk would never end.
    let e = with(format!("#99999=NEXT_ASSEMBLY_USAGE_OCCURRENCE('loop','','',#{b},#{b},$);")).err().expect("refused");
    assert!(e.contains("24 levels") || e.contains("without end"), "{e}");
}

/// The assembly of OpenCASCADE 8.0 (tests/step/stands.step): the volume of all its uses and their centre, as it says.
#[test]
fn the_stands_add_up_to_what_opencascade_says() {
    let a = assembly(include_str!("step/stands.step")).unwrap();
    assert_eq!(a.uses.len(), 6);
    assert!(a.uses.iter().all(|u| u.doubt.is_empty()), "{:?}", a.uses.iter().map(|u| &u.doubt).collect::<Vec<_>>());
    let (mut v, mut m) = (0., [0.; 3]);
    for u in &a.uses {
        for (k, f) in &u.solids {
            let s = &a.solids[*k];
            let c = f.put(s.centre);
            v += s.volume;
            (0..3).for_each(|i| m[i] += s.volume * c[i]);
        }
    }
    near(v, 34177.914, 5e-4);
    for (x, y) in m.iter().map(|x| x / v).zip([70.140, -10.973, 22.973]) {
        assert!((x - y).abs() < 0.02, "{x} is not {y}");
    }
}

/// A file in other units than millimetres is read in its own unit, and says so: a file that says one unit and means another
/// gives a mass that is wrong by the cube of it, and the person has to be able to see which unit was taken.
#[test]
fn a_file_in_inches_is_read_in_inches_and_says_so() {
    let t = two(None);
    let mm = "(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))";
    let inch = t.replacen(mm, "(CONVERSION_BASED_UNIT('INCH',#99998)LENGTH_UNIT()NAMED_UNIT(*))", 1).replace("ENDSEC;\nEND-ISO", &format!("#99998=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#99997);\n#99997={mm};\nENDSEC;\nEND-ISO"));
    let a = assembly(&inch).unwrap();
    // 100 × 50 × 20 inches: 100 000 · 25.4³ mm³, its centre at (50, 25, 10) inches.
    let (v, c, _) = of(&a, 0);
    near(v, 100_000. * 25.4f64.powi(3), 1e-9);
    near(c[0], 50. * 25.4, 1e-9);
    assert!(a.notes.iter().any(|n| n.contains("25.4 mm")), "{:?}", a.notes);
    // In millimetres nothing is said.
    assert!(assembly(&t).unwrap().notes.is_empty());
}

/// An item of a part's shape that is not read is said: one that is not in the file, and a solid of a kind that is not read
/// here. Left out without a word, the part would be counted as whole and the total would be too light.
#[test]
fn an_item_of_a_part_that_is_not_read_is_said() {
    let t = two(None);
    let rep = line_with(&t, "ADVANCED_BREP_SHAPE_REPRESENTATION('B'");
    let with = |more: &str| {
        let r = rep.replacen("),#", ",#424242),#", 1);
        assembly(&t.replace(&rep, &r).replace("ENDSEC;\nEND-ISO", &format!("{more}ENDSEC;\nEND-ISO"))).unwrap()
    };
    let a = with("");
    assert!(a.uses[1].doubt.iter().any(|d| d.contains("#424242") && d.contains("not in the file")), "{:?}", a.uses[1].doubt);
    for kind in ["TESSELLATED_SOLID('',(),$)", "EXTRUDED_AREA_SOLID('',$,$,$,10.)", "CSG_SOLID('',$)"] {
        let a = with(&format!("#424242={kind};\n"));
        let name = kind.split('(').next().unwrap();
        assert!(a.uses[1].doubt.iter().any(|d| d.contains("#424242") && d.contains(name)), "{kind}: {:?}", a.uses[1].doubt);
        assert!(a.uses[0].doubt.is_empty(), "A is read as it was");
    }
    // A placement among the items is no solid, and nothing is said of it.
    let a = with("#424242=AXIS2_PLACEMENT_3D('',#1,$,$);\n");
    assert!(a.uses[1].doubt.is_empty(), "{:?}", a.uses[1].doubt);
}

/// A doubt about an assembly's own shape goes down to its uses: a mapped item in it that cannot be read may hold geometry
/// that is then missing from the total.
#[test]
fn a_doubt_about_the_shape_of_an_assembly_goes_to_its_uses() {
    let t = two(None);
    let top = line_with(&t, "SHAPE_REPRESENTATION('two boxes'");
    let more = top.replacen("),#", ",#424241),#", 1);
    let a = assembly(&t.replace(&top, &more).replace("ENDSEC;\nEND-ISO", "#424241=MAPPED_ITEM('',#424240,#424239);\nENDSEC;\nEND-ISO")).unwrap();
    for u in &a.uses {
        assert!(u.doubt.iter().any(|d| d.contains("#424241") && d.contains("representation map")), "{:?}: {:?}", u.path, u.doubt);
    }
}

/// Two different products with one name each get a path of their own.
#[test]
fn two_products_with_one_name_get_paths_of_their_own() {
    let p = [Piece { name: "B", size: [40., 40., 40.], density: None }, Piece { name: "B", size: [10., 10., 10.], density: None }];
    let puts = vec![Put { piece: 0, at: [0.; 3], z: UP, x: X }, Put { piece: 1, at: [100., 0., 0.], z: UP, x: X }];
    let a = assembly(&boxes(&p, &[Group { name: "g", puts }])).unwrap();
    assert_eq!(a.uses.iter().map(|u| u.path.join(" / ")).collect::<Vec<_>>(), ["g / B 1", "g / B 2"]);
}

/// The name stands in the density of every use: one of 1 MB was copied for each.
#[test]
fn a_long_material_name_is_cut() {
    let t = two(Some((7850., "kg/m3")));
    let product = assembly(&t).unwrap().uses[0].product;
    let name = "n".repeat(1 << 20);
    let t = t.replacen("DATA;", &format!("DATA;\n#900000=MATERIAL_DESIGNATION('{name}',(#{product}));"), 1);
    let (_, at) = assembly(&t).unwrap().uses[0].density.clone().unwrap().unwrap();
    assert!(at.contains("nnn") && at.len() < 400, "{}", at.len());
}

/// In a file with no products each solid is a use under its own name, at every place where it is mapped.
#[test]
fn a_long_name_of_a_solid_without_a_product_is_cut() {
    let name = "n".repeat(1 << 20);
    let t = format!("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=MANIFOLD_SOLID_BREP('{name}',#9);\n#2=SHAPE_REPRESENTATION('',(#1),$);\nENDSEC;\nEND-ISO-10303-21;\n");
    let a = assembly(&t).unwrap();
    assert_eq!((a.uses[0].part.len(), a.uses[0].path[0].len()), (256, 256));
}

/// One product, "P", whose shape lists `items`, followed by `more`.
fn product(items: &str, more: &str) -> String {
    format!("ISO-10303-21;\nHEADER;\nENDSEC;\nDATA;\n#1=PRODUCT('P','P','',());\n#2=PRODUCT_DEFINITION_FORMATION('','',#1);\n#3=PRODUCT_DEFINITION('','',#2,$);\n#4=PRODUCT_DEFINITION_SHAPE('','',#3);\n#5=SHAPE_DEFINITION_REPRESENTATION(#4,#6);\n#6=SHAPE_REPRESENTATION('',({items}),$);\n{more}ENDSEC;\nEND-ISO-10303-21;\n")
}

#[test]
fn an_item_listed_many_times_is_said_once_and_cut() {
    let t = product(&vec!["#7"; 200].join(","), &format!("#7={}_SOLID('');\n", "N".repeat(1 << 20)));
    let d = assembly(&t).unwrap().uses.remove(0).doubt;
    assert!(d.len() == 2 && d[0].len() < 500, "{} {}", d.len(), d[0].len());
}

#[test]
fn the_parts_of_an_assembly_get_only_some_of_its_doubts() {
    let items = (0..100).map(|i| format!("#{}", 1000 + i)).collect::<Vec<_>>().join(",");
    let kids: String = (0..100).map(|i| format!("#{}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','','',#3,#{},$);\n", 2000 + i, 3000 + i)).collect();
    let a = assembly(&product(&items, &kids)).unwrap();
    assert_eq!(a.uses.len(), 100);
    assert!(a.uses.iter().all(|u| !u.doubt.is_empty() && u.doubt.len() <= 12), "{}", a.uses[0].doubt.len());
}

/// 300 lines on one list that names one density 300 times. The item's name is 1 MB, and was read 90,000 times: 90 GB.
#[test]
fn a_representation_named_many_times_is_read_once() {
    let mut more = format!("#10=PROPERTY_DEFINITION('density','',#3);\n#12=MEASURE_REPRESENTATION_ITEM('density{}',1.,$);\n#13=REPRESENTATION('',({}),$);\n", "n".repeat(1 << 20), vec!["#12"; 300].join(","));
    more += &(0..300).map(|i| format!("#{}=PROPERTY_DEFINITION_REPRESENTATION(#10,#13);\n", 100 + i)).collect::<String>();
    let t = product("", &more);
    let start = std::time::Instant::now();
    let a = assembly(&t).unwrap();
    assert!(a.uses[0].density.as_ref().is_some_and(Result::is_err));
    assert!(start.elapsed().as_secs() < 3, "{:?}", start.elapsed());
}

/// 500 uses of a part with 500 solids: 250,000 entries.
#[test]
fn too_many_solids_in_all_uses_together_are_refused() {
    let breps = (0..500).map(|i| format!("#{}=MANIFOLD_SOLID_BREP('',$);\n", 1000 + i)).collect::<String>();
    let list = (0..500).map(|i| format!("#{}", 1000 + i)).collect::<Vec<_>>().join(",");
    let kids: String = (0..500).map(|i| format!("#{}=NEXT_ASSEMBLY_USAGE_OCCURRENCE('','','',#3,#20,$);\n", 2000 + i)).collect();
    let part = format!("#20=PRODUCT_DEFINITION('','',#2,$);\n#21=PRODUCT_DEFINITION_SHAPE('','',#20);\n#22=SHAPE_DEFINITION_REPRESENTATION(#21,#23);\n#23=SHAPE_REPRESENTATION('',({list}),$);\n");
    let e = assembly(&product("", &(breps + &part + &kids))).err().expect("refused");
    assert!(e.contains("more than 200000 solids"), "{e}");
}

/// A foot that is 12 inches, and an inch that is 25.4 mm: 304.8 mm. The chain was followed for one step, and a foot was 12 m.
#[test]
fn a_foot_that_is_made_of_inches_is_a_foot() {
    let t = two(None);
    let mm = "(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))";
    let more = format!("#99998=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(12.),#99997);\n#99997=(CONVERSION_BASED_UNIT('INCH',#99996)LENGTH_UNIT()NAMED_UNIT(*));\n#99996=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#99995);\n#99995={mm};\nENDSEC;\nEND-ISO");
    let foot = t.replacen(mm, "(CONVERSION_BASED_UNIT('FOOT',#99998)LENGTH_UNIT()NAMED_UNIT(*))", 1).replace("ENDSEC;\nEND-ISO", &more);
    let a = assembly(&foot).unwrap();
    let (v, c, _) = of(&a, 0);
    near(v, 100_000. * 304.8f64.powi(3), 1e-9);
    near(c[0], 50. * 304.8, 1e-9);
    assert!(a.notes.iter().any(|n| n.contains("304.8 mm")), "{:?}", a.notes);
    assert!(a.uses.iter().all(|u| u.doubt.is_empty()), "{:?}", a.uses[0].doubt);
}

/// Without a unit of length an inch part was read in mm and weighed 1 / 16 387 of the truth, with no word about it.
#[test]
fn a_file_without_a_unit_of_length_is_not_weighed() {
    let t = two(None);
    let mm = "(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))";
    let a = assembly(&t.replacen(mm, "(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())", 1)).unwrap();
    assert!(a.uses.iter().all(|u| u.doubt.iter().any(|d| d.contains("does not say its unit of length"))), "{:?}", a.uses[0].doubt);
    assert!(assembly(&t).unwrap().uses.iter().all(|u| u.doubt.is_empty()));
}

/// The model of a STEP file without its unit of length is in guessed millimetres, as that of an STL is, and says so to the page and the sheet.
#[test]
fn a_model_without_a_unit_of_length_has_an_assumed_size() {
    let t = two(None);
    let mm = "(LENGTH_UNIT()NAMED_UNIT(*)SI_UNIT(.MILLI.,.METRE.))";
    let size = |t: &str| quarter_solid::read("two.step", t.as_bytes()).unwrap().size;
    assert_eq!(size(&t), quarter_solid::Size::Said);
    assert_eq!(size(&t.replacen(mm, "(NAMED_UNIT(*)SI_UNIT($,.STERADIAN.)SOLID_ANGLE_UNIT())", 1)), quarter_solid::Size::Assumed);
}

/// A drawing whose own context has no unit of length maps a part, which has one, 10 to the side: 10 inches were read as 10 mm. The mass is right and
/// the centre of mass is not. A mapped part that stays where it is has no such doubt.
#[test]
fn a_mapped_part_moved_in_an_unknown_unit_is_said() {
    let t = boxes(&[Piece { name: "B", size: [40., 40., 40.], density: None }], &[Group { name: "A", puts: vec![] }]);
    let (own, of_b) = (id_of(&line_with(&t, "AXIS2_PLACEMENT_3D('origin of B'")), id_of(&line_with(&t, "ADVANCED_BREP_SHAPE_REPRESENTATION('B'")));
    let a = line_with(&t, "=SHAPE_REPRESENTATION('A'");
    let (items, _) = a.rsplit_once("),#").unwrap();
    let with = |x: &str| {
        let more = format!("{items},#9001),#9004);\n#9000=REPRESENTATION_MAP({own},{of_b});\n#9001=MAPPED_ITEM('',#9000,#9002);\n#9002=AXIS2_PLACEMENT_3D('',#9003,$,$);\n#9003=CARTESIAN_POINT('',({x},0.,0.));\n#9004=(GEOMETRIC_REPRESENTATION_CONTEXT(3)GLOBAL_UNIT_ASSIGNED_CONTEXT((#9005))REPRESENTATION_CONTEXT('3D','3D'));\n#9005=(NAMED_UNIT(*)PLANE_ANGLE_UNIT()SI_UNIT($,.RADIAN.));");
        let text = t.replace(&a, &more);
        let doubt = assembly(&text).unwrap().uses.into_iter().find(|u| u.part == "A").expect("the drawing").doubt;
        (doubt, quarter_solid::read("a.step", text.as_bytes()).unwrap().size)
    };
    let (doubt, size) = with("10.");
    assert!(doubt.iter().any(|d| d.contains("#9001") && d.contains("does not say its unit of length")), "{doubt:?}");
    assert_eq!(size, quarter_solid::Size::Assumed);
    let (doubt, size) = with("0.");
    assert!(doubt.is_empty(), "{doubt:?}");
    assert_eq!(size, quarter_solid::Size::Said);
}
