//! Row 104 (round 8): `wave eyebox EYE.csv, reference peak, level 50 %, width >= 8 mm` from brightness at eye positions.
//! Made-up line, x from -8 to 8 mm in steps of 2: luminance 20 80 190 280 300 290 200 90 25 (nit). Reference peak: 300 at x = 0.
//! Level 50 % = 150: the samples -4 .. 4 hold (190 .. 200), -6 (80) and 6 (90) do not. Inner width 4 - (-4) = 8, outer 6 - (-6) = 12. The two
//! crossings: -4 - (190 - 150)/(190 - 80) x 2 = -4.7273 and 4 + (200 - 150)/(200 - 90) x 2 = 4.9091, so 9.6364 mm.
//! Level 25 % = 75: -6 .. 6 hold; inner 12, outer 16, crossings -6 - (80 - 75)/(80 - 20) x 2 = -6.1667 and 6 + (90 - 75)/(90 - 25) x 2 = 6.4615: 12.6282.
//! Level 5 % = 15: everything holds, the run reaches both ends: at least 16 mm. Drop 3 dB: 300 x 10^-0.3 = 150.356: 9.6234 mm.
//! Grid (made up): x = -4, -2, 0, 2, 4 and y = -6, -3, 0, 3, 6, luminance = fx(x) x fy(y), fx = 100 200 300 200 100, fy = 0.2 0.6 1 0.7 0.3.
//! Peak 300 at (0, 0). Level 150. Width at y = 0: 100 200 300 200 100: inner 4, outer 8, crossings -3 and 3: 6. Height at x = 0:
//! 60 180 300 210 90: inner 6, outer 12, crossings -3 - (180 - 150)/(180 - 60) x 3 = -3.75 and 3 + (210 - 150)/(210 - 90) x 3 = 4.5: 8.25.
//! Checked in Python (python3, plain arithmetic) on 22 December.

mod common;
use common::{wavefront, Dir, Run};

const V1: [f64; 9] = [20., 80., 190., 280., 300., 290., 200., 90., 25.];

fn line(v: &[f64]) -> String {
    let mut s = "x_mm,luminance_nit\n".to_string();
    for (i, b) in v.iter().enumerate() {
        s.push_str(&format!("{},{}\n", -8 + 2 * i as i32, b));
    }
    s
}

fn grid(ys: &[(f64, f64)]) -> String {
    let fx = [100., 200., 300., 200., 100.];
    let mut s = "x_mm,y_mm,luminance_nit\n".to_string();
    for (y, fy) in ys {
        for (i, f) in fx.iter().enumerate() {
            s.push_str(&format!("{},{},{}\n", -4 + 2 * i as i32, y, (f * fy * 1e6_f64).round() / 1e6));
        }
    }
    s
}

/// The same brightness with a sample halfway between every two, by a straight line.
fn halved(v: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = vec![v[0]];
    for w in v.windows(2) {
        out.push(((w[0].0 + w[1].0) / 2., (w[0].1 + w[1].1) / 2.));
        out.push(w[1]);
    }
    out
}

fn fine_line(v: &[f64]) -> String {
    let p: Vec<(f64, f64)> = v.iter().enumerate().map(|(i, b)| (-8. + 2. * i as f64, *b)).collect();
    halved(&p).iter().fold("x_mm,luminance_nit\n".to_string(), |s, (x, b)| s + &format!("{x},{b}\n"))
}

/// The grid with a sample every 1 mm along x.
fn fine_grid(ys: &[(f64, f64)]) -> String {
    let xs = halved(&[(-4., 100.), (-2., 200.), (0., 300.), (2., 200.), (4., 100.)]);
    let mut s = "x_mm,y_mm,luminance_nit\n".to_string();
    for (y, fy) in ys {
        for (x, f) in &xs {
            s.push_str(&format!("{x},{y},{}\n", (f * fy * 1e6_f64).round() / 1e6));
        }
    }
    s
}

const YS: [(f64, f64); 5] = [(-6., 0.2), (-3., 0.6), (0., 1.0), (3., 0.7), (6., 0.3)];

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("eye.csv", text);
    wavefront(&["eyebox", &f, spec])
}

/// Bright from -20 to 20 mm with a sample every 0.5 mm, and none from 2 to 8 mm: a dark band there would not be seen.
#[test]
fn a_run_with_samples_missing_in_it_is_no_pass() {
    let d = Dir::new("ebhole");
    let bright = |lost: std::ops::Range<i32>| (-50..=50).filter(|i| !lost.contains(i)).fold("x_mm,luminance_nit\n".to_string(), |s, i| s + &format!("{},{}\n", f64::from(i) / 2., if i == 0 { 101 } else if i.abs() <= 40 { 100 } else { 10 }));
    assert_eq!(go(&d, &bright(0..0), "reference peak, level 50 %, width >= 30 mm").code, 0);
    let r = go(&d, &bright(5..16), "reference peak, level 50 %, width >= 30 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured from 2 to 8 mm"), "{}", r.out);
}

#[test]
fn width_by_level_as_a_bracket_with_a_straight_line_figure() {
    let d = Dir::new("eb1");
    let r = go(&d, &line(&V1), "reference peak, level 50 %, width >= 8 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave eyebox: eye.csv (9 eye positions, brightness in nit, x only)"), "{}", r.out);
    let l = r.line("eyebox width");
    assert!(l.starts_with("PASS ") && l.contains("9.64 mm by a straight line (between 8.00 mm, the samples inside, and 12.00 mm, the first samples outside; 5 samples from -4 to 4 mm; level 150 nit); margin 0.00 mm on the inner width"), "{l}");
    assert!(r.out.contains("reference: the sample at x 0 mm with 300 nit; level 50 % of the reference = 150 nit"), "{}", r.out);
    let r = go(&d, &line(&V1), "reference peak, level 25 %, width >= 12 mm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("eyebox width").contains("12.63 mm by a straight line (between 12.00 mm, the samples inside, and 16.00 mm"), "{}", r.out);
    let r = go(&d, &line(&V1), "reference peak, drop 3 dB, width >= 8 mm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("eyebox width").contains("9.62 mm by a straight line (between 8.00 mm") && r.out.contains("drop 3 dB below the reference = 150.356"), "{}", r.out);
}

#[test]
fn a_limit_inside_the_bracket_is_not_checked_and_one_past_it_fails() {
    let d = Dir::new("eb2");
    let r = go(&d, &line(&V1), "reference peak, level 50 %, width >= 10 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the limit of 10 mm lies inside the bracket"), "{}", r.out);
    let r = go(&d, &line(&V1), "reference peak, level 50 %, width >= 12 mm");
    assert_eq!(r.code, 5, "the outer width reaches 12 but the inner does not: {}", r.out);
    let r = go(&d, &line(&V1), "reference peak, level 50 %, width >= 12.5 mm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("margin -0.50 mm on the outer width"), "{}", r.out);
}

#[test]
fn a_run_that_reaches_the_edge_of_the_measurement_is_at_least_and_never_fails() {
    let d = Dir::new("eb3");
    let r = go(&d, &line(&V1), "reference peak, level 5 %, width >= 14 mm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("at least 16.00 mm: the run reaches the end of what was measured (9 samples from -8 to 8 mm; level 15 nit), so a larger eyebox may lie beyond it"), "{}", r.out);
    let r = go(&d, &line(&V1), "reference peak, level 5 %, width >= 20 mm");
    assert_eq!(r.code, 5, "a larger eyebox may lie beyond: {}", r.out);
    assert!(r.line("Not checked").contains("is not reached by what was measured, and more may lie beyond"), "{}", r.out);
    // One side open: the left end is the first sample.
    let left = "x_mm,luminance_nit\n-6,300\n-5,275\n-4,250\n-3,225\n-2,200\n0,100\n2,50\n4,20\n6,10\n";
    let r = go(&d, left, "reference at x -6 mm, level 50 %, width >= 3 mm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("at least 4.00 mm"), "{}", r.out);
    for lim in ["5", "100"] {
        let r = go(&d, left, &format!("reference at x -6 mm, level 50 %, width >= {lim} mm"));
        assert_eq!(r.code, 5, "{lim}: {}", r.out);
    }
}

#[test]
fn a_peak_at_the_edge_of_everything_measured_gives_no_pass() {
    let d = Dir::new("eb4");
    let rising = fine_line(&[10., 20., 40., 80., 120., 160., 200., 240., 300.]);
    let r = go(&d, &rising, "reference peak, level 50 %, width >= 5 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("at least 6.00 mm") && r.line("Not checked").contains("at the edge of what was measured: the true peak may be higher"), "{}", r.out);
    // A reference that the person types is theirs.
    let r = go(&d, &rising, "reference at x 8 mm, level 50 %, width >= 5 mm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("at least 6.00 mm"), "{}", r.out);
    // Too high a peak seen is still a fail only when the bracket is closed.
    let r = go(&d, &rising, "reference peak, level 50 %, width >= 7 mm");
    assert_eq!(r.code, 5, "{}", r.out);
}

#[test]
fn only_the_run_around_the_reference_counts() {
    let d = Dir::new("eb5");
    // 200 at -6 and 260 at 6 are above the level but cut off from the reference by 40 and 50.
    let t = "x_mm,luminance_nit\n-6,200\n-4,40\n-2,260\n0,300\n2,280\n4,50\n6,260\n";
    let r = go(&d, t, "reference peak, level 50 %, width >= 5 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("between 4.00 mm, the samples inside, and 8.00 mm") && r.line("Not checked").contains("3 samples from -2 to 2 mm"), "{}", r.out);
}

#[test]
fn a_grid_gives_width_along_x_and_height_along_y() {
    let d = Dir::new("eb6");
    // Samples 2 and 3 mm apart in a run of 4 and 6 mm are too far apart for a PASS. The same grid with a sample between every two holds:
    // -3 .. 3 along x (150 is at the level), and -3 .. 4.5 along y.
    let g = grid(&YS);
    let r = go(&d, &g, "reference peak, level 50 %, width >= 4 mm, height >= 6 mm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let r = go(&d, &fine_grid(&halved(&YS)), "reference peak, level 50 %, width >= 4 mm, height >= 6 mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("(81 eye positions, brightness in nit, x and y)"), "{}", r.out);
    let w = r.line("eyebox width");
    assert!(w.starts_with("PASS ") && w.contains("6.00 mm by a straight line (between 6.00 mm, the samples inside, and 8.00 mm, the first samples outside; 7 samples from -3 to 3 mm; level 150 nit)"), "{w}");
    let h = r.line("eyebox height");
    assert!(h.starts_with("PASS ") && h.contains("8.25 mm by a straight line (between 7.50 mm, the samples inside, and 10.50 mm, the first samples outside; 6 samples from -3 to 4.5 mm; level 150 nit)"), "{h}");
    let r = go(&d, &g, "reference at x 0 mm y 0 mm, level 50 %, height >= 13 mm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("margin -1.00 mm on the outer width"), "{}", r.out);
    // Only three y positions: no line of 5 samples along y.
    let g3 = fine_grid(&[(-3., 0.6), (0., 1.0), (3., 0.7)]);
    let r = go(&d, &g3, "reference peak, level 50 %, width >= 4 mm, height >= 6 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("eyebox height").contains("only 3 samples lie on the line along y through the reference: at least 5 are needed"), "{}", r.out);
    assert!(r.line("eyebox width").starts_with("PASS "), "{}", r.out);
    // A height needs the y column.
    let r = go(&d, &line(&V1), "reference peak, level 50 %, height >= 6 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the file has no y_mm column"), "{}", r.out);
}

#[test]
fn a_reference_that_cannot_be_used_is_not_checked() {
    let d = Dir::new("eb7");
    let r = go(&d, &line(&[20., 80., 190., 280., 300., 300., 200., 90., 25.]), "reference peak, level 50 %, width >= 4 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("2 samples share the highest value 300: say which is the reference"), "{}", r.out);
    let r = go(&d, &line(&V1), "reference at x 1 mm, level 50 %, width >= 4 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("no sample lies at x 1 mm: a reference is a measured eye position, and none is picked near it"), "{}", r.out);
    let r = go(&d, &line(&[0., 80., 190., 280., 300., 290., 200., 90., 25.]), "reference at x -8 mm, level 50 %, width >= 4 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the reference brightness is 0"), "{}", r.out);
    let r = go(&d, &grid(&YS), "reference at x 0 mm, level 50 %, width >= 4 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the file has y_mm: the reference needs its y"), "{}", r.out);
    let r = go(&d, &line(&V1), "reference at x 0 mm y 0 mm, level 50 %, width >= 4 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    // Fewer than 5 samples on the line.
    let r = go(&d, "x_mm,luminance_nit\n-2,100\n0,300\n2,100\n", "reference peak, level 50 %, width >= 1 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("only 3 samples lie on the line along x"), "{}", r.out);
}

#[test]
fn every_part_of_the_line_is_typed_and_bad_files_are_refused() {
    let d = Dir::new("eb8");
    let base = line(&V1);
    for (spec, why) in [
        ("level 50 %, width >= 8 mm", "the reference is not typed"),
        ("reference peak, width >= 8 mm", "the level is not typed"),
        ("reference peak, level 50 %", "no limit"),
        ("reference peak, drop 30 %, width >= 8 mm", "write level 70 %"),
        ("reference peak, drop -1 dB, width >= 8 mm", "0 or more"),
        ("reference peak, drop 3, width >= 8 mm", "0 or more"),
        ("reference peak, level 0 %, width >= 8 mm", "above 0 and at most 100"),
        ("reference peak, level 120 %, width >= 8 mm", "above 0 and at most 100"),
        ("reference peak, level 50, width >= 8 mm", "above 0 and at most 100"),
        ("reference peak, level 50 %, drop 3 dB, width >= 8 mm", "two levels"),
        ("reference peak, reference at x 0 mm, level 50 %, width >= 8 mm", "two references"),
        ("reference nearest, level 50 %, width >= 8 mm", "never assumed"),
        ("reference at 0 mm, level 50 %, width >= 8 mm", "reference at x 0 mm y 0 mm"),
        ("reference at x 0 cm, level 50 %, width >= 8 mm", "in mm"),
        ("reference peak, level 50 %, width <= 8 mm", "takes >="),
        ("reference peak, level 50 %, width >= 8", "length above 0 in mm"),
        ("reference peak, level 50 %, width >= 0 mm", "length above 0 in mm"),
        ("reference peak, level 50 %, width >= 8 mm, width >= 9 mm", "given twice"),
        ("reference peak, level 50 %, depth >= 8 mm", "not a quantity of eyebox"),
        ("reference peak, level 50 %, width 8 mm", "no >= or <="),
    ] {
        let r = go(&d, &base, spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let spec = "reference peak, level 50 %, width >= 8 mm";
    let head = "x_mm,luminance_nit\n";
    for (name, text, why) in [
        ("empty file", String::new(), "no heading line"),
        ("header only", head.to_string(), "no data rows"),
        ("NaN", format!("{head}0,NaN\n"), "is not a number"),
        ("infinity", format!("{head}0,inf\n"), "is not a number"),
        ("blank", format!("{head}0,\n"), "blank"),
        ("text", format!("{head}0,bright\n"), "is not a number"),
        ("decimal comma", format!("{head}0,2,5\n"), "3 cells"),
        ("a position twice", format!("{head}0,100\n0,120\n"), "is given twice; nothing is averaged"),
        ("negative brightness", format!("{head}0,-5\n"), "below 0"),
        ("no x column", "luminance_nit\n5\n".to_string(), "no x_mm"),
        ("no brightness column", "x_mm\n5\n".to_string(), "exactly one brightness column"),
        ("two brightness columns", "x_mm,luminance_nit,luminance_relative\n0,5,5\n".to_string(), "exactly one brightness column"),
        ("brightness without a unit", "x_mm,luminance\n0,5\n".to_string(), "not one that this command reads"),
        ("an unknown column", "x_mm,z_mm,luminance_nit\n0,0,5\n".to_string(), "not one that this command reads"),
        ("x in inches", "x_in,luminance_nit\n0,5\n".to_string(), "not one that this command reads"),
        ("a column twice", "x_mm,x_mm,luminance_nit\n0,0,5\n".to_string(), "stands twice"),
    ] {
        let r = go(&d, &text, spec);
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{name}: {}", r.err);
    }
    let cut = base.trim_end().to_string();
    let r = go(&d, &cut, spec);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
    let r = wavefront(&["eyebox", "/nonexistent/e.csv", spec]);
    assert_eq!(r.code, 2, "{}", r.err);
    let f = d.file("e.csv", &base);
    let r = wavefront(&["eyebox", &f, spec, "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}

#[test]
fn a_run_with_a_wide_step_or_few_samples_in_it_is_no_pass() {
    let d = Dir::new("eb-wide");
    // Bright at -6, 0 and 6 mm, and nothing measured between: a dark band at 3 mm would not be seen.
    let r = go(&d, "x_mm,luminance_nit\n-8,20\n-7,60\n-6,280\n0,300\n6,290\n7,70\n8,20\n", "reference peak, level 50 %, width >= 10 mm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("eyebox width").contains("nothing is measured for 6"), "{}", r.out);
    // The same line with a sample every 2 mm holds, and a line that is too short stays a FAIL whatever its steps are.
    let r = go(&d, "x_mm,luminance_nit\n-8,20\n-7,60\n-6,280\n-4,285\n-2,295\n0,300\n2,298\n4,294\n6,290\n7,70\n8,20\n", "reference peak, level 50 %, width >= 10 mm");
    assert_eq!(r.code, 0, "{}", r.out);
    let r = go(&d, "x_mm,luminance_nit\n-8,20\n-7,60\n-6,280\n0,300\n6,290\n7,70\n8,20\n", "reference peak, level 50 %, width >= 15 mm");
    assert_eq!(r.code, 3, "{}", r.out);
}
