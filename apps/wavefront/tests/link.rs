//! Row 91 (round 4): `wave link length 10 km, loss per km 0.25 dB/km, ...`, a fibre link power budget. Made-up numbers.
//! By hand (binary-exact): 10 km x 0.25 dB/km = 2.5 dB; 2 connectors x 0.5 dB = 1.0 dB; 8 splices x 0.125 dB = 1.0 dB; total 4.5 dB.
//! Transmit 0 dBm, receiver -10.5 dBm: budget 10.5 dB, margin 10.5 - 4.5 = 6.0 dB. Another: 12 km x 0.35 = 4.2, 4 x 0.5 = 2.0,
//! 6 x 0.1 = 0.6, total 6.8 dB; -3 dBm to -28 dBm is 25 dB, margin 18.2 dB.

mod common;
use common::{wavefront, Run};

const LINK: &str = "length 10 km, loss per km 0.25 dB/km, connectors 2, connector loss 0.5 dB, splices 8, splice loss 0.125 dB, transmit power 0 dBm, receiver sensitivity -10.5 dBm";

fn go(line: &str) -> Run {
    wavefront(&["link", line])
}

#[test]
fn the_budget_adds_fibre_connectors_and_splices_and_the_margin_is_judged() {
    let r = go(&format!("{LINK}, margin >= 6 dB"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for (what, has) in [("fibre loss", "10 km x 0.25 dB/km = 2.50 dB"), ("connector loss", "2 x 0.5 dB = 1.00 dB"), ("splice loss", "8 x 0.125 dB = 1.00 dB"), ("total loss", "4.50 dB"), ("power budget", "0 dBm - -10.5 dBm = 10.50 dB"), ("received power", "-4.50 dBm")] {
        let l = r.line(&format!("INFO {what}"));
        assert!(l.contains(has), "{l}");
    }
    // The margin 6.0 is at its limit of 6: it holds. A hair above fails.
    let m = r.line("margin >= 6 dB");
    assert!(m.starts_with("PASS ") && m.contains("6.00 dB (margin 0.00 dB)"), "{m}");
    let r = go(&format!("{LINK}, margin >= 6.01 dB"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("margin >= 6.01 dB").contains("(margin -0.01 dB)"), "{}", r.out);
    // Another link, in decimals.
    let r = go("length 12 km, loss per km 0.35 dB/km, connectors 4, connector loss 0.5 dB, splices 6, splice loss 0.1 dB, transmit power -3 dBm, receiver sensitivity -28 dBm, margin >= 3 dB");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO total loss").contains("6.80 dB") && r.line("margin >= 3 dB").contains("18.20 dB"), "{}", r.out);
    // Metres, and the wavelength in the note.
    let r = go("length 800 m, loss per km 0.5 dB/km, connectors 0, splices 0, transmit power 0 dBm, receiver sensitivity -20 dBm, wavelength 1310 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO fibre loss").contains("0.8 km x 0.5 dB/km = 0.40 dB") && r.out.contains("for the wavelength that was typed"), "{}", r.out);
}

#[test]
fn with_no_margin_asked_the_link_must_close_and_a_negative_margin_fails() {
    let r = go(LINK);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("margin >= 0 dB").contains("no margin was asked for"), "{}", r.out);
    // Receiver at -3 dBm: budget 3 dB, margin 3 - 4.5 = -1.5 dB.
    let r = go(&LINK.replace("-10.5 dBm", "-3 dBm"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("margin >= 0 dB").starts_with("FAIL ") && r.line("margin >= 0 dB").contains("-1.50 dB"), "{}", r.out);
}

#[test]
fn an_item_left_blank_is_not_zero() {
    for (cut, why) in [
        ("splices 8, ", "link needs splices: nothing is filled in"),
        ("connectors 2, ", "link needs connectors"),
        ("length 10 km, ", "link needs length"),
        ("loss per km 0.25 dB/km, ", "link needs loss per km"),
        ("transmit power 0 dBm, ", "link needs transmit power"),
        ("receiver sensitivity -10.5 dBm", "link needs receiver sensitivity"),
        ("splice loss 0.125 dB, ", "link needs splice loss"),
        ("connector loss 0.5 dB, ", "link needs connector loss"),
    ] {
        let r = go(&LINK.replace(cut, ""));
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "without {cut:?}: {} {}", r.code, r.err);
    }
    // A zero that was typed is a zero. With no splices a splice loss is not needed, and with none typed it counts as 0 x nothing.
    let r = go("length 10 km, loss per km 0.25 dB/km, connectors 0, splices 0, transmit power 0 dBm, receiver sensitivity -10.5 dBm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO total loss").contains("2.50 dB"), "{}", r.out);
}

#[test]
fn units_signs_and_repeats_are_refused() {
    for (line, why) in [
        (LINK.replace("10 km", "10 mi"), "length is in km or m"),
        (LINK.replace("10 km", "0 km"), "above 0"),
        (LINK.replace("0.25 dB/km", "0.25 dB"), "loss per km is in db/km"),
        (LINK.replace("0.25 dB/km", "-0.25 dB/km"), "negative loss would be a gain"),
        (LINK.replace("connectors 2", "connectors 2.5"), "whole number"),
        (LINK.replace("connectors 2", "connectors 2 pcs"), "whole number"),
        (LINK.replace("0 dBm", "1 mW"), "is in dBm"),
        (LINK.replace("0.5 dB,", "0.5 dBm,"), "connector loss is in db"),
        (format!("{LINK}, length 5 km"), "given twice"),
        (format!("{LINK}, colour 5"), "is not an input of link"),
        (format!("{LINK}, margin <= 6 dB"), "only limit of a link"),
        (format!("{LINK}, margin >= -1 dB"), "0 dB or more"),
        (format!("{LINK}, banana"), "should read"),
    ] {
        let r = go(&line);
        assert!(r.code == 2 && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
}

#[test]
fn a_margin_that_meets_its_limit_is_not_failed_by_rounding() {
    // 3 x 0.1 is 0.30000000000000004 to a computer. By hand: 3.3 - 0.3 = 3 dB, and 0.3 - 0.3 = 0 dB.
    let l = |rx: &str, m: &str| go(&format!("length 3 km, loss per km 0.1 dB/km, connectors 0, splices 0, transmit power 0 dBm, receiver sensitivity {rx} dBm{m}")).code;
    assert_eq!(l("-3.3", ", margin >= 3 dB"), 0);
    assert_eq!(l("-0.3", ""), 0);
    assert_eq!(l("-3.3", ", margin >= 3.001 dB"), 3);
}

#[test]
fn a_second_margin_is_refused_and_not_silently_the_only_one() {
    let r = go(&format!("{LINK}, margin >= 30 dB, margin >= 0 dB"));
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.out.is_empty() && r.err.contains("margin is given twice"), "{}", r.err);
}
