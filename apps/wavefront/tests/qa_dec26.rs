//! Three faults that a person like an optics engineer found on 26 December: a picture clipped below 255 with little noise, a square of the chart that was not
//! found and left the means, and a limit on the largest distortion over the field. Each fault is looked for at every door that gives the same kind of answer.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{one, refused, wavefront, Dir, Run};
use drawn::Drawn;

// ---------------------------------------------------------------- a picture that is clipped below 255 or above 0

/// An edge with this MTF50 whose dark side is at `lo` and whose bright side is at `hi` of 255, with noise in steps of 255.
fn levels(mtf50: f64, lo: f64, hi: f64, noise: f64) -> Drawn {
    let mut p = Drawn::grey(100, 100);
    p.edge([0, 0, 100, 100], mtf50);
    // The edge is drawn from 0.2 to 0.8.
    for v in &mut p.v {
        *v = (lo + (*v - 0.2) / 0.6 * (hi - lo)) / 255.;
    }
    p.noise(noise / 255., 1);
    p
}

/// The camera was full at `most` and black at `least`, of 255.
fn clipped(mut p: Drawn, least: f64, most: f64) -> Drawn {
    for v in &mut p.v {
        *v = v.clamp(least / 255., most / 255.);
    }
    p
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

fn whole(file: &str, limit: &str) -> Run {
    wavefront(&["edge", file, &format!("whole picture, linear, mtf50 >= {limit} cy/px")])
}

// By hand. The step goes from 25 to 275 and the camera stops at 235, which is (235 - 25) / 250 = 0.84 of the step. The edge has an MTF50 of 0.22 by its formula, so
// a limit of 0.25 fails. The clipped edge ends at once at 0.84 of its step and reads 0.28, which passed. A copy of the method in Python gives, for the last part of
// the rise (95 to 99 %) against the part before it (50 to 95 %), 0.25 to 0.32 of what a Gaussian blur has, and 0.91 to 1.04 for the same levels without clipping.
#[test]
fn an_edge_clipped_below_255_with_little_noise_is_not_checked() {
    let d = Dir::new("qa26-clip");
    for noise in [0., 0.2, 0.3] {
        // 235 and 191 of 255: the white at 0.84 of the step, 25 + (191 - 25) / 0.84 = 222.6.
        for (n, white, most) in [(1, 275., 235.), (2, 222.6, 191.)] {
            let p = clipped(levels(0.22, 25., white, noise), 0., most);
            for file in [eight(&p, &d.0.join(format!("{n}-{noise}-8.png"))), p.save(&d.0.join(format!("{n}-{noise}-16.png")))] {
                let r = whole(&file, "0.25");
                assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("clipped"), "{file}: {}{}", r.out, r.err);
            }
        }
        // The same at the dark side: black at 20, and 40 of the 250 steps under it are gone. Then at both sides, as video levels are cut to 16 and 235.
        for (n, dark, white, least, most) in [(3, -20., 230., 20., 255.), (4, -20., 275., 16., 235.)] {
            let p = clipped(levels(0.22, dark, white, noise), least, most);
            let file = eight(&p, &d.0.join(format!("{n}-{noise}.png")));
            let r = whole(&file, "0.25");
            assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("clipped"), "{file}: {}{}", r.out, r.err);
        }
    }
}

// The edge stands level, its bright side is at the top, and it is one of many: in a file of regions, in a folder and in the JSON for other programs.
#[test]
fn a_clipped_edge_is_not_checked_at_every_door() {
    let d = Dir::new("qa26-clip-doors");
    let p = clipped(levels(0.22, 25., 275., 0.2), 0., 235.);
    let mut level = Drawn::grey(100, 100);
    for y in 0..100 {
        for x in 0..100 {
            level.v[(99 - x) * 100 + y] = p.v[y * 100 + x];
        }
    }
    let r = whole(&eight(&level, &d.0.join("level.png")), "0.25");
    assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("clipped"), "{}{}", r.out, r.err);
    let lot = d.0.join("lot");
    std::fs::create_dir_all(&lot).unwrap();
    let file = eight(&p, &lot.join("7.png"));
    let list = d.file("r.csv", "name,x,y,width,height,group\nC,0,0,100,100,centre\n");
    let r = wavefront(&["edge", &file, &format!("regions {list}, linear, mtf50 >= 0.25 cy/px, centre mean mtf50 >= 0.25 cy/px")]);
    assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("clipped"), "{}{}", r.out, r.err);
    let r = wavefront(&["edge", lot.to_str().unwrap(), "units 1, whole picture, linear, mtf50 >= 0.25 cy/px"]);
    assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("clipped"), "{}{}", r.out, r.err);
    let r = wavefront(&["edge", &file, "whole picture, linear, mtf50 >= 0.25 cy/px", "--json"]);
    assert!(r.code == 5 && !r.out.contains("\"PASS\"") && r.out.contains("clipped"), "{}{}", r.out, r.err);
}

// Good pictures that look alike in their numbers: a flat and evenly lit white at 235 with the same quiet noise, and nothing clipped. Whether soft or sharp, the edge
// has its MTF50 by formula, so nine tenths of it pass and eleven tenths fail. This held before and has to stay.
#[test]
fn a_flat_white_that_is_not_clipped_stays_judged() {
    let d = Dir::new("qa26-flat");
    for (mtf50, under, over) in [(0.13, "0.115", "0.145"), (0.22, "0.2", "0.25"), (0.4, "0.36", "0.44")] {
        for noise in [0., 0.2, 0.3] {
            let p = levels(mtf50, 25., 235., noise);
            for file in [eight(&p, &d.0.join(format!("{mtf50}-{noise}-8.png"))), p.save(&d.0.join(format!("{mtf50}-{noise}-16.png")))] {
                let (good, bad) = (whole(&file, under), whole(&file, over));
                assert!(good.code == 0 && good.out.contains("PASS MTF50"), "{file}: {}{}", good.out, good.err);
                assert!(bad.code == 3 && bad.out.contains("FAIL MTF50"), "{file}: {}{}", bad.out, bad.err);
            }
        }
    }
}

// A camera that sharpens lets the light swing over its white and under its black. Both ends of such a rise are steep, and nothing is clipped. In a wide area with quiet
// sides most pixels have one value. By formula the MTF is 1.8 exp(-2 pi^2 0.8^2 f^2) - 0.8 exp(-2 pi^2 2^2 f^2), which is 1.8 x 0.4531 = 0.816 at 0.25 cy/px, so 0.5 is
// passed further up: MTF50 is over 0.25.
#[test]
fn a_sharpened_picture_is_not_called_clipped() {
    let d = Dir::new("qa26-sharpened");
    let mut p = Drawn::grey(1000, 100);
    p.sharpened([0, 0, 1000, 100], 0.8, 2.);
    let r = whole(&eight(&p, &d.0.join("s.png")), "0.25");
    assert!(r.code == 0 && r.out.contains("PASS MTF50") && r.out.contains("sharpened"), "{}{}", r.out, r.err);
}

/// An edge between these two levels of 255 that leans by `degrees` and is as sharp as a pixel lets it be, because a pixel gathers the light over its own square.
/// Across the edge that square is a trapezoid, cos + sin wide below and cos - sin wide on top. `blur`: a Gaussian of so many pixels on top of it.
fn pixel_sharp(degrees: f64, lo: f64, hi: f64, blur: f64) -> Drawn {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (wide, flat) = ((cos + sin) / 2., (cos - sin) / 2.);
    let one = move |d: f64| {
        let left = |d: f64| {
            let d = d.max(-wide);
            // The slope, then the flat part up to the middle.
            if d < -flat { (d + wide).powi(2) / (2. * (wide - flat) * cos) } else { (wide - flat) / (2. * cos) + (d + flat) / cos }
        };
        if d <= 0. { left(d) } else { 1. - left(-d) }
    };
    // The Gaussian as 41 points up to 4 standard deviations to both sides.
    let points: Vec<(f64, f64)> = (-20_i32..=20).map(|i| f64::from(i) / 5.).map(|z| (z * blur, (-z * z / 2.).exp())).collect();
    let all: f64 = points.iter().map(|p| p.1).sum();
    let mut p = Drawn::grey(100, 100);
    p.leaning([0, 0, 100, 100], degrees, 0., |d| points.iter().map(|(at, k)| k * one(d - at)).sum::<f64>() / all);
    // The edge is drawn from 0.2 to 0.8.
    for v in &mut p.v {
        *v = (lo + (*v - 0.2) / 0.6 * (hi - lo)) / 255.;
    }
    p
}

// Two pictures that have the same numbers. The first is an edge as sharp as a pixel, 25 to 235, and nothing is cut off. In a copy of the method in Python its rise
// is 1.00 pixels long and its two ends have 0.25 and 0.28 of what a Gaussian blur gives. The second has an MTF50 of 0.22 and lost 28 % of its step at both sides: the
// step is 210 / 0.44 = 477.3, from 25 - 0.28 x 477.3 = -108.6 to 235 + 133.6 = 368.6. Its rise is 0.98 pixels long, with 0.24 and 0.25, and it reads 0.62 instead of 0.22.
// So neither may pass or fail, and the answer says that it cannot be told. Near 11.3 deg the pixels of all rows fall on few places, and one end alone looks steep.
#[test]
fn an_edge_as_sharp_as_a_pixel_is_not_called_clipped() {
    let d = Dir::new("qa26-pixel");
    let soft = clipped(levels(0.22, -108.6, 368.6, 0.), 25., 235.);
    for (n, p) in [("5", pixel_sharp(5., 25., 235., 0.)), ("3", pixel_sharp(3., 25., 235., 0.)), ("11", pixel_sharp(11.3, 25., 235., 0.)), ("soft", soft)] {
        for file in [eight(&p, &d.0.join(format!("{n}-8.png"))), p.save(&d.0.join(format!("{n}-16.png")))] {
            let r = whole(&file, "0.25");
            assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("cannot be told") && !r.out.contains("clipped"), "{file}: {}{}", r.out, r.err);
        }
    }
}

// With a blur of 0.15 pixels on top, which any lens has, the ends run out: 0.60 to 0.69 in the copy in Python. By formula the MTF at f is sin(pi f) / (pi f) times
// exp(-2 pi^2 0.15^2 f^2). At 0.55 cy/px that is 0.572 x 0.874 = 0.50, so 0.5 passes and 0.6 fails.
#[test]
fn a_very_sharp_edge_with_a_little_blur_stays_judged() {
    let d = Dir::new("qa26-pixel-blur");
    for degrees in [5., 8.] {
        let p = pixel_sharp(degrees, 25., 235., 0.15);
        for file in [eight(&p, &d.0.join(format!("{degrees}-8.png"))), p.save(&d.0.join(format!("{degrees}-16.png")))] {
            let (good, bad) = (whole(&file, "0.5"), whole(&file, "0.6"));
            assert!(good.code == 0 && good.out.contains("PASS MTF50"), "{file}: {}{}", good.out, good.err);
            assert!(bad.code == 3 && bad.out.contains("FAIL MTF50"), "{file}: {}{}", bad.out, bad.err);
        }
    }
}

// ---------------------------------------------------------------- a square of the chart that was not found

/// Three rows of five dark squares of 110 pixels that lean 5 deg, 200 pixels apart, in a picture of 1000 x 600, all with an MTF50 of 0.30. The last one of the last
/// row has 0.10, and with `line` a thin dark line runs from it to the border of the picture, so that it is no square that stands apart.
fn chart(d: &Dir, name: &str, line: bool, there: impl Fn(usize, usize) -> bool) -> String {
    let mut p = Drawn::grey(1000, 600);
    p.v.fill(0.8);
    for j in 0..3 {
        for i in 0..5 {
            if there(i, j) {
                p.square((100. + 200. * i as f64, 100. + 200. * j as f64), 110., 5., if (i, j) == (4, 2) { 0.1 } else { 0.3 });
            }
        }
    }
    if line {
        for y in 498..502 {
            p.v[y * 1000 + 940..y * 1000 + 1000].fill(0.2);
        }
    }
    p.save(&d.0.join(name))
}

// By hand. In the corners lie the two outer sides of each corner square and the outer side of the squares at both ends of the middle row, ten in all. With the soft
// square the mean is (8 x 0.30 + 2 x 0.10) / 10 = 0.26 and fails 0.28. Without it the mean is 0.30 and passed. The missing square is the fifth of the third row, at
// 100 + 4 x 200 = 900 and 100 + 2 x 200 = 500.
#[test]
fn the_means_are_not_checked_when_a_square_is_missing_and_its_place_is_named() {
    let d = Dir::new("qa26-square");
    let line = "find 15 squares, linear, corner mean mtf50 >= 0.28 cy/px";
    let whole = chart(&d, "whole.png", false, |_, _| true);
    let r = wavefront(&["edge", &whole, line]);
    assert!(r.code == 3 && r.out.contains("FAIL corner mean MTF50"), "{}{}", r.out, r.err);
    let short = chart(&d, "short.png", true, |_, _| true);
    let r = wavefront(&["edge", &short, line]);
    assert!(r.code == 5 && r.out.contains("14 squares were found and 15 were typed"), "{}{}", r.out, r.err);
    let told = r.line("Not checked corner mean MTF50");
    assert!(told.contains("row 3, column 5") && told.contains("x 900, y 500") && !r.out.contains("PASS"), "{told}");
    // Everything that is made of several regions, and the name of a region, which counts the squares that were found.
    for limit in ["weighted mean mtf50 >= 0.2 cy/px", "corner minimum mtf50 >= 0.2 cy/px", "min over max mtf50 >= 0.5", "part way mean mtf50 >= 0.2 cy/px", "region r3c4 right mtf50 >= 0.2 cy/px"] {
        let r = wavefront(&["edge", &short, &format!("find 15 squares, linear, {limit}")]);
        assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("row 3, column 5"), "{limit}: {}{}", r.out, r.err);
        // Without the number nobody knows whether a square was missed.
        let r = wavefront(&["edge", &short, &format!("find squares, linear, {limit}")]);
        assert!(r.code == 5 && !r.out.contains("PASS"), "{limit}: {}{}", r.out, r.err);
    }
    // What fails already stays a FAIL: the least of 0.30 is under 0.32, and one more square can only make it less. So does a region on its own.
    let r = wavefront(&["edge", &short, "find 15 squares, linear, corner minimum mtf50 >= 0.32 cy/px"]);
    assert!(r.code == 3 && r.out.contains("FAIL corner minimum MTF50"), "{}{}", r.out, r.err);
    let r = wavefront(&["edge", &short, "find 15 squares, linear, mtf50 >= 0.32 cy/px"]);
    assert!(r.code == 3 && r.out.contains("FAIL region r1c1 left MTF50"), "{}{}", r.out, r.err);
}

// The same for one unit with two pictures, of which one misses the square, for a folder, and in the JSON.
#[test]
fn a_missing_square_leaves_the_means_open_at_every_door() {
    let d = Dir::new("qa26-square-doors");
    let line = "find 15 squares, linear, corner mean mtf50 >= 0.2 cy/px, weighted mean mtf50 >= 0.2 cy/px";
    let lot = d.0.join("lot");
    std::fs::create_dir_all(&lot).unwrap();
    let whole = chart(&d, "lot/1.png", false, |_, _| true);
    let short = chart(&d, "lot/2.png", true, |_, _| true);
    for files in [[&whole, &short], [&short, &whole]] {
        let r = wavefront(&["edge", files[0], files[1], line]);
        assert!(r.code == 5 && !r.out.contains("PASS corner mean") && !r.out.contains("PASS weighted mean"), "{}{}", r.out, r.err);
        assert!(r.line("Not checked corner mean MTF50").contains("in 2.png"), "{}", r.out);
    }
    let r = wavefront(&["edge", lot.to_str().unwrap(), &format!("units 2, {line}")]);
    assert!(r.code == 5 && r.out.contains("Not checked unit 2") && r.out.contains("PASS unit 1"), "{}{}", r.out, r.err);
    let page = d.0.join("lot.html");
    let r = wavefront(&["edge", lot.to_str().unwrap(), &format!("units 2, {line}"), "--to", page.to_str().unwrap()]);
    assert!(r.code == 5 && std::fs::read_to_string(&page).unwrap().contains("row 3, column 5"), "{}{}", r.out, r.err);
    let r = wavefront(&["edge", &short, line, "--json"]);
    assert!(r.code == 5 && !r.out.contains("\"PASS\"") && r.out.contains("row 3, column 5"), "{}{}", r.out, r.err);
    // A file of regions whose last row was cut off is short of a region too.
    let list = d.file("r.csv", "name,x,y,width,height\nA,107,62,74,66\nB,20,62,74,66\nC,62,107,66,7");
    let r = wavefront(&["edge", &whole, &format!("regions {list}, linear, weighted mean mtf50 >= 0.2 cy/px")]);
    assert!(r.code == 5 && !r.out.contains("PASS"), "{}{}", r.out, r.err);
}

// A chart that has no squares at both ends of the middle row by its design is whole with 13. In the corners lie then the 8 outer sides of the corner squares:
// (6 x 0.30 + 2 x 0.10) / 8 = 0.25.
#[test]
fn a_chart_with_empty_places_by_design_is_judged() {
    let d = Dir::new("qa26-square-good");
    let p = chart(&d, "thirteen.png", false, |i, j| j != 1 || (1..4).contains(&i));
    let go = |limit: &str| wavefront(&["edge", &p, &format!("find 13 squares, linear, corner mean mtf50 >= {limit} cy/px")]);
    let (good, bad) = (go("0.23"), go("0.27"));
    assert!(good.code == 0 && good.out.contains("PASS corner mean MTF50"), "{}{}", good.out, good.err);
    assert!(bad.code == 3 && bad.out.contains("FAIL corner mean MTF50"), "{}{}", bad.out, bad.err);
}

// ---------------------------------------------------------------- the largest distortion over the field

/// Rows of distortion in % at these fields.
fn distortion(rows: &[(&str, f64)]) -> String {
    rows.iter().map(|(f, v)| format!("distortion,,{f},{v},%\n")).collect()
}

// By hand: the size is 3.5 at field 0.7 and 1.8 at field 1.0. A limit of 2 on the largest is missed by 1.5, and the edge of the field alone would pass.
#[test]
fn the_largest_distortion_over_the_field_fails_where_it_is() {
    let rows = distortion(&[("0.7", -3.5), ("1.0", -1.8)]);
    for (i, spec) in ["distortion, whole field, <= 2 %", "distortion, fields 0 .. 1.0, <= 2 %", "distortion, Whole Field, <= 0.02 fraction", "distortion, fields 0.5 .. 1, <= 2 %"].iter().enumerate() {
        let l = one(&format!("qa26-dist-{i}"), spec, &rows);
        assert!(l.starts_with("FAIL") && l.contains("-3.5 %") && l.contains("field 0.7") && l.contains("margin -1.5"), "{l}");
    }
    // With its sign: 1.2 at field 0.5 is over 1, and -1.8 is inside -2 .. 1.
    let l = one("qa26-dist-sign", "distortion, whole field, -2 .. 1 %", &distortion(&[("0.25", 0.3), ("0.5", 1.2), ("1.0", -1.8)]));
    assert!(l.starts_with("FAIL") && l.contains("1.2 %") && l.contains("field 0.5"), "{l}");
    // One point, as before.
    assert!(one("qa26-dist-point", "distortion, field 1.0, <= 2 %", &rows).starts_with("PASS"));
}

// By hand: the largest size is 1.8 at field 1.0, so 2 % holds with 0.2 to spare. On the axis the distortion is 0 by its meaning, so that few files have a row there.
#[test]
fn the_largest_distortion_passes_only_when_the_field_was_measured() {
    let good = [("0.25", -0.3), ("0.5", -0.9), ("0.7", -1.5), ("1.0", -1.8)];
    for (i, spec) in ["distortion, whole field, <= 2 %", "distortion, fields 0 .. 1.0, <= 2 %"].iter().enumerate() {
        let run = |name: &str, rows: &[(&str, f64)]| one(&format!("qa26-dist-{name}-{i}"), spec, &distortion(rows));
        let l = run("good", &good);
        assert!(l.starts_with("PASS") && l.contains("-1.8 %") && l.contains("field 1") && l.contains("margin +0.2"), "{l}");
        assert!(run("axis", &[("0", 0.), ("0.5", -0.9), ("1.0", -1.8)]).starts_with("PASS"));
        // Rows of a usual report, without the axis.
        assert!(run("three", &[("0.5", -0.9), ("0.7", -1.5), ("1.0", -1.8)]).starts_with("PASS"));
        // What must not pass: the edge is missing, one point only, nothing below 0.7, and three points gone from the middle: a step
        // of 0.4 where the others are 0.1. A hole is a step of more than three usual ones.
        for (name, rows) in [
            ("edge", &good[..3]),
            ("one", &good[3..]),
            ("top", &[("0.7", -1.5), ("1.0", -1.8)][..]),
            ("hole", &[("0.1", 0.1), ("0.2", 0.1), ("0.3", 0.1), ("0.7", 0.1), ("0.8", 0.1), ("0.9", 0.1), ("1.0", 0.1)][..]),
            ("twice", &[("0.25", -0.3), ("0.5", -0.9), ("0.5", -1.1), ("1.0", -1.8)][..]),
            ("none", &good[..0]),
        ] {
            // An empty file is told as such, so there is always one row of something else.
            let l = one(&format!("qa26-dist-{name}-{i}"), spec, &format!("eye relief,,,12,mm\n{}", distortion(rows)));
            assert!(l.starts_with("Not checked"), "{name}: {l}");
        }
        // A row that cannot be placed and does not hold.
        let l = one(&format!("qa26-dist-loose-{i}"), spec, &format!("{}distortion,,,-2.6,%\n", distortion(&good)));
        assert!(!l.starts_with("PASS"), "{l}");
        // A row without a unit.
        let l = one(&format!("qa26-dist-bare-{i}"), spec, &format!("{}distortion,,0.6,-1,\n", distortion(&good)));
        assert!(l.starts_with("Not checked") && l.contains("no unit"), "{l}");
        // A misspelled row is one of the field too.
        let l = one(&format!("qa26-dist-spelled-{i}"), spec, &format!("{}distorsion,,0.6,-2.6,%\n", distortion(&good)));
        assert!(l.starts_with("Not checked") && l.contains("distorsion"), "{l}");
    }
}

// A field in percent or as a fraction is a part of the full field, like a plain number, so its end is 100 %. By hand: the largest size is 1.5 at 70 %, under 2, and
// nothing was measured from 70 to 100 %. With a row of 1.8 at 100 % the limit holds with 0.2 to spare, and with 2.4 it fails by 0.4.
#[test]
fn a_field_in_percent_ends_at_100() {
    let spec = "distortion, whole field, <= 2 %";
    let short = [("30 %", -0.3), ("50 %", -0.9), ("70 %", -1.5)];
    let l = one("qa26-percent-short", spec, &distortion(&short));
    assert!(l.starts_with("Not checked") && l.contains("70 to 100 %"), "{l}");
    let l = one("qa26-percent-fraction", spec, &distortion(&[("0.3 fraction", -0.3), ("0.5 fraction", -0.9), ("0.7 fraction", -1.5)]));
    assert!(l.starts_with("Not checked") && l.contains("70 to 100 %"), "{l}");
    let with = |v: f64| distortion(&[short[0], short[1], short[2], ("100 %", v)]);
    assert!(one("qa26-percent-good", spec, &with(-1.8)).starts_with("PASS"));
    assert!(one("qa26-percent-range", "distortion, fields 0 .. 100 %, <= 2 %", &with(-1.8)).starts_with("PASS"));
    let l = one("qa26-percent-bad", spec, &with(-2.4));
    assert!(l.starts_with("FAIL") && l.contains("100 %") && l.contains("margin -0.4"), "{l}");
    // More than the full field is no part of it.
    assert!(one("qa26-percent-over", spec, &distortion(&[("50 %", 0.1), ("100 %", 0.2), ("120 %", 0.3)])).starts_with("Not checked"));
    let l = one("qa26-percent-color", "lateral color, whole field, <= 5 um", "lateral color,,0 %,0,um\nlateral color,,35 %,1,um\nlateral color,,70 %,2,um\n");
    assert!(l.starts_with("Not checked") && l.contains("70 to 100 %"), "{l}");
}

// Nothing in the file says where a field in degrees ends, nor how far out a point with a name lies. A measured point that is over the limit fails all the same.
#[test]
fn a_field_in_degrees_and_points_with_names_do_not_say_where_the_field_ends() {
    let rows = distortion(&[("10 deg", -0.5), ("20 deg", -1.6), ("30 deg", -1.2)]);
    let l = one("qa26-dist-deg", "distortion, whole field, <= 2 %", &rows);
    assert!(l.starts_with("Not checked") && l.contains("fields 0 .. 30 deg"), "{l}");
    let l = one("qa26-dist-deg-bad", "distortion, whole field, <= 1.5 %", &rows);
    assert!(l.starts_with("FAIL") && l.contains("-1.6 %") && l.contains("20 deg"), "{l}");
    // The line that the answer names.
    let l = one("qa26-dist-deg-good", "distortion, fields 0 .. 30 deg, <= 2 %", &rows);
    assert!(l.starts_with("PASS") && l.contains("-1.6 %") && l.contains("20 deg"), "{l}");
    assert!(one("qa26-dist-deg-range", "distortion, fields 0 .. 30 deg, <= 1.5 %", &rows).starts_with("FAIL"));
    let l = one("qa26-dist-deg-far", "distortion, fields 0 .. 40 deg, <= 2 %", &rows);
    assert!(l.starts_with("Not checked") && l.contains("30 to 40"), "{l}");
    // Degrees are no part of the full field.
    assert!(one("qa26-dist-deg-part", "distortion, fields 0 .. 1.0, <= 2 %", &rows).starts_with("Not checked"));
    let named = |name: &str, rows: &[(&str, f64)]| one(name, "distortion, whole field, <= 2 %", &distortion(rows));
    let l = named("qa26-dist-names", &[("P1", 0.4), ("P2", -2.3), ("P3", 1.)]);
    assert!(l.starts_with("FAIL") && l.contains("P2"), "{l}");
    // The centre and one corner, and three points: a larger one can lie further out or between them.
    for (name, rows) in [("qa26-dist-names-2", &[("C", 0.), ("TL", -1.8)][..]), ("qa26-dist-names-3", &[("P1", 0.4), ("P2", -1.3), ("P3", 1.)][..])] {
        let l = named(name, rows);
        assert!(l.starts_with("Not checked") && l.contains("name"), "{l}");
    }
}

// 0 without a unit is the axis in every unit. By hand: 1.6 at 20 deg is over 1.5 by 0.1, and the largest lateral color is 4 of 5 um.
#[test]
fn a_plain_0_is_the_axis_beside_fields_in_degrees() {
    let rows = distortion(&[("0", 0.), ("10 deg", -0.5), ("20 deg", -1.6), ("30 deg", -1.2)]);
    let l = one("qa26-axis-bad", "distortion, whole field, <= 1.5 %", &rows);
    assert!(l.starts_with("FAIL") && l.contains("20 deg"), "{l}");
    assert!(one("qa26-axis-good", "distortion, fields 0 .. 30 deg, <= 2 %", &rows).starts_with("PASS"));
    let rows = "lateral color,,0,0,um\nlateral color,,15 deg,4,um\nlateral color,,30 deg,-3,um\n";
    assert!(one("qa26-axis-color", "lateral color, fields 0 .. 30 deg, <= 5 um", rows).starts_with("PASS"));
    // By hand: 100 on the axis, 60 and 31 % are all over 25. The relative illumination over a range has the same rule.
    let rows = "relative illumination,,0,100,%\nrelative illumination,,15 deg,60,%\nrelative illumination,,30 deg,31,%\n";
    assert!(one("qa26-axis-light", "relative illumination, fields 0 .. 30 deg, >= 25 %", rows).starts_with("PASS"));
    // Two units that are not 0 are still two units.
    assert!(one("qa26-axis-units", "distortion, whole field, <= 2 %", &distortion(&[("0", 0.), ("10 deg", -0.5), ("5 mm", -1.6)])).contains("more than one unit"));
}

// The axis is 0 by its meaning and says nothing of the points between, so -1, 0 and 1 are only the two ends. With one more point there is something between.
#[test]
fn the_axis_is_no_point_between_the_ends() {
    let spec = "distortion, whole field, <= 2 %";
    for (name, rows) in [("two", &[("-1", -1.2), ("1", -1.8)][..]), ("three", &[("-1", -1.2), ("0", 0.), ("1", -1.8)][..])] {
        assert!(one(&format!("qa26-between-{name}"), spec, &distortion(rows)).starts_with("Not checked"), "{name}");
    }
    assert!(one("qa26-between-good", spec, &distortion(&[("-1", -1.2), ("-0.5", -0.4), ("0.5", -0.6), ("1", -1.8)])).starts_with("PASS"));
}

// The same limit on the other quantity whose size counts at a field point. By hand: 6.1 um at field 0.7 is over 5 um by 1.1.
#[test]
fn the_largest_lateral_color_over_the_field_is_held_the_same_way() {
    let rows = |mid: &str| format!("lateral color,,0,0,um\nlateral color,,0.7,{mid},um\nlateral color,,1.0,-3.2,um\n");
    let l = one("qa26-lat-bad", "lateral color, whole field, <= 5 um", &rows("6.1"));
    assert!(l.starts_with("FAIL") && l.contains("6.1") && l.contains("field 0.7") && l.contains("margin -1.1"), "{l}");
    assert!(one("qa26-lat-good", "lateral color, fields 0 .. 1.0, <= 5 um", &rows("4.1")).starts_with("PASS"));
}

// A line that is wrong is told what can stand there.
#[test]
fn the_message_names_the_words_for_the_whole_field() {
    for (i, spec) in ["distortion, everywhere, <= 2 %", "distortion, s 0 .. 1.0, <= 2 %", "lateral color, all, <= 5 um"].iter().enumerate() {
        let e = refused(&format!("qa26-words-{i}"), spec);
        assert!(e.contains("field 0.7") && e.contains("fields 0 .. 1.0") && e.contains("whole field"), "{e}");
    }
    // These are held at one point, and the message says so.
    for (i, (spec, says)) in [("mtf, 30 lp/mm, whole field, >= 0.35", "one field point"), ("mtf, 30 lp/mm, fields 0 .. 1.0, >= 0.35", "one field point"), ("relative illumination, whole field, >= 20 %", "fields 0 .. 1.0")].iter().enumerate() {
        let e = refused(&format!("qa26-point-{i}"), spec);
        assert!(e.contains(says), "{e}");
    }
    // A range after "field" is told its own word.
    for (i, spec) in ["distortion, field 0 .. 1.0, <= 2 %", "lateral color, field 0..1.0, <= 5 um", "relative illumination, field 0 .. 1.0, >= 20 %"].iter().enumerate() {
        let e = refused(&format!("qa26-range-{i}"), spec);
        assert!(e.contains("fields 0 .. 1.0"), "{e}");
    }
    assert!(refused("qa26-range-mtf", "mtf, 30 lp/mm, field 0 .. 1.0, >= 0.35").contains("one field point"));
    for (i, spec) in ["distortion, fields 1.0 .. 0, <= 2 %", "distortion, fields 0 .. far, <= 2 %", "distortion, whole field, <= 2", "distortion, whole field, >= 2 %"].iter().enumerate() {
        refused(&format!("qa26-wrong-{i}"), spec);
    }
}
