//! Rows 33, 14, 101, 75, 45, 110 and 145 of the job list, through the real program. All numbers are made up, and the expected
//! values were worked out by hand in the comments.

mod common;
use common::{check, one, refused, wavefront, Dir, Run};

/// The result line of one quantity.
fn result<'a>(r: &'a Run, what: &str) -> &'a str {
    r.out.lines().find(|l| ["PASS ", "FAIL ", "Not checked "].iter().any(|w| l.starts_with(w)) && l.contains(what)).unwrap_or_else(|| panic!("no result for {what:?} in:\n{}{}", r.out, r.err))
}

// 2.2 cm = 22 mm; 24000 um = 24 mm; 0.038 kg = 38 g; 0.44 um = 440 nm. Track 31.5 is over 30, and 640 nm is short of 650.
#[test]
fn row_33_the_optical_requirements_of_a_design_are_written_and_checked() {
    let spec = "f number, <= 2.8\nfocal length, 21 .. 23 mm\ntotal track, <= 30 mm\nouter diameter, <= 25 mm\nmass, <= 40 g\nshortest wavelength, <= 450 nm\nlongest wavelength, >= 650 nm\nfield of view, diagonal, >= 90 deg\nmtf, 30 lp/mm, field 0, >= 0.3\n";
    let rows = "f number,,,2.8,\nfocal length,,,2.2,cm\ntotal track,,,31.5,mm\nouter diameter,,,24000,um\nmass,,,0.038,kg\nshortest wavelength,,,0.44,um\nlongest wavelength,,,640,nm\nfield of view diagonal,,,95,deg\nmtf,30 lp/mm,0,0.45,\n";
    let r = check("j33a", spec, rows, &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    for (what, word, shown) in [("F number", "PASS ", "2.8"), ("Focal length", "PASS ", "22 mm"), ("Total track", "FAIL ", "31.5 mm"), ("Outer diameter", "PASS ", "24 mm"), ("Mass", "PASS ", "38 g"), ("Shortest wavelength", "PASS ", "440 nm"), ("Longest wavelength", "FAIL ", "640 nm"), ("Field of view diagonal", "PASS ", "95"), ("MTF", "PASS ", "0.45")] {
        let l = result(&r, what);
        assert!(l.starts_with(word) && l.contains(shown), "{what}: {l}");
    }
    // Missing, no unit, the wrong unit, twice, a point, and not above 0: never a PASS.
    for rows in ["eye relief,,,12,mm\n", "mass,,,38,\n", "mass,,,38,mm\n", "mass,,,38,g\nmass,,,39,g\n", "mass,,0,38,g\n", "mass,,,0,g\n"] {
        let l = one("j33b", "mass, <= 40 g", rows);
        assert!(l.starts_with("Not checked "), "{rows}: {l}");
    }
    assert!(refused("j33c", "mass, <= 1 lb").contains("g or kg"));
    assert!(refused("j33d", "f number, <= 2.8 mm").contains("plain number"));
    // A focal length without a limit still only states the focal length.
    let r = check("j33e", "focal length, 22 mm\neye relief, >= 10 mm\n", "eye relief,,,12,mm\n", &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

// Contrast 200/1 = 200, 150/1 = 150, 120/2 = 60: the worst is 60 at C. Ghost 0.6/200 = 0.3 %, 1.2/200 = 0.6 %.
// Stray light 0.02 as a fraction is 2 %.
#[test]
fn row_14_contrast_ghost_and_stray_light_against_the_spec() {
    let spec = "contrast ratio, whole field, >= 100, 3 points";
    let rows = "white luminance,,A,200,cd/m2\nblack luminance,,A,1,cd/m2\nwhite luminance,,B,150,nits\nblack luminance,,B,1,cd/m2\nwhite luminance,,C,120,cd/m2\nblack luminance,,C,2,cd/m2\n";
    let l = one("j14a", spec, rows);
    assert!(l.starts_with("FAIL ") && l.contains("worst 60 at C of 3 measured points"), "{l}");
    let good = rows.replace("black luminance,,C,2", "black luminance,,C,1");
    let l = one("j14b", spec, &good);
    assert!(l.starts_with("PASS ") && l.contains("worst 120 at C"), "{l}");
    // A black that was not measured, a black of 0, and a point short.
    for rows in [good.replace("black luminance,,C,1,cd/m2\n", ""), good.replace("black luminance,,C,1,", "black luminance,,C,0,"), good.replace("white luminance,,C,120,cd/m2\nblack luminance,,C,1,cd/m2\n", "")] {
        let l = one("j14c", spec, &rows);
        assert!(l.starts_with("Not checked "), "{l}");
    }
    let ghost = "ghost level, field 0, <= 0.5 %";
    let l = one("j14d", ghost, "ghost luminance,,0,0.6,cd/m2\nimage luminance,,0,200,cd/m2\n");
    assert!(l.starts_with("PASS ") && l.contains("0.3 %"), "{l}");
    let l = one("j14e", ghost, "ghost luminance,,0,1.2,cd/m2\nimage luminance,,0,200,cd/m2\n");
    assert!(l.starts_with("FAIL ") && l.contains("0.6 %"), "{l}");
    for rows in ["ghost level,,0,0,%\n", "ghost level,,0,0.3,\n", "eye relief,,,12,mm\n"] {
        let l = one("j14f", ghost, rows);
        assert!(l.starts_with("Not checked "), "{rows}: {l}");
    }
    let l = one("j14g", "stray light, field 0, <= 1 %", "stray light,,0,0.02,fraction\n");
    assert!(l.starts_with("FAIL ") && l.contains("2.0 %"), "{l}");
    assert!(refused("j14h", "ghost level, field 0, >= 0.5 %").contains("is <="));
}

// Lens less sensor, by size: 0 - 0 = 0, 16 - 14 = 2, 27 - 33 = 6 deg. 600 arcmin = 10 deg.
#[test]
fn row_101_chief_ray_angle_match_and_pixel_crosstalk() {
    let spec = "chief ray angle mismatch, whole field, <= 5 deg, 3 points";
    let rows = "lens chief ray angle,,0,0,deg\nsensor chief ray angle,,0,0,deg\nlens chief ray angle,,0.5,16,deg\nsensor chief ray angle,,0.5,14,deg\nlens chief ray angle,,1.0,27,deg\nsensor chief ray angle,,1.0,33,deg\n";
    let l = one("j101a", spec, rows);
    assert!(l.starts_with("FAIL ") && l.contains("worst 6 deg at field 1 of 3 measured points"), "{l}");
    let good = rows.replace("1.0,33,deg", "1.0,30,deg");
    let l = one("j101b", spec, &good);
    assert!(l.starts_with("PASS ") && l.contains("worst 3 deg"), "{l}");
    for rows in [good.replace("sensor chief ray angle,,1.0,30,deg\n", ""), good.replace("1.0,30,deg", "1.0,30,"), good.replace("1.0,30,deg", "1.0,300,deg"), good.replace("sensor", "other")] {
        let l = one("j101c", spec, &rows);
        assert!(l.starts_with("Not checked "), "{l}");
    }
    let l = one("j101d", "chief ray angle mismatch, field 1.0, <= 9 deg", "lens chief ray angle,,1.0,600,arcmin\nsensor chief ray angle,,1.0,0,deg\n");
    assert!(l.starts_with("FAIL ") && l.contains("10 deg"), "{l}");
    let l = one("j101e", "pixel crosstalk, field 1.0, <= 8 %", "pixel crosstalk,,1.0,6.5,%\n");
    assert!(l.starts_with("PASS ") && l.contains("6.5 %"), "{l}");
    let l = one("j101f", "pixel crosstalk, field 1.0, <= 8 %", "pixel crosstalk,,1.0,0.12,ratio\n");
    assert!(l.starts_with("FAIL ") && l.contains("12.0 %"), "{l}");
}

// 0.013 as a ratio is 1.3 %. 0.25 waves = 90 deg. -30 deg = -0.0833 waves, whose size is over 0.05.
#[test]
fn row_75_diattenuation_and_retardance_per_surface_or_system() {
    let spec = "diattenuation, each surface, <= 2 %, 3 surfaces";
    let rows = "diattenuation,,S1,0.5,%\ndiattenuation,,S2,0.013,ratio\ndiattenuation,,S3,2.4,%\ndiattenuation,,system,3.9,%\n";
    let l = one("j75a", spec, rows);
    assert!(l.starts_with("FAIL ") && l.contains("worst 2.4 % at S3 of 3 measured points"), "{l}");
    let l = one("j75b", "diattenuation, system, <= 5 %", rows);
    assert!(l.starts_with("PASS ") && l.contains("3.9 %"), "{l}");
    let l = one("j75c", spec, "diattenuation,,S1,0.5,%\ndiattenuation,,S2,0.6,%\ndiattenuation,,system,0.9,%\n");
    assert!(l.starts_with("Not checked "), "a surface is missing: {l}");
    let l = one("j75d", "retardance, surface S2, 89 .. 91 deg", "retardance,,S2,0.25,waves\n");
    assert!(l.starts_with("PASS ") && l.contains("90 deg"), "{l}");
    let l = one("j75e", "retardance, surface S2, <= 0.05 waves", "retardance,,S2,-30,deg\n");
    assert!(l.starts_with("FAIL ") && l.contains("0.0833 waves"), "{l}");
    for rows in ["retardance,,S2,140,nm\n", "retardance,,S2,90,\n", "retardance,,S1,90,deg\n", "eye relief,,,12,mm\n"] {
        let l = one("j75f", "retardance, surface S2, 89 .. 91 deg", rows);
        assert!(l.starts_with("Not checked "), "{rows}: {l}");
    }
    // Two wavelengths: the one the spec names is used; without a name neither is.
    let d = Dir::new("j75g");
    let m = d.file("m.csv", "quantity,frequency,field,value,unit,wavelength\nretardance,,S1,2,deg,550 nm\nretardance,,S1,5,deg,450 nm\n");
    let s = d.file("s.csv", "retardance, surface S1, 550 nm, <= 3 deg\n");
    let r = wavefront(&["check", &s, &m]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let s = d.file("s2.csv", "retardance, surface S1, <= 9 deg\n");
    let r = wavefront(&["check", &s, &m]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
}

// Sizes: S1 0.0015, S2 0.0025, S3 0.5 um = 0.0005 mm; the sum is 0.0005.
#[test]
fn row_45_seidel_aberrations_per_surface_and_their_sum() {
    let spec = "seidel spherical, each surface, <= 0.002 mm, 3 surfaces";
    let rows = "seidel spherical,,S1,0.0015,mm\nseidel spherical,,S2,-0.0025,mm\nseidel spherical,,S3,0.5,um\nseidel spherical,,SUM,-0.0005,mm\n";
    let l = one("j45a", spec, rows);
    assert!(l.starts_with("FAIL ") && l.contains("worst 0.0025 mm at S2 of 3 measured points") && l.contains("size compared"), "{l}");
    let l = one("j45b", "seidel spherical, sum, <= 0.001 mm", rows);
    assert!(l.starts_with("PASS ") && l.contains("0.0005 mm"), "{l}");
    let l = one("j45c", "seidel coma, surface S1, -0.1 .. 0.2 waves", "seidel coma,,S1,0.15,waves\n");
    assert!(l.starts_with("PASS ") && l.contains("0.15 waves"), "{l}");
    for (spec, rows) in [("seidel coma, surface S1, <= 0.2 waves", "seidel coma,,S1,0.15,mm\n"), ("seidel coma, surface S1, <= 0.2", "seidel coma,,S1,0.15,waves\n"), ("seidel coma, surface S2, <= 0.2", "seidel coma,,S1,0.15,\n"), ("seidel coma, each surface, <= 0.2, 2 surfaces", "seidel coma,,S1,0.15,\nseidel coma,,SUM,0.15,\n")] {
        let l = one("j45d", spec, rows);
        assert!(l.starts_with("Not checked "), "{spec}: {l}");
    }
    assert!(refused("j45e", "seidel distortion, surface S1, >= 0.1").contains("its size"));
    assert!(refused("j45f", "seidel distortion, each surface, <= 0.1").contains("number of surfaces"));
}

// 600 cd/m2 for 4 lm is 150 nit/lm. 1000 / 4 = 250 and 700 / 4 = 175.
#[test]
fn row_110_waveguide_efficiency_in_nits_per_lumen() {
    let spec = "waveguide efficiency, field 0, >= 200 nit/lm";
    let l = one("j110a", spec, "waveguide efficiency,,0,250,nit/lm\n");
    assert!(l.starts_with("PASS ") && l.contains("250 nit/lm"), "{l}");
    let l = one("j110b", spec, "luminance,,0,600,cd/m2\ninput flux,,,4,lm\n");
    assert!(l.starts_with("FAIL ") && l.contains("150 nit/lm"), "{l}");
    let l = one("j110c", "waveguide efficiency, whole field, >= 200 nit/lm, 2 points", "luminance,,A,1000,cd/m2\nluminance,,B,700,cd/m2\ninput flux,,,4,lm\n");
    assert!(l.starts_with("FAIL ") && l.contains("worst 175 nit/lm at B of 2 measured points"), "{l}");
    for rows in ["luminance,,0,600,cd/m2\n", "luminance,,0,600,cd/m2\ninput flux,,,0,lm\n", "luminance,,0,600,cd/m2\ninput flux,,,4,cd\n", "luminance,,0,600,lux\ninput flux,,,4,lm\n", "waveguide efficiency,,0,250,nit\n", "waveguide efficiency,,0,250,nit/lm\ninput flux,,,4,lm\n"] {
        let l = one("j110d", spec, rows);
        assert!(l.starts_with("Not checked "), "{rows}: {l}");
    }
}

// Two plan lines, both passed after the line's date: GO. One fail, one test not run, or a cut file: NO GO.
#[test]
fn row_145_a_prototype_test_plan_and_its_results_end_in_go_or_no_go() {
    let d = Dir::new("j145");
    let plan = d.file("plan.csv", "id,requirement,date\nT1,Eyebox 10 mm,2026-12-01\nT2,Drop from 1 m,2026-12-01\n");
    let good = "id,result,date,test\nT1,pass,2026-12-05,bench-1\nT2,pass,2026-12-06,drop-1\n";
    let res = d.file("good.csv", good);
    let r = wavefront(&["trace", &plan, &res, "spec lines 2, results 2"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.lines().any(|l| l.starts_with("GO decision:")), "{}", r.out);
    for (name, text, code) in [("fail.csv", good.replace("T2,pass", "T2,fail"), 3), ("skip.csv", good.replace("T2,pass", "T2,skipped"), 5), ("cut.csv", good.trim_end().to_string(), 5)] {
        let res = d.file(name, &text);
        let rows = if name == "cut.csv" { "spec lines 2, results 1" } else { "spec lines 2, results 2" };
        let r = wavefront(&["trace", &plan, &res, rows]);
        assert_eq!(r.code, code, "{name}: {}{}", r.out, r.err);
        assert!(r.out.lines().any(|l| l.starts_with("NO GO decision:")), "{name}: {}", r.out);
    }
}

// The lab writes the field normalized, the design tool in degrees: FAIL. mm and um are one kind of unit.
#[test]
fn row_148_units_wavelength_and_field_convention_across_files() {
    let d = Dir::new("j148");
    let head = "quantity,frequency,field,value,unit,wavelength\n";
    let lab = d.file("lab.csv", &format!("{head}mtf,30 lp/mm,0.7,0.41,,550 nm\nspot x,,0.7,3,um,550 nm\n"));
    let same = d.file("same.csv", &format!("{head}mtf,12 lp/mm,0,80,%,550 nm\nspot x,,0,0.003,mm,550 nm\n"));
    let r = wavefront(&["conventions", &lab, &same]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS mtf").contains("field point plain number"), "{}", r.out);
    let other = d.file("other.csv", &format!("{head}mtf,10 cycles/degree,15 deg,0.4,,550 nm\nspot x,,0.7,3,um,633 nm\n"));
    let r = wavefront(&["conventions", &lab, &other]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let m = r.line("FAIL mtf");
    assert!(m.contains("field point differs") && m.contains("frequency differs"), "{m}");
    assert!(r.line("FAIL spot x").contains("wavelength differs"), "{}", r.out);
    // A unit and a wavelength that are missing, and a spec beside a file.
    let bare = d.file("bare.csv", &format!("{head}spot x,,0.7,3,,\n"));
    let r = wavefront(&["conventions", &lab, &bare]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked spot x").contains("unit is given"), "{}", r.out);
    let spec = d.file("spec.csv", "mtf, 30 lp/mm, field 15 deg, >= 0.3\n");
    let r = wavefront(&["conventions", &spec, &lab]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let alone = d.file("alone.csv", "quantity,value,unit\neye relief,12,mm\n");
    assert_eq!(wavefront(&["conventions", &lab, &alone]).code, 5);
    assert_eq!(wavefront(&["conventions", &lab]).code, 2);
    let twice = d.file("twice.csv", "quantity,value,value,unit\neye relief,12,13,mm\n");
    let r = wavefront(&["conventions", &lab, &twice]);
    assert!(r.code == 2 && r.err.contains("twice"), "{}{}", r.out, r.err);
}

// Surfaces 1 and 2 are curved (2 radius lines); 1 and 2 have a space after them (2 thickness lines); the one element has
// tilt, decenter, index and wedge: 8 lines.
#[test]
fn row_54_the_tolerance_list_of_a_lens() {
    let d = Dir::new("j54");
    let design = d.file("design.csv", "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,-50,2,air\n3,inf,10,air\n");
    let all = "radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, decenter 30 um, index 0.001, wedge 1 arcmin";
    let r = wavefront(&["tolerances", &design, all]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let want = "item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n1,1,radius,50,mm,0.2,%\n1,1,thickness,4,mm,0.05,mm\nE1,1-2,tilt,0,arcmin,2,arcmin\nE1,1-2,decenter,0,mm,30,um\nE1,1-2,index,N-BK7,,0.001,\nE1,1-2,wedge,0,arcmin,1,arcmin\n2,2,radius,-50,mm,0.2,%\n2,2,thickness,2,mm,0.05,mm\n";
    assert_eq!(r.out, want);
    let to = d.0.join("list.csv").to_string_lossy().into_owned();
    let own = format!("{}, surface 2 thickness 0.02 mm", all.replace("wedge 1 arcmin", "wedge none"));
    let r = wavefront(&["tolerances", &design, &own, "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("7 tolerances written"), "{}", r.out);
    let text = std::fs::read_to_string(&to).unwrap();
    assert!(text.contains("2,2,thickness,2,mm,0.02,mm\n") && !text.contains("wedge"), "{text}");
    // The file is there now and is not written over.
    let r = wavefront(&["tolerances", &design, all, "--to", &to]);
    assert_eq!(r.code, 2, "{}", r.out);
    assert_eq!(std::fs::read_to_string(&to).unwrap(), text);
    // A kind left out, a wrong unit, a line that is not there, and a cut design.
    for line in [all.replace(", wedge 1 arcmin", ""), all.replace("tilt 2 arcmin", "tilt 2 mm"), format!("{all}, surface 3 radius 1 %")] {
        assert_eq!(wavefront(&["tolerances", &design, &line]).code, 2, "{line}");
    }
    let cut = d.file("cut.csv", "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,-50,2,air");
    let r = wavefront(&["tolerances", &cut, all]);
    assert!(r.code == 5 && r.out.is_empty(), "{}{}", r.out, r.err);
}

// The table is D = -4 % x field, so a panel point at radius r shows the picture at r (1 - 0.04 r). Panel 200 x 200 px, field
// 1.0 at 150 px. Node (0, 0): r = 141.421 / 150 = 0.942809, source 100 - 100 x (1 - 0.0377124) = 3.771236. Node (200, 100):
// r = 2/3, source 100 + 100 x (1 - 0.0266667) = 197.333333. A 3 x 3 grid is off by 0.942809 px between its nodes (worked out
// in Python), a 21 x 21 grid by about 0.01 px.
const LENS: &str = "quantity,frequency,field,value,unit\ndistortion,,0.25,-1,%\ndistortion,,0.5,-2,%\ndistortion,,1.0,-4,%\n";
const PANEL: &str = "field is height, field by panel, panel 200 x 200 px, full field 150 px, max error <= 0.5 px";

#[test]
fn row_106_a_distortion_correction_map_is_computed_and_checked() {
    let d = Dir::new("j106");
    let lens = d.file("d.csv", LENS);
    let r = wavefront(&["warp", &lens, &format!("{PANEL}, grid 3 x 3")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL max error").contains("0.942809 px"), "{}", r.out);
    let to = d.0.join("map.csv").to_string_lossy().into_owned();
    let r = wavefront(&["warp", &lens, &format!("{PANEL}, grid 21 x 21"), "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let map = std::fs::read_to_string(&to).unwrap();
    assert!(map.starts_with("x_px,y_px,source_x_px,source_y_px\n0,0,3.771236,3.771236\n"), "{}", &map[..80]);
    assert!(map.contains("\n200,100,197.333333,100\n"));
    assert_eq!(map.lines().count(), 1 + 21 * 21);
    // The map that is there is not written over.
    assert_eq!(wavefront(&["warp", &lens, &format!("{PANEL}, grid 21 x 21"), "--to", &to]).code, 2);
    // A map that does not pass is not written.
    let no = d.0.join("no.csv");
    let r = wavefront(&["warp", &lens, &format!("{PANEL}, grid 3 x 3"), "--to", &no.to_string_lossy()]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(!no.exists() && r.out.contains("No map was written"), "{}", r.out);
    // What the field is has to be written, and an angle is not read as a height.
    for line in [PANEL.replace("field is height, ", ""), PANEL.replace("field is height", "field is angle")] {
        assert_eq!(wavefront(&["warp", &lens, &format!("{line}, grid 21 x 21")]).code, 2, "{line}");
    }
    assert_eq!(std::fs::read_to_string(&to).unwrap(), map);
    // Field 1.0 at 100 px: the corners are at 1.414, beyond the table.
    let short = "field is height, field by panel, panel 200 x 200 px, full field 100 px, grid 21 x 21, max error <= 0.5 px";
    assert_eq!(wavefront(&["warp", &lens, short]).code, 5);
    assert_eq!(wavefront(&["warp", &lens, &format!("{short}, inside field only")]).code, 0);
    // Which radius the field is, is never guessed; a table that is too short, has no unit or is cut gives no map.
    assert_eq!(wavefront(&["warp", &lens, "field is height, panel 200 x 200 px, full field 150 px, grid 3 x 3, max error <= 1 px"]).code, 2);
    let all = format!("{PANEL}, grid 21 x 21");
    // The value stands last here, so a file without its line end may be cut inside it.
    let turned = "quantity,frequency,field,unit,value\ndistortion,,0.25,%,-1\ndistortion,,0.5,%,-2\ndistortion,,1.0,%,-4";
    for (name, text, code) in [("two.csv", LENS.replace("distortion,,0.25,-1,%\n", ""), 2), ("bare.csv", LENS.replace("-4,%", "-4,"), 2), ("cut.csv", turned.to_string(), 5)] {
        let f = d.file(name, &text);
        let r = wavefront(&["warp", &f, &all]);
        assert_eq!(r.code, code, "{name}: {}{}", r.out, r.err);
    }
}

// D = -5 %, -4 % and -3 % x field at 460, 530 and 620 nm. At the corner (r squared = 8/9) 460 and 620 nm stand
// 0.02 x 8/9 x 150 = 2.666667 px apart without the maps. Node (0, 0): 100 - 100 x (1 - 0.05 x 0.942809) = 4.714045 and
// 100 - 100 x (1 - 0.03 x 0.942809) = 2.828427.
#[test]
fn row_107_a_lateral_colour_correction_map_for_each_channel() {
    let d = Dir::new("j107");
    let mut rows = String::from("quantity,frequency,field,value,unit,wavelength\n");
    for (wave, k) in [(460, 5.0), (530, 4.0), (620, 3.0)] {
        for f in [0.25, 0.5, 1.0] {
            rows.push_str(&format!("distortion,,{f},{},%,{wave} nm\n", -k * f));
        }
    }
    let lens = d.file("d.csv", &rows);
    let to = d.0.join("map.csv").to_string_lossy().into_owned();
    let line = format!("{PANEL}, grid 21 x 21, colour fringe <= 0.1 px");
    let r = wavefront(&["warp", &lens, &line, "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS color fringe").contains("px against <= 0.1 px"), "{}", r.out);
    assert!(r.line("Color fringe without the maps").contains("2.666667 px"), "{}", r.out);
    for wave in ["460", "530", "620"] {
        r.line(&format!("PASS max error at {wave} nm"));
    }
    let map = std::fs::read_to_string(&to).unwrap();
    assert!(map.starts_with("x_px,y_px,source_x_px_460,source_y_px_460,source_x_px_530,source_y_px_530,source_x_px_620,source_y_px_620\n0,0,4.714045,4.714045,3.771236,3.771236,2.828427,2.828427\n"), "{map}");
    // A 3 x 3 grid leaves the colours apart between its nodes; one channel alone has no fringe to limit.
    let r = wavefront(&["warp", &lens, &format!("{PANEL}, grid 3 x 3, colour fringe <= 0.1 px")]);
    assert_eq!(r.code, 3, "{}", r.out);
    r.line("FAIL color fringe");
    let one = d.file("one.csv", LENS);
    assert_eq!(wavefront(&["warp", &one, &line]).code, 2);
}

// A spec in mm or at 550 nm does not agree with data in deg or at 633 nm, and a lens line is not compared at all.
#[test]
fn row_148_a_spec_line_is_compared_or_not_checked() {
    let d = Dir::new("j148b");
    let head = "quantity,frequency,field,value,unit,wavelength\n";
    for (name, spec, row, code) in [
        ("mm", "total track, <= 30 mm\n", "total track,,,20,deg,\n", 3),
        ("nm", "retardance, surface S1, 550 nm, <= 3 deg\n", "retardance,,S1,2,deg,633 nm\n", 3),
        ("waves", "wavefront error, rms, field 0, <= 0.07 waves at 550 nm\n", "wavefront error rms,,0,0.05,waves at 633 nm,\n", 3),
        ("same", "retardance, surface S1, 550 nm, <= 3 deg\n", "retardance,,S1,0.001,waves,550 nm\n", 0),
        ("lens", "encircled energy, radius 10 um, field 0, 550 nm, >= 80 %\n", "encircled energy,,0,85,%,633 nm\n", 5),
    ] {
        let s = d.file(&format!("{name}-spec.csv"), spec);
        let m = d.file(&format!("{name}.csv"), &format!("{head}{row}"));
        let r = wavefront(&["conventions", &s, &m]);
        assert_eq!(r.code, code, "{name}: {}{}", r.out, r.err);
    }
}

// TOT is no surface, so two surfaces and a total are not three; a name that is not known is not counted either.
#[test]
fn row_45_a_total_row_is_never_counted_as_a_surface() {
    let spec = "seidel spherical, each surface, <= 0.002 mm, 3 surfaces";
    for third in ["TOT", "IMA", "SUMME"] {
        let rows = format!("seidel spherical,,S1,0.001,mm\nseidel spherical,,S2,0.001,mm\nseidel spherical,,{third},0.001,mm\n");
        let l = one("j45g", spec, &rows);
        assert!(l.starts_with("Not checked "), "{third}: {l}");
    }
}

// T-1 fails; T-2 passes later. The line stays a FAIL until T-1 itself passes on a later day.
#[test]
fn row_145_a_pass_of_another_test_does_not_answer_a_fail() {
    let d = Dir::new("j145b");
    let plan = d.file("plan.csv", "id,requirement,date\nT1,Eyebox 10 mm,2026-12-01\n");
    let bad = d.file("bad.csv", "id,result,date,test\nT1,fail,2026-12-05,T-1\nT1,pass,2026-12-06,T-2\n");
    let r = wavefront(&["trace", &plan, &bad, "spec lines 1, results 2"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL T1").contains("test T-1 failed on 2026-12-05"), "{}", r.out);
    let fixed = d.file("fixed.csv", "id,result,date,test\nT1,fail,2026-12-05,T-1\nT1,pass,2026-12-06,T-1\n");
    assert_eq!(wavefront(&["trace", &plan, &fixed, "spec lines 1, results 2"]).code, 0);
}

// Revised on 10 December, after T-1 failed: a pass of T-2 on the revised line clears it, and so it does a fail with no test.
#[test]
fn row_145_a_revised_line_or_the_same_test_clears_a_fail() {
    let d = Dir::new("j145c");
    let plan = d.file("plan.csv", "id,requirement,date\nT1,Eyebox 12 mm,2026-12-10\n");
    for (name, test) in [("named.csv", "T-1"), ("blank.csv", "")] {
        let f = d.file(name, &format!("id,result,date,test\nT1,fail,2026-12-05,{test}\nT1,pass,2026-12-11,T-2\n"));
        let r = wavefront(&["trace", &plan, &f, "spec lines 1, results 2"]);
        assert_eq!(r.code, 0, "{name}: {}{}", r.out, r.err);
    }
    // Failed after the revision: only the same test answers it.
    let f = d.file("after.csv", "id,result,date,test\nT1,fail,2026-12-11,T-1\nT1,pass,2026-12-12,T-2\n");
    assert_eq!(wavefront(&["trace", &plan, &f, "spec lines 1, results 2"]).code, 3);
}

#[test]
fn row_45_surfaces_named_m1_and_l1_are_counted() {
    let spec = "seidel spherical, each surface, <= 0.002 mm, 2 surfaces";
    let l = one("j45h", spec, "seidel spherical,,M1,0.001,mm\nseidel spherical,,L1,0.001,mm\n");
    assert!(l.starts_with("PASS "), "{l}");
    let l = one("j45i", spec, "seidel spherical,,M1,0.001,mm\nseidel spherical,,TOT1,0.001,mm\n");
    assert!(l.starts_with("Not checked "), "{l}");
}

#[test]
fn row_106_the_way_from_a_field_angle_to_a_height_names_the_half_angle() {
    // By hand, 60 deg of full field of view, field 0.5: the ray is 15 deg off the axis and the edge 30 deg, so the height is
    // tan 15 / tan 30 = 0.267949 / 0.577350 = 0.464. With the full angle it read tan 30 / tan 60 = 0.333.
    let d = Dir::new("j106a");
    let lens = d.file("d.csv", LENS);
    let r = wavefront(&["warp", &lens, &format!("{}, grid 21 x 21", PANEL.replace("field is height", "field is angle"))]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("tan(field x half angle) / tan(half angle)") && !r.err.contains("tan(full angle)"), "{}", r.err);
}

#[test]
fn row_106_the_map_says_where_its_pixel_coordinates_begin() {
    // By hand: 200 pixels from edge to edge are 0 .. 200 with the middle at 100. Counted by pixel middles they are 0 .. 199 with the
    // middle at 99.5, which is half a pixel off: the whole of the limit of 0.5 px.
    let d = Dir::new("j106b");
    let lens = d.file("d.csv", LENS);
    let r = wavefront(&["warp", &lens, &format!("{PANEL}, grid 21 x 21")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Note: Coordinates count from the outer edge").contains("i + 0.5"), "{}", r.out);
    assert!(wavefront(&["warp", "--help"]).out.contains("0 is the outer edge of the first pixel"));
}

// A table with a row every 0.05 of the field, -4 % x field, and a zone at field 0.65 that reads -8 %: at 0.65 x 150 = 97.5 px the zone is
// 97.5 x (0.08 - 0.026) = 5.265 px from the straight line. Without the rows 0.55 .. 0.75 the line went over the zone, the map was written and
// the largest error read as about 0.01 px.
#[test]
fn a_distortion_table_that_lost_its_middle_rows_gives_no_map() {
    let d = Dir::new("j106c");
    let table = |lost: bool| {
        let mut s = String::from("quantity,frequency,field,value,unit\n");
        for i in (1..=20).filter(|i| !(lost && (11..=15).contains(i))) {
            let f = f64::from(i) * 0.05;
            s.push_str(&format!("distortion,,{f:.2},{:.2},%\n", -4. * f));
        }
        s
    };
    let line = format!("{PANEL}, grid 21 x 21");
    let whole = d.file("whole.csv", &table(false));
    let r = wavefront(&["warp", &whole, &line]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let lost = d.file("lost.csv", &table(true));
    let to = d.0.join("map.csv");
    let r = wavefront(&["warp", &lost, &line, "--to", &to.to_string_lossy()]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("no row between field 0.5 and 0.8, where the table has one every 0.05") && !to.exists(), "{}", r.err);
}

// One file writes the distortion of one lens as -1.2 (percent) and the other as -0.012 (a ratio), both without a unit: they differ by 100, and
// the answer was "the same in 2 files". An f number has no unit by nature.
#[test]
fn a_unit_that_no_file_gives_is_not_the_same_unit() {
    let d = Dir::new("j148c");
    let head = "quantity,frequency,field,value,unit\n";
    let run = |a: &str, b: &str| {
        let (a, b) = (d.file("a.csv", &format!("{head}{a}")), d.file("b.csv", &format!("{head}{b}")));
        wavefront(&["conventions", &a, &b])
    };
    let r = run("distortion,,1.0,-1.2,\n", "distortion,,1.0,-0.012,\n");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked distortion").contains("unit is missing in every file"), "{}", r.out);
    // With their units they agree, and a quantity without a unit is still compared.
    assert_eq!(run("distortion,,1.0,-1.2,%\n", "distortion,,1.0,-0.012,ratio\n").code, 0);
    assert_eq!(run("f number,,,2.8,\n", "f number,,,4,\n").code, 0);
}
