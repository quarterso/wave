//! `wave edge PICTURE, find 15 squares`: a chart whose squares have a known MTF50 by formula, through the real program.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;

/// Three rows of five dark squares of 110 pixels that lean 5 deg, 200 pixels apart, in a picture of 1000 x 600. None: no square there.
fn chart(d: &Dir, name: &str, mtf50: impl Fn(usize, usize) -> Option<f64>) -> String {
    let mut p = Drawn::grey(1000, 600);
    p.v.fill(0.8);
    for j in 0..3 {
        for i in 0..5 {
            if let Some(f) = mtf50(i, j) {
                p.square((100. + 200. * i as f64, 100. + 200. * j as f64), 110., 5., f);
            }
        }
    }
    // A disc is no square.
    for y in 170..231_usize {
        for x in 170..231_usize {
            if (x as f64 - 200.).hypot(y as f64 - 200.) < 25. {
                p.v[y * 1000 + x] = 0.2;
            }
        }
    }
    p.save(&d.0.join(name))
}

/// Sharpest in the middle: 0.34, less 0.04 for each column and 0.05 for each row away from it.
fn falling(i: usize, j: usize) -> Option<f64> {
    Some(0.34 - 0.04 * i.abs_diff(2) as f64 - 0.05 * j.abs_diff(1) as f64)
}

fn go(picture: &str, line: &str) -> Run {
    wavefront(&["edge", picture, line])
}

fn after(line: &str, word: &str) -> f64 {
    line.split(word).nth(1).unwrap_or_else(|| panic!("no {word} in {line}")).trim().split(' ').next().unwrap().parse().unwrap()
}

// Worked out by hand. The way to a corner is 583.1 pixels, so the centre ends at 174.9 and the corners begin at 437.3. In the centre lie the four sides of the
// middle square (0.34) and the nearest side of each of its four neighbours (0.29, 0.29, 0.30, 0.30): the mean is 2.54 / 8 = 0.3175. Beyond 437.3 lie the two
// outer sides of each corner square (0.21) and the outer side of the squares at both ends of the middle row (0.26): (8 x 0.21 + 2 x 0.26) / 10 = 0.22.
#[test]
fn every_square_is_found_and_has_the_mtf50_of_its_formula() {
    let d = Dir::new("chart-all");
    let p = chart(&d, "chart.png", falling);
    let r = go(&p, "find squares, linear");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("60 regions") && r.out.contains("15 dark squares were found"), "{}", r.out);
    for j in 0..3 {
        for i in 0..5 {
            for side in ["left", "right", "top", "bottom"] {
                let v = after(r.line(&format!("Region r{}c{} {side}:", j + 1, i + 1)), "MTF50");
                assert!((v - falling(i, j).unwrap()).abs() < 0.006, "r{}c{} {side}: {v}", j + 1, i + 1);
            }
        }
    }
    let (centre, corner) = (r.line("Group centre:"), r.line("Group corner:"));
    assert!(centre.contains("8 regions") && (after(centre, "Mean MTF50") - 0.3175).abs() < 0.005, "{centre}");
    assert!(corner.contains("10 regions") && (after(corner, "Mean MTF50") - 0.22).abs() < 0.005, "{corner}");
    // With the number typed the limits are held. The corner mean of 0.22 holds against 0.20 and not against 0.24.
    assert_eq!(go(&p, "find 15 squares, linear, corner mean mtf50 >= 0.2 cy/px, centre mean mtf50 >= 0.3 cy/px").code, 0);
    let r = go(&p, "find 15 squares, linear, corner mean mtf50 >= 0.24 cy/px, centre mean mtf50 >= 0.3 cy/px");
    assert!(r.code == 3 && r.out.contains("FAIL corner mean MTF50") && r.out.contains("PASS centre mean MTF50"), "{}{}", r.out, r.err);
}

#[test]
fn one_soft_square_fails_on_its_four_sides_and_no_other() {
    let d = Dir::new("chart-soft");
    let p = chart(&d, "soft.png", |i, j| Some(if (i, j) == (0, 0) { 0.15 } else { 0.3 }));
    let r = go(&p, "find 15 squares, linear, mtf50 >= 0.2 cy/px");
    let failed: Vec<&str> = r.out.lines().filter(|l| l.starts_with("FAIL ")).collect();
    assert!(r.code == 3 && failed.len() == 4 && failed.iter().all(|l| l.contains("region r1c1 ")), "{}{}", r.out, r.err);
    assert_eq!(r.out.lines().filter(|l| l.starts_with("PASS ")).count(), 56, "{}", r.out);
}

// What must not pass: a chart with a square that was not found, whatever the others say.
#[test]
fn a_missed_square_is_not_checked() {
    let d = Dir::new("chart-missed");
    let p = chart(&d, "fourteen.png", |i, j| ((i, j) != (4, 2)).then_some(0.3));
    let r = go(&p, "find 15 squares, linear, mtf50 >= 0.2 cy/px");
    assert!(r.code == 5 && r.out.contains("14 squares were found and 15 were typed"), "{}{}", r.out, r.err);
    // Without a number nobody knows whether one was missed.
    let r = go(&p, "find squares, linear, mtf50 >= 0.2 cy/px");
    assert!(r.code == 5 && r.out.contains("count them in the picture"), "{}{}", r.out, r.err);
    assert_eq!(go(&p, "find 14 squares, linear, mtf50 >= 0.2 cy/px").code, 0);
    // A side that is not there is no PASS either.
    let r = go(&p, "find 14 squares, linear, region r3c5 left mtf50 >= 0.2 cy/px");
    assert!(r.code == 5 && r.out.contains("no region with this name"), "{}{}", r.out, r.err);
    // No square at all, with a limit and without one.
    let flat = chart(&d, "flat.png", |_, _| None);
    for line in ["find squares, linear", "find 15 squares, linear, corner mean mtf50 >= 0.1 cy/px"] {
        let r = go(&flat, line);
        assert!(r.code == 5 && r.out.contains("no square was found") && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    }
    for wrong in ["find 0 squares, linear", "find 15, linear", "find 15 squares, whole picture, linear", "find 15 squares"] {
        assert_eq!(go(&p, wrong).code, 2, "{wrong}");
    }
}

#[test]
fn the_page_shows_mtf50_over_the_field_and_the_list_gives_the_same_again() {
    let d = Dir::new("chart-page");
    let p = chart(&d, "chart.png", falling);
    let to = |name: &str| d.0.join(name).to_string_lossy().into_owned();
    let (page, book, list) = (to("report.html"), to("report.xlsx"), to("found.csv"));
    let line = "find 15 squares, linear, mtf50 >= 0.18 cy/px, corner mean mtf50 >= 0.2 cy/px";
    let r = wavefront(&["edge", &p, line, "--to", &page, "--to", &book, "--to", &list]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let text = std::fs::read_to_string(&page).unwrap();
    assert_eq!(text.matches("<h2>MTF50 over the field</h2><figure>").count(), 1);
    // Sixty edges against the distance, half of them level, sixty in the picture, and two limits: one all the way and one in the corners.
    let count = |what: &str| text.matches(what).count();
    assert_eq!((count("<circle class=\"dot\""), count("<rect class=\"dot\""), count("class=\"spot\""), count("class=\"limit\"")), (30, 30, 60, 2));
    assert!(std::fs::read(&book).unwrap().starts_with(b"PK"));
    // The list of what was found, typed as the file of regions, reads the same numbers.
    let again = go(&p, &format!("regions {list}, linear, mtf50 >= 0.18 cy/px, corner mean mtf50 >= 0.2 cy/px"));
    assert_eq!(again.code, 0, "{}{}", again.out, again.err);
    let regions = |r: &Run| r.out.lines().filter(|l| l.starts_with("Region ") || l.starts_with("PASS ")).map(String::from).collect::<Vec<_>>();
    assert_eq!(regions(&r), regions(&again));
    // A list goes with what was found only.
    assert_eq!(wavefront(&["edge", &p, "area 107 62 74 66, linear", "--to", &to("other.csv")]).code, 2);
}
