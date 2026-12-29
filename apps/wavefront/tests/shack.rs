//! Row 118: a wavefront from the spots of a Shack-Hartmann sensor, through the real program. The spots are made up.

mod common;
use common::{wavefront, Dir};

const PITCH: f64 = 0.5;
const RADIUS: f64 = 2.5;

/// Spots of a wave of 200 nm of tilt along x, 30 nm of astigmatism sqrt(6) (x^2 - y^2) and 10 nm of spherical aberration
/// sqrt(5) (6 r^4 - 6 r^2 + 1), all as rms. The mean of each slope over a lenslet is worked by hand: the mean of x^3 over a side p around c is
/// c^3 + c p^2 / 4, that of x^2 is c^2 + p^2 / 12.
fn spots(keep: impl Fn(f64, f64) -> bool, shake: f64) -> String {
    let p = PITCH / RADIUS;
    let mut t = String::from("x_mm,y_mm,ref_x_um,ref_y_um,spot_x_um,spot_y_um\n");
    let mut sign = 1.;
    for j in -5..5 {
        for i in -5..5 {
            let (x, y) = ((f64::from(i) + 0.5) * PITCH, (f64::from(j) + 0.5) * PITCH);
            if !keep(x, y) {
                continue;
            }
            let (u, v) = (x / RADIUS, y / RADIUS);
            let quartic = |a: f64, b: f64| 5_f64.sqrt() * (24. * (a.powi(3) + a * p * p / 4. + a * (b * b + p * p / 12.)) - 12. * a);
            // nm for each pupil radius, then a slope: the radius is 2.5e6 nm.
            let sx = (200. * 2. + 30. * 6_f64.sqrt() * 2. * u + 10. * quartic(u, v)) / (RADIUS * 1e6);
            let sy = (-30. * 6_f64.sqrt() * 2. * v + 10. * quartic(v, u)) / (RADIUS * 1e6);
            let long = 5000. / (1. - sx * sx - sy * sy).sqrt();
            sign = -sign;
            t.push_str(&format!("{x},{y},100,-50,{},{}\n", 100. + long * sx + sign * shake, -50. + long * sy + sign * shake));
        }
    }
    t
}

const LINE: &str = "focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 4";

// Without the tilt the rms is sqrt(30^2 + 10^2) = 31.623 nm; with it sqrt(200^2 + 1000) = 202.485 nm.
#[test]
fn row_118_the_wavefront_from_the_spots_of_a_shack_hartmann_sensor() {
    let d = Dir::new("j118");
    let file = d.file("spots.csv", &spots(|_, _| true, 0.));
    let go = |file: &str, more: &str| wavefront(&["shack", file, &format!("{LINE}, {more}")]);
    let r = go(&file, "remove tilt, rms <= 31.7 nm, term 2 2 <= 30.1 nm, term 4 0 <= 10.1 nm, term 2 -2 <= 0.1 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Wavefront rms").contains(": 31.623 +- 0.000 nm"), "{}", r.out);
    assert!(r.line("Term 1 1").contains(": 200.000 ") && r.line("Term 4 0").contains(": 10.000 "), "{}", r.out);
    assert!(r.out.contains("finer than a lenslet"), "{}", r.out);
    assert_eq!(go(&file, "remove tilt, rms <= 31.5 nm").code, 3);
    assert!(go(&file, "remove nothing").line("Wavefront rms").contains(": 202.485 "));
    // Spots that shake by 0.05 um: the doubt is said, and a limit inside it is not judged.
    let noisy = d.file("noisy.csv", &spots(|_, _| true, 0.05));
    let r = go(&noisy, "remove tilt, rms <= 32 nm");
    assert!(r.code == 5 && r.out.contains("too close to call"), "{}{}", r.out, r.err);
    // The 10 nm of spherical aberration are above order 2. They are not hidden: the rms of the terms is 30 nm, and 30.5 nm does not pass.
    let low = wavefront(&["shack", &file, "focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 2, remove tilt, rms <= 30.5 nm"]);
    assert!(low.code != 0 && !low.out.contains("PASS rms"), "{}{}", low.out, low.err);
    // One dark lenslet in the middle: nobody knows the wave there.
    let dark = d.file("dark.csv", &spots(|x, y| x != 0.25 || y != 0.25, 0.));
    let r = go(&dark, "remove tilt, rms <= 40 nm");
    assert!(r.code == 5 && r.out.contains("1 lenslets inside the pupil have no spot"), "{}{}", r.out, r.err);
    assert!(r.line("Not checked rms").contains("the others are not known") && !r.out.contains("PASS"), "{}", r.out);
    // Nothing is assumed, and a lenslet beside the grid or there twice is refused.
    assert_eq!(wavefront(&["shack", &file, LINE]).code, 2);
    let text = std::fs::read_to_string(&file).unwrap();
    let twice = d.file("twice.csv", &format!("{text}{}\n", text.lines().nth(5).unwrap()));
    assert_eq!(go(&twice, "remove tilt").code, 2);
    let beside = d.file("beside.csv", &format!("{text}0.1,0.25,0,0,0,0\n"));
    assert_eq!(go(&beside, "remove tilt").code, 2);
}
