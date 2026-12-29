//! Row 72: chromaticity, colour temperature and colour rendering index of a spectrum, through the real program.

mod common;
use common::{wavefront, Dir};

/// The fluorescent lamp FL2 of CIE 15, 380 to 780 nm in steps of 5 nm.
const FL2: [f64; 81] = [
    1.18, 1.48, 1.84, 2.15, 3.44, 15.69, 3.85, 3.74, 4.19, 4.62, 5.06, 34.98, 11.81, 6.27, 6.63, 6.93, 7.19, 7.4, 7.54, 7.62, 7.65, 7.62, 7.62, 7.45, 7.28, 7.15, 7.05, 7.04, 7.16, 7.47, 8.04, 8.88, 10.01, 24.88, 16.64, 14.59, 16.16, 17.56, 18.62, 21.47, 22.79, 19.29, 18.66, 17.73, 16.54, 15.21, 13.8, 12.36, 10.95, 9.65, 8.4, 7.32, 6.31, 5.43, 4.68, 4.02, 3.45, 2.96, 2.55, 2.19, 1.89, 1.64, 1.53, 1.27, 1.1, 0.99, 0.88, 0.76, 0.68, 0.61, 0.56, 0.54, 0.51, 0.47, 0.47, 0.43, 0.46, 0.47, 0.4, 0.33, 0.27,
];

fn file(d: &Dir, name: &str, s: impl Fn(usize, f64) -> f64) -> String {
    let mut t = String::from("wavelength_nm,power\n");
    for i in 0..81 {
        let w = 380. + 5. * i as f64;
        t.push_str(&format!("{w},{}\n", s(i, w)));
    }
    d.file(name, &t)
}

/// A black body, up to a factor.
fn black(w: f64, t: f64) -> f64 {
    (w / 560.).powi(-5) / ((1.4388e7 / (w * t)).exp() - 1.)
}

// CIE 15 gives FL2 as x 0.3721, y 0.3751, 4230 K and Ra 64. Its R9 is far below 0.
#[test]
fn row_72_chromaticity_colour_temperature_and_rendering_index_of_a_spectrum() {
    let d = Dir::new("j72");
    let lamp = file(&d, "fl2.csv", |i, _| FL2[i]);
    let r = wavefront(&["colour", &lamp, "x 0.371 .. 0.373, y 0.374 .. 0.376, cct 4200 .. 4250 K, ra 63 .. 65, r9 <= -80"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS x").contains("0.3721") && r.line("PASS y").contains("0.3751") && r.line("PASS ra").contains("64.2"), "{}", r.out);
    assert_eq!(wavefront(&["colour", &lamp, "ra >= 80"]).code, 3);
    assert_eq!(wavefront(&["colour", &lamp, "cct <= 4100 K"]).code, 3);
    // 64.2 against 64: closer than the doubt.
    assert_eq!(wavefront(&["colour", &lamp, "ra >= 64"]).code, 5);
    // A black body is its own reference: 2856 K, on the line, Ra 100.
    let bulb = file(&d, "a.csv", |_, w| black(w, 2856.));
    let r = wavefront(&["colour", &bulb, "cct 2845 .. 2867 K, duv -0.001 .. 0.001, ra >= 99, r9 >= 98"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS cct").contains("2856 K"), "{}", r.out);
    // Light of one colour has no colour temperature and no rendering index, and gives no PASS.
    let green = file(&d, "green.csv", |_, w| if w == 530. { 1. } else { 0. });
    let r = wavefront(&["colour", &green, "ra >= 10, cct >= 1000 K"]);
    assert!(r.code == 5 && !r.out.contains("PASS"), "{}{}", r.out, r.err);
    // A laser line between two steps of the table. The table of the CIE in steps of 1 nm has 0.04112016, 0.6503068, 0.09666748 at 517 nm:
    // x 0.05218, y 0.82516. A straight line between 515 and 520 nm is off by 0.004.
    let line: String = (380..=780).map(|w| format!("{w},{}\n", u8::from(w == 517))).collect();
    let line = d.file("line.csv", &format!("wavelength_nm,power\n{line}"));
    let r = wavefront(&["colour", &line, "x 0.0513 .. 0.0531, y 0.8242 .. 0.8261"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // A spectrum that ends early, one with gaps, a negative power, and a limit without its unit are refused.
    let text = std::fs::read_to_string(&lamp).unwrap();
    let short: String = text.lines().take(60).map(|l| format!("{l}\n")).collect();
    let gaps: String = text.lines().enumerate().filter(|(i, _)| *i != 30).map(|(_, l)| format!("{l}\n")).collect();
    // Every nanometre, and none from 500 to 504 nm: under the 5 nm that are allowed, and still a hole.
    let fine: String = (380..=780).filter(|w| !(501..504).contains(w)).map(|w| format!("{w},1\n")).collect();
    let r = wavefront(&["colour", &d.file("hole.csv", &format!("wavelength_nm,power\n{fine}")), "ra >= 10"]);
    assert!(r.code == 2 && r.err.contains("nothing between 500 and 504 nm"), "{}{}", r.out, r.err);
    let below = text.replacen("\n400,", "\n400,-", 1);
    for (n, t) in [("short.csv", &short), ("gaps.csv", &gaps), ("below.csv", &below)] {
        assert_eq!(wavefront(&["colour", &d.file(n, t), "ra >= 10"]).code, 2, "{n}");
    }
    assert_eq!(wavefront(&["colour", &lamp, "cct <= 4500"]).code, 2);
    // A file that was cut inside its last number gives no PASS.
    let cut = d.file("cut.csv", &format!("{text}785,0.1"));
    assert_eq!(wavefront(&["colour", &cut, "ra >= 60"]).code, 5);
}
