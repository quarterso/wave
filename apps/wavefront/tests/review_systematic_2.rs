//! Round-two review of the cut guard on the last line.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

fn file(text: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let p = std::env::temp_dir().join(format!("wavefront-rvsys2-{}-{}.csv", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    std::fs::write(&p, text).unwrap();
    p
}

fn check(spec: &str, measured: &str) -> (u8, String) {
    let (s, m) = (file(spec), file(measured));
    let out = wavefront::run(&["check".into(), s.display().to_string(), m.display().to_string()]);
    std::fs::remove_file(s).ok();
    std::fs::remove_file(m).ok();
    (out.code, format!("{}{}", out.stdout, out.stderr))
}

const SPEC: &str = "eyebox width, >= 10 mm\n";

// The last line is a comment with no line end: the data row before it has its line end and is whole.
#[test]
fn a_last_comment_line_without_line_end_does_not_make_the_row_before_it_cut() {
    let (code, out) = check(SPEC, "quantity,frequency,field,unit,value\neyebox width,,,mm,12.5\n# exported by rig 3");
    assert_eq!(code, 0, "{out}");
}

// Whole last line with trailing blanks: the value is whole.
#[test]
fn a_last_line_with_trailing_space_is_whole() {
    let (code, out) = check(SPEC, "quantity,frequency,field,unit,value\neyebox width,,,mm,12.5 ");
    assert_eq!(code, 0, "{out}");
}

// Value is not the last column and the unit is whole ("mm"): the value is whole.
#[test]
fn value_before_unit_with_a_whole_unit_and_no_line_end_is_whole() {
    let (code, out) = check(SPEC, "quantity,frequency,field,value,unit\neyebox width,,,12.5,mm");
    assert_eq!(code, 0, "{out}");
}

// The last line is another quantity: a requirement on eyebox width is not made not-checked by it.
#[test]
fn a_cut_last_row_of_another_quantity_does_not_stop_this_one() {
    let (code, out) = check(SPEC, "quantity,frequency,field,unit,value\neyebox width,,,mm,12.5\neye relief,,,mm,18");
    assert_eq!(code, 0, "{out}");
}

// Upper-case or spaced header words.
#[test]
fn capitalised_header_and_cut_last_value_is_not_checked() {
    let (code, out) = check("eyebox width, <= 12 mm\n", "Quantity,Frequency,Field,Unit,Value\neyebox width,,,mm,12");
    assert_ne!(code, 0, "{out}");
}

// Windows line ends, last row without one.
#[test]
fn crlf_file_with_cut_last_value_is_not_checked() {
    let (code, out) = check("eyebox width, <= 12 mm\r\n", "quantity,frequency,field,unit,value\r\neyebox width,,,mm,12");
    assert_ne!(code, 0, "{out}");
}

#[test]
fn the_cut_message_tells_what_to_do() {
    let (code, out) = check("eyebox width, <= 12 mm\n", "quantity,frequency,field,unit,value\neyebox width,,,mm,12");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("line end") && out.contains("export"), "{out}");
}
