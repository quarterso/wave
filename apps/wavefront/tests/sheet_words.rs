//! Files as Excel saves them: a comment with a comma in it, which stands in quotes, and a sheet of a country that writes 0,35.
//! Each command that reads comments has a test in both directions: the quoted comment changes nothing, and the same with its
//! quote not closed on the line is no comment.

mod common;
use common::{wavefront, Dir, Run};

const SPEC: &str = "mtf,30 lp/mm,field 0.7,>= 0.35\n";
const ROWS: &str = "quantity,frequency,field,value,unit\nmtf,30 lp/mm,0.7,0.41,\n";

fn code(spec: &str, rows: &str) -> Result<i32, String> {
    wavefront::check("spec.csv", spec, "measured.csv", rows).map(|r| r.exit_code())
}

/// By hand: 0.41 is over 0.35.
#[test]
fn a_comment_that_a_sheet_put_in_quotes_is_a_comment() {
    let (spec, rows) = (format!("\"# VR lens, rev B\",,,\n{SPEC}"), format!("\u{feff}\"# Bench 3, 23 C, \"\"warm\"\"\",,,,\n{ROWS}"));
    assert_eq!([code(&spec, ROWS), code(SPEC, &rows), code(&spec, &rows)], [Ok(0), Ok(0), Ok(0)]);
    // At the end, where a file without a line end is looked at for a cut.
    assert_eq!(code(&format!("{SPEC}\"# end, rev 3\""), &format!("{ROWS}\"# end, rev 3\"")), Ok(0));
    // The limit still counts: 0.41 is under 0.50.
    assert_eq!(code(&spec.replace("0.35", "0.50"), &rows), Ok(3));
}

/// A cell with line breaks in it goes on over the next lines. They are not read as if they stood in the sheet.
#[test]
fn a_quote_that_is_not_closed_on_the_line_is_no_comment() {
    assert!(code(&format!("\"# old\nmtf, 30 lp/mm, field 0.7, >= 0.2\nend\",,,\n{SPEC}"), ROWS).is_err());
    assert!(code(SPEC, &format!("\"# old,\n{ROWS}end\",,,,\n")).is_err());
    assert!(!wavefront::is_comment("\"# old, x") && wavefront::is_comment("\"# old, x\",,") && wavefront::is_comment("# a \" b") && !wavefront::is_comment("\"mtf\",1"));
}

#[test]
fn the_other_commands_that_read_a_measured_file_know_the_comment_too() {
    let d = Dir::new("sheet-words");
    let rows = format!("\"# Bench 3, 23 C\",,,,\n{ROWS}");
    let (spec, old, new) = (d.file("spec.csv", SPEC), d.file("old.csv", &rows), d.file("new.csv", &rows.replace("0.41", "0.40")));
    let r = wavefront(&["compare", &spec, &old, &new]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = wavefront(&["conventions", &old, &new]);
    assert!(r.code != 2 && !r.out.contains("# Bench"), "{}{}", r.out, r.err);
}

#[test]
fn a_spec_with_semicolons_is_told_what_to_change() {
    for spec in ["mtf;30 lp/mm;field 0,7;>= 0,35\n", "mtf;30 lp/mm;field 0.7;>= 0.35\n", "eye relief;>= 12,5 mm\n"] {
        let e = code(spec, ROWS).unwrap_err();
        assert!(e.contains("line 1") && e.contains("separated by semicolons") && e.contains("each semicolon to a comma"), "{e}");
    }
    // A word that is not known has the list of those that are, and a semicolon in a later cell or in a name is no fault of the columns.
    assert!(code("mft, 30 lp/mm, field 0.7, >= 0.35\n", ROWS).unwrap_err().contains("knows: mtf, distortion"));
    assert_eq!(code("tolerance tip;1, <= 1 mm\n", ROWS), Ok(5));
    // A table is still no spec.
    assert!(!wavefront::starts_like_spec("Frequency;T 0.7\n30;0.41\n"));
}

/// The quoted cell is a comment only when the empty cells of a sheet are all that follows it. A program that quotes every word
/// writes a row so: that row is read, or the part that fails would be left out.
#[test]
fn a_row_that_begins_with_a_quoted_hash_is_no_comment() {
    for yes in ["# a, b", "\"# a, b\"", "\"# a, b\" ,,, ", "\"# a; b\";;;", "\"# say \"\"no\"\", twice\",,"] {
        assert!(wavefront::is_comment(yes), "{yes}");
    }
    for no in ["\"#2\",9,mm", "\"#2\",\"9\",\"mm\"", "\"#2\",\"\",\"\"", "\"# a\" b", "\"# say \"\"", "\"#", "x,# a"] {
        assert!(!wavefront::is_comment(no), "{no}");
    }
    let d = Dir::new("sheet-hash-row");
    let parts = d.file("p.csv", "part,value,unit\n\"#1\",9,mm\nSN2,11,mm\nSN3,11,mm\nSN4,11,mm\nSN5,11,mm\n");
    let r = wavefront(&["spread", &parts, "eyebox width >= 10 mm"]);
    assert!(r.code == 3 && r.out.contains("#1"), "{} {}{}", r.code, r.out, r.err);
}

/// A comment as Excel saves it, with the padding of its sheet.
const QUOTED: &str = "\"# rev B, 23 C\",,,\n";
/// Its quote is not closed on the line: the cell goes on, and this is no comment.
const OPEN: &str = "\"# rev B, 23 C,,,\n";

/// The command on a file as it is, with the quoted comment at its top (also with the mark that Excel puts first), and with the
/// comment whose quote is not closed.
fn both(d: &Dir, file: &str, text: &str, run: impl Fn(&str) -> Run) {
    let plain = run(&d.file(file, text));
    assert_ne!(plain.code, 2, "{}{}", plain.out, plain.err);
    for top in [QUOTED.to_string(), format!("\u{feff}{QUOTED}")] {
        let r = run(&d.file(file, &format!("{top}{text}")));
        assert_eq!(r.code, plain.code, "{}{}", r.out, r.err);
    }
    let r = run(&d.file(file, &format!("{OPEN}{text}")));
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
}

#[test]
fn a_table_knows_the_quoted_comment() {
    let d = Dir::new("sheet-table");
    let text = "angle_deg,power_mw\n0,5.011\n15,4.7\n30,3.8\n45,2.5\n60,1.3\n75,0.4\n90,0.011\n105,0.4\n120,1.3\n135,2.5\n150,3.8\n165,4.7\n180,5.011\n";
    both(&d, "t.csv", text, |f| wavefront(&["extinction", &format!("{f}, dark 0.001 mW, noise 0.002 mW, extinction ratio >= 400")]));
}

#[test]
fn an_antenna_pattern_knows_the_quoted_comment() {
    let d = Dir::new("sheet-pattern");
    let text = (0..36).fold("angle_deg,gain_dbi\n".to_string(), |s, i| s + &format!("{},{}\n", i * 10, if i == 0 { 10 } else { 0 }));
    both(&d, "p.csv", &text, |f| wavefront(&["pattern", f, "gain >= 9 dBi"]));
}

#[test]
fn a_spread_of_parts_knows_the_quoted_comment() {
    let d = Dir::new("sheet-spread");
    let text = "part,value,unit\nSN1,12,mm\nSN2,11.5,mm\nSN3,11,mm\nSN4,10.5,mm\nSN5,10,mm\n";
    both(&d, "p.csv", text, |f| wavefront(&["spread", f, "eyebox width >= 10 mm"]));
}

#[test]
fn a_zernike_fit_knows_the_quoted_comment() {
    let d = Dir::new("sheet-zernike");
    let at = |i: i32| i as f64 / 5.;
    let text = (-5..=5).flat_map(|i| (-5..=5).map(move |j| (at(i), at(j)))).filter(|(x, y)| x * x + y * y <= 1.).fold("x,y,w_nm\n".to_string(), |s, (x, y)| s + &format!("{x},{y},{}\n", 0.4 * x));
    both(&d, "w.csv", &text, |f| wavefront(&["zernike", f, "order 4, noll, z4 <= 0.6 nm"]));
}

#[test]
fn beam_widths_for_m2_know_the_quoted_comment() {
    let d = Dir::new("sheet-m2");
    // A waist of 200 um at 150 mm, and a Rayleigh length of 22.71 mm.
    let text = [70., 80., 90., 130., 138., 146., 154., 162., 170., 210., 220., 230f64].iter().fold("position (mm), d4sigma diameter (um)\n".to_string(), |s, z| s + &format!("{z}, {}\n", 200. * (1. + ((z - 150.) / 22.71f64).powi(2)).sqrt()));
    both(&d, "m.csv", &text, |f| wavefront(&["sum", &format!("m2 {f}, wavelength 1064 nm, m2 <= 1.5")]));
}

#[test]
fn a_spectrum_knows_the_quoted_comment() {
    let d = Dir::new("sheet-light");
    let text = "wavelength (nm), power\n500, 0\n510, 20\n520, 80\n530, 100\n540, 60\n550, 15\n560, 0\n";
    both(&d, "led.csv", text, |f| wavefront(&["sum", &format!("light, 100 mW, spectrum {f}, luminous flux >= 50 lm")]));
}

#[test]
fn a_drawing_knows_the_quoted_comment() {
    let d = Dir::new("sheet-drawing");
    let found = d.file("inspection.csv", "item,what,value,unit\nsurface 1,irregularity,0.27,um\n");
    both(&d, "drawing.txt", "surface 1, 3/-(1); l = 546.07 nm\n", |f| wavefront(&["iso", f, &found]));
}

/// The first line of a curve says whether it is a reflectance. A quoted comment above it is not that line.
#[test]
fn a_curve_of_a_coating_knows_the_quoted_comment() {
    let d = Dir::new("sheet-curve");
    let curve = "wavelength_nm,angle_deg,polarisation,reflectance_%\n450,0,s,1.0\n475,0,s,0.8\n500,0,s,0.6\n525,0,s,0.4\n550,0,s,0.2\n575,0,s,0.4\n600,0,s,0.6\n625,0,s,0.8\n650,0,s,1.0\n";
    let drawing = d.file("drawing.txt", "surface 1, coating R max < 1.1 % 450 .. 650 nm at 0 deg pol s\n");
    let found = d.file("inspection.csv", "item,what,value,unit\nsurface 1,curve,curve.csv,\n");
    let with = |top: &str| {
        d.file("curve.csv", &format!("{top}{curve}"));
        wavefront(&["iso", &drawing, &found])
    };
    for top in ["", QUOTED] {
        let r = with(top);
        assert!(r.code == 0 && r.out.contains("PASS surface 1 coating"), "{top:?} {}{}", r.out, r.err);
    }
    let r = with(OPEN);
    assert!(r.code != 0 && !r.out.contains("PASS surface 1 coating"), "{}{}", r.out, r.err);
}

#[test]
fn a_file_of_calc_lines_knows_the_quoted_comment() {
    let d = Dir::new("sheet-calc");
    both(&d, "design.csv", "beam, wavelength 1064 nm, waist 0.5 mm, rayleigh range >= 500 mm\n", |f| wavefront(&["calc", f]));
}

#[test]
fn a_file_of_limits_knows_the_quoted_comment() {
    let d = Dir::new("sheet-limits");
    let s1p = d.file("a.s1p", "# GHz S MA R 50\n2.4 0.2 0\n2.425 0.2 0\n2.45 0.2 0\n2.475 0.2 0\n2.5 0.2 0\n");
    both(&d, "mask.txt", "return loss >= 10 dB, band 2.4 .. 2.5 GHz\n", |f| wavefront(&["antenna", &s1p, f]));
}

#[test]
fn a_file_of_measured_values_knows_the_quoted_comment() {
    let d = Dir::new("sheet-measure");
    both(&d, "m.txt", "focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm\n", |f| wavefront(&["measure", f]));
}

#[test]
fn a_file_of_states_knows_the_quoted_comment() {
    let d = Dir::new("sheet-states");
    let lens = d.file("lens.csv", "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,3,G,8\n2,inf,60,air,8\n3,inf,2,G,8\n4,25,100,air,8\n");
    let index = d.file("index.csv", "glass,wavelength_nm,index\nG,587.6,1.5\n");
    let text = "state tele: target focal length 500 mm within 0.01 mm\nstate wide: target focal length 250 mm within 0.01 mm\n";
    both(&d, "states.txt", text, |f| wavefront(&["configs", &lens, &index, f, "wavelength 587.6 nm, beam 4 mm, field 0 deg, focus paraxial, merit <= 1"]));
}

#[test]
fn a_plan_of_a_report_knows_the_quoted_comment() {
    let d = Dir::new("sheet-plan");
    d.file("spec.csv", SPEC);
    d.file("measured.csv", ROWS);
    both(&d, "plan.txt", "kind design report\ntitle T\nsection Requirements: check spec.csv measured.csv\n", |f| wavefront(&["pack", f]));
}

#[test]
fn a_layout_knows_the_quoted_comment() {
    let d = Dir::new("sheet-layout");
    let spec = d.file("spec.csv", SPEC);
    let table = d.file("table.txt", "Frequency\tT\tS\n30\t0.41\t0.39\n");
    let text = "separator = tab\nheading starts with = Frequency\nfrequency column = Frequency, unit lp/mm\ncolumn \"T\" = mtf, field 0.7, tangential\ncolumn \"S\" = mtf, field 0.7, sagittal\n";
    both(&d, "layout.txt", text, |f| wavefront(&["check", &spec, &table, "--layout", f]));
}

/// The window says this of the same file. A header with other names keeps the words about its columns.
#[test]
fn a_measured_file_with_semicolons_gets_the_words_of_the_window() {
    for rows in ["quantity;frequency;field;value;unit\nmtf;30 lp/mm;0,7;0,41;\n", "\u{feff}\"# bench, 3\";;;;\nQuantity;Value\neye relief;13,5\n"] {
        assert_eq!(code(SPEC, rows).unwrap_err(), format!("measured.csv: {}", wavefront::SEMICOLONS));
    }
    let d = Dir::new("sheet-semicolons");
    let (spec, rows) = (d.file("spec.csv", SPEC), d.file("measured.csv", "quantity;value\nmtf;0,41\n"));
    let r = wavefront(&["check", &spec, &rows]);
    assert!(r.code == 2 && r.err.contains("each semicolon to a comma"), "{}{}", r.out, r.err);
    assert!(code(SPEC, "a;b\n1;2\n").unwrap_err().contains("no \"quantity\" column"));
    assert!(code(SPEC, "quantity,frequency,field,val;ue\n").unwrap_err().contains("no \"value\" column"));
}

/// Cells that were copied out of a sheet into a text file have tabs between them. A table of a bench has tabs too and keeps its words.
#[test]
fn a_spec_and_a_measured_file_with_tabs_are_told_what_to_change() {
    let tabs = |name: &str| format!("{name}: {}", wavefront::TABS);
    for spec in ["mtf\t30 lp/mm\tfield 0.7\t>= 0.35\n", "\u{feff}# lens\nmtf\t30 lp/mm\tfield 0,7\t>= 0,35\n", "eyebox width\t>= 10 mm\n"] {
        assert_eq!(code(spec, ROWS).unwrap_err(), tabs("spec.csv"), "{spec}");
    }
    assert_eq!(code(SPEC, "quantity\tfrequency\tfield\tvalue\tunit\nmtf\t30 lp/mm\t0.7\t0.41\t\n").unwrap_err(), tabs("measured.csv"));
    assert!(code("Frequency\tT 0.7\n30\t0.41\n", ROWS).unwrap_err().contains("is not a requirement Wave knows"));
    assert!(code(SPEC, "Frequency\tT 0.7\n30\t0.41\n").unwrap_err().contains("no \"quantity\" column"));
    // Tabs beside commas are blanks, as before.
    assert_eq!(code("mtf,\t30 lp/mm,\tfield 0.7,\t>= 0.35\n", ROWS), code(SPEC, ROWS));
    assert_eq!(code("eyebox\twidth, >= 10 mm\n", "quantity,value,unit\neyebox width,11,mm\n"), code("eyebox width, >= 10 mm\n", "quantity,value,unit\neyebox width,11,mm\n"));
}

/// In Windows PowerShell `python curve.py > curve.csv` writes UTF-16 with its mark. `wave check` read that, and the other commands did not.
#[test]
fn a_file_that_powershell_wrote_is_read_and_one_in_an_old_encoding_says_what_to_do() {
    let d = Dir::new("sheet-utf16");
    let text = "focal length 50.04 mm, uncertainty 0.03 mm, nominal 50 mm, tolerance 0.1 mm\r\n";
    let run = |name: &str, bytes: Vec<u8>| {
        let p = d.0.join(name);
        std::fs::write(&p, bytes).unwrap();
        wavefront(&["measure", p.to_str().unwrap()])
    };
    let plain = run("plain.txt", text.as_bytes().to_vec());
    let wide = run("wide.txt", std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect());
    assert_eq!((wide.code, &wide.out), (plain.code, &plain.out), "{}", wide.err);
    assert!(plain.code == 0 && plain.out.contains("PASS"), "{}{}", plain.out, plain.err);
    let old = run("old.txt", b"focal length 50.04 mm, uncertainty 30 \xb5m\n".to_vec());
    assert!(old.code == 2 && old.err.contains("encoding UTF-8"), "{}{}", old.out, old.err);
}

/// The page names each source file with the SHA-256 that other programs give for it, also when the file is UTF-16.
#[test]
fn the_sum_of_a_utf16_file_is_the_one_of_the_file_on_the_disk() {
    let d = Dir::new("sheet-utf16-sum");
    let wide = |name: &str, text: &str| {
        let p = d.0.join(name);
        std::fs::write(&p, std::iter::once(0xFEFF).chain(text.encode_utf16()).flat_map(u16::to_le_bytes).collect::<Vec<u8>>()).unwrap();
        p
    };
    let widths = wide("widths.csv", include_str!("../example/beam-widths.csv"));
    let led = wide("led.csv", "wavelength (nm), power\n520,0\n530,1\n540,2\n550,1\n560,0\n");
    let design = wide("design.csv", &format!("m2 {}, wavelength 1064 nm\nlight, 100 mW, spectrum {}\n", widths.display(), led.display()));
    let to = d.0.join("page.html");
    let r = wavefront(&["sum", design.to_str().unwrap(), "--to", to.to_str().unwrap()]);
    assert_ne!(r.code, 2, "{}{}", r.out, r.err);
    let page = std::fs::read_to_string(&to).unwrap();
    for file in [&design, &widths, &led] {
        assert!(page.contains(&quarter_report::sha256_file(file).unwrap()), "{}", file.display());
    }
}
