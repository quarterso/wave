//! The table of a logic analyser says in its first column which unit its time has. Expected values come from the SI
//! prefixes alone: 1 ms = 1e-3 s, 1 us = 1e-6 s, 1 ns = 1e-9 s (BIPM SI brochure, table 7,
//! https://www.bipm.org/en/publications/si-brochure).

use quarter_wave::Waves;

/// The moment of a change of the first wire, in seconds.
fn when(w: &Waves, change: usize) -> f64 {
    w.tracks[0].times[change] as f64 * w.step
}

#[test]
fn a_time_in_milliseconds_is_not_read_as_seconds() {
    let w = Waves::table("Time [ms],D0\n0,0\n1,1\n2,0\n").unwrap();
    assert!((when(&w, 1) - 1e-3).abs() < 1e-9, "the wire rises after 1 ms, read as {} s", when(&w, 1));
    assert!((w.end as f64 * w.step - 2e-3).abs() < 1e-9, "the capture is 2 ms long, read as {} s", w.end as f64 * w.step);
}

#[test]
fn microseconds_and_nanoseconds_too() {
    let w = Waves::table("Time [us],D0\n0,0\n250,1\n500,0\n").unwrap();
    assert!((when(&w, 1) - 250e-6).abs() < 1e-12, "{}", when(&w, 1));
    let w = Waves::table("time (ns),D0\n0,0\n40,1\n80,0\n").unwrap();
    assert!((when(&w, 1) - 40e-9).abs() < 1e-15, "{}", when(&w, 1));
    // Written with the Greek letter, and without a gap before the bracket.
    let w = Waves::table("Time[µs],D0\n0,0\n250,1\n500,0\n").unwrap();
    assert!((when(&w, 1) - 250e-6).abs() < 1e-12, "{}", when(&w, 1));
}

#[test]
fn seconds_stay_seconds() {
    let w = Waves::table("Time [s],SCL\n0.000000000,1\n0.000010500,0\n0.000013000,1\n").unwrap();
    assert!((when(&w, 1) - 10.5e-6).abs() < 1e-9);
    let w = Waves::table("t,a\n0,1\n0.5,0\n1,1\n").unwrap();
    assert!((when(&w, 1) - 0.5).abs() < 1e-6);
}

#[test]
fn a_unit_that_is_not_known_is_refused_and_not_guessed() {
    assert!(Waves::table("Time [samples],D0\n0,0\n1,1\n2,0\n").is_err());
}
