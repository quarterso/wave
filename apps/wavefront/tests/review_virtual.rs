//! Review: a calc answer must not PASS on a number that means something else. A virtual image, a value at the edge of its
//! limit, the f-number of a lens used close up, and numbers that ran over.

use quarter_report::Answer;
use std::process::Command;
use wavefront::optics::{calc_line, verdict};

fn answer(line: &str) -> Answer {
    let l = calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    verdict(1, &l).unwrap_or_else(|| panic!("{line}: no requirement")).answer
}

fn why(line: &str) -> String {
    match answer(line) {
        Answer::NotChecked(w) => w,
        a => panic!("{line}: {a:?}, expected Not checked"),
    }
}

fn val(line: &str, name: &str) -> f64 {
    let l = calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    l.value(name).unwrap_or_else(|| panic!("{line}: {name} has no value: {:?}", l.get(name)))
}

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(args).output().unwrap();
    (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

// 1/s + 1/s' = 1/f with s = 50, f = 100 gives s' = -100 mm: 1/50 - 1/100 = 1/100 (worked by hand; the magnifier case).
const MAGNIFIER: &str = "train, space 50 mm, lens 100 mm";

#[test]
fn a_limit_on_a_virtual_image_is_not_checked() {
    for lim in ["<= 500 mm", ">= 0 mm", "-200 .. 500 mm"] {
        let w = why(&format!("{MAGNIFIER}, image distance {lim}"));
        assert!(w.contains("virtual image"), "{w}");
    }
    let (code, out) = run(&["calc", "train,", "space 50 mm, lens 100 mm, image distance <= 500 mm"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("Not checked  image distance: virtual image"), "{out}");
    // The signed value is still shown.
    assert!(out.contains("image distance         -100 mm"), "{out}");
}

#[test]
fn a_real_image_is_still_judged() {
    assert_eq!(answer("train, space 300 mm, lens 100 mm, image distance <= 500 mm"), Answer::Held);
    assert_eq!(answer("train, space 300 mm, lens 100 mm, image distance <= 100 mm"), Answer::Crossed);
}

#[test]
fn a_virtual_image_can_be_asked_for() {
    assert_eq!(answer(&format!("{MAGNIFIER}, virtual image distance 95 .. 105 mm")), Answer::Held);
    assert_eq!(answer(&format!("{MAGNIFIER}, virtual image distance >= 250 mm")), Answer::Crossed);
    assert_eq!(answer(&format!("{MAGNIFIER}, image distance -105 .. -95 mm")), Answer::Held);
    assert!(why("train, space 300 mm, lens 100 mm, virtual image distance <= 500 mm").contains("the image is real"));
}

#[test]
fn a_negative_focal_length_does_not_pass_a_maximum() {
    assert!(why("train, lens -50 mm, efl <= 120 mm").contains("diverges"));
    assert_eq!(answer("train, lens -50 mm, efl -51 .. -49 mm"), Answer::Held);
    assert_eq!(answer("train, lens -50 mm, efl >= 10 mm"), Answer::Crossed);
    // The waist of a beam that goes through a space only stays behind the end of the train.
    assert!(why("train, wavelength 1064 nm, waist 1 mm, space 100 mm, waist distance <= 5 mm").contains("virtual waist"));
}

#[test]
fn a_value_at_its_limit_holds_after_a_unit_change() {
    // The beam radius at the waist is the waist: one length, written in five units.
    let line = "beam, wavelength 1064 nm, waist 1.1 um, at 0 mm";
    let l = calc_line(line).unwrap();
    let r = l.get("beam radius").unwrap().value.clone().unwrap();
    // 1.1 um * 0.001 is a rounding step above 1100 nm * 0.000001, so a plain <= fails 1.1 um against 1100 nm.
    for lim in ["<= 1.1 um", ">= 1.1 um", "<= 0.0011 mm", ">= 0.0011 mm", "<= 1100 nm", ">= 1100 nm", "<= 0.00011 cm", ">= 0.0000011 m"] {
        assert_eq!(answer(&format!("{line}, beam radius {lim}")), Answer::Held, "{r:e} {lim}");
    }
    // Magnification of a relay: s = 2 f gives m = -1 exactly; f = 0.1 + 0.2 makes the sum miss it by a rounding step.
    for f in [100., 33.3, 70.1, 12.7, 0.3] {
        for lim in ["-2 .. -1", "-1 .. 0"] {
            assert_eq!(answer(&format!("train, space {} mm, lens {f} mm, magnification {lim}", f * 2.)), Answer::Held, "{f} {lim}");
        }
    }
    // The margin of a value at its limit is 0, not 1e-19.
    let v = verdict(1, &calc_line(&format!("{line}, beam radius <= 1100 nm")).unwrap()).unwrap();
    assert_eq!(v.margin().unwrap().amount, 0.);
    // Beyond it by a part in a million still fails.
    assert_eq!(answer(&format!("{line}, beam radius <= 1.0999989 um")), Answer::Crossed);
}

#[test]
fn the_working_f_number_of_a_lens_used_close_up() {
    // Edmund Optics, "Lens Iris Aperture Setting" (opened 2026-12-21): "an f/2.8, 25mm focal length lens operating with a
    // magnification of 0.5X will have an effective (f/#)w of f/4.2". m = -0.5 is s = f (1 + 1/0.5) = 75 mm.
    let line = format!("train, aperture {} mm, space 75 mm, lens 25 mm", 25. / 2.8);
    assert!((val(&line, "magnification") + 0.5).abs() < 1e-12);
    assert!((val(&line, "working f number") - 4.2).abs() < 1e-9, "{}", val(&line, "working f number"));
    // NA = 1 / (2 N) for a narrow cone (the same page, eq 3): 0.119. The sine of the angle is a little less: 0.1182.
    assert!((val(&line, "numerical aperture") - 0.119).abs() < 0.001);
    assert!(why(&format!("{line}, f number <= 2.8")).contains("finite distance"));
    assert_eq!(answer(&format!("{line}, working f number <= 4.2")), Answer::Held);
    assert_eq!(answer(&format!("{line}, working f number <= 4")), Answer::Crossed);
}

#[test]
fn no_cone_without_a_real_image() {
    assert!(why("train, aperture 25 mm, space 50 mm, lens 100 mm, numerical aperture <= 0.5").contains("virtual"));
    assert!(why("train, aperture 25 mm, space 100 mm, lens 100 mm, working f number >= 1").contains("infinity"));
    assert!(why("train, aperture 25 mm, space -50 mm, lens 100 mm, working f number >= 1").contains("in front of"));
}

#[test]
fn a_number_that_ran_over_is_no_pass() {
    assert!(why("beam, wavelength 1064 nm, waist 1e200 mm, rayleigh range >= 1 m").contains("too large"));
    assert!(calc_line("beam, wavelength 1064 nm, waist 1e308 m").unwrap_err().contains("too large"));
}

#[test]
fn one_line_gives_json_and_a_page() {
    let (code, out) = run(&["calc", "train,", "space 50 mm, lens 100 mm, image distance <= 500 mm", "--json"]);
    assert_eq!(code, 5, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["checks"][0]["result"], "Not checked");
    assert_eq!(v["checks"][0]["value"], -100.0);
    let page = std::env::temp_dir().join(format!("wavefront-line-{}.html", std::process::id()));
    let (code, out) = run(&["calc", "train, space 300 mm, lens 100 mm, image distance <= 500 mm", "--to", &page.to_string_lossy()]);
    assert_eq!(code, 0, "{out}");
    assert!(std::fs::read_to_string(&page).unwrap().contains("PASS"));
    let _ = std::fs::remove_file(&page);
    assert_eq!(run(&["calc", "--colour", "beam"]).0, 2);
}

#[test]
fn a_small_angle_is_not_shown_with_two_prefixes() {
    let (_, out) = run(&["calc", "beam, wavelength 1064 nm, waist 0.5 mm, divergence <= 1 mrad"]);
    assert!(out.contains("0.677 mrad") && !out.contains("mmrad") && !out.contains("µmrad"), "{out}");
}
