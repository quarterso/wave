//! A file name and the cells in one pair of quotes: `wave merit LENS.csv "INDEX.csv, wavelength 587.6 nm"` gave the error of Windows for a
//! path that it cannot hold. Now the answer shows the line as it should be.

mod common;

use common::{wavefront, Dir};

const LENS: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,G,6\n2,-50,46,air,6\n";
const INDEX: &str = "glass,wavelength_nm,index\nG,587.6,1.5168\n";
const CELLS: &str = "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, target focal length 49 mm within 10 mm, merit <= 1";

#[test]
fn the_index_file_and_the_cells_in_one_argument() {
    let d = Dir::new("quotes");
    let (lens, index) = (d.file("lens.csv", LENS), d.file("index.csv", INDEX));
    let shown = |args: &[&str]| {
        let r = wavefront(args);
        assert!(r.code == 2 && r.out.is_empty(), "{args:?}: {}{}", r.out, r.err);
        assert!(!r.err.contains("os error"), "{}", r.err);
        r.err
    };
    let e = shown(&["merit", &lens, &format!("{index}, {CELLS}")]);
    assert!(e.contains(&format!("\"{CELLS}\"")) && e.contains("index.csv") && e.contains("Write each file name on its own"), "{e}");
    // Everything in one argument.
    let e = shown(&["merit", &format!("{lens}, {index}, {CELLS}")]);
    assert!(e.contains("wave merit ") && e.contains(&format!(" \"{CELLS}\"")), "{e}");
    let e = shown(&["coating", "curve.csv, reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s"]);
    assert!(e.contains("wave coating curve.csv \"reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s\""), "{e}");
    let e = shown(&["rays", "lens.csv,index.csv", "wavelength 587.6 nm"]);
    assert!(e.contains("wave rays lens.csv index.csv \"wavelength 587.6 nm\""), "{e}");
    // The word that says what is asked stays in the line.
    let e = shown(&["tolerate", "yield", "lens.csv", "index.csv", "list.csv, wavelength 587.6 nm"]);
    assert!(e.contains("wave tolerate yield lens.csv index.csv list.csv \"wavelength 587.6 nm\""), "{e}");
    // No file at all: "587.6 nm" is no file name.
    let e = shown(&["zernike", "wavelength 587.6 nm, order 4"]);
    assert!(e.contains("is not a file name") && !e.contains("holds a file name"), "{e}");
    let e = shown(&["history", "show", "design.log, 3"]);
    assert!(e.contains("wave history show design.log \"3\""), "{e}");
}

#[test]
fn the_right_form_still_goes_through() {
    let d = Dir::new("quotes-right");
    let (lens, index) = (d.file("lens.csv", LENS), d.file("index.csv", INDEX));
    let r = wavefront(&["merit", &lens, &index, CELLS]);
    assert_ne!(r.code, 2, "{}{}", r.out, r.err);
    // A comma behind a file name was allowed and still is.
    let r = wavefront(&["merit", &format!("{lens},"), &format!("{index},"), CELLS]);
    assert_ne!(r.code, 2, "{}{}", r.out, r.err);
    // A file whose name has a comma is a file.
    let odd = d.file("lens, first.csv", LENS);
    let r = wavefront(&["merit", &odd, &index, CELLS]);
    assert_ne!(r.code, 2, "{}{}", r.out, r.err);
    // A name with a comma that is not there is said to be missing.
    let r = wavefront(&["zernike", "no,such.csv", "order 4, noll, z4 <= 0.6 nm"]);
    assert!(r.code == 2 && r.err.contains("no,such.csv") && !r.err.contains("is not a file name"), "{}{}", r.out, r.err);
}
