//! The findings of the QA read of 23 December 2026. Every expected value was worked out by hand or in Python, not by the Rust.

mod common;

#[test]
fn every_part_of_a_file_is_judged_from_its_own_rows() {
    let check_parts = |name: &str, spec: &str, rows: &str| {
        let d = common::Dir::new(name);
        let (s, m) = (d.file("spec.csv", spec), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,part\n{rows}")));
        common::wavefront(&["check", &s, &m])
    };
    let spec = "eyebox width, >= 10 mm\n";
    // Unit A has 11 mm; unit B has no width at all: not checked, never PASS.
    let r = check_parts("part-nc", spec, "eyebox width,,,11,mm,A\neye relief,,,13,mm,B\n");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked ").contains("part B: no \"eyebox width\""), "{}", r.out);
    // Unit B is 9 mm, 1 mm under: FAIL, whichever row comes first.
    let r = check_parts("part-fail", spec, "eyebox width,,,9,mm,B\neyebox width,,,11,mm,A\n");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("-1 mm") && r.line("FAIL ").contains("part B: 9 mm"), "{}", r.out);
    assert_eq!(check_parts("part-ok", spec, "eyebox width,,,11,mm,A\neyebox width,,,10.5,mm,B\n").code, 0);
    // Five points of one unit and four of another are not nine points.
    let rows: String = (1..=9).map(|i| format!("luminance,,P{i},100,cd/m2,{}\n", if i <= 5 { "A" } else { "B" })).collect();
    let r = check_parts("part-points", "luminance, whole field, >= 50 cd/m2, 9 points\n", &rows);
    assert_eq!(r.code, 5, "{}", r.out);
    // A row with no part, in a file that names parts.
    assert_eq!(check_parts("part-blank", spec, "eyebox width,,,11,mm,A\neyebox width,,,11,mm,\n").code, 5);
}

#[test]
fn compare_shows_a_new_failure_that_old_could_not_check() {
    // OLD has no eye relief row; NEW has 5 mm against 12 mm, 7 mm short.
    let d = common::Dir::new("cmp-new-fail");
    let head = "quantity,frequency,field,value,unit\n";
    let s = d.file("spec.csv", "eye relief, >= 12 mm\n");
    let a = d.file("old.csv", &format!("{head}eyebox width,,,11,mm\n"));
    let b = d.file("new.csv", &format!("{head}eyebox width,,,11,mm\neye relief,,,5,mm\n"));
    let r = common::wavefront(&["compare", &s, &a, &b]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("NEW is outside its limit").contains("-7 mm"), "{}", r.out);
}

#[test]
fn an_ies_ballast_factor_that_is_not_applied_leaves_peak_and_flux_open() {
    // A table of 1200 cd with a ballast factor of 0.5 is a lamp of 600 cd: a 1000 cd limit must not pass.
    let file = |head: &str, factors: &str| format!("{head}\nTILT=NONE\n1 -1 1 3 1 1 2 0 0 0\n{factors} 10\n0 45 90\n0\n1200 600 0\n");
    let d = common::Dir::new("ies-bf");
    let run = |name: &str, text: &str| {
        let f = d.file(name, text);
        common::wavefront(&["photometry", &f, "peak >= 1000 cd, flux >= 100 lm"])
    };
    let r = run("half.ies", &file("IESNA:LM-63-2002", "0.5 1"));
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked peak").contains("ballast factor of the file is 0.5"), "{}", r.out);
    assert!(r.line("Not checked flux").contains("ballast factor"), "{}", r.out);
    assert_eq!(run("one.ies", &file("IESNA:LM-63-2002", "1 1")).code, 0);
    // In the 2019 form the second number is the file generation type, not a factor.
    assert_eq!(run("gen.ies", &file("IES:LM-63-2019", "1 1.0001")).code, 0);
}

#[test]
fn a_no_break_space_in_a_colour_line_is_read_as_a_space() {
    // Two equal colours are 0 apart: PASS. Before, the line made the program stop.
    let spec = "colour uniformity, 1976 u'v', from\u{a0}point\u{a0}P5, <= 0.01, 2 points\n";
    let rows = "chromaticity u',,P5,0.20,\nchromaticity v',,P5,0.47,\nchromaticity u',,P1,0.20,\nchromaticity v',,P1,0.47,\n";
    let r = common::check("nbsp", spec, rows, &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

/// `wave check` of one spec line against rows that carry the columns wavelength, defocus and eye.
fn with_columns(name: &str, spec: &str, rows: &str) -> (i32, String) {
    let d = common::Dir::new(name);
    let (s, m) = (d.file("spec.csv", &format!("{spec}\n")), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,wavelength,defocus,eye\n{rows}")));
    let r = common::wavefront(&["check", &s, &m]);
    (r.code, format!("{}{}", r.out, r.err))
}

#[test]
fn a_column_that_changes_the_meaning_is_never_passed_over() {
    let mtf = "mtf, 30 lp/mm, field 0.7, >= 0.35";
    // 0.41 holds 0.35, but it was measured out of focus: that is not the number that was asked for.
    let (code, out) = with_columns("col1", mtf, "mtf,30 lp/mm,0.7,0.41,,,0.05 mm,\n");
    assert!(code == 5 && out.contains("a defocus of 0.05 mm"), "{out}");
    assert_eq!(with_columns("col2", mtf, "mtf,30 lp/mm,0.7,0.41,,,0 mm,\n").0, 0);
    // The wavelength is named beside the PASS. A row at another field says nothing of this one.
    let (code, out) = with_columns("col3", mtf, "mtf,30 lp/mm,0.7,0.41,,486.1 nm,,\nmtf,30 lp/mm,0.5,0.6,,656.3 nm,0.1 mm,\n");
    assert!(code == 0 && out.contains("measured at wavelength 486.1 nm") && !out.contains("656.3"), "{out}");
    let (code, out) = with_columns("col4", "eyebox width, >= 10 mm", "eyebox width,,,11,mm,550 nm,,\n");
    assert!(code == 0 && out.contains("wavelength 550 nm"), "{out}");
}

#[test]
fn each_eye_is_judged_and_one_eye_is_not_the_headset() {
    // 11 mm holds 10 mm and 9 mm does not.
    let s = "eyebox width, >= 10 mm";
    let (l, r9, r12) = ("eyebox width,,,11,mm,,,left\n", "eyebox width,,,9,mm,,,right\n", "eyebox width,,,12,mm,,,Right\n");
    let (code, out) = with_columns("eye1", s, l);
    assert!(code == 5 && out.contains("only the left eye was measured"), "{out}");
    let (code, out) = with_columns("eye2", s, &format!("{l}{r9}"));
    assert!(code == 3 && out.contains("left eye: 11 mm") && out.contains("right eye: 9 mm"), "{out}");
    assert_eq!(with_columns("eye3", s, &format!("{l}{r12}")).0, 0);
    // One eye that fails is a FAIL, whatever the other one does.
    assert_eq!(with_columns("eye4", s, r9).0, 3);
    // A row with no eye beside one that names it, and a word that is no eye.
    assert_eq!(with_columns("eye5", s, &format!("{l}eyebox width,,,12,mm,,,\n")).0, 5);
    assert_eq!(with_columns("eye6", s, "eyebox width,,,12,mm,,,both\n").0, 5);
    // Brightness over the field: two points for each eye are no point given twice. 95 is under 100.
    let field = |right: &str| format!("luminance,,P1,120,cd/m2,,,left\nluminance,,P2,110,cd/m2,,,left\nluminance,,P1,125,cd/m2,,,right\nluminance,,P2,{right},cd/m2,,,right\n");
    let s = "luminance, whole field, >= 100 cd/m2";
    let (code, out) = with_columns("eye7", s, &field("105"));
    assert_eq!(code, 0, "{out}");
    let (code, out) = with_columns("eye8", s, &field("95"));
    assert!(code == 3 && out.contains("95"), "{out}");
    // A wavefront error in the left eye only, with an alignment row of both eyes in the file.
    let (code, out) = with_columns("eye9", "wavefront error, rms, field 0, <= 40 nm", "wavefront error rms,,0,30,nm,,,left\nvertical alignment,,,0.1,deg,,,right\n");
    assert!(code == 5 && out.contains("only the left eye"), "{out}");
}

#[test]
fn a_relative_illumination_a_little_above_the_centre_is_read() {
    // 103 % is 78 % over a limit of 25 %. 131 % is no relative illumination, and 103 as a fraction is 10300 %.
    let s = "relative illumination, field 1.0, >= 25 %";
    assert_eq!(with_columns("ri1", s, "relative illumination,,1.0,103,%,,,\n").0, 0);
    let (code, out) = with_columns("ri2", s, "relative illumination,,1.0,131,%,,,\n");
    assert!(code == 5 && out.contains("not possible"), "{out}");
    assert_eq!(with_columns("ri3", s, "relative illumination,,1.0,103,fraction,,,\n").0, 5);
}

#[test]
fn a_strehl_ratio_from_the_rms_says_which_wavefronts_its_upper_end_is_for() {
    // By hand: a step of one wave over 1 % of the pupil has an rms of sqrt(0.01 x 0.99) = 0.0995 waves and a true ratio of 1. Marechal gives
    // (1 - (2 pi 0.0995)^2 / 2)^2 = 0.647, and 0.647 / 0.9 = 0.719 is under 0.8. For a smooth wavefront that is a FAIL, for this step it
    // is not, and the file cannot tell them apart: the test holds the words and that it never passes, not the FAIL.
    let (code, out) = with_columns("st1", "strehl ratio, Marechal at 550 nm, field 0, >= 0.8", "wavefront error rms,,0,0.0995,waves at 550 nm,,,\n");
    assert!(code != 0 && out.contains("for a smooth wavefront (primary aberrations)"), "{out}");
}
