//! Row 84: phase profile and efficiency of a diffractive element (lens, grating, axicon, beam shaper, any profile), through the real program.

mod common;
use common::{wavefront, Dir};

const LENS: &str = "focal length 100 mm, diameter 10 mm, wavelength 550 nm, index 1.5";

// By hand. The path at the edge is sqrt(25 + 10000) - 100 = 0.1249220 mm = 227.13 waves: 227 zones. The first ends at sqrt(2 x 0.00055 x 100) =
// 0.33166 mm. The period at the edge is 0.55 um x sqrt(10025) / 5 = 11.0137 um. A whole wave is 0.55 / 0.5 = 1.1 um high, seven of eight steps 0.9625 um.
// Eight steps send sinc(1/8)^2 = 94.96 % into order 1, two steps sinc(1/2)^2 = 40.53 %, a smooth relief all.
#[test]
fn the_phase_profile_and_efficiency_of_a_diffractive_lens() {
    let d = Dir::new("j84");
    let go = |more: &str| wavefront(&["doe", &format!("{LENS}, {more}")]);
    let to = d.0.join("profile.csv").to_string_lossy().into_owned();
    let r = wavefront(&["doe", &format!("{LENS}, levels 8, efficiency >= 94.9 %, smallest step >= 1.3 um"), "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Zones number").contains("227 whole zones") && r.out.contains("11.014 um") && r.out.contains("1.100 um for a whole wave"), "{}", r.out);
    assert!(r.line("PASS efficiency").contains("94.96"), "{}", r.out);
    assert_eq!(go("levels 8, efficiency >= 95 %").code, 3);
    // The outer step is 11.0137 / 8 = 1.377 um wide.
    assert_eq!(go("levels 8, smallest step >= 1.4 um").code, 3);
    assert!(go("levels 2").line("Light efficiency").contains("40.528 %"));
    assert!(go("levels 2, order -1").line("Light efficiency").contains("40.528 %"));
    assert!(go("levels smooth").line("Light efficiency").contains("100.000 %"));
    // At 450 nm the same relief is 1.2222 waves deep: sinc(0.2222)^2 = 84.77 %, and the focus moves to 100 x 550 / 450 = 122.222 mm.
    let r = go("levels smooth, at 450 nm index 1.5, efficiency >= 85 %");
    assert!(r.code == 3 && r.line("FAIL efficiency").contains("84.77") && r.line("FAIL efficiency").contains("122.222 mm"), "{}{}", r.out, r.err);
    // The profile: a full wave in the middle, half a wave where the path is half a wave, and never more than the relief is high.
    let rows: Vec<Vec<f64>> = std::fs::read_to_string(&to).unwrap().lines().skip(1).map(|l| l.split(',').map(|c| c.parse().unwrap()).collect()).collect();
    assert_eq!(rows.len(), 2001);
    assert!((rows[0][1] - std::f64::consts::TAU).abs() < 1e-9 && (rows[0][2] - 0.9625).abs() < 1e-9);
    // r = 0.2 mm: 0.04 / 200 / 0.00055 = 0.363636 waves of path, so 0.636364 of a wave: 3.99839 rad, on the sixth step (5/8 of 1.1 um).
    let at = &rows[80];
    assert!((at[0] - 0.2).abs() < 1e-12 && (at[1] - 3.9984).abs() < 1e-3 && (at[2] - 0.6875).abs() < 1e-9, "{at:?}");
    assert!(rows.iter().all(|r| r[2] <= 0.9625 + 1e-9 && r[2] >= 0.));
    // A fast lens has outer zones of 1.2 um, where the scalar theory promises too much: no PASS.
    let r = wavefront(&["doe", "focal length 10 mm, diameter 10 mm, wavelength 550 nm, index 1.5, levels smooth, efficiency >= 90 %"]);
    assert!(r.code == 5 && r.out.contains("scalar theory reads too high"), "{}{}", r.out, r.err);
    // Nothing is assumed.
    assert_eq!(wavefront(&["doe", LENS]).code, 2);
    assert_eq!(go("levels 1").code, 2);
}

const PLATE: &str = "wavelength 550 nm, index 1.5";

fn rows(path: &str) -> Vec<Vec<f64>> {
    std::fs::read_to_string(path).unwrap().lines().skip(1).map(|l| l.split(',').map(|c| c.parse().unwrap()).collect()).collect()
}

/// The phase in waves without its jumps.
fn unwrapped(rows: &[Vec<f64>]) -> Vec<f64> {
    let mut out: Vec<f64> = vec![];
    let mut add = 0.0_f64;
    for (i, r) in rows.iter().enumerate() {
        let p = r[1] / std::f64::consts::TAU;
        if i > 0 {
            let step = p - rows[i - 1][1] / std::f64::consts::TAU;
            add -= step.round();
        }
        out.push(p + add);
    }
    out
}

// Grating: 10 mm / 50 um = 200 zones, steps of 6.25 um, asin(0.55 / 50) = 0.630 deg. Axicon: 5 mm x sin(1 deg) / 0.55 um = 158.658 zones of 31.514 um.
// Shaper: beta = 2 sqrt(2 pi) x 2 x 3 / (300 x 0.00055) = 182.3, and 1 - exp(-2 x 16 / 4) = 99.966 % of the beam falls on it.
#[test]
fn row_84_the_phase_profile_and_efficiency_of_every_kind_of_element() {
    let d = Dir::new("j84all");
    let to = |name: &str| d.0.join(name).to_string_lossy().into_owned();
    let g = to("g.csv");
    let r = wavefront(&["doe", &format!("grating period 50 um, width 10 mm, {PLATE}, levels 8, efficiency >= 94.9 %, smallest step >= 6.2 um"), "--to", &g]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Zones number").contains("200.000 waves") && r.line("PASS efficiency").contains("94.96") && r.line("PASS efficiency").contains("bent by 0.630 deg"), "{}", r.out);
    // Rows are 5 um apart: the third is at a fifth of the zone, 0.4 pi, on the second step of eight, 1.1 um / 8 high.
    let p = rows(&g);
    assert!(p.len() == 2001 && (p[2][0] - 0.01).abs() < 1e-12 && (p[2][1] - 0.4 * std::f64::consts::PI).abs() < 1e-9 && (p[2][2] - 0.1375).abs() < 1e-9, "{:?}", p[2]);
    // Two steps send as much light the other way, and 40.53 % is under 90 %.
    let two = |more: &str| wavefront(&["doe", &format!("grating period 50 um, width 10 mm, {PLATE}, levels 2{more}")]);
    assert!(two(", order -1").line("Light efficiency").contains("40.528 %, bent by -0.630 deg"));
    assert_eq!(two(", efficiency >= 90 %").code, 3);
    assert_eq!(two(", smallest step >= 26 um").code, 3);

    let a = to("a.csv");
    let r = wavefront(&["doe", &format!("axicon angle 1 deg, diameter 10 mm, {PLATE}, levels smooth, efficiency >= 99 %"), "--to", &a]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Zones number").contains("158.658 waves") && r.line("Zones narrowest").contains("31.514 um") && r.line("PASS efficiency").contains("bent by -1.000 deg, towards the axis"), "{}", r.out);
    let u = unwrapped(&rows(&a));
    assert!((u[2000] - u[0] + 158.658).abs() < 1e-3, "{}", u[2000]);

    // The shaper. Each ray of the written profile is followed to 300 mm by this test: the ring with half of the light has to land where half of the disc is.
    let b = to("b.csv");
    let ask = |spot: &str| format!("beam radius 2 mm, spot diameter {spot}, distance 300 mm, diameter 8 mm, {PLATE}, levels 16, efficiency >= 98 %");
    let r = wavefront(&["doe", &ask("6 mm"), "--to", &b]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Beam through").contains("99.966 %") && r.line("Beam even disc").contains("beta is 182.3") && r.line("PASS efficiency").contains("it makes the disc"), "{}", r.out);
    let p = rows(&b);
    let u = unwrapped(&p);
    let whole = 1. - (-8.0_f64).exp();
    for i in (100..1950).step_by(50) {
        let r = p[i][0];
        let sine = 0.00055 * (u[i + 1] - u[i - 1]) / (p[i + 1][0] - p[i - 1][0]);
        let lands = r + 300. * sine / (1. - sine * sine).sqrt();
        let share = (1. - (-r * r / 2.).exp()) / whole;
        assert!((lands - 3. * share.sqrt()).abs() < 2e-3, "{r} mm lands at {lands} mm");
    }
    // A disc so small that diffraction spoils it: beta is 3.04, and that is no PASS.
    let r = wavefront(&["doe", &ask("0.1 mm")]);
    assert!(r.code == 5 && r.line("Not checked even disc").contains("diffraction spoils the disc"), "{}{}", r.out, r.err);

    // Any profile: the axicon again, from a table that this test writes, has the same zones and light.
    let slope = std::f64::consts::TAU * 1f64.to_radians().sin() / 0.00055;
    let table: String = (0..=1000).map(|i| f64::from(i) * 0.005).map(|x| format!("{x},{}\n", -slope * x)).collect();
    let f = d.file("Profile.csv", &format!("r_mm,phase_rad\n{table}"));
    let c = to("c.csv");
    let r = wavefront(&["doe", &format!("phase {f}, {PLATE}, levels smooth, efficiency >= 99 %"), "--to", &c]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Zones number").contains("158.658 waves") && r.line("Zones narrowest").contains("31.514 um"), "{}", r.out);
    assert!(rows(&a).iter().zip(rows(&c)).all(|(x, y)| (x[2] - y[2]).abs() < 1e-6 || (x[2] - y[2]).abs() > 1.0999), "the same relief");
}

#[test]
fn an_element_that_is_not_whole_is_refused_and_a_fine_one_is_no_pass() {
    let d = Dir::new("j84bad");
    // A profile that was written with its jumps, one that may be cut, and one that goes back.
    let jumps = d.file("jumps.csv", "x_mm,phase_rad\n0,0\n0.01,3\n0.02,6\n0.03,2.7\n");
    let cut = d.file("cut.csv", "x_mm,phase_rad\n0,0\n0.01,3\n0.02,6\n0.03,7");
    let back = d.file("back.csv", "x_mm,phase_rad\n0,0\n0.02,3\n0.01,6\n0.03,7\n");
    for words in [format!("phase {jumps}"), format!("phase {cut}"), format!("phase {back}"), "grating period 50 um".into(), "axicon angle 1 deg".into(), "axicon angle 1 deg, grating period 50 um, width 1 mm, diameter 1 mm".into(), "beam radius 2 mm, diameter 8 mm, distance 300 mm".into(), "width 10 mm".into(), "grating period 50 um, width 1 mm, diameter 1 mm".into(), "grating period 0.5 um, width 1 mm".into()] {
        assert_eq!(wavefront(&["doe", &format!("{words}, {PLATE}, levels 8")]).code, 2, "{words}");
    }
    assert_eq!(wavefront(&["doe", "grating period 50 um, width 10 mm, wavelength 550 nm, levels 8"]).code, 2, "no index");
    // Zones of 4 um are 7.3 wavelengths, and a grating narrower than one period is none.
    for words in ["grating period 4 um, width 10 mm", "grating period 50 um, width 0.04 mm"] {
        let r = wavefront(&["doe", &format!("{words}, {PLATE}, levels smooth, efficiency >= 50 %")]);
        assert_eq!(r.code, 5, "{words}: {}{}", r.out, r.err);
    }
}
