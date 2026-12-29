//! Row 47 (round 4): `wave zernike POINTS.csv, order 4, noll, z4 <= 0.6 nm`, a Zernike fit and a limit per term.
//! The wavefront is made from three terms with known sizes, on a square grid of step 0.1 inside the unit circle (317 points):
//!   w = 0.5 sqrt3 (2 r^2 - 1)  +  0.4 x  +  0.3 sqrt6 (x^2 - y^2)
//! that is 0.5 of the rms normalised defocus Z(2,0) = sqrt3 (2 r^2 - 1), 0.2 of the tilt Z(1,1) = 2 x (0.2 x 2 = 0.4 x), and 0.3 of
//! the astigmatism Z(2,2) = sqrt6 r^2 cos 2t = sqrt6 (x^2 - y^2). So in the ANSI and Noll norms (rms normalised) the coefficients
//! are 0.5, 0.2 and 0.3 nm, and in the fringe norm (not normalised, peak 1 at the edge) they are the size of the polynomial that
//! multiplies them: 0.5 sqrt3 = 0.866025, 0.4 and 0.3 sqrt6 = 0.734847 nm. Numbering: ANSI j = (n (n + 2) + m) / 2 gives defocus 4,
//! tilt x 2 and astigmatism (2,2) 5; Noll gives 4, 2 and 6 (Z5 is the sine one, Z6 the cosine one); fringe gives 4, 2 and 5.
//! The data are exact, so the fit gives the coefficients to many digits and the standard errors are about 0.

mod common;
use common::{wavefront, Dir, Run};

fn grid() -> Vec<(f64, f64)> {
    let mut v = vec![];
    for i in -10..=10 {
        for j in -10..=10 {
            let (x, y) = (i as f64 / 10., j as f64 / 10.);
            if x * x + y * y <= 1. + 1e-12 {
                v.push((x, y));
            }
        }
    }
    v
}

fn wave(x: f64, y: f64) -> f64 {
    0.5 * 3f64.sqrt() * (2. * (x * x + y * y) - 1.) + 0.4 * x + 0.3 * 6f64.sqrt() * (x * x - y * y)
}

fn csv(head: &str, pts: &[(f64, f64)], f: impl Fn(f64, f64, usize) -> f64) -> String {
    let mut s = format!("{head}\n");
    for (k, (x, y)) in pts.iter().enumerate() {
        s.push_str(&format!("{x},{y},{}\n", f(*x, *y, k)));
    }
    s
}

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("w.csv", text);
    wavefront(&["zernike", &f, spec])
}

fn exact() -> String {
    csv("x,y,w_nm", &grid(), |x, y, _| wave(x, y))
}

#[test]
fn the_grid_has_317_points_and_the_fit_recovers_the_three_terms_in_each_norm() {
    assert_eq!(grid().len(), 317);
    let d = Dir::new("zer1");
    let t = exact();
    let r = go(&d, &t, "order 4, ansi");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave zernike: w.csv (317 points, order 4, 15 terms, norm ANSI Z80.28, rms normalised, wavefront in nm)"), "{}", r.out);
    assert!(r.line("z4 (n 2, m 0)").contains("0.5000 +- 0.0000 nm") && r.line("z2 (n 1, m 1)").contains("0.2000 +-") && r.line("z5 (n 2, m 2)").contains("0.3000 +-"), "{}", r.out);
    // Everything else is 0 (to the 4 digits shown).
    for (j, w) in [("z0 (n 0", "0.0000"), ("z1 (n 1, m -1", "0.0000"), ("z12 (n 4, m 0", "0.0000")] {
        assert!(r.line(j).contains(&format!("{w} +-")) || r.line(j).contains(&format!("-{w} +-")), "{}", r.out);
    }
    // Noll numbering: Z2 and Z3 tilts, Z4 defocus, Z5 sine and Z6 cosine astigmatism, Z7 sine and Z8 cosine coma.
    let r = go(&d, &t, "order 4, noll");
    assert_eq!(r.code, 0, "{}", r.out);
    for (j, label) in [("z2", "(n 1, m 1)"), ("z3", "(n 1, m -1)"), ("z4", "(n 2, m 0)"), ("z5", "(n 2, m -2)"), ("z6", "(n 2, m 2)"), ("z7", "(n 3, m -1)"), ("z8", "(n 3, m 1)"), ("z9", "(n 3, m -3)"), ("z10", "(n 3, m 3)"), ("z11", "(n 4, m 0)")] {
        assert!(r.out.lines().any(|l| l.starts_with(&format!("INFO {j} {label}:"))), "{j} {label} in\n{}", r.out);
    }
    assert!(r.line("z4 (").contains("0.5000") && r.line("z2 (").contains("0.2000") && r.line("z6 (").contains("0.3000"), "{}", r.out);
    // Fringe: the same wavefront, other numbers, because the terms are not normalised.
    let r = go(&d, &t, "order 4, fringe");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("norm fringe (University of Arizona), not normalised"), "{}", r.out);
    assert!(r.line("z4 (n 2, m 0)").contains("0.8660 +-") && r.line("z2 (n 1, m 1)").contains("0.4000 +-") && r.line("z5 (n 2, m 2)").contains("0.7348 +-"), "{}", r.out);
    for (j, label) in [("z3", "(n 1, m -1)"), ("z6", "(n 2, m -2)"), ("z7", "(n 3, m 1)"), ("z8", "(n 3, m -1)"), ("z9", "(n 4, m 0)"), ("z10", "(n 3, m 3)"), ("z11", "(n 3, m -3)")] {
        assert!(r.out.lines().any(|l| l.starts_with(&format!("INFO {j} {label}:"))), "{j} {label} in\n{}", r.out);
    }
}

#[test]
fn a_limit_per_term_holds_fails_and_a_range_decides_by_its_worst_term() {
    let d = Dir::new("zer2");
    let t = exact();
    let r = go(&d, &t, "order 4, noll, z4 <= 0.6 nm, z2 <= 0.5 nm, z6 <= 0.2 nm, z7 .. z8 <= 0.1 nm");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("PASS z4 <=").contains("the largest is z4 0.5000"), "{}", r.out);
    assert!(r.out.lines().any(|l| l.starts_with("PASS z2 <= 0.5 nm")), "{}", r.out);
    assert!(r.line("FAIL z6 <=").contains("z6 0.3000") && r.line("FAIL z6 <=").contains("outside 0.2 nm"), "{}", r.out);
    assert!(r.out.lines().any(|l| l.starts_with("PASS z7 .. z8 <= 0.1 nm")), "{}", r.out);
    // A limit in um is the same limit: 0.0006 um is 0.6 nm.
    assert_eq!(go(&d, &t, "order 4, noll, z4 <= 0.0006 um").code, 0);
    assert_eq!(go(&d, &t, "order 4, noll, z4 <= 0.0004 um").code, 3);
    // The wavefront in um: 0.0005 um is the same 0.5 nm.
    let um = csv("x,y,w_um", &grid(), |x, y, _| wave(x, y) / 1000.);
    let r = go(&d, &um, "order 4, ansi, z4 <= 0.6 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("z4 (n 2, m 0)").contains("0.5000"), "{}", r.out);
}

#[test]
fn a_limit_close_to_a_coefficient_is_judged_with_the_doubt_of_the_fit() {
    let d = Dir::new("zer3");
    // The same terms with a made-up scatter of up to 0.05 nm added: the coefficients carry a standard error.
    let noisy = csv("x,y,w_nm", &grid(), |x, y, k| wave(x, y) + 0.05 * (((k * 7 + k / 3 * 13) % 11) as f64 - 5.) / 5.);
    let r = go(&d, &noisy, "order 4, noll");
    assert_eq!(r.code, 0, "{}", r.out);
    let l = r.line("z4 (n 2, m 0)").to_string();
    let nums: Vec<f64> = l.split(|c: char| c != '.' && c != '-' && !c.is_ascii_digit()).filter(|s| s.len() > 1 && s.parse::<f64>().is_ok()).map(|s| s.parse().unwrap()).collect();
    // The line reads "INFO z4 (n 2, m 0): c +- se nm": the numbers after the label are c and se (the 2 and 0 of the label come first).
    let (c, se) = (nums[nums.len() - 2], nums[nums.len() - 1]);
    assert!(se > 0.0001 && (c - 0.5).abs() < 0.01, "c {c} se {se}: {l}");
    // A limit at the coefficient is inside its doubt: Not checked. 4 standard errors above it holds, and 4 below it fails.
    let at = go(&d, &noisy, &format!("order 4, noll, z4 <= {c:.4} nm"));
    assert_eq!(at.code, 5, "{}", at.out);
    assert!(at.line("Not checked z4").contains("within its doubt"), "{}", at.out);
    assert_eq!(go(&d, &noisy, &format!("order 4, noll, z4 <= {:.4} nm", c + 4. * se)).code, 0);
    assert_eq!(go(&d, &noisy, &format!("order 4, noll, z4 <= {:.4} nm", c - 4. * se)).code, 3);
}

#[test]
fn too_few_points_or_points_badly_spread_are_refused() {
    let d = Dir::new("zer4");
    // 15 terms need 45 points: 44 are refused, 45 are not. (The first 44 points of the grid lie on one side of the pupil.)
    let few: Vec<(f64, f64)> = grid().into_iter().take(44).collect();
    let r = go(&d, &csv("x,y,w_nm", &few, |x, y, _| wave(x, y)), "order 4, noll, z4 <= 0.6 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked fit").contains("44 points are too few for 15 terms: at least 45") && r.out.contains("Not checked z4 <= 0.6 nm: no fit"), "{}", r.out);
    assert!(!r.out.contains("INFO z"), "no coefficient is given from a refused fit:\n{}", r.out);
    // 100 points, all on the edge: the terms cannot be told apart.
    let ring: Vec<(f64, f64)> = (0..100).map(|k| { let a = k as f64 * std::f64::consts::TAU / 100.; (a.cos(), a.sin()) }).collect();
    let r = go(&d, &csv("x,y,w_nm", &ring, |x, y, _| wave(x, y)), "order 4, noll");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("cannot tell the terms apart") || r.out.contains("badly spread"), "{}", r.out);
    // 399 points in a strip at one edge of the pupil.
    let strip: Vec<(f64, f64)> = (0..19).flat_map(|i| (-10..=10).map(move |j| (0.80 + i as f64 / 100., j as f64 / 100.))).collect();
    assert_eq!(strip.len(), 399);
    let r = go(&d, &csv("x,y,w_nm", &strip, |x, y, _| wave(x, y)), "order 4, noll, z4 <= 0.6 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("cannot tell the terms apart") || r.out.contains("badly spread"), "{}", r.out);
    // The same points are enough for a lower order: 3 terms (order 1) need 9.
    let even: Vec<(f64, f64)> = grid().into_iter().step_by(7).take(44).collect();
    assert_eq!(even.len(), 44);
    let r = go(&d, &csv("x,y,w_nm", &even, |x, y, _| wave(x, y)), "order 1, ansi");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn the_order_and_the_norm_must_be_stated_and_the_files_and_terms_must_be_sound() {
    let d = Dir::new("zer5");
    let t = exact();
    for (spec, why) in [
        ("noll, z4 <= 0.6 nm", "state the order"),
        ("order 4, z4 <= 0.6 nm", "state the norm"),
        ("order 9, noll", "from 1 to 8"),
        ("order 0, noll", "from 1 to 8"),
        ("order 4, order 3, noll", "from 1 to 8"),
        ("order 4, noll, ansi", "stated twice"),
        ("order 4, noll, z4 >= 0.6 nm", "so <="),
        ("order 4, noll, z4 <= 0.6", "nm, um or mm"),
        ("order 4, noll, z4 <= -1 nm", "0 or more"),
        ("order 4, noll, q4 <= 0.6 nm", "a term is written z4"),
        ("order 4, noll, z8 .. z5 <= 0.6 nm", "a range rises"),
        ("order 4, noll, z16 <= 0.6 nm", "not all among the 15 terms"),
    ] {
        let r = go(&d, &t, spec);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{spec}: {} {}", r.code, r.err);
    }
    for (text, why) in [
        ("", "no header line"),
        ("x,y,w\n0,0,1\n", "needs its unit in the header"),
        ("x,y,w_waves\n0,0,1\n", "needs its unit in the header"),
        ("x,y\n0,0\n", "the header must be x, y"),
        ("a,b,w_nm\n0,0,1\n", "the header must be x, y"),
        ("x,y,w_nm\n", "no data rows"),
        ("x,y,w_nm\n0.9,0.9,1\n", "outside the unit circle"),
        ("x,y,w_nm\n0,,1\n", "blank is never read as 0"),
        ("x,y,w_nm\n0,0,NaN\n", "is not a number"),
        ("x,y,w_nm\n0,0\n", "has 2 cells"),
    ] {
        let r = go(&d, text, "order 2, noll");
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{text:?}: {} {}", r.code, r.err);
    }
}

#[test]
fn a_points_file_cut_at_every_place_speaks_only_for_the_points_that_remain() {
    let whole = exact();
    let b = whole.as_bytes();
    let d = Dir::new("zer6");
    let f = d.0.join("cut.csv").to_string_lossy().into_owned();
    let step = (b.len() / 400).max(1);
    let mut seen_fit = false;
    for n in (0..=b.len()).step_by(step) {
        std::fs::write(&f, &b[..n]).unwrap();
        let o = wavefront::run(&["zernike".to_string(), f.clone(), "order 4, noll, z4 <= 0.6 nm".to_string()]);
        assert!([0, 2, 3, 5].contains(&o.code), "cut at {n}: exit {}", o.code);
        if o.code == 2 {
            continue;
        }
        assert!(o.code != 0 || b[..n].ends_with(b"\n"), "cut at {n}: {}", o.stdout);
        let complete = String::from_utf8_lossy(&b[..n]).matches('\n').count().saturating_sub(1);
        let head = o.stdout.lines().next().unwrap_or("");
        assert!(head.contains(&format!("({complete} points,")), "cut at {n}: {head} (complete rows {complete})");
        if complete < 45 {
            assert!(!o.stdout.contains("INFO z") && o.code == 5, "cut at {n}: {}", o.stdout);
        } else {
            seen_fit = true;
        }
    }
    assert!(seen_fit, "some cut should leave enough points for a fit");
}

#[test]
fn a_wavefront_in_waves_is_never_read_as_nanometres() {
    // By hand: 0.5 waves of defocus at 633 nm are 0.5 x 633 = 316.5 nm, far over 0.6 nm. Read as nm it was 0.5 nm and passed.
    let d = Dir::new("zer7");
    let half = |x: f64, y: f64, k: f64| k * 0.5 * 3f64.sqrt() * (2. * (x * x + y * y) - 1.);
    for head in ["x,y,w_waves_633_nm", "x,y,w (waves at 633 nm)", "x,y,w_waves_633nm", "x,y,w_633_nm", "x,y,w_nm_um", "x,y,w_wave_nm"] {
        let r = go(&d, &csv(head, &grid(), |x, y, _| half(x, y, 1.)), "order 4, noll, z4 <= 0.6 nm");
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("needs its unit in the header"), "{head}: {} {}{}", r.code, r.out, r.err);
    }
    // The same wavefront in nm fails, and the plain ways to write the unit are still read.
    for head in ["x,y,w_nm", "x,y,w (nm)", "x,y,wavefront_error_nm", "x,y,opd nm"] {
        let r = go(&d, &csv(head, &grid(), |x, y, _| half(x, y, 633.)), "order 4, noll, z4 <= 0.6 nm");
        assert_eq!(r.code, 3, "{head}: {}{}", r.out, r.err);
        assert!(r.line("z4 (n 2, m 0)").contains("316.5000 +-"), "{head}: {}", r.out);
    }
}

/// Order 1 has 3 terms and needs 9 places. Three places given three times each are 9 rows and 3 places: piston and two tilts go through three
/// values exactly, whatever the wavefront is between them, so the residual and the doubt were 0 and any limit on the tilt was a PASS.
#[test]
fn a_place_given_again_does_not_count_as_another_point() {
    let d = Dir::new("zer8");
    let three = [(0., 0.), (0.9, 0.), (0., 0.9)];
    let copies: Vec<(f64, f64)> = (0..9).map(|i| three[i % 3]).collect();
    let r = go(&d, &csv("x,y,w_nm", &copies, |_, _, _| 0.), "order 1, ansi, z1 .. z2 <= 0.1 nm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked fit").contains("the 9 points stand at only 3 different places, too few for 3 terms: at least 9"), "{}", r.out);
    assert!(r.line("Not checked z1 .. z2").contains("no fit"), "{}", r.out);
    // Nine different places with the same values: the tilt is 0 and the limit holds, also when one of them is measured twice.
    let mut nine: Vec<(f64, f64)> = [-0.6, 0., 0.6].into_iter().flat_map(|x| [-0.6, 0., 0.6].into_iter().map(move |y| (x, y))).collect();
    for _ in 0..2 {
        let r = go(&d, &csv("x,y,w_nm", &nine, |_, _, _| 0.), "order 1, ansi, z1 .. z2 <= 0.1 nm");
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        nine.push((0., 0.));
    }
}

/// Three rings of six points, the usual Gauss sampling, with 0.5 nm of defocus. The points lie even all round, 60 degrees apart. That is 1.05 of the radius and
/// only 2.5 mean steps of root(pi / 18) = 0.42, so no side of the rim is gone. Order 2 has 6 terms and needs these 18 points.
#[test]
fn three_rings_of_six_points_have_no_open_side() {
    let d = Dir::new("zer9");
    let points: Vec<(f64, f64)> = [0.3357_f64, 0.7071, 0.9420].into_iter().flat_map(|r| (0..6).map(move |k| (r * f64::from(60 * k).to_radians().cos(), r * f64::from(60 * k).to_radians().sin()))).collect();
    let text = csv("x,y,w_nm", &points, |x, y, _| 0.5 * 3f64.sqrt() * (2. * (x * x + y * y) - 1.));
    let r = go(&d, &text, "order 2, noll, z4 <= 0.6 nm");
    assert!(r.code == 0 && r.line("PASS z4 <= 0.6 nm").contains("z4 0.5000 +- 0.0000 nm"), "{}{}", r.out, r.err);
    assert_eq!(go(&d, &text, "order 2, noll, z4 <= 0.4 nm").code, 3);
}
