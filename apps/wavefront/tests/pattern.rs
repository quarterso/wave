//! Row 26 (round 4): `wave pattern PATTERN.csv, gain >= .., beamwidth <= .., side lobe level <= .., front to back >= ..`
//! from a measured CSV to the words and the exit code. The pattern is made up, with a 10 degree step, worked by hand:
//!
//! gain by angle from the peak (the same on both sides): 0: 10, 10: 9.5, 20: 8.5, 30: 7.5, 40: 6, 50: 3, 60: -1, 70: -6,
//! 80: -10 (the null), 90: -8, 100: -6, 110: -4 (the highest side lobe), 120: -7, 130: -10, 140: -12, 150: -14, 160: -16,
//! 170: -17, 180: -25.
//! Gain: 10 dBi at 0 deg. 3 dB level: 10 - 3 = 7. Upper crossing: 7.5 at 30 deg and 6 at 40 deg, so 30 + 10 (7.5 - 7) / (7.5 - 6)
//! = 33.33 deg; the same below, so the width is 66.67 deg, and its bracket is 30 + 30 = 60 (the samples at or above 7) to
//! 40 + 40 = 80 (the first samples below it). Side lobe: the main lobe ends at the nulls at 80 and 280 deg; the highest sample
//! outside is -4 at 110 (and at 250), so SLL = -4 - 10 = -14 dB. Front to back: 10 - (-25) = 35 dB at 180 deg.

mod common;
use common::{wavefront, Dir, Run};

const G: [f64; 19] = [10., 9.5, 8.5, 7.5, 6., 3., -1., -6., -10., -8., -6., -4., -7., -10., -12., -14., -16., -17., -25.];

fn gain_at(a: i32) -> f64 {
    let a = a.rem_euclid(360);
    G[(if a <= 180 { a } else { 360 - a } / 10) as usize]
}

fn csv(head: &str, angles: &[i32]) -> String {
    let mut s = format!("{head}\n");
    for a in angles {
        s.push_str(&format!("{a},{}\n", gain_at(*a)));
    }
    s
}

fn full() -> Vec<i32> {
    (0..36).map(|i| i * 10).collect()
}

fn go(d: &Dir, name: &str, text: &str, spec: &str) -> Run {
    let f = d.file(name, text);
    wavefront(&["pattern", &f, spec])
}

#[test]
fn gain_beamwidth_side_lobe_level_and_front_to_back_of_a_full_turn() {
    let d = Dir::new("pat1");
    let t = csv("angle_deg,gain_dbi", &full());
    let r = go(&d, "a.csv", &t, "gain >= 9 dBi, beamwidth <= 90 deg, side lobe level <= -13 dB, front to back >= 30 dB");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave pattern: a.csv (36 samples, a full turn, gain in dBi)"), "{}", r.out);
    assert!(r.line("gain >=").starts_with("PASS ") && r.line("gain >=").contains("peak 10.00 dB at 0 deg (margin 1.00 dB)"), "{}", r.out);
    let b = r.line("beamwidth <=");
    assert!(b.starts_with("PASS ") && b.contains("66.67 deg (between 60 and 80 deg"), "{b}");
    let s = r.line("side lobe level");
    assert!(s.starts_with("PASS ") && s.contains("-14.00 dB") && s.contains("-4.00 dB at 110 deg") && s.contains("main lobe from 280 to 80 deg") && s.contains("margin 1.00 dB"), "{s}");
    let f = r.line("front to back");
    assert!(f.starts_with("PASS ") && f.contains("35.00 dB") && f.contains("rear -25.00 dB at 180 deg") && f.contains("margin 5.00 dB"), "{f}");
    // Each one can fail, with its own exit code.
    for (spec, word, has) in [
        ("gain >= 11 dBi", "gain >=", "margin -1.00 dB"),
        ("beamwidth <= 50 deg", "beamwidth <=", "fails over the whole bracket"),
        ("side lobe level <= -15 dB", "side lobe level", "margin -1.00 dB"),
        ("front to back >= 40 dB", "front to back", "margin -5.00 dB"),
    ] {
        let r = go(&d, "b.csv", &t, spec);
        assert_eq!(r.code, 3, "{spec}: {}", r.out);
        let l = r.line(word);
        assert!(l.starts_with("FAIL ") && l.contains(has), "{spec}: {l}");
    }
    // At the limit: 66.67 is bracketed 60 to 80, so a limit of 80 holds (the bracket's end is the limit) and 60 as a minimum holds.
    assert_eq!(go(&d, "c.csv", &t, "beamwidth <= 80 deg").code, 0);
    assert_eq!(go(&d, "c.csv", &t, "beamwidth >= 60 deg").code, 0);
    // A limit inside the bracket cannot be judged: the 3 dB points are between samples.
    let r = go(&d, "c.csv", &t, "beamwidth <= 70 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("lies inside the bracket"), "{}", r.out);
    assert_eq!(go(&d, "c.csv", &t, "side lobe level <= -14 dB").code, 0);
}

#[test]
fn angles_that_wrap_are_the_same_pattern() {
    let d = Dir::new("pat2");
    let spec = "gain >= 9 dBi, beamwidth <= 90 deg, side lobe level <= -13 dB, front to back >= 30 dB";
    let base = go(&d, "a.csv", &csv("angle_deg,gain_dbi", &full()), spec);
    assert_eq!(base.code, 0, "{}", base.out);
    // -180 to 170: the same samples with other names for the angles.
    let neg: Vec<i32> = (0..36).map(|i| -180 + i * 10).collect();
    let r = go(&d, "b.csv", &csv("angle_deg,gain_dbi", &neg), spec);
    assert_eq!(r.code, 0, "{}", r.out);
    assert_eq!(r.line("beamwidth").split("(between").next(), base.line("beamwidth").split("(between").next());
    // 0 to 360 with the closing sample equal to the first: the same pattern.
    let mut closed = full();
    closed.push(360);
    let r = go(&d, "c.csv", &csv("angle_deg,gain_dbi", &closed), spec);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("36 samples"), "{}", r.out);
    // 360 with another gain than 0 is two numbers for one angle.
    let r = go(&d, "d.csv", &format!("{}360,3\n", csv("angle_deg,gain_dbi", &full())), spec);
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("two different gains"), "{}", r.err);
    // Not in order, and a header with other names and a unit in brackets.
    let mut shuffled = full();
    shuffled.reverse();
    let r = go(&d, "e.csv", &csv("Theta (deg),Gain (dBi)", &shuffled), spec);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn a_pattern_that_is_not_a_full_turn_gives_no_front_to_back_and_no_lobes() {
    let d = Dir::new("pat3");
    // 0 to 180 only: the peak is at its edge and the back at its other.
    let half: Vec<i32> = (0..=18).map(|i| i * 10).collect();
    let t = csv("angle_deg,gain_dbi", &half);
    for spec in ["front to back >= 30 dB", "beamwidth <= 90 deg", "side lobe level <= -13 dB"] {
        let r = go(&d, "a.csv", &t, spec);
        assert_eq!(r.code, 5, "{spec}: {}", r.out);
        assert!(r.line("Not checked").contains("not a full turn"), "{spec}: {}", r.out);
    }
    assert!(go(&d, "b.csv", &t, "gain >= 9 dBi").out.contains("NOT a full turn: from 0 to 180 deg"));
    // The highest sample of a part is the least that the peak can be: >= can pass, a fail cannot be called.
    let r = go(&d, "c.csv", &t, "gain >= 9 dBi");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("gain >=").contains("the true peak is at least this"), "{}", r.out);
    let r = go(&d, "d.csv", &t, "gain >= 11 dBi");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the part left out may decide"), "{}", r.out);
}

#[test]
fn a_step_too_coarse_or_two_peaks_or_too_few_samples_is_not_checked() {
    let d = Dir::new("pat4");
    // A step of 30 deg: the crossing is between 30 (7.5) and 60 (-1), the beam is about 63 deg and only 2 steps wide.
    let coarse: Vec<i32> = (0..12).map(|i| i * 30).collect();
    let t = csv("angle_deg,gain_dbi", &coarse);
    let r = go(&d, "a.csv", &t, "beamwidth <= 180 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("too coarse") && r.line("Not checked").contains("fewer than 4 steps"), "{}", r.out);
    assert_eq!(go(&d, "a.csv", &t, "side lobe level <= -5 dB").code, 5);
    // The gain does not need the step.
    assert_eq!(go(&d, "a.csv", &t, "gain >= 9 dBi").code, 0);
    // Under 8 samples: nothing.
    let few: Vec<i32> = (0..6).map(|i| i * 60).collect();
    let r = go(&d, "b.csv", &csv("angle_deg,gain_dbi", &few), "gain >= 9 dBi");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("6 samples are too few"), "{}", r.out);
    // Two equal peaks that do not touch (the rear sample raised to 10).
    let mut two = csv("angle_deg,gain_dbi", &full());
    two = two.replace("180,-25\n", "180,10\n");
    let r = go(&d, "c.csv", &two, "front to back >= 3 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("do not touch"), "{}", r.out);
    // A beam that never falls 3 dB: a flat pattern.
    let flat: String = std::iter::once("angle_deg,gain_dbi\n".to_string()).chain((0..36).map(|i| format!("{},5\n", i * 10))).collect();
    let r = go(&d, "d.csv", &flat, "beamwidth <= 90 deg");
    assert_eq!(r.code, 5, "{}", r.out);
}

#[test]
fn a_rear_that_is_not_measured_exactly_is_judged_only_when_both_neighbours_hold() {
    let d = Dir::new("pat5");
    // A grid of 10 deg from 5: the peak is at 5 (10 dB, the sample that was at 0), and 185 holds the old 180 value -25.
    // Here the peak is at 5 and the target 185 is on the grid, so move the peak: drop the sample at 0 and use 10 deg steps
    // starting at 0 with the peak at 0 but the rear target at 180: on the grid. For an off-grid rear, shift the peak by 5.
    let angles: Vec<i32> = (0..36).map(|i| i * 10).collect();
    let mut s = String::from("angle_deg,gain_dbi\n");
    for a in &angles {
        // The peak is now at 5 deg (a sample at 5 is added) and the 0 deg sample is lowered.
        let g = if *a == 0 { 9.5 } else { gain_at(*a) };
        s.push_str(&format!("{a},{g}\n"));
    }
    s.push_str("5,10\n");
    // The peak 10 dB at 5 deg; the rear target 185 lies between 180 (-25) and 190 (-17): F/B 35 and 27 dB.
    assert_eq!(go(&d, "a.csv", &s, "front to back >= 25 dB").code, 0);
    let r = go(&d, "b.csv", &s, "front to back >= 30 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("no sample lies at 185 deg") && r.line("Not checked").contains("35.00 and 27.00 dB"), "{}", r.out);
}

#[test]
fn a_gain_column_without_its_unit_or_in_the_other_unit_is_not_compared() {
    let d = Dir::new("pat6");
    let t = csv("angle_deg,gain_db", &full());
    let r = go(&d, "a.csv", &t, "gain >= 9 dBi");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("dBi is against an isotropic radiator"), "{}", r.out);
    assert_eq!(go(&d, "b.csv", &t, "gain >= 9 dB").code, 0);
    let r = go(&d, "c.csv", &csv("angle_deg,gain", &full()), "gain >= 9 dBi");
    assert!(r.code == 2 && r.err.contains("needs its unit in the header"), "{}{}", r.out, r.err);
}

#[test]
fn files_and_limits_that_cannot_be_read_are_refused() {
    let d = Dir::new("pat7");
    let ok = "gain >= 9 dBi";
    for (text, why) in [
        ("", "no header line"),
        ("angle_deg,gain_dbi\n", "no data rows"),
        ("angle_deg,gain_dbi,phase\n0,1,2\n", "the header has 3 columns"),
        ("angle_rad,gain_dbi\n0,1\n", "radians"),
        ("angle_deg,gain_dbi\n0,\n10,1\n", "blank is never read as 0"),
        ("angle_deg,gain_dbi\n0,NaN\n10,1\n", "is not a number"),
        ("angle_deg,gain_dbi\n0,1\n10\n", "has 1 cells"),
        ("angle_deg,gain_dbi\n0,1\n0,2\n", "two different gains"),
        ("x,y\n0,1\n", "must name an angle column"),
    ] {
        let r = go(&d, "a.csv", text, ok);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{text:?}: {} {}", r.code, r.err);
    }
    let t = csv("angle_deg,gain_dbi", &full());
    for (spec, why) in [
        ("side lobe level >= -13 dB", "takes <="),
        ("side lobe level <= 13 dB", "so negative"),
        ("side lobe level <= -13", "is in dB"),
        ("front to back <= 15 dB", "takes >="),
        ("front to back >= -1 dB", "0 dB or more"),
        ("beamwidth <= 70", "in degrees"),
        ("beamwidth <= 400 deg", "below 360"),
        ("gain >= 8 mW", "in dBi"),
        ("directivity >= 8 dBi", "not a quantity of pattern"),
        ("gain 8 dBi", "no >= or <="),
    ] {
        let r = go(&d, "ok.csv", &t, spec);
        assert!(r.code == 2 && r.err.contains(why), "{spec}: {} {}", r.code, r.err);
    }
}

#[test]
fn a_pattern_file_cut_at_every_byte_never_gives_lobes_from_a_part() {
    let d = Dir::new("pat8");
    let whole = csv("angle_deg,gain_dbi", &full());
    let bytes = whole.as_bytes();
    let f = d.0.join("cut.csv").to_string_lossy().into_owned();
    let go = |b: &[u8]| {
        std::fs::write(&f, b).unwrap();
        wavefront(&["pattern", &f, "gain >= 9 dBi, beamwidth <= 90 deg, side lobe level <= -13 dB, front to back >= 30 dB"])
    };
    let r = go(bytes);
    assert!(r.code == 0 && r.out.lines().filter(|l| l.starts_with("PASS ")).count() == 4, "the whole file ({} bytes): {}{}", bytes.len(), r.out, r.err);
    for n in 0..bytes.len() {
        let r = go(&bytes[..n]);
        assert!([0, 2, 5].contains(&r.code), "cut at {n}: exit {} {}", r.code, r.out);
        for l in r.out.lines() {
            // Only the gain may be called from a part, and only as a PASS of a minimum.
            if l.starts_with("PASS ") || l.starts_with("FAIL ") {
                assert!(l.contains("gain >="), "cut at {n} of {} bytes: {l}", bytes.len());
            }
        }
    }
}

#[test]
fn a_hole_in_the_middle_of_a_pattern_is_not_a_full_turn() {
    let d = Dir::new("pat9");
    // The samples from 130 to 230 deg are left out: 120 deg without a sample, wider than the main beam. The first and the
    // last sample still close the circle, and a lobe at the back would not be seen.
    let angles: Vec<i32> = full().into_iter().filter(|a| !(130..=230).contains(a)).collect();
    let t = csv("angle_deg,gain_dbi", &angles);
    for spec in ["front to back >= 5 dB", "beamwidth <= 90 deg", "side lobe level <= -13 dB", "gain <= 11 dBi"] {
        let r = go(&d, "a.csv", &t, spec);
        assert_eq!(r.code, 5, "{spec}: {}", r.out);
        assert!(r.line("Not checked").contains("nothing is measured for 120 deg after 120 deg"), "{spec}: {}", r.out);
    }
    // The least that the peak can be is still a fact.
    assert_eq!(go(&d, "b.csv", &t, "gain >= 9 dBi").code, 0);
    assert_eq!(go(&d, "b.csv", &t, "gain <= 9 dBi").code, 3);
    // One lost sample, a step of 20 deg in a beam of 67, hides no main lobe.
    let one: Vec<i32> = full().into_iter().filter(|a| *a != 150).collect();
    assert_eq!(go(&d, "c.csv", &csv("angle_deg,gain_dbi", &one), "front to back >= 30 dB").code, 0);
}

#[test]
fn ripple_near_the_peak_is_not_a_side_lobe_and_a_second_peak_there_is_said() {
    let d = Dir::new("pat10");
    let t = csv("angle_deg,gain_dbi", &full());
    // 10 deg reads 8.45 and 20 deg 8.5: a rise of 0.05 dB on the main lobe. The side lobe is still the -4 dB at 110 deg.
    let r = go(&d, "a.csv", &t.replace("\n10,9.5\n", "\n10,8.45\n"), "side lobe level <= -13 dB");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("side lobe level").contains("-14.00 dB"), "{}", r.out);
    // A dip of 1.3 dB and then 8.5 dB again: a lobe or not, that cannot be told.
    let r = go(&d, "b.csv", &t.replace("\n10,9.5\n", "\n10,7.2\n"), "side lobe level <= -13 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("a second peak, 8.50 dB at 20 deg"), "{}", r.out);
}

#[test]
fn a_pattern_that_never_rises_again_has_no_side_lobe_to_judge() {
    let d = Dir::new("pat11");
    // A round beam on a flat floor of -20 dB.
    let t: String = std::iter::once("angle_deg,gain_dbi\n".to_string()).chain((0..72).map(|i| {
        let a = f64::from((i * 5).min(360 - i * 5));
        format!("{},{}\n", i * 5, if a < 90. { 9. - a * a / 300. } else { -20. })
    })).collect();
    let r = go(&d, "a.csv", &t, "side lobe level <= -10 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("never rises again"), "{}", r.out);
    // The same file without its last line end may be cut: no PASS for the file, though the beam holds.
    assert_eq!(go(&d, "b.csv", &t, "beamwidth <= 80 deg").code, 0);
    let r = go(&d, "c.csv", t.trim_end(), "beamwidth <= 80 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked whole file").contains("may be cut"), "{}", r.out);
}

/// A made-up beam in steps of 2 deg with its peak at 90 deg, by the angle a from the peak: 10 - 12 (a / 60)^2 up to 90 deg (3 dB down at 30, so the
/// beam is 60 deg wide), then up from -17 by 0.2 dB a degree to -11 at 120 deg (the side lobe, 21 dB below the peak), then down by 0.15 dB
/// a degree to -20 at 180 deg (front to back 30 dB). `raised` puts one gain in place of the rule for some angles of the file.
fn fine(lost: &[(i32, i32)], raised: &[(i32, i32, f64)]) -> String {
    let mut s = String::from("angle_deg,gain_dbi\n");
    for i in 0..180 {
        let x = i * 2;
        if lost.iter().any(|(a, b)| *a <= x && x <= *b) {
            continue;
        }
        let d = (x - 90).abs();
        let a = f64::from(d.min(360 - d));
        let rule = if a <= 90. {
            10. - 12. * (a / 60.) * (a / 60.)
        } else if a <= 120. {
            -17. + (a - 90.) * 0.2
        } else {
            -11. - (a - 120.) * 0.15
        };
        let g = raised.iter().find(|r| r.0 <= x && x <= r.1).map_or(rule, |r| r.2);
        s.push_str(&format!("{x},{g:.4}\n"));
    }
    s
}

/// Each hole below is smaller than half the beam (30 deg) and hides what fails in the whole file.
#[test]
fn a_part_that_an_even_turn_lost_hides_a_back_lobe_a_side_lobe_and_the_top_of_the_beam() {
    let d = Dir::new("pat12");
    // Good files, whole: all hold.
    let r = go(&d, "ok.csv", &fine(&[], &[]), "gain <= 10.5 dBi, beamwidth >= 55 deg, side lobe level <= -20 dB, front to back >= 25 dB");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // One lost sample is no hole: the rear at 270 is read from 268 and 272, which are 0.3 dB higher.
    let r = go(&d, "ok1.csv", &fine(&[(270, 270)], &[]), "side lobe level <= -20 dB, front to back >= 25 dB");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // A back lobe of -5 dB at 264 .. 276: front to back 15 dB. Without 258 .. 282 (a step of 28 deg) the two samples around it give 27.9 dB.
    let back = [(264, 276, -5.)];
    let r = go(&d, "b1.csv", &fine(&[], &back), "front to back >= 25 dB");
    assert_eq!(r.code, 3, "{}", r.out);
    let r = go(&d, "b2.csv", &fine(&[(258, 282)], &back), "front to back >= 25 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked front to back").contains("nothing is measured for 28 deg after 256 deg, where the file has a sample every 2 deg"), "{}", r.out);
    // A side lobe of -5 dB at 238 .. 244: 15 dB below the peak. Without 236 .. 246 (a step of 14 deg) the highest left is -11 dB, 21 below.
    let side = [(238, 244, -5.)];
    let r = go(&d, "s1.csv", &fine(&[], &side), "side lobe level <= -20 dB");
    assert_eq!(r.code, 3, "{}", r.out);
    let r = go(&d, "s2.csv", &fine(&[(236, 246)], &side), "side lobe level <= -20 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked side lobe level").contains("nothing is measured for 14 deg after 234 deg"), "{}", r.out);
    // A side lobe that is over the limit where samples stand is still a FAIL.
    assert_eq!(go(&d, "s3.csv", &fine(&[(236, 246)], &side), "side lobe level <= -22 dB").code, 3);
    // The top of the beam: 10 dBi at 90 deg. Without 78 .. 102 the highest left is 10 - 12 (14 / 60)^2 = 9.35 dBi at 76 and 104 deg.
    let r = go(&d, "g1.csv", &fine(&[], &[]), "gain <= 9.5 dBi");
    assert_eq!(r.code, 3, "{}", r.out);
    let r = go(&d, "g2.csv", &fine(&[(78, 102)], &[]), "gain <= 9.5 dBi");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked gain <=").contains("nothing is measured for 28 deg after 76 deg"), "{}", r.out);
    assert_eq!(go(&d, "g3.csv", &fine(&[(78, 102)], &[]), "gain >= 9 dBi").code, 0);
    // The true peak is 12 dBi at 80 and 82 deg, and the lobe of -5 dB at 256 .. 262 stands behind it: 17 dB. Without 78 .. 84 (a step of 10 deg)
    // the peak reads 10 dBi at 90 deg, and the sample behind that, -20 dB at 270 deg, gives 30 dB.
    let moved = [(80, 82, 12.), (256, 262, -5.)];
    let r = go(&d, "p1.csv", &fine(&[], &moved), "front to back >= 25 dB");
    assert_eq!(r.code, 3, "{}", r.out);
    let r = go(&d, "p2.csv", &fine(&[(78, 84)], &moved), "front to back >= 25 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked front to back").contains("nothing is measured for 10 deg after 76 deg"), "{}", r.out);
}
