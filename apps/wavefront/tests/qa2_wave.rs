//! The findings of the second hostile check of 24 December 2026. Every expected value was worked out by hand.

mod common;
use common::{check, wavefront, Dir};

#[test]
fn a_spread_limits_the_size_of_a_number_whose_sign_is_a_direction() {
    let d = Dir::new("q2-spread");
    let go = |name: &str, worst: &str, limit: &str| {
        let f = d.file(name, &format!("part,order,value,unit\nA,1,1,%\nB,2,{worst},%\nC,3,1.2,%\nD,4,0.9,%\nE,5,1.1,%\n"));
        wavefront(&["spread", &f, limit])
    };
    // -3 % of distortion is more than 2 % of it, as in `wave check`. It passed, with 1.2 as the worst part.
    let r = go("a.csv", "-3", "distortion <= 2 %");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = r.line("FAIL distortion");
    assert!(l.contains("(B)") && l.contains("worst part B -3 %") && l.contains("margin -1 %"), "{l}");
    assert_eq!(go("b.csv", "-1.5", "distortion <= 2 %").code, 0);
    // What the sign of another quantity means is not known. A limit that the size keeps too needs no answer to that.
    let r = go("c.csv", "-3", "offset <= 2 %");
    assert!(r.code == 5 && r.line("Not checked offset").contains("B"), "{}{}", r.out, r.err);
    assert_eq!(go("d.csv", "-1.5", "offset <= 2 %").code, 0);
    assert_eq!(go("e.csv", "2.5", "offset <= 2 %").code, 3);
}

/// `wave check` of one line against rows with the columns that the lens jobs know.
fn lens(name: &str, spec: &str, rows: &str) -> (i32, String) {
    let d = Dir::new(name);
    let (s, m) = (d.file("spec.csv", &format!("{spec}\n")), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,orientation,wavelength,defocus,temperature,eye\n{rows}")));
    let r = wavefront(&["check", &s, &m]);
    (r.code, format!("{}{}", r.out, r.err))
}

#[test]
fn a_lens_line_is_not_judged_from_a_mix_of_wavelengths_eyes_or_defocus() {
    // Best focus from one curve: 0.3, 0.5, 0.3 at -0.1, 0, 0.1 mm lies between -0.1 and 0.1.
    let s = "best focus, 30 lp/mm, field 0, <= 0.1 mm";
    let row = |mtf: &str, at: &str, wl: &str, eye: &str| format!("through focus mtf,30 lp/mm,0,{mtf},,,{wl},{at} mm,,{eye}\n");
    let one = |wl: &str| format!("{}{}{}", row("0.3", "-0.1", wl, ""), row("0.5", "0", wl, ""), row("0.3", "0.1", wl, ""));
    let (code, out) = lens("q2-l1", s, &one("550 nm"));
    assert!(code == 0 && out.contains("measured at wavelength 550 nm, which the spec does not ask for"), "{out}");
    // Rows of 650 nm at places between them made one curve of the two, with a peak that neither has.
    let (code, out) = lens("q2-l2", s, &format!("{}{}{}", one("550 nm"), row("0.45", "-0.05", "650 nm", ""), row("0.4", "0.05", "650 nm", "")));
    assert!(code == 5 && out.contains("more than one wavelength"), "{out}");
    // 0.55 um is 550 nm.
    assert_eq!(lens("q2-l3", s, &format!("{}{}", one("550 nm"), row("0.4", "0.05", "0.55 um", ""))).0, 0);
    // A curve of one eye says nothing of the other.
    let left = one("550 nm").replace(",,\n", ",,left\n");
    let (code, out) = lens("q2-l4", s, &left);
    assert!(code == 5 && out.contains("names an eye"), "{out}");
    // The astigmatism of a sagittal focus at 550 nm and a tangential one at 650 nm is of no lens.
    let s = "astigmatism, fields 0 .. 1, <= 0.05 mm";
    let fc = |t: &str| ["0", "0.5", "1"].iter().map(|f| format!("field curvature,,{f},0.01,mm,S,550 nm,,,\nfield curvature,,{f},0.02,mm,T,{t},,,\n")).collect::<String>();
    assert_eq!(lens("q2-l5", s, &fc("550 nm")).0, 0);
    assert_eq!(lens("q2-l6", s, &fc("650 nm")).0, 5);
    // A height out of focus is not the one in the picture.
    let s = "chromatic aberration, lateral, field 1, 486 nm to 656 nm, <= 5 um";
    let ch = |at: &str| format!("chief ray height,,1,100,um,,486 nm,{at},,\nchief ray height,,1,102,um,,656 nm,{at},,\n");
    assert_eq!(lens("q2-l7", s, &ch("0 mm")).0, 0);
    let (code, out) = lens("q2-l8", s, &ch("0.2 mm"));
    assert!(code == 5 && out.contains("a defocus of 0.2 mm"), "{out}");
}

#[test]
fn a_hole_in_a_figure_map_is_not_passed_over() {
    // The surface of tests/figure.rs, 100 r^2 + 40 (x^2 - y^2) nm, 1 mm apart out to 10 mm: irregularity 80 nm.
    let map = |holed: bool| {
        let mut t = String::from("x_mm,y_mm,height_nm\n");
        for j in -10..=10 {
            for i in -10..=10 {
                let (x, y) = (f64::from(i) / 10., f64::from(j) / 10.);
                if x.hypot(y) <= 1. + 1e-9 && !(holed && (3..=6).contains(&i) && (1..=4).contains(&j)) {
                    t.push_str(&format!("{i},{j},{}\n", 100. * (x * x + y * y) + 40. * (x * x - y * y)));
                }
            }
        }
        t
    };
    let d = Dir::new("q2-figure");
    let (whole, holed) = (d.file("whole.csv", &map(false)), d.file("holed.csv", &map(true)));
    let line = |lim: &str| format!("wavelength 632.8 nm, out to 10 mm, irregularity <= {lim}");
    assert_eq!(wavefront(&["figure", &whole, &line("100 nm")]).code, 0);
    // An interferometer loses the points where the surface is worst. 16 points that are gone are not known to be good.
    let r = wavefront(&["figure", &holed, &line("100 nm")]);
    assert!(r.code == 5 && r.line("Not checked irregularity").contains("hold no point"), "{}{}", r.out, r.err);
    // What is over the limit already stays over it.
    assert_eq!(wavefront(&["figure", &holed, &line("50 nm")]).code, 3);
}

#[test]
fn a_low_point_of_a_range_without_its_field_is_not_left_out_in_silence() {
    let s = "relative illumination, fields 0 .. 1, >= 20 %\n";
    let good = "relative illumination,,0,100,%\nrelative illumination,,1,40,%\n";
    assert_eq!(check("q2-ri1", s, good, &[]).code, 0);
    // 10 % was measured, and the row does not say where, or says it in degrees.
    for (n, at) in ["", "30 deg", "P3"].iter().enumerate() {
        let r = check(&format!("q2-ri2{n}"), s, &format!("{good}relative illumination,,{at},10,%\n"), &[]);
        assert!(r.code == 5 && r.out.contains("line 4 gives 10 %"), "{at}: {}{}", r.out, r.err);
    }
    // One that holds wherever it was changes nothing, and a point in the range that fails is a FAIL.
    assert_eq!(check("q2-ri3", s, &format!("{good}relative illumination,,30 deg,50,%\n"), &[]).code, 0);
    assert_eq!(check("q2-ri4", s, &format!("{good}relative illumination,,0.5,15,%\nrelative illumination,,,10,%\n"), &[]).code, 3);
}

#[test]
fn an_mtf_limit_that_no_mtf_can_have_is_refused() {
    // 35 is 35 % without its unit. As a maximum it passed every lens.
    let row = "mtf,30 lp/mm,0.7,0.9,\n";
    for lim in ["<= 35", ">= 35", ">= 120 %", "-0.1 .. 0.5"] {
        let r = check("q2-mtf", &format!("mtf, 30 lp/mm, field 0.7, {lim}\n"), row, &[]);
        assert!(r.code == 2 && r.err.contains("0 to 1"), "{lim}: {}{}", r.out, r.err);
    }
    assert_eq!(check("q2-mtf2", "mtf, 30 lp/mm, field 0.7, >= 35 %\n", row, &[]).code, 0);
}

#[test]
fn a_distortion_map_is_of_one_eye_at_one_temperature() {
    let d = Dir::new("q2-warp");
    let line = "field is height, field by panel, panel 200 x 200 px, full field 150 px, grid 21 x 21, max error <= 0.5 px";
    let run = |name: &str, col: &str, a: &str, b: &str| {
        let f = d.file(name, &format!("quantity,frequency,field,value,unit,{col}\ndistortion,,0.25,-1,%,{a}\ndistortion,,0.5,-2,%,{b}\ndistortion,,1.0,-4,%,{a}\n"));
        wavefront(&["warp", &f, line])
    };
    assert_eq!(run("one.csv", "eye", "left", "left").code, 0);
    // Rows of two lenses at different fields made one curve.
    let r = run("two.csv", "eye", "left", "right");
    assert!(r.code == 2 && r.err.contains("more than one eye"), "{}{}", r.out, r.err);
    assert_eq!(run("warm.csv", "temperature", "20 C", "60 C").code, 2);
}

#[test]
fn a_second_tolerance_or_removal_does_not_win_in_silence() {
    let d = Dir::new("q2-twice");
    let a = d.file("a.csv", "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,-50,2,air\n");
    let b = d.file("b.csv", "surface,radius_mm,thickness_mm,glass\n1,51,4,N-BK7\n2,-50,2,air\n");
    // 1 mm apart: over 0.01 mm and inside 5 mm. The later of the two decided.
    assert_eq!(wavefront(&["reconcile", &a, &b, "radius within 0.01 mm"]).code, 3);
    let r = wavefront(&["reconcile", &a, &b, "radius within 0.01 mm, radius within 5 mm"]);
    assert!(r.code == 2 && r.err.contains("twice"), "{}{}", r.out, r.err);
    let s = d.file("design.csv", "x_mm,y_mm,sag_um\n0,0,0\n1,0,0\n0,1,0\n1,1,0\n");
    let m = d.file("measured.csv", "x_mm,y_mm,sag_um\n0,0,0\n1,0,2\n0,1,0\n1,1,2\n");
    // A tilt of 2 um/mm: pv 2 um as it stands, 0 without the tilt.
    assert_eq!(wavefront(&["sag", &s, &m, "remove nothing, pv <= 1 um"]).code, 3);
    let r = wavefront(&["sag", &s, &m, "remove nothing, remove piston tilt, pv <= 1 um"]);
    assert!(r.code == 2 && r.err.contains("twice"), "{}{}", r.out, r.err);
}
