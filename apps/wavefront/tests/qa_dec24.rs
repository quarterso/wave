//! The findings of the check of 24 December 2026. Every expected value was worked out by hand or in Python, not by the Rust.

mod common;
use common::{wavefront, Dir};

/// The number behind a result name of `wave calc`, as the program prints it.
fn val(line: &str, name: &str) -> f64 {
    let r = wavefront(&["calc", line]);
    assert_ne!(r.code, 2, "{line}: {}", r.err);
    let l = r.out.lines().find(|l| l.trim_start().starts_with(name)).unwrap_or_else(|| panic!("no {name} in\n{}", r.out));
    l.trim_start()[name.len()..].split_whitespace().next().and_then(|t| t.parse().ok()).unwrap_or_else(|| panic!("no number: {l}"))
}

fn near(got: f64, want: f64) {
    assert!((got - want).abs() < 2e-6, "{got} instead of {want}");
}

#[test]
fn a_space_after_the_last_lens_moves_no_distance_that_is_counted_from_it() {
    // A thin lens of 100 mm has its back focal point 100 mm behind it. The 50 mm after the lens made it 50 mm.
    let l = "train, lens 100 mm, space 50 mm";
    near(val(l, "bfd"), 100.);
    near(val(l, "ffd"), 100.);
    assert_eq!(wavefront(&["calc", &format!("{l}, bfd <= 60 mm")]).code, 3);
    assert_eq!(wavefront(&["calc", &format!("{l}, bfd >= 99 mm")]).code, 0);
    // An object 300 mm before it: 1/s' = 1/100 - 1/300, s' = 150 mm, a real image, also when the line runs on for 200 mm.
    // m = -150/300 = -0.5. With an aperture of 30 mm the cone is 150/30 = 5.
    let l = "train, aperture 30 mm, space 300 mm, lens 100 mm, space 200 mm";
    near(val(l, "image distance"), 150.);
    near(val(l, "magnification"), -0.5);
    near(val(l, "working f number"), 5.);
    // A stop 20 mm behind the last lens has no lens behind it: it is its own exit pupil, 20 mm to the right.
    near(val("train, lens 100 mm, space 20 mm, stop 10 mm, space 30 mm", "exit pupil position"), 20.);
    // The waist of a beam: 99.885426 mm behind the lens (tests/optics.rs), with 30 mm after the lens as well.
    let (short, long) = ("train, wavelength 1064 nm, waist 1 mm, lens 100 mm", "train, wavelength 1064 nm, waist 1 mm, lens 100 mm, space 30 mm");
    near(val(short, "waist distance"), val(long, "waist distance"));
    assert!((val(long, "beam radius at end") - 0.7).abs() < 0.001, "30 mm of the 100 mm to the focus are gone");
}

#[test]
fn a_train_faster_than_any_lens_in_air_is_refused() {
    // 100 / 300 = f/0.33. 100 / 200 = f/0.5 is the end of what can be, and is taken.
    let r = wavefront(&["calc", "train, aperture 300 mm, lens 100 mm, numerical aperture >= 0.8"]);
    assert!(r.code == 2 && r.out.is_empty() && r.err.contains("0.5 or more"), "{}{}", r.out, r.err);
    near(val("train, aperture 200 mm, lens 100 mm", "f number"), 0.5);
    // The same with the stop, and for a near object: at 1:1 the lens of 50 mm works at 100 / 250 = f/0.4.
    assert_eq!(wavefront(&["calc", "train, stop 300 mm, lens 100 mm"]).code, 2);
    assert_eq!(wavefront(&["calc", "train, aperture 250 mm, space 100 mm, lens 50 mm"]).code, 2);
}

/// `wave check` of one spec line against rows that carry the columns orientation, wavelength, defocus and eye.
fn rows(name: &str, spec: &str, rows: &str) -> (i32, String) {
    let d = Dir::new(name);
    let (s, m) = (d.file("spec.csv", &format!("{spec}\n")), d.file("measured.csv", &format!("quantity,frequency,field,value,unit,orientation,wavelength,defocus,eye\n{rows}")));
    let r = wavefront(&["check", &s, &m]);
    (r.code, format!("{}{}", r.out, r.err))
}

#[test]
fn a_file_through_the_focus_is_judged_from_its_row_in_focus() {
    let s = "mtf, 30 lp/mm, field 0.7, >= 0.35";
    let away = "mtf,30 lp/mm,0.7,0.20,,,,0.05 mm,\n";
    // 0.41 in focus holds 0.35, whatever is measured beside the focus, and 0.30 does not, also when a row beside it would hold.
    let (code, out) = rows("tf1", s, &format!("mtf,30 lp/mm,0.7,0.41,,,,0 mm,\n{away}"));
    assert!(code == 0 && out.contains("0.41") && out.contains("rows at a defocus were left out: 1"), "{out}");
    assert_eq!(rows("tf2", s, "mtf,30 lp/mm,0.7,0.30,,,,,\nmtf,30 lp/mm,0.7,0.45,,,,-0.05 mm,\n").0, 3);
    // No row in focus, a defocus that is no number, and a row in focus of the other orientation only.
    assert_eq!(rows("tf3", s, away).0, 5);
    assert_eq!(rows("tf4", s, "mtf,30 lp/mm,0.7,0.41,,,,0 mm,\nmtf,30 lp/mm,0.7,0.20,,,,some,\n").0, 5);
    assert_eq!(rows("tf5", s, "mtf,30 lp/mm,0.7,0.41,,T,,0 mm,\nmtf,30 lp/mm,0.7,0.20,,S,,0.05 mm,\n").0, 5);
    // In focus at 550 nm only: the 0.20 at 650 nm is not left out for it. At one wavelength it is.
    let two = |nm: &str| format!("mtf,30 lp/mm,0.7,0.41,,,550 nm,0 mm,\nmtf,30 lp/mm,0.7,0.20,,,{nm} nm,0.05 mm,\n");
    assert_eq!(rows("tf9", s, &two("650")).0, 5);
    assert_eq!(rows("tf10", s, &two("550")).0, 0);
    // A point that was measured beside the focus only is not dropped from the whole field.
    let s = "luminance, whole field, >= 100 cd/m2";
    assert_eq!(rows("tf6", s, "luminance,,P1,120,cd/m2,,,0 mm,\nluminance,,P2,90,cd/m2,,,0.1 mm,\n").0, 5);
    // Two points in focus are a field, and the 90 beside the focus fails neither.
    let (code, out) = rows("tf7", s, "luminance,,P1,120,cd/m2,,,0 mm,\nluminance,,P2,110,cd/m2,,,0 mm,\nluminance,,P1,90,cd/m2,,,0.1 mm,\n");
    assert!(code == 0 && out.contains("110") && out.contains("rows at a defocus were left out: 1"), "{out}");
    // One point at two places of the focus is still one point, and one point is not the whole field.
    let (code, out) = rows("tf8", s, "luminance,,P1,120,cd/m2,,,0 mm,\nluminance,,P1,90,cd/m2,,,0.1 mm,\n");
    assert!(code == 5 && out.contains("one point is not the whole field"), "{out}");
}

#[test]
fn a_distortion_map_is_not_made_from_rows_out_of_focus() {
    let d = Dir::new("warp-defocus");
    let line = "field is height, field by panel, panel 200 x 200 px, full field 150 px, grid 21 x 21, max error <= 0.5 px";
    let run = |name: &str, defocus: &str| {
        let f = d.file(name, &format!("quantity,frequency,field,value,unit,defocus\ndistortion,,0.25,-1,%,{defocus}\ndistortion,,0.5,-2,%,{defocus}\ndistortion,,1.0,-4,%,{defocus}\n"));
        wavefront(&["warp", &f, line])
    };
    let r = run("away.csv", "0.5 mm");
    assert!(r.code == 2 && r.err.contains("a defocus of 0.5 mm"), "{}{}", r.out, r.err);
    assert_eq!(run("focus.csv", "0 mm").code, 0);
    assert_eq!(run("blank.csv", "").code, 0);
}

#[test]
fn an_eye_may_be_written_with_one_letter() {
    // 11 and 12 mm hold 10 mm, and 9 mm does not.
    let s = "eyebox width, >= 10 mm";
    let two = |l: &str, r: &str| format!("eyebox width,,,11,mm,,,,{l}\neyebox width,,,{r}\n");
    let (code, out) = rows("lr1", s, &two("L", "12,mm,,,,R"));
    assert!(code == 0 && out.contains("left eye: 11 mm") && out.contains("right eye: 12 mm"), "{out}");
    assert_eq!(rows("lr2", s, &two("left", "9,mm,,,,r")).0, 3);
    // L and left are one eye: the right one is missing.
    assert_eq!(rows("lr3", s, &two("L", "11,mm,,,,left")).0, 5);
}

#[test]
fn one_input_flux_serves_both_eyes() {
    // 1000 / 4 = 250 and 900 / 4 = 225 hold 200 nit/lm; 700 / 4 = 175 does not.
    let s = "waveguide efficiency, field 0, >= 200 nit/lm";
    let with = |right: &str, flux: &str| format!("luminance,,0,1000,cd/m2,,,,left\nluminance,,0,{right},cd/m2,,,,right\n{flux}");
    let one = "input flux,,,4,lm,,,,\n";
    let (code, out) = rows("wg1", s, &with("900", one));
    assert!(code == 0 && out.contains("250 nit/lm") && out.contains("225 nit/lm"), "{out}");
    assert_eq!(rows("wg2", s, &with("700", one)).0, 3);
    // Each eye with its own flux: 900 / 5 = 180. A flux for one eye only leaves the other one open.
    assert_eq!(rows("wg3", s, &with("900", "input flux,,,4,lm,,,,left\ninput flux,,,5,lm,,,,right\n")).0, 3);
    assert_eq!(rows("wg4", s, &with("900", "input flux,,,4,lm,,,,left\n")).0, 5);
}

#[test]
fn rows_at_another_wavelength_are_not_held_against_those_of_the_spec() {
    // By hand: 40 nm / 550 nm = 0.072727 waves, (1 - (2 pi 0.072727)^2 / 2)^2 = 0.8021. A ratio of 0.95 at 1064 nm says nothing of
    // it; at 550 nm it does not agree, and so it is with a ratio that names no wavelength.
    let s = "strehl ratio, Marechal at 550 nm, field 0, >= 0.8";
    let rms = "wavefront error rms,,0,40,nm,,550 nm,,\n";
    let ratio = |w: &str| format!("{rms}strehl ratio,,0,0.95,,,{w},,\n");
    let (code, out) = rows("wl1", s, &ratio("1064 nm"));
    assert!(code == 0 && out.contains("0.802"), "{out}");
    assert_eq!(rows("wl2", s, &ratio("550 nm")).0, 5);
    assert_eq!(rows("wl3", s, &ratio("")).0, 5);
    // An rms of 40 nm at 550 nm and a peak to valley of 60 nm at 1064 nm: two measurements. At one wavelength 40 > 60 / 2.
    let pv = |w: &str| format!("{rms}wavefront error peak to valley,,0,60,nm,,{w},,\n");
    assert_eq!(rows("wl4", s, &pv("1064 nm")).0, 0);
    assert_eq!(rows("wl5", s, &pv("550 nm")).0, 5);
    // The row at the wavelength of the spec is the one that is judged: 35 / 550 = 0.0636 and 44 / 550 = 0.08 against 0.07.
    let s = "wavefront error, rms, field 0, <= 0.07 waves at 550 nm";
    let two = |here: &str, there: &str| format!("wavefront error rms,,0,{here},nm,,550 nm,,\nwavefront error rms,,0,{there},nm,,1064 nm,,\n");
    assert_eq!(rows("wl6", s, &two("35", "90")).0, 0);
    assert_eq!(rows("wl7", s, &two("44", "20")).0, 3);
    // Twice at 550 nm, a row that names no wavelength beside it, and none at 550 nm.
    assert_eq!(rows("wl8", s, &format!("{}wavefront error rms,,0,36,nm,,550 nm,,\n", two("35", "90"))).0, 5);
    assert_eq!(rows("wl9", s, &two("35", "90").replace("1064 nm", "")).0, 5);
    assert_eq!(rows("wl10", s, &two("35", "20").replace("550 nm", "633 nm")).0, 5);
    // A limit in nm names no wavelength, so the file must still say which row counts.
    assert_eq!(rows("wl11", "wavefront error, rms, field 0, <= 40 nm", &two("35", "20")).0, 5);
}

#[test]
fn an_autocollimator_reading_that_fails_both_ways_is_a_fail() {
    // 30 arcmin are a tilt of 15 or of 30 arcmin, and both are over 7. 6 arcmin are 3 or 6, both under it by more than 0.4.
    let go = |reading: &str| wavefront(&["measure", &format!("autocollimator reading {reading}, uncertainty 0.4 arcmin, mirror tilt <= 7 arcmin")]);
    let r = go("30 arcmin");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = r.line("FAIL mirror tilt");
    assert!(l.contains("15 arcmin") && l.contains("30 arcmin") && l.contains("both are outside"), "{l}");
    assert_eq!(go("-30 arcmin").code, 3);
    assert_eq!(go("6 arcmin").code, 0);
    // 12 is 6 or 12: one holds and one does not. 6.8 or 3.4: 6.8 is nearer to 7 than 0.4. 0 may be an instrument that did not read.
    for open in ["12 arcmin", "6.8 arcmin", "0 arcmin"] {
        assert_eq!(go(open).code, 5, "{open}");
    }
}

/// `wave dispersion` over D = 17 ps/(nm km), without a modal term, to 0.25 of the bit period (25 ps at 10 Gb/s).
fn fibre(rest: &str) -> common::Run {
    wavefront(&["dispersion", &format!("chromatic dispersion 17 ps/(nm km), modal none, allowed fraction 0.25, {rest}")])
}

#[test]
fn a_signal_narrower_than_light_can_be_never_passes() {
    // In Python: the least rms width at 10 Gb/s and 1550 nm is (1550 nm)^2 x 1e10 / (pi c) = 0.025509 nm. With 0.001 nm the link of
    // 1000 km had 17 x 1000 x hypot(0.0001, 0.001) = 17.085 ps against 25 and passed.
    let far = "source width 0.0001 nm, length 1000 km, bit rate 10 Gb/s, signal bandwidth 1 pm";
    for line in [far.to_string(), format!("{far}, wavelength 1550 nm")] {
        let r = fibre(&line);
        assert_eq!(r.code, 5, "{}{}", r.out, r.err);
        assert!(!r.out.contains("PASS ") && r.line("Not checked dispersion <=").contains("0.025509 nm rms"), "{}", r.out);
    }
    // At 850 nm the least is 0.007671 nm: 0.008 nm is then a width that light can have.
    let near = "source width 0.0001 nm, length 10 km, bit rate 10 Gb/s, signal bandwidth 0.008 nm";
    assert!(fibre(near).line("Not checked dispersion <=").contains("wavelength 850 nm"));
    assert_eq!(fibre(&format!("{near}, wavelength 850 nm")).code, 0);
    // Too wide by itself is a FAIL all the same: 17 x 2000 x 0.001005 = 34 ps.
    assert_eq!(fibre(&far.replace("1000 km", "2000 km")).code, 3);
    assert_eq!(fibre(&format!("{near}, wavelength 1 nm")).code, 2);
}

#[test]
fn a_width_of_a_four_level_code_is_not_taken_for_a_link_that_does_not_say_so() {
    // 0.0128 nm is over half of the least, 0.025509 nm at 10 Gb/s. 100 km: 17 x 100 x 0.0128 = 21.76 ps against 25, and 43.37 with the least.
    let line = |km: &str, width: &str| fibre(&format!("source width 0.0001 nm, length {km} km, bit rate 10 Gb/s, signal bandwidth {width}"));
    let r = line("100", "0.0128 nm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked dispersion <=").contains("four levels"), "{}", r.out);
    assert_eq!(line("100", "0.0128 nm rms").code, 0);
    // 25 km holds with the least too.
    assert_eq!(line("25", "0.0128 nm").code, 0);
}

#[test]
fn a_full_width_is_not_taken_for_an_rms_width() {
    // 25 km at 10 Gb/s: 17 x 25 x hypot(0.0001, 0.0255) = 10.838 ps against 25, and a reach of 57.67 km.
    let line = |width: &str| fibre(&format!("source width 0.0001 nm, length 25 km, bit rate 10 Gb/s, signal bandwidth {width}"));
    let r = line("0.0255 nm");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS dispersion <=").contains("10.838 ps against 25.000 ps") && r.line("INFO longest length").contains("57.67 km"), "{}", r.out);
    // 0.08 nm is wavelength^2 B / c, a full width: 34 ps as it stands, 10.841 ps with its rms. Said to be an rms, it fails.
    let r = line("0.08 nm");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked dispersion <=").contains("10.841 ps"), "{}", r.out);
    assert_eq!(line("0.08 nm rms").code, 3);
}

#[test]
fn the_highest_bit_rate_needs_no_bit_rate_of_the_line() {
    // The width is 0.026 nm at 10 Gb/s and grows with the rate. In Python, from (17 x 10 x 4)^2 + (17 x 10 x 0.026 B / 1e10)^2 =
    // (0.25e12 / B)^2: 367.647 Mb/s for the source of 4 nm, and 23.783 Gb/s for one of 0.0001 nm.
    let line = |source: &str, signal: &str| fibre(&format!("source width {source}, length 10 km{signal}"));
    let r = line("4 nm", "");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked highest bit rate").contains("signal bandwidth 0.026 nm at 10 Gb/s"), "{}", r.out);
    let r = line("4 nm", ", signal bandwidth 0.026 nm at 10 Gb/s");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO highest bit rate").contains("367.647 Mb/s"), "{}", r.out);
    assert!(line("0.0001 nm", ", signal bandwidth 0.026 nm at 10 Gb/s").line("INFO highest bit rate").contains("23.783 Gb/s"));
    // With a bit rate of the line too, the width is worked out for that: 0.0065 nm at 2.5 Gb/s is 0.026 nm at 10.
    let r = line("0.1 nm", ", signal bandwidth 0.0065 nm at 2.5 Gb/s, bit rate 10 Gb/s");
    assert!(r.code == 0 && r.line("INFO chromatic term").contains("the signal 0.026 nm"), "{}{}", r.out, r.err);
    assert_eq!(line("4 nm", ", signal bandwidth 0.026 nm at 10 GHz").code, 2);
}
