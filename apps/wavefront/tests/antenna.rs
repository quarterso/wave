//! Row 25 (round 4): `wave antenna FILE.s1p, return loss >= 10 dB, band 2.4 .. 2.5 GHz`, from a Touchstone file to the
//! words and the exit code. All numbers are made-up files with values worked by hand; no file from an instrument was used.
//!
//! By hand: |S11| 0.2 is 20 log10 5 = 13.9794 dB and VSWR 1.2 / 0.8 = 1.5. |S11| 0.1 is 20 dB, VSWR 1.1 / 0.9 = 1.2222.
//! |S11| 0.5 is 6.0206 dB and VSWR 1.5 / 0.5 = 3 exactly. 0.3 + 0.4j has |S11| 0.5 (3-4-5).

mod common;
use common::{wavefront, Dir};

const MA: &str = "! made up, MA\n# GHz S MA R 50\n2.0 0.5 -10\n2.2 0.2 -30\n2.28 0.2 -35\n2.35 0.2 -40\n2.4 0.2 -50\n2.425 0.1 -70\n2.45 0.1 -90\n2.475 0.1 -100\n2.5 0.2 -120\n2.6 0.2 -150\n3.0 0.5 -170\n";

fn go(d: &Dir, name: &str, text: &str, spec: &str) -> common::Run {
    let f = d.file(name, text);
    wavefront(&["antenna", &f, spec])
}

#[test]
fn return_loss_over_a_band_passes_fails_and_names_the_worst_point() {
    let d = Dir::new("ant1");
    let r = go(&d, "a.s1p", MA, "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("return loss >=");
    assert!(l.starts_with("PASS ") && l.contains("worst 13.98 dB at 2.4 GHz") && l.contains("margin 3.98 dB") && l.contains("all 5 points"), "{l}");
    // 15 dB: the points at 2.4 and 2.5 GHz have 13.98 dB, which is 1.02 dB short.
    let r = go(&d, "b.s1p", MA, "return loss >= 15 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 3, "{}", r.out);
    let l = r.line("return loss >=");
    assert!(l.starts_with("FAIL ") && l.contains("worst 13.98 dB at 2.4 GHz") && l.contains("1.02 beyond") && l.contains("2 of 5 points"), "{l}");
    // The same words typed as separate arguments.
    let f = d.file("c.s1p", MA);
    let r = wavefront(&["antenna", &f, "return loss >= 10 dB,", "band 2.4 .. 2.5 GHz"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave antenna: c.s1p (1 port, 11 points from 2 GHz to 3 GHz, S11 as MA, reference 50 ohm)"), "{}", r.out);
}

#[test]
fn vswr_against_a_mask_and_a_value_at_its_limit() {
    let d = Dir::new("ant2");
    let r = go(&d, "a.s1p", MA, "vswr <= 2, band 2.2 .. 2.6 GHz");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("vswr <=");
    assert!(l.contains("worst 1.500 at 2.2 GHz") && l.contains("margin 0.500") && l.contains("all 9 points"), "{l}");
    let r = go(&d, "b.s1p", MA, "vswr <= 1.4, band 2.2 .. 2.6 GHz");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("vswr <=").contains("0.10 beyond"), "{}", r.out);
    // |S11| 0.5 is VSWR 3 exactly: at its limit it holds, a hair under it fails.
    let two = "# GHz S MA R 50\n2.4 0.5 0\n2.425 0.5 0\n2.45 0.5 0\n2.475 0.5 0\n2.5 0.5 0\n";
    assert_eq!(go(&d, "c.s1p", two, "vswr <= 3, band 2.4 .. 2.5 GHz").code, 0);
    assert_eq!(go(&d, "d.s1p", two, "vswr <= 2.999, band 2.4 .. 2.5 GHz").code, 3);
    // A mask: one line for each limit, in a file. One holds, one fails: 3.
    let m = d.file("mask.txt", "# mask\nreturn loss >= 10 dB, band 2.4 .. 2.5 GHz\nvswr <= 1.4, band 2.2 .. 2.6 GHz\n");
    let f = d.file("e.s1p", MA);
    let r = wavefront(&["antenna", &f, &m]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.lines().any(|l| l.starts_with("PASS return loss")) && r.out.lines().any(|l| l.starts_with("FAIL vswr")), "{}", r.out);
}

#[test]
fn the_three_formats_the_units_and_a_value_exactly_at_its_limit() {
    let d = Dir::new("ant3");
    // DB: -10 dB is a return loss of exactly 10 dB.
    let db = "# GHz S DB R 50\n2.4 -10 0\n2.425 -10 0\n2.45 -10 0\n2.475 -10 0\n2.5 -10 0\n";
    assert_eq!(go(&d, "a.s1p", db, "return loss >= 10 dB, band 2.4 .. 2.5 GHz").code, 0);
    assert_eq!(go(&d, "b.s1p", db, "return loss >= 10.01 dB, band 2.4 .. 2.5 GHz").code, 3);
    // RI: 0.3 + 0.4j is |S11| 0.5, 6.0206 dB.
    let ri = "# GHz S RI R 50\n2.4 0.3 0.4\n2.425 0.3 0.4\n2.45 0.3 0.4\n2.475 0.3 0.4\n2.5 0.3 0.4\n";
    let r = go(&d, "c.s1p", ri, "return loss >= 6 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("return loss").contains("worst 6.02 dB") && r.line("return loss").contains("margin 0.02 dB"), "{}", r.out);
    // MHz, kHz and Hz are the same frequencies.
    for (u, a, b) in [("MHz", "2400", "2500"), ("kHz", "2400000", "2500000"), ("Hz", "2400000000", "2500000000"), ("hz", "2.4e9", "2.5e9")] {
        let (x, y): (f64, f64) = (a.parse().unwrap(), b.parse().unwrap());
        let mut t = format!("# {u} S MA R 50\n{a} 0.2 0\n");
        for k in 1..4 {
            t.push_str(&format!("{} 0.2 0\n", x + (y - x) * k as f64 / 4.));
        }
        t.push_str(&format!("{b} 0.2 0\n"));
        let r = go(&d, "u.s1p", &t, "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
        assert_eq!(r.code, 0, "{u}: {}{}", r.out, r.err);
    }
    // A band typed in MHz.
    assert_eq!(go(&d, "m.s1p", db, "return loss >= 10 dB, band 2400 .. 2500 MHz").code, 0);
    // Two ports: S11 is the first pair, the rest is read and said not to be used.
    let s2 = "# GHz S MA R 50\n2.4 0.2 0 0.9 10 0.9 10 0.1 20\n2.425 0.2 0 0.9 10 0.9 10 0.1 20\n2.45 0.2 0 0.9 10 0.9 10 0.1 20\n2.475 0.2 0 0.9 10 0.9 10 0.1 20\n2.5 0.2 0 0.9 10 0.9 10 0.1 20\n";
    let r = go(&d, "p.s2p", s2, "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("(2 port") && r.out.contains("S21, S12 and S22 are read and not used"), "{}", r.out);
}

#[test]
fn a_band_that_the_file_does_not_cover_is_not_checked() {
    let d = Dir::new("ant4");
    for (band, why) in [("1.9 .. 2.5", "the file covers 2 GHz to 3 GHz"), ("2.4 .. 3.1", "the file covers 2 GHz to 3 GHz"), ("0.1 .. 0.2", "the band is 100 MHz to 200 MHz")] {
        let r = go(&d, "a.s1p", MA, &format!("return loss >= 10 dB, band {band} GHz"));
        assert_eq!(r.code, 5, "{band}: {}", r.out);
        assert!(r.line("Not checked").contains(why), "{}", r.out);
    }
    // Fewer than two measured points in the band: the step is too coarse.
    let r = go(&d, "b.s1p", MA, "return loss >= 10 dB, band 2.41 .. 2.44 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("1 measured point(s) lie in the band"), "{}", r.out);
    // A failing measured point in the band is still a FAIL, even when the band runs past the file: it is a measured fact.
    let r = go(&d, "c.s1p", MA, "return loss >= 15 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 3);
}

#[test]
fn a_band_edge_between_two_points_passes_only_when_both_points_hold() {
    let d = Dir::new("ant5");
    // 2.3 GHz lies between 2.28 (13.98 dB) and 2.35 (13.98 dB): both hold 10 dB, so the edge is covered, and the words say how.
    let r = go(&d, "a.s1p", MA, "return loss >= 10 dB, band 2.3 .. 2.5 GHz");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("return loss").contains("the start of the band lies between the measured points 2.28 GHz and 2.35 GHz") && r.line("return loss").contains("cannot be worse"), "{}", r.out);
    // 2.1 GHz lies between 2.0 (6.02 dB, fails 10 dB) and 2.2: the edge is not measured, so no PASS.
    let r = go(&d, "b.s1p", MA, "return loss >= 10 dB, band 2.1 .. 2.5 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    let l = r.line("Not checked");
    assert!(l.contains("the start of the band, 2.1 GHz, lies between the measured points 2 GHz and 2.2 GHz") && l.contains("the point at 2 GHz is 6.02 dB"), "{l}");
    // The same at the upper end, 2.8 GHz between 2.6 (holds) and 3.0 (6.02 dB).
    let r = go(&d, "c.s1p", MA, "return loss >= 10 dB, band 2.4 .. 2.8 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the end of the band, 2.8 GHz, lies between the measured points 2.6 GHz and 3 GHz"), "{}", r.out);
}

#[test]
fn a_zero_a_unit_gone_wrong_and_a_total_reflection_are_not_a_pass() {
    let d = Dir::new("ant6");
    // S11 exactly 0 is what an analyser writes for what it did not measure, not a perfect match.
    let r = go(&d, "a.s1p", "# GHz S MA R 50\n2.4 0 0\n2.5 0.2 0\n", "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("S11 is exactly 0 at 2.4 GHz"), "{}", r.out);
    // Total reflection: |S11| 1 is a return loss of 0 dB and an infinite VSWR.
    let one = "# GHz S MA R 50\n2.4 1 0\n2.425 1 0\n2.45 1 0\n2.475 1 0\n2.5 1 0\n";
    assert_eq!(go(&d, "b.s1p", one, "return loss >= 3 dB, band 2.4 .. 2.5 GHz").code, 3);
    let r = go(&d, "c.s1p", one, "vswr <= 2, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.out.contains("worst infinite"), "{}", r.out);
    // |S11| a hair under 1: (1 + g) / (1 - g) has lost its digits, so no number is given.
    let r = go(&d, "d.s1p", "# GHz S MA R 50\n2.4 0.999999999999 0\n2.425 0.999999999999 0\n2.45 0.999999999999 0\n2.475 0.999999999999 0\n2.5 0.999999999999 0\n", "vswr <= 2, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("no digits left"), "{}", r.out);
    // A magnitude of 5000 is a column gone wrong.
    assert_eq!(go(&d, "e.s1p", "# GHz S MA R 50\n2.4 5e9 0\n2.5 0.2 0\n", "return loss >= 10 dB, band 2.4 .. 2.5 GHz").code, 2);
}

#[test]
fn the_reference_impedance_is_stated_and_never_converted() {
    let d = Dir::new("ant7");
    let f75 = "# GHz S MA R 75\n2.4 0.2 0\n2.425 0.2 0\n2.45 0.2 0\n2.475 0.2 0\n2.5 0.2 0\n";
    let r = go(&d, "a.s1p", f75, "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("reference 75 ohm"), "{}", r.out);
    let r = go(&d, "b.s1p", f75, "return loss >= 10 dB, band 2.4 .. 2.5 GHz, reference 50 ohm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("normalised to 75 ohm; nothing is converted"), "{}", r.out);
    assert_eq!(go(&d, "c.s1p", f75, "return loss >= 10 dB, band 2.4 .. 2.5 GHz, reference 75 ohm").code, 0);
    // No R in the file: 50 ohm by the standard, and the note says so. No option line at all: the same, said.
    let r = go(&d, "d.s1p", "# GHz S MA\n2.4 0.2 0\n2.425 0.2 0\n2.45 0.2 0\n2.475 0.2 0\n2.5 0.2 0\n", "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    assert!(r.out.contains("no R: the standard's default of 50 ohm"), "{}", r.out);
    let r = go(&d, "e.s1p", "2.4 0.2 0\n2.425 0.2 0\n2.45 0.2 0\n2.475 0.2 0\n2.5 0.2 0\n", "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    assert!(r.out.contains("no option line"), "{}", r.out);
}

#[test]
fn files_and_limits_that_cannot_be_read_are_refused_with_the_reason() {
    let d = Dir::new("ant8");
    let ok = "return loss >= 10 dB, band 2.4 .. 2.5 GHz";
    for (name, text, why) in [
        ("a.s1p", "", "no data rows"),
        ("b.s1p", "# GHz S MA R 50\n", "no data rows"),
        ("c.s1p", "# GHz S MA R 50\n2.4 0.2\n", "line 2 has 2 numbers; a 1-port row has 3"),
        ("d.s2p", "# GHz S MA R 50\n2.4 0.2 0\n", "a 2-port row has 9"),
        ("e.s1p", "[Version] 2.0\n# GHz S MA R 50\n2.4 0.2 0\n", "Touchstone 2.0 keywords"),
        ("f.s1p", "# GHz Y MA R 50\n2.4 0.2 0\n", "only S-parameters are read"),
        ("g.s1p", "# GHz S MA R 50\n2.5 0.2 0\n2.4 0.2 0\n", "does not rise"),
        ("h.s1p", "# GHz S MA R 50\n2.4 NaN 0\n2.5 0.2 0\n", "is not a number"),
        ("i.s1p", "# GHz S MA R 50\n2.4 inf 0\n2.5 0.2 0\n", "is not a number"),
        ("j.s1p", "# GHz S MA R 50\n# GHz S MA R 50\n2.4 0.2 0\n", "a second option line"),
        ("k.s1p", "# furlong S MA R 50\n2.4 0.2 0\n", "not known in the option line"),
        ("l.s1p", "# GHz S MA R 0\n2.4 0.2 0\n", "R needs a resistance above 0"),
        ("m.s1p", "# GHz S MA R 50\n2.4 -0.2 0\n2.5 0.2 0\n", "negative magnitude"),
        ("n.s3p", "# GHz S MA R 50\n2.4 0.2 0\n", "only .s1p and .s2p"),
        ("o.s1p", "# GHz S MA R 50", "ends inside its option line"),
    ] {
        let r = go(&d, name, text, ok);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{name}: {} {} {}", r.code, r.out, r.err);
    }
    for (spec, why) in [
        ("return loss >= 10 dB", "needs its band"),
        ("band 2.4 .. 2.5 GHz", "has no limit"),
        ("return loss <= 10 dB, band 2.4 .. 2.5 GHz", "takes >="),
        ("return loss >= -10 dB, band 2.4 .. 2.5 GHz", "0 dB or more"),
        ("return loss >= 10, band 2.4 .. 2.5 GHz", "is in dB"),
        ("vswr >= 2, band 2.4 .. 2.5 GHz", "takes <="),
        ("vswr <= 0.9, band 2.4 .. 2.5 GHz", "never below 1"),
        ("return loss >= 10 dB, band 2.4 .. 2.5", "needs its unit"),
        ("return loss >= 10 dB, band 2.5 .. 2.4 GHz", "must rise"),
        ("gain >= 3 dB, band 2.4 .. 2.5 GHz", "not a quantity of antenna"),
        ("return loss >= 10 dB, vswr <= 2, band 2.4 .. 2.5 GHz", "two limits"),
        ("return loss >= x dB, band 2.4 .. 2.5 GHz", "number is needed"),
    ] {
        let r = go(&d, "ok.s1p", MA, spec);
        assert!(r.code == 2 && r.err.contains(why), "{spec}: {} {}", r.code, r.err);
    }
    let r = wavefront(&["antenna", &d.0.join("none.s1p").to_string_lossy(), ok]);
    assert_eq!(r.code, 2);
    // A mask file with no line end at its last line may have a cut limit.
    let m = d.file("m.txt", "return loss >= 10 dB, band 2.4 .. 2.5 GHz");
    let f = d.file("z.s1p", MA);
    let r = wavefront(&["antenna", &f, &m]);
    assert!(r.code == 2 && r.err.contains("may be cut"), "{}{}", r.out, r.err);
}

#[test]
fn a_touchstone_file_cut_at_every_byte_never_passes() {
    let d = Dir::new("ant9");
    let whole = "! made up\n# GHz S MA R 50\n2.0 0.2 -10\n2.2 0.2 -30\n2.4 0.2 -50\n2.45 0.1 -90\n2.5 0.2 -120\n2.6 0.2 -150\n2.8 0.2 -160\n3.0 0.2 -170\n";
    let bytes = whole.as_bytes();
    let f = d.0.join("cut.s1p").to_string_lossy().into_owned();
    let go = |b: &[u8]| {
        std::fs::write(&f, b).unwrap();
        wavefront(&["antenna", &f, "return loss >= 10 dB, band 2.0 .. 3.0 GHz"])
    };
    let r = go(bytes);
    // The test reads the whole file: its band is covered to both ends by 8 points and every one holds.
    assert!(r.code == 0 && r.out.contains("all 8 points"), "the whole file ({} bytes): {}{}", bytes.len(), r.out, r.err);
    for n in 0..bytes.len() {
        let r = go(&bytes[..n]);
        assert!(r.code == 2 || r.code == 5, "cut at {n} of {} bytes ({:?}): exit {} {}", bytes.len(), String::from_utf8_lossy(&bytes[..n]), r.code, r.out);
    }
}

#[test]
fn a_band_measured_only_at_a_few_places_is_not_a_pass() {
    let d = Dir::new("ant10");
    let spec = "return loss >= 10 dB, band 2.4 .. 2.5 GHz";
    // The two ends hold and nothing stands between them: a peak of reflection at 2.45 GHz would not be seen.
    let r = go(&d, "a.s1p", "# GHz S MA R 50\n2.4 0.2 0\n2.5 0.2 0\n", spec);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured for 100 MHz after 2.4 GHz"), "{}", r.out);
    // Many points, all in the first half of the band.
    let r = go(&d, "b.s1p", "# GHz S MA R 50\n2.4 0.2 0\n2.41 0.2 0\n2.42 0.2 0\n2.43 0.2 0\n2.44 0.2 0\n2.45 0.2 0\n2.5 0.2 0\n", spec);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured for 50 MHz after 2.45 GHz"), "{}", r.out);
    // A point every 1 MHz, and none from 2.44 to 2.46 GHz: a fifth of the band, and a peak may stand in it.
    let swept: String = (2400..=2500).filter(|f| !(2441..2460).contains(f)).map(|f| format!("{f} 0.2 0\n")).collect();
    let r = go(&d, "e.s1p", &format!("# MHz S MA R 50\n{swept}"), spec);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured from 2.44 GHz to 2.46 GHz"), "{}", r.out);
    // A step of a quarter of the band is the widest that is judged. A point that fails is a fact at any step.
    assert_eq!(go(&d, "c.s1p", MA, spec).code, 0);
    assert_eq!(go(&d, "d.s1p", "# GHz S MA R 50\n2.4 0.5 0\n2.5 0.2 0\n", spec).code, 3);
}

/// The rows cover the band, and the last one has no line end: the file is cut somewhere, and it was all clear with a note.
#[test]
fn a_file_cut_behind_the_band_is_no_all_clear() {
    let d = Dir::new("ant11");
    let spec = "return loss >= 10 dB, band 2.4 .. 2.5 GHz";
    let r = go(&d, "cut.s1p", MA.trim_end(), spec);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked whole file").contains("may be cut"), "{}", r.out);
    // A limit that was missed stays missed, and the whole file is all clear.
    assert_eq!(go(&d, "bad.s1p", MA.trim_end(), "return loss >= 15 dB, band 2.4 .. 2.5 GHz").code, 3);
    assert_eq!(go(&d, "whole.s1p", MA, spec).code, 0);
}
