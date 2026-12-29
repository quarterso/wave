//! Row 105 (round 8): `wave swim TABLE.csv, swim <= 3 arcmin` from a made-up distortion table at three pupil positions.
//! One meridian: pupil at -2, 0 and +2 mm; field points 0, 10 and 20 deg; where each appears (deg):
//!   pupil -2: 0, 9.980, 19.950     pupil 0: 0, 10, 20     pupil 2: 0, 10.030, 20.060
//! Field 10: largest change 10.030 - 9.980 = 0.050 deg = 3.0 arcmin (pupils -2 and 2); field 20: 20.060 - 19.950 = 0.110 deg = 6.6 arcmin
//! (-2 and 2); field 0: 0. So swim = 6.6 arcmin at field 20. Rates (arcmin per mm): field 20: 3.0/2 = 1.5 (-2, 0), 6.6/4 = 1.65 (-2, 2),
//! 3.6/2 = 1.8 (0, 2); field 10: 0.6, 0.75, 0.9. So swim rate = 1.8 arcmin/mm at field 20 between 0 and 2 mm.
//! Two dimensions: pupils (0,0), (2,0), (0,2) mm; field point (10, 0) deg appears at (10, 0), (10.03, 0.04), (9.99, 0.03) deg.
//! Distances: sqrt(0.03^2 + 0.04^2) = 0.05 deg = 3.0 arcmin (pupils (0,0) and (2,0), 2 mm apart: 1.5 arcmin/mm), 1.8974 arcmin, 2.4739 arcmin.
//! Checked with a short Python script (math.hypot) on 22 December.

mod common;
use common::{wavefront, Dir, Run};

const ONE_D: &str = "pupil_x_mm,field_x_deg,seen_x_deg
-2,0,0
-2,10,9.980
-2,20,19.950
0,0,0
0,10,10
0,20,20
2,0,0
2,10,10.030
2,20,20.060
";

const TWO_D: &str = "pupil_x_mm,pupil_y_mm,field_x_deg,field_y_deg,seen_x_deg,seen_y_deg
0,0,10,0,10,0
2,0,10,0,10.03,0.04
0,2,10,0,9.99,0.03
";

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("swim.csv", text);
    // These tables are for an image at infinity, where nothing has parallax.
    wavefront(&["swim", &f, &format!("{spec}, image distance infinity")])
}

#[test]
fn swim_and_swim_rate_along_one_meridian() {
    let d = Dir::new("sw1");
    let r = go(&d, ONE_D, "swim <= 7 arcmin, swim rate <= 2 arcmin/mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave swim: swim.csv (9 rows, 3 pupil positions, 3 field points, one line, x only)"), "{}", r.out);
    let s = r.line("swim <= 7 arcmin");
    assert!(s.starts_with("PASS ") && s.contains("6.600 arcmin (field point 20 deg, between the pupil positions -2 mm and 2 mm; margin 0.400 arcmin); 3 pupil positions and 3 field points in the file"), "{s}");
    let q = r.line("swim rate <=");
    assert!(q.starts_with("PASS ") && q.contains("1.800 arcmin/mm (field point 20 deg, between the pupil positions 0 mm and 2 mm; margin 0.200 arcmin/mm)"), "{q}");
}

#[test]
fn exactly_at_the_limit_holds_and_just_past_it_fails() {
    let d = Dir::new("sw2");
    for (spec, word, code, has) in [
        ("swim <= 6.6 arcmin", "swim <=", 0, "margin 0.000 arcmin"),
        ("swim <= 6.5 arcmin", "swim <=", 3, "margin -0.100 arcmin"),
        ("swim <= 0.11 deg", "swim <=", 0, "margin 0.000 arcmin"),
        ("swim <= 0.1 deg", "swim <=", 3, "margin -0.600 arcmin"),
        ("swim rate <= 1.8 arcmin/mm", "swim rate", 0, "margin 0.000 arcmin/mm"),
        ("swim rate <= 1.7 arcmin/mm", "swim rate", 3, "margin -0.100 arcmin/mm"),
        ("swim rate <= 0.03 deg/mm", "swim rate", 0, "margin 0.000 arcmin/mm"),
    ] {
        let r = go(&d, ONE_D, spec);
        assert_eq!(r.code, code, "{spec}: {}{}", r.out, r.err);
        assert!(r.line(word).contains(has), "{spec}: {}", r.out);
    }
}

#[test]
fn two_dimensions_and_the_arcminute_form_of_the_table() {
    let d = Dir::new("sw3");
    let r = go(&d, TWO_D, "swim <= 3 arcmin, swim rate <= 1.5 arcmin/mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("one line, x only") == false && r.out.contains("x and y"), "{}", r.out);
    let s = r.line("swim <= 3 arcmin");
    assert!(s.contains("3.000 arcmin (field point (10, 0) deg, between the pupil positions (0, 0) mm and (2, 0) mm; margin 0.000 arcmin)"), "{s}");
    let r = go(&d, TWO_D, "swim <= 2.9 arcmin");
    assert_eq!(r.code, 3, "{}", r.out);
    // The same table with where the points appear in arcminutes: 60 times the degrees.
    let arc = "pupil_x_mm,pupil_y_mm,field_x_deg,field_y_deg,seen_x_arcmin,seen_y_arcmin\n0,0,10,0,600,0\n2,0,10,0,601.8,2.4\n0,2,10,0,599.4,1.8\n";
    let r = go(&d, arc, "swim <= 3 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("swim <= 3 arcmin").contains("3.000 arcmin"), "{}", r.out);
}

#[test]
fn a_field_point_missing_at_a_pupil_position_is_never_filled_in() {
    let d = Dir::new("sw4");
    let cut: String = ONE_D.lines().filter(|l| *l != "2,20,20.060").map(|l| format!("{l}\n")).collect();
    let r = go(&d, &cut, "swim <= 5 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    let l = r.line("Not checked");
    assert!(l.contains("every pair that could be compared holds (largest 3.000 arcmin") && l.contains("the field point 20 deg has no row at the pupil position 2 mm: it is never filled in"), "{l}");
    // What is there already fails: that stays a FAIL.
    let r = go(&d, &cut, "swim <= 2 arcmin");
    assert_eq!(r.code, 3, "{}", r.out);
    // One pupil position is no swim at all.
    let one = "pupil_x_mm,field_x_deg,seen_x_deg\n0,0,0\n0,10,10\n";
    let r = go(&d, one, "swim <= 5 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("1 pupil position in the file: swim is a change between at least 2"), "{}", r.out);
}

#[test]
fn bad_tables_and_limits_are_refused_with_exit_code_2_and_a_cut_file_is_not_a_pass() {
    let d = Dir::new("sw5");
    let head = "pupil_x_mm,field_x_deg,seen_x_deg\n";
    for (name, text, why) in [
        ("empty file", String::new(), "no heading line"),
        ("header only", head.to_string(), "no data rows"),
        ("NaN", format!("{head}0,10,NaN\n"), "is not a number"),
        ("infinity", format!("{head}0,10,inf\n"), "is not a number"),
        ("blank", format!("{head}0,10,\n"), "blank"),
        ("text", format!("{head}0,10,here\n"), "is not a number"),
        ("decimal comma", format!("{head}0,10,9,98\n"), "4 cells"),
        ("a point twice", format!("{head}0,10,10\n0,10,10.01\n"), "is given twice; nothing is averaged"),
        ("an unknown column", "pupil_x_mm,field_x_deg,seen_x_deg,note\n0,10,10,a\n".to_string(), "not one that this command reads"),
        ("no pupil column", "field_x_deg,seen_x_deg\n10,10\n".to_string(), "no pupil_x_mm"),
        ("no field column", "pupil_x_mm,seen_x_deg\n0,10\n".to_string(), "no field_x_deg"),
        ("no seen column", "pupil_x_mm,field_x_deg\n0,10\n".to_string(), "seen_x_deg and seen_x_arcmin"),
        ("seen in two units", "pupil_x_mm,field_x_deg,seen_x_deg,seen_x_arcmin\n0,10,10,600\n".to_string(), "seen_x_deg and seen_x_arcmin"),
        ("half a set of y columns", "pupil_x_mm,pupil_y_mm,field_x_deg,seen_x_deg\n0,0,10,10\n".to_string(), "come together or not at all"),
        ("pupil in degrees", "pupil_x_deg,field_x_deg,seen_x_deg\n0,10,10\n".to_string(), "not one that this command reads"),
        ("a column twice", "pupil_x_mm,pupil_x_mm,field_x_deg,seen_x_deg\n0,0,10,10\n".to_string(), "stands twice"),
    ] {
        let r = go(&d, &text, "swim <= 3 arcmin");
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{name}: {}", r.err);
    }
    for (spec, why) in [
        ("swim >= 3 arcmin", "takes <="),
        ("swim <= 3", "arcmin or deg"),
        ("swim <= 3 mm", "arcmin or deg"),
        ("swim <= -3 arcmin", "0 or more"),
        ("swim rate <= 1 arcmin", "arcmin/mm or deg/mm"),
        ("swim <= 3 arcmin, swim <= 4 arcmin", "swim is given twice"),
        ("shimmer <= 3 arcmin", "not a quantity of swim"),
        ("swim 3 arcmin", "no >= or <="),
        ("swim <= 3 arcmin, image distance 2 m", "image distance is given twice"),
        ("swim <= 3 arcmin, image distance 0 m", "write image distance 1.5 m"),
        ("swim <= 3 arcmin, image distance 2", "write image distance 1.5 m"),
    ] {
        let r = go(&d, ONE_D, spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let cut = ONE_D.trim_end().to_string();
    let r = go(&d, &cut, "swim <= 7 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
    let r = wavefront(&["swim", "/nonexistent/s.csv", "swim <= 3 arcmin"]);
    assert_eq!(r.code, 2, "{}", r.err);
    let f = d.file("s.csv", ONE_D);
    let r = wavefront(&["swim", &f]);
    assert_eq!(r.code, 2, "a limit is needed: {}", r.err);
    let r = wavefront(&["swim", &f, "image distance infinity"]);
    assert!(r.code == 2 && r.err.contains("needs a limit"), "{}{}", r.out, r.err);
    let r = wavefront(&["swim", &f, "swim <= 7 arcmin, image distance infinity", "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}

#[test]
fn the_parallax_of_a_near_image_is_no_swim() {
    // Worked out in Python: points that stand still 1500 mm away at 0, 10 and 20 deg, seen from pupils at -2, 0 and 2 mm:
    // atan(tan f - p / 1500). The eye that moves 4 mm sees 2 atan(2 / 1500) = 9.167 arcmin of shift at field 0, as it does with a real object.
    let still = "pupil_x_mm,field_x_deg,seen_x_deg
-2,0,0.076394
-2,10,10.074074
-2,20,20.067429
0,0,0
0,10,10
0,20,20
2,0,-0.076394
2,10,9.925892
2,20,19.932513
";
    let d = Dir::new("sw6");
    let f = d.file("still.csv", still);
    let r = wavefront(&["swim", &f, "swim <= 3 arcmin, image distance 1.5 m"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS swim").contains("0.000 arcmin (field point"), "{}", r.out);
    // Without the image distance there is no answer, only the shift with the parallax in it.
    let r = wavefront(&["swim", &f, "swim <= 3 arcmin"]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked swim").contains("the image distance was not typed") && r.line("Not checked swim").contains("9.167 arcmin"), "{}", r.out);
    assert_eq!(wavefront(&["swim", &f, "swim <= 20 arcmin"]).code, 5);
    // A picture at 1.5 m that is always seen under the same angle moves along with the eye: that is 9.167 arcmin of swim.
    let glued = d.file("glued.csv", "pupil_x_mm,field_x_deg,seen_x_deg\n-2,0,0\n2,0,0\n");
    let r = wavefront(&["swim", &glued, "swim <= 3 arcmin, image distance 1500 mm"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL swim").contains("9.167 arcmin"), "{}", r.out);
}
