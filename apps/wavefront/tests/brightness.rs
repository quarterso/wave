//! Brightness and its uniformity across the field: luminance (cd/m2), illuminance (lux), a limit at a named point, a limit over
//! the whole field, and a uniformity as lowest / highest. A FALSE PASS is the worst fault, so most cases here are about what
//! must NOT pass.

use quarter_report::{Answer, Verdict};
use std::path::PathBuf;
use std::process::Command;
use wavefront::Dim;

const HEAD: &str = "quantity,frequency,field,value,unit\n";

fn verdict(spec: &str, rows: &str) -> Verdict {
    let r = wavefront::check("spec.csv", spec, "measured.csv", &format!("{HEAD}{rows}")).unwrap_or_else(|e| panic!("refused: {e}"));
    assert_eq!(r.verdicts.len(), 1);
    r.verdicts[0].clone()
}

fn answer(spec: &str, rows: &str) -> Answer {
    verdict(spec, rows).answer
}

/// The measured text as it is, with no header added and no line end added.
fn raw(spec: &str, measured: &str) -> Answer {
    let r = wavefront::check("spec.csv", spec, "measured.csv", measured).unwrap_or_else(|e| panic!("refused: {e}"));
    r.verdicts.last().unwrap().answer.clone()
}

fn held(a: &Answer) -> bool {
    matches!(a, Answer::Held)
}

fn crossed(a: &Answer) -> bool {
    matches!(a, Answer::Crossed)
}

/// Not checked, and the reason.
fn not(a: &Answer) -> String {
    match a {
        Answer::NotChecked(w) => w.clone(),
        other => panic!("expected Not checked, got {other:?}"),
    }
}

/// The spec is refused, and the message.
fn refused(spec: &str) -> String {
    wavefront::check("spec.csv", spec, "measured.csv", &format!("{HEAD}luminance,,P1,100,cd/m2\n")).expect_err("the spec should be refused")
}

// ---------------------------------------------------------------- units

#[test]
fn luminance_and_illuminance_are_their_own_kinds_and_never_the_same() {
    for u in ["cd/m2", "cd/m^2", "cd/m²", "nit", "nits", "Nits", "CD/M2"] {
        assert_eq!(wavefront::unit(u), Some((Dim::Luminance, 1.)), "{u}");
    }
    for u in ["lx", "lux", "LX", "Lux"] {
        assert_eq!(wavefront::unit(u), Some((Dim::Illuminance, 1.)), "{u}");
    }
    assert_ne!(Dim::Luminance, Dim::Illuminance);
    // Exact factors: 1 fL = 3.4262591 cd/m2, 1 fc = 10.7639104 lx.
    for u in ["fL", "fl", "foot-lambert", "foot-lamberts"] {
        assert_eq!(wavefront::unit(u), Some((Dim::Luminance, 3.4262591)), "{u}");
    }
    for u in ["fc", "FC", "foot-candle", "foot-candles"] {
        assert_eq!(wavefront::unit(u), Some((Dim::Illuminance, 10.7639104)), "{u}");
    }
    // The beginning of a unit is no unit.
    // "cd" is left out of this list since row 67: it is the candela, the unit of a luminous intensity. "cd/m" is still no unit.
    for u in ["cd/m", "l", "lu", "ni", "f", "cd/m^", ""] {
        assert_eq!(wavefront::unit(u), None, "{u}");
    }
}

#[test]
fn every_spelling_of_luminance_is_read() {
    // by hand: 120 against at least 100 holds, whatever the unit is called
    for u in ["cd/m2", "cd/m^2", "cd/m²", "nit", "nits"] {
        let a = answer(&format!("luminance, field 0, >= 100 {u}\n"), &format!("luminance,,0,120,{u}\n"));
        assert!(held(&a), "{u}: {a:?}");
    }
    // a spec in one spelling and a file in another is the same unit
    assert!(held(&answer("luminance, field 0, >= 100 nits\n", "luminance,,0,120,cd/m²\n")));
}

#[test]
fn illuminance_in_lux_and_lx() {
    for u in ["lx", "lux"] {
        let a = answer(&format!("illuminance, field 0, >= 300 {u}\n"), "illuminance,,0,450,lx\n");
        assert!(held(&a), "{u}: {a:?}");
    }
    let a = answer("illuminance, field 0, >= 300 lx\n", "illuminance,,0,250,lux\n");
    assert!(crossed(&a), "{a:?}");
}

#[test]
fn luminance_is_never_converted_into_illuminance_or_the_other_way() {
    // a luminance spec against a row in lux
    let w = not(&answer("luminance, field 0, >= 100 cd/m2\n", "luminance,,0,500,lx\n"));
    assert!(w.contains("lx"), "{w}");
    // an illuminance spec against a row in nits
    let w = not(&answer("illuminance, field 0, >= 100 lx\n", "illuminance,,0,500,nits\n"));
    assert!(w.contains("nits"), "{w}");
    // a spec in lux for a quantity that was measured only as luminance
    let w = not(&answer("illuminance, field 0, >= 100 lx\n", "luminance,,0,500,cd/m2\n"));
    assert!(w.contains("illuminance"), "{w}");
    // the limit itself must be in the unit of its quantity
    let e = refused("luminance, field 0, >= 100 lx\n");
    assert!(e.contains("line 1") && e.contains("cd/m"), "{e}");
    let e = refused("illuminance, field 0, >= 100 cd/m2\n");
    assert!(e.contains("line 1") && e.contains("lx"), "{e}");
}

#[test]
fn foot_lambert_and_foot_candle_use_the_exact_factors() {
    // by hand: 100 fL = 100 * 3.4262591 = 342.62591 cd/m2, so it holds >= 342.62591 and fails >= 342.6260
    assert!(held(&answer("luminance, field 0, >= 342.62591 cd/m2\n", "luminance,,0,100,fL\n")));
    assert!(crossed(&answer("luminance, field 0, >= 342.626 cd/m2\n", "luminance,,0,100,fL\n")));
    // by hand: a limit of 10 fL is 34.262591 cd/m2; 34.262591 cd/m2 holds it, 34.2 does not
    assert!(held(&answer("luminance, field 0, >= 10 fL\n", "luminance,,0,34.262591,cd/m2\n")));
    assert!(crossed(&answer("luminance, field 0, >= 10 fL\n", "luminance,,0,34.2,cd/m2\n")));
    // by hand: 10 fc = 107.639104 lx
    assert!(held(&answer("illuminance, field 0, >= 107.639104 lx\n", "illuminance,,0,10,fc\n")));
    assert!(crossed(&answer("illuminance, field 0, >= 107.7 lx\n", "illuminance,,0,10,fc\n")));
    // a foot-lambert is a luminance, a foot-candle an illuminance
    assert!(not(&answer("luminance, field 0, >= 1 cd/m2\n", "luminance,,0,10,fc\n")).contains("fc"));
    assert!(not(&answer("illuminance, field 0, >= 1 lx\n", "illuminance,,0,10,fL\n")).contains("fL"));
}

// ---------------------------------------------------------------- a limit at one point

#[test]
fn a_value_exactly_at_its_limit_holds_and_a_hair_under_fails() {
    assert!(held(&answer("luminance, field 0, >= 100 cd/m2\n", "luminance,,0,100,cd/m2\n")));
    assert!(crossed(&answer("luminance, field 0, >= 100 cd/m2\n", "luminance,,0,99.99,cd/m2\n")));
    assert!(held(&answer("luminance, field 0, <= 300 nits\n", "luminance,,0,300,cd/m2\n")));
    assert!(crossed(&answer("luminance, field 0, <= 300 nits\n", "luminance,,0,300.01,cd/m2\n")));
    // a range, both ends hold
    assert!(held(&answer("luminance, field 0, 100 .. 300 cd/m2\n", "luminance,,0,100,cd/m2\n")));
    assert!(held(&answer("luminance, field 0, 100 .. 300 cd/m2\n", "luminance,,0,300,cd/m2\n")));
    assert!(crossed(&answer("luminance, field 0, 100 .. 300 cd/m2\n", "luminance,,0,301,cd/m2\n")));
}

#[test]
fn a_point_has_a_margin_in_the_unit_of_the_quantity() {
    // by hand: 150 against at least 140 is +10 cd/m2, which is 10 / 140 = 7.1429 % of the limit
    let v = verdict("luminance, field 0.5, >= 140 cd/m2\n", "luminance,,0.5,150,nits\n");
    assert!(held(&v.answer));
    assert_eq!(v.value, Some(150.));
    let m = v.margin().unwrap();
    assert!((m.amount - 10.).abs() < 1e-9 && (m.percent.unwrap() - 7.142857).abs() < 1e-4, "{m:?}");
}

#[test]
fn the_point_is_found_by_its_number_with_its_unit_as_before() {
    let rows = "luminance,,0,200,cd/m2\nluminance,,15 deg,150,cd/m2\nluminance,,30 deg,100,cd/m2\n";
    assert!(held(&answer("luminance, field 15 deg, >= 140 cd/m2\n", rows)));
    assert!(crossed(&answer("luminance, field 30 deg, >= 140 cd/m2\n", rows)));
    // nothing at 20 deg: not interpolated
    let w = not(&answer("luminance, field 20 deg, >= 100 cd/m2\n", rows));
    assert!(w.contains("20"), "{w}");
    // normalized field in the spec, degrees in the file: no conversion
    let w = not(&answer("luminance, field 0.5, >= 100 cd/m2\n", "luminance,,15 deg,150,cd/m2\n"));
    assert!(w.contains("unit") || w.contains("conversion"), "{w}");
}

#[test]
fn a_point_can_be_named_with_a_label() {
    let rows = "luminance,,P1,120,cd/m2\nluminance,,P2,95,cd/m2\nluminance,,P3,110,cd/m2\n";
    assert!(held(&answer("luminance, point P3, >= 100 cd/m2\n", rows)));
    assert!(crossed(&answer("luminance, point P2, >= 100 cd/m2\n", rows)));
    // "field P2" says the same as "point P2", and a label is read without regard to case
    assert!(crossed(&answer("luminance, field P2, >= 100 cd/m2\n", rows)));
    assert!(crossed(&answer("luminance, point p2, >= 100 cd/m2\n", rows)));
    assert!(held(&answer("luminance, point P2, >= 100 cd/m2\n", "luminance,,p2,100,cd/m2\n")));
    // a point nobody measured is named in the answer, with the points that were measured
    let w = not(&answer("luminance, point P7, >= 100 cd/m2\n", rows));
    assert!(w.contains("P7") && w.contains("P1") && w.contains("P3"), "{w}");
}

#[test]
fn a_label_and_a_number_are_two_ways_of_naming_and_are_never_matched() {
    let numeric = "luminance,,0,120,cd/m2\nluminance,,0.5,110,cd/m2\n";
    let labelled = "luminance,,P1,120,cd/m2\nluminance,,P2,110,cd/m2\n";
    let w = not(&answer("luminance, point P1, >= 100 cd/m2\n", numeric));
    assert!(w.contains("P1"), "{w}");
    let w = not(&answer("luminance, field 0, >= 100 cd/m2\n", labelled));
    assert!(w.contains("0"), "{w}");
}

#[test]
fn a_point_label_in_an_old_style_file_changes_nothing_for_the_other_quantities() {
    // the old files hold a number in `field`: they read as before
    let spec = "mtf, 30 lp/mm, field 0.7, >= 0.35\n";
    assert!(held(&answer(spec, "mtf,30 lp/mm,0.7,0.41,\n")));
    assert!(held(&answer("relative illumination, field 1.0, >= 20 %\n", "relative illumination,,1.0,22,%\n")));
    // a field that is neither a number nor a label is still refused with its line
    let e = wavefront::check("s.csv", spec, "m.csv", &format!("{HEAD}mtf,30 lp/mm,0.7.1,0.41,\n")).expect_err("not a field");
    assert!(e.contains("line 2"), "{e}");
}

// ---------------------------------------------------------------- the whole field

#[test]
fn over_the_whole_field_the_worst_point_decides_and_is_named() {
    // by hand: the lowest of 120, 95, 110 is 95 at P2; 95 against at least 100 is -5 cd/m2 (-5 %)
    let v = verdict("luminance, whole field, >= 100 cd/m2\n", "luminance,,P1,120,cd/m2\nluminance,,P2,95,cd/m2\nluminance,,P3,110,cd/m2\n");
    assert!(crossed(&v.answer), "{:?}", v.answer);
    assert_eq!(v.value, Some(95.));
    assert!(v.found.contains("P2") && v.found.contains("95"), "{}", v.found);
    let m = v.margin().unwrap();
    assert!((m.amount + 5.).abs() < 1e-9 && (m.percent.unwrap() + 5.).abs() < 1e-9, "{m:?}");
}

#[test]
fn over_the_whole_field_every_point_holding_passes_and_a_point_at_the_limit_holds() {
    let rows = "luminance,,P1,120,cd/m2\nluminance,,P2,100,cd/m2\nluminance,,P3,110,cd/m2\n";
    let v = verdict("luminance, whole field, >= 100 cd/m2\n", rows);
    assert!(held(&v.answer), "{:?}", v.answer);
    assert!(v.found.contains("P2") && v.found.contains("3"), "{}", v.found);
    assert!(crossed(&answer("luminance, whole field, >= 100.5 cd/m2\n", rows)));
}

#[test]
fn over_the_whole_field_a_maximum_is_decided_by_the_highest_point() {
    // by hand: 250, 310, 280: the highest is 310 at P2, 10 above 300
    let rows = "luminance,,P1,250,nits\nluminance,,P2,310,nits\nluminance,,P3,280,nits\n";
    let v = verdict("luminance, whole field, <= 300 cd/m2\n", rows);
    assert!(crossed(&v.answer));
    assert_eq!(v.value, Some(310.));
    assert!(v.found.contains("P2"), "{}", v.found);
}

#[test]
fn over_the_whole_field_a_range_is_decided_by_the_nearer_end_of_any_point() {
    // by hand, limit 100 .. 300: 150 is 50 from the low end; 290 is 10 from the high end. Both hold; the margin is 10 (at P2).
    let rows = "luminance,,P1,150,cd/m2\nluminance,,P2,290,cd/m2\n";
    let v = verdict("luminance, whole field, 100 .. 300 cd/m2\n", rows);
    assert!(held(&v.answer));
    assert!((v.margin().unwrap().amount - 10.).abs() < 1e-9, "{:?}", v.margin());
    assert!(v.found.contains("P2"), "{}", v.found);
    // one point out at the low end fails the whole field
    let rows = "luminance,,P1,90,cd/m2\nluminance,,P2,290,cd/m2\n";
    let v = verdict("luminance, whole field, 100 .. 300 cd/m2\n", rows);
    assert!(crossed(&v.answer) && v.found.contains("P1"), "{} {:?}", v.found, v.answer);
}

#[test]
fn over_the_whole_field_with_numeric_points() {
    let rows = "luminance,,0,200,cd/m2\nluminance,,0.5,180,cd/m2\nluminance,,1.0,90,cd/m2\n";
    let v = verdict("luminance, whole field, >= 100 cd/m2\n", rows);
    assert!(crossed(&v.answer));
    assert!(v.found.contains("field 1"), "{}", v.found);
}

#[test]
fn a_whole_field_with_a_point_of_another_quantity_missing_is_not_made_up() {
    // an illuminance spec has nothing to judge when only luminance was measured
    let w = not(&answer("illuminance, whole field, >= 100 lx\n", "luminance,,P1,500,cd/m2\n"));
    assert!(w.contains("illuminance"), "{w}");
}

// ---------------------------------------------------------------- uniformity

fn nine(low: &str) -> String {
    // by hand: the highest is 100 (P1 and P5); the lowest is `low` (at P8)
    format!("luminance,,P1,100,cd/m2\nluminance,,P2,95,cd/m2\nluminance,,P3,90,cd/m2\nluminance,,P4,85,cd/m2\nluminance,,P5,100,cd/m2\nluminance,,P6,92,cd/m2\nluminance,,P7,88,cd/m2\nluminance,,P8,{low},cd/m2\nluminance,,P9,96,cd/m2\n")
}

#[test]
fn uniformity_is_lowest_over_highest_in_percent() {
    // by hand: 82 / 100 = 82 %; against at least 80 % that is +2 % points, 2 / 80 = 2.5 % of the limit
    let v = verdict("luminance uniformity, min/max, >= 80 %\n", &nine("82"));
    assert!(held(&v.answer), "{:?}", v.answer);
    assert!((v.value.unwrap() - 82.).abs() < 1e-9, "{:?}", v.value);
    assert!(v.found.contains("P8") && v.found.contains("P1") && v.found.contains("82") && v.found.contains('9'), "{}", v.found);
    let m = v.margin().unwrap();
    assert!((m.amount - 2.).abs() < 1e-9 && (m.percent.unwrap() - 2.5).abs() < 1e-9, "{m:?}");
    // by hand: 78 / 100 = 78 %, -2 under 80
    let v = verdict("luminance uniformity, min/max, >= 80 %\n", &nine("78"));
    assert!(crossed(&v.answer));
    assert!((v.margin().unwrap().amount + 2.).abs() < 1e-9);
}

#[test]
fn uniformity_exactly_at_its_limit_holds() {
    // by hand: 400 / 500 = 0.8 = 80 %
    let rows = "illuminance,,P1,400,lx\nilluminance,,P2,500,lx\nilluminance,,P3,450,lx\n";
    assert!(held(&answer("illuminance uniformity, min/max, >= 80 %\n", rows)));
    assert!(held(&answer("illuminance uniformity, min/max, >= 0.8 fraction\n", rows)));
    assert!(crossed(&answer("illuminance uniformity, min/max, >= 80.1 %\n", rows)));
    // another definition spelled the same way: lowest / highest
    assert!(held(&answer("illuminance uniformity, lowest/highest, >= 80 %\n", rows)));
    assert!(held(&answer("illuminance uniformity, min / max, >= 80 %\n", rows)));
}

#[test]
fn uniformity_uses_the_units_of_the_points_even_when_they_are_written_differently() {
    // by hand: 200 nits = 200 cd/m2; 100 cd/m2; 100 / 200 = 50 %
    let rows = "luminance,,P1,200,nits\nluminance,,P2,100,cd/m2\n";
    let v = verdict("luminance uniformity, min/max, >= 50 %\n", rows);
    assert!(held(&v.answer) && (v.value.unwrap() - 50.).abs() < 1e-9);
    // by hand: 10 fL = 34.262591 cd/m2, the same as the other point: the ratio is 100 %
    let rows = "luminance,,P1,10,fL\nluminance,,P2,34.262591,cd/m2\n";
    let v = verdict("luminance uniformity, min/max, >= 99 %\n", rows);
    assert!(held(&v.answer) && (v.value.unwrap() - 100.).abs() < 1e-6, "{:?}", v.value);
}

#[test]
fn uniformity_with_the_number_of_points_the_spec_asks_for() {
    let spec = "luminance uniformity, min/max, >= 80 %, 9 points\n";
    assert!(held(&answer(spec, &nine("82"))));
    assert!(crossed(&answer(spec, &nine("78"))));
    assert!(held(&answer("luminance uniformity, min/max, >= 80 %, 9 point\n", &nine("82"))));
    // fewer distinct points than asked: Not checked, and how many there were
    let five = "luminance,,P1,100,cd/m2\nluminance,,P2,95,cd/m2\nluminance,,P3,90,cd/m2\nluminance,,P4,85,cd/m2\nluminance,,P5,100,cd/m2\n";
    let w = not(&answer(spec, five));
    assert!(w.contains('5') && w.contains('9'), "{w}");
    // 13 points asked, 9 measured
    let w = not(&answer("luminance uniformity, min/max, >= 80 %, 13 points\n", &nine("82")));
    assert!(w.contains('9') && w.contains("13"), "{w}");
}

#[test]
fn more_points_than_asked_hold_only_when_every_point_holds() {
    // 9 points asked, 10 measured. The ratio over all 10 holds (so it holds over any 9 of them): by hand 82 / 100.
    let ten = format!("{}luminance,,P10,97,cd/m2\n", nine("82"));
    let spec = "luminance uniformity, min/max, >= 80 %, 9 points\n";
    assert!(held(&answer(spec, &ten)));
    // over all 10 it fails (78 %), but the spec's 9 points are not named, so a FAIL is not claimed either
    let ten = format!("{}luminance,,P10,97,cd/m2\n", nine("78"));
    let w = not(&answer(spec, &ten));
    assert!(w.contains("10") && w.contains('9'), "{w}");
}

#[test]
fn uniformity_of_fewer_than_two_points_is_not_checked() {
    let w = not(&answer("luminance uniformity, min/max, >= 80 %\n", "luminance,,P1,100,cd/m2\n"));
    assert!(w.contains('1'), "{w}");
    let w = not(&answer("luminance uniformity, min/max, >= 80 %\n", "illuminance,,P1,100,lx\n"));
    assert!(w.contains("luminance"), "{w}");
    // two points are enough
    assert!(held(&answer("luminance uniformity, min/max, >= 80 %\n", "luminance,,P1,100,cd/m2\nluminance,,P2,90,cd/m2\n")));
}

#[test]
fn a_uniformity_without_a_definition_is_refused_with_the_choices() {
    for spec in ["luminance uniformity, >= 80 %\n", "luminance uniformity, >= 80 %, 9 points\n", "illuminance uniformity, 70 .. 100 %\n"] {
        let e = refused(spec);
        assert!(e.contains("line 1") && e.contains("min/max") && e.contains("definition"), "{spec}: {e}");
    }
    for spec in ["luminance uniformity, (max-min)/max, <= 20 %\n", "luminance uniformity, (max - min) / max, >= 80 %\n", "luminance uniformity, rms, >= 80 %\n", "luminance uniformity, michelson, >= 80 %\n", "luminance uniformity, , >= 80 %\n"] {
        let e = refused(spec);
        assert!(e.contains("line 1") && e.contains("min/max"), "{spec}: {e}");
    }
}

#[test]
fn a_uniformity_limit_must_be_a_minimum_in_percent_and_the_count_a_whole_number() {
    for spec in [
        "luminance uniformity, min/max, <= 80 %\n",
        "luminance uniformity, min/max, >= 80\n",
        "luminance uniformity, min/max, >= 80 cd/m2\n",
        "luminance uniformity, min/max, 70 .. 90 %\n",
        "luminance uniformity, min/max, >= 80 %, 1 points\n",
        "luminance uniformity, min/max, >= 80 %, 0 points\n",
        "luminance uniformity, min/max, >= 80 %, -3 points\n",
        "luminance uniformity, min/max, >= 80 %, 2.5 points\n",
        "luminance uniformity, min/max, >= 80 %, nine points\n",
        "luminance uniformity, min/max, >= 80 %, 9\n",
        "luminance uniformity, min/max, >= 80 %, 9 points, extra\n",
    ] {
        let e = refused(spec);
        assert!(e.contains("line 1"), "{spec}: {e}");
    }
}

#[test]
fn uniformity_with_points_that_have_no_names_is_not_checked() {
    // two rows, no field: they cannot be told from one point measured twice
    let w = not(&answer("luminance uniformity, min/max, >= 80 %\n", "luminance,,,100,cd/m2\nluminance,,,95,cd/m2\n"));
    assert!(w.contains("line 1") || w.contains("line 2") || w.contains("point"), "{w}");
}

// ---------------------------------------------------------------- what must never pass

fn bad_rows() -> Vec<(&'static str, String, &'static str)> {
    vec![
        ("a repeated point with the same value", "luminance,,P1,100,cd/m2\nluminance,,P1,100,cd/m2\nluminance,,P2,90,cd/m2\n".into(), "P1"),
        ("a repeated point with another value", "luminance,,P1,100,cd/m2\nluminance,,p1,60,cd/m2\nluminance,,P2,90,cd/m2\n".into(), "P1"),
        ("zero brightness", "luminance,,P1,100,cd/m2\nluminance,,P2,0,cd/m2\n".into(), "line 3"),
        ("negative brightness", "luminance,,P1,100,cd/m2\nluminance,,P2,-5,cd/m2\n".into(), "line 3"),
        ("a missing unit", "luminance,,P1,100,cd/m2\nluminance,,P2,90,\n".into(), "line 3"),
        ("an unknown unit", "luminance,,P1,100,cd/m2\nluminance,,P2,90,candela\n".into(), "line 3"),
        ("illuminance in a luminance quantity", "luminance,,P1,100,cd/m2\nluminance,,P2,90,lx\n".into(), "line 3"),
        ("a percent in a luminance quantity", "luminance,,P1,100,cd/m2\nluminance,,P2,90,%\n".into(), "line 3"),
        ("a length in a luminance quantity", "luminance,,P1,100,cd/m2\nluminance,,P2,90,mm\n".into(), "line 3"),
        ("a number and a label naming points", "luminance,,P1,100,cd/m2\nluminance,,0.5,90,cd/m2\n".into(), "point"),
        ("a row with no point", "luminance,,P1,100,cd/m2\nluminance,,,90,cd/m2\n".into(), "line 3"),
        ("fields in two units", "luminance,,0.5,100,cd/m2\nluminance,,15 deg,90,cd/m2\n".into(), "unit"),
    ]
}

#[test]
fn whole_field_and_uniformity_refuse_to_pass_on_bad_points() {
    for (what, rows, word) in bad_rows() {
        for spec in ["luminance, whole field, >= 50 cd/m2\n", "luminance uniformity, min/max, >= 10 %\n"] {
            let a = answer(spec, &rows);
            let w = match &a {
                Answer::NotChecked(w) => w.clone(),
                other => panic!("{what} / {spec}: expected Not checked, got {other:?}"),
            };
            assert!(w.contains(word), "{what} / {spec}: the reason should say {word:?}: {w}");
        }
    }
}

#[test]
fn a_bad_point_that_is_asked_for_is_not_checked_whatever_the_limit_says() {
    // a single point at zero, negative or with no unit
    for rows in ["luminance,,P1,0,cd/m2\n", "luminance,,P1,-3,cd/m2\n", "luminance,,P1,100,\n", "luminance,,P1,100,candela\n", "luminance,,P1,100,lx\n", "luminance,,P1,100,%\n"] {
        for spec in ["luminance, point P1, >= 1 cd/m2\n", "luminance, point P1, <= 1000 cd/m2\n"] {
            let a = answer(spec, rows);
            assert!(matches!(a, Answer::NotChecked(_)), "{spec} {rows}: {a:?}");
        }
    }
    // a point measured twice
    let a = answer("luminance, point P1, >= 1 cd/m2\n", "luminance,,P1,100,cd/m2\nluminance,,P1,100,cd/m2\n");
    assert!(not(&a).contains("P1"));
    let a = answer("luminance, point P1, >= 1 cd/m2\n", "luminance,,P1,100,cd/m2\nluminance,,P1,300,cd/m2\n");
    assert!(not(&a).contains("P1"));
}

#[test]
fn a_bad_point_elsewhere_does_not_stop_a_limit_at_a_good_point() {
    // the zero is at P2; the limit asks for P1 only
    let a = answer("luminance, point P1, >= 90 cd/m2\n", "luminance,,P1,100,cd/m2\nluminance,,P2,0,cd/m2\n");
    assert!(held(&a), "{a:?}");
}

#[test]
fn non_finite_and_blank_values_are_refused_and_never_pass() {
    for v in ["nan", "NaN", "inf", "-inf", "infinity", "", "abc", "1e999"] {
        let e = wavefront::check("spec.csv", "luminance, whole field, >= 1 cd/m2\n", "m.csv", &format!("{HEAD}luminance,,P1,100,cd/m2\nluminance,,P2,{v},cd/m2\n"));
        let e = e.expect_err(&format!("the value {v:?} should be refused"));
        assert!(e.contains("line 3"), "{v}: {e}");
    }
    // a label that is a spelling of a non-number is no point name either
    for f in ["nan", "inf", "Infinity"] {
        let e = wavefront::check("spec.csv", "luminance, whole field, >= 1 cd/m2\n", "m.csv", &format!("{HEAD}luminance,,{f},100,cd/m2\n"));
        assert!(e.is_err(), "the field {f:?} should be refused");
    }
    // a blank row cell count
    let e = wavefront::check("spec.csv", "luminance, whole field, >= 1 cd/m2\n", "m.csv", &format!("{HEAD}luminance,,P1,100\n")).expect_err("a short row");
    assert!(e.contains("line 2"), "{e}");
}

#[test]
fn a_luminance_limit_with_no_unit_or_no_value_is_refused() {
    for spec in [
        "luminance, field 0, >= 100\n",
        "luminance, field 0, >= cd/m2\n",
        "luminance, field 0, 100 cd/m2\n",
        "luminance, field 0, >= 0 cd/m2\n",
        "luminance, field 0, >= -5 cd/m2\n",
        "luminance, field 0, >= 100 cd/m\n",
        "luminance, >= 100 cd/m2\n",
        "luminance, whole, >= 100 cd/m2, extra\n",
        "luminance, point, >= 100 cd/m2\n",
        "luminance, field, >= 100 cd/m2\n",
        "luminance, centre, >= 100 cd/m2\n",
        "luminance, point P 3, >= 100 cd/m2\n",
    ] {
        let e = refused(spec);
        assert!(e.contains("line 1"), "{spec}: {e}");
    }
}

// ---------------------------------------------------------------- a file cut inside its last number or unit

#[test]
fn a_measured_file_cut_inside_its_last_unit_is_not_checked() {
    let spec = "luminance, point P1, >= 50 cd/m2\n";
    // every unit that stands whole at the end of a file without a line end is read
    for u in ["cd/m2", "cd/m^2", "cd/m²", "lx", "lux"] {
        let (s, q) = if u.starts_with('l') { ("illuminance, point P1, >= 50 lx\n", "illuminance") } else { (spec, "luminance") };
        let a = raw(s, &format!("{HEAD}{q},,P1,100,{u}"));
        assert!(held(&a), "{u} is whole: {a:?}");
    }
    // the beginning of a longer unit is not vouched for: cd/m of cd/m2, "l" of "lx", "ni" of "nits", ...
    for u in ["cd/m", "cd/m^", "cd", "c", "ni", "nit"] {
        let a = raw(spec, &format!("{HEAD}luminance,,P1,100,{u}"));
        let w = not(&a);
        assert!(w.contains("cut") || w.contains("longer"), "{u}: {w}");
    }
    for u in ["l", "lu"] {
        let a = raw("illuminance, point P1, >= 50 lx\n", &format!("{HEAD}illuminance,,P1,100,{u}"));
        let w = not(&a);
        assert!(w.contains("cut") || w.contains("longer"), "{u}: {w}");
    }
    for u in ["f", "foot", "foot-l"] {
        let a = raw(spec, &format!("{HEAD}luminance,,P1,100,{u}"));
        assert!(matches!(a, Answer::NotChecked(_)), "{u}: {a:?}");
    }
    // the same file with its line end is whole
    assert!(held(&raw(spec, &format!("{HEAD}luminance,,P1,100,nits\n"))));
    assert!(held(&raw(spec, &format!("{HEAD}luminance,,P1,100,nits"))));
}

#[test]
fn a_measured_file_cut_inside_its_last_number_is_not_checked() {
    // 120 may be 1200: the limit is 150
    let a = raw("luminance, point P1, <= 150 cd/m2\n", "quantity,frequency,field,unit,value\nluminance,,P1,cd/m2,12");
    assert!(not(&a).contains("cut"), "{a:?}");
    // the value is the last column, with a unit before it
    let a = raw("luminance, point P1, >= 100 cd/m2\n", "quantity,frequency,field,unit,value\nluminance,,P1,cd/m2,120");
    assert!(not(&a).contains("cut"), "{a:?}");
    // the point name is the last column: P1 may be P12
    let a = raw("luminance, whole field, >= 50 cd/m2\n", "quantity,frequency,value,unit,field\nluminance,,100,cd/m2,P1\nluminance,,90,cd/m2,P2");
    assert!(matches!(a, Answer::NotChecked(_)), "{a:?}");
    // a row of another quantity at the end does not make a luminance file cut
    let a = raw("luminance, point P1, >= 50 cd/m2\n", &format!("{HEAD}luminance,,P1,100,cd/m2\neyebox width,,,11.5,mm"));
    assert!(held(&a), "{a:?}");
}

#[test]
fn a_spec_cut_inside_its_last_limit_or_unit_is_not_checked() {
    let rows = format!("{HEAD}luminance,,P1,150,cd/m2\nluminance,,P2,100,cd/m2\n");
    // whole at the end: the unit ends in a digit and that is not a cut number
    assert!(held(&raw("luminance, point P1, >= 100 cd/m2", &rows)));
    assert!(held(&raw("luminance, point P1, >= 100 nits", &rows)));
    assert!(held(&raw("luminance uniformity, min/max, >= 60 %, 2 points", &rows)));
    // a limit with no unit is refused whatever else
    assert!(wavefront::check("s.csv", "luminance, point P1, >= 100", "m.csv", &rows).is_err());
    // the beginning of a longer unit at the end of the spec: "nit" may be "nits", "l" may be "lx"
    let w = not(&raw("luminance, point P1, >= 100 nit", &rows));
    assert!(w.contains("cut"), "{w}");
    assert!(wavefront::check("s.csv", "luminance, point P1, >= 100 ni", "m.csv", &rows).is_err());
    assert!(wavefront::check("s.csv", "luminance, point P1, >= 100 cd/m", "m.csv", &rows).is_err());
}

// ---------------------------------------------------------------- the command line, the page and the workbook

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("wavefront-bright-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn file(&self, name: &str, text: &str) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The cells of one row of the Limits sheet, by the names in its first row. An empty cell is not in the answer.
fn limits_row(book: &[u8], what: &str) -> std::collections::BTreeMap<String, String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book)).unwrap();
    let mut read = |n: &str| {
        let mut s = String::new();
        z.by_name(n).unwrap_or_else(|_| panic!("no {n}")).read_to_string(&mut s).unwrap();
        s
    };
    let names = read("xl/workbook.xml");
    let at = names.split("<sheet name=\"").skip(1).position(|s| s.starts_with("Limits\"")).expect("a Limits sheet");
    let xml = read(&format!("xl/worksheets/sheet{}.xml", at + 1));
    let cells = |row: &str| -> Vec<(String, String)> {
        row.split("<c r=\"").skip(1).filter_map(|c| {
            let col = c.chars().take_while(char::is_ascii_alphabetic).collect();
            let text = c.split_once("<v>").and_then(|(_, t)| t.split_once("</v>")).or_else(|| c.split_once("<t xml:space=\"preserve\">").and_then(|(_, t)| t.split_once("</t>")))?.0;
            (!text.is_empty()).then(|| (col, text.to_string()))
        }).collect()
    };
    let rows: Vec<_> = xml.split("<row ").skip(1).map(cells).collect();
    let head = rows.iter().find(|r| r.iter().any(|c| c.1 == "Margin")).unwrap_or_else(|| panic!("no Margin column: {rows:?}"));
    let row = rows.iter().find(|r| r.iter().any(|c| c.1 == what)).unwrap_or_else(|| panic!("no {what}: {rows:?}"));
    row.iter().filter_map(|(col, text)| Some((head.iter().find(|h| h.0 == *col)?.1.clone(), text.clone()))).collect()
}

/// Four points measured at P1 to P4 in cd/m2: 200, 180, 150, 160.
/// By hand:
///   point P3, >= 140:               150 holds, margin +10 cd/m2, 10 / 140 = 7.1429 %
///   whole field, >= 165:            the lowest is 150 at P3, margin -15 cd/m2, -15 / 165 = -9.0909 %
///   uniformity min/max >= 70 %, 4 points: 150 / 200 = 75 %, margin +5 (percent points), 5 / 70 = 7.1429 %
///   illuminance uniformity:         no illuminance was measured: Not checked
/// One requirement fails, so the exit code is 3.
const SPEC: &str = "# made up\nluminance, point P3, >= 140 cd/m2\nluminance, whole field, >= 165 cd/m2\nluminance uniformity, min/max, >= 70 %, 4 points\nilluminance uniformity, min/max, >= 70 %\n";
const MEAS: &str = "quantity,frequency,field,value,unit\nluminance,,P1,200,cd/m2\nluminance,,P2,180,cd/m2\nluminance,,P3,150,cd/m2\nluminance,,P4,160,cd/m2\n";

#[test]
fn the_command_line_the_page_and_the_workbook_give_brightness_and_its_uniformity() {
    let d = Dir::new("cli");
    let (s, m) = (d.file("spec.csv", SPEC), d.file("measured.csv", MEAS));
    let (h, x) = (d.0.join("r.html").to_string_lossy().into_owned(), d.0.join("r.xlsx").to_string_lossy().into_owned());
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(["check", &s, &m, "--to", &h, "--to", &x]).output().expect("run wavefront");
    let (code, out) = (o.status.code().unwrap(), String::from_utf8_lossy(&o.stdout).into_owned());
    assert_eq!(code, 3, "{out}{}", String::from_utf8_lossy(&o.stderr));
    let line = |what: &str| out.lines().find(|l| l.contains(what) && ["PASS", "FAIL", "Not checked"].iter().any(|w| l.starts_with(w))).unwrap_or_else(|| panic!("no {what} in:\n{out}")).to_string();
    let (point, whole, uni, not_checked) = (line("point P3"), line("whole field"), line("min/max, 4 points"), line("Illuminance uniformity"));
    assert!(point.starts_with("PASS") && point.contains("+10 cd/m² (+7.1 %)"), "{point}");
    assert!(whole.starts_with("FAIL") && whole.contains("P3") && whole.contains("-15 cd/m² (-9.1 %)"), "{whole}");
    assert!(uni.starts_with("PASS") && uni.contains("75") && uni.contains("min/max"), "{uni}");
    assert!(not_checked.starts_with("Not checked") && not_checked.contains("illuminance"), "{not_checked}");

    // the saved page
    let page = std::fs::read_to_string(&h).unwrap();
    let limits = page.split_once("<h2>Limits</h2>").expect("a Limits table").1.split_once("</table>").unwrap().0;
    let row = |what: &str| limits.split("<tr>").find(|r| r.contains(what)).unwrap_or_else(|| panic!("no {what}: {limits}")).to_string();
    let (a, b, c, e) = (row("point P3"), row("whole field"), row("Luminance uniformity"), row("Illuminance uniformity"));
    assert!(a.contains(">PASS<") && a.contains("+10 cd/m² (+7.1 %)"), "{a}");
    assert!(b.contains(">FAIL<") && b.contains("-15 cd/m² (-9.1 %)") && b.contains("P3"), "{b}");
    assert!(c.contains(">PASS<") && c.contains("+5.0 % (+7.1 %)"), "{c}");
    assert!(e.contains("Not checked") && !e.contains("%)"), "{e}");

    // the workbook
    let book = std::fs::read(&x).unwrap();
    let near = |row: &std::collections::BTreeMap<String, String>, col: &str, want: f64| {
        let got: f64 = row.get(col).unwrap_or_else(|| panic!("no {col}: {row:?}")).parse().unwrap();
        assert!((got - want).abs() < 1e-3, "{col}: {got}, by hand {want}");
    };
    let (a, b, c, e) = (limits_row(&book, "point P3"), limits_row(&book, "whole field"), limits_row(&book, "Luminance uniformity"), limits_row(&book, "Illuminance uniformity"));
    assert_eq!(a["Result"], "PASS");
    near(&a, "Margin", 10.);
    near(&a, "Margin (%)", 7.1429);
    assert_eq!(b["Result"], "FAIL");
    near(&b, "Margin", -15.);
    near(&b, "Margin (%)", -9.0909);
    assert_eq!(c["Result"], "PASS");
    near(&c, "Margin", 5.);
    near(&c, "Margin (%)", 7.1429);
    assert_eq!(e["Result"], "Not checked");
    assert!(!e.contains_key("Margin"), "{e:?}");
}

#[test]
fn the_json_names_the_decisive_point() {
    let d = Dir::new("json");
    let (s, m) = (d.file("spec.csv", "luminance, whole field, >= 165 cd/m2\n"), d.file("measured.csv", MEAS));
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(["check", &s, &m, "--json"]).output().expect("run wavefront");
    assert_eq!(o.status.code(), Some(3));
    let j: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    let r = &j["results"][0];
    assert_eq!(r["result"], "FAIL");
    assert_eq!(r["value"], 150.);
    assert!(r["found"].as_str().unwrap().contains("P3"), "{r}");
}

#[test]
fn a_refused_spec_line_gives_exit_code_2_with_its_number() {
    let d = Dir::new("refuse");
    let (s, m) = (d.file("spec.csv", "luminance, point P3, >= 140 cd/m2\nluminance uniformity, >= 70 %\n"), d.file("measured.csv", MEAS));
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(["check", &s, &m]).output().expect("run wavefront");
    assert_eq!(o.status.code(), Some(2));
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("line 2") && err.contains("min/max"), "{err}");
}

#[test]
fn all_held_brightness_exits_zero() {
    let d = Dir::new("pass");
    let (s, m) = (d.file("spec.csv", "luminance, point P3, >= 140 cd/m2\nluminance, whole field, >= 150 cd/m2\nluminance uniformity, min/max, >= 75 %\n"), d.file("measured.csv", MEAS));
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(["check", &s, &m]).output().expect("run wavefront");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stdout));
}

#[test]
fn only_not_checked_exits_five() {
    let d = Dir::new("five");
    let (s, m) = (d.file("spec.csv", "luminance, point P3, >= 140 cd/m2\nilluminance, whole field, >= 1 lx\n"), d.file("measured.csv", MEAS));
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(["check", &s, &m]).output().expect("run wavefront");
    assert_eq!(o.status.code(), Some(5), "{}", String::from_utf8_lossy(&o.stdout));
}

// ---------------------------------------------------------------- the words and the example

#[test]
fn the_help_explains_brightness_the_definition_and_how_points_are_named() {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).arg("--help").output().unwrap();
    let h = String::from_utf8_lossy(&o.stdout);
    for word in ["luminance", "illuminance", "cd/m2", "lux", "uniformity, min/max", "whole field", "P1", "points", "never converted"] {
        assert!(h.contains(word), "the help does not say {word:?}");
    }
}

#[test]
fn the_example_files_run_and_say_they_are_made_up() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("example");
    let (spec, meas) = (dir.join("brightness-spec.csv"), dir.join("brightness-measured.csv"));
    for f in [&spec, &meas] {
        let t = std::fs::read_to_string(f).unwrap();
        assert!(t.contains("Made-up example numbers. Not a real product."), "{}", f.display());
    }
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(["check", spec.to_str().unwrap(), meas.to_str().unwrap()]).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(3), "{out}");
    for word in ["PASS", "FAIL", "Not checked", "min/max"] {
        assert!(out.contains(word), "{word}: {out}");
    }
}
