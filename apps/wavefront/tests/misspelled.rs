//! A measured file (quantity, frequency, field, value, unit) with a name that Wave does not know. A name with one or two wrong
//! letters leaves the lines open that its row could count for. A name that a person chose is listed as not used, and hurts nothing.

mod common;

use common::check;

/// The verdict lines of an output.
fn verdicts(out: &str) -> Vec<&str> {
    out.lines().filter(|l| ["PASS ", "FAIL ", "Not checked "].iter().any(|w| l.starts_with(w))).collect()
}

/// By hand: P1 has 120, P2 has 110 and P3 has 40, and the limit is 100 over the whole field, so P3 fails. With its quantity
/// misspelled the row was left out, and the other two passed.
#[test]
fn a_misspelled_quantity_does_not_leave_its_point_out_of_a_pass() {
    let rows = |third: &str| format!("luminance,,P1,120,cd/m2\nluminance,,P2,110,cd/m2\n{third},,P3,40,cd/m2\n");
    let spec = "luminance, whole field, >= 100 cd/m2\nluminance, point P1, >= 100 cd/m2\n";
    let r = check("typo", spec, &rows("luminence"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let v = verdicts(&r.out);
    assert!(["\"luminence\"", "line 4", "close to \"luminance\"", "Correct the name"].iter().all(|w| v[0].contains(w)) && v[0].starts_with("Not checked "), "{}", v[0]);
    // The row is at P3, so with the right name it would not count for P1 either.
    assert!(v[1].starts_with("PASS "), "{}", v[1]);
    assert!(r.out.contains("Quantities in measured.csv that are not used:\n  \"luminence\": line 4, not recognized"), "{}", r.out);
    assert_eq!(check("typo-corrected", spec, &rows("luminance"), &[]).code, 3);
    // At the point of the line it counts: P3 has no row with the right name.
    let r = check("typo-point", "luminance, point P3, >= 30 cd/m2\n", &rows("luminence"), &[]);
    assert!(r.code == 5 && verdicts(&r.out)[0].contains("\"luminence\""), "{}", r.out);
    // 90 is under 100 with the right name, so the FAIL stays.
    let low = rows("luminence").replace("120", "90");
    assert_eq!(check("typo-fail", spec, &low, &[]).code, 3);
}

/// By hand: the lowest point with the right name is 30 %, over 20 %. The row at field 0.7 has 10 %, which is under it. The energy at
/// 10 um is 85 %, over 80 %, and the misspelled row says 70 % at the same radius.
#[test]
fn a_curve_and_a_lens_job_are_not_passed_beside_a_misspelled_row() {
    let ri = |name: &str| format!("relative illumination,,0,100,%\nrelative illumination,,0.5,60,%\nrelative illumination,,1.0,30,%\n{name},,0.7,10,%\n");
    let spec = "relative illumination, fields 0 .. 1.0, >= 20 %\n";
    assert_eq!(check("ri-typo", spec, &ri("relative ilumination"), &[]).code, 5);
    assert_eq!(check("ri-right", spec, &ri("relative illumination"), &[]).code, 3);
    let d = common::Dir::new("lens-typo");
    let run = |last: &str| {
        let s = d.file("spec.csv", "encircled energy, radius 10 um, field 0, 550 nm, >= 80 %\n");
        let m = d.file("measured.csv", &format!("quantity,frequency,field,value,unit,wavelength,radius\nencircled energy,,0,85,%,550 nm,10 um\n{last}"));
        common::wavefront(&["check", &s, &m])
    };
    let r = run("");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = run("encircled enregy,,0,70,%,550 nm,10 um\n");
    assert!(r.code == 5 && r.line("Not checked  ").contains("close to \"encircled energy\""), "{}{}", r.out, r.err);
}

/// By hand: 120 and 110 are over 100, and the row at P3 has 40. It was measured 1 mm out of focus and there is no row in focus,
/// so with the right name nothing would be judged.
#[test]
fn a_misspelled_row_out_of_focus_does_not_pass() {
    let d = common::Dir::new("typo-defocus");
    let s = d.file("spec.csv", "luminance, whole field, >= 100 cd/m2\n");
    let run = |name: &str| {
        let rows = format!("quantity,frequency,field,value,unit,defocus\nluminance,,P1,120,cd/m2,0 mm\nluminance,,P2,110,cd/m2,0 mm\n{name},,P3,40,cd/m2,1 mm\n");
        common::wavefront(&["check", &s, &d.file("measured.csv", &rows)])
    };
    for name in ["luminance", "luminence"] {
        let r = run(name);
        assert_eq!(r.code, 5, "{name}: {}{}", r.out, r.err);
    }
}

/// By hand: 22 nm at 550 nm is 0.04 waves, and Marechal gives (1 - (2 pi 0.04)^2 / 2)^2 = 0.968^2 = 0.938, over 0.8. A measured
/// ratio of 0.5 does not agree with that, so the line is Not checked, also when its name is misspelled.
#[test]
fn a_misspelled_strehl_ratio_beside_the_rms_error_does_not_pass() {
    let spec = "strehl ratio, Marechal at 550 nm, field 0, >= 0.8\n";
    let rms = "wavefront error rms,,0,22,nm\n";
    let r = check("strehl-alone", spec, rms, &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for (i, name) in ["strehl ratio", "strehl ratoi"].into_iter().enumerate() {
        let r = check(&format!("strehl-{i}"), spec, &format!("{rms}{name},,0,0.5,\n"), &[]);
        assert_eq!(r.code, 5, "{name}: {}{}", r.out, r.err);
    }
}

/// Names that people choose, and real quantities that Wave does not check, change no result. They are listed.
#[test]
fn a_name_that_is_not_a_misspelling_is_listed_and_changes_nothing() {
    // By hand: 0.41 is over 0.35, 120 and 110 are over 100, 38 g is under 40 g. Over the whole field one point alone would be Not
    // checked, so there are two.
    let good = "mtf,30 lp/mm,0.7,0.41,\nluminance,,P1,120,cd/m2\nluminance,,P2,110,cd/m2\nmass,,,38,g\n";
    let spec = "mtf, 30 lp/mm, field 0.7, >= 0.35\nluminance, whole field, >= 100 cd/m2\nmass, <= 40 g\n";
    let r = check("no-free", spec, good, &[]);
    assert!(r.code == 0 && !r.out.contains("not used"), "{}{}", r.out, r.err);
    for (i, name) in ["ctf", "ptf", "mtf50", "peak luminance", "mask", "attenuation", "vendor score", "tolerance tilt"].into_iter().enumerate() {
        let r = check(&format!("free-{i}"), spec, &format!("{good}{name},30 lp/mm,0.7,0.1,\n"), &[]);
        assert_eq!(r.code, 0, "{name}: {}{}", r.out, r.err);
        assert!(r.out.contains(&format!("  \"{name}\": line 6, ")), "{name}: {}", r.out);
    }
    let r = check("free-json", spec, &format!("{good}vendor score,,,0.1,\n"), &["--json"]);
    let j: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!((r.code, j["not_used"][0]["quantity"].as_str()), (0, Some("vendor score")), "{}", r.out);
}

/// By hand: 0.5 arcmin is under 1 arcmin, and 3 arcmin is over it.
#[test]
fn a_misspelled_tolerance_is_named_and_a_different_one_is_not_in_the_way() {
    let spec = "tolerance tilt, <= 1 arcmin\n";
    let go = |name: &str, rows: &str| check(name, spec, rows, &[]);
    for (i, typed) in ["tolerance tlit", "tolerance tlt", "tolerence tilt"].into_iter().enumerate() {
        let r = go(&format!("tol-typo-{i}"), &format!("{typed},,,0.5,arcmin\n"));
        assert!(r.code == 5 && verdicts(&r.out)[0].contains(&format!("\"{typed}\"")), "{typed}: {}{}", r.out, r.err);
    }
    let right = "tolerance tilt,,,0.5,arcmin\n";
    assert_eq!(go("tol-twice", &format!("{right}tolerance tlit,,,3,arcmin\n")).code, 5);
    for (i, free) in ["tolerance tip", "tolerance tilt y", "tolerance tile"].into_iter().enumerate() {
        let r = go(&format!("tol-free-{i}"), &format!("{right}{free},,,3,arcmin\n"));
        assert!(r.code == 0 && r.out.contains(&format!("  \"{free}\": line 3, no requirement has this name")), "{free}: {}{}", r.out, r.err);
    }
}

/// By hand: the points 100, 60 and 30 % are over 20 %, and the row at field 0.7 has 10 %, which is under it. Relative illuminance is
/// the same quantity, so that row fails the curve, whichever of the two words the spec has. Before, it was left out.
#[test]
fn relative_illuminance_is_relative_illumination() {
    let rows = |a: &str, b: &str| format!("{a},,0,100,%\n{a},,0.5,60,%\n{a},,1.0,30,%\n{b},,0.7,10,%\n");
    let (one, two) = ("relative illumination", "Relative illuminance");
    for (i, (spec, a, b)) in [(one, one, two), (two, one, one), (two, two, two), (one, two, one)].into_iter().enumerate() {
        let line = format!("{spec}, fields 0 .. 1.0, >= 20 %\n");
        let r = check(&format!("ri-word-{i}"), &line, &rows(a, b), &[]);
        assert!(r.code == 3 && !r.out.contains("not used"), "{spec}, {a}, {b}: {}{}", r.out, r.err);
        assert_eq!(check(&format!("ri-word-good-{i}"), &line, &rows(a, b).replace("0.7,10,", "0.7,50,"), &[]).code, 0);
    }
    let r = check("ri-word-typo", "relative illumination, fields 0 .. 1.0, >= 20 %\n", &rows(one, "relative iluminance"), &[]);
    assert!(r.code == 5 && verdicts(&r.out)[0].contains("\"relative iluminance\""), "{}{}", r.out, r.err);
}

/// By hand: a corner shading of 10 % at field 0.7 is an illumination of 10 %, under 20 %, or one of 100 - 10 = 90 %, over it. The name
/// does not say which. At field 1.0 the illumination is 30 %, and no other row is there.
#[test]
fn corner_shading_leaves_the_line_open() {
    let rows = |name: &str| format!("relative illumination,,0,100,%\nrelative illumination,,0.5,60,%\nrelative illumination,,1.0,30,%\n{name},,0.7,10,%\n");
    for (i, name) in ["corner shading", "lens shading"].into_iter().enumerate() {
        let r = check(&format!("shading-{i}"), "relative illumination, fields 0 .. 1.0, >= 20 %\n", &rows(name), &[]);
        let v = verdicts(&r.out);
        assert_eq!(r.code, 5, "{name}: {}{}", r.out, r.err);
        assert!([format!("\"{name}\"").as_str(), "line 5", "missing from it to 100 %", "delete its rows"].iter().all(|w| v[0].contains(w)), "{}", v[0]);
        assert!(!r.out.contains("misspelling"), "{}", r.out);
        assert_eq!(check(&format!("shading-point-{i}"), "relative illumination, field 1.0, >= 25 %\n", &rows(name), &[]).code, 0);
        // 30 is under 40, so the FAIL stays.
        assert_eq!(check(&format!("shading-fail-{i}"), "relative illumination, fields 0 .. 1.0, >= 40 %\n", &rows(name), &[]).code, 3);
    }
}

/// The table is -4 % x field, and a row at field 0.75 says -8 % where the straight line has -3 %. With its quantity misspelled the row was
/// left out, and a map was written for a lens that is not this one.
#[test]
fn a_misspelled_distortion_row_gives_no_map() {
    let d = common::Dir::new("typo-warp");
    let line = "field is height, field by panel, panel 200 x 200 px, full field 150 px, grid 21 x 21, max error <= 0.5 px";
    let to = d.0.join("map.csv");
    let run = |last: &str| {
        let f = d.file("d.csv", &format!("quantity,frequency,field,value,unit\ndistortion,,0.25,-1,%\ndistortion,,0.5,-2,%\ndistortion,,1.0,-4,%\n{last}"));
        common::wavefront(&["warp", &f, line, "--to", &to.to_string_lossy()])
    };
    let r = run("distorsion,,0.75,-8,%\n");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let told = r.line("Not checked distortion");
    assert!(["\"distorsion\"", "line 5 of d.csv", "Correct the name"].iter().all(|w| told.contains(w)) && !to.exists(), "{}", r.out);
    // A quantity of its own is not in the way.
    let r = run("tv distortion,,,-1.5,%\nmtf,30 lp/mm,0.7,0.41,\n");
    assert!(r.code == 0 && to.exists(), "{}{}", r.out, r.err);
}

/// The first file has the distortion in %. The second has one row in %, and a misspelled one of -0.012 with no unit, which may be -1.2 % or
/// -0.012 %. It was left out, and the answer was "the same in 2 files".
#[test]
fn a_misspelled_quantity_does_not_agree_between_files() {
    let d = common::Dir::new("typo-conventions");
    let head = "quantity,frequency,field,value,unit\n";
    let run = |a: &str, b: &str| {
        let (a, b) = (d.file("a.csv", &format!("{head}{a}")), d.file("b.csv", &format!("{head}{b}")));
        common::wavefront(&["conventions", &a, &b])
    };
    let good = "distortion,,1.0,-1.2,%\n";
    let r = run(good, &format!("{good}distorsion,,0.5,-0.012,\n"));
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let told = r.line("Not checked distortion");
    assert!(["\"distorsion\"", "line 3 of b.csv", "Correct the name"].iter().all(|w| told.contains(w)), "{}", r.out);
    // Misspelled in the same way in both files, or in one file only, beside a quantity that agrees.
    let mass = "mass,,,38,g\n";
    assert_eq!(run("distorsion,,1.0,-1.2,\n", "distorsion,,1.0,-0.012,\n").code, 5);
    assert_eq!(run(&format!("{mass}{good}"), &format!("{mass}distorsion,,1.0,-1.2,%\n")).code, 5);
    // A percent and a length are two kinds, so the FAIL stays.
    assert_eq!(run(good, "distortion,,1.0,-1.2,mm\ndistorsion,,0.5,-1,%\n").code, 3);
    // A quantity of its own is compared as before.
    let own = format!("{good}tv distortion,,,-1.5,%\n");
    assert_eq!(run(&own, &own).code, 0);
}
