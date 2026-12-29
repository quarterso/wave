//! A transmitted wavefront map: the light that went through a lens or a window, in waves or nm. All maps are made up, and the numbers
//! come from Python, with the least squares in fractions, and from the formulas of the Zernike terms.

mod common;

use common::{wavefront, Dir, Run};

/// Thousandths of a wave on points 1 mm apart, 49 inside 4 mm: a tilt, a power and an uneven part. Each row is y, and x from its left
/// edge on (0, then -3, -3 .. 3 and so on, as the circle has it).
/// Python: before anything is taken away the rms about the mean is 0.133005 waves. Without piston, tilt and power it is 0.0612157 waves,
/// which is 38.7373 nm at 632.8 nm, and highest less lowest is 0.254981 waves, 161.352 nm. The power is 0.235003 waves at the edge.
const ROWS: [(i32, &[i32]); 9] = [
    (-4, &[572]),
    (-3, &[451, 475, 403, 455, 631]),
    (-2, &[306, 326, 290, 418, 490, 506, 686]),
    (-1, &[265, 405, 309, 417, 289, 365, 645]),
    (0, &[432, 228, 268, 332, 200, 312, 448, 608, 572]),
    (1, &[215, 155, 159, 227, 359, 335, 595]),
    (2, &[246, 306, 250, 298, 450, 486, 626]),
    (3, &[301, 405, 433, 385, 481]),
    (4, &[432]),
];

fn small(unit: &str, k: f64, keep: impl Fn(i32, i32) -> bool) -> String {
    let mut t = format!("x_mm,y_mm,{unit}\n");
    for (y, row) in ROWS {
        let left = -(row.len() as i32 - 1) / 2;
        for (i, v) in row.iter().enumerate() {
            let x = left + i as i32;
            if keep(x, y) {
                t.push_str(&format!("{x},{y},{}\n", f64::from(*v) / 1000. * k));
            }
        }
    }
    t
}

fn go(file: &str, cells: &str) -> Run {
    wavefront(&["figure", file, &format!("transmitted, wavelength 632.8 nm, out to 4 mm{cells}")])
}

#[test]
fn the_rms_after_the_least_squares_is_that_of_python() {
    let d = Dir::new("tw-small");
    let waves = d.file("waves.csv", &small("wavefront_waves", 1., |_, _| true));
    let r = go(&waves, ", rms <= 0.07 waves, pv <= 0.26 waves, power <= 0.24 waves");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Wavefront rms").contains("0.0612 waves at 632.8 nm, 38.737 nm"), "{}", r.out);
    assert!(r.line("Wavefront pv").contains("0.255 waves at 632.8 nm, 161.352 nm"), "{}", r.out);
    assert!(r.line("Wavefront power").contains("0.235 waves"), "{}", r.out);
    assert!(r.line("PASS rms").contains("against <= 0.07 waves"), "{}", r.out);
    // No factor of 2 and no word of a surface.
    assert!(!r.out.contains("twice") && !r.out.contains("surface") && !r.out.contains("fringes"), "{}", r.out);
    // The same map in nm gives the same answer.
    let nm = d.file("nm.csv", &small("wavefront_nm", 632.8, |_, _| true));
    assert_eq!(go(&nm, "").line("Wavefront rms"), r.line("Wavefront rms"));
}

#[test]
fn a_transmitted_wavefront_over_its_limit_fails() {
    let d = Dir::new("tw-fail");
    let f = d.file("m.csv", &small("wavefront_waves", 1., |_, _| true));
    for limit in ["rms <= 0.06 waves", "rms <= 38 nm", "pv <= 0.25 waves", "power <= 0.2 waves at 632.8 nm", "rms <= 0.0612 waves"] {
        let r = go(&f, &format!(", {limit}"));
        assert_eq!(r.code, 3, "{limit}: {}{}", r.out, r.err);
    }
    // 0.0612157 is over 0.0612 and must not read the same.
    let r = go(&f, ", rms <= 0.0612 waves");
    assert!(r.line("FAIL rms").contains("0.06122 waves against <= 0.0612 waves"), "{}", r.out);
    // Half of it, as for a surface, would have held 25 nm.
    assert_eq!(go(&f, ", rms <= 25 nm").code, 3);
}

#[test]
fn a_map_with_a_hole_or_a_short_edge_is_not_checked() {
    let d = Dir::new("tw-hole");
    // Without the nine points from 0 to 2 mm on both axes 40 are left, and that corner of the circle is not known.
    let hole = d.file("hole.csv", &small("wavefront_waves", 1., |x, y| !((0..=2).contains(&x) && (0..=2).contains(&y))));
    let r = go(&hole, ", rms <= 1 waves");
    assert!(r.code == 5 && !r.out.contains("PASS rms") && r.out.contains("the wavefront there is not known"), "{}{}", r.out, r.err);
    // 37 points out to 3.2 mm do not reach the edge at 4 mm. What is over its limit still fails.
    let short = d.file("short.csv", &small("wavefront_waves", 1., |x, y| x * x + y * y <= 10));
    let r = go(&short, ", rms <= 1 waves");
    assert!(r.code == 5 && r.out.contains("of 8 directions"), "{}{}", r.out, r.err);
    assert_eq!(go(&short, ", rms <= 0.001 waves").code, 3);
}

/// Python: when the points under 0.4 waves are in the file six times, not once, the rms falls from 0.0612157 to 0.0527740 and would hold 0.055.
#[test]
fn a_point_given_twice_is_refused_and_never_brings_the_rms_down() {
    let d = Dir::new("tw-twice");
    let go = |file: &str, more: &str| wavefront(&["figure", file, &format!("{more}wavelength 632.8 nm, out to 4 mm, rms <= 55 nm")]);
    // In nm, a thousand to the wave of the table, as a wavefront and as a surface.
    for (head, more) in [("wavefront_nm", "transmitted, "), ("height_nm", "")] {
        let map = small(head, 1000., |_, _| true);
        let r = go(&d.file("once.csv", &map), more);
        assert!(r.code == 3 && r.line("FAIL rms").contains("61.216 nm"), "{head}: {}{}", r.out, r.err);
        let calm: String = map.lines().skip(1).filter(|l| l.rsplit(',').next().unwrap().parse::<f64>().unwrap() < 400.).map(|l| format!("{l}\n")).collect();
        let r = go(&d.file("six.csv", &format!("{map}{}", calm.repeat(5))), more);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("given twice"), "{head}: {}{}", r.out, r.err);
        // One point, with the minus sign that some programs write before a 0.
        let r = go(&d.file("zero.csv", &format!("{map}-0,-0.0,200\n")), more);
        assert!(r.code == 2 && r.err.contains("x 0 mm, y 0 mm"), "{head}: {}{}", r.out, r.err);
    }
}

/// W = a Z4 + b Z6 with Noll's terms: Z4 = sqrt(3) (2 r^2 - 1) is all power, and Z6 = sqrt(6) r^2 cos 2t has the rms 1 over the circle. So |b| is
/// left. On points 0.25 mm apart out to 10 mm the mean of Z6^2 is a little under 1: Python gives 0.993928 |b|.
#[test]
fn defocus_goes_and_astigmatism_stays() {
    let map = |a: f64, b: f64| {
        let mut t = String::from("x_mm,y_mm,wavefront_waves\n");
        for j in -40..=40 {
            for i in -40..=40 {
                if i * i + j * j <= 1600 {
                    let (x, y) = (f64::from(i) / 40., f64::from(j) / 40.);
                    let w = a * 3_f64.sqrt() * (2. * (x * x + y * y) - 1.) + b * 6_f64.sqrt() * (x * x - y * y);
                    t.push_str(&format!("{},{},{w}\n", f64::from(i) / 4., f64::from(j) / 4.));
                }
            }
        }
        t
    };
    let d = Dir::new("tw-noll");
    for (n, a, b) in [(0, 0.3, 0.094), (1, -2., -0.094), (2, 0.3, 0.05)] {
        let f = d.file(&format!("m{n}.csv"), &map(a, b));
        let r = wavefront(&["figure", &f, "transmitted, wavelength 632.8 nm, out to 10 mm, order 4, rms <= 0.07 waves"]);
        // 0.094 waves is over 0.07 and 0.05 is under it.
        assert_eq!(r.code, if b.abs() > 0.07 { 3 } else { 0 }, "{}{}", r.out, r.err);
        let l = r.line("Wavefront rms: ");
        let rms: f64 = l["Wavefront rms: ".len()..].split(' ').next().unwrap().parse().unwrap();
        assert!((rms - 0.993928 * b.abs()).abs() < 1e-4, "{l}");
        // The terms themselves are a and b, in waves rms.
        assert!(r.line("Zernike 2 0:").ends_with(&format!(" {a} waves")), "{}", r.out);
        assert!(r.line("Zernike 2 2:").ends_with(&format!(" {b} waves")), "{}", r.out);
    }
}

#[test]
fn a_surface_and_a_wavefront_are_never_taken_for_each_other() {
    let d = Dir::new("tw-kind");
    let wave = d.file("wave.csv", &small("wavefront_nm", 632.8, |_, _| true));
    let r = wavefront(&["figure", &wave, "wavelength 632.8 nm, out to 4 mm, rms <= 100 nm"]);
    assert!(r.code == 2 && r.err.contains("transmitted"), "{}{}", r.out, r.err);
    for head in ["height_nm", "phase_rad"] {
        let f = d.file("surface.csv", &small(head, 1., |_, _| true));
        let r = go(&f, ", rms <= 1 waves");
        assert!(r.code == 2 && r.err.contains("wavefront_waves or wavefront_nm"), "{}{}", r.out, r.err);
    }
    // Fringes, another wavelength, another name, no size and a word twice.
    for wrong in ["rms <= 1 fringes at 546.07 nm", "rms <= 0.07 waves at 550 nm", "irregularity <= 0.1 waves", "rms <= 0.07", "rms >= 0.01 waves", "transmitted"] {
        assert_eq!(go(&wave, &format!(", {wrong}")).code, 2, "{wrong}");
    }
}
