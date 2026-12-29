//! The result as text for a message: a person pastes it where nobody has the page, so what makes it worse must be in it.

use quarter_report::{Answer, Cell, Code, Part, Report, Source, Table, Verdict};

/// The whole report as text keeps what `plain` leaves out: every part, what was not read, the method and the files.
#[test]
fn the_whole_text_keeps_every_part() {
    let code = Code { title: "main.c".into(), first: 25, lines: vec!["int x;".into(), "\treturn *p;".into()], marked: Some(26), note: "Read from this computer.".into() };
    let table = Table { title: "Fault address".into(), head: vec!["Register".into(), "Value".into(), "Rise".into()], rows: vec![vec!["BFAR".into(), "0x0badcafe".into(), Cell::Value(3.3, "V")], vec!["not\u{a0}valid".into(), Cell::Empty, Cell::Shown(2., "two".into())]] };
    let mut r = report(vec![]);
    r.company = "ACME".into();
    r.summary = "Precise bus fault.".into();
    r.not_read = vec!["No MMFAR in the text.".into()];
    r.parts = vec![
        Part::Head("Warnings".into()),
        Part::List(vec!["This ELF is not the build that crashed.".into()]),
        Part::Item { title: "Program counter".into(), about: "Where it stopped.".into(), notes: vec!["A note.".into()] },
        Part::Table(table),
        Part::Sheet(Table { title: "Only in the workbook".into(), ..Table::default() }),
        Part::Text("Some may be stale.\u{1b}[31m".into()),
        Part::Facts(vec![("pc".into(), "0x08000050".into())]),
        Part::Code(code),
    ];
    r.how = vec!["Read from the ELF.".into()];
    r.settings = vec![("Processor".into(), "Cortex-M4".into())];
    r.unproven = vec![("Zephyr".into(), "no real board".into())];
    r.last_word = "It does not give the root cause.".into();
    let t = r.whole_text();
    for want in [
        "Supply\nACME\n2026-12-22\n",
        "Precise bus fault.",
        "No MMFAR in the text.",
        "\nWarnings\n- This ELF is not the build that crashed.\n",
        "Program counter\nWhere it stopped.\nA note.\n",
        "Fault address\nRegister | Value | Rise\nBFAR | 0x0badcafe | 3.30 V\nnot valid |  | two\n",
        "Some may be stale.[31m",
        "pc: 0x08000050",
        "main.c\n     25  int x;\n>    26      return *p;\nRead from this computer.\n",
        "Read from the ELF.",
        "Processor: Cortex-M4",
        "Zephyr: no real board",
        "board3.csv",
        "Voltage 0.0.5",
        "It does not give the root cause.",
    ] {
        assert!(t.contains(want), "{want:?} is missing:\n{t}");
    }
    assert!(!t.contains("Only in the workbook") && !t.contains("No limits were set") && !t.contains('\u{1b}'), "{t}");
    // Limits, when there are some: each one, the failed first, and no pass is cut.
    let mut all: Vec<Verdict> = (0..60).map(|i| v(&format!("Pass{i}"), Some(1.), 3.6, Answer::Held)).collect();
    all.push(v("Peak", Some(4.5), 3.6, Answer::Crossed));
    let t = report(all).whole_text();
    assert_eq!(t.lines().filter(|l| l.starts_with("PASS  ")).count(), 60, "{t}");
    assert!(t.find("FAIL  board3.csv CH4 Peak").expect("the failed one") < t.find("PASS  ").unwrap(), "{t}");
}

fn v(what: &str, value: Option<f64>, most: f64, answer: Answer) -> Verdict {
    Verdict { place: vec!["board3.csv".into(), "CH4".into()], what: what.into(), value, found: value.map_or(String::new(), |v| quarter_report::text(v, "V")), least: None, most: Some(most), unit: "V".into(), answer }
}

fn report(verdicts: Vec<Verdict>) -> Report {
    Report { title: "Supply".into(), made_by: "Voltage 0.0.5".into(), date: "2026-12-22".into(), verdicts, sources: vec![Source { name: "board3.csv".into(), sha256: String::new() }], ..Report::default() }
}

#[test]
fn a_failure_comes_first_and_what_was_not_checked_has_its_reason() {
    let mut r = report(vec![v("Max", Some(3.3), 3.6, Answer::Held), v("Peak", Some(4.5), 3.6, Answer::Crossed), v("RMS", None, 3.6, Answer::NotChecked("no period was found".into()))]);
    r.not_read = vec!["old.csv: it is empty".into()];
    let t = r.plain();
    let lines: Vec<&str> = t.lines().collect();
    assert_eq!(lines[0], "Supply");
    assert!(lines[1].starts_with("1 FAILED: board3.csv CH4 peak. 2 Not checked: "), "{t}");
    assert!(lines[2].starts_with("FAIL  board3.csv CH4 Peak: 4.50 V, limit ") && lines[2].contains("3.60 V") && lines[2].contains(", margin -900 mV"), "{t}");
    assert!(lines[3].starts_with("PASS  board3.csv CH4 Max: 3.30 V"), "{t}");
    assert_eq!(lines[4], "Not checked  Limit, board3.csv CH4 RMS: no period was found");
    assert_eq!(lines[5], "Not checked  File not read, old.csv: it is empty");
    assert_eq!(lines[6..], ["Made from board3.csv", "Voltage 0.0.5, 2026-12-22"]);
    assert!(t.ends_with('\n') && !t.contains("All "), "{t}");
}

/// A long list is cut only where everything passed.
#[test]
fn only_passes_are_cut_from_a_long_list() {
    let mut all: Vec<Verdict> = (0..60).map(|i| v(&format!("Pass{i}"), Some(1.), 3.6, Answer::Held)).collect();
    all.extend((0..60).map(|i| v(&format!("Bad{i}"), Some(9.), 3.6, Answer::Crossed)));
    all.extend((0..60).map(|i| v(&format!("Open{i}"), None, 3.6, Answer::NotChecked("no signal".into()))));
    let t = report(all).plain();
    let n = |w: &str| t.lines().filter(|l| l.starts_with(w)).count();
    assert_eq!((n("FAIL  "), n("Not checked  "), n("PASS  ")), (60, 60, 40));
    assert!(t.contains("\nand 20 more that PASS\n"), "{t}");
}

#[test]
fn no_limits_is_said_and_is_no_pass() {
    let t = report(vec![]).plain();
    assert!(t.contains("No limits were set. Nothing was held against a limit.") && !t.contains("PASS"), "{t}");
}
