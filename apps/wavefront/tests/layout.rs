//! Row 34: first-order layout, with the pupils of a stop. Row 16, the calculated part: pixels per degree. Through the program.

mod common;
use common::{example, wavefront};

/// The number behind a result name, as the program prints it.
fn val(line: &str, name: &str) -> f64 {
    let r = wavefront(&["calc", line]);
    assert_ne!(r.code, 2, "{line}: {}", r.err);
    let l = r.out.lines().find(|l| l.trim_start().starts_with(name)).unwrap_or_else(|| panic!("no {name} in\n{}", r.out));
    l.trim_start()[name.len()..].split_whitespace().next().and_then(|t| t.parse().ok()).unwrap_or_else(|| panic!("no number: {l}"))
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 2e-6, "{got} instead of {want}");
}

const PAIR: &str = "train, lens 50 mm, space 10 mm, stop 10 mm, space 10 mm, lens 50 mm";

#[test]
fn a_stop_between_two_lenses_has_its_two_pupils_by_hand() {
    // By hand, the thin lens equation 1/s' = 1/f - 1/s: the stop lies s = 10 mm from each lens of f = 50 mm, so
    // 1/s' = 1/50 - 1/10 = -0.08 and s' = -12.5 mm (virtual, on the side of the stop), size 12.5/10 = 1.25 times 10 mm.
    // Seen from the front that is 12.5 mm to the right of the first lens, from behind 12.5 mm to the left of the last.
    // 1/f = 1/50 + 1/50 - 20/2500 = 0.032, f = 31.25 mm, and f / entrance pupil = 31.25 / 12.5 = 2.5.
    near(val(PAIR, "efl"), 31.25);
    near(val(PAIR, "entrance pupil position"), 12.5);
    near(val(PAIR, "entrance pupil diameter"), 12.5);
    near(val(PAIR, "exit pupil position"), -12.5);
    near(val(PAIR, "exit pupil diameter"), 12.5);
    near(val(PAIR, "f number"), 2.5);
}

#[test]
fn the_two_pupils_are_not_taken_for_each_other() {
    // Lenses of 100 mm and 50 mm, the stop 20 mm behind the first and 10 mm before the second. By hand:
    // front: 1/s' = 1/100 - 1/20 = -0.04, s' = -25: 25 mm behind the first lens, 25/20 x 8 = 10 mm wide.
    // behind: 1/s' = 1/50 - 1/10 = -0.08, s' = -12.5: 12.5 mm before the last lens, 1.25 x 8 = 10 mm wide.
    let l = "train, lens 100 mm, space 20 mm, stop 8 mm, space 10 mm, lens 50 mm";
    near(val(l, "entrance pupil position"), 25.);
    near(val(l, "exit pupil position"), -12.5);
    near(val(l, "entrance pupil diameter"), 10.);
    near(val(l, "exit pupil diameter"), 10.);
}

#[test]
fn a_stop_in_front_is_its_own_entrance_pupil_and_an_eyepiece_has_a_real_exit_pupil() {
    // Stop 5 mm wide, 60 mm before a lens of 20 mm. By hand: 1/s' = 1/20 - 1/60 = 1/30, s' = 30 mm behind the lens (real),
    // size 30/60 x 5 = 2.5 mm. The entrance pupil is the stop: 60 mm to the left of the lens, 5 mm wide.
    let l = "train, stop 5 mm, space 60 mm, lens 20 mm";
    near(val(l, "entrance pupil position"), -60.);
    near(val(l, "entrance pupil diameter"), 5.);
    near(val(l, "exit pupil position"), 30.);
    near(val(l, "exit pupil diameter"), 2.5);
    near(val(l, "f number"), 4.);
    // A stop right at the lens is both pupils.
    let l = "train, stop 25 mm, lens 100 mm";
    near(val(l, "entrance pupil position"), 0.);
    near(val(l, "exit pupil position"), 0.);
    near(val(l, "f number"), 4.);
}

#[test]
fn a_near_object_keeps_its_pupils_and_gets_the_working_cone_of_the_stop() {
    // By hand: the object lies 200 mm before the first lens, so 212.5 mm before the entrance pupil, which is 12.5 mm wide: the
    // edge ray has the slope 6.25 / 212.5 = 0.0294118. The image: 1/s' = 1/50 - 1/200, s' = 66.6667; that is 46.6667 behind
    // the second lens, 1/s'' = 1/50 + 1/46.6667, s'' = 24.137931; m = -(66.6667/200) x (24.137931/46.6667) = -0.172414.
    // The slope at the image is 0.0294118 / 0.172414 = 0.170588, so N = 1 / (2 x 0.170588) = 2.931034.
    let l = "train, space 200 mm, lens 50 mm, space 10 mm, stop 10 mm, space 10 mm, lens 50 mm";
    near(val(l, "entrance pupil position"), 12.5);
    near(val(l, "exit pupil position"), -12.5);
    near(val(l, "image distance"), 24.137931);
    near(val(l, "magnification"), -0.172414);
    near(val(l, "working f number"), 2.931034);
}

#[test]
fn a_stop_at_a_focal_point_puts_a_pupil_at_infinity_and_its_limit_is_not_checked() {
    let r = wavefront(&["calc", "train, stop 10 mm, space 50 mm, lens 50 mm, exit pupil diameter <= 100 mm"]);
    assert_eq!(r.code, 5, "{}", r.out);
    // The verdict itself: a note on the numerical aperture says "Not checked" too, and stands before it.
    assert!(r.line("Not checked  exit pupil diameter").contains("the exit pupil is at infinity"), "{}", r.out);
    let r = wavefront(&["calc", "train, lens 50 mm, space 50 mm, stop 10 mm, f number <= 100"]);
    assert_eq!(r.code, 5, "{}", r.out);
}

#[test]
fn a_maximum_does_not_pass_on_a_pupil_on_the_other_side() {
    // -12.5 mm is under 20 mm, and it is no pupil within 20 mm behind the lens.
    let r = wavefront(&["calc", &format!("{PAIR}, exit pupil position <= 20 mm")]);
    assert_eq!(r.code, 5, "{}", r.out);
    let r = wavefront(&["calc", &format!("{PAIR}, exit pupil position -12.5 .. 0 mm")]);
    assert_eq!(r.code, 0, "at its limit: {}", r.out);
}

#[test]
fn without_an_object_distance_there_is_no_image_distance_to_pass_a_limit() {
    // Before, the object was put on the lens and the image came out at 0 mm, which passed any maximum.
    let r = wavefront(&["calc", "train, lens 100 mm, image distance <= 20 mm"]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("bfd"), "{}", r.out);
    near(val("train, lens 100 mm", "bfd"), 100.);
}

#[test]
fn stops_that_cannot_be_read_are_refused() {
    for l in ["train, stop 0 mm, lens 50 mm", "train, stop -5 mm, lens 50 mm", "train, stop 5, lens 50 mm", "train, stop 5 mm, stop 4 mm, lens 50 mm", "train, aperture 5 mm, stop 5 mm, lens 50 mm", "train, stop 5 mm", "train, stop 5 mm, space 10 mm", "train, stop nan mm, lens 50 mm"] {
        let r = wavefront(&["calc", l]);
        assert!(r.code == 2 && r.out.is_empty(), "{l}: {} {}", r.code, r.out);
    }
    let r = wavefront(&["calc", "train, stop 1e308 mm, lens 1e-300 mm, f number <= 5"]);
    assert_eq!(r.code, 5, "f / D is 1e-608, which a computer holds as 0: {}{}", r.out, r.err);
}

#[test]
fn pixels_per_degree_over_the_field_and_at_the_centre() {
    // By hand: 2064 / 96 = 21.5. One pixel of 24 um behind 22 mm: 2 atan(0.024 / 44) = 0.00109091 rad = 0.0625045 deg, and
    // 1 / 0.0625045 = 15.99885.
    let l = "display, pixels 2064, field of view 96 deg, pixel 24 um, focal length 22 mm";
    near(val(l, "average pixels per degree"), 21.5);
    assert!((val(l, "centre pixels per degree") - 15.99885).abs() < 1e-4);
    // The example of the VR/AR Wiki: 2000 pixels over 100 deg are 20.
    let r = wavefront(&["calc", "display, pixels 2000, field of view 100 deg, average pixels per degree >= 20 ppd"]);
    assert_eq!(r.code, 0, "at its limit: {}", r.out);
    // The average passes 20, the centre does not, and one is never given for the other.
    assert_eq!(wavefront(&["calc", &format!("{l}, centre pixels per degree >= 20 ppd")]).code, 3);
    let r = wavefront(&["calc", "display, pixels 2064, field of view 96 deg, centre pixels per degree >= 20 ppd"]);
    assert_eq!(r.code, 5, "{}", r.out);
}

#[test]
fn a_display_line_that_lacks_something_is_refused() {
    for l in ["display, pixels 2064", "display, field of view 96 deg", "display, pixel 24 um", "display, focal length 22 mm", "display, pixels 0, field of view 96 deg", "display, pixels 20.5, field of view 96 deg", "display, pixels 2064, field of view 0 deg", "display, pixels 2064, field of view 361 deg", "display, pixels 2064, field of view 96", "display, pixels 2064, field of view 96 deg, average pixels per degree >= 20", "display"] {
        let r = wavefront(&["calc", l]);
        assert!(r.code == 2 && r.out.is_empty(), "{l}: {} {}", r.code, r.out);
    }
}

#[test]
fn the_layout_example_file_is_judged_line_by_line() {
    // By hand, from the tests above: 12.5 >= 12, -12.5 inside -15 .. -10, 2.5 > 2.4, 24.14 <= 30, 21.5 >= 20.
    let r = wavefront(&["calc", &example("layout-design.csv")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let words: Vec<&str> = r.out.lines().filter_map(|l| ["PASS ", "FAIL ", "Not checked "].into_iter().find(|w| l.starts_with(w))).collect();
    assert_eq!(words, ["PASS ", "PASS ", "FAIL ", "PASS ", "PASS "], "{}", r.out);
}
