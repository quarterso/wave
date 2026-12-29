//! Moments far from zero: a dump whose time is the nanoseconds since 1970 (60 years of 3.156e16 ns are 1.9e18 in
//! 2030, and 2^64 is 1.8e19) has one gap that long, from the first values at step 0 to the first change. Expected values: a clock that rises
//! every 10 steps of 1 ns rises 1 / (10 * 1e-9 s) = 1e8 times a second; a line with bits of 1000 steps of 1 ns
//! speaks 1 / (1000 * 1e-9 s) = 1e6 bits a second.

use quarter_wave::Track;
use quarter_wave::decode::{Parity, bit_length, uart};

const EPOCH: u64 = 1_900_000_000_000_000_000;

#[test]
fn a_clock_that_begins_late_still_has_its_beat() {
    let mut t = Track::new(1);
    t.push_number(0, 1);
    for k in 0..40u64 {
        t.push_number(EPOCH + 5 * k, k & 1);
    }
    let beat = t.beat(1e-9).expect("nineteen of twenty gaps are alike, so it is a clock");
    assert!((beat / 1e8 - 1.).abs() < 1e-9, "{beat}");
}

#[test]
fn a_line_that_begins_late_still_has_its_speed() {
    let mut t = Track::new(1);
    t.push_number(0, 1);
    // 0x55 with a start and a stop is ten bits that take turns; then two bits of rest.
    for byte in 0..8u64 {
        for bit in 0..10u64 {
            t.push_number(EPOCH + (byte * 12 + bit) * 1000, bit & 1);
        }
    }
    let bit = bit_length(&t, 1e-9).expect("there are pulses enough");
    assert!((bit - 1000.).abs() < 1., "{bit}");
}

/// A serial line as every UART frames it: a start bit that is low, eight bits with the lowest first, a stop bit that
/// is high (for one, the data sheet of the PC16550D, https://www.ti.com/lit/ds/symlink/pc16550d.pdf).
#[test]
fn bytes_far_from_step_0_are_the_bytes_that_were_sent() {
    let mut t = Track::new(1);
    t.push_number(0, 1);
    let mut at = EPOCH + 7;
    for byte in *b"Hi" {
        let bits = (0..10).map(|k| match k { 0 => 0, 9 => 1, k => u64::from(byte >> (k - 1) & 1) });
        for b in bits {
            t.push_number(at, b);
            at += 100;
        }
    }
    let said = uart(&t, 100., 8, Parity::None, false, *t.times.last().unwrap());
    assert_eq!(said.iter().map(|w| (w.value, w.wrong)).collect::<Vec<_>>(), [(0x48, None), (0x69, None)]);
}
