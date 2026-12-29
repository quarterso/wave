//! Brightness: inputs that are awkward on purpose. None of them may end in a PASS that is not true.

use quarter_report::Answer;

const HEAD: &str = "quantity,frequency,field,value,unit\n";

fn run(spec: &str, measured: &str) -> Result<Answer, String> {
    wavefront::check("spec.csv", spec, "measured.csv", measured).map(|r| r.verdicts.last().unwrap().answer.clone())
}

fn held(a: &Result<Answer, String>) -> bool {
    matches!(a, Ok(Answer::Held))
}

fn not_pass(a: &Result<Answer, String>) -> bool {
    !matches!(a, Ok(Answer::Held))
}

#[test]
fn windows_line_ends_and_a_byte_order_mark_are_read() {
    // by hand: 100 / 100 and 90 / 100: the lowest is 90 of 100 = 90 %, at least 80 % holds
    let m = "\u{feff}quantity,frequency,field,value,unit\r\nluminance,,P1,100,cd/m2\r\nluminance,,P2,90,cd/m2\r\n";
    assert!(held(&run("luminance uniformity, min/max, >= 80 %\r\n", m)));
    assert!(held(&run("\u{feff}luminance, whole field, >= 90 cd/m2\r\n", m)));
}

#[test]
fn a_value_so_large_that_its_conversion_overflows_is_never_a_pass() {
    // 1e308 fL * 3.4262591 is more than f64 holds: it must not become infinity and hold a >= limit
    let a = run("luminance, point P1, >= 1 cd/m2\n", &format!("{HEAD}luminance,,P1,1e308,fL\n"));
    assert!(matches!(a, Ok(Answer::NotChecked(_))), "{a:?}");
    let a = run("luminance uniformity, min/max, >= 1 %\n", &format!("{HEAD}luminance,,P1,1e308,fL\nluminance,,P2,5,cd/m2\n"));
    assert!(matches!(a, Ok(Answer::NotChecked(_))), "{a:?}");
}

#[test]
fn very_small_and_very_large_readings_still_give_the_right_ratio() {
    // by hand: 1e-300 / 1e300 is 1e-600, which is 0 in f64: 0 % fails any limit above 0
    let a = run("luminance uniformity, min/max, >= 1 %\n", &format!("{HEAD}luminance,,P1,1e-300,cd/m2\nluminance,,P2,1e300,cd/m2\n"));
    assert!(matches!(a, Ok(Answer::Crossed)), "{a:?}");
}

#[test]
fn all_points_equal_is_100_percent() {
    let a = run("luminance uniformity, min/max, >= 100 %\n", &format!("{HEAD}luminance,,P1,80,cd/m2\nluminance,,P2,80,cd/m2\nluminance,,P3,80,cd/m2\n"));
    assert!(held(&a), "{a:?}");
}

#[test]
fn a_measured_uniformity_row_is_not_used_instead_of_the_points() {
    // a row that claims 99 % must not stand in for points that give 50 %: by hand 50 / 100
    let m = format!("{HEAD}luminance,,P1,100,cd/m2\nluminance,,P2,50,cd/m2\nluminance uniformity,,,99,%\n");
    let a = run("luminance uniformity, min/max, >= 90 %\n", &m);
    assert!(matches!(a, Ok(Answer::Crossed)), "{a:?}");
}

#[test]
fn a_huge_point_count_in_the_spec_is_not_checked_not_passed() {
    let m = format!("{HEAD}luminance,,P1,100,cd/m2\nluminance,,P2,100,cd/m2\nluminance,,P3,100,cd/m2\n");
    let a = run("luminance uniformity, min/max, >= 80 %, 100000 points\n", &m);
    assert!(matches!(a, Ok(Answer::NotChecked(_))), "{a:?}");
    assert!(run("luminance uniformity, min/max, >= 80 %, 100001 points\n", &m).is_err());
    assert!(run("luminance uniformity, min/max, >= 80 %, 99999999999999999999 points\n", &m).is_err());
}

#[test]
fn many_points_are_judged() {
    let mut m = HEAD.to_string();
    for i in 1..=500 {
        m.push_str(&format!("luminance,,P{i},{},cd/m2\n", 100 + (i % 7)));
    }
    // by hand: the values run 100 to 106; lowest 100, highest 106; 100 / 106 = 94.34 %
    assert!(held(&run("luminance uniformity, min/max, >= 94 %, 500 points\n", &m)));
    assert!(matches!(run("luminance uniformity, min/max, >= 95 %, 500 points\n", &m), Ok(Answer::Crossed)));
    assert!(matches!(run("luminance uniformity, min/max, >= 94 %, 501 points\n", &m), Ok(Answer::NotChecked(_))));
}

#[test]
fn point_names_that_are_not_labels_are_refused_or_not_checked() {
    // A second, good point stands beside each: one point alone is Not checked over the whole field whatever its name.
    for f in ["É1", "P 1", "P-1", "P.1", "P1;", "ThisLabelIsFarTooLong1", "1P", "-P1", "P1/2", "\"P1\""] {
        let a = run("luminance, whole field, >= 1 cd/m2\n", &format!("{HEAD}luminance,,{f},100,cd/m2\nluminance,,Z9,100,cd/m2\n"));
        // refused with its line, or Not checked: never a PASS
        assert!(a.is_err() || matches!(a, Ok(Answer::NotChecked(_))), "the point name {f:?} should be refused or not checked, got {a:?}");
    }
    for f in ["P1", "p1", "C", "TL", "Top_left", "P12"] {
        let a = run("luminance, whole field, >= 1 cd/m2\n", &format!("{HEAD}luminance,,{f},100,cd/m2\nluminance,,Z9,100,cd/m2\n"));
        assert!(held(&a), "{f}: {a:?}");
    }
}

#[test]
fn the_same_label_in_another_case_is_the_same_point() {
    let a = run("luminance uniformity, min/max, >= 10 %\n", &format!("{HEAD}luminance,,P1,100,cd/m2\nluminance,,p1,100,cd/m2\n"));
    assert!(matches!(a, Ok(Answer::NotChecked(_))), "{a:?}");
}

#[test]
fn the_same_number_written_two_ways_is_the_same_point() {
    let a = run("luminance uniformity, min/max, >= 10 %\n", &format!("{HEAD}luminance,,0.5,100,cd/m2\nluminance,,0.50,100,cd/m2\n"));
    assert!(matches!(a, Ok(Answer::NotChecked(_))), "{a:?}");
    let a = run("luminance, field 0.5, >= 10 cd/m2\n", &format!("{HEAD}luminance,,0.5,100,cd/m2\nluminance,,0.50,50,cd/m2\n"));
    assert!(matches!(a, Ok(Answer::NotChecked(_))), "{a:?}");
}

#[test]
fn a_number_with_a_plus_sign_or_an_exponent_is_read() {
    assert!(held(&run("luminance, point P1, >= 100 cd/m2\n", &format!("{HEAD}luminance,,P1,+1e2,cd/m2\n"))));
    assert!(held(&run("luminance, point P1, >= 1e2 cd/m2\n", &format!("{HEAD}luminance,,P1,100,cd/m2\n"))));
}

#[test]
fn a_decimal_comma_is_refused_by_its_row() {
    let a = run("luminance, point P1, >= 100 cd/m2\n", &format!("{HEAD}luminance,,P1,100,5,cd/m2\n"));
    let e = a.expect_err("six cells under a five cell header");
    assert!(e.contains("line 2"), "{e}");
}

#[test]
fn extra_columns_and_an_orientation_do_not_change_a_brightness_check() {
    let m = "quantity,frequency,field,value,unit,orientation,note\nluminance,,P1,100,cd/m2,,centre\nluminance,,P2,90,cd/m2,sagittal,edge\n";
    let a = run("luminance, whole field, >= 90 cd/m2\n", m);
    assert!(held(&a), "{a:?}");
}

#[test]
fn a_header_without_a_field_column_cannot_name_points() {
    let m = "quantity,value,unit\nluminance,100,cd/m2\nluminance,90,cd/m2\n";
    assert!(not_pass(&run("luminance uniformity, min/max, >= 10 %\n", m)));
    assert!(not_pass(&run("luminance, whole field, >= 10 cd/m2\n", m)));
    assert!(not_pass(&run("luminance, point P1, >= 10 cd/m2\n", m)));
}

#[test]
fn the_unit_is_read_without_regard_to_case_and_spaces() {
    assert!(held(&run("luminance, point P1, >= 100 CD/M2\n", &format!("{HEAD}luminance,,P1,100, Nits \n"))));
    assert!(held(&run("Luminance,  Point  P1 , >= 100 Cd/m²\n", &format!("{HEAD}LUMINANCE,,P1,100,cd/m2\n"))));
    assert!(held(&run("illuminance,point P1,>=100lx\n", &format!("{HEAD}illuminance,,P1,100,LUX\n"))));
}

#[test]
fn a_dash_or_underscore_in_the_name_of_the_quantity_is_read_as_a_space() {
    assert!(held(&run("luminance-uniformity, min/max, >= 10 %\n", &format!("{HEAD}luminance,,P1,100,cd/m2\nluminance,,P2,100,cd/m2\n"))));
}

#[test]
fn a_comment_after_the_last_row_does_not_cut_a_luminance_file() {
    let m = format!("{HEAD}luminance,,P1,100,cd/m2\n# exported by rig 3");
    assert!(held(&run("luminance, point P1, >= 100 cd/m2\n", &m)));
}

#[test]
fn one_measured_point_is_not_the_whole_field() {
    // 120 is over 100, and nobody measured the rest of the field: no PASS. One point under the limit is a failure all the same.
    let one = |v: &str| run("luminance, whole field, >= 100 cd/m2\n", &format!("{HEAD}luminance,,P1,{v},cd/m2\n"));
    let a = one("120");
    assert!(matches!(&a, Ok(Answer::NotChecked(w)) if w.contains("1 point")), "{a:?}");
    assert!(matches!(one("90"), Ok(Answer::Crossed)));
}

#[test]
fn a_field_with_a_unit_that_is_not_known_is_not_taken_for_a_plain_number() {
    // "0.5 foo" is not the field 0.5 of the spec, for the quantities that were there before brightness too.
    for (spec, row) in [
        ("mtf, 50 lp/mm, field 0.5, >= 0.3\n", "mtf,50 lp/mm,0.5 foo,0.4,\n"),
        ("distortion, field 0.5, <= 2 %\n", "distortion,,0.5 foo,1,%\n"),
        ("relative illumination, field 0.5, >= 60 %\n", "relative illumination,,0.5 foo,70,%\n"),
    ] {
        let a = run(spec, &format!("{HEAD}{row}"));
        assert!(matches!(a, Ok(Answer::NotChecked(_))), "{spec}: {a:?}");
        assert!(held(&run(spec, &format!("{HEAD}{}", row.replace(" foo", "")))), "{spec}");
    }
}

#[test]
fn a_row_of_a_curve_with_an_unknown_field_unit_is_not_left_out_in_silence() {
    // The row at "0.5 foo" is under the limit. Leaving it out would let the rest pass.
    let rows = "relative illumination,,0,100,%\nrelative illumination,,0.5 foo,10,%\nrelative illumination,,1,80,%\n";
    let a = run("relative illumination, fields 0 .. 1, >= 60 %\n", &format!("{HEAD}{rows}"));
    assert!(matches!(&a, Ok(Answer::NotChecked(w)) if w.contains("foo")), "{a:?}");
    assert!(held(&run("relative illumination, fields 0 .. 1, >= 60 %\n", &format!("{HEAD}{}", rows.replace("0.5 foo,10", "0.5,90")))));
}
