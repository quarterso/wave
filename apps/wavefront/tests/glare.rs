//! Row 61 (round 8): `wave glare CURVE.csv, pst <= 1e-6, at 30 deg` and `over 25 .. 90 deg`. The curve of tests/exclusion.rs (16 rows, rejection
//! in dB: 1: 20, 2: 28, 5: 38, 10: 47, 15: 53, 20: 58, 25: 62, 30: 66, 35: 70, 40: 63, 45: 72, 50: 74, 60: 77, 70: 80, 80: 82, 90: 85).
//! PST = 10^(-r/10); a PST limit of 1e-6 is 60 dB of rejection, 1e-7 is 70 dB, -60 dB is 60 dB (Python, 22 December).
//! 30 deg: 66 dB, PST 2.512e-7, margin 6 dB against 60. Against 70 dB: margin -4. 27 deg lies between 25 (62) and 30 (66). 22 deg lies between
//! 20 (58, PST 1.585e-6) and 25 (62). Over 25 .. 90: 10 samples, lowest 62 at 25. Over 20 .. 90: 11 samples, 58 at 20 fails.

mod common;
use common::{wavefront, Dir, Run};

const A: [f64; 16] = [1., 2., 5., 10., 15., 20., 25., 30., 35., 40., 45., 50., 60., 70., 80., 90.];
const R: [f64; 16] = [20., 28., 38., 47., 53., 58., 62., 66., 70., 63., 72., 74., 77., 80., 82., 85.];

fn curve() -> String {
    let mut s = "angle_deg,pst\n".to_string();
    for i in 0..16 {
        s.push_str(&format!("{},{:e}\n", A[i], 10f64.powf(-R[i] / 10.)));
    }
    s
}

fn go(d: &Dir, spec: &str) -> Run {
    let f = d.file("pst.csv", &curve());
    wavefront(&["glare", &f, spec])
}

#[test]
fn a_pst_limit_at_one_angle() {
    let d = Dir::new("gl1");
    let r = go(&d, "pst <= 1e-6, at 30 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave glare: pst.csv (16 samples from 1 to 90 deg off the axis)"), "{}", r.out);
    let l = r.line("PASS ");
    assert!(l.contains("pst <= 1e-6 at 30 deg") && l.contains("lowest 66.00 dB rejection (PST 2.512e-7) at 30 deg (margin 6.00 dB)"), "{l}");
    let r = go(&d, "pst <= 1e-7, at 30 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("(margin -4.00 dB)"), "{}", r.out);
    // The same limit in dB, and as a rejection.
    for spec in ["pst <= -60 dB, at 30 deg", "rejection >= 60 dB, at 30 deg"] {
        let r = go(&d, spec);
        assert_eq!(r.code, 0, "{spec}: {}{}", r.out, r.err);
        assert!(r.line("PASS ").contains("(margin 6.00 dB)"), "{spec}: {}", r.out);
    }
}

#[test]
fn exactly_at_the_limit_holds_and_just_past_it_fails() {
    let d = Dir::new("gl2");
    // The sample at 25 deg is 62 dB: 62 dB of rejection is a PST of 10^-6.2 = 6.30957e-7 and -62 dB is the same limit.
    let r = go(&d, "pst <= -62 dB, at 25 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("(margin 0.00 dB)"), "{}", r.out);
    let r = go(&d, "pst <= -62.5 dB, at 25 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("(margin -0.50 dB)"), "{}", r.out);
    let r = go(&d, "pst <= 6.3e-7, at 25 deg");
    assert_eq!(r.code, 3, "a PST of 6.3e-7 is a rejection a little over 62.0066 dB, which 62 dB just misses: {}", r.out);
}

#[test]
fn a_point_between_samples_holds_only_when_both_samples_hold() {
    let d = Dir::new("gl3");
    let r = go(&d, "pst <= 1e-6, at 27 deg");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("lowest 62.00 dB rejection (PST 6.310e-7) at 25 deg") && r.line("PASS ").contains("27 deg lies between the samples at 25 and 30 deg; both hold"), "{}", r.out);
    let r = go(&d, "pst <= 1e-6, at 22 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("22 deg lies between the samples at 20 and 25 deg, and the one at 20 deg gives 58.00 dB rejection (PST 1.585e-6) against 60 dB"), "{}", r.out);
    let r = go(&d, "pst <= 1e-6, at 100 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the curve covers 1 to 90 deg and 100 deg is asked"), "{}", r.out);
}

#[test]
fn a_pst_limit_over_a_range_of_angles() {
    let d = Dir::new("gl4");
    let r = go(&d, "pst <= -60 dB, over 25 .. 90 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("pst <= -60 dB over 25 .. 90 deg") && r.line("PASS ").contains("lowest 62.00 dB rejection (PST 6.310e-7) at 25 deg (margin 2.00 dB), 10 samples inside"), "{}", r.out);
    let r = go(&d, "pst <= -60 dB, over 20 .. 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("lowest 58.00 dB rejection (PST 1.585e-6) at 20 deg (margin -2.00 dB); 1 of 11 samples fail"), "{}", r.out);
    let r = go(&d, "rejection >= 62 dB, over 25 .. 90 deg");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("(margin 0.00 dB)"), "{}", r.out);
    let r = go(&d, "rejection >= 62.5 dB, over 25 .. 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    let r = go(&d, "rejection >= 30 dB, over 5 .. 15 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("3 samples in the range: at least 5 are needed"), "{}", r.out);
    let r = go(&d, "rejection >= 60 dB, over 5 .. 15 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("3 of 3 samples fail"), "{}", r.out);
    let r = go(&d, "rejection >= 10 dB, over 0 .. 90 deg");
    assert_eq!(r.code, 5, "the curve starts at 1 deg: {}", r.out);
}

#[test]
fn a_limits_file_json_and_the_refusals() {
    let d = Dir::new("gl5");
    let f = d.file("pst.csv", &curve());
    let lim = d.file("limits.txt", "# two limits\npst <= 1e-6, at 30 deg\nrejection >= 60 dB, over 25 .. 90 deg\n");
    let r = wavefront(&["glare", &f, &lim]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(r.out.lines().filter(|l| l.starts_with("PASS ")).count(), 2, "{}", r.out);
    let r = wavefront(&["glare", &f, "pst <= 1e-7, at 30 deg", "--json"]);
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.out.contains("\"result\":\"FAIL\"") && r.out.contains("\"exit_code\":3"), "{}", r.out);
    for (spec, why) in [
        ("pst <= 1e-6", "give the angle"),
        ("pst <= 1e-6, at 30 deg, over 20 .. 40 deg", "give the angle"),
        ("at 30 deg", "no limit"),
        ("pst >= 1e-6, at 30 deg", "takes <="),
        ("rejection <= 60 dB, at 30 deg", "takes >="),
        ("rejection >= 60, at 30 deg", "in dB"),
        ("rejection >= -5 dB, at 30 deg", "0 dB or more"),
        ("pst <= 2, at 30 deg", "above 0 and at most 1"),
        ("pst <= 0, at 30 deg", "above 0 and at most 1"),
        ("pst <= 5 dB, at 30 deg", "0 or less"),
        ("pst <= 1e-6 %, at 30 deg", "plain ratio"),
        ("pst <= 1e-6, at 30, at 40 deg", "in degrees"),
        ("pst <= 1e-6, at 30 deg, at 40 deg", "two angles"),
        ("pst <= 1e-6, at -5 deg", "0 or more"),
        ("pst <= 1e-6, over 40 .. 20 deg", "rises from 0 or more"),
        ("pst <= 1e-6, over 20 .. 40", "in degrees"),
        ("pst <= 1e-6, over 20 40 deg", "written over"),
        ("pst <= 1e-6, over 20 .. 40 deg, over 50 .. 60 deg", "two ranges"),
        ("pst <= 1e-6, pst <= 1e-5, at 30 deg", "two limits"),
        ("veiling glare <= 2 %, at 30 deg", "not a quantity here"),
        ("pst 1e-6, at 30 deg", "no >= or <="),
    ] {
        let r = go(&d, spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let cut = curve().trim_end().to_string();
    let g = d.file("cut.csv", &cut);
    let r = wavefront(&["glare", &g, "pst <= 1e-6, at 30 deg"]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
    let bad = d.file("bad.csv", "angle_deg,pst\n5,0.1\n10,nan\n20,0.01\n");
    let r = wavefront(&["glare", &bad, "pst <= 1e-6, at 30 deg"]);
    assert_eq!(r.code, 2, "{}", r.out);
    let r = wavefront(&["glare", "/nonexistent/c.csv", "pst <= 1e-6, at 30 deg"]);
    assert_eq!(r.code, 2, "{}", r.err);
    let r = wavefront(&["glare", "--help"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("wave glare:"), "{}", r.out);
}

// A curve with a sample every degree from 1 to 90, 70 dB of rejection, and a ghost of 40 dB from 28 to 32 deg. Without the rows of 21 to 39 deg the
// samples at 20 and 40 deg are the neighbors of 30 deg. Both hold 60 dB, and that was a PASS at 30 deg.
#[test]
fn an_angle_in_a_part_that_the_curve_lost_is_not_checked() {
    let d = Dir::new("gl6");
    let go = |ghost: bool, lost: bool, spec: &str| {
        let mut s = "angle_deg,rejection_db\n".to_string();
        for a in 1..=90 {
            if !(lost && (21..=39).contains(&a)) {
                s.push_str(&format!("{a},{}\n", if ghost && (28..=32).contains(&a) { 40 } else { 70 }));
            }
        }
        wavefront(&["glare", &d.file("c.csv", &s), spec])
    };
    let r = go(true, false, "rejection >= 60 dB, at 30 deg");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let r = go(true, true, "rejection >= 60 dB, at 30 deg");
    assert!(r.code == 5 && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    assert!(r.line("Not checked").contains("nothing is measured from 20 to 40 deg, where the curve has a sample every 1 deg"), "{}", r.out);
    // Beside the lost part, on its edge, and in a whole curve the angle is judged as before.
    for (lost, at) in [(true, "10.5"), (true, "20"), (true, "40"), (false, "30"), (false, "30.5")] {
        let r = go(false, lost, &format!("rejection >= 60 dB, at {at} deg"));
        assert_eq!(r.code, 0, "{at}: {}{}", r.out, r.err);
    }
}
