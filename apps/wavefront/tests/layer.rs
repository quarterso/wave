//! Row 78 (round 5): `wave layer medium index .., layer index .., substrate index .., design wavelength .., band .., step .., reflectance <= ..`.
//! Made-up numbers, by hand (medium 1, layer 1.38, substrate 1.52, design 550 nm):
//! Quarter wave: 550 / (4 x 1.38) = 99.638 nm. R = ((n0 ns - n1^2) / (n0 ns + n1^2))^2 = ((1.52 - 1.9044) / (1.52 + 1.9044))^2
//! = (0.3844 / 3.4244)^2 = 0.112253^2 = 0.012601 = 1.260 %. Bare glass: (0.52 / 2.52)^2 = 0.2063492^2 = 0.04258 = 4.258 %.
//! A half-wave layer (550 / (2 x 1.38) = 199.275 nm) is no layer at all: 4.258 %. Index 2 on 4 (n1^2 = n0 ns) at a quarter wave: R = 0.
//! By the matrix at other wavelengths (delta = 90 deg x 550 / wavelength): 450 nm (110 deg) 1.620 %, 500 (99 deg) 1.336 %,
//! 600 (82.5 deg) 1.313 %, 650 (76.15 deg) 1.437 %; the worst of the band is 450 nm.

mod common;
use common::{wavefront, Run};

const BASE: &str = "medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm";

fn go(line: &str) -> Run {
    wavefront(&["layer", line])
}

#[test]
fn quarter_wave_thickness_and_reflectance_at_the_design_wavelength() {
    let r = go(&format!("{BASE}, reflectance <= 2 %"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO quarter-wave thickness").contains("550 nm / (4 x 1.38) = 99.638 nm"), "{}", r.out);
    assert!(r.line("INFO thickness used").contains("99.638 nm, a quarter wave at the design wavelength (none was typed)"), "{}", r.out);
    assert!(r.line("INFO bare substrate").contains("4.258 %"), "{}", r.out);
    assert!(r.line("INFO index of a perfect").contains("sqrt(1 x 1.52) = 1.233"), "{}", r.out);
    let l = r.line("reflectance at 550 nm <= 2 %");
    assert!(l.starts_with("PASS ") && l.contains("1.260 % (margin 0.740 %)"), "{l}");
    let r = go(&format!("{BASE}, reflectance <= 1 %"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("reflectance at 550 nm").starts_with("FAIL ") && r.line("reflectance at 550 nm").contains("(margin -0.260 %)"), "{}", r.out);
    // A perfect layer: index 2 on 4, a quarter wave, nothing is reflected (and a limit of 0 is met).
    let r = go("medium index 1, layer index 2, substrate index 4, design wavelength 500 nm, reflectance <= 0.001 %");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("reflectance at 500 nm").contains("0.000 % (margin 0.001 %)"), "{}", r.out);
    // A typed thickness: a half wave is no layer; the reflectance is the bare substrate's.
    let r = go(&format!("{BASE}, thickness 199.27536231884058 nm, reflectance <= 5 %"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("INFO thickness used").contains("as typed (2.000 quarter waves)") && r.line("reflectance at 550 nm").contains("4.258 %"), "{}", r.out);
    assert!(go(&format!("{BASE}, thickness 0.19927536231884058 um, reflectance <= 4 %")).code == 3);
}

#[test]
fn the_band_is_worked_out_by_the_matrix_and_the_worst_wavelength_is_named() {
    let b = format!("{BASE}, band 450 .. 650 nm, step 50 nm");
    let r = go(&format!("{b}, reflectance <= 2 %"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("reflectance over 450 .. 650 nm");
    assert!(l.starts_with("PASS ") && l.contains("worst 1.62") && l.contains(" at 450 nm") && l.contains("5 wavelengths in steps of 50 nm"), "{l}");
    assert!(r.out.contains("no dispersion") && r.out.contains("the worst is that of the whole band"), "{}", r.out);
    // 1.5 %: 650 nm (1.437) holds but 450 nm (1.620) does not.
    let r = go(&format!("{b}, reflectance <= 1.5 %"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("reflectance over").starts_with("FAIL ") && r.line("reflectance over").contains(" at 450 nm"), "{}", r.out);
    assert!(r.line("reflectance at 550 nm").starts_with("PASS "), "{}", r.out);
    // Only 3 wavelengths in the band: too few. A failing one is still a FAIL.
    let r = go(&format!("{BASE}, band 500 .. 600 nm, step 50 nm, reflectance <= 2 %"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("reflectance over").contains("only 3 wavelengths in the band"), "{}", r.out);
    assert_eq!(go(&format!("{BASE}, band 500 .. 600 nm, step 50 nm, reflectance <= 1.3 %")).code, 3);
    // 300001 wavelengths.
    let r = go(&format!("{BASE}, band 400 .. 700 nm, step 0.001 nm, reflectance <= 5 %"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("300001 wavelengths"), "{}", r.out);
}

#[test]
fn a_missing_limit_is_not_checked_and_bad_input_is_refused() {
    let r = go(BASE);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("no reflectance limit was typed"), "{}", r.out);
    for (line, why) in [
        ("layer index 1.38, substrate index 1.52, design wavelength 550 nm, reflectance <= 2 %", "nothing is assumed"),
        ("medium index 1, layer index 1.38, substrate index 1.52, reflectance <= 2 %", "nothing is assumed"),
        ("medium index 0.5, layer index 1.38, substrate index 1.52, design wavelength 550 nm", "a plain real number"),
        ("medium index 1, layer index 1.38+0.01i, substrate index 1.52, design wavelength 550 nm", "a plain real number"),
        ("medium index 1, layer index nan, substrate index 1.52, design wavelength 550 nm", "a plain real number"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 mm", "in nm or um"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 0 nm", "above 0"),
        ("medium index 1, medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm", "given twice"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650 nm", "needs its step"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650 nm, step 30 nm, reflectance <= 2 %", "does not reach the end"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 650 .. 450 nm, step 50 nm", "rises from a wavelength"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650, step 50 nm", "in nm or um"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, reflectance <= 2", "needs its unit"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, reflectance >= 2 %", "the limit of a layer is its reflectance"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, reflectance <= 200 %", "from 0 to 100 %"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, colour red", "is not an input of layer"),
        ("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 400 .. 700 nm, step 0.00001 nm, reflectance <= 2 %", "at most 2 000 000"),
    ] {
        let r = go(line);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
}

/// A thick layer turns many times inside one step. 19.65 um of index 1.38: 4 n d = 108468 nm; the whole number 168 of quarter waves is 645.64 nm, a half wave
/// layer, which reflects as bare glass: (0.52 / 2.52)^2 = 4.258 %. The five wavelengths of the grid reach only 1.614 %, so a limit of 2.9 % holds on the grid
/// and fails in the band.
#[test]
fn the_worst_of_a_thick_layer_between_the_steps_is_found() {
    let r = go("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness 19.65 um, band 450 .. 650 nm, step 50 nm, reflectance <= 2.9 %");
    let l = r.line("reflectance over 450 .. 650 nm");
    assert!(r.code == 3 && l.starts_with("FAIL ") && l.contains("worst 4.258 % at 645.6"), "{l}\n{}", r.out);
}

/// By hand: a quarter wave is 550 / (4 x 1.38) = 99.638 nm, so three of them are 298.913 nm. At 550 nm both give 1.260 %, but at 450 nm
/// the phase is 270 deg x 550 / 450 = 330 deg and the reflectance is 3.526 %, not the 1.620 % of one quarter wave (110 deg).
/// "thickness 3 quarter waves" was read as one quarter wave and passed a limit of 2 % over the band.
#[test]
fn a_thickness_in_words_is_one_quarter_wave_or_it_is_refused() {
    let tail = "band 450 .. 650 nm, step 50 nm, reflectance <= 2 %";
    for words in ["3 quarter waves", "three-quarter wave", "0.5 quarter wave", "quarter wave at 450 nm"] {
        let r = go(&format!("{BASE}, thickness {words}, {tail}"));
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("the only thickness in words"), "{words}: {} {}{}", r.code, r.out, r.err);
    }
    let r = go(&format!("{BASE}, thickness quarter wave, thickness 298.913 nm, {tail}"));
    assert!(r.code == 2 && r.err.contains("given twice"), "{} {}{}", r.code, r.out, r.err);
    // The same three quarter waves typed as a length fail, and one quarter wave in words still holds.
    let r = go(&format!("{BASE}, thickness 298.913 nm, {tail}"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("reflectance over 450 .. 650 nm").starts_with("FAIL "), "{}", r.out);
    for words in ["quarter", "quarter wave", "a quarter-wave", "one quarter wave"] {
        assert_eq!(go(&format!("{BASE}, thickness {words}, {tail}")).code, 0, "{words}");
    }
}
