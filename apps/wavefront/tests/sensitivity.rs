//! Row 81 (round 8): `wave sensitivity medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness error normal
//! sigma 5 nm, reflectance <= 1.28 %, yield >= 68 %, confidence 95 %, trials 20000, seed 7`. The layer of wave layer: quarter wave 99.6377 nm, nominal
//! reflectance ((1.52 - 1.9044)/(1.52 + 1.9044))^2 = 1.2601 % (a minimum, so the slope there is 0). The random numbers are splitmix64 (state += 0x9E3779B97F4A7C15,
//! two xorshift-multiply rounds, u = ((x >> 11) + 0.5)/2^53) and Box-Muller; the sums below were done a second way with a Python
//! program of the same recipe (22 December), not the Rust one:
//!   sigma 5 nm, limit 1.28 %, 20000 trials, seed 7: 13839 pass, 69.195 %, Wilson at 95 % (z 1.959964): 68.552 % to 69.831 %; mean R 1.279 %, highest seen 1.556 %.
//!   uniform +-8 nm, the same: 12890 pass, 64.450 %, 63.784 % to 65.111 %.  Seeds 1 and 2, 10000 trials, sigma 5: 6783 and 6902 pass.
//!   sigma 2 % of the thickness (1.992754 nm), seed 9, 10000 trials: 9880 pass, 98.800 %, 98.567 % to 98.995 %.
//!   Band 450 .. 650 step 50, sigma 3, limit 2 %, 5000 trials, seed 3: 4991 pass, 99.820 %, 99.658 % to 99.905 %; nominal worst 1.620 % (at 450 nm).
//!   Wilson with every trial passing (n 10000): lower bound n/(n + z^2) = 99.962 %; with none passing, the upper bound is 0.038 %.
//!   Thickness 90 nm: nominal 1.331 %, slope -0.015 % per nm.

mod common;
use common::{wavefront, Run};

const LAYER: &str = "medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm";

fn go(rest: &str) -> Run {
    wavefront(&["sensitivity", &format!("{LAYER}, {rest}")])
}

const A: &str = "thickness error normal sigma 5 nm, reflectance <= 1.28 %, confidence 95 %, trials 20000, seed 7";

#[test]
fn yield_with_its_sampling_interval_as_part_of_the_verdict() {
    let r = go(&format!("{A}, yield >= 68 %"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let y = r.line("PASS ");
    assert!(y.contains("yield >= 68.000 % (reflectance <= 1.280 %) at 95 % confidence") && y.contains("yield 69.195 % (13839 of 20000), sampling interval 68.552 % to 69.831 % at 95 % confidence (seed 7)") && y.contains("the whole interval is at or above the required yield (margin 0.552 % on its lower end)"), "{y}");
    assert!(r.line("medium 1, layer 1.38").contains("medium 1, layer 1.38, substrate 1.52; thickness 99.638 nm (a quarter wave, none was typed); quarter wave at 550 nm is 99.638 nm"), "{}", r.out);
    assert!(r.line("random trials").contains("20000 trials, seed 7, thickness error normal, sigma 5 nm; reflectance at the design wavelength in each trial"), "{}", r.out);
    assert!(r.line("nominal").contains("reflectance 1.260 % at the nominal thickness; the change per nm of thickness at the design wavelength is 0.000 % per nm"), "{}", r.out);
    assert!(r.line("mean reflectance").contains("mean reflectance 1.279 %; the highest seen in the trials 1.556 % (the highest seen is not a bound); 13839 of 20000 trials within 1.280 %"), "{}", r.out);
    // Above the interval: FAIL. Inside it: the trials are too few to tell.
    let r = go(&format!("{A}, yield >= 70 %"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("the whole interval is below the required yield (margin -0.169 % on its upper end)"), "{}", r.out);
    let r = go(&format!("{A}, yield >= 69 %"));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the required yield lies inside the interval: the number of trials is too small to tell. More trials narrow it"), "{}", r.out);
}

#[test]
fn the_verdict_changes_exactly_at_the_ends_of_the_interval() {
    // Lower end 68.5515 %, upper end 69.8311 %.
    assert_eq!(go(&format!("{A}, yield >= 68.55 %")).code, 0);
    assert_eq!(go(&format!("{A}, yield >= 68.56 %")).code, 5);
    assert_eq!(go(&format!("{A}, yield >= 69.83 %")).code, 5);
    assert_eq!(go(&format!("{A}, yield >= 69.84 %")).code, 3);
}

#[test]
fn the_same_seed_repeats_and_another_seed_gives_other_trials() {
    let spec = "thickness error normal sigma 5 nm, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %, trials 10000";
    let (a, b) = (go(&format!("{spec}, seed 1")), go(&format!("{spec}, seed 1")));
    assert_eq!(a.out, b.out);
    assert!(a.out.contains("(6783 of 10000)"), "{}", a.out);
    assert!(go(&format!("{spec}, seed 2")).out.contains("(6902 of 10000)"));
    // Seed 1 and 10000 trials when none are typed, and both are printed.
    let r = go("thickness error normal sigma 5 nm, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %");
    assert!(r.out.contains("(6783 of 10000)") && r.out.contains("seed 1)") && r.out.contains("10000 trials, seed 1"), "{}", r.out);
}

#[test]
fn the_confidence_sets_the_width_of_the_interval() {
    let spec = "thickness error normal sigma 5 nm, reflectance <= 1.28 %, yield >= 60 %, trials 10000, seed 1";
    for (c, lo, hi) in [("90", "67.057", "68.593"), ("99", "66.615", "69.021"), ("99.9", "66.274", "69.347")] {
        let r = go(&format!("{spec}, confidence {c} %"));
        assert_eq!(r.code, 0, "{}", r.out);
        assert!(r.line("PASS ").contains(&format!("sampling interval {lo} % to {hi} % at {c} % confidence")), "{c}: {}", r.out);
    }
}

#[test]
fn a_uniform_error_and_an_error_in_percent_of_the_thickness() {
    let r = go("thickness error uniform 8 nm, reflectance <= 1.28 %, yield >= 60 %, confidence 95 %, trials 20000, seed 7");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("yield 64.450 % (12890 of 20000), sampling interval 63.784 % to 65.111 %"), "{}", r.out);
    assert!(r.line("random trials").contains("uniform, from -8 to +8 nm"), "{}", r.out);
    let r = go("thickness error normal sigma 2 %, reflectance <= 1.28 %, yield >= 90 %, confidence 95 %, trials 10000, seed 9");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("yield 98.800 % (9880 of 10000), sampling interval 98.567 % to 98.995 %"), "{}", r.out);
    assert!(r.line("random trials").contains("normal, sigma 1.992754 nm"), "{}", r.out);
}

#[test]
fn all_pass_or_none_pass_and_the_interval_still_has_a_width() {
    let spec = "confidence 95 %, thickness error normal sigma 0.001 nm, reflectance <= 1.3 %";
    let r = go(&format!("{spec}, yield >= 99.9 %"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("yield 100.000 % (10000 of 10000), sampling interval 99.962 % to 100.000 %") && r.line("PASS ").contains("(margin 0.062 % on its lower end)"), "{}", r.out);
    // 99.97 % is above the lower end: all the trials passed, and that still does not show it.
    let r = go(&format!("{spec}, yield >= 99.97 %"));
    assert_eq!(r.code, 5, "{}", r.out);
    // Nominal 1.26 % is over a limit of 1 %: no trial passes.
    let r = go("confidence 95 %, thickness error normal sigma 0.5 nm, reflectance <= 1 %, yield >= 50 %");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("yield 0.000 % (0 of 10000), sampling interval 0.000 % to 0.038 %"), "{}", r.out);
}

#[test]
fn a_band_takes_the_highest_reflectance_of_each_trial_and_a_thickness_can_be_typed() {
    let r = go("band 450 .. 650 nm, step 50 nm, thickness error normal sigma 3 nm, reflectance <= 2 %, yield >= 99 %, confidence 95 %, trials 5000, seed 3");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS ").contains("yield 99.820 % (4991 of 5000), sampling interval 99.658 % to 99.905 %"), "{}", r.out);
    assert!(r.line("random trials").contains("highest reflectance over the band in each trial"), "{}", r.out);
    assert!(r.line("nominal").contains("reflectance 1.620 % at the nominal thickness"), "{}", r.out);
    assert!(r.line("mean reflectance").contains("mean reflectance 1.639 %; the highest seen in the trials 2.133 %"), "{}", r.out);
    let r = go("thickness 90 nm, thickness error normal sigma 2 nm, reflectance <= 2 %, yield >= 99.9 %, confidence 95 %, trials 10000, seed 5");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("thickness 90.000 nm").contains("thickness 90.000 nm (as typed)"), "{}", r.out);
    assert!(r.line("nominal").contains("reflectance 1.331 % at the nominal thickness; the change per nm of thickness at the design wavelength is -0.015 % per nm"), "{}", r.out);
}

#[test]
fn an_error_that_could_make_the_thickness_zero_is_refused() {
    let tail = "reflectance <= 2 %, yield >= 90 %, confidence 95 %, trials 100";
    let r = go(&format!("thickness error normal sigma 19.93 nm, {tail}"));
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("not below a fifth of the thickness, 99.637681 nm"), "{}", r.err);
    assert_ne!(go(&format!("thickness error normal sigma 19.9 nm, {tail}")).code, 2);
    let r = go(&format!("thickness error uniform 100 nm, {tail}"));
    assert_eq!(r.code, 2, "{}", r.out);
    assert!(r.err.contains("not below the thickness"), "{}", r.err);
    assert_ne!(go(&format!("thickness error uniform 99 nm, {tail}")).code, 2);
}

#[test]
fn nothing_is_assumed_and_bad_input_is_refused_with_exit_code_2() {
    let full = "thickness error normal sigma 5 nm, reflectance <= 1.28 %, yield >= 68 %, confidence 95 %, trials 100";
    for (gone, why) in [
        ("thickness error normal sigma 5 nm, ", "needs the error of the thickness"),
        ("reflectance <= 1.28 %, ", "none of them is assumed"),
        ("yield >= 68 %, ", "none of them is assumed"),
        ("confidence 95 %, ", "none of them is assumed"),
    ] {
        let r = go(&full.replace(gone, ""));
        assert_eq!(r.code, 2, "{gone}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{gone}: {}", r.err);
    }
    for (a, b) in [("medium index 1, ", ""), ("layer index 1.38, ", ""), ("substrate index 1.52, ", ""), ("design wavelength 550 nm", "thickness 99 nm")] {
        let r = wavefront(&["sensitivity", &format!("{LAYER}, {full}").replace(a, b)]);
        assert_eq!(r.code, 2, "{a}: {}{}", r.out, r.err);
        assert!(r.err.contains("nothing is assumed"), "{a}: {}", r.err);
    }
    for (extra, why) in [
        ("medium index 0.5", "from 1 to 100"),
        ("layer index 1.38 i", "from 1 to 100"),
        ("substrate index", "needs a number"),
        ("layer index 1.4", "layer index is given twice"),
        ("thickness error uniform 2 nm", "thickness error is given twice"),
        ("thickness error gaussian 1 nm", "the error is written"),
        ("thickness error normal sigma 0 nm", "above 0"),
        ("thickness error normal sigma 1", "the error is in nm or um"),
        ("confidence 97 %", "90 %, 95 %, 99 % or 99.9 %"),
        ("confidence 95", "90 %, 95 %, 99 % or 99.9 %"),
        ("trials 50", "from 100 to 5000000"),
        ("trials 6000000", "from 100 to 5000000"),
        ("trials 150.5", "from 100 to 5000000"),
        ("seed -1", "whole number from 0"),
        ("seed 1.5", "whole number from 0"),
        ("yield <= 95 %", "a yield takes >="),
        ("reflectance >= 2 %", "written reflectance <= 2 %"),
        ("yield >= 95", "its unit"),
        ("yield >= 120 %", "from 0 to 100 %"),
        ("band 450 .. 650 nm", "a band needs its step"),
        ("band 450 .. 650 nm, step 70 nm", "does not reach the end of the band exactly"),
        ("band 650 .. 450 nm, step 50 nm", "rises from a wavelength above 0"),
        ("gloss 5", "is not an input of sensitivity"),
        ("thickness -5 nm", "above 0"),
    ] {
        let r = go(&format!("{full}, {extra}"));
        assert_eq!(r.code, 2, "{extra}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{extra}: {}{}", r.out, r.err);
    }
    let r = wavefront(&["sensitivity"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("wave sensitivity:"), "{}", r.out);
    let r = wavefront(&["sensitivity", &format!("{LAYER}, {full}, yield >= 60 %"), "--json"]);
    assert_eq!(r.code, 2, "yield twice: {}{}", r.out, r.err);
    let r = wavefront(&["sensitivity", &format!("{LAYER}, {A}, yield >= 68 %"), "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"PASS\"") && r.out.contains("\"exit_code\":0"), "{}", r.out);
}
