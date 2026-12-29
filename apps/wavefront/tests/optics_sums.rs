//! `wave sum exposure, light, polarisation, retarder, radius, housing`: against numbers worked out apart from this code, in
//! Python, on 2026-12-22 (the formulas are in the head of each source file).

use quarter_report::Answer;
use wavefront::optics::{verdict, Line};
use wavefront::sums::calc_line;

fn ok(line: &str) -> Line {
    calc_line(line).unwrap_or_else(|e| panic!("{line}: {e}"))
}

/// Every named value of the line, to one part in a million.
fn is(line: &str, want: &[(&str, f64)]) -> Line {
    let l = ok(line);
    for (name, w) in want {
        let got = l.value(name).unwrap_or_else(|| panic!("{line}: {name} has no value"));
        assert!((got - w).abs() <= 1e-6 * w.abs().max(1e-3), "{line}: {name} is {got}, want {w}");
    }
    l
}

fn refused(line: &str, why: &str) {
    match calc_line(line) {
        Ok(_) => panic!("{line}: was taken"),
        Err(e) => assert!(e.contains(why), "{line}: {e}"),
    }
}

fn answer(line: &str) -> Answer {
    verdict(1, &ok(line)).unwrap().answer
}

const PIXEL: &str = "exposure, signal 40000 e/s, background 100 e/s, dark 2 e/s, read noise 3 e, full well 10000 e, fill 70 %";

#[test]
fn exposure_from_full_well_and_snr() {
    is(&format!("{PIXEL}, target snr 30 dB"), &[("longest exposure", 174.55488), ("snr at longest", 38.42328), ("shortest exposure", 25.286203), ("longest over shortest", 6.903167)]);
    is(&format!("{PIXEL}, time 100 ms"), &[("well used", 40.102)]);
    let l = ok(&format!("{PIXEL}, time 100 ms"));
    assert!((l.value("snr at time").unwrap() - 35.9998).abs() < 1e-4 && (l.value("dynamic range").unwrap() - 68.9367).abs() < 1e-4);
    assert_eq!(answer(&format!("{PIXEL}, target snr 30 dB, shortest exposure <= 30 ms")), Answer::Held);
    assert_eq!(answer(&format!("{PIXEL}, longest exposure >= 30 ms")), Answer::Held);
    assert_eq!(answer(&format!("{PIXEL}, target snr 30 dB, shortest exposure <= 20 ms")), Answer::Crossed);
}

/// A dim scene behind a small well: no one exposure does both, and it says so. A pixel that is full has no SNR.
#[test]
fn exposure_that_cannot_be_done() {
    let dim = "exposure, signal 500 e/s, background 0 e/s, dark 0 e/s, read noise 5 e, full well 2000 e, fill 50 %";
    let l = is(&format!("{dim}, target snr 40 dB"), &[("longest exposure", 2000.), ("shortest exposure", 20049.875621), ("longest over shortest", 0.09975124224)]);
    assert!(l.notes.iter().any(|n| n.contains("No single exposure does both")), "{:?}", l.notes);
    let l = ok(&format!("{dim}, time 5 s, snr at time >= 10 dB"));
    assert_eq!(l.value("well used").unwrap(), 125.);
    assert!(l.value("snr at time").is_none());
    assert_ne!(verdict(1, &l).unwrap().answer, Answer::Held);
    refused(&dim.replace("50 %", "120 %"), "fill");
    refused(&dim.replace("signal 500 e/s", "signal 0 e/s"), "signal");
}

#[test]
fn light_of_one_wavelength() {
    is("light, 5 mW, wavelength 530 nm", &[("luminous flux", 2.943739), ("efficacy", 588.747724)]);
    is("light, 5 mW, wavelength 532 nm, cone 30 deg, distance 2 m", &[("luminous intensity", 14.080922679), ("illuminance", 3.52023067), ("efficacy", 602.92919)]);
    is("light, 100 lm, cone 60 deg, distance 2 m, source diameter 1.1283791671 mm", &[("luminous intensity", 118.794867), ("illuminance", 29.698717), ("luminance", 1.18794867e8)]);
    // And back: from what a meter shows to the source.
    is("light, 300 lx, distance 3 m, wavelength 555 nm", &[("luminous intensity", 2700.), ("irradiance", 300. / 683.002)]);
    is("light, 200 nit, source diameter 10 mm, efficacy 683.002 lm/W", &[("luminous intensity", 200. * std::f64::consts::PI * 25e-6), ("radiance", 200. / 683.002)]);
    // A wavelength between two of the curve: the 1 nm table of CIE 1924 has 0.88496 at 532 nm. Within 0.3 %.
    let k = ok("light, 1 W, wavelength 532 nm").value("efficacy").unwrap();
    assert!((k / 604.4310891 - 1.).abs() < 0.003, "{k}");
}

#[test]
fn light_of_a_spectrum() {
    let p = std::env::temp_dir().join(format!("wavefront-light-{}.csv", std::process::id()));
    let put = |t: &str| std::fs::write(&p, t).unwrap();
    let line = format!("light, 100 mW, spectrum {}, luminous flux >= 50 lm", p.display());
    let led = "wavelength (nm), power\n500, 0\n510, 20\n520, 80\n530, 100\n540, 60\n550, 15\n560, 0\n";
    put(led);
    is(&line, &[("efficacy", 559.376779), ("luminous flux", 55.9376779)]);
    assert_eq!(answer(&line), Answer::Held);
    // The same file without its last line has power outside of it; without its last line end it may be cut. Neither gives lumens.
    for t in [led.replace("560, 0\n", ""), led.trim_end().to_string()] {
        put(&t);
        let l = ok(&line);
        assert!(l.value("luminous flux").is_none(), "{t}");
        assert_eq!(l.value("radiant power").unwrap(), 100.);
        assert_ne!(verdict(1, &l).unwrap().answer, Answer::Held);
    }
    for (bad, why) in [(led.replace("530, 100\n540, 60\n", ""), "wider than 10 nm"), (led.replace("520, 80", "520, -80"), "0 or more"), (led.replace("520, 80", "510, 80"), "go up"), (led.replace("520, 80", "520, x"), "not a number")] {
        put(&bad);
        refused(&line, why);
    }
    // A line every nanometre, and none from 526 to 534 nm: under the 10 nm that are allowed, and still a hole at the peak.
    let fine = (500..=560).filter(|w| !(527..534).contains(w)).fold("wavelength (nm), power\n".to_string(), |s, w| s + &format!("{w}, {}\n", 30 - i32::abs(w - 530)));
    put(&fine);
    refused(&line, "no line from 526 to 534 nm");
    let _ = std::fs::remove_file(&p);
}

/// What is missing is said, and never guessed.
#[test]
fn light_without_what_it_needs() {
    let l = ok("light, 5 mW, luminous flux >= 1 lm");
    assert!(l.value("luminous flux").is_none() && l.value("luminous intensity").is_none());
    assert_ne!(verdict(1, &l).unwrap().answer, Answer::Held);
    assert!(ok("light, 100 lm, cone 60 deg, distance 4 mm, source diameter 1 mm").value("illuminance").is_none(), "too near for the square of the distance");
    refused("light, 5 mW, wavelength 1064 nm", "outside of 380 to 780 nm");
    refused("light, 5 mW, wavelength 532 nm, efficacy 300 lm/W", "one of");
    refused("light, 5 mW, 3 lm, wavelength 532 nm", "second time");
    refused("light, 5 mW, efficacy 900 lm/W", "683");
    refused("light, wavelength 532 nm", "start from");
    refused("light, 5 kg, wavelength 532 nm", "not a number of light");
}

#[test]
fn a_chain_of_polarising_parts() {
    is("polarisation, light linear 0 deg, retarder 60 deg at 30 deg", &[("transmission", 100.), ("s1", 0.625), ("s2", 0.2165063509), ("s3", 0.75), ("azimuth", 9.5533028), ("ellipticity", 24.2951889)]);
    let l = ok("polarisation, light linear 0 deg, retarder 60 deg at 30 deg, polariser 70 deg, retarder 90 deg at 10 deg");
    for (n, w) in [("transmission", 33.0195), ("s1", -0.469846), ("s2", -0.171010), ("s3", -0.866025), ("azimuth", -80.), ("ellipticity", -30.)] {
        let got = l.value(n).unwrap();
        assert!((got - w).abs() < 1e-4, "{n}: {got}, want {w}");
    }
    // Malus, crossed, and a polariser that is not perfect.
    is("polarisation, light linear 0 deg, polariser 30 deg", &[("transmission", 75.), ("azimuth", 30.)]);
    is("polarisation, light unpolarised, polariser 0 deg, polariser 45 deg, polariser 90 deg", &[("transmission", 12.5)]);
    is("polarisation, light linear 90 deg, polariser 0 deg extinction 1000", &[("transmission", 0.1)]);
    // Linear at 45 deg through a quarter plate with its fast axis at 0 is left circular; at -45 deg it is right circular.
    is("polarisation, light linear 45 deg, retarder 90 deg at 0 deg", &[("s3", -1.), ("ellipticity", -45.), ("phase of y before x", -90.)]);
    is("polarisation, light linear -45 deg, retarder 90 deg at 0 deg", &[("s3", 1.), ("ellipticity", 45.)]);
    is("polarisation, light linear 10 deg, retarder 180 deg at 30 deg", &[("azimuth", 50.)]);
    is("polarisation, light linear 10 deg, rotator 25 deg", &[("azimuth", 35.)]);
    is("polarisation, light right circular, depolariser 40 %", &[("degree of polarisation", 60.), ("transmission", 100.)]);
}

#[test]
fn a_chain_that_says_less() {
    let l = ok("polarisation, light linear 0 deg, polariser 90 deg");
    assert!(l.value("transmission").unwrap() < 1e-9);
    assert!(l.value("azimuth").is_none() && l.value("s1").is_none());
    let l = ok("polarisation, light unpolarised, retarder 90 deg at 0 deg");
    assert!(l.value("azimuth").is_none() && l.value("ellipticity").is_none() && l.value("amplitude x").is_none());
    assert_eq!(answer("polarisation, light linear 0 deg, polariser 45 deg, transmission >= 49 %"), Answer::Held);
    assert_eq!(answer("polarisation, light linear 0 deg, polariser 45 deg, transmission >= 51 %"), Answer::Crossed);
    refused("polarisation, polariser 45 deg", "starts with the light");
    refused("polarisation, light linear 0 deg", "no part");
    refused("polarisation, light stokes 1 1 1 0, polariser 45 deg", "no light has");
    refused("polarisation, light linear 0 deg, retarder 90 deg", "should read");
    refused("polarisation, light linear 0 deg, mirror 45 deg", "not a part");
    refused("polarisation, light linear 0 deg, polariser 45 deg extinction 0.5", "extinction");
}

#[test]
fn a_waveplate_and_its_tolerance() {
    is("retarder, quarter, wavelength 633 nm, birefringence 0.00902, order 0, thickness tolerance 0 um", &[("thickness", 17.544346), ("retardance", 90.), ("retardance error", 0.)]);
    let l = ok("retarder, quarter, wavelength 633 nm, birefringence 0.00902, thickness 17.5 um, thickness tolerance 0.1 um, second wavelength 650 nm, second birefringence 0.009");
    for (n, w) in [("retardance", 89.772512), ("retardance error", 0.740474), ("min over max", 97.448307), ("thickness for 1 degree", 0.194937), ("error at second wavelength", 2.7692308 + 0.4984615)] {
        let got = l.value(n).unwrap();
        assert!((got - w).abs() < 1e-5, "{n}: {got}, want {w}");
    }
    is("retarder, half, wavelength 589 nm, birefringence 0.00911, order 0, thickness tolerance 0 um", &[("thickness", 32.32711306), ("leakage", 0.)]);
    is("retarder, half, retardance 175 deg, retardance tolerance 0 deg", &[("leakage", 0.190265)]);
    is("retarder, half, retardance 178 deg, retardance tolerance 1 deg", &[("retardance error", 3.), ("leakage", 0.06852326)]);
    // An order of ten, and three quarters of a wave, which turns the other way.
    is("retarder, quarter, retardance 3690 deg, retardance tolerance 0 deg", &[("retardance error", 0.)]);
    assert!(is("retarder, quarter, retardance 270 deg, retardance tolerance 0 deg", &[("retardance error", 0.)]).notes[0].contains("other way"));
    // A tolerance of a whole wave is no waveplate at all.
    is("retarder, half, retardance 180 deg, retardance tolerance 400 deg", &[("retardance error", 180.), ("leakage", 100.)]);
    assert_eq!(answer("retarder, half, retardance 178 deg, retardance tolerance 1 deg, leakage <= 0.05 %"), Answer::Crossed);
    refused("retarder, quarter, wavelength 633 nm, birefringence 0.00902, thickness tolerance 0 um", "needs thickness");
    refused("retarder, wavelength 633 nm, birefringence 0.00902, order 0, thickness tolerance 0 um", "quarter or half");
    refused("retarder, half, retardance 178 deg, retardance tolerance 1 deg, order 0", "stands alone");
}

const SPH: &str = "radius, spherometer, convex, ring radius 20 mm, sag 0.5 mm, ball diameter 0 mm, ring error 0.005 mm, sag error 0.002 mm";

#[test]
fn a_radius_that_was_measured() {
    is(&format!("{SPH}, nominal 400 mm"), &[("radius", 400.25), ("least radius", 398.458196), ("largest radius", 402.056254)]);
    assert!((ok(&format!("{SPH}, nominal 400 mm")).value("deviation").unwrap() - 0.514064).abs() < 1e-6);
    is(&SPH.replace("ball diameter 0", "ball diameter 6"), &[("radius", 397.25)]);
    is(&SPH.replace("ball diameter 0", "ball diameter 6").replace("convex", "concave"), &[("radius", 403.25)]);
    is("radius, interferometer, cat eye 10 mm, confocal 410.2 mm, position error 0.01 mm", &[("radius", 400.2), ("least radius", 400.18), ("largest radius", 400.22)]);
    let l = ok("radius, test plate, plate radius 100 mm, aperture 40 mm, fringes 3, wavelength 546 nm");
    let got = l.value("radius difference").unwrap();
    assert!((got - 39.7336).abs() < 1e-3, "{got}");
    assert_eq!(answer(&format!("{SPH}, nominal 400 mm, deviation <= 1 %")), Answer::Held);
    assert_eq!(answer(&format!("{SPH}, nominal 400 mm, deviation <= 0.5 %")), Answer::Crossed);
}

#[test]
fn a_radius_that_cannot_be_told() {
    refused(&SPH.replace("convex, ", ""), "convex or concave");
    refused(&SPH.replace("sag 0.5 mm", "sag 25 mm"), "larger than the ring");
    refused(&SPH.replace("sag error 0.002", "sag error 0.5"), "as large as the sag");
    refused("radius, sag 1 mm", "needs one of");
    refused("radius, interferometer, cat eye 10 mm, confocal 10.01 mm, position error 0.01 mm", "no farther apart");
    // Flat within the fringes counted: no radius.
    assert!(ok("radius, test plate, plate radius 10 m, aperture 10 mm, fringes 10, wavelength 546 nm, radius difference <= 1 mm").value("radius difference").is_none());
    assert_ne!(answer("radius, test plate, plate radius 10 m, aperture 10 mm, fringes 10, wavelength 546 nm, radius difference <= 1 mm"), Answer::Held);
}

const CELL: &str = "housing, glass diameter 50 mm, gap 0.05 mm, glass expansion 7.1 ppm/K, housing expansion 23.6 ppm/K, assembled 20 C, coldest -40 C, warmest 60 C";

#[test]
fn a_glass_in_a_housing() {
    let l = ok(&format!("{CELL}, bond expansion 200 ppm/K"));
    for (n, w) in [("gap at coldest", 0.0251792), ("gap at warmest", 0.0665472), ("smallest gap", 0.0251792), ("largest gap", 0.0665472), ("decentre", 0.0665472), ("bond thickness", 2.338435)] {
        let got = l.value(n).unwrap();
        assert!((got - w).abs() < 1e-6, "{n}: {got}, want {w}");
    }
    assert_eq!(answer(&format!("{CELL}, smallest gap >= 0.02 mm")), Answer::Held);
    // Tighter: the cold housing squeezes the glass, and that breaks the limit.
    let tight = CELL.replace("gap 0.05", "gap 0.01");
    let l = is(&tight, &[("smallest gap", -0.01476416)]);
    assert!(l.notes.iter().any(|n| n.contains("squeezes")), "{:?}", l.notes);
    assert_eq!(answer(&format!("{tight}, smallest gap >= 0 mm")), Answer::Crossed);
    // A housing that grows less than the glass is tight when warm, and no such bond helps.
    let l = ok(&format!("{}, bond expansion 200 ppm/K", CELL.replace("23.6", "1.2")));
    assert!(l.value("gap at warmest").unwrap() < l.value("gap at coldest").unwrap());
    assert!(l.value("bond thickness").is_none());
    refused(&CELL.replace("7.1 ppm/K", "7.1 1/K"), "ppm/K");
    refused(&CELL.replace("coldest -40", "coldest 30"), "upwards");
    refused(&CELL.replace("coldest -40", "coldest -300"), "-273.15");
}

/// 400.25 mm, and with its errors anything from 398.458 to 402.056 mm: that does not show 400 mm or more.
#[test]
fn a_radius_nearer_to_its_limit_than_its_errors_is_not_checked() {
    let open = |line: String| match answer(&line) {
        Answer::NotChecked(why) => assert!(why.contains("the radius lies between 398.4") && why.contains("and 402.0"), "{line}: {why}"),
        a => panic!("{line}: {a:?}"),
    };
    open(format!("{SPH}, radius >= 400 mm"));
    open(format!("{SPH}, radius <= 400.5 mm"));
    open(format!("{SPH}, radius >= 401 mm"));
    assert_eq!(answer(&format!("{SPH}, radius >= 398 mm")), Answer::Held);
    assert_eq!(answer(&format!("{SPH}, radius <= 403 mm")), Answer::Held);
    assert_eq!(answer(&format!("{SPH}, radius >= 403 mm")), Answer::Crossed);
}
