//! Rows 79 and 82: index tables of coating materials, and coatings of many layers, through the real program. All tables are made up.

mod common;
use common::{wavefront, Dir};

/// Materials with the same index at every wavelength, 400 to 800 nm.
fn table() -> String {
    let mut t = String::from("material,wavelength_nm,n,k,source,licence\n");
    for (name, n, k) in [("H", 2.35, 0.), ("L", 1.46, 0.), ("M", 1.38, 0.), ("GLASS", 1.52, 0.), ("METAL", 1.2, 7.)] {
        for i in 0..=20 {
            t.push_str(&format!("{name},{},{n},{k},made up,free\n", 400 + 20 * i));
        }
    }
    t
}

#[test]
fn row_82_index_tables_of_coating_materials() {
    let d = Dir::new("j82");
    let head = "material,wavelength_nm,n,k,source,licence\n";
    let t = d.file("t.csv", &format!("{head}TiO2,500,2.50,0.0004,Ellipsometry run 12,own data\nTiO2,540,2.46,0.0002,Ellipsometry run 12,own data\nTiO2,600,2.40,0,Ellipsometry run 12,own data\nTiO2,900,2.30,0,Ellipsometry run 12,own data\nSiO2,500,1.46,0,,\nSiO2,540,1.46,0,,\n"));
    let go = |line: &str| wavefront(&["materials", &t, line]);
    let r = go("material TiO2, at 520 nm, at 600 nm, n >= 2.3, k <= 0.001");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // Half way between 2.50 and 2.46, and the row of the table itself.
    assert!(r.line("Index TIO2 at 520 nm").contains("n 2.48, k 0.0003, between 500 and 540 nm") && r.line("Index TIO2 at 600 nm").contains("n 2.4, k 0, in the table"), "{}", r.out);
    assert!(r.out.contains("Ellipsometry run 12"), "{}", r.out);
    assert_eq!(go("material TiO2, at 520 nm, n >= 2.55").code, 3);
    // 2.48 lies over 2.47, but one of the neighbors does not.
    assert_eq!(go("material TiO2, at 520 nm, n >= 2.47").code, 5);
    // Outside the table, or in a wide gap, there is no number.
    for w in ["450", "750", "1000"] {
        let r = go(&format!("material TiO2, at {w} nm, n >= 1"));
        assert!(r.code == 5 && !r.out.contains("PASS"), "{w}: {}{}", r.out, r.err);
    }
    // A material without a source and a licence gives no clean answer, and the list of the table says so.
    assert_eq!(go("material SiO2, at 500 nm, n >= 1.4").code, 5);
    let r = wavefront(&["materials", &t]);
    assert!(r.code == 5 && r.line("Material TIO2").contains("4 wavelengths from 500 to 900 nm") && r.line("Not checked SIO2").contains("without a licence"), "{}{}", r.out, r.err);
    assert_eq!(go("material ZnS, at 550 nm").code, 2);
    let twice = d.file("twice.csv", &format!("{head}A,500,1.5,0,x,y\nA,500,1.6,0,x,y\n"));
    assert_eq!(wavefront(&["materials", &twice]).code, 2);
}

// By hand at 550 nm: a quarter wave of 1.38 on 1.52 reflects ((1.52 - 1.9044) / (1.52 + 1.9044))^2 = 1.2601 %. Seven quarter waves H L H L H L H have the
// admittance Y = (2.35 / 1.38)^6 x 2.35^2 / 1.52, and R = ((1 - Y) / (1 + Y))^2 = 95.585 % with 1.38 as L. A thick metal reflects
// (0.2^2 + 7^2) / (2.2^2 + 7^2) = 91.085 %. Bare glass at its Brewster angle does not reflect p.
#[test]
fn row_79_the_reflectance_of_a_multilayer_against_worked_examples() {
    let d = Dir::new("j79a");
    let t = d.file("t.csv", &table());
    let go = |rows: &str, line: &str| wavefront(&["multilayer", &d.file("d.csv", &format!("material,thickness_nm\n{rows}")), &t, &format!("medium air, substrate glass, {line}")]);
    let flat = "incidence 0 deg, polarisation mean";
    let (h, l) = (550. / 4. / 2.35, 550. / 4. / 1.38);
    let r = go(&format!("M,{l}\n"), &format!("{flat}, reflectance 550 nm <= 1.27 %"));
    assert!(r.code == 0 && r.out.contains("1.260 % at worst"), "{}{}", r.out, r.err);
    assert_eq!(go(&format!("M,{l}\n"), &format!("{flat}, reflectance 550 nm <= 1.25 %")).code, 3);
    let pile = format!("H,{h}\nM,{l}\nH,{h}\nM,{l}\nH,{h}\nM,{l}\nH,{h}\n");
    let r = go(&pile, &format!("{flat}, reflectance 550 nm >= 95.5 %, transmittance 550 nm <= 4.5 %"));
    assert!(r.code == 0 && r.out.contains("95.585 % at worst") && r.out.contains("4.415 % at worst"), "{}{}", r.out, r.err);
    // The band is worse than its middle.
    assert_eq!(go(&pile, &format!("{flat}, reflectance 450 .. 650 nm >= 95 %")).code, 3);
    let r = go("METAL,1000\n", &format!("{flat}, reflectance 550 nm >= 91 %, transmittance 550 nm <= 0.001 %"));
    assert!(r.code == 0 && r.out.contains("91.085 % at worst"), "{}{}", r.out, r.err);
    // A cavity of 37 quarter waves at 600.3 nm lets 95.742 % through in a line far narrower than the step over the band. Where it is not
    // looked for, the samples of 560 .. 640 nm end at 1.28 % and a blocking filter of 2 % seems to hold.
    let (h, l) = (600.3 / 4. / 2.35, 600.3 / 4. / 1.38);
    let (front, back) = (format!("H,{h}\nM,{l}\n").repeat(9), format!("M,{l}\nH,{h}\n").repeat(9));
    let r = go(&format!("{front}H,{}\n{back}", 2. * h), &format!("{flat}, transmittance 560 .. 640 nm <= 2 %"));
    assert!(r.code == 3 && r.out.contains("95.742 % at worst"), "{}{}", r.out, r.err);
    // Two layers at 45 deg: 54.889 % for s and 22.891 % for p, from a second program.
    let two = "H,60\nM,100\n";
    assert!(go(two, "incidence 45 deg, polarisation s, reflectance 550 nm <= 60 %").out.contains("54.889 % at worst"));
    assert!(go(two, "incidence 45 deg, polarisation p, reflectance 550 nm <= 60 %").out.contains("22.891 % at worst"));
    // Outside its table a material has no index; what is missing is refused.
    assert_eq!(go(two, &format!("{flat}, reflectance 350 nm <= 60 %")).code, 5);
    assert_eq!(go(two, "incidence 0 deg, reflectance 550 nm <= 60 %").code, 2);
    assert_eq!(go("X,60\n", &format!("{flat}, reflectance 550 nm <= 60 %")).code, 5);
}

// The searches were first run in a second program (Python), which found 0.26 % at worst for the antireflection coating, and 96.8 % and 97.6 % for the
// dichroic one.
#[test]
fn row_79_an_antireflection_and_a_dichroic_coating_are_designed() {
    let d = Dir::new("j79b");
    let t = d.file("t.csv", &table());
    let to = d.0.join("ar.csv").to_string_lossy().into_owned();
    let flat = "medium air, substrate glass, incidence 0 deg, polarisation mean";
    let r = wavefront(&["multilayer", "new", &t, &format!("layers 4 of M H, {flat}, target reflectance 450 .. 650 nm 0 % within 0.5 %, vary 5 .. 200 nm, starts 10, reflectance 450 .. 650 nm <= 0.4 %"), "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // The file holds what was promised.
    let again = wavefront(&["multilayer", &to, &t, &format!("{flat}, reflectance 450 .. 650 nm <= 0.4 %")]);
    assert_eq!(again.code, 0, "{}{}", again.out, again.err);
    let r = wavefront(&["multilayer", "new", &t, &format!("layers 12 of H L, {flat}, target reflectance 600 .. 680 nm 100 % within 5 %, target transmittance 440 .. 520 nm 100 % within 5 %, vary 20 .. 200 nm, starts 5, reflectance 600 .. 680 nm >= 95 %, transmittance 440 .. 520 nm >= 95 %")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // What cannot be reached is a FAIL, and no file is written.
    let none = d.0.join("none.csv").to_string_lossy().into_owned();
    let r = wavefront(&["multilayer", "new", &t, &format!("layers 1 of M, {flat}, target reflectance 550 nm 0 % within 0.5 %, vary 5 .. 200 nm, starts 3, reflectance 550 nm <= 0.5 %"), "--to", &none]);
    assert!(r.code == 3 && !std::path::Path::new(&none).exists(), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["multilayer", "new", &t, &format!("layers 4 of M H, {flat}, reflectance 550 nm <= 1 %")]).code, 2);
}

// The cavity of row 79 again: 95.742 % at 600.3 nm, in a line about 0.01 nm wide. A band that begins at 600.25 nm has its first two samples at
// 600.25 nm (1.285 %) and 600.437 nm (0.172 %, a second program), so the samples only fall, the line between them was no hill, and 1.285 % at
// worst held a limit of 2 %. The same at the other end, with 600.35 nm as the last sample.
#[test]
fn a_line_beside_the_end_of_a_band_is_found() {
    let d = Dir::new("j79c");
    let t = d.file("t.csv", &table());
    let (h, l) = (600.3 / 4. / 2.35, 600.3 / 4. / 1.38);
    let (front, back) = (format!("H,{h}\nM,{l}\n").repeat(9), format!("M,{l}\nH,{h}\n").repeat(9));
    let f = d.file("d.csv", &format!("material,thickness_nm\n{front}H,{}\n{back}", 2. * h));
    let go = |line: &str| wavefront(&["multilayer", &f, &t, &format!("medium air, substrate glass, incidence 0 deg, polarisation mean, {line}")]);
    for band in ["600.25 .. 640 nm", "560 .. 600.35 nm"] {
        let r = go(&format!("transmittance {band} <= 2 %"));
        assert!(r.code == 3 && r.out.contains("95.742 % at worst"), "{band}: {}{}", r.out, r.err);
    }
    // Beside the line the filter blocks: at 601 nm it lets 0.007 % through, and less further on.
    let r = go("transmittance 601 .. 640 nm <= 2 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

/// A second way to the transmittance, beside the characteristic matrix of the program: the amplitudes at each boundary, carried up through the layers one
/// by one. Air above, glass of 1.52 below, normal incidence, H 2.35 and L 1.46 without absorption. tests/bandpass.py is the same in Python.
fn by_boundaries(layers: &[(String, f64)], w: f64) -> f64 {
    let index = |m: &str| if m == "H" { 2.35 } else { 1.46 };
    let mut n = vec![1.];
    n.extend(layers.iter().map(|l| index(&l.0)));
    n.push(1.52);
    let k = layers.len();
    let (mut r, mut t) = (((n[k] - n[k + 1]) / (n[k] + n[k + 1]), 0.), (2. * n[k] / (n[k] + n[k + 1]), 0.));
    let mul = |a: (f64, f64), b: (f64, f64)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
    for j in (0..k).rev() {
        let delta = 2. * std::f64::consts::PI * n[j + 1] * layers[j].1 / w;
        let (once, twice) = ((delta.cos(), -delta.sin()), ((2. * delta).cos(), -(2. * delta).sin()));
        let (rj, tj) = ((n[j] - n[j + 1]) / (n[j] + n[j + 1]), 2. * n[j] / (n[j] + n[j + 1]));
        let back = mul(r, twice);
        let under = (1. + rj * back.0, rj * back.1);
        let size = under.0 * under.0 + under.1 * under.1;
        let over = (under.0 / size, -under.1 / size);
        r = mul((rj + back.0, back.1), over);
        t = mul(mul((tj * t.0, tj * t.1), once), over);
    }
    1.52 * (t.0 * t.0 + t.1 * t.1)
}

fn layers_of(text: &str) -> Vec<(String, f64)> {
    text.lines().skip(1).map(|l| l.split_once(',').unwrap()).map(|(m, d)| (m.to_string(), d.parse().unwrap())).collect()
}

const AIR_GLASS: &str = "medium air, substrate glass, incidence 0 deg, polarisation mean";

// Every number is from tests/bandpass.py (python3, the standard library), which works by the boundaries and not by the matrix of the program: a cavity
// of half a wave of H between two stacks of six quarter waves at 550 nm, and the same thirteen layers after the search.
#[test]
fn row_79_a_bandpass_against_an_independent_program() {
    let d = Dir::new("j79d");
    let t = d.file("t.csv", &table());
    let start = {
        let (h, l) = (550. / 4. / 2.35, 550. / 4. / 1.46);
        format!("material,thickness_nm\n{}H,{}\n{}", format!("H,{h}\nL,{l}\n").repeat(3), 2. * h, format!("L,{l}\nH,{h}\n").repeat(3))
    };
    let refined = "material,thickness_nm\nH,52.912\nL,73.203\nH,50.502\nL,90.467\nH,59.186\nL,96.359\nH,118.155\nL,96.098\nH,59.224\nL,94.308\nH,58.501\nL,94.189\nH,58.517\n";
    for (name, text, waves) in [
        ("start.csv", start.as_str(), [(500., 1.341), (545., 40.595), (550., 95.742), (555., 41.442), (620., 1.340)]),
        ("refined.csv", refined, [(500., 1.111), (545., 49.986), (550., 99.843), (555., 49.960), (620., 3.412)]),
    ] {
        let f = d.file(name, text);
        for (w, percent) in waves {
            let r = wavefront(&["multilayer", &f, &t, &format!("{AIR_GLASS}, transmittance {w} nm <= 100 %")]);
            assert!(r.code == 0 && r.out.contains(&format!("{percent:.3} % at worst")), "{name} at {w} nm: {}{}", r.out, r.err);
            // The second way of this file says the same, so that it can judge a coating whose layers are not known before.
            assert!((100. * by_boundaries(&layers_of(text), w) - percent).abs() < 0.00051, "{name} at {w} nm");
        }
        // The start has its half heights at 545.708 and 554.360 nm: 8.651 nm wide, and not 10.
        let r = wavefront(&["multilayer", &f, &t, &format!("{AIR_GLASS}, bandpass 550 nm width 10 nm within 0.5 nm")]);
        assert_eq!(r.code, if name == "start.csv" { 3 } else { 0 }, "{}{}", r.out, r.err);
        assert!(r.line("center of the band").starts_with("PASS"), "{}", r.out);
        if name == "start.csv" {
            assert!(r.line("width at half height").starts_with("FAIL") && r.out.contains("8.651 nm") && r.out.contains("from 545.708 to 554.360 nm"), "{}", r.out);
        }
    }
}

// The program makes the filter itself, from the two materials, the center and the width. What it wrote is then judged by the second way above and not
// by the program: the top, the two wavelengths at half height, and the dark on both sides. The start alone is 1.35 nm too narrow, so the search has to
// have done its work. A port of the search in Python ends at 550.000 nm, 10.000 nm wide, 99.944 % at the top.
#[test]
fn row_79_a_bandpass_coating_is_designed_and_refined() {
    let d = Dir::new("j79e");
    let t = d.file("t.csv", &table());
    let to = d.0.join("filter.csv").to_string_lossy().into_owned();
    let dark = "transmittance 480 .. 515 nm <= 2.5 %, transmittance 590 .. 640 nm <= 6 %";
    let r = wavefront(&["multilayer", "new", &t, &format!("bandpass 550 nm width 10 nm within 0.1 nm of H L, {AIR_GLASS}, transmittance 550 nm >= 99 %, {dark}"), "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("6 quarter waves on each side of a cavity of 1 half wave of H"), "{}", r.out);
    let layers = layers_of(&std::fs::read_to_string(&to).unwrap());
    assert_eq!(layers.len(), 13);
    let seen = |w: f64| by_boundaries(&layers, w);
    // In steps of 0.01 nm: the top, and how far it stays over half on each side.
    let top = (0..=200).map(|i| 549. + 0.01 * f64::from(i)).max_by(|a, b| seen(*a).total_cmp(&seen(*b))).unwrap();
    let reach = |sign: f64| (1..5000).map(|i| top + sign * 0.01 * f64::from(i)).find(|w| seen(*w) < seen(top) / 2.).unwrap();
    let (from, up) = (reach(-1.), reach(1.));
    assert!(seen(top) > 0.99, "{} at {top} nm", seen(top));
    assert!(((from + up) / 2. - 550.).abs() < 0.12 && (up - from - 10.).abs() < 0.13, "{from} to {up} nm");
    for i in 0..=1000 {
        let i = f64::from(i) / 1000.;
        assert!(seen(480. + 35. * i) < 0.025 && seen(590. + 50. * i) < 0.06, "{i}");
    }
    // The file on its own keeps what was promised, and a wish that this one cavity cannot meet is a FAIL and writes nothing.
    assert_eq!(wavefront(&["multilayer", &to, &t, &format!("bandpass 550 nm width 10 nm within 0.1 nm, {AIR_GLASS}, {dark}")]).code, 0);
    let none = d.0.join("none.csv").to_string_lossy().into_owned();
    let r = wavefront(&["multilayer", "new", &t, &format!("bandpass 550 nm width 10 nm within 0.1 nm of H L, {AIR_GLASS}, transmittance 590 .. 640 nm <= 0.1 %"), "--to", &none]);
    assert!(r.code == 3 && !std::path::Path::new(&none).exists(), "{}{}", r.out, r.err);
    for wrong in ["bandpass 550 nm width 10 nm of H L", "bandpass 550 nm width 10 nm within 0.1 nm", "bandpass 550 nm width 10 nm within 0.1 nm of H H", "bandpass 550 nm width 10 nm within 0.1 nm of H L, layers 5 of H L"] {
        assert_eq!(wavefront(&["multilayer", "new", &t, &format!("{wrong}, {AIR_GLASS}")]).code, 2, "{wrong}");
    }
    // The table ends at 400 nm.
    assert_eq!(wavefront(&["multilayer", "new", &t, &format!("bandpass 402 nm width 10 nm within 0.1 nm of H L, {AIR_GLASS}")]).code, 2);
}
