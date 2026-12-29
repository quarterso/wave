//! Row 35: a starting design from a library of lenses, through the real program. The lenses are made up.

mod common;
use common::{wavefront, Dir};

const HEAD: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n";

/// Paraboloid and sphere mirrors are lenses with a spot that is known by hand: a paraboloid has none on the axis.
fn library(d: &Dir) -> String {
    d.file("para.csv", &format!("{HEAD}1,-200,-100,mirror,30,-1\n"));
    d.file("ball.csv", &format!("{HEAD}1,-400,-200,mirror,60,0\n"));
    d.file("small.csv", &format!("{HEAD}1,-200,-100,mirror,5,-1\n"));
    d.file("minus.csv", &format!("{HEAD}1,-50,2,G,10,0\n2,50,10,air,10,0\n"));
    d.file("index.csv", "glass,wavelength_nm,index\nG,587.6,1.5\n");
    d.file("library.csv", "name,lens,index,stop,source\nBall,ball.csv,index.csv,1,made up 1\nParaboloid,para.csv,index.csv,1,made up 2\nSmall,small.csv,index.csv,1,made up 3\nMinus,minus.csv,index.csv,1,made up 4\n")
}

#[test]
fn row_35_a_starting_design_from_a_library() {
    let d = Dir::new("j35");
    let file = library(&d);
    let to = d.0.join("start.csv").to_string_lossy().into_owned();
    let line = "focal length 50 mm, f number 5, field 0 deg, wavelength 587.6 nm";
    let r = wavefront(&["start", &file, line, "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // The paraboloid is first. 100 mm became 50 mm.
    assert!(r.line("1. Paraboloid").contains("scaled by 0.500 from 100.000 mm; worst rms spot 0.000 um") && r.line("1. Paraboloid").contains("made up 2"), "{}", r.out);
    assert!(r.line("2. Ball").contains("scaled by 0.250 from 200.000 mm"), "{}", r.out);
    // A beam of 10 mm does not go through the small one, which is 5 mm wide after scaling; a lens that spreads light is out.
    assert!(r.line("Out Small").contains("semi diameter") && r.line("Out Minus").contains("does not collect light"), "{}", r.out);
    // The file is the scaled lens, and wave rays finds the same picture.
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(text.lines().nth(1).unwrap().starts_with("1,-100,"), "{text}");
    let again = wavefront(&["rays", &to, &d.0.join("index.csv").to_string_lossy(), "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus as drawn, spot rms <= 0.01 um"]);
    assert_eq!(again.code, 0, "{}{}", again.out, again.err);
    assert!(again.out.contains("focal length 50.000 mm"), "{}", again.out);
    // At a field of 5 deg the paraboloid has coma, and a limit that no lens meets is a FAIL.
    let r = wavefront(&["start", &file, "focal length 50 mm, f number 5, field 0 deg, field 5 deg, wavelength 587.6 nm, spot rms <= 1 um"]);
    assert!(r.code == 3 && r.out.contains("it breaks spot rms"), "{}{}", r.out, r.err);
    // A lens without a source is listed and never chosen.
    let bare = d.file("bare.csv", "name,lens,index,stop,source\nParaboloid,para.csv,index.csv,1,\n");
    let r = wavefront(&["start", &bare, line]);
    assert!(r.code == 5 && r.line("Not checked Paraboloid").contains("no source"), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["start", &file, "focal length 50 mm, field 0 deg, wavelength 587.6 nm"]).code, 2);
}
