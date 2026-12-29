//! `wave sum m2`: beam quality from measured widths, against a published data set and against beams made by
//! `wave calc beam`.

use quarter_report::Answer;
use std::path::PathBuf;
use wavefront::m2::fit;
use wavefront::optics::{beam, verdict, Line};
use wavefront::sums::calc_line;

struct Tmp(PathBuf);
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn file(name: &str, text: &str) -> Tmp {
    let p = std::env::temp_dir().join(format!("wavefront-m2-{}-{name}.csv", std::process::id()));
    std::fs::write(&p, text).unwrap();
    Tmp(p)
}

fn line(f: &Tmp, rest: &str) -> Result<Line, String> {
    calc_line(&format!("m2 {}, {rest}", f.0.display()))
}

fn table(head: &str, rows: &[(f64, f64)]) -> String {
    format!("{head}\n{}", rows.iter().map(|r| format!("{}, {}\n", r.0, r.1)).collect::<String>())
}

const HEAD: &str = "position (mm), d4sigma diameter (um)";

/// Diameters in um of a beam with a waist of 0.1 mm radius at 150 mm, M squared 1.3, 1064 nm (Rayleigh length 22.71 mm).
fn made(places: &[f64]) -> Vec<(f64, f64)> {
    places.iter().map(|z| (*z, beam(1064e-6, 0.1, 1.3, 1., Some(z - 150.)).iter().find(|o| o.name == "beam diameter").unwrap().value.clone().unwrap() * 1000.)).collect()
}

const TWELVE: [f64; 12] = [70., 80., 90., 130., 138., 146., 154., 162., 170., 210., 220., 230.];

fn near(got: f64, want: f64, by: f64) {
    assert!((got - want).abs() <= by, "got {got}, want {want} within {by}");
}

#[test]
fn a_made_beam_comes_back() {
    let f = file("made", &table(HEAD, &made(&TWELVE)));
    let l = line(&f, "wavelength 1064 nm, m2 <= 1.5").unwrap();
    near(l.value("m2").unwrap(), 1.3, 1.3e-6);
    near(l.value("waist diameter").unwrap(), 200., 2e-4);
    near(l.value("waist position").unwrap(), 150., 1e-4);
    near(l.value("fit residual").unwrap(), 0., 1e-6);
    assert_eq!(verdict(1, &l).unwrap().answer, Answer::Held);
    assert!(l.notes[0].contains("the layout that ISO 11146-1 asks for"), "{:?}", l.notes);
    assert_eq!(l.sources.len(), 1);
    // The same as a radius, in another unit, far from the zero of the scale.
    let rows: Vec<(f64, f64)> = made(&TWELVE).iter().map(|r| (r.0 / 1000. + 40., r.1 / 2000.)).collect();
    let f = file("radius", &table("position (m), D4sigma radius (mm)", &rows));
    let l = line(&f, "wavelength 1.064 um").unwrap();
    near(l.value("m2").unwrap(), 1.3, 1e-5);
    near(l.value("waist position").unwrap(), 40150., 1e-3);
}

#[test]
fn published_measurements_of_ophir() {
    // S. Prahl, laserbeamsize documentation, "M2 Fitting Examples", examples 4 and 5: measurements published by Ophir
    // (opened 2026-12-21). Example 5, 620 nm: Ophir says M2 3.92 and 3.55, d0 390 and 381 um; laserbeamsize 4.00 and
    // 3.60, 391 and 378 um, waist at 430 and 427 mm, 8.09 mrad in x. Example 4, 633 nm: both say 1.01.
    let z = [220., 240., 260., 280., 300., 320., 340., 350., 360., 370., 380., 390., 400., 410., 420., 430., 440., 450., 460., 470., 480., 500., 540., 580., 620.];
    let x = [1758., 1591., 1431., 1265., 1111., 963., 823., 740., 687., 633., 568., 510., 469., 426., 398., 394., 394., 419., 455., 512., 560., 689., 972., 1274., 1584.];
    let y = [1614., 1487., 1330., 1133., 996., 857., 740., 673., 609., 595., 526., 478., 440., 406., 385., 382., 383., 419., 449., 499., 550., 668., 917., 1207., 1503.];
    for (d, ophir, prahl, d0, z0) in [(x, 3.92, 4.00, 391., 430.), (y, 3.55, 3.60, 378., 427.)] {
        let f = file("ophir5", &table(HEAD, &z.iter().copied().zip(d).collect::<Vec<_>>()));
        let l = line(&f, "wavelength 620 nm").unwrap();
        let m2 = l.value("m2").unwrap();
        near(m2, ophir, 0.025 * ophir);
        near(m2, prahl, 0.01);
        near(l.value("waist diameter").unwrap(), d0, 7.);
        near(l.value("waist position").unwrap(), z0, 1.);
    }
    let z = [200., 220., 240., 260., 280., 500., 520., 540., 560., 580.];
    for d in [[297., 266., 254., 259., 273., 845., 909., 973., 1038., 1102.], [300., 269., 256., 257., 273., 840., 905., 969., 1031., 1096.]] {
        let f = file("ophir4", &table(HEAD, &z.iter().copied().zip(d).collect::<Vec<_>>()));
        near(line(&f, "wavelength 633 nm").unwrap().value("m2").unwrap(), 1.01, 0.005);
    }
}

#[test]
fn planes_that_cannot_say_are_not_checked() {
    let squeezed: Vec<(f64, f64)> = made(&TWELVE).iter().map(|r| (r.0, r.1 * 0.8)).collect();
    let mut wild = made(&TWELVE);
    for (i, r) in wild.iter_mut().enumerate() {
        r.1 *= if i % 2 == 0 { 1.25 } else { 0.8 };
    }
    let hill: Vec<(f64, f64)> = [(0., 100.), (10., 300.), (20., 400.), (30., 300.), (40., 100.)].into();
    for (name, rows, says) in [
        ("four", made(&[90., 130., 150., 170.]), "4 planes"),
        ("same", vec![(150., 200.); 9], "1 planes"),
        ("far", made(&[210., 220., 230., 240., 250., 260.]), "no plane lies within one Rayleigh length"),
        ("close", made(&[140., 144., 148., 152., 156., 160.]), "every plane lies within one"),
        ("short", made(&[115., 120., 140., 150., 160., 180., 185.]), "no plane lies beyond two Rayleigh lengths"),
        ("hill", hill, "opens downwards"),
        ("wild", wild, "more than 10 %"),
        ("squeezed", squeezed, "no beam has less than 1"),
    ] {
        let f = file(name, &table(HEAD, &rows));
        match verdict(1, &line(&f, "wavelength 1064 nm, m2 <= 100").unwrap()).unwrap().answer {
            Answer::NotChecked(w) => assert!(w.contains(says), "{name}: {w}"),
            a => panic!("{name}: {a:?}"),
        }
    }
}

#[test]
fn another_layout_is_said() {
    let f = file("six", &table(HEAD, &made(&[90., 140., 150., 160., 170., 210.])));
    let l = line(&f, "wavelength 1064 nm, m2 <= 1.5").unwrap();
    assert_eq!(verdict(1, &l).unwrap().answer, Answer::Held);
    assert!(l.notes[0].starts_with("Not the layout of ISO 11146-1: 6 planes, 4 within"), "{:?}", l.notes);
}

#[test]
fn files_that_cannot_be_read_are_refused() {
    for (name, text, says) in [
        ("bare", "position (mm), diameter (um)\n1, 2\n", "how the width was measured"),
        ("e", "position (mm), 1/e diameter (um)\n1, 2\n", "how the width was measured"),
        ("unit", "position, d4sigma diameter (um)\n1, 2\n", "names no unit"),
        ("angle", "position (mm), d4sigma diameter (mrad)\n1, 2\n", "not a unit of length"),
        ("what", "position (mm), d4sigma (um)\n1, 2\n", "diameter or radius"),
        ("text", "position (mm), d4sigma diameter (um)\n1, wide\n", "line 2: the width"),
        ("nan", "position (mm), d4sigma diameter (um)\n1, NaN\n", "line 2: the width"),
        ("inf", "position (mm), d4sigma diameter (um)\ninf, 3\n", "line 2: the position"),
        ("zero", "position (mm), d4sigma diameter (um)\n1, 0\n", "above 0"),
        ("cut", "position (mm), d4sigma diameter (um)\n1\n", "2 expected"),
        ("empty", "", "empty"),
        ("head", "position (mm), d4sigma diameter (um)\n", "no plane"),
    ] {
        let e = line(&file(name, text), "wavelength 1064 nm").expect_err(name);
        assert!(e.contains(says), "{name}: {e}");
    }
    assert!(calc_line("m2 nowhere.csv, wavelength 1064 nm").unwrap_err().contains("nowhere.csv"));
    assert!(calc_line("m2, wavelength 1064 nm").unwrap_err().contains("one file"));
    assert!(fit(&[(1e300, 1e300), (-1e300, 1.), (0., 1e-300), (1., f64::NAN)]).is_err());
}

#[test]
fn the_example_file() {
    let l = calc_line(&format!("m2 {}/example/beam-widths.csv, wavelength 1064 nm, m2 <= 1.5", env!("CARGO_MANIFEST_DIR"))).unwrap();
    near(l.value("m2").unwrap(), 1.3, 0.03);
    assert_eq!(verdict(1, &l).unwrap().answer, Answer::Held);
}

/// The last width may be cut (729 of 729.4, or 72 of 729): nothing is worked out from the file, and the reason says so.
#[test]
fn a_file_that_may_be_cut_inside_its_last_width_gives_no_m_squared() {
    let text = table(HEAD, &made(&TWELVE));
    let whole = file("whole-end", &text);
    let l = line(&whole, "wavelength 1064 nm").unwrap();
    near(l.get("m2").unwrap().value.clone().unwrap(), 1.3, 0.01);
    let cut = file("cut-end", text.trim_end().trim_end_matches(|c: char| c.is_ascii_digit()).trim_end_matches('.'));
    let l = line(&cut, "wavelength 1064 nm").unwrap();
    assert!(l.get("m2").unwrap().value.as_ref().is_err_and(|e| e.contains("no line end")), "{:?}", l.get("m2").unwrap().value);
}
