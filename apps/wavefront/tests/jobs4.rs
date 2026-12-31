//! Rows of the job list that need real rays, through the real program. The expected values were worked by hand (in the comments) or
//! with a second tracer in Python that finds each surface by Newton steps and shares no code with the Rust.

mod common;
use common::{wavefront, Dir};

const INDEX: &str = "glass,wavelength_nm,index\nN-BK7,587.6,1.5168\n";
const SINGLET: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,6\n2,-50,46,air,6\n";

// Sag of R 50 at 6 mm: 50 - sqrt(2500 - 36) = 0.361306. Gap at the edge 4 - 2 x 0.361306 = 3.277 mm; with R -48 on the second
// surface, 48 - sqrt(2304 - 36) = 0.376476, the gap is 3.262 mm. A thickness of 0.5 mm gives -0.223 mm: the surfaces cross.
#[test]
fn row_36_a_prescription_is_entered_checked_changed_and_written() {
    let d = Dir::new("j36");
    let to = d.0.join("lens.csv").to_string_lossy().into_owned();
    let r = wavefront(&["prescription", "new,", "add 1 radius 50 mm thickness 4 mm glass n-bk7 semi diameter 6 mm, add 2 radius -50 mm thickness 4.6 cm glass air semi diameter 6mm", "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1").contains("Gap to the next surface 3.277 mm at 6 mm"), "{}", r.out);
    let text = std::fs::read_to_string(&to).unwrap();
    assert_eq!(text, "surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n1,50,4,N-BK7,6,0\n2,-50,46,AIR,6,0\n");
    // The written file is read again, changed, and never written over.
    let r = wavefront(&["prescription", &to, "set 2 radius -48 mm"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS surface 1").contains("3.262 mm"), "{}", r.out);
    assert_eq!(wavefront(&["prescription", &to, "set 2 radius -48 mm", "--to", &to]).code, 2);
    assert_eq!(std::fs::read_to_string(&to).unwrap(), text);
    let r = wavefront(&["prescription", &to, "add 1a after 1 radius inf thickness 1 mm glass air semi diameter 6 mm, remove 1a, set 1 thickness 0.5 mm"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL surface 1").contains("crosses the next surface, gap -0.223 mm"), "{}", r.out);
    // Glass of -4 mm cannot be made; after a mirror the way is negative.
    let r = wavefront(&["prescription", &to, "set 1 thickness -4 mm"]);
    assert!(r.code == 3 && r.line("FAIL surface 1").contains("against the light"), "{}{}", r.out, r.err);
    assert_eq!(wavefront(&["prescription", &to, "set 1 glass mirror thickness -4 mm radius inf, set 2 radius inf"]).code, 0);
    // A hyperboloid (R 1, conic -101) against a paraboloid (R 8), 0.02 mm apart in the middle. Sags at 0.5 mm 0.0410 and 0.0156, at 6 mm 0.5901 and
    // 2.25: the gap is 1.680 mm at the edge and 0.02 + 0.0156 - 0.0410 = -0.005 mm at 0.5 mm.
    let r = wavefront(&["prescription", &to, "set 1 radius 1 mm conic -101 thickness 0.02 mm, set 2 radius 8 mm conic -1"]);
    assert!(r.code == 3 && r.line("FAIL surface 1").contains("crosses the next surface"), "{}{}", r.out, r.err);
    // A sphere of 5 mm radius has no point 6 mm from the axis.
    let r = wavefront(&["prescription", &to, "set 1 radius 5 mm"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL surface 1").contains("ends before"), "{}", r.out);
    for wrong in ["set 9 radius 5 mm", "set 1 radius 5", "set 1 radius 0 mm", "add 3 radius 5 mm", "add 1 radius 5 mm", "turn 1"] {
        assert_eq!(wavefront(&["prescription", &to, wrong]).code, 2, "{wrong}");
    }
}

// Concave mirror R -200, beam 50, parallel light, image at 100 mm. By hand for the edge ray, h = 25: sin a = 25 / 200, it crosses the
// axis 100 (1 / cos a - 1) = 0.790569 mm before the paraxial focus at the angle 2a, so it lands 0.790569 x tan 2a = 0.202407 mm out.
// A paraboloid (conic -1) brings every ray to one point.
#[test]
fn row_37_rays_through_a_prescription_and_the_spot() {
    let d = Dir::new("j37");
    let n = d.file("index.csv", INDEX);
    let head = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n";
    let sphere = d.file("sphere.csv", &format!("{head}1,-200,-100,mirror,30,0\n"));
    let light = "wavelength 587.6 nm, beam 50 mm, field 0 deg, focus as drawn";
    let r = wavefront(&["rays", &sphere, &n, light]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("Spot field 0 deg");
    assert!(l.contains("rms radius 100.574 um") && l.contains("farthest ray 202.407 um"), "{l}");
    let parabola = d.file("parabola.csv", &format!("{head}1,-200,-100,mirror,30,-1\n"));
    let r = wavefront(&["rays", &parabola, &n, &format!("{light}, spot radius <= 0.001 um")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Spot field 0 deg").contains("rms radius 0.000 um"), "{}", r.out);

    // A biconvex singlet on the axis and 5 deg off it; numbers from the second tracer. f = 49.043 and back focus 47.706 mm are
    // the thick lens formulas; Airy 1.22 x 0.5876 um x 49.043 / 10 = 3.516 um.
    let lens = d.file("lens.csv", SINGLET);
    let light = "wavelength 587.6 nm, beam 10 mm, field 0 deg, field 5 deg, focus best";
    let r = wavefront(&["rays", &lens, &n, &format!("{light}, spot rms <= 25 um")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("focal length 49.043 mm, back focus 47.706 mm"), "{}", r.out);
    assert!(r.out.contains("Image plane 46.943 mm") && r.out.contains("Airy radius on the axis 3.516 um"), "{}", r.out);
    assert!(r.line("PASS spot rms field 0 deg").contains("21.593 um"), "{}", r.out);
    assert!(r.line("FAIL spot rms field 5 deg").contains("32.816 um"), "{}", r.out);
    assert!(r.line("Spot field 5 deg").contains("centroid at y 4.250 mm"), "{}", r.out);
    // The drawing: three fields of glass, rays and the image plane, in a new file only.
    let svg = d.0.join("drawing.svg").to_string_lossy().into_owned();
    let r = wavefront(&["rays", &lens, &n, light, "--to", &svg]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("nothing was judged"), "{}", r.out);
    let drawn = std::fs::read_to_string(&svg).unwrap();
    assert!(drawn.starts_with("<svg") && drawn.contains("<polygon") && drawn.contains("field 5 deg") && !drawn.contains("NaN"), "{drawn}");
    assert_eq!(wavefront(&["rays", &lens, &n, light, "--to", &svg]).code, 2, "never written over");
    // At the paraxial focus 41 rays across give 41.380 um and 21 give 42.065 um: 41.7 lies between.
    let near = "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, spot rms <= 41.7 um";
    let r = wavefront(&["rays", &lens, &n, near]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked spot rms").contains("too close to call"), "{}", r.out);
    // Rays outside an aperture are no silent loss.
    let small = d.file("small.csv", &SINGLET.replace("air,6", "air,4"));
    let r = wavefront(&["rays", &small, &n, &format!("{light}, spot rms <= 500 um")]);
    assert!(r.code == 5 && r.out.contains("semi diameter"), "{}{}", r.out, r.err);
    let r = wavefront(&["rays", &small, &n, &format!("{light}, vignetting allowed, spot rms <= 500 um")]);
    assert!(r.code == 0 && r.out.contains("rays left out"), "{}{}", r.out, r.err);
    // Nothing is assumed, and no index is made up.
    assert_eq!(wavefront(&["rays", &lens, &n, "wavelength 500 nm, beam 10 mm, field 0 deg, focus best"]).code, 2);
    assert_eq!(wavefront(&["rays", &lens, &n, "wavelength 587.6 nm, beam 10 mm, field 0 deg"]).code, 2);
    let cut = d.file("cut.csv", SINGLET.trim_end());
    assert_eq!(wavefront(&["rays", &cut, &n, light]).code, 5);
}

// f = 1 / ((n - 1) (2 / 50 - (n - 1) 4 / (2500 n))): 49.043 mm for 1.5168 and 48.522 mm for 1.5224, which is -1.062 %. Spots at the
// paraxial focus from the second tracer: 41.380 and 41.859 um.
#[test]
fn row_43_a_glass_is_swapped_and_the_change_is_seen() {
    let d = Dir::new("j43");
    let (lens, n) = (d.file("lens.csv", SINGLET), d.file("index.csv", &format!("{INDEX}N-K5,587.6,1.5224\n")));
    let light = "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial";
    let r = wavefront(&["glass-swap", &lens, &n, &format!("replace N-BK7 with N-K5, {light}, spot rms <= 45 um, focal length change <= 1 %")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("Change focal length").contains("49.043 mm to 48.522 mm"), "{}", r.out);
    assert!(r.line("FAIL focal length change").contains("-1.062 %"), "{}", r.out);
    assert!(r.line("Change spot rms field 0 deg").contains("41.380 um to 41.859 um"), "{}", r.out);
    assert!(r.line("PASS spot rms field 0 deg").contains("41.859 um"), "{}", r.out);
    for wrong in ["replace N-SF5 with N-K5", "replace N-BK7 with N-SF5", "replace N-BK7 with air", "replace N-BK7 with N-BK7", "replace N-BK7 with N-K5 at surface 2", "spot rms <= 45 um"] {
        assert_eq!(wavefront(&["glass-swap", &lens, &n, &format!("{wrong}, {light}")]).code, 2, "{wrong}");
    }
}

// Uncoated, each surface gives ((1.5168 - 1) / (1.5168 + 1))^2 = 4.2165 %, so the pair gives 0.17779 % of the light. The ghost is 22.148 mm rms
// wide at the paraxial focus (second tracer). With 0.5 % and 4 % typed the light is 0.005 x 0.04 = 0.02 %.
#[test]
fn row_60_a_ghost_from_two_reflections() {
    let d = Dir::new("j60");
    let (lens, n) = (d.file("lens.csv", SINGLET), d.file("index.csv", INDEX));
    let light = "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial";
    let r = wavefront(&["ghosts", &lens, &n, &format!("reflectance uncoated, {light}, ghost light <= 0.1 %, ghost size >= 200 um")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let g = r.line("Ghost surfaces 2 and 1 at field 0 deg");
    assert!(g.contains("rms radius 22148.071 um") && g.contains("1.778e-1 %"), "{g}");
    assert!(r.out.contains("FAIL ghost light") && r.out.contains("PASS ghost size"), "{}", r.out);
    let r = wavefront(&["ghosts", &lens, &n, &format!("reflectance 0.5 %, surface 2 reflectance 4 %, {light}, ghost light <= 0.1 %")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ghost light").contains("2.000e-2 %"), "{}", r.out);
    // Two wavelengths: the light is that of the one that is reflected most. ((1.6 - 1) / 2.6)^2 squared is 0.2836 %.
    let two = d.file("two.csv", &format!("{INDEX}N-BK7,400,1.6\n"));
    let r = wavefront(&["ghosts", &lens, &two, &format!("reflectance uncoated, wavelength 400 nm, {light}")]);
    assert!(r.line("Ghost surfaces 2 and 1").contains("2.836e-1 %"), "{}{}", r.out, r.err);
    // A reflectance that nobody gave is never 0.
    let r = wavefront(&["ghosts", &lens, &n, &format!("surface 2 reflectance 4 %, {light}")]);
    assert!(r.code == 2 && r.err.contains("surface 1"), "{}{}", r.out, r.err);
}

// Each error alone, at both ends, with the second tracer (it turns and shifts the element as a whole). The image plane stays 46.943 mm behind the
// second surface. Without errors the worst field has 32.816 um.
#[test]
fn which_tolerance_moves_the_spot_most() {
    let d = Dir::new("j55");
    let (lens, n) = (d.file("lens.csv", SINGLET), d.file("index.csv", INDEX));
    let list = d.0.join("list.csv").to_string_lossy().into_owned();
    let r = wavefront(&["tolerances", &lens, "radius 0.5 %, thickness 0.05 mm, tilt 30 arcmin, decenter 200 um, index 0.001, wedge 10 arcmin", "--to", &list]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let light = "wavelength 587.6 nm, beam 10 mm, field 0 deg, field 5 deg, focus best";
    let r = wavefront(&["tolerate", "sensitivity", &lens, &n, &list, &format!("{light}, spot rms <= 38.15 um")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let order = [("1. 1 radius", "38.222"), ("2. 2 radius", "38.122"), ("3. E1 tilt", "37.398"), ("4. E1 decenter", "36.973"), ("5. E1 index", "36.742"), ("6. E1 wedge", "35.119"), ("7. 1 thickness", "33.053")];
    for (what, um) in order {
        assert!(r.line(what).contains(&format!("from 32.816 to {um} um")), "{what}: {}", r.out);
    }
    assert!(r.out.contains("FAIL 1 radius alone") && r.out.contains("PASS E1 tilt alone"), "{}", r.out);
    // A list of a different lens is refused, and so is one that may be cut.
    let other = d.file("other.csv", &SINGLET.replace("1,50,", "1,60,"));
    assert_eq!(wavefront(&["tolerate", "sensitivity", &other, &n, &list, light]).code, 2);
    let cut = d.file("cut.csv", std::fs::read_to_string(&list).unwrap().trim_end());
    assert_eq!(wavefront(&["tolerate", "sensitivity", &lens, &n, &cut, light]).code, 5);
}

const MIRROR: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm,conic\n1,-200,-100,mirror,30,-1\n";
const MIRROR_LIST: &str = "item,surfaces,kind,nominal,nominal_unit,tolerance,tolerance_unit\n1,1,radius,-200,mm,1,mm\n";
const MIRROR_LIGHT: &str = "wavelength 587.6 nm, beam 20 mm, field 0 deg, focus as drawn";

// The paraboloid of f = 100 mm meets both targets: merit 0. By hand and with the formula below in Python, on the 41 x 41 grid of rays: a radius 1 mm off puts the
// focus 0.5 mm off, 4 times its scale of 0.125 mm, and makes a spot of 35.601 um, 3.5601 times 10 um: sqrt((4^2 + 3.5601^2) / 2) = 3.786. The image
// plane 0.6 mm off makes a spot of 42.507 um and leaves the focal length alone: sqrt(4.2507^2 / 2) = 3.006. So the spot and the merit rank them differently.
#[test]
fn row_55_which_tolerance_moves_the_merit_function_most() {
    let d = Dir::new("j55m");
    let list = format!("{MIRROR_LIST}1,1,thickness,-100,mm,0.6,mm\n");
    let (m, n, l) = (d.file("m.csv", MIRROR), d.file("index.csv", INDEX), d.file("list.csv", &list));
    let go = |more: &str| wavefront(&["tolerate", "sensitivity", &m, &n, &l, &format!("{MIRROR_LIGHT}{more}")]);
    let r = go("");
    assert!(r.line("1. 1 thickness").contains("to 42.507 um") && r.line("2. 1 radius").contains("to 35.601 um"), "{}{}", r.out, r.err);
    let targets = ", target focal length 100 mm within 0.125 mm, target spot rms 0 um within 10 um";
    let r = go(targets);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("1. 1 radius").contains("takes the merit from 0.000 to 3.786; it moves focal length most, by 4.000 times its scale"), "{}", r.out);
    assert!(r.line("2. 1 thickness").contains("takes the merit from 0.000 to 3.006; it moves spot rms field 0 deg most, by 4.251 times its scale"), "{}", r.out);
    // Each one alone against a limit of the merit. The weight of a target counts: with 3 for the spot it is sqrt((16 + 3 x 12.674) / 4) = 3.675.
    let r = go(&format!("{targets}, merit <= 3.5"));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("FAIL 1 radius alone") && r.out.contains("PASS 1 thickness alone"), "{}", r.out);
    assert!(go(&format!("{targets} weight 3")).line("1 radius").contains("to 3.675;"));
    for wrong in [", merit <= 2", ", target focal length 100 mm", ", target focal length 100 mm within 1 mm, spot rms <= 40 um", ", target spot rms 0 um within 1 um, target spot rms 0 um within 2 um", ", target focal length 100 mm within 1 mm, merit >= 2"] {
        assert_eq!(go(wrong).code, 2, "{wrong}");
    }
    assert_eq!(wavefront(&["tolerate", "yield", &m, &n, &l, &format!("{MIRROR_LIGHT}{targets}, spot rms <= 18 um, yield >= 40 %")]).code, 2);
}

// A paraboloid of radius R focuses at R / 2, so an error e of the radius leaves a ray of height h at (e / 2) h / (f - h^2 / 4f) from the axis.
// At h = 10 mm that is 35.6 um rms for 1 mm of radius. That formula and the same random numbers (splitmix64, written again in Python) give 517 of 1000 lenses at 18 um or less, and 31.785 um for 9 of 10.
#[test]
fn row_56_the_yield_of_a_lens_from_random_errors() {
    let d = Dir::new("j56");
    let (m, n, l) = (d.file("m.csv", MIRROR), d.file("index.csv", INDEX), d.file("list.csv", MIRROR_LIST));
    let go = |more: &str| wavefront(&["tolerate", "yield", &m, &n, &l, &format!("{MIRROR_LIGHT}, {more}")]);
    let r = go("spot rms <= 18 um, yield >= 40 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS yield").contains("517 of 1000 lenses"), "{}", r.out);
    assert!(r.out.contains("9 of 10 lenses are at 31.785 um or less"), "{}", r.out);
    assert_eq!(go("spot rms <= 18 um, yield >= 60 %").code, 3);
    // 51.7 % with its sampling error does not tell whether 50 % is met.
    let r = go("spot rms <= 18 um, yield >= 50 %");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    // The same seed gives the same answer; without a yield there is nothing to judge.
    assert_eq!(go("spot rms <= 18 um, yield >= 40 %, seed 1").out, go("spot rms <= 18 um, yield >= 40 %").out);
    assert_eq!(go("spot rms <= 18 um").code, 2);
}

// Refocused, a paraboloid with a wrong radius is perfect again: 0 um. The image can move 0.2 mm where up to 0.5 mm is needed: that helps, and less.
#[test]
fn row_57_which_adjustment_after_the_build_helps_most() {
    let d = Dir::new("j57");
    let (m, n, l) = (d.file("m.csv", MIRROR), d.file("index.csv", INDEX), d.file("list.csv", MIRROR_LIST));
    let r = wavefront(&["tolerate", "compensators", &m, &n, &l, &format!("{MIRROR_LIGHT}, try space 1 0.2 mm, try focus, trials 100")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("1. focus").contains("9 of 10 lenses at 0.000 um or less"), "{}", r.out);
    assert!(r.out.contains("2. space 1 0.2 mm") && r.out.contains("3. no adjustment"), "{}", r.out);
    // The one that was chosen is then used in the yield: every lens is good.
    let r = wavefront(&["tolerate", "yield", &m, &n, &l, &format!("{MIRROR_LIGHT}, compensate focus, spot rms <= 1 um, yield >= 99 %")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("1000 of 1000 lenses"), "{}", r.out);
    assert_eq!(wavefront(&["tolerate", "compensators", &m, &n, &l, &format!("{MIRROR_LIGHT}, try tilt 1-2 5 arcmin")]).code, 2);
    assert_eq!(wavefront(&["tolerate", "compensators", &m, &n, &l, MIRROR_LIGHT]).code, 2);
}

// One tolerance, even errors. At 0.5044 mm the worst lens just has 18 um; 90 % of the lenses are inside at 0.5044 / 0.9 = 0.5604 mm. The search has
// to end between the two. The same search in Python ends at 0.530061 mm and 1529 good lenses of 1600 new ones.
#[test]
fn row_58_the_loosest_tolerances_that_still_meet_the_spec() {
    let d = Dir::new("j58");
    let (m, n, l) = (d.file("m.csv", MIRROR), d.file("index.csv", INDEX), d.file("list.csv", MIRROR_LIST));
    let to = d.0.join("loose.csv").to_string_lossy().into_owned();
    let ask = format!("{MIRROR_LIGHT}, spot rms <= 18 um, yield >= 90 %");
    let r = wavefront(&["tolerate", "inverse", &m, &n, &l, &ask, "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS yield").contains("1529 of 1600 lenses"), "{}", r.out);
    let text = std::fs::read_to_string(&to).unwrap();
    let mm: f64 = text.lines().nth(1).unwrap().split(',').nth(5).unwrap().parse().unwrap();
    assert!((mm - 0.530061).abs() < 1e-4, "{text}");
    // The list that was written is read again and meets the yield.
    assert_eq!(wavefront(&["tolerate", "yield", &m, &n, &to, &ask]).code, 0);
    assert_eq!(wavefront(&["tolerate", "inverse", &m, &n, &l, &ask, "--to", &to]).code, 2);
    // Refocused, every radius error is harmless: far looser than without, and the end of the search is said to be its own.
    let r = wavefront(&["tolerate", "inverse", &m, &n, &l, &format!("{ask}, compensate focus, trials 100")]);
    assert!(r.code == 0 && r.out.contains("not the loosest"), "{}{}", r.out, r.err);
    // A lens that fails without errors has no tolerances.
    let sphere = d.file("sphere.csv", &MIRROR.replace(",30,-1", ",30,0"));
    let r = wavefront(&["tolerate", "inverse", &sphere, &n, &l, &format!("{MIRROR_LIGHT}, spot rms <= 1 um, yield >= 90 %")]);
    assert!(r.code == 3 && r.out.contains("no tolerance helps"), "{}{}", r.out, r.err);
}

// The paraboloid has f = 100 mm and a spot of 0. Against 98 mm within 1 mm (r = 2, weight 1) and 0 um within 10 um (r = 0, weight 3) the merit is
// sqrt((1 x 4 + 3 x 0) / 4) = 1. Distortion and MTF of the singlet come from the second tracer.
#[test]
fn row_38_a_merit_from_targets_and_weights() {
    let d = Dir::new("j38");
    let (m, lens, n) = (d.file("m.csv", MIRROR), d.file("lens.csv", SINGLET), d.file("index.csv", INDEX));
    let ask = format!("{MIRROR_LIGHT}, target focal length 98 mm within 1 mm, target spot rms 0 um within 10 um weight 3");
    let r = wavefront(&["merit", &m, &n, &format!("{ask}, merit <= 1.1")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("Merit 1.\n"), "{}", r.out);
    assert!(r.line("Target focal length").contains("100.000 mm, wanted 98.000 mm, off by 2.000 times"), "{}", r.out);
    assert_eq!(wavefront(&["merit", &m, &n, &format!("{ask}, merit <= 0.9")]).code, 3);
    let light = "wavelength 587.6 nm, beam 10 mm, field 0 deg, field 5 deg, focus best";
    let r = wavefront(&["merit", &lens, &n, &format!("{light}, target distortion 0 % within 1 %, target geometric mtf 30 lp/mm 1 within 0.2, target total track 50 mm within 1 mm")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Target distortion field 5 deg").contains("-1.554 %"), "{}", r.out);
    assert!(r.line("Target geometric mtf 30 lp/mm field 0 deg").contains(": 0.019,"), "{}", r.out);
    assert!(r.line("Target geometric mtf 30 lp/mm field 5 deg").contains(": 0.025,"), "{}", r.out);
    // 4 mm of glass and 46.943 mm to the best focus.
    assert!(r.line("Target total track").contains("50.943 mm"), "{}", r.out);
    for wrong in ["target focal length 98 mm", "target focal length 98 within 1 mm", "target beauty 1 within 1", "merit <= 1", "target spot rms 0 um within 10 um weight 0"] {
        assert_eq!(wavefront(&["merit", &m, &n, &format!("{MIRROR_LIGHT}, {wrong}")]).code, 2, "{wrong}");
    }
}

// A mirror has one perfect answer: parallel light meets in one point 110 mm away for a radius of -220 mm and a conic of -1.
#[test]
fn row_39_the_optimizer_finds_the_paraboloid() {
    let d = Dir::new("j39");
    let (m, n) = (d.file("m.csv", &MIRROR.replace(",30,-1", ",30,0")), d.file("index.csv", INDEX));
    let to = d.0.join("new.csv").to_string_lossy().into_owned();
    let light = "wavelength 587.6 nm, beam 40 mm, field 0 deg, focus paraxial";
    let ask = format!("{light}, target focal length 110 mm within 0.01 mm, target spot rms 0 um within 1 um, vary radius 1 -300 .. -100 mm, vary conic 1 -2 .. 0, merit <= 0.01");
    let r = wavefront(&["optimize", &m, &n, &ask, "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let text = std::fs::read_to_string(&to).unwrap();
    let v: Vec<f64> = text.lines().nth(1).unwrap().split(',').filter_map(|c| c.parse().ok()).collect();
    // surface, radius, thickness, semi diameter, conic
    assert!((v[1] + 220.).abs() < 1e-3 && (v[2] + 110.).abs() < 1e-3 && (v[4] + 1.).abs() < 1e-4, "{text}");
    // From random starts it ends in the same place.
    let r = wavefront(&["optimize", &m, &n, &format!("{ask}, starts 5, seed 3")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Changed radius 1").contains("-200 to -220"), "{}", r.out);
    assert_eq!(wavefront(&["optimize", &m, &n, &format!("{light}, target focal length 110 mm within 1 mm")]).code, 2);
    assert_eq!(wavefront(&["optimize", &m, &n, &format!("{light}, target focal length 110 mm within 1 mm, vary radius 1 -100 .. 100 mm")]).code, 2);
}

// The mirror wants f = 110 mm, but the track may be 105 mm at most: it ends just inside (104.990 in the same search in Python). The
// singlet wants to be short, so the glass gets thin until the edge of 3 mm stops it: t = 3 + 0.722612 = 3.723 mm. On a sphere of R 200 the
// ray at 20 mm has an angle of incidence of asin(20 / 200) = 5.739 deg.
#[test]
fn row_40_thickness_edge_track_and_ray_angle_limits_are_obeyed() {
    let d = Dir::new("j40");
    let (m, lens, n) = (d.file("m.csv", &MIRROR.replace(",30,-1", ",30,0")), d.file("lens.csv", SINGLET), d.file("index.csv", INDEX));
    let light = "wavelength 587.6 nm, beam 40 mm, field 0 deg, focus paraxial";
    let r = wavefront(&["optimize", &m, &n, &format!("{light}, target focal length 110 mm within 1 mm, vary radius 1 -300 .. -100 mm, keep total track <= 105 mm")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS total track").contains("104.99"), "{}", r.out);
    let thin = "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, target total track 45 mm within 1 mm, vary thickness 1 1 .. 8 mm, keep thickness 1 >= 2 mm, keep edge 1 >= 3 mm";
    let r = wavefront(&["optimize", &lens, &n, thin]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS edge 1").contains("3.00"), "{}", r.out);
    assert!(r.line("PASS thickness 1").contains("3.72"), "{}", r.out);
    // Glass of -8 to -1 mm is never 2 mm thick.
    let r = wavefront(&["optimize", &lens, &n, "wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, target focal length 49 mm within 1 mm, vary thickness 1 -8 .. -1 mm, keep thickness 1 >= 2 mm"]);
    assert!(r.code != 0 && !r.out.contains("PASS thickness 1"), "{}{}", r.out, r.err);
    let still = format!("{light}, target focal length 100 mm within 1 mm, vary radius 1 -300 .. -100 mm");
    let r = wavefront(&["optimize", &m, &n, &format!("{still}, keep ray angle <= 6 deg")]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ray angle").contains("5.739"), "{}", r.out);
    // No radius in the range has rays under 1 deg: a FAIL, and no file.
    let to = d.0.join("no.csv").to_string_lossy().into_owned();
    let r = wavefront(&["optimize", &m, &n, &format!("{still}, keep ray angle <= 1 deg"), "--to", &to]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("FAIL ray angle") && !std::path::Path::new(&to).exists(), "{}", r.out);
}

/// The example lens file: an achromatic doublet of about 100 mm. By hand with the d-line indices 1.5168 and 1.62004 (paraxial trace
/// through R = 44.8, -44.8, -819 mm, 6 and 3 mm thick): focal length 99.54 mm, back focus 93.27 mm.
#[test]
fn a_zemax_lens_file_is_opened_traced_and_drawn() {
    let d = Dir::new("zmx");
    let lens = d.file("doublet.zmx", include_str!("../example/doublet.zmx"));
    let svg = d.0.join("picture.svg").to_string_lossy().into_owned();
    let r = wavefront(&["zmx", &lens, "radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin", "--to", &svg]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("First order focal length: 99.5") && r.out.contains("back focus: 93.2"), "{}", r.out);
    assert!(r.out.contains("Tolerance 1. "), "{}", r.out);
    // At 3 deg the wavefront is too steep for 64 rays across, so it is sampled on 128 and worked out.
    assert!(r.out.contains("field 3 deg: the wavefront is steep, so it was sampled on 128 rays"), "{}", r.out);
    assert!(!r.out.contains("Not checked"), "{}", r.out);
    let picture = std::fs::read_to_string(&svg).unwrap();
    assert!(picture.contains("Spot diagrams") && picture.contains("Ray fans") && picture.ends_with("</svg>\n"));
    assert!(picture.contains("Wavefront fans") && picture.contains("Diffraction MTF"));
    assert!(r.out.contains("Strehl ratio") && r.out.contains("Seidel sum") && r.out.contains("Colour lateral"), "{}", r.out);
    // A surface type that is not traced is named, and no number is shown.
    let bad = d.file("bad.zmx", &include_str!("../example/doublet.zmx").replacen("TYPE STANDARD\n  CURV 0.022", "TYPE COORDBRK\n  CURV 0.022", 1));
    let r = wavefront(&["zmx", &bad]);
    assert!(r.code == 5 && r.out.contains("COORDBRK") && !r.out.contains("focal length"), "{}{}", r.out, r.err);
}
