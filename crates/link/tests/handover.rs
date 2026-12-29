//! The handover file: what one app hands to another. Every rule of crates/link/src/handover.rs has a test here.

use std::path::{Path, PathBuf};

use quarter_link::handover::{self, Capture, Handover, Row, Skipped, Source, State, Verdict};
use quarter_versions::Sum;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("quarter-handover-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn put(&self, name: &str, text: &str) {
        std::fs::write(self.0.join(name), text).unwrap();
    }

    fn file(&self) -> PathBuf {
        handover::place(&self.0, "measured")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn row(signal: &str, quantity: &str, value: Option<f64>, verdict: Verdict) -> Row {
    Row { signal: signal.into(), quantity: quantity.into(), channel: "CH1".into(), from: "rail.csv".into(), verdict, value, unit: "V".into(), low: Some(3.2), high: Some(3.4), doubt: Some(0.08), flags: vec![], why: String::new(), requirement: None }
}

fn source(d: &Dir, path: &str) -> Source {
    let (sha256, sha256_lf) = handover::file_sums(&d.0.join(path)).unwrap();
    Source { path: path.into(), sha256, sha256_lf }
}

/// A folder of one board, and what Voltage found in it.
fn board(d: &Dir) -> Handover {
    d.put("rail.csv", "Time (s),CH1 (V)\n0,3.3\n1,3.29\n");
    d.put("limits.txt", "CH1 mean 3.2..3.4 V\n");
    d.put("scope.png", "a picture");
    let png = handover::file_sums(&d.0.join("scope.png")).unwrap().0;
    Handover {
        what: "measured".into(),
        by: "Voltage 0.0.5".into(),
        for_app: "Entropy".into(),
        unit_name: Some("board-03".into()),
        sources: vec![source(d, "limits.txt"), source(d, "rail.csv")],
        skipped: vec![Skipped { path: "scope.png".into(), sha256: Some(png), why: "not a CSV or TSV file".into() }],
        captures: vec![Capture { path: "rail.csv".into(), samples: 2, interval: Some(1.) }],
        rows: vec![row("CH1", "mean", Some(3.295), Verdict::Held)],
        ..Handover::default()
    }
}

/// The lines above the end line, sealed again: what a program that writes the file right would do.
fn sealed(body: &str, rows: usize, not: usize, skipped: usize) -> String {
    let sum = Sum::of(&mut body.as_bytes()).unwrap().0;
    format!("{body}end\t{rows} rows\t{not} not checked\t{skipped} skipped\tbody {sum}\n")
}

fn body(text: &str) -> &str {
    &text[..text.rfind("end\t").unwrap()]
}

#[test]
fn every_digit_comes_back() {
    let all = [7.85, 1e-9, 0.1 + 0.2, 7999984.5, -0.0, 1e300, 5e-324, -3.3e-7, 2f64.powi(60) + 1.];
    let h = Handover { what: "measured".into(), by: "Voltage".into(), for_app: "Entropy".into(), rows: all.iter().enumerate().map(|(i, v)| row(&format!("S{i}"), "mean", Some(*v), Verdict::Held)).collect(), ..Handover::default() };
    let back = handover::parse(&handover::text(&h).unwrap()).unwrap();
    assert!(!back.edited && back.not_read.is_empty());
    let mut got: Vec<(String, u64)> = back.handover.rows.iter().map(|r| (r.signal.clone(), r.value.unwrap().to_bits())).collect();
    got.sort();
    let want: Vec<(String, u64)> = all.iter().enumerate().map(|(i, v)| (format!("S{i}"), v.to_bits())).collect();
    assert_eq!(got, want);
    assert_eq!(back.handover.rows[0].low, Some(3.2));
}

/// A warning is a note, so every reader of version 1 reads the file as before, and only this one tells it from the other notes.
#[test]
fn a_warning_is_a_note_that_is_told_from_the_others() {
    let d = Dir::new("warning");
    let mut h = board(&d);
    assert_eq!(h.warnings().count(), 0);
    h.notes = vec![("rail.csv".into(), format!("{}look at CH1.", handover::WARNING)), ("rail.csv".into(), "The last row has no line break.".into())];
    for text in [handover::text(&h).unwrap(), quarter_report::record::text(&handover::result(&h, "")).unwrap()] {
        assert!(text.contains("\nnote\trail.csv\tBefore you trust a pass: look at CH1.\n"), "{text}");
        let back = handover::parse(&text).unwrap();
        assert!(back.not_read.is_empty() && back.handover.rows[0].verdict == Verdict::Held, "{text}");
        assert_eq!((back.handover.notes.len(), back.handover.warnings().collect::<Vec<_>>()), (2, vec![("rail.csv", "look at CH1.")]));
    }
}

#[test]
fn the_same_facts_in_another_order_give_the_same_bytes() {
    let d = Dir::new("order");
    let mut h = board(&d);
    h.rows = vec![row("CH2", "mean", Some(1.), Verdict::Held), row("CH1", "rms", Some(2.), Verdict::Held), row("CH1", "mean", Some(3.), Verdict::Crossed)];
    h.notes = vec![("rail.csv".into(), "b".into()), ("rail.csv".into(), "a".into())];
    let one = handover::text(&h).unwrap();
    h.rows.reverse();
    h.sources.reverse();
    h.notes.reverse();
    assert_eq!(one, handover::text(&h).unwrap());
    // Sorted by signal, then quantity: a reader of the diff finds a row where it was.
    let signals: Vec<&str> = one.lines().filter(|l| l.starts_with("row\t")).map(|l| l.split('\t').nth(1).unwrap()).collect();
    assert_eq!(signals, ["CH1", "CH1", "CH2"]);
}

#[test]
fn a_second_write_of_the_same_facts_leaves_the_file_alone() {
    let d = Dir::new("again");
    let h = board(&d);
    assert!(handover::write(&d.file(), &h).unwrap());
    let at = std::fs::metadata(d.file()).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert!(!handover::write(&d.file(), &h).unwrap());
    assert_eq!(std::fs::metadata(d.file()).unwrap().modified().unwrap(), at);
    assert!(!d.0.join("measured.quarter.half").exists());
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.handover.clone()), (State::Fresh, h), "{:?}", r.reasons());
    assert!(r.reasons().is_empty());
}

#[test]
fn a_changed_source_makes_the_file_old_and_is_named() {
    let d = Dir::new("changed");
    handover::write(&d.file(), &board(&d)).unwrap();
    d.put("rail.csv", "Time (s),CH1 (V)\n0,3.3\n1,3.39\n");
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.changed.as_slice()), (State::Old, &["rail.csv".to_string()][..]));
    assert!(r.reasons().iter().any(|w| w.contains("rail.csv changed after")), "{:?}", r.reasons());
    // A skipped file that changed is a change too: the picture may be a capture that was saved again.
    d.put("rail.csv", "Time (s),CH1 (V)\n0,3.3\n1,3.29\n");
    d.put("scope.png", "another picture");
    assert_eq!(handover::read(&d.file()).unwrap().changed, ["scope.png"]);
}

/// Whatever [`handover::read`] finds changed is among the files that a window looks at.
#[test]
fn everything_that_the_trust_rests_on_is_named() {
    let d = Dir::new("rests");
    handover::write(&d.file(), &board(&d)).unwrap();
    let at = |n: &str| d.0.join(n);
    assert_eq!(handover::rests_on(&d.file()), [d.file(), d.0.clone(), at("setup.txt"), at("limits.txt"), at("rail.csv"), at("scope.png")]);
    // One that cannot be read yet is looked at for itself.
    d.put("measured.quarter.txt", "quarter hand");
    assert_eq!(handover::rests_on(&d.file()), [d.file(), d.0.clone(), at("setup.txt")]);
}

#[test]
fn a_missing_source_is_named() {
    let d = Dir::new("missing");
    handover::write(&d.file(), &board(&d)).unwrap();
    std::fs::remove_file(d.0.join("rail.csv")).unwrap();
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.missing.as_slice()), (State::Old, &["rail.csv".to_string()][..]));
    assert!(r.reasons().iter().any(|w| w.contains("rail.csv is not there")), "{:?}", r.reasons());
}

/// Sent alone, by mail or in a commit without its captures: not checkable, and not "changed" either.
#[test]
fn a_file_without_any_of_its_sources_is_absent_and_not_changed() {
    let d = Dir::new("alone");
    let e = Dir::new("alone-elsewhere");
    handover::write(&d.file(), &board(&d)).unwrap();
    std::fs::copy(d.file(), e.file()).unwrap();
    let r = handover::read(&e.file()).unwrap();
    assert_eq!(r.state, State::Absent);
    assert!(r.changed.is_empty());
    assert!(r.reasons().iter().any(|w| w.contains("not beside")), "{:?}", r.reasons());
}

/// Git with autocrlf, or a copy through a Windows tool, changes line endings and nothing else.
#[test]
fn a_source_that_differs_only_in_its_line_endings_is_the_same() {
    let d = Dir::new("endings");
    handover::write(&d.file(), &board(&d)).unwrap();
    d.put("rail.csv", "Time (s),CH1 (V)\r\n0,3.3\r\n1,3.29\r\n");
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.endings.as_slice()), (State::Fresh, &["rail.csv".to_string()][..]));
    d.put("rail.csv", "Time (s),CH1 (V)\r\n0,3.3\r\n1,3.28\r\n");
    assert_eq!(handover::read(&d.file()).unwrap().state, State::Old);
}

/// A capture saved again under a new name, beside the old one, is no longer what was measured.
#[test]
fn a_file_that_came_after_the_handover_makes_it_old() {
    let d = Dir::new("new");
    handover::write(&d.file(), &board(&d)).unwrap();
    d.put("rail-again.csv", "Time (s),CH1 (V)\n0,3.1\n");
    // Hidden files and other handover files are no captures.
    d.put(".DS_Store", "x");
    d.put("other.quarter.txt", "x");
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.new.as_slice()), (State::Old, &["rail-again.csv".to_string()][..]));
    assert!(r.reasons().iter().any(|w| w.contains("rail-again.csv came after")), "{:?}", r.reasons());
}

/// Voltage writes `setup.txt` beside the captures when a report is saved. It counted as a new capture, so a handover that
/// was just written was "changed" and Entropy did not trust the board.
#[test]
fn the_setup_file_of_voltage_is_no_new_capture() {
    let d = Dir::new("setup");
    handover::write(&d.file(), &board(&d)).unwrap();
    d.put("setup.txt", "Operator: A. Tester\n");
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.new.len()), (State::Fresh, 0));
    // From another app a file of that name is a file like any other.
    handover::write(&d.file(), &Handover { by: "Pilot 0.0.5".into(), ..board(&d) }).unwrap();
    let r = handover::read(&d.file()).unwrap();
    assert_eq!((r.state, r.new.as_slice()), (State::Old, &["setup.txt".to_string()][..]));
}

/// SN-1 was handed over, and then the serial was corrected to SN-2 in `setup.txt`. Entropy went on with the board as SN-1.
#[test]
fn another_serial_in_the_setup_file_makes_the_handover_old() {
    let d = Dir::new("setup-serial");
    let of = |serial: Option<&str>| Handover { serial: serial.map(String::from), ..board(&d) };
    handover::write(&d.file(), &of(Some("SN-1"))).unwrap();
    // The same serial, none, or one that was corrected back: the last line counts, as in Voltage.
    for same in ["Unit: SN-1\n", "\u{feff}serial : SN-1\r\nOperator: A. Tester\r\n", "Unit:\n", "Operator: A. Tester\n", "", "Unit: SN-2\nUnit: SN-1\n", "The unit is SN-2\n"] {
        d.put("setup.txt", same);
        let r = handover::read(&d.file()).unwrap();
        assert_eq!((r.state, r.changed.len(), r.new.len()), (State::Fresh, 0, 0), "{same:?}");
    }
    for other in ["Unit: SN-2\n", "Equipment: DS1054Z\nOperator: A. Tester\nUnit: SN-2\n", "UNIT:SN-2", "Unit: SN-1\nSerial: SN-2\n"] {
        d.put("setup.txt", other);
        let r = handover::read(&d.file()).unwrap();
        assert_eq!((r.state, r.changed.as_slice(), r.new.len()), (State::Old, &["setup.txt".to_string()][..], 0), "{other:?}");
        assert_eq!(r.reasons(), ["setup.txt has another serial than the handover."]);
    }
    // A handover that names no serial claims none.
    handover::write(&d.file(), &of(None)).unwrap();
    assert_eq!(handover::read(&d.file()).unwrap().state, State::Fresh);
}

/// A row changed by hand, or two files merged by Git: the sources are the same, and the facts are not.
#[test]
fn a_file_edited_by_hand_is_old() {
    let d = Dir::new("edited");
    handover::write(&d.file(), &board(&d)).unwrap();
    let t = std::fs::read_to_string(d.file()).unwrap();
    std::fs::write(d.file(), t.replace("\t3.295\t", "\t3.395\t")).unwrap();
    let r = handover::read(&d.file()).unwrap();
    assert!(r.edited);
    assert_eq!(r.state, State::Old);
    assert!(r.reasons().iter().any(|w| w.contains("edited")), "{:?}", r.reasons());
    // The same file with CR LF, as Git on Windows may check it out, is not edited.
    std::fs::write(d.file(), t.replace('\n', "\r\n")).unwrap();
    assert_eq!(handover::read(&d.file()).unwrap().state, State::Fresh);
}

#[test]
fn a_newer_version_is_refused_in_words() {
    let e = handover::parse("quarter handover 2\nwhat\tmeasured\n").unwrap_err();
    assert!(e.contains("newer Quarter (handover 2)") && e.contains("Update"), "{e}");
    assert!(handover::parse("name,value\n").unwrap_err().contains("not a Quarter handover"));
}

#[test]
fn an_unknown_line_or_column_is_skipped_and_named() {
    let h = Handover { what: "measured".into(), by: "Voltage".into(), for_app: "Entropy".into(), rows: vec![row("CH1", "mean", Some(3.3), Verdict::Held)], ..Handover::default() };
    let t = handover::text(&h).unwrap();
    let more = body(&t).replace("columns\t", "colour\tred\ncolumns\t").replace("\tflags\twhy\n", "\tflags\twhy\tprobe\n").replace("\t-\t-\n", "\t-\t-\t10x\n");
    let p = handover::parse(&sealed(&more, 1, 0, 0)).unwrap();
    assert_eq!(p.not_read, ["colour", "column probe"]);
    assert!(!p.edited);
    assert_eq!(p.handover.rows, h.rows);
}

#[test]
fn a_file_without_its_end_or_with_wrong_counts_is_cut_off() {
    let h = Handover { what: "measured".into(), by: "Voltage".into(), for_app: "Entropy".into(), rows: vec![row("CH1", "mean", Some(3.3), Verdict::Held), row("CH2", "mean", None, Verdict::NotChecked)], ..Handover::default() };
    let t = handover::text(&h).unwrap();
    assert!(handover::parse(body(&t)).unwrap_err().contains("cut off"));
    let half = &t[..t.find("row\tCH2").unwrap()];
    assert!(handover::parse(half).unwrap_err().contains("cut off"));
    let fewer = body(&t).replace(&t[t.find("row\tCH2").unwrap()..t.rfind("end\t").unwrap()], "");
    let e = handover::parse(&sealed(&fewer, 2, 1, 0)).unwrap_err();
    assert!(e.contains("cut off") && e.contains("2 rows"), "{e}");
}

#[test]
fn a_tab_or_a_line_break_in_a_reason_comes_back() {
    let mut r = row("-", "mean", None, Verdict::NotChecked);
    r.why = "two\tparts\nand a back\\slash".into();
    r.channel = String::new();
    r.unit = String::new();
    r.flags = vec!["unit-given".into(), "seen-part".into()];
    let h = Handover { what: "measured".into(), by: "Voltage".into(), for_app: "Entropy".into(), notes: vec![("rail.csv".into(), "a\tb".into())], rows: vec![r], ..Handover::default() };
    let t = handover::text(&h).unwrap();
    assert_eq!(t.lines().filter(|l| l.starts_with("row\t")).count(), 1, "one line for one row:\n{t}");
    assert_eq!(handover::parse(&t).unwrap().handover, h);
}

#[test]
fn not_a_number_is_refused_when_it_is_written() {
    for v in [f64::NAN, f64::INFINITY] {
        let h = Handover { what: "measured".into(), by: "Voltage".into(), for_app: "Entropy".into(), rows: vec![row("CH1", "mean", Some(v), Verdict::Held)], ..Handover::default() };
        assert!(handover::text(&h).unwrap_err().contains("not a number"));
    }
}

/// Version 1 as it was first written. It is read by every later version of this crate, for ever.
#[test]
fn the_first_version_is_read_for_ever() {
    let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/handover/v1/measured.txt");
    let t = std::fs::read_to_string(&at).unwrap();
    let p = handover::parse(&t).unwrap();
    assert!(!p.edited && p.not_read.is_empty());
    let h = &p.handover;
    assert_eq!((h.by.as_str(), h.for_app.as_str(), h.unit_name.as_deref(), h.serial.as_deref(), h.revision.as_deref(), h.condition.as_deref()), ("Voltage 0.0.5", "Entropy", Some("board-03"), Some("SN-0003"), Some("B"), Some("25 C, 5.0 V in")));
    assert_eq!((h.sources.len(), h.skipped.len(), h.captures.len(), h.rows.len(), h.not_checked(), h.notes.len()), (3, 1, 2, 3, 1, 1));
    assert_eq!((h.rows[1].signal.as_str(), h.rows[1].value, h.rows[1].low, h.rows[2].high, h.captures[0].interval), ("clk*.csv: CH2", Some(7999984.5), Some(7999840.), Some(1e-6), Some(4e-9)));
    // Written again, it is the same bytes: the writer has not changed what version 1 means.
    assert_eq!(handover::text(h).unwrap(), t);
    // Its captures are not in this repository.
    assert_eq!(handover::read(&at).unwrap().state, State::Absent);
}

/// `quarter result 1`, the shared result record, reads as the handover Entropy knows: the product, the serial and each
/// row's requirements come through, and the verdict words of the record (pass, fail) are Voltage's held and crossed.
#[test]
fn a_result_record_reads_with_its_serial_and_requirements() {
    let d = Dir::new("result-1");
    d.put("rail.csv", "Time (s),CH1 (V)\n0,3.29\n");
    d.put("limits.txt", "CH1 mean 3.25..3.35 V [PWR-001]\n");
    let sum = |name: &str| handover::file_sums(&d.0.join(name)).unwrap().0;
    let (rail, limits) = (sum("rail.csv"), sum("limits.txt"));
    let body = format!(
        "quarter result 1\nwhat\tmeasured\nby\tVoltage\t0.0.5\tunknown\nfor\tEntropy\nunit-name\tboard-03\nproduct\tflight-computer\nserial\tSN-0003\nrevision\tC\ncondition-note\t25 C\n\
         source\t{limits}\t{limits}\tlimits\tlimits.txt\nsource\t{rail}\t{rail}\tdata\trail.csv\n\
         columns\titem\tquantity\tplace\tfrom\tverdict\tvalue\tunit\tlow\thigh\tdoubt\tflags\trequirement\twhy\n\
         row\tCH1\tmean\tCH1\trail.csv\tpass\t3.29\tV\t3.25\t3.35\t0.008\t-\tPWR-001\t-\n\
         row\tCH1\trise\tCH1\trail.csv\tfail\t0.002\ts\t-\t0.001\t0\t-\t-\t-\n"
    );
    d.put("body.tmp", &body);
    let b = sum("body.tmp");
    std::fs::remove_file(d.0.join("body.tmp")).unwrap();
    std::fs::write(d.file(), format!("{body}end\t2 rows\t0 not checked\t0 unread\t0 skipped\tbody {b}\n")).unwrap();
    let r = handover::read(&d.file()).unwrap_or_else(|e| panic!("{e}"));
    let h = &r.handover;
    assert_eq!((r.state, r.edited), (State::Fresh, false), "{:?}", r.reasons());
    assert_eq!((h.product.as_deref(), h.serial.as_deref(), h.revision.as_deref(), h.condition.as_deref()), (Some("flight-computer"), Some("SN-0003"), Some("C"), Some("25 C")));
    let rows: Vec<(&str, Verdict, Option<&str>)> = h.rows.iter().map(|x| (x.quantity.as_str(), x.verdict, x.requirement.as_deref())).collect();
    assert_eq!(rows, [("mean", Verdict::Held, Some("PWR-001")), ("rise", Verdict::Crossed, None)]);
    // A record that cannot be trusted as a whole is refused, so it counts as one board not checked.
    let unread = std::fs::read_to_string(d.file()).unwrap().replacen("columns", &format!("unread\t-\tclk.csv\tno time column\ncolumns"), 1);
    std::fs::write(d.file(), unread).unwrap();
    assert!(handover::read(&d.file()).is_err());
}
