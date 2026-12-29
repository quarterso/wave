//! Row 28 (round 8): `wave pattern compare SIM.csv MEASURED.csv, window -60 .. 60 deg, gap <= 1.5 dB, ...` from two files to the
//! words and the exit code. All numbers are made up. Worked a second way in Python (numpy.interp on the two grids), 22 December:
//!
//! SIM: 36 samples, 10 degree step, the pattern of tests/pattern.rs: 10 dBi at 0, 3 at 50, -4 at 110 (the highest side lobe), -25 at 180.
//!   Its 3 dB width is 66.67 deg with the bracket 60 .. 80, its side lobe level is -14 dB.
//! MEASURED: 72 samples, 5 degree step: the sim read by a straight line, plus 0.4 dB everywhere, plus 1.1 dB at 50 and 310 deg, plus 1.0 dB
//!   at 110 and 250 deg. Peak 10.4 dB, 3 dB width 66.67 deg with the bracket 60 .. 70 (30 deg is 7.9, 35 is 7.15, the 3 dB level is 7.4),
//!   side lobe level 10.4 -> -2.6 at 110 deg = -13.0 dB.
//! Window -60 .. 60: 25 angles (both grids, the ends), 12 of them between SIM samples. Gap 0.4 dB nearly everywhere and 1.5 dB at +-50.
//!   Gain difference 10.4 - 10 = 0.4. Beamwidth difference between 0 and 20 deg (brackets 60 .. 80 and 60 .. 70). Side lobe difference 1.0.
//!   Normalised (each minus its own peak): 50 deg gives (4.5 - 10.4) - (3 - 10) = 1.1, 110 deg gives 1.0, all else 0.
//! NARROW: 72 samples, 5 deg step, 10 - 0.0073 a^2 up to 60 deg: 3 dB level at 20.2435 deg, width 40.49, bracket 40 .. 50. Against the bracket
//!   60 .. 80 of the sim the difference lies between 10 and 40 deg.

mod common;
use common::{wavefront, Dir, Run};

const G: [f64; 19] = [10., 9.5, 8.5, 7.5, 6., 3., -1., -6., -10., -8., -6., -4., -7., -10., -12., -14., -16., -17., -25.];

fn gain10(a: i32) -> f64 {
    let a = a.rem_euclid(360);
    G[(if a <= 180 { a } else { 360 - a } / 10) as usize]
}

fn sim_i(a: i32) -> f64 {
    let a = a.rem_euclid(360);
    if a % 10 == 0 {
        gain10(a)
    } else {
        (gain10(a - 5) + gain10(a + 5)) / 2.
    }
}

fn meas_v(a: i32) -> f64 {
    let a = a.rem_euclid(360);
    sim_i(a) + 0.4 + if a == 50 || a == 310 { 1.1 } else { 0. } + if a == 110 || a == 250 { 1.0 } else { 0. }
}

fn narrow_v(a: i32) -> f64 {
    let a = a.rem_euclid(360);
    let a = a.min(360 - a) as f64;
    if a <= 60. {
        10. - 0.0073 * a * a
    } else {
        10. - 0.0073 * 3600. - (a - 60.) * 0.1
    }
}

fn csv(head: &str, angles: &[i32], f: &dyn Fn(i32) -> f64) -> String {
    let mut s = format!("{head}\n");
    for a in angles {
        s.push_str(&format!("{a},{:.4}\n", f(*a)));
    }
    s
}

fn sim_text() -> String {
    csv("angle_deg,gain_dbi", &(0..36).map(|i| i * 10).collect::<Vec<_>>(), &sim_i)
}

fn meas_text() -> String {
    csv("angle_deg,gain_dbi", &(0..72).map(|i| i * 5).collect::<Vec<_>>(), &meas_v)
}

fn go(d: &Dir, sim: &str, meas: &str, spec: &str) -> Run {
    let (a, b) = (d.file("sim.csv", sim), d.file("meas.csv", meas));
    wavefront(&["pattern", "compare", &a, &b, spec])
}

const ALL: &str = "window -60 .. 60 deg, gap <= 1.5 dB, gain difference <= 0.4 dB, beamwidth difference <= 25 deg, side lobe difference <= 1 dB";

#[test]
fn two_grids_gap_gain_beamwidth_and_side_lobes() {
    let d = Dir::new("pcmp1");
    let r = go(&d, &sim_text(), &meas_text(), ALL);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave pattern compare: sim.csv (36 samples) against meas.csv (72 samples)"), "{}", r.out);
    let g = r.line("gap <=");
    assert!(g.starts_with("PASS ") && g.contains("worst gap 1.50 dB at") && g.contains("50 deg") && g.contains("margin 0.00 dB") && g.contains("25 angles compared, 12 of them between samples"), "{g}");
    let g = r.line("gain difference");
    assert!(g.starts_with("PASS ") && g.contains("0.40 dB (simulated peak 10.00 dB, measured peak 10.40 dB; margin 0.00 dB)"), "{g}");
    let b = r.line("beamwidth difference");
    assert!(b.starts_with("PASS ") && b.contains("simulated 66.67 deg (between 60 and 80)") && b.contains("measured 66.67 deg (between 60 and 70)") && b.contains("between 0.00 and 20.00 deg") && b.contains("holds over the whole range"), "{b}");
    let s = r.line("side lobe difference");
    assert!(s.starts_with("PASS ") && s.contains("1.00 dB (simulated -14.00 dB at 110 deg, measured -13.00 dB at 110 deg") && s.contains("margin 0.00 dB"), "{s}");
}

#[test]
fn each_limit_just_past_its_value_fails_with_the_exit_code_3() {
    let d = Dir::new("pcmp2");
    for (spec, word, has) in [
        ("window -60 .. 60 deg, gap <= 1.49 dB", "gap <=", "2 angles are over the limit"),
        ("gain difference <= 0.39 dB", "gain difference", "margin -0.01 dB"),
        ("side lobe difference <= 0.99 dB", "side lobe difference", "margin -0.01 dB"),
    ] {
        let r = go(&d, &sim_text(), &meas_text(), spec);
        assert_eq!(r.code, 3, "{spec}: {}{}", r.out, r.err);
        let l = r.line(word);
        assert!(l.starts_with("FAIL ") && l.contains(has), "{spec}: {l}");
    }
}

#[test]
fn the_beamwidth_difference_is_judged_from_the_brackets() {
    let d = Dir::new("pcmp3");
    let narrow = csv("angle_deg,gain_dbi", &(0..72).map(|i| i * 5).collect::<Vec<_>>(), &narrow_v);
    let run = |spec: &str| go(&d, &sim_text(), &narrow, spec);
    let r = run("beamwidth difference <= 8 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    let l = r.line("beamwidth difference");
    assert!(l.starts_with("FAIL ") && l.contains("measured 40.49 deg (between 40 and 50)") && l.contains("between 10.00 and 40.00 deg") && l.contains("fails over the whole range"), "{l}");
    let r = run("beamwidth difference <= 45 deg");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("beamwidth difference").contains("holds over the whole range"), "{}", r.out);
    // A limit inside 10 .. 40 cannot be told: the 3 dB points are between samples.
    let r = run("beamwidth difference <= 20 deg");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("lies inside it"), "{}", r.out);
    // This file has no side lobe (the gain only falls): the side lobe difference is Not checked, not 0.
    let r = run("side lobe difference <= 3 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("no side lobe"), "{}", r.out);
}

#[test]
fn normalised_compares_the_shapes_and_other_units_are_not_compared() {
    let d = Dir::new("pcmp4");
    let rel = csv("angle_deg,gain_db", &(0..72).map(|i| i * 5).collect::<Vec<_>>(), &meas_v);
    let r = go(&d, &sim_text(), &rel, "window -60 .. 60 deg, gap <= 1.5 dB, gain difference <= 0.4 dB, side lobe difference <= 1 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("gap <=").starts_with("Not checked ") && r.line("gap <=").contains("dBi is against an isotropic radiator"), "{}", r.out);
    assert!(r.line("gain difference").starts_with("Not checked "), "{}", r.out);
    assert!(r.line("side lobe difference").starts_with("PASS "), "the side lobe level is relative: {}", r.out);
    let spec = "window -60 .. 60 deg, gap <= 1.1 dB, gain difference <= 0.4 dB, normalised";
    let r = go(&d, &sim_text(), &rel, spec);
    assert_eq!(r.code, 5, "{}", r.out);
    let g = r.line("gap <=");
    assert!(g.starts_with("PASS ") && g.contains("worst gap 1.10 dB") && g.contains("margin 0.00 dB"), "{g}");
    assert!(r.line("gain difference").contains("normalised: each pattern is taken minus its own peak"), "{}", r.out);
    let r = go(&d, &sim_text(), &rel, "window -60 .. 60 deg, gap <= 1.09 dB, normalised");
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn angles_named_another_way_give_the_same_answer() {
    let d = Dir::new("pcmp5");
    let neg = csv("Theta (deg),Gain (dBi)", &(0..72).map(|i| -180 + i * 5).collect::<Vec<_>>(), &meas_v);
    let r = go(&d, &sim_text(), &neg, ALL);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("gap <=").contains("worst gap 1.50 dB"), "{}", r.out);
    // Closed with 360 equal to 0, and out of order.
    let mut a: Vec<i32> = (0..=72).map(|i| i * 5).collect();
    a.reverse();
    let closed = csv("angle_deg,gain_dbi", &a, &meas_v);
    let r = go(&d, &sim_text(), &closed, ALL);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn a_file_is_never_read_across_a_hole_or_outside_its_own_angles() {
    let d = Dir::new("pcmp6");
    // 40 .. 60 left out of the measured file: its step from 35 to 65 is 30 deg, more than three times its median of 5.
    let holed: Vec<i32> = (0..72).map(|i| i * 5).filter(|a| ![40, 45, 50, 55, 60].contains(a)).collect();
    let t = csv("angle_deg,gain_dbi", &holed, &meas_v);
    let r = go(&d, &sim_text(), &t, "window -60 .. 60 deg, gap <= 1.5 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("a step of 30 deg") && r.line("Not checked").contains("wider than three times its median step"), "{}", r.out);
    // The angles that could be compared still count: 0.4 dB is past a limit of 0.3 and that stays a FAIL.
    let r = go(&d, &sim_text(), &t, "window -60 .. 60 deg, gap <= 0.3 dB");
    assert_eq!(r.code, 3, "{}", r.out);
    // A half turn: nothing at -30 deg (330 is past its last angle, 180) and it is not read there.
    let half = csv("angle_deg,gain_dbi", &(0..=36).map(|i| i * 5).collect::<Vec<_>>(), &meas_v);
    let r = go(&d, &sim_text(), &half, "window -30 .. 30 deg, gap <= 1.5 dB, gain difference <= 1 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("gap <=").contains("no points at -30 deg and is never read outside its own angles"), "{}", r.out);
    assert!(r.line("gain difference").contains("not a full turn"), "{}", r.out);
}

#[test]
fn a_gap_needs_its_window_and_a_cut_file_is_not_a_pass() {
    let d = Dir::new("pcmp7");
    let r = go(&d, &sim_text(), &meas_text(), "gap <= 1.5 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("gap <=").contains("no window was typed"), "{}", r.out);
    let cut = meas_text().trim_end().to_string();
    let r = go(&d, &sim_text(), &cut, ALL);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
    let r = go(&d, &sim_text(), &meas_text(), &format!("{ALL}, normalised"));
    assert_eq!(r.code, 5, "gain is not compared when normalised: {}", r.out);
    let r = go(&d, &sim_text(), &meas_text(), "window -60 .. 60 deg, gap <= 1.5 dB, --json");
    assert_eq!(r.code, 2, "an option inside the limit is not a limit: {}", r.out);
    let f1 = d.file("a.csv", &sim_text());
    let f2 = d.file("b.csv", &meas_text());
    let r = wavefront(&["pattern", "compare", &f1, &f2, "window -60 .. 60 deg, gap <= 1.5 dB", "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.trim_start().starts_with('{') && r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}

#[test]
fn bad_input_is_refused_with_exit_code_2() {
    let d = Dir::new("pcmp8");
    let good = sim_text();
    let ok = ALL;
    let mut bad: Vec<(String, String, &str)> = vec![];
    let head = "angle_deg,gain_dbi\n";
    let row = |i: i32| format!("{},{}\n", i * 10, 10 - i % 5);
    let body: String = (0..12).map(row).collect();
    for (name, text, why) in [
        ("empty file", String::new(), "no header line"),
        ("header only", head.to_string(), "no data rows"),
        ("NaN gain", format!("{head}{body}120,NaN\n"), "is not a number"),
        ("infinite gain", format!("{head}{body}120,inf\n"), "is not a number"),
        ("blank cell", format!("{head}{body}120,\n"), "blank"),
        ("text in a number", format!("{head}{body}120,high\n"), "is not a number"),
        ("comma decimal", format!("{head}{body}120,1,5\n"), "has 3 cells"),
        ("two gains at one angle", format!("{head}{body}0,3\n"), "two different gains"),
        ("no unit in the heading", "angle_deg,gain\n0,1\n".to_string(), "unit"),
        ("radians", "angle_rad,gain_dbi\n0,1\n".to_string(), "radians"),
        ("a third column", "angle_deg,gain_dbi,phase\n0,1,2\n".to_string(), "columns"),
    ] {
        bad.push((name.to_string(), text, why));
    }
    for (name, text, why) in &bad {
        let r = go(&d, &good, text, ok);
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{name}: {}", r.err);
    }
    for (spec, why) in [
        ("window -60 .. 60 deg, gap >= 1 dB", "takes <="),
        ("window -60 .. 60 deg, gap <= 1 deg", "in dB"),
        ("window -60 .. 60 deg, gap <= -1 dB", "0 or more"),
        ("window 60 .. -60 deg, gap <= 1 dB", "rises from a start"),
        ("window 0 .. 400 deg, gap <= 1 dB", "at most 360"),
        ("window -60 .. 60, gap <= 1 dB", "in degrees"),
        ("window -60 .. 60 deg, window 0 .. 10 deg, gap <= 1 dB", "two windows"),
        ("window -60 .. 60 deg, gap <= 1 dB, gap <= 2 dB", "given twice"),
        ("window -60 .. 60 deg, flatness <= 1 dB", "not a quantity of pattern compare"),
        ("window -60 .. 60 deg, gap 1 dB", "no >= or <="),
        ("beamwidth difference <= 5 dB", "in degrees"),
        ("window -60 .. 60 deg", "needs a limit"),
    ] {
        let r = go(&d, &good, &meas_text(), spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let r = wavefront(&["pattern", "compare", "/nonexistent/a.csv", "/nonexistent/b.csv", ALL]);
    assert_eq!(r.code, 2, "{}", r.err);
    let f = d.file("only.csv", &good);
    let r = wavefront(&["pattern", "compare", &f]);
    assert_eq!(r.code, 2, "one file is not two: {}", r.err);
}

#[test]
fn a_measured_pattern_with_few_points_in_the_window_is_no_pass() {
    let d = Dir::new("pcmp-few");
    // 12 samples, one every 30 degrees, equal to the simulation where they stand: in -40 .. 40 only three of them, and a lobe of the
    // real antenna between them would not be seen.
    let coarse = csv("angle_deg,gain_dbi", &(0..12).map(|i| i * 30).collect::<Vec<_>>(), &sim_i);
    let r = go(&d, &sim_text(), &coarse, "window -40 .. 40 deg, gap <= 3 dB");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("gap <=").contains("the measured file has 3 samples in the window"), "{}", r.out);
    // A gap that is over the limit at a sample stays a FAIL.
    let off = csv("angle_deg,gain_dbi", &(0..12).map(|i| i * 30).collect::<Vec<_>>(), &|a| sim_i(a) - 6.);
    let r = go(&d, &sim_text(), &off, "window -40 .. 40 deg, gap <= 3 dB");
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn a_peak_is_not_compared_across_a_hole_in_the_measurement() {
    let d = Dir::new("pcmp-hole");
    // The sim without its samples from 100 to 260 deg: 180 deg with nothing in them, where a higher lobe could stand.
    let kept: Vec<i32> = (0..36).map(|i| i * 10).filter(|a| !(100..=260).contains(a)).collect();
    let holed = csv("angle_deg,gain_dbi", &kept, &gain10);
    let r = go(&d, &sim_text(), &holed, "gain difference <= 0.5 dB");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("gain difference").starts_with("Not checked "), "{}", r.out);
    let r = go(&d, &sim_text(), &holed, "window -60 .. 60 deg, gap <= 0.5 dB, normalised");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    // 1 dB above the sim at its highest sample already: no missing sample can bring the two peaks within 0.5 dB.
    let high = csv("angle_deg,gain_dbi", &kept, &|a| gain10(a) + 1.);
    let r = go(&d, &sim_text(), &high, "gain difference <= 0.5 dB");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
}

/// A made-up beam in steps of 2 deg, its peak at 90 deg, by the angle a from the peak: 10 - 12 (a / 60)^2 up to 90 deg (a beam of 60 deg), up from -17 by
/// 0.2 dB a degree to -11 at 120 deg (the side lobe, 21 dB below the peak), then down by 0.15 dB a degree. `up` is added everywhere, the
/// angles 238 .. 244 read `lobe` when it is given, and the angles from `lost.0` to `lost.1` are left out.
fn fine(up: f64, lobe: Option<f64>, lost: (i32, i32)) -> String {
    let mut s = String::from("angle_deg,gain_dbi\n");
    for x in (0..180).map(|i| i * 2).filter(|x| *x < lost.0 || *x > lost.1) {
        let d = (x - 90).abs();
        let a = f64::from(d.min(360 - d));
        let rule = if a <= 90. {
            10. - 12. * (a / 60.) * (a / 60.)
        } else if a <= 120. {
            -17. + (a - 90.) * 0.2
        } else {
            -11. - (a - 120.) * 0.15
        };
        let g = lobe.filter(|_| (238..=244).contains(&x)).unwrap_or(rule);
        s.push_str(&format!("{x},{:.4}\n", g + up));
    }
    s
}

#[test]
fn a_part_that_an_even_measurement_lost_is_not_compared() {
    let d = Dir::new("pcmp-lost");
    let whole = (-2, -2);
    let sim = fine(0., None, whole);
    // The measured pattern has a side lobe of -5 dB, 15 dB below its peak: 6 dB from the 21 of the sim. Without 236 .. 246 (a step of 14 deg,
    // under a quarter of the beam) it reads 21 as well, a difference of 0.
    let spec = "side lobe difference <= 1 dB";
    assert_eq!(go(&d, &sim, &fine(0., None, whole), spec).code, 0);
    assert_eq!(go(&d, &sim, &fine(0., Some(-5.), whole), spec).code, 3);
    let r = go(&d, &sim, &fine(0., Some(-5.), (236, 246)), spec);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked side lobe difference").contains("nothing is measured for 14 deg after 234 deg in the measured file"), "{}", r.out);
    // The measured peak is 11 dB, 1 dB over the sim. Without 78 .. 102 the highest sample left is 11 - 12 (14 / 60)^2 = 10.35 dB: 0.35 dB over.
    let spec = "gain difference <= 0.5 dB";
    assert_eq!(go(&d, &sim, &fine(0.4, None, whole), spec).code, 0);
    assert_eq!(go(&d, &sim, &fine(1., None, whole), spec).code, 3);
    let r = go(&d, &sim, &fine(1., None, (78, 102)), spec);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked gain difference").contains("nothing is measured for 28 deg after 76 deg in the measured file"), "{}", r.out);
}

/// The measured beam has a top of 12 dBi at 86 .. 92 deg, so its 3 dB level is 9 dBi and its beam is 32 to 36 deg wide, against 60 to 64 of the sim.
/// Without 86 .. 92 (a step of 10 deg) the beam read 60 to 64 deg as well, and a difference of at most 4 deg held.
#[test]
fn a_beam_that_lost_its_top_is_not_compared() {
    let d = Dir::new("pcmp-top");
    let whole = (-2, -2);
    let sim = fine(0., None, whole);
    let mut high = fine(0., None, whole);
    for (x, g) in [(86, "9.9467"), (88, "9.9867"), (90, "10.0000"), (92, "9.9867")] {
        let row = format!("\n{x},{g}\n");
        assert!(high.contains(&row), "{x}");
        high = high.replace(&row, &format!("\n{x},12.0000\n"));
    }
    let spec = "beamwidth difference <= 5 deg";
    assert_eq!(go(&d, &sim, &fine(0., None, whole), spec).code, 0);
    assert_eq!(go(&d, &sim, &high, spec).code, 3);
    let r = go(&d, &sim, &fine(0., None, (86, 92)), spec);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked beamwidth difference").contains("nothing is measured for 10 deg after 84 deg"), "{}", r.out);
}
