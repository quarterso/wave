//! Row 138 (round 8): `wave spectrometer reflection, lines 600 per mm, incidence 10 deg, order 1, centre wavelength 550 nm, slit width 25 um,
//! collimator focal length 100 mm, camera focal length 100 mm, detector pixels 2048, pixel pitch 14 um, ...`. Made-up layout. Worked a second way in
//! Python (math module, written apart from the Rust) on 22 December:
//!   period d = 1e6/600 = 1666.667 nm; sin(beta_c) = 550/1666.667 - sin(10 deg) = 0.156352, beta_c = 8.9952 deg; axes angle |10 - 8.9952| = 1.0048;
//!   detector half width 14.336 mm, atan(14.336/100) = 8.1583 deg, so the ends at 0.8369 and 17.1535 deg; wavelengths d (sin(beta) + sin(10 deg)):
//!   313.756 and 780.969 nm, range 467.213 nm; linear dispersion d cos(beta_c)/100 = 16.4617 nm/mm = 0.2305 nm/pixel (0.2281 on average);
//!   slit bandwidth w d cos(10 deg)/(m f1) = 0.025 x 1666.667 x 0.98481/100 = 0.41034 nm; one pixel 0.23046 nm; slit image 24.93 um = 1.78 pixels;
//!   best case resolution 0.41034 nm; orders -2 .. 3 exist (4 gives sin = 1.14635); source 300 .. 900 nm: order 2 puts 300 .. 390.48 nm on the detector.
//!   Order 3 with a camera of 20 mm: the detector takes 19.09 to 90.35 deg: beyond 90.
//!   Transmission, 300 lines/mm, incidence 0, order 1, centre 600 nm, slit 10 um, f1 200, f2 100, 1024 pixels of 25 um: beta_c 10.3698 deg,
//!   range 178.843 .. 1011.446 nm, orders -5 .. 5, slit bandwidth 0.16667 nm, pixel 0.81972 nm; source 300 .. 900: order 2 gives 300 .. 505.72, order 3 300 .. 337.15.

mod common;
use common::{wavefront, Run};

const REFL: &str = "reflection, lines 600 per mm, incidence 10 deg, order 1, centre wavelength 550 nm, slit width 25 um, collimator focal length 100 mm, camera focal length 100 mm, detector pixels 2048, pixel pitch 14 um";

fn go(extra: &str) -> Run {
    wavefront(&["spectrometer", &format!("{REFL}{extra}")])
}

#[test]
fn range_dispersion_slit_image_and_orders_of_a_reflection_layout() {
    let r = go(", source band 300 .. 900 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("centre").contains("550 nm leaves at 9.00 deg (order 1, incidence 10 deg); the angle between the collimator and camera axes is 1.00 deg"), "{}", r.out);
    assert!(r.line("order 1 exists over the whole detector").starts_with("PASS ") && r.out.contains("the detector takes 0.84 to 17.15 deg; |sin| is below 1 over all of it"), "{}", r.out);
    assert!(r.line("wavelength range").contains("313.76 to 780.97 nm, 467.21 nm wide, on 2048 pixels of 14 um (a flat detector 28.67 mm wide at 100 mm from the grating)"), "{}", r.out);
    assert!(r.line("dispersion").contains("16.462 nm/mm at the centre = 0.230 nm/pixel; 0.228 nm/pixel on average over the detector"), "{}", r.out);
    assert!(r.line("slit image").contains("24.93 um wide on the detector = 1.78 pixels; its bandwidth is 0.410 nm, one pixel is 0.230 nm"), "{}", r.out);
    assert!(r.line("best case resolution").contains("0.410 nm, the larger of the slit bandwidth and one pixel"), "{}", r.out);
    assert!(r.line("orders at the centre wavelength").contains("orders -2 to 3 exist (6 in all); every order outside them does not exist"), "{}", r.out);
    assert!(r.line("order overlap for the source 300 to 900 nm").contains("order 2 puts 300.00 to 390.48 nm on the detector"), "{}", r.out);
}

#[test]
fn covers_passes_and_fails_with_the_margin_at_each_end() {
    let r = go(", covers 400 .. 700 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("covers 400 .. 700 nm").starts_with("PASS ") && r.out.contains("the detector gives 313.76 to 780.97 nm (margin 86.24 nm at the short end, 80.97 nm at the long end); ideal geometry"), "{}", r.out);
    let r = go(", covers 300 .. 800 nm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("covers 300 .. 800 nm").starts_with("FAIL ") && r.out.contains("margin -13.76 nm at the short end, -19.03 nm at the long end"), "{}", r.out);
    // One end only.
    assert_eq!(go(", covers 300 .. 700 nm").code, 3);
    assert_eq!(go(", covers 400 .. 790 nm").code, 3);
    assert_eq!(go(", covers 320 .. 770 nm").code, 0);
}

#[test]
fn the_best_case_resolution_can_fail_but_never_pass() {
    let r = go(", resolution <= 0.4 nm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("resolution <=").starts_with("FAIL ") && r.out.contains("even the best case, 0.410 nm, is wider than the limit (margin -0.010 nm)"), "{}", r.out);
    let r = go(", resolution <= 0.5 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("resolution <=").starts_with("Not checked ") && r.out.contains("the real resolution is worse than the best case"), "{}", r.out);
    // Just under and just over the best case 0.41034 nm.
    assert_eq!(go(", resolution <= 0.4103 nm").code, 3);
    assert_eq!(go(", resolution <= 0.4104 nm").code, 5);
}

#[test]
fn order_overlap_needs_the_source_band_and_names_the_orders() {
    let r = go(", source band 450 .. 900 nm, order overlap none");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("order overlap none").starts_with("PASS "), "{}", r.out);
    let r = go(", source band 300 .. 900 nm, order overlap none");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("order overlap none").starts_with("FAIL ") && r.out.contains("1 other order(s) put light of the source band on the detector"), "{}", r.out);
    let r = go(", order overlap none");
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("needs the source band"), "{}", r.err);
}

#[test]
fn an_order_that_does_not_exist_is_a_fail_with_the_reason() {
    let r = wavefront(&["spectrometer", &REFL.replace("order 1", "order 4")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("order 4 exists over the whole detector").starts_with("FAIL ") && r.out.contains("at the centre wavelength 550 nm, sin(beta) would be 1.146352: the order does not exist"), "{}", r.out);
    // The order exists at the centre, but a wide detector close to the grating reaches past 90 degrees.
    let wide = REFL.replace("order 1", "order 3").replace("camera focal length 100 mm", "camera focal length 20 mm");
    let r = wavefront(&["spectrometer", &wide]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("order 3 exists over the whole detector").contains("the detector, 28.67 mm wide at 20 mm from the grating, takes the angles 19.09 to 90.35 deg: beyond 90 deg from the grating normal, order 3 does not exist there"), "{}", r.out);
}

#[test]
fn a_transmission_layout_and_a_negative_order() {
    let t = "transmission, lines 300 per mm, incidence 0 deg, order 1, centre wavelength 600 nm, slit width 10 um, collimator focal length 200 mm, camera focal length 100 mm, detector pixels 1024, pixel pitch 25 um, source band 300 .. 900 nm";
    let r = wavefront(&["spectrometer", t]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("centre").contains("600 nm leaves at 10.37 deg (order 1, incidence 0 deg); the angle between the collimator and camera axes is 10.37 deg"), "{}", r.out);
    assert!(r.line("wavelength range").contains("178.84 to 1011.45 nm, 832.60 nm wide, on 1024 pixels of 25 um (a flat detector 25.60 mm wide at 100 mm from the grating)"), "{}", r.out);
    assert!(r.line("slit image").contains("5.08 um wide on the detector = 0.20 pixels; its bandwidth is 0.167 nm, one pixel is 0.820 nm"), "{}", r.out);
    assert!(r.line("best case resolution").contains("0.820 nm"), "{}", r.out);
    assert!(r.line("orders at the centre wavelength").contains("orders -5 to 5 exist (11 in all)"), "{}", r.out);
    assert!(r.line("order overlap for the source").contains("order 2 puts 300.00 to 505.72 nm on the detector; order 3 puts 300.00 to 337.15 nm on the detector"), "{}", r.out);
    // Order -1 of the reflection layout: the range is 337.18 to 745.83 nm and order -2 puts 300 to 372.92 on it.
    let r = wavefront(&["spectrometer", &format!("{}, source band 300 .. 900 nm", REFL.replace("order 1", "order -1"))]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("wavelength range").contains("337.18 to 745.83 nm") && r.line("order overlap for the source").contains("order -2 puts 300.00 to 372.92 nm"), "{}", r.out);
}

#[test]
fn every_input_is_typed_and_bad_ones_are_refused_with_exit_code_2() {
    // Each of the nine inputs left out in turn.
    for gone in ["reflection, ", "lines 600 per mm, ", "incidence 10 deg, ", "order 1, ", "centre wavelength 550 nm, ", "slit width 25 um, ", "collimator focal length 100 mm, ", "camera focal length 100 mm, ", "detector pixels 2048, "] {
        let r = wavefront(&["spectrometer", &REFL.replace(gone, "")]);
        assert_eq!(r.code, 2, "{gone}: {}{}", r.out, r.err);
        assert!(r.err.contains("nothing is assumed") || r.err.contains("never assumed"), "{gone}: {}", r.err);
    }
    let r = wavefront(&["spectrometer", REFL.trim_end_matches(", pixel pitch 14 um")]);
    assert_eq!(r.code, 2, "{}", r.err);
    for (from, to, why) in [
        ("lines 600 per mm", "lines 600 per cm", "lines 600 per mm"),
        ("lines 600 per mm", "lines -600 per mm", "lines 600 per mm"),
        ("lines 600 per mm", "period 0 nm", "above 0"),
        ("lines 600 per mm", "period 1667", "nm, um, mm"),
        ("incidence 10 deg", "incidence 100 deg", "below 90"),
        ("incidence 10 deg", "incidence 10", "in deg"),
        ("order 1", "order 0", "other than 0"),
        ("order 1", "order 1.5", "whole number"),
        ("order 1", "order 1 nm", "whole number"),
        ("centre wavelength 550 nm", "centre wavelength 550", "nm, um"),
        ("centre wavelength 550 nm", "centre wavelength 0 nm", "above 0"),
        ("slit width 25 um", "slit width 25 nm", "um, mm"),
        ("slit width 25 um", "slit width -1 um", "above 0"),
        ("collimator focal length 100 mm", "collimator focal length 100 ft", "mm, cm, m"),
        ("camera focal length 100 mm", "camera focal length 0 mm", "above 0"),
        ("detector pixels 2048", "detector pixels 2048.5", "whole number"),
        ("detector pixels 2048", "detector pixels 0", "whole number"),
        ("pixel pitch 14 um", "pixel pitch 14 nm", "um, mm"),
        ("pixel pitch 14 um", "pixel pitch 14 um, pixel pitch 7 um", "given twice"),
        ("reflection", "reflection, transmission", "given twice"),
        ("detector pixels 2048", "detector pixels", "needs a number"),
        ("detector pixels 2048", "detector width 28 mm", "is not an input of spectrometer"),
    ] {
        let r = wavefront(&["spectrometer", &REFL.replace(from, to)]);
        assert_eq!(r.code, 2, "{to}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{to}: {}", r.err);
    }
    for (extra, why) in [
        (", covers 700 .. 400 nm", "rises from a wavelength above 0"),
        (", covers 400 .. 700", "in nm"),
        (", covers 400 700 nm", "write covers"),
        (", covers 400 .. 700 nm, covers 300 .. 800 nm", "given twice"),
        (", resolution >= 0.4 nm", "smaller one is better"),
        (", resolution <= 0.4", "smaller one is better"),
        (", resolution <= 0 nm", "smaller one is better"),
        (", resolution <= 0.4 nm, resolution <= 0.5 nm", "given twice"),
        (", source band 300 .. 900 um", "in nm"),
        (", source band 300 .. 900 nm, source band 200 .. 800 nm", "given twice"),
    ] {
        let r = go(extra);
        assert_eq!(r.code, 2, "{extra}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{extra}: {}", r.err);
    }
    let r = wavefront(&["spectrometer"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("wave spectrometer:"), "{}", r.out);
    let r = wavefront(&["spectrometer", &format!("{REFL}, covers 400 .. 700 nm"), "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}
