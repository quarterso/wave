//! Review of aperture/icon: relative illumination exactly at its limit fails when the two sides use different units.
//!
//! A measured 0.29 fraction becomes 0.29 * 100 = 28.999999999999996 %, held against ">= 29 %" with a plain >=, so a
//! value equal to the limit FAILs. The same with the curve: ">= 0.57 fraction" against a measured 57 %.

use quarter_report::Answer;

const HEAD: &str = "quantity,frequency,field,value,unit\n";

fn answer(spec: &str, rows: &str) -> Answer {
    let r = wavefront::check("spec.csv", spec, "measured.csv", &format!("{HEAD}{rows}")).unwrap();
    assert_eq!(r.verdicts.len(), 1);
    r.verdicts[0].answer.clone()
}

#[test]
fn a_point_measured_as_a_fraction_equal_to_the_limit_holds() {
    let a = answer("relative illumination, field 1.0, >= 29 %\n", "relative illumination,,1.0,0.29,fraction\n");
    assert!(matches!(a, Answer::Held), "0.29 fraction is 29 %, equal to the limit: {a:?}");
}

#[test]
fn a_curve_with_a_fraction_limit_equal_to_the_lowest_point_holds() {
    let a = answer("relative illumination, fields 0 .. 1.0, >= 0.57 fraction\n", "relative illumination,,0,100,%\nrelative illumination,,1.0,57,%\n");
    assert!(matches!(a, Answer::Held), "57 % against 0.57 fraction: {a:?}");
}
