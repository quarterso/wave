//! Row 126: birefringence from a stress map, through the real program. The stresses are made up.

mod common;
use common::{wavefront, Dir};

/// Points 1 mm apart out to 10 mm. The rows of each point come from `rows`.
fn map(head: &str, rows: impl Fn(f64, f64) -> Vec<String>) -> String {
    let mut t = format!("{head}\n");
    for j in -10..=10 {
        for i in -10..=10 {
            let (x, y) = (f64::from(i), f64::from(j));
            if x.hypot(y) <= 10. {
                for r in rows(x, y) {
                    t.push_str(&format!("{x},{y},{r}\n"));
                }
            }
        }
    }
    t
}

const FLAT: &str = "x_mm,y_mm,sx_mpa,sy_mpa,txy_mpa";
const LAYERS: &str = "x_mm,y_mm,sx_mpa,sy_mpa,txy_mpa,layer_mm";
const LINE: &str = "stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 10 mm";

// 1 MPa of difference in 10 mm of a glass with 2.77 1/TPa is 27.7 nm. A shear of 0.4 with a difference of 0.6 is sqrt(0.36 + 0.64) = 1 MPa.
// Two quarter waves at 45 deg to each other turn by an angle g with cos(g / 2) = cos(45 deg)^2 = 1/2: g is 120 deg, a third of a wave.
#[test]
fn row_126_the_birefringence_of_a_mounted_glass_from_its_stress_map() {
    let d = Dir::new("j126");
    let go = |file: &str, more: &str| wavefront(&["stress", file, &format!("{LINE}, {more}")]);
    let even = d.file("even.csv", &map(FLAT, |x, y| vec![if x == 3. && y == 4. { "5.6,5,0.4".to_string() } else { "5,5,0".to_string() }]));
    let r = go(&even, "retardance <= 28 nm, retardance <= 28 nm/cm, retardance <= 0.044 waves");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Retardance largest").contains("27.700 nm") && r.out.contains("at 3 4 mm"), "{}", r.out);
    assert_eq!(go(&even, "retardance <= 27 nm").code, 3);
    assert_eq!(go(&even, "retardance <= 27 nm/cm").code, 3);
    // The other way to write the constant.
    let r = wavefront(&["stress", &even, "stress optic 2.77e-6 mm2/N, wavelength 632.8 nm, thickness 10 mm, out to 10 mm, retardance <= 28 nm"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // Quarter waves of 632.8 nm in 5 mm: 158.2 / (2.77 x 5) = 11.4224 MPa, the second one turned by 45 deg (all of it shear).
    let q = 158.2 / (2.77 * 5.);
    let crossed = d.file("crossed.csv", &map(LAYERS, |_, _| vec![format!("{q},0,0,5"), format!("0,0,{},5", q / 2.)]));
    let r = go(&crossed, "retardance <= 211 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Retardance largest").contains("210.933 nm"), "{}", r.out);
    // The same stress turned by 90 deg in the second half takes the first one back.
    let back = d.file("back.csv", &map(LAYERS, |_, _| vec!["3,0,0,5".into(), "0,3,0,5".into()]));
    assert!(go(&back, "retardance <= 0.1 nm").line("Retardance largest").contains(" 0.000 nm"));
    // Layers of more than half a wave together may have come round: no PASS, and no FAIL that nobody can prove.
    let strong = d.file("strong.csv", &map(LAYERS, |_, _| vec!["40,0,0,5".into(), "40,0,0,5".into()]));
    assert_eq!(go(&strong, "retardance <= 700 nm").code, 5);
    assert_eq!(go(&strong, "retardance <= 1200 nm").code, 0);
    // A map of the middle alone says nothing about the edge, where a mount presses.
    let r = wavefront(&["stress", &even, "stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 20 mm, retardance <= 100 nm"]);
    assert!(r.code == 5 && r.out.contains("hold no point"), "{}{}", r.out, r.err);
    // The constant is never assumed; layers have to fill the glass; a point stands once in a map without layers.
    assert_eq!(wavefront(&["stress", &even, "wavelength 632.8 nm, thickness 10 mm, out to 10 mm"]).code, 2);
    let thin = d.file("thin.csv", &map(LAYERS, |_, _| vec!["1,0,0,5".into()]));
    assert_eq!(go(&thin, "retardance <= 100 nm").code, 2);
    let twice = d.file("twice.csv", &map(FLAT, |_, _| vec!["1,0,0".into(), "1,0,0".into()]));
    assert_eq!(go(&twice, "retardance <= 100 nm").code, 2);
}
