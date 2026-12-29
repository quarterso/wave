//! Review: a fibre whose sqrt(n1^2 - n2^2) is above 1 has no numerical aperture in air (NA = n0 sin(theta) <= 1,
//! Saleh and Teich sec 9.1). A required NA must then be Not checked, never PASS on an impossible number.

use std::process::Command;
use wavefront::optics::calc_line;

#[test]
fn na_above_one_is_not_a_finite_value() {
    let l = calc_line("fibre, core index 2.0, cladding index 1.45, core radius 2 um, wavelength 1550 nm").unwrap();
    assert!(l.value("numerical aperture").is_none(), "NA shown as {:?}", l.value("numerical aperture"));
    // The V number still uses sqrt(n1^2 - n2^2) as the fibre parameter.
    assert!(l.value("v number").is_some());
}

#[test]
fn a_limit_on_na_above_one_is_not_checked() {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront"))
        .args(["calc", "fibre, core index 2.0, cladding index 1.45, core radius 2 um, wavelength 1550 nm, numerical aperture >= 1.2"])
        .output()
        .unwrap();
    assert_eq!(o.status.code(), Some(5), "{}", String::from_utf8_lossy(&o.stdout));
}
