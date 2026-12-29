//! Row 65 (round 8): `wave exclusion CURVE.csv, source sun, rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg`.
//! Made-up measured curve (angle off the axis in deg, rejection in dB), 16 rows:
//!   a: 1  2  5  10 15 20 25 30 35 40 45 50 60 70 80 90
//!   r: 20 28 38 47 53 58 62 66 70 63 72 74 77 80 82 85      (a ghost dip of 63 dB at 40 deg)
//! PST = 10^(-r/10): 62 dB is 6.310e-7, 58 dB is 1.585e-6 (worked in Python).
//! 25 .. 90 deg: 10 samples, the lowest is 62 at 25 deg: margin 2 dB over 60. The last sample under 60 dB is 58 at 20 deg and the next is 62
//! at 25 deg: the curve crosses 60 at 20 + (60 - 58)/(62 - 58) x 5 = 22.5 deg. For 65 dB the last one under is 63 at 40 deg, the next 72 at
//! 45: 40 + (65 - 63)/(72 - 63) x 5 = 41.11 deg. 45 .. 90 has 6 samples (the lowest 72 at 45). 27 deg lies between 25 (62) and 30 (66).

mod common;
use common::{wavefront, Dir, Run};

const A: [f64; 16] = [1., 2., 5., 10., 15., 20., 25., 30., 35., 40., 45., 50., 60., 70., 80., 90.];
const R: [f64; 16] = [20., 28., 38., 47., 53., 58., 62., 66., 70., 63., 72., 74., 77., 80., 82., 85.];

fn curve(form: &str) -> String {
    let mut s = match form {
        "rejection_db" => "angle_deg,rejection_db\n".to_string(),
        "pst_db" => "angle_deg,pst_db\n".to_string(),
        _ => "angle_deg,pst\n".to_string(),
    };
    for i in 0..16 {
        let v = match form {
            "rejection_db" => R[i],
            "pst_db" => -R[i],
            _ => 10f64.powf(-R[i] / 10.),
        };
        s.push_str(&format!("{},{:e}\n", A[i], v));
    }
    s
}

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("curve.csv", text);
    wavefront(&["exclusion", &f, spec])
}

#[test]
fn rejection_from_the_exclusion_angle_out_and_the_angle_the_curve_really_has() {
    let d = Dir::new("ex1");
    let r = go(&d, &curve("rejection_db"), "source sun, rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave exclusion: curve.csv (16 samples from 1 to 90 deg off the axis)"), "{}", r.out);
    let l = r.line("PASS ");
    assert!(l.contains("sun: rejection >= 60 dB from 25 to 90 deg") && l.contains("lowest 62.00 dB rejection (PST 6.310e-7) at 25 deg (margin 2.00 dB), 10 samples inside"), "{l}");
    let i = r.line("INFO ");
    assert!(i.contains("sun: exclusion angle for 60 dB") && i.contains("between 20 and 25 deg") && i.contains("about 22.50 deg by a straight line in dB"), "{i}");
    // 65 dB from 45 deg out holds (the dip at 40 deg lies inside); the angle that the curve has for 65 dB is 41.11.
    let r = go(&d, &curve("rejection_db"), "rejection >= 65 dB, exclusion angle <= 45 deg, out to 90 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("lowest 72.00 dB rejection") && r.line("PASS ").contains("(margin 7.00 dB), 6 samples inside"), "{}", r.out);
    assert!(r.line("INFO ").contains("between 40 and 45 deg") && r.line("INFO ").contains("about 41.11 deg"), "{}", r.out);
    // From 30 deg the dip of 63 at 40 deg fails 65.
    let r = go(&d, &curve("rejection_db"), "rejection >= 65 dB, exclusion angle <= 30 deg, out to 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("lowest 63.00 dB rejection") && r.line("FAIL ").contains("at 40 deg (margin -2.00 dB); 1 of 9 samples fail"), "{}", r.out);
}

#[test]
fn exactly_at_the_limit_holds_and_just_past_it_fails() {
    let d = Dir::new("ex2");
    let r = go(&d, &curve("rejection_db"), "rejection >= 62 dB, exclusion angle <= 25 deg, out to 90 deg");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("(margin 0.00 dB)"), "{}", r.out);
    let r = go(&d, &curve("rejection_db"), "rejection >= 62.5 dB, exclusion angle <= 25 deg, out to 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("(margin -0.50 dB)"), "{}", r.out);
}

#[test]
fn the_same_curve_as_pst_or_pst_in_db_gives_the_same_answer() {
    let d = Dir::new("ex3");
    let spec = "rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg";
    let base = go(&d, &curve("rejection_db"), spec);
    for form in ["pst_db", "pst"] {
        let r = go(&d, &curve(form), spec);
        assert_eq!(r.code, 0, "{form}: {}{}", r.out, r.err);
        assert_eq!(r.line("PASS "), base.line("PASS "), "{form}");
        assert_eq!(r.line("INFO "), base.line("INFO "), "{form}");
    }
}

#[test]
fn a_point_between_samples_holds_only_when_both_samples_hold() {
    let d = Dir::new("ex4");
    // 27 deg lies between 25 (62) and 30 (66).
    let r = go(&d, &curve("rejection_db"), "rejection >= 60 dB, exclusion angle <= 27 deg, out to 90 deg");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("lowest 62.00 dB rejection (PST 6.310e-7) at 25 deg") && r.line("PASS ").contains("27 deg lies between the samples at 25 and 30 deg; both hold"), "{}", r.out);
    let r = go(&d, &curve("rejection_db"), "rejection >= 63 dB, exclusion angle <= 27 deg, out to 90 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("27 deg lies between the samples at 25 and 30 deg, and the one at 25 deg gives 62.00 dB rejection (PST 6.310e-7) against 63 dB"), "{}", r.out);
}

#[test]
fn a_curve_that_does_not_reach_the_range_or_samples_too_few_or_too_far_apart_is_not_checked() {
    let d = Dir::new("ex5");
    let r = go(&d, &curve("rejection_db"), "rejection >= 60 dB, exclusion angle <= 25 deg, out to 120 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the curve covers 1 to 90 deg and 25 to 120 deg is asked"), "{}", r.out);
    assert!(r.line("INFO ").contains("the curve ends at 90 deg, before 120 deg"), "{}", r.out);
    let r = go(&d, &curve("rejection_db"), "rejection >= 10 dB, exclusion angle <= 0.5 deg, out to 90 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    let r = go(&d, &curve("rejection_db"), "rejection >= 60 dB, exclusion angle <= 60 deg, out to 90 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("4 samples in the range: at least 5 are needed"), "{}", r.out);
    let sparse = "angle_deg,rejection_db\n5,70\n10,70\n20,70\n45,70\n90,70\n";
    let r = go(&d, sparse, "rejection >= 60 dB, exclusion angle <= 5 deg, out to 90 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured for 45 deg after 45 deg, more than a quarter of the range"), "{}", r.out);
    // A sample every degree, and none from 40 to 50: a ghost may stand there.
    let swept = (1..=90).filter(|i| !(41..50).contains(i)).fold("angle_deg,rejection_db\n".to_string(), |s, i| s + &format!("{i},70\n"));
    let r = go(&d, &swept, "rejection >= 60 dB, exclusion angle <= 5 deg, out to 90 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured from 40 to 50 deg"), "{}", r.out);
    // A sample that fails is still a FAIL however sparse.
    let r = go(&d, sparse, "rejection >= 80 dB, exclusion angle <= 5 deg, out to 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    // A curve whose last sample fails has no exclusion angle at all.
    let r = go(&d, "angle_deg,rejection_db\n5,70\n10,70\n20,70\n45,70\n90,40\n", "rejection >= 60 dB, exclusion angle <= 5 deg, out to 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("INFO ").contains("none: the sample at 90 deg gives 40.00 dB rejection"), "{}", r.out);
}

#[test]
fn every_part_of_a_line_is_typed_and_a_limits_file_has_one_line_for_each_source() {
    let d = Dir::new("ex6");
    let f = d.file("curve.csv", &curve("rejection_db"));
    let lim = d.file("limits.txt", "# sun and moon\nsource sun, rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg\nsource moon, rejection >= 50 dB, exclusion angle <= 20 deg, out to 90 deg\n");
    let r = wavefront(&["exclusion", &f, &lim]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("moon: rejection >= 50 dB from 20 to 90 deg").starts_with("PASS "), "{}", r.out);
    for (spec, why) in [
        ("exclusion angle <= 25 deg, out to 90 deg", "needs all three"),
        ("rejection >= 60 dB, out to 90 deg", "needs all three"),
        ("rejection >= 60 dB, exclusion angle <= 25 deg", "needs all three"),
        ("rejection >= 60 dB, exclusion angle <= 25 deg, out to 20 deg", "must be larger than the exclusion angle"),
        ("rejection <= 60 dB, exclusion angle <= 25 deg, out to 90 deg", "takes >="),
        ("rejection >= 60, exclusion angle <= 25 deg, out to 90 deg", "in dB"),
        ("rejection >= -60 dB, exclusion angle <= 25 deg, out to 90 deg", "0 dB or more"),
        ("rejection >= 60 dB, exclusion angle >= 25 deg, out to 90 deg", "a smaller angle is better"),
        ("rejection >= 60 dB, exclusion angle <= 25, out to 90 deg", "a smaller angle is better"),
        ("rejection >= 60 dB, exclusion angle <= 25 deg, out to 90", "in degrees"),
        ("rejection >= 60 dB, rejection >= 70 dB, exclusion angle <= 25 deg, out to 90 deg", "two rejections"),
        ("rejection >= 60 dB, exclusion angle <= 25 deg, exclusion angle <= 20 deg, out to 90 deg", "two exclusion angles"),
        ("source, rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg", "named once"),
        ("flare >= 60 dB, exclusion angle <= 25 deg, out to 90 deg", "not a quantity here"),
        ("rejection 60 dB, exclusion angle <= 25 deg, out to 90 deg", "no >= or <="),
    ] {
        let r = go(&d, &curve("rejection_db"), spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let r = wavefront(&["exclusion", &f, "source sun, rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg", "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}

#[test]
fn bad_curves_are_refused_with_exit_code_2_and_a_cut_file_is_not_a_pass() {
    let d = Dir::new("ex7");
    let spec = "rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg";
    let head = "angle_deg,rejection_db\n";
    let rows = "5,40\n10,50\n20,60\n";
    for (name, text, why) in [
        ("empty file", String::new(), "no heading line"),
        ("header only", head.to_string(), "at least 3"),
        ("two rows", format!("{head}5,40\n10,50\n"), "at least 3"),
        ("NaN", format!("{head}{rows}30,NaN\n"), "is not a number"),
        ("infinity", format!("{head}{rows}30,inf\n"), "is not a number"),
        ("blank", format!("{head}{rows}30,\n"), "blank"),
        ("text", format!("{head}{rows}30,high\n"), "is not a number"),
        ("decimal comma", format!("{head}{rows}30,1,5\n"), "3 cells"),
        ("angle twice", format!("{head}{rows}20,61\n"), "does not rise"),
        ("angle falling", format!("{head}{rows}15,61\n"), "does not rise"),
        ("negative angle", format!("{head}-5,40\n10,50\n20,60\n"), "0 or more"),
        ("negative rejection", format!("{head}{rows}30,-3\n"), "below 0 dB"),
        ("pst of zero", format!("angle_deg,pst\n5,0.1\n10,0.01\n20,0\n"), "above 0 and at most 1"),
        ("pst above one", format!("angle_deg,pst\n5,0.1\n10,0.01\n20,2\n"), "above 0 and at most 1"),
        ("pst_db above zero", format!("angle_deg,pst_db\n5,-10\n10,-20\n20,3\n"), "above 0 dB"),
        ("no angle column", "rejection_db\n5\n6\n7\n".to_string(), "no angle_deg"),
        ("two value columns", "angle_deg,pst,pst_db\n5,0.1,-10\n6,0.1,-10\n7,0.1,-10\n".to_string(), "exactly one of"),
        ("other column", "angle_deg,rejection_db,sun\n5,5,1\n6,6,1\n7,7,1\n".to_string(), "not one that this command reads"),
        ("angle in radians", "angle_rad,rejection_db\n5,5\n6,6\n7,7\n".to_string(), "not one that this command reads"),
    ] {
        let r = go(&d, &text, spec);
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{name}: {}", r.err);
    }
    let cut = curve("rejection_db").trim_end().to_string();
    let r = go(&d, &cut, spec);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
    let r = wavefront(&["exclusion", "/nonexistent/c.csv", spec]);
    assert_eq!(r.code, 2, "{}", r.err);
    let r = wavefront(&["exclusion"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("wave exclusion:"), "{}", r.out);
}
