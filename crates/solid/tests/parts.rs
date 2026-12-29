//! Parts whose answers are known from a few sums.

use std::f64::consts::PI;
use std::sync::Arc;

use quarter_solid::make::{circle, one, sheet, stl, tube, turn};
use quarter_solid::measure::Whole;
use quarter_solid::*;

fn near(a: f64, b: f64, part: f64) {
    assert!((a - b).abs() <= b.abs() * part + 1e-9, "{a} is not {b}");
}

fn arm(long: f32, hole: f32) -> Shape {
    let o = [(0., -8.), (long, -8.), (long, 8.), (0., 8.)];
    one("Arm", sheet(&o, &[circle(6., 0., hole, 48), circle(long - 6., 0., 3.2, 48)], [0., 0., 2.], [1., 0., 0.], [0., 1., 0.], 4.))
}

#[test]
fn a_plate_with_holes_has_the_volume_of_the_sum() {
    let s = arm(110., 3.2);
    assert_eq!(s.loose, 0);
    let hole = 24. * 1.6f64.powi(2) * (2. * PI / 48.).sin();
    let w = Whole::of(&s);
    near(w.volume.unwrap(), (110. * 16. - 2. * hole) * 4., 1e-5);
    let c = w.centre.unwrap();
    near(c[0], 55., 1e-4);
    assert!(c[1].abs() < 1e-3 && (c[2] - 2.).abs() < 1e-4, "{c:?}");
    assert_eq!(holes(&s), [(3.2, 4., 2)]);
}

#[test]
fn a_tube_weighs_and_turns_as_the_books_say() {
    let s = one("Tube", tube(0., 300., 20., 19., 180));
    let w = Whole::of(&s);
    let v = PI * (400. - 361.) * 300.;
    near(w.volume.unwrap(), v, 1e-3);
    let i = w.inertia.unwrap();
    near(i[0], v * (400. + 361.) / 2., 1e-3);
    near(i[1], v * ((400. + 361.) / 4. + 300. * 300. / 12.), 1e-3);
    let f = (0..s.model.faces.len()).find(|&f| { let n = s.normals[f]; let c = s.model.corners(f)[0]; n[0].abs() < 0.1 && n[1] * c[1] + n[2] * c[2] > 0. }).unwrap();
    let Form::Round { across, long, hole, all, .. } = surface(&s, f).form else { panic!("the outside is round") };
    near(across, 40., 1e-3);
    near(long, 300., 1e-6);
    assert!(!hole && all);
    assert_eq!(holes(&s), [(38., 300., 1)]);
}

#[test]
fn faces_holes_and_angles_are_measured() {
    let s = arm(110., 3.2);
    let find = |to: [f32; 3]| (0..s.model.faces.len()).find(|&f| vec::dot(s.normals[f], to) > 0.9999).unwrap();
    let (top, under, end) = (surface(&s, find([0., 0., 1.])), surface(&s, find([0., 0., -1.])), surface(&s, find([1., 0., 0.])));
    let b = between(&top, [0.; 3], &under, [3., 4., 0.]);
    near(b.apart.unwrap().0, 4., 1e-6);
    near(b.spots, 5., 1e-6);
    near(between(&top, [0.; 3], &end, [0.; 3]).angle.unwrap(), 90., 1e-6);
    let round: Vec<Surface> = (0..s.model.faces.len()).filter(|&f| { let n = s.normals[f]; n[2].abs() < 0.01 && n[0].abs() > 0.1 && n[0].abs() < 0.9 }).map(|f| surface(&s, f)).filter(|x| matches!(x.form, Form::Round { .. })).collect();
    let far = round.iter().map(|r| between(&round[0], [0.; 3], r, [0.; 3]).apart.unwrap().0).fold(0., f64::max);
    near(far, 98., 1e-4);
    near(between(&end, [0.; 3], &round[0], [0.; 3]).apart.unwrap().0.min(6.), 6., 1e-3);
}

#[test]
fn only_what_changed_is_marked() {
    let (a, b) = (arm(110., 3.2), arm(125., 4.2));
    assert!(compare(&a, &a).same());
    let d = compare(&a, &b);
    let said: Vec<String> = d.lines.iter().map(|l| format!("{}: {} to {}", l.what, l.before, l.after)).collect();
    assert_eq!(said[0], "Along x: 110 mm to 125 mm");
    assert!(said.contains(&"Holes, diameter 3.2 mm: 2 to 1".to_string()) && said.contains(&"Holes, diameter 4.2 mm: none to 1".to_string()), "{said:?}");
    // The middle of the top is as it was, and the new end is not.
    for (f, &m) in d.added.iter().enumerate() {
        let c = d.new.model.corners(f);
        let x = c.iter().map(|p| p[0]).sum::<f32>() / 3.;
        if d.new.normals[f][2] > 0.9 && x > 20. && x < 95. {
            assert_eq!(m, 0, "{c:?}");
        }
        if c.iter().all(|p| p[0] > 111.) {
            assert_eq!(m, 1, "{c:?}");
        }
    }
    assert!(d.gone.contains(&1));
}

#[test]
fn what_is_written_is_read_again() {
    let s = arm(110., 3.2);
    let back = Shape::new(read("arm.stl", &stl(&s, "arm")).unwrap());
    assert_eq!((back.model.faces.len(), back.loose), (s.model.faces.len(), 0));
    assert!(compare(&s, &back).same());
    assert_eq!(back.model.size, Size::Assumed);
    let mut text = String::from("solid a\n");
    for f in 0..s.model.faces.len() {
        text += "facet normal 0 0 0\nouter loop\n";
        for p in s.model.corners(f) {
            text += &format!("vertex {} {} {}\n", p[0], p[1], p[2]);
        }
        text += "endloop\nendfacet\n";
    }
    assert!(compare(&s, &Shape::new(read("a.STL", (text + "endsolid a").as_bytes()).unwrap())).same());
    let mut text: String = s.model.points.iter().map(|p| format!("v {} {} {}\n", p[0], p[1], p[2])).collect();
    text.extend(s.model.faces.iter().map(|f| format!("f {}//1 {}//1 {}//1\n", f[0] + 1, f[1] + 1, f[2] + 1)));
    assert!(compare(&s, &Shape::new(read("a.obj", text.as_bytes()).unwrap())).same());
    assert!(read("a.stl", b"hello").is_err());
    assert!(read("a.stl", &stl(&s, "x")[..200]).is_err());
}

#[test]
fn a_3mf_with_parts_in_inches() {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
    let mesh = r#"<mesh><vertices><vertex x="0" y="0" z="0"/><vertex x="1" y="0" z="0"/><vertex x="0" y="1" z="0"/><vertex x="0" y="0" z="1"/></vertices><triangles><triangle v1="0" v2="2" v3="1"/><triangle v1="0" v2="1" v3="3"/><triangle v1="0" v2="3" v3="2"/><triangle v1="1" v2="2" v3="3"/></triangles></mesh>"#;
    write!(z, r#"<?xml version="1.0"?><model unit="inch"><resources><object id="1" name="Corner">{mesh}</object><object id="2"><components><component objectid="1" transform="1 0 0 0 1 0 0 0 1 2 0 0"/><component objectid="1"/></components></object></resources><build><item objectid="2" transform="1 0 0 0 1 0 0 0 1 0 0 3"/></build></model>"#).unwrap();
    let s = Shape::new(read("x.3mf", &z.finish().unwrap().into_inner()).unwrap());
    assert_eq!((s.model.bodies.len(), s.loose, s.model.bodies[0].name.as_str()), (2, 0, "Corner"));
    near(s.high[0] as f64, 3. * 25.4, 1e-6);
    near(s.low[2] as f64, 3. * 25.4, 1e-6);
    near(Whole::of(&s).volume.unwrap(), 25.4f64.powi(3) / 3., 1e-5);
}

#[test]
fn a_picture_shows_the_part_and_finds_what_is_pressed() {
    let s = Arc::new(arm(110., 12.));
    let layers = [Layer::of(s.clone())];
    let mut scene = Scene { layers: &layers, inks: &[], plain: [120, 150, 200], back: [255; 3], edge: [0; 3], open: [200, 90, 60], picked: &[], cut: None, edges: true, haze: 0.58, ground: None };
    let mut cam = Camera::around(s.low, s.high);
    (cam.turn, cam.tilt) = (0., 90.);
    let p = draw(&scene, &cam, 600, 600, 2);
    let (x, y) = cam.place([55., 0., 4.], 600., 600.);
    let (layer, f, at) = p.at(x, y).unwrap();
    assert_eq!(layer, 0);
    assert!(s.normals[f as usize][2] > 0.99 && (at[0] - 55.).abs() < 0.3 && (at[2] - 4.).abs() < 0.01, "{at:?}");
    // Through the hole there is nothing.
    let (x, y) = cam.place([6., 0., 4.], 600., 600.);
    assert!(p.at(x, y).is_none());
    assert_eq!(&p.pixels[(y as usize * 600 + x as usize) * 4..][..4], [255; 4]);
    // Cut in half, the same spot is the bottom, seen from inside.
    scene.cut = Some(Cut { out: [0., 0., 1.], at: 2. });
    let p = draw(&scene, &cam, 600, 600, 1);
    let (x, y) = cam.place([55., 0., 0.], 600., 600.);
    assert!(p.at(x, y).unwrap().2[2].abs() < 0.01);
}

/// Not a check: how long a large part takes. `cargo test --release -p quarter-solid -- --ignored --nocapture`
#[test]
#[ignore]
fn how_fast() {
    let t = std::time::Instant::now();
    let s = Arc::new(one("Vase", turn(&(0..=700).map(|i| (i as f32, 60. + 30. * (i as f32 / 40.).sin())).chain((0..=700).rev().map(|i| (i as f32, 55. + 30. * (i as f32 / 40.).sin()))).collect::<Vec<_>>(), 360)));
    println!("{} faces, ready in {:?}", s.model.faces.len(), t.elapsed());
    let layers = [Layer::of(s.clone())];
    let scene = Scene { layers: &layers, inks: &[], plain: [120, 150, 200], back: [255; 3], edge: [0; 3], open: [200, 90, 60], picked: &[], cut: None, edges: true, haze: 0.58, ground: None };
    for fine in [1, 2] {
        let t = std::time::Instant::now();
        for i in 0..10 {
            let mut c = Camera::around(s.low, s.high);
            c.turn += i as f32 * 9.;
            draw(&scene, &c, 1400, 900, fine);
        }
        println!("{fine}: {:?} a picture", t.elapsed() / 10);
    }
    let t = std::time::Instant::now();
    compare(&s, &s);
    println!("compared in {:?}", t.elapsed());
}

/// Sixteen objects, each made of ten of the next: 10^16 placements from a file of a few kilobytes, the 3MF form of
/// the "billion laughs" file (https://en.wikipedia.org/wiki/Billion_laughs_attack). At a million placements a second
/// that is over 300 years, so the reader has to refuse it and not count it out.
#[test]
fn a_3mf_whose_parts_multiply_without_end_is_refused_at_once() {
    use std::io::Write;
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    z.start_file("3D/3dmodel.model", zip::write::SimpleFileOptions::default()).unwrap();
    let mut objects = String::new();
    for id in 1..=16 {
        let ten = format!(r#"<component objectid="{}"/>"#, id + 1).repeat(10);
        objects += &format!(r#"<object id="{id}"><components>{ten}</components></object>"#);
    }
    write!(z, r#"<?xml version="1.0"?><model unit="millimeter"><resources>{objects}<object id="17"></object></resources><build><item objectid="1"/></build></model>"#).unwrap();
    let file = z.finish().unwrap().into_inner();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || tell.send(read("bomb.3mf", &file).is_err()));
    match told.recv_timeout(std::time::Duration::from_secs(20)) {
        Ok(refused) => assert!(refused, "a file that names 10^16 parts was opened as if it were whole"),
        Err(_) => panic!("the reader is still counting parts after 20 seconds"),
    }
}

/// A cube of 10 mm, with or without its top and bottom.
fn cube(ends: bool) -> Shape {
    let p: Vec<[f32; 3]> = (0..8).map(|i| [[0., 10., 10., 0.][i % 4], [0., 0., 10., 10.][i % 4], if i < 4 { 0. } else { 10. }]).collect();
    let mut f = vec![[0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7]];
    if ends {
        f.extend([[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]]);
    }
    one("Cube", (p, f))
}

#[test]
fn a_cube_of_steel_turns_as_the_formula_says() {
    // A solid cube of side a and mass m: I = m a² / 6 around each axis through its centre. Steel of 7850 kg/m³ and
    // 10 mm: m = 7.85 g, so I = 7.85 * 100 / 6 = 130.8333 g·mm². The cube stands beside the origin, and that must not count.
    let w = Whole::of(&cube(true));
    for i in w.turns(7850.).unwrap() {
        near(i, 7.85 * 100. / 6., 1e-9);
    }
    // What has no volume has none of this either, and not a zero that somebody could work with.
    assert_eq!(Whole::of(&cube(false)).turns(7850.), None);
}

#[test]
fn a_tube_without_its_ends_has_no_volume() {
    // The closed cube: 10³ = 1000 mm³, and 6·10² = 600 mm².
    let w = Whole::of(&cube(true));
    near(w.volume.unwrap(), 1000., 1e-9);
    near(w.area, 600., 1e-9);
    // Without top and bottom it is four walls of no thickness. The two gaps are as large as each other and look
    // opposite ways, so as arrows they add up to nothing. It is open all the same: no volume, no weight.
    let s = cube(false);
    assert_eq!(s.loose, 8);
    let w = Whole::of(&s);
    assert_eq!((w.volume, w.centre, w.open), (None, None, 1), "an open tube was weighed");
    near(w.area, 400., 1e-9);
}

#[test]
fn a_hairline_crack_still_has_its_volume() {
    // The top has one corner more, in the middle of a side, and the wall below does not know of it. Such an edge
    // counts as loose, and the gap has no width: the cube is still 1000 mm³, with its middle at 5, 5, 5.
    let mut p: Vec<[f32; 3]> = (0..8).map(|i| [[0., 10., 10., 0.][i % 4], [0., 0., 10., 10.][i % 4], if i < 4 { 0. } else { 10. }]).collect();
    p.push([5., 0., 10.]);
    let f = vec![[0, 1, 5], [0, 5, 4], [1, 2, 6], [1, 6, 5], [2, 3, 7], [2, 7, 6], [3, 0, 4], [3, 4, 7], [0, 2, 1], [0, 3, 2], [7, 4, 8], [7, 8, 5], [7, 5, 6]];
    let s = one("Cube", (p, f));
    assert_eq!(s.loose, 3);
    let w = Whole::of(&s);
    near(w.volume.unwrap(), 1000., 1e-9);
    assert!(w.centre.unwrap().iter().all(|x| (x - 5.).abs() < 1e-9), "{:?}", w.centre);
}

/// A plate of 20 mm with a countersunk hole: a bore of 6 mm, 2 mm long, and a cone above it. Some strips of a cone lie on a
/// cylinder too, and stood there as holes that nobody drilled.
#[test]
fn a_cone_is_no_hole_and_the_outside_is_told_too() {
    for steps in [30, 48, 64, 90, 120, 180] {
        for wide in [4., 6., 8.5] {
            let s = one("Plate", turn(&[(0., 10.), (5., 10.), (5., wide), (2., 3.), (0., 3.)], steps));
            assert_eq!(s.loose, 0);
            assert_eq!((holes(&s), rounds(&s)), (vec![(6., 2., 1)], vec![(20., 5., 1)]), "{steps} {wide}");
        }
    }
}

/// A rod with a bore, 20 mm long, and all its edges rounded. The search began at a rounded edge and lost the rod and the bore
/// with it. The edges are no part of their length either.
#[test]
fn a_rounded_edge_takes_no_diameter_with_it() {
    let half = std::f32::consts::FRAC_PI_2;
    for (outer, inner, by, arc, steps) in [(4., 2., 0.5, 12, 90), (4., 2., 0.5, 22, 90), (31.5, 16., 1.5, 22, 60), (4., 3., 0.1, 6, 60), (100., 90., 1., 3, 360)] {
        let edge = |x: f32, r: f32, from: f32| (0..=arc).map(move |k| { let a = from + k as f32 / arc as f32 * half; (x + by * a.cos(), r + by * a.sin()) });
        let line: Vec<(f32, f32)> = edge(20. - by, outer - by, 0.).chain(edge(by, outer - by, half)).chain(edge(by, inner + by, 2. * half)).chain(edge(20. - by, inner + by, 3. * half)).collect::<Vec<_>>().into_iter().rev().collect();
        for back in [false, true] {
            let (points, mut faces) = turn(&line, steps);
            if back { faces.reverse() }
            let s = one("Rod", (points, faces));
            let long = ((20. - 2. * by) as f64 * 100.).round() / 100.;
            assert_eq!((rounds(&s), holes(&s)), (vec![(outer as f64 * 2., long, 1)], vec![(inner as f64 * 2., long, 1)]), "{outer} {by} {arc} {back}");
        }
    }
}

/// A plate with round corners and a slot with half-round ends: pieces of cylinders, and no hole and no round outside.
#[test]
fn a_slot_and_a_round_corner_are_no_holes() {
    let arc = |x: f32, y: f32, r: f32, from: f32, turn: f32| (0..=12).map(move |k| { let a = (from + turn * k as f32 / 12.).to_radians(); (x + r * a.cos(), y + r * a.sin()) });
    let edge: Vec<(f32, f32)> = arc(45., 15., 5., 0., 90.).chain(arc(-45., 15., 5., 90., 90.)).chain(arc(-45., -15., 5., 180., 90.)).chain(arc(45., -15., 5., 270., 90.)).collect();
    let slot: Vec<(f32, f32)> = arc(10., 0., 4., -90., 180.).chain(arc(-10., 0., 4., 90., 180.)).collect();
    let s = one("Plate", sheet(&edge, &[slot, circle(30., 0., 6., 48)], [0.; 3], [1., 0., 0.], [0., 1., 0.], 3.));
    assert_eq!((holes(&s), rounds(&s)), (vec![(6., 3., 1)], vec![]));
}
