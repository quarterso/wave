//! More answers that are known without the program: from a formula of a textbook, or worked out here in another and simpler way. And the same data
//! written in another way, which must give the same answer, or with one thing wrong in it, which must not PASS. All data are made here.
//! The commands run inside the test, through the same entry as the program, so that the whole file takes little time.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::Dir;
use drawn::Drawn;
use std::f64::consts::PI;
use wavefront::Outcome;

fn go(args: &[&str]) -> Outcome {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    wavefront::run(&args)
}

/// The exit code of a whole answer, with the output beside it when it is another one.
fn exits(r: &Outcome, code: u8, what: &str) {
    assert_eq!(r.code, code, "{what}: {}{}", r.stdout, r.stderr);
}

/// Refused or not checked, and no word PASS anywhere.
fn open(r: &Outcome, what: &str) {
    assert!((r.code == 2 || r.code == 5) && !r.stdout.contains("PASS"), "{what}: exit {} {}{}", r.code, r.stdout, r.stderr);
}

/// How many lines of the answer begin with this word.
fn count(r: &Outcome, word: &str) -> usize {
    r.stdout.lines().filter(|l| l.starts_with(word)).count()
}

fn crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// The rows from the last to the first, under the same heading.
fn upside_down(text: &str) -> String {
    let mut lines = text.lines();
    let head = lines.next().unwrap();
    let rows: Vec<&str> = lines.rev().collect();
    format!("{head}\n{}\n", rows.join("\n"))
}

/// The text with the one line that begins with `start` made anew, or left out when `new` is empty.
fn with_row(text: &str, start: &str, new: &str) -> String {
    assert_eq!(text.lines().filter(|l| l.starts_with(start)).count(), 1, "{start}");
    let new = if new.is_empty() { String::new() } else { format!("{new}\n") };
    text.lines().map(|l| if l.starts_with(start) { new.clone() } else { format!("{l}\n") }).collect()
}

/// The text as a copy that broke off inside its last number or word.
fn cut(text: &str) -> &str {
    &text[..text.len() - 2]
}

// ---------------------------------------------------------------- pictures that are not linear

/// The edge is drawn as light, with an MTF50 of 0.25 cy/px by the formula of a Gaussian blur, and is then written with the curve of IEC 61966-2-1 (sRGB)
/// or with a power of 1 / 2.2. Read back as light it is the edge that was drawn. The limits lie 4 % to each side; the doubt of the program is about 1.5 %.
/// The light goes from 0.02 to 0.9, where both curves bend: numbers that are taken for light as they stand give an MTF50 near 0.227 and miss the lower limit.
/// The two curves lie too near each other for this test to tell one from the other.
#[test]
fn an_edge_written_as_srgb_or_with_a_gamma_has_the_mtf_of_its_light() {
    let d = Dir::new("big6-light");
    let save = |name: &str, code: &dyn Fn(f64) -> f64| {
        let mut p = Drawn::grey(100, 100);
        p.edge([0, 0, 100, 100], 0.25);
        p.v.iter_mut().for_each(|v| *v = code(0.02 + (*v - 0.2) / 0.6 * 0.88));
        p.save(&d.0.join(name))
    };
    let srgb = save("srgb.png", &|v: f64| if v <= 0.0031308 { 12.92 * v } else { 1.055 * v.powf(1. / 2.4) - 0.055 });
    let gamma = save("gamma.png", &|v: f64| v.powf(1. / 2.2));
    for (picture, word) in [(&srgb, "srgb"), (&gamma, "gamma 2.2")] {
        exits(&go(&["edge", picture, &format!("whole picture, {word}, mtf50 >= 0.24 cy/px")]), 0, word);
        exits(&go(&["edge", picture, &format!("whole picture, {word}, mtf50 >= 0.26 cy/px")]), 3, word);
    }
    // How the numbers follow the light is not said, or is said in two ways, or is no number.
    for words in ["", "srgb, linear, ", "gamma, ", "gamma 2,2, "] {
        open(&go(&["edge", &srgb, &format!("whole picture, {words}mtf50 >= 0.1 cy/px")]), words);
    }
}

// ---------------------------------------------------------------- Zernike terms above order 2

/// A grid of a tenth of the radius over the whole pupil: 317 points.
fn pupil() -> Vec<(f64, f64)> {
    let grid = (-10..=10_i32).flat_map(|i| (-10..=10_i32).map(move |j| (i, j)));
    grid.filter(|(i, j)| i * i + j * j <= 100).map(|(i, j)| (f64::from(i) / 10., f64::from(j) / 10.)).collect()
}

fn wavefront_file(unit: &str, k: f64, w: impl Fn(f64, f64) -> f64) -> String {
    let rows: String = pupil().iter().map(|(x, y)| format!("{x},{y},{}\n", w(*x, *y) * k)).collect();
    format!("x,y,w_{unit}\n{rows}")
}

/// 60 nm of r^4, 30 nm of r^3 cos t and 20 nm of r^3 sin t.
fn raw(x: f64, y: f64) -> f64 {
    let r2 = x * x + y * y;
    60. * r2 * r2 + 30. * r2 * x + 20. * r2 * y
}

/// Powers of r turned into the polynomials that every book prints (Born and Wolf, table of the radial polynomials; Noll 1976; the fringe set):
///   6 r^4 - 6 r^2 + 1 = S, 3 r^3 - 2 r = C, 20 r^6 - 30 r^4 + 12 r^2 - 1 = T, 2 r^2 - 1 = D, so
///   r^4 = S / 6 + D / 2 + 1 / 3,  r^3 = C / 3 + 2 r / 3,  r^6 = T / 20 + S / 4 + 9 D / 20 + 1 / 4.
/// Fringe terms are S, C, T and D as they stand. Noll and ANSI have root 5, root 8, root 7 and root 3 in front, and 2 before r cos t, so their numbers are
/// smaller by that. Every limit lies 0.1 % beside the number.
#[test]
fn powers_of_the_radius_are_the_zernike_terms_of_the_books() {
    let d = Dir::new("big6-zernike");
    let four = d.file("four.csv", &wavefront_file("nm", 1., raw));
    let six = d.file("six.csv", &wavefront_file("nm", 1., |x, y| 200. * (x * x + y * y).powi(3)));
    let root = f64::sqrt;
    let (s, c, c2, defocus) = (60. / 6., 30. / 3., 20. / 3., 60. / 2.);
    let sets: [(&str, &str, Vec<(u32, f64)>); 5] = [
        (&four, "order 4, fringe", vec![(9, s), (7, c), (8, c2), (4, defocus), (2, 2. * c), (3, 2. * c2)]),
        (&four, "order 4, noll", vec![(11, s / root(5.)), (8, c / root(8.)), (7, c2 / root(8.)), (4, defocus / root(3.)), (2, c), (3, c2)]),
        (&four, "order 4, ansi", vec![(12, s / root(5.)), (8, c / root(8.)), (7, c2 / root(8.)), (4, defocus / root(3.)), (2, c), (1, c2)]),
        (&six, "order 6, fringe", vec![(16, 200. / 20.), (9, 200. / 4.), (4, 200. * 9. / 20.)]),
        (&six, "order 6, noll", vec![(22, 200. / 20. / root(7.)), (11, 200. / 4. / root(5.)), (4, 200. * 9. / 20. / root(3.))]),
    ];
    for (file, setup, terms) in &sets {
        let line = |k: f64| format!("{setup}{}", terms.iter().map(|(j, v)| format!(", z{j} <= {:.6} nm", v * k)).collect::<String>());
        let r = go(&["zernike", file, &line(1.001)]);
        exits(&r, 0, setup);
        assert_eq!(count(&r, "PASS "), terms.len(), "{setup}: {}", r.stdout);
        let r = go(&["zernike", file, &line(0.999)]);
        exits(&r, 3, setup);
        assert_eq!(count(&r, "FAIL "), terms.len(), "{setup}: {}", r.stdout);
    }
    // There is no astigmatism in it.
    exits(&go(&["zernike", &four, "order 4, noll, z5 .. z6 <= 0.0001 nm"]), 0, "astigmatism");
}

#[test]
fn a_wavefront_written_another_way_has_the_same_terms_and_a_damaged_one_no_pass() {
    let d = Dir::new("big6-zernike-ways");
    let (holds, misses) = ("order 4, fringe, z9 <= 10.01 nm", "order 4, fringe, z9 <= 0.00999 um");
    let run = |text: &str, line: &str| go(&["zernike", &d.file("w.csv", text), line]);
    let text = wavefront_file("nm", 1., raw);
    let ways = [("windows", crlf(&text)), ("from the last point", upside_down(&text)), ("in um", wavefront_file("um", 1e-3, raw)), ("in mm", wavefront_file("mm", 1e-6, raw))];
    for (name, text) in &ways {
        exits(&run(text, holds), 0, name);
        exits(&run(text, misses), 3, name);
    }
    // The point at (0.3, 0.4) has r = 0.5: 60 / 16 + 30 x 0.25 x 0.3 + 20 x 0.25 x 0.4 = 8 nm.
    let at = "0.3,0.4,";
    let ten_times = with_row(&text, at, "0.3,0.4,80");
    let bad = [
        ("one reading ten times too large", ten_times),
        ("blank", with_row(&text, at, "0.3,0.4,")),
        ("a decimal comma", with_row(&text, at, "0.3,0.4,8,0")),
        ("no number", with_row(&text, at, "0.3,0.4,NaN")),
        ("no unit", text.replacen("w_nm", "w", 1)),
        ("waves", text.replacen("w_nm", "w_waves", 1)),
        ("a few points only", text.lines().take(40).map(|l| format!("{l}\n")).collect()),
    ];
    for (name, text) in &bad {
        open(&run(text, holds), name);
    }
    exits(&run(cut(&text), holds), 5, "cut");
    // The norm is never guessed, and a term above the order is not there.
    open(&run(&text, "order 4, z9 <= 1000 nm"), "no norm");
    open(&run(&text, "order 3, fringe, z9 <= 1000 nm"), "no such term");
}

fn at_points(points: &[(f64, f64)], w: impl Fn(f64, f64) -> f64) -> String {
    let rows: String = points.iter().map(|(x, y)| format!("{x},{y},{}\n", w(*x, *y))).collect();
    format!("x,y,w_nm\n{rows}")
}

/// Places that nobody measured. A grid of a tenth of the radius without its middle, r < 0.45, still tells the terms apart, and so does one without the 9
/// points with x and y from 0.1 to 0.3: the limit is judged, and a warning says where the largest empty square is. The sides are counted in hundredths and a
/// point belongs to the hundredth that begins at it, so between points at -0.4 and 0.4 there are 0.79, and between 0 and 0.4 there are 0.39.
/// Without the 16 points with x and y from 0.3 to 0.6 the grid gives z9 = 10 nm to all digits too, whatever the surface does there: with a dent of 100 nm in
/// that place the whole grid gives 19 nm. That hole goes to (0.7, 0.7), r = 0.99, so it reaches the rim, and with 0.49 of the radius it is 4.8 steps wide.
#[test]
fn a_hole_in_the_points_of_a_wavefront_is_told_and_a_large_one_at_the_rim_is_no_pass() {
    let d = Dir::new("big6-zernike-hole");
    let run = |text: &str, line: &str| go(&["zernike", &d.file("w.csv", text), line]);
    let (holds, misses) = ("order 4, fringe, z9 <= 10.01 nm", "order 4, fringe, z9 <= 9.99 nm");
    let inside = |x: f64, y: f64| (0.25..0.65).contains(&x) && (0.25..0.65).contains(&y);
    let without = |gone: &dyn Fn(f64, f64) -> bool| -> String {
        let left: Vec<(f64, f64)> = pupil().into_iter().filter(|(x, y)| !gone(*x, *y)).collect();
        at_points(&left, raw)
    };
    // The whole grid, and the grid without one reading, wherever that lies, have no hole.
    let sound = |text: &str, what: &str| {
        let r = run(text, holds);
        exits(&r, 0, what);
        assert!(!r.stdout.contains("Warning"), "{what}: {}", r.stdout);
    };
    sound(&without(&|_, _| false), "whole");
    exits(&run(&wavefront_file("nm", 1., |x, y| raw(x, y) - if inside(x, y) { 100. } else { 0. }), holds), 3, "the dent is seen");
    for (name, text, says) in [
        ("the middle", without(&|x: f64, y: f64| x.hypot(y) < 0.45), ["middle at x 0.0", "a side of 0.79 of the radius"]),
        ("nine points", without(&|x: f64, y: f64| (0.05..0.35).contains(&x) && (0.05..0.35).contains(&y)), ["middle at x 0.2", "a side of 0.39 of the radius"]),
    ] {
        for (line, code, word) in [(holds, 0, "PASS "), (misses, 3, "FAIL ")] {
            let r = run(&text, line);
            exits(&r, code, name);
            assert_eq!(count(&r, word), 1, "{name}: {}", r.stdout);
            assert_eq!(count(&r, "Note: Warning: a part of the pupil holds no point"), 1, "{name}: {}", r.stdout);
            assert!(says.iter().all(|s| r.stdout.contains(s)) && r.stdout.contains("says nothing about the wavefront there"), "{name}: {}", r.stdout);
        }
    }
    let corner = without(&inside);
    let r = run(&corner, holds);
    exits(&r, 5, "a corner");
    assert!(!r.stdout.contains("PASS") && r.stdout.contains("a square that reaches the rim holds no point") && r.stdout.contains("its side is 0.49 of the radius"), "{}", r.stdout);
    // A term that is too large is so by the points that are there.
    exits(&run(&corner, misses), 3, "a corner");
    for (a, b) in [(-0.1, -0.1), (0.3, 0.4), (0., 0.)] {
        sound(&without(&|x, y| (x, y) == (a, b)), "one point is missing");
    }
    // The same on a grid of a fifth of the radius, 81 points, for each of them in turn.
    let fifth: Vec<(f64, f64)> = (-5..=5_i32).flat_map(|i| (-5..=5_i32).map(move |j| (i, j))).filter(|(i, j)| i * i + j * j <= 25).map(|(i, j)| (f64::from(i) / 5., f64::from(j) / 5.)).collect();
    assert_eq!(fifth.len(), 81);
    for gone in &fifth {
        let left: Vec<(f64, f64)> = fifth.iter().copied().filter(|p| p != gone).collect();
        sound(&at_points(&left, raw), &format!("without {gone:?}"));
    }
}

/// The usual files of a mirror telescope and of a mirror that was probed here and there: an opening of half the radius in the middle, and places strewn at
/// random, with and without that opening. The wavefront is the same one, so the terms are too.
#[test]
fn an_opening_in_the_middle_and_points_strewn_at_random_are_judged_with_a_warning() {
    let d = Dir::new("big6-zernike-usual");
    let grid = (-20..=20_i32).flat_map(|i| (-20..=20_i32).map(move |j| (i, j)));
    let ring: Vec<(f64, f64)> = grid.filter(|(i, j)| (100..=400).contains(&(i * i + j * j))).map(|(i, j)| (f64::from(i) / 20., f64::from(j) / 20.)).collect();
    let mut sets = vec![("a mirror with an opening".to_string(), ring)];
    for (many, opening) in [(150, 0.), (400, 0.), (60, 0.5), (150, 0.5), (400, 0.5)] {
        let mut seed = 1_u32;
        let mut next = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            f64::from(seed >> 8) / 8_388_608. - 1.
        };
        let mut strewn = vec![];
        while strewn.len() < many {
            let (x, y) = (next(), next());
            if (opening..=1.).contains(&x.hypot(y)) {
                strewn.push((x, y));
            }
        }
        sets.push((format!("{many} points strewn from {opening} to the rim"), strewn));
    }
    for (name, points) in &sets {
        let file = d.file("w.csv", &at_points(points, raw));
        for (limit, code, word) in [("10.01", 0, "PASS "), ("9.99", 3, "FAIL ")] {
            let r = go(&["zernike", &file, &format!("order 4, fringe, z9 <= {limit} nm")]);
            exits(&r, code, name);
            assert_eq!((count(&r, word), count(&r, "Note: Warning: a part of the pupil holds no point")), (1, 1), "{name}: {}", r.stdout);
        }
    }
}

/// 10 nm times x is 5 nm of the tilt 2 x. With the points on one side only, or about half of the pupil or more empty, the fit still gives 5 nm, but nobody
/// looked at the rest. A limit under 5 nm fails by the points that are there. The warning stands beside every answer, also without a limit. On a grid of an
/// eighth of the radius the 97 points with r < 0.7 leave no square of 2.1 steps at the rim, so there it is the only warning.
#[test]
fn a_pupil_that_is_half_empty_is_no_pass() {
    let d = Dir::new("big6-zernike-half");
    let keep = |f: &dyn Fn(f64, f64) -> bool| -> String {
        let left: Vec<(f64, f64)> = pupil().into_iter().filter(|(x, y)| f(*x, *y)).collect();
        at_points(&left, |x, _| 10. * x)
    };
    exits(&go(&["zernike", &d.file("w.csv", &keep(&|_, _| true)), "order 2, noll, z2 <= 6 nm"]), 0, "whole");
    let eighth: Vec<(f64, f64)> = (-5..=5_i32).flat_map(|i| (-5..=5_i32).map(move |j| (i, j))).filter(|(i, j)| i * i + j * j < 32).map(|(i, j)| (f64::from(i) / 8., f64::from(j) / 8.)).collect();
    assert_eq!(eighth.len(), 97);
    for (order, text, why) in [
        (2, at_points(&eighth, |x, _| 10. * x), "all points lie within 0.71 of the radius"),
        (2, keep(&|x, y| x.hypot(y) >= 0.75), "no point lies within 0.7 of the radius"),
        (2, keep(&|x, y| x.hypot(y) <= 0.7), "all points lie within 0.71 of the radius"),
        (1, keep(&|x, _| x <= 0.), "a square that reaches the rim holds no point"),
    ] {
        let file = d.file("w.csv", &text);
        let r = go(&["zernike", &file, &format!("order {order}, noll, z2 <= 6 nm")]);
        exits(&r, 5, why);
        assert!(!r.stdout.contains("PASS") && r.stdout.contains("Not checked z2") && r.stdout.contains(why), "{why}: {}", r.stdout);
        exits(&go(&["zernike", &file, &format!("order {order}, noll, z2 <= 4 nm")]), 3, why);
        for (limit, code) in [("", 0), (", z2 <= 4 nm", 3), (", z2 <= 6 nm", 5)] {
            let r = go(&["zernike", &file, &format!("order {order}, noll{limit}")]);
            exits(&r, code, why);
            assert_eq!(count(&r, &format!("Note: Warning: {why}")), 1, "{why}: {}", r.stdout);
        }
    }
}

/// A pupil measured along even lines out from the middle, with and without an opening of half the radius. The lines go all round and out to the rim, so the
/// limit is judged, with few readings on a line and with many. Between 8 lines there is a square of 0.45 of the radius at the rim, and 50 readings on each
/// make it 5 mean steps wide.
#[test]
fn a_scan_along_even_lines_is_judged_however_many_readings_a_line_has() {
    let d = Dir::new("big6-zernike-lines");
    for (lines, many, opening) in [(8_i32, 20_i32, 0_f64), (8, 50, 0.), (8, 50, 0.5), (12, 20, 0.5), (12, 50, 0.), (12, 50, 0.5)] {
        let what = format!("{lines} lines of {many} readings from {opening}");
        let mut points = vec![];
        for a in 0..lines {
            let t = 2. * PI * f64::from(a) / f64::from(lines);
            for k in 1..=many {
                let r = opening + (1. - opening) * f64::from(k) / f64::from(many);
                points.push((r * t.cos(), r * t.sin()));
            }
        }
        let file = d.file("w.csv", &at_points(&points, |x, _| 10. * x));
        for (limit, code, word) in [(6, 0, "PASS "), (4, 3, "FAIL ")] {
            let r = go(&["zernike", &file, &format!("order 2, noll, z2 <= {limit} nm")]);
            exits(&r, code, &what);
            assert_eq!((count(&r, word), count(&r, "Note: Warning: a part of the pupil holds no point")), (1, 1), "{what}: {}", r.stdout);
            assert!(!r.stdout.contains("The fit is a guess"), "{what}: {}", r.stdout);
        }
    }
}

// ---------------------------------------------------------------- pictures of fringes

/// A surface in nm over a radius of 1: 150 r^2 x (coma), 100 r^2 (a sphere of 100 nm at the edge), a tilt of 300 x and a piston.
fn surface(x: f64, y: f64) -> f64 {
    let r2 = x * x + y * y;
    150. * r2 * x + 100. * r2 + 300. * x + 40.
}

/// Four pictures of its fringes on a grid of 1 mm out to 10 mm. Light goes there and back, so the phase is 4 pi h / 632.8 nm. The phase begins at `start` and
/// goes on by a quarter turn, forward (1) or backward (-1), from one picture to the next.
fn frames(mean: f64, swing: f64, start: f64, way: f64) -> String {
    let mut text = String::from("x_mm,y_mm,i1,i2,i3,i4\n");
    for (x, y) in pupil() {
        let phase = 4. * PI * surface(x, y) / 632.8 + start;
        let i: Vec<String> = (0..4).map(|k| format!("{:.7}", mean + swing * (phase + way * f64::from(k) * PI / 2.).cos())).collect();
        text += &format!("{:.0},{:.0},{}\n", 10. * x, 10. * y, i.join(","));
    }
    text
}

/// Highest less lowest, and the rms, of the coma without its tilt. The even part of the surface is a sphere and nothing else, and on a grid that looks the
/// same from both sides the odd part leans on x alone. So least squares comes down to one slope, sum(x h) / sum(x^2).
fn coma_left() -> (f64, f64) {
    let odd = |x: f64, y: f64| 150. * (x * x + y * y) * x;
    let p = pupil();
    let slope = p.iter().map(|(x, y)| x * odd(*x, *y)).sum::<f64>() / p.iter().map(|(x, _)| x * x).sum::<f64>();
    let left: Vec<f64> = p.iter().map(|(x, y)| odd(*x, *y) - slope * x).collect();
    let top = left.iter().copied().fold(0., f64::max);
    (2. * top, (left.iter().map(|v| v * v).sum::<f64>() / left.len() as f64).sqrt())
}

fn figure(d: &Dir, text: &str, k: f64) -> Outcome {
    let (pv, rms) = coma_left();
    // A fringe is half a wavelength of height: 273.035 nm at 546.07 nm.
    let line = format!("wavelength 632.8 nm, out to 10 mm, power <= {:.6} fringes at 546.07 nm, irregularity <= {:.6} nm, rms <= {:.9} um", 100. * k / 273.035, pv * k, rms * k / 1000.);
    go(&["figure", &d.file("map.csv", text), &line])
}

#[test]
fn four_pictures_of_fringes_give_the_surface_they_were_drawn_from() {
    let d = Dir::new("big6-fringes");
    let text = frames(100., 80., 0., 1.);
    let ways = [
        ("as drawn", text.clone()),
        ("windows", crlf(&text)),
        ("from the last point", upside_down(&text)),
        ("another camera", frames(2000., 300., 0., 1.)),
        ("another start", frames(100., 80., 1.9, 1.)),
        ("moved the other way", frames(100., 80., 0., -1.)),
    ];
    for (name, text) in &ways {
        let r = figure(&d, text, 1.001);
        exits(&r, 0, name);
        assert_eq!(count(&r, "PASS "), 3, "{name}: {}", r.stdout);
        let r = figure(&d, text, 0.999);
        exits(&r, 3, name);
        assert_eq!(count(&r, "FAIL "), 3, "{name}: {}", r.stdout);
    }
}

#[test]
fn fringes_with_a_wrong_or_a_missing_point_do_not_pass() {
    let d = Dir::new("big6-fringes-bad");
    let text = frames(100., 80., 0., 1.);
    let row = text.lines().find(|l| l.starts_with("-5,2,")).unwrap();
    let c: Vec<&str> = row.split(',').collect();
    // The first and the third picture changed over at one point: its phase is another one, and the surface has a step there.
    let swapped = with_row(&text, "-5,2,", &format!("-5,2,{},{},{},{}", c[4], c[3], c[2], c[5]));
    let r = figure(&d, &swapped, 1.001);
    assert!(r.code == 3 && r.stdout.contains("FAIL irregularity"), "{}{}", r.stdout, r.stderr);
    // Nobody looked at a patch of 4 x 4 points, and all that was seen holds.
    let place = |l: &str, n: usize| l.split(',').nth(n).and_then(|v| v.parse::<i32>().ok()).is_some_and(|v| (3..=6).contains(&v));
    let patch: String = text.lines().filter(|l| !(place(l, 0) && place(l, 1))).map(|l| format!("{l}\n")).collect();
    assert_eq!(text.lines().count() - patch.lines().count(), 16);
    let r = figure(&d, &patch, 1.1);
    open(&r, "a patch is missing");
    exits(&r, 5, "a patch is missing");
    let bad = [
        ("no light at one point", with_row(&text, "-5,2,", "-5,2,100,100,100,100")),
        ("blank", with_row(&text, "-5,2,", &format!("-5,2,{},{},,{}", c[2], c[3], c[5]))),
        ("three pictures", with_row(&text, "-5,2,", &format!("-5,2,{},{},{}", c[2], c[3], c[4]))),
        ("a point twice", format!("{text}{row}\n")),
        ("places without a unit", text.replacen("x_mm,y_mm", "x,y", 1)),
    ];
    for (name, text) in &bad {
        open(&figure(&d, text, 1.1), name);
    }
    exits(&figure(&d, cut(&text), 1.1), 5, "cut");
}

// ---------------------------------------------------------------- the wavelength scale of a spectrometer

/// Eight lines at even steps on a parabola, each off by 0.002 nm times the third orthogonal polynomial for eight points: -7 5 7 3 -3 -7 -5 7, whose squares
/// add up to 264 (Fisher and Yates, Statistical Tables). It has nothing of a constant, a line or a parabola in it, so a fit of order 2 leaves it whole: the
/// largest residual is 7 x 0.002 = 0.014 nm, and the rms with 8 - 3 = 5 degrees of freedom is 0.002 root(264 / 5) = 0.014533 nm.
const CUBIC: [f64; 8] = [-7., 5., 7., 3., -3., -7., -5., 7.];

fn lines(by: impl Fn(usize) -> f64) -> Vec<(f64, f64)> {
    let row = |(i, c): (usize, &f64)| {
        let p = 100. + 200. * i as f64;
        (p, 400. + 0.25 * p + 1e-5 * p * p + 0.002 * c + by(i))
    };
    CUBIC.iter().enumerate().map(row).collect()
}

fn listed(rows: &[(f64, f64)]) -> String {
    format!("pixel,wavelength_nm\n{}", rows.iter().map(|(p, w)| format!("{p},{w:.6}\n")).collect::<String>())
}

#[test]
fn a_calibration_leaves_the_residuals_that_were_put_into_it() {
    let d = Dir::new("big6-calibrate");
    let run = |text: &str, line: &str| go(&["calibrate", &d.file("lines.csv", text), line]);
    let holds = "order 2, max residual <= 0.0141 nm, rms residual <= 14.6 pm, use pixels 100 .. 1500";
    let rows = lines(|_| 0.);
    let text = listed(&rows);
    let um: String = rows.iter().map(|(p, w)| format!("{:.9},{p}\n", w / 1000.)).collect();
    let ways = [("as made", text.clone()), ("windows", crlf(&text)), ("from the last line", upside_down(&text)), ("in um, and the columns changed over", format!("wavelength_um,pixel\n{um}"))];
    for (name, text) in &ways {
        exits(&run(text, holds), 0, name);
        for misses in ["order 2, max residual <= 0.0139 nm", "order 2, rms residual <= 0.0145 nm"] {
            exits(&run(text, misses), 3, name);
        }
    }
    // A straight line leaves the parabola over, which is 1e-5 nm x 700^2 = 4.9 nm from the middle to the end.
    exits(&run(&text, "order 1, max residual <= 0.0141 nm"), 3, "order 1");
    // One line 0.05 nm off.
    exits(&run(&listed(&lines(|i| if i == 3 { 0.05 } else { 0. })), holds), 3, "a wrong line");
    // One pixel beyond the last line is not covered by any.
    exits(&run(&text, &holds.replace("1500", "1501")), 5, "one pixel beyond");
    let at = "700,";
    for (name, text) in [("blank", with_row(&text, at, "700,")), ("a decimal comma", with_row(&text, at, "700,579,9")), ("a line twice", with_row(&text, at, "500,527.514")), ("no unit", text.replacen("wavelength_nm", "wavelength", 1))] {
        exits(&run(&text, holds), 2, name);
    }
    exits(&run(cut(&text), &holds.replace("1500", "1300")), 5, "cut");
    // Three lines and three numbers to find: nothing is left to judge by.
    exits(&run(&listed(&rows[..3]), "order 2, max residual <= 0.0141 nm"), 5, "too few lines");
}

// ---------------------------------------------------------------- the average of a coating

/// Reflectance in percent: 0.2 + 0.8 ((w - 550) / 100)^2. Its average from 450 to 650 nm is 0.2 + 0.8 / 3 = 0.46667 %, by the integral of a parabola. Straight
/// lines between points 2 nm apart add 0.00005 %.
fn percent(w: i32) -> f64 {
    0.2 + 0.8 * (f64::from(w - 550) / 100.).powi(2)
}

fn curve(from: i32, to: i32) -> String {
    let rows: String = (from..=to).step_by(2).map(|w| format!("{w},0,s,{:.6}\n", percent(w))).collect();
    format!("wavelength_nm,angle_deg,polarisation,reflectance_%\n{rows}")
}

const BAND: &str = "band 450 .. 650 nm, angle 0 deg, pol s";

#[test]
fn the_average_of_a_coating_is_the_integral_over_its_band() {
    let d = Dir::new("big6-coating");
    let run = |text: &str, limit: &str| go(&["coating", &d.file("curve.csv", text), &format!("reflectance average <= {limit}, {BAND}")]);
    let text = curve(440, 660);
    let other: String = (440..=660).step_by(2).map(|w| format!("{:.8},s,{:.3},0\n", percent(w) / 100., f64::from(w) / 1000.)).collect();
    let ways = [
        ("as made", text.clone()),
        ("windows", crlf(&text)),
        ("from the last row", upside_down(&text)),
        ("a longer scan", curve(300, 900)),
        ("the band and no more", curve(450, 650)),
        ("as a fraction, in um, in other columns", format!("reflectance_fraction,polarisation,wavelength_um,angle_deg\n{other}")),
    ];
    for (name, text) in &ways {
        exits(&run(text, "0.468 %"), 0, name);
        exits(&run(text, "0.00465 fraction"), 3, name);
    }
    // At 550 nm 5.2 for 0.2: 5 % more over a width of 2 nm is 0.05 % more on average.
    let at = "550,0,s,";
    exits(&run(&with_row(&text, at, "550,0,s,5.2"), "0.468 %"), 3, "one wrong reading");
    let hole: String = text.lines().filter(|l| !["544,", "546,", "548,", "550,", "552,", "554,", "556,"].iter().any(|w| l.starts_with(w))).map(|l| format!("{l}\n")).collect();
    let bad = [
        ("seven points are missing", hole),
        ("the band is longer than the scan", curve(452, 660)),
        ("blank", with_row(&text, at, "550,0,s,")),
        ("a decimal comma", with_row(&text, at, "550,0,s,0,2")),
        ("no polarisation", with_row(&text, at, "550,0,,0.2")),
        ("no unit", text.replacen("reflectance_%", "reflectance", 1)),
        ("transmittance", text.replacen("reflectance_%", "transmittance_%", 1)),
    ];
    for (name, text) in &bad {
        open(&run(text, "0.468 %"), name);
    }
    exits(&run(cut(&text), "0.468 %"), 5, "cut");
    open(&run(&text, "0.468"), "a limit without a unit");
}

/// The limits stand in a text file. At 450 and 650 nm the reflectance is 0.2 + 0.8 = 1 %, and that is the highest in the band.
#[test]
fn limits_from_a_text_file_are_all_judged_and_a_cut_file_is_not_read() {
    let d = Dir::new("big6-limits");
    let scan = d.file("curve.csv", &curve(440, 660));
    let run = |limits: &str| go(&["coating", &scan, &d.file("LIMITS.txt", limits)]);
    let spec = |average: &str, max: &str| format!("# from the drawing\nreflectance average <= {average}, {BAND}\n\n  reflectance max <= {max}, {BAND}\n# reflectance max <= 0.1 %, {BAND}\n");
    let good = spec("0.468 %", "1.01 %");
    for (name, text) in [("as typed", good.clone()), ("windows, from Notepad", format!("\u{feff}{}", crlf(&good))), ("as fractions", spec("0.00468 fraction", "0.0101 fraction"))] {
        let r = run(&text);
        exits(&r, 0, name);
        assert_eq!(count(&r, "PASS "), 2, "{name}: {}", r.stdout);
    }
    // One of the two does not hold, whichever it is.
    for (name, text) in [("average", spec("0.465 %", "1.01 %")), ("max", spec("0.468 %", "0.99 %"))] {
        let r = run(&text);
        exits(&r, 3, name);
        assert!(count(&r, "PASS ") == 1 && count(&r, "FAIL ") == 1, "{name}: {}", r.stdout);
    }
    // 1.01 that broke off after 1.0 would be another limit.
    let broken = format!("reflectance average <= 0.468 %, {BAND}\n{BAND}, reflectance max <= 1.01 %");
    let comments = "# reflectance max <= 1.01 %\n".to_string();
    for (name, text) in [("cut", broken), ("only comments", comments), ("empty", String::new()), ("a decimal comma", spec("0,468 %", "1.01 %")), ("no unit", spec("0.468", "1.01 %"))] {
        exits(&run(&text), 2, name);
    }
}

// ---------------------------------------------------------------- thin films

/// Three films and a glass with one index at every wavelength.
fn films() -> String {
    let mut text = String::from("material,wavelength_nm,n,k,source,licence\n");
    for (name, n) in [("LOW", 1.38), ("MID", 1.7), ("HIGH", 2.35), ("GLASS", 1.52)] {
        for w in [500, 550, 600] {
            text += &format!("{name},{w},{n},0,made up,free\n");
        }
    }
    text
}

fn stack(d: &Dir, layers: &str, light: &str, limit: &str) -> Outcome {
    let (design, films) = (d.file("design.csv", &format!("material,thickness_nm\n{layers}")), d.file("films.csv", &films()));
    go(&["multilayer", &design, &films, &format!("medium air, substrate GLASS, {light}, {limit}")])
}

/// Macleod, Thin-Film Optical Filters: at its wavelength a half wave layer is as if it were not there, and a quarter wave of index n turns the admittance Y under it
/// into n^2 / Y. The reflectance is ((1 - Y) / (1 + Y))^2. At the angle of Brewster, tan t = n, glass reflects nothing of p and ((n^2 - 1) / (n^2 + 1))^2 of s (Hecht, Optics).
#[test]
fn quarter_waves_half_waves_and_the_angle_of_brewster() {
    let d = Dir::new("big6-films");
    let straight = "incidence 0 deg, polarisation mean";
    let quarter = |n: f64| 550. / 4. / n;
    let r = |y: f64| 100. * ((1. - y) / (1. + y)).powi(2);
    let (low, mid, high, glass) = (1.38_f64, 1.7_f64, 2.35_f64, 1.52_f64);
    let brewster = glass.atan().to_degrees();
    let slanted = |pol: &str| format!("incidence {brewster} deg, polarisation {pol}");
    let of_s = 100. * ((glass * glass - 1.) / (glass * glass + 1.)).powi(2);
    let cases = [
        ("a half wave", format!("HIGH,{}\n", 2. * quarter(high)), straight.to_string(), r(glass)),
        ("a quarter wave", format!("HIGH,{}\n", quarter(high)), straight.to_string(), r(high * high / glass)),
        // The first row touches the air.
        ("two quarter waves in the wrong order", format!("MID,{}\nLOW,{}\n", quarter(mid), quarter(low)), straight.to_string(), r(mid * mid * glass / (low * low))),
        ("glass on glass, s", "GLASS,130\n".to_string(), slanted("s"), of_s),
        ("glass on glass, unpolarised", "GLASS,130\n".to_string(), slanted("mean"), of_s / 2.),
    ];
    for (name, layers, light, want) in &cases {
        exits(&stack(&d, layers, light, &format!("reflectance 550 nm <= {:.6} %", want * 1.001)), 0, name);
        exits(&stack(&d, layers, light, &format!("reflectance 550 nm <= {:.6} %", want * 0.999)), 3, name);
        // Nothing is absorbed, so the rest goes through.
        exits(&stack(&d, layers, light, &format!("transmittance 0.55 um >= {:.6} %", 100. - want * 1.001)), 0, name);
        exits(&stack(&d, layers, light, &format!("transmittance 0.55 um >= {:.6} %", 100. - want * 0.999)), 3, name);
    }
    // In the right order Y is 1.38^2 x 1.52 / 1.7^2 = 1.0016, and 0.00007 % is left. Nothing is left of p at the angle of Brewster.
    let right = format!("LOW,{}\nMID,{}\n", quarter(low), quarter(mid));
    let dark = "reflectance 550 nm <= 0.0001 %";
    exits(&stack(&d, &right, straight, dark), 0, "two quarter waves");
    exits(&stack(&d, "GLASS,130\n", &slanted("p"), dark), 0, "glass on glass, p");
    exits(&stack(&d, &crlf(&right), straight, dark), 0, "windows");
    // A layer that was left out, a blank, a decimal comma, a film that is not in the table, a wavelength outside of it and a file that broke off.
    exits(&stack(&d, &format!("LOW,{}\n", quarter(low)), straight, dark), 3, "a layer is missing");
    let bad = [("blank", "LOW,\nMID,80.9\n", "550 nm"), ("a decimal comma", "LOW,99,6\nMID,80.9\n", "550 nm"), ("no such film", "LOW,99.6\nOTHER,80.9\n", "550 nm"), ("outside the table", "LOW,99.6\nMID,80.9\n", "650 nm"), ("cut", "LOW,99.6\nMID,80.", "550 nm")];
    for (name, layers, at) in bad {
        open(&stack(&d, layers, straight, &format!("reflectance {at} <= 50 %")), name);
    }
}

// ---------------------------------------------------------------- the yield of a layer

/// The reflectance of one film by the formula of Airy (Born and Wolf, sec. 7.6), in percent: two mirrors r1 and r2 with the path 2 n d between them.
fn airy(d: f64) -> f64 {
    let (r1, r2) = ((1. - 1.38) / (1. + 1.38), (1.38 - 1.52) / (1.38 + 1.52));
    let both: f64 = 2. * r1 * r2 * (4. * PI * 1.38 * d / 550.).cos();
    100. * (r1 * r1 + r2 * r2 + both) / (1. + r1 * r1 * r2 * r2 + both)
}

/// A quarter wave of 1.38 on 1.52 reflects least, and the same on both sides of it. With the limit at the reflectance of a film 6 nm off, a film is good while its error is
/// within 6 nm. Of errors spread evenly over 8 nm to each side that is 6 / 8 = 75 %; of normal ones with a sigma of 6 nm it is the 68.27 % of one sigma.
/// With 20000 trials the share is off by 0.33 % as a standard deviation, and the limits lie more than 2 % away.
#[test]
fn the_yield_of_a_layer_is_the_share_of_the_errors_that_fit() {
    let quarter = 550. / 4. / 1.38;
    assert!((airy(quarter + 6.) - airy(quarter - 6.)).abs() < 1e-9 && airy(quarter) < airy(quarter + 6.));
    let run = |error: &str, limit: f64, need: &str| {
        go(&["sensitivity", &format!("medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness error {error}, reflectance <= {limit:.9} %, {need}, confidence 95 %, trials 20000, seed 11")])
    };
    let limit = airy(quarter + 6.);
    let in_percent = format!("uniform {} %", 800. / quarter);
    for (error, inside, outside) in [("uniform 8 nm", 73, 77), ("uniform 0.008 um", 73, 77), (in_percent.as_str(), 73, 77), ("normal sigma 6 nm", 66, 71)] {
        exits(&run(error, limit, &format!("yield >= {inside} %")), 0, error);
        exits(&run(error, limit, &format!("yield >= {outside} %")), 3, error);
        exits(&run(error, limit, &format!("yield >= 0.{outside} fraction")), 3, error);
    }
    // A limit at an error of 4 nm lets half of the even errors through.
    exits(&run("uniform 8 nm", airy(quarter + 4.), "yield >= 48 %"), 0, "4 nm");
    exits(&run("uniform 8 nm", airy(quarter + 4.), "yield >= 52 %"), 3, "4 nm");
    // Every error within 5 nm fits. No film gets under the least reflectance that there is.
    exits(&run("uniform 5 nm", limit, "yield >= 99.9 %"), 0, "all of them");
    exits(&run("uniform 5 nm", airy(quarter) * 0.999, "yield >= 1 %"), 3, "none of them");
    for error in ["uniform 8", "8 nm", "uniform 0 nm"] {
        open(&run(error, limit, "yield >= 1 %"), error);
    }
    open(&run("uniform 8 nm", limit, "yield >= 1"), "a yield without a unit");
}

// ---------------------------------------------------------------- the Strehl ratio

fn strehl(d: &Dir, row: &str, least: f64) -> Outcome {
    let spec = d.file("spec.csv", &format!("strehl ratio, Marechal at 550 nm, field 0, >= {least:.4}\n"));
    go(&["check", &spec, &d.file("measured.csv", &format!("quantity,frequency,field,value,unit\n{row}"))])
}

/// Defocus alone has an exact answer (Born and Wolf, sec. 8.8): with W waves from the middle to the edge the middle of the spot has (sin(pi W) / (pi W))^2, and
/// the rms is W / root 12. The program only knows the rms. So it must not PASS a limit above the exact ratio, and must not FAIL one below it. The unit of the rms does not matter.
#[test]
fn a_strehl_ratio_from_the_rms_never_says_more_than_the_exact_one() {
    let d = Dir::new("big6-strehl");
    let exact = |s: f64| {
        let x = PI * s * 12_f64.sqrt();
        (x.sin() / x).powi(2)
    };
    for s in [0.03, 0.05, 0.07, 0.09] {
        let rows = [format!("wavefront error rms,,0,{s},waves at 550 nm\n"), format!("wavefront error rms,,0,{:.4},nm\n", s * 550.), format!("wavefront error rms,,0,{:.7},um\r\n", s * 0.55)];
        for row in &rows {
            exits(&strehl(&d, row, exact(s) * 0.98), 0, row);
            // Too close to call: 0.0003 to each side of the exact ratio.
            exits(&strehl(&d, row, exact(s) + 0.0003), 5, row);
            let r = strehl(&d, row, exact(s) - 0.0003);
            assert!(r.code != 3, "{row}{}", r.stdout);
            if s > 0.06 {
                exits(&strehl(&d, row, exact(s) * 1.12), 3, row);
            }
        }
    }
    let good = "wavefront error rms,,0,38.5,nm\n";
    for (name, row) in [("no unit", "wavefront error rms,,0,38.5,\n"), ("blank", "wavefront error rms,,0,,nm\n"), ("another wavelength", "wavefront error rms,,0,0.07,waves at 633 nm\n"), ("another place", "wavefront error rms,,10,38.5,nm\n"), ("cut", cut(good))] {
        open(&strehl(&d, row, 0.5), name);
    }
}

// ---------------------------------------------------------------- Gaussian beams

/// A beam with a Rayleigh range of 300 mm has w0 = root(300 mm x 1 um / pi). At 400 mm it is root(1 + (4 / 3)^2) = 5 / 3 times as wide, and its wavefront has the
/// radius 400 (1 + (3 / 4)^2) = 625 mm. A beam that is twice as wide everywhere with M2 = 4 keeps that Rayleigh range (Siegman, Lasers).
#[test]
fn a_gaussian_beam_at_four_thirds_of_its_rayleigh_range() {
    let w0 = (0.3 / PI).sqrt();
    let ways = [
        (format!("wavelength 1 um, waist {w0} mm, at 400 mm"), 1.),
        (format!("at 0.4 m, waist {} um, wavelength 1000 nm", w0 * 1000.), 1.),
        (format!("wavelength 1 um, waist {} mm, m2 4, at 40 cm", 2. * w0), 2.),
        // In glass the wave is shorter by the index.
        (format!("wavelength 1.5 um, index 1.5, waist {w0} mm, at 400 mm"), 1.),
    ];
    for (line, wide) in &ways {
        let run = |need: String| go(&["calc", &format!("beam, {line}, {need}")]);
        for (name, want, unit) in [("rayleigh range", 300., "mm"), ("beam radius", wide * w0 * 5. / 3., "mm"), ("beam diameter", wide * w0 * 5. / 3. * 2000., "um"), ("wavefront radius", 0.625, "m")] {
            exits(&run(format!("{name} <= {:.7} {unit}", want * 1.001)), 0, line);
            exits(&run(format!("{name} <= {:.7} {unit}", want * 0.999)), 3, line);
            exits(&run(format!("{name} {:.7} .. {:.7} {unit}", want * 0.999, want * 1.001)), 0, line);
        }
    }
    for line in ["wavelength 1 um, waist 0.309, at 400 mm", "wavelength 1 um, waist 0,309 mm, at 400 mm", "wavelength 1 um, at 400 mm", "wavelength 1 um, waist 0.309 mm", "wavelength 1 um, waist 0.309 mm, at 400"] {
        open(&go(&["calc", &format!("beam, {line}, beam radius <= 10 m")]), line);
    }
}

/// Saleh and Teich, sec. 3.2: a waist in the front focal plane of a lens is imaged into the back focal plane, with the radius M2 wavelength f / (pi w0). After a second lens,
/// f1 + f2 behind the first, the waist is f2 / f1 times the first one, for every wavelength and every M2.
#[test]
fn a_waist_in_the_focal_plane_of_a_lens_and_behind_a_telescope() {
    let one = "waist 1 mm, space 200 mm, lens 200 mm";
    let two = "waist 1 mm, space 50 mm, lens 50 mm, space 250 mm, lens 200 mm";
    let focus = |um: f64, m2: f64| m2 * um * 200. / PI;
    let cases = [
        ("wavelength 1064 nm", one, focus(1.064, 1.)),
        ("wavelength 1.064 um, m2 1.3", one, focus(1.064, 1.3)),
        ("wavelength 1064 nm", "waist 0.1 cm, space 0.2 m, lens 20 cm, space 70 mm", focus(1.064, 1.)),
        ("wavelength 633 nm", two, 4000.),
        ("wavelength 1550 nm, m2 1.7", two, 4000.),
    ];
    for (light, train, um) in &cases {
        let run = |need: String| go(&["calc", &format!("train, {light}, {train}, {need}")]);
        let what = format!("{light}, {train}");
        exits(&run(format!("waist after <= {:.6} um", um * 1.001)), 0, &what);
        exits(&run(format!("waist after <= {:.6} um", um * 0.999)), 3, &what);
        exits(&run("waist distance 199.9 .. 200.1 mm".into()), 0, &what);
        exits(&run("waist distance <= 19.99 cm".into()), 3, &what);
    }
    // The same in a file: twice a good line, one with a lens that is 1 mm off, and one that is cut at its end.
    let d = Dir::new("big6-beam");
    let line = |f: u32| format!("train, wavelength 1064 nm, waist 1 mm, space 200 mm, lens {f} mm, waist after 67.7 .. 67.8 um\n");
    let run = |text: &str| go(&["calc", &d.file("beams.csv", text)]);
    exits(&run(&crlf(&line(200).repeat(2))), 0, "both");
    exits(&run(&(line(200) + &line(201))), 3, "another lens");
    exits(&run(cut(&line(200))), 2, "cut");
}
