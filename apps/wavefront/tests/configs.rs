//! Row 41: one lens in several states (zoom, focus, temperature), through the real program. The lenses are made up and worked by hand.

mod common;
use common::{wavefront, Dir};

const HEAD: &str = "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n";
const INDEX: &str = "glass,wavelength_nm,index\nG,587.6,1.5\n";

// A lens of f 100 mm (curved side first, 3 mm of n 1.5) and one of f -50 mm (flat side first, 2 mm). With the space s between them the principal planes
// are d = s + 3 / 1.5 + 2 / 1.5 apart, and f = 5000 / (d - 50). So f 500 mm needs s = 56.666667 mm and f 250 mm needs 66.666667 mm.
#[test]
fn row_41_a_zoom_lens_finds_the_space_of_each_position() {
    let d = Dir::new("j41a");
    let lens = d.file("lens.csv", &format!("{HEAD}1,50,3,G,8\n2,inf,60,air,8\n3,inf,2,G,8\n4,25,100,air,8\n"));
    let index = d.file("index.csv", INDEX);
    let states = d.file("states.txt", "# two positions\nstate tele: target focal length 500 mm within 0.01 mm\nstate wide: target focal length 250 mm within 0.01 mm\n");
    let to = d.0.join("zoom.csv").to_string_lossy().into_owned();
    let light = "wavelength 587.6 nm, beam 4 mm, field 0 deg, focus paraxial";
    // As drawn, no position is right.
    assert_eq!(wavefront(&["configs", &lens, &index, &states, &format!("{light}, merit <= 1")]).code, 3);
    let r = wavefront(&["configs", &lens, &index, &states, &format!("{light}, vary each thickness 2 50 .. 80 mm, keep thickness 2 >= 1 mm, merit <= 1"), "--to", &to]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let space = |state: &str| -> f64 { r.line(&format!("Changed {state} thickness 2")).split(" to ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap() };
    assert!((space("tele") - 56.666_667).abs() < 0.001 && (space("wide") - 66.666_667).abs() < 0.001, "{}", r.out);
    // Each position is a lens that wave rays reads.
    let tele = d.0.join("zoom-tele.csv").to_string_lossy().into_owned();
    let again = wavefront(&["rays", &tele, &index, light]);
    assert!(again.code == 0 && again.out.contains("focal length 500.0"), "{}{}", again.out, again.err);
    // A range that does not reach both is a FAIL, and nothing is written.
    let none = d.0.join("none.csv").to_string_lossy().into_owned();
    let r = wavefront(&["configs", &lens, &index, &states, &format!("{light}, vary each thickness 2 50 .. 60 mm, merit <= 1"), "--to", &none]);
    assert!(r.code == 3 && !d.0.join("none-tele.csv").exists() && r.line("Changed wide thickness 2").contains("end of its range"), "{}{}", r.out, r.err);
    // One radius for both positions cannot give two focal lengths.
    assert_eq!(wavefront(&["configs", &lens, &index, &states, &format!("{light}, vary radius 1 40 .. 60 mm, merit <= 1")]).code, 3);
}

// One lens of f 100 mm: its front principal plane is its first surface, the back one 2 mm inside. An object at infinity is seen 98 mm behind the glass, one at
// 500 mm at 1 / (1 / 100 - 1 / 500) - 2 = 123 mm. Warmer by 40 K with 10 ppm/K and dn/dt -5 ppm/K, f = 50 x 1.0004 / (0.5 - 0.0002) = 100.080 mm.
#[test]
fn row_41_focus_and_temperature_are_states_too() {
    let d = Dir::new("j41b");
    let lens = d.file("lens.csv", &format!("{HEAD}1,50,3,G,8\n2,inf,98,air,8\n"));
    let index = d.file("index.csv", INDEX);
    let states = d.file("states.txt", "state far: field 0 deg, target back focus 98 mm within 0.001 mm\nstate near: object 500 mm, field 0 mm, target back focus 123 mm within 0.001 mm\nstate hot: field 0 deg, temperature 60 C, target focal length 100.08 mm within 0.001 mm\n");
    let light = "wavelength 587.6 nm, beam 2 mm, focus paraxial, merit <= 1";
    let heat = "reference 20 C, expansion G 10 ppm/K, dn/dt G -5 ppm/K, expansion space 2 23.6 ppm/K";
    let go = |more: &str| wavefront(&["configs", &lens, &index, &states, more]);
    let r = go(&format!("{light}, {heat}"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("Target near back focus").contains("123.000 mm") && r.line("Target hot focal length").contains("100.080 mm"), "{}", r.out);
    // A number of the heat that is missing is refused and never taken as 0.
    for gone in ["reference 20 C, ", "expansion G 10 ppm/K, ", "dn/dt G -5 ppm/K, ", ", expansion space 2 23.6 ppm/K"] {
        let r = go(&format!("{light}, {}", heat.replace(gone, "")));
        assert_eq!(r.code, 2, "{gone}: {}{}", r.out, r.err);
    }
    // The detector on a spacer of 23.6 ppm/K: warm, it stands at (98 + s) x 1.000944 - s, s = 0 for the flat back: 98.0925 mm, and the picture is at
    // 100.080 - 3.0012 / 1.4998 = 98.079 mm. In a cone of 2 / 100 that is a blur, and as drawn it shows; a spacer that fits would hide it.
    let fixed = d.file("fixed.txt", "state cold: target spot rms 0 um within 1 um\nstate hot: temperature 60 C, target spot rms 0 um within 1 um\n");
    let r = wavefront(&["configs", &lens, &index, &fixed, &format!("wavelength 587.6 nm, beam 2 mm, field 0 deg, focus as drawn, {heat}")]);
    let spot = |s: &str| -> f64 { r.line(&format!("Target {s} spot rms")).split(": ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap() };
    assert!(r.code == 0 && spot("hot") > spot("cold") + 0.05, "{}{}", r.out, r.err);
    // A word of the light that is written wrong is refused, and not left out in silence.
    assert_eq!(go(&format!("{light}, {heat}, vignetting alowed")).code, 2);
    // One state is no set, and a file that was cut gives no answer.
    let one = d.file("one.txt", "state a: field 0 deg, target back focus 98 mm within 1 mm\n");
    assert_eq!(wavefront(&["configs", &lens, &index, &one, light]).code, 2);
    let cut = d.file("cut.txt", "state a: field 0 deg, target back focus 98 mm within 1 mm\nstate b: field 0 deg, target back focus 98 mm within 1 m");
    assert_eq!(wavefront(&["configs", &lens, &index, &cut, light]).code, 5);
}
