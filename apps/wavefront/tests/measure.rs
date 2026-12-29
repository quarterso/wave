//! Rows 119, 120 and 122 (round 9): `wave measure focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm` and the others of
//! wave measure. Worked in Python on 22 December (ref/measure.py), arcmin = pi / 10800, arcsec = pi / 648000:
//!   Focal length 50.04 mm, u 0.03, band 49.9 .. 50.1: 0.14 above the lower end, 0.06 below the upper end, margin 0.03.  70 um: 0.03 below the upper end = u, passes.
//!   Runout 0.008 mm on 25 mm: wedge 0.32 mrad = 1.100079 arcmin, u 0.008 x ... = 0.13751 arcmin (0.001 / 0.008 of it); with a diameter uncertainty of 0.05 mm: 0.137527.
//!   Index 1.5168: beam deviation 0.5168 x 1.100079 = 0.568521 arcmin, u 0.071065 (0.071075 with the diameter's uncertainty 0.05 mm and an index uncertainty of 0.0002).
//!   Wedge 2.1 arcmin u 0.2: deviation 1.08528 u 0.10336 (0.103361 with an index uncertainty).  Deviation 1.5 arcmin u 0.1 with n 1.5168: wedge 2.902477 u 0.193498.
//!   Autocollimator reading 12 arcmin u 0.4 of the beam angle: mirror tilt 6 u 0.2.  Goniometer 90.0021 deg (7.56 arcsec over 90), u 5 arcsec = 0.001389 deg, band 30 arcsec:
//!   89.991667 .. 90.008333 deg, 0.010433 above the lower end, 0.006233 below the upper end, margin 0.004844 deg.

mod common;
use common::{wavefront, Dir, Run};

fn go(line: &str) -> Run {
    wavefront(&["measure", line])
}

#[test]
fn a_focal_length_against_a_band_and_the_guard_at_the_edges() {
    let r = go("focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave measure: a measured value, with its uncertainty, against a spec"), "{}", r.out);
    assert!(r.line("INFO measured").contains("focal length 50.04 mm ± 0.03 mm"), "{}", r.out);
    let p = r.line("PASS ");
    assert!(p.contains("focal length within 50 ± 0.1 mm") && p.contains("50.04 mm ± 0.03 mm, band 49.9 .. 50.1 mm: 0.14 mm above the lower end, 0.06 mm below the upper end; margin 0.03 mm after the uncertainty"), "{p}");
    let g = |v: &str| go(&format!("focal length {v} mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm"));
    // 0.03 from the upper end: exactly the uncertainty, it passes; 0.02 from it is nearer than the uncertainty; 0.03 beyond fails, 0.04 beyond fails.
    assert_eq!(g("50.07").code, 0);
    let r = g("50.08");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked ").contains("the value is nearer to an end of the band than the uncertainty ± 0.03 mm"), "{}", r.out);
    assert_eq!(g("50.1").code, 5);
    assert_eq!(g("50.12").code, 5);
    assert_eq!(g("50.13").code, 3);
    let r = g("50.14");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("the whole interval is outside one end (margin -0.01 mm at the best end of the uncertainty)"), "{}", r.out);
    // The same on the lower end.
    assert_eq!(g("49.93").code, 0);
    assert_eq!(g("49.92").code, 5);
    assert_eq!(g("49.87").code, 3);
    // Another unit for every part, and a relative uncertainty.
    let r = go("focal length 5.004 cm, uncertainty 30 um, nominal 0.05 m, tolerance 100 um");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("5.004 cm ± 0.003 cm, band 4.99 .. 5.01 cm"), "{}", r.out);
    let r = go("focal length 50.04 mm, uncertainty 0.1 %, nominal 50 mm, tolerance 0.1 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO measured").contains("± 0.05004 mm (0.1 % of the reading)"), "{}", r.out);
    // A band narrower than twice the uncertainty can never pass.
    let r = go("focal length 50 mm, uncertainty 0.3 mm, nominal 50 mm, tolerance 0.2 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked ").contains("the band is 0.4 mm wide and the uncertainty ± 0.3 mm: the value can never be shown to be inside"), "{}", r.out);
}

#[test]
fn back_focal_length_and_flange_distance_with_one_limit_or_a_band() {
    let r = go("back focal length 38.2 mm, uncertainty 0.05 mm, back focal length >= 38 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("back focal length >= 38 mm") && r.line("PASS ").contains("38.2 mm ± 0.05 mm: 0.2 mm inside the limit, 0.15 mm to spare after the uncertainty"), "{}", r.out);
    let r = go("back focal length 38.04 mm, uncertainty 0.05 mm, back focal length >= 38 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked ").contains("the value is 0.04 mm inside the limit, nearer than the uncertainty ± 0.05 mm"), "{}", r.out);
    let r = go("back focal length 37.9 mm, uncertainty 0.05 mm, back focal length >= 38 mm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("0.1 mm outside the limit, and 0.05 mm outside even at the best end of the uncertainty"), "{}", r.out);
    // Two limits, both read: the lower passes and the upper is too near.
    let r = go("flange distance 17.53 mm, uncertainty 0.01 mm, nominal 17.526 mm, tolerance 0.02 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("margin 0.006 mm after the uncertainty"), "{}", r.out);
    let r = go("flange distance 17.53 mm, uncertainty 0.01 mm, flange distance >= 17.52 mm, flange distance <= 17.535 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("PASS flange distance >= 17.52 mm") && r.out.contains("Not checked flange distance <= 17.535 mm"), "{}", r.out);
    // Exactly the uncertainty from a limit passes.
    assert_eq!(go("flange distance 17.53 mm, uncertainty 0.01 mm, flange distance >= 17.52 mm, flange distance <= 17.54 mm").code, 0);
    // A fail beats a not checked.
    let r = go("flange distance 17.53 mm, uncertainty 0.01 mm, flange distance >= 17.54 mm, flange distance <= 17.535 mm");
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn wedge_runout_and_beam_deviation() {
    let r = go("runout 0.008 mm, diameter 25 mm, index 1.5168, uncertainty 0.001 mm, wedge <= 3 arcmin, beam deviation <= 2 arcmin, runout <= 0.01 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("wedge = runout / diameter = 0.008 mm / 25 mm = 0.32 mrad = 1.100079 arcmin ± 0.13751 arcmin (the diameter is taken as exact: no diameter uncertainty typed)"), "{}", r.out);
    assert!(r.out.contains("beam deviation of a thin wedge = (n - 1) x wedge = (1.5168 - 1) x 1.100079 arcmin = 0.568521 arcmin ± 0.071065 arcmin (the index is taken as exact: no index uncertainty typed)"), "{}", r.out);
    assert!(r.line("PASS wedge").contains("1.100079 arcmin ± 0.13751 arcmin: 1.899921 arcmin inside the limit, 1.762411 arcmin to spare after the uncertainty"), "{}", r.out);
    assert!(r.line("PASS beam deviation").contains("0.568521 arcmin ± 0.071065 arcmin: 1.431479 arcmin inside the limit, 1.360414 arcmin to spare"), "{}", r.out);
    assert!(r.line("PASS runout").contains("0.008 mm ± 0.001 mm: 0.002 mm inside the limit, 0.001 mm to spare"), "{}", r.out);
    // The uncertainty of the diameter and of the index count when they are typed.
    let r = go("runout 0.008 mm, diameter 25 mm, diameter uncertainty 0.05 mm, index 1.5168, index uncertainty 0.0002, uncertainty 0.001 mm, wedge <= 3 arcmin, beam deviation <= 2 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("= 1.100079 arcmin ± 0.137527 arcmin") && !r.out.contains("taken as exact"), "{}", r.out);
    assert!(r.line("PASS beam deviation").contains("± 0.071075 arcmin"), "{}", r.out);
    // A wedge that was measured, with its deviation; the edges of the guard.
    let g = |lim: &str| go(&format!("wedge 2.1 arcmin, uncertainty 0.2 arcmin, index 1.5168, wedge <= {lim} arcmin"));
    assert_eq!(g("3").code, 0);
    assert_eq!(g("2.3").code, 0);
    assert_eq!(g("2.2").code, 5);
    assert_eq!(g("2").code, 5);
    assert_eq!(g("1.9").code, 3);
    assert_eq!(g("1.8").code, 3);
    let r = go("wedge 2.1 arcmin, uncertainty 0.2 arcmin, index 1.5168, index uncertainty 0.0002, wedge <= 3 arcmin, beam deviation <= 1.15 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("INFO measured").contains("wedge 2.1 arcmin ± 0.2 arcmin"), "{}", r.out);
    assert!(r.out.contains("= 1.08528 arcmin ± 0.103361 arcmin"), "{}", r.out);
    assert!(r.line("Not checked beam deviation").contains("the value is 0.06472 arcmin inside the limit, nearer than the uncertainty ± 0.103361 arcmin"), "{}", r.out);
    // A measured deviation gives the wedge: 2.902477 arcmin, which is 0.097523 under 3, nearer than its uncertainty 0.193502.
    let r = go("beam deviation 1.5 arcmin, uncertainty 0.1 arcmin, index 1.5168, index uncertainty 0.0002, wedge <= 3.2 arcmin, beam deviation <= 2 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("wedge = deviation / (n - 1) = 1.5 arcmin / 0.5168 = 2.902477 arcmin ± 0.193502 arcmin"), "{}", r.out);
    assert!(r.line("PASS wedge").contains("2.902477 arcmin ± 0.193502 arcmin: 0.297523 arcmin inside the limit, 0.104022 arcmin to spare"), "{}", r.out);
    let r = go("beam deviation 1.5 arcmin, uncertainty 0.1 arcmin, index 1.5168, index uncertainty 0.0002, wedge <= 3 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked wedge").contains("the value is 0.097523 arcmin inside the limit, nearer than the uncertainty ± 0.193502 arcmin"), "{}", r.out);
}

#[test]
fn a_reading_of_exactly_zero_and_a_wedge_that_is_not_thin() {
    let r = go("wedge 0 arcmin, uncertainty 0.2 arcmin, wedge <= 3 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked wedge").contains("a reading of exactly 0 is not used"), "{}", r.out);
    let r = go("runout 0 mm, diameter 25 mm, uncertainty 0.001 mm, runout <= 0.01 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    let r = go("autocollimator reading 0 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin");
    assert_eq!(r.code, 5, "{}", r.out);
    // 6 deg of wedge: the beam deviation of a thin wedge is not worked out, and a limit on it is refused as one that cannot be read.
    let r = go("wedge 6 deg, uncertainty 0.1 deg, index 1.5168, wedge <= 10 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("the wedge of 6 deg is over 5 deg: the thin-wedge beam deviation (n - 1) x wedge is not worked out"), "{}", r.out);
    let r = go("wedge 6 deg, uncertainty 0.1 deg, index 1.5168, wedge <= 10 deg, beam deviation <= 4 deg");
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("does not give a beam deviation"), "{}", r.err);
}

#[test]
fn the_beam_of_an_autocollimator_turns_twice_the_tilt_and_the_goniometer_reads_the_angle() {
    let r = go("autocollimator reading 12 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin, autocollimator reading <= 14 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("mirror tilt = reading / 2 = 6 arcmin ± 0.2 arcmin (the reading is the angle of the beam, which turns by twice the tilt of a plane mirror; its uncertainty is halved too)"), "{}", r.out);
    assert!(r.line("PASS mirror tilt").contains("6 arcmin ± 0.2 arcmin: 1 arcmin inside the limit, 0.8 arcmin to spare"), "{}", r.out);
    assert!(r.line("PASS autocollimator reading").contains("12 arcmin ± 0.4 arcmin: 2 arcmin inside the limit, 1.6 arcmin to spare"), "{}", r.out);
    // Taken for the tilt, the reading would pass 5 arcmin by far; as it is, the tilt is 6 and fails it.
    let r = go("autocollimator reading 12 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 5.5 arcmin");
    assert_eq!(r.code, 3, "{}", r.out);
    assert_eq!(go("autocollimator reading 12 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 6.2 arcmin").code, 0);
    assert_eq!(go("autocollimator reading 12 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 6.1 arcmin").code, 5);
    // A tilt of the other sense counts by its size; in other units.
    let r = go("autocollimator reading -720 arcsec, reading is beam angle, uncertainty 24 arcsec, mirror tilt <= 7 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS mirror tilt").contains("size of 360 arcsec") || r.line("PASS mirror tilt").contains("6 arcmin"), "{}", r.out);
    let r = go("mirror tilt 0.0017453 rad, uncertainty 1 mrad, mirror tilt <= 5 mrad");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // The goniometer: signed, with a band in other units.
    let r = go("goniometer angle 90.0021 deg, uncertainty 5 arcsec, nominal 90 deg, tolerance 30 arcsec");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("90.0021 deg ± 0.001389 deg, band 89.991667 .. 90.008333 deg: 0.010433 deg above the lower end, 0.006233 deg below the upper end; margin 0.004844 deg after the uncertainty"), "{}", r.out);
    let r = go("goniometer angle 5400.126 arcmin, uncertainty 0.0833333 arcmin, nominal 90 deg, tolerance 0.5 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = go("goniometer angle 89.99 deg, uncertainty 5 arcsec, goniometer angle >= 90 deg");
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn many_lines_in_a_file_and_json() {
    let d = Dir::new("me1");
    let f = d.file("m.txt", "# made up\nfocal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm\n\nwedge 2.1 arcmin, uncertainty 0.2 arcmin, wedge <= 1.8 arcmin\n");
    let r = wavefront(&["measure", &f]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("PASS focal length within") && r.out.contains("FAIL wedge <= 1.8 arcmin"), "{}", r.out);
    let r = wavefront(&["measure", &d.file("c.txt", "focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1"), "--json"]);
    assert_eq!(r.code, 2, "a last line with no line end may be cut: {}{}", r.out, r.err);
    let r = wavefront(&["measure", &d.file("b.txt", "focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm\nwedge 2.1 arcmin, uncertainty 0.2 arcmin\n")]);
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("line 2: the spec is missing"), "{}", r.err);
    let r = wavefront(&["measure", "focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["exit_code"], 0);
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["result"] == "PASS" && i["text"].as_str().unwrap().contains("margin 0.03 mm")), "{}", r.out);
    assert!(wavefront(&["measure", "--help"]).out.contains("Decision rule"));
}

#[test]
fn bad_input_is_refused_with_its_reason() {
    let bad = |line: &str, want: &str| {
        let r = go(line);
        assert_eq!(r.code, 2, "{line}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "{line}: wanted {want:?} in {}", r.err);
    };
    let ok = "uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm";
    bad(ok, "no measured value");
    bad(&format!("focal length 50 mm, back focal length 38 mm, {ok}"), "one measured value on a line");
    bad("focal length 50 mm, nominal 50 mm, tolerance 0.1 mm", "needs its uncertainty");
    bad("focal length 50 mm, uncertainty 0 mm, nominal 50 mm, tolerance 0.1 mm", "above 0");
    bad("focal length 50 mm, uncertainty NaN mm, nominal 50 mm, tolerance 0.1 mm", "needs a number");
    bad("focal length 50 mm, uncertainty 0.03, nominal 50 mm, tolerance 0.1 mm", "is not a length");
    bad("focal length 50 mm, uncertainty 0.03 arcmin, nominal 50 mm, tolerance 0.1 mm", "is not a length");
    bad("focal length 50 mm, uncertainty 100 %, nominal 50 mm, tolerance 0.1 mm", "under 100 %");
    bad("focal length 50, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm", "the unit is asked for");
    bad(&format!("focal length 50 inch, {ok}"), "is not a length");
    bad(&format!("focal length 0 mm, {ok}"), "is above 0");
    bad(&format!("flange distance -17.5 mm, {ok}"), "is above 0");
    bad(&format!("focal length NaN mm, {ok}"), "needs a number");
    bad(&format!("focal length 50,04 mm, {ok}"), "the unit is asked for");
    bad(&format!("angle 10 arcmin, {ok}"), "which angle is it?");
    bad(&format!("tilt 10 arcmin, {ok}"), "which angle is it?");
    bad(&format!("reading 10 arcmin, {ok}"), "which angle is it?");
    bad("focal length 50 mm, uncertainty 0.03 mm", "the spec is missing");
    bad("autocollimator reading 12 arcmin, reading is twice, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin", "write reading is beam angle");
    bad("autocollimator reading 12 arcmin, reading is mirror tilt, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin", "given twice");
    bad("mirror tilt 12 arcmin, reading is beam angle, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin", "is for an autocollimator reading");
    bad("focal length 50 mm, uncertainty 0.03 mm, nominal 50 mm", "go together");
    bad("focal length 50 mm, uncertainty 0.03 mm, tolerance 0.1 mm", "go together");
    bad("focal length 50 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0 mm", "the tolerance is above 0");
    bad("focal length 50 mm, uncertainty 0.03 mm, nominal 50, tolerance 0.1 mm", "needs its unit");
    bad("focal length 50 mm, uncertainty 0.03 mm, nominal 50 arcmin, tolerance 0.1 mm", "is not a length");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, nominal 2 arcmin, tolerance 1 arcmin", "nominal and tolerance are for focal length");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, wedge >= 1 arcmin", "takes <= only");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, wedge <= -1 arcmin", "size limit is 0 or more");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, wedge <= 3", "the limit needs its unit");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, wedge <= 3 mm", "the limit needs its unit");
    bad("wedge -2 arcmin, uncertainty 0.2 arcmin, wedge <= 3 arcmin", "is a size, 0 or more");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, wedge <= 3 arcmin, wedge <= 4 arcmin", "is given twice");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, colour <= 3 mm", "is not a quantity that measure knows");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, focal length >= 3 mm", "does not give a focal length");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, beam deviation <= 3 arcmin", "needs the index");
    bad("runout 0.01 mm, uncertainty 0.001 mm, wedge <= 3 arcmin", "a runout needs the diameter");
    bad("wedge 2 arcmin, diameter 25 mm, uncertainty 0.2 arcmin, wedge <= 3 arcmin", "a diameter is for a runout");
    bad("focal length 50 mm, index 1.5, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm", "an index is for a wedge");
    bad("wedge 2 arcmin, index 0.9, uncertainty 0.2 arcmin, wedge <= 3 arcmin", "above 1 and under 5");
    bad("wedge 2 arcmin, index 1.5 mm, uncertainty 0.2 arcmin, wedge <= 3 arcmin", "is a plain number");
    bad("wedge 2 arcmin, index uncertainty 0.001, uncertainty 0.2 arcmin, wedge <= 3 arcmin", "needs the index");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, uncertainty 0.3 arcmin, wedge <= 3 arcmin", "given twice");
    bad("wedge 2 arcmin, uncertainty 0.2 arcmin, wedge <= 3 arcmin, colour red", "is not an input of measure");
    bad("wedge 0 arcmin, uncertainty 2 %, wedge <= 3 arcmin", "of a reading of 0 is 0");
    bad("wedge 2 arcmin, uncertainty 0.2 mrad2, wedge <= 3 arcmin", "is not an angle");
    let r = wavefront(&["measure", "--bogus"]);
    assert_eq!(r.code, 2);
    assert_eq!(wavefront(&["measure", "/no/such/file.txt"]).code, 2);
}

#[test]
fn a_diverging_lens_has_a_focal_length_below_zero() {
    // By hand: -50 mm against -50 +- 0.5 mm, uncertainty 0.1: 0.5 mm inside both ends. -50.7 is 0.2 past the lower end.
    let line = |v: &str| format!("focal length {v} mm, uncertainty 0.1 mm, nominal -50 mm, tolerance 0.5 mm");
    let r = go(&line("-50"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("band -50.5 .. -49.5 mm"), "{}", r.out);
    assert_eq!(go(&line("-50.7")).code, 3);
    assert_eq!(go(&line("50")).code, 3);
    assert_eq!(go("back focal length -42 mm, uncertainty 0.1 mm, back focal length <= -40 mm").code, 0);
}

#[test]
fn an_autocollimator_that_shows_the_mirror_tilt_is_not_halved() {
    // The instrument shows 12 arcmin of mirror tilt: 12 is 5 over 7, a FAIL. Halved it was 6 and passed.
    let line = |says: &str| go(&format!("autocollimator reading 12 arcmin{says}, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin"));
    let r = line(", reading is mirror tilt");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL mirror tilt").contains("12 arcmin ± 0.4 arcmin: 5 arcmin outside the limit"), "{}", r.out);
    // Not said: Not checked, with both tilts. A limit on the reading itself needs no such word.
    let r = line("");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let l = r.line("Not checked mirror tilt <= 7 arcmin");
    assert!(l.contains("6 arcmin when") && l.contains("12 arcmin when") && l.contains("reading is beam angle, or reading is mirror tilt"), "{l}");
    let r = go("autocollimator reading 12 arcmin, uncertainty 0.4 arcmin, autocollimator reading <= 14 arcmin");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}
