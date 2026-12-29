//! A capture that ends in the middle of a byte. A serial byte is a start bit that is low, eight bits with the lowest
//! first and a stop bit that is high. With bits of 100 steps and a start at step 1000, the stop bit runs from 1900 to
//! 2000, so a file that ends at 1300 holds the start and the first two bits or so, and no more.

use quarter_wave::Track;
use quarter_wave::decode::{Parity, Word, uart};

fn line(levels: &[(u64, u64)]) -> Track {
    let mut t = Track::new(1);
    levels.iter().for_each(|(at, v)| t.push_number(*at, *v));
    t
}

fn read(t: &Track, end: u64) -> Vec<Word> {
    uart(t, 100., 8, Parity::None, false, end)
}

fn whole(w: &[Word]) -> Vec<u32> {
    w.iter().filter(|w| w.wrong.is_none()).map(|w| w.value).collect()
}

/// 0x07 is being sent: low for the start, then high, and the file ends at 1300.
#[test]
fn a_byte_that_the_capture_cuts_off_is_not_a_byte() {
    let w = read(&line(&[(0, 1), (1000, 0), (1100, 1)]), 1300);
    assert_eq!(whole(&w), Vec::<u32>::new(), "{w:?}");
    assert_eq!(w.iter().map(|w| (w.wrong, w.to)).collect::<Vec<_>>(), [(Some("the capture ends before the byte does"), 1300)]);
    // Only the bits that were captured are in it: 1 and 1.
    assert_eq!(w[0].value, 3);
}

/// A whole 'A' (0x41) first, then the cut one.
#[test]
fn the_bytes_before_the_cut_one_stay() {
    let t = line(&[(0, 1), (100, 0), (200, 1), (300, 0), (800, 1), (900, 0), (1000, 1), (2000, 0), (2100, 1)]);
    // 100 start, 200 bit 0 = 1, 300 bits 1 to 5 = 0, 800 bit 6 = 1, 900 bit 7 = 0, 1000 stop.
    let w = read(&t, 2300);
    assert_eq!(whole(&w), [0x41], "{w:?}");
    assert_eq!(w.len(), 2, "{w:?}");
    assert_eq!(w[1].wrong, Some("the capture ends before the byte does"));
}

/// A table of changes ends with its last change. After a byte whose highest bit is 0 that is the rise into the stop
/// bit, and the byte is whole. A capture that goes on after the last change holds 0xff whole too.
#[test]
fn a_byte_whose_stop_bit_was_reached_is_whole() {
    let a = line(&[(0, 1), (100, 0), (200, 1), (300, 0), (800, 1), (900, 0), (1000, 1)]);
    assert_eq!(whole(&read(&a, 1000)), [0x41]);
    let ff = line(&[(0, 1), (1000, 0), (1100, 1)]);
    assert_eq!(whole(&read(&ff, 2000)), [0xff]);
    assert_eq!(whole(&read(&ff, 1950)), [0xff]);
}
