//! Row 100 (round 5): `wave nyquist pixel .., wavelength .., f number .., mtf >= .., mtf .. at .. lp/mm | curve FILE [, bayer]`.
//! By hand: pixel 5 um: Nyquist 1 / (2 x 0.005 mm) = 100 lp/mm. Wavelength 500 nm, f/4: cutoff 1 / (0.0005 mm x 4) = 500 lp/mm, so
//! x = 0.2, and the best MTF is (2/pi)(acos 0.2 - 0.2 sqrt(0.96)) = 0.63662 x (1.369438 - 0.195959) = 0.63662 x 1.173479 = 0.74706.
//! Pixel 3.45 um, 550 nm, f/2.8: Nyquist 144.93 lp/mm, cutoff 649.35 lp/mm (the Edmund Optics figures of the sensor test: 144.9, 649.4).
//! Bayer: 1 / (4 x 5 um) = 50 lp/mm for red and blue.
//! Curve C: 0:1.0 25:.85 50:.70 75:.55 100:.40 125:.30 150:.20. At 100 it is 0.40 (a sample). Curve D: 0:1 30:.8 60:.6 90:.47 110:.37
//! 140:.25 170:.15; Nyquist 100 lies between 90 (.47) and 110 (.37), and the straight line gives 0.47 - 0.10 x 10/20 = 0.42.
//! Pixel 0.8 um: Nyquist 625 lp/mm, above the cutoff 500 of 500 nm at f/4 (x = 1.25): nothing passes; cutoff over Nyquist 0.80.

mod common;
use common::{wavefront, Dir, Run};

const BASE: &str = "pixel 5 um, wavelength 500 nm, f number 4";
const C: &str = "frequency_lp/mm,mtf\n0,1.0\n25,0.85\n50,0.70\n75,0.55\n100,0.40\n125,0.30\n150,0.20\n";
const D: &str = "frequency_lp/mm,mtf\n0,1\n30,0.8\n60,0.6\n90,0.47\n110,0.37\n140,0.25\n170,0.15\n";

fn go(line: &str) -> Run {
    wavefront(&["nyquist", line])
}

fn curve(text: &str, line: &str) -> Run {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = Dir::new(&format!("nyq-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let f = d.file("lens.csv", text);
    go(&format!("{line}, curve {f}"))
}

#[test]
fn nyquist_cutoff_the_best_possible_mtf_and_the_lens_are_given() {
    let r = go(&format!("{BASE}, mtf >= 0.3, mtf 0.45 at 100 lp/mm"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO nyquist").contains("1 / (2 x 5 um) = 100.00 lp/mm"), "{}", r.out);
    assert!(r.line("INFO diffraction cutoff").contains("1 / (500 nm x 4) = 500.00 lp/mm"), "{}", r.out);
    assert!(r.line("INFO cutoff over nyquist").contains("5.00 (the pixels set the finest detail)"), "{}", r.out);
    let b = r.line("best possible MTF");
    assert!(b.starts_with("PASS ") && b.contains("0.747 for a perfect lens") && b.contains("(margin 0.447)"), "{b}");
    let l = r.line("lens MTF at Nyquist");
    assert!(l.starts_with("PASS ") && l.contains("0.450 at Nyquist 100.00 lp/mm, wanted 0.300 (margin 0.150); stated 0.450 at 100 lp/mm"), "{l}");
    // A lens that is too poor fails by its margin; a wanted value above the diffraction limit fails whatever the lens.
    let r = go(&format!("{BASE}, mtf >= 0.5, mtf 0.45 at 100 lp/mm"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("lens MTF").starts_with("FAIL ") && r.line("lens MTF").contains("(margin -0.050)"), "{}", r.out);
    let r = go(&format!("{BASE}, mtf >= 80 %, mtf 0.45 at 100 lp/mm"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("best possible").starts_with("FAIL ") && r.line("best possible").contains("cannot be met whatever the lens"), "{}", r.out);
    // The Edmund Optics sensor: 3.45 um, 550 nm, f/2.8.
    let r = go("pixel 3.45 um, wavelength 550 nm, f number 2.8, mtf >= 0.3, mtf 0.4 at 144.93 lp/mm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO nyquist").contains("144.93 lp/mm") && r.line("INFO diffraction cutoff").contains("649.35 lp/mm"), "{}", r.out);
}

#[test]
fn a_colour_filter_counts_only_when_stated() {
    let r = go(&format!("{BASE}, mtf >= 0.3, mtf 0.45 at 100 lp/mm"));
    assert!(!r.out.contains("bayer nyquist"), "{}", r.out);
    let r = go(&format!("{BASE}, mtf >= 0.3, mtf 0.45 at 100 lp/mm, bayer"));
    assert_eq!(r.code, 0, "{}", r.out);
    let l = r.line("INFO bayer nyquist");
    assert!(l.contains("1 / (4 x 5 um) = 50.00 lp/mm") && l.contains("green is not given"), "{l}");
}

#[test]
fn a_measured_curve_is_read_on_a_sample_or_bracketed_between_two() {
    let r = curve(C, &format!("{BASE}, mtf >= 0.3"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("lens MTF").contains("0.400 at Nyquist 100.00 lp/mm, wanted 0.300 (margin 0.100); measured 0.400 at 100 lp/mm"), "{}", r.out);
    let r = curve(C, &format!("{BASE}, mtf >= 45 %"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("lens MTF").contains("(margin -0.050)"), "{}", r.out);
    // Between 90 (.47) and 110 (.37): 0.42. Both hold 0.3; both fail 0.5; 0.4 lies between them.
    let r = curve(D, &format!("{BASE}, mtf >= 0.3"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("lens MTF").contains("0.420 at Nyquist") && r.line("lens MTF").contains("straight line between 0.470 at 90 and 0.370 at 110 lp/mm"), "{}", r.out);
    assert_eq!(curve(D, &format!("{BASE}, mtf >= 0.5")).code, 3);
    let r = curve(D, &format!("{BASE}, mtf >= 0.4"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("lens MTF").contains("lies between two samples, 0.370 and 0.470"), "{}", r.out);
    // A curve that stops short of Nyquist, one with a wide step, one that is too short.
    let r = curve("frequency_lp/mm,mtf\n0,1\n25,0.85\n50,0.70\n75,0.55\n", &format!("{BASE}, mtf >= 0.3"));
    assert!(r.code == 5 && r.line("lens MTF").contains("lies outside it; the curve is not extended"), "{}", r.out);
    let r = curve("frequency_lp/mm,mtf\n0,1\n25,0.85\n50,0.70\n75,0.55\n200,0.1\n", &format!("{BASE}, mtf >= 0.3"));
    assert!(r.code == 5 && r.line("lens MTF").contains("more than half the Nyquist frequency apart"), "{}", r.out);
    let r = curve("frequency_lp/mm,mtf\n0,1\n100,0.4\n200,0.1\n", &format!("{BASE}, mtf >= 0.3"));
    assert!(r.code == 5 && r.line("lens MTF").contains("only 3 samples"), "{}", r.out);
}

#[test]
fn numbers_that_do_not_fit_each_other_are_not_checked() {
    // Above what diffraction allows (0.747), or stated at another frequency, or no lens at all.
    let r = go(&format!("{BASE}, mtf >= 0.3, mtf 0.9 at 100 lp/mm"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("lens MTF").contains("more than diffraction allows (0.747 at most"), "{}", r.out);
    let r = go(&format!("{BASE}, mtf >= 0.3, mtf 0.45 at 80 lp/mm"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("lens MTF").contains("stated at 80 lp/mm and the Nyquist frequency is 100.00 lp/mm"), "{}", r.out);
    let r = go(&format!("{BASE}, mtf >= 0.3"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("lens MTF").contains("no lens MTF was given"), "{}", r.out);
    // Pixel 0.8 um: Nyquist 625 lp/mm is above the cutoff of 500. Nothing passes, and an MTF above 0 there does not fit.
    let r = go("pixel 0.8 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 0.1 at 625 lp/mm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("best possible").starts_with("FAIL ") && r.line("best possible").contains("0.000 for a perfect lens at this wavelength and f number (margin -0.300)"), "{}", r.out);
    assert!(r.line("INFO cutoff over nyquist").contains("the lens sets the finest detail"), "{}", r.out);
    assert!(r.line("lens MTF").starts_with("Not checked "), "{}", r.out);
}

#[test]
fn a_cut_curve_harsh_input_and_a_large_curve() {
    let r = curve(C.trim_end_matches('\n'), &format!("{BASE}, mtf >= 0.3"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("whole file").contains("the last line has no line end"), "{}", r.out);
    for (text, why) in [
        ("", "no heading line"),
        ("frequency_lp/mm,mtf\n", "no data rows"),
        ("0,1\n100,0.4\n", "the first line must be a heading"),
        ("frequency_lp/mm,mtf\n100,\n", "blank"),
        ("frequency_lp/mm,mtf\n100,NaN\n", "is not a number"),
        ("frequency_lp/mm,mtf\n100,4\n", "mtf from 0 to 1"),
        ("frequency_lp/mm,mtf\n100,0.4\n100,0.3\n", "stands twice"),
        ("frequency_lp/mm,mtf\n100,0,4\n", "a decimal comma"),
        ("frequency_cy/deg,mtf\n100,0.4\n", "is not converted"),
        ("frequency_lp/mm,mtf_dB\n100,0.4\n", "is not % or a fraction"),
    ] {
        let r = curve(text, &format!("{BASE}, mtf >= 0.3"));
        assert!(r.code == 2 && r.err.contains(why), "{text:?}: {} {}", r.code, r.err);
    }
    for (line, why) in [
        ("pixel 5 um, wavelength 500 nm, f number 4", "nothing is assumed"),
        ("wavelength 500 nm, f number 4, mtf >= 0.3", "nothing is assumed"),
        ("pixel 5 ft, wavelength 500 nm, f number 4, mtf >= 0.3", "in nm, um or mm"),
        ("pixel nan um, wavelength 500 nm, f number 4, mtf >= 0.3", "written pixel 5 um"),
        ("pixel 0 um, wavelength 500 nm, f number 4, mtf >= 0.3", "above 0"),
        ("pixel 5 um, wavelength 500 nm, f number 4 mm, mtf >= 0.3", "has no unit"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 1.5", "above 0 and at most 1"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0", "above 0 and at most 1"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf <= 0.3", "wanted high"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 0.4 at 100 lp/mm, mtf 0.5 at 100 lp/mm", "give one"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 1.4 at 100 lp/mm", "from 0 to 1"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 0.4 at 100 cy/deg", "from 0 to 1"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, colour red", "not part of a nyquist line"),
        ("pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, curve /no/such/file.csv", "/no/such/file.csv"),
    ] {
        let r = go(line);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
    let mut s = String::from("frequency_lp/mm,mtf\n");
    for i in 0..300_000u32 {
        let f = 300. * f64::from(i) / 299_999.;
        s.push_str(&format!("{f},{}\n", 1. - f / 300.));
    }
    let r = curve(&s, &format!("{BASE}, mtf >= 0.3"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("lens MTF").contains("0.667 at Nyquist 100.00 lp/mm"), "{}", r.out);
}

#[test]
fn a_value_given_twice_is_refused() {
    let r = wavefront(&["nyquist", "pixel 5 um, pixel 3 um, wavelength 500 nm, f number 4, mtf >= 0.3, mtf 0.45 at 100 lp/mm"]);
    assert!(r.code == 2 && r.err.contains("pixel is given twice"), "{}{}", r.out, r.err);
}

#[test]
fn no_lens_in_air_is_faster_than_f_0_5() {
    // By hand: f/0.3 at 550 nm would give a cutoff of 1 / (0.00055 x 0.3) = 6061 lp/mm; in air 2 / wavelength = 3636 lp/mm is the most.
    let at = |n: &str| go(&format!("pixel 5 um, wavelength 550 nm, f number {n}, mtf >= 0.3, mtf 0.45 at 100 lp/mm"));
    let r = at("0.3");
    assert!(r.code == 2 && r.err.contains("0.5 or more"), "{}{}", r.out, r.err);
    let r = at("0.5");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO diffraction cutoff").contains("= 3636.36 lp/mm"), "{}", r.out);
}
