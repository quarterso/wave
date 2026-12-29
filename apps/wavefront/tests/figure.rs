//! Rows 114 and 115: the figure of a surface from interferometer fringes, and against the drawing, through the real program. The surfaces are made up:
//! height = 30 + tilt x + 100 (x^2 + y^2) + 40 (x^2 - y^2) nm, with x and y from -1 to 1 at the edge. By hand: power 100 nm, astigmatism and
//! irregularity from -40 to 40, so 80 nm; 100 r^2 = 50 (2 r^2 - 1) + 50 is 50 / sqrt(3) = 28.868 nm rms of Z(2,0), and 40 r^2 cos 2t is
//! 40 / sqrt(6) = 16.330 nm rms of Z(2,2).

mod common;
use common::{wavefront, Dir};

const WAVE: f64 = 632.8;

/// 317 points 1 mm apart out to `out_to` mm, each line made by `row` from the height.
fn map(head: &str, tilt: f64, out_to: f64, row: impl Fn(f64) -> String) -> String {
    let mut t = format!("x_mm,y_mm,{head}\n");
    for j in -10..=10 {
        for i in -10..=10 {
            let (x, y) = (f64::from(i) / 10., f64::from(j) / 10.);
            if x.hypot(y) * 10. <= out_to + 1e-9 {
                t.push_str(&format!("{i},{j},{}\n", row(30. + tilt * x + 100. * (x * x + y * y) + 40. * (x * x - y * y))));
            }
        }
    }
    t
}

/// Four pictures of the fringes, a quarter turn apart, with a mean of 0.5 and a contrast of 0.4.
fn frames(h: f64) -> String {
    let phase = 4. * std::f64::consts::PI * h / WAVE;
    let v: Vec<String> = (0..4).map(|k| format!("{}", 0.5 + 0.4 * (phase + f64::from(k) * std::f64::consts::FRAC_PI_2).cos())).collect();
    v.join(",")
}

#[test]
fn row_114_the_figure_in_waves_from_fringes_and_its_zernike_terms() {
    let d = Dir::new("j114");
    let line = "wavelength 632.8 nm, out to 10 mm, order 4";
    let fringes = d.file("fringes.csv", &map("i1,i2,i3,i4", 500., 10., frames));
    let r = wavefront(&["figure", &fringes, line]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // 100 / 632.8 = 0.158028 waves and twice that in fringes.
    assert!(r.line("Figure power").contains("100.000 nm, 0.158028 waves, 0.316056 fringes"), "{}", r.out);
    assert!(r.line("Figure irregularity").contains("80.000 nm, 0.126422 waves"), "{}", r.out);
    assert!(r.line("Figure astigmatism").contains("80.000 nm"), "{}", r.out);
    // 500 x is 250 nm rms of Z(1,1) = 2 x.
    for (term, nm) in [("Zernike 1 1:", "250.000"), ("Zernike 2 0:", "28.868"), ("Zernike 2 2:", "16.330"), ("Zernike 4 0:", "0.000")] {
        assert!(r.line(term).contains(&format!("{term} {nm} nm rms")), "{}", r.out);
    }
    // A phase map of the same surface gives the same.
    let phase = d.file("phase.csv", &map("phase_rad", 500., 10., |h| format!("{}", 4. * std::f64::consts::PI * h / WAVE)));
    let q = wavefront(&["figure", &phase, line]);
    assert_eq!(q.line("Figure irregularity"), r.line("Figure irregularity"));
    // 1360 nm of tilt is 2.7 radian from point to point: the fringes cannot be counted.
    let steep = d.file("steep.csv", &map("i1,i2,i3,i4", 1360., 10., frames));
    let r = wavefront(&["figure", &steep, line]);
    assert!(r.code == 5 && r.out.contains("fringes"), "{}{}", r.out, r.err);
    // A point without fringes has no phase.
    let text = map("i1,i2,i3,i4", 500., 10., frames);
    let dark: Vec<String> = text.lines().map(|l| if l.starts_with("0,3,") { "0,3,0.5,0.5,0.5,0.5".to_string() } else { l.to_string() }).collect();
    let dark = d.file("dark.csv", &format!("{}\n", dark.join("\n")));
    assert_eq!(wavefront(&["figure", &dark, line]).code, 5);
    assert_eq!(wavefront(&["figure", &fringes, "out to 10 mm"]).code, 2);
}

// At 546.07 nm a fringe is 273.035 nm: 0.5 are 136.518 and 0.25 are 68.259 nm.
#[test]
fn row_115_power_irregularity_and_astigmatism_against_the_drawing() {
    let d = Dir::new("j115");
    let file = d.file("map.csv", &map("height_nm", 0., 10., |h| h.to_string()));
    let go = |limits: &str| wavefront(&["figure", &file, &format!("wavelength 632.8 nm, out to 10 mm, {limits}")]);
    let r = go("power <= 3 fringes at 546.07 nm, irregularity <= 0.5 fringes at 546.07 nm, astigmatism <= 0.1 um");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS power").contains("100.000 nm against <= 819.105 nm"), "{}", r.out);
    assert!(r.line("PASS irregularity").contains("80.000 nm against <= 136.518 nm") || r.line("PASS irregularity").contains("136.517 nm"), "{}", r.out);
    let r = go("irregularity <= 0.25 fringes at 546.07 nm, astigmatism <= 79 nm, power <= 99 nm");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    for what in ["FAIL irregularity", "FAIL astigmatism", "FAIL power"] {
        assert!(r.out.contains(what), "{what}: {}", r.out);
    }
    // Fringes without a wavelength are no height.
    assert_eq!(go("power <= 3 fringes").code, 2);
    // A map that stops at 8 mm says nothing about 10 mm, but what is over the limit is over it.
    let short = d.file("short.csv", &map("height_nm", 0., 8., |h| h.to_string()));
    let line = "wavelength 632.8 nm, out to 10 mm, power <= 200 nm";
    let r = wavefront(&["figure", &short, line]);
    assert!(r.code == 5 && r.out.contains("8 of 8 directions"), "{}{}", r.out, r.err);
}
