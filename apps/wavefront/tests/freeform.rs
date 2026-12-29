//! Rows 87 and 88: a freeform surface from its terms, and a measured map against it, through the real program. All surfaces are made up.

mod common;
use common::{wavefront, Dir};

// At x 3, y 4 mm, r^2 = 25: the paraboloid of R 100 gives 25 / 200 = 0.125, x2y0 0.5 x 0.09 = 0.045, x1y1 0.1 x 0.12 = 0.012, x0y2 0.2 x 0.16 =
// 0.032 and the Zernike term 0.01 x (2 x 0.25 - 1) = -0.005: 0.209 mm. With the rms scale the last is sqrt(3) times as much: 0.20534 mm.
#[test]
fn row_87_a_freeform_surface_from_its_terms() {
    let d = Dir::new("j87");
    let text = "term,value\nradius,100\nconic,-1\nnormalization,10\nx2y0,0.5\nx1y1,0.1\nx0y2,0.2\nzernike 2 0,0.01\nzernike scale,peak\n";
    let s = d.file("s.csv", text);
    let r = wavefront(&["freeform", &s, "at 3 4 mm, at 0 0 mm"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Sag sag at 3 4 mm").ends_with(": 0.209 mm"), "{}", r.out);
    // In the middle only the Zernike term is not 0: 0.01 x (0 - 1).
    assert!(r.line("Sag sag at 0 0 mm").ends_with(": -0.01 mm"), "{}", r.out);
    let rms = d.file("rms.csv", &text.replace("scale,peak", "scale,rms"));
    assert!(wavefront(&["freeform", &rms, "at 3 4 mm"]).line("Sag sag").ends_with(": 0.20534 mm"));
    // Outside the unit circle a Zernike term has no meaning.
    assert_eq!(wavefront(&["freeform", &s, "at 8 8 mm"]).code, 5);
    let to = d.0.join("map.csv").to_string_lossy().into_owned();
    let r = wavefront(&["freeform", &s, "grid 5 out to 10 mm", "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let map = std::fs::read_to_string(&to).unwrap();
    // 13 of the 5 x 5 points lie inside the circle. At x 10, y 0: 0.5 + 0.5 + 0.01.
    assert_eq!(map.lines().count(), 14, "{map}");
    let edge = map.lines().find(|l| l.starts_with("10,0,")).unwrap().split(',').nth(2).unwrap().parse::<f64>().unwrap();
    assert!((edge - 1.01).abs() < 1e-12, "{map}");
    assert_eq!(wavefront(&["freeform", &s, "grid 5 out to 10 mm", "--to", &to]).code, 2);
    for wrong in [text.replace("zernike scale,peak\n", ""), text.replace("normalization,10\n", ""), text.replace("zernike 2 0", "zernike 2 1"), text.replace("zernike 2 0", "zernike 2 0 um"), text.replace("x1y1", "x2y0"), text.replace("x1y1", "bump")] {
        let f = d.file("wrong.csv", &wrong);
        assert_eq!(wavefront(&["freeform", &f, "at 3 4 mm"]).code, 2, "{wrong}");
    }
}

const SURFACE: &str = "term,value\nradius,inf\nnormalization,10\nx2y0,0.5\nx1y1,0.1\nx0y2,0.2\nx3y0,0.3\nx0y3,0.2\n";

/// The surface above in closed form, in mm.
fn design(x: f64, y: f64) -> f64 {
    let (u, v) = (x / 10., y / 10.);
    0.5 * u * u + 0.1 * u * v + 0.2 * v * v + 0.3 * u * u * u + 0.2 * v * v * v
}

/// A map of the part as it lies on the instrument: moved by 0.02 and -0.01 mm, turned by 0.1 deg, 3 um high and tilted by 0.5 um/mm, with a bump of
/// this many um in the middle.
fn measured(bump: f64, out_to: f64) -> String {
    let (sin, cos) = 0.1_f64.to_radians().sin_cos();
    let mut t = String::from("x_mm,y_mm,sag_mm\n");
    for j in -10..=10 {
        for i in -10..=10 {
            let (x, y) = (f64::from(i), f64::from(j));
            if x.hypot(y) > out_to {
                continue;
            }
            let (a, b) = (x - 0.02, y + 0.01);
            let z = design(cos * a + sin * b, cos * b - sin * a) + 0.003 + 0.0005 * x + if i == 0 && j == 0 { bump / 1000. } else { 0. };
            t.push_str(&format!("{x},{y},{z}\n"));
        }
    }
    t
}

#[test]
fn row_88_a_measured_freeform_after_its_alignment() {
    let d = Dir::new("j88");
    let s = d.file("s.csv", SURFACE);
    let (good, bump, small) = (d.file("good.csv", &measured(0., 10.)), d.file("bump.csv", &measured(2., 10.)), d.file("small.csv", &measured(0., 7.)));
    let all = "align piston tilt shift clocking, out to 10 mm";
    let r = wavefront(&["freeform", &s, &good, &format!("{all}, pv <= 0.01 um, rms <= 0.01 um")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // Every move is found again.
    for what in ["piston 3.000 um", "tilt 0.500 um/mm along x", "shift 0.02 mm along x", "shift -0.01 mm along y", "clocking 0.1 deg"] {
        assert!(r.line("Taken out").contains(what), "{what}: {}", r.out);
    }
    // One point of 317 is 2 um high: the fit cannot hide it.
    assert_eq!(wavefront(&["freeform", &s, &bump, &format!("{all}, pv <= 2.1 um")]).code, 0);
    assert_eq!(wavefront(&["freeform", &s, &bump, &format!("{all}, pv <= 1.9 um")]).code, 3);
    // Without the shift and the clocking the good part looks bad, and that is what was asked.
    assert_eq!(wavefront(&["freeform", &s, &good, "align piston, out to 10 mm, pv <= 1 um"]).code, 3);
    // Points out to 7 mm say nothing about 10 mm.
    let r = wavefront(&["freeform", &s, &small, &format!("{all}, pv <= 1 um")]);
    assert!(r.code == 5 && r.out.contains("8 of 8 directions"), "{}{}", r.out, r.err);
    // A map with a hole in it says nothing about the hole: here 3 mm around (4, 0), where the instrument lost the light.
    let holed: String = measured(0., 10.).lines().filter(|l| {
        let c: Vec<f64> = l.split(',').filter_map(|x| x.parse().ok()).collect();
        c.len() != 3 || (c[0] - 4.).hypot(c[1]) > 3.
    }).map(|l| format!("{l}\n")).collect();
    let holed = d.file("holed.csv", &holed);
    let r = wavefront(&["freeform", &s, &holed, &format!("{all}, pv <= 1 um")]);
    assert!(r.code == 5 && r.out.contains("hold no point"), "{}{}", r.out, r.err);
    // Copies of the good points would pull the rms of the bump down: a point that stands twice is refused.
    let copied = d.file("copied.csv", &format!("{}5,0,0.125\n", measured(2., 10.)));
    let r = wavefront(&["freeform", &s, &copied, &format!("{all}, rms <= 0.2 um")]);
    assert!(r.code == 2 && r.err.contains("the point x 5 y 0 mm is given twice"), "{}{}", r.out, r.err);
    // The clocking of a round surface cannot be found.
    let round = d.file("round.csv", "term,value\nradius,100\n");
    let r = wavefront(&["freeform", &round, &good, &format!("{all}, pv <= 1 um")]);
    assert!(r.code == 5 && r.out.contains("cannot tell"), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["freeform", &s, &good, "out to 10 mm, pv <= 1 um"]).code, 2);
}
