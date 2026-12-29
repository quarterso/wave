//! Row 61, the veiling glare index (round 9): `wave glare veiling, spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, veiling glare index <= 0.15 %`.
//! index = (spot - dark) / (field - dark). Worked in Python on 22 December (a separate script, not the Rust code):
//!   (0.8 - 0.1) / (500 - 0.1) = 0.7 / 499.9 = 0.140028 %.  In counts: 70 / 49990 = 0.140028 %.  Spot 1, field 100, dark 0: exactly 1 %.
//!   Reading error 2 % on each reading: highest (0.8 x 1.02 - 0.1 x 0.98) / (500 x 0.98 - 0.1 x 1.02) = 0.146561 %, lowest (0.8 x 0.98 - 0.1 x 1.02) / (500 x 1.02 - 0.1 x 0.98) = 0.133751 %.
//!   Reading error 0.01 cd/m2 on each: highest (0.81 - 0.09) / (499.99 - 0.11) = 0.144035 %, lowest (0.79 - 0.11) / (500.01 - 0.09) = 0.136022 %.
//!   The same reading with 5 %: 0.156877 % to 0.124784 %.  A field of 10 with a dark of 9.5 and an error of 10 %: field least 9, dark most 10.45: no bound.

mod common;
use common::{wavefront, Dir, Run};

fn go(line: &str) -> Run {
    wavefront(&["glare", line])
}

const READ: &str = "spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2";

#[test]
fn the_index_the_definition_and_the_limit() {
    let r = go(&format!("veiling, {READ}, veiling glare index <= 0.15 %"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave glare veiling: veiling glare index from two readings"), "{}", r.out);
    assert!(r.line("INFO definition").contains("veiling glare index = (spot - dark) / (field - dark)"), "{}", r.out);
    assert!(r.line("INFO readings").contains("spot 0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2; no reading error typed, the readings stand as they are"), "{}", r.out);
    assert!(r.line("INFO index").contains("(0.8 - 0.1) / (500 - 0.1) = 0.7 / 499.9 = 0.140 %"), "{}", r.out);
    let p = r.line("PASS ");
    assert!(p.contains("veiling glare index <= 0.150 %") && p.contains("0.140 % (margin 0.010 %)"), "{p}");
    // As separate words, as a person types them in a shell, and with the PST form still there.
    let r2 = wavefront(&["glare", "veiling,", "spot", "0.8", "cd/m2,", "field", "500", "cd/m2,", "dark", "0.1", "cd/m2,", "veiling", "glare", "index", "<=", "0.15", "%"]);
    assert_eq!(r2.out, r.out);
    // A limit a hair under the index fails, and the margin is shown as the small number it is, not as a rounded 0.
    let r = go(&format!("veiling, {READ}, veiling glare index <= 0.14 %"));
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("0.140 % (margin -2.80e-5 %)"), "{}", r.out);
    // Exactly at the limit holds, a hair past it fails.
    let r = go("veiling, spot 1 cd/m2, field 100 cd/m2, dark 0 cd/m2, veiling glare index <= 1 %");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("PASS ").contains("1.000 % (margin 0.000 %)"), "{}", r.out);
    let r = go("veiling, spot 1 cd/m2, field 100 cd/m2, dark 0 cd/m2, veiling glare index <= 0.999 %");
    assert_eq!(r.code, 3, "{}", r.out);
    // A fraction as the limit, and other units: counts, nits and lux, each in one unit.
    assert_eq!(go(&format!("veiling, {READ}, veiling glare index <= 0.0015 fraction")).code, 0);
    let r = go("veiling, spot 80 counts, field 50000 counts, dark 10 counts, veiling glare index <= 0.15 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO index").contains("= 70 / 49990 = 0.140 %"), "{}", r.out);
    assert_eq!(go("veiling, spot 0.8 nit, field 500 cd/m^2, dark 0.1 cd/m2, veiling glare index <= 0.15 %").code, 0);
    assert_eq!(go("veiling, spot 0.8 lux, field 500 lx, dark 0.1 lux, veiling glare index <= 0.15 %").code, 0);
}

#[test]
fn a_reading_error_makes_a_bracket_and_the_verdict_needs_all_of_it() {
    let g = |lim: &str, err: &str| go(&format!("veiling, {READ}, veiling glare index <= {lim} %, reading error {err}"));
    let r = g("0.15", "2 %");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO bracket").contains("between 0.134 % and 0.147 %"), "{}", r.out);
    assert!(r.line("PASS ").contains("highest 0.147 % (margin 0.003 %); index 0.140 %"), "{}", r.out);
    // The limit inside the bracket: not checked, never PASS and never FAIL.
    let r = g("0.14", "2 %");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the limit lies inside the bracket 0.134 % to 0.147 %"), "{}", r.out);
    // Below the lowest: FAIL.
    let r = g("0.13", "2 %");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL ").contains("lowest 0.134 % (margin -0.004 %)"), "{}", r.out);
    // Absolute error in the unit of the readings.
    let r = g("0.15", "0.01 cd/m2");
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.line("INFO bracket").contains("between 0.136 % and 0.144 %"), "{}", r.out);
    assert!(r.line("INFO readings").contains("each reading may be 0.01 cd/m2 off"), "{}", r.out);
    // 5 %: the bracket widens to 0.125 % .. 0.157 %.
    assert!(g("0.15", "5 %").line("INFO bracket").contains("between 0.125 % and 0.157 %"));
    assert_eq!(g("0.15", "5 %").code, 5);
    // The error leaves the field no brighter than the dark reading: no bound, so Not checked.
    let r = go("veiling, spot 9.6 cd/m2, field 10 cd/m2, dark 9.5 cd/m2, veiling glare index <= 90 %, reading error 10 %");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the field is not above the dark reading (field least 9 cd/m2, dark most 10.45 cd/m2)"), "{}", r.out);
}

#[test]
fn a_spot_at_or_under_the_dark_reading_is_never_zero_percent() {
    for spot in ["0 cd/m2", "0.1 cd/m2", "0.05 cd/m2"] {
        let r = go(&format!("veiling, spot {spot}, field 500 cd/m2, dark 0.1 cd/m2, veiling glare index <= 5 %"));
        assert_eq!(r.code, 5, "{spot}: {}{}", r.out, r.err);
        assert!(r.line("Not checked").contains("the spot reading is not above the dark reading: the glare is under what this meter can tell, so the index is not 0 % but unknown"), "{spot}: {}", r.out);
        assert!(!r.out.contains("PASS "), "{}", r.out);
    }
    // A dead meter: spot and dark both 0 with a bright field is the same; all three 0 is refused (no field).
    assert_eq!(go("veiling, spot 0 cd/m2, field 500 cd/m2, dark 0 cd/m2, veiling glare index <= 5 %, reading error 1 %").code, 5);
    assert_eq!(go("veiling, spot 0 cd/m2, field 0 cd/m2, dark 0 cd/m2, veiling glare index <= 5 %").code, 2);
}

#[test]
fn bad_input_is_refused() {
    let bad = |line: &str, want: &str| {
        let r = go(line);
        assert_eq!(r.code, 2, "{line}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "{line}: wanted {want:?} in {}", r.err);
    };
    let lim = "veiling glare index <= 1 %";
    bad(&format!("veiling, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "needs spot, field and dark readings");
    bad(&format!("veiling, spot 0.8 cd/m2, dark 0.1 cd/m2, {lim}"), "needs spot, field and dark readings");
    bad(&format!("veiling, spot 0.8 cd/m2, field 500 cd/m2, {lim}"), "a dark reading of 0 is written dark 0 cd/m2");
    bad(&format!("veiling, {READ}"), "needs a limit");
    bad(&format!("veiling, spot 0.8, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "the unit of the reading is asked for");
    bad(&format!("veiling, spot 0.8 cd/m2, field 500 lux, dark 0.1 cd/m2, {lim}"), "different units");
    bad(&format!("veiling, spot 0.8 mcd/m2, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "nothing is converted");
    bad(&format!("veiling, spot -0.8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "a reading is 0 or more");
    bad(&format!("veiling, spot NaN cd/m2, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "needs a number");
    bad(&format!("veiling, spot inf cd/m2, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "needs a number");
    bad(&format!("veiling, spot 0,8 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "the unit of the reading is asked for");
    bad(&format!("veiling, spot 0.8 cd/m2, spot 0.9 cd/m2, field 500 cd/m2, dark 0.1 cd/m2, {lim}"), "spot is given twice");
    bad(&format!("veiling, {READ}, {lim}, {lim}"), "two limits");
    bad(&format!("veiling, {READ}, veiling glare index >= 1 %"), "takes <=");
    bad(&format!("veiling, {READ}, veiling glare index <= 1"), "needs its unit");
    bad(&format!("veiling, {READ}, veiling glare index <= 150 %"), "from 0 to 100 %");
    bad(&format!("veiling, {READ}, veiling glare ratio <= 1 %"), "is written veiling glare index");
    bad(&format!("veiling, {READ}, {lim}, colour red"), "is not an input of glare veiling");
    bad(&format!("veiling, spot 0.8 cd/m2, field 0.5 cd/m2, dark 0.1 cd/m2, {lim}"), "spot reading is above the field reading");
    bad(&format!("veiling, spot 0.8 cd/m2, field 0.1 cd/m2, dark 0.1 cd/m2, {lim}"), "field reading is not above the dark reading");
    bad(&format!("veiling, spot 0.8 cd/m2, field 0.05 cd/m2, dark 0.1 cd/m2, {lim}"), "field reading is not above the dark reading");
    bad(&format!("veiling, {READ}, {lim}, reading error 0 %"), "above 0");
    bad(&format!("veiling, {READ}, {lim}, reading error 100 %"), "under 100 %");
    bad(&format!("veiling, {READ}, {lim}, reading error 2"), "needs its unit");
    bad(&format!("veiling, {READ}, {lim}, reading error 0.01 lux"), "use the same unit, or %");
    bad(&format!("veiling, {READ}, {lim}, reading error 2 %, reading error 3 %"), "given twice");
    let r = wavefront(&["glare", "veiling"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("veiling glare index = (spot - dark) / (field - dark)"), "{}", r.out);
}

#[test]
fn the_pst_part_is_still_there_and_json_works() {
    let d = Dir::new("vg1");
    let f = d.file("pst.csv", "angle_deg,rejection_db\n1,20\n10,47\n20,58\n30,66\n40,63\n50,74\n");
    let r = wavefront(&["glare", &f, "pst <= 1e-6, at 30 deg"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("read by wave glare veiling"), "{}", r.out);
    let r = go(&format!("veiling, {READ}, veiling glare index <= 0.15 %"));
    let j = wavefront(&["glare", &format!("veiling, {READ}, veiling glare index <= 0.15 %"), "--json"]);
    assert_eq!(j.code, 0, "{}{}", j.out, j.err);
    let v: serde_json::Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["exit_code"], 0);
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["result"] == "PASS" && i["text"].as_str().unwrap().contains("0.140 %")), "{}", j.out);
    assert_eq!(r.code, 0);
    assert!(wavefront(&["glare", "--help"]).out.contains("wave glare veiling --help"));
}
