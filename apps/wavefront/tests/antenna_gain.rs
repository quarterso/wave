//! Row 27 (round 8): `wave antenna gain FILE.csv, gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz`.
//! Made-up table, 13 rows from 2.300 to 2.600 GHz in steps of 0.025 GHz (the row numbers i = 0 .. 12 give 2.3 + 0.025 i GHz):
//!   gain_dbi  3.0 3.6 4.2 4.7 5.1 5.4 5.6 5.5 5.3 4.9 4.4 3.8 3.2
//!   eff_pct   40  46  52  57  61  65  68  66  64  60  55  49  42
//!   ar_db     5.0 4.3 3.6 3.0 2.4 2.0 1.8 1.9 2.2 2.6 3.1 4.0 4.9
//! Band 2.4 .. 2.5 GHz is i = 4 .. 8 (5 samples). Lowest gain 5.1 at 2.4 GHz, lowest efficiency 61 at 2.4, highest axial ratio 2.4 at 2.4.
//! Band 2.39 .. 2.51 has the same 5 samples inside and its two edges lie between i = 3 and 4 (gain 4.7 and 5.1) and between i = 8 and 9
//! (5.3 and 4.9). Worked by hand and checked with a short Python script (min and max of the slices).

mod common;
use common::{wavefront, Dir, Run};

const GAIN: [f64; 13] = [3.0, 3.6, 4.2, 4.7, 5.1, 5.4, 5.6, 5.5, 5.3, 4.9, 4.4, 3.8, 3.2];
const EFF: [f64; 13] = [40., 46., 52., 57., 61., 65., 68., 66., 64., 60., 55., 49., 42.];
const AR: [f64; 13] = [5.0, 4.3, 3.6, 3.0, 2.4, 2.0, 1.8, 1.9, 2.2, 2.6, 3.1, 4.0, 4.9];

fn table(head: &str, scale: f64, eff_scale: f64) -> String {
    let mut s = format!("{head}\n");
    for i in 0..13 {
        let f = (2300 + 25 * i) as f64 * scale / 1000.;
        s.push_str(&format!("{},{},{},{}\n", f, GAIN[i], EFF[i] * eff_scale, AR[i]));
    }
    s
}

fn std_table() -> String {
    table("frequency_ghz,gain_dbi,efficiency_pct,axial_ratio_db", 1., 1.)
}

fn go(d: &Dir, text: &str, spec: &str) -> Run {
    let f = d.file("a.csv", text);
    wavefront(&["antenna", "gain", &f, spec])
}

#[test]
fn gain_efficiency_and_axial_ratio_over_a_band() {
    let d = Dir::new("ag1");
    let r = go(&d, &std_table(), "gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("wave antenna gain: a.csv (13 samples from 2.3 GHz to 2.6 GHz; columns: gain, efficiency, axial ratio)"), "{}", r.out);
    let g = r.line("gain >=");
    assert!(g.starts_with("PASS ") && g.contains("over 2.4 GHz to 2.5 GHz") && g.contains("worst 5.10 dBi at 2.4 GHz (margin 0.10 dB), all 5 samples in the band hold"), "{g}");
    let e = r.line("efficiency >=");
    assert!(e.starts_with("PASS ") && e.contains("worst 61.00 % at 2.4 GHz (margin 1.00 % points)"), "{e}");
    let a = r.line("axial ratio <=");
    assert!(a.starts_with("PASS ") && a.contains("worst 2.40 dB at 2.4 GHz (margin 0.60 dB)"), "{a}");
}

#[test]
fn exactly_at_the_limit_holds_and_just_past_it_fails() {
    let d = Dir::new("ag2");
    let band = "band 2.4 .. 2.5 GHz";
    for (spec, word, code, has) in [
        ("gain >= 5.1 dBi", "gain >=", 0, "margin 0.00 dB"),
        ("gain >= 5.2 dBi", "gain >=", 3, "worst 5.10 dBi at 2.4 GHz (margin -0.10 dB); 1 of 5 samples in the band fail"),
        ("efficiency >= 61 %", "efficiency >=", 0, "margin 0.00 % points"),
        ("efficiency >= 62 %", "efficiency >=", 3, "margin -1.00 % points); 1 of 5"),
        ("efficiency >= 0.61 fraction", "efficiency >=", 0, "margin 0.00 % points"),
        ("axial ratio <= 2.4 dB", "axial ratio <=", 0, "margin 0.00 dB"),
        ("axial ratio <= 2.3 dB", "axial ratio <=", 3, "margin -0.10 dB); 1 of 5"),
        ("gain <= 5.6 dBi", "gain <=", 0, "worst 5.60 dBi at 2.45 GHz (margin 0.00 dB)"),
        ("gain <= 5.5 dBi", "gain <=", 3, "worst 5.60 dBi at 2.45 GHz (margin -0.10 dB)"),
    ] {
        let r = go(&d, &std_table(), &format!("{spec}, {band}"));
        assert_eq!(r.code, code, "{spec}: {}{}", r.out, r.err);
        let l = r.line(word);
        assert!(l.contains(has), "{spec}: {l}");
    }
}

#[test]
fn a_band_edge_between_two_samples_holds_only_when_both_hold() {
    let d = Dir::new("ag3");
    let r = go(&d, &std_table(), "gain >= 4.5 dBi, band 2.39 .. 2.51 GHz");
    assert_eq!(r.code, 0, "{}", r.out);
    let g = r.line("gain >=");
    assert!(g.contains("the start of the band lies between the samples 2.375 GHz and 2.4 GHz; both hold") && g.contains("the end of the band lies between the samples 2.5 GHz and 2.525 GHz; both hold"), "{g}");
    // 4.7 at 2.375 is under 5: the edge is not measured.
    let r = go(&d, &std_table(), "gain >= 5 dBi, band 2.39 .. 2.51 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    let g = r.line("Not checked");
    assert!(g.contains("the start of the band, 2.39 GHz, lies between the samples 2.375 GHz and 2.4 GHz, and the sample at 2.375 GHz is 4.70 dBi against the limit of 5.00 dBi"), "{g}");
    // A sample inside that fails stays a FAIL even when the edge is open.
    let r = go(&d, &std_table(), "gain >= 5.2 dBi, band 2.39 .. 2.51 GHz");
    assert_eq!(r.code, 3, "{}", r.out);
}

#[test]
fn a_band_the_file_does_not_cover_or_samples_too_few_or_too_far_apart_is_not_checked() {
    let d = Dir::new("ag4");
    let r = go(&d, &std_table(), "gain >= 1 dBi, band 2.2 .. 2.5 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the file covers 2.3 GHz to 2.6 GHz and the band is 2.2 GHz to 2.5 GHz"), "{}", r.out);
    let r = go(&d, &std_table(), "gain >= 1 dBi, band 2.41 .. 2.49 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("3 samples in the band: at least 5 are needed"), "{}", r.out);
    let sparse = "frequency_ghz,gain_dbi\n2.30,5\n2.31,5\n2.32,5\n2.33,5\n2.34,5\n2.60,5\n";
    let r = go(&d, sparse, "gain >= 1 dBi, band 2.3 .. 2.6 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured for 260 MHz after 2.34 GHz") && r.line("Not checked").contains("more than a quarter of the band"), "{}", r.out);
    // A sample every 1 MHz, and none for a fifth of the band.
    let swept = (2300..=2600).filter(|f| !(2401..2460).contains(f)).fold("frequency_mhz,gain_dbi\n".to_string(), |s, f| s + &format!("{f},5\n"));
    let r = go(&d, &swept, "gain >= 1 dBi, band 2.3 .. 2.6 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("nothing is measured from 2.4 GHz to 2.46 GHz"), "{}", r.out);
    // Still a FAIL when a sample fails, however sparse.
    let r = go(&d, sparse, "gain >= 6 dBi, band 2.3 .. 2.6 GHz");
    assert_eq!(r.code, 3, "{}", r.out);
    // A column that the file does not have.
    let r = go(&d, sparse, "efficiency >= 50 %, band 2.3 .. 2.6 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.line("Not checked").contains("the file has no efficiency column"), "{}", r.out);
}

#[test]
fn other_units_in_the_file_give_the_same_answer() {
    let d = Dir::new("ag5");
    let spec = "gain >= 5 dBi, efficiency >= 60 %, axial ratio <= 3 dB, band 2.4 .. 2.5 GHz";
    let base = go(&d, &std_table(), spec);
    let mhz = go(&d, &table("frequency_mhz,gain_dbi,efficiency_pct,axial_ratio_db", 1000., 1.), spec);
    let frac = go(&d, &table("Frequency_GHz,Gain_dBi,Efficiency_Fraction,Axial_Ratio_dB", 1., 0.01), spec);
    for r in [&mhz, &frac] {
        assert_eq!(r.code, 0, "{}{}", r.out, r.err);
        for w in ["gain >=", "efficiency >=", "axial ratio <="] {
            assert_eq!(r.line(w).split("worst").nth(1), base.line(w).split("worst").nth(1), "{w}");
        }
    }
}

#[test]
fn a_limits_file_has_one_line_for_each_band_and_json_is_given() {
    let d = Dir::new("ag6");
    let t = d.file("a.csv", &std_table());
    let lim = d.file("limits.txt", "# two bands\ngain >= 5 dBi, band 2.4 .. 2.5 GHz\ngain >= 4 dBi, axial ratio <= 4 dB, band 2.35 .. 2.55 GHz\n");
    let r = wavefront(&["antenna", "gain", &t, &lim]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(r.out.lines().filter(|l| l.starts_with("PASS ")).count(), 3, "{}", r.out);
    let r = wavefront(&["antenna", "gain", &t, "gain >= 5.2 dBi, band 2.4 .. 2.5 GHz", "--json"]);
    assert_eq!(r.code, 3, "{}{}", r.out, r.err);
    assert!(r.out.contains("\"result\":\"FAIL\"") && r.out.contains("\"exit_code\":3"), "{}", r.out);
    // A last line without a line end may be cut: it is not used and the answer is Not checked.
    let cut = std_table().trim_end().to_string();
    let r = go(&d, &cut, "gain >= 5 dBi, band 2.4 .. 2.5 GHz");
    assert_eq!(r.code, 5, "{}", r.out);
    assert!(r.out.contains("the last line has no line end"), "{}", r.out);
}

#[test]
fn bad_files_and_limits_are_refused_with_exit_code_2() {
    let d = Dir::new("ag7");
    let spec = "gain >= 5 dBi, band 2.4 .. 2.5 GHz";
    let head = "frequency_ghz,gain_dbi,efficiency_pct,axial_ratio_db\n";
    for (name, text, why) in [
        ("empty file", String::new(), "no heading line"),
        ("header only", head.to_string(), "no data rows"),
        ("NaN", format!("{head}2.4,NaN,50,2\n"), "is not a number"),
        ("infinity", format!("{head}2.4,inf,50,2\n"), "is not a number"),
        ("blank cell", format!("{head}2.4,,50,2\n"), "blank"),
        ("text in a number", format!("{head}2.4,high,50,2\n"), "is not a number"),
        ("decimal comma", format!("{head}2,4,5,50,2\n"), "5 cells"),
        ("frequency twice", format!("{head}2.4,5,50,2\n2.4,5,50,2\n"), "does not rise"),
        ("frequency falling", format!("{head}2.5,5,50,2\n2.4,5,50,2\n"), "does not rise"),
        ("efficiency over 100", format!("{head}2.4,5,120,2\n"), "not between 0 and 100"),
        ("negative axial ratio", format!("{head}2.4,5,50,-1\n"), "below 0 dB"),
        ("negative frequency", format!("{head}-2.4,5,50,1\n"), "0 or more"),
        ("no frequency column", "gain_dbi\n5\n".to_string(), "exactly one frequency column"),
        ("two frequency columns", "frequency_ghz,frequency_mhz,gain_dbi\n2.4,2400,5\n".to_string(), "exactly one frequency column"),
        ("a column it does not read", "frequency_ghz,gain_dbi,phase\n2.4,5,1\n".to_string(), "not one that this command reads"),
        ("no data column", "frequency_ghz\n2.4\n".to_string(), "no gain_dbi"),
        ("gain without its unit", "frequency_ghz,gain\n2.4,5\n".to_string(), "not one that this command reads"),
        ("frequency without its unit", "frequency,gain_dbi\n2.4,5\n".to_string(), "not one that this command reads"),
        ("frequency in a unit it does not know", "frequency_hertz,gain_dbi\n2.4,5\n".to_string(), "must end in"),
        ("efficiency twice", "frequency_ghz,efficiency_pct,efficiency_fraction\n2.4,5,0.5\n".to_string(), "efficiency stands twice"),
    ] {
        let r = go(&d, &text, spec);
        assert_eq!(r.code, 2, "{name}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{name}: {}", r.err);
    }
    for (spec, why) in [
        ("gain >= 5 dB, band 2.4 .. 2.5 GHz", "dBi"),
        ("gain >= 5, band 2.4 .. 2.5 GHz", "dBi"),
        ("efficiency <= 60 %, band 2.4 .. 2.5 GHz", "takes >="),
        ("efficiency >= 60, band 2.4 .. 2.5 GHz", "unit"),
        ("efficiency >= 120 %, band 2.4 .. 2.5 GHz", "0 to 100"),
        ("axial ratio >= 3 dB, band 2.4 .. 2.5 GHz", "takes <="),
        ("axial ratio <= 3 dBi, band 2.4 .. 2.5 GHz", "in dB"),
        ("axial ratio <= -3 dB, band 2.4 .. 2.5 GHz", "0 dB or more"),
        ("gain >= 5 dBi", "needs its band"),
        ("band 2.4 .. 2.5 GHz", "no limit"),
        ("gain >= 5 dBi, band 2.4 .. 2.5", "unit"),
        ("gain >= 5 dBi, band 2.5 .. 2.4 GHz", "rise"),
        ("gain >= 5 dBi, band 2.4 2.5 GHz", "written band"),
        ("gain >= 5 dBi, band 2.4 .. 2.5 GHz, band 2.3 .. 2.6 GHz", "two bands"),
        ("gain >= 5 dBi, gain >= 4 dBi, band 2.4 .. 2.5 GHz", "given twice"),
        ("directivity >= 5 dBi, band 2.4 .. 2.5 GHz", "not a quantity of antenna gain"),
        ("gain 5 dBi, band 2.4 .. 2.5 GHz", "no >= or <="),
    ] {
        let r = go(&d, &std_table(), spec);
        assert_eq!(r.code, 2, "{spec}: {}{}", r.out, r.err);
        assert!(r.err.contains(why), "{spec}: {}", r.err);
    }
    let r = wavefront(&["antenna", "gain", "/nonexistent/a.csv", spec]);
    assert_eq!(r.code, 2, "{}", r.err);
    let r = wavefront(&["antenna", "gain"]);
    assert_eq!(r.code, 0, "no argument gives the help: {}", r.err);
    assert!(r.out.contains("wave antenna gain:"), "{}", r.out);
}
