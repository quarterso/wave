//! Systematic faults, found by reading the code of all six apps for the mistakes that Voltage had: a scale taken in silence,
//! a zero case left out, a value exactly on its limit that fails. Each test is red while the fault is open.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

fn file(text: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let p = std::env::temp_dir().join(format!("wavefront-qasys-{}-{}.csv", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&p, text).unwrap();
    p
}

fn check(spec: &str, measured: &str) -> (u8, String) {
    let (s, m) = (file(spec), file(measured));
    let out = wavefront::run(&["check".into(), s.display().to_string(), m.display().to_string()]);
    std::fs::remove_file(s).ok();
    std::fs::remove_file(m).ok();
    (out.code, format!("{}{}", out.stdout, out.stderr))
}

const HEAD: &str = "quantity,frequency,field,value,unit\n";

// (b) The measured file stops inside the unit of its last row: 9.5 mm was written, 9.5 m was kept, and 9.5 m is over 10 mm.
#[test]
fn a_measured_file_cut_inside_its_last_unit_is_no_pass() {
    let (code, _) = check("eyebox width, >= 10 mm\n", &format!("{HEAD}eyebox width,,,9.5,mm\n"));
    assert_eq!(code, 3);
    let (code, out) = check("eyebox width, >= 10 mm\n", &format!("{HEAD}eyebox width,,,9.5,m"));
    assert_ne!(code, 0, "{out}");
}

// (b) The spec stops inside its last limit: >= 0.35 was written, >= 0.3 was kept, and 0.31 passed.
#[test]
fn a_spec_cut_inside_its_last_limit_is_no_pass() {
    let measured = format!("{HEAD}mtf,30 lp/mm,0.7,0.31,\neyebox width,,,11,mm\n");
    let (code, out) = check("eyebox width, >= 10 mm\nmtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured);
    assert_eq!(code, 3, "{out}");
    let (code, out) = check("eyebox width, >= 10 mm\nmtf, 30 lp/mm, field 0.7, >= 0.3", &measured);
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("no line end"), "{out}");
    // A unit may be cut too: "mm" kept as "m". A limit that ends in a whole unit is whole.
    let (code, out) = check("eyebox width, <= 10 m", &measured);
    assert_eq!(code, 5, "{out}");
    let (code, out) = check("eyebox width, >= 10 mm", &measured);
    assert_eq!(code, 0, "{out}");
    // A comment at the end holds no limit.
    let (code, out) = check("eyebox width, >= 10 mm\n# made for lot 3", &measured);
    assert_eq!(code, 0, "{out}");
}

fn calc(text: &str) -> (u8, String) {
    let f = file(text);
    let out = wavefront::run(&["calc".into(), f.display().to_string()]);
    std::fs::remove_file(f).ok();
    (out.code, format!("{}{}", out.stdout, out.stderr))
}

// (b) A calculation file stops inside its last limit: 0.95 was written, 0.9 was kept. The lines above it are judged.
#[test]
fn a_calculation_file_cut_inside_its_last_limit_is_no_pass() {
    // An f number of 50 / 25 = 2, by hand.
    let line = "train, aperture 25 mm, lens 50 mm, f number <= 2.";
    let (code, out) = calc(&format!("{line}5\n"));
    assert_eq!(code, 0, "{out}");
    let (code, out) = calc(&format!("{line}5"));
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("no line end"), "{out}");
    let (code, out) = calc(&format!("{line}5\n{line}5"));
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("PASS") && out.contains("Not checked"), "{out}");
}
