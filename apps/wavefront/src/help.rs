//! `wave COMMAND --help`: what the command takes, and one example of it. Nothing else is read or written then.

use super::{fail, Outcome, HELP};

/// Every command and one line that it takes. The files of an example are your own; the page Jobs has files that go with most of them.
/// A command of two words comes with both.
const EXAMPLES: &[(&str, &str)] = &[
    ("check", "wave check spec.csv measured.csv --to report.html"),
    ("calc", "wave calc \"beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm\""),
    ("sensor", "wave sensor \"snr, signal 5000 e, read noise 3 e, dark 20 e, background 0 e, pixels 1, snr >= 36 dB\""),
    ("sum", "wave sum \"light, 5 mW, wavelength 532 nm, cone 30 deg, distance 2 m, illuminance >= 3 lx\""),
    ("antenna", "wave antenna antenna.s1p \"return loss >= 10 dB, band 2.4 .. 2.5 GHz\""),
    ("antenna gain", "wave antenna gain gain.csv \"gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz\""),
    ("pattern", "wave pattern pattern.csv \"gain >= 8 dBi, beamwidth <= 85 deg, side lobe level <= -13 dB, front to back >= 15 dB\""),
    ("pattern compare", "wave pattern compare simulated.csv measured.csv \"window -60 .. 60 deg, gap <= 1.5 dB, gain difference <= 0.4 dB\""),
    ("compare", "wave compare spec.csv older.csv newer.csv"),
    ("conventions", "wave conventions lab.csv design.csv"),
    ("spread", "wave spread parts.csv \"eyebox width >= 10 mm\""),
    ("zernike", "wave zernike points.csv \"order 4, noll, z4 <= 0.6 nm, z5 .. z6 <= 0.1 nm\""),
    ("link", "wave link \"length 10 km, loss per km 0.25 dB/km, connectors 2, connector loss 0.5 dB, splices 8, splice loss 0.125 dB, transmit power 0 dBm, receiver sensitivity -10.5 dBm, wavelength 1550 nm, margin >= 3 dB\""),
    ("emissions", "wave emissions scan.csv limits.csv \"detector quasi-peak, distance 10 m\""),
    ("coating", "wave coating curve.csv \"reflectance average <= 0.5 %, band 450 .. 650 nm, angle 0 deg, pol s\""),
    ("nyquist", "wave nyquist \"pixel 5 um, wavelength 500 nm, f number 4, mtf >= 0.3, curve lens.csv\""),
    ("dispersion", "wave dispersion \"chromatic dispersion 17 ps/(nm km), source width 0.1 nm, signal bandwidth 0.026 nm, modal none, length 10 km, bit rate 10 Gb/s, allowed fraction 0.25\""),
    ("layer", "wave layer \"medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, band 450 .. 650 nm, step 50 nm, reflectance <= 2 %\""),
    ("extinction", "wave extinction \"parallel 10.001 mW, crossed 0.011 mW, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 400\""),
    ("linewidth", "wave linewidth spectrum.csv \"background none, fwhm <= 0.5 nm\""),
    ("grating", "wave grating \"reflection, period 1000 nm, wavelength 500 nm, incidence 30 deg, order 2, focal length 200 mm\""),
    ("exclusion", "wave exclusion curve.csv \"source sun, rejection >= 60 dB, exclusion angle <= 25 deg, out to 90 deg\""),
    ("glare", "wave glare pst.csv \"pst <= 1e-6, at 30 deg\""),
    ("glare veiling", "wave glare \"veiling, spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, veiling glare index <= 1 %, reading error 2 %\""),
    ("swim", "wave swim swim.csv \"image distance infinity, swim <= 7 arcmin, swim rate <= 2 arcmin/mm\""),
    ("eyebox", "wave eyebox eye.csv \"reference peak, level 50 %, width >= 8 mm\""),
    ("calibrate", "wave calibrate lines.csv \"order 2, max residual <= 0.03 nm, use pixels 100 .. 1900\""),
    ("spectrometer", "wave spectrometer \"reflection, lines 600 per mm, incidence 10 deg, order 1, centre wavelength 550 nm, slit width 25 um, collimator focal length 100 mm, camera focal length 100 mm, detector pixels 2048, pixel pitch 14 um, covers 400 .. 700 nm\""),
    ("sensitivity", "wave sensitivity \"medium index 1, layer index 1.38, substrate index 1.52, design wavelength 550 nm, thickness error normal sigma 5 nm, reflectance <= 1.28 %, confidence 95 %, trials 20000, seed 7, yield >= 68 %\""),
    ("sensitivity stack", "wave sensitivity stack stack.csv \"medium index 1, substrate index 1.52, design wavelength 550 nm, incidence 0 deg, layers 5, reflectance <= 88 %, yield >= 90 %, confidence 95 %\""),
    ("photometry", "wave photometry lamp.ies \"beam angle >= 20 deg, peak >= 1000 cd, flux >= 800 lm\""),
    ("snr", "wave snr \"spectral radiance 1e-3 W/(m2 sr nm), wavelength 550 nm, slit width 25 um, slit height 1 mm, f number 4, pixel bandwidth 0.1 nm, optical efficiency 40 %, quantum efficiency 80 %, dark current 5 e/s, read noise 8 e, integration time 0.2 s, pixels 1, full well 100000 e, snr >= 100\""),
    ("measure", "wave measure \"focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm\""),
    ("glasses", "wave glasses glasses.csv \"nd >= 1.5, vd >= 60, cost <= 3\""),
    ("sensors", "wave sensors sensors.csv \"pixel <= 3.45 um, diagonal >= 6 mm, qe >= 60 %, read noise <= 2 e\""),
    ("fill", "wave fill measured.csv \"mtf, frequency 30 lp/mm, field 0.35\""),
    ("vergence", "wave vergence \"content 0.5 m .. 4 m, focal plane 2 m, conflict <= 1 D\""),
    ("pupil", "wave pupil \"exit pupil 10 mm, eye pupil 4 mm, decentre 2 mm, eye relief 18 mm, eye relief >= 15 mm\""),
    ("reconcile", "wave reconcile drawing.csv design.csv \"radius within 0.01 mm, thickness within 0.05 mm\""),
    ("tolerances", "wave tolerances design.csv \"radius 0.2 %, thickness 0.05 mm, tilt 2 arcmin, decenter 30 um, index 0.001, wedge 1 arcmin\""),
    ("warp", "wave warp distortion.csv \"field is height, field by panel, panel 200 x 200 px, full field 150 px, grid 21 x 21, max error <= 0.5 px\""),
    ("zmx", "wave zmx lens.zmx --index glass.csv --to picture.svg"),
    ("rays", "wave rays lens.csv index.csv \"wavelength 587.6 nm, beam 10 mm, field 0 deg, field 5 deg, focus best, spot rms <= 25 um\""),
    ("prescription", "wave prescription lens.csv \"set 2 radius -48 mm\" --to new.csv"),
    ("glass-swap", "wave glass-swap lens.csv index.csv \"replace N-BK7 with N-K5, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, spot rms <= 45 um\""),
    ("ghosts", "wave ghosts lens.csv index.csv \"reflectance uncoated, wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, ghost light <= 0.1 %, ghost size >= 200 um\""),
    ("tolerate", "wave tolerate yield lens.csv index.csv list.csv \"wavelength 587.6 nm, beam 20 mm, field 0 deg, focus as drawn, spot rms <= 18 um, yield >= 40 %\""),
    ("merit", "wave merit lens.csv index.csv \"wavelength 587.6 nm, beam 40 mm, field 0 deg, focus paraxial, target focal length 98 mm within 1 mm, merit <= 3\""),
    ("optimize", "wave optimize lens.csv index.csv \"wavelength 587.6 nm, beam 10 mm, field 0 deg, focus paraxial, target focal length 50 mm within 0.1 mm, vary radius 1 30 .. 90 mm, merit <= 1\" --to new.csv"),
    ("iso", "wave iso drawing.txt inspection.csv"),
    ("edge", "wave edge edge.png \"area 40 40 100 100, linear, pixel 5 um, mtf 50 lp/mm >= 0.6\""),
    ("freeform", "wave freeform surface.csv \"at 3 4 mm\""),
    ("figure", "wave figure map.csv \"wavelength 632.8 nm, out to 10 mm, irregularity <= 0.5 fringes at 546.07 nm\""),
    ("colour", "wave colour lamp.csv \"ra >= 80, cct 3800 .. 4200 K\""),
    ("shack", "wave shack spots.csv \"focal length 5 mm, pitch 0.5 mm, pupil radius 2.5 mm, order 4, remove tilt, rms <= 50 nm\""),
    ("stress", "wave stress map.csv \"stress optic 2.77 1/TPa, wavelength 632.8 nm, thickness 10 mm, out to 20 mm, retardance <= 20 nm\""),
    ("materials", "wave materials table.csv \"material MgF2, at 550 nm, n <= 1.4\""),
    ("multilayer", "wave multilayer layers.csv table.csv \"medium air, substrate N-BK7, incidence 0 deg, polarisation mean, reflectance 450 .. 650 nm <= 2.5 %\""),
    ("doe", "wave doe \"focal length 100 mm, diameter 10 mm, wavelength 550 nm, index 1.5, levels 8, efficiency >= 90 %\""),
    ("cost", "wave cost list.csv prices.csv \"budget <= 500 EUR\""),
    ("quote", "wave quote lens.csv steps.csv \"pieces 100, budget <= 9000 EUR\" --to quote.csv"),
    ("start", "wave start library.csv \"focal length 50 mm, f number 5, field 0 deg, wavelength 587.6 nm, spot rms <= 1 um\""),
    ("history", "wave history add design.log lens.csv \"revision A, by Ana Ruiz, why first design\""),
    ("pack", "wave pack plan.txt --to report.html"),
    ("configs", "wave configs lens.csv index.csv states.txt \"wavelength 587.6 nm, beam 4 mm, field 0 deg, focus paraxial, vary each thickness 2 50 .. 80 mm, merit <= 1\""),
    ("sag", "wave sag design.csv measured.csv \"remove piston tilt, pv <= 2 um\""),
    ("align", "wave align plan.csv \"rows 5, rss <= 22 um, worst case <= 40 um\""),
    ("trace", "wave trace spec.csv results.csv \"spec lines 12, results 15\""),
];

/// What `check` takes: its line, and the part of the whole help that is about its two files.
fn check() -> String {
    let files = HELP.split_once("\nSPEC.csv, one requirement").map_or(HELP, |x| x.1);
    format!(
        "wave check: what was measured on a lens or a display against its spec\n\nusage:\n  \
         wave check SPEC.csv MEASURED.csv [--sign signoff.txt] [--json] [--to report.html] [--to report.xlsx]\n  \
         wave check SPEC.csv TABLE.txt --layout LAYOUT.txt [the same options]\n\n\
         SPEC.csv, one requirement{files}"
    )
}

/// The help of the command that these words begin with. The other words are not looked at, so no file is opened.
pub(super) fn of(args: &[String]) -> Outcome {
    let words: Vec<&str> = args.iter().map(|a| a.trim_end_matches(',')).collect();
    let begins = |name: &str| words.iter().copied().take(name.split(' ').count()).eq(name.split(' '));
    let Some((name, example)) = EXAMPLES.iter().filter(|e| begins(e.0)).max_by_key(|e| e.0.len()) else {
        return fail(&format!("\"{}\" is not a command; wave --help lists them", words.first().unwrap_or(&"")));
    };
    let text = if *name == "check" {
        check()
    } else {
        let asked: Vec<String> = name.split(' ').chain(["--help"]).map(String::from).collect();
        super::dispatch(&asked).stdout
    };
    Outcome { stdout: format!("{}\n\nExample:\n  {example}\n", text.trim_end()), ..Outcome::default() }
}
