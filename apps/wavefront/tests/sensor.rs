//! `wave sensor snr` and `wave sensor match`, held against published examples.

use quarter_report::Answer;
use std::process::Command;
use wavefront::optics::verdict;
use wavefront::sums::calc_line;

fn val(line: &str, name: &str) -> f64 {
    let l = calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"));
    l.value(name).unwrap_or_else(|| panic!("{line}: {name} has no value: {:?}", l.get(name)))
}

fn near(got: f64, want: f64, by: f64) {
    assert!((got - want).abs() <= by, "got {got}, want {want} within {by}");
}

fn answer(line: &str) -> Answer {
    verdict(1, &calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"))).expect("a requirement").answer
}

fn run(args: &[&str]) -> (i32, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(args).output().unwrap();
    (o.status.code().unwrap(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

#[test]
fn the_ccd_equation_of_a_published_problem() {
    // V. Dhillon, University of Sheffield, PHY217 noise problems, problem 2 (opened 2026-12-21): 600 counts/s from the
    // object and 1200 counts/s/pixel of sky for 1000 s at 1.2 e per count, read noise 5 e, dark 2 e/pixel/s, 50 pixels.
    // Its answer: noise 8534 e, SNR 84. In electrons: signal 720000, background 1440000 and dark 2000 in each pixel.
    let l = "snr, signal 720000 e, background 1440000 e, dark 2000 e, read noise 5 e, pixels 50";
    near(val(l, "noise"), 8534., 0.5);
    near(val(l, "snr ratio"), 84., 0.5);
    // Its problem 1: 1000 electrons and no other noise give an SNR of 31.6.
    near(val("snr, signal 1000 e, read noise 0 e, dark 0 e, background 0 e, pixels 1", "snr ratio"), 31.6, 0.05);
}

#[test]
fn best_snr_and_dynamic_range_of_a_measured_camera() {
    // Imatest, sample EMVA 1288 report, Canon EOS 40D, channel 1 at 445 nm (opened 2026-12-21): dark noise 14.0 e, full
    // well 37589 e, SNRmax 45.8 dB, dynamic range 68.3 dB. Channel 2: 15.3 e, 44498 e, 46.5 dB, 69.0 dB.
    for (r, f, snr, dr) in [(14.0, 37589, 45.8, 68.3), (15.3, 44498, 46.5, 69.0)] {
        let l = format!("snr, signal 5000 e, read noise {r} e, dark 0 e, background 0 e, pixels 1, full well {f} e");
        near(val(&l, "best snr"), snr, 0.05);
        near(val(&l, "dynamic range"), dr, 0.05);
    }
}

#[test]
fn snr_by_hand_and_in_photons() {
    // By hand: 5000 / sqrt(5000 + 20 + 3^2) = 5000 / 70.9154 = 70.5065, 20 log10 = 36.965 dB.
    let l = "snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1";
    near(val(l, "snr"), 36.965, 0.001);
    assert_eq!(answer(&format!("{l}, snr >= 40 dB")), Answer::Crossed);
    assert_eq!(answer(&format!("{l}, snr >= 36 dB")), Answer::Held);
    // 10000 photons at 50 % are 5000 electrons.
    near(val("snr, signal 10000 photons, quantum efficiency 50 %, read noise 3 e, dark 20 e, background 0 e, pixels 1", "snr"), val(l, "snr"), 1e-9);
}

#[test]
fn nothing_is_made_up_for_a_missing_noise() {
    for (line, says) in [
        ("snr, signal 5000 e, read noise 3 e, background 0 e, pixels 1", "needs dark"),
        ("snr, signal 5000 e, dark 20 e, background 0 e, pixels 1", "needs read noise"),
        ("snr, read noise 3 e, dark 20 e", "needs signal"),
        ("snr, signal 5000, read noise 3 e, dark 20 e", "e or photons"),
        ("snr, signal 5000 e, read noise 3, dark 20 e, background 0 e, pixels 1", "needs a unit"),
        ("snr, signal 5000 e, read noise 3 photons, dark 20 e, background 0 e, pixels 1", "does not fit"),
        ("snr, signal 5000 photons, read noise 3 e, dark 20 e", "quantum efficiency"),
        ("snr, signal 5000 e, quantum efficiency 60 %, read noise 3 e, dark 20 e", "in it"),
        ("snr, signal 5000 photons, quantum efficiency 160 %, read noise 3 e, dark 20 e", "100 %"),
        ("snr, signal 5000 e, read noise -3 e, dark 20 e, background 0 e, pixels 1", "0 or more"),
        ("snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1.5", "whole number"),
        ("snr, signal 5000 e, read noise 3 e, dark 20 e, dark 20 e", "twice"),
        ("match, pixel 3.45 um, wavelength 550 nm, f number 0.2", "0.5 or more"),
        ("match, pixel 3.45, wavelength 550 nm, f number 2.8", "needs a unit"),
        ("lamp, power 3 W", "not a kind"),
        ("", "empty"),
    ] {
        let e = calc_line(line).expect_err(line);
        assert!(e.contains(says), "{line}: {e}");
    }
}

#[test]
fn a_background_or_a_pixel_count_that_is_not_typed_stops_the_line() {
    // Both only lower the SNR, so a line without them would pass a limit on a number that is too good. By hand:
    // 5000 / sqrt(5000 + 20 + 9) is 36.97 dB; with 1000 e of background, 5000 / sqrt(6029) = 64.394 or 36.177 dB;
    // over 100 pixels without background, 5000 / sqrt(5000 + 100 * 29) = 56.254 or 35.003 dB, below the 36 dB.
    let l = "snr, signal 5000 e, read noise 3 e, dark 20 e";
    for (more, says) in [("", "snr needs background and pixels"), (", pixels 1", "snr needs background:"), (", background 0 e", "snr needs pixels:")] {
        for limit in ["", ", snr >= 36 dB", ", snr >= 40 dB", ", noise <= 80 e"] {
            let line = format!("{l}{more}{limit}");
            let e = calc_line(&line).expect_err(&line);
            assert!(e.contains(says), "{line}: {e}");
        }
        let (code, out) = run(&["sensor", &format!("{l}{more}, snr >= 36 dB")]);
        assert!(code == 2 && !out.contains("PASS"), "{code} {out}");
    }
    near(val(&format!("{l}, background 1000 e, pixels 1"), "snr"), 36.177, 0.001);
    near(val(&format!("{l}, background 0 e, pixels 100"), "snr"), 35.003, 0.001);
    assert_eq!(answer(&format!("{l}, background 0 e, pixels 100, snr >= 36 dB")), Answer::Crossed);
}

#[test]
fn a_full_pixel_and_a_missing_full_well_are_not_checked() {
    assert!(answer("snr, signal 12000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1, full well 10000 e, snr >= 20 dB").why().contains("the pixel is full"));
    assert!(answer("snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1, dynamic range >= 60 dB").why().contains("full well"));
    // Spread over 4 pixels it fits.
    assert_eq!(answer("snr, signal 12000 e, read noise 3 e, dark 20 e, background 0 e, full well 10000 e, pixels 4, snr >= 20 dB"), Answer::Held);
}

#[test]
fn lens_and_sensor_against_edmund_optics() {
    // Edmund Optics, "Limitations on Resolution and Contrast: The Airy Disk", tables 1 and 2 at 520 nm (opened 2026-12-21).
    for (n, airy, cut) in [(2.0, 2.54, 962.), (2.8, 3.55, 687.), (4.0, 5.08, 481.), (8.0, 10.15, 240.), (16.0, 20.30, 120.)] {
        let l = format!("match, pixel 3.45 um, wavelength 520 nm, f number {n}");
        near(val(&l, "airy diameter"), airy, 0.006);
        near(val(&l, "lens cutoff"), cut, 0.6);
    }
    // Its resolution page gives 144.9 lp/mm for 3.45 um and 227.3 lp/mm for 2.2 um (read in a search result, page not opened).
    near(val("match, pixel 3.45 um, wavelength 550 nm, f number 2.8", "nyquist"), 144.9, 0.05);
    near(val("match, pixel 2.2 um, wavelength 550 nm, f number 2.8", "nyquist"), 227.3, 0.05);
    // By hand: 1 / (0.00055 mm * 2.8) = 649.35 lp/mm.
    near(val("match, pixel 3.45 um, wavelength 550 nm, f number 2.8", "lens cutoff"), 649.35, 0.005);
}

#[test]
fn the_command_says_which_one_limits() {
    let (code, out) = run(&["sensor", "match,", "pixel 3.45 um, wavelength 550 nm, f number 2.8, nyquist >= 100 lp/mm"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("above the Nyquist frequency of the sensor, 144.9 lp/mm, by 504.4 lp/mm") && out.contains("the pixels set"), "{out}");
    let (code, out) = run(&["sensor", "match, pixel 1 um, wavelength 550 nm, f number 8, cutoff over nyquist >= 1"]);
    assert_eq!(code, 3, "{out}");
    assert!(out.contains("the lens sets the finest detail"), "{out}");
    let (code, out) = run(&["sensor", "snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1, dynamic range >= 60 dB"]);
    assert_eq!(code, 5, "{out}");
}

#[test]
fn a_file_of_lines_gives_json_a_page_and_the_line_of_a_fault() {
    let dir = std::env::temp_dir().join(format!("wavefront-sensor-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("camera.csv");
    std::fs::write(&p, "# a made-up camera\nsnr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1, snr >= 36 dB\nmatch, pixel 3.45 um, wavelength 550 nm, f number 2.8, airy over pixel <= 1\n").unwrap();
    let ps = p.to_string_lossy().into_owned();
    let page = dir.join("out.html").to_string_lossy().into_owned();
    let (code, out) = run(&["sensor", &ps, "--json", "--to", &page]);
    assert_eq!(code, 3, "{out}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["checks"][0]["result"], "PASS");
    assert_eq!(v["checks"][1]["result"], "FAIL");
    assert!(v["lines"][1]["notes"][0].as_str().unwrap().contains("Nyquist"));
    assert!(std::fs::read_to_string(&page).unwrap().contains("the pixels set the finest detail"));
    std::fs::write(&p, "snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1\nsnr, signal 5000 e\n").unwrap();
    let (code, out) = run(&["sensor", &ps]);
    assert!(code == 2 && out.contains("line 2: snr needs read noise"), "{code} {out}");
    let _ = std::fs::remove_dir_all(&dir);
}
