//! Row 80 (round 5): `wave coating CURVE.csv, reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s`. Made-up curves.
//! Curve A, 0 deg, s, reflectance in %: 450:1.0 475:0.8 500:0.6 525:0.4 550:0.2 575:0.4 600:0.6 625:0.8 650:1.0.
//! Max over 450 .. 650: 1.0 at 450 (the first of two), margin 0 against 1 %. Average by trapezoids, all steps 25 nm:
//! (1+.8)/2 = .9, .7, .5, .3, .3, .5, .7, .9 add to 4.8; 4.8 x 25 = 120; 120 / 200 = 0.6 %.
//! Band 460 .. 650: the edge 460 lies between 450 (1.0) and 475 (0.8), so its value is 0.8 .. 1.0. From 475: .7+.5+.3+.3+.5+.7+.9 = 3.9,
//! x 25 = 97.5. The piece 460 .. 475 is 15 wide: 15 x (edge + .8) / 2 = 12.0 (edge .8) or 13.5 (edge 1.0). So 109.5 / 190 = 0.5763 %
//! or 111.0 / 190 = 0.5842 %.
//! Curve B (not evenly spaced), 450 .. 500 every 10 nm at 2 %, then 550, 600, 650 at 0 %: integral 100 + 50 + 0 = 150; 150 / 200 = 0.75 %.
//! The mean of the 9 points would be 12 / 9 = 1.333 %.
//! Curve T, wavelength in um, transmittance as a fraction: .995 .996 .997 .998 .999 .998 .997 .996 .995 at 0.45 .. 0.65 um: min 0.995 = 99.5 %.

mod common;
use common::{wavefront, Dir, Run};

const A: &str = "wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,1.0\n475,0,s,0.8\n500,0,s,0.6\n525,0,s,0.4\n550,0,s,0.2\n575,0,s,0.4\n600,0,s,0.6\n625,0,s,0.8\n650,0,s,1.0\n";
const B: &str = "wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,2\n460,0,s,2\n470,0,s,2\n480,0,s,2\n490,0,s,2\n500,0,s,2\n550,0,s,0\n600,0,s,0\n650,0,s,0\n";
const T: &str = "wavelength_um,angle_deg,polarisation,transmittance_fraction\n0.45,0,p,0.995\n0.475,0,p,0.996\n0.5,0,p,0.997\n0.525,0,p,0.998\n0.55,0,p,0.999\n0.575,0,p,0.998\n0.6,0,p,0.997\n0.625,0,p,0.996\n0.65,0,p,0.995\n";

fn go(csv: &str, spec: &str) -> Run {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = Dir::new(&format!("coat-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let f = d.file("curve.csv", csv);
    wavefront(&["coating", &f, spec])
}

const BAND: &str = "band 450 .. 650 nm, angle 0 deg, pol s";

#[test]
fn max_min_and_average_over_a_band() {
    let r = go(A, &format!("reflectance max <= 1 %, {BAND}"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("reflectance max <= 1 %");
    assert!(l.starts_with("PASS ") && l.contains("max 1.000 % at 450 nm (margin 0.000 %), 9 samples"), "{l}");
    let r = go(A, &format!("reflectance max <= 0.9 %, {BAND}"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("reflectance max").starts_with("FAIL ") && r.line("reflectance max").contains("margin -0.100 %"), "{}", r.out);
    // Average 0.6 %: at its limit it holds; 0.55 fails by 0.05; the answer comes from the integral.
    let r = go(A, &format!("reflectance average <= 0.6 %, {BAND}"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("average").contains("average 0.600 % over 9 samples by integration (margin 0.000 %)"), "{}", r.out);
    let r = go(A, &format!("reflectance average <= 0.55 %, {BAND}"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("average").contains("(margin -0.050 %)"), "{}", r.out);
    // A min on the transmittance, in um and as a fraction: 0.995 = 99.5 %.
    let sp = "transmittance min >= 99 %, band 0.45 .. 0.65 um, angle 0 deg, pol p";
    let r = go(T, sp);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("transmittance min").contains("min 99.500 % at 450 nm (margin 0.500 %)"), "{}", r.out);
    assert_eq!(go(T, &sp.replace(">= 99 %", ">= 99.5 %")).code, 0);
    assert_eq!(go(T, &sp.replace(">= 99 %", ">= 99.6 %")).code, 3);
    // Several limits in a file; the worst decides the exit code.
    let d = Dir::new("coat-file");
    let (c, s) = (d.file("c.csv", A), d.file("s.txt", &format!("# two limits\nreflectance max <= 1 %, {BAND}\nreflectance average <= 0.5 %, {BAND}\n")));
    let r = wavefront(&["coating", &c, &s, "--json"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"result\":\"FAIL\""), "{}", r.out);
}

#[test]
fn the_average_is_an_integral_and_not_the_mean_of_the_points() {
    let r = go(B, &format!("reflectance average <= 1 %, {BAND}"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("average").contains("average 0.750 % over 9 samples"), "{}", r.out);
    // The mean of the nine points, 1.333 %, would fail this limit; the integral is 0.75 and holds, and 0.7 fails.
    assert_eq!(go(B, &format!("reflectance average <= 0.7 %, {BAND}")).code, 3);
}

#[test]
fn a_band_edge_between_samples_is_bracketed() {
    let b = "band 460 .. 650 nm, angle 0 deg, pol s";
    // The average is 0.5763 .. 0.5842 %: 0.6 holds, 0.57 fails, 0.58 lies inside and is Not checked.
    let r = go(A, &format!("reflectance average <= 0.6 %, {b}"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("average").contains("between 0.576 % and 0.584 %"), "{}", r.out);
    assert_eq!(go(A, &format!("reflectance average <= 0.57 %, {b}")).code, 3);
    let r = go(A, &format!("reflectance average <= 0.58 %, {b}"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("average").contains("on both sides of the limit"), "{}", r.out);
    // Max over 460 .. 650: the samples inside give 1.0 at 650 and hold; the sample outside, 450, must hold too.
    let r = go(A, &format!("reflectance max <= 1 %, {b}"));
    assert_eq!(r.code, 0, "{}", r.out);
    let r = go(&A.replace("450,0,s,1.0", "450,0,s,1.2"), &format!("reflectance max <= 1 %, {b}"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("reflectance max").contains("the sample outside it, 1.200 % at 450 nm, does not hold"), "{}", r.out);
}

#[test]
fn a_missing_angle_or_polarisation_is_not_checked_and_a_neighbour_is_never_used() {
    let two = format!("{A}450,30,s,9\n475,30,s,9\n500,30,s,9\n525,30,s,9\n550,30,s,9\n575,30,s,9\n600,30,s,9\n625,30,s,9\n650,30,s,9\n");
    for (sp, has) in [
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 15 deg, pol s", "polarisation s is in the file at 0, 30 deg"),
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol p", "the file has no rows with polarisation p"),
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol avg", "no rows with polarisation avg"),
    ] {
        let r = go(&two, sp);
        assert_eq!(r.code, 5, "{sp}: {}", r.out);
        let l = r.line("reflectance max");
        assert!(l.starts_with("Not checked ") && l.contains(has) && l.contains("a neighbour is never used"), "{l}");
    }
    // The 30 degree rows fail on their own and the 0 degree ones hold: each angle is judged alone.
    let r = go(&two, "reflectance max <= 1 %, band 450 .. 650 nm, angle 30 deg, pol s");
    assert_eq!(r.code, 3, "{}", r.out);
    // Reflectance limit on a transmittance file, and the other way.
    let r = go(T, "reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol p");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the file holds transmittance, not reflectance"), "{}", r.out);
}

#[test]
fn a_band_that_is_not_covered_too_thin_or_with_a_hole_is_not_checked() {
    let sp = |b: &str| format!("reflectance max <= 5 %, band {b} nm, angle 0 deg, pol s");
    let r = go(A, &sp("450 .. 700"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("reflectance max").contains("covers 450 to 650 nm only"), "{}", r.out);
    let r = go(A, &sp("400 .. 650"));
    assert!(r.line("reflectance max").contains("covers 450 to 650 nm only") && r.code == 5, "{}", r.out);
    let r = go(A, &sp("450 .. 500"));
    assert!(r.line("reflectance max").contains("only 3 sample(s)") && r.code == 5, "{}", r.out);
    // 450, 460, 470, 480, 640, 650 over 450 .. 650: the step 480 to 640 is 160 of 200.
    let hole = "wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,1\n460,0,s,1\n470,0,s,1\n480,0,s,1\n640,0,s,1\n650,0,s,1\n";
    let r = go(hole, &sp("450 .. 650"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("reflectance max").contains("a step from 480 to 640 nm is wider than a quarter of the band"), "{}", r.out);
    // A scan every 2 nm without 540 to 560: a tenth of the band, for the largest value and for the average.
    let scan = (0..=100).map(|i| 450 + 2 * i).filter(|w| !(541..560).contains(w)).fold("wavelength_nm,angle_deg,polarisation,reflectance_%\n".to_string(), |s, w| s + &format!("{w},0,s,1\n"));
    for spec in [sp("450 .. 650"), "reflectance average <= 5 %, band 450 .. 650 nm, angle 0 deg, pol s".into()] {
        let r = go(&scan, &spec);
        assert_eq!(r.code, 5, "{}", r.out);
        assert!(r.line("reflectance").contains("nothing is measured from 540 to 560 nm"), "{}", r.out);
    }
    // A sample that fails beside a hole stays a FAIL.
    let r = go(&hole.replace("470,0,s,1", "470,0,s,6"), &sp("450 .. 650"));
    assert_eq!(r.code, 3, "{}", r.out);
    // The average over the hole is not given either.
    let r = go(hole, "reflectance average <= 5 %, band 450 .. 650 nm, angle 0 deg, pol s");
    assert_eq!(r.code, 5, "{}", r.out);
}

/// 0.2 %, and 1.2 % from 455 to 595 nm: the average is 0.2 + 1 x 140 / 200 = 0.9 %. The five samples give 50 x (0.7 + 1.2 + 0.7 + 0.2) / 200 = 0.7 %, and so do
/// 450, 550 and 650 alone. The two steps of 1 % in 50 nm can hide 2 x 50 x 1 / 2 / 200 = 0.25 %.
#[test]
fn few_samples_never_pass_an_average_that_a_jump_between_them_breaks() {
    let few = "wavelength_nm,reflectance_%,angle_deg,polarisation\n450,0.2,0,s\n500,1.2,0,s\n550,1.2,0,s\n600,0.2,0,s\n650,0.2,0,s\n";
    for (limit, code) in [("0.65", 3), ("0.75", 5), ("0.85", 5), ("0.96", 0)] {
        let r = go(few, &format!("reflectance average <= {limit} %, {BAND}"));
        assert_eq!(r.code, code, "{limit}: {}{}", r.out, r.err);
    }
}

#[test]
fn values_that_are_equal_by_hand_hold_whatever_the_16th_digit_says() {
    // 1.1 and 2.3 are not exact in a computer; 1.1 against 1.1 holds, and so do the mean of 2.3 samples and their limit.
    let flat = |v: &str| format!("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,{v}\n500,0,s,{v}\n550,0,s,{v}\n600,0,s,{v}\n650,0,s,{v}\n");
    for v in ["1.1", "2.3"] {
        for st in ["max <=", "average <="] {
            let r = go(&flat(v), &format!("reflectance {st} {v} %, {BAND}"));
            assert_eq!(r.code, 0, "{st} {v}: {}{}", r.out, r.err);
        }
    }
    assert_eq!(go(&flat("1.1"), &format!("reflectance average <= 1.09 %, {BAND}")).code, 3);
}

#[test]
fn a_cut_file_and_harsh_input_are_no_pass() {
    let r = go(A.trim_end_matches('\n'), &format!("reflectance max <= 1 %, {BAND}"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("whole file").contains("the last line has no line end"), "{}", r.out);
    let sp = format!("reflectance max <= 1 %, {BAND}");
    for (csv, why) in [
        ("", "no heading line"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n", "no data rows"),
        ("450,0,s,1\n", "the first line must be a heading"),
        ("wavelength_nm,angle_deg,polarisation,reflectance\n450,0,s,1\n", "say % or fraction"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,,1\n", "is not s, p or avg"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,,s,1\n", "blank"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,\n", "blank"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,NaN\n", "is not a number"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,120\n", "outside 0 to 100 %"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_fraction\n450,0,s,1.2\n", "outside 0 to 1"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,0,5\n", "a decimal comma"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,1\n450,0,s,2\n", "stands twice"),
        ("wavelength_nm,angle_rad,polarisation,reflectance_%\n450,0,s,1\n", "angle is in degrees"),
        ("wavelength_ft,angle_deg,polarisation,reflectance_%\n450,0,s,1\n", "not nm or um"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%,transmittance_%\n450,0,s,1,99\n", "use one file for each"),
        ("wavelength_nm,angle_deg,polarisation,reflectance_%,colour\n450,0,s,1,red\n", "nothing is skipped in silence"),
    ] {
        let r = go(csv, &sp);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{csv:?}: {} {}", r.code, r.err);
    }
    for (spec, why) in [
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg", "needs its band, angle and pol"),
        ("reflectance max <= 1 %, angle 0 deg, pol s", "needs its band, angle and pol"),
        ("reflectance max >= 1 %, band 450 .. 650 nm, angle 0 deg, pol s", "a max takes <="),
        ("reflectance min <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s", "a min takes >="),
        ("reflectance max <= 1, band 450 .. 650 nm, angle 0 deg, pol s", "needs its unit"),
        ("reflectance median <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s", "max, min or average"),
        ("reflectance max <= 1 %, band 650 .. 450 nm, angle 0 deg, pol s", "rises from a wavelength"),
        ("reflectance max <= 1 %, band 450 .. 650, angle 0 deg, pol s", "needs its unit, nm or um"),
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 0, pol s", "an angle is written"),
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol x", "s, p or avg"),
        ("reflectance max <= 1 %, band 450 .. 650 nm, angle 0 deg, pol s, colour red", "not a part of a coating line"),
        ("band 450 .. 650 nm, angle 0 deg, pol s", "no limit"),
    ] {
        let r = go(A, spec);
        assert!(r.code == 2 && r.err.contains(why), "{spec}: {} {}", r.code, r.err);
    }
}

#[test]
fn three_hundred_thousand_samples_are_integrated() {
    let mut s = String::from("wavelength_nm,angle_deg,polarisation,reflectance_%\n");
    for i in 0..300_000u32 {
        s.push_str(&format!("{},0,s,0.5\n", 400. + 700. * f64::from(i) / 299_999.));
    }
    let r = go(&s, "reflectance average <= 0.5 %, band 400 .. 1100 nm, angle 0 deg, pol s");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("300000 samples"), "{}", r.out);
}
