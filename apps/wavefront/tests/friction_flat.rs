//! A flat surface is written the same way everywhere: inf, infinity or flat. `wave calc train` took only flat, and refused
//! "surface inf to 1.62004". The numbers are worked out by hand.

mod common;

use common::{wavefront, Dir};

const FLAT: [&str; 10] = ["inf", "infinity", "flat", "INF", "Infinity", "Flat", "plano", "plane", "-inf", "inf mm"];

// A flat first face and R -50 mm behind it: f = 50 / (1.62004 - 1) = 80.6400 mm.
#[test]
fn a_flat_surface_in_a_train() {
    for w in FLAT {
        let line = |limit: &str| format!("train, space 300 mm, surface {w} to 1.62004, space 5 mm, surface -50 mm to 1, efl {limit}");
        let r = wavefront(&["calc", &line("80.63 .. 80.65 mm")]);
        assert_eq!(r.code, 0, "{w}: {}{}", r.out, r.err);
        assert_eq!(wavefront(&["calc", &line("<= 80 mm")]).code, 3, "{w}");
    }
    for w in ["round", "0 mm", "inf deg", "info", "50"] {
        let r = wavefront(&["calc", &format!("train, space 300 mm, surface {w} to 1.62004, efl >= 1 mm")]);
        assert!(r.code == 2 && r.out.is_empty(), "{w}: {}{}", r.out, r.err);
    }
    assert!(wavefront(&["calc", "train, surface round to 1.5"]).err.contains("a flat surface is inf or flat"));
}

// The sag of R 50 at 6 mm is 50 - sqrt(2500 - 36) = 0.361306 mm, and of a flat face 0: the edge of 4 mm of glass is 3.639 mm.
#[test]
fn a_flat_surface_in_a_lens_file_and_in_a_change_of_it() {
    let lens = |r: &str| format!("surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,{r},4,N-BK7,6\n2,-50,46,air,6\n");
    for (i, w) in FLAT.iter().enumerate() {
        let d = Dir::new(&format!("flat-lens{i}"));
        let (a, b, round) = (d.file("a.csv", &lens(w)), d.file("b.csv", &lens("inf")), d.file("round.csv", &lens("50")));
        let r = wavefront(&["prescription", &a]);
        assert!(r.code == 0 && r.line("PASS surface 1").contains("3.639 mm"), "{w}: {}{}", r.out, r.err);
        let r = wavefront(&["prescription", &round, &format!("set 1 radius {w} thickness 4 mm")]);
        assert!(r.code == 0 && r.line("PASS surface 1").contains("3.639 mm"), "{w}: {}{}", r.out, r.err);
        assert_eq!(wavefront(&["reconcile", &a, &b]).code, 0, "{w}");
        // A flat drawing is not a curved design.
        assert_eq!(wavefront(&["reconcile", &a, &round]).code, 3, "{w}");
    }
    // A thickness is never flat.
    let d = Dir::new("flat-thick");
    let text = |t: &str| format!("surface,radius_mm,thickness_mm,glass\n1,50,{t},N-BK7\n2,-50,46,air\n");
    let (a, b) = (d.file("a.csv", &text("flat")), d.file("b.csv", &text("4")));
    let r = wavefront(&["reconcile", &a, &b]);
    assert!(r.code == 2 && r.err.contains("thickness"), "{}{}", r.out, r.err);
}

// At x 3, y 4 mm the term x2y0 = 0.5 gives 0.5 x 0.3^2 = 0.045 mm, and a flat base adds nothing. R 100 adds 0.125.
#[test]
fn a_flat_base_under_a_freeform_surface() {
    let d = Dir::new("flat-free");
    for w in FLAT {
        let f = d.file("s.csv", &format!("term,value\nradius,{w}\nnormalization,10\nx2y0,0.5\n"));
        let r = wavefront(&["freeform", &f, "at 3 4 mm"]);
        assert!(r.code == 0 && r.line("Sag sag at 3 4 mm").ends_with(": 0.045 mm"), "{w}: {}{}", r.out, r.err);
    }
    let f = d.file("s.csv", "term,value\nradius,round\nnormalization,10\nx2y0,0.5\n");
    assert_eq!(wavefront(&["freeform", &f, "at 3 4 mm"]).code, 2);
}

#[test]
fn a_flat_surface_on_a_drawing() {
    let d = Dir::new("flat-iso");
    let go = |r: &str| {
        let f = d.file("drawing.txt", &format!("surface 1, radius {r}\nsurface 1, 3/3(1/0.5); l = 546.07 nm\n"));
        let r = wavefront(&["iso", &f]);
        (r.code, r.out)
    };
    let (code, out) = go("inf");
    assert_ne!(code, 2, "{out}");
    for w in FLAT {
        assert_eq!(go(w).0, code, "{w}");
    }
    assert_eq!(go("round").0, 2);
}
