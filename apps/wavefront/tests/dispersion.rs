//! Row 92 (round 5): `wave dispersion chromatic dispersion .., source width .., modal .., length .., bit rate .., allowed fraction ..`.
//! Made-up links, by hand:
//! 1. D 17 ps/(nm km), source 0.1 nm, signal 0.08 nm, 10 km: width sqrt(0.01 + 0.0064) = 0.128062 nm, chromatic 17 x 10 x 0.128062 =
//!    21.771 ps. At 10 Gb/s the bit is 100 ps, 0.25 of it is 25 ps: PASS, margin 3.229 ps. Longest length 25 / (17 x 0.128062) =
//!    11.48 km. Highest bit rate 11.028 Gb/s: the signal is then 0.08 x 1.1028 = 0.088222 nm wide, the width 0.133353 nm, the term
//!    22.670 ps, and 0.25 of the bit of 90.68 ps is 22.670 ps too.
//! 2. Modal only: BLP 500 MHz km, 2 km: 0.44 x 2 / 500e6 = 1.76 ns. At 1 Gb/s, 0.7 of 1000 ps is 700 ps: FAIL by 1060 ps. Longest
//!    length 700 / 880 ps per km = 0.795 km = 0.80 km; highest bit rate 0.7 / 1.76 ns = 397.727 Mb/s.
//! 3. Source 0.1 and signal 0.075 nm: width 0.125 nm. Chromatic 15 x 0.125 x 16 = 30 ps, PMD 10 x sqrt(16) = 40 ps, total sqrt(30^2 + 40^2) = 50 ps. At 10 Gb/s and 0.5, the allowed
//!    time is 50 ps: it holds at its limit; 0.49 allows 49 ps and fails by 1. Longest length at 0.5: 16 km; at 0.25 (25 ps): 5.27 km, for
//!    1.875 x 5.2726 = 9.886 ps and 10 x sqrt(5.2726) = 22.96 ps give sqrt(97.74 + 527.3) = 25.0 ps.
//! 4. PMD alone, 1 ps/sqrt(km), 25 km: 5 ps; allowed 0.1 of 100 ps = 10 ps; longest length 10^2 / 1 = 100 km.

mod common;
use common::{wavefront, Run};

fn go(line: &str) -> Run {
    wavefront(&["dispersion", line])
}

const ONE: &str = "chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 0.08 nm, modal none, length 10 km, bit rate 10 Gb/s";
const THREE: &str = "chromatic dispersion 15 ps/(nm km), source width 0.1 nm, signal bandwidth 0.075 nm, modal none, pmd 10 ps/sqrt(km), length 16 km, bit rate 10 Gb/s";

#[test]
fn a_chromatic_link_holds_and_gives_its_longest_length_and_highest_rate() {
    let r = go(&format!("{ONE}, allowed fraction 0.25"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO chromatic term").contains("21.771 ps (|D| x L x width = 17 x 10 km x 0.128062 nm, the root sum square of the source 0.1 nm and the signal 0.08 nm)"), "{}", r.out);
    assert!(r.line("INFO total").contains("21.771 ps (root sum square) for 10 km"), "{}", r.out);
    let l = r.line("dispersion <= 0.25 of the bit period at 10.000 Gb/s");
    assert!(l.starts_with("PASS ") && l.contains("21.771 ps against 25.000 ps allowed (margin 3.229 ps)"), "{l}");
    assert!(r.line("INFO longest length").contains("11.48 km at 10.000 Gb/s") && r.line("INFO longest length").contains("the total is then 25.000 ps"), "{}", r.out);
    assert!(r.line("INFO highest bit rate").contains("11.028 Gb/s for 10 km"), "{}", r.out);
    // 0.15 of the bit period is 15 ps: fails by 6.771 ps.
    let r = go(&format!("{ONE}, allowed fraction 0.15"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("dispersion <=").starts_with("FAIL ") && r.line("dispersion <=").contains("(margin -6.771 ps)"), "{}", r.out);
    // Only the rate: the longest length. The sign of D does not count; other units.
    let r = go("chromatic dispersion -17 ps/nm.km, source width 100 pm, signal bandwidth 80 pm, modal none, bit rate 10 Gb/s, allowed fraction 25 %");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("INFO longest length").contains("11.48 km"), "{}", r.out);
    // Length in m.
    let r = go(&format!("{}, allowed fraction 0.25", ONE.replace("10 km", "10000 m")));
    assert!(r.line("INFO total").contains("for 10 km"), "{}", r.out);
}

#[test]
fn a_narrow_laser_is_limited_by_the_bandwidth_of_its_own_signal() {
    // By hand, 1000 km at 10 Gb/s from a 0.0001 nm laser: the source alone gives 17 x 1000 x 0.0001 = 1.7 ps, which passed 25 ps with a
    // reach of 14706 km. The signal is about 0.08 nm wide: 17 x 1000 x 0.08 = 1360 ps, and the reach is 25 / (17 x 0.08) = 18.38 km.
    let far = "chromatic dispersion 17 ps/(nm km), source width 0.0001 nm, modal none, length 1000 km, bit rate 10 Gb/s, allowed fraction 0.25";
    let r = go(&format!("{far}, signal bandwidth 0.08 nm"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("dispersion <=").starts_with("FAIL ") && r.line("INFO longest length").contains("18.38 km"), "{}", r.out);
    // Without the signal bandwidth nothing passes, and the reach and the rate are only said to lie under a number.
    let r = go(far);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(!r.out.contains("PASS ") && r.line("dispersion <=").contains("the signal bandwidth was not typed"), "{}", r.out);
    let r = go("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 10 km, allowed fraction 0.25");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked highest bit rate").contains("under 14.706 Gb/s"), "{}", r.out);
    let r = go("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, bit rate 10 Gb/s, allowed fraction 0.25");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked longest length").contains("under 14.71 km"), "{}", r.out);
    // A source that is too wide by itself fails all the same: 17 ps against 15.
    let r = go("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 10 km, bit rate 10 Gb/s, allowed fraction 0.15");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("dispersion <=").contains("(margin -2.000 ps)"), "{}", r.out);
    // At the zero of the dispersion no width counts.
    assert_eq!(go("chromatic dispersion 0 ps/(nm km), source width 0.1 nm, modal none, pmd 1 ps/sqrt(km), length 25 km, bit rate 10 Gb/s, allowed fraction 0.1").code, 0);
}

#[test]
fn modal_and_pmd_are_added_by_root_sum_square() {
    let r = go("chromatic none, bandwidth length product 500 MHz km, length 2 km, bit rate 1 Gb/s, allowed fraction 0.7");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("INFO modal term").contains("1.760 ns (0.44 x 2 km / 500 MHz km)"), "{}", r.out);
    assert!(r.line("dispersion <=").contains("1.760 ns against 700.000 ps allowed (margin -1060.000 ps)"), "{}", r.out);
    assert!(r.line("INFO longest length").contains("0.80 km"), "{}", r.out);
    assert!(r.line("INFO highest bit rate").contains("397.727 Mb/s for 2 km"), "{}", r.out);
    assert_eq!(go("chromatic none, bandwidth length product 0.5 GHz km, length 2 km, bit rate 1 Gb/s, allowed fraction 0.7").code, 3);
    // 30 ps and 40 ps are 50 ps; it holds at its limit (0.5 of 100 ps); 0.49 fails by 1 ps.
    let r = go(&format!("{THREE}, allowed fraction 0.5"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO chromatic term").contains("30.000 ps") && r.line("INFO pmd term").contains("40.000 ps (10 ps/sqrt(km) x sqrt(16 km))"), "{}", r.out);
    assert!(r.line("INFO total").contains("50.000 ps"), "{}", r.out);
    assert!(r.line("dispersion <=").contains("(margin 0.000 ps)"), "{}", r.out);
    assert!(r.line("INFO longest length").contains("16.00 km") && r.line("INFO highest bit rate").contains("10.000 Gb/s"), "{}", r.out);
    let r = go(&format!("{THREE}, allowed fraction 0.49"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("dispersion <=").contains("(margin -1.000 ps)"), "{}", r.out);
    let r = go(&format!("{THREE}, allowed fraction 0.25"));
    assert!(r.line("INFO longest length").contains("5.27 km") && r.line("INFO longest length").contains("the total is then 25.000 ps"), "{}", r.out);
    // PMD alone, and all three at once: modal 0.44 x 16 / 200e9 = 35.2 ps, total sqrt(30^2 + 40^2 + 35.2^2) = 61.2 ps, over 50.
    let r = go("chromatic none, modal none, pmd 1 ps/sqrt(km), length 25 km, bit rate 10 Gb/s, allowed fraction 0.1");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("INFO total").contains("5.000 ps") && r.line("INFO longest length").contains("100.00 km"), "{}", r.out);
    assert_eq!(go(&format!("{}, allowed fraction 0.5", THREE.replace("modal none", "bandwidth length product 200 GHz km"))).code, 3);
}

#[test]
fn the_allowed_fraction_is_never_assumed() {
    let r = go(ONE);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("no allowed fraction was typed: it is never assumed"), "{}", r.out);
    assert!(r.line("INFO total").contains("21.771 ps"), "{}", r.out);
    let r = go("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, bit rate 10 Gb/s");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("longest length").contains("no allowed fraction"), "{}", r.out);
}

#[test]
fn a_term_left_out_a_bad_unit_or_a_bad_number_is_refused() {
    for (line, why) in [
        ("modal none, length 10 km, bit rate 10 Gb/s, allowed fraction 0.25", "needs the chromatic term"),
        ("chromatic none, length 10 km, bit rate 10 Gb/s, allowed fraction 0.25", "needs the modal term"),
        ("chromatic none, modal none, length 10 km, bit rate 10 Gb/s, allowed fraction 0.25", "no dispersion term was typed"),
        ("chromatic dispersion 17 ps/(nm km), modal none, length 10 km, allowed fraction 0.25", "needs both"),
        ("source width 0.1 nm, chromatic none, modal none, pmd 1 ps/sqrt(km), length 1 km", "needs both"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, chromatic none, modal none, length 1 km", "also said to be none"),
        ("chromatic none, modal none, pmd 1 ps/sqrt(km), allowed fraction 0.25", "a length, a bit rate or both"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 1 km, length 2 km", "given twice"),
        ("chromatic dispersion 17 ps/km, source width 0.1 nm, modal none, length 1 km", "ps/(nm km)"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 GHz, modal none, length 1 km", "nm or pm"),
        ("chromatic dispersion 17 ps/(nm km), source width -0.1 nm, modal none, length 1 km", "0 or more"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 0 nm, modal none, length 1 km, bit rate 1 Gb/s", "above 0, in nm or pm"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 10 GHz, modal none, length 1 km, bit rate 1 Gb/s", "above 0, in nm or pm"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 0.08 nm, modal none, length 1 km", "type the bit rate too"),
        ("chromatic none, signal bandwidth 0.08 nm, modal none, pmd 1 ps/sqrt(km), length 1 km, bit rate 1 Gb/s", "goes with the chromatic term"),
        ("chromatic none, bandwidth length product 500 MHz/km, length 1 km", "not MHz/km"),
        ("chromatic none, bandwidth length product 0 MHz km, length 1 km", "above 0"),
        ("chromatic none, modal none, pmd 1 ps/km, length 1 km", "ps/sqrt(km)"),
        ("chromatic none, modal none, pmd -1 ps/sqrt(km), length 1 km", "0 or more"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 0 km", "above 0, in km or m"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 1 mi", "above 0, in km or m"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 1 km, bit rate 10 GHz, allowed fraction 0.25", "Gb/s, Mb/s or kb/s"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 1 km, allowed fraction 0", "above 0 and at most 1"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 1 km, allowed fraction 1.5", "above 0 and at most 1"),
        ("chromatic dispersion nan ps/(nm km), source width 0.1 nm, modal none, length 1 km", "should read"),
        ("chromatic dispersion 17 ps/(nm km), source width 0.1 nm, modal none, length 1 km, colour red", "is not an input"),
    ] {
        let r = go(line);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
    // A number too large to work out is said, not passed.
    let r = go("chromatic dispersion 1e200 ps/(nm km), source width 1e200 nm, modal none, length 1 km, bit rate 1 Gb/s, allowed fraction 0.5");
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("too large"), "{}", r.err);
}
