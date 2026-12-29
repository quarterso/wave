//! Rows 129 to 135 of the job list: the indications of an ISO 10110 drawing, through the real program. All parts are made up. One fringe spacing is
//! 546.07 / 2 = 273.035 nm.

mod common;
use common::{wavefront, Dir, Run};

const HEAD: &str = "item,what,value,unit\n";

/// One surface or material, its indication and what the inspection found.
fn go(name: &str, drawing: &str, found: &str) -> Run {
    let d = Dir::new(&format!("iso-{name}"));
    let (a, b) = (d.file("drawing.txt", &format!("{drawing}\n")), d.file("inspection.csv", &format!("{HEAD}{found}")));
    wavefront(&["iso", &a, &b])
}

// Bare numbers: fringe spacings in the old editions, nm since 2015. So they are held at a stated wavelength, and without one they only FAIL.
// 3 spacings are 819.105 nm, 1 is 273.035 and 0.5 is 136.5175. 2 fringes at 632.8 nm are 632.8 nm; 0.28 um is over 273.035 nm.
#[test]
fn row_130_surface_form_and_irregularity() {
    let ok = "surface 1,sagitta,2,fringes at 632.8 nm\nsurface 1,irregularity,0.27,um\nsurface 1,symmetric irregularity,136,nm\n";
    let r = go("form", "surface 1, 3/3(1/0,5); \u{3bb} = 546.07 nm", ok);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1 3/ sagitta").contains("632.8 nm against <= 819.105 nm"), "{}", r.out);
    assert!(r.line("PASS surface 1 3/ symmetric irregularity").contains("136 nm against <= 136.5175 nm"), "{}", r.out);
    let r = go("form2", "surface 1, 3/3(1/0.5)", &ok.replace("0.27", "0.28").replace("surface 1,sagitta,2,fringes at 632.8 nm\n", ""));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL surface 1 3/ irregularity").contains("280 nm against <= 273.035 nm"), "{}", r.out);
    assert!(r.line("Not checked surface 1 3/ sagitta").contains("not in the inspection"), "{}", r.out);
    let r = go("form8", "surface 1, 3/3(1/0.5)", ok);
    assert!(r.code == 5 && !r.out.contains("PASS") && r.out.contains("no unit and no wavelength"), "{}{}", r.out, r.err);
    // A different wavelength, a dash, an RMS limit, a part of the surface.
    let r = go("form3", "surface 1, 3/-(1) RMSi < 0.05; l = 632.8 nm", "surface 1,irregularity,316,nm\nsurface 1,rmsi,16,nm\n");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1 3/ irregularity").contains("<= 316.4 nm"), "{}", r.out);
    assert!(r.line("FAIL surface 1 3/ rmsi").contains("16 nm against < 15.82 nm"), "{}", r.out);
    let part = "surface 1, 3/600 nm (300 nm/150 nm) (all \u{2300} 20)";
    assert_eq!(go("form4", part, "surface 1,sagitta,500,nm\nsurface 1,irregularity,200,nm\nsurface 1,symmetric irregularity,100,nm\n").code, 5);
    let r = go("form5", part, "surface 1,sagitta all 20 mm,500,nm\nsurface 1,irregularity all 20 mm,200,nm\nsurface 1,symmetric irregularity all 20 mm,100,nm\n");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // Fringes without their wavelength are no length.
    assert_eq!(go("form6", "surface 1, 3/3(1)", "surface 1,irregularity,0.5,fringes\n").code, 2);
    assert_eq!(go("form7", "surface 1, 3/3(1", ok).code, 2);
}

// 1/3x0.1 allows 3 x 0.01 = 0.03 mm2. Five bubbles of 0.07 mm are 0.0245 mm2, seven are 0.0343. Class 3 of the index is 2 x 10^-6, class 2 of the
// striae 5 %.
#[test]
fn row_131_birefringence_bubbles_and_index_classes() {
    let drawing = "material, 0/10\nmaterial, 1/3x0.1\nmaterial, 2/3;2";
    let bubbles = |n: usize| "material,bubble,0.07,mm\n".repeat(n);
    let rest = "material,bubble concentration,none,\nmaterial,index deviation,0.000002,\nmaterial,striae,4,%\nmaterial,stress birefringence,8,nm/cm\n";
    let r = go("mat", drawing, &format!("{}{rest}", bubbles(5)));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS material 1/").contains("5 found, the largest 0.07 mm, 0.0245 mm2 in all; allowed 3 of 0.1 mm, 0.03 mm2"), "{}", r.out);
    assert!(r.line("PASS material 2/ index").contains("2 x 10^-6 against <= 2 x 10^-6"), "{}", r.out);
    let r = go("mat2", drawing, &format!("{}{rest}", bubbles(7)));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL material 1/").contains("0.0343 mm2"), "{}", r.out);
    // One that is too large, although the area would do.
    assert_eq!(go("mat3", "material, 1/3x0.1", "material,bubble,0.11,mm\nmaterial,bubble concentration,none,\n").code, 3);
    // Whether they sit close together was not said; tiny ones alone do not fail a glass.
    assert_eq!(go("mat4", "material, 1/3x0.1", "material,bubble,0.05,mm\n").code, 5);
    assert_eq!(go("mat5", "material, 1/1x0.1", &format!("material,bubble concentration,none,\nmaterial,bubble,0.098,mm\n{}", "material,bubble,0.015,mm\n".repeat(3))).code, 5);
    assert_eq!(go("mat6", "material, 1/3x0.1", "material,bubble,none,\n").code, 0);
    // Class 5 of the striae is a note for a person; class 6 is none.
    assert_eq!(go("mat7", "material, 2/-;5", "material,striae,0,%\n").code, 5);
    assert_eq!(go("mat8", "material, 2/6;1", rest).code, 2);
    assert_eq!(go("mat9", "surface 1, 0/10", rest).code, 2);
}

// 5/3x0.16 allows 3 x 0.0256 = 0.0768 mm2.
#[test]
fn row_132_scratches_digs_and_edge_chips() {
    let drawing = "surface 1, 5/3x0.16;C2x0.1;L1x0.008;E0.1";
    let good = "surface 1,imperfection,0.16,mm\nsurface 1,imperfection,0.01,mm2\nsurface 1,imperfection concentration,none,\nsurface 1,coating imperfection,none,\nsurface 1,long scratch,6,um\nsurface 1,edge chip size,0.08,mm\nsurface 1,edge chip extent,0.09,mm\n";
    let r = go("marks", drawing, good);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // 0.16^2 + 0.01 = 0.0356 mm2.
    assert!(r.line("PASS surface 1 5/ surface imperfections").contains("0.0356 mm2 in all; allowed 3 of 0.16 mm, 0.0768 mm2"), "{}", r.out);
    let r = go("marks2", drawing, &good.replace("6,um", "9,um"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL surface 1 5/ long scratches").contains("0.009 mm"), "{}", r.out);
    // Two narrow scratches where one is allowed, and a chip that is small but reaches in: a person decides.
    assert_eq!(go("marks3", drawing, &format!("{good}surface 1,long scratch,2,um\n")).code, 5);
    let r = go("marks4", drawing, &good.replace("0.09,mm", "0.12,mm"));
    assert!(r.code == 5 && r.line("edge chips").starts_with("Not checked"), "{}{}", r.out, r.err);
    assert_eq!(go("marks5", drawing, &good.replace("0.09,mm", "0.12,mm").replace("0.08,mm", "0.11,mm")).code, 3);
    // Found, and nothing on the drawing says how much is allowed.
    assert_eq!(go("marks6", "surface 1, 5/3x0.16", "surface 1,imperfection,none,\nsurface 1,long scratch,5,um\n").code, 5);
    assert_eq!(go("marks8", "surface 1, 5/3x0.16", "surface 1,imperfection,None,\nsurface 1,long scratch,found,\n").code, 5);
    assert_eq!(go("marks9", "surface 1, 5/3x0.16", "surface 1,imperfection,None,\n").code, 0);
    assert_eq!(go("marks7", "surface 1, 5/60-40", good).code, 2);
}

// 4/3' is 3 arcmin; 170 arcsec are 2.833333.
#[test]
fn row_133_centering_and_wedge() {
    let r = go("cen", "surface 1, 4/3'(0.05)A", "surface 1,tilt to datum A,170,arcsec\nsurface 1,decenter to datum A,60,um\n");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1 4/ tilt to datum A").contains("2.833333 arcmin against <= 3 arcmin"), "{}", r.out);
    assert!(r.line("FAIL surface 1 4/ decenter to datum A").contains("0.06 mm against <= 0.05 mm"), "{}", r.out);
    // To which datum it was measured is not said, or it is a different one.
    let r = go("cen6", "surface 1, 4/3'A", "surface 1,tilt,1,arcmin\n");
    assert!(r.code == 5 && r.out.contains("without its datum"), "{}{}", r.out, r.err);
    assert_eq!(go("cen7", "surface 1, 4/3'A", "surface 1,tilt to datum B,1,arcmin\n").code, 5);
    assert_eq!(go("cen2", "surface 1, 4/30\"", "surface 1,tilt,0.51,arcmin\n").code, 3);
    assert_eq!(go("cen3", "surface 1, 4/30''", "surface 1,tilt,0.49,arcmin\n").code, 0);
    assert_eq!(go("cen4", "surface 1, 4/3'", "surface 2,tilt,1,arcmin\n").code, 5);
    // An angle without its unit could be minutes or seconds.
    assert_eq!(go("cen5", "surface 1, 4/3", "surface 1,tilt,1,arcmin\n").code, 2);
}

#[test]
fn row_134_texture_and_laser_damage_threshold() {
    let drawing = "surface 1, texture P Rq 1 nm\nsurface 1, 6/25 J/cm2; 1064 nm; 20 ns";
    let good = "surface 1,rq,0.8,nm\nsurface 1,damage threshold,30,J/cm2\nsurface 1,damage wavelength,1.064,um\nsurface 1,damage duration,20,ns\n";
    let r = go("tex", drawing, good);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1 6/ laser damage threshold").contains("30 J/cm2 against >= 25 J/cm2"), "{}", r.out);
    assert_eq!(go("tex2", drawing, &good.replace("30,J", "24,J")).code, 3);
    assert_eq!(go("tex3", drawing, &good.replace("rq,0.8", "rq,1.2")).code, 3);
    // A test with other pulses, or a power where an energy is asked, says nothing here.
    assert_eq!(go("tex4", drawing, &good.replace("20,ns", "10,ns")).code, 5);
    assert_eq!(go("tex5", drawing, &good.replace("30,J/cm2", "30,kW/cm2")).code, 5);
    // The roughness belongs to its band.
    assert_eq!(go("tex6", "surface 1, texture P Rq 1 nm 0.002 .. 1 mm", good).code, 5);
    assert_eq!(go("tex7", "surface 1, texture P Rq 1 nm 0.002 .. 1 mm", "surface 1,rq 0.002 .. 1 mm,0.8,nm\n").code, 0);
    // P3 is a count or a roughness, by the edition: only the drawing can say.
    let count = "surface 1,micro-defects,10,\n";
    assert_eq!(go("tex8", "surface 1, texture P3", count).code, 5);
    assert_eq!(go("tex9", "surface 1, texture P3 micro-defects", count).code, 0);
    assert_eq!(go("tex10", "surface 1, texture P3 micro-defects", &count.replace("10", "16")).code, 3);
}

// The curve is 1 % at both ends of the band and 0.2 % in the middle; its average is 0.6 %.
#[test]
fn row_135_a_coating_on_a_drawing_against_the_measured_curve() {
    let curve = "wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,1.0\n475,0,s,0.8\n500,0,s,0.6\n525,0,s,0.4\n550,0,s,0.2\n575,0,s,0.4\n600,0,s,0.6\n625,0,s,0.8\n650,0,s,1.0\n";
    let d = Dir::new("iso-coat");
    d.file("curve.csv", curve);
    let found = d.file("inspection.csv", &format!("{HEAD}surface 1,curve,curve.csv,\n"));
    let go = |spec: &str| {
        let a = d.file("drawing.txt", &format!("surface 1, coating {spec}\n"));
        wavefront(&["iso", &a, &found])
    };
    let r = go("R max < 1.1 % 450 .. 650 nm at 0 deg pol s");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1 coating").contains("max 1.000 % at 450 nm"), "{}", r.out);
    assert_eq!(go("R average < 0.5 % 450 .. 650 nm at 0 deg pol s").code, 3);
    // It touches: fine for "at most", not decided for "less than".
    assert_eq!(go("R max <= 1 % 450 .. 650 nm at 0 deg pol s").code, 0);
    assert_eq!(go("R max < 1 % 450 .. 650 nm at 0 deg pol s").code, 5);
    // An angle or a quantity that was not measured.
    assert_eq!(go("R max < 2 % 450 .. 650 nm at 45 deg pol s").code, 5);
    assert_eq!(go("T min > 98 % 450 .. 650 nm at 0 deg pol s").code, 5);
    assert_eq!(go("AR").code, 2);
}

const FULL: &str = "material, glass N-BK7\nmaterial, 0/10\nmaterial, 1/3x0.1\nmaterial, 2/1;2\npart, diameter 25 mm +0/-0.1 mm\npart, thickness 4 mm +/- 0.1 mm\npart, chamfer 0.2 .. 0.4 mm\npart, datum A edge cylinder\n";

// A diameter of 25 mm is in the column "over 10 up to 30" of the table of part 11: 4/20'.
#[test]
fn row_129_every_indication_that_the_maker_needs() {
    let side = |n: u8| format!("surface {n}, radius 50 mm\nsurface {n}, effective diameter 22 mm\nsurface {n}, 3/3(1); l = 546.07 nm\nsurface {n}, 4/3' A\nsurface {n}, 5/3x0.16\nsurface {n}, texture P Rq 1 nm\nsurface {n}, coating none\n");
    let d = Dir::new("iso-all");
    let go = |text: &str| wavefront(&["iso", &d.file("drawing.txt", text)]);
    let whole = format!("{FULL}{}{}", side(1), side(2));
    let r = go(&whole);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 2").contains("all 7 indications are there"), "{}", r.out);
    let r = go(&whole.replace("surface 2, 4/3' A\n", ""));
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let l = r.line("Not checked surface 2");
    assert!(l.contains("centering (4/) is not on the drawing") && l.contains("4/20'"), "{l}");
    let r = go(&whole.replace("surface 1, radius 50 mm\n", ""));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL surface 1").contains("the radius is missing"), "{}", r.out);
    assert_eq!(go(&format!("{FULL}{}", side(1))).code, 3);
    // An indication that cannot be read is not there, and a cut drawing is not whole.
    assert_eq!(go(&whole.replace("5/3x0.16", "5/60-40")).code, 2);
    assert_eq!(go(whole.trim_end()).code, 5);
    // Every dimension needs its tolerance, and each line that lacks it is named. A radius has none when 3/ asks nothing of the sagitta.
    for (from, to, line, says) in [
        ("25 mm +0/-0.1 mm", "25 mm", "Not checked part", "diameter: it has no tolerance"),
        ("4 mm +/- 0.1 mm", "4 mm", "Not checked part", "thickness: it has no tolerance"),
        ("0.2 .. 0.4 mm", "0.3 mm", "Not checked part", "chamfer: it has no tolerance"),
        ("surface 1, 3/3(1);", "surface 1, 3/-(1);", "Not checked surface 1", "radius: it has no tolerance"),
        ("surface 2, 3/3(1); l = 546.07 nm", "surface 2, 3/3(1)", "Not checked surface 2", "no nm and no wavelength"),
        ("surface 1, 4/3' A", "surface 1, 4/3'", "Not checked surface 1", "it names no datum"),
    ] {
        let r = go(&whole.replacen(from, to, 1));
        assert_eq!(r.code, 5, "{to}: {}{}", r.out, r.err);
        assert!(r.line(line).contains(says), "{to}: {}", r.out);
    }
    // With its own tolerance the radius needs no sagitta. A datum that is not on the drawing, and a clear aperture as wide as the lens.
    let own = whole.replacen("surface 1, 3/3(1);", "surface 1, 3/-(1);", 1).replacen("surface 1, radius 50 mm", "surface 1, radius 50 mm +/- 0.2 %", 1);
    assert_eq!(go(&own).code, 0, "{}", go(&own).out);
    let r = go(&whole.replacen("surface 1, 4/3' A", "surface 1, 4/3' B", 1));
    assert!(r.code == 3 && r.line("FAIL surface 1").contains("datum B"), "{}{}", r.out, r.err);
    let r = go(&whole.replacen("effective diameter 22 mm", "effective diameter 25 mm", 1));
    assert!(r.code == 3 && r.line("FAIL surface 1").contains("not inside the part"), "{}{}", r.out, r.err);
    // Surface 2 is the datum, so it needs no 4/ of its own.
    let by = whole.replace("datum A edge cylinder", "datum A surface 2").replace("surface 2, 4/3' A\n", "");
    let r = go(&by);
    assert!(r.code == 0 && r.line("PASS surface 2").contains("all 6 indications"), "{}{}", r.out, r.err);
    // A word is no dimension.
    for (from, to) in [("4 mm +/- 0.1 mm", "as agreed"), ("25 mm +0/-0.1 mm", "25"), ("25 mm +0/-0.1 mm", "25 mm +0/-30 mm"), ("25 mm +0/-0.1 mm", "25 mm +/- some"), ("radius 50 mm", "radius to suit"), ("datum A edge cylinder", "datum A")] {
        assert_eq!(go(&whole.replacen(from, to, 1)).code, 2, "{to}");
    }
}

// Thickness 4 mm +/- 0.1 mm is 3.9 .. 4.1, diameter 25 mm +0/-0.1 mm is 24.9 .. 25, radius 50 mm +/- 0.2 % is 49.9 .. 50.1 mm.
#[test]
fn a_dimension_with_a_tolerance_is_held_against_the_inspection() {
    let thick = "part, thickness 4 mm +/- 0.1 mm";
    // A part that is 5 mm too thick had no line of its own, exit code 0, and the note "not asked for on the drawing".
    let form = "surface 1, 3/3(1); l = 546.07 nm";
    let ok = "surface 1,sagitta,2,fringes at 546.07 nm\nsurface 1,irregularity,200,nm\n";
    let r = go("dim", &format!("{form}\n{thick}"), &format!("{ok}part,thickness,9,mm\n"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL part thickness").contains("9 mm against 3.9 .. 4.1 mm") && !r.out.contains("not asked for"), "{}", r.out);
    // A good part, in mm or um, at a limit, and in several places.
    for (n, row) in ["part,thickness,4.02,mm\n", "part,thickness,4020,um\n", "part,thickness,4.1,mm\n", "part,thickness,3.9,mm\n", "part,thickness,0.41,cm\n", "Part,Thickness,3.95,mm\npart,thickness,4.05,mm\n"].iter().enumerate() {
        let r = go(&format!("dim-ok{n}"), &format!("{form}\n{thick}"), &format!("{ok}{row}"));
        assert!(r.code == 0 && r.line("PASS part thickness").contains("against 3.9 .. 4.1 mm"), "{row}: {}{}", r.out, r.err);
    }
    // One place that is out decides, also beside a line that cannot be read.
    assert_eq!(go("dim2", thick, "part,thickness,4,mm\npart,thickness,4.11,mm\n").code, 3);
    assert_eq!(go("dim3", thick, "part,thickness,4.11,mm\npart,thickness,4,\n").code, 3);
    let r = go("dim4", thick, "part,thickness,4.1000001,mm\n");
    assert!(r.code == 3 && r.line("FAIL part thickness").contains("4.1000001 mm"), "{}", r.out);
    // Not measured, measured on something else, without a unit, in a unit that is no length, and no number.
    for (n, row) in ["surface 1,rq,1,nm\n", "surface 1,thickness,4,mm\n", "part,thickness,4,\n", "part,thickness,4,deg\n", "part,thickness,4,furlong\n", "part,thickness,found,mm\n", "part,thickness,4,mm\npart,thickness,4,\n"].iter().enumerate() {
        let r = go(&format!("dim-nc{n}"), thick, row);
        assert!(r.code == 5 && r.out.contains("Not checked part thickness") && !r.out.contains("PASS"), "{row}: {}{}", r.out, r.err);
    }
    // The other dimensions and the other ways to write a tolerance.
    let whole = "part, diameter 25 mm +0/-0.1 mm\npart, chamfer 0.2 .. 0.4 mm\nsurface 1, radius -50 mm +/- 0.2 %\nsurface 1, effective diameter 22 mm +/- 0.1 mm";
    let good = "part,diameter,24.95,mm\npart,chamfer,0.3,mm\nsurface 1,radius,-50.05,mm\nsurface 1,effective diameter,22,mm\n";
    let r = go("dim5", whole, good);
    assert!(r.code == 0 && r.out.matches("PASS ").count() == 4, "{}{}", r.out, r.err);
    for (n, (from, to)) in [("24.95", "25.01"), ("0.3", "0.5"), ("-50.05", "-50.2"), ("-50.05", "49.8"), ("diameter,22", "diameter,21.8")].iter().enumerate() {
        let r = go(&format!("dim6-{n}"), whole, &good.replace(from, to));
        assert_eq!(r.code, 3, "{to}: {}{}", r.out, r.err);
    }
    let r = go("dim7", whole, &good.replace("-50.05", "inf"));
    assert!(r.code == 5 && r.out.contains("Not checked surface 1 radius"), "{}{}", r.out, r.err);
}

// Without a tolerance there is nothing to hold, and the answer says so. A drawing like that stays as good as it was.
#[test]
fn a_dimension_without_a_tolerance_is_named_and_gives_no_pass() {
    let ok = "surface 1,sagitta,2,fringes at 546.07 nm\nsurface 1,irregularity,200,nm\n";
    let drawing = "surface 1, 3/3(1); l = 546.07 nm\nsurface 1, radius 50 mm\npart, thickness 4 mm\nmaterial, glass N-BK7";
    let r = go("loose", drawing, ok);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("so not held").contains("surface 1 radius 50 mm, part thickness 4 mm") && !r.out.contains("PASS part"), "{}", r.out);
    // 3/ limits the sagitta, and so the radius.
    let r = go("loose2", drawing, &format!("{ok}surface 1,radius,50.01,mm\n"));
    assert!(r.code == 0 && !r.out.contains("PASS surface 1 radius"), "{}{}", r.out, r.err);
    let r = go("loose3", drawing, &format!("{ok}part,thickness,9,mm\n"));
    assert!(r.code == 5 && r.line("Not checked part thickness").contains("no tolerance"), "{}{}", r.out, r.err);
    // A dimension that cannot be read is no dimension that holds.
    let r = go("loose4", "part, thickness 4 +/- 0.1", "part,thickness,4,mm\n");
    assert!(r.code == 5 && r.out.contains("Not checked part thickness"), "{}{}", r.out, r.err);
}
