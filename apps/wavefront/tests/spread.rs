//! Row 21 (round 4): `wave spread PARTS.csv, eyebox width >= 10 mm`, many units: the worst unit, the spread, the trend.
//! By hand, six parts in the order of making with 12, 11.5, 11, 10.5, 10, 9.5 mm: mean 64.5 / 6 = 10.75; deviations 1.25, 0.75, 0.25,
//! -0.25, -0.75, -1.25, their squares sum to 4.375, divided by 5 is 0.875, the square root 0.9354. The line is exact: slope -0.5.
//! Six parts with 10.8, 11.2, 10.9, 11.1, 11.0, 11.0 at orders 1 to 6: mean 11, Sxx 17.5, Sxy 0.3, slope 0.3 / 17.5 = 0.01714, the
//! residuals square to 0.09486, s = sqrt(0.09486 / 4) = 0.15399, standard error 0.15399 / sqrt(17.5) = 0.03681: the slope is not
//! 3 standard errors from 0 (0.1104), so no trend is seen. The deviations -0.2, 0.2, -0.1, 0.1, 0, 0 give 0.10 / 5 = 0.02, sd 0.1414.

mod common;
use common::{wavefront, Dir, Run};

const LINEAR: &str = "part,order,value,unit\nSN1,1,12,mm\nSN2,2,11.5,mm\nSN3,3,11,mm\nSN4,4,10.5,mm\nSN5,5,10,mm\nSN6,6,9.5,mm\n";
const NOISY: &str = "part,order,value,unit\nSN1,1,10.8,mm\nSN2,2,11.2,mm\nSN3,3,10.9,mm\nSN4,4,11.1,mm\nSN5,5,11.0,mm\nSN6,6,11.0,mm\n";

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("p.csv", text);
    wavefront(&["spread", &f, spec])
}

#[test]
fn the_worst_unit_the_spread_and_a_trend_that_is_seen() {
    let d = Dir::new("spr1");
    let r = go(&d, LINEAR, "eyebox width >= 10 mm");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = r.line("eyebox width >=");
    assert!(l.starts_with("FAIL ") && l.contains("1 of 6 parts fail (SN6)") && l.contains("worst part SN6 9.5 mm (margin -0.5 mm)"), "{l}");
    let s = r.line("INFO spread:");
    assert!(s.starts_with("INFO ") && s.contains("mean 10.75 mm") && s.contains("standard deviation 0.9354 mm") && s.contains("range 9.5 to 12 mm (2.5 wide)") && s.contains("about 32 %"), "{s}");
    let t = r.line("TREND trend:");
    assert!(t.starts_with("TREND ") && t.contains("seen: slope -0.5000 mm per order step") && t.contains("more than 3 standard errors") && t.contains("changes by -2.5 mm"), "{t}");
}

#[test]
fn a_drift_inside_its_doubt_is_not_called_a_trend() {
    let d = Dir::new("spr2");
    let r = go(&d, NOISY, "eyebox width >= 10 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("eyebox width >=").contains("all 6 parts hold; worst part SN1 10.8 mm"), "{}", r.out);
    assert!(r.line("INFO spread:").contains("mean 11 mm") && r.line("INFO spread:").contains("standard deviation 0.1414 mm"), "{}", r.out);
    let t = r.line("INFO trend:");
    assert!(t.starts_with("INFO ") && t.contains("none beyond its doubt") && t.contains("slope 0.0171") && t.contains("standard error 0.0368") && t.contains("within 3 standard errors"), "{t}");
}

#[test]
fn few_units_are_not_a_spread_and_a_trend_needs_an_order() {
    let d = Dir::new("spr3");
    let r = go(&d, "part,order,value,unit\nSN1,1,12,mm\nSN2,2,11.5,mm\nSN3,3,11,mm\n", "eyebox width >= 10 mm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("PASS").contains("only 3 part(s): this is the worst of those measured"), "{}", r.out);
    assert!(r.line("Not checked spread:").contains("3 part(s) are not a spread") && r.line("Not checked trend:").contains("too few for a trend"), "{}", r.out);
    // One part, and the same.
    let r = go(&d, "part,value,unit\nSN1,12,mm\n", "eyebox width >= 10 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    // Six parts without an order column: the spread is given, the trend is not, and the order of the rows is not taken for it.
    let no_order = "part,value,unit\nSN1,12,mm\nSN2,11.5,mm\nSN3,11,mm\nSN4,10.5,mm\nSN5,10,mm\nSN6,10.2,mm\n";
    let r = go(&d, no_order, "eyebox width >= 10 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked trend:").contains("no order column") && r.line("INFO spread:").starts_with("INFO "), "{}", r.out);
}

#[test]
fn units_convert_within_a_kind_and_never_across_kinds() {
    let d = Dir::new("spr4");
    // 9500 um is 9.5 mm: the same answer as the file in mm.
    let um = LINEAR.replace("SN6,6,9.5,mm", "SN6,6,9500,um");
    let r = go(&d, &um, "eyebox width >= 10 mm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("eyebox width >=").contains("worst part SN6 9.5 mm"), "{}", r.out);
    // A limit in um is shown in um.
    assert!(go(&d, LINEAR, "eyebox width >= 10000 um").line("eyebox width >=").contains("worst part SN6 9500 um"));
    // A limit of another kind than the file: Not checked, nothing converted.
    let r = go(&d, LINEAR, "eyebox width >= 10 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("not the same kind of unit"), "{}", r.out);
    // A mix of kinds in one file is refused.
    let r = go(&d, &LINEAR.replace("SN6,6,9.5,mm", "SN6,6,9.5,deg"), "eyebox width >= 10 mm");
    assert!(r.code == 2 && r.err.contains("not of the same kind"), "{}", r.err);
}

#[test]
fn a_blank_a_repeat_a_strange_column_and_a_bad_limit_are_refused() {
    let d = Dir::new("spr5");
    let ok = "eyebox width >= 10 mm";
    for (text, why) in [
        ("", "no header line"),
        ("part,order,value,unit\n", "no parts"),
        ("part,order,value,unit\nSN1,1,,mm\n", "blank is never read as 0"),
        ("part,order,value,unit\nSN1,1,12,\n", "missing or not known"),
        ("part,order,value,unit\nSN1,1,NaN,mm\n", "is not a number"),
        ("part,order,value,unit\nSN1,1,12,mm\nSN1,2,11,mm\n", "stands twice"),
        ("part,order,value,unit\nSN1,1,12,mm\nSN2,1,11,mm\n", "same order"),
        ("part,order,value,unit\nSN1,,12,mm\n", "blank or not a number"),
        ("part,order,value,unit,temperature\nSN1,1,12,mm,20\n", "not one that spread reads"),
        ("part,order,value\nSN1,1,12\n", "has no unit column"),
        ("part,value,value,unit\nSN1,1,12,mm\n", "named twice"),
        ("part,order,value,unit\nSN1,1,12,mm,9\n", "has 5 cells"),
    ] {
        let r = go(&d, text, ok);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{text:?}: {} {}", r.code, r.err);
    }
    for (spec, why) in [("eyebox width 10 mm", "no >= or <="), ("eyebox width >= 10", "needs its unit"), ("a >= 1 mm, b >= 2 mm", "needs one limit"), ("", "needs one limit")] {
        let r = go(&d, LINEAR, spec);
        assert!(r.code == 2 && r.err.contains(why), "{spec}: {} {}", r.code, r.err);
    }
}

#[test]
fn a_parts_file_cut_at_every_byte_speaks_only_for_the_parts_that_remain() {
    let d = Dir::new("spr6");
    let bytes = LINEAR.as_bytes();
    let f = d.0.join("cut.csv").to_string_lossy().into_owned();
    for n in 0..bytes.len() {
        std::fs::write(&f, &bytes[..n]).unwrap();
        let r = wavefront(&["spread", &f, "eyebox width >= 10 mm"]);
        assert!([2, 3, 5, 0].contains(&r.code), "cut at {n}: exit {}", r.code);
        if r.code == 2 {
            continue;
        }
        // A part whose row is cut may be the one that fails: no PASS for the file.
        assert!(r.code != 0 || bytes[..n].ends_with(b"\n"), "cut at {n}: {}", r.out);
        // Complete data rows in the cut: the lines that end in a line end, after the header.
        let complete = String::from_utf8_lossy(&bytes[..n]).matches('\n').count().saturating_sub(1);
        let head = r.out.lines().next().unwrap_or("");
        assert!(head.contains(&format!("({complete} parts)")), "cut at {n}: {head} (complete rows {complete})");
        // Under 5 parts: no spread and no trend are given.
        if complete < 5 {
            assert!(!r.out.lines().any(|l| l.starts_with("INFO spread") || l.starts_with("INFO trend") || l.starts_with("TREND ")), "cut at {n}: {}", r.out);
        }
    }
}

#[test]
fn values_that_are_all_equal_have_no_trend() {
    let d = Dir::new("spr9");
    for v in ["11.2", "0.1", "33.3"] {
        let t: String = std::iter::once("part,order,value,unit\n".to_string()).chain((1..=7).map(|i| format!("S{i},{i},{v},mm\n"))).collect();
        let r = go(&d, &t, "eyebox width >= 0.1 mm");
        assert_eq!(r.code, 0, "{v}: {}{}", r.out, r.err);
        assert!(r.line("INFO trend:").contains("none beyond its doubt"), "{v}: {}", r.out);
    }
}
