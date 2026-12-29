//! Row 30 (round 5): `wave emissions SCAN.csv LIMITS.csv, detector .., distance .. m`. Made-up files; the limits are made up too
//! (no standard is typed into the program). By hand:
//! Limits: 30 .. 230 MHz flat 40 dBuV/m, 230 .. 1000 MHz flat 47 dBuV/m, quasi-peak, 10 m.
//! Scan (quasi-peak, 10 m): 30:35, 50:38.5, 100:40, 200:36, 230:39, 300:45, 500:46, 1000:44.
//! Segment 1 (30 .. 230): margins 5, 1.5, 0, 4, 1: worst 0.00 dB at 100 MHz (a level equal to its limit holds).
//! Segment 2 (230 .. 1000): margins 47-39 = 8, 2, 1, 3: worst 1.00 dB at 500 MHz.
//! A line in log frequency, 100 MHz 40 dB to 1000 MHz 50 dB: 40 + 10 log10(f/100). At 10^2.5 = 316.2278 MHz: 45; at 177.827941: 42.5;
//! at 562.341325: 47.5. Levels 39, 41, 44.5, 46, 49 give margins 1, 1.5, 0.5, 1.5, 1: worst 0.5 at 316.23 MHz.
//! Distance: 3 m to 10 m is 20 log10(3/10) = -10.4575749 dB.

mod common;
use common::{wavefront, Dir, Run};

const LIM: &str = "start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,230,40,40,quasi-peak,10\n230,1000,47,47,quasi-peak,10\n";
const SCAN: &str = "frequency_mhz,level_dbuv/m\n30,35\n50,38.5\n100,40\n200,36\n230,39\n300,45\n500,46\n1000,44\n";

fn go(scan: &str, lim: &str, set: &str) -> Run {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = Dir::new(&format!("emi-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let (s, l) = (d.file("scan.csv", scan), d.file("limits.csv", lim));
    wavefront(&["emissions", &s, &l, set])
}

#[test]
fn the_worst_margin_of_each_segment_is_named_and_a_level_at_its_limit_holds() {
    let r = go(SCAN, LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let a = r.line("limit 30 MHz to 230 MHz");
    assert!(a.starts_with("PASS ") && a.contains("worst margin 0.00 dB at 100 MHz (level 40.00 dBuV/m, limit 40.00 dBuV/m)") && a.contains("5 points"), "{a}");
    let b = r.line("limit 230 MHz to 1 GHz");
    assert!(b.starts_with("PASS ") && b.contains("worst margin 1.00 dB at 500 MHz"), "{b}");
    assert!(r.out.contains("not a statement of compliance") && !r.out.to_lowercase().contains("compliant\n") && r.out.contains("none is written in this program"), "{}", r.out);
    // 100 MHz at 40.5: fails by 0.5.
    let r = go(&SCAN.replace("100,40\n", "100,40.5\n"), LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 3, "{}", r.out);
    let a = r.line("limit 30 MHz to 230 MHz");
    assert!(a.starts_with("FAIL ") && a.contains("worst margin -0.50 dB at 100 MHz"), "{a}");
    assert!(r.line("limit 230 MHz to 1 GHz").starts_with("PASS "), "{}", r.out);
}

#[test]
fn a_line_in_log_frequency_is_followed() {
    let lim = "start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n100,1000,40,50,peak,3\n";
    let scan = "frequency_mhz,level_dbuv/m\n100,39\n177.827941,41\n316.22776601683796,44.5\n562.341325,46\n1000,49\n";
    let r = go(scan, lim, "detector peak, distance 3 m");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let a = r.line("limit 100 MHz to 1 GHz");
    assert!(a.contains("worst margin 0.50 dB at 316.227766 MHz") && a.contains("limit 45.00 dBuV/m"), "{a}");
}

#[test]
fn another_detector_is_not_checked_but_a_peak_under_a_quasi_peak_limit_holds() {
    // Peak scan, quasi-peak limit, every level under its limit: holds, and says why.
    let r = go(SCAN, LIM, "detector peak, distance 10 m");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("limit 30 MHz to 230 MHz").contains("a peak reading under a quasi-peak limit holds"), "{}", r.out);
    // A peak above the quasi-peak limit is no FAIL: the quasi-peak value may be lower.
    let r = go(&SCAN.replace("100,40\n", "100,40.5\n"), LIM, "detector peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    let a = r.line("limit 30 MHz to 230 MHz");
    assert!(a.starts_with("Not checked ") && a.contains("the quasi-peak value is lower than the peak"), "{a}");
    // Average scan against a quasi-peak limit, and a quasi-peak scan against a peak limit: Not checked.
    let r = go(SCAN, LIM, "detector average, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("limit 30 MHz to 230 MHz").contains("the scan was taken with a average detector"), "{}", r.out);
    let r = go(SCAN, &LIM.replace("quasi-peak", "peak"), "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
}

#[test]
fn distance_is_corrected_only_when_asked_and_it_is_said() {
    // 3 m: 100 MHz at 50.45757490560675 is 40.0000 at 10 m; the others stay far under.
    let scan = "frequency_mhz,level_dbuv/m\n30,45\n50,45\n100,50.45757490560675\n200,45\n230,45\n300,55\n500,55\n1000,55\n";
    let r = go(scan, LIM, "detector quasi-peak, distance 3 m");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("limit 30 MHz to 230 MHz").contains("scan was taken at 3 m and the limit is for 10 m; write \"correct distance\""), "{}", r.out);
    let r = go(scan, LIM, "detector quasi-peak, distance 3 m, correct distance");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let a = r.line("limit 30 MHz to 230 MHz");
    assert!(a.contains("worst margin 0.00 dB at 100 MHz") && a.contains("moved by -10.46 dB for 3 m to 10 m"), "{a}");
    assert!(r.line("limit 230 MHz to 1 GHz").contains("worst margin 2.46 dB at 300 MHz"), "{}", r.out);
    // dBuV (not a field) has no distance.
    let r = go(&scan.replace("dbuv/m", "dbuv"), &LIM.replace("dbuv/m", "dbuv"), "detector quasi-peak, distance 3 m, correct distance");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("dBuV/m only"), "{}", r.out);
    // Units of the scan and of the limit differ: never converted.
    let r = go(&scan.replace("dbuv/m", "dbuv"), LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("never converted into each other"), "{}", r.out);
}

#[test]
fn a_band_that_is_not_covered_or_has_a_hole_is_not_checked() {
    // The scan stops at 200 MHz: segment 1 is not reached at its end, segment 2 not at all.
    let r = go("frequency_mhz,level_dbuv/m\n30,35\n50,35\n100,35\n200,35\n", LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("limit 30 MHz to 230 MHz").contains("the scan covers 30 MHz to 200 MHz only"), "{}", r.out);
    assert!(r.line("limit 230 MHz to 1 GHz").starts_with("Not checked "), "{}", r.out);
    // A hole from 40 to 200 MHz: the points that were measured hold, and it is still Not checked.
    let hole = "frequency_mhz,level_dbuv/m\n30,35\n35,35\n40,35\n200,35\n210,35\n230,35\n300,40\n500,40\n1000,40\n";
    let r = go(hole, LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    let a = r.line("limit 30 MHz to 230 MHz");
    assert!(a.starts_with("Not checked ") && a.contains("a hole between 40 MHz and 200 MHz"), "{a}");
    // A failing point beside the hole is a FAIL all the same.
    let r = go(&hole.replace("35,35", "35,45"), LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("limit 30 MHz to 230 MHz").contains("also: the scan has a hole"), "{}", r.out);
    // Two points in a band are too few.
    let r = go("frequency_mhz,level_dbuv/m\n30,35\n230,35\n300,40\n500,40\n1000,40\n", LIM, "detector quasi-peak, distance 10 m");
    assert!(r.line("limit 30 MHz to 230 MHz").contains("only 2 scan point(s)"), "{}", r.out);
    assert_eq!(r.code, 5);
}

#[test]
fn a_cut_scan_and_harsh_files_are_no_pass() {
    let cut = SCAN.trim_end_matches('\n');
    let r = go(cut, LIM, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("whole file").contains("the last line has no line end"), "{}", r.out);
    let r = go(SCAN, LIM.trim_end_matches('\n'), "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
    for (scan, why) in [
        ("", "no heading line"),
        ("frequency_mhz,level_dbuv/m\n", "no data rows"),
        ("30,35\n50,38\n", "the first line must be a heading"),
        ("frequency_mhz,level_dbuv/m\n30,NaN\n", "is not a number"),
        ("frequency_mhz,level_dbuv/m\n30,\n", "blank"),
        ("frequency_mhz,level_dbuv/m\n30,35\n30,36\n", "stands twice"),
        ("frequency_mhz,level_dbuv/m\n30,3,5\n", "a decimal comma"),
        ("frequency_mhz,level_dbuv/m\n0,35\n", "above 0"),
        ("frequency_mhz,level_dbuv/m\n30,5000\n", "not a level"),
        ("frequency_mhz,level_dbuv/m\n30,1e999\n", "is not a number"),
        ("frequency,level_dbuv/m\n30,35\n", "frequency unit"),
        ("frequency_mhz,level_dbm\n30,35\n", "not dBuV or dBuV/m"),
        ("frequency_mhz,level_dbuv/m,extra\n30,35,1\n", "nothing is skipped in silence"),
    ] {
        let r = go(scan, LIM, "detector quasi-peak, distance 10 m");
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{scan:?}: {} {}", r.code, r.err);
    }
    for (set, why) in [("distance 10 m", "never assumed"), ("detector quasi-peak", "never assumed"), ("detector loud, distance 10 m", "is not peak, quasi-peak or average"), ("detector peak, distance 10 ft", "written distance 3 m"), ("detector peak, distance 10 m, colour red", "not a setting")] {
        let r = go(SCAN, LIM, set);
        assert!(r.code == 2 && r.err.contains(why), "{set}: {} {}", r.code, r.err);
    }
    for (lim, why) in [
        ("start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n230,30,40,40,quasi-peak,10\n", "rises from a frequency above 0"),
        ("start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,230,40,,quasi-peak,10\n", "blank"),
        ("start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,230,40,40,loud,10\n", "is not peak"),
        ("start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_ft\n30,230,40,40,peak,10\n", "in metres"),
    ] {
        let r = go(SCAN, lim, "detector quasi-peak, distance 10 m");
        assert!(r.code == 2 && r.err.contains(why), "{lim:?}: {} {}", r.code, r.err);
    }
    // A limit with no detector (blank) is Not checked, never PASS.
    let r = go(SCAN, "start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,230,40,40,,10\n", "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 5, "{}", r.out);
}

#[test]
fn a_scan_of_three_hundred_thousand_rows_is_judged() {
    let mut s = String::from("frequency_mhz,level_dbuv/m\n");
    for i in 0..300_000u32 {
        s.push_str(&format!("{},30\n", 30. + 970. * f64::from(i) / 299_999.));
    }
    let lim = "start_mhz,stop_mhz,at_start_dbuv/m,at_stop_dbuv/m,detector,distance_m\n30,1000,40,40,quasi-peak,10\n";
    let r = go(&s, lim, "detector quasi-peak, distance 10 m");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("worst margin 10.00 dB at 30 MHz") && r.out.contains("300000 points"), "{}", r.out);
}

/// Steps of 50 to 100 MHz with a bandwidth of 120 kHz see almost nothing. Without the bandwidth the widest step is said. Points above the last segment are
/// counted: they were not judged.
#[test]
fn steps_wider_than_the_bandwidth_and_points_outside_the_limits_are_said() {
    let r = go(SCAN, LIM, "detector quasi-peak, distance 10 m, bandwidth 120 kHz");
    assert!(r.code == 5 && r.line("limit 30 MHz to 230 MHz").contains("steps by up to 100 MHz, wider than the bandwidth of 120 kHz"), "{}", r.out);
    let r = go(SCAN, LIM, "detector quasi-peak, distance 10 m");
    assert!(r.code == 0 && r.line("limit 30 MHz to 230 MHz").contains("at most 100 MHz apart"), "{}", r.out);
    let r = go(&format!("{SCAN}2000,90\n3000,90\n"), LIM, "detector quasi-peak, distance 10 m");
    assert!(r.out.contains("2 scan point(s) between 2 GHz and 3 GHz lie in no limit segment and were not judged"), "{}", r.out);
}
