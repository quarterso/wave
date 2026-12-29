//! `wave calc`: closed-form cases from textbooks, the formula and the source beside each.
//! Conventions as in src/optics.rs: light left to right, a leading space is the object distance, f > 0 converges,
//! R > 0 has its centre to the right, image distance < 0 is a virtual image, magnification < 0 is inverted.

use std::process::Command;
use quarter_report::{Cell, Part};
use wavefront::optics::calc_line;

fn val(line: &str, name: &str) -> f64 {
    let l = calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    l.value(name).unwrap_or_else(|| panic!("{line}: {name} has no value: {:?}", l.get(name)))
}

fn near(got: f64, want: f64, rel: f64) {
    assert!((got - want).abs() <= rel * want.abs().max(1e-12), "got {got}, want {want}");
}

struct Run {
    code: i32,
    out: String,
    err: String,
}

fn wavefront(args: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(args).output().expect("run wavefront");
    Run { code: o.status.code().expect("exit code"), out: String::from_utf8_lossy(&o.stdout).into_owned(), err: String::from_utf8_lossy(&o.stderr).into_owned() }
}

// ---------------------------------------------------------------- row 94: Gaussian beam

#[test]
fn beam_rayleigh_range_and_divergence() {
    // Saleh and Teich eq 3.1-11, 3.1-19: z_R = pi w0^2 / wl = pi (0.5 mm)^2 / 1.064e-3 mm = 738.156 mm;
    // theta = wl / (pi w0) = 0.67736 mrad.
    let l = "beam, wavelength 1064 nm, waist 0.5 mm";
    near(val(l, "rayleigh range"), 738.156_168_6, 1e-9);
    near(val(l, "depth of focus"), 2. * 738.156_168_6, 1e-9);
    near(val(l, "divergence"), 0.677_363_437_8, 1e-9);
    near(val(l, "full divergence"), 2. * 0.677_363_437_8, 1e-9);
}

#[test]
fn beam_m2_shortens_the_rayleigh_range_and_widens_the_angle() {
    // Siegman, Lasers, sec 17.5: an M^2 beam is an embedded Gaussian with wl replaced by M^2 wl.
    let l = "beam, wavelength 1064 nm, waist 0.5 mm, m2 1.3";
    near(val(l, "rayleigh range"), 738.156_168_6 / 1.3, 1e-9);
    near(val(l, "divergence"), 0.677_363_437_8 * 1.3, 1e-9);
}

#[test]
fn beam_at_the_rayleigh_range_is_root_two_wider_and_most_curved() {
    // w(z_R) = sqrt(2) w0, R(z_R) = 2 z_R (Saleh and Teich eq 3.1-8, 3.1-9). Units: 738.1561686 mm given in m.
    let l = "beam, wavelength 1064 nm, waist 0.5 mm, at 0.7381561686 m";
    near(val(l, "beam radius"), 0.5 * 2f64.sqrt(), 1e-9);
    near(val(l, "beam diameter"), 2f64.sqrt(), 1e-9);
    near(val(l, "wavefront radius"), 2. * 738.156_168_6, 1e-9);
}

#[test]
fn beam_wavefront_is_flat_at_the_waist_and_a_limit_on_it_is_not_checked() {
    let l = calc_line("beam, wavelength 1064 nm, waist 0.5 mm, at 0 mm").unwrap();
    assert!(l.get("wavefront radius").unwrap().value.is_err());
    let r = wavefront(&["calc", "beam,", "wavelength 1064 nm, waist 0.5 mm, at 0 mm, wavefront radius >= 1 m"]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("Not checked  wavefront radius: the wavefront is flat at the waist"), "{}", r.out);
}

#[test]
fn beam_in_glass_has_a_longer_rayleigh_range() {
    // z_R = pi n w0^2 / wl with wl in vacuum (Saleh and Teich sec 3.1, medium of index n).
    near(val("beam, wavelength 1064 nm, waist 0.5 mm, index 1.5", "rayleigh range"), 1.5 * 738.156_168_6, 1e-9);
}

// ---------------------------------------------------------------- row 95 and row 34: ABCD train, first-order layout

#[test]
fn thin_lens_real_image() {
    // Hecht eq 5.17 and 5.25: 1/s + 1/s' = 1/f; s = 300, f = 100 gives s' = 150, m = -s'/s = -0.5 (real, inverted).
    let l = "train, space 300 mm, lens 100 mm";
    near(val(l, "image distance"), 150., 1e-12);
    near(val(l, "magnification"), -0.5, 1e-12);
    near(val(l, "efl"), 100., 1e-12);
}

#[test]
fn thin_lens_virtual_image_inside_focal_length() {
    // Hecht sec 5.2.3 (magnifier): s = 50, f = 100 gives s' = 50*100/(50-100) = -100 (virtual), m = +2 (upright).
    let l = "train, space 50 mm, lens 100 mm";
    near(val(l, "image distance"), -100., 1e-12);
    near(val(l, "magnification"), 2., 1e-12);
}

#[test]
fn diverging_lens_gives_a_small_upright_virtual_image() {
    // s = 100, f = -50: s' = 100*(-50)/(100+50) = -33.333, m = 1/3.
    let l = "train, space 100 mm, lens -50 mm";
    near(val(l, "image distance"), -100. / 3., 1e-12);
    near(val(l, "magnification"), 1. / 3., 1e-12);
    near(val(l, "efl"), -50., 1e-12);
}

#[test]
fn object_at_the_focal_point_images_at_infinity_and_is_not_checked() {
    let l = calc_line("train, space 100 mm, lens 100 mm, image distance <= 500 mm").unwrap();
    assert!(l.get("image distance").unwrap().value.is_err());
    let r = wavefront(&["calc", "train,", "space 100 mm, lens 100 mm, image distance <= 500 mm"]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("image is at infinity"), "{}", r.out);
}

#[test]
fn two_thin_lenses_focal_lengths() {
    // Hecht eq 6.2 and 6.3/6.4: 1/f = 1/f1 + 1/f2 - d/(f1 f2) = 1/100 + 1/100 - 50/10000 -> f = 66.667;
    // b.f.l. = f (f1 - d) / f1 = 33.333; f.f.l. = f (f2 - d) / f2 = 33.333.
    let l = "train, lens 100 mm, space 50 mm, lens 100 mm";
    near(val(l, "efl"), 200. / 3., 1e-12);
    near(val(l, "bfd"), 100. / 3., 1e-12);
    near(val(l, "ffd"), 100. / 3., 1e-12);
}

#[test]
fn afocal_telescope_has_no_focal_length() {
    // Keplerian telescope: d = f1 + f2 makes C = 0 (Hecht sec 5.7.7).
    let l = calc_line("train, lens 100 mm, space 150 mm, lens 50 mm").unwrap();
    assert!(l.get("efl").unwrap().value.as_ref().unwrap_err().contains("afocal"));
}

#[test]
fn thick_biconvex_lens_by_surfaces_matches_the_lensmakers_formula() {
    // Hecht eq 6.2: 1/f = (n-1)[1/R1 - 1/R2 + (n-1) d / (n R1 R2)], n = 1.5, R1 = 50, R2 = -50, d = 5 -> f = 50.847458;
    // Hecht eq 6.3 b.f.l. = f (1 - (n-1) d / (n R1)) = 49.152542.
    let l = "train, surface 50 mm to 1.5, space 5 mm, surface -50 mm to 1";
    near(val(l, "efl"), 50.847_457_627, 1e-9);
    near(val(l, "bfd"), 50.847_457_627 * (1. - 0.5 * 5. / 75.), 1e-9);
}

#[test]
fn ending_in_glass_gives_no_focal_length() {
    let l = calc_line("train, surface 50 mm to 1.5").unwrap();
    assert!(l.get("efl").unwrap().value.as_ref().unwrap_err().contains("another medium"));
}

#[test]
fn f_number_and_numerical_aperture() {
    // N = f / D = 100 / 25 = 4; image space NA at infinite conjugate in air = sin(atan(D / 2f)) = 0.124035 (about 1/(2N)).
    let l = "train, aperture 25 mm, lens 100 mm";
    near(val(l, "f number"), 4., 1e-12);
    near(val(l, "numerical aperture"), 0.124_034_734_6, 1e-9);
    // At magnification 0 the working f-number is the f-number.
    near(val(l, "working f number"), 4., 1e-12);
}

#[test]
fn gaussian_beam_focused_by_a_thin_lens() {
    // Saleh and Teich eq 3.2-9 to 3.2-13 with the waist at the lens (z = 0): r = z_R / f, w0' = w0 / sqrt(1 + r^2),
    // waist at z' = f r^2 / (1 + r^2). wl = 1064 nm, w0 = 1 mm, f = 100 mm: w0' = 0.0338488 mm at 99.8854 mm.
    let l = "train, wavelength 1064 nm, waist 1 mm, lens 100 mm";
    near(val(l, "waist after"), 0.033_848_764_29, 1e-8);
    near(val(l, "waist distance"), 99.885_426_12, 1e-9);
    // Siegman eq 17.2: at the lens the beam still has its input radius.
    near(val(l, "beam radius at end"), 1., 1e-9);
}

#[test]
fn a_beam_is_not_followed_through_a_surface() {
    let l = calc_line("train, wavelength 1064 nm, waist 1 mm, surface 50 mm to 1.5, space 5 mm, surface -50 mm to 1").unwrap();
    assert!(l.get("waist after").unwrap().value.is_err());
}

// ---------------------------------------------------------------- row 90: fibre

#[test]
fn step_index_fibre_na_v_and_cutoff() {
    // Saleh and Teich eq 9.1-4, 9.2-5, 9.2-9: NA = sqrt(n1^2 - n2^2) = 0.124639; V = 2 pi a NA / wl = 2.07150;
    // cutoff = 2 pi a NA / 2.405 = 1335.06 nm; acceptance half angle asin(NA) = 7.1599 deg.
    let l = "fibre, core index 1.4682, cladding index 1.4629, core radius 4.1 um, wavelength 1550 nm";
    near(val(l, "numerical aperture"), 0.124_638_798_1, 1e-9);
    near(val(l, "v number"), 2.071_501_630, 1e-9);
    near(val(l, "cutoff wavelength"), 1335.063_421, 1e-9);
    near(val(l, "acceptance angle"), 7.159_897_315, 1e-9);
    // Marcuse 1977: w/a = 0.65 + 1.619 V^-1.5 + 2.879 V^-6 -> 5.04079 um.
    near(val(l, "mode field radius"), 5.040_785_271, 1e-9);
}

#[test]
fn fibre_single_mode_check_fails_above_cutoff_v() {
    // At 1310 nm V = 2.0715 * 1550/1310 = 2.451 > 2.405: not single mode.
    let r = wavefront(&["calc", "fibre,", "core index 1.4682, cladding index 1.4629, core radius 4.1 um, wavelength 1310 nm, v number <= 2.405"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("FAIL"), "{}", r.out);
    // V outside the fit's range: the mode field is not given.
    let l = calc_line("fibre, core index 1.48, cladding index 1.46, core radius 25 um, wavelength 850 nm").unwrap();
    assert!(l.get("mode field radius").unwrap().value.is_err());
}

// ---------------------------------------------------------------- row 89: coupling

#[test]
fn coupling_offset_mismatch_and_tilt() {
    // Marcuse 1977: equal modes w, offset d: eta = exp(-(d/w)^2); w = 5 um, d = 1 um -> 96.0789 %.
    near(val("coupling, mode radius 5 um, offset 1 um", "efficiency"), 100. * (-0.04f64).exp(), 1e-12);
    // Mismatch only: (2 w1 w2 / (w1^2 + w2^2))^2 = (40/41)^2 = 95.1814 %.
    near(val("coupling, mode radius 5 um, second mode radius 4 um", "efficiency"), 100. * (40f64 / 41.).powi(2), 1e-12);
    // Tilt only, equal modes: exp(-(pi n w theta / wl)^2), w = 5 um, theta = 0.5 deg, wl = 1550 nm -> 99.22093 %.
    near(val("coupling, mode radius 5 um, tilt 0.5 deg, wavelength 1550 nm", "efficiency"), 99.220_934_69, 1e-9);
    // Loss in dB: -10 log10(0.960789) = 0.17372 dB.
    near(val("coupling, mode radius 5 um, offset 1 um", "loss"), 0.4 * std::f64::consts::LOG10_E, 1e-12);
}

#[test]
fn perfect_match_couples_everything() {
    near(val("coupling, mode radius 5 um", "efficiency"), 100., 1e-12);
    assert!(val("coupling, mode radius 5 um", "loss").abs() < 1e-12);
}

// ---------------------------------------------------------------- refusals and the file form

#[test]
fn bad_lines_are_refused_with_a_reason() {
    for (line, says) in [
        ("train, space 100 mm, lens 0 mm", "focal length 0"),
        ("beam, wavelength 1064 nm, waist 0.5 mm, m2 0.8", "1 or more"),
        ("beam, wavelength 1064, waist 0.5 mm", "needs a unit"),
        ("beam, waist 0.5 mm", "needs wavelength"),
        ("fibre, core index 1.46, cladding index 1.47, core radius 4 um, wavelength 1550 nm", "above the cladding"),
        ("lamp, power 3 W", "not a kind"),
        ("beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 1 deg", "does not fit"),
        ("beam, wavelength 1064 nm, waist 0.5 mm, spot size >= 1 mm", "not a result"),
        ("coupling, mode radius 5 um, tilt 1 deg", "needs the wavelength"),
        ("beam, wavelength 1064 nm, waist 0,5 mm", "decimal comma"),
        ("beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 0,5 m", "decimal comma"),
    ] {
        let e = calc_line(line).expect_err(line);
        assert!(e.contains(says), "{line}: {e}");
    }
}

#[test]
fn design_file_pass_fail_and_not_checked() {
    let dir = std::env::temp_dir().join(format!("wavefront-optics-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("design.csv");
    std::fs::write(
        &p,
        "# a made-up laser line\n\
         beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 700 mm\n\
         train, space 300 mm, lens 100 mm, image distance 149 .. 151 mm\n\
         train, space 100 mm, lens 100 mm, magnification >= -1\n\
         coupling, mode radius 5 um, offset 1 um, efficiency >= 98 %\n",
    )
    .unwrap();
    let ps = p.to_string_lossy().into_owned();
    let r = wavefront(&["calc", &ps]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("PASS         line 2 beam rayleigh range"), "{}", r.out);
    assert!(r.out.contains("PASS         line 3 train image distance"), "{}", r.out);
    assert!(r.out.contains("Not checked  line 4 train magnification"), "{}", r.out);
    assert!(r.out.contains("FAIL         line 5 coupling efficiency"), "{}", r.out);
    let j = wavefront(&["calc", &ps, "--json"]);
    let v: serde_json::Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["checks"].as_array().unwrap().len(), 4);
    assert_eq!(v["checks"][2]["result"], "Not checked");
    std::fs::write(&p, "beam, wavelength 1064 nm\n").unwrap();
    let bad = wavefront(&["calc", &ps]);
    assert_eq!(bad.code, 2);
    assert!(bad.err.contains("line 1: beam needs waist"), "{}", bad.err);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_front_focal_distance_does_not_move_with_the_object() {
    // The front focal point of a thin 100 mm lens lies 100 mm in front of it, whether the object stands at 300 mm or nowhere.
    near(val("train, lens 100 mm", "ffd"), 100., 1e-12);
    near(val("train, space 300 mm, lens 100 mm", "ffd"), 100., 1e-12);
    near(val("train, space 100 mm, space 200 mm, lens 100 mm", "ffd"), 100., 1e-12);
    // The two lenses above (33.333 mm) with an object at 70 mm.
    near(val("train, space 70 mm, lens 100 mm, space 50 mm, lens 100 mm", "ffd"), 100. / 3., 1e-12);
    let r = wavefront(&["calc", "train, space 300 mm, lens 100 mm, ffd >= 90 mm"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn a_limit_between_the_two_apertures_of_a_fast_lens_is_not_called() {
    // f/1: the thin lens gives sin(atan(0.5)) = 0.447214, a lens that keeps the sine condition 1 / (2 x 1) = 0.5.
    let run = |limit: &str| wavefront(&["calc", &format!("train, aperture 100 mm, lens 100 mm, numerical aperture {limit}")]);
    let r = run(">= 0.5");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("0.447214 by the straight edge ray") && r.out.contains("0.5 for a lens that keeps the sine condition"), "{}", r.out);
    assert_eq!(run("<= 0.46").code, 5);
    assert_eq!(run(">= 0.44").code, 0);
    assert_eq!(run("<= 0.5").code, 0);
    assert_eq!(run(">= 0.51").code, 3);
    // A fibre has one aperture, sqrt(n1^2 - n2^2), and is judged by it: 0.124639.
    assert_eq!(wavefront(&["calc", "fibre, core index 1.4682, cladding index 1.4629, core radius 4.1 um, wavelength 1550 nm, numerical aperture >= 0.125"]).code, 3);
}

// ---------------------------------------------------------------- the report

/// A saved or copied calculation has the line as typed and every value that the window shows, with its unit.
#[test]
fn a_report_of_a_line_has_the_line_and_every_value() {
    let line = "beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm";
    let (r, _) = wavefront::optics::design("calc line", line).unwrap();
    let (page, plain) = (quarter_report::page::page(&r), r.plain());
    for says in ["738.156169 mm", "1476.312337 mm", "0.677363 mrad", "1.354727 mrad", "waist 0.5 mm"] {
        assert!(page.contains(says) && plain.contains(says), "{says} is not in {plain}");
    }
    assert!(plain.contains(&format!("Line 1 as typed: {line}")) && plain.contains("Line 1 divergence: 0.677363 mrad"), "{plain}");
    // The workbook has the numbers as numbers.
    let sheet = r.parts.iter().find_map(|p| if let Part::Sheet(t) = p { Some(t) } else { None }).expect("a sheet for the workbook");
    assert!(sheet.rows.iter().any(|row| row[1] == Cell::from("rayleigh range") && matches!(&row[2], Cell::Shown(v, _) if (v - 738.156_169).abs() < 1e-5) && row[3] == Cell::from("mm")), "{sheet:?}");
    // Without a limit nothing was held against anything, and a quantity without a value says why.
    let (r, _) = wavefront::optics::design("calc line", "train, space 200 mm, lens 100 mm").unwrap();
    let (page, plain) = (quarter_report::page::page(&r), r.plain());
    assert!(plain.contains("Line 1 efl: 100 mm") && plain.contains("Line 1 virtual image distance: none: the image is real"), "{plain}");
    assert!(page.contains("nothing there was held against anything") && !page.contains("Nothing was left unchecked"), "{page}");
}

/// A report over an older one is swapped in whole and the old one is never written into, so that a full disk or a quit
/// cannot leave half of a report. A second name for the old file keeps its text.
#[test]
fn a_report_over_an_old_one_is_not_written_into_it() {
    let dir = std::env::temp_dir().join(format!("wavefront-over-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let example = |n: &str| format!("{}/example/{n}", env!("CARGO_MANIFEST_DIR"));
    let calc = vec!["calc".to_string(), "beam, wavelength 1064 nm, waist 0.5 mm".to_string()];
    let check = vec!["check".to_string(), example("vr-lens-spec.csv"), example("vr-lens-measured.csv")];
    for (k, mut args) in [calc, check].into_iter().enumerate() {
        let (to, keep) = (dir.join(format!("{k}.html")), dir.join(format!("{k}-keep.html")));
        std::fs::write(&to, "the old report").unwrap();
        std::fs::hard_link(&to, &keep).unwrap();
        args.extend(["--to".to_string(), to.display().to_string()]);
        let out = wavefront::run(&args);
        assert_eq!(std::fs::read_to_string(&keep).unwrap(), "the old report", "{}", out.stderr);
        assert!(std::fs::read_to_string(&to).unwrap().contains("<html"), "{}", out.stderr);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
