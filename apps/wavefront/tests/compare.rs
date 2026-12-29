//! Row 20 (round 4): `wave compare SPEC.csv OLD.csv NEW.csv`, two builds of the same results against one spec. Made-up files.
//! By hand (spec: eyebox width >= 10 mm, eye relief >= 12 mm, eyebox height >= 8 mm, field of view horizontal >= 95 deg, MTF at
//! 30 lp/mm and field 0.7 >= 0.35): OLD margins are +1.5 mm, +1 mm, +0.5 mm, +1 deg and +0.06. NEW has the eyebox width at 11 mm
//! (margin +1.0, so 0.5 mm less room), the eye relief at 11.5 mm (margin -0.5: crossed), the eyebox height as 0.85 cm (the same
//! 8.5 mm in another unit), the field of view as before, and no MTF row at all.

mod common;
use common::{wavefront, Dir};

const SPEC: &str = "eyebox width, >= 10 mm\neye relief, >= 12 mm\neyebox height, >= 8 mm\nfield of view, horizontal, >= 95 deg\nmtf, 30 lp/mm, field 0.7, >= 0.35\n";
const HEAD: &str = "quantity,frequency,field,value,unit\n";
const OLD: &str = "eyebox width,,,11.5,mm\neye relief,,,13,mm\neyebox height,,,8.5,mm\nfield of view horizontal,,,96,deg\nmtf,30 lp/mm,0.7,0.41,\n";
const NEW: &str = "eyebox width,,,11,mm\neye relief,,,11.5,mm\neyebox height,,,0.85,cm\nfield of view horizontal,,,96,deg\n";

fn tag<'a>(out: &'a str, tag: &str, word: &str) -> &'a str {
    out.lines().find(|l| l.starts_with(&format!("{tag} ")) && l.to_lowercase().contains(word)).unwrap_or_else(|| panic!("no {tag} line with {word:?} in:\n{out}"))
}

fn run(d: &Dir, old: &str, new: &str) -> common::Run {
    let (s, a, b) = (d.file("spec.csv", SPEC), d.file("old.csv", &format!("{HEAD}{old}")), d.file("new.csv", &format!("{HEAD}{new}")));
    wavefront(&["compare", &s, &a, &b])
}

#[test]
fn what_got_worse_crossed_its_limit_is_missing_or_in_another_unit() {
    let d = Dir::new("cmp1");
    let r = run(&d, OLD, NEW);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let w = tag(&r.out, "WORSE", "eyebox width");
    assert!(w.contains("margin 1.5 to 1") && w.contains("0.5") && w.contains("less room"), "{w}");
    let c = tag(&r.out, "CROSSED", "eye relief");
    assert!(c.contains("inside its limit in OLD") && c.contains("outside it in NEW"), "{c}");
    // The same field of view is the same, and the eyebox height in another unit has the same margin.
    tag(&r.out, "same", "field of view");
    tag(&r.out, "same", "eyebox height");
    // The MTF that NEW does not have is never "same": the requirement and the row are both named.
    let m = tag(&r.out, "MISSING", "mtf");
    assert!(m.contains("Not checked in NEW"), "{m}");
    assert!(r.out.lines().any(|l| l.starts_with("MISSING mtf") && l.contains("this row is in OLD and not in NEW")), "{}", r.out);
    // The unit of one row differs: said, with both numbers.
    let u = tag(&r.out, "UNIT", "eyebox height");
    assert!(u.contains("OLD gives 8.5 mm, NEW gives 0.85 cm") && u.contains("which check converts"), "{u}");
    assert!(!r.out.lines().any(|l| l.starts_with("same") && l.to_lowercase().contains("mtf")), "{}", r.out);
}

#[test]
fn the_other_way_round_is_better_and_back_inside_and_a_missing_row_still_counts() {
    let d = Dir::new("cmp2");
    // OLD and NEW swapped: no limit is crossed in NEW, so the exit is 5 (the MTF row stands in NEW only).
    let r = run(&d, NEW, OLD);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(tag(&r.out, "BETTER", "eyebox width").contains("0.5") && tag(&r.out, "BETTER", "eyebox width").contains("more room"), "{}", r.out);
    assert!(tag(&r.out, "BETTER", "eye relief").contains("back inside its limit"), "{}", r.out);
    assert!(tag(&r.out, "MISSING", "mtf").contains("Not checked in OLD"), "{}", r.out);
    // Outside the limit in both: still a FAIL, and better or worse is said.
    let r = run(&d, "eyebox width,,,9,mm\n", "eyebox width,,,9.5,mm\n");
    assert_eq!(r.code, 3, "{}", r.out);
    let l = tag(&r.out, "BETTER", "eyebox width");
    assert!(l.contains("outside its limit in both") && l.contains("0.5") && l.contains("more room"), "{l}");
}

#[test]
fn identical_files_are_the_same_only_where_something_was_checked() {
    let d = Dir::new("cmp3");
    let r = run(&d, OLD, OLD);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(r.out.lines().filter(|l| l.starts_with("same ")).count(), 5, "{}", r.out);
    // A row that neither file has is Not checked in both: never "same".
    let r = run(&d, &OLD.replace("mtf,30 lp/mm,0.7,0.41,\n", ""), &OLD.replace("mtf,30 lp/mm,0.7,0.41,\n", ""));
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(tag(&r.out, "MISSING", "mtf").contains("Not checked in OLD") && r.out.lines().filter(|l| l.starts_with("same ")).count() == 4, "{}", r.out);
}

#[test]
fn files_that_cannot_be_read_are_refused() {
    let d = Dir::new("cmp4");
    let (s, a) = (d.file("spec.csv", SPEC), d.file("old.csv", &format!("{HEAD}{OLD}")));
    assert_eq!(wavefront(&["compare", &s, &a]).code, 2);
    assert_eq!(wavefront(&["compare", &s, &a, "/nonexistent/new.csv"]).code, 2);
    let r = wavefront(&["compare", &s, &a, &a, "mtf, 30 lp/mm"]);
    assert!(r.code == 2 && r.err.contains("nothing after them"), "{}", r.err);
    let dup = d.file("dup.csv", &format!("{HEAD}{OLD}eyebox width,,,11.5,mm\n"));
    assert_eq!(wavefront(&["compare", &s, &a, &dup]).code, 2);
}

#[test]
fn a_new_file_cut_at_every_byte_is_never_the_same() {
    let d = Dir::new("cmp5");
    let (s, a) = (d.file("spec.csv", SPEC), d.file("old.csv", &format!("{HEAD}{OLD}")));
    let whole = format!("{HEAD}{OLD}");
    let b = d.0.join("cut.csv").to_string_lossy().into_owned();
    std::fs::write(&b, &whole).unwrap();
    assert_eq!(wavefront(&["compare", &s, &a, &b]).code, 0, "the whole file is the same as the old one");
    for n in 0..whole.len() {
        std::fs::write(&b, &whole.as_bytes()[..n]).unwrap();
        let r = wavefront(&["compare", &s, &a, &b]);
        assert!(r.code == 2 || r.code == 5, "cut at {n} of {} bytes: exit {} {}", whole.len(), r.code, r.out);
    }
}
