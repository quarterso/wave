//! Every case runs the real program on small made-up files and checks its exit code and its words.

use std::path::PathBuf;
use std::process::Command;

struct Run {
    code: i32,
    out: String,
    err: String,
}

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("wavefront-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn file(&self, name: &str, text: &str) -> String {
        let p = self.0.join(name);
        std::fs::write(&p, text).unwrap();
        p.to_string_lossy().into_owned()
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn wavefront(args: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(args).output().expect("run wavefront");
    Run { code: o.status.code().expect("exit code"), out: String::from_utf8_lossy(&o.stdout).into_owned(), err: String::from_utf8_lossy(&o.stderr).into_owned() }
}

fn check(name: &str, spec: &str, measured: &str, extra: &[&str]) -> Run {
    let d = Dir::new(name);
    let (s, m) = (d.file("spec.csv", spec), d.file("measured.csv", measured));
    let mut args = vec!["check", s.as_str(), m.as_str()];
    args.extend_from_slice(extra);
    wavefront(&args)
}

const HEAD: &str = "quantity,frequency,field,value,unit\n";

fn measured(rows: &str) -> String {
    format!("{HEAD}{rows}")
}

/// The line of the report that holds this text.
fn line<'a>(r: &'a Run, what: &str) -> &'a str {
    r.out.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no line with {what:?} in:\n{}{}", r.out, r.err))
}

#[test]
fn all_pass() {
    let spec = "# a made-up spec\nmtf, 30 lp/mm, field 0.7, >= 0.35\ndistortion, field 1.0, <= 2 %\neyebox width, >= 10 mm\neyebox height, >= 8 mm\neye relief, >= 12 mm\n";
    let m = measured("mtf,30 lp/mm,0.7,0.41,\ndistortion,,1.0,-1.2,%\neyebox width,,,11.5,mm\neyebox height,,,8.5,mm\neye relief,,,13,mm\n");
    let r = check("pass", spec, &m, &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("All 5 checks passed"), "{}", r.out);
    assert_eq!(r.out.matches("PASS").count(), 5, "{}", r.out);
}

#[test]
fn mtf_below_spec_fails_with_margin() {
    let r = check("mtf-low", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30 lp/mm,0.7,0.30,\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = line(&r, "FAIL");
    assert!(l.contains("-0.05") && l.contains("-14.3 %"), "{l}");
}

#[test]
fn mtf_above_spec_passes_with_a_positive_margin() {
    let r = check("mtf-high", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30 lp/mm,0.7,0.5,\n"), &[]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(line(&r, "PASS").contains("+0.15"), "{}", r.out);
}

#[test]
fn mtf_in_percent_is_read_as_a_fraction_of_one() {
    let r = check("mtf-pct", "mtf, 30 lp/mm, field 0.7, >= 35 %\n", &measured("mtf,30 lp/mm,0.7,41,%\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // 41 with no unit cannot be an MTF: it is not guessed to be a percent.
    let r = check("mtf-bare", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30 lp/mm,0.7,41,\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("write %"), "{}", r.out);
}

#[test]
fn distortion_sign_is_shown_and_its_size_counts() {
    let spec = "distortion, field 1.0, <= 2 %\n";
    let r = check("dist-neg-ok", spec, &measured("distortion,,1.0,-1.2,%\n"), &[]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(line(&r, "PASS").contains("-1.2 %") && line(&r, "PASS").contains("+0.8 %"), "{}", r.out);
    let r = check("dist-neg-bad", spec, &measured("distortion,,1.0,-2.5,%\n"), &[]);
    assert_eq!(r.code, 3, "a barrel distortion of -2.5 % breaks a limit of 2 %:\n{}", r.out);
    assert!(line(&r, "FAIL").contains("-0.5 %"), "{}", r.out);
    let r = check("dist-pos-bad", spec, &measured("distortion,,1.0,2.5,%\n"), &[]);
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn a_signed_range_keeps_the_sign() {
    let spec = "distortion, field 1.0, -2 .. 1 %\n";
    assert_eq!(check("range-ok", spec, &measured("distortion,,1.0,-1.5,%\n"), &[]).code, 0);
    assert_eq!(check("range-bad", spec, &measured("distortion,,1.0,1.5,%\n"), &[]).code, 3);
}

#[test]
fn a_percent_is_not_a_fraction() {
    // 2 % in the spec, 1.5 % measured: it holds. Read as 0.02 against 1.5 it would fail.
    let spec = "distortion, field 1.0, <= 2 %\n";
    let r = check("pct", spec, &measured("distortion,,1.0,1.5,%\n"), &[]);
    assert_eq!(r.code, 0, "{}", r.out);
    // The same number written as a fraction, with its unit, is 1.5 %.
    let r = check("frac", spec, &measured("distortion,,1.0,0.015,fraction\n"), &[]);
    assert_eq!(r.code, 0, "{}", r.out);
    let r = check("frac-bad", spec, &measured("distortion,,1.0,0.03,fraction\n"), &[]);
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn distortion_without_a_unit_is_not_checked() {
    let r = check("dist-nounit", "distortion, field 1.0, <= 2 %\n", &measured("distortion,,1.0,1.5,\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("no unit"), "{}", r.out);
}

#[test]
fn eyebox_and_eye_relief_with_units_converted() {
    let spec = "eyebox width, >= 10 mm\neyebox height, >= 8 mm\neye relief, >= 12 mm\n";
    let m = measured("eyebox width,,,1.1,cm\neyebox height,,,7500,um\neye relief,,,12,mm\n");
    let r = check("eyebox", spec, &m, &[]);
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(line(&r, "PASS").contains("Eyebox width"), "{}", r.out);
    let h = line(&r, "FAIL");
    assert!(h.contains("Eyebox height") && h.contains("-0.5 mm"), "{h}");
    assert!(r.out.contains("PASS") && r.out.matches("PASS").count() == 2, "{}", r.out);
}

#[test]
fn an_eyebox_in_an_angle_is_not_a_length() {
    let r = check("eyebox-unit", "eyebox width, >= 10 mm\n", &measured("eyebox width,,,11,deg\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("cannot be compared"), "{}", r.out);
}

#[test]
fn a_tolerance_limit_in_other_units() {
    let spec = "tolerance element 2 decenter, <= 50 um\n";
    assert_eq!(check("tol-ok", spec, &measured("tolerance element 2 decenter,,,0.04,mm\n"), &[]).code, 0);
    assert_eq!(check("tol-bad", spec, &measured("tolerance element 2 decenter,,,0.06,mm\n"), &[]).code, 3);
}

#[test]
fn a_missing_field_point_is_not_checked_and_never_a_pass() {
    let spec = "mtf, 30 lp/mm, field 0.7, >= 0.35\n";
    let r = check("nofield", spec, &measured("mtf,30 lp/mm,0,0.6,\nmtf,30 lp/mm,1.0,0.4,\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    let l = line(&r, "Not checked  MTF");
    assert!(l.contains("not interpolated") && l.contains("0, 1"), "{l}");
    assert!(!r.out.contains("PASS"), "{}", r.out);
}

#[test]
fn a_field_or_frequency_outside_the_measured_range_is_not_extrapolated() {
    let m = measured("mtf,10 lp/mm,0.7,0.9,\nmtf,20 lp/mm,0.7,0.8,\n");
    let r = check("outside-f", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &m, &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("outside the measured range (10 to 20 lp/mm); not extrapolated"), "{}", r.out);
    let r = check("outside-field", "mtf, 10 lp/mm, field 1.2, >= 0.35\n", &m, &[]);
    assert!(line(&r, "Not checked").contains("outside the measured fields"), "{}", r.out);
    let r = check("between", "mtf, 15 lp/mm, field 0.7, >= 0.35\n", &m, &[]);
    assert!(line(&r, "Not checked").contains("not interpolated"), "{}", r.out);
}

#[test]
fn lp_per_mm_and_cycles_per_mm_are_the_same_unit() {
    let r = check("cy", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30 cycles/mm,0.7,0.41,\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let r = check("cy2", "mtf, 30 cycles/mm, field 0.7, >= 0.35\n", &measured("mtf,30 lp/mm,0.7,0.30,\n"), &[]);
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn cycles_per_degree_is_never_converted() {
    let r = check("cpd", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30 cycles/degree,0.7,0.41,\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("no conversion is made"), "{}", r.out);
    let r = check("nofreq-unit", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30,0.7,0.41,\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("has no unit"), "{}", r.out);
}

#[test]
fn two_different_numbers_for_one_point_are_not_checked() {
    let r = check("dup", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", &measured("mtf,30 lp/mm,0.7,0.41,\nmtf,30 lp/mm,0.7,0.20,\n"), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(line(&r, "Not checked").contains("two different measurements"), "{}", r.out);
}

#[test]
fn a_fail_beats_not_checked_in_the_exit_code() {
    let spec = "mtf, 30 lp/mm, field 0.7, >= 0.35\neye relief, >= 12 mm\n";
    let r = check("mixed", spec, &measured("eye relief,,,10,mm\n"), &[]);
    assert_eq!(r.code, 3, "{}", r.out);
    assert!(r.out.contains("1 passed, 1 failed") || r.out.contains("0 passed, 1 failed, 1 not checked"), "{}", r.out);
}

#[test]
fn a_malformed_spec_line_names_its_line() {
    let r = check("bad-spec", "# ok\nmtf, 30 lp/mm, field 0.7, >= 0.35\n\nmtf, 30 lp/mm, field 0.7, 0.35\n", &measured(""), &[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("spec.csv: line 4:"), "{}", r.err);
    let r = check("bad-kind", "brightness, >= 100 nit\n", &measured(""), &[]);
    assert!(r.code == 2 && r.err.contains("line 1:"), "{}", r.err);
    let r = check("bad-nounit", "eyebox width, >= 10\n", &measured(""), &[]);
    assert!(r.code == 2 && r.err.contains("line 1:") && r.err.contains("unit"), "{}", r.err);
}

#[test]
fn a_malformed_measured_line_names_its_line() {
    let r = check("bad-meas", "eye relief, >= 12 mm\n", &measured("eye relief,,,13,mm\neye relief,,,abc,mm\n"), &[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("measured.csv: line 3:"), "{}", r.err);
    let r = check("bad-cells", "eye relief, >= 12 mm\n", &measured("eye relief,13,mm\n"), &[]);
    assert!(r.code == 2 && r.err.contains("line 2:"), "{}", r.err);
}

#[test]
fn json_has_the_same_answers() {
    let spec = "mtf, 30 lp/mm, field 0.7, >= 0.35\neye relief, >= 12 mm\neyebox width, >= 10 mm\n";
    let r = check("json", spec, &measured("mtf,30 lp/mm,0.7,0.30,\neye relief,,,13,mm\n"), &["--json"]);
    assert_eq!(r.code, 3);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap();
    assert_eq!(v["exit_code"], 3);
    let res = v["results"].as_array().unwrap();
    assert_eq!(res.iter().map(|x| x["result"].as_str().unwrap()).collect::<Vec<_>>(), ["FAIL", "PASS", "Not checked"]);
    assert!((res[0]["margin"].as_f64().unwrap() + 0.05).abs() < 1e-9);
    assert!(res[2]["reason"].as_str().unwrap().contains("no \"eyebox width\""));
}

#[test]
fn the_page_and_the_workbook_are_written() {
    let d = Dir::new("to");
    let (s, m) = (d.file("spec.csv", "eye relief, >= 12 mm\n"), d.file("measured.csv", &measured("eye relief,,,13,mm\n")));
    let (h, x) = (d.0.join("r.html").to_string_lossy().into_owned(), d.0.join("r.xlsx").to_string_lossy().into_owned());
    let r = wavefront(&["check", &s, &m, "--to", &h, "--to", &x]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let page = std::fs::read_to_string(&h).unwrap();
    assert!(page.contains("PASS") && page.contains("Eye relief"), "{page}");
    let book = std::fs::read(&x).unwrap();
    assert!(book.starts_with(b"PK"), "an xlsx is a zip");
    let r = wavefront(&["check", &s, &m, "--to", "r.pdf"]);
    assert_eq!(r.code, 2);
}

/// The cells of one row of the Limits sheet, by the names in its first row. An empty cell is not in the answer.
fn limits_row(book: &[u8], what: &str) -> std::collections::BTreeMap<String, String> {
    use std::io::Read;
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(book)).unwrap();
    let mut read = |n: &str| {
        let mut s = String::new();
        z.by_name(n).unwrap_or_else(|_| panic!("no {n}")).read_to_string(&mut s).unwrap();
        s
    };
    let names = read("xl/workbook.xml");
    let at = names.split("<sheet name=\"").skip(1).position(|s| s.starts_with("Limits\"")).expect("a Limits sheet");
    let xml = read(&format!("xl/worksheets/sheet{}.xml", at + 1));
    // A cell: its column letters, and what stands between its innermost tags.
    let cells = |row: &str| -> Vec<(String, String)> {
        row.split("<c r=\"").skip(1).filter_map(|c| {
            let col = c.chars().take_while(char::is_ascii_alphabetic).collect();
            let text = c.split_once("<v>").and_then(|(_, t)| t.split_once("</v>")).or_else(|| c.split_once("<t xml:space=\"preserve\">").and_then(|(_, t)| t.split_once("</t>")))?.0;
            (!text.is_empty()).then(|| (col, text.to_string()))
        }).collect()
    };
    let rows: Vec<_> = xml.split("<row ").skip(1).map(cells).collect();
    let head = rows.iter().find(|r| r.iter().any(|c| c.1 == "Margin")).unwrap_or_else(|| panic!("no Margin column: {rows:?}"));
    let row = rows.iter().find(|r| r.iter().any(|c| c.1 == what)).unwrap_or_else(|| panic!("no {what}: {rows:?}"));
    row.iter().filter_map(|(col, text)| Some((head.iter().find(|h| h.0 == *col)?.1.clone(), text.clone()))).collect()
}

/// The margins by hand: 0.30 against at least 0.35 is -0.05, which is 14.3 % of the limit; 13 mm against at least 12 mm is
/// +1 mm, 8.3 %. What was not measured has no margin.
#[test]
fn the_page_and_the_workbook_give_the_margin_of_each_limit() {
    let d = Dir::new("margins");
    let (s, m) = (d.file("spec.csv", "mtf, 30 lp/mm, field 0.7, >= 0.35\neye relief, >= 12 mm\neyebox width, >= 10 mm\n"), d.file("measured.csv", &measured("mtf,30 lp/mm,0.7,0.30,\neye relief,,,13,mm\n")));
    let (h, x) = (d.0.join("r.html").to_string_lossy().into_owned(), d.0.join("r.xlsx").to_string_lossy().into_owned());
    let r = wavefront(&["check", &s, &m, "--to", &h, "--to", &x]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);

    let page = std::fs::read_to_string(&h).unwrap();
    let limits = page.split_once("<h2>Limits</h2>").expect("a Limits table").1.split_once("</table>").unwrap().0;
    assert!(limits.contains("Margin"), "{limits}");
    let row = |what: &str| limits.split("<tr>").find(|r| r.contains(what)).unwrap_or_else(|| panic!("no {what}: {limits}")).to_string();
    let (fail, pass, not) = (row("MTF"), row("Eye relief"), row("Eyebox"));
    assert!(fail.contains("-0.05 (-14.3 %)") && fail.contains(">FAIL<"), "{fail}");
    assert!(pass.contains("+1 mm (+8.3 %)") && pass.contains(">PASS<"), "{pass}");
    assert!(not.contains("Not checked") && !not.contains("mm ("), "{not}");

    let book = std::fs::read(&x).unwrap();
    let near = |row: &std::collections::BTreeMap<String, String>, col: &str, want: f64| {
        let got: f64 = row.get(col).unwrap_or_else(|| panic!("no {col}: {row:?}")).parse().unwrap();
        assert!((got - want).abs() < 1e-3, "{col}: {got}, by hand {want}");
    };
    let (fail, pass, not) = (limits_row(&book, "MTF"), limits_row(&book, "Eye relief"), limits_row(&book, "Eyebox"));
    near(&fail, "Margin", -0.05);
    near(&fail, "Margin (%)", -14.2857);
    assert_eq!(fail["Result"], "FAIL");
    near(&pass, "Margin", 1.);
    near(&pass, "Margin (%)", 8.3333);
    assert_eq!(pass["Result"], "PASS");
    assert!(!not.contains_key("Margin") && !not.contains_key("Margin (%)"), "{not:?}");
    assert_eq!(not["Result"], "Not checked");
}

#[test]
fn help_and_a_missing_file() {
    let r = wavefront(&["--help"]);
    assert_eq!(r.code, 0);
    assert!(r.out.contains("wave check SPEC.csv MEASURED.csv"));
    let r = wavefront(&["check", "/nonexistent/a.csv", "/nonexistent/b.csv"]);
    assert_eq!(r.code, 2);
}

// ---- tangential and sagittal MTF

const OHEAD: &str = "quantity,frequency,field,value,unit,orientation\n";
const MTF_SPEC: &str = "mtf, 30 lp/mm, field 0.7, >= 0.35\n";

fn omeasured(rows: &str) -> String {
    format!("{OHEAD}{rows}")
}

#[test]
fn orientation_tangential_only_is_checked_on_tangential() {
    // sagittal is bad (0.20) but the spec line asks only for tangential
    let m = omeasured("mtf,30 lp/mm,0.7,0.50,,tangential\nmtf,30 lp/mm,0.7,0.20,,sagittal\n");
    let r = check("o-t", "mtf, 30 lp/mm, field 0.7, >= 0.35, tangential\n", &m, &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = line(&r, "PASS");
    assert!(l.contains("tangential") && !l.contains("sagittal"), "{l}");
}

#[test]
fn orientation_sagittal_only_is_checked_on_sagittal() {
    // tangential is fine, sagittal fails; "S" is the same word as sagittal
    let m = omeasured("mtf,30 lp/mm,0.7,0.50,,T\nmtf,30 lp/mm,0.7,0.20,,S\n");
    let r = check("o-s", "mtf, 30 lp/mm, field 0.7, >= 0.35, S\n", &m, &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = line(&r, "FAIL");
    assert!(l.contains("sagittal") && l.contains("0.2"), "{l}");
    // and the measured file may say meridional for tangential
    let r = check("o-m", "mtf, 30 lp/mm, field 0.7, >= 0.35, tangential\n", &omeasured("mtf,30 lp/mm,0.7,0.50,,meridional\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn both_orientations_measured_and_both_pass() {
    let m = omeasured("mtf,30 lp/mm,0.7,0.50,,T\nmtf,30 lp/mm,0.7,0.41,,S\n");
    let r = check("o-both", MTF_SPEC, &m, &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(line(&r, "PASS").contains("sagittal"), "the lower one is named: {}", r.out);
}

#[test]
fn worst_case_picks_the_lower_and_names_it() {
    // tangential fails, sagittal passes: FAIL by tangential; then the other way round
    let r = check("o-w1", MTF_SPEC, &omeasured("mtf,30 lp/mm,0.7,0.30,,T\nmtf,30 lp/mm,0.7,0.60,,S\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = line(&r, "FAIL");
    assert!(l.contains("tangential sets the result") && l.contains("0.3"), "{l}");
    let r = check("o-w2", MTF_SPEC, &omeasured("mtf,30 lp/mm,0.7,0.60,,T\nmtf,30 lp/mm,0.7,0.30,,S\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(line(&r, "FAIL").contains("sagittal sets the result"), "{}", r.out);
}

#[test]
fn a_missing_orientation_is_not_checked_when_one_is_asked_for() {
    // no orientation column at all
    let r = check("o-none", "mtf, 30 lp/mm, field 0.7, >= 0.35, sagittal\n", &measured("mtf,30 lp/mm,0.7,0.41,\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("no orientation"), "{}", r.out);
    // only the other orientation measured
    let r = check("o-other", "mtf, 30 lp/mm, field 0.7, >= 0.35, sagittal\n", &omeasured("mtf,30 lp/mm,0.7,0.41,,T\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("sagittal"), "{}", r.out);
}

/// A file cut between its tangential and its sagittal rows reads well, and the sagittal curve is often the worse one.
#[test]
fn one_orientation_alone_does_not_pass_a_requirement_that_names_none() {
    for (word, there, gone) in [("T", "tangential", "sagittal"), ("S", "sagittal", "tangential")] {
        let r = check("o-one", MTF_SPEC, &omeasured(&format!("mtf,30 lp/mm,0.7,0.50,,{word}\n")), &[]);
        assert_eq!(r.code, 5, "{}{}", r.out, r.err);
        let l = line(&r, "Not checked");
        assert!(l.contains(&format!("only the {there} MTF")) && l.contains(gone), "{l}");
        // One that fails is a fail, whatever the other would be. And who names the one gets it.
        assert_eq!(check("o-one-bad", MTF_SPEC, &omeasured(&format!("mtf,30 lp/mm,0.7,0.30,,{word}\n")), &[]).code, 3);
        assert_eq!(check("o-one-asked", &format!("mtf, 30 lp/mm, field 0.7, >= 0.35, {word}\n"), &omeasured(&format!("mtf,30 lp/mm,0.7,0.50,,{word}\n")), &[]).code, 0);
    }
}

#[test]
fn a_blank_orientation_next_to_a_named_one_is_ambiguous() {
    let r = check("o-amb", MTF_SPEC, &omeasured("mtf,30 lp/mm,0.7,0.41,,\nmtf,30 lp/mm,0.7,0.50,,T\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("without an orientation"), "{}", r.out);
    // rows with no orientation at all still work as before
    let r = check("o-plain", MTF_SPEC, &omeasured("mtf,30 lp/mm,0.7,0.41,,\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn an_unknown_orientation_word_is_refused_with_its_line() {
    let r = check("o-bad-m", MTF_SPEC, &omeasured("mtf,30 lp/mm,0.7,0.41,,T\nmtf,30 lp/mm,0.7,0.41,,diagonal\n"), &[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("line 3") && r.err.contains("diagonal"), "{}", r.err);
    let r = check("o-bad-s", "# note\nmtf, 30 lp/mm, field 0.7, >= 0.35, radial\n", &omeasured("mtf,30 lp/mm,0.7,0.41,,T\n"), &[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.err.contains("line 2") && r.err.contains("radial"), "{}", r.err);
}

// ---- relative illumination (made-up numbers, answers worked by hand)

const RI_PT: &str = "relative illumination, field 1.0, >= 25 %\n";
const RI_CURVE: &str = "relative illumination, fields 0 .. 1.0, >= 20 %\n";

#[test]
fn ri_point_above_the_minimum_passes() {
    // 31 % against 25 %: margin +6
    let r = check("ri-pass", RI_PT, &measured("relative illumination,,1.0,31,%\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = line(&r, "PASS");
    assert!(l.contains("31") && l.contains("Relative illumination") && l.contains("6"), "{l}");
}

#[test]
fn ri_point_below_the_minimum_fails_with_its_margin() {
    // 22 % against 25 %: margin -3, which is -12 % of the limit
    let r = check("ri-fail", RI_PT, &measured("relative illumination,,1.0,22,%\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = line(&r, "FAIL");
    assert!(l.contains("-3.0 %") && l.contains("-12.0 %"), "{l}");
}

#[test]
fn ri_as_a_fraction_is_read_as_a_fraction() {
    // 0.28 fraction = 28 %, against 25 %: pass. 0.28 read as 0.28 % would fail.
    let r = check("ri-frac", RI_PT, &measured("relative illumination,,1.0,0.28,fraction\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(line(&r, "PASS").contains("28"), "{}", r.out);
}

#[test]
fn ri_curve_lowest_point_decides() {
    // 100, 85, 40, 18 at 0, 0.5, 0.8, 1.0: lowest 18 against 20 gives -2
    let m = measured("relative illumination,,0,100,%\nrelative illumination,,0.5,85,%\nrelative illumination,,0.8,40,%\nrelative illumination,,1.0,18,%\n");
    let r = check("ri-curve-fail", RI_CURVE, &m, &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = line(&r, "FAIL");
    assert!(l.contains("lowest 18") && l.contains("field 1") && l.contains("4 measured points") && l.contains("-2"), "{l}");
    // with 24 at the edge the whole curve holds: lowest 24, margin +4
    let m = measured("relative illumination,,0,100,%\nrelative illumination,,0.5,85,%\nrelative illumination,,0.8,40,%\nrelative illumination,,1.0,24,%\n");
    let r = check("ri-curve-pass", RI_CURVE, &m, &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(line(&r, "PASS").contains("lowest 24"), "{}", r.out);
}

#[test]
fn ri_curve_with_an_unmeasured_end_is_not_checked_unless_a_point_fails() {
    // measured only to 0.8 (all above 20): the spec reaches 1.0, so not extrapolated
    let m = measured("relative illumination,,0,100,%\nrelative illumination,,0.8,40,%\n");
    let r = check("ri-curve-short", RI_CURVE, &m, &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("not extrapolated"), "{}", r.out);
    // the same short curve with a point at 15 % is a FAIL: a measured point that fails is a fail
    let m = measured("relative illumination,,0,100,%\nrelative illumination,,0.8,15,%\n");
    let r = check("ri-curve-short-fail", RI_CURVE, &m, &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
}

#[test]
fn ri_point_between_measured_points_is_not_interpolated() {
    let m = measured("relative illumination,,0.5,85,%\nrelative illumination,,1.0,31,%\n");
    let r = check("ri-gap", "relative illumination, field 0.8, >= 25 %\n", &m, &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("not interpolated"), "{}", r.out);
}

#[test]
fn ri_edge_cases_are_not_checked_or_refused() {
    // no unit
    let r = check("ri-nounit", RI_PT, &measured("relative illumination,,1.0,31,\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("no unit"), "{}", r.out);
    // above 100 % cannot be relative to the centre
    let r = check("ri-over", RI_PT, &measured("relative illumination,,1.0,131,%\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("not possible"), "{}", r.out);
    // two different numbers for one point
    let r = check("ri-two", RI_PT, &measured("relative illumination,,1.0,31,%\nrelative illumination,,1.0,29,%\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("two different"), "{}", r.out);
    // field in degrees measured, normalized asked
    let r = check("ri-unit", RI_PT, &measured("relative illumination,,30 deg,31,%\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    // a maximum is not a relative illumination limit
    let r = check("ri-max", "relative illumination, field 1.0, <= 25 %\n", &measured("relative illumination,,1.0,31,%\n"), &[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    // a range that starts above its end
    let r = check("ri-range", "relative illumination, fields 1.0 .. 0, >= 20 %\n", &measured("relative illumination,,1.0,31,%\n"), &[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
}

// ---- lateral color: hand-worked cases (limit 5 um on its size at field 1.0)

const LC: &str = "lateral color, field 1.0, <= 5 um\n";

#[test]
fn lc_inside_the_limit_passes_with_its_margin() {
    // 3.2 um against 5 um: margin +1.8 um, which is +36 % of the limit
    let r = check("lc-pass", LC, &measured("lateral color,,1.0,3.2,um\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    let l = line(&r, "PASS");
    assert!(l.contains("Lateral color") && l.contains("3.2") && l.contains("1.8") && l.contains("36"), "{l}");
}

#[test]
fn lc_over_the_limit_fails_with_its_margin() {
    // 6.5 um against 5 um: margin -1.5 um, which is -30 % of the limit
    let r = check("lc-fail", LC, &measured("lateral color,,1.0,6.5,um\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    let l = line(&r, "FAIL");
    assert!(l.contains("6.5") && l.contains("-1.5") && l.contains("-30"), "{l}");
}

#[test]
fn lc_size_counts_and_the_sign_is_shown() {
    // -4 um: size 4, margin +1 passes; -6 um: size 6, margin -1 fails
    let r = check("lc-neg-pass", LC, &measured("lateral color,,1.0,-4,um\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(line(&r, "PASS").contains("-4"), "{}", r.out);
    let r = check("lc-neg-fail", LC, &measured("lateral color,,1.0,-6,um\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(line(&r, "FAIL").contains("-6"), "{}", r.out);
}

#[test]
fn lc_units_are_converted_within_lengths_and_the_limit_is_inclusive() {
    // 0.004 mm = 4 um: passes, margin +1 um
    let r = check("lc-mm", LC, &measured("lateral color,,1.0,0.004,mm\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // 0.0065 mm = 6.5 um against 5 um: fails (a limit of 5 um is not 5 mm)
    let r = check("lc-mm-fail", LC, &measured("lateral color,,1.0,0.0065,mm\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    // exactly 5 um holds, margin 0
    let r = check("lc-edge", LC, &measured("lateral color,,1.0,5,um\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    // a spec in mm reads a measurement in um: 0.005 mm = 5 um, 5.1 um fails
    let r = check("lc-specmm", "lateral color, field 1.0, <= 0.005 mm\n", &measured("lateral color,,1.0,5.1,um\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
}

#[test]
fn lc_colour_spelling_is_the_same_quantity() {
    let r = check("lc-colour", "lateral colour, field 1.0, <= 5 um\n", &measured("lateral chromatic aberration,,1.0,3,um\n"), &[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
}

#[test]
fn lc_between_measured_fields_is_not_interpolated_nor_extrapolated() {
    let m = measured("lateral color,,0.5,1,um\nlateral color,,1.0,3,um\n");
    let r = check("lc-gap", "lateral color, field 0.8, <= 5 um\n", &m, &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("not interpolated"), "{}", r.out);
    let r = check("lc-out", "lateral color, field 1.2, <= 5 um\n", &m, &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("not extrapolated"), "{}", r.out);
}

#[test]
fn lc_edge_cases_are_not_checked_or_refused() {
    // no unit
    let r = check("lc-nounit", LC, &measured("lateral color,,1.0,3,\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("no unit"), "{}", r.out);
    // an angle is never turned into a length
    let r = check("lc-angle", LC, &measured("lateral color,,1.0,0.1,arcmin\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("cannot be compared"), "{}", r.out);
    // two different numbers for one point
    let r = check("lc-two", LC, &measured("lateral color,,1.0,3,um\nlateral color,,1.0,4,um\n"), &[]);
    assert_eq!(r.code, 5, "{}{}", r.out, r.err);
    assert!(line(&r, "Not checked").contains("two different"), "{}", r.out);
    // a minimum, a limit without a unit, and a limit in an angle are refused
    for (n, s) in [("lc-min", "lateral color, field 1.0, >= 5 um\n"), ("lc-nolimitunit", "lateral color, field 1.0, <= 5\n"), ("lc-anglelimit", "lateral color, field 1.0, <= 1 arcmin\n")] {
        let r = check(n, s, &measured("lateral color,,1.0,3,um\n"), &[]);
        assert_eq!(r.code, 2, "{n}: {}{}", r.out, r.err);
    }
    // a fail beats a missing point in the exit code
    let r = check("lc-mixed", &format!("{LC}lateral color, field 0.3, <= 5 um\n"), &measured("lateral color,,1.0,9,um\n"), &[]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
}

#[test]
fn a_negative_decentre_is_held_by_its_size() {
    // By hand: 80 um is 30 um over 50 um; 20 um is under it. A range is signed: -80 lies inside -100 .. 0.
    let spec = "tolerance element 2 decenter, <= 50 um\n";
    let r = check("tol-neg", spec, &measured("tolerance element 2 decenter,,,-80,um\n"), &[]);
    assert_eq!(r.code, 3, "{}", r.out);
    let l = line(&r, "FAIL ");
    assert!(l.contains("size") && l.contains("-0.03 mm"), "{l}");
    assert_eq!(check("tol-neg-ok", spec, &measured("tolerance element 2 decenter,,,-20,um\n"), &[]).code, 0);
    assert_eq!(check("tol-range", "tolerance element 2 decenter, -100 .. 0 um\n", &measured("tolerance element 2 decenter,,,-80,um\n"), &[]).code, 0);
}

/// Fields every 0.1 with 80 %, and 15 % at 0.5. Without 0.4 .. 0.7 every row holds 20 % and both ends are there.
#[test]
fn a_relative_illumination_curve_that_lost_its_middle_is_not_checked() {
    let rows = |mid: &str, keep: fn(i32) -> bool| -> String { (0..=10).filter(|f| keep(*f)).map(|f| format!("relative illumination,,{},{},%\n", f64::from(f) / 10., if f == 5 { mid } else { "80" })).collect() };
    assert_eq!(check("ri-dip", RI_CURVE, &measured(&rows("15", |_| true)), &[]).code, 3);
    let r = check("ri-lost", RI_CURVE, &measured(&rows("15", |f| f <= 3 || f >= 8)), &[]);
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("no field is measured between 0.3 and 0.8"), "{}", r.out);
    assert_eq!(check("ri-whole", RI_CURVE, &measured(&rows("70", |_| true)), &[]).code, 0);
}

/// 0 is what an empty measurement is often written as, and -5 mm is no distance to the eye. Both are under 20 mm.
#[test]
fn an_eye_relief_of_nothing_is_not_under_its_limit() {
    let spec = "eye relief, <= 20 mm\n";
    for v in ["0", "-5"] {
        let r = check("eye-none", spec, &measured(&format!("eye relief,,,{v},mm\n")), &[]);
        assert_eq!(r.code, 5, "{v}: {}", r.out);
        assert!(r.out.contains("is not possible: it lies above 0"), "{}", r.out);
    }
    // Nothing is still less than a least size: that stays a FAIL.
    assert_eq!(check("eye-least", "eyebox width, >= 10 mm\n", &measured("eyebox width,,,0,mm\n"), &[]).code, 3);
    assert_eq!(check("eye-some", spec, &measured("eye relief,,,18,mm\n"), &[]).code, 0);
}

/// Excel pads every row of a CSV file to its widest one with commas, and writes a cleared row as commas alone. Such files
/// are read: a spec, a measured file and a sheet of calc lines.
#[test]
fn a_file_that_excel_padded_with_commas_is_read() {
    let spec = "\u{feff},,,\r\nmtf, 30 lp/mm, field 0.7, >= 0.35\r\ndistortion,field 1.0,<= 2 %,\r\neye relief,>= 12 mm,,\r\n,,,\r\n";
    let meas = "quantity,frequency,field,value,unit\neye relief,,,13,mm\n,,,,\n";
    let r = wavefront::check("s.csv", spec, "m.csv", meas).unwrap();
    assert_eq!(r.verdicts.len(), 3, "{}", wavefront::text(&r));
    // Excel pads the header too, and a row may leave off the columns that have no name.
    for meas in ["quantity,value,unit,,\neye relief,13,mm,,\n", "quantity,value,unit,,\neye relief,13,mm\n"] {
        let r = wavefront::check("s.csv", "eye relief,>= 12 mm,,\n", "m.csv", meas).unwrap();
        assert_eq!(r.exit_code(), 0, "{}", wavefront::text(&r));
    }
    let (_, lines) = wavefront::optics::design("d.csv", "beam,wavelength 1064 nm,waist 0.5 mm,,\r\n,,,,\r\n").unwrap();
    assert_eq!(lines.len(), 1);
    // Without a line end the last comma may stand before a cell that is missing, here the number of points.
    let cut = "luminance uniformity, min/max, >= 65 %,";
    let lum = "quantity,frequency,field,value,unit\nluminance,,P1,100,cd/m2\nluminance,,P2,90,cd/m2\n";
    for (end, code) in [("", 5), (" ", 5), ("\n", 0)] {
        let r = wavefront::check("s.csv", &format!("{cut}{end}"), "m.csv", lum).unwrap();
        assert_eq!(r.exit_code(), code, "{end:?}: {}", wavefront::text(&r));
    }
    // A header that Excel widened because a row has a decimal comma in it: 2,4 % is not 2 %. So too with a word behind it.
    let dist = "distortion, field 1.0, <= 2 %\n";
    for meas in ["quantity,field,unit,value,\ndistortion,1.0,%,2,4\n", "quantity,field,unit,value,note,\ndistortion,1.0,%,2,4,left eye\n"] {
        assert!(wavefront::check("s.csv", dist, "m.csv", meas).is_err_and(|e| e.contains("decimal comma")), "{meas}");
    }
    let r = wavefront::check("s.csv", dist, "m.csv", "quantity,field,unit,value,\ndistortion,1.0,%,1.4,left eye\n").unwrap();
    assert_eq!(r.exit_code(), 0, "{}", wavefront::text(&r));
    // A measured file that ends where the unit begins: 0.9 may be 0.9 %.
    for (end, code) in [("", 5), (" ", 5), ("\n", 0)] {
        let r = wavefront::check("s.csv", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", "m.csv", &format!("quantity,frequency,field,value,unit\nmtf,30 lp/mm,0.7,0.9,{end}")).unwrap();
        assert_eq!(r.exit_code(), code, "{end:?}: {}", wavefront::text(&r));
    }
    // 13,5 degrees with no gain, under a header with no padding: not a gain of 5 at 13 degrees.
    let d = Dir::new("wide");
    for (cmd, spec, head, row, bad) in [("pattern", "gain >= 1 dBi", "angle_deg,gain_dbi", "0,1", "13,5,"), ("spread", "eyebox width >= 1 mm", "part,unit,order,value", "SN1,mm,1,5", "SN2,mm,2,5,")] {
        let f = d.file(&format!("{cmd}.csv"), &format!("{head}\n{row}\n{bad}\n"));
        let r = wavefront(&[cmd, &f, spec]);
        assert!(r.code == 2 && r.err.contains("decimal comma"), "{cmd}: {}{}{}", r.code, r.out, r.err);
    }
    // A cell that is not at the end is no padding, and a row with one too many is still refused, also when it ends in a comma:
    // it has a decimal comma.
    assert!(wavefront::check("s.csv", "eye relief,>= 12 mm\n", "m.csv", "quantity,value,unit\neye relief,13,5,\n").is_err());
    assert!(wavefront::check("s.csv", "eye relief,,>= 12 mm\n", "m.csv", meas).is_err());
    assert!(wavefront::check("s.csv", "eye relief,>= 12 mm\n", "m.csv", "quantity,value,unit\neye relief,13,mm,,x\n").is_err());
}

/// 2,4 typed for 2.4 is two cells, and the second half falls into the next column. The file cannot tell, so there is no PASS.
#[test]
fn a_number_that_a_comma_split_never_passes_with_its_first_half() {
    let dist = "distortion, field 1.0, <= 2 %\n";
    // The half is in an empty note: under the header that Excel widened for the remark of the first row, and without that.
    for meas in ["quantity,field,unit,value,note,\neye relief,,mm,13,,ask Ana\ndistortion,1.0,%,2,4,\n", "quantity,field,unit,value,note\ndistortion,1.0,%,2,4\n"] {
        assert!(wavefront::check("s.csv", dist, "m.csv", meas).is_err_and(|e| e.contains("2 and 4") && e.contains("write 2.4") && e.contains("2.0 for the first")), "{meas}");
    }
    // Written as the message says, both are read: 2 % holds, 2.4 % does not.
    for (row, code) in [("2.0,4,", 0), ("2.4,,", 3)] {
        let r = wavefront::check("s.csv", dist, "m.csv", &format!("quantity,field,unit,value,note,\neye relief,,mm,13,,ask Ana\ndistortion,1.0,%,{row}\n")).unwrap();
        assert_eq!(r.exit_code(), code, "{row}: {}", wavefront::text(&r));
    }
    // 1,234.5 um is not 1 um.
    let (spec, meas) = ("tolerance element 2 decenter, <= 50 um\n", "quantity,unit,value,\ntolerance element 2 decenter,um,1,234.5\n");
    assert!(wavefront::check("s.csv", spec, "m.csv", meas).is_err_and(|e| e.contains("no name") && e.contains("decimal comma")));

    // The same in a table of sensors: a read noise of 2,5 e does not meet 2 e.
    let d = Dir::new("split");
    let head = "sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e,maker,\n";
    let s = d.file("s.csv", &format!("{head}IMX1,3.45,11.1,72,2,5,\nIMX2,3.45,11.1,72,1.9,Sony,old stock\n"));
    let r = wavefront(&["sensors", &s, "read noise <= 2 e"]);
    assert!(r.code == 2 && r.err.contains("2 and 5"), "{}{}{}", r.code, r.out, r.err);
    // And in a file that is compared.
    let (s, a, b) = (d.file("spec.csv", dist), d.file("a.csv", "quantity,field,unit,value,note\ndistortion,1.0,%,1.4,\n"), d.file("b.csv", "quantity,field,unit,value,note\ndistortion,1.0,%,1,9\n"));
    let r = wavefront(&["compare", &s, &a, &b]);
    assert!(r.code == 2 && r.err.contains("1 and 9"), "{}{}{}", r.code, r.out, r.err);
    let b = d.file("c.csv", "quantity,field,unit,value,note\ndistortion,1.0,%,1.3,\n");
    assert_eq!(wavefront(&["compare", &s, &a, &b]).code, 0);
}

/// Two whole numbers side by side that can be no split number, with a remark behind the last column that has a name.
#[test]
fn whole_numbers_side_by_side_with_a_remark_are_read() {
    let meas = "quantity,frequency,field,value,unit,\nrelative illumination,,0,100,%,centre\nrelative illumination,,1,41,%,corner\n";
    let r = wavefront::check("s.csv", "relative illumination, field 1.0, >= 25 %\n", "m.csv", meas).unwrap();
    assert_eq!(r.exit_code(), 0, "{}", wavefront::text(&r));
    let d = Dir::new("whole");
    let head = "sensor,pixel_um,diagonal_mm,qe_percent,read_noise_e,width_px,height_px";
    for (name, text) in [("remark", format!("{head},\nIMX1,3.45,11.1,72,1.5,2048,1536,in stock\n")), ("index", format!(",{head}\n0,IMX1,3.45,11.1,72,1.5,2048,1536\n"))] {
        let f = d.file(&format!("{name}.csv"), &text);
        let r = wavefront(&["sensors", &f, "pixel <= 3.45 um"]);
        assert!(r.code == 0 && r.out.contains("MEETS"), "{name}: {}{}{}", r.code, r.out, r.err);
    }
}

/// An empty cell at the end is the beginning of nothing: the words name the column that may be missing.
#[test]
fn an_empty_last_cell_with_no_line_end_is_named_by_its_column() {
    for (spec, meas, column) in [
        ("mtf, 30 lp/mm, field 0.7, >= 0.35\n", "quantity,frequency,field,value,unit\nmtf,30 lp/mm,0.7,0.9,", "unit"),
        ("eye relief, >= 12 mm\n", "quantity,value,unit,wavelength\neye relief,13,mm,", "wavelength"),
    ] {
        let r = wavefront::check("s.csv", spec, "m.csv", meas).unwrap();
        let t = wavefront::text(&r);
        assert_eq!(r.exit_code(), 5, "{t}");
        assert!(t.contains(&format!("its last cell, the {column}, is empty")) && t.contains("add a line end") && !t.contains("longer one"), "{t}");
    }
    let r = wavefront::check("s.csv", "eye relief, >= 12 mm\n", "m.csv", "quantity,unit,value\neye relief,mm,13").unwrap();
    assert!(r.exit_code() == 5 && wavefront::text(&r).contains("a longer one (value \"13\")"), "{}", wavefront::text(&r));
}

#[test]
fn a_decimal_comma_in_a_spec_line_is_no_orientation() {
    for s in ["mtf, 30 lp/mm, field 0.7, >= 0,35\n", "mtf, 30 lp/mm, field 0,7, >= 0.35\n"] {
        assert!(wavefront::check("s.csv", s, "m.csv", "quantity,value\n").is_err_and(|e| e.contains("line 1") && e.contains("decimal comma")), "{s}");
    }
    // A word that is no orientation is still told as one.
    assert!(wavefront::check("s.csv", "mtf, 30 lp/mm, field 0.7, >= 0.35, radial\n", "m.csv", "quantity,value\n").is_err_and(|e| e.contains("the orientation \"radial\" is not known")));
}

/// R writes the names and the words in quotes.
#[test]
fn a_measured_file_in_quotes_is_told_about_its_quotes() {
    let meas = "\"quantity\",\"frequency\",\"field\",\"value\",\"unit\"\n\"mtf\",\"30 lp/mm\",0.7,0.41,\"\"\n";
    assert!(wavefront::check("s.csv", "mtf, 30 lp/mm, field 0.7, >= 0.35\n", "m.csv", meas).is_err_and(|e| e.contains("without quotes")));
}

#[test]
fn the_commands_of_try_this_keep_their_limits() {
    let mut commands = 0;
    for l in include_str!("../TRY-THIS.txt").lines().map(str::trim).filter(|l| l.starts_with("wave.exe") || l.starts_with(".\\wave.exe")) {
        // PowerShell runs a program of this folder only with .\ before it, and < > and commas outside quotes are orders.
        let bare: String = l.split('"').step_by(2).collect();
        assert!(l.starts_with(".\\") && !bare.contains(['<', '>', ',']), "{l}");
        commands += 1;
    }
    assert!(commands > 10, "{commands}");
    // Step 7: the file is read as it stands, and the worse orientation is named.
    let r = wavefront::check("s.csv", include_str!("../example/vr-lens-spec.csv"), "m.csv", include_str!("../example/vr-lens-measured-ts.csv")).unwrap();
    let t = wavefront::text(&r);
    assert!(t.lines().any(|l| l.starts_with("FAIL") && l.contains("0.28") && l.contains("sagittal sets the result")), "{t}");
}
