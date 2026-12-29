//! Row 143 (round 9): `wave trace SPEC.csv RESULTS.csv, spec lines 8, results 10`. Made-up files; the answers follow from the rules written in src/trace.rs and are
//! counted by hand, line by line (no calculation is in it): REQ-1 pass on 5 December for a line of 1 December: PASS. REQ-2 fail: FAIL. REQ-3 a pass with no test:
//! Not checked. REQ-4 no result. REQ-5 a pass dated 30 November for a line of 1 December: old. REQ-6 skipped. REQ-7 a fail on 2 December and a pass on 4 December:
//! PASS and the earlier fail is told. REQ-8 a pass and a fail on the same day: FAIL. REQ-9 a result for a line that does not exist.

mod common;
use common::{wavefront, Dir, Run};

const SPEC: &str = "id,requirement,date
REQ-1,MTF at 30 lp/mm is 0.35 or more,2026-12-01
REQ-2,Eyebox is 10 mm wide,2026-12-03
REQ-3,Distortion under 2 %,2026-12-02
REQ-4,Back focal length 38 mm or more,2026-12-04
REQ-5,Flange distance 17.526 mm,2026-12-01
REQ-6,Wedge under 3 arcmin,2026-12-05
REQ-7,Veiling glare under 1 %,2026-12-01
REQ-8,Beam angle over 20 deg,2026-12-02
";

const RES: &str = "id,result,date,test
REQ-1,pass,2026-12-05,T-17
REQ-2,fail,2026-12-06,T-18
REQ-3,pass,2026-12-08,
REQ-5,pass,2026-11-30,T-20
REQ-6,skipped,2026-12-06,T-21
REQ-7,fail,2026-12-02,T-22
REQ-7,pass,2026-12-04,T-22
REQ-8,pass,2026-12-03,T-23
REQ-8,fail,2026-12-03,T-24
REQ-9,pass,2026-12-03,T-30
";

fn go(d: &Dir, spec: &str, res: &str, line: &str) -> Run {
    let (s, r) = (d.file("spec.csv", spec), d.file("results.csv", res));
    wavefront(&["trace", &s, &r, line])
}

#[test]
fn every_kind_of_line_is_told() {
    let d = Dir::new("tr1");
    let r = go(&d, SPEC, RES, "spec lines 8, results 10");
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave trace: spec.csv against results.csv (8 spec lines, 10 results)"), "{}", r.out);
    assert!(r.line("INFO coverage").contains("8 spec lines: 2 traced, 2 failed, 1 without a result, 1 old, 1 without a test, 1 skipped or blocked; 1 result(s) without a line"), "{}", r.out);
    assert!(r.line("PASS REQ-1").contains("pass on 2026-12-05, test T-17; the line is dated 2026-12-01"), "{}", r.out);
    assert!(r.line("PASS REQ-1").contains("REQ-1 (MTF at 30 lp/mm is 0.35 or more)"), "{}", r.out);
    assert!(r.line("FAIL REQ-2").contains("the latest result is a fail, dated 2026-12-06, test T-18"), "{}", r.out);
    assert!(r.line("Not checked REQ-3").contains("a pass dated 2026-12-08 names no test"), "{}", r.out);
    assert!(r.line("Not checked REQ-4").contains("no result: nothing says that this line was tested"), "{}", r.out);
    assert!(r.line("Not checked REQ-5").contains("old: the latest result (pass on 2026-11-30, test T-20) is dated before the line (2026-12-01)"), "{}", r.out);
    assert!(r.line("Not checked REQ-6").contains("the latest result is skipped (2026-12-06, test T-21)"), "{}", r.out);
    assert!(r.line("PASS REQ-7").contains("pass on 2026-12-04, test T-22; the line is dated 2026-12-01; 1 earlier result(s) failed and a later one followed"), "{}", r.out);
    assert!(r.line("FAIL REQ-8").contains("another result of the same day passed: a fail counts") && r.line("FAIL REQ-8").contains("test T-23, T-24") || r.line("FAIL REQ-8").contains("test T-24, T-23"), "{}", r.out);
    assert!(r.line("Not checked result for REQ-9").contains("line 11 of the results: this id has no line in the spec (pass on 2026-12-03, test T-30)"), "{}", r.out);
}

#[test]
fn only_a_pass_that_is_current_and_has_a_test_passes_and_a_day_is_not_old() {
    let d = Dir::new("tr2");
    let spec = "id,date\nA,2026-12-01\nB,2026-12-01\nC,2026-12-01\n";
    let res = "id,result,date,test\nA,pass,2026-12-01,T-1\nB,pass,2026-11-30,T-2\nC,pass,2026-12-02,T-3\n";
    let r = go(&d, spec, res, "spec lines 3, results 3");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.out.contains("PASS A") && r.out.contains("Not checked B") && r.out.contains("PASS C"), "{}", r.out);
    // The same with one date typed for the whole spec.
    let r = go(&d, "id,requirement\nA,x\nB,y\nC,z\n", res, "spec lines 3, results 3, spec date 2026-12-01");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("PASS A").contains("the line is dated 2026-12-01"), "{}", r.out);
    // Everything held: exit 0.
    let r = go(&d, "id,date\nA,2026-12-01\n", "id,result,date,test\nA,pass,2026-12-01,T-1\nA,pass,2026-12-03,T-2\n", "spec lines 1, results 2");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.line("PASS A").contains("pass on 2026-12-03, test T-2"), "{}", r.out);
    // A fail that is older than the line is still told as a fail, and as old.
    let r = go(&d, "id,date\nA,2026-12-05\n", "id,result,date,test\nA,fail,2026-12-01,T-1\n", "spec lines 1, results 1");
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.line("FAIL A").contains("it is also dated before the line (2026-12-05), so the line has changed since"), "{}", r.out);
    // Case of the result word does not matter; a leap day is a day.
    let r = go(&d, "id,date\nA,2028-02-29\n", "id,result,date,test\nA,PASS,2028-02-29,T-1\n", "spec lines 1, results 1");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn bad_files_and_lines_are_refused() {
    let d = Dir::new("tr3");
    let bad = |spec: &str, res: &str, line: &str, want: &str| {
        let r = go(&d, spec, res, line);
        assert_eq!(r.code, 2, "{line} / {spec} / {res}: {}{}", r.out, r.err);
        assert!(r.out.is_empty() && r.err.contains(want), "wanted {want:?} in {}", r.err);
    };
    let (sp, rs) = ("id,date\nA,2026-12-01\nB,2026-12-01\n", "id,result,date,test\nA,pass,2026-12-02,T-1\nB,pass,2026-12-02,T-2\n");
    let ok = "spec lines 2, results 2";
    bad(sp, rs, "spec lines 2", "needs spec lines N and results N");
    bad(sp, rs, "results 2", "needs spec lines N and results N");
    bad(sp, rs, "spec lines 3, results 2", "the file has 2 spec lines and spec lines 3 was typed");
    bad(sp, rs, "spec lines 2, results 1", "the file has 2 results and results 1 was typed");
    bad(sp, rs, "spec lines 2.5, results 2", "whole number of rows");
    bad(sp, rs, &format!("{ok}, spec date 2026-12-01"), "has a date column and spec date was typed too");
    bad("id,requirement\nA,x\nB,y\n", rs, ok, "no date column and no spec date was typed");
    bad(sp, rs, &format!("{ok}, colour red"), "is not an input of trace");
    bad(sp, rs, "spec lines 2, spec lines 2, results 2", "given twice");
    bad("id,requirement\nA,x\nB,y\n", rs, &format!("{ok}, spec date 2026-02-30"), "a real date");
    bad("id,requirement\nA,x\nB,y\n", rs, &format!("{ok}, spec date 12/01/2026"), "a real date");
    bad("id,date\nA,2026-12-01\nB,\n", rs, ok, "a blank date is never filled in");
    bad("id,date\nA,2027-02-29\nB,2026-12-01\n", rs, ok, "is not a date");
    bad("id,date\nA,2026-13-01\nB,2026-12-01\n", rs, ok, "is not a date");
    bad("id,date\nA,2026-12-01\nA,2026-12-02\n", rs, ok, "the id A stands twice");
    bad("id,date\n,2026-12-01\nB,2026-12-01\n", rs, ok, "has no id");
    bad("id,date,colour\nA,2026-12-01,x\nB,2026-12-01,y\n", rs, ok, "nothing is skipped in silence");
    bad("date\n2026-12-01\n2026-12-01\n", rs, ok, "no id column");
    bad("", rs, ok, "no heading line");
    bad(sp, "id,result,date,test\nA,passed,2026-12-02,T-1\nB,pass,2026-12-02,T-2\n", ok, "is pass, fail, skipped or blocked");
    bad(sp, "id,result,date,test\nA,,2026-12-02,T-1\nB,pass,2026-12-02,T-2\n", ok, "is pass, fail, skipped or blocked");
    bad(sp, "id,result,date,test\nA,pass,yesterday,T-1\nB,pass,2026-12-02,T-2\n", ok, "is not a date");
    bad(sp, "id,result,date,test\nA,pass,2026-12-2,T-1\nB,pass,2026-12-02,T-2\n", ok, "is not a date") ;
    bad(sp, "id,result,date\nA,pass,2026-12-02\nB,pass,2026-12-02\n", ok, "no test column");
    bad(sp, "id,result,date,test\n,pass,2026-12-02,T-1\nB,pass,2026-12-02,T-2\n", ok, "a result has no id");
    bad(sp, "id,result,date,test\nA,pass,2026-12-02,T-1,extra\nB,pass,2026-12-02,T-2\n", ok, "has 5 cells");
    // A file cut at a line end has one row too few; one cut inside the last row has its last row dropped.
    bad(sp, "id,result,date,test\nA,pass,2026-12-02,T-1\n", ok, "the file has 1 results");
    bad(sp, "id,result,date,test\nA,pass,2026-12-02,T-1\nB,pass,2026-12-02,T-2", ok, "the file has 1 results");
    let r = wavefront(&["trace", "/no/such/spec.csv", "/no/such/res.csv", ok]);
    assert_eq!(r.code, 2);
    assert_eq!(wavefront(&["trace", "x.csv"]).code, 2);
}

#[test]
fn json_and_help() {
    let d = Dir::new("tr4");
    let (s, r) = (d.file("spec.csv", SPEC), d.file("results.csv", RES));
    let j = wavefront(&["trace", &s, &r, "spec lines 8, results 10", "--json"]);
    assert_eq!(j.code, 3, "{}{}", j.out, j.err);
    let v: serde_json::Value = serde_json::from_str(&j.out).unwrap();
    assert_eq!(v["exit_code"], 3);
    let items = v["items"].as_array().unwrap();
    assert_eq!(items.iter().filter(|i| i["result"] == "FAIL").count(), 2, "{}", j.out);
    assert_eq!(items.iter().filter(|i| i["result"] == "PASS").count(), 2, "{}", j.out);
    assert_eq!(items.iter().filter(|i| i["result"] == "Not checked").count(), 5, "{}", j.out);
    assert!(wavefront(&["trace", "--help"]).out.contains("wave trace: which line of the spec"));
}

/// Two tests of one line on its latest day: T-1 passed and T-2 was skipped. The line was a PASS that named both tests, and the decision was GO.
#[test]
fn a_skipped_test_beside_a_pass_of_the_same_day_is_not_a_pass() {
    let d = Dir::new("tr-half");
    let spec = "id,date\nA,2026-12-01\n";
    for word in ["skipped", "blocked"] {
        let res = format!("id,result,date,test\nA,pass,2026-12-02,T-1\nA,{word},2026-12-02,T-2\n");
        let r = go(&d, spec, &res, "spec lines 1, results 2");
        assert_eq!(r.code, 5, "{}{}", r.out, r.err);
        assert!(r.line("Not checked A").contains(&format!("test T-2 of 2026-12-02 is {word}")), "{}", r.out);
        assert!(r.out.contains("NO GO decision") && r.line("INFO coverage").contains("0 traced, 0 failed") && r.line("INFO coverage").contains("1 skipped or blocked"), "{}", r.out);
    }
    // The same when the pass of T-1 came a day later. The pass of T-2 answers it, and so does a line that was changed after the skip.
    let late = "id,result,date,test\nA,skipped,2026-12-02,T-2\nA,pass,2026-12-03,T-1\n";
    let r = go(&d, spec, late, "spec lines 1, results 2");
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked A").contains("test T-2 of 2026-12-02 is skipped"), "{}", r.out);
    assert_eq!(go(&d, spec, &format!("{late}A,pass,2026-12-04,T-2\n"), "spec lines 1, results 3").code, 0);
    assert_eq!(go(&d, "id,date\nA,2026-12-03\n", late, "spec lines 1, results 2").code, 0);
    assert_eq!(go(&d, spec, &late.replace("T-2", ""), "spec lines 1, results 2").code, 0);
    // Both ran and passed: PASS. The same test skipped first and then passed on that day has its answer: PASS.
    let r = go(&d, spec, "id,result,date,test\nA,pass,2026-12-02,T-1\nA,pass,2026-12-02,T-2\n", "spec lines 1, results 2");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = go(&d, spec, "id,result,date,test\nA,skipped,2026-12-02,T-1\nA,pass,2026-12-02,T-1\n", "spec lines 1, results 2");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}
