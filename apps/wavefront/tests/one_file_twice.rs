//! A command that holds two files against each other says nothing when both names are one file: a file always agrees with itself. Each of
//! these said PASS (or "same") with exit code 0 for one file named twice. Two files with the same content are still two files.

mod common;
use common::{wavefront, Dir};

/// Runs the command with the first file twice, with the first file by another path, and with its copy.
fn twice(name: &str, text: &str, before: &[&str], after: &[&str]) {
    let d = Dir::new(name);
    let a = d.file("a.csv", text);
    let b = d.file("b.csv", text);
    let other = d.0.join(".").join("a.csv").to_string_lossy().into_owned();
    let go = |x: &str, y: &str| {
        let mut args = before.to_vec();
        args.push(x);
        args.push(y);
        args.extend_from_slice(after);
        wavefront(&args)
    };
    for y in [&a, &other] {
        let r = go(&a, y);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("are one file"), "{before:?} {y}: {} {}{}", r.code, r.out, r.err);
    }
    let r = go(&a, &b);
    assert_eq!(r.code, 0, "{before:?}: {}{}", r.out, r.err);
}

#[test]
fn sag_of_a_design_against_itself_is_refused() {
    twice("one-sag", "x_mm,y_mm,sag_um\n0,0,0\n1,0,0.5\n0,1,0.2\n1,1,0\n", &["sag"], &["remove nothing, pv <= 1 um"]);
}

#[test]
fn a_prescription_against_itself_is_refused() {
    twice("one-rec", "surface,radius_mm,thickness_mm,glass\n1,50,4,N-BK7\n2,-50,2,air\n", &["reconcile"], &[]);
}

#[test]
fn conventions_of_one_file_twice_are_refused() {
    twice("one-conv", "quantity,field,value,unit,wavelength\nspot x,0.7,3,um,550 nm\n", &["conventions"], &[]);
}

#[test]
fn a_comparison_of_one_measurement_with_itself_is_refused() {
    let d = Dir::new("one-spec");
    let spec = d.file("spec.csv", "eyebox width, >= 10 mm\n");
    twice("one-comp", "quantity,frequency,field,value,unit\neyebox width,,,11,mm\n", &["compare", &spec], &[]);
}

/// 36 samples, a step of 10 deg, 10 dBi at 0 falling by 1 dB each 10 deg to -8 dBi at 180 deg: any two copies have a gap of 0.
#[test]
fn a_pattern_against_itself_is_refused() {
    let mut t = String::from("angle_deg,gain_dbi\n");
    for i in 0..36 {
        let steps = if i <= 18 { i } else { 36 - i };
        t.push_str(&format!("{},{}\n", i * 10, 10 - steps));
    }
    twice("one-pat", &t, &["pattern", "compare"], &["window -60 .. 60 deg, gap <= 1 dB"]);
}
