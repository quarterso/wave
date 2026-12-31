//! Every command answers `--help` with what it takes and one example, and does nothing else then.

mod common;

use common::{wavefront, Dir};

/// The commands as `wave --help` lists them.
fn commands() -> Vec<String> {
    let usage = wavefront(&["--help"]).out;
    let mut all: Vec<String> = usage.lines().filter_map(|l| l.strip_prefix("  wave ")).filter_map(|l| l.split(' ').next()).filter(|c| !c.starts_with('-')).map(String::from).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// The help without its example, and the example.
fn help(words: &[&str]) -> (String, String) {
    let r = wavefront(&[words, &["--help"][..]].concat());
    assert!(r.code == 0 && r.err.is_empty(), "{words:?}: {}", r.err);
    let (text, example) = r.out.split_once("\nExample:\n").unwrap_or_else(|| panic!("no example for {words:?}: {}", r.out));
    assert_eq!(example.trim().lines().count(), 1, "{words:?}: {example}");
    (text.to_string(), example.trim().to_string())
}

/// The words of a line as a shell takes them apart.
fn words(line: &str) -> Vec<String> {
    line.split('"').enumerate().flat_map(|(i, part)| if i % 2 == 1 { vec![part.to_string()] } else { part.split_whitespace().map(String::from).collect() }).collect()
}

#[test]
fn every_command_has_a_help_with_one_example() {
    let all = commands();
    assert!(all.len() > 60, "{all:?}");
    for c in &all {
        let (text, example) = help(&[c]);
        assert!(text.contains(&format!("wave {c} ")), "{c}: {text}");
        assert!(example.starts_with(&format!("wave {c} ")), "{c}: {example}");
        for option in words(&example).iter().filter(|w| w.starts_with("--")) {
            assert!(text.contains(option.as_str()), "{c}: {option} is not in {text}");
        }
        // One that needs no file can be typed as it stands. Its limit may fail, but it is read.
        if ![".csv", ".txt", ".png", ".s1p", ".ies", ".zmx"].iter().any(|e| example.contains(e)) {
            let typed = words(&example);
            let r = wavefront(&typed[1..].iter().map(String::as_str).collect::<Vec<_>>());
            assert!(matches!(r.code, 0 | 3 | 5) && r.err.is_empty(), "{example}: {}{}", r.out, r.err);
        }
    }
}

#[test]
fn a_command_of_two_words_has_its_own_help() {
    for two in [["antenna", "gain"], ["pattern", "compare"], ["sensitivity", "stack"], ["glare", "veiling"]] {
        let (text, example) = help(&two);
        assert!(text.contains(&format!("wave {} {}", two[0], two[1])), "{two:?}: {text}");
        assert!(example.starts_with(&format!("wave {} ", two[0])) && example.contains(two[1]), "{two:?}: {example}");
        assert_ne!(text, help(&two[..1]).0, "{two:?}");
    }
    // What the files of a check look like is in its own help, without the list of the other commands.
    let text = help(&["check"]).0;
    assert!(text.contains("SPEC.csv, one requirement on each line") && text.contains("MEASURED.csv has a header line") && !text.contains("wave antenna"), "{text}");
}

#[test]
fn help_after_other_words_reads_and_writes_nothing() {
    let d = Dir::new("help-writes");
    let lens = d.file("lens.csv", "surface,radius_mm,thickness_mm,glass,semi_diameter_mm\n1,50,4,N-BK7,6\n2,-50,46,air,6\n");
    let new = d.0.join("new.csv").to_string_lossy().into_owned();
    let page = d.0.join("page.html").to_string_lossy().into_owned();
    let r = wavefront(&["prescription", &lens, "set 2 radius -48 mm", "--to", &new, "--help"]);
    assert!(r.code == 0 && r.out == wavefront(&["prescription", "--help"]).out, "{}{}", r.out, r.err);
    // Files that are not there are not missed.
    let r = wavefront(&["check", "no-spec.csv", "no-measured.csv", "--to", &page, "--help"]);
    assert!(r.code == 0 && r.err.is_empty(), "{}", r.err);
    assert!(!std::path::Path::new(&new).exists() && !std::path::Path::new(&page).exists());
}

/// A word that is no command must not look like one.
#[test]
fn a_command_that_is_not_there_has_no_help() {
    for c in ["chek", "spec.csv", "tolerate-yield"] {
        let r = wavefront(&[c, "--help"]);
        assert!(r.code == 2 && r.out.is_empty() && r.err.contains("wave --help"), "{c}: {}{}", r.out, r.err);
    }
}
