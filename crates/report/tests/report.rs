//! Limits as people write them, and a page and a workbook that hold whatever a name or a number holds.

use quarter_report::limits::{fits, hold, range, same_name, Known, Limits};
use quarter_report::{book, page, text, Answer, Brief, Cell, Code, Curve, Part, Plot, Report, Sign, Signer, Source, Table, Verdict, Worst, DECISIONS};

const KNOWN: &[Known] = &[Known { name: "Max", also: &["highest", "maximum"], unit: None }, Known { name: "Peak", also: &[], unit: None }, Known { name: "Peak to peak", also: &[], unit: None }, Known { name: "Rise time", also: &["rise"], unit: Some("s") }, Known { name: "Duty", also: &[], unit: Some("%") }];

fn unit(u: &str) -> Option<(f64, &'static str)> {
    Some(match u { "V" => (1., "V"), "mV" => (1e-3, "V"), "s" => (1., "s"), "us" => (1e-6, "s"), _ => return None })
}

fn read(t: &str) -> Result<Limits, String> {
    Limits::read(t, KNOWN, unit)
}

#[test]
fn limits_are_read_as_people_write_them() {
    let l = read("\u{feff}# Supply\r\n\r\nCH1 highest <= 3.6 V\r\nCH 1 highest 3.2..3.4 V\nstart*.csv: CH2 rise ≤ 5 us\nCH1 peak to peak -50 mV..50 mV\n* duty >= 40 %\nhighest peak 1e-3..2e3 V\n").unwrap();
    assert_eq!(l.title, "Supply");
    let x: Vec<_> = l.all.iter().map(|l| (l.file.as_deref(), l.of.as_str(), l.what, l.least, l.most, l.unit.as_str())).collect();
    assert_eq!(x, [
        (None, "CH1", "Max", None, Some(3.6), "V"),
        (None, "CH 1", "Max", Some(3.2), Some(3.4), "V"),
        (Some("start*.csv"), "CH2", "Rise time", None, Some(5. * 1e-6), "s"),
        (None, "CH1", "Peak to peak", Some(-50. * 1e-3), Some(50. * 1e-3), "V"),
        (None, "*", "Duty", Some(40.), None, "%"),
        // A channel may be called like a measurement.
        (None, "highest", "Peak", Some(1e-3), Some(2e3), "V"),
    ]);
}

#[test]
fn a_limit_is_never_lost() {
    for bad in ["CH1 highest <= 3.6", "CH1 highest <= 3,6 V", "CH1 hihgest <= 3 V", "CH1 highest = 3 V", "highest <= 3 V", "CH1 rise <= 3 V", "CH1 highest 3.4..3.2 V", "CH1 highest <= 3 MV", "CH1 highest <= nan V", "CH1 highest <=", "CH1 highest", "é highest <= ± V", "CH1 highest 1..2 s V"] {
        let e = read(&format!("CH1 highest >= 0 V\n{bad}\n")).unwrap_err();
        assert!(e.starts_with("line 2,"), "{bad}: {e}");
    }
    assert!(read("# only a title\n").is_err());
    assert!(Limits::none_in("# a title\n\n") && !Limits::none_in("x"));
}

#[test]
fn names_fit_as_people_write_them() {
    assert!(same_name("CH 1", "ch1") && same_name("*", "anything") && same_name("CH*", "CH 12") && !same_name("CH1", "CH12"));
    assert!(fits("run*.csv", "Run-12.CSV") && !fits("run*.csv", "run.txt") && fits("*a*", "bab") && !fits("", "a") && fits("", ""));
}

#[test]
fn a_value_is_called_only_when_it_is_clear() {
    assert_eq!(hold(3., 0., None, Some(3.), ""), Answer::Held);
    // On the limit is inside, also when the limit or the value came out of a sum: 3.3659999999999997 and 0.10000000000000009.
    assert_eq!(hold(3.366, 0., None, Some(3.3 * (1. + 0.02)), ""), Answer::Held);
    assert_eq!(hold(3.4 - 3.3, 0., None, Some(0.1), ""), Answer::Held);
    assert_eq!(hold(0.99, 0., Some(1.1 * 0.9), None, ""), Answer::Held);
    // A real miss is one, however small, and an exact value with a doubt is still too close to call.
    assert_eq!(hold(75., 0., Some(75.000_000_001), None, ""), Answer::Crossed);
    assert_eq!(hold(1e-15, 0., None, Some(0.), ""), Answer::Crossed);
    assert!(matches!(hold(3.366, 0.01, None, Some(3.366), ""), Answer::NotChecked(_)));
    assert_eq!(hold(3.1, 0.05, None, Some(3.), ""), Answer::Crossed);
    assert!(matches!(hold(3.02, 0.05, None, Some(3.), "Steps."), Answer::NotChecked(w) if w == "Too close to the limit to call. Steps."));
    assert!(matches!(hold(f64::NAN, 0., None, Some(3.), ""), Answer::NotChecked(_)));
    assert!(matches!(hold(f64::INFINITY, 0., None, Some(3.), ""), Answer::NotChecked(_)));
}

#[test]
fn numbers_are_written_as_an_engineer_writes_them() {
    for (v, u, want) in [(4.08, "V", "4.08 V"), (-5.12, "V", "-5.12 V"), (0.0875, "V", "87.5 mV"), (2e-8, "s", "20.0 ns"), (999.9, "Hz", "1.00 kHz"), (4.4274e5, "Hz", "443 kHz"), (0., "V", "0 V"), (49.96, "%", "50.0 %"), (1., "", "1"), (0.1234, "", "0.123"), (12.5, "mm", "12.5 mm"), (1234.6, "m", "1235 m"), (1200., "rpm", "1200 rpm"), (-0.0001, "g", "-0.0001 g"), (1e9, "Hz", "1.00 GHz"), (f64::NAN, "V", "not a number")] {
        assert_eq!(text(v, u), want, "{v} {u}");
    }
}

#[test]
fn a_limit_is_written_as_it_was_given() {
    for (v, u, want) in [(14.25, "V", "14.25 V"), (3.3, "V", "3.30 V"), (0.0125, "V", "12.5 mV"), (33.333, "%", "33.333 %"), (0.25, "%", "0.25 %"), (0.05, "%", "0.05 %"), (0.5, "dB", "0.5 dB"), (5., "%", "5.0 %"), (1234.5, "rpm", "1234.5 rpm"), (9.80665, "m/s²", "9.80665 m/s²"), (-30., "°", "-30°"), (0., "V", "0 V"), (999.96, "Hz", "999.96 Hz"), (1. / 3., "V", "333.333333 mV"), (5. * 1e-6, "s", "5.00 µs"), (1e6 + 1., "Hz", "1.000001 MHz")] {
        assert_eq!(quarter_report::exact(v, u), want);
    }
    assert_eq!(range(Some(14.25), Some(16.8), "V"), "14.25 to 16.8 V");
    assert_eq!(text(14.25, "V"), "14.3 V");
}

fn bad_names() -> Report {
    let name = "=1+1,<script>x</script>\"\u{1}&".to_string();
    Report {
        title: name.clone(), company: name.clone(), made_by: "Test 1".into(), date: "2026-12-15".into(), places: vec![name.clone()],
        verdicts: vec![Verdict { place: vec![name.clone()], what: name.clone(), value: Some(4.), found: "4 V".into(), least: None, most: Some(3.), unit: "V".into(), answer: Answer::Crossed }, Verdict { place: vec![], what: "x".into(), value: None, found: String::new(), least: Some(1.), most: None, unit: "V".into(), answer: Answer::NotChecked(name.clone()) }],
        not_read: vec![name.clone()], aside: vec![name.clone()],
        parts: vec![
            Part::Table(Table { title: "a/b:c*?[]\\ with a name that is far too long for Excel".into(), head: vec![name.clone(), "n".into()], rows: vec![vec![Cell::from(name.as_str()), Cell::Value(1.5e-9, "s")], vec![Cell::Empty, Cell::Value(f64::NAN, "V")], vec![Cell::Text("x".repeat(40_000)), Cell::Shown(2., "two".into())]] }),
            Part::Sheet(Table { title: "Limits".into(), head: vec!["a".into()], rows: vec![] }),
            Part::Curve(Curve { title: name.clone(), x: vec![0., 1., 2., 3., 4.], y: vec![0., f64::NAN, 1., f64::INFINITY, 2.], lines: vec![1., f64::NAN], ..Curve::default() }),
            Part::Curve(Curve { x: vec![f64::NAN, 1.], y: vec![1., 2.], ..Curve::default() }),
            Part::Curve(Curve { x: vec![0., 1., f64::NAN, 3.], y: vec![1., 2., 3.], ..Curve::default() }),
        ],
        how: vec![name.clone()], settings: vec![(name.clone(), name.clone())], sources: vec![Source { name, sha256: "00".into() }],
        ..Report::default()
    }
}

#[test]
fn the_page_and_the_workbook_hold_whatever_a_name_holds() {
    let r = bad_names();
    let html = page::page(&r);
    assert!(!html.contains("<script") && html.contains("&lt;script&gt;") && !html.contains("NaN") && !html.contains('\u{1}'));
    assert!(html.contains("1 of 2 checks failed"));
    assert_eq!(r.exit_code(), 3);
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book::book(&r).unwrap())).unwrap();
    let mut all = String::new();
    for i in 0..z.len() {
        std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut all).unwrap();
    }
    assert!(!all.contains("<f>") && !all.contains("NaN") && !all.contains('\u{1}'), "a name is never a formula");
    assert!(all.contains("name=\"Limits\"") && all.contains("name=\"Limits 2\""), "two sheets never have one name");
    let csv = book::csv(&Table { title: String::new(), head: vec!["a".into()], rows: vec![vec!["=1+1".into()], vec!["-5 V, about".into()]] });
    assert_eq!(csv, "a\n'=1+1\n\"'-5 V, about\"\n");
}

/// "1 of 13 failed: CH4 max 14.4 V": a person reads the first line, and it has to say the worst.
#[test]
fn the_first_line_says_the_worst_that_failed() {
    let v = |at: &str, value: f64, most: f64, answer| Verdict { place: vec![at.into(), "CH4".into()], what: "Max".into(), value: Some(value), found: format!("{}, slowest of 6", text(value, "V")), least: None, most: Some(most), unit: "V".into(), answer };
    let line = |v| Report { places: vec!["File".into()], verdicts: v, ..Report::default() }.headline();
    let open = || Answer::NotChecked("x".into());
    assert_eq!(line(vec![v("a.csv", 14.4, 3.3, Answer::Crossed), v("b.csv", 1., 3.3, Answer::Held)]), "1 of 2 checks failed. Failed: a.csv CH4 max: 14.4 V, limit ≤ 3.30 V");
    assert_eq!(line(vec![v("a.csv", 3.4, 3.3, Answer::Crossed), v("b.csv", 14.4, 3.3, Answer::Crossed), v("c.csv", 1., 3.3, open())]), "2 of 3 checks failed, 1 not checked. Worst: b.csv CH4 max: 14.4 V, limit ≤ 3.30 V");
    assert_eq!(line(vec![v("a.csv", 1., 3.3, Answer::Held), v("b.csv", 1., 3.3, open())]), "Not everything was checked: 1 of 2 checks passed, 1 not checked");
    assert_eq!((line(vec![v("a.csv", 1., 3.3, Answer::Held)]).as_str(), line(vec![]).as_str()), ("1 check passed", ""));
    let r = Report { not_read: vec!["d.csv: damaged.".into()], verdicts: vec![v("a.csv", 1., 3.3, Answer::Held)], ..Report::default() };
    assert_eq!(r.headline(), "Not everything was checked: 1 of 1 check passed, 1 not read or not compared");
    // A limit of 0 is crossed by any amount, and that is no reason to say that it is the worst by far.
    let zero = v("z.csv", 1e-6, 0., Answer::Crossed);
    let far = v("y.csv", 125.7, 10., Answer::Crossed);
    assert!(zero.beyond() > 0. && far.beyond() > zero.beyond(), "{} {}", zero.beyond(), far.beyond());
}

/// What people have written in their files goes on working, and the page says the one word.
#[test]
fn old_words_are_read_and_the_new_one_is_shown() {
    for (line, what) in [("CH1 highest <= 3.6 V", "Max"), ("CH1 maximum <= 3.6 V", "Max"), ("CH1 MAX <= 3.6 V", "Max"), ("CH1 rise <= 5 us", "Rise time"), ("CH1 rise time <= 5 us", "Rise time")] {
        assert_eq!(Limits::read(line, KNOWN, unit).unwrap().all[0].what, what, "{line}");
    }
    let e = Limits::read("CH1 hihgest <= 3 V", KNOWN, unit).unwrap_err();
    assert!(e.contains("CH1 max <= 3.6 V") && e.contains("max, peak") && !e.contains("maximum"), "{e}");
}

/// A unit that has its prefix already gets no second one ("-385 mms"), and a small percent does not become 0.0 or its own limit.
#[test]
fn a_unit_has_one_prefix_and_a_small_percent_keeps_its_digits() {
    for (v, unit, want) in [
        (-0.385_321, "ms", "-0.385 ms"), (137.614_679, "ms", "138 ms"), (1500., "ms", "1500 ms"), (0.02, "mW", "0.02 mW"), (0.25, "mW/sr", "0.25 mW/sr"),
        (0.4, "mV", "0.4 mV"), (2500., "MPa", "2500 MPa"), (0.05, "kN", "0.05 kN"), (0.740_474, "deg", "0.74 deg"), (0.5, "lm/W", "0.5 lm/W"),
        (0.002, "s", "2.00 ms"), (0.02, "W", "20.0 mW"), (2500., "Pa", "2.50 kPa"), (0.004, "mol", "4.00 mmol"),
    ] {
        assert_eq!(quarter_report::text(v, unit), want);
    }
    for (v, want) in [(0.068_523, "0.069 %"), (-0.008_523, "-0.0085 %"), (0.095, "0.1 %"), (0.1, "0.1 %"), (12.34, "12.3 %"), (0., "0.0 %"), (1e-12, "0.0 %")] {
        assert_eq!(quarter_report::text(v, "%"), want);
    }
    assert_eq!(quarter_report::both(0.5, 20., "ms"), "0.5 to 20 ms");
}

#[test]
fn two_limits_have_one_unit() {
    for (a, b, u, want) in [(950., 1050., "Hz", "0.95 to 1.05 kHz"), (3.2, 3.4, "V", "3.2 to 3.4 V"), (-35., 35., "°", "-35 to 35°"), (45., 55., "%", "45.0 to 55.0 %"), (-0.05, 0.05, "V", "-50 to 50 mV"), (0., 0.005, "s", "0 to 5 ms"), (14.25, 16.8, "V", "14.25 to 16.8 V"), (-2., 2., "m/s", "-2 to 2 m/s")] {
        assert_eq!(range(Some(a), Some(b), u), want);
    }
    assert_eq!((range(None, Some(3.3), "V").as_str(), range(Some(14.), None, "V").as_str(), text(-44.77, "°").as_str()), ("≤ 3.30 V", "≥ 14.0 V", "-44.8°"));
}

#[test]
fn a_wide_table_is_printed_on_a_sheet_that_lies() {
    let html = |n: usize| page::page(&Report { parts: vec![Part::Table(Table { title: "T".into(), head: (0..n).map(|i| format!("c{i}")).collect(), rows: vec![] })], ..Report::default() });
    assert!(html(9).contains("<section class=\"wide\"><h2>T</h2><table>") && !html(8).contains("<section"));
}

#[test]
fn what_was_not_read_is_not_passed() {
    let held = |not_read: Vec<String>| Report { verdicts: vec![Verdict { place: vec![], what: "x".into(), value: Some(1.), found: "1".into(), least: None, most: Some(2.), unit: "".into(), answer: Answer::Held }], not_read, ..Report::default() };
    assert_eq!((held(vec![]).exit_code(), held(vec!["b.csv: damaged.".into()]).exit_code(), Report::default().exit_code()), (0, 5, 0));
    assert!(page::page(&held(vec![])).contains("1 check passed") && page::page(&held(vec!["x".into()])).contains("Not everything was checked"));
}

/// "92.1 ns, slowest of 6": the number is what the eye looks for, the rest stands small under it.
#[test]
fn what_stands_behind_a_value_stands_small_under_it() {
    let html = |found: &str| page::page(&Report { verdicts: vec![Verdict { place: vec![], what: "Rise".into(), value: None, found: found.into(), least: None, most: Some(2.), unit: "s".into(), answer: Answer::Held }], ..Report::default() });
    assert!(html("92.1 ns, slowest of 6, <b>").contains("<td class=\"n\">92.1 ns<small>slowest of 6, &lt;b&gt;</small></td>"));
    assert!(html("3.30 V").contains("<td class=\"n\">3.30 V</td>") && html("1,250").contains("<td class=\"n\">1,250</td>"));
}

/// Source code keeps its spaces and its numbers, and the line that counts is marked by a sign and not by colour alone.
#[test]
fn lines_of_a_source_stand_as_they_are() {
    let c = Code { title: "main.c".into(), first: 99, lines: vec!["void f(void) {".into(), "\tif (a < b)  g();".into(), "}".into()], marked: Some(100), note: "Nobody compared it.".into() };
    let r = Report { parts: vec![Part::Code(c)], ..Report::default() };
    let html = page::page(&r);
    assert!(html.contains("<pre><span>     99  void f(void) {</span>\n<span class=\"here\">&gt;   100      if (a &lt; b)  g();</span>\n<span>    101  }</span></pre><p class=\"note\">Nobody compared it.</p>"), "{}", html.split("<pre>").last().unwrap());
    let mut all = String::new();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book::book(&r).unwrap())).unwrap();
    for i in 0..z.len() {
        std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut all).unwrap();
    }
    assert!(all.contains("if (a &lt; b)  g();") && all.contains("name=\"main.c\""));
}

/// "Save for Excel" onto the list itself, which somebody changed in Excel after it was read here.
#[test]
fn a_file_that_the_report_is_made_of_is_known_again() {
    let r = Report { sources: vec![Source { name: "old/BOM rev 3.xlsx".into(), sha256: quarter_report::sha256(b"as read") }], ..Report::default() };
    assert!(r.made_of("copy.xlsx", b"as read") && r.made_of("bom rev 3.XLSX", b"changed since"));
    assert!(!r.made_of("BOM rev 3-2026-12-16.xlsx", b"an older report"));
}

/// "See fatigue calculation 12-3" is what a person says. It may well be so, and it was not checked here.
#[test]
fn a_persons_word_never_makes_a_report_green() {
    let v = || Verdict { place: vec![], what: "Yield".into(), value: Some(3.), found: "3".into(), least: Some(2.), most: None, unit: "".into(), answer: Answer::Held };
    let r = Report { verdicts: vec![v(), v()], by_word: vec!["Fatigue: see calculation 12-3".into()], ..Report::default() };
    assert_eq!((r.headline().as_str(), r.exit_code()), ("2 checks passed. 1 point relies on a person's statement and was not checked here", 5));
    let html = page::page(&r);
    assert!(html.contains("<p class=\"v word\">") && !html.contains("\"v good\"") && html.contains("<li>Fatigue: see calculation 12-3</li>"));
    // It hides nothing that is worse.
    let mut bad = r.clone();
    bad.verdicts[0].answer = Answer::Crossed;
    assert!(bad.headline().starts_with("1 of 2 checks failed, 1 on a person's statement.") && bad.exit_code() == 3, "{}", bad.headline());
}

#[test]
fn a_limit_that_could_not_be_read_stands_in_the_first_line() {
    let held = Verdict { place: vec!["a.csv".into()], what: "Max".into(), value: Some(1.), found: "1 V".into(), least: None, most: Some(2.), unit: "V".into(), answer: Answer::Held };
    let r = |lines: &[usize]| Report { verdicts: vec![held.clone()], lines_unread: lines.to_vec(), ..Report::default() };
    assert_eq!((r(&[]).headline().as_str(), r(&[]).exit_code()), ("1 check passed", 0));
    assert_eq!((r(&[4]).headline().as_str(), r(&[4]).exit_code()), ("Not everything was checked: 1 of 1 check passed, 1 limit not read (line 4)", 5));
    assert!(r(&[2, 4, 9]).headline().ends_with("3 limits not read (lines 2, 4 and 9)"), "{}", r(&[2, 4, 9]).headline());
}

/// An app's own words for its result can make a report worse, and never better.
#[test]
fn own_words_never_paint_a_report_green() {
    let all = [Worst::NoLimits, Worst::Held, Worst::Word, Worst::Open, Worst::Crossed];
    let v = |answer| Verdict { place: vec![], what: "Rise time".into(), value: Some(9.), found: "9 V".into(), least: None, most: Some(3.), unit: "V".into(), answer };
    let shared = [
        Report::default(),
        Report { verdicts: vec![v(Answer::Held)], ..Report::default() },
        Report { verdicts: vec![v(Answer::Held)], by_word: vec!["x".into()], ..Report::default() },
        Report { not_read: vec!["d.csv: damaged.".into()], ..Report::default() },
        Report { verdicts: vec![v(Answer::Crossed)], ..Report::default() },
    ];
    for (i, r) in shared.iter().enumerate() {
        assert_eq!(r.worst(), all[i]);
        for (k, w) in all.iter().enumerate() {
            let own = Report { own: Some((*w, "51 addresses compared".into())), ..r.clone() };
            assert_eq!(own.worst(), all[i.max(k)], "{w:?} over {:?}", all[i]);
            assert!(r.exit_code() == 0 || own.exit_code() != 0);
            // Its words stand only where its result is the one that counts.
            assert_eq!(own.headline(), if k >= i { "51 addresses compared".into() } else { r.headline() });
        }
    }
    // The page has the colour and the words, and the workbook the words.
    let r = Report { own: Some((Worst::Crossed, "6 do not match".into())), ..Report::default() };
    assert!(page::page(&r).contains("<p class=\"v bad\">6 do not match</p>") && r.exit_code() == 3);
}

fn open_report() -> Report {
    Report {
        title: "Open".into(),
        places: vec!["File".into()],
        verdicts: vec![
            Verdict { place: vec!["a.csv".into()], what: "Max".into(), value: Some(1.), found: "1 V".into(), least: None, most: Some(3.), unit: "V".into(), answer: Answer::Held },
            Verdict { place: vec!["b.csv".into()], what: "Rise".into(), value: None, found: String::new(), least: None, most: Some(3.), unit: "s".into(), answer: Answer::NotChecked("the file gives no sample interval".into()) },
        ],
        not_read: vec!["c.png: a picture, not a table".into()],
        lines_unread: vec![4],
        skipped: vec![("CH4 of a.csv".into(), "it has no unit".into())],
        unproven: vec![("Rigol DHO files".into(), "read after a file somebody posted, not tried with a real one".into())],
        by_word: vec!["Notch: the person says it is held elsewhere".into()],
        ..Report::default()
    }
}

#[test]
fn a_page_says_at_the_top_what_was_not_checked_and_why() {
    let r = open_report();
    let all = r.not_checked();
    let kinds: Vec<&str> = all.iter().map(|o| o.kind).collect();
    assert_eq!(kinds, ["Limit", "File not read", "Limit not read", "Skipped", "Statement"]);
    assert_eq!(all[0].what, "b.csv Rise");
    assert_eq!(all[0].why, "the file gives no sample interval");
    let p = page::page(&r);
    let at = p.find("<h2>Not checked</h2>").expect("a section Not checked");
    assert!(at < p.find("<h2>Limits</h2>").unwrap(), "it stands above the limits");
    for want in ["b.csv Rise", "the file gives no sample interval", "c.png", "line 4", "CH4 of a.csv", "it has no unit", "Rigol DHO files", "not tried with a real one"] {
        assert!(p[at..].contains(want), "{want}");
    }
    // A page with nothing open says so, and does not leave the place empty.
    let none = page::page(&Report { title: "Whole".into(), ..Report::default() });
    assert!(none.contains("<h2>Not checked</h2><p>Nothing was left unchecked.</p>"), "{none}");
}

/// A review of changes has whole sentences about what it did not compare. They were called files that were not read, with
/// the reason "it was not read" put behind a sentence that has no file in it.
#[test]
fn a_sentence_about_what_was_not_compared_is_not_called_a_file() {
    let r = Report {
        title: "Review".into(),
        not_read: vec!["3 pins in the code were not checked against the board: no net of that name".into(), "Whether the machine works.".into()],
        sentences: true,
        sign: Some(Default::default()),
        ..Report::default()
    };
    let all: Vec<(String, String, String)> = r.not_checked().into_iter().map(|o| (o.kind.to_string(), o.what, o.why)).collect();
    let of = |what: &str, why: &str| ("Not read or compared".to_string(), what.to_string(), why.to_string());
    assert_eq!(all, [of("3 pins in the code were not checked against the board", "no net of that name"), of("", "Whether the machine works.")]);
    // It is still open: a sentence here never makes a report green.
    assert_eq!((r.exit_code(), r.worst()), (5, Worst::Open));
    let page = page::page(&r);
    for (place, text) in [("page", page.as_str()), ("text", r.plain().as_str()), ("whole text", r.whole_text().as_str()), ("sign-off", r.sign_text().join("\n").as_str())] {
        assert!(!text.contains("it was not read") && !text.contains("File not read") && !text.contains(": , "), "{place}: {text}");
        assert!(text.contains("Whether the machine works."), "{place}: {text}");
    }
    // The line of the result names a sentence that has no colon, and not only its kind.
    assert_eq!(r.result(), "2 Not checked: 3 pins in the code were not checked against the board; Whether the machine works.");
    // A report without the mark that has a sentence with no reason in it makes up no reason either.
    let other = Report { not_read: vec!["This sheet has no calculations yet.".into(), "c.csv: it is empty".into()], ..Report::default() };
    assert_eq!(other.not_checked().iter().map(|o| o.line()).collect::<Vec<_>>(), ["Not read or compared: This sheet has no calculations yet.", "File not read: c.csv, it is empty"]);
}

/// An app that compares nothing does not say "compared" of a sentence either.
#[test]
fn a_sentence_of_an_app_that_compares_nothing_is_only_not_read_and_stands_once() {
    let r = Report { not_read: vec!["The limits could not be used".into()], only_unread: true, ..Report::default() };
    assert_eq!(r.not_checked().iter().map(|o| o.line()).collect::<Vec<_>>(), ["Not read: The limits could not be used"]);
    let whole = r.whole_text();
    assert_eq!(whole.matches("The limits could not be used").count(), 1, "{whole}");
    assert_eq!((r.exit_code(), r.worst()), (5, Worst::Open));
}

#[test]
fn a_statement_with_a_period_gets_no_second_one() {
    let r = Report { by_word: vec!["1 Arm, Fatigue: document given: Note 7. Stated by the author of the sheet.".into()], sign: Some(Default::default()), ..Report::default() };
    assert!(r.result().ends_with("Stated by the author of the sheet."), "{}", r.result());
    for text in [r.result(), r.sign_text().join("\n"), page::page(&r)] {
        assert!(!text.contains("sheet..") && !text.contains("sheet.,"), "{text}");
    }
}

#[test]
fn a_range_that_was_measured_has_the_digits_that_tell_its_ends_apart() {
    for (a, b, want) in [
        // The two ends of an estimate from one edge: they differ in the last bits only.
        (30.486_778_8e-9, 30.486_778_800_1e-9, "30.5 ns"),
        (30.486_778_8e-9, 31.24e-9, "30.5 to 31.2 ns"),
        (3.3012, 3.3024, "3.301 to 3.302 V"),
        (0., 0., "0 V"),
        (-0.05, 12.04, "-0.05 to 12 V"),
    ] {
        let unit = if want.ends_with("ns") { "s" } else { "V" };
        assert_eq!(quarter_report::spread(a, b, unit), want);
    }
}

#[test]
fn a_workbook_has_a_sheet_not_checked() {
    let r = open_report();
    let bytes = book::book(&r).unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut book_xml = String::new();
    std::io::Read::read_to_string(&mut z.by_name("xl/workbook.xml").unwrap(), &mut book_xml).unwrap();
    assert!(book_xml.contains("name=\"Not checked\""), "{book_xml}");
    let n = (1..=9).find(|i| { let mut s = String::new(); z.by_name(&format!("xl/worksheets/sheet{i}.xml")).is_ok_and(|mut f| { std::io::Read::read_to_string(&mut f, &mut s).unwrap(); s.contains("the file gives no sample interval") && s.contains("CH4 of a.csv") }) });
    assert!(n.is_some(), "the sheet has the reasons");
    // The reader that is not proven stands in the sheet About.
    let about = (1..=9).any(|i| { let mut s = String::new(); z.by_name(&format!("xl/worksheets/sheet{i}.xml")).is_ok_and(|mut f| { std::io::Read::read_to_string(&mut f, &mut s).unwrap(); s.contains("Rigol DHO files") && s.contains("Reader not proven on real files") }) });
    assert!(about, "the reader that is not proven is in the workbook");
}

/// An app says itself that not everything was checked, and gives no line for the list. The page, the short page, the block for the
/// signatures, the text and the workbook said beside it that nothing was left unchecked.
#[test]
fn an_open_result_never_says_that_nothing_was_left() {
    for (own, open) in [(Worst::Open, true), (Worst::Word, true), (Worst::Held, false), (Worst::NoLimits, false)] {
        let mut r = Report { title: "Lot".into(), own: Some((own, "What the app says".into())), sign: Some(Sign { signers: vec![Signer { role: "Checked by".into(), ..Signer::default() }] }), ..Report::default() };
        let sheets = |r: &Report| book::sign_off(r).unwrap().rows.concat().into_iter().chain(book::not_checked(r).rows.concat()).map(|c| format!("{c:?}")).collect::<Vec<_>>().join(" ");
        let mut all = vec![page::page(&r), r.sign_text().join("\n"), sheets(&r)];
        r.brief = Some(Brief { after: vec![], next: String::new() });
        all.push(page::page(&r));
        for (i, text) in all.iter().enumerate() {
            assert_eq!(text.to_lowercase().contains("othing was left unchecked"), !open, "{own:?} {i}: {text}");
        }
    }
}

/// Voltage gate 3: with every sign taken away, a limit on +12V was held against -12V too, and failed a good rail.
#[test]
fn a_sign_at_the_start_or_the_end_belongs_to_the_name() {
    assert!(same_name("+12V", "+12 V") && same_name("-12V", "\u{2212}12V") && same_name("D+", "d+"));
    assert!(!same_name("+12V", "-12V") && !same_name("-12V", "+12V") && !same_name("D+", "D-") && !same_name("V+", "V-"));
    assert!(same_name("12V", "+12V") && !same_name("12V", "-12V"));
    // A sign inside a name is still only a way of writing it.
    assert!(same_name("CH-1", "CH 1") && same_name("motor-current", "Motor Current"));
    // A pattern asks for a sign only where it has one.
    assert!(same_name("*12V", "+12V") && same_name("*12V", "-12V") && same_name("+*", "+12V") && !same_name("+*", "-12V") && same_name("D*", "D-"));
}

/// A plain report for a look at the page. With QUARTER_REPORT_SAMPLE set to a path, the page is written there.
#[test]
fn a_sample_page_reads_calmly() {
    let v = |f: &str, what: &str, value: f64, most: f64, a: Answer| Verdict { place: vec![f.into(), "CH1".into()], what: what.into(), value: Some(value), found: format!("{value:.2} V"), least: None, most: Some(most), unit: "V".into(), answer: a };
    let r = Report {
        title: "Power-up of four boards".into(), company: "Quarter".into(), made_by: "Voltage 0.1.4".into(), date: "2026-12-17".into(), places: vec!["File".into(), "Channel".into()],
        verdicts: vec![v("board-3.csv", "Max", 3.92, 3.6, Answer::Crossed), v("board-1.csv", "Max", 3.32, 3.6, Answer::Held), v("board-2.csv", "Max", 3.32, 3.6, Answer::Held), v("board-4.csv", "Max", 3.32, 3.6, Answer::Held)],
        parts: vec![Part::Curve(Curve { title: "board-3.csv, CH1".into(), x: (0..200).map(|i| i as f64 * 5e-5).collect(), y: (0..200).map(|i| { let t = i as f64 / 40.; 3.3 * (1. - (-t * 3.).exp()) + 0.6 * (-((t - 0.6) * 4.).powi(2)).exp() }).collect(), ..Curve::default() })],
        how: vec!["Max is the highest sample of the capture.".into()],
        sources: vec![Source { name: "board-3.csv".into(), sha256: "9f2c".into() }],
        ..Report::default()
    };
    let html = page::page(&r);
    assert!(!html.contains("border:") && !html.contains("border-bottom") && !html.contains("border-top"), "no borders, ever");
    if let Some(p) = std::env::var_os("QUARTER_REPORT_SAMPLE") {
        std::fs::write(p, &html).unwrap();
    }
}

/// Architecture review A3: one meaning of Not checked. Whatever stands in the list at the top of the page also decides
/// the verdict, its colour and the exit code. A page was green, "All N checks passed" and 0, beside a list that was never
/// empty, because the list counted what the verdict did not.
#[test]
fn a_report_is_never_green_while_its_list_of_not_checked_has_a_line() {
    let held = || Verdict { place: vec!["a.csv".into()], what: "Max".into(), value: Some(1.), found: "1 V".into(), least: None, most: Some(3.), unit: "V".into(), answer: Answer::Held };
    let one = ("CH4 of a.csv".to_string(), "it has no unit".to_string());
    let all = [
        Report { verdicts: vec![held()], skipped: vec![one.clone()], ..Report::default() },
        Report { skipped: vec![one.clone()], ..Report::default() },
        Report { verdicts: vec![held()], unproven: vec![("Rigol DHO files".into(), "never tried with a real one".into())], ..Report::default() },
        Report { verdicts: vec![held()], not_read: vec!["c.csv: damaged".into()], ..Report::default() },
        Report { verdicts: vec![held()], lines_unread: vec![2], ..Report::default() },
        Report { by_word: vec!["Notch: held elsewhere".into()], ..Report::default() },
        Report { verdicts: vec![held()], by_word: vec!["Notch: held elsewhere".into()], ..Report::default() },
        Report { verdicts: vec![held()], ..Report::default() },
        open_report(),
    ];
    for (i, r) in all.iter().enumerate() {
        let (open, green) = (!r.not_checked().is_empty(), matches!(r.worst(), Worst::Held | Worst::NoLimits));
        assert_eq!(open, !green, "report {i}: {:?} beside {:?}", r.worst(), r.not_checked());
        assert_eq!(open, r.exit_code() != 0, "report {i}");
        let p = page::page(r);
        assert_eq!(open, !p.contains("Nothing was left unchecked."), "report {i}");
        assert!(!(open && (p.contains("class=\"v good\"") || r.headline().starts_with("All ") || r.headline().ends_with("check passed"))), "report {i}: {}", r.headline());
    }
    // What nobody compared and is no fault leaves the result as it is, and is named where the sentence would stand.
    let supply = Report { verdicts: vec![held()], uncompared: vec!["Not compared: +5V.".into()], ..Report::default() };
    let p = page::page(&supply);
    assert!(supply.exit_code() == 0 && !p.contains("left unchecked") && p.contains("<h2>Not checked</h2><p>Not compared: +5V.</p>"), "{p}");
    // What was left out is counted in the headline.
    assert_eq!(all[0].headline(), "Not everything was checked: 1 of 1 check passed, 1 left out");
    // A reader that no real file has proven is a thing to know, and no line that was not checked: it keeps its place on
    // the page and in the workbook, under its own heading.
    assert_eq!(all[2].exit_code(), 0);
    let p = page::page(&all[2]);
    assert!(p.contains("<h2>Readers not proven on real files</h2>") && p.contains("Rigol DHO files") && p.contains("never tried with a real one"), "{p}");
}

fn verdict(place: &str, what: &str, answer: Answer) -> Verdict {
    Verdict { place: vec![place.into()], what: what.into(), value: Some(1.), found: "1 V".into(), least: None, most: Some(3.), unit: "V".into(), answer }
}

#[test]
fn the_result_of_the_day_is_in_the_shared_words() {
    let mut r = Report { verdicts: vec![verdict("a.csv", "CH1 max", Answer::Held), verdict("b.csv", "CH1 max", Answer::Held)], ..Report::default() };
    assert_eq!(r.result(), "All 2 checks PASS.");
    assert_eq!(Report::default().result(), "No limits were set. Nothing was held against a limit.");
    r.verdicts.push(verdict("c.csv", "CH1 max", Answer::Crossed));
    r.verdicts.push(verdict("d.csv", "CH2 max", Answer::NotChecked("no such signal".into())));
    assert_eq!(r.result(), "1 FAILED: c.csv CH1 max. 1 Not checked: d.csv CH2 max. 2 PASS.");
    // A person's word and a file that was not read are never a PASS.
    let w = Report { verdicts: vec![verdict("a.csv", "CH1 max", Answer::Held)], by_word: vec!["Probe was calibrated".into()], not_read: vec!["e.csv: empty".into()], ..Report::default() };
    assert!(!w.result().contains("All") && w.result().contains("Not checked: e.csv; Probe was calibrated"), "{}", w.result());
}

#[test]
fn a_signed_page_has_empty_lines_and_an_empty_decision() {
    let sign = Sign { signers: vec![Signer { role: "Flown by".into(), name: "Ana <b>Ruiz</b>".into(), date: String::new() }, Signer { role: "Checked by".into(), ..Signer::default() }, Signer { role: "Approved by".into(), ..Signer::default() }] };
    let r = Report { title: "Day".into(), verdicts: vec![verdict("a.csv", "CH1 max", Answer::Crossed)], sign: Some(sign), ..Report::default() };
    let html = page::page(&r);
    for w in ["Go or no-go", "Result of the checks:", "1 FAILED: a.csv CH1 max.", "Flown by", "Checked by", "Approved by", "Ana &lt;b&gt;Ruiz&lt;/b&gt;", "Decision", "Go with conditions", "No-go", "Reason"] {
        assert!(html.contains(w), "{w}");
    }
    // Nine empty cells to write on: signature for each of three, and name and date where nothing is known.
    assert_eq!(html.matches("<td class=\"fill\"></td>").count(), 3 + 2 + 3, "{html}");
    // Three boxes, none ticked, and no word that makes the decision.
    assert_eq!(html.matches("<span class=\"tick\"><i></i>").count(), DECISIONS.len());
    assert!(!html.contains("checked=") && !html.contains("&#10003;") && !html.contains('\u{2713}'));
    // An app with no such page gets none.
    assert!(!page::page(&Report { sign: None, ..r }).contains("Go or no-go"));
}

/// A point or an underline between two digits is part of the number: 1.2 V and 12 V are two rails.
#[test]
fn a_point_between_digits_belongs_to_the_name() {
    for (a, b) in [("VDD_1.2V", "VDD_12V"), ("3.3V", "33V"), ("1.5V", "15V"), ("V1_2", "V12"), ("*1.2V", "VDD_12V"), ("VDD_1,2V", "VDD_12V")] {
        assert!(!same_name(a, b) && !same_name(b, a), "{a} and {b} are one");
    }
    // Between words they still only part the words, and 1.2 is 1_2.
    for (a, b) in [("VDD_1.2V", "vdd 1.2 V"), ("V1.2", "V1_2"), ("1,2V", "1.2V"), ("CH_1", "CH1"), ("motor.current", "Motor_Current"), ("*1.2V", "VDD_1.2V")] {
        assert!(same_name(a, b), "{a} and {b} are two");
    }
}

/// A spike of ten samples among 100 000 stands in the plot: 35 V over a line at 12 V.
#[test]
fn a_long_curve_keeps_its_short_peak_in_the_plot() {
    let y: Vec<f64> = (0..100_000).map(|i| if (40_000..40_010).contains(&i) { 35. } else { 12. }).collect();
    let plot = Plot { x_label: "Time".into(), x_unit: "s".into(), y_label: "Voltage".into(), y_unit: "V".into(), ..Plot::default() };
    let c = Curve { title: "Switch node".into(), x: (0..100_000).map(|i| f64::from(i) * 1e-7).collect(), y, plot: Some(plot), ..Curve::default() };
    let html = page::page(&Report { parts: vec![Part::Curve(c)], ..Report::default() });
    let points = html.split("<polyline points=\"").nth(1).and_then(|p| p.split('"').next()).expect("a line");
    // The axis runs from 10.85 V to 36.15 V over 246 units of height, from 272 up: 35 V is at 37.2 and 12 V at 260.8.
    assert!(points.split(' ').any(|p| p.ends_with(",37.2")), "the peak of 35 V is not drawn");
    assert!(points.split(' ').any(|p| p.ends_with(",260.8")));
    assert!(points.split(' ').count() <= 1502, "{} marks", points.split(' ').count());
}

/// The one page: what passed is a number, the same reason is one row, and nothing that makes the result worse is missing.
#[test]
fn the_brief_page_groups_what_was_not_checked_and_says_it_once() {
    let one = |file: &str, answer: Answer| Verdict { place: vec![file.into(), "GPS accuracy".into()], what: "max".into(), value: None, found: String::new(), least: None, most: Some(1.5), unit: "m".into(), answer };
    let none = || Answer::NotChecked("The log has no such signal.".into());
    let mut r = Report {
        title: "Day".into(),
        places: vec!["Flight".into(), "Channel".into()],
        verdicts: vec![one("1.ulg", none()), one("2.ulg", none()), one("3.ulg", Answer::NotChecked("It has a gap.".into())), one("4.ulg", Answer::Held)],
        not_read: vec!["5.ulg: it is empty.".into()],
        only_unread: true,
        also: vec!["4.ulg: failsafe at 1 min 04 s.".into()],
        sources: vec![Source { name: "4.ulg".into(), sha256: "abc123".into() }],
        sign: Some(Sign { signers: vec![Signer { role: "Flown by".into(), ..Signer::default() }] }),
        ..Report::default()
    };
    let full = page::page(&r);
    // The full page is the one it always was: every check in a row, the hashes, and nothing of the short one.
    assert!(full.contains("<h2>Limits</h2>") && full.contains("abc123") && full.contains("Result of the checks:") && !full.contains("white-space:pre-line") && !full.contains("Next step"));
    r.brief = Some(Brief { after: vec![Part::Text("Good: 4.ulg.".into())], next: "Weigh <it>".into() });
    let html = page::page(&r);
    assert!(html.contains("2 flights<small>1.ulg, 2.ulg</small>") && html.contains("It has a gap.") && html.contains("it is empty."), "{html}");
    assert_eq!(html.matches("The log has no such signal.").count(), 1);
    assert_eq!(html.matches("It has a gap.").count(), 1, "said once, and not again beside the signatures");
    assert!(html.contains("1 check passed.") && html.contains("Good: 4.ulg.") && html.contains("failsafe at 1 min 04 s"));
    assert!(html.contains("Weigh &lt;it&gt;<small>Typed by a person.</small>") && html.contains("class=\"v open\""));
    assert!(!html.contains("<h2>Limits</h2>") && !html.contains("abc123"));
    assert_eq!(html.matches("<span class=\"tick\"><i></i>").count(), DECISIONS.len());
}
