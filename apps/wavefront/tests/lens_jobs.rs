//! Rows 44, 49, 50, 53, 52, 51, 67 and 113 through the program, from two files to the words and the exit code. The files are
//! made here: no real optics file is in the repository. A false PASS is the worst fault, so most cases are about what must not pass.

mod common;
use common::{wavefront, Dir};

const BASE: &str = "quantity,frequency,field,value,unit";

/// One requirement: the exit code and its result line. The measured file has the base columns, then `extra` (names), then rows.
fn go(name: &str, spec: &str, extra: &str, rows: &str) -> (i32, String) {
    let d = Dir::new(name);
    let s = d.file("spec.csv", &format!("{spec}\n"));
    let head = if extra.is_empty() { BASE.to_string() } else { format!("{BASE},{extra}") };
    let m = d.file("measured.csv", &format!("{head}\n{rows}"));
    let r = wavefront(&["check", &s, &m]);
    assert!(r.code != 2, "{spec} was refused: {}", r.err);
    let l = r.out.lines().find(|l| l.starts_with("PASS ") || l.starts_with("FAIL ") || l.starts_with("Not checked ")).unwrap_or_else(|| panic!("no result in:\n{}", r.out)).to_string();
    let want = if l.starts_with("PASS") { 0 } else if l.starts_with("FAIL") { 3 } else { 5 };
    assert_eq!(r.code, want, "{l}");
    (r.code, l)
}
fn pass(n: &str, s: &str, e: &str, m: &str) -> String {
    let (_, l) = go(n, s, e, m);
    assert!(l.starts_with("PASS "), "{s}: {l}");
    l
}
fn fail(n: &str, s: &str, e: &str, m: &str) -> String {
    let (_, l) = go(n, s, e, m);
    assert!(l.starts_with("FAIL "), "{s}: {l}");
    l
}
fn not(n: &str, s: &str, e: &str, m: &str, why: &str) {
    let (_, l) = go(n, s, e, m);
    assert!(l.starts_with("Not checked ") && l.contains(why), "{s}: {l} should say {why}");
}
fn refused(name: &str, spec: &str) -> String {
    let d = Dir::new(name);
    let s = d.file("s.csv", &format!("{spec}\n"));
    let m = d.file("m.csv", &format!("{BASE}\neye relief,,,12,mm\n"));
    let r = wavefront(&["check", &s, &m]);
    assert!(r.code == 2 && r.out.is_empty(), "{spec} should be refused: {} {}", r.code, r.out);
    r.err
}

// ---------------------------------------------------------------- row 44: spot diagram

/// Four rays at field 0.7, 550 nm, in um: (3, 0), (-3, 0), (0, 4), (0, -4). Centroid (0, 0).
/// By hand: r^2 = 9, 9, 16, 16; mean 12.5; rms = sqrt(12.5) = 3.5355 um.
fn spot_rows(unit: &str, k: f64) -> String {
    let mut s = String::new();
    for (i, (x, y)) in [(3., 0.), (-3., 0.), (0., 4.), (0., -4.)].iter().enumerate() {
        s += &format!("spot x,,0.7,{},{unit},550 nm,{}\nspot y,,0.7,{},{unit},550 nm,{}\n", x * k, i + 1, y * k, i + 1);
    }
    s
}
const SP: &str = "wavelength,ray";

#[test]
fn a_spot_radius_is_worked_out_from_the_points_about_the_centroid_and_held_against_a_limit() {
    let spec = |lim: &str| format!("spot rms radius, field 0.7, 550 nm, centroid, 4 rays, {lim}");
    let l = pass("sp1", &spec("<= 3.6 um"), SP, &spot_rows("um", 1.));
    assert!(l.contains("3.54 um") && l.contains("centroid at (0, 0) um"), "{l}");
    fail("sp2", &spec("<= 3.5 um"), SP, &spot_rows("um", 1.));
    // At its limit: sqrt(12.5) = 3.5355339059.
    pass("sp3", &spec("<= 3.5355339059 um"), SP, &spot_rows("um", 1.));
    // The same rays in mm, and the limit in mm.
    pass("sp4", &spec("<= 0.0036 mm"), SP, &spot_rows("mm", 0.001));
}

#[test]
fn a_spot_radius_about_the_chief_ray_is_another_number() {
    // Chief ray at (1, 0): distances^2 = 4, 16, 17, 17; mean 13.5; rms = 3.6742 um.
    let rows = format!("{}chief ray x,,0.7,1,um,550 nm,\nchief ray y,,0.7,0,um,550 nm,\n", spot_rows("um", 1.));
    let spec = |lim: &str| format!("spot rms radius, field 0.7, 550 nm, chief ray, 4 rays, {lim}");
    let l = pass("spc1", &spec("<= 3.7 um"), SP, &rows);
    assert!(l.contains("3.67 um") && l.contains("chief ray at (1, 0) um"), "{l}");
    fail("spc2", &spec("<= 3.6 um"), SP, &rows);
    // Without the chief ray rows it is not judged, and it is not the centroid one.
    not("spc3", &spec("<= 3.7 um"), SP, &spot_rows("um", 1.), "chief ray x");
}

#[test]
fn the_airy_radius_is_shown_beside_the_spot_and_is_never_the_limit() {
    // 1.22 x 0.55 um x 2.8 = 1.8788 um.
    let rows = format!("f number,,,2.8,,,\n{}", spot_rows("um", 1.));
    let l = pass("spa1", "spot rms radius, field 0.7, 550 nm, centroid, 4 rays, <= 3.6 um", SP, &rows);
    assert!(l.contains("Airy radius is 1.88 um") && l.contains("not the limit"), "{l}");
    assert!(refused("spa2", "spot rms radius, field 0.7, 550 nm, centroid, 4 rays, <= Airy").contains("Airy radius"));
    assert!(refused("spa3", "spot rms radius, field 0.7, 550 nm, centroid, 4 rays, <= 1 airy").contains("never its limit"));
}

#[test]
fn a_spot_with_missing_or_doubtful_rays_is_not_checked() {
    let s = "spot rms radius, field 0.7, 550 nm, centroid, 4 rays, <= 3.6 um";
    let rows = spot_rows("um", 1.);
    // Three rays of four asked: one point of the cloud is gone, and the radius of the rest is another number.
    let three: String = rows.lines().take(6).map(|l| format!("{l}\n")).collect();
    not("spm1", s, SP, &three, "3 rays were measured");
    // A ray with an x and no y.
    let lonely: String = rows.lines().take(7).map(|l| format!("{l}\n")).collect();
    not("spm2", s, SP, &lonely, "only its x");
    not("spm3", s, SP, &format!("{rows}spot x,,0.7,9,um,550 nm,1\n"), "twice");
    // Another wavelength is never taken for this one.
    not("spm4", s, SP, &rows.replace("550 nm", "450 nm"), "450");
    not("spm5", s, SP, &rows.replace(",0.7,", ",0.5,"), "no spot rays");
    // The unit is never guessed.
    not("spm6", s, SP, &rows.replace(",um,", ",,"), "no unit");
    not("spm7", s, SP, &rows.replace(",um,", ",deg,"), "not a length");
    // Rays of another wavelength do not count as rays here, and do not spoil the answer.
    pass("spm8", s, SP, &format!("{rows}spot x,,0.7,99,um,450 nm,5\nspot y,,0.7,99,um,450 nm,5\n"));
    // A ray with no number.
    not("spm9", s, SP, &rows.replace(",550 nm,1", ",550 nm,"), "no ray");
    for l in ["spot rms radius, field 0.7, 550 nm, centroid, <= 3.6 um", "spot rms radius, field 0.7, 550 nm, centroid, 4 rays, <= 3.6", "spot rms radius, field 0.7, 550 nm, mean, 4 rays, <= 3.6 um", "spot rms radius, whole field, 550 nm, centroid, 4 rays, <= 3.6 um", "spot rms radius, field 0.7, 550, centroid, 4 rays, <= 3.6 um", "spot rms radius, field 0.7, 550 nm, centroid, 1 rays, <= 3.6 um", "spot rms radius, field 0.7, 550 nm, centroid, 4 rays, >= 3.6 um"] {
        refused("spr", l);
    }
}

// ---------------------------------------------------------------- row 49: encircled energy

#[test]
fn an_encircled_energy_is_read_at_the_radius_asked_in_its_unit() {
    let e = "orientation,wavelength,radius";
    let rows = "encircled energy,,0,50,%,,550 nm,5 um\nencircled energy,,0,80,%,,550 nm,10 um\nencircled energy,,0,92,%,,550 nm,20 um\n";
    let l = pass("ee1", "encircled energy, radius 10 um, field 0, 550 nm, >= 80 %", e, rows);
    assert!(l.contains("80.0 % at radius 10 um"), "{l}");
    fail("ee2", "encircled energy, radius 10 um, field 0, 550 nm, >= 81 %", e, rows);
    // 0.01 mm is 10 um. A fraction limit: 0.8 is 80 %.
    pass("ee3", "encircled energy, radius 0.01 mm, field 0, 550 nm, >= 0.8", e, rows);
    pass("ee4", "encircled energy, radius 10 um, field 0, 550 nm, 75 .. 85 %", e, rows);
    fail("ee5", "encircled energy, radius 10 um, field 0, 550 nm, <= 79 %", e, rows);
}

#[test]
fn a_radius_between_two_measured_ones_is_bounded_by_them_and_says_so() {
    let e = "orientation,wavelength,radius";
    let rows = "encircled energy,,0,50,%,,550 nm,5 um\nencircled energy,,0,80,%,,550 nm,10 um\nencircled energy,,0,92,%,,550 nm,20 um\n";
    // 15 um lies between 10 um (80 %) and 20 um (92 %), and the energy only rises.
    let s = |l: &str| format!("encircled energy, radius 15 um, field 0, 550 nm, {l}");
    let l = pass("eb1", &s(">= 75 %"), e, rows);
    assert!(l.contains("between 80.0 % and 92.0 %") && l.contains("only rises") && l.contains("not interpolated"), "{l}");
    not("eb2", &s(">= 85 %"), e, rows, "only rises");
    fail("eb3", &s(">= 95 %"), e, rows);
    pass("eb4", &s("<= 95 %"), e, rows);
    not("eb5", &s("<= 85 %"), e, rows, "lies between");
    fail("eb6", &s("<= 70 %"), e, rows);
    // Under the smallest radius it is 0 % at least, 50 % at most.
    let low = |l: &str| format!("encircled energy, radius 3 um, field 0, 550 nm, {l}");
    not("eb7", &low(">= 40 %"), e, rows, "lies between");
    fail("eb8", &low(">= 60 %"), e, rows);
    pass("eb9", &low("<= 60 %"), e, rows);
    // Over the largest it is 92 % at least, 100 % at most.
    let high = |l: &str| format!("encircled energy, radius 30 um, field 0, 550 nm, {l}");
    pass("eb10", &high(">= 90 %"), e, rows);
    not("eb11", &high(">= 95 %"), e, rows, "lies between");
}

#[test]
fn an_encircled_energy_with_no_unit_or_no_wavelength_or_a_falling_curve_is_not_checked() {
    let e = "orientation,wavelength,radius";
    let s = "encircled energy, radius 10 um, field 0, 550 nm, >= 80 %";
    not("em1", s, e, "encircled energy,,0,80,%,,550 nm,10\n", "no unit");
    not("em2", s, e, "encircled energy,,0,80,,,550 nm,10 um\n", "above 1");
    not("em3", s, e, "encircled energy,,0,80,%,,550 nm,10 mm\nencircled energy,,0,80,%,,550 nm,10 mm\n", "twice");
    not("em4", s, e, "encircled energy,,0,80,%,,450 nm,10 um\n", "450");
    // The spec names no wavelength and the file has only wavelength rows.
    not("em5", "encircled energy, radius 10 um, field 0, >= 80 %", e, "encircled energy,,0,80,%,,550 nm,10 um\n", "name one");
    // The energy falls as the radius grows.
    not("em6", s, e, "encircled energy,,0,80,%,,550 nm,10 um\nencircled energy,,0,60,%,,550 nm,20 um\n", "only rises");
    not("em7", s, e, "encircled energy,,0.5,80,%,,550 nm,10 um\n", "no encircled energy");
    not("em8", s, e, "encircled energy,,0,120,%,,550 nm,10 um\n", "not possible");
    // A polychromatic row (no wavelength) answers a spec with no wavelength, and only that.
    pass("em9", "encircled energy, radius 10 um, field 0, >= 80 %", e, "encircled energy,,0,80,%,,,10 um\n");
    for l in ["encircled energy, radius 10 um, field 0, >= 80", "encircled energy, 10 um, field 0, >= 80 %", "encircled energy, radius 10, field 0, >= 80 %", "encircled energy, radius 10 um, whole field, >= 80 %"] {
        refused("emr", l);
    }
}

// ---------------------------------------------------------------- row 50: chromatic aberration

const WL: &str = "wavelength,temperature";

#[test]
fn lateral_chromatic_aberration_is_the_height_difference_between_two_named_wavelengths() {
    // By hand: 12.3400 - 12.3450 = -0.0050 mm = -5 um at field 1.0, 656.3 nm minus 486.1 nm. Size 5 um.
    let rows = "chief ray height,,1.0,12.345,mm,486.1 nm,\nchief ray height,,1.0,12.340,mm,656.3 nm,\nchief ray height,,1.0,12.342,mm,587.6 nm,\n";
    let s = |l: &str| format!("chromatic aberration, lateral, field 1.0, 486.1 nm to 656.3 nm, {l}");
    let l = pass("lat1", &s("<= 5 um"), WL, rows);
    assert!(l.contains("-5 um") && l.contains("656.3 nm minus the height at 486.1 nm"), "{l}");
    fail("lat2", &s("<= 4.9 um"), WL, rows);
    // The ends are 5 um apart, and the colour between them lies 560 um from one of them: that is no PASS for the range.
    not("lat8", &s("<= 5 um"), WL, &rows.replace("12.342", "12.9"), "560 um between 656.3 nm and 587.6 nm");
    // The wavelength of the spec is not in the data: not guessed from the other two.
    not("lat3", "chromatic aberration, lateral, field 1.0, 486.1 nm to 700 nm, <= 50 um", WL, rows, "700");
    not("lat4", &s("<= 50 um"), WL, "chief ray height,,1.0,12.345,mm,486.1 nm,\n", "656.3");
    not("lat5", &s("<= 50 um"), WL, &format!("{rows}chief ray height,,1.0,12.0,mm,486.1 nm,\n"), "twice");
    not("lat6", &s("<= 50 um"), WL, &rows.replace("mm", ""), "no unit");
    not("lat7", &s("<= 50 um"), WL, &rows.replace(",1.0,", ",0.5,"), "no chief ray height at");
}

#[test]
fn longitudinal_chromatic_aberration_is_the_focus_difference_and_is_another_number() {
    // By hand: 19.94 - 20.10 = -0.16 mm.
    let rows = "focus position,,,20.10,mm,486.1 nm,\nfocus position,,,19.94,mm,656.3 nm,\n";
    let s = |l: &str| format!("chromatic aberration, longitudinal, 486.1 nm to 656.3 nm, {l}");
    let l = pass("lon1", &s("<= 0.2 mm"), WL, rows);
    assert!(l.contains("-0.16 mm"), "{l}");
    fail("lon2", &s("<= 0.15 mm"), WL, rows);
    not("lon3", &s("<= 0.2 mm"), WL, "focus position,,,20.10,mm,486.1 nm,\n", "656.3");
    // The lateral rows never answer for the longitudinal one.
    not("lon4", &s("<= 0.2 mm"), WL, "chief ray height,,1.0,12.345,mm,486.1 nm,\nchief ray height,,1.0,12.340,mm,656.3 nm,\n", "no \"focus position\"");
    // An achromat: the ends 0.01 mm apart, the middle 0.51 mm away. By hand: 20.01 - 19.5 = 0.51.
    let achromat = "focus position,,,20,mm,486.1 nm,\nfocus position,,,19.5,mm,550 nm,\nfocus position,,,20.01,mm,656.3 nm,\n";
    not("lon7", &s("<= 0.1 mm"), WL, achromat, "0.51 mm between 550 nm and 656.3 nm");
    let l = pass("lon8", &s("<= 0.51 mm"), WL, achromat);
    assert!(l.contains("+0.01 mm") && l.contains("the spread is 0.51 mm"), "{l}");
    // Colours outside the two that were named change nothing. With only the two ends, that is said.
    let l = pass("lon9", &s("<= 0.2 mm"), WL, &format!("{rows}focus position,,,25,mm,1064 nm,\n"));
    assert!(l.contains("no wavelength between them was measured"), "{l}");
    // Two temperatures in the file: which one counts must be said.
    let two = format!("{rows}focus position,,,20.0,mm,486.1 nm,60 C\nfocus position,,,19.9,mm,656.3 nm,60 C\n");
    not("lon5", &s("<= 0.2 mm"), WL, &two.replace("20.10,mm,486.1 nm,\n", "20.10,mm,486.1 nm,20 C\n").replace("19.94,mm,656.3 nm,\n", "19.94,mm,656.3 nm,20 C\n"), "more than one temperature");
    pass("lon6", &format!("{}, at 20 C", s("<= 0.2 mm")), WL, &two.replace("20.10,mm,486.1 nm,\n", "20.10,mm,486.1 nm,20 C\n").replace("19.94,mm,656.3 nm,\n", "19.94,mm,656.3 nm,20 C\n"));
    for l in ["chromatic aberration, <= 5 um", "chromatic aberration, lateral, 486.1 nm to 656.3 nm, <= 5 um", "chromatic aberration, longitudinal, 486.1 nm, <= 0.1 mm", "chromatic aberration, longitudinal, 486.1 nm to 486.1 nm, <= 0.1 mm", "chromatic aberration, longitudinal, 486.1 nm to 656.3 nm, <= 0.1"] {
        refused("lonr", l);
    }
}

// ---------------------------------------------------------------- row 53: field curvature and astigmatism

const OR: &str = "orientation";
/// Sagittal 0, -0.02, -0.04 and tangential 0, 0.01, 0.03 mm at fields 0, 0.5, 1.
/// By hand: the largest focus is 0.04 (sagittal, field 1). Astigmatism T - S: 0, 0.03, 0.07 mm.
fn fc_rows() -> String {
    let mut s = String::new();
    for (f, a, b) in [("0", "0", "0"), ("0.5", "-0.02", "0.01"), ("1", "-0.04", "0.03")] {
        s += &format!("field curvature,,{f},{a},mm,S\nfield curvature,,{f},{b},mm,T\n");
    }
    s
}

#[test]
fn field_curvature_holds_for_sagittal_and_tangential_over_the_field_range() {
    let s = |l: &str| format!("field curvature, fields 0 .. 1, {l}");
    let l = pass("fc1", &s("<= 0.05 mm"), OR, &fc_rows());
    assert!(l.contains("-0.04 mm sagittal at field 1") && l.contains("3 measured fields"), "{l}");
    // Only the two ends: a field curve often bends furthest between them, so the range is not said to hold. A miss is still a miss.
    let ends: String = fc_rows().lines().filter(|l| !l.starts_with("field curvature,,0.5,")).map(|l| format!("{l}\n")).collect();
    not("fc7", &s("<= 0.05 mm"), OR, &ends, "at least one field between");
    fail("fc8", &s("<= 0.035 mm"), OR, &ends);
    let l = fail("fc2", &s("<= 0.035 mm"), OR, &fc_rows());
    assert!(l.contains("sagittal"), "{l}");
    pass("fc3", &s("<= 0.04 mm"), OR, &fc_rows());
    // The tangential curve alone fails a limit of 0.02: 0.03 at field 1.
    let t_only: String = fc_rows().lines().filter(|l| l.ends_with(",T")).map(|l| format!("{l}\n")).collect();
    let l = fail("fc4", &s("<= 0.02 mm"), OR, &t_only);
    assert!(l.contains("tangential"), "{l}");
    // But one curve that holds is not both: the sagittal one is missing.
    not("fc5", &s("<= 0.05 mm"), OR, &t_only, "one of the two never answers for both");
    let s_only: String = fc_rows().lines().filter(|l| l.ends_with(",S")).map(|l| format!("{l}\n")).collect();
    not("fc6", &s("<= 0.05 mm"), OR, &s_only, "only the sagittal focus");
}

#[test]
fn astigmatism_is_the_tangential_focus_minus_the_sagittal_and_needs_both() {
    let s = |l: &str| format!("astigmatism, fields 0 .. 1, {l}");
    let l = pass("as1", &s("<= 0.08 mm"), OR, &fc_rows());
    assert!(l.contains("+0.07 mm at field 1") && l.contains("tangential 0.03 minus sagittal -0.04"), "{l}");
    pass("as2", &s("<= 0.07 mm"), OR, &fc_rows());
    fail("as3", &s("<= 0.06 mm"), OR, &fc_rows());
    let t_only: String = fc_rows().lines().filter(|l| l.ends_with(",T")).map(|l| format!("{l}\n")).collect();
    not("as4", &s("<= 0.5 mm"), OR, &t_only, "only the tangential focus");
    // Field 1 lacks its tangential row: the fields that were whole hold, the range is not.
    let cut: String = fc_rows().lines().filter(|l| !l.starts_with("field curvature,,1,") || l.ends_with(",S")).map(|l| format!("{l}\n")).collect();
    not("as5", &s("<= 0.5 mm"), OR, &cut, "only the sagittal focus was measured at field 1");
    // ... but a failure among them is still a failure.
    fail("as6", "astigmatism, fields 0 .. 1, <= 0.02 mm", OR, &cut);
}

#[test]
fn the_field_range_of_the_spec_must_be_covered_to_its_edge() {
    let s = |l: &str| format!("field curvature, fields {l}, <= 0.05 mm");
    not("fe1", &s("0 .. 1.2"), OR, &fc_rows(), "not covered to its edge");
    let no_zero: String = fc_rows().lines().filter(|l| !l.starts_with("field curvature,,0,")).map(|l| format!("{l}\n")).collect();
    not("fe2", &s("0 .. 1"), OR, &no_zero, "0 was not measured");
    // A range inside the data is judged on its own fields: 0.5 .. 1 does not look at field 0.
    // Here field 0 is far over the limit, and 0.75 is measured between the ends. Without 0.75 only the ends are known.
    let far = fc_rows().replace("field curvature,,0,0,mm,S", "field curvature,,0,0.2,mm,S");
    pass("fe3", &s("0.5 .. 1"), OR, &format!("{far}field curvature,,0.75,-0.03,mm,S\nfield curvature,,0.75,0.02,mm,T\n"));
    not("fe9", &s("0.5 .. 1"), OR, &far, "at least one field between");
    // A limit that a measured field already breaks fails, whatever the edge.
    fail("fe4", "field curvature, fields 0 .. 1.2, <= 0.03 mm", OR, &fc_rows());
    not("fe5", &s("0 .. 1"), OR, &fc_rows().replace(",S", ",").replace(",T", ","), "no orientation");
    not("fe6", &s("0 .. 1"), OR, &fc_rows().replace(",1,", ",1 deg,"), "another unit");
    not("fe7", &s("0 .. 1"), OR, &format!("{}field curvature,,1,0.0,mm,S\n", fc_rows()), "twice");
    not("fe8", &s("0 .. 1"), OR, &fc_rows().replace(",mm,", ",,"), "no unit");
    for l in ["field curvature, field 0 .. 1, <= 0.05 mm", "field curvature, fields 1 .. 0, <= 0.05 mm", "field curvature, fields 0 .. 1, >= 0.05 mm", "astigmatism, fields 0 .. 1, <= 0.05", "astigmatism, fields 0 .. 1"] {
        refused("fer", l);
    }
}

// ---------------------------------------------------------------- row 52: through-focus MTF

const TF: &str = "orientation,defocus";
/// Defocus -0.20 .. 0.20 mm by 0.05; MTF .10 .20 .35 .48 .52 .47 .33 .19 .09. The peak sample is at 0.
/// By hand, best focus: between -0.05 and 0.05 mm. At MTF 0.3 the samples at or above it run from -0.10 to 0.10 (0.20 mm wide),
/// and the first samples under it are at -0.15 and 0.15 (0.30 mm wide): the depth of focus is from 0.20 to 0.30 mm.
fn tf(orient: &str, mtf: [f64; 9], skip: usize, take: usize) -> String {
    let d = ["-0.20", "-0.15", "-0.10", "-0.05", "0", "0.05", "0.10", "0.15", "0.20"];
    (0..9).skip(skip).take(take).map(|i| format!("through focus mtf,30 lp/mm,0.7,{},,{orient},{} mm\n", mtf[i], d[i])).collect()
}
const T9: [f64; 9] = [0.10, 0.20, 0.35, 0.48, 0.52, 0.47, 0.33, 0.19, 0.09];

#[test]
fn best_focus_is_between_the_samples_beside_the_highest_one() {
    let s = |l: &str| format!("best focus, 30 lp/mm, field 0.7, {l}");
    let l = pass("bf1", &s("-0.06 .. 0.06 mm"), TF, &tf("", T9, 0, 9));
    assert!(l.contains("between -0.05 and 0.05 mm") && l.contains("0.52 at 0 mm"), "{l}");
    pass("bf2", &s("<= 0.06 mm"), TF, &tf("", T9, 0, 9));
    // A limit through the interval of -0.05 .. 0.05 is not decided.
    not("bf3", &s("-0.04 .. 0.04 mm"), TF, &tf("", T9, 0, 9), "measure it finer");
    fail("bf4", &s("0.1 .. 0.2 mm"), TF, &tf("", T9, 0, 9));
    // The highest sample at the edge of the data: the peak may be beyond it.
    not("bf5", &s("-1 .. 1 mm"), TF, &tf("", T9, 0, 5), "edge of the data");
    // Two peaks.
    not("bf6", &s("-1 .. 1 mm"), TF, &tf("", [0.5, 0.2, 0.5, 0.2, 0.1, 0.1, 0.1, 0.1, 0.1], 0, 9), "more than one peak");
    not("bf7", &s("-1 .. 1 mm"), TF, &tf("", T9, 0, 2), "at least 3");
    not("bf8", &s("-1 .. 1 mm"), TF, &tf("", T9, 0, 9).replace(" mm\n", "\n"), "defocus");
    not("bf9", "best focus, 10 lp/mm, field 0.7, -1 .. 1 mm", TF, &tf("", T9, 0, 9), "no through-focus MTF");
    not("bf10", &s("-1 .. 1 mm"), TF, &(tf("", T9, 0, 9) + "through focus mtf,30 lp/mm,0.7,0.5,,,0 mm\n"), "twice");
    // A percent, and a bare number above 1 that is not read as a percent.
    let pct: String = tf("", T9, 0, 9).lines().map(|l| {
        let c: Vec<&str> = l.split(',').collect();
        format!("{},{},{},{},%,{},{}\n", c[0], c[1], c[2], (c[3].parse::<f64>().unwrap() * 100.).round(), c[5], c[6])
    }).collect();
    pass("bf11", &s("-0.06 .. 0.06 mm"), TF, &pct);
    not("bf12", &s("-1 .. 1 mm"), TF, &tf("", T9, 0, 9).replace("0.52", "52"), "not possible");
}

#[test]
fn depth_of_focus_at_a_stated_mtf_limit() {
    let s = |l: &str| format!("depth of focus, 30 lp/mm, field 0.7, mtf >= 0.3, {l}");
    let l = pass("df1", &s(">= 0.15 mm"), TF, &tf("", T9, 0, 9));
    assert!(l.contains("at least 0.2 mm at MTF 0.3"), "{l}");
    pass("df2", &s(">= 0.2 mm"), TF, &tf("", T9, 0, 9));
    // Between 0.20 and 0.30: not said.
    not("df3", &s(">= 0.25 mm"), TF, &tf("", T9, 0, 9), "at least 0.2 mm and at most 0.3 mm");
    let l = fail("df4", &s(">= 0.35 mm"), TF, &tf("", T9, 0, 9));
    assert!(l.contains("at most 0.3 mm"), "{l}");
    pass("df5", &s("<= 0.35 mm"), TF, &tf("", T9, 0, 9));
    not("df6", &s("<= 0.25 mm"), TF, &tf("", T9, 0, 9), "not said");
    fail("df7", &s("<= 0.15 mm"), TF, &tf("", T9, 0, 9));
}

#[test]
fn a_curve_that_does_not_fall_below_the_limit_inside_the_data_gives_a_lower_bound_only() {
    let s = |l: &str| format!("depth of focus, 30 lp/mm, field 0.7, mtf >= 0.3, {l}");
    // The last sample (0.10 mm, 0.33) is still above 0.3: at least 0.2 mm, at most unknown.
    let cut = tf("", T9, 0, 7);
    pass("lb1", &s(">= 0.15 mm"), TF, &cut);
    not("lb2", &s(">= 0.25 mm"), TF, &cut, "only a lower bound");
    // The bound of 0.2 mm cannot show that 0.35 is missed: the true width may be larger.
    not("lb3", &s(">= 0.35 mm"), TF, &cut, "only a lower bound");
    not("lb4", &s("<= 0.5 mm"), TF, &cut, "only a lower bound");
    fail("lb5", &s("<= 0.15 mm"), TF, &cut);
    // The curve never reaches the limit at its top: the width is under one sample step wide on both sides, 0.10 mm, at most.
    let low = tf("", [0.01, 0.05, 0.1, 0.2, 0.25, 0.2, 0.1, 0.05, 0.01], 0, 9);
    let l = fail("lb6", &s(">= 0.15 mm"), TF, &low);
    assert!(l.contains("at most 0.1 mm"), "{l}");
}

#[test]
fn both_curves_of_a_point_must_hold_and_one_never_answers_for_both() {
    // Sagittal peak at +0.05 mm: samples at or above 0.3 run from -0.05 to 0.10 (0.15 mm), first samples under it at -0.10 and
    // 0.15 (0.25 mm). Tangential: 0.20 to 0.30 mm.
    let sag = [0.05, 0.10, 0.20, 0.30, 0.40, 0.45, 0.30, 0.15, 0.05];
    let both = format!("{}{}", tf("T", T9, 0, 9), tf("S", sag, 0, 9));
    let s = |l: &str, o: &str| format!("depth of focus, 30 lp/mm, field 0.7, mtf >= 0.3, {l}{o}");
    pass("bo1", &s(">= 0.12 mm", ""), TF, &both);
    // Tangential holds (0.2 >= 0.18), the sagittal curve is open (0.15 .. 0.25): not checked, the tangential pass does not carry it.
    not("bo2", &s(">= 0.18 mm", ""), TF, &both, "sagittal: ");
    // The sagittal curve fails (at most 0.25 < 0.26).
    let l = fail("bo3", &s(">= 0.26 mm", ""), TF, &both);
    assert!(l.contains("sagittal") || l.contains("0.25"), "{l}");
    // Named, the tangential curve alone decides.
    pass("bo4", &s(">= 0.18 mm", ", tangential"), TF, &both);
    // One curve alone cannot pass a spec that names none.
    not("bo5", &s(">= 0.12 mm", ""), TF, &tf("T", T9, 0, 9), "only the tangential");
    not("bo6", &s(">= 0.12 mm", ", sagittal"), TF, &tf("T", T9, 0, 9), "no sagittal");
    fail("bo7", &s(">= 0.35 mm", ""), TF, &tf("T", T9, 0, 9));
}

// ---------------------------------------------------------------- row 51: focus shift

const FS: &str = "wavelength,temperature";

#[test]
fn a_focus_shift_over_wavelength_is_counted_from_the_reference_that_the_spec_states() {
    // 450 nm 20.010, 550 nm 20.000, 650 nm 19.980 mm at 20 C. From 550 nm: +0.010, 0, -0.020 mm.
    let rows = "focus position,,,20.010,mm,450 nm,20 C\nfocus position,,,20.000,mm,550 nm,20 C\nfocus position,,,19.980,mm,650 nm,20 C\n";
    let s = |l: &str| format!("focus shift, wavelength, reference 550 nm, 450 nm .. 650 nm, {l}");
    let l = pass("fs1", &s("<= 0.02 mm"), FS, rows);
    assert!(l.contains("-0.02 mm at 650 nm") && l.contains("reference 550 nm") && l.contains("3 measured points"), "{l}");
    fail("fs2", &s("<= 0.015 mm"), FS, rows);
    pass("fs3", &s("-0.025 .. 0.025 mm"), FS, rows);
    fail("fs4", &s("-0.015 .. 0.025 mm"), FS, rows);
    // Only the ends, and the reference is one of them: the middle can lie further away. A miss is still a miss.
    let ends = "focus position,,,20.010,mm,450 nm,20 C\nfocus position,,,19.980,mm,650 nm,20 C\n";
    let e = |l: &str| format!("focus shift, wavelength, reference 450 nm, 450 nm .. 650 nm, {l}");
    not("fs9", &e("<= 0.05 mm"), FS, ends, "at least one point between");
    fail("fs10", &e("<= 0.02 mm"), FS, ends);
    // The reference was not measured.
    not("fs5", "focus shift, wavelength, reference 587.6 nm, 450 nm .. 650 nm, <= 0.02 mm", FS, rows, "no focus position at the reference 587.6");
    // The range is not covered to its edge: 700 nm.
    not("fs6", "focus shift, wavelength, reference 550 nm, 450 nm .. 700 nm, <= 0.02 mm", FS, rows, "not covered to its edge");
    fail("fs7", "focus shift, wavelength, reference 550 nm, 450 nm .. 700 nm, <= 0.015 mm", FS, rows);
    not("fs8", &s("<= 0.02 mm"), FS, &rows.replace("mm,", ",").replace(",,,", ",,,"), "no unit");
}

#[test]
fn a_focus_shift_over_temperature_is_a_different_number_from_one_over_wavelength() {
    // At 550 nm: -20 C 19.97, 20 C 20.00, 60 C 20.04 mm. From 20 C: -0.03, 0, +0.04 mm.
    let t = "focus position,,,19.97,mm,550 nm,-20 C\nfocus position,,,20.00,mm,550 nm,20 C\nfocus position,,,20.04,mm,550 nm,60 C\n";
    let s = |l: &str| format!("focus shift, temperature, reference 20 C, -20 C .. 60 C, {l}");
    let l = pass("ft1", &s("<= 0.05 mm"), FS, t);
    assert!(l.contains("+0.04 mm at 60 °C"), "{l}");
    fail("ft2", &s("<= 0.035 mm"), FS, t);
    // 293.15 K is 20 C.
    pass("ft3", "focus shift, temperature, reference 293.15 K, 253.15 K .. 333.15 K, <= 0.05 mm", FS, t);
    // The wavelength rows of the other kind are in the file too: the wavelength shift needs the temperature fixed.
    let w = "focus position,,,20.010,mm,450 nm,20 C\nfocus position,,,19.980,mm,650 nm,20 C\n";
    let both = format!("{t}{w}");
    not("ft4", "focus shift, wavelength, reference 550 nm, 450 nm .. 650 nm, <= 0.05 mm", FS, &both, "more than one temperature");
    pass("ft5", "focus shift, wavelength, reference 550 nm, 450 nm .. 650 nm, <= 0.05 mm, at 20 C", FS, &both);
    pass("ft6", &s("<= 0.05 mm, at 550 nm"), FS, &both);
    // Temperature rows with another wavelength than the one named are not taken in.
    not("ft7", &s("<= 0.05 mm"), FS, &format!("{t}focus position,,,20.5,mm,450 nm,60 C\n"), "more than one wavelength");
    // The reference temperature is missing.
    not("ft8", &s("<= 0.05 mm"), FS, &t.replace("20 C", "21 C"), "no focus position at the reference 20");
    for l in ["focus shift, <= 0.05 mm", "focus shift, wavelength, 550 nm, 450 nm .. 650 nm, <= 0.05 mm", "focus shift, wavelength, reference 550, 450 nm .. 650 nm, <= 0.05 mm", "focus shift, humidity, reference 20 C, 0 .. 1 C, <= 0.05 mm", "focus shift, temperature, reference 20 C, 60 C .. -20 C, <= 0.05 mm", "focus shift, temperature, reference 20 C, -20 C .. 60 C, >= 0.05 mm"] {
        refused("fsr", l);
    }
}

// ---------------------------------------------------------------- row 67: luminous intensity, flux and luminance

#[test]
fn intensity_flux_and_luminance_are_three_quantities_and_never_meet_each_others_limits() {
    let m = |rows: &str| rows.to_string();
    pass("li1", "luminous intensity, field 0, >= 100 cd", "", &m("luminous intensity,,0,120,cd\n"));
    // 120000 mcd is 120 cd.
    pass("li2", "luminous intensity, field 0, >= 100 cd", "", &m("luminous intensity,,0,120000,mcd\n"));
    fail("li3", "luminous intensity, field 0, >= 100 cd", "", &m("luminous intensity,,0,90,cd\n"));
    pass("li4", "luminous flux, >= 500 lm", "", &m("luminous flux,,,520,lm\n"));
    fail("li5", "luminous flux, >= 500 lm", "", &m("luminous flux,,,480,lm\n"));
    pass("li6", "luminous flux, >= 500 lm", "", &m("luminous flux,,,500,lm\n"));
    pass("li7", "luminance, field 0, >= 100 cd/m2", "", &m("luminance,,0,120,cd/m2\n"));
    // A number in another quantity never meets the limit.
    not("li8", "luminous intensity, field 0, >= 100 cd", "", &m("luminous intensity,,0,120,lm\n"), "cannot be compared");
    not("li9", "luminous intensity, field 0, >= 100 cd", "", &m("luminous intensity,,0,120,cd/m2\n"), "cannot be compared");
    not("li10", "luminous flux, >= 500 lm", "", &m("luminous flux,,,520,cd\n"), "cannot be compared");
    not("li11", "luminous flux, >= 500 lm", "", &m("luminous flux,,,520,lx\n"), "cannot be compared");
    not("li12", "luminance, field 0, >= 100 cd/m2", "", &m("luminance,,0,120,cd\n"), "cannot be compared");
    not("li13", "luminous flux, >= 500 lm", "", &m("luminous intensity,,0,520,cd\nluminance,,,520,cd/m2\n"), "no \"luminous flux\"");
    not("li14", "luminous flux, >= 500 lm", "", &m("luminous flux,,,520,\n"), "no unit");
    not("li15", "luminous flux, >= 500 lm", "", &m("luminous flux,,,520,lm\nluminous flux,,,520,lm\n"), "twice");
    not("li16", "luminous flux, >= 500 lm", "", &m("luminous flux,,0,520,lm\n"), "names a point");
    not("li17", "luminous flux, >= 500 lm", "", &m("luminous flux,,,0,lm\n"), "not above 0");
    not("li18", "luminous intensity, field 0, >= 100 cd", "", &m("luminous intensity,,0.5,120,cd\n"), "no luminous intensity was measured");
    for l in ["luminous intensity, field 0, >= 100 lm", "luminous intensity, field 0, >= 100 cd/m2", "luminous flux, >= 500 cd", "luminous flux, field 0, >= 500 lm", "luminous flux, >= 500", "luminance, field 0, >= 100 cd", "illuminance, whole field, >= 300 lm"] {
        refused("lir", l);
    }
}

// ---------------------------------------------------------------- row 113: binocular alignment

const EYE: &str = "eye";

#[test]
fn the_vertical_and_the_rotation_error_between_the_eyes_have_a_sign_and_a_unit() {
    // Vertical: left 0.10 deg (6 arcmin), right 0.14 deg: right minus left = +0.04 deg.
    let v = "vertical alignment,,,0.14,deg,right\nvertical alignment,,,6,arcmin,left\n";
    let s = |l: &str| format!("binocular alignment, vertical, {l}");
    let l = pass("bi1", &s("<= 0.05 deg"), EYE, v);
    assert!(l.contains("+0.04") && l.contains("right eye 0.14") && l.contains("left eye 0.1"), "{l}");
    pass("bi2", &s("<= 0.04 deg"), EYE, v);
    fail("bi3", &s("<= 0.03 deg"), EYE, v);
    // The sign: left 0.14, right 0.10 is -0.04 deg. A size limit holds, a signed range of 0 .. 0.1 does not.
    let w = "vertical alignment,,,0.10,deg,R\nvertical alignment,,,0.14,deg,L\n";
    let l = pass("bi4", &s("<= 0.05 deg"), EYE, w);
    assert!(l.contains("-0.04"), "{l}");
    fail("bi5", &s("0 .. 0.1 deg"), EYE, w);
    pass("bi6", &s("-0.05 .. 0.1 deg"), EYE, w);
    // Rotation is its own number: the vertical rows never answer for it.
    not("bi7", "binocular alignment, rotation, <= 0.5 deg", EYE, v, "no \"rotation alignment\"");
    let r = "rotation alignment,,,0.2,deg,left\nrotation alignment,,,0.1,deg,right\n";
    let l = pass("bi8", "binocular alignment, rotation, -0.2 .. 0.2 deg", EYE, r);
    assert!(l.contains("-0.1"), "{l}");
    fail("bi9", "binocular alignment, rotation, <= 0.05 deg", EYE, r);
}

#[test]
fn a_missing_eye_a_missing_unit_or_a_repeated_eye_is_not_checked() {
    let s = "binocular alignment, vertical, <= 0.5 deg";
    not("bm1", s, EYE, "vertical alignment,,,0.14,deg,right\n", "left eye is missing");
    not("bm2", s, EYE, "vertical alignment,,,0.14,deg,left\n", "right eye is missing");
    not("bm3", s, EYE, "vertical alignment,,,0.14,deg,right\nvertical alignment,,,0.1,,left\n", "no unit");
    not("bm4", s, EYE, "vertical alignment,,,0.14,deg,right\nvertical alignment,,,0.1,mm,left\n", "not an angle");
    not("bm5", s, EYE, "vertical alignment,,,0.14,deg,right\nvertical alignment,,,0.1,deg,\n", "no eye");
    not("bm6", s, EYE, "vertical alignment,,,0.14,deg,right\nvertical alignment,,,0.1,deg,both\n", "neither left nor right");
    not("bm7", s, EYE, "vertical alignment,,,0.14,deg,right\nvertical alignment,,,0.1,deg,left\nvertical alignment,,,0.9,deg,left\n", "twice");
    for l in ["binocular alignment, <= 0.5 deg", "binocular alignment, vertical, <= 0.5", "binocular alignment, vertical, <= 0.5 mm", "binocular alignment, tilt, <= 0.5 deg", "binocular alignment, vertical, >= 0.5 deg"] {
        refused("bmr", l);
    }
}

// ---------------------------------------------------------------- two parts in one file

#[test]
fn a_file_with_two_builds_is_judged_build_by_build_and_never_by_the_last_one_read() {
    let e = "eye,part";
    let a = "vertical alignment,,,0.10,deg,left,A\nvertical alignment,,,0.14,deg,right,A\n";
    let b = "vertical alignment,,,0.10,deg,left,B\nvertical alignment,,,0.30,deg,right,B\n";
    let s = "binocular alignment, vertical, <= 0.05 deg";
    // Build A: +0.04 holds. Build B: +0.20 fails. In either order.
    let l = fail("pt1", s, e, &format!("{a}{b}"));
    assert!(l.contains("part B"), "{l}");
    fail("pt2", s, e, &format!("{b}{a}"));
    // Both hold.
    let c = b.replace("0.30", "0.12");
    let l = pass("pt3", s, e, &format!("{a}{c}"));
    assert!(l.contains("part A") && l.contains("part B"), "{l}");
    // Build B lacks its right eye: build A holds, and that does not carry B.
    let lone = "vertical alignment,,,0.10,deg,left,B\n";
    not("pt4", s, e, &format!("{a}{lone}"), "part B: ");
    not("pt5", s, e, &format!("{lone}{a}"), "right eye is missing");
    // A row with no part, in a file that names parts.
    not("pt6", s, e, &format!("{a}vertical alignment,,,0.1,deg,left,\n"), "no part");
    // The same holds for a curve: A's best focus is fine, B's peak is far off.
    let t = "orientation,defocus,part";
    let curve = |part: &str, m: [f64; 9]| tf("", m, 0, 9).lines().map(|l| format!("{l},{part}\n")).collect::<String>();
    let good = T9;
    let late = [0.05, 0.06, 0.08, 0.10, 0.12, 0.15, 0.30, 0.52, 0.30];
    let spec = "best focus, 30 lp/mm, field 0.7, -0.06 .. 0.06 mm";
    let l = fail("pt7", spec, t, &format!("{}{}", curve("A", good), curve("B", late)));
    assert!(l.contains("part B"), "{l}");
    fail("pt8", spec, t, &format!("{}{}", curve("B", late), curve("A", good)));
}

#[test]
fn the_example_files_give_the_answers_worked_out_by_hand() {
    // Made-up example numbers. Every line is worked out in the tests above.
    let r = wavefront(&["check", &common::example("lens-spec.csv"), &common::example("lens-measured.csv")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(r.out.lines().filter(|l| l.starts_with("PASS ")).count(), 14, "{}", r.out);
}

// ---------------------------------------------------------------- a sweep that lost its middle

/// Every 10 nm from 450 to 650 nm the focus is at 20 mm, and at 550 nm at 20.06 mm. Without 510 .. 590 nm the ends and ten other
/// points hold 0.05 mm, and the miss is not in the file.
#[test]
fn a_focus_shift_over_a_part_that_was_lost_is_not_checked() {
    let s = "focus shift, wavelength, reference 450 nm, 450 nm .. 650 nm, <= 0.05 mm";
    let rows = |top: &str, keep: fn(i32) -> bool| -> String { (45..=65).filter(|w| keep(*w)).map(|w| format!("focus position,,,{},mm,{} nm,20 C\n", if w == 55 { top } else { "20" }, w * 10)).collect() };
    fail("lo1", s, FS, &rows("20.06", |_| true));
    not("lo2", s, FS, &rows("20.06", |w| w <= 50 || w >= 60), "nothing is measured from 500 to 600 nm");
    pass("lo3", s, FS, &rows("20.04", |_| true));
}

/// Fields every 0.1: 0.01 mm, and 0.08 mm at 0.5. Without 0.4 .. 0.7 every row holds 0.05 mm.
#[test]
fn a_field_curve_that_lost_its_middle_is_not_checked() {
    let s = "field curvature, fields 0 .. 1, <= 0.05 mm";
    let rows = |top: &str, keep: fn(i32) -> bool| -> String {
        (0..=10).filter(|f| keep(*f)).map(|f| {
            let (at, z) = (f64::from(f) / 10., if f == 5 { top } else { "0.01" });
            format!("field curvature,,{at},{z},mm,S\nfield curvature,,{at},{z},mm,T\n")
        }).collect()
    };
    fail("lo4", s, OR, &rows("0.08", |_| true));
    not("lo5", s, OR, &rows("0.08", |f| f <= 3 || f >= 8), "no field is measured between 0.3 and 0.8");
    pass("lo6", s, OR, &rows("0.04", |_| true));
}

/// Every 0.02 mm from -0.20 to 0.20 mm. The MTF is 0.3 or more from 0.06 to 0.14 mm on each side, and 0.1 in focus: two peaks.
/// Without the samples nearer than 0.06 mm it read as one region from -0.14 to 0.14 mm, 0.28 mm deep.
#[test]
fn a_through_focus_curve_that_lost_its_middle_is_not_checked() {
    let s = "depth of focus, 30 lp/mm, field 0.7, mtf >= 0.3, >= 0.25 mm";
    let rows = |mid: [f64; 3], keep: i32| -> String {
        let m = [mid[0], mid[1], mid[2], 0.5, 0.48, 0.45, 0.4, 0.35, 0.2, 0.1, 0.05];
        (-10..=10_i32).filter(|i| i.abs() >= keep).map(|i| format!("through focus mtf,30 lp/mm,0.7,{},,,{} mm\n", m[i.unsigned_abs() as usize], f64::from(i) / 50.)).collect()
    };
    not("lo7", s, TF, &rows([0.1, 0.2, 0.3], 0), "more than one peak");
    not("lo8", s, TF, &rows([0.1, 0.2, 0.3], 3), "nothing is measured from -0.06 to 0.06 mm");
    let l = pass("lo9", s, TF, &rows([0.52, 0.52, 0.51], 0));
    assert!(l.contains("at least 0.28 mm"), "{l}");
    // One sample far out on each side of a fine sweep is no lost part: the fine samples answer alone.
    let far = |v: &str| format!("through focus mtf,30 lp/mm,0.7,{v},,,-0.60 mm\n{}through focus mtf,30 lp/mm,0.7,{v},,,0.60 mm\n", rows([0.52, 0.52, 0.51], 0));
    let l = pass("lo10", s, TF, &far("0.01"));
    assert!(l.contains("at least 0.28 mm"), "{l}");
    // They do not answer for the way to them: at MTF 0.01 the fine samples reach over 0.4 mm, and the far ones stand 1.2 mm apart.
    let high = |lim: &str| format!("depth of focus, 30 lp/mm, field 0.7, mtf >= 0.01, {lim}");
    not("lo11", &high(">= 1 mm"), TF, &far("0.02"), "nothing is measured from -0.6 to -0.2 mm");
}

/// Left 0.10 deg at field 0 and right 0.14 deg at field 0.7: 0.04 deg is no error between the eyes.
#[test]
fn two_eyes_at_two_field_points_are_not_compared() {
    let s = "binocular alignment, vertical, <= 0.05 deg";
    not("bp1", s, EYE, "vertical alignment,,0,0.10,deg,left\nvertical alignment,,0.7,0.14,deg,right\n", "not at the same field point");
    not("bp2", s, EYE, "vertical alignment,,0,0.10,deg,left\nvertical alignment,,,0.14,deg,right\n", "not at the same field point");
    pass("bp3", s, EYE, "vertical alignment,,0,0.10,deg,left\nvertical alignment,,0,0.14,deg,right\n");
}
