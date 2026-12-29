//! Row 141 (round 9): `wave snr spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm,
//! optical efficiency 40 %, quantum efficiency 80 %, dark current 5 e/s, read noise 8 e, integration time 0.2 s, pixels 1, full well 100000 e, snr >= 100`.
//! Worked in Python on 22 December (ref/snr.py), with h = 6.62607015e-34 and c = 299792458:
//!   E = h c / 550 nm = 3.6117e-19 J.  Omega = pi / (1 + 4 x 16) = 0.0483322 sr, G = 25e-6 x 1e-3 x Omega = 1.2083e-9 m2 sr.
//!   photons per second = 1e-3 / E x G x 0.1 = 334551.1; x 0.4 x 0.8 = 107056.4 e/s; in 0.2 s: S = 21411.3, dark D = 1, read R2 = 64, variance 21476.3, snr 146.104
//!   (43.293 dB), shares 99.697 %, 0.005 %, 0.298 %; the time for an snr of 100: 0.094007 s.  Charge 21412.3 e, 21.412 % of 100000.
//!   The same light in photons (2.7688e15 ph/(s m2 sr nm)): S = 21411.5.  An etendue of 1.2083e-9 m2 sr typed: S = 21411.2.  Per cm2: 1e-7 W/(cm2 sr nm) is the same.
//!   Flux 5e-17 W/nm, dark 5 e/s, read 8 e, 10 s: S 44.3, D 50, R2 64, snr 3.520993 (10.933 dB), read noise leads at 40.430 %, time for 3: 7.995438 s, for 5: 16.850915 s.
//!   Dark 500 e/s and read 2 e instead: D 5000, dark shot noise leads at 99.043 %, snr 0.6235.
//!   2 s instead of 0.2 s: 214122.7 e in the pixel, 214.123 % of the well, snr 462.6 (53.305 dB) that is false.  4 pixels: D 4, R2 256, snr 145.445, charge 5353.8 e.

mod common;
use common::{wavefront, Run};

const RAD: &str = "spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm";
const DET: &str = "optical efficiency 40 %, quantum efficiency 80 %, dark current 5 e/s, read noise 8 e, integration time 0.2 s, pixels 1, full well 100000 e";

fn go(line: &str) -> Run {
    wavefront(&["snr", line])
}

#[test]
fn the_chain_from_radiance_to_snr_and_the_noise_that_leads() {
    let r = go(&format!("{RAD}, {DET}, snr >= 100, signal >= 20000 e, throughput >= 32 %, well fill <= 80 %"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO photons").contains("334551.1 per second in one pixel's band of 0.1 nm (spectral radiance x etendue; photon energy 3.6117e-19 J at 550 nm); slit width 25 um x height 1000 um x 0.048332 sr (f/4: pi / (1 + 4 N^2)) = 1.2083e-9 m2 sr"), "{}", r.out);
    assert!(r.line("INFO throughput").contains("optical 40 % x quantum 80 % = 32.000 % of the photons become electrons: 107056.4 e per second"), "{}", r.out);
    assert!(r.line("INFO signal").contains("21411.3 e in 0.2 s (in 1 pixel(s))"), "{}", r.out);
    assert!(r.line("INFO noise").contains("variance 21476.3 e2: photon shot 21411.3 (99.697 %), dark shot 1 (0.005 %), read 64 (0.298 %); total 146.5 e rms; leads: photon shot noise (99.697 %)"), "{}", r.out);
    assert!(r.line("INFO well").contains("21412.3 e in one pixel of the full well 100000 e: 21.412 % full"), "{}", r.out);
    let s = r.line("PASS snr");
    assert!(s.contains("snr 146.1 (43.293 dB), margin 46.104306; the integration time for an snr of 100 is 0.094007 s (this signal, dark current and read noise; 0.2 s typed); photon shot noise leads"), "{s}");
    assert!(r.line("PASS signal").contains("signal 21411.3 e (margin 1411.3 e)"), "{}", r.out);
    assert!(r.line("PASS throughput").contains("throughput 32.000 % (optical x quantum; margin 0.000 %)"), "{}", r.out);
    assert!(r.line("PASS well fill").contains("21.412 % of the full well (margin 58.588 %)"), "{}", r.out);
    // In dB, the same limit.
    let r = go(&format!("{RAD}, {DET}, snr >= 40 dB"));
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS snr >= 40 dB").contains("snr 146.1 (43.293 dB)"), "{}", r.out);
    // A limit just past: FAIL with the time that would do it.
    let r = go(&format!("{RAD}, {DET}, snr >= 148"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL snr").contains("margin -1.895694;"), "{}", r.out);
    let r = go(&format!("{RAD}, {DET}, signal >= 21800 e, throughput >= 32.1 %, well fill <= 20 %"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL signal").contains("signal 21411.3 e (margin -388.7 e)"), "{}", r.out);
    assert!(r.line("FAIL throughput").contains("margin -0.100 %"), "{}", r.out);
    assert!(r.line("FAIL well fill").contains("21.412 % of the full well (margin -1.412 %)"), "{}", r.out);
}

#[test]
fn the_same_light_in_other_units_and_an_etendue_typed() {
    let det = DET;
    let r = go(&format!("spectral radiance 2.7688e15 ph/(s m2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm, {det}, signal >= 21000 e"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO signal").contains("21411.5 e in 0.2 s"), "{}", r.out);
    let r = go(&format!("spectral radiance 1e-7 W/(cm2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm, {det}, signal >= 21000 e"));
    assert!(r.line("INFO signal").contains("21411.3 e in 0.2 s"), "{}", r.out);
    // Widths in mm and um, the bandwidth in pm, the time in ms, the radiance in mW over m2 / sr / nm.
    let r = go(&format!("spectral radiance 1 mW/m2/sr/nm, wavelength 0.55 um, slit width 0.025 mm, slit height 1000 um, f number 4, pixel bandwidth 100 pm, {}, signal >= 21000 e", DET.replace("0.2 s", "200 ms")));
    assert!(r.line("INFO signal").contains("21411.3 e in 0.2 s"), "{}{}", r.out, r.err);
    let r = go(&format!("spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, etendue 1.2083e-9 m2 sr, pixel bandwidth 0.1 nm, {det}, snr >= 100"));
    assert!(r.line("INFO signal").contains("21411.2 e in 0.2 s"), "{}", r.out);
    assert!(r.line("INFO photons").contains("etendue 1.2083e-9 m2 sr, as typed"), "{}", r.out);
    let r = go(&format!("spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, etendue 1.2083e-3 mm2 sr, pixel bandwidth 0.1 nm, {det}, snr >= 100"));
    assert!(r.line("INFO signal").contains("21411.2 e in 0.2 s"), "{}", r.out);
}

#[test]
fn a_flux_and_which_noise_leads() {
    let flux = "spectral flux 5e-17 W/nm, wavelength 550 nm, pixel bandwidth 0.1 nm, optical efficiency 40 %, quantum efficiency 80 %";
    let r = go(&format!("{flux}, dark current 5 e/s, read noise 8 e, integration time 10 s, pixels 1, full well 100000 e, snr >= 3"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO noise").contains("leads: read noise (40.430 %)"), "{}", r.out);
    assert!(r.line("PASS snr").contains("snr 3.520993 (10.933 dB), margin 0.520993; the integration time for an snr of 3 is 7.995438 s"), "{}", r.out);
    let r = go(&format!("{flux}, dark current 5 e/s, read noise 8 e, integration time 10 s, pixels 1, full well 100000 e, snr >= 5"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL snr").contains("the integration time for an snr of 5 is 16.850915 s (this signal, dark current and read noise; 10 s typed); read noise leads"), "{}", r.out);
    // The time it names does reach the limit: with it the snr is 5.
    let r = go(&format!("{flux}, dark current 5 e/s, read noise 8 e, integration time 16.850915 s, pixels 1, full well 100000 e, snr >= 4.9999"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = go(&format!("{flux}, dark current 500 e/s, read noise 2 e, integration time 10 s, pixels 1, full well 100000 e, snr >= 0.5"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO noise").contains("leads: dark shot noise (99.043 %)"), "{}", r.out);
    // Four pixels add their read noise and their dark.
    let r = go(&format!("{RAD}, {}, snr >= 145", DET.replace("pixels 1", "pixels 4")));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO noise").contains("dark shot 4 ") && r.line("INFO noise").contains("read 256 "), "{}", r.out);
    assert!(r.line("PASS snr").contains("snr 145.4"), "{}", r.out);
    assert!(r.line("INFO well").contains("5353.8 e in one pixel"), "{}", r.out);
}

#[test]
fn a_full_pixel_gives_no_snr() {
    let r = go(&format!("{RAD}, {}, snr >= 100, signal >= 1000 e, well fill <= 80 %", DET.replace("0.2 s", "2 s")));
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("INFO well").contains("214122.7 e in one pixel of the full well 100000 e: 214.123 % full (the pixel is full)"), "{}", r.out);
    assert!(r.line("Not checked snr").contains("the pixel is full (214122.7 e of 100000 e): its signal is clipped and the snr of 53.305 dB would be false"), "{}", r.out);
    assert!(r.line("Not checked signal").contains("the signal is clipped"), "{}", r.out);
    assert!(r.line("FAIL well fill").contains("214.123 % of the full well (margin -134.123 %); the pixel is full"), "{}", r.out);
    // Exactly full is full.
    let r = go(&format!("{RAD}, {}, snr >= 100", DET.replace("full well 100000 e", "full well 21412.27137 e")));
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
}

#[test]
fn bad_input_is_refused_with_its_reason() {
    let bad = |line: &str, want: &str| {
        let r = go(line);
        assert_eq!(r.code, 2, "{line}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "{line}: wanted {want:?} in {}", r.err);
    };
    let lim = "snr >= 100";
    bad(&format!("{DET}, {lim}"), "needs the source");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("dark current 5 e/s, ", "")), "snr needs dark current: nothing is filled in");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("read noise 8 e, ", "")), "snr needs read noise");
    bad(&format!("{RAD}, {}, {lim}", DET.replace(", full well 100000 e", "")), "snr needs full well");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("pixels 1, ", "")), "snr needs pixels");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("optical efficiency 40 %, ", "")), "snr needs optical efficiency");
    bad(&format!("{RAD}, {DET}"), "needs at least one limit");
    bad(&format!("{RAD}, {DET}, spectral flux 1 nW/nm, {lim}"), "the source is given twice");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("W/(m2 sr nm)", "W/nm")), "does not fit a spectral radiance");
    bad(&format!("spectral flux 1 nW/(m2 sr nm), wavelength 550 nm, pixel bandwidth 0.1 nm, {DET}, {lim}"), "does not fit a spectral flux");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("1e-3 W/(m2 sr nm)", "1e-3")), "the unit of the spectral radiance is missing");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("W/(m2 sr nm)", "furlongs/(m2 sr nm)")), "is not known");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("1e-3", "0")), "is above 0");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("1e-3", "-1e-3")), "is above 0");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("1e-3", "NaN")), "needs a number");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("slit height 1 mm, ", "")), "needs its etendue");
    bad(&format!("{RAD}, etendue 1e-9 m2 sr, {DET}, {lim}"), "an etendue and a slit or an f number are both typed");
    bad(&format!("spectral flux 1 nW/nm, wavelength 550 nm, pixel bandwidth 0.1 nm, slit width 25 um, {DET}, {lim}"), "a spectral flux needs no slit");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("f number 4", "f number 0.1")), "from 0.5 to 1000");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("wavelength 550 nm", "wavelength 550")), "nm or um");
    bad(&format!("{}, {DET}, {lim}", RAD.replace("pixel bandwidth 0.1 nm", "pixel bandwidth 0.1")), "nm or pm");
    bad(&format!("{}, {lim}", DET.replace("40 %", "0 %")), "a percent above 0 and up to 100");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("40 %", "120 %")), "a percent above 0");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("40 %", "40")), "a percent above 0");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("5 e/s", "5")), "electrons per second");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("5 e/s", "-5 e/s")), "electrons per second");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("8 e", "8 mV")), "rms electrons");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("0.2 s", "0.2")), "s, ms or min");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("0.2 s", "0 s")), "is above 0");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("pixels 1", "pixels 0")), "a whole number of 1 or more");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("pixels 1", "pixels 1.5")), "a whole number of 1 or more");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("100000 e", "0 e")), "is above 0");
    bad(&format!("{RAD}, {}, {lim}", DET.replace("100000 e", "100000")), "in electrons");
    bad(&format!("{RAD}, {DET}, {lim}, {lim}"), "given twice");
    bad(&format!("{RAD}, {DET}, {lim}, colour red"), "is not an input of snr");
    bad(&format!("{RAD}, {DET}, snr <= 100"), "snr takes >=");
    bad(&format!("{RAD}, {DET}, snr >= -1"), "a limit is 0 or more");
    bad(&format!("{RAD}, {DET}, snr >= 100 rad"), "plain ratio");
    bad(&format!("{RAD}, {DET}, signal >= 100"), "in electrons");
    bad(&format!("{RAD}, {DET}, throughput >= 120 %"), "0 to 100");
    bad(&format!("{RAD}, {DET}, well fill >= 80 %"), "well fill takes <=");
    bad(&format!("{RAD}, {DET}, noise >= 80 %"), "is not a limit of snr");
}

#[test]
fn json_and_help() {
    let r = wavefront(&["snr", &format!("{RAD}, {DET}, snr >= 100"), "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["exit_code"], 0);
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["result"] == "PASS" && i["text"].as_str().unwrap().contains("146.1")), "{}", r.out);
    assert!(wavefront(&["snr", "--help"]).out.contains("wave snr: signal to noise"));
}

#[test]
fn a_limit_between_the_two_solid_angles_of_a_fast_beam_is_not_called() {
    // Worked out in Python for f/1, 0.01 s: pi / 5 sr gives 13917.3 e and 69.587 % of a 20000 e well, pi / 4 sr gives 17396.7 e
    // and 86.984 %. snr 117.7 and 131.7.
    let run = |limit: &str| go(&format!("{}, {}, {limit}", RAD.replace("f number 4", "f number 1"), DET.replace("0.2 s", "0.01 s").replace("100000 e", "20000 e")));
    for (limit, code) in [("signal >= 13000 e", 0), ("signal >= 15000 e", 5), ("signal >= 18000 e", 3), ("snr >= 110", 0), ("snr >= 125", 5), ("snr >= 140", 3), ("well fill <= 90 %", 0), ("well fill <= 80 %", 5), ("well fill <= 60 %", 3)] {
        let r = run(limit);
        assert_eq!(r.code, code, "{limit}: {}{}", r.out, r.err);
    }
    let r = run("signal >= 15000 e");
    assert!(r.line("Not checked signal").contains("signal 13917.3 e with") && r.line("Not checked signal").contains("17396.7 e with"), "{}", r.out);
    assert!(r.out.contains("25.000 % more light here"), "{}", r.out);
}
