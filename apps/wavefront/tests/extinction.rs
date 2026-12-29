//! Row 76 (round 5): `wave extinction parallel .., crossed .., dark .., noise .., extinction ratio >= ..` and `wave extinction TABLE.csv, ...`.
//! Made-up readings, by hand (mW). Parallel 10.001, crossed 0.011, dark 0.001, noise 0.002: after the dark 10.000 and 0.010, ratio 1000 = 30 dB.
//! Doubt from the noise: low (10 - 0.002) / (0.010 + 0.002) = 9.998 / 0.012 = 833.17; high (10 + 0.002) / (0.010 - 0.002) = 10.002 / 0.008 = 1250.25.
//! So a limit of 800 holds (lower figure above it), 1300 fails (upper figure below it), 1000 lies inside the doubt: Not checked.
//! Crossed 0.0015: 0.0005 after the dark, under the noise 0.002: the true reading can be 0.0025, so at least 9.998 / 0.0025 = 3999.2 (36.02 dB), and no number.
//! Table (13 angles, 0 to 180 by 15): 5.011 4.7 3.8 2.5 1.3 0.4 0.011 0.4 1.3 2.5 3.8 4.7 5.011; dark 0.001: most 5.010, least 0.010,
//! 501 (27.00 dB) from the samples; at least (5.010 - 0.002) / (0.010 + 0.002) = 417.33 (26.20 dB) for the noise.

mod common;
use common::{wavefront, Dir, Run};

const READ: &str = "parallel 10.001 mW, crossed 0.011 mW, dark 0.001 mW, noise 0.002 mW";
const TABLE: &str = "angle_deg,power_mw\n0,5.011\n15,4.7\n30,3.8\n45,2.5\n60,1.3\n75,0.4\n90,0.011\n105,0.4\n120,1.3\n135,2.5\n150,3.8\n165,4.7\n180,5.011\n";

fn go(line: &str) -> Run {
    wavefront(&["extinction", line])
}

fn table(text: &str, rest: &str) -> Run {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = Dir::new(&format!("ext-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let f = d.file("t.csv", text);
    go(&format!("{f}, {rest}"))
}

#[test]
fn a_ratio_above_the_noise_has_its_doubt_and_is_judged_by_it() {
    let r = go(&format!("{READ}, extinction ratio >= 800"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO readings after the dark").contains("most 10 mW, least 0.01 mW"), "{}", r.out);
    let l = r.line("extinction ratio >= 800");
    assert!(l.starts_with("PASS ") && l.contains("1000 (30.00 dB), between 833.166667 and 1250.25 for a noise of 0.002 mW (margin 0.97 dB)"), "{l}");
    let r = go(&format!("{READ}, extinction ratio >= 30 dB"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("extinction ratio >= 30 dB").starts_with("Not checked ") && r.line("extinction ratio >= 30 dB").contains("lies inside the doubt"), "{}", r.out);
    let r = go(&format!("{READ}, extinction ratio >= 1300:1"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("extinction ratio >= 1300:1").starts_with("FAIL ") && r.line("extinction ratio >= 1300:1").contains("(margin -1.14 dB)"), "{}", r.out);
    assert_eq!(go(&format!("{READ}, extinction ratio >= 40 dB")).code, 3);
    assert_eq!(go(&format!("{READ}, extinction ratio >= 20 dB")).code, 0);
    // The same readings in other units.
    let r = go("parallel 0.010001 W, crossed 11 uW, dark 1 uW, noise 2000 nW, extinction ratio >= 800");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("extinction ratio >= 800").contains("1000 (30.00 dB)"), "{}", r.out);
}

#[test]
fn a_crossed_reading_at_or_under_the_noise_gives_at_least_and_never_a_number() {
    let r = go("parallel 10.001 mW, crossed 0.0015 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 30 dB");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("extinction ratio >= 30 dB");
    assert!(l.starts_with("PASS ") && l.contains("at least 3999.2 (36.02 dB)") && l.contains("no number is given"), "{l}");
    assert!(!r.out.contains("20000"), "the ratio of the readings must not appear:\n{}", r.out);
    // A limit above what is certain is Not checked, never FAIL and never PASS.
    let r = go("parallel 10.001 mW, crossed 0.0015 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 40 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("extinction ratio >= 40 dB").contains("below the limit of 10000 (40.00 dB), and the true ratio is not known"), "{}", r.out);
    // A crossed reading under the dark itself.
    let r = go("parallel 10.001 mW, crossed 0.0005 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 30 dB");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("extinction ratio >= 30 dB").contains("at least 4999"), "{}", r.out);
    // No signal above the noise.
    let r = go("parallel 0.002 mW, crossed 0.001 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 30 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("is not above the noise"), "{}", r.out);
    // No limit: Not checked.
    let r = go(READ);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("no limit was typed"), "{}", r.out);
}

#[test]
fn a_table_gives_a_lower_limit_that_can_pass_and_never_fails() {
    let r = table(TABLE, "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 400");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("extinction ratio >= 400");
    assert!(l.starts_with("PASS ") && l.contains("501 (27.00 dB) from the samples; at least 417.333333 (26.20 dB) for the noise"), "{l}");
    assert!(r.line("INFO readings after the dark").contains("most 5.01 mW, least 0.01 mW") && r.out.contains("13 reading(s)"), "{}", r.out);
    for lim in ["450", "600", "40 dB"] {
        let r = table(TABLE, &format!("dark 0.001 mW, noise 0.002 mW, extinction ratio >= {lim}"));
        assert_eq!(r.code, 5, "{lim}: {}", r.out);
        assert!(r.out.contains("a table can only give a lower limit"), "{}", r.out);
    }
    // In uW, the same.
    let uw = TABLE.replace("power_mw", "power_uw").lines().enumerate().map(|(i, l)| if i == 0 { l.to_string() } else { let (a, p) = l.split_once(',').unwrap(); format!("{a},{}", p.parse::<f64>().unwrap() * 1000.) }).collect::<Vec<_>>().join("\n") + "\n";
    assert_eq!(table(&uw, "dark 1 uW, noise 2 uW, extinction ratio >= 400").code, 0);
    // A table whose least reading is under the noise: at least, no number.
    let r = table(&TABLE.replace("90,0.011", "90,0.0015"), "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 30 dB");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("extinction ratio >= 30 dB").contains("at least 2003.2"), "{}", r.out);
}

#[test]
fn a_small_cut_or_bad_table_is_no_pass() {
    // 6 samples, and 12 samples over 110 degrees.
    let r = table("angle_deg,power_mw\n0,5\n30,3.8\n60,1.3\n90,0.011\n120,1.3\n150,3.8\n", "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 10");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("has 6 samples over 150 degrees; at least 12 samples over at least 180 degrees"), "{}", r.out);
    let mut short = String::from("angle_deg,power_mw\n");
    for i in 0..12 {
        short.push_str(&format!("{},{}\n", i * 10, if i == 9 { 0.011 } else { 3.0 }));
    }
    let r = table(&short, "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 10");
    assert!(r.code == 5 && r.out.contains("over 110 degrees"), "{}", r.out);
    // The last row is gone with its line end: not used, and the file is Not checked.
    let r = table(TABLE.trim_end_matches('\n'), "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 400");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("whole file").contains("the last line has no line end"), "{}", r.out);
    for (text, why) in [
        ("", "no heading line"),
        ("angle_deg,power_mw\n", "no data rows"),
        ("0,5\n30,3\n", "the first line must be a heading"),
        ("angle_deg,power_mw\n0,\n", "blank"),
        ("angle_deg,power_mw\n0,NaN\n", "is not a number"),
        ("angle_deg,power_mw\n0,-1\n", "0 or more"),
        ("angle_deg,power_mw\n0,5\n0,4\n", "stands twice"),
        ("angle_deg,power_mw\n0,5,5\n", "a decimal comma"),
        ("angle_deg,power_dbm\n0,5\n", "W, mW, uW or nW"),
        ("angle_rad,power_mw\n0,5\n", "degrees only"),
    ] {
        let r = table(text, "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 10");
        assert!(r.code == 2 && r.err.contains(why), "{text:?}: {} {}", r.code, r.err);
    }
    // 300 000 samples of 5 cos^2 + 0.011 over a turn: the null at 90 degrees is a sample.
    let mut s = String::from("angle_deg,power_mw\n");
    for i in 0..300_000u32 {
        let t = 360. * f64::from(i) / 300_000.;
        s.push_str(&format!("{t},{}\n", 5. * t.to_radians().cos().powi(2) + 0.011));
    }
    let r = table(&s, "dark 0.001 mW, noise 0.002 mW, extinction ratio >= 400");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("300000 reading(s)"), "{}", r.out);
}

#[test]
fn dark_noise_and_units_are_never_assumed() {
    for (line, why) in [
        ("parallel 10 mW, crossed 0.01 mW, noise 0.002 mW, extinction ratio >= 30 dB", "never assumed"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, extinction ratio >= 30 dB", "never assumed"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0 mW, extinction ratio >= 30 dB", "noise is above 0"),
        ("parallel 10 mW, dark 0.001 mW, noise 0.002 mW", "both parallel and crossed"),
        ("crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW", "both parallel and crossed"),
        ("parallel 10, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW", "in W, mW, uW or nW"),
        ("parallel 10 dBm, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW", "in W, mW, uW or nW"),
        ("parallel nan mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW", "with its unit"),
        ("parallel -10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW", "0 or more"),
        ("parallel 10 mW, parallel 11 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW", "given twice"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio <= 30 dB", "a larger ratio is better"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW, gain >= 30 dB", "a larger ratio is better"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 30 dBm", "a ratio (1000 or 1000:1) or in dB"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 0", "above 0"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 10, extinction ratio >= 20", "two limits"),
        ("parallel 10 mW, crossed 0.01 mW, dark 0.001 mW, noise 0.002 mW, colour red", "is not an input of extinction"),
    ] {
        let r = go(line);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
}

/// Found in review: 10 / 0.002 = 5000 was called certain, though a least reading of 0.0019 after the dark can truly be 0.0039: 9.998 / 0.0039 = 2563.6.
/// A reading that lies further below the dark than the noise says that the dark is wrong.
#[test]
fn the_least_power_can_be_more_than_was_read_and_a_wrong_dark_is_said() {
    let r = go("parallel 10.001 mW, crossed 0.0029 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 4000");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("at least 2563.589744"), "{}", r.out);
    let r = go("parallel 10 mW, crossed 0.001 mW, dark 0.5 mW, noise 0.002 mW, extinction ratio >= 100");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("below the dark reading"), "{}", r.out);
}
