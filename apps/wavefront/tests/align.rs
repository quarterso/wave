//! Row 128 (round 9): `wave align PLAN.csv, rows 5, rss <= 22 um, worst case <= 40 um, measured rss <= 10 um`. Made-up plan, worked by hand and again in Python:
//!   element kind tolerance x sensitivity = effect (um):  L1 tilt 2 arcmin x 1.5 um/arcmin = 3;  L1 decentre 30 um x 0.4 = 12;  L2 tilt 3 x 2 = 6;  L2 decentre 50 x 0.3 = 15;
//!   M1 tilt 1 arcmin x 6 um/arcmin = 6.  Worst case 3 + 12 + 6 + 15 + 6 = 42 um.  RSS sqrt(9 + 144 + 36 + 225 + 36) = sqrt(450) = 21.213203 um.  The largest is L2 decentre, 15 um,
//!   225 / 450 = 50 % of the rss variance.
//!   Measured 1.2 arcmin, -10 um, 2.5 arcmin, 20 um, 0.4 arcmin: effects 1.8, 4, 5, 6, 2.4 um.  Worst case 19.2 um, rss sqrt(3.24 + 16 + 25 + 36 + 5.76) = sqrt(86) = 9.273618 um.
//!   The same plan in other units: 120 arcsec x 0.025 um/arcsec, 0.02 deg measured, 0.03 mm, 0.4 um/um.

mod common;
use common::{wavefront, Dir, Run};

const PLAN: &str = "element,kind,tolerance,sensitivity,measured
L1,tilt,2 arcmin,1.5 um/arcmin,1.2 arcmin
L1,decentre,30 um,0.4 um/um,-10 um
L2,tilt,3 arcmin,2 um/arcmin,2.5 arcmin
L2,decentre,50 um,0.3 um/um,20 um
M1,tilt,1 arcmin,6 um/arcmin,0.4 arcmin
";

fn go(d: &Dir, plan: &str, line: &str) -> Run {
    let f = d.file("plan.csv", plan);
    wavefront(&["align", &f, line])
}

#[test]
fn rss_and_worst_case_of_the_plan_and_of_what_was_measured() {
    let d = Dir::new("al1");
    let r = go(&d, PLAN, "rows 5, rss <= 22 um, worst case <= 40 um, measured rss <= 10 um, measured worst case <= 19.2 um");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave align: plan.csv (5 rows)"), "{}", r.out);
    assert!(r.line("INFO L1 tilt").contains("tolerance 2 arcmin x sensitivity 1.5 um/arcmin = 3 um (planned effect)"), "{}", r.out);
    assert!(r.line("INFO L2 decentre").contains("tolerance 50 um x sensitivity 0.3 um/um = 15 um (planned effect)"), "{}", r.out);
    assert!(r.line("INFO plan").contains("5 rows: worst case 42 um, rss 21.213203 um; the largest effect is L2 decentre at 15 um (50 % of the rss variance)"), "{}", r.out);
    assert!(r.line("INFO measured").contains("worst case 19.2 um, rss 9.273618 um"), "{}", r.out);
    assert!(r.line("PASS rss <= 22 um").contains("21.213203 um (margin 0.786797 um)"), "{}", r.out);
    assert!(r.line("FAIL worst case <= 40 um").contains("42 um (margin -2 um)"), "{}", r.out);
    assert!(r.line("PASS measured rss <= 10 um").contains("9.273618 um (margin 0.726382 um)"), "{}", r.out);
    // Exactly the worst case of the measured values: it holds, and its margin is 0 and not a rounding.
    assert!(r.line("PASS measured worst case <= 19.2 um").contains("19.2 um (margin 0 um)"), "{}", r.out);
    // Each measured value against its own tolerance.
    assert!(r.line("PASS L1 tilt within its tolerance").contains("measured 1.2 arcmin against the tolerance ± 2 arcmin (margin 0.8 arcmin); its effect is 1.8 um"), "{}", r.out);
    assert!(r.line("PASS L1 decentre within its tolerance").contains("measured -10 um against the tolerance ± 30 um (margin 20 um); its effect is 4 um"), "{}", r.out);
}

#[test]
fn the_limits_at_their_edges() {
    let d = Dir::new("al2");
    let g = |lim: &str| go(&d, PLAN, &format!("rows 5, {lim}"));
    assert_eq!(g("worst case <= 42 um").code, 0);
    assert_eq!(g("worst case <= 41.999 um").code, 3);
    assert_eq!(g("rss <= 21.2133 um").code, 0);
    let r = g("rss <= 21.213203 um");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL rss").contains("margin -4.36e-7 um"), "{}", r.out);
    // A limit in another unit of the same kind; a limit on the plan in mm.
    assert_eq!(g("worst case <= 0.042 mm").code, 0);
    assert_eq!(g("worst case <= 0.041 mm").code, 3);
}

#[test]
fn other_units_in_every_cell_give_the_same_answer() {
    let d = Dir::new("al3");
    let plan = "element,kind,tolerance,sensitivity,measured
L1,tilt,120 arcsec,0.025 um/arcsec,0.02 deg
L1,decentre,0.03 mm,0.4 um/um,-0.01 mm
L2,tilt,3 arcmin,2 um/arcmin,0.0007272205 rad
L2,decentre,50 um,0.0003 mm/um,20 um
M1,tilt,0.016666666667 deg,0.1 um/arcsec,24 arcsec
";
    let r = go(&d, plan, "rows 5, rss <= 22 um, worst case <= 0.0421 mm, measured worst case <= 19.3 um");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("INFO plan").contains("worst case 42 um, rss 21.213203 um") || r.line("INFO plan").contains("worst case 42"), "{}", r.out);
    assert!(r.line("INFO L1 tilt").contains("tolerance 120 arcsec x sensitivity 0.025 um/arcsec = 3 um"), "{}", r.out);
    assert!(r.line("PASS L1 tilt within its tolerance").contains("measured 72 arcsec against the tolerance ± 120 arcsec (margin 48 arcsec)"), "{}", r.out);
}

#[test]
fn a_measured_value_outside_its_tolerance_and_a_row_not_measured() {
    let d = Dir::new("al4");
    let over = PLAN.replace("2.5 arcmin", "3.5 arcmin");
    let r = go(&d, &over, "rows 5, measured rss <= 15 um");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL L2 tilt within its tolerance").contains("measured 3.5 arcmin against the tolerance ± 3 arcmin (margin -0.5 arcmin)"), "{}", r.out);
    // Exactly at its tolerance holds.
    let at = PLAN.replace("2.5 arcmin", "3 arcmin");
    assert_eq!(go(&d, &at, "rows 5, measured rss <= 15 um").code, 0);
    // A blank measured cell is not 0: the row is Not checked and so are the totals of the measured values.
    let blank = PLAN.replace("L2,decentre,50 um,0.3 um/um,20 um", "L2,decentre,50 um,0.3 um/um,");
    let r = go(&d, &blank, "rows 5, rss <= 22 um, measured rss <= 15 um, measured worst case <= 40 um");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked L2 decentre measured").contains("no measured value (a blank is never 0)"), "{}", r.out);
    assert!(r.line("Not checked measured rss").contains("1 of 5 rows have no measured value: a total of what was measured needs every row"), "{}", r.out);
    assert!(r.line("PASS rss <= 22 um").contains("21.213203"), "{}", r.out);
    // No measured column at all.
    let nocol = "element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 um/arcmin\n";
    let r = go(&d, nocol, "rows 1, rss <= 22 um, measured rss <= 15 um");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked measured rss").contains("the file has no measured column"), "{}", r.out);
    assert!(r.line("PASS rss").contains("3 um"), "{}", r.out);
}

#[test]
fn bad_input_is_refused_with_its_reason() {
    let d = Dir::new("al5");
    let bad = |plan: &str, line: &str, want: &str| {
        let r = go(&d, plan, line);
        assert_eq!(r.code, 2, "{line} / {plan}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "wanted {want:?} in {}", r.err);
    };
    let ok = "rows 5, rss <= 22 um";
    bad(PLAN, "rss <= 22 um", "needs rows N");
    bad(PLAN, "rows 5", "needs at least one limit");
    bad(PLAN, "rows 4, rss <= 22 um", "the file has 5 rows and rows 4 was typed");
    bad(PLAN, "rows 6, rss <= 22 um", "the file has 5 rows and rows 6 was typed");
    bad(PLAN, "rows 5.5, rss <= 22 um", "whole number of rows");
    bad(PLAN, "rows 5, rows 5, rss <= 22 um", "given twice");
    bad(PLAN, "rows 5, rss <= 22 um, rss <= 30 um", "is given twice");
    bad(PLAN, "rows 5, rss >= 22 um", "takes <=");
    bad(PLAN, "rows 5, rss <= -2 um", "a limit is 0 or more");
    bad(PLAN, "rows 5, rss <= 22", "needs its unit");
    bad(PLAN, "rows 5, rss <= 22 kg", "needs its unit");
    bad(PLAN, "rows 5, total <= 22 um", "is not a limit of align");
    bad(PLAN, "rows 5, rss <= 22 um, worst case <= 4 arcmin", "not all lengths or all angles");
    bad(PLAN, "rows 5, rss <= 22 arcmin", "the sensitivities give a length and the limits an angle");
    // The file.
    bad("", ok, "no heading line");
    bad("element,kind,tolerance,sensitivity\n", ok, "no rows");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 um/arcmin\nL1,tilt,3 arcmin,1.5 um/arcmin\n", "rows 2, rss <= 22 um", "L1 tilt stands twice");
    bad("element,kind,tolerance,sensitivity\nL1,roll,2 arcmin,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "is tilt or decentre");
    bad("element,kind,tolerance,sensitivity\n,tilt,2 arcmin,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "has no name");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "is blank");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "needs its unit");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 mm,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "is not an angle");
    bad("element,kind,tolerance,sensitivity\nL1,decentre,2 arcmin,1.5 um/um\n", "rows 1, rss <= 22 um", "is not a length");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,0 arcmin,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "a tolerance is above 0");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,-2 arcmin,1.5 um/arcmin\n", "rows 1, rss <= 22 um", "a tolerance is above 0");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5\n", "rows 1, rss <= 22 um", "is written effect/error");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 um\n", "rows 1, rss <= 22 um", "is written effect/error");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 um/mm\n", "rows 1, rss <= 22 um", "which is not an angle");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 kg/arcmin\n", "rows 1, rss <= 22 um", "is not a length or an angle");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,NaN um/arcmin\n", "rows 1, rss <= 22 um", "is not a number and a unit");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 um/arcmin\nL2,decentre,2 mm,1 mrad/mm\n", "rows 2, rss <= 22 um", "not all have the same kind of effect");
    bad("element,kind,tolerance,sensitivity,measured\nL1,tilt,2 arcmin,1.5 um/arcmin,12\n", "rows 1, rss <= 22 um", "needs its unit");
    bad("element,kind,tolerance,sensitivity,colour\nL1,tilt,2 arcmin,1.5 um/arcmin,red\n", "rows 1, rss <= 22 um", "nothing is skipped in silence");
    bad("element,kind,tolerance\nL1,tilt,2 arcmin\n", "rows 1, rss <= 22 um", "no sensitivity column");
    bad("element,kind,tolerance,sensitivity\nL1,tilt,2 arcmin,1.5 um/arcmin,3\n", "rows 1, rss <= 22 um", "has 5 cells");
    // A file cut at a line end is a row short; a last row with no line end is dropped, so the count catches it.
    bad(&PLAN[..PLAN.rfind("M1").unwrap()], ok, "the file has 4 rows");
    bad(PLAN.trim_end_matches('\n'), ok, "the file has 4 rows");
    assert_eq!(wavefront(&["align", "/no/such.csv", ok]).code, 2);
}

#[test]
fn json_and_help() {
    let d = Dir::new("al6");
    let f = d.file("plan.csv", PLAN);
    let r = wavefront(&["align", &f, "rows 5, rss <= 22 um", "--json"]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["exit_code"], 0);
    assert!(v["items"].as_array().unwrap().iter().any(|i| i["result"] == "PASS" && i["text"].as_str().unwrap().contains("21.213203 um")), "{}", r.out);
    assert!(wavefront(&["align", "--help"]).out.contains("an alignment plan"));
}
