//! Rows of a table that cannot be placed in time: a time that goes back, a time that is no number. Every lookup
//! halves the list of moments, so that list has to rise; and a row that is left out has to be said.

use quarter_wave::{HIGH, LOW, Waves};

#[test]
fn a_time_that_goes_back_ends_the_table_and_is_said() {
    // Two captures in one file: the second begins again at 0.
    let w = Waves::table("t,a\n0,0\n1,1\n2,0\n3,1\n0,0\n1,0\n2,0\n3,0\n").unwrap();
    let t = &w.tracks[0];
    assert!(t.times.windows(2).all(|p| p[0] < p[1]), "the moments must rise: {:?}", t.times);
    let level = |s: f64| t.at((s / w.step).round() as u64).map(|i| t.bit(i, 0));
    assert_eq!((level(0.5), level(1.5), level(2.5), level(3.5)), (Some(LOW), Some(HIGH), Some(LOW), Some(HIGH)));
    assert!(w.doubt.is_some(), "that rows were left out has to be said");
}

#[test]
fn a_row_without_a_time_is_said() {
    let w = Waves::table("t,a\n0,0\n1,1\noops,0\n3,1\n").unwrap();
    assert!(w.doubt.is_some(), "a row was left out without a word");
    let w = Waves::table("t,a\n0,0\n1,1\n2,0\n").unwrap();
    assert_eq!(w.doubt, None);
}

#[test]
fn a_time_without_end_is_no_time() {
    // "inf" and "nan" are numbers to the parser, but no moment.
    let w = Waves::table("t,a\n0,0\n1,1\ninf,0\n").unwrap();
    assert!(w.step.is_finite() && w.step > 0., "step {}", w.step);
    assert!((w.end as f64 * w.step - 1.).abs() < 1e-6, "the capture is 1 s long, read as {}", w.end as f64 * w.step);
    assert!(w.doubt.is_some());
    assert!(Waves::table("t,a\nnan,0\n1,1\n2,0\n").is_ok_and(|w| w.step.is_finite() && w.doubt.is_some()));
}
