//! Row 69 (round 9): `wave photometry LAMP.ies, beam angle >= 20 deg, ...` on IES LM-63 and EULUMDAT files. Made-up tables; every number below was worked in
//! a separate Python script (ref/photo.py, 22 December): the flux by a fine integral (200000 steps) of the straight-line table times sin(g), the angles by a
//! search 0.0001 deg at a time, and not by the Rust method.
//!   Sphere, 100 cd at 0, 30 .. 180 deg, one plane: 4 pi 100 = 1256.637 lm; stated 1 x 1256.64 lm: difference 0.000234 %; half below the horizontal.
//!   Lambert, 100 cos(g) cd, g = 0, 5 .. 90 (values to 3 decimals), one plane: flux 313.961 lm (pi 100 = 314.159 on a 5 deg grid); stated 314.16: difference 0.0635 %;
//!     50 % at 60 deg, so beam angle 120 deg (the sample at 60 deg is 50.000 exactly); 10 % between 80 deg (17.365) and 85 deg (8.716): 84.2578, field angle 168.5154 deg (the sample values are rounded to 3 decimals).
//!   Fan, 1000 (1 - g / w) cd cut at 0, w = 30 deg in plane C0 and 60 deg in plane C90 (planes 0 and 90, a quarter): flux 685.109 lm; against 700: 2.127 %;
//!     beam angle 30 and 60 deg, field angle 54 and 108 deg.  Planes 0, 45, 90 with w 30, 45, 60 (EULUMDAT symmetry 4): 655.720 lm.
//!     Symmetry 3, planes 270, 0, 90 with w 40, 20, 40: 312.460 lm, beam 40 in C90 and 20 in C180, field 72 and 36.  Symmetry 0 (0, 90, 180, 270: w 30, 60, 30, 60)
//!     and symmetry 2 (0, 90, 180: w 30, 60, 30): 685.109 lm.
//!   Tilted, 1000 (1 - |g - 20| / 10) cd cut at 0, one plane: peak at 20 deg; beam angle 10 (500 cd at 15 and 25), field angle 18 (100 cd at 11 and 29); flux 374.116 lm.
//!   EULUMDAT Lambert 318.31 cos(g) cd/klm, lamp flux 1000 lm, light output ratio 100 %: 999.366 lm, difference 0.0634 %. The same with 2000 lm, 50 % and
//!   159.155 cos(g): the same cd (x 2) and the same flux.

mod common;
use common::{wavefront, Dir, Run};

fn join(v: &[f64]) -> String {
    v.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(" ")
}

fn ies(head: &str, tilt: &str, lamps: u32, lpl: f64, mult: f64, ptype: u32, gam: &[f64], phi: &[f64], rows: &[Vec<f64>]) -> String {
    let mut s = String::new();
    if !head.is_empty() {
        s += &format!("{head}\n");
    }
    s += "[TEST] made-up example\n[MANUFAC] nobody\n";
    s += &format!("{tilt}\n");
    s += &format!("{lamps} {lpl} {mult} {} {} {ptype} 2 0.1 0.1 0.1\n", gam.len(), phi.len());
    s += "1 1 10\n";
    s += &format!("{}\n{}\n", join(gam), join(phi));
    for r in rows {
        s += &r.iter().map(|x| format!("{x:.3}")).collect::<Vec<_>>().join(" ");
        s += "\n";
    }
    s
}

const G5: [f64; 19] = [0., 5., 10., 15., 20., 25., 30., 35., 40., 45., 50., 55., 60., 65., 70., 75., 80., 85., 90.];
const G30: [f64; 7] = [0., 30., 60., 90., 120., 150., 180.];

fn lamb() -> Vec<f64> {
    G5.iter().map(|g| 100. * g.to_radians().cos()).collect()
}
fn fan(w: f64) -> Vec<f64> {
    G5.iter().map(|g| (1000. * (1. - g / w)).max(0.)).collect()
}

fn run(d: &Dir, name: &str, text: &str, spec: &str) -> Run {
    let f = d.file(name, text);
    wavefront(&["photometry", &f, spec])
}

/// A lamp of Lambert at every degree, without the angles from 21 to 39: nobody measured whether a beam stands there.
#[test]
fn a_table_that_lost_vertical_angles_gives_no_pass() {
    let d = Dir::new("phhole");
    let table = |lost: std::ops::Range<i32>| {
        let g: Vec<f64> = (0..=90).filter(|i| !lost.contains(i)).map(f64::from).collect();
        let cd: Vec<f64> = g.iter().map(|g| 100. * g.to_radians().cos()).collect();
        ies("IESNA:LM-63-1995", "TILT=NONE", 1, 314.16, 1., 1, &g, &[0.], &[cd])
    };
    assert_eq!(run(&d, "whole.ies", &table(0..0), "flux >= 310 lm").code, 0);
    let r = run(&d, "hole.ies", &table(21..40), "flux >= 300 lm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("no vertical angle from 20 to 40 deg"), "{}", r.out);
}

fn sphere() -> String {
    ies("IESNA:LM-63-2002", "TILT=NONE", 1, 1256.64, 1., 1, &G30, &[0.], &[vec![100.; 7]])
}
fn lambert() -> String {
    ies("IESNA:LM-63-1995", "TILT=NONE", 1, 314.16, 1., 1, &G5, &[0.], &[lamb()])
}
fn fan2() -> String {
    ies("IESNA:LM-63-2002", "TILT=NONE", 1, 700., 1., 1, &G5, &[0., 90.], &[fan(30.), fan(60.)])
}
fn tilted() -> String {
    let v: Vec<f64> = G5.iter().map(|g| (1000. * (1. - (g - 20.).abs() / 10.)).max(0.)).collect();
    ies("IESNA91", "TILT=NONE", 1, 400., 1., 1, &G5, &[0.], &[v])
}

#[test]
fn a_sphere_has_no_beam_and_its_flux_is_four_pi_i() {
    let d = Dir::new("ph1");
    let r = run(&d, "iso.ies", &sphere(), "beam angle >= 20 deg, peak >= 100 cd, flux >= 1256 lm, flux difference <= 5 %, peak angle <= 5 deg");
    // The peak stands in 7 places: its angle is not one angle, so the answer as a whole is Not checked, and every other limit holds.
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave photometry: iso.ies (IES LM-63; one plane: the table turns about its axis)"), "{}", r.out);
    assert!(r.line("INFO file").contains("format IES LM-63, IESNA:LM-63-2002"), "{}", r.out);
    assert!(r.out.contains("1 lamp(s), lumens per lamp 1256.64, candela multiplier 1, 7 vertical x 1 horizontal angles, type 1 (C), units metres"), "{}", r.out);
    assert!(r.line("INFO peak").contains("100 cd at vertical angle 0 deg, horizontal angle (C plane) 0 deg; the same value stands in 7 places of the table"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("50 % of the peak 100 cd: the turning table: at least 360.000 deg"), "{}", r.out);
    assert!(r.line("PASS flux >=").contains("flux from the table 1256.637 lm (margin 0.637 lm)"), "{}", r.out);
    assert!(r.line("PASS flux difference").contains("table 1256.637 lm against stated 1256.64 lm (1 lamp(s) x 1256.64 lm): difference 2.34e-4 % (margin 5.000 %)"), "{}", r.out);
    assert!(r.line("Not checked peak angle").contains("the peak value stands in 7 places of the table (a flat top)"), "{}", r.out);
    assert!(r.line("INFO flux").contains("50.000 % of it below the horizontal"), "{}", r.out);
    // "At least 360" cannot show an upper limit, and it fails one.
    let r = run(&d, "iso.ies", &sphere(), "beam angle <= 120 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL beam angle").contains("margin -240.000 deg"), "{}", r.out);
}

#[test]
fn the_lambert_table_against_the_numbers_worked_apart() {
    let d = Dir::new("ph2");
    let r = run(&d, "lamb.ies", &lambert(), "beam angle >= 120 deg, field angle <= 170 deg, peak >= 100 cd, peak angle <= 5 deg, flux >= 313 lm, flux difference <= 5 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS beam angle").contains("50 % of the peak 100 cd: the turning table: 120.000 deg (smallest margin 0.000 deg)"), "{}", r.out);
    assert!(r.line("PASS field angle").contains("10 % of the peak 100 cd: the turning table: 168.515 deg (smallest margin 1.485 deg)"), "{}", r.out);
    assert!(r.line("PASS peak >=").contains("peak 100 cd (margin 0.000 cd)"), "{}", r.out);
    assert!(r.line("PASS peak angle").contains("the peak is at 0 deg from the vertical axis (C plane 0 deg; margin 5.000 deg)"), "{}", r.out);
    assert!(r.line("PASS flux >=").contains("flux from the table 313.961 lm (margin 0.961 lm)"), "{}", r.out);
    assert!(r.line("PASS flux difference").contains("table 313.961 lm against stated 314.16 lm (1 lamp(s) x 314.16 lm): difference 0.063 % (margin 4.937 %)"), "{}", r.out);
    assert!(r.line("INFO flux").contains("313.961 lm from the table; 100.000 % of it below the horizontal (vertical angles 0 .. 90 deg); stated 314.16 lm"), "{}", r.out);
    // Exactly at a limit holds, a hair past it fails.
    assert_eq!(run(&d, "lamb.ies", &lambert(), "beam angle >= 120.001 deg").code, 3);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "beam angle <= 120 deg").code, 0);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "beam angle <= 119.99 deg").code, 3);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "peak >= 100.001 cd").code, 3);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "peak >= 0.1 kcd").code, 0);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "flux >= 0.314 klm").code, 3);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "flux difference <= 0.06 %").code, 3);
    assert_eq!(run(&d, "lamb.ies", &lambert(), "flux difference <= 0.064 %").code, 0);
    let r = run(&d, "lamb.ies", &lambert(), "field angle <= 168 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL field angle").contains("168.515 deg; margin -0.515 deg"), "{}", r.out);
}

#[test]
fn a_fan_has_two_beam_angles_and_the_worst_decides() {
    let d = Dir::new("ph3");
    let r = run(&d, "fan.ies", &fan2(), "beam angle >= 30 deg, field angle <= 110 deg, flux >= 685 lm, flux difference <= 3 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("planes 0 .. 90 deg: the quarter is mirrored"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("the plane of the peak, C 0 deg: 30.000 deg; the plane at 90 deg to it: 60.000 deg (smallest margin 0.000 deg)"), "{}", r.out);
    assert!(r.line("PASS field angle").contains("the plane of the peak, C 0 deg: 54.000 deg; the plane at 90 deg to it: 108.000 deg"), "{}", r.out);
    assert!(r.line("PASS flux difference").contains("table 685.109 lm against stated 700 lm (1 lamp(s) x 700 lm): difference 2.127 % (margin 0.873 %)"), "{}", r.out);
    let r = run(&d, "fan.ies", &fan2(), "beam angle >= 40 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL beam angle").contains("(the plane of the peak, C 0 deg: 30.000 deg; margin -10.000 deg)"), "{}", r.out);
    let r = run(&d, "fan.ies", &fan2(), "beam angle <= 45 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL beam angle").contains("the plane at 90 deg to it: 60.000 deg; margin -15.000 deg"), "{}", r.out);
    assert_eq!(run(&d, "fan.ies", &fan2(), "field angle <= 50 deg").code, 3);
}

#[test]
fn a_tilted_beam_and_where_its_peak_is() {
    let d = Dir::new("ph4");
    let r = run(&d, "tilt.ies", &tilted(), "beam angle >= 10 deg, field angle <= 18 deg, peak >= 1 kcd, peak angle <= 20 deg, flux >= 374 lm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO file").contains("format IES LM-63, IESNA91 (1991)"), "{}", r.out);
    assert!(r.line("INFO peak").contains("1000 cd at vertical angle 20 deg, horizontal angle (C plane) 0 deg"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("the turning table: 10.000 deg"), "{}", r.out);
    assert!(r.line("PASS field angle").contains("the turning table: 18.000 deg"), "{}", r.out);
    assert!(r.line("PASS peak angle").contains("the peak is at 20 deg from the vertical axis (C plane 0 deg; margin 0.000 deg)"), "{}", r.out);
    assert!(r.line("PASS flux >=").contains("flux from the table 374.116 lm (margin 0.116 lm)"), "{}", r.out);
    let r = run(&d, "tilt.ies", &tilted(), "peak angle <= 19.99 deg");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL peak angle").contains("margin -0.010 deg"), "{}", r.out);
    // The lumens per lamp (400) are stated, and the table gives 374.116.
    let r = run(&d, "tilt.ies", &tilted(), "flux difference <= 6 %");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL flux difference").contains("table 374.116 lm against stated 400 lm (1 lamp(s) x 400 lm): difference 6.471 % (margin -0.471 %)"), "{}", r.out);
}

#[test]
fn every_heading_and_every_way_to_write_the_numbers() {
    let d = Dir::new("ph5");
    let spec = "peak >= 100 cd, beam angle >= 120 deg, flux >= 313 lm";
    let base = |head: &str, tilt: &str| ies(head, tilt, 1, 314.16, 1., 1, &G5, &[0.], &[lamb()]);
    // The headings of 1991, 1995, 2002, 2019 and none (1986).
    for (head, want) in [("IESNA91", "IESNA91 (1991)"), ("IESNA:LM-63-1995", "IESNA:LM-63-1995"), ("IESNA:LM-63-2002", "IESNA:LM-63-2002"), ("IES:LM-63-2019", "IES:LM-63-2019"), ("LUMINAIRE made-up one", "no heading line, the 1986 form")] {
        let r = run(&d, "a.ies", &base(head, "TILT=NONE"), spec);
        assert_eq!(r.code, 0, "{head}: {}{}", r.out, r.err);
        assert!(r.line("INFO file").contains(want), "{head}: {}", r.out);
    }
    // Lines of Windows, upper case, commas and tabs between the numbers.
    let crlf = base("IESNA:LM-63-2002", "tilt=none").replace('\n', "\r\n");
    assert_eq!(run(&d, "b.ies", &crlf, spec).code, 0);
    let commas = base("IESNA:LM-63-2002", "TILT=NONE").replace(' ', ",");
    let r = run(&d, "c.ies", &commas, spec);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let tabs = base("IESNA:LM-63-2002", "TILT=NONE").replace(' ', "\t");
    assert_eq!(run(&d, "t.ies", &tabs, spec).code, 0);
    // A tilt block that is included is counted and skipped; a tilt file is named and does not matter.
    let inc = base("IESNA:LM-63-2002", "TILT=INCLUDE\n1\n3\n0 45 90\n1 0.8 0.5");
    let r = run(&d, "i.ies", &inc, spec);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("a tilt block of 3 angles was skipped"), "{}", r.out);
    let r = run(&d, "e.ies", &base("IESNA:LM-63-2002", "TILT=MYTILT.TLT"), spec);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("TILT=MYTILT.TLT is a file that is not read"), "{}", r.out);
    // The candela multiplier works on every number: peak 200, the same angles, twice the flux.
    let r = run(&d, "m.ies", &ies("IESNA:LM-63-2002", "TILT=NONE", 1, 314.16, 2., 1, &G5, &[0.], &[lamb()]), "peak >= 200 cd, beam angle >= 120 deg, flux >= 627 lm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("627.921 lm"), "{}", r.out);
    // Ballast factors are named, and not applied.
    let bf = base("IESNA:LM-63-2002", "TILT=NONE").replace("\n1 1 10\n", "\n0.9 1 10\n");
    assert!(run(&d, "bf.ies", &bf, spec).out.contains("ballast factor 0.9 and ballast-lamp photometric factor 1 are not applied"));
    // A heading that is not known is refused, and so is a file with no TILT line.
    let r = run(&d, "x.ies", &base("IESNA:LM-63-2099", "TILT=NONE"), spec);
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("line 1: \"IESNA:LM-63-2099\" is a heading that this reader does not know"), "{}", r.err);
}

#[test]
fn type_b_and_absolute_photometry() {
    let d = Dir::new("ph6");
    let tb = ies("IESNA:LM-63-2002", "TILT=NONE", 1, 314.16, 1., 2, &[-90., -45., 0., 45., 90.], &[-90., 0., 90.], &[vec![10., 20., 50., 20., 10.], vec![10., 20., 80., 20., 10.], vec![10., 20., 50., 20., 10.]]);
    let r = run(&d, "b.ies", &tb, "peak >= 80 cd, beam angle >= 10 deg, flux >= 100 lm, peak angle <= 5 deg");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("PASS peak >=").contains("peak 80 cd"), "{}", r.out);
    assert!(r.line("INFO peak").contains("vertical angle 0 deg, horizontal angle 0 deg (type B; these are not the angles of type C)"), "{}", r.out);
    assert!(r.line("Not checked beam angle").contains("a type B table: its angles are not those of this method"), "{}", r.out);
    assert!(r.line("Not checked flux").contains("a type A or B table"), "{}", r.out);
    assert!(r.line("Not checked peak angle").contains("not a vertical angle of type C"), "{}", r.out);
    // Absolute photometry: -1 lumens per lamp. The flux of the table still counts, the comparison has nothing to compare with.
    let ab = ies("IESNA:LM-63-2002", "TILT=NONE", 1, -1., 1., 1, &G5, &[0.], &[lamb()]);
    let r = run(&d, "abs.ies", &ab, "flux >= 313 lm, flux difference <= 5 %");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("lumens per lamp -1 (absolute photometry)"), "{}", r.out);
    assert!(r.line("PASS flux >=").contains("313.961 lm"), "{}", r.out);
    assert!(r.line("Not checked flux difference").contains("the file states no flux to compare with"), "{}", r.out);
}

#[test]
fn a_symmetry_that_is_not_known_gives_no_flux_and_no_beam() {
    let d = Dir::new("ph7");
    // Planes 0 and 120 only: not a symmetry that the reader knows.
    let t = ies("IESNA:LM-63-2002", "TILT=NONE", 1, 700., 1., 1, &G5, &[0., 120.], &[fan(30.), fan(60.)]);
    let r = run(&d, "u.ies", &t, "peak >= 1000 cd, beam angle >= 10 deg, flux >= 100 lm, flux difference <= 5 %");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("PASS peak").contains("peak 1000 cd"), "{}", r.out);
    assert!(r.line("Not checked beam angle").contains("planes 0 .. 120 deg are not a symmetry that this reader knows"), "{}", r.out);
    assert!(r.line("Not checked flux >=").contains("not worked out"), "{}", r.out);
}

// ---------------------------------------------------------------- EULUMDAT

#[allow(clippy::too_many_arguments)]
fn ldt(isym: u32, lamp_flux: f64, lorl: f64, conv: f64, cs: &[f64], gs: &[f64], rows: &[Vec<f64>]) -> String {
    let mut l: Vec<String> = vec!["Made-up company".into(), "1".into(), isym.to_string(), cs.len().to_string(), "0".into(), gs.len().to_string(), "5".into()];
    for s in ["report", "luminaire", "number", "file", "date"] {
        l.push(s.into());
    }
    for v in ["100", "0", "50", "90", "0", "0", "0", "0", "0"] {
        l.push(v.into());
    }
    l.push("100".into());
    l.push(format!("{lorl}"));
    l.push(format!("{conv}"));
    l.push("0".into());
    l.push("1".into());
    for v in ["1", "LED 3000 K", &format!("{lamp_flux}"), "3000", "1", "10"] {
        l.push(v.to_string());
    }
    for _ in 0..10 {
        l.push("0.5".into());
    }
    for c in cs {
        l.push(format!("{c}"));
    }
    for g in gs {
        l.push(format!("{g}"));
    }
    for r in rows {
        for v in r {
            l.push(format!("{v:.3}"));
        }
    }
    l.join("\n") + "\n"
}

fn ldt_lamb() -> String {
    let v: Vec<f64> = G5.iter().map(|g| 318.31 * g.to_radians().cos()).collect();
    ldt(1, 1000., 100., 1., &[0.], &G5, &[v])
}

#[test]
fn an_eulumdat_file_against_the_same_numbers() {
    let d = Dir::new("ph8");
    let r = run(&d, "lamb.ldt", &ldt_lamb(), "peak >= 318 cd, peak angle <= 0 deg, beam angle >= 120 deg, field angle <= 170 deg, flux >= 999 lm, flux difference <= 1 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave photometry: lamb.ldt (EULUMDAT; symmetry 1: the C planes 0 .. 0 deg)"), "{}", r.out);
    assert!(r.line("INFO file").contains("format EULUMDAT"), "{}", r.out);
    assert!(r.out.contains("lamp flux 1000 lm, light output ratio 100 %, downward flux fraction 100 %, conversion factor 1"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("120.000 deg"), "{}", r.out);
    assert!(r.line("PASS flux difference").contains("table 999.366 lm against stated 1000 lm (lamp flux 1000 lm x light output ratio 100 %): difference 0.063 %"), "{}", r.out);
    // 2000 lm of lamps at 50 %: cd per klm are doubled into cd, the stated flux is 1000 lm.
    let v: Vec<f64> = G5.iter().map(|g| 159.155 * g.to_radians().cos()).collect();
    let r = run(&d, "half.ldt", &ldt(1, 2000., 50., 1., &[0.], &G5, &[v]), "peak >= 318 cd, flux difference <= 1 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux difference").contains("table 999.366 lm against stated 1000 lm (lamp flux 2000 lm x light output ratio 50 %): difference 0.063 %"), "{}", r.out);
    assert!(r.line("PASS peak").contains("peak 318.31 cd"), "{}", r.out);
}

#[test]
fn eulumdat_symmetries_0_2_3_and_4() {
    let d = Dir::new("ph9");
    // Symmetry 4, Mc 8: planes 0, 45, 90 are stored, with w 30, 45, 60.
    let r = run(&d, "s4.ldt", &ldt(4, 1000., 100., 1., &[0., 45., 90., 135., 180., 225., 270., 315.], &G5, &[fan(30.), fan(45.), fan(60.)]), "beam angle >= 30 deg, field angle <= 110 deg, flux >= 655 lm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("flux from the table 655.720 lm"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("C 0 deg: 30.000 deg; the plane at 90 deg to it: 60.000 deg"), "{}", r.out);
    // Symmetry 3: the planes 270, 0 and 90 are the planes 270, 180 and 90 of a table mirrored about the 90 .. 270 plane.
    let r = run(&d, "s3.ldt", &ldt(3, 1000., 100., 1., &[0., 90., 180., 270.], &G5, &[fan(40.), fan(20.), fan(40.)]), "beam angle >= 20 deg, field angle <= 72 deg, flux >= 312 lm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("flux from the table 312.460 lm"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("C 90 deg: 40.000 deg; the plane at 90 deg to it: 20.000 deg"), "{}", r.out);
    assert!(r.line("PASS field angle").contains("C 90 deg: 72.000 deg; the plane at 90 deg to it: 36.000 deg"), "{}", r.out);
    // Symmetry 0 with four planes round the circle, symmetry 2 with three planes of a half: both 685.109 lm.
    let r = run(&d, "s0.ldt", &ldt(0, 1000., 100., 1., &[0., 90., 180., 270.], &G5, &[fan(30.), fan(60.), fan(30.), fan(60.)]), "flux >= 685 lm, beam angle >= 30 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("flux from the table 685.109 lm"), "{}", r.out);
    let r = run(&d, "s2.ldt", &ldt(2, 1000., 100., 1., &[0., 90., 180., 270.], &G5, &[fan(30.), fan(60.), fan(30.)]), "flux >= 685 lm, beam angle >= 30 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("flux from the table 685.109 lm"), "{}", r.out);
}

#[test]
fn eulumdat_text_in_latin_1_and_a_conversion_factor_that_is_not_applied() {
    let d = Dir::new("ph10");
    let mut bytes = ldt_lamb().into_bytes();
    bytes.splice(0..4, b"M\xfcll".iter().cloned());
    let p = d.0.join("latin.ldt");
    std::fs::write(&p, &bytes).unwrap();
    let r = wavefront(&["photometry", &p.to_string_lossy(), "peak >= 318 cd"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // A conversion factor other than 1: the angles are fine, the absolute numbers are not trusted.
    let r = run(&d, "conv.ldt", &ldt(1, 1000., 100., 0.9, &[0.], &G5, &[G5.iter().map(|g| 318.31 * g.to_radians().cos()).collect()]), "beam angle >= 120 deg, peak >= 100 cd, flux >= 100 lm, flux difference <= 5 %");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("PASS beam angle").contains("120.000 deg"), "{}", r.out);
    for w in ["Not checked peak", "Not checked flux >=", "Not checked flux difference"] {
        assert!(r.line(w).contains("the conversion factor of the file is 0.9 and it is not applied by this reader"), "{w}: {}", r.out);
    }
    // No flux in the lamps: cd per klm cannot become cd.
    let r = run(&d, "zero.ldt", &ldt(1, 0., 100., 1., &[0.], &G5, &[G5.iter().map(|g| 318.31 * g.to_radians().cos()).collect()]), "beam angle >= 120 deg, peak >= 100 cd");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked peak").contains("the flux of the lamps is 0 or less"), "{}", r.out);
}

#[test]
fn a_file_that_was_cut_or_has_wrong_counts_is_refused() {
    let d = Dir::new("ph11");
    let bad = |name: &str, text: &str, want: &str| {
        let r = run(&d, name, text, "peak >= 1 cd");
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "{name}: wanted {want:?} in {}", r.err);
    };
    let good = fan2();
    // Cut at a line end: one row of candela is missing. Cut in a number. One number too many.
    bad("c1.ies", &good[..good.rfind("\n1000.000").unwrap() + 1], "it is cut, or a count is wrong");
    let lines: Vec<&str> = good.lines().collect();
    bad("c2.ies", &(lines[..lines.len() - 1].join("\n") + "\n"), "the file has 53");
    bad("c3.ies", &(good.clone() + "5\n"), "there are more than the counts say");
    bad("c4.ies", &good.replace("1 700 1 19 2 1 2", "1 700 1 19 3 1 2"), "the header says 19 vertical and 3 horizontal angles");
    bad("c5.ies", &good.replace("19 2 1 2", "1900 2 1 2"), "the header says 1900 vertical");
    // The heading only, or nothing.
    bad("c6.ies", "IESNA:LM-63-2002\n[TEST] x\nTILT=NONE\n1 700 1\n", "are cut: 3 where 13 are needed");
    bad("c7.ies", "", "no TILT= line");
    bad("c8.ies", "IESNA:LM-63-2002\n[TEST] x\n", "no TILT= line");
    // Bad numbers, with their line.
    bad("n1.ies", &good.replace("0.1 0.1 0.1", "0.1 0.1 abc"), "is not a number");
    bad("n2.ies", &good.replace("1 700 1 19", "1 NaN 1 19"), "is not a finite number");
    bad("n3.ies", &good.replace("1 700 1 19", "1 700 -1 19"), "the candela multiplier is above 0");
    bad("n4.ies", &good.replace("1 700 1 19", "1 -5 1 19"), "the lumens per lamp are above 0, or -1");
    bad("n5.ies", &good.replace("1 700 1 19", "0 700 1 19"), "the number of lamps is a whole number");
    bad("n6.ies", &good.replace("19 2 1 2 0.1", "19 2 4 2 0.1"), "the photometric type is a whole number from 1 to 3");
    bad("n7.ies", &good.replace("1000.000", "-1000.000"), "a candela value is 0 or more");
    bad("n8.ies", &good.replace("0 5 10 15", "0 10 5 15"), "the vertical angles must rise");
    bad("n9.ies", &good.replace("0 5 10 15", "0 5 10 215"), "outside 0 .. 180 deg");
    bad("n10.ies", &good.replace("1 700 1 19", "1 700,5 1 19"), "the number of vertical angles is a whole number");
    // The file name.
    bad("n11.txt", &good, "must end in .ies");
    // Not all zero.
    let zero = ies("IESNA:LM-63-2002", "TILT=NONE", 1, 700., 1., 1, &G5, &[0.], &[vec![0.; 19]]);
    bad("z.ies", &zero, "every candela value is 0");
    // EULUMDAT.
    let l = ldt_lamb();
    let ll: Vec<&str> = l.lines().collect();
    bad("l1.ldt", &(ll[..ll.len() - 3].join("\n") + "\n"), "it is cut, or a count is wrong");
    bad("l2.ldt", &(l.clone() + "7\n"), "there are more than the counts say");
    bad("l3.ldt", &ll[..20].join("\n"), "at least 26 header lines");
    bad("l4.ldt", &l.replacen("\n1\n0\n19\n", "\n1\n0\n20\n", 1), "it is cut, or a count is wrong");
    bad("l5.ldt", &l.replacen("Made-up company\n1\n1\n1\n", "Made-up company\n1\n4\n3\n", 1), "do not go with symmetry 4");
    bad("l6.ldt", &l.replacen("\n100\n100\n1\n0\n1\n", "\n100\n1,5\n1\n0\n1\n", 1), "has a decimal comma");
    bad("l7.ldt", &l.replacen("\n100\n100\n1\n0\n1\n", "\n100\nxx\n1\n0\n1\n", 1), "is not a number");
    bad("l8.ldt", &l.replace("318.310", "-1.000"), "an intensity is 0 or more");
    // Limits that cannot be read.
    let f = d.file("ok.ies", &lambert());
    for (spec, want) in [
        ("colour >= 3 deg", "not a limit of photometry"),
        ("beam angle >= 3", "is in degrees"),
        ("beam angle >= 3 rad", "is in degrees"),
        ("peak >= 3 lm", "the peak is in cd or kcd"),
        ("flux >= 3 cd", "the flux is in lm or klm"),
        ("flux difference >= 3 %", "takes <="),
        ("flux difference <= 3", "needs its unit"),
        ("beam angle >= -3 deg", "a limit is 0 or more"),
        ("beam angle 20 deg", "no >= or <="),
        ("beam angle >= 20 deg, beam angle >= 30 deg", "is given twice"),
    ] {
        let r = wavefront(&["photometry", &f, spec]);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(want), "{spec}: wanted {want:?} in {}", r.err);
    }
    let r = wavefront(&["photometry", &f]);
    assert_eq!(r.code, 2);
    assert_eq!(wavefront(&["photometry", "/no/such.ies", "peak >= 1 cd"]).code, 2);
}

#[test]
fn a_last_line_with_no_line_end_is_not_checked_and_json_and_help_work() {
    let d = Dir::new("ph12");
    let cut = lambert();
    let r = run(&d, "cut.ies", cut.trim_end_matches('\n'), "peak >= 100 cd");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked whole file").contains("the last line has no line end"), "{}", r.out);
    let f = d.file("j.ies", &lambert());
    let r = wavefront(&["photometry", &f, "beam angle >= 120 deg, peak >= 100 cd", "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["exit_code"], 0);
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["result"] == "PASS" && i["what"].as_str().unwrap().starts_with("beam angle >= 120 deg")), "{}", r.out);
    // Limits from a file, a comment and a blank line.
    let lim = d.file("limits.txt", "# made up\nbeam angle >= 120 deg\n\npeak >= 100 cd\n");
    let r = wavefront(&["photometry", &f, &lim]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(r.out.matches("PASS ").count(), 2, "{}", r.out);
    assert!(wavefront(&["photometry", "--help"]).out.contains("wave photometry"));
}

#[test]
fn eulumdat_stores_only_the_planes_its_symmetry_does_not_give() {
    let d = Dir::new("ph13");
    // Symmetry 4, Mc 4: C angles 0 90 180 270, intensities for C0 and C90 only. The fan of the head of this file: 685.109 lm.
    let r = run(&d, "q.ldt", &ldt(4, 1000., 100., 1., &[0., 90., 180., 270.], &G5, &[fan(30.), fan(60.)]), "flux >= 685 lm, beam angle >= 30 deg, beam angle <= 60 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("flux from the table 685.109 lm"), "{}", r.out);
    // Symmetry 1 with Mc 36: 36 C angles and one plane of intensities. The same table as lamb.ldt: 999.366 lm.
    let c: Vec<f64> = (0..36).map(|i| f64::from(i) * 10.).collect();
    let v: Vec<f64> = G5.iter().map(|g| 318.31 * g.to_radians().cos()).collect();
    let r = run(&d, "r.ldt", &ldt(1, 1000., 100., 1., &c, &G5, &[v]), "flux >= 999 lm, beam angle >= 120 deg");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS flux >=").contains("999.366 lm"), "{}", r.out);
}

#[test]
fn lamp_sets_are_not_added_together() {
    let d = Dir::new("ph14");
    // Two sets of 1000 lm and 2000 lm. Added they would make 954.93 cd of 318.31 cd per klm: neither set gives that.
    let one = "\n1\n1\nLED 3000 K\n1000\n3000\n1\n10\n";
    let two = "\n2\n1\nLED 3000 K\n1000\n3000\n1\n10\n1\nLED 4000 K\n2000\n4000\n1\n10\n";
    let text = ldt_lamb().replacen(one, two, 1);
    assert_ne!(text, ldt_lamb());
    let r = run(&d, "two.ldt", &text, "peak >= 900 cd, flux >= 900 lm, beam angle >= 120 deg");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked peak").contains("2 lamp sets"), "{}", r.out);
    assert!(r.line("Not checked flux").contains("2 lamp sets"), "{}", r.out);
    assert!(r.line("PASS beam angle").contains("318.31 cd per klm: the turning table: 120.000 deg"), "{}", r.out);
}

// A lamp of Lambert (313.961 lm when it is whole) with a plane every 5 deg from 0 to 90, and no light in the planes 30 .. 60 deg. The trapezoid between planes
// counts 55 of the 90 deg: 313.961 x 55 / 90 = 191.865 lm. Without the planes 30 .. 60 a straight line goes over the dark part, and 313.961 lm held 300.
#[test]
fn a_table_that_lost_planes_gives_no_pass() {
    let d = Dir::new("phplane");
    let table = |dark: bool, lost: bool| {
        let phi: Vec<f64> = (0..=18).map(|i| 5. * f64::from(i)).filter(|p| !(lost && (30. ..=60.).contains(p))).collect();
        let rows: Vec<Vec<f64>> = phi.iter().map(|p| if dark && (30. ..=60.).contains(p) { vec![0.; 19] } else { lamb() }).collect();
        ies("IESNA:LM-63-1995", "TILT=NONE", 1, 314.16, 1., 1, &G5, &phi, &rows)
    };
    let r = run(&d, "dark.ies", &table(true, false), "flux >= 300 lm");
    assert!(r.code == 3 && r.line("FAIL flux").contains("191.865 lm"), "{}{}", r.out, r.err);
    let r = run(&d, "lost.ies", &table(true, true), "flux >= 300 lm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked flux").contains("no plane from 25 to 65 deg, and one every 5 deg elsewhere"), "{}", r.out);
    let r = run(&d, "whole.ies", &table(false, false), "flux >= 300 lm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

// 100 cd in every direction down to the horizontal: 2 pi x 100 = 628.319 lm, over 400. The same table cut at 60 deg has 2 pi x 100 x (1 - cos 60 deg) =
// 314.159 lm, which held flux <= 400 lm, and agreed with a stated 314.16 lm.
#[test]
fn a_table_that_stops_in_the_light_does_not_pass_an_upper_limit() {
    let d = Dir::new("phstop");
    let table = |n: usize, cd: Vec<f64>| ies("IESNA:LM-63-1995", "TILT=NONE", 1, 314.16, 1., 1, &G5[..n], &[0.], &[cd]);
    let r = run(&d, "whole.ies", &table(19, vec![100.; 19]), "flux <= 400 lm");
    assert!(r.code == 3 && r.line("FAIL flux").contains("628.319 lm"), "{}{}", r.out, r.err);
    for spec in ["flux <= 400 lm", "flux difference <= 5 %", "peak <= 110 cd"] {
        let r = run(&d, "cut.ies", &table(13, vec![100.; 13]), spec);
        assert!(r.code == 5 && !r.out.contains("PASS"), "{spec}: {}{}", r.out, r.err);
        assert!(r.line("Not checked").contains("the table stops at 60 deg and there is still light at that angle"), "{spec}: {}", r.out);
    }
    // More light only helps a lower limit, and a table that ends in the dark is whole: 1000 (1 - g / 30) cd is 283.2 lm.
    assert_eq!(run(&d, "cut.ies", &table(13, vec![100.; 13]), "flux >= 300 lm").code, 0);
    // The whole lamp holds 600 lm, so its cut table is no FAIL of that.
    assert_eq!(run(&d, "cut.ies", &table(13, vec![100.; 13]), "flux >= 600 lm").code, 5);
    let r = run(&d, "dark.ies", &table(13, fan(30.)[..13].to_vec()), "flux <= 400 lm, peak <= 1100 cd");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}
