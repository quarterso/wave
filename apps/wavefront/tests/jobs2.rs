//! Rows 10, 42, 88, 98, 111, 112 and 136, through the real program. All numbers are made up, and the expected values were worked
//! out by hand:
//! fill: MTF 0.52 at field 0.3 and 0.40 at 0.5; at 0.35, a quarter of the way: 0.52 - 0.25 x 0.12 = 0.49.
//! vergence: content 0.5 m .. 4 m is 2 D .. 0.25 D; the middle is 1.125 D (0.888889 m), worst 0.875 D. A plane at 2 m (0.5 D): worst 1.5 D.
//! pupil: eye pupil 4 mm and 2 mm each way need 8 mm; 10 mm leaves 2 mm.
//! sag: errors are 1 + 2x + 3y + (0.1, -0.1, -0.1, 0.1) um at (0,0), (1,0), (0,1), (1,1). With piston and tilt out the last part is
//! left: pv 0.2, rms 0.1. With piston out only: -2.4, -0.6, 0.4, 2.6: pv 5, rms sqrt(3.26) = 1.805547.

mod common;
use common::{wavefront, Dir};

const GLASS: &str = "glass,nd,vd,cost\nA,1.5168,64.17,1\nB,1.6200,36.3,1.2\nC,1.4875,70.4,4\nD,1.5200,62.0,\n";

#[test]
fn glasses_are_chosen_by_index_dispersion_and_cost() {
    let d = Dir::new("gl1");
    let f = d.file("g.csv", GLASS);
    // A meets all three. B misses vd. C misses cost and nd. D has no cost: not checked.
    let r = wavefront(&["glasses", &f, "nd >= 1.5, vd >= 60, cost <= 3"]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line(" A:").starts_with("MEETS"), "{}", r.out);
    assert!(r.line(" B:").starts_with("OUT"), "{}", r.out);
    assert!(r.line(" C:").starts_with("OUT"), "{}", r.out);
    assert!(r.line(" D:").starts_with("Not checked"), "{}", r.out);
    let r = wavefront(&["glasses", &f, "vd >= 90"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let r = wavefront(&["glasses", &f, "abbe >= 60"]);
    assert_eq!(r.code, 2);
}

#[test]
fn sensors_are_chosen_by_pixel_format_efficiency_and_noise() {
    let d = Dir::new("se1");
    let f = d.file("s.csv", "sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e\nS1,3.45,11.1,65,2.2\nS2,2.4,6.4,72,1.5\nS3,5.5,16,45,8\n");
    let r = wavefront(&["sensors", &f, "pixel <= 3.45 um, diagonal >= 6 mm, qe >= 60 %, read noise <= 2 e"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line(" S2:").starts_with("MEETS"), "{}", r.out);
    assert!(r.line(" S1:").contains("read noise 2.2"), "{}", r.out);
    assert!(r.line(" S3:").starts_with("OUT"), "{}", r.out);
    // A unit that is left out is refused.
    assert_eq!(wavefront(&["sensors", &f, "pixel <= 3.45"]).code, 2);
}

#[test]
fn a_gap_is_filled_and_said_to_be_filled() {
    let d = Dir::new("fi1");
    let f = d.file("m.csv", "quantity,frequency,field,value,unit\nmtf,30 lp/mm,0.3,0.52,\nmtf,30 lp/mm,0.5,0.40,\n");
    let r = wavefront(&["fill", &f, "mtf, frequency 30 lp/mm, field 0.35"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("FILLED mtf");
    assert!(l.contains("0.49") && l.contains("It is not a measurement"), "{l}");
    let r = wavefront(&["fill", &f, "mtf, frequency 30 lp/mm, field 0.7"]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert_eq!(wavefront(&["fill", &f, "mtf, frequency 30 lp/mm, field 0.35, >= 0.4"]).code, 2);
}

#[test]
fn vergence_conflict_and_the_place_of_the_focal_plane() {
    let r = wavefront(&["vergence", "content", "0.5", "m", "..", "4", "m,", "conflict", "<=", "1", "D"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("best focal plane").contains("0.888889 m"), "{}", r.out);
    assert!(r.line("PASS conflict").contains("0.875 D"), "{}", r.out);
    let r = wavefront(&["vergence", "content 0.5 m .. 4 m, focal plane 2 m, conflict <= 1 D"]);
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.out.contains("1.5 D"), "{}", r.out);
}

#[test]
fn the_exit_pupil_takes_the_eye_pupil_or_not() {
    let r = wavefront(&["pupil", "exit pupil 10 mm, eye pupil 4 mm, decentre 2 mm, eye relief 18 mm, eye relief >= 15 mm"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("pupil match").contains("spare 2 mm"), "{}", r.out);
    let r = wavefront(&["pupil", "exit pupil 7 mm, eye pupil 4 mm, decentre 2 mm, eye relief 18 mm, eye relief >= 15 mm"]);
    assert_eq!(r.code, 3, "{}", r.out);
    let r = wavefront(&["pupil", "exit pupil 10 mm, eye pupil 4 mm, decentre 2 mm, eye relief 18 mm"]);
    assert_eq!(r.code, 5, "{}", r.out);
}

const DRAWING: &str = "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,-50,2,air\n3,inf,10,air\n";

#[test]
fn a_drawing_is_reconciled_with_the_design() {
    let d = Dir::new("rc1");
    let a = d.file("drawing.csv", DRAWING);
    let b = d.file("design.csv", &DRAWING.replace("1,50,4", "1,50.00,4.0"));
    assert_eq!(wavefront(&["reconcile", &a, &b]).code, 0);
    let c = d.file("other.csv", &DRAWING.replace("2,-50,2", "2,50,2").replace("N-BK7", "N-SF5"));
    let r = wavefront(&["reconcile", &a, &c]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("surface 1").contains("N-SF5"), "{}", r.out);
    assert!(r.line("surface 2").contains("radius -50"), "{}", r.out);
    let short = d.file("short.csv", "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,-50,2,air\n");
    assert_eq!(wavefront(&["reconcile", &a, &short]).code, 3);
}

#[test]
fn a_measured_sag_against_its_design() {
    let d = Dir::new("sg1");
    let a = d.file("design.csv", "x_mm,y_mm,sag_um\n0,0,0\n1,0,0\n0,1,0\n1,1,0\n");
    let b = d.file("measured.csv", "x_mm,y_mm,sag_um\n0,0,1.1\n1,0,2.9\n0,1,3.9\n1,1,6.1\n");
    let r = wavefront(&["sag", &a, &b, "remove piston tilt, pv <= 0.3 um, rms <= 0.15 um"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("pv 0.2 um, rms 0.1 um"), "{}", r.out);
    let r = wavefront(&["sag", &a, &b, "remove piston, pv <= 2 um"]);
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.out.contains("pv 5 um, rms 1.805547 um"), "{}", r.out);
    let part = d.file("part.csv", "x_mm,y_mm,sag_um\n0,0,1.1\n1,0,2.9\n0,1,3.9\n");
    assert_eq!(wavefront(&["sag", &a, &part, "remove piston, pv <= 9 um"]).code, 5);
    assert_eq!(wavefront(&["sag", &a, &b, "pv <= 9 um"]).code, 2);
}

#[test]
fn a_cut_file_is_not_checked_and_no_fail() {
    let d = Dir::new("cu1");
    // Without its line end the last glass is not used: it may be the one that meets, so no FAIL for the table.
    let g = d.file("g.csv", GLASS.trim_end());
    let r = wavefront(&["glasses", &g, "vd >= 90"]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let a = d.file("drawing.csv", DRAWING);
    let b = d.file("design.csv", DRAWING.trim_end());
    let r = wavefront(&["reconcile", &a, &b]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("surface 3").starts_with("Not checked"), "{}", r.out);
    assert_eq!(wavefront(&["reconcile", &b, &a]).code, 5);
}
