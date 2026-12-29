//! Row 11: a signed statement on the report, with roles and dates. People type it; nothing is made up, and no result changes.

mod common;
use common::{example, wavefront, Dir};
use std::io::Read;

fn run(sign: &str, more: &[&str]) -> common::Run {
    let (s, m) = (example("vr-lens-spec.csv"), example("vr-lens-measured.csv"));
    let mut a = vec!["check", s.as_str(), m.as_str(), "--sign", sign];
    a.extend_from_slice(more);
    wavefront(&a)
}

#[test]
fn the_report_ends_with_the_statement_the_names_and_the_dates_that_were_typed() {
    let d = Dir::new("sign");
    let (page, book) = (d.0.join("r.html").to_string_lossy().into_owned(), d.0.join("r.xlsx").to_string_lossy().into_owned());
    let r = run(&example("signoff.txt"), &["--to", &page, "--to", &book]);
    assert_eq!(r.code, 3, "a signature does not mend a failure: {}{}", r.out, r.err);
    assert!(r.line("Result of the checks:").contains("FAILED"), "{}", r.out);
    assert!(r.line("Statement, not checked here:").contains("bench 3"), "{}", r.out);
    assert_eq!(r.line("Prepared by:"), "Prepared by: Ana Ruiz  Signature: ____________________  Date: 2026-12-17");
    assert_eq!(r.line("Checked by:"), "Checked by: Ben Lee  Signature: ____________________  Date: 2026-12-18");
    // Nobody approved it: a line to write on, and no name and no date of today.
    assert_eq!(r.line("Approved by:"), "Approved by: ____________________  Signature: ____________________  Date: ____________________");
    let html = std::fs::read_to_string(&page).unwrap();
    let foot = &html[html.find("<section class=\"sign\">").expect("a sign-off block")..];
    for w in ["Ana Ruiz", "2026-12-17", "Ben Lee", "2026-12-18", "Approved by", "FAILED"] {
        assert!(foot.contains(w), "the page lacks {w}");
    }
    assert!(html.contains("bench 3") && html.contains("signoff.txt") && html.contains("does not know who typed them"));
    let mut z = zip::ZipArchive::new(std::fs::File::open(&book).unwrap()).unwrap();
    let mut all = String::new();
    for i in 0..z.len() {
        let mut f = z.by_index(i).unwrap();
        if f.name().ends_with(".xml") {
            f.read_to_string(&mut all).unwrap();
        }
    }
    for w in ["Sign-off", "Ana Ruiz", "2026-12-18", "bench 3"] {
        assert!(all.contains(w), "the workbook lacks {w}");
    }
    let j: serde_json::Value = serde_json::from_str(&run(&example("signoff.txt"), &["--json"]).out).unwrap();
    assert_eq!((j["signers"][1]["role"].as_str(), j["signers"][1]["name"].as_str(), j["signers"][2]["name"].as_str()), (Some("Checked by"), Some("Ben Lee"), Some("")));
}

#[test]
fn a_signature_changes_no_result_line() {
    let results = |t: &str| t.lines().filter(|l| ["PASS ", "FAIL ", "Not checked "].iter().any(|w| l.starts_with(w))).map(String::from).collect::<Vec<_>>();
    let bare = wavefront(&["check", &example("vr-lens-spec.csv"), &example("vr-lens-measured.csv")]);
    let signed = run(&example("signoff.txt"), &[]);
    assert_eq!((results(&bare.out), bare.code), (results(&signed.out), signed.code));
    assert!(!bare.out.contains("Prepared by"), "without the file there is no block: {}", bare.out);
}

#[test]
fn a_sign_off_that_cannot_be_read_is_refused_and_no_report_is_written() {
    let d = Dir::new("sign-bad");
    let page = d.0.join("r.html");
    for (i, (text, why)) in [
        ("", "no name"),
        ("# only a comment\n", "no name"),
        ("Checked by: Ben Lee | 2026-02-30\n", "not a date"),
        ("Checked by: Ben Lee | 2025-02-29\n", "not a date"),
        ("Checked by: Ben Lee | 18.12.2026\n", "not a date"),
        ("Checked by: Ben Lee | today\n", "not a date"),
        ("Checked by: Ben Lee |\n", "not a date"),
        ("Checked by: | 2026-12-18\n", "without a name"),
        ("Checked by: 1234\n", "not a name"),
        ("Checked by: Ben Lee\nchecked by: Cy Doe\n", "twice"),
        ("Blessed by: Ben Lee\n", "should read"),
        ("Ben Lee\n", "should read"),
        ("Statement:\n", "empty"),
        // Cut off inside a name, a date or the statement.
        ("Checked by: Ben Le", "may be cut"),
        ("Checked by: Ben Lee | 2026-12-1", "not a date"),
        ("Statement: Measured on ben", "may be cut"),
    ].into_iter().enumerate() {
        let f = d.file(&format!("s{i}.txt"), text);
        let r = run(&f, &["--to", &page.to_string_lossy()]);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains(why), "{text:?}: {} {}{}", r.code, r.out, r.err);
        assert!(!page.exists());
    }
    assert_eq!(run("no-such-file.txt", &[]).code, 2);
    let r = wavefront(&["check", "a", "b", "--sign"]);
    assert!(r.code == 2 && r.err.contains("--sign takes"), "{}", r.err);
    // A leap day is a day, and a whole date needs no line end.
    assert_eq!(run(&d.file("leap.txt", "Checked by: Ben Lee | 2024-02-29"), &[]).code, 3);
}
