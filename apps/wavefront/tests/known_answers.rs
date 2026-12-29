//! Answers that are known without the program: from a formula of a textbook, or worked out here in another and simpler way. And the same data
//! written in another way, which must give the same answer, or with one thing wrong in it, which must not PASS. All data are made here.

mod common;
#[path = "common/drawn.rs"]
mod drawn;
use common::{wavefront, Dir, Run};
use drawn::Drawn;
use quarter_report::Answer;
use std::f64::consts::PI;
use wavefront::optics::{verdict, Line};
use wavefront::sums::calc_line;

/// The exit code of a whole answer, with the output beside it when it is another one.
fn exits(r: &Run, code: i32, what: &str) {
    assert_eq!(r.code, code, "{what}: {}{}", r.out, r.err);
}

/// Refused or not checked, and no word PASS anywhere.
fn open(r: &Run, what: &str) {
    assert!((r.code == 2 || r.code == 5) && !r.out.contains("PASS"), "{what}: exit {} {}{}", r.code, r.out, r.err);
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

/// The text with line `n` (the heading is 0) made anew, or left out when `new` gives none.
fn with_line(text: &str, n: usize, new: impl Fn(&str) -> Option<String>) -> String {
    text.lines().enumerate().filter_map(|(i, l)| if i == n { new(l) } else { Some(l.to_string()) }).map(|l| l + "\n").collect()
}

/// The text as a copy that broke off inside its last number.
fn cut(text: &str) -> &str {
    &text[..text.len() - 2]
}

/// The number behind `name` in a line.
fn after(line: &str, name: &str) -> f64 {
    let rest = line.split(name).nth(1).unwrap_or_else(|| panic!("no {name:?} in {line}"));
    rest.split_whitespace().next().unwrap().parse().unwrap_or_else(|_| panic!("no number behind {name:?} in {line}"))
}

fn near(got: f64, want: f64, by: f64, what: &str) {
    assert!((got - want).abs() <= by, "{what}: got {got}, want {want} within {by}");
}

// ---------------------------------------------------------------- M squared

/// The planes of a beam in mm, position and diameter, by the hyperbola of any textbook on lasers: d(z) = d0 root(1 + ((z - z0) / zR)^2) with
/// zR = pi d0^2 / (4 M2 wavelength). Here d0 = 0.4 mm at z0 = 500 mm, M2 = 2 and 1 um, so zR = pi 0.16 / 0.008 = 62.83 mm. Five planes lie
/// within one zR and six beyond two.
fn beam() -> Vec<(f64, f64)> {
    let zr = PI * 0.16 / 0.008;
    [-3., -2.6, -2.2, -0.9, -0.5, -0.1, 0.3, 0.7, 2.1, 2.5, 2.9].iter().map(|t: &f64| (500. + t * zr, 0.4 * (1. + t * t).sqrt())).collect()
}

fn planes(head: &str, rows: &[(f64, f64)], kz: f64, kd: f64) -> String {
    let rows: String = rows.iter().map(|r| format!("{},{}\n", r.0 * kz, r.1 * kd)).collect();
    format!("{head}\n{rows}")
}

const WIDTHS: &str = "position (mm), d4sigma diameter (um)";

fn m2(d: &Dir, text: &str, rest: &str) -> Result<Line, String> {
    let path = d.file("widths.csv", text);
    calc_line(&format!("m2 {path}, wavelength 1000 nm{rest}"))
}

fn answer(l: &Line) -> Answer {
    verdict(1, l).unwrap().answer
}

#[test]
fn m_squared_of_a_hyperbola_is_the_one_it_was_drawn_with() {
    let d = Dir::new("known-m2");
    let rows = beam();
    let text = planes(WIDTHS, &rows, 1., 1000.);
    let back: Vec<(f64, f64)> = rows.iter().rev().copied().collect();
    let ways = [
        ("as drawn", text.clone()),
        ("windows", crlf(&text)),
        ("from the last plane", planes(WIDTHS, &back, 1., 1000.)),
        ("in m, as a radius in mm", planes("position (m), d4sigma radius (mm)", &rows, 1e-3, 0.5)),
        ("in um and mm", planes("position (um), d4sigma diameter (mm)", &rows, 1000., 1.)),
    ];
    for (name, text) in &ways {
        let l = m2(&d, text, ", m2 <= 2.01").unwrap();
        // The points lie on the curve, so only the rounding of the sums is left.
        near(l.value("m2").unwrap(), 2., 1e-6, name);
        near(l.value("waist diameter").unwrap(), 400., 1e-3, name);
        near(l.value("rayleigh range").unwrap(), 62.831853, 1e-4, name);
        // The full angle far away is d0 / zR = 0.4 / 62.83 = 6.3662 mrad.
        near(l.value("full divergence").unwrap(), 6.366198, 1e-4, name);
        assert_eq!(answer(&l), Answer::Held, "{name}");
        assert_eq!(answer(&m2(&d, text, ", m2 <= 1.99").unwrap()), Answer::Crossed, "{name}");
    }
}

#[test]
fn one_wrong_width_or_a_lost_plane_takes_the_pass_of_m_squared_away() {
    let d = Dir::new("known-m2-bad");
    let rows = beam();
    // Any one width read 20 % too large. By the same least squares in Python M squared is then 2.03 to 2.06, over the limit, and the planes lie
    // less than 5 % off the curve, so it is a FAIL and not an open answer.
    for i in 0..rows.len() {
        let mut bad = rows.clone();
        bad[i].1 *= 1.2;
        let l = m2(&d, &planes(WIDTHS, &bad, 1., 1000.), ", m2 <= 2.01").unwrap();
        assert_eq!(answer(&l), Answer::Crossed, "plane {i}: {:?}", l.value("m2"));
    }
    let text = planes(WIDTHS, &rows, 1., 1000.);
    let whole = m2(&d, &text, ", planes 11, m2 <= 2.01").unwrap();
    assert_eq!(answer(&whole), Answer::Held);
    for (name, t) in [("a plane is lost", with_line(&text, 4, |_| None)), ("cut", cut(&text).to_string())] {
        let l = m2(&d, &t, ", planes 11, m2 <= 2.01").unwrap();
        assert!(matches!(answer(&l), Answer::NotChecked(_)), "{name}: {:?}", answer(&l));
    }
    let blank = with_line(&text, 4, |l| Some(format!("{},", l.split(',').next().unwrap())));
    let comma = with_line(&text, 4, |l| Some(l.replace('.', ",")));
    let bare = text.replacen("(um)", "", 1);
    for (name, t) in [("blank", blank), ("decimal comma", comma), ("no unit", bare)] {
        assert!(m2(&d, &t, ", m2 <= 2.01").is_err(), "{name}");
    }
}

// ---------------------------------------------------------------- Zernike terms

/// 24 points of the pupil: 8 even angles on three circles with r^2 = 1/2 and 1/2 +- root(2) / 4, the places of Chebyshev's rule with three equal
/// weights. The plain mean over them is the mean over the pupil for every product of two terms up to order 2. So the terms are orthonormal on these points, and
/// a coefficient is the mean of the wavefront times the term: no least squares are needed.
fn pupil() -> Vec<(f64, f64)> {
    let far = 2_f64.sqrt() / 4.;
    let circle = |s: f64| (0..8).map(move |k| (s.sqrt() * ((f64::from(k) + 0.5) * PI / 4.).cos(), s.sqrt() * ((f64::from(k) + 0.5) * PI / 4.).sin()));
    [0.5 - far, 0.5, 0.5 + far].into_iter().flat_map(circle).collect()
}

/// Noll's terms 1 to 6 (J. Opt. Soc. Am. 66, 207, 1976).
fn noll(x: f64, y: f64) -> [f64; 6] {
    let r2 = x * x + y * y;
    [1., 2. * x, 2. * y, 3_f64.sqrt() * (2. * r2 - 1.), 6_f64.sqrt() * 2. * x * y, 6_f64.sqrt() * (x * x - y * y)]
}

/// Coefficients of order 2, and some spherical aberration that the fit cannot take up.
fn aberrated(x: f64, y: f64) -> f64 {
    let r2 = x * x + y * y;
    let terms = noll(x, y);
    let sum: f64 = [7_f64, -3., 0., 0.5, 0.2, -0.4].iter().zip(terms).map(|(c, t)| c * t).sum();
    sum + 0.15 * 5_f64.sqrt() * (6. * r2 * r2 - 6. * r2 + 1.)
}

fn points(unit: &str, k: f64, w: &[f64]) -> String {
    let rows: String = pupil().iter().zip(w).map(|(p, w)| format!("{},{},{}\n", p.0, p.1, w * k)).collect();
    format!("x,y,w_{unit}\n{rows}")
}

#[test]
fn a_zernike_term_is_the_mean_of_the_wavefront_times_the_term() {
    let d = Dir::new("known-zernike");
    let places = pupil();
    let w: Vec<f64> = places.iter().map(|p| aberrated(p.0, p.1)).collect();
    let mean = |j: usize| places.iter().zip(&w).map(|(p, w)| w * noll(p.0, p.1)[j]).sum::<f64>() / 24.;
    let c: Vec<f64> = (0..6).map(mean).collect();
    near(c[3], 0.5, 1e-12, "the defocus that was put in");
    // What the six terms leave, over the 24 - 6 numbers that are free, and the standard error of a mean of 24.
    let left: f64 = places.iter().zip(&w).map(|(p, w)| (w - noll(p.0, p.1).iter().zip(&c).map(|(t, c)| t * c).sum::<f64>()).powi(2)).sum();
    let doubt = 2. * (left / 18.).sqrt() / 24_f64.sqrt();
    let (low, high) = (c[3] - doubt, c[3] + doubt);
    let nm = points("nm", 1., &w);
    // A thousandth of a nm is far over the rounding of the sums.
    for (name, text) in [("nm", nm.clone()), ("um", points("um", 1e-3, &w)), ("windows", crlf(&nm)), ("from the last point", upside_down(&nm))] {
        let file = d.file("p.csv", &text);
        let go = |lim: f64| wavefront(&["zernike", &file, &format!("order 2, noll, z4 <= {lim:.6} nm")]);
        exits(&go(high + 0.001), 0, name);
        exits(&go(high - 0.001), 5, name);
        exits(&go(low + 0.001), 5, name);
        exits(&go(low - 0.001), 3, name);
    }
    // In the numbering of the University of Arizona the same term is 2 r^2 - 1, without Noll's root of 3, so its number is that much larger.
    let file = d.file("p.csv", &nm);
    let root = 3_f64.sqrt();
    exits(&wavefront(&["zernike", &file, &format!("order 2, fringe, z4 <= {:.6} nm", high * root + 0.001)]), 0, "fringe");
    exits(&wavefront(&["zernike", &file, &format!("order 2, fringe, z4 <= {:.6} nm", low * root - 0.001)]), 3, "fringe");
    // One reading 3 nm off, a blank, no unit and a cut file: no PASS at 0.6 nm, which the sound file has.
    let line = "order 2, noll, z4 <= 0.6 nm";
    exits(&wavefront(&["zernike", &file, line]), 0, "sound");
    let mut wrong = w.clone();
    wrong[20] += 3.;
    let blank = with_line(&nm, 5, |l| Some(format!("{},", l.rsplit_once(',').unwrap().0)));
    for (name, text) in [("a wrong reading", points("nm", 1., &wrong)), ("blank", blank), ("no unit", nm.replacen("w_nm", "w", 1))] {
        open(&wavefront(&["zernike", &d.file("bad.csv", &text), line]), name);
    }
    exits(&wavefront(&["zernike", &d.file("cut.csv", cut(&nm)), line]), 5, "cut");
}

// ---------------------------------------------------------------- the map of a wavefront

/// A map out to 10 mm at 600 points of a sunflower spiral. Each point stands for the same area, so a plain mean over them is close to the mean over the circle.
fn map(head: &str, k: f64, w: impl Fn(f64, f64) -> f64) -> String {
    let turn = PI * (3. - 5_f64.sqrt());
    let rows: String = (0..600)
        .map(|n| {
            let (r, t) = (((f64::from(n) + 0.5) / 600.).sqrt(), f64::from(n) * turn);
            let (x, y) = (r * t.cos(), r * t.sin());
            format!("{:.6},{:.6},{}\n", 10. * x, 10. * y, k * w(x, y))
        })
        .collect();
    format!("x_mm,y_mm,{head}\n{rows}")
}

/// 300 nm of coma with a piston, a tilt and 80 nm of power that have to go.
fn coma(x: f64, y: f64) -> f64 {
    300. * (x * x + y * y) * x + 100. + 50. * x - 80. * (x * x + y * y)
}

const THROUGH: &str = "transmitted, wavelength 500 nm, out to 10 mm";

/// Balanced aberrations over an evenly lit round pupil, by the usual formulas (Born and Wolf, Principles of Optics, chapter 9): A r^3 cos t
/// less its tilt has an rms of A / root 72, A r^4 less its defocus A / (6 root 5), and A r^2 cos^2 t less its defocus A / (2 root 6). Highest less lowest
/// by hand: r^3 - 2/3 r runs from -1/3 to 1/3 along the diameter, r^4 - r^2 from -1/4 to 0, and r^2 cos 2t / 2 from -1/2 to 1/2.
#[test]
fn the_rms_of_balanced_aberrations_is_that_of_the_textbook() {
    let d = Dir::new("known-figure");
    let a = 300.;
    type Wave = fn(f64, f64) -> f64;
    let cases: [(&str, Wave, f64, f64); 3] = [
        ("coma", coma, a / 72_f64.sqrt(), 2. * a / 3.),
        ("spherical", |x, y| 300. * (x * x + y * y).powi(2) - 40. + 70. * y, a / (6. * 5_f64.sqrt()), a / 4.),
        ("astigmatism", |x, y| 300. * x * x + 10. * y, a / (2. * 6_f64.sqrt()), a),
    ];
    for (name, wave, rms, pv) in cases {
        let file = d.file("map.csv", &map("wavefront_nm", 1., wave));
        // 600 points are not the whole circle: their rms may be off by 1 %, and they do not reach the very edge, so pv may read low by some percent.
        let r = wavefront(&["figure", &file, &format!("{THROUGH}, rms <= {} nm, pv <= {} nm", rms * 1.01, pv * 1.01)]);
        exits(&r, 0, name);
        let r = wavefront(&["figure", &file, &format!("{THROUGH}, rms <= {} nm, pv <= {} nm", rms * 0.99, pv * 0.94)]);
        exits(&r, 3, name);
        assert!(r.out.contains("FAIL rms") && r.out.contains("FAIL pv"), "{name}: {}", r.out);
    }
}

#[test]
fn a_map_in_another_unit_or_order_is_the_same_map_and_one_wrong_point_fails() {
    let d = Dir::new("known-map");
    let nm = map("wavefront_nm", 1., coma);
    // The rms is 300 / root 72 = 35.36 nm, 0.0707 waves at 500 nm. The power that was put in is 80 nm.
    let (inside, outside) = ("rms <= 0.0714 waves, power <= 0.081 um, pv <= 200 nm", "rms <= 35 nm, power <= 0.158 waves, pv <= 180 nm");
    for (name, text) in [("nm", nm.clone()), ("waves", map("wavefront_waves", 1. / 500., coma)), ("windows", crlf(&nm)), ("from the last point", upside_down(&nm))] {
        let file = d.file("map.csv", &text);
        exits(&wavefront(&["figure", &file, &format!("{THROUGH}, {inside}")]), 0, name);
        let r = wavefront(&["figure", &file, &format!("{THROUGH}, {outside}")]);
        exits(&r, 3, name);
        assert!(!r.out.contains("PASS"), "{name}: {}", r.out);
    }
    // The same numbers as the height of a surface: one fringe at 500 nm is 250 nm of height, so 200 nm are 0.8 fringes and 180 nm are 0.72.
    let height = d.file("height.csv", &map("height_nm", 1., coma));
    let surface = |lim: &str| wavefront(&["figure", &height, &format!("wavelength 500 nm, out to 10 mm, irregularity <= {lim} fringes at 500 nm")]);
    exits(&surface("0.8"), 0, "surface");
    exits(&surface("0.72"), 3, "surface");
    // One point 300 nm too high.
    let line = format!("{THROUGH}, rms <= 0.0714 waves, pv <= 200 nm");
    let high = with_line(&nm, 301, |l| l.rsplit_once(',').map(|(p, v)| format!("{p},{}", v.parse::<f64>().unwrap() + 300.)));
    let r = wavefront(&["figure", &d.file("high.csv", &high), &line]);
    exits(&r, 3, "a wrong point");
    assert!(r.out.contains("FAIL rms") && r.out.contains("FAIL pv"), "{}", r.out);
    // A patch of 3 x 3 mm that was not measured, a blank and a heading that does not say the unit.
    let patch: String = nm
        .lines()
        .filter(|l| {
            let v: Vec<f64> = l.split(',').filter_map(|c| c.parse().ok()).collect();
            v.len() != 3 || !((2. ..5.).contains(&v[0]) && (2. ..5.).contains(&v[1]))
        })
        .map(|l| format!("{l}\n"))
        .collect();
    let blank = with_line(&nm, 301, |l| l.rsplit_once(',').map(|(p, _)| format!("{p},")));
    for (name, text) in [("patch", patch), ("blank", blank), ("no unit", nm.replacen("wavefront_nm", "wavefront", 1))] {
        open(&wavefront(&["figure", &d.file("bad.csv", &text), &line]), name);
    }
    exits(&wavefront(&["figure", &d.file("cut.csv", cut(&nm)), &line]), 5, "cut");
}

// ---------------------------------------------------------------- Shack-Hartmann

/// The spots of 10 x 10 lenslets of 0.5 mm, 5 mm before the camera, for a wave with these slopes. All spots are moved by `by` um more in x.
fn spots(by: f64, slope: impl Fn(f64, f64) -> (f64, f64)) -> String {
    let mut t = String::from("x_mm,y_mm,ref_x_um,ref_y_um,spot_x_um,spot_y_um\n");
    for i in 0..10 {
        for j in 0..10 {
            let (x, y) = (f64::from(i) * 0.5 - 2.25, f64::from(j) * 0.5 - 2.25);
            let (sx, sy) = slope(x, y);
            // The angles are under 1 in 4000: the slope, its sine and its tangent are the same to one part in ten million.
            t.push_str(&format!("{x},{y},{},{},{},{}\n", 1000. * x, 1000. * y, 1000. * x + 5000. * sx + by, 1000. * y + 5000. * sy));
        }
    }
    t
}

/// By plain geometry: a wave that comes to a focus 10 m away is r^2 / (2 x 10 m) high and has the slope r / 10 m. Over a pupil of radius a the rms of r^2 about its
/// mean is a^2 / root 12, so that of the wave is a^2 / (4 root 3 x 10 m) = 90.21 nm for a = 2.5 mm. Bent in x only it is x^2 / (2 x 10 m), and x^2 has the
/// mean a^2 / 4 and the mean square a^4 / 8, so its rms is a^2 / 4 and that of the wave a^2 / (8 x 10 m) = 78.125 nm.
#[test]
fn a_shack_hartmann_sensor_reads_a_sphere_and_a_cylinder_as_geometry_has_them() {
    let d = Dir::new("known-shack");
    let setup = "focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 2";
    let go = |text: &str, more: &str| wavefront(&["shack", &d.file("spots.csv", text), &format!("{setup}, {more}")]);
    let sphere = spots(0., |x, y| (x / 1e4, y / 1e4));
    let cylinder = spots(0., |x, _| (x / 1e4, 0.));
    // All spots 3 um to one side is a tilt, and the tilt is taken out.
    let tilted = spots(3., |x, y| (x / 1e4, y / 1e4));
    for (name, text) in [("sphere", sphere.clone()), ("windows", crlf(&sphere)), ("from the last lenslet", upside_down(&sphere)), ("tilted", tilted.clone())] {
        exits(&go(&text, "remove tilt, rms <= 90.3 nm, term 2 0 <= 0.0903 um"), 0, name);
        let r = go(&text, "remove tilt, rms <= 90.1 nm, term 2 0 <= 0.0901 um");
        exits(&r, 3, name);
        assert!(!r.out.contains("PASS"), "{name}: {}", r.out);
    }
    exits(&go(&cylinder, "remove tilt, rms <= 78.2 nm"), 0, "cylinder");
    exits(&go(&cylinder, "remove tilt, rms <= 78.05 nm"), 3, "cylinder");
    // Without its defocus nothing is left of the sphere. With its tilt the tilted one is far over: 3 um in 5 mm over a radius of 2.5 mm is 750 nm rms.
    exits(&go(&sphere, "remove tilt defocus, rms <= 0.1 nm"), 0, "without defocus");
    exits(&go(&tilted, "remove nothing, rms <= 740 nm"), 3, "with tilt");
    // One spot 20 um off, one lenslet missing, one blank: what the wave does there is not known. Line 56 is the lenslet at 0.25, 0.25 mm.
    assert!(sphere.lines().nth(56).unwrap().starts_with("0.25,0.25,"));
    let moved = with_line(&sphere, 56, |l| {
        let c: Vec<&str> = l.split(',').collect();
        Some(format!("{},{},{}", c[..4].join(","), c[4].parse::<f64>().unwrap() + 20., c[5]))
    });
    let blank = with_line(&sphere, 56, |l| l.rsplit_once(',').map(|(p, _)| format!("{p},")));
    for (name, text) in [("moved", moved), ("missing", with_line(&sphere, 56, |_| None)), ("blank", blank), ("no unit", sphere.replacen("spot_x_um", "spot_x", 1))] {
        open(&go(&text, "remove tilt, rms <= 90.3 nm"), name);
    }
    open(&go(cut(&sphere), "remove tilt, rms <= 90.3 nm"), "cut");
}

// ---------------------------------------------------------------- the width of a line

const LINE: f64 = 500.804;

/// By definition a Lorentz curve falls to half at its half width.
fn lorentz(w: f64) -> f64 {
    1000. / (1. + ((w - LINE) / 0.1).powi(2))
}

/// A Gauss curve is at half where (w / s)^2 = 2 ln 2, so its full width is 2 root(2 ln 2) s = 2.3548 s.
fn gauss(w: f64) -> f64 {
    1000. * (-0.5 * ((w - LINE) / 0.1).powi(2)).exp()
}

/// Rows every 0.01 nm from 500 nm on, from step `from` to step `to`. `row` writes one from its wavelength in nm and its step.
fn sweep(head: &str, from: i32, to: i32, row: impl Fn(f64, i32) -> String) -> String {
    let rows: String = (from..=to).map(|i| row(500. + 0.01 * f64::from(i), i) + "\n").collect();
    format!("{head}\n{rows}")
}

#[test]
fn a_lorentz_and_a_gauss_line_have_the_widths_of_their_formulas() {
    let d = Dir::new("known-line");
    let go = |text: &str, line: &str| wavefront(&["linewidth", &d.file("line.csv", text), line]);
    let plain = |f: fn(f64) -> f64, floor: f64| sweep("wavelength_nm,intensity", 1, 160, |w, _| format!("{w},{}", f(w) + floor));
    // The limits lie a step and more beyond the samples beside the crossings, and those two steps are the doubt of the program.
    for (name, f, width) in [("lorentz", lorentz as fn(f64) -> f64, 0.2), ("gauss", gauss as fn(f64) -> f64, 2. * (2. * 2_f64.ln()).sqrt() * 0.1)] {
        let (wide, narrow) = (width + 0.025, width - 0.025);
        for (floor, background) in [(0., "none"), (400., "400")] {
            let text = plain(f, floor);
            let r = go(&text, &format!("background {background}, fwhm <= {wide} nm, resolving power >= {}", LINE / wide));
            exits(&r, 0, name);
            // Half height lies between two samples, and a straight line there is off by less than a part in 100.
            near(after(r.line("INFO fwhm"), "fwhm: "), width, 0.01 * width, name);
            near(after(r.line("INFO fwhm"), "resolving power "), LINE / width, 0.01 * LINE / width, name);
            let r = go(&text, &format!("background {background}, fwhm <= {narrow} nm, resolving power >= {}", LINE / narrow));
            exits(&r, 3, name);
            assert!(!r.out.contains("PASS"), "{name}: {}", r.out);
        }
    }
    // On a floor of 400 the half of the height is not the half of the top. Read with the floor in it the line is 0.31 nm wide.
    let text = plain(gauss, 400.);
    exits(&go(&text, "background minimum, fwhm <= 0.26 nm"), 0, "the floor of the file");
    exits(&go(&text, "background none, fwhm <= 0.26 nm"), 3, "with the floor");
}

#[test]
fn a_spectrum_written_another_way_has_the_same_width_and_a_damaged_one_none() {
    let d = Dir::new("known-spectrum");
    let line = "background none, fwhm <= 0.22 nm, resolving power >= 2300";
    let go = |text: &str, line: &str| wavefront(&["linewidth", &d.file("line.csv", text), line]);
    let nm = sweep("wavelength_nm,intensity", 1, 160, |w, _| format!("{w},{}", lorentz(w)));
    let width = after(go(&nm, line).line("INFO fwhm"), "fwhm: ");
    for (name, text) in [
        ("nm", nm.clone()),
        ("um", sweep("wavelength_um,intensity", 1, 160, |w, _| format!("{},{}", w / 1000., lorentz(w)))),
        ("pm", sweep("wavelength_pm,intensity", 1, 160, |w, _| format!("{},{}", w * 1000., lorentz(w)))),
        ("columns changed over", sweep("intensity,wavelength_nm", 1, 160, |w, _| format!("{},{w}", lorentz(w)))),
        ("from the last row", upside_down(&nm)),
        ("windows", crlf(&nm)),
        ("a longer record", sweep("wavelength_nm,intensity", -150, 400, |w, _| format!("{w},{}", lorentz(w)))),
        ("twice the light", sweep("wavelength_nm,intensity", 1, 160, |w, _| format!("{w},{}", 2. * lorentz(w)))),
    ] {
        let r = go(&text, line);
        exits(&r, 0, name);
        // Six decimals are printed.
        near(after(r.line("INFO fwhm"), "fwhm: "), width, 2e-6, name);
        exits(&go(&text, "background none, fwhm <= 180 pm"), 3, name);
    }
    // One sample at 500.2 nm that reads 700 of 1000 may be a second line, and one at the top that reads double hides the height of the line.
    let one = |at: i32, value: f64| sweep("wavelength_nm,intensity", 1, 160, |w, i| format!("{w},{}", if i == at { value } else { lorentz(w) }));
    let hole = with_line(&nm, 30, |l| Some(format!("{},", l.split(',').next().unwrap())));
    let gap: String = nm.lines().enumerate().filter(|(i, _)| !(30..50).contains(i)).map(|(_, l)| format!("{l}\n")).collect();
    let comma = nm.replace('.', ",");
    for (name, text) in [("a second peak", one(20, 700.)), ("a hot sample on the line", one(80, 2. * lorentz(500.8))), ("blank", hole), ("gap", gap), ("decimal comma", comma), ("no unit", nm.replacen("_nm", "", 1))] {
        open(&go(&text, line), name);
    }
    exits(&go(cut(&nm), line), 5, "cut");
}

// ---------------------------------------------------------------- the colour of a spectrum

/// Light with the same power at every wavelength is the illuminant E of the CIE: x and y are 1/3 by the way the observer of 1931 was made. From that u' = 4 / 19 and
/// v' = 9 / 19, and the nearest black body has 5455 K, as is usually given for E.
#[test]
fn light_of_equal_power_has_a_third_for_x_and_y() {
    let d = Dir::new("known-colour");
    let flat = |step: usize, last: usize, power: f64| -> String { (380..=last).step_by(step).map(|w| format!("{w},{power}\n")).collect() };
    let file = |rows: &str| d.file("light.csv", &format!("wavelength_nm,power\n{rows}"));
    let inside = "x 0.332 .. 0.335, y 0.332 .. 0.335, u' 0.2095 .. 0.2115, v' 0.4727 .. 0.4747, cct 5430 .. 5480 K";
    for (name, rows) in [("5 nm", flat(5, 780, 1.)), ("1 nm", flat(1, 780, 1.)), ("brighter", flat(5, 780, 250.)), ("a longer record", flat(5, 830, 1.)), ("windows", crlf(&flat(5, 780, 1.)))] {
        exits(&wavefront(&["colour", &file(&rows), inside]), 0, name);
        let r = wavefront(&["colour", &file(&rows), "x <= 0.332, y >= 0.335, cct <= 5400 K"]);
        exits(&r, 3, name);
        assert!(!r.out.contains("PASS"), "{name}: {}", r.out);
    }
    let rows = flat(5, 780, 1.);
    // One reading at 450 nm that is 20 times too high makes the light blue.
    let blue = wavefront(&["colour", &file(&rows.replacen("450,1\n", "450,20\n", 1)), "x 0.332 .. 0.335, y 0.332 .. 0.335"]);
    exits(&blue, 3, "one wrong reading");
    assert!(blue.out.contains("FAIL x") && blue.out.contains("FAIL y"), "{}", blue.out);
    for (name, bad) in [("a missing row", rows.replacen("500,1\n", "", 1)), ("blank", rows.replacen("500,1\n", "500,\n", 1)), ("decimal comma", rows.replacen("500,1\n", "500,1,0\n", 1)), ("cut", rows[..rows.len() - 2].to_string())] {
        open(&wavefront(&["colour", &file(&bad), inside]), name);
    }
}

// ---------------------------------------------------------------- the edge

/// A step with a blur of Gauss of s pixels has the MTF exp(-2 pi^2 s^2 f^2) (the transform of a Gauss curve). Drawn so that it is 0.5 at 0.25 cy/px. With pixels of 4 um that is
/// 62.5 lp/mm, and with 3000 lines 750 LP/PH and 1500 LW/PH. The limits lie 4 % to each side, and the program gives itself a doubt of about 1.5 %.
#[test]
fn an_edge_seen_from_the_other_side_or_in_other_units_has_the_same_mtf() {
    let d = Dir::new("known-edge");
    let setup = "whole picture, linear, pixel 4 um, picture height 3000 px";
    let holds = "mtf50 >= 0.24 cy/px, mtf50 >= 60 lp/mm, mtf50 >= 720 LP/PH, mtf50 >= 1440 LW/PH, mtf 62.5 lp/mm >= 0.47";
    let misses = "mtf50 >= 0.26 cy/px, mtf50 >= 65 lp/mm, mtf50 >= 780 LP/PH, mtf50 >= 1560 LW/PH, mtf 62.5 lp/mm >= 0.53";
    let draw = |h: usize, mtf50: f64| {
        let mut p = Drawn::grey(100, h);
        p.edge([0, 0, 100, h], mtf50);
        p
    };
    let mut mirrored = draw(100, 0.25);
    mirrored.v.chunks_mut(100).for_each(|row| row.reverse());
    let mut negative = draw(100, 0.25);
    negative.v.iter_mut().for_each(|v| *v = 1. - *v);
    let mut dull = draw(100, 0.25);
    dull.v.iter_mut().for_each(|v| *v = 0.5 + (*v - 0.5) / 2.);
    for (name, p) in [("as drawn", draw(100, 0.25)), ("mirrored", mirrored), ("dark for bright", negative), ("half the contrast", dull), ("a taller picture", draw(160, 0.25))] {
        let r = wavefront(&["edge", &p.save(&d.0.join("edge.png")), &format!("{setup}, {holds}, {misses}")]);
        exits(&r, 3, name);
        let count = |word: &str| r.out.lines().filter(|l| l.starts_with(word)).count();
        assert!(count("PASS ") == 5 && count("FAIL ") == 5, "{name}: {}", r.out);
    }
    let good = draw(100, 0.25).save(&d.0.join("good.png"));
    exits(&wavefront(&["edge", &good, &format!("{setup}, {holds}")]), 0, "a good edge");
    exits(&wavefront(&["edge", &draw(100, 0.22).save(&d.0.join("soft.png")), &format!("{setup}, {holds}")]), 3, "a softer edge");
    // A picture that broke off, no word on how the numbers follow the light, and lp/mm without the size of a pixel.
    let bytes = std::fs::read(&good).unwrap();
    let half = d.0.join("half.png");
    std::fs::write(&half, &bytes[..bytes.len() / 2]).unwrap();
    open(&wavefront(&["edge", &half.to_string_lossy(), &format!("{setup}, {holds}")]), "half a picture");
    open(&wavefront(&["edge", &good, "whole picture, mtf50 >= 0.24 cy/px"]), "how the light goes");
    open(&wavefront(&["edge", &good, "whole picture, linear, mtf50 >= 60 lp/mm"]), "no pixel");
}

// ---------------------------------------------------------------- a lot

/// Eight parts, each with its MTF and its distortion. The worst are P4 with an MTF of 0.36 and P7 with a distortion of -1.9 %.
const MTF: [f64; 8] = [0.41, 0.44, 0.39, 0.36, 0.42, 0.47, 0.40, 0.43];
const BEND: [f64; 8] = [1.1, -0.7, 0.4, 1.3, -1.6, 0.9, -1.9, 0.2];

fn lot(mtf: impl Fn(usize) -> String, bend: impl Fn(usize) -> String) -> String {
    let rows: String = (0..8).map(|i| format!("P{n},{},0.7,30 lp/mm,mtf\nP{n},{},1.0,,distortion\n", mtf(i), bend(i), n = i + 1)).collect();
    format!("part,value,unit,field,frequency,quantity\n{rows}")
}

#[test]
fn a_lot_is_as_good_as_its_worst_part_in_any_unit_and_order() {
    let d = Dir::new("known-lot");
    let go = |spec: &str, text: &str| wavefront(&["check", &d.file("spec.csv", spec), &d.file("measured.csv", text)]);
    let plain = lot(|i| format!("{},", MTF[i]), |i| format!("{},%", BEND[i]));
    let usual: String = std::iter::once("quantity,frequency,field,value,unit,part\n".to_string())
        .chain((0..8).map(|i| format!("mtf,30 lp/mm,0.7,{},,P{n}\ndistortion,,1.0,{},%,P{n}\n", MTF[i], BEND[i], n = i + 1)))
        .collect();
    let inside = "mtf, 30 lp/mm, field 0.7, >= 0.359\ndistortion, field 1.0, <= 1.91 %\n";
    let outside = "mtf, 30 lp/mm, field 0.7, >= 0.361\ndistortion, field 1.0, <= 1.89 %\n";
    for (name, text) in [
        ("columns changed over", plain.clone()),
        ("columns as in the help", usual),
        ("the other unit", lot(|i| format!("{:.1},%", 100. * MTF[i]), |i| format!("{:.4},fraction", BEND[i] / 100.))),
        ("from the last part", upside_down(&plain)),
        ("windows", crlf(&plain)),
    ] {
        exits(&go(inside, &text), 0, name);
        let r = go(outside, &text);
        exits(&r, 3, name);
        assert_eq!(r.out.lines().filter(|l| l.starts_with("FAIL ")).count(), 2, "{name}: {}", r.out);
    }
    // One soft part of eight, one part without its distortion, one without the unit, a blank value and a cut file.
    let soft = go(inside, &lot(|i| format!("{},", if i == 5 { 0.31 } else { MTF[i] }), |i| format!("{},%", BEND[i])));
    exits(&soft, 3, "a soft part");
    assert!(soft.out.lines().any(|l| l.starts_with("FAIL ") && l.contains(": part P6: ")), "{}", soft.out);
    exits(&go(inside, &with_line(&plain, 6, |_| None)), 5, "a part without its distortion");
    exits(&go(inside, &with_line(&plain, 6, |l| Some(l.replace('%', "")))), 5, "a distortion without its unit");
    open(&go(inside, &with_line(&plain, 5, |l| Some(l.replace("0.39", "")))), "a blank value");
    exits(&go(inside, cut(&plain)), 5, "cut");
}

/// The standard deviation without a mean: the squares of all differences between two parts, over n (n - 1).
#[test]
fn the_spread_of_a_lot_is_that_of_the_differences_between_its_parts() {
    let d = Dir::new("known-spread");
    let v = [11.2, 10.9, 11.4, 10.7, 11.0, 11.3];
    let pairs: f64 = (0..6).flat_map(|i| (0..i).map(move |j| (i, j))).map(|(i, j)| (v[i] - v[j]) * (v[i] - v[j])).sum();
    let sd = (pairs / 30_f64).sqrt();
    let mm: String = (0..6).map(|i| format!("S{n},{n},{},mm\n", v[i], n = i + 1)).collect();
    let mm = format!("part,order,value,unit\n{mm}");
    let mixed: String = (0..6).map(|i| if i % 2 == 0 { format!("um,{:.0},{n},S{n}\n", 1000. * v[i], n = i + 1) } else { format!("cm,{:.2},{n},S{n}\n", v[i] / 10., n = i + 1) }).collect();
    let mixed = format!("unit,value,order,part\n{mixed}");
    let go = |text: &str, line: &str| wavefront(&["spread", &d.file("lot.csv", text), line]);
    for (name, text) in [("mm", mm.clone()), ("um and cm, columns changed over", mixed), ("from the last part", upside_down(&mm)), ("windows", crlf(&mm))] {
        // The worst part has 10.7 mm.
        let r = go(&text, "eyebox width >= 10.69 mm");
        exits(&r, 0, name);
        // Four digits are printed.
        near(after(r.line("INFO spread"), "standard deviation "), sd, 1e-3 * sd, name);
        let r = go(&text, "eyebox width >= 10.71 mm");
        exits(&r, 3, name);
        assert!(r.line("FAIL ").contains("1 of 6 parts fail (S4)"), "{name}: {}", r.out);
    }
    let short = go(&mm.replacen("S2,2,10.9,mm", "S2,2,9.9,mm", 1), "eyebox width >= 10.69 mm");
    exits(&short, 3, "one bad part");
    open(&go(&mm.replacen("10.9,mm", ",mm", 1), "eyebox width >= 10.69 mm"), "blank");
    open(&go(&mm.replacen("10.9,mm", "10.9,", 1), "eyebox width >= 10.69 mm"), "no unit");
    exits(&go(cut(&mm), "eyebox width >= 10.69 mm"), 5, "cut");
}
