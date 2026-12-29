//! What a person met with `wave check` on 24 December 2026: a headline that named a part that passes, and a value that was
//! printed as its limit. The numbers are worked out by hand beside each test.

mod common;

use common::{one, wavefront, Dir, Run};

/// The rows have a part in the sixth column.
fn parts(name: &str, spec: &str, rows: &str) -> Run {
    let d = Dir::new(name);
    let (s, m) = (d.file("spec.csv", spec), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,part\n{rows}")));
    wavefront(&["check", &s, &m])
}

#[test]
fn the_headline_names_the_part_that_fails() {
    // 0.4 is asked. 1201 has 0.521 and holds, 1204 has 0.355 and is 0.045 short.
    let rows = "mtf,30 lp/mm,0.7,0.521,,1201\nmtf,30 lp/mm,0.7,0.48,,1202\nmtf,30 lp/mm,0.7,0.355,,1204\nmtf,30 lp/mm,0.7,0.39,,1205\n";
    let spec = "mtf, 30 lp/mm, field 0.7, >= 0.4, sagittal\n";
    let with = |rows: &str| rows.lines().map(|l| format!("{l},sagittal\n")).collect::<String>();
    let d = Dir::new("head-mtf");
    let (s, m) = (d.file("spec.csv", spec), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,part,orientation\n{}", with(rows))));
    let r = wavefront(&["check", &s, &m]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let head = r.line("Failed:");
    assert!(head.contains("part 1204: 0.355") && !head.contains("1201"), "{head}");
    // Every part is still in the line of the result.
    let line = r.line("FAIL ");
    assert!(line.contains("part 1201: 0.521") && line.contains("part 1205: 0.39"), "{line}");
}

#[test]
fn the_margin_is_taken_in_relation_to_the_limit_it_is_near() {
    // 0.1 to 10 mm. A has 0.05 mm: 0.05 mm short, which is 50 % of 0.1. B has 10.5 mm: 0.5 mm over, which is 5 % of 10.
    let r = parts("head-range", "eyebox width, 0.1 .. 10 mm\n", "eyebox width,,,10.5,mm,B\neyebox width,,,0.05,mm,A\n");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("Failed:").contains("part A: 0.05"), "{}", r.out);
    // All hold: 11 mm has the least room over 10 mm, and is named first.
    let r = parts("head-pass", "eyebox width, >= 10 mm\n", "eyebox width,,,14,mm,A\neyebox width,,,11,mm,B\n");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("PASS ");
    assert!(l.find("part B: ").unwrap() < l.find("part A: ").unwrap(), "{l}");
    // A part without the row is never hidden behind one that holds.
    assert_eq!(parts("head-open", "eyebox width, >= 10 mm\n", "eyebox width,,,14,mm,A\neye relief,,,11,mm,B\n").code, 5);
}

#[test]
fn a_value_is_never_printed_as_the_limit_it_misses() {
    // 0.116 % and 0.145 % are both over 0.1 %, and both were printed as "0.1 %".
    for v in ["0.116", "0.145", "-0.116"] {
        let l = one(&format!("near{v}"), "distortion, field 1.0, <= 0.1 %", &format!("distortion,,1.0,{v},%\n"));
        assert!(l.starts_with("FAIL ") && l.contains(&format!("{v} %")), "{l}");
    }
    // The same for one that holds: 0.0996 % is under 0.1 %.
    let l = one("near-pass", "distortion, field 1.0, <= 0.1 %", "distortion,,1.0,0.0996,%\n");
    assert!(l.starts_with("PASS ") && l.contains("0.0996 %"), "{l}");
    // Three digits of 9.9996 mm are 10.0 mm, and that is the limit.
    let l = one("near-mm", "eyebox width, >= 10 mm", "eyebox width,,,9.9996,mm\n");
    assert!(l.starts_with("FAIL ") && l.contains("9.9996 mm"), "{l}");
    let l = one("over-mm", "eyebox width, <= 10 mm", "eyebox width,,,9.9996,mm\n");
    assert!(l.starts_with("PASS ") && l.contains("9.9996 mm"), "{l}");
}

#[test]
fn a_value_far_from_its_limit_keeps_its_short_form() {
    let l = one("short", "distortion, field 1.0, <= 2 %", "distortion,,1.0,1.2345,%\n");
    assert!(l.starts_with("PASS ") && l.contains("1.2 %") && !l.contains("1.2345"), "{l}");
    // One that is equal to its limit holds and reads as the limit.
    let l = one("equal", "distortion, field 1.0, <= 0.1 %", "distortion,,1.0,0.1,%\n");
    assert!(l.starts_with("PASS ") && l.contains("0.1 %"), "{l}");
}

#[test]
fn the_lowest_point_of_a_curve_and_a_brightness_are_told_apart_from_the_limit_too() {
    // 0.2996 of the centre is 29.96 %, under 30 %. "30.0 %" would read as equal.
    let l = one("curve", "relative illumination, fields 0 .. 1.0, >= 30 %", "relative illumination,,0,100,%\nrelative illumination,,0.5,60,%\nrelative illumination,,1.0,29.96,%\n");
    assert!(l.starts_with("FAIL ") && l.contains("lowest 29.96 %"), "{l}");
    // 99.96 cd/m2 is under 100 cd/m2, and three digits of it are 100.
    let l = one("bright", "luminance, field 0, >= 100 cd/m2", "luminance,,0,99.96,cd/m2\n");
    assert!(l.starts_with("FAIL ") && l.contains("99.96"), "{l}");
    // Computed: a lens of 100 mm with the object at 300 mm has its image at 150 mm, over 149.96 mm.
    let r = wavefront(&["calc", "train, space 300 mm, lens 100 mm, image distance <= 149.96 mm"]);
    assert!(r.code == 3 && r.line("FAIL ").contains("150 mm"), "{}{}", r.out, r.err);
    let r = wavefront(&["calc", "train, space 300 mm, lens 100 mm, image distance <= 150.04 mm"]);
    assert!(r.code == 0 && r.line("PASS ").contains("150 mm"), "{}{}", r.out, r.err);
    // The object at 300.5 mm: 100 x 300.5 / 200.5 = 149.8753 mm, and three digits of it are 150, on the wrong side of 149.9 mm.
    for (limit, code, word) in [("<= 149.9 mm", 0, "PASS "), (">= 149.9 mm", 3, "FAIL ")] {
        let r = wavefront(&["calc", &format!("train, space 300.5 mm, lens 100 mm, image distance {limit}")]);
        assert!(r.code == code && r.line(word).contains("149.88 mm"), "{}{}", r.out, r.err);
    }
}

/// The line of the result, for a file with columns behind the unit.
fn with(name: &str, columns: &str, spec: &str, rows: &str) -> String {
    let d = Dir::new(name);
    let (s, m) = (d.file("spec.csv", &format!("{spec}\n")), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,{columns}\n{rows}")));
    let r = wavefront(&["check", &s, &m]);
    r.out.lines().find(|l| l.starts_with("PASS ") || l.starts_with("FAIL ") || l.starts_with("Not checked ")).unwrap_or_else(|| panic!("no result: {}{}", r.out, r.err)).to_string()
}

#[test]
fn the_lens_lines_and_a_uniformity_are_told_apart_from_the_limit() {
    // 79.96 % of the light is under 80 %, and one decimal of it is 80.0.
    let l = with("near-ee", "orientation,wavelength,radius", "encircled energy, radius 10 um, field 0, 550 nm, >= 80 %", "encircled energy,,0,79.96,%,,550 nm,10 um\n");
    assert!(l.starts_with("FAIL ") && l.contains("79.96 % at radius 10 um"), "{l}");
    // Right less left: 0.15004 - 0.1 = 0.05004 deg is over 0.05, and 0.1 - 0.14996 = -0.04996 is within it.
    let eyes = |left: &str, right: &str| format!("vertical alignment,,,{left},deg,left\nvertical alignment,,,{right},deg,right\n");
    let l = with("near-eyes", "eye", "binocular alignment, vertical, <= 0.05 deg", &eyes("0.1", "0.15004"));
    assert!(l.starts_with("FAIL ") && l.contains("+0.05004°"), "{l}");
    let l = with("near-eyes2", "eye", "binocular alignment, vertical, <= 0.05 deg", &eyes("0.14996", "0.1"));
    assert!(l.starts_with("PASS ") && l.contains("-0.04996°"), "{l}");
    // 79.96 / 100 = 79.96 %.
    let l = one("near-uni", "luminance uniformity, min/max, >= 80 %", "luminance,,P1,100,cd/m2\nluminance,,P2,79.96,cd/m2\n");
    assert!(l.starts_with("FAIL ") && l.contains("min/max 79.96 %"), "{l}");
}

#[test]
fn a_part_without_a_result_is_not_counted_in_the_margin() {
    // A holds, B is 1 mm short, and C has no such row.
    let r = parts("count", "eyebox width, >= 10 mm\n", "eyebox width,,,14,mm,A\neyebox width,,,9,mm,B\neye relief,,,11,mm,C\n");
    assert!(r.code == 3 && r.line("FAIL ").contains("part B: 9 mm, the least margin of 2 parts; part A: 14 mm"), "{}{}", r.out, r.err);
    let r = parts("count-one", "eyebox width, >= 10 mm\n", "eye relief,,,11,mm,C\neyebox width,,,9,mm,B\n");
    assert!(r.code == 3 && r.line("Failed:").contains("part B: 9 mm, limit") && r.line("FAIL ").contains("the only one of 2 parts with a result"), "{}{}", r.out, r.err);
}
