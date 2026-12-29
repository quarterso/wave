//! A dump that was cut off in the middle of a word. The names of two signals in a dump may begin alike ("a" and
//! "ab" are both allowed by IEEE 1364, 18.2.1: any printable characters), so half a word can be a whole other one.

use quarter_wave::{HIGH, LOW, Waves};

const FILE: &str = "$timescale 1ns $end\n$scope module tb $end\n$var wire 1 a one $end\n$var wire 1 ab two $end\n$var wire 4 abc bus $end\n$upscope $end\n$enddefinitions $end\n#0\n0a\n0ab\nb0000 abc\n#5\n1ab\n";

fn level(w: &Waves, signal: usize, at: u64) -> Option<u8> {
    let t = w.track(signal);
    t.at(at).map(|i| t.bit(i, 0))
}

#[test]
fn the_whole_file_reads_clean() {
    let w = Waves::vcd(FILE.as_bytes()).unwrap();
    assert_eq!((level(&w, 0, 5), level(&w, 1, 5), w.doubt.clone()), (Some(LOW), Some(HIGH), None));
}

#[test]
fn half_a_name_does_not_set_another_signal() {
    // The last two bytes are missing: "1ab\n" became "1a".
    let w = Waves::vcd(&FILE.as_bytes()[..FILE.len() - 2]).unwrap();
    assert_eq!(level(&w, 0, 5), Some(LOW), "signal one never changed in the whole file");
    assert!(w.doubt.is_some(), "that the end is missing has to be said");
}

#[test]
fn half_a_name_after_a_bus_value_does_not_set_another_signal() {
    let file = format!("{FILE}#9\nb1110 abc\n");
    // "b1110 abc\n" became "b1110 ab": the value of the bus must not land on signal two, and not on one.
    let w = Waves::vcd(&file.as_bytes()[..file.len() - 2]).unwrap();
    assert_eq!((level(&w, 0, 9), level(&w, 1, 9)), (Some(LOW), Some(HIGH)));
    assert!(w.doubt.is_some());
}

#[test]
fn half_a_time_is_not_the_end_of_the_run() {
    let file = format!("{FILE}#1500\n0ab\n");
    // "#1500\n0ab\n" became "#15": the run did not reach step 15 with anything known about it.
    let w = Waves::vcd(&file.as_bytes()[..file.len() - 7]).unwrap();
    assert_eq!(w.end, 5);
    assert!(w.doubt.is_some());
}
