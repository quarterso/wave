//! Row 83 (round 5), Partly: `wave grating reflection, period .., wavelength .., incidence .., order ..`. Angles, orders, Littrow and
//! dispersion; efficiency is not worked out. By hand (reflection, period 1000 nm = 1000 lines/mm, 500 nm, incidence 30 deg, sin 0.5):
//! sin(theta_m) = m x 0.5 - 0.5: m = -1: -1 (grazing, not counted), 0: -0.5 (-30 deg, the mirror beam), 1: 0 (0 deg), 2: 0.5 (30 deg, Littrow:
//! 2 x 500 = 2 x 1000 x 0.5), 3: 1.0 (grazing). Order 4: 1.5, does not exist, margin 1 - 1.5 = -0.5.
//! Littrow of order 1: asin(500 / 2000) = asin 0.25 = 14.48 deg. Dispersion of order 1 at 0 deg: 1 / 1000 nm = 0.001 rad/nm, with f = 200 mm 0.2 mm/nm;
//! of order 2 at 30 deg: 2 / (1000 x 0.866025) = 0.0023094 rad/nm, 0.46188 mm/nm.
//! Transmission, period 2000 nm, 500 nm, 0 deg: sin = m x 0.25: m = -3..3 (0.75 is 48.59 deg), m = +-4 is grazing.

mod common;
use common::{wavefront, Run};

fn go(line: &str) -> Run {
    wavefront(&["grating", line])
}

const R: &str = "reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg";

#[test]
fn the_orders_that_exist_the_angle_of_the_asked_one_littrow_and_dispersion() {
    let r = go(&format!("{R}, order 1, focal length 200 mm"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let o = r.line("INFO orders that exist");
    assert!(o.contains("0 at -30.00 deg, 1 at 0.00 deg, 2 at 30.00 deg (3 in all); at grazing, not counted: -1, 3"), "{o}");
    let l = r.line("order 1 exists");
    assert!(l.starts_with("PASS ") && l.contains("1 at 0.00 deg (sin = 0, margin 1)"), "{l}");
    assert!(r.line("INFO littrow angle").contains("14.48 deg for order 1 at 500 nm"), "{}", r.out);
    assert!(r.line("INFO angular dispersion").contains("0.001 rad/nm = 0.057296 deg/nm"), "{}", r.out);
    assert!(r.line("INFO linear dispersion").contains("0.2 mm/nm for a focal length of 200 mm"), "{}", r.out);
    assert!(r.out.contains("the zero order is at -theta_i") && r.out.contains("efficiency is not in this command"), "{}", r.out);
    // Order 2 is the Littrow order at 30 degrees.
    let r = go(&format!("{R}, order 2, focal length 0.2 m"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("order 2 exists").contains("2 at 30.00 deg"), "{}", r.out);
    assert!(r.line("INFO littrow angle").contains("30.00 deg for order 2"), "{}", r.out);
    assert!(r.line("INFO angular dispersion").contains("0.002309 rad/nm") && r.line("INFO linear dispersion").contains("0.46188 mm/nm for a focal length of 200 mm"), "{}", r.out);
    // lines per mm is the same grating.
    let r = go("reflection, lines 1000 per mm, wavelength 0.5 um, incidence 30 deg, order 1");
    assert!(r.code == 0 && r.line("order 1 exists").contains("1 at 0.00 deg"), "{}{}", r.out, r.err);
}

#[test]
fn an_order_that_does_not_exist_or_grazes_fails_with_its_margin() {
    let r = go(&format!("{R}, order 4"));
    assert_eq!(r.code, 3, "{}", r.out);
    let l = r.line("order 4 exists");
    assert!(l.starts_with("FAIL ") && l.contains("sin(theta) would be 1.5, which is beyond 1: the order does not exist (margin -0.5)"), "{l}");
    assert!(r.line("INFO littrow angle").contains("none for order 4"), "{}", r.out);
    // Order 3 grazes at exactly 1: not counted, whatever the 16th digit says.
    for m in ["3", "-1"] {
        let r = go(&format!("{R}, order {m}"));
        assert_eq!(r.code, 3, "{m}: {}", r.out);
        assert!(r.line("exists").contains("grazes the surface and is not counted"), "{m}: {}", r.out);
    }
    // Negative order: Littrow is none.
    let r = go("reflection, period 1000 nm, wavelength 500 nm, incidence 10 deg, order -1");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("INFO littrow angle").contains("-14.48 deg for order -1"), "{}", r.out);
}

#[test]
fn a_transmission_grating_has_its_own_sign_and_no_littrow() {
    let r = go("transmission, period 2000 nm, wavelength 500 nm, incidence 0 deg, order 3");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO orders that exist").contains("0 at 0.00 deg") && r.line("INFO orders that exist").contains("3 at 48.59 deg") && r.line("INFO orders that exist").contains("(7 in all); at grazing, not counted: -4, 4"), "{}", r.out);
    assert!(r.line("INFO littrow angle").contains("not given for a transmission grating"), "{}", r.out);
    assert!(r.out.contains("the zero order is straight on"), "{}", r.out);
}

#[test]
fn efficiency_is_not_worked_out_and_inputs_are_never_assumed() {
    let r = go(&format!("{R}, order 1, efficiency >= 50 %"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("efficiency >= 50 %").starts_with("Not checked ") && r.line("efficiency >= 50 %").contains("efficiency is not worked out"), "{}", r.out);
    for (line, why) in [
        ("period 1000 nm, wavelength 500 nm, incidence 30 deg, order 1", "never assumed"),
        ("reflection, wavelength 500 nm, incidence 30 deg, order 1", "nothing is assumed"),
        ("reflection, period 1000 nm, wavelength 500 nm, order 1", "nothing is assumed"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg", "nothing is assumed"),
        ("reflection, reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 1", "given twice"),
        ("reflection, period 1000 nm, period 900 nm, wavelength 500 nm, incidence 30 deg, order 1", "given twice"),
        ("reflection, period 1000 nm, lines 600 per mm, wavelength 500 nm, incidence 30 deg, order 1", "given twice"),
        ("reflection, period 1000 ft, wavelength 500 nm, incidence 30 deg, order 1", "nm, um or mm"),
        ("reflection, period 0 nm, wavelength 500 nm, incidence 30 deg, order 1", "above 0"),
        ("reflection, lines 600, wavelength 500 nm, incidence 30 deg, order 1", "lines 600 per mm"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 95 deg, order 1", "below 90"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 30 rad, order 1", "in deg"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 1.5", "whole number"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order nan", "needs a number"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 1, focal length 0 mm", "above 0"),
        ("reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 1, colour red", "is not an input of grating"),
    ] {
        let r = go(line);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
    // A period of a thousand wavelengths lists its orders as a count; one of six million is refused.
    let r = go("reflection, period 500 um, wavelength 500 nm, incidence 30 deg, order 1");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO orders that exist").contains(" orders from "), "{}", r.out);
    let r = go("reflection, period 3000 mm, wavelength 500 nm, incidence 30 deg, order 1");
    assert_eq!(r.code, 2, "{}", r.out);
}
