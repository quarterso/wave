//! Row 139 (round 5): `wave linewidth SPECTRUM.csv, background .., fwhm <= .., resolving power >= ..`. Made-up spectrum, by hand.
//! 15 samples, 0.1 nm apart: 499.3:0 499.4:2 499.5:10 499.6:30 499.7:55 499.8:75 499.9:90 500.0:100 500.1:90 500.2:75 500.3:55 500.4:30
//! 500.5:10 500.6:2 500.7:0. Half maximum 50. Right crossing between 500.3 (55) and 500.4 (30): 500.3 + 0.1 x (55 - 50) / (55 - 30) = 500.32;
//! the left one 499.68. FWHM = 0.64 nm. Bracket: inside 500.3 - 499.7 = 0.6, outside 500.4 - 499.6 = 0.8. Seven samples are at or above 50.
//! Centre 500.0; resolving power 500 / 0.64 = 781.25, between 500 / 0.8 = 625 and 500 / 0.6 = 833.33.
//! With background 10: height 90, half 45; 55 - 10 = 45 sits on it, so the crossings are 499.7 and 500.3: FWHM 0.6, same bracket.

mod common;
use common::{wavefront, Dir, Run};

const S: &str = "wavelength_nm,intensity\n499.3,0\n499.4,2\n499.5,10\n499.6,30\n499.7,55\n499.8,75\n499.9,90\n500.0,100\n500.1,90\n500.2,75\n500.3,55\n500.4,30\n500.5,10\n500.6,2\n500.7,0\n";

fn go(text: &str, rest: &str) -> Run {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let d = Dir::new(&format!("lw-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let f = d.file("s.csv", text);
    wavefront(&["linewidth", &f, rest])
}

#[test]
fn the_width_is_found_between_samples_with_its_bracket_and_judged_by_it() {
    let r = go(S, "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO line").contains("height 100 at 500 nm, half maximum 50, 7 samples at or above it"), "{}", r.out);
    assert!(r.line("INFO fwhm").contains("0.64 nm (between 0.6 and 0.8 nm); centre 500 nm; resolving power 781.25 (between 625 and 833.333333)"), "{}", r.out);
    let l = r.line("fwhm <= 0.9 nm");
    assert!(l.starts_with("PASS ") && l.contains("the whole bracket holds (margin at least 0.1 nm)"), "{l}");
    // 0.7 lies inside 0.6 .. 0.8: Not checked. 0.5 is below all of it: FAIL.
    let r = go(S, "background none, fwhm <= 0.7 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("fwhm <= 0.7 nm").contains("the limit lies inside the bracket"), "{}", r.out);
    let r = go(S, "background none, fwhm <= 0.5 nm");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("fwhm <= 0.5 nm").starts_with("FAIL ") && r.line("fwhm <= 0.5 nm").contains("margin -0.1 nm at best"), "{}", r.out);
    // The unit of the limit: 800 pm is 0.8 nm and holds; 0.0009 um is 0.9 nm.
    assert_eq!(go(S, "background none, fwhm <= 800 pm").code, 0);
    assert_eq!(go(S, "background none, fwhm <= 0.0009 um").code, 0);
}

/// 0.1 nm apart up to 503 nm, and nothing from 501 to 502 nm: a higher line may stand there.
#[test]
fn a_spectrum_with_a_hole_gives_no_width() {
    let tail = |lost: std::ops::Range<i32>| (8..=30).filter(|i| !lost.contains(i)).fold(S.to_string(), |s, i| s + &format!("{:.1},0\n", 500. + f64::from(i) / 10.));
    assert_eq!(go(&tail(0..0), "background none, fwhm <= 0.9 nm").code, 0);
    let r = go(&tail(11..20), "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured from 501 to 502 nm"), "{}", r.out);
}

#[test]
fn resolving_power_and_the_background_are_stated_and_used() {
    assert_eq!(go(S, "background none, resolving power >= 600").code, 0);
    assert_eq!(go(S, "background none, resolving power >= 800").code, 5);
    assert_eq!(go(S, "background none, resolving power >= 900").code, 3);
    let r = go(S, "background 10, fwhm <= 0.9 nm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("INFO line").contains("height 90") && r.line("INFO line").contains("half maximum 45"), "{}", r.out);
    assert!(r.line("INFO fwhm").contains("0.6 nm (between 0.6 and 0.8 nm)"), "{}", r.out);
    assert!(r.out.contains("background 10 taken off every sample"), "{}", r.out);
    let r = go(S, "background minimum, fwhm <= 0.9 nm");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("the lowest sample, 0, taken off every sample"), "{}", r.out);
    let r = go(S, "background none");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("no limit was typed"), "{}", r.out);
}

#[test]
fn a_cut_line_two_lines_too_few_samples_and_no_line_are_not_checked() {
    // The file ends at 500.3, where the signal is still above half maximum.
    let cut_edge = S.split("500.4,30").next().unwrap().to_string();
    let r = go(&cut_edge, "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the line is cut by the edge of the file") && r.out.contains("long-wavelength side"), "{}", r.out);
    let r = go(&S.replacen("499.3,0\n499.4,2\n499.5,10\n499.6,30\n499.7,55\n499.8,75\n499.9,90\n", "", 1), "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("short-wavelength side"), "{}", r.out);
    // A second line, 60 / 100 / 60 at 500.9 to 501.1.
    let two = format!("{S}500.8,0\n500.9,60\n501.0,100\n501.1,60\n501.2,0\n");
    let r = go(&two, "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("another line reaches half maximum (50)"), "{}", r.out);
    // Coarse: one sample at or above half maximum.
    let r = go("wavelength_nm,intensity\n499.2,0\n499.6,30\n500.0,100\n500.4,30\n500.8,0\n", "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("only 1 samples at or above half maximum"), "{}", r.out);
    // Nothing above the background.
    let r = go("wavelength_nm,intensity\n499.2,5\n499.6,5\n500.0,5\n500.4,5\n500.8,5\n", "background minimum, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("there is no line above it"), "{}", r.out);
    // The last row without its line end: not used, the file is Not checked.
    let r = go(S.trim_end_matches('\n'), "background none, fwhm <= 0.9 nm");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("whole file").contains("the last line has no line end"), "{}", r.out);
}

#[test]
fn harsh_files_and_lines_are_refused() {
    for (text, why) in [
        ("", "no heading line"),
        ("wavelength_nm,intensity\n", "no data rows"),
        ("500,1\n501,2\n", "the first line must be a heading"),
        ("wavelength_nm,intensity\n500,\n", "blank"),
        ("wavelength_nm,intensity\n500,NaN\n", "is not a number"),
        ("wavelength_nm,intensity\n500,1e999\n", "is not a number"),
        ("wavelength_nm,intensity\n500,1\n500,2\n", "stands twice"),
        ("wavelength_nm,intensity\n500,1,5\n", "a decimal comma"),
        ("wavelength_cm,intensity\n500,1\n", "is not nm, um or pm"),
        ("wavelength_nm,intensity,colour\n500,1,2\n", "nothing is skipped in silence"),
    ] {
        let r = go(text, "background none, fwhm <= 0.9 nm");
        assert!(r.code == 2 && r.err.contains(why), "{text:?}: {} {}", r.code, r.err);
    }
    for (line, why) in [
        ("fwhm <= 0.9 nm", "never assumed"),
        ("background none, background 1, fwhm <= 0.9 nm", "given twice"),
        ("background loud, fwhm <= 0.9 nm", "none, minimum, or a number"),
        ("background none, fwhm <= 0.9 mm", "nm, um or pm"),
        ("background none, fwhm <= 0 nm", "above 0"),
        ("background none, resolving power >= 100 nm", "plain number"),
        ("background none, gain >= 3", "not a quantity of linewidth"),
        ("background none, colour red", "not an input of linewidth"),
    ] {
        let r = go(S, line);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{line}: {} {}", r.code, r.err);
    }
}

#[test]
fn a_spectrum_of_three_hundred_thousand_samples() {
    let mut s = String::from("wavelength_nm,intensity\n");
    for i in 0..300_000u32 {
        let x = 400. + 200. * f64::from(i) / 299_999.;
        s.push_str(&format!("{x},{}\n", 1000. * (-4. * 2f64.ln() * (x - 500.).powi(2) / 4.).exp()));
    }
    let r = go(&s, "background none, fwhm <= 2.5 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = r.line("INFO fwhm");
    let v: f64 = l.split("INFO fwhm: ").nth(1).unwrap().split_whitespace().next().unwrap().parse().unwrap();
    assert!((v - 2.).abs() < 1e-3, "{l}");
}
