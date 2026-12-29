//! Review: the cut guard looks at the unit of the last row only. A last row whose unit comes before its value is cut inside the
//! value (12.5 written, 12 kept) and nothing notices.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

fn file(text: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let p = std::env::temp_dir().join(format!("wavefront-rvsys-{}-{}.csv", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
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

const HEAD: &str = "quantity,frequency,field,unit,value\n";

#[test]
fn a_measured_file_cut_inside_its_last_value_is_no_pass() {
    let (code, _) = check("eyebox width, <= 12 mm\n", &format!("{HEAD}eyebox width,,,mm,12.5\n"));
    assert_eq!(code, 3);
    let (code, out) = check("eyebox width, <= 12 mm\n", &format!("{HEAD}eyebox width,,,mm,12"));
    assert_ne!(code, 0, "{out}");
}
