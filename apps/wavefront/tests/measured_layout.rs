//! `wave check SPEC.csv TABLE.txt --layout LAYOUT.txt`: a table with one row for each frequency and one column for each field.
//! The numbers are worked out by hand. At 30 lp/mm the table has T 0 0.52, S 0 0.51, T 0.7 0.41 and S 0.7 0.33. The worse curve
//! decides: at field 0 it is 0.51, which is 0.01 over 0.50, and at field 0.7 it is 0.33, which is 0.02 under 0.35.

mod common;

use common::{example, wavefront, Dir, Run};
use quarter_report::{sha256, Answer, Report};

const SPEC: &str = "mtf, 30 lp/mm, field 0.7, >= 0.35\nmtf, 30 lp/mm, field 0, >= 0.50\n";
const TABLE: &str = "Frequency\tT 0\tS 0\tT 0.7\tS 0.7\n30\t0.52\t0.51\t0.41\t0.33\n";
const LAYOUT: &str = "\
separator = tab
decimal = point
heading starts with = Frequency
frequency column = Frequency, unit lp/mm
column \"T 0\" = mtf, field 0, tangential
column \"S 0\" = mtf, field 0, sagittal
column \"T 0.7\" = mtf, field 0.7, tangential
column \"S 0.7\" = mtf, field 0.7, sagittal
";
/// A layout for one field, with both curves.
const TWO: &str = "separator = tab\nheading starts with = Frequency\nfrequency column = Frequency, unit lp/mm\ncolumn \"T\" = mtf, field 0.7, tangential\ncolumn \"S\" = mtf, field 0.7, sagittal\n";
const ONE_LIMIT: &str = "mtf, 30 lp/mm, field 0.7, >= 0.35\n";

fn go(name: &str, spec: &str, table: &[u8], layout: &str) -> Run {
    let d = Dir::new(&format!("layout-{name}"));
    let (s, l) = (d.file("spec.csv", spec), d.file("layout.txt", layout));
    let t = d.0.join("table.txt");
    std::fs::write(&t, table).unwrap();
    wavefront(&["check", &s, &t.to_string_lossy(), "--layout", &l])
}

/// The verdict lines of an output.
fn verdicts(out: &str) -> Vec<&str> {
    out.lines().filter(|l| ["PASS ", "FAIL ", "Not checked "].iter().any(|w| l.starts_with(w))).collect()
}

fn made(spec: &str, table: &str, layout: &str) -> Result<Report, String> {
    wavefront::check_with("spec.csv", spec, "table.txt", table, Some(("layout.txt", layout)))
}

/// Refused with exit code 2, no result, and each of these words in the reason.
fn refused(name: &str, table: &str, layout: &str, words: &[&str]) {
    let r = go(name, SPEC, table.as_bytes(), layout);
    assert!(r.code == 2 && r.out.is_empty(), "{name}: {} {}", r.code, r.out);
    for w in words {
        assert!(r.err.contains(w), "{name}: {w:?} is not in {}", r.err);
    }
}

fn utf16(text: &str, big: bool) -> Vec<u8> {
    let of = |u: u16| if big { u.to_be_bytes() } else { u.to_le_bytes() };
    std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(of).collect()
}

#[test]
fn a_table_with_a_column_for_each_field_is_judged_as_the_long_file() {
    let r = made(SPEC, TABLE, LAYOUT).unwrap();
    let margin = |i: usize| r.verdicts[i].margin().expect("a margin").amount;
    assert_eq!(r.verdicts[0].answer, Answer::Crossed);
    assert!((margin(0) + 0.02).abs() < 1e-9 && r.verdicts[0].found.contains("sagittal sets the result"), "{:?}", r.verdicts[0]);
    assert_eq!(r.verdicts[1].answer, Answer::Held);
    assert!((margin(1) - 0.01).abs() < 1e-9, "{:?}", r.verdicts[1]);

    let short = go("long-a", SPEC, TABLE.as_bytes(), LAYOUT);
    assert_eq!(short.code, 3, "{}{}", short.out, short.err);
    let d = Dir::new("layout-long-b");
    let long = "quantity,frequency,field,value,unit,orientation\nmtf,30 lp/mm,0,0.52,,T\nmtf,30 lp/mm,0,0.51,,S\nmtf,30 lp/mm,0.7,0.41,,T\nmtf,30 lp/mm,0.7,0.33,,S\n";
    let long = wavefront(&["check", &d.file("spec.csv", SPEC), &d.file("long.csv", long)]);
    assert_eq!(long.code, 3);
    assert_eq!(verdicts(&short.out), verdicts(&long.out));
    assert_eq!(verdicts(&short.out).len(), 2);
}

#[test]
fn a_utf16_export_gives_the_same_verdicts() {
    let plain = go("utf8", SPEC, TABLE.as_bytes(), LAYOUT);
    let marked = go("utf8-mark", SPEC, format!("\u{feff}{TABLE}").as_bytes(), LAYOUT);
    // Line ends of Windows, as such a file has them.
    let windows = TABLE.replace('\n', "\r\n");
    for (name, r) in [("mark", marked), ("le", go("le", SPEC, &utf16(TABLE, false), LAYOUT)), ("be", go("be", SPEC, &utf16(TABLE, true), LAYOUT)), ("crlf", go("crlf", SPEC, &utf16(&windows, false), LAYOUT))] {
        assert_eq!(r.code, 3, "{name}: {}", r.err);
        assert_eq!(r.out, plain.out, "{name}");
    }
    // Without the mark it is refused, and so is one that ends inside a character.
    let bare = &utf16(TABLE, false)[2..];
    let r = go("bare", SPEC, bare, LAYOUT);
    assert!(r.code == 2 && r.err.contains("mark at its start"), "{}{}", r.out, r.err);
    let whole = utf16(TABLE, false);
    let r = go("half", SPEC, &whole[..whole.len() - 1], LAYOUT);
    assert!(r.code == 2 && r.err.contains("ends inside a character"), "{}{}", r.out, r.err);
    // Neither UTF-8 nor UTF-16.
    let r = go("latin", SPEC, b"Frequency\tT 0 \xb5\n", LAYOUT);
    assert!(r.code == 2 && r.err.contains("is not UTF-8 text"), "{}", r.err);
}

#[test]
fn a_column_that_the_layout_names_and_the_table_lacks_stops_the_run() {
    refused("lacks", &TABLE.replace("T 0.7", "T 0.70"), LAYOUT, &["table.txt", "line 1", "no column \"T 0.7\"", "\"T 0.70\""]);
    // Also a column that is only listed as not used, and the one with the frequency.
    refused("lacks-unused", TABLE, &format!("{LAYOUT}not used = Remark\n"), &["no column \"Remark\""]);
    refused("lacks-frequency", TABLE, &LAYOUT.replace("frequency column = Frequency", "frequency column = Freq"), &["no column \"Freq\""]);
    // No line begins as the layout says.
    refused("lacks-heading", TABLE, &LAYOUT.replace("starts with = Frequency", "starts with = Spatial"), &["no line starts with \"Spatial\""]);
}

#[test]
fn a_column_that_nobody_named_stops_the_run() {
    let table = "Frequency\tT 0\tS 0\tT 0.7\tS 0.7\tT 1.0\n30\t0.52\t0.51\t0.41\t0.33\t0.10\n";
    refused("unnamed", table, LAYOUT, &["line 1", "does not name the column \"T 1.0\""]);
    // Listed as not used it is no obstacle.
    assert_eq!(go("listed", SPEC, table.as_bytes(), &format!("{LAYOUT}not used = T 1.0\n")).code, 3);
    // A column without a heading is accepted only when it is empty in every row, as after a separator at the end of each line.
    let tail = |last: &str| format!("Frequency\tT 0\tS 0\tT 0.7\tS 0.7\t\n30\t0.52\t0.51\t0.41\t0.33\t{last}\n");
    assert_eq!(go("tail", SPEC, tail("").as_bytes(), LAYOUT).code, 3);
    refused("tail-text", &tail("0.9"), LAYOUT, &["line 2", "\"0.9\"", "column 6", "no heading"]);
}

#[test]
fn a_decimal_comma_is_read_only_when_the_layout_says_so() {
    let table = TABLE.replace('.', ",").replace("T 0,7", "T 0.7").replace("S 0,7", "S 0.7");
    let comma = LAYOUT.replace("decimal = point", "decimal = comma");
    let r = go("comma", SPEC, table.as_bytes(), &comma);
    assert_eq!(r.code, 3, "{}", r.err);
    assert_eq!(verdicts(&r.out), verdicts(&go("point", SPEC, TABLE.as_bytes(), LAYOUT).out));
    // Without the line, and with decimal = point.
    refused("comma-unsaid", &table, &LAYOUT.replace("decimal = point\n", ""), &["line 2", "\"0,52\"", "decimal = comma"]);
    refused("comma-point", &table, LAYOUT, &["line 2", "\"0,52\""]);
    // With a decimal comma, 1.234 could be a thousand.
    refused("point-comma", TABLE, &comma, &["line 2", "\"0.52\" in the column \"T 0\" has a point"]);
    refused("both", TABLE, &comma.replace("separator = tab", "separator = comma"), &["layout.txt", "cannot both be true"]);
    // A decimal comma goes with semicolons.
    let r = go("semicolon", SPEC, table.replace('\t', ";").as_bytes(), &comma.replace("separator = tab", "separator = semicolon"));
    assert_eq!(r.code, 3, "{}", r.err);
    // The frequency has the same decimal sign.
    let half = "Frequency\tT\tS\n32,5\t0,40\t0,40\n";
    let r = go("frequency", "mtf, 32.5 lp/mm, field 0.7, >= 0.35\n", half.as_bytes(), &format!("decimal = comma\n{TWO}"));
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn a_frequency_that_is_not_in_the_table_is_not_checked() {
    let table = "Frequency\tT\tS\n20\t0.60\t0.60\n40\t0.40\t0.40\n";
    let r = go("between", ONE_LIMIT, table.as_bytes(), TWO);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked  ").contains("not interpolated"), "{}", r.out);
    // Cycles per degree are a different unit, and nothing is assumed about it.
    let r = go("degrees", ONE_LIMIT, b"Frequency\tT\tS\n30\t0.60\t0.60\n", &TWO.replace("lp/mm", "cycles/degree"));
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    // The unit of the frequency has no start value.
    refused("no-unit", TABLE, &LAYOUT.replace(", unit lp/mm", ""), &["line 4", "unit"]);
    refused("not-a-frequency", TABLE, &LAYOUT.replace("unit lp/mm", "unit mm"), &["line 4", "\"mm\""]);
    // A row whose frequency is empty has numbers that belong nowhere.
    refused("empty-frequency", &format!("{TABLE}\t0.1\t0.1\t0.1\t0.1\n"), LAYOUT, &["line 3", "frequency"]);
}

#[test]
fn a_second_heading_line_stops_the_run() {
    refused("blocks", &format!("{TABLE}\n{TABLE}"), LAYOUT, &["line 4", "second line of headings"]);
    // The second block has different headings, or fewer of them.
    refused("blocks-other", &format!("{TABLE}Spatial\tT 0\tS 0\tT 0.7\tS 0.7\n30\t0.1\t0.1\t0.1\t0.1\n"), LAYOUT, &["line 3"]);
    refused("blocks-fewer", &format!("{TABLE}\nField 2\n30\t0.1\n"), LAYOUT, &["line 4", "1 cells found"]);
}

#[test]
fn a_heading_that_stands_twice_stops_the_run() {
    refused("table-twice", "Frequency\tT 0\tT 0\tT 0.7\tS 0.7\n30\t0.52\t0.51\t0.41\t0.33\n", LAYOUT, &["line 1", "\"T 0\" is there twice"]);
    refused("layout-twice", TABLE, &format!("{LAYOUT}column \"T 0\" = mtf, field 1.0, tangential\n"), &["layout.txt", "line 9", "named twice"]);
    refused("layout-both", TABLE, &format!("{LAYOUT}not used = T 0\n"), &["line 9", "named twice"]);
    // Two columns with one meaning, also when the words differ.
    refused("one-meaning", TABLE, &LAYOUT.replace("column \"S 0\" = mtf, field 0, sagittal", "column \"S 0\" = MTF, T, field 0.0"), &["line 6", "same meaning", "line 5"]);
    refused("separator-twice", TABLE, &format!("{LAYOUT}separator = tab\n"), &["line 9", "given twice"]);
}

#[test]
fn an_empty_cell_is_not_checked() {
    // The limits are maximums, so a cell read as 0 would pass.
    let spec = "mtf, 30 lp/mm, field 0.7, <= 0.90\nmtf, 40 lp/mm, field 0.7, <= 0.90\n";
    for (i, cell) in ["", "-", "n/a", "N/A", "OVLD", "NaN", "inf", "9.9E37", "-9.9E+37", "9.91E37"].iter().enumerate() {
        let r = go(&format!("gap-{i}"), spec, format!("Frequency\tT\tS\n30\t0.50\t{cell}\n40\t0.40\t0.40\n").as_bytes(), TWO);
        assert_eq!(r.code, 5, "{cell:?}: {}{}", r.out, r.err);
        let v = verdicts(&r.out);
        assert!(v[0].starts_with("Not checked ") && v[0].contains("line 2") && v[0].contains("column \"S\""), "{cell:?}: {}", v[0]);
        assert!(v[1].starts_with("PASS "), "{cell:?}: a gap at 30 says nothing of 40: {}", v[1]);
    }
    // Both cells empty, and no number for the quantity anywhere.
    let r = go("gap-all", ONE_LIMIT, b"Frequency\tT\tS\n30\t\t\n", TWO);
    assert!(r.code == 5 && r.line("Not checked  ").contains("1 more cell"), "{}{}", r.out, r.err);
    // One curve misses the limit: that is a FAIL whatever the empty cell would have been.
    assert_eq!(go("gap-fail", ONE_LIMIT, b"Frequency\tT\tS\n30\t0.20\t\n", TWO).code, 3);
    // A spec line about one curve does not need the empty cell of the second one.
    assert_eq!(go("gap-one", "mtf, 30 lp/mm, field 0.7, >= 0.35, tangential\n", b"Frequency\tT\tS\n30\t0.50\t\n", TWO).code, 0);
    // Any word that is not on the list stops the run.
    refused("gap-word", "Frequency\tT\tS\n30\t0.50\tlow\n", TWO, &["line 2", "\"low\" in the column \"S\" is not a number"]);
}

#[test]
fn a_whole_field_with_an_empty_point_is_not_checked() {
    let layout = "separator = semicolon\nheading starts with = P1\ncolumn \"P1\" = luminance, point P1, unit cd/m2\ncolumn \"P2\" = luminance, point P2, unit cd/m2\ncolumn \"P3\" = luminance, point P3, unit cd/m2\n";
    let spec = "luminance, whole field, >= 100 cd/m2\nluminance, point P1, >= 100 cd/m2\n";
    let r = go("points", spec, b"P1;P2;P3\n120;110;105\n", layout);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = go("points-gap", spec, b"P1;P2;P3\n120;110;\n", layout);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let v = verdicts(&r.out);
    assert!(v[0].starts_with("Not checked ") && v[0].contains("column \"P3\"") && v[1].starts_with("PASS "), "{v:#?}");
}

/// The distortion does not depend on the frequency, so it is often in one row only.
#[test]
fn a_distortion_that_is_given_once_is_read_and_an_overload_beside_it_is_not_passed() {
    let layout = format!("{TWO}column \"Dist\" = distortion, field 1.0, unit %, once\n");
    let spec = "distortion, field 1.0, <= 2 %\n";
    let table = |second: &str| format!("Frequency\tT\tS\tDist\n30\t0.50\t0.50\t-1.6\n40\t0.40\t0.40\t{second}\n");
    let r = go("dist-once", spec, table("").as_bytes(), &layout);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"Dist\": distortion, field 1, unit %, once (no number in 1 of 2 rows)"), "{}", r.out);
    assert_eq!(go("dist-same", spec, table("-1.6").as_bytes(), &layout).code, 0);
    assert_eq!(go("dist-ovld", spec, table("OVLD").as_bytes(), &layout).code, 5);
    assert_eq!(go("dist-two", spec, table("-1.9").as_bytes(), &layout).code, 5, "two different numbers for one point");
    // The same frequency twice: the second row may be a second unit, whose distortion was not measured.
    let twice = "Frequency\tT\tS\tDist\n30\t0.50\t0.50\t-1.6\n30\t0.50\t0.50\t\n";
    let r = go("dist-unit", spec, twice.as_bytes(), &layout);
    assert!(r.code == 5 && r.line("Not checked  ").contains("each frequency once"), "{}{}", r.out, r.err);
}

/// An empty cell may be a reading that failed: at 40 lp/mm the distortion could have been -2.5, over the limit of 2 %. Only the
/// word once in the layout says that it is not, and only for one number.
#[test]
fn an_empty_cell_of_a_distortion_is_left_out_only_with_the_word_once() {
    let layout = format!("{TWO}column \"Dist\" = distortion, field 1.0, unit %, once\n");
    let bare = layout.replace(", once", "");
    let spec = "distortion, field 1.0, <= 2 %\nmtf, 30 lp/mm, field 0.7, >= 0.35\n";
    let table = "Frequency\tT\tS\tDist\n30\t0.50\t0.50\t-1.6\n40\t0.40\t0.40\t\n";
    let r = go("once-unsaid", spec, table.as_bytes(), &bare);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    let v = verdicts(&r.out);
    assert!(v[0].starts_with("Not checked ") && v[0].contains("line 3") && v[0].contains("column \"Dist\"") && v[0].contains("the word once"), "{}", v[0]);
    assert!(v[1].starts_with("PASS "), "the MTF does not need that cell: {}", v[1]);
    assert_eq!(go("once-said", spec, table.as_bytes(), &layout).code, 0);
    // Two numbers and an empty cell: the value was not written once, whatever the layout says.
    let r = go("once-two", spec, format!("{}50\t0.40\t0.40\t\n", table.replace("0.40\t\n", "0.40\t-1.6\n")).as_bytes(), &layout);
    assert!(r.code == 5 && r.line("Not checked  ").contains("it has 2 numbers"), "{}{}", r.out, r.err);
    // One number for each part, and a part without one.
    let parts = |second: &str| format!("Frequency\tSerial\tT\tS\tDist\n30\tA1\t0.50\t0.50\t-1.6\n40\tA1\t0.40\t0.40\t\n30\tA2\t0.50\t0.50\t{second}\n40\tA2\t0.40\t0.40\t\n");
    let with_parts = format!("{layout}part column = Serial\n");
    let r = go("once-parts", spec, parts("-1.5").as_bytes(), &with_parts);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(go("once-part-empty", spec, parts("").as_bytes(), &with_parts).code, 5);
    // An MTF has a value at each frequency.
    refused("once-mtf", "Frequency\tT\tS\n30\t0.50\t0.50\n", &TWO.replace("sagittal", "sagittal, once"), &["line 5", "is an MTF"]);
}

/// Without the comma the word was a part of the unit or of the point.
#[test]
fn the_word_once_without_its_comma_is_refused_with_its_line() {
    let table = "Frequency\tT\tS\tDist\n30\t0.50\t0.50\t-1.6\n40\t0.40\t0.40\t\n";
    for (i, (meaning, right)) in [
        ("distortion, field 1.0, unit % once", "unit %, once"),
        ("distortion, field 1.0, unit %Once", "unit %, once"),
        ("distortion, field 1.0, unit %;once", "unit %, once"),
        ("distortion, unit %, field 1.0 once", "field 1.0, once"),
        ("distortion, unit %, point P3 once", "point P3, once"),
        ("distortion once, field 1.0, unit %", "distortion, once"),
    ].into_iter().enumerate() {
        refused(&format!("once-comma-{i}"), table, &format!("{TWO}column \"Dist\" = {meaning}\n"), &["line 6", "no comma before the word once", right]);
    }
    // A tolerance has a free name, which may end in that word.
    let free = "separator = tab\nheading starts with = Dist\ncolumn \"Dist\" = tolerance fired once, unit mm\n";
    let r = made("tolerance fired once, <= 1 mm\n", "Dist\n0.5\n", free).unwrap();
    assert_eq!(r.exit_code(), 0, "{}", wavefront::text(&r));
}

/// By hand: 0.5 arcmin is under 1 arcmin. The name in the layout is misspelled, so nothing is judged, and the reason names it.
#[test]
fn a_misspelled_tolerance_in_a_layout_is_named_in_the_reason() {
    let layout = |name: &str| format!("separator = semicolon\nheading starts with = Tilt\ncolumn \"Tilt\" = {name}, unit arcmin\nnot used = Remark\n");
    let (spec, table) = ("tolerance tilt, <= 1 arcmin\n", b"Tilt;Remark\n0.5;ok\n");
    for (i, typed) in ["tolerance tlit", "tolerance tlt"].into_iter().enumerate() {
        let r = go(&format!("tolerance-{i}"), spec, table, &layout(typed));
        assert!(r.code == 5 && r.line("Not checked  ").contains(&format!("\"{typed}\"")), "{typed}: {}{}", r.out, r.err);
    }
    let r = go("tolerance-right", spec, table, &layout("tolerance tilt"));
    assert!(r.code == 0 && !r.out.contains("that are not used"), "{}{}", r.out, r.err);
}

/// By hand: P1 has 120, P2 has 110 and P3 has 40, and the limit is 100 over the whole field, so P3 fails. With its quantity
/// misspelled the column was left out, and the other two passed.
#[test]
fn a_quantity_that_is_not_known_is_refused_with_the_nearest_names() {
    let layout = |third: &str| format!("separator = semicolon\nheading starts with = P1\ncolumn \"P1\" = luminance, point P1, unit cd/m2\ncolumn \"P2\" = luminance, point P2, unit cd/m2\ncolumn \"P3\" = {third}\n");
    let (spec, table) = ("luminance, whole field, >= 100 cd/m2\n", "P1;P2;P3\n120;110;40\n");
    let r = go("misspelled", spec, table.as_bytes(), &layout("luminence, point P3, unit cd/m2"));
    assert!(r.code == 2 && r.out.is_empty(), "{}{}", r.out, r.err);
    for w in ["layout.txt", "line 5", "\"luminence\"", "nearest names are: luminance", "column \"P3\" = not used"] {
        assert!(r.err.contains(w), "{w:?} is not in {}", r.err);
    }
    assert_eq!(go("spelled", spec, table.as_bytes(), &layout("luminance, point P3, unit cd/m2")).code, 3);
    // To leave it out is a word of its own, and the report says so.
    let r = go("left-out", spec, table.as_bytes(), &layout("not used"));
    assert!(r.code == 0 && r.out.contains("\"P3\": not used"), "{}{}", r.out, r.err);
    for (typed, words) in [
        ("mft, field 0", "mtf"),
        ("distorsion, field 1.0", "distortion"),
        ("tolerence tilt", "tolerance tilt"),
        ("field of view", "field of view horizontal"),
        ("wavefront error", "wavefront error rms"),
        // A quantity of a spec line that Wave calculates: a column of it would never be read.
        ("white point, point P3", "chromaticity x"),
        ("not used, point P3", "written alone"),
        // Nothing is near, so all names are listed.
        ("remark", "eyebox width"),
    ] {
        let r = go("unknown", spec, table.as_bytes(), &layout(typed));
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("line 5") && r.err.contains(words), "{typed}: {}{}", r.out, r.err);
    }
}

/// The layout knows every quantity that a measured file may have: those of all examples, and those of the help that they lack.
#[test]
fn every_quantity_of_a_measured_file_may_be_named_in_a_layout() {
    let mut names: Vec<String> = ["illuminance", "chromaticity u'", "chromaticity v'", "strehl ratio", "Strehl", "horizontal FOV", "half field of view diagonal", "lateral colour", "contrast ratio", "white luminance", "black luminance", "ghost level", "ghost luminance", "image luminance", "stray light", "lens chief ray angle", "sensor chief ray angle", "pixel crosstalk", "waveguide efficiency", "input flux", "diattenuation", "retardance", "seidel spherical", "seidel coma", "seidel astigmatism", "seidel field curvature", "seidel distortion", "chief ray x", "chief ray y", "focal length", "total track", "outer diameter", "mass", "shortest wavelength", "longest wavelength", "tolerance element 2 decenter"].map(String::from).to_vec();
    for f in std::fs::read_dir(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("example")).unwrap() {
        let p = f.unwrap().path();
        if p.to_string_lossy().ends_with("-measured.csv") {
            let text = std::fs::read_to_string(&p).unwrap();
            names.extend(text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).skip(1).map(|l| l.split(',').next().unwrap_or_default().trim().to_string()));
        }
    }
    assert!(names.iter().any(|n| n == "mtf") && names.iter().any(|n| n == "encircled energy"), "the examples were read");
    for n in names {
        let layout = format!("separator = tab\nheading starts with = F\nfrequency column = F, unit lp/mm\ncolumn \"X\" = {n}\n");
        let r = made("eye relief, >= 12 mm\n", "F\tX\n30\t0.5\n", &layout);
        assert!(r.is_ok(), "{n}: {:?}", r.err());
    }
}

#[test]
fn a_table_that_ends_inside_a_number_is_not_passed() {
    let r = go("cut", ONE_LIMIT, b"Frequency\tS\tT\n30\t0.41\t0.4", TWO);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked  ").contains("no line end"), "{}", r.out);
    assert_eq!(go("whole", ONE_LIMIT, b"Frequency\tS\tT\n30\t0.41\t0.41\n", TWO).code, 0);
    // The last column is not used: every number before it is whole.
    assert_eq!(go("cut-remark", ONE_LIMIT, b"Frequency\tS\tT\tRemark\n30\t0.41\t0.41\tgoo", &format!("{TWO}not used = Remark\n")).code, 0);
    // The last column is the frequency (3 of 30 would be a different row), or the number of the part.
    assert_eq!(go("cut-frequency", "mtf, 3 lp/mm, field 0.7, >= 0.35\n", b"S\tT\tFrequency\n0.41\t0.41\t3", &TWO.replace("starts with = Frequency", "starts with = S")).code, 5);
    let parts = format!("{TWO}part column = Serial\n");
    assert_eq!(go("cut-part", ONE_LIMIT, b"Frequency\tS\tT\tSerial\n30\t0.41\t0.41\tA", &parts).code, 5);
    assert_eq!(go("cut-part-whole", ONE_LIMIT, b"Frequency\tS\tT\tSerial\n30\t0.41\t0.41\tA\n", &parts).code, 0);
}

/// The distortion is in the first row only, and the file stops just before the last cell of the second. A number there, such
/// as -2.5, would be a second value for the point, so the empty cell is not taken as one that was left empty.
#[test]
fn a_table_that_ends_before_its_last_cell_does_not_excuse_it() {
    let layout = format!("{TWO}column \"Dist\" = distortion, field 1.0, unit %, once\n");
    let spec = "distortion, field 1.0, <= 2 %\n";
    let table = "Frequency\tT\tS\tDist\n30\t0.50\t0.50\t-1.6\n40\t0.40\t0.40\t";
    let r = go("cut-before", spec, table.as_bytes(), &layout);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert_eq!(go("cut-before-whole", spec, format!("{table}\n").as_bytes(), &layout).code, 0);
}

/// A part with no number in any cell has no row to be judged from. By hand: A1 holds both curves at 30 lp/mm, and A2 has only
/// empty cells, at 20 lp/mm, which no line of the spec asks for.
#[test]
fn a_part_with_no_number_at_all_is_not_left_out() {
    let layout = format!("{TWO}part column = Serial\n");
    let table = "Frequency\tSerial\tT\tS\n30\tA1\t0.41\t0.40\n20\tA2\t\t\n";
    let r = go("lone-part", ONE_LIMIT, table.as_bytes(), &layout);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(r.line("Not checked  ").contains("part \"A2\" has no number"), "{}", r.out);
}

/// A table and a layout cut at every byte give no PASS that the whole ones do not give in the same words.
#[test]
fn a_table_or_a_layout_cut_anywhere_gives_no_new_pass() {
    let table = "Bench 3\nFrequency\tT 0\tS 0\tT 0.7\tS 0.7\n20\t0.62\t0.61\t0.51\t0.43\n30\t0.52\t0.51\t0.41\t0.33\n";
    let spec = "mtf, 20 lp/mm, field 0, >= 0.50\nmtf, 20 lp/mm, field 0.7, >= 0.35\nmtf, 30 lp/mm, field 0, >= 0.50\nmtf, 30 lp/mm, field 0.7, >= 0.35\n";
    let pass = |t: &str, l: &str| -> Vec<String> {
        made(spec, t, l).map(|r| wavefront::text(&r).lines().filter(|l| l.starts_with("PASS ")).map(String::from).collect()).unwrap_or_default()
    };
    let all = pass(table, LAYOUT);
    assert_eq!(all.len(), 3, "{all:#?}");
    for n in 0..table.len() {
        assert!(pass(&table[..n], LAYOUT).iter().all(|p| all.contains(p)), "the table cut at {n}");
    }
    for n in 0..LAYOUT.len() {
        assert!(pass(table, &LAYOUT[..n]).iter().all(|p| all.contains(p)), "the layout cut at {n}");
    }
}

#[test]
fn two_parts_in_one_table_are_judged_each() {
    let layout = "separator = semicolon\ndecimal = comma\nheading starts with = Serial\npart column = Serial\nfrequency column = Frequency, unit lp/mm\ncolumn \"T\" = mtf, field 0.7, tangential\ncolumn \"S\" = mtf, field 0.7, sagittal\n";
    let table = |second: &str| format!("Serial;Frequency;T;S\nA1;30;0,41;0,40\nA2;30;{second}\n");
    let r = go("parts", ONE_LIMIT, table("0,41;0,33").as_bytes(), layout);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.line("FAIL ").contains("part A2: 0.33"), "{}", r.out);
    assert_eq!(go("parts-good", ONE_LIMIT, table("0,41;0,36").as_bytes(), layout).code, 0);
    // The second part has no number at all, and it is not left out for that.
    let r = go("parts-empty", ONE_LIMIT, table(";").as_bytes(), layout);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    // A row without a part belongs to no part.
    assert_eq!(go("parts-none", ONE_LIMIT, table("0,41;0,36").replace("A2;", ";").as_bytes(), layout).code, 5);
}

#[test]
fn the_report_says_which_column_became_which_point() {
    let d = Dir::new("layout-report");
    let table = utf16("Bench 3\nWarm\n\nFrequency\tT 0.7\tS 0.7\tRemark\n30\t0.41\t0.40\tok\n", false);
    let layout = "separator = tab\nheading starts with = Frequency\nfrequency column = Frequency, unit lp/mm\ncolumn \"T 0.7\" = mtf, field 0.7, tangential\ncolumn \"S 0.7\" = mtf, field 0.7, sagittal\nnot used = Remark\n";
    let (s, l, t, page) = (d.file("spec.csv", ONE_LIMIT), d.file("bench.layout.txt", layout), d.0.join("table.txt"), d.0.join("r.html"));
    std::fs::write(&t, &table).unwrap();
    let r = wavefront(&["check", &s, &t.to_string_lossy(), "--layout", &l, "--to", &page.to_string_lossy()]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let want = ["Columns of table.txt, read with the layout bench.layout.txt:", "  \"Frequency\": frequency in lp/mm", "  \"T 0.7\": mtf, field 0.7, tangential", "  \"S 0.7\": mtf, field 0.7, sagittal", "  \"Remark\": not used", "  Lines 1 to 3: before the headings, not read (3 lines)"];
    let lines: Vec<&str> = r.out.lines().collect();
    let at = lines.iter().position(|l| *l == want[0]).unwrap_or_else(|| panic!("{}", r.out));
    assert_eq!(lines[at..at + want.len()], want);
    assert!(at < lines.iter().position(|l| l.starts_with("PASS ")).expect("a result"), "above the results");
    // On the page the list is in the head, before the limits, and once more as a table. The hashes are of the bytes of the files.
    let html = std::fs::read_to_string(&page).unwrap();
    let first = html.find("&quot;T 0.7&quot;: mtf, field 0.7, tangential").expect("the list of columns");
    assert!(first < html.find("<h2>Limits</h2>").expect("the limits"));
    assert!(html.contains(&sha256(&table)) && html.contains(&sha256(layout.as_bytes())) && html.contains(&sha256(ONE_LIMIT.as_bytes())));
    // The same in the JSON.
    let r = wavefront(&["check", &s, &t.to_string_lossy(), "--layout", &l, "--json"]);
    let j: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!((j["columns"][1]["column"].as_str(), j["columns"][1]["read_as"].as_str()), (Some("T 0.7"), Some("mtf, field 0.7, tangential")));
}

/// Without a layout the output has nothing new in it, and a table is refused as before.
#[test]
fn a_file_without_a_layout_reads_as_before() {
    let r = wavefront(&["check", &example("vr-lens-spec.csv"), &example("vr-lens-measured.csv"), "--json"]);
    let j: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert!(r.code == 3 && j.get("columns").is_none(), "{}", r.out);
    let d = Dir::new("layout-none");
    let (s, t, l) = (d.file("spec.csv", SPEC), d.file("table.txt", TABLE), d.file("layout.txt", LAYOUT));
    let r = wavefront(&["check", &s, &t]);
    assert!(r.code == 2 && r.err.contains("the header has no \"quantity\" column"), "{}", r.err);
    // The option needs its file, once.
    assert_eq!(wavefront(&["check", &s, &t, "--layout"]).code, 2);
    assert_eq!(wavefront(&["check", &s, &t, "--layout", &l, "--layout", &l]).code, 2);
    assert_eq!(wavefront(&["check", &s, &t, "--layout", "not-there.txt"]).code, 2);
}

#[test]
fn a_row_with_a_different_number_of_cells_stops_the_run_and_a_row_after_an_empty_line_is_read() {
    refused("fewer", &format!("{TABLE}40\t0.40\t0.40\t0.40\n"), LAYOUT, &["line 3", "4 cells found", "are 5"]);
    refused("more", &format!("{TABLE}40\t0.40\t0.40\t0.40\t0.40\t0.40\n"), LAYOUT, &["line 3", "6 cells found"]);
    // An empty line, one with separators only, and spaces round a heading and a number.
    let table = "  Frequency \t T \tS\n20\t0.60\t0.60\n\n\t\t\n 30 \t 0.50 \t0.20\n";
    assert_eq!(go("after-empty", ONE_LIMIT, table.as_bytes(), TWO).code, 3, "the row that fails is after the empty lines");
}

#[test]
fn a_layout_with_a_line_that_cannot_be_read_is_refused_with_its_line() {
    let with = |old: &str, new: &str| LAYOUT.replace(old, new);
    let t7 = "column \"T 0.7\" = mtf, field 0.7, tangential";
    for (i, (layout, words)) in [
        (with(t7, "column \"T 0.7\" ="), ["line 7", "has no meaning yet"]),
        (with("decimal = point", "decimal ="), ["line 2", "\"decimal\" is blank"]),
        (with("separator = tab", "separator = pipe"), ["line 1", "\"pipe\""]),
        (with("separator = tab\n", ""), ["layout.txt", "no line gives the separator"]),
        (with("heading starts with = Frequency\n", ""), ["layout.txt", "where the headings are"]),
        (with(t7, "column T 0.7 = mtf, field 0.7, tangential"), ["line 7", "in quotes"]),
        (with(t7, "column \"T 0.7\" = mtf, field 0.7, tangent"), ["line 7", "\"tangent\" is not recognized"]),
        (with(t7, "column \"T 0.7\" = mtf, field 0.7 foo, tangential"), ["line 7", "\"foo\""]),
        (with(t7, "column \"T 0.7\" = mtf, field 0.7, field 1.0, tangential"), ["line 7", "field twice"]),
        (with(t7, "column \"T 0.7\" = field 0.7, tangential, mtf"), ["line 7", "quantity comes first"]),
        (with("frequency column = Frequency, unit lp/mm\n", "not used = Frequency\n"), ["line 5", "names no frequency column"]),
        (with("decimal = point", "thousands = none"), ["line 2", "\"thousands\" is not recognized"]),
        (with("decimal = point", "a note"), ["line 2", "has no ="]),
        ("separator = tab\nheading starts with = Frequency\nnot used = Frequency\n".to_string(), ["layout.txt", "no column has a meaning"]),
        // The end may be cut: field 0.7 kept as field 0.
        (format!("{}column \"T 0.7\" = mtf, tangential, field 0.7", with(&format!("{t7}\n"), "")), ["layout.txt", "no line end"]),
    ].into_iter().enumerate() {
        refused(&format!("bad-{i}"), TABLE, &layout, &words);
    }
}

#[test]
fn a_heading_may_have_a_comma_or_a_quote_and_a_column_may_name_its_eye_and_wavelength() {
    let layout = "separator = tab\nheading starts with = \"Freq, lp/mm\"\nfrequency column = \"Freq, lp/mm\", unit lp/mm\ncolumn \"\"T\" = left\" = mtf, field 0.7, T, eye left, wavelength 550 nm\ncolumn \"S\" = mtf, field 0.7, S, eye left, wavelength 550 nm\nnot used = \"a, b\", c\n";
    let table = "Freq, lp/mm\t\"T\" = left\tS\ta, b\tc\n30\t41\t40\tx\ty\n";
    // One eye alone is Not checked, as in the long file.
    let r = go("quotes", ONE_LIMIT, table.replace("41", "0.41").replace("40", "0.40").as_bytes(), layout);
    assert!(r.code == 5 && r.out.contains("only the left eye"), "{}{}", r.out, r.err);
    assert!(r.out.contains("mtf, field 0.7, tangential, eye left, wavelength 550 nm"), "{}", r.out);
    // Percent, when the layout says so. Without it 41 is no MTF, and it is not read as a percent.
    let percent = "Frequency\tT\tS\n30\t41\t40\n";
    assert_eq!(go("no-percent", ONE_LIMIT, percent.as_bytes(), TWO).code, 5);
    assert_eq!(go("percent", ONE_LIMIT, percent.as_bytes(), &TWO.replace("tangential", "tangential, unit %").replace("sagittal", "sagittal, unit %")).code, 0);
}

/// One line of the table has the columns in focus and those out of it. The line is not left out for the second ones: by hand the
/// worse curve in focus is 0.40, and out of focus it is 0.10.
#[test]
fn a_column_out_of_focus_does_not_take_the_ones_in_focus_with_it() {
    let layout = format!("{TWO}column \"T far\" = mtf, field 0.7, tangential, defocus 0.1 mm\ncolumn \"S far\" = mtf, field 0.7, sagittal, defocus 0.1 mm\n");
    for far in ["0.10\t0.10", "\t"] {
        let r = go("focus", ONE_LIMIT, format!("Frequency\tT\tS\tT far\tS far\n30\t0.41\t0.40\t{far}\n").as_bytes(), &layout);
        assert_eq!(r.code, 0, "{far:?}: {}{}", r.out, r.err);
    }
    // Without the columns in focus nothing is judged.
    let only = format!("{}not used = T, S\n", layout.replace("column \"T\" = mtf, field 0.7, tangential\n", "").replace("column \"S\" = mtf, field 0.7, sagittal\n", ""));
    let r = go("focus-only", ONE_LIMIT, b"Frequency\tT\tS\tT far\tS far\n30\t0.41\t0.40\t0.60\t0.60\n", &only);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
}

/// A layout to start from has every heading and no meaning, and it is refused until a person has finished it.
#[test]
fn a_started_layout_has_every_heading_and_is_refused_until_it_is_finished() {
    let table = "Bench 3, warm\nFrequency\tT 0\tS 0\tT 0.7\tS 0.7\tRemark\n30\t0.52\t0.51\t0.41\t0.33\tok\n";
    let text = wavefront::start_layout("table.txt", table).unwrap();
    for h in ["Frequency", "T 0", "S 0", "T 0.7", "S 0.7", "Remark"] {
        assert!(text.lines().any(|l| l == format!("column \"{h}\" =")), "{h}: {text}");
    }
    assert!(text.contains("\nseparator = tab\n") && text.contains("\nheading starts with = Frequency\n") && text.contains("\ndecimal =\n") && wavefront::is_layout(&text), "{text}");
    refused("started", table, &text, &["layout.txt", "is blank"]);
    let mut done = text.replace("\ndecimal =\n", "\ndecimal = point\n").replace("\nfrequency column =\n", "\nfrequency column = Frequency, unit lp/mm\n").replace("column \"Frequency\" =\n", "");
    refused("half-done", table, &done, &["has no meaning yet"]);
    for (h, what) in [("T 0", "mtf, field 0, T"), ("S 0", "mtf, field 0, S"), ("T 0.7", "mtf, field 0.7, T"), ("S 0.7", "mtf, field 0.7, S")] {
        done = done.replace(&format!("column \"{h}\" =\n"), &format!("column \"{h}\" = {what}\n"));
    }
    done = done.replace("column \"Remark\" =\n", "not used = Remark\n");
    let r = go("done", SPEC, table.as_bytes(), &done);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    // A file that is no table, and one whose headings cannot be told apart.
    assert!(wavefront::start_layout("a.txt", "hello\n").unwrap_err().contains("not a table"));
    assert!(wavefront::start_layout("a.txt", "f;T;T\n30;1;2\n").unwrap_err().contains("twice"));
    // A first heading that is empty: the line begins with its separator.
    let bare = wavefront::start_layout("a.txt", ";T;S\n30;0,5;0,4\n").unwrap();
    assert!(bare.contains("separator = semicolon\n") && bare.contains("heading starts with = ;T\n"), "{bare}");
}

/// With a decimal comma every number has a comma in it, and so may the lines above the table. By hand: of 30;0,5 the semicolon
/// makes the two numbers 30 and 0,5, and the comma makes one, 5.
#[test]
fn a_started_layout_finds_the_semicolon_of_a_table_with_decimal_commas() {
    for above in ["", "Bench 3, warm\nLens A, run 2\n", "Date, 24, 12, 2026\nBench 3, warm\nLens A, run 2\nOperator B, day\n"] {
        let text = wavefront::start_layout("a.txt", &format!("{above}f;T\n30;0,5\n")).unwrap();
        assert!(text.contains("\nseparator = semicolon\n") && text.contains("\nheading starts with = f\n"), "{above:?}: {text}");
        assert!(text.contains("\ncolumn \"f\" =\ncolumn \"T\" =\n"), "{above:?}: {text}");
    }
    // A table with commas stays one, also with a semicolon in a remark and above it.
    let text = wavefront::start_layout("a.txt", "Bench 3; warm\nf,T,Remark\n30,0.5,ok; warm\n40,0.4,ok; cold\n").unwrap();
    assert!(text.contains("\nseparator = comma\n") && text.contains("\nheading starts with = f\n"), "{text}");
}

/// The word once is proposed for a column with exactly one number and nothing else in it, and a person decides.
#[test]
fn a_started_layout_proposes_once_for_a_column_with_one_number() {
    let of = |last: &str| wavefront::start_layout("a.txt", &format!("Frequency\tT\tDist\n30\t0.5\t-1.6\n40\t0.4\t{last}\n")).unwrap();
    let text = of("");
    let at = text.lines().position(|l| l == "column \"Dist\" =").expect("the column");
    let above: Vec<&str> = text.lines().skip(at - 2).take(2).collect();
    assert!(above[0].starts_with("# \"Dist\" has one number") && above[1].starts_with("# only once"), "{text}");
    assert_eq!(text.matches("has one number").count(), 1, "{text}");
    for full in ["-1.6", "OVLD"] {
        assert!(!of(full).contains("has one number"), "{full}");
    }
}

/// The table of the guide, by hand: 0.51 is 0.01 over 0.50, 0.33 is 0.02 under 0.35, a distortion of 1.6 % is under 2 %, and
/// the sagittal cell at 40 lp/mm says OVLD.
#[test]
fn the_example_table_gives_the_results_that_the_guide_says() {
    let r = wavefront(&["check", &example("bench-spec.csv"), &example("bench-table.txt"), "--layout", &example("bench-layout.txt")]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let v = verdicts(&r.out);
    assert_eq!(v.len(), 4, "{v:#?}");
    for (line, word) in v.iter().zip(["PASS ", "FAIL ", "PASS ", "Not checked "]) {
        assert!(line.starts_with(word), "{v:#?}");
    }
    assert!(v[3].contains("line 8") && v[3].contains("\"OVLD\"") && v[3].contains("column \"S 0.7\""), "{}", v[3]);
}

#[test]
fn a_spec_is_told_from_a_table_by_its_first_line() {
    for spec in ["mtf, 30 lp/mm, field 0.7, banana\n", "# note\nfocal length, 22 mm\n", "distortion\n"] {
        assert!(wavefront::starts_like_spec(spec), "{spec}");
    }
    for table in [TABLE, "Bench 3 export\n", "Frequency, T 0\n30, 0.5\n", ""] {
        assert!(!wavefront::starts_like_spec(table), "{table}");
    }
}
