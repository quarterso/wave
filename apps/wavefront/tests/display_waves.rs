//! Rows 15, 16, 13, 46, 48 and 9 through the program, from two files to the words and the exit code. A false PASS is the worst
//! fault, so most cases are about what must not pass. `common::one` checks the exit code against the word each time.

mod common;
use common::{check, example, one, refused, wavefront, Dir};

fn pass(n: &str, s: &str, m: &str) -> String {
    let l = one(n, s, m);
    assert!(l.starts_with("PASS "), "{s} with {m}: {l}");
    l
}
fn fail(n: &str, s: &str, m: &str) -> String {
    let l = one(n, s, m);
    assert!(l.starts_with("FAIL "), "{s} with {m}: {l}");
    l
}
fn not(n: &str, s: &str, m: &str, why: &str) {
    let l = one(n, s, m);
    assert!(l.starts_with("Not checked ") && l.contains(why), "{s} with {m}: {l} should say {why}");
}

// ---------------------------------------------------------------- row 15: field of view

#[test]
fn a_field_of_view_is_held_against_the_same_direction_and_the_same_kind_of_angle() {
    let s = "field of view, horizontal, >= 95 deg";
    // By hand: 96 - 95 = +1 deg. 95 is at the limit. 94.9 is 0.1 under it.
    let l = pass("fov1", s, "field of view horizontal,,,96,deg\n");
    assert!(l.contains("96°") && l.contains("+1°"), "{l}");
    pass("fov2", s, "horizontal FOV,,,95,degrees\n");
    fail("fov3", s, "field of view horizontal,,,94.9,deg\n");
    // 1.7 rad = 97.4 deg.
    pass("fov4", s, "field of view horizontal,,,1.7,rad\n");
    // A half angle of 50 deg is not a field of 100 deg, a vertical field is not a horizontal one, and a bare one is neither.
    not("fov5", s, "half field of view horizontal,,,50,deg\n", "never doubled");
    not("fov6", s, "field of view vertical,,,100,deg\n", "vertical");
    not("fov7", s, "field of view,,,100,deg\n", "direction");
    // The dangerous way round: a full angle against a limit on the half angle.
    not("fov8", "half field of view, horizontal, >= 45 deg", "field of view horizontal,,,60,deg\n", "never doubled");
    pass("fov9", "half field of view, vertical, >= 45 deg", "half field of view vertical,,,46,deg\n");
}

#[test]
fn a_field_of_view_that_is_missing_or_impossible_is_not_checked() {
    let s = "field of view, diagonal, >= 95 deg";
    not("fovm1", s, "field of view diagonal,,,96,\n", "no unit");
    not("fovm2", s, "field of view diagonal,,,96,mm\n", "cannot be compared");
    not("fovm3", s, "field of view diagonal,,,400,deg\n", "not possible");
    not("fovm4", s, "field of view diagonal,,,96,deg\nfield of view diagonal,,,98,deg\n", "two different");
    not("fovm5", s, "eye relief,,,12,mm\n", "no \"field of view diagonal\"");
    not("fovm6", "field of view, diagonal, <= 95 deg", "field of view diagonal,,,-3,deg\n", "not possible");
    for l in ["field of view, >= 95 deg", "field of view, sideways, >= 95 deg", "field of view, horizontal, >= 95", "field of view, horizontal, >= 95 mm", "field of view, horizontal, >= 400 deg", "field of view, horizontal, >= 0 deg", "half field of view, horizontal, >= 190 deg"] {
        refused("fovr", l);
    }
}

// ---------------------------------------------------------------- row 16: pixels per degree, as measured

#[test]
fn pixels_per_degree_at_a_point_and_over_the_field() {
    let s = "pixels per degree, field 0, >= 20 ppd";
    pass("ppd1", s, "pixels per degree,,0,20,ppd\n");
    // By hand: 16 - 20 = -4, which is -20 % of the limit.
    let l = fail("ppd2", s, "angular resolution,,0,16,pixels/degree\n");
    assert!(l.contains("-4 ppd") && l.contains("-20.0 %"), "{l}");
    not("ppd3", s, "pixels per degree,,0.7,25,ppd\n", "not interpolated");
    not("ppd4", s, "pixels per degree,,0,25,\n", "no unit");
    not("ppd5", s, "angular resolution,,0,25,arcmin\n", "cannot be compared");
    not("ppd6", s, "pixels per degree,,0,25,ppd\npixels per degree,,0,15,ppd\n", "twice");
    not("ppd7", "pixels per degree, field 0, <= 60 ppd", "pixels per degree,,0,0,ppd\n", "not above 0");
    let w = "pixels per degree, whole field, >= 15 ppd, 3 points";
    pass("ppd8", w, "pixels per degree,,P1,16,ppd\npixels per degree,,P2,15,ppd\npixels per degree,,P3,20,ppd\n");
    not("ppd9", w, "pixels per degree,,P1,16,ppd\npixels per degree,,P2,15,ppd\n", "2 distinct points");
    // One point under the limit fails, however few were measured.
    assert!(fail("ppd10", w, "pixels per degree,,P1,16,ppd\npixels per degree,,P2,14,ppd\n").contains("P2"));
    assert!(refused("ppdr", "pixels per degree, whole field, >= 15 ppd").contains("9 points"));
    for l in ["pixels per degree, field 0, >= 20", "pixels per degree, field 0, >= 20 deg", "pixels per degree, >= 20 ppd", "pixels per degree, field 0, >= 20 ppd, 9 points", "pixels per degree, field 0, >= -1 ppd"] {
        refused("ppdr2", l);
    }
}

// ---------------------------------------------------------------- row 13: colour

fn xy(p: &str, x: &str, y: &str) -> String {
    format!("chromaticity x,,{p},{x},\nchromaticity y,,{p},{y},\n")
}

#[test]
fn a_white_point_is_a_distance_in_the_space_that_the_spec_names() {
    let s = "white point, 1931 xy, 0.3127 0.3290, point P5, <= 0.005";
    // By hand: (0.3157, 0.3330) is 0.003 and 0.004 away, and sqrt(0.003^2 + 0.004^2) = 0.005: at its limit it holds.
    let l = pass("wp1", s, &xy("P5", "0.3157", "0.3330"));
    assert!(l.contains("0.005") && l.contains("0.3157 0.3330"), "{l}");
    fail("wp2", s, &xy("P5", "0.3157", "0.3331"));
    // The same colour in 1976 u'v'. By hand: the white, -2x + 12y + 3 = 6.3226, u' = 1.2508 / 6.3226 = 0.197830,
    // v' = 2.961 / 6.3226 = 0.468320. The colour, 6.3646: u' = 1.2628 / 6.3646 = 0.198410, v' = 2.997 / 6.3646 = 0.470886.
    // The distance is sqrt(0.000580^2 + 0.002566^2) = 0.00263, and not 0.005.
    let u = "white point, 1976 u'v', 0.197830 0.468320, point P5, <= 0.0027";
    assert!(pass("wp3", u, &xy("P5", "0.3157", "0.3330")).contains("0.00263"));
    fail("wp4", &u.replace("0.0027", "0.0026"), &xy("P5", "0.3157", "0.3330"));
    // Measured in u'v' and asked in xy: the way back. 0.3157, 0.3331 would fail; this is 0.3127, 0.3290 to four places.
    let l = pass("wp5", &s.replace("0.005", "0.0001"), "chromaticity u',,P5,0.197830,\nchromaticity v',,P5,0.468320,\n");
    assert!(l.contains("0.3127 0.3290"), "{l}");
}

#[test]
fn a_colour_that_is_not_whole_or_not_possible_is_not_checked() {
    let s = "white point, 1931 xy, 0.3127 0.3290, point P5, <= 0.5";
    not("wpn1", s, "chromaticity x,,P5,0.3127,\n", "chromaticity y");
    not("wpn2", s, "chromaticity x,,P5,0.3127,\nchromaticity y,,P4,0.3290,\n", "no chromaticity y");
    not("wpn3", s, &xy("P5", "0.7", "0.4"), "not a colour");
    not("wpn4", s, &xy("P5", "0", "0.4"), "not a colour");
    not("wpn5", s, "chromaticity x,,P5,0.3127,\nchromaticity y,,P5,0.3290,%\n", "plain number");
    not("wpn6", s, &(xy("P5", "0.3127", "0.3290") + &xy("P5", "0.3127", "0.3290")), "twice");
    not("wpn7", s, "colour temperature,,P5,6500,K\n", "no chromaticity");
    // u and v without primes are the 1960 space.
    not("wpn8", s, "chromaticity u,,P5,0.1978,\nchromaticity v,,P5,0.3122,\n", "no chromaticity");
    // Both spaces, and they are two colours.
    not("wpn9", s, &(xy("P5", "0.3127", "0.3290") + "chromaticity u',,P5,0.2100,\nchromaticity v',,P5,0.4683,\n"), "which one counts");
    pass("wpn10", s, &(xy("P5", "0.3127", "0.3290") + "chromaticity u',,P5,0.1978,\nchromaticity v',,P5,0.4683,\n"));
    for l in ["white point, xy, 0.3127 0.3290, point P5, <= 0.005", "white point, 1976 uv, 0.1978 0.4683, point P5, <= 0.005", "white point, 1964 xy, 0.3127 0.3290, point P5, <= 0.005", "white point, 1931 xy, D65, point P5, <= 0.005", "white point, 1931 xy, 0.3127, point P5, <= 0.005", "white point, 1931 xy, 0.3127 0.3290 0.3, point P5, <= 0.005", "white point, 1931 xy, 0.8 0.5, point P5, <= 0.005", "white point, 1931 xy, 0.3127 0.3290, point P5, >= 0.005", "white point, 1931 xy, 0.3127 0.3290, point P5, <= 5 %", "white point, 1931 xy, 0.3127 0.3290, point P5, <= 5", "white point, 1931 xy, 0.3127 0.3290, whole field, <= 0.005", "white point, 1931 xy, 0.3127 0.3290, <= 0.005"] {
        refused("wpr", l);
    }
}

#[test]
fn a_white_point_over_the_whole_field_needs_every_point() {
    let s = "white point, 1931 xy, 0.3127 0.3290, whole field, <= 0.005, 3 points";
    let two = xy("P1", "0.3127", "0.3290") + &xy("P2", "0.3157", "0.3330");
    not("wpw1", s, &two, "2 distinct points");
    assert!(pass("wpw2", s, &(two.clone() + &xy("P3", "0.3130", "0.3290"))).contains("P2"));
    // By hand: 0.3200 - 0.3127 = 0.0073 in x alone.
    assert!(fail("wpw3", s, &(two + &xy("P3", "0.3200", "0.3290"))).contains("P3"));
}

#[test]
fn colour_uniformity_names_the_two_points_that_are_farthest_apart() {
    // By hand in 1931 xy: P1 to P2 is 0.003, P1 to P3 is 0.004 (in y), and P2 to P3 sqrt(0.003^2 + 0.004^2) = 0.005.
    let m = xy("P1", "0.3100", "0.3200") + &xy("P2", "0.3130", "0.3200") + &xy("P3", "0.3100", "0.3240");
    let l = pass("cu1", "colour uniformity, 1931 xy, largest pair, <= 0.005, 3 points", &m);
    assert!(l.contains("P2") && l.contains("P3") && !l.contains("P1"), "{l}");
    fail("cu2", "colour uniformity, 1931 xy, largest pair, <= 0.0049, 3 points", &m);
    // From P1 the farthest is P3, 0.004: the definition changes the answer.
    pass("cu3", "colour uniformity, 1931 xy, from point P1, <= 0.0041, 3 points", &m);
    fail("cu4", "color uniformity, 1931 xy, from point P1, <= 0.0039, 3 points", &m);
    not("cu5", "colour uniformity, 1931 xy, from point P9, <= 0.1, 3 points", &m, "P9");
    not("cu6", "colour uniformity, 1931 xy, largest pair, <= 0.1, 4 points", &m, "asks for 4");
    not("cu7", "colour uniformity, 1931 xy, largest pair, <= 0.1, 2 points", &xy("P1", "0.31", "0.32"), "at least 2");
    // More points than asked: over all of them it holds, or nobody says which three are meant.
    pass("cu8", "colour uniformity, 1931 xy, largest pair, <= 0.005, 2 points", &m);
    not("cu9", "colour uniformity, 1931 xy, largest pair, <= 0.0049, 2 points", &m, "not named");
    not("cu10", "colour uniformity, 1931 xy, largest pair, <= 0.1, 3 points", &(m.clone() + "chromaticity x,,,0.4,\nchromaticity y,,,0.4,\n"), "no point name");
    for l in ["colour uniformity, 1976 u'v', <= 0.01, 9 points", "colour uniformity, 1976 u'v', largest pair, <= 0.01", "colour uniformity, 1976 u'v', average, <= 0.01, 9 points", "colour uniformity, u'v', largest pair, <= 0.01, 9 points", "colour uniformity, 1976 u'v', from whole field, <= 0.01, 9 points"] {
        refused("cur", l);
    }
}

#[test]
fn a_colour_temperature_is_worked_out_by_the_formula_that_is_named() {
    // By hand, McCamy: n = (0.3157 - 0.3320) / (0.1858 - 0.3330) = 0.110734; 449 n^3 = 0.61, 3525 n^2 = 43.22,
    // 6823.3 n = 755.57, and with 5520.33 together 6319.7 K.
    let m = xy("P5", "0.3157", "0.3330");
    let l = pass("ct1", "colour temperature, McCamy, point P5, 6000 .. 6500 K", &m);
    assert!(l.contains("6320 K") && l.contains("0.0038"), "{l}");
    fail("ct2", "colour temperature, McCamy, point P5, >= 6400 K", &m);
    // The formula is good to 2 K: a limit 1 K away is not called, on either side.
    not("ct3", "colour temperature, McCamy, point P5, >= 6319 K", &m, "too close");
    not("ct4", "colour temperature, McCamy, point P5, >= 6321 K", &m, "too close");
    // From outside: illuminant A is 2856 K, D65 6504 K (x, y of CIE), by either formula where it is in range.
    pass("ct5", "colour temperature, McCamy, point P5, 2840 .. 2870 K", &xy("P5", "0.44757", "0.40745"));
    pass("ct6", "colour temperature, McCamy, point P5, 6490 .. 6515 K", &xy("P5", "0.3127", "0.3290"));
    pass("ct7", "CCT, Hernandez-Andres, point P5, 6300 .. 6700 K", &xy("P5", "0.3127", "0.3290"));
    // Its own error is up to 1.74 %, 113 K here: a limit 80 K away is not called.
    not("ct8", "colour temperature, Hernandez-Andres, point P5, >= 6420 K", &xy("P5", "0.3127", "0.3290"), "too close");
}

#[test]
fn a_colour_temperature_outside_its_formula_or_far_from_the_locus_is_not_checked() {
    // By hand, McCamy at (0.28, 0.29): n = 0.4990 gives 449 n^3 + 3525 n^2 + 6823.3 n + 5520.33 = 9859 K, over 6504 K.
    not("ctn1", "colour temperature, McCamy, point P5, >= 5000 K", &xy("P5", "0.28", "0.29"), "outside the range");
    pass("ctn2", "colour temperature, Hernandez-Andres, point P5, >= 5000 K", &xy("P5", "0.28", "0.29"));
    not("ctn3", "colour temperature, Hernandez-Andres, point P5, >= 2000 K", &xy("P5", "0.44757", "0.40745"), "outside the range");
    // A green, (0.30, 0.60): u' = 1.2 / 9.6 = 0.125, v = 2/3 x 5.4 / 9.6 = 0.375. The locus near it is at about (0.20, 0.32).
    not("ctn4", "colour temperature, McCamy, point P5, >= 1 K", &xy("P5", "0.30", "0.60"), "Planckian locus");
    // A temperature in the file says nothing of its formula.
    not("ctn5", "colour temperature, McCamy, point P5, >= 5000 K", "colour temperature,,P5,6500,K\n", "by which formula");
    for l in ["colour temperature, point P5, 6000 .. 6500 K", "colour temperature, best, point P5, 6000 .. 6500 K", "colour temperature, McCamy, point P5, >= 6000", "colour temperature, McCamy, point P5, >= 6000 C", "colour temperature, McCamy, whole field, >= 6000 K"] {
        refused("ctr", l);
    }
}

// ---------------------------------------------------------------- row 46: wavefront error

#[test]
fn a_wavefront_error_is_compared_in_waves_at_one_wavelength_or_in_nm() {
    let s = "wavefront error, rms, field 0, <= 0.05 waves at 632.8 nm";
    pass("wf1", s, "wavefront error rms,,0,0.05,waves at 632.8 nm\n");
    fail("wf2", s, "wavefront error rms,,0,0.051,waves at 632.8 nm\n");
    // By hand: 31.64 nm / 632.8 nm = 0.05 waves, at its limit. 32 nm is 0.05057.
    pass("wf3", s, "RMS wavefront error,,0,31.64,nm\n");
    fail("wf4", s, "wavefront error rms,,0,0.032,um\n");
    // By hand: 0.25 waves x 632.8 nm = 158.2 nm.
    let p = "wavefront error, peak to valley, field 0, <= 158.2 nm";
    // At its limit it reads as the limit, and not as "158 nm", which would be under it.
    let l = pass("wf5", p, "wavefront error peak-to-valley,,0,0.25,waves at 632.8 nm\n");
    assert!(l.contains("158.2 nm") && !l.contains("158 nm"), "{l}");
    fail("wf6", p, "wavefront error PV,,0,0.251,waves at 0.6328 um\n");
    // Without a place, for a part measured as a whole.
    pass("wf7", "wavefront error, rms, <= 40 nm", "wavefront error rms,,,30,nm\n");
    not("wf8", "wavefront error, rms, <= 40 nm", "wavefront error rms,,0,30,nm\nwavefront error rms,,1,90,nm\n", "name points");
}

#[test]
fn a_wavefront_error_without_its_unit_or_wavelength_is_not_checked() {
    let s = "wavefront error, rms, field 0, <= 0.05 waves at 550 nm";
    not("wfn1", s, "wavefront error rms,,0,0.01,waves\n", "at which wavelength");
    not("wfn2", s, "wavefront error rms,,0,0.01,\n", "needs its unit");
    // 0.045 waves at 632.8 nm are 28.5 nm, which is 0.052 waves at 550 nm: read as the same wave it would pass.
    not("wfn3", s, "wavefront error rms,,0,0.045,waves at 632.8 nm\n", "nothing is converted");
    not("wfn4", s, "wavefront error rms,,0,0.01,waves at 550\n", "at which wavelength");
    not("wfn5", s, "wavefront error rms,,0,0.01,mrad\n", "not one for");
    not("wfn6", s, "wavefront error rms,,0,-0.01,waves at 550 nm\n", "not above 0");
    not("wfn7", s, "wavefront error rms,,0,0,waves at 550 nm\n", "not above 0");
    // The peak to valley is not the rms, and a surface error is no wavefront error.
    not("wfn8", s, "wavefront error peak to valley,,0,0.01,waves at 550 nm\n", "no \"wavefront error rms\"");
    not("wfn9", s, "surface error rms,,0,0.01,waves at 550 nm\n", "no \"wavefront error rms\"");
    // An rms above half of the peak to valley is not possible: 0.04 > 0.06 / 2.
    not("wfn10", s, "wavefront error rms,,0,0.04,waves at 550 nm\nwavefront error peak to valley,,0,0.06,waves at 550 nm\n", "cannot both be right");
    pass("wfn11", s, "wavefront error rms,,0,0.04,waves at 550 nm\nwavefront error peak to valley,,0,0.2,waves at 550 nm\n");
    not("wfn12", s, "wavefront error rms,,0,1e308,m\n", "not above 0");
    for l in ["wavefront error, rms, field 0, <= 0.05 waves", "wavefront error, rms, field 0, <= 0.05", "wavefront error, field 0, <= 0.05 waves at 550 nm", "wavefront error, rms, field 0, >= 0.05 waves at 550 nm", "wavefront error, rms, field 0, <= 0 nm", "wavefront error, rms, field 0, <= 0.05 waves at 0 nm", "wavefront error, rms, whole field, <= 40 nm"] {
        refused("wfr", l);
    }
}

// ---------------------------------------------------------------- row 48: Strehl ratio

#[test]
fn a_measured_strehl_ratio_against_its_limit() {
    let s = "strehl ratio, field 0, >= 0.8";
    pass("st1", s, "strehl ratio,,0,0.8,\n");
    pass("st2", s, "Strehl,,0,86,%\n");
    fail("st3", s, "strehl ratio,,0,0.79,\n");
    not("st4", s, "strehl ratio,,0,86,\n", "not possible");
    not("st5", s, "strehl ratio,,0,0.86,nm\n", "not one for");
    // An rms wavefront error does not stand in for it when the spec names no formula.
    not("st6", s, "wavefront error rms,,0,0.01,waves at 550 nm\n", "name the formula");
}

#[test]
fn a_strehl_ratio_from_the_rms_wavefront_error_by_marechal() {
    let s = "strehl ratio, Marechal at 550 nm, field 0, >= 0.8";
    // By hand: 2 pi x 0.05 = 0.314159, squared 0.0986960, half of it 0.0493480, (1 - 0.0493480)^2 = 0.903739.
    let l = pass("sm1", s, "wavefront error rms,,0,0.05,waves at 550 nm\n");
    assert!(l.contains("0.904"), "{l}");
    pass("sm2", "strehl ratio, Maréchal at 0.55 um, field 0, >= 90 %", "wavefront error rms,,0,27.5,nm\n");
    // 0.08 waves: (2 pi 0.08)^2 / 2 = 0.126331, squared rest 0.763298. The true ratio may be up to 0.763298 / 0.9 = 0.848109, so
    // a limit of 0.8 is not called, one of 0.85 fails, one of 0.76 holds.
    let m = "wavefront error rms,,0,0.08,waves at 550 nm\n";
    not("sm3", s, m, "too close");
    fail("sm4", "strehl ratio, Marechal at 550 nm, field 0, >= 0.85", m);
    pass("sm5", "strehl ratio, Marechal at 550 nm, field 0, >= 0.76", m);
    // 0.106 waves gives 0.6055, 0.107 gives 0.5990: at 0.6 the formula ends, and no limit is judged, however low.
    let low = "strehl ratio, Marechal at 550 nm, field 0, >= 0.1";
    pass("sm6", low, "wavefront error rms,,0,0.106,waves at 550 nm\n");
    not("sm7", low, "wavefront error rms,,0,0.107,waves at 550 nm\n", "0.106 waves");
    // At 0.32 waves the bracket is negative and its square large again: 1 - 2.0213 = -1.02, squared 1.04.
    not("sm8", low, "wavefront error rms,,0,0.32,waves at 550 nm\n", "0.106 waves");
}

#[test]
fn a_strehl_ratio_is_not_worked_out_from_another_thing() {
    let s = "strehl ratio, Marechal at 550 nm, field 0, >= 0.8";
    not("sn1", s, "wavefront error peak to valley,,0,0.05,waves at 550 nm\n", "no \"wavefront error rms\"");
    not("sn2", s, "wavefront error rms,,0,0.05,waves at 632.8 nm\n", "nothing is converted");
    not("sn3", s, "wavefront error rms,,0,0.05,waves\n", "at which wavelength");
    // A measured ratio beside it that says something else is not passed over.
    not("sn4", s, "wavefront error rms,,0,0.05,waves at 550 nm\nstrehl ratio,,0,0.6,\n", "do not agree");
    pass("sn5", s, "wavefront error rms,,0,0.05,waves at 550 nm\nstrehl ratio,,0,0.91,\n");
    for l in ["strehl ratio, Marechal, field 0, >= 0.8", "strehl ratio, exponential at 550 nm, field 0, >= 0.8", "strehl ratio, field 0, <= 0.8", "strehl ratio, field 0, >= 1.2", "strehl ratio, field 0, >= 0 %", "strehl ratio, >= 0.8", "strehl ratio, whole field, >= 0.8"] {
        refused("str", l);
    }
}

// ---------------------------------------------------------------- row 9: cycles per degree and lp/mm

#[test]
fn cycles_per_degree_meet_lp_per_mm_only_on_the_axis_and_with_a_stated_focal_length() {
    let with = |s: &str| format!("focal length, 22 mm\n{s}");
    let s = with("mtf, 30 lp/mm, field 0, >= 0.35");
    // By hand: 1 deg is 22 x pi / 180 = 0.383972 mm in the focal plane, so 30 lp/mm is 30 x 0.383972 = 11.519173 cycles/degree.
    let l = pass("cy1", &s, "mtf,11.519173 cycles/degree,0,0.41,\n");
    assert!(l.contains("22 mm") && l.contains("11.519173"), "{l}");
    pass("cy2", &s, "mtf,11.52 cpd,0,0.41,\n");
    fail("cy3", &s, "mtf,11.52 cpd,0,0.30,\n");
    // The other way: 30 cycles/degree is 30 / 0.383972 = 78.130662 lp/mm.
    pass("cy4", &with("mtf, 30 cycles/degree, field 0, >= 0.2"), "mtf,78.13 lp/mm,0,0.21,\n");
    // 11.6 is 0.7 % off: another frequency, and nothing is interpolated.
    not("cy5", &s, "mtf,11.6 cpd,0,0.41,\n", "outside the measured range");
    // Rounded to 11.52 the frequency is off by 7.2e-5 of itself, and the doubt is twice that, 0.00014. 0.3501 is 0.0001 over.
    not("cy6", &s, "mtf,11.52 cpd,0,0.3501,\n", "too close");
    // No focal length, off the axis, or a file with both that do not agree.
    not("cy7", "mtf, 30 lp/mm, field 0, >= 0.35", "mtf,11.52 cpd,0,0.41,\n", "state it in the spec");
    not("cy8", &with("mtf, 30 lp/mm, field 0.7, >= 0.35"), "mtf,11.52 cpd,0.7,0.41,\n", "only on the axis");
    not("cy9", &s, "mtf,11.52 cpd,0,0.41,\nmtf,30 lp/mm,0,0.20,\n", "which one counts");
    // The same numbers with another focal length are another frequency.
    not("cy10", &s.replace("22", "25"), "mtf,11.52 cpd,0,0.41,\n", "not extrapolated");
    for l in ["focal length, 22", "focal length, 0 mm", "focal length, -22 mm", "focal length, 22 deg", "focal length, 22 mm\nfocal length, 25 mm\nmtf, 30 lp/mm, field 0, >= 0.35"] {
        let r = check("cyr", &format!("{l}\nmtf, 30 lp/mm, field 0, >= 0.35\n"), "mtf,30 lp/mm,0,0.41,\n", &[]);
        assert_eq!(r.code, 2, "{l}: {}", r.out);
    }
    // A focal length alone asks for nothing, and one that may be cut (22 mm kept as 22 m) is not used.
    assert_eq!(check("cyo", "focal length, 22 mm\n", "mtf,30 lp/mm,0,0.41,\n", &[]).code, 2);
    let r = check("cyc", "mtf, 30 lp/mm, field 0, >= 0.35\nfocal length, 22 m", "mtf,30 lp/mm,0,0.41,\n", &[]);
    assert!(r.code == 2 && r.err.contains("may be cut"), "{}{}", r.out, r.err);
}

// ---------------------------------------------------------------- the example, and what is saved

#[test]
fn the_headset_example_gives_its_words_and_the_saved_page_and_json_say_the_same() {
    let d = Dir::new("headset");
    let page = d.0.join("r.html").to_string_lossy().into_owned();
    let (s, m) = (example("headset-spec.csv"), example("headset-measured.csv"));
    let r = wavefront(&["check", &s, &m, "--to", &page]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    for (word, what) in [("PASS", "Field of view horizontal"), ("Not checked", "Field of view vertical"), ("FAIL", "Pixels per degree"), ("PASS", "White point"), ("PASS", "Colour uniformity"), ("PASS", "Colour temperature"), ("PASS", "Wavefront error rms"), ("PASS", "Wavefront error peak to valley"), ("PASS", "Strehl ratio"), ("PASS", "field 0:"), ("Not checked", "field 0.7:")] {
        assert!(r.out.lines().any(|l| l.starts_with(word) && l.contains(what)), "{word} {what}:\n{}", r.out);
    }
    let html = std::fs::read_to_string(&page).unwrap();
    for w in ["Mahajan", "McCamy", "CIELUV", "Focal length, as the spec states it", "22 mm", "Strehl ratio"] {
        assert!(html.contains(w), "the page lacks {w}");
    }
    let j: serde_json::Value = serde_json::from_str(&wavefront(&["check", &s, &m, "--json"]).out).unwrap();
    // By hand (display_waves, the Strehl test): 0.903739.
    let strehl = j["results"].as_array().unwrap().iter().find(|r| r["requirement"].as_str().unwrap().starts_with("Strehl")).unwrap();
    assert!((strehl["value"].as_f64().unwrap() - 0.903739).abs() < 1e-6, "{strehl}");
    // By hand, from u' and v' of P1 (0.199052, 0.469194) and P2 (0.199937, 0.472422): 0.003347.
    let colour = j["results"].as_array().unwrap().iter().find(|r| r["requirement"].as_str().unwrap().starts_with("Colour uniformity")).unwrap();
    assert!((colour["value"].as_f64().unwrap() - 0.003347).abs() < 1e-6, "{colour}");
}

#[test]
fn blank_cells_nan_and_empty_files_are_refused() {
    let s = "strehl ratio, field 0, >= 0.8\n";
    for rows in ["strehl ratio,,0,,\n", "strehl ratio,,0,nan,\n", "strehl ratio,,0,inf,\n", "strehl ratio,,0,0,85,\n"] {
        assert_eq!(check("blank", s, rows, &[]).code, 2, "{rows}");
    }
    assert_eq!(check("none", s, "", &[]).code, 5, "a header and no row");
    let d = Dir::new("empty");
    let (a, b) = (d.file("s.csv", s), d.file("m.csv", ""));
    assert_eq!(wavefront(&["check", &a, &b]).code, 2);
    assert_eq!(wavefront(&["check", &b, &a]).code, 2);
}

#[test]
fn a_wavefront_error_in_nm_keeps_to_the_wavelength_of_its_measurement() {
    // By hand: 35 nm / 550 nm = 0.0636 waves, under 0.07, but the 35 nm were measured at 1064 nm.
    let run = |name: &str, spec: &str, row: &str| {
        let d = Dir::new(name);
        let (s, m) = (d.file("spec.csv", &format!("{spec}\n")), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,wavelength\n{row}\n")));
        wavefront(&["check", &s, &m])
    };
    let s = "wavefront error, rms, field 0, <= 0.07 waves at 550 nm";
    let r = run("wfw1", s, "wavefront error rms,,0,35,nm,1064 nm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("measured at 1064 nm and the spec is for 550 nm"), "{}", r.out);
    // At the wavelength of the spec it holds, and nothing says that the wavelength is missing.
    let r = run("wfw2", s, "wavefront error rms,,0,35,nm,0.55 um");
    assert!(r.code == 0 && !r.out.contains("does not name the wavelength"), "{}{}", r.out, r.err);
    let r = run("wfw3", s, "wavefront error rms,,0,35,nm,");
    assert!(r.code == 0 && r.out.contains("does not name the wavelength"), "{}{}", r.out, r.err);
    // A wavelength that cannot be read, and two that do not agree.
    assert_eq!(run("wfw4", s, "wavefront error rms,,0,35,nm,green").code, 5);
    assert_eq!(run("wfw5", s, "wavefront error rms,,0,0.05,waves at 550 nm,1064 nm").code, 5);
    // A limit in nm names no wavelength: the answer names the one of the file.
    let r = run("wfw6", "wavefront error, rms, field 0, <= 40 nm", "wavefront error rms,,0,35,nm,1064 nm");
    assert!(r.code == 0 && r.out.contains("measured at 1064 nm"), "{}{}", r.out, r.err);
    // The Strehl ratio from the rms: 2 pi x 0.063636 = 0.399839, (1 - 0.159872 / 2)^2 = 0.846518, which would pass 0.8.
    let s = "strehl ratio, Marechal at 550 nm, field 0, >= 0.8";
    let r = run("wfw7", s, "wavefront error rms,,0,35,nm,1064 nm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let r = run("wfw8", s, "wavefront error rms,,0,35,nm,");
    assert!(r.code == 0 && r.out.contains("does not name the wavelength"), "{}{}", r.out, r.err);
}
