//! `wave edge` with MTF50, MTF50P, MTF30 and MTF20, in cy/px, cy/mm and LW/PH, through the real program.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir};
use drawn::Drawn;

const ALL: [usize; 4] = [0, 0, 100, 100];

/// A picture of 100 x 100 pixels with one edge.
fn one(d: &Dir, name: &str, mtf50: f64) -> String {
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, mtf50);
    p.save(&d.0.join(name))
}

/// The number of a line such as "MTF50 of the edge: 0.2501 cy/px, ...".
fn first(out: &str, name: &str) -> f64 {
    let l = out.lines().find(|l| l.starts_with(&format!("{name} of the edge: "))).unwrap_or_else(|| panic!("no {name} in {out}"));
    l.split(": ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap()
}

/// The number before a unit in the line of MTF50.
fn before(out: &str, unit: &str) -> f64 {
    let l = out.lines().find(|l| l.starts_with("MTF50 of the edge: ")).unwrap_or_else(|| panic!("no MTF50 in {out}"));
    l.split(&format!(" {unit}")).next().unwrap().rsplit(' ').next().unwrap().parse().unwrap()
}

// By formula: with MTF50 = 0.25, MTF30 = 0.25 x root(ln(1 / 0.3) / ln 2) = 0.3295 and MTF20 = 0.25 x root(ln 5 / ln 2) = 0.3809. A blur without
// sharpening has its peak at zero, so MTF50P is MTF50. With pixels of 3.45 um 0.25 cy/px are 72.46 cy/mm, and with 2592 lines 1296 LW/PH.
#[test]
fn an_edge_gives_the_mtf50_of_the_formula_in_every_unit() {
    let d = Dir::new("sharp-formula");
    let file = one(&d, "a.png", 0.25);
    let r = wavefront(&["edge", &file, "whole picture, linear, pixel 3.45 um, picture height 2592 px"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    for (name, want) in [("MTF50", 0.25), ("MTF50P", 0.25), ("MTF30", 0.3295), ("MTF20", 0.3809)] {
        assert!((first(&r.out, name) - want).abs() < 0.002, "{name} is not {want}: {}", r.out);
    }
    assert!((before(&r.out, "cy/mm") - 72.46).abs() < 0.6, "{}", r.out);
    assert!((before(&r.out, "LW/PH") - 1296.).abs() < 10., "{}", r.out);
}

// The published pair of numbers: 0.2890 cy/px is 1498.2 LW/PH (https://docs.imatest.com/docs/sfr_multiroiplot, a camera with 2592 lines). By
// hand 2 x 0.2890 x 2592 = 1498.2. The edge here is drawn, with that MTF50.
#[test]
fn a_published_mtf50_is_the_published_number_of_line_widths() {
    let d = Dir::new("sharp-lwph");
    let file = one(&d, "a.png", 0.289);
    let go = |line: &str| wavefront(&["edge", &file, &format!("whole picture, linear, picture height 2592 px{line}")]);
    let r = go("");
    assert!((before(&r.out, "LW/PH") - 1498.2).abs() < 8., "{}", r.out);
    let r = go(", mtf50 >= 1400 LW/PH, mtf50p >= 700 LP/PH, mtf50 1400 .. 1600 lw/ph");
    assert!(r.code == 0 && r.out.contains("PASS MTF50:") && r.out.contains("PASS MTF50P:"), "{}{}", r.out, r.err);
    let r = go(", mtf50 >= 1600 LW/PH");
    assert!(r.code == 3 && r.out.contains("FAIL MTF50:") && r.out.contains("against >= 1600 LW/PH"), "{}{}", r.out, r.err);
    let r = go(", mtf50 >= 1498.2 LW/PH");
    assert!(r.code == 5 && r.out.contains("Too close to call"), "{}{}", r.out, r.err);
}

// The published comparison (https://www.imatest.com/docs/validating_slanted_edge): one blurred edge of about 203 x 275 pixels, about 5 deg, levels from about 22 to
// 220 of 255, gamma 1. Two programs read MTF50 as 0.202 and 0.205 cy/px. That picture is not here, so this is NOT a comparison with it: it is an edge
// drawn to the same description with an MTF50 of 0.202 by formula. Read from 0.200 to 0.207 it would stand between the two programs.
#[test]
fn an_edge_like_the_published_one_reads_between_the_two_published_numbers() {
    let d = Dir::new("sharp-public");
    let mut p = Drawn::grey(203, 275);
    p.edge([0, 0, 203, 275], 0.202);
    for v in &mut p.v {
        *v = ((22. + (*v - 0.2) / 0.6 * 198.).round()) / 255.;
    }
    let file = p.save(&d.0.join("a.png"));
    let r = wavefront(&["edge", &file, "whole picture, linear"]);
    let v = first(&r.out, "MTF50");
    assert!((0.200..=0.207).contains(&v) && (v - 0.202).abs() < 0.001, "{}{}", r.out, r.err);
}

// A sharpened edge: 1.8 exp(-2 pi^2 0.6^2 f^2) - 0.8 exp(-2 pi^2 1.5^2 f^2) has its peak of 1.245 at 0.166 cy/px, half of its value at zero at 0.4245 and half
// of its peak at 0.3865. The two must not be mixed up.
#[test]
fn a_sharpened_edge_has_a_lower_mtf50p_than_mtf50() {
    let d = Dir::new("sharp-peak");
    let mut p = Drawn::grey(100, 100);
    p.sharpened(ALL, 0.6, 1.5);
    let file = p.save(&d.0.join("a.png"));
    let r = wavefront(&["edge", &file, "whole picture, linear"]);
    assert!((first(&r.out, "MTF50") - 0.4245).abs() < 0.003, "{}", r.out);
    assert!((first(&r.out, "MTF50P") - 0.3865).abs() < 0.003, "{}", r.out);
}

// What must not pass, and what is refused: a limit over the value, a limit without its unit, LW/PH without the height, cy/mm without the pitch.
#[test]
fn a_soft_edge_fails_and_a_limit_that_says_too_little_is_refused() {
    let d = Dir::new("sharp-not");
    let file = one(&d, "a.png", 0.25);
    let go = |line: &str| wavefront(&["edge", &file, &format!("whole picture, linear, {line}")]);
    let r = go("mtf50 >= 0.3 cy/px");
    assert!(r.code == 3 && r.out.contains("FAIL MTF50:") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    // The machine reads the same.
    let j = wavefront(&["edge", &file, "--json", "whole picture, linear, mtf50 >= 0.3 cy/px"]);
    assert!(j.code == 3 && j.out.contains("\"result\":\"FAIL\"") && j.out.contains("\"exit_code\":3"), "{}{}", j.out, j.err);
    for (wrong, why) in [
        ("mtf50 >= 0.2", "say the unit"),
        ("mtf50 >= 1300 LW/PH", "picture height"),
        ("mtf50 >= 60 cy/mm", "pixel pitch"),
        ("mtf50 >= 1.2 cy/px", "up to 1 cy/px"),
        ("mtf45 >= 0.2 cy/px", "is not read"),
        ("picture height 3 px", "picture height 2592 px"),
        ("mtf 0.25 cy/px >= 3", "from 0 to 1"),
    ] {
        let r = go(wrong);
        assert!(r.code == 2 && r.err.contains(why), "{wrong}: {}{}", r.out, r.err);
    }
}

/// The ends of the doubt of MTF50: "MTF50 of the edge: 0.2501 cy/px, 0.2431 to 0.2571 cy/px with its doubt".
fn ends(out: &str) -> (f64, f64) {
    let l = out.lines().find(|l| l.starts_with("MTF50 of the edge: ")).unwrap_or_else(|| panic!("no MTF50 in {out}"));
    let mut w = l.split(", ").nth(1).unwrap().split(' ');
    let lo = w.next().unwrap().parse().unwrap();
    (lo, w.nth(1).unwrap().parse().unwrap())
}

#[test]
fn a_dead_pixel_away_from_the_edge_is_left_out_and_told() {
    let d = Dir::new("sharp-dead");
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    p.v[20 * 100 + 21] = 0.;
    p.v[70 * 100 + 85] = 1.;
    let file = p.save(&d.0.join("dead.png"));
    let r = wavefront(&["edge", &file, "whole picture, linear, mtf50 >= 0.24 cy/px"]);
    assert!(r.code == 0 && r.out.contains("PASS MTF50"), "{}{}", r.out, r.err);
    assert!(r.out.contains("2 pixels at the lowest or highest value, away from the edge, left out: x 21 y 20, x 85 y 70"), "{}", r.out);
    let r = wavefront(&["edge", &file, "whole picture, linear"]);
    assert!((first(&r.out, "MTF50") - 0.25).abs() < 0.002, "{}", r.out);
}

// What must not pass: a bright side or a dark side that is cut off as a whole. One dead pixel in the rise has tests of its own below.
#[test]
fn a_cut_off_rise_stops_the_answer() {
    let d = Dir::new("sharp-cut");
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    let good = p.v.clone();
    p.v = good.iter().map(|v| (v * 1.3).min(1.)).collect();
    let burnt = p.save(&d.0.join("burnt.png"));
    p.v = good.iter().map(|v| (v - 0.25).max(0.)).collect();
    let black = p.save(&d.0.join("black.png"));
    for file in [&burnt, &black] {
        let r = wavefront(&["edge", file, "whole picture, linear, mtf50 >= 0.1 cy/px"]);
        assert!(r.code == 5 && r.out.contains("the rise of the edge") && !r.out.contains("PASS"), "{file}: {}{}", r.out, r.err);
    }
}

// The case of a reader: one dead pixel on the edge itself, at y 50, where the edge lies at x 49.7. All others at its distance are near 0.6 of the range, so it is
// no cut-off light. The MTF50 is 0.25 by formula. A copy of the method in Python reads 0.2501 with the pixel left out and 0.2502 without it.
#[test]
fn a_lone_dead_or_hot_pixel_in_the_rise_does_not_take_the_answer_away() {
    let d = Dir::new("sharp-lone");
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    let good = p.v.clone();
    let go = |file: &str, line: &str| wavefront(&["edge", file, &format!("whole picture, linear{line}")]);
    let dead = "Warning: 1 pixel in or beside the rise of the edge was left out: x 50 y 50. It is at the lowest or highest value and does not fit";
    p.v[50 * 100 + 50] = 0.;
    let file = p.save(&d.0.join("dead.png"));
    let r = go(&file, ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 0 && r.out.contains("PASS MTF50") && r.out.contains(dead), "{}{}", r.out, r.err);
    assert!((first(&go(&file, "").out, "MTF50") - 0.25).abs() < 0.002);
    assert_eq!(go(&file, ", mtf50 >= 0.28 cy/px").code, 3);
    // One of them away from the edge is told as before.
    p.v[70 * 100 + 85] = 1.;
    let r = go(&p.save(&d.0.join("both.png")), ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 0 && r.out.contains(dead) && r.out.contains("1 pixel at the lowest or highest value, away from the edge, left out: x 85 y 70"), "{}{}", r.out, r.err);
    // A dead one and a hot one, at y 20 where the edge lies at x 47.0.
    p.v[70 * 100 + 85] = good[70 * 100 + 85];
    p.v[20 * 100 + 48] = 1.;
    let r = go(&p.save(&d.0.join("two.png")), ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 0 && r.out.contains("2 pixels in or beside the rise of the edge were left out: x 48 y 20, x 50 y 50"), "{}{}", r.out, r.err);
    // An edge that lies level: the same picture with x and y changed over.
    let level = Drawn { w: 100, h: 100, v: (0..100 * 100).map(|i| p.v[i % 100 * 100 + i / 100]).collect() };
    let r = go(&level.save(&d.0.join("level.png")), ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 0 && r.out.contains("x 20 y 48, x 50 y 50"), "{}{}", r.out, r.err);
    // With noise of 1 % of full scale.
    p.v.clone_from(&good);
    p.noise(0.01, 5);
    p.v[50 * 100 + 50] = 1.;
    let r = go(&p.save(&d.0.join("noise.png")), ", mtf50 >= 0.2 cy/px");
    assert!(r.code == 0 && r.out.contains(dead), "{}{}", r.out, r.err);
}

// One dead pixel at x 51 y 50, 1.3 pixels from the edge. The true MTF50 is 0.25 by formula. A copy of the method in Python reads 0.2502. Without the dead pixel the
// doubt goes from 0.2466 to 0.2538. With the lowest, the middle and the highest value that fit there put back, it goes from 0.2405 to 0.2598. The limit 0.1 is
// far below all of that, and 0.249 is inside.
#[test]
fn a_limit_near_the_value_is_not_checked_when_a_pixel_was_left_out() {
    let d = Dir::new("sharp-lone-near");
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    p.v[50 * 100 + 51] = 0.;
    let file = p.save(&d.0.join("dead.png"));
    let go = |line: &str| wavefront(&["edge", &file, &format!("whole picture, linear{line}")]);
    let r = go(", mtf50 >= 0.1 cy/px");
    assert!(r.code == 0 && r.out.contains("PASS MTF50") && r.out.contains("was left out: x 51 y 50"), "{}{}", r.out, r.err);
    // What was seen is told, and not that it is a dead pixel.
    assert!(r.out.contains("The picture does not show the cause"), "{}", r.out);
    let (lo, hi) = ends(&go("").out);
    assert!((lo - 0.2405).abs() < 0.001 && (hi - 0.2598).abs() < 0.001, "{lo} to {hi}");
    for near in ["mtf50 >= 0.249 cy/px", "mtf50 <= 0.249 cy/px", "mtf 0.25 cy/px >= 0.495", "mtf 0.25 cy/px <= 0.505"] {
        let r = go(&format!(", {near}"));
        assert!(r.code == 5 && r.out.contains("Too close to call") && !r.out.contains("PASS") && !r.out.contains("FAIL"), "{near}: {}{}", r.out, r.err);
    }
    assert_eq!(go(", mtf50 >= 0.3 cy/px").code, 3);
}

/// The edge with an MTF50 of 0.25 and noise, and the same with one pixel at full white or black.
fn lone_in_noise(sd: f64, seed: u64, x: usize, v: f64) -> (Drawn, Drawn) {
    let draw = || {
        let mut p = Drawn::grey(100, 100);
        p.edge(ALL, 0.25);
        p.noise(sd, seed);
        p
    };
    let (whole, mut hurt) = (draw(), draw());
    hurt.v[50 * 100 + x] = v;
    (whole, hurt)
}

// What must not happen: a limit that is too close to call becomes a verdict because a pixel was left out. By a copy of the method in Python, MTF50 at least:
//   the picture with all its pixels 0.2039, with one left out 0.2176, and with the bound on what that changed 0.2029.
// So 0.21 passed by the missing pixel alone. The other tile, without noise, has 0.2466 to 0.2538. Its mean with the first one is 0.2321 at the least without the
// bound and 0.2247 with it, and the lowest over the highest 0.771 and 0.708.
#[test]
fn a_left_out_pixel_never_makes_a_verdict_of_a_close_call() {
    let d = Dir::new("sharp-lone-close");
    let (whole, hurt) = lone_in_noise(0.02, 23, 49, 1.);
    let (a, b) = (whole.save(&d.0.join("whole.png")), hurt.save(&d.0.join("hurt.png")));
    let go = |file: &str, line: &str| wavefront(&["edge", file, &format!("whole picture, linear, {line}")]);
    for file in [&a, &b] {
        let r = go(file, "mtf50 >= 0.21 cy/px");
        assert!(r.code == 5 && r.out.contains("Too close to call") && !r.out.contains("PASS"), "{file}: {}{}", r.out, r.err);
        assert_eq!(go(file, "mtf50 >= 0.19 cy/px").code, 0, "{file}");
        assert_eq!(go(file, "mtf50 >= 0.31 cy/px").code, 3, "{file}");
    }
    assert!(go(&b, "mtf50 >= 0.21 cy/px").out.contains("was left out: x 49 y 50"));
    // Groups of regions follow the same rule.
    let mut two = Drawn::grey(200, 100);
    two.edge([100, 0, 100, 100], 0.25);
    for (y, row) in hurt.v.chunks(100).enumerate() {
        two.v[200 * y..200 * y + 100].copy_from_slice(row);
    }
    let file = two.save(&d.0.join("two.png"));
    let list = d.file("r.csv", "name,x,y,width,height,group\nA,0,0,100,100,centre\nB,100,0,100,100,centre\n");
    let go = |line: &str| wavefront(&["edge", &file, &format!("regions {list}, linear, {line}")]);
    for near in ["centre mean mtf50 >= 0.2285 cy/px", "weighted mean mtf50 >= 0.2285 cy/px", "centre minimum mtf50 >= 0.21 cy/px", "min over max mtf50 >= 0.75"] {
        let r = go(near);
        assert!(r.code == 5 && r.out.contains("Too close to call") && !r.out.contains("PASS") && r.out.contains("Warning, region A: 1 pixel in or beside"), "{near}: {}{}", r.out, r.err);
    }
    let r = go("centre mean mtf50 >= 0.21 cy/px, weighted mean mtf50 >= 0.21 cy/px, centre minimum mtf50 >= 0.19 cy/px, min over max mtf50 >= 0.65");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // The MTF at one frequency. At 0.375 cy/px the noise is so strong that the least is 0 with all pixels, and 0.075 with one left out.
    let (_, hurt) = lone_in_noise(0.03, 22, 50, 0.);
    let r = wavefront(&["edge", &hurt.save(&d.0.join("at.png")), "whole picture, linear, mtf 0.375 cy/px >= 0.05"]);
    assert!(r.code == 5 && r.out.contains("was left out: x 50 y 50") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
}

// What only looks like one: two that touch, three in the area, one that the camera has smeared over its neighbors, and one in a picture that is cut off itself.
#[test]
fn a_damaged_or_clipped_edge_with_a_dead_pixel_stays_not_checked() {
    let d = Dir::new("sharp-damaged");
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    let good = p.v.clone();
    let at = |x: usize, y: usize| y * 100 + x;
    let set = |more: &[(usize, f64)]| {
        let mut v = good.clone();
        more.iter().for_each(|(i, part)| v[*i] *= part);
        v
    };
    let mut burnt: Vec<f64> = good.iter().map(|v| (v * 1.3).min(1.)).collect();
    burnt[at(50, 50)] = 0.;
    for (name, v) in [
        ("touching", set(&[(at(50, 50), 0.), (at(51, 50), 0.)])),
        ("three", set(&[(at(50, 50), 0.), (at(48, 20), 0.), (at(52, 80), 0.)])),
        ("smeared", set(&[(at(50, 50), 0.), (at(49, 50), 0.75), (at(51, 50), 0.75), (at(50, 49), 0.75), (at(50, 51), 0.75)])),
        ("burnt", burnt),
        // Two more far from the edge: then none is looked at, and the reason must not say that the pixels round it are changed.
        ("far", set(&[(at(50, 50), 0.), (at(10, 20), 0.), (at(90, 70), 0.)])),
    ] {
        p.v = v;
        let r = wavefront(&["edge", &p.save(&d.0.join(format!("{name}.png"))), "whole picture, linear, mtf50 >= 0.1 cy/px"]);
        assert!(r.code == 5 && r.out.contains("the rise of the edge") && !r.out.contains("PASS"), "{name}: {}{}", r.out, r.err);
        assert_eq!(r.out.contains("the pixels round it are changed too"), name == "smeared", "{name}: {}", r.out);
        assert_eq!(r.out.contains("no more than two pixels"), name == "far", "{name}: {}", r.out);
    }
}

// Forty pictures of one edge, each with its own noise of 0.7 % of full scale. The stated doubt has to hold the true 0.25 cy/px nearly always (95 of 100 is
// what it is made for; 36 of 40 are asked), and it may not be several times wider than what the forty readings really scatter.
#[test]
fn the_doubt_is_as_wide_as_the_real_scatter_and_not_many_times_wider() {
    let d = Dir::new("sharp-scatter");
    let (mut read, mut wide, mut holds) = (vec![], 0., 0);
    for seed in 1..=40 {
        let mut p = Drawn::grey(100, 100);
        p.edge(ALL, 0.25);
        p.noise(0.007, seed);
        let r = wavefront(&["edge", &p.save(&d.0.join(format!("{seed}.png"))), "whole picture, linear"]);
        let (lo, hi) = ends(&r.out);
        read.push(first(&r.out, "MTF50"));
        wide += (hi - lo) / 2. / 40.;
        holds += usize::from((lo..=hi).contains(&0.25));
    }
    let mean = read.iter().sum::<f64>() / 40.;
    let sd = (read.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 39.).sqrt();
    assert!(holds >= 36, "{holds} of 40 hold the true value");
    assert!(wide > 1.5 * sd && wide < 4. * sd, "the doubt is {wide} and the scatter {sd}");
}

// The published example of a pass/fail file (https://docs.imatest.com/docs/passfail; it writes its two frequencies as .25 and .125 LP/mm, here they are taken as cy/px): a weighted mean of 0.1329 against at least 0.13 passes; an MTF of 0.1526 in the
// centre and 0.1827 outside against 0.2 fail; 0.5578 and 0.5272 against 0.2 pass. The edges are drawn to have these numbers, and the words must be the same.
#[test]
fn a_published_pass_fail_example_gets_the_same_words() {
    let d = Dir::new("sharp-passfail");
    // The MTF50 of a Gaussian blur that has the MTF m at f.
    let of = |m: f64, f: f64| f * (2_f64.ln() / (1. / m).ln()).sqrt();
    let list = d.file("r.csv", "name,x,y,width,height,group\nC,0,0,100,100,centre\nO1,100,0,100,100,corner\nO2,200,0,100,100,corner\n");
    let go = |name: &str, centre: f64, outer: f64, line: &str| {
        let mut p = Drawn::grey(300, 100);
        p.edge([0, 0, 100, 100], centre);
        p.edge([100, 0, 100, 100], outer);
        p.edge([200, 0, 100, 100], outer);
        wavefront(&["edge", &p.save(&d.0.join(name)), &format!("regions {list}, linear, {line}")])
    };
    let r = go("a.png", 0.132_948, 0.132_948, "weighted mean mtf50p >= 0.13 cy/px");
    assert!(r.code == 0 && r.out.contains("PASS weighted mean MTF50P"), "{}{}", r.out, r.err);
    let r = go("b.png", of(0.152_593, 0.25), of(0.182_715, 0.25), "centre mean mtf 0.25 cy/px >= 0.2, corner mean mtf 0.25 cy/px >= 0.2");
    assert!(r.code == 3 && r.out.contains("FAIL centre mean mtf 0.25 cy/px") && r.out.contains("FAIL corner mean mtf 0.25 cy/px"), "{}{}", r.out, r.err);
    let r = go("c.png", of(0.557_788, 0.125), of(0.527_161, 0.125), "centre mean mtf 0.125 cy/px >= 0.2, corner mean mtf 0.125 cy/px >= 0.2");
    assert!(r.code == 0 && r.out.contains("PASS centre mean mtf 0.125 cy/px") && r.out.contains("PASS corner mean mtf 0.125 cy/px"), "{}{}", r.out, r.err);
    // The lowest over the highest MTF50P: 0.7628 against 0.5 passes there.
    let r = go("d.png", 0.17, 0.17 * 0.762_827, "min over max mtf50p >= 0.5");
    assert!(r.code == 0 && r.out.contains("PASS min over max MTF50P: 0.76"), "{}{}", r.out, r.err);
}

// Uneven light. By formula the MTF50 is 0.25 whatever the light does. When the light falls by 10 % from the dark side to the bright side, the MTF at zero reads too
// low and MTF50 reads 0.258, so a limit of 0.254 would pass by the light alone. That must not happen.
#[test]
fn uneven_light_does_not_pass_a_limit() {
    let d = Dir::new("sharp-light");
    let draw = |name: &str, across: f64, down: f64| {
        let mut p = Drawn::grey(100, 100);
        p.edge(ALL, 0.25);
        p.shade(across, down);
        p.save(&d.0.join(name))
    };
    let file = draw("across.png", 0.1, 0.);
    let go = |file: &str, line: &str| wavefront(&["edge", file, &format!("whole picture, linear, {line}")]);
    let r = go(&file, "mtf50 >= 0.254 cy/px");
    assert!(r.code == 5 && r.out.contains("Too close to call") && r.out.contains("the light beside the edge is uneven"), "{}{}", r.out, r.err);
    assert_eq!(go(&file, "mtf50 >= 0.24 cy/px").code, 0);
    assert_eq!(go(&file, "mtf50 >= 0.28 cy/px").code, 3);
    // Light that falls by 20 % from top to bottom, along the edge, is no noise: a good edge still gets its answer.
    let r = go(&draw("down.png", 0., 0.2), "mtf50 >= 0.235 cy/px");
    assert!(r.code == 0 && r.out.contains("PASS MTF50"), "{}{}", r.out, r.err);
}

// At a slope of 1 in 4 all rows fall on the same four places in a pixel. This edge has an MTF of 0.500 at 0.5 cy/px by formula and reads 0.512, so 0.501 must not pass.
#[test]
fn an_edge_at_a_slope_of_one_in_four_has_a_wider_doubt() {
    let d = Dir::new("sharp-slope");
    let mut p = Drawn::grey(100, 100);
    p.at_angle(ALL, 0.5, 0.25_f64.atan().to_degrees());
    let file = p.save(&d.0.join("a.png"));
    let go = |limit: &str| wavefront(&["edge", &file, &format!("whole picture, linear, mtf 0.5 cy/px >= {limit}")]);
    let r = go("0.501");
    assert!(r.code == 5 && r.out.contains("Too close to call"), "{}{}", r.out, r.err);
    assert_eq!(go("0.48").code, 0);
    assert_eq!(go("0.55").code, 3);
}

// A sensor that is full at 0.7 of the 16 bit range. The dark side has noise and the bright side has none. Cut off there, the edge reads 0.32 and not 0.25.
#[test]
fn a_bright_side_cut_off_below_the_top_of_16_bit_is_not_checked() {
    let d = Dir::new("sharp-full");
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    p.noise(0.004, 1);
    let good = p.save(&d.0.join("good.png"));
    for v in &mut p.v {
        *v = (*v).min(0.7);
    }
    let full = p.save(&d.0.join("full.png"));
    let r = wavefront(&["edge", &good, "whole picture, linear, mtf50 >= 0.23 cy/px"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = wavefront(&["edge", &full, "whole picture, linear, mtf50 >= 0.23 cy/px"]);
    assert!(r.code == 5 && r.out.contains("the rise of the edge") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    // One brighter pixel, a hot one or dust, does not make the rest of that side good.
    p.v[20 * 100 + 90] = 0.8;
    let speck = p.save(&d.0.join("speck.png"));
    let r = wavefront(&["edge", &speck, "whole picture, linear, mtf50 >= 0.23 cy/px"]);
    assert!(r.code == 5 && r.out.contains("the rise of the edge") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    // A quiet sensor of 10 bit in a file of 16: most of each side has one value, and a few pixels lie one step off. That is not cut off.
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    p.noise(0.24 / 1023., 1);
    for v in &mut p.v {
        // The light of both sides lies near a step: 0.2 is 205.1 of them and 0.8 is 818.9.
        *v = (*v * 1023. + 0.5).round() * 64. / 65535.;
    }
    let quiet = p.save(&d.0.join("quiet.png"));
    let r = wavefront(&["edge", &quiet, "whole picture, linear, mtf50 >= 0.22 cy/px"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

/// The picture as a PNG of 8 bit.
fn eight(p: &Drawn, path: &std::path::Path) -> String {
    let bytes: Vec<u8> = p.v.iter().map(|v| (v.clamp(0., 1.) * 255.).round() as u8).collect();
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), p.w as u32, p.h as u32);
    e.set_color(png::ColorType::Grayscale);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().unwrap();
    w.write_image_data(&bytes).unwrap();
    drop(w);
    path.to_string_lossy().into_owned()
}

// The same in 8 bit, where the camera was full at 0.7 of 255. The edge has an MTF50 of 0.25 by formula, so a limit of 0.28 fails. Clipped, it looks sharper
// (0.32 in the test above) and passed. With noise the answer is Not checked. Without noise nothing in the file can tell, and the clipping is named.
#[test]
fn a_clipped_8_bit_picture_does_not_pass_in_silence() {
    let d = Dir::new("sharp-full-8");
    for noise in [0.004, 0.005, 0.] {
        let mut p = Drawn::grey(100, 100);
        p.edge(ALL, 0.25);
        p.noise(noise, 1);
        let good = eight(&p, &d.0.join(format!("good-{noise}.png")));
        for v in &mut p.v {
            *v = (*v).min(0.7);
        }
        let full = eight(&p, &d.0.join(format!("full-{noise}.png")));
        let go = |file: &str, limit: &str| wavefront(&["edge", file, &format!("whole picture, linear, mtf50 >= {limit} cy/px")]);
        assert_eq!(go(&good, "0.28").code, 3, "{noise}");
        let r = go(&good, "0.22");
        assert!(r.code == 0 && r.out.contains("clipped") == (noise == 0.), "{noise}: {}{}", r.out, r.err);
        let r = go(&full, "0.28");
        assert!(r.out.contains("clipped"), "{noise}: {}{}", r.out, r.err);
        if noise > 0. {
            assert!(r.code == 5 && r.out.contains("the rise of the edge") && !r.out.contains("PASS"), "{noise}: {}{}", r.out, r.err);
        } else {
            assert!(r.out.contains("Warning: the bright side is 178 of 255") || r.out.contains("Warning: the bright side is 179 of 255"), "{}", r.out);
        }
        // A few brighter pixels, dust or hot ones, change nothing about that: 200 of 255, and one that is full.
        let mut specks = Drawn { w: p.w, h: p.h, v: p.v.clone() };
        for (at, v) in [(20 * 100 + 90, 200. / 255.), (60 * 100 + 85, 200. / 255.), (80 * 100 + 92, 1.)] {
            specks.v[at] = v;
            let file = eight(&specks, &d.0.join(format!("speck-{noise}-{at}.png")));
            let r = go(&file, "0.28");
            if noise > 0. {
                assert!(r.code == 5 && r.out.contains("the rise of the edge") && !r.out.contains("PASS"), "{noise} {at}: {}{}", r.out, r.err);
            } else {
                assert!(r.out.contains("Warning: the bright side is 17"), "{noise} {at}: {}{}", r.out, r.err);
            }
        }
    }
    // A quiet side that is not cut off: much of it is at 205 of 255 and a few pixels are at 206. One step above is noise, not dust.
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    for v in &mut p.v {
        if *v > 0.5 {
            *v += 0.2 / 255.;
        }
    }
    p.noise(0.45 / 255., 1);
    let near = eight(&p, &d.0.join("near.png"));
    let r = wavefront(&["edge", &near, "whole picture, linear, mtf50 >= 0.22 cy/px"]);
    assert!(r.code == 0 && !r.out.contains("clipped"), "{}{}", r.out, r.err);
    // Each region says it for itself.
    let mut p = Drawn::grey(100, 100);
    p.edge(ALL, 0.25);
    let file = eight(&p, &d.0.join("one.png"));
    let list = d.file("r.csv", "name,x,y,width,height,group\nC,0,0,100,100,centre\n");
    let r = wavefront(&["edge", &file, &format!("regions {list}, linear, mtf50 >= 0.22 cy/px")]);
    assert!(r.code == 0 && r.out.contains("Warning, region C: the bright side is 204 of 255"), "{}{}", r.out, r.err);
}

// No published table of this error was found, so the proof is the formula: the edge has an MTF50 of 0.33 whatever its bow. Read along a straight line, a copy
// of the method in Python gives 0.3221, 0.3000 and 0.2423 for a bow of 0.5, 1 and 2 pixels in 100 rows, and 0.330 along the curve.
#[test]
fn a_bowed_edge_is_told_and_does_not_fail_by_its_bow_alone() {
    let d = Dir::new("sharp-bow");
    for (bow, straight) in [(0., 0.33), (0.5, 0.3221), (1., 0.3), (2., 0.2423)] {
        let mut p = Drawn::grey(100, 100);
        p.bent(ALL, 0.33, bow);
        let file = p.save(&d.0.join(format!("{bow}.png")));
        let go = |line: &str| wavefront(&["edge", &file, &format!("whole picture, linear{line}")]);
        let r = go("");
        let told: f64 = r.out.lines().next().unwrap().split("bowed by ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
        assert!((told - bow).abs() < 0.03, "{bow}: {}", r.out);
        assert!((first(&r.out, "MTF50") - straight).abs() < 0.003, "{bow}: {}", r.out);
        assert_eq!(r.out.contains("Warning: the edge is bowed"), bow > 0., "{bow}: {}", r.out);
        let r = go(", fit curve");
        assert!((first(&r.out, "MTF50") - 0.33).abs() < 0.003 && !r.out.contains("Warning"), "{bow}: {}", r.out);
        assert_eq!(go(", fit curve, mtf50 >= 0.31 cy/px").code, 0, "{bow}");
        // What must not pass, whatever the bow.
        for fit in ["", ", fit curve"] {
            let r = go(&format!("{fit}, mtf50 >= 0.36 cy/px"));
            assert!(r.code == 3 && !r.out.contains("PASS"), "{bow}{fit}: {}{}", r.out, r.err);
        }
        // Read straight, the two that are bent most miss the limit by their bow alone: that is no PASS and no FAIL.
        if bow >= 1. {
            let r = go(", mtf50 >= 0.31 cy/px");
            assert!(r.code == 5 && r.out.contains("Too close to call"), "{bow}: {}{}", r.out, r.err);
        }
    }
}
