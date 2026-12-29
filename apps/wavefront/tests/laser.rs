//! `wave sum laser`: the hazard distance against published worked examples, and everything it must not answer.

use quarter_report::Answer;
use std::process::Command;
use wavefront::laser::hazard_distance;
use wavefront::optics::{beam, verdict};
use wavefront::sums::calc_line;

/// 1/e widths of 3 mm and 1 mrad. The limit is a made-up number.
const LINE: &str = "laser, cw, power 5 W, wavelength 1064 nm, beam diameter 3 mm 1/e, full divergence 1 mrad 1/e, mpe 50 W/m2 from a made-up table";

fn val(line: &str, name: &str) -> f64 {
    let l = calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    l.value(name).unwrap_or_else(|| panic!("{line}: {name} has no value: {:?}", l.get(name)))
}

fn near(got: f64, want: f64, rel: f64) {
    assert!((got - want).abs() <= rel * want.abs(), "got {got}, want {want}");
}

fn answer(line: &str) -> Answer {
    verdict(1, &calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"))).expect("a requirement").answer
}

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(args).output().unwrap();
    (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

#[test]
fn the_worked_example_of_the_university_of_chicago() {
    // Office of Research Safety, "Formulas for Calculating the MPE, NOHD, and NHZ" (opened 2026-12-21): 250 mW, 1 mrad,
    // 2.55 mW/cm2 gives 111.58 m, with 4/pi rounded to 1.27 and the diameter left out. A 2 mm beam changes 0.02 %.
    let l = "laser, cw, power 250 mW, wavelength 500 nm, beam diameter 2 mm 1/e, full divergence 1 mrad 1/e, mpe 2.55 mW/cm2 from the worked example";
    near(val(l, "nohd"), 111.58, 0.002);
    // The same paper, eyewear: the power over an opening of 7 mm is 650 mW/cm2, and the density is 2.4, so OD 3 is worn.
    let l = l.replace("2 mm", "7 mm");
    near(val(&l, "irradiance at exit"), 6500., 0.001);
    assert!((val(&l, "optical density") - 2.4).abs() < 0.05);
    let (_, out) = run(&["sum", &l]);
    assert!(out.contains("optical density of 3 or more at 500 nm"), "{out}");
}

#[test]
fn the_worst_case_of_the_sandia_report() {
    // A. Augustoni, SAND2007-5052 (opened 2026-12-21), table 8 and p. 32: 1.25 cm, 500 microradians, 1.11e-6 J/cm2 gives
    // 4,284 m for 40 mJ and 4,790 m for 50 mJ. Energy against J/m2 is the same formula as power against W/m2.
    near(hazard_distance(40e-3, 0.0125, 500e-6, 1.11e-2), 4284., 0.001);
    near(hazard_distance(50e-3, 0.0125, 500e-6, 1.11e-2), 4790., 0.001);
}

#[test]
fn the_hand_example_and_the_shorter_formula() {
    // By hand: 4 / (pi 10) = 0.127324, less 0.002^2 = 0.127320, root 0.356819, over 0.001 rad = 356.82 m.
    near(hazard_distance(1., 0.002, 0.001, 10.), 356.82, 1e-4);
    // miniphysics.com, laser safety example 2 (opened 2026-12-21): 5 mW, 1 mm, 1 mrad, 25.5 W/m2 gives 14.8 m with the
    // diameter taken off outside the root. Ours is never shorter than that form.
    let ours = hazard_distance(0.005, 0.001, 0.001, 25.5);
    assert!((14.8..15.9).contains(&ours), "{ours}");
}

#[test]
fn at_the_distance_a_gaussian_beam_is_at_the_limit() {
    // Another way round: the beam of `wave calc beam` with a 1 mm waist and M squared 2, followed to the distance
    // found. Its peak irradiance there, 2 P / (pi w^2) with w the 1/e2 radius, has to be the limit.
    let start = beam(1064e-6, 1., 2., 1., None);
    let full = start.iter().find(|o| o.name == "full divergence").unwrap().shown().unwrap();
    let l = format!("laser, cw, power 5 W, wavelength 1064 nm, beam diameter 2 mm 1/e2, full divergence {full} mrad 1/e2, mpe 50 W/m2 from a made-up table");
    let far = val(&l, "nohd") * 1000.;
    let w = beam(1064e-6, 1., 2., 1., Some(far)).iter().find(|o| o.name == "beam radius").unwrap().value.clone().unwrap() / 1000.;
    near(2. * 5. / (std::f64::consts::PI * w * w), 50., 1e-9);
}

#[test]
fn widths_at_1_e2_give_a_longer_distance_than_the_same_numbers_at_1_e() {
    let e2 = LINE.replace("1/e", "1/e2");
    near(val(&e2, "nohd"), val(LINE, "nohd") * 2f64.sqrt(), 1e-3);
    near(val(&e2, "irradiance at exit"), 2. * val(LINE, "irradiance at exit"), 1e-12);
}

#[test]
fn a_limit_is_a_maximum() {
    // By hand: root(4 * 5 / (pi 50) - 0.003^2) / 0.001 = 356.81 m.
    assert_eq!(answer(&format!("{LINE}, nohd <= 400 m")), Answer::Held);
    assert_eq!(answer(&format!("{LINE}, nohd <= 100 m")), Answer::Crossed);
    assert_eq!(answer(&format!("{LINE}, optical density <= 3")), Answer::Crossed);
    assert_eq!(answer(&format!("{LINE}, optical density <= 5")), Answer::Held);
    // A longer hazard distance must not pass.
    for lim in ["nohd >= 100 m", "nohd 100 .. 400 m", "optical density >= 2", "irradiance at exit >= 1 W/m2"] {
        assert!(calc_line(&format!("{LINE}, {lim}")).unwrap_err().contains("maximum only"), "{lim}");
    }
}

#[test]
fn what_is_not_stated_is_not_checked() {
    for (from, to, says) in [
        (", mpe 50 W/m2 from a made-up table", "", "no mpe is stated"),
        (" from a made-up table", "", "no source"),
        (" from a made-up table", " from", "no source"),
        (" from a made-up table", " from ?", "no source"),
        ("cw, ", "", "does not say cw"),
        ("3 mm 1/e", "3 mm", "beam diameter does not say how"),
        ("1 mrad 1/e", "1 mrad", "full divergence does not say how"),
        ("1064 nm", "10.6 um", "outside 400 to 1400 nm"),
        ("1064 nm", "355 nm", "outside 400 to 1400 nm"),
        ("1 mrad", "300 mrad", "above 200 mrad"),
        ("1 mrad", "1 urad", "diffraction"),
    ] {
        let line = LINE.replacen(from, to, 1);
        assert_ne!(line, LINE, "{from}");
        // With a limit so wide that anything would pass.
        match answer(&format!("{line}, nohd <= 100000 m")) {
            Answer::NotChecked(w) => assert!(w.contains(says), "{line}: {w}"),
            a => panic!("{line}: {a:?}"),
        }
        assert!(calc_line(&line).unwrap().get("optical density").unwrap().value.is_err(), "{line}");
    }
}

#[test]
fn other_lasers_are_refused_with_the_reason() {
    for (cell, says) in [
        ("pulse width 10 ns", "pulsed"),
        ("pulse energy 1 mJ", "pulsed"),
        ("repetition rate 1 kHz", "pulsed"),
        ("average power 5 W", "pulsed"),
        ("scan angle 10 deg", "scanning"),
        ("angular subtense 5 mrad", "point source"),
        ("focal length 100 mm", "through a lens"),
        ("power 3 W", "second time"),
        ("wavelength 532 nm", "second time"),
        ("mpe 100 W/m2 from another table", "second time"),
        ("divergence 1 mrad", "full divergence"),
        ("beam radius 1 mm", "beam diameter"),
        ("beard 3 mm", "not an input"),
    ] {
        let e = calc_line(&format!("{LINE}, {cell}")).expect_err(cell);
        assert!(e.contains(says), "{cell}: {e}");
    }
    for (from, to, says) in [
        ("50 W/m2", "50 J/m2", "joules"),
        ("50 W/m2", "50 W", "does not fit"),
        ("50 W/m2", "0 W/m2", "above 0"),
        ("5 W", "5", "needs a unit"),
        ("5 W", "-5 W", "above 0"),
        ("5 W", "NaN W", "not an input"),
        ("3 mm 1/e", "3 mm fwhm", "1/e or 1/e2"),
        ("1 mrad 1/e", "0 mrad 1/e", "above 0"),
        ("power 5 W, ", "", "needs power"),
        ("wavelength 1064 nm, ", "", "needs wavelength"),
    ] {
        let e = calc_line(&LINE.replacen(from, to, 1)).expect_err(to);
        assert!(e.contains(says), "{to}: {e}");
    }
}

#[test]
fn a_megawatt_is_not_a_milliwatt() {
    near(val(&LINE.replace("5 W", "5 MW"), "irradiance at exit"), 1e6 * val(LINE, "irradiance at exit"), 1e-12);
    near(val(&LINE.replace("5 W", "5 mW"), "irradiance at exit"), 1e-3 * val(LINE, "irradiance at exit"), 1e-12);
    assert!(calc_line(&LINE.replace("50 W/m2", "50 MW/m2")).is_err());
}

#[test]
fn every_answer_says_what_it_does_not_cover_and_who_signs() {
    let page = std::env::temp_dir().join(format!("wavefront-laser-{}.html", std::process::id()));
    let ps = page.to_string_lossy().into_owned();
    let (code, out) = run(&["sum", &format!("{LINE}, nohd <= 100 m"), "--to", &ps]);
    assert_eq!(code, 3, "{out}");
    let page_text = std::fs::read_to_string(&page).unwrap();
    let (_, js) = run(&["sum", LINE, "--json"]);
    for text in [&out, &page_text, &js] {
        for says in ["a made-up table", "Aversion time", "Viewing optics", "pulses, scanning beams", "ot a laser safety assessment", "laser safety officer"] {
            assert!(text.contains(says), "{says} is not in {text}");
        }
    }
    assert!(page_text.contains("Laser safety officer"));
    let _ = std::fs::remove_file(&page);
    // The same words stand under an answer that is Not checked.
    let (code, out) = run(&["sum", "laser, power 5 W, wavelength 1064 nm, beam diameter 3 mm, full divergence 1 mrad, nohd <= 100 m"]);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("Not checked  nohd: ") && out.contains("no mpe is stated") && out.contains("Not a laser safety assessment"), "{out}");
}
