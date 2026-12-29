//! Answers that said PASS or "same" and should not have. Made-up files.

mod common;
use common::{wavefront, Dir};

/// By hand: a range of -2 .. 2 % leaves 0.5 % of room at -1.5 % and at +1.5 %. The distortion turned round, so it is not the same.
#[test]
fn an_equal_margin_on_the_other_side_of_a_range_is_not_the_same() {
    let d = Dir::new("h12cmp");
    for spec in ["distortion, field 1.0, -2 .. 2 %\n", "distortion, field 1.0, <= 2 %\n"] {
        let s = d.file("spec.csv", spec);
        let a = d.file("old.csv", "quantity,field,value,unit\ndistortion,1.0,-1.5,%\n");
        let b = d.file("new.csv", "quantity,field,value,unit\ndistortion,1.0,1.5,%\n");
        let r = wavefront(&["compare", &s, &a, &b]);
        assert_eq!(r.code, 0, "{spec}{}{}", r.out, r.err);
        assert!(!r.out.lines().any(|l| l.starts_with("same ")), "{spec}{}", r.out);
        assert!(r.out.lines().any(|l| l.starts_with("CHANGED ") && l.contains("-1.5")), "{spec}{}", r.out);
        // The same value written another way is still the same.
        let c = d.file("again.csv", "quantity,field,value,unit\ndistortion,1.0,-1.50,%\n");
        let r = wavefront(&["compare", &s, &a, &c]);
        assert!(r.code == 0 && r.out.lines().any(|l| l.starts_with("same ")), "{spec}{}", r.out);
    }
}

/// A scan from `below` MHz, then from `first` MHz in steps of 0.1 MHz up to 40.05 MHz, all 10 dB under the limit.
fn scan(below: f64, first: f64) -> String {
    let mut t = format!("frequency_mhz,level_dbuv/m\n{below},30\n");
    let mut f = first;
    while f < 40.1 {
        t.push_str(&format!("{f:.2},30\n"));
        f += 0.1;
    }
    t
}

/// By hand: with nothing between 29.85 and 30.15 MHz, 150 kHz of a band that starts at 30 MHz has no point, more than the
/// bandwidth of 120 kHz. From 29.95 to 30.05 MHz only 50 kHz of the band lie before the first point.
#[test]
fn a_start_of_a_band_that_was_stepped_over_is_no_pass() {
    let d = Dir::new("h12em");
    let lim = d.file("limits.csv", "start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,40,40,40,quasi-peak,3\n");
    let line = "detector quasi-peak, distance 3 m, bandwidth 120 kHz";
    let r = wavefront(&["emissions", &d.file("gap.csv", &scan(29.85, 30.15)), &lim, line]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("bandwidth"), "{}", r.out);
    let r = wavefront(&["emissions", &d.file("near.csv", &scan(29.95, 30.05)), &lim, line]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

/// A column headed defocus_mm was passed over, so a value measured out of focus counted as the value in focus.
#[test]
fn a_defocus_column_with_its_unit_in_the_heading_is_read() {
    let d = Dir::new("h12def");
    let s = d.file("spec.csv", "mtf, 30 lp/mm, field 0, >= 0.30\n");
    for head in ["defocus_mm", "Defocus (um)"] {
        let file = |name: &str, cell: &str| d.file(name, &format!("quantity,frequency,field,value,unit,{head}\nmtf,30 lp/mm,0,0.41,,{cell}\n"));
        let r = wavefront(&["check", &s, &file("away.csv", "0.05")]);
        assert_eq!(r.code, 5, "{head}: {}{}", r.out, r.err);
        assert!(r.out.contains("defocus"), "{head}: {}", r.out);
        for cell in ["0", "0.0", ""] {
            let r = wavefront(&["check", &s, &file("focus.csv", cell)]);
            assert_eq!(r.code, 0, "{head} \"{cell}\": {}{}", r.out, r.err);
        }
        // Cut behind the 0 of 0.05: that may not count as in focus.
        let cut = d.file("cut.csv", &format!("quantity,frequency,field,value,unit,{head}\nmtf,30 lp/mm,0,0.41,,0"));
        let r = wavefront(&["check", &s, &cut]);
        assert_eq!(r.code, 5, "{head}: {}{}", r.out, r.err);
    }
}
