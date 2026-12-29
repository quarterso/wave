//! End to end: the engine crate runs the real `quarter` CLI (quarter-cli) on two CSV files.
//!
//! Needs quarter-cli. Set `QUARTER_BIN` to its `quarter`, or have its `quarter` on PATH. Other programs are called
//! `quarter` too, so each one on PATH is asked for its version first, and only quarter-cli is used.
//!
//! When `QUARTER_BIN` is unset and quarter-cli is not on PATH, each test prints "SKIPPED" and passes: look with
//! `--nocapture`. A quarter-cli that is there and does not run fails the test, and so does a `QUARTER_BIN` that does
//! not run or is another program.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use quarter_engine::process::{ProcessEngine, ProcessError, ProcessRunner, QUARTER_BIN_ENV, find_engine};
use quarter_engine::{CompareRequest, Engine, ExitCode};

const BEFORE: &str = "id,name,qty\n1,apple,5\n2,pear,3\n3,plum,7\n";
const AFTER: &str = "id,name,qty\n1,apple,5\n2,pear,4\n4,kiwi,2\n";
const DUPLICATE: &str = "id,name,qty\n1,apple,5\n1,apple,6\n";

/// A temp folder removed on drop.
struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> TempDir {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let p = std::env::temp_dir().join(format!("quarter-engine-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&p).unwrap();
        TempDir(p)
    }

    fn write(&self, name: &str, body: &str) -> String {
        let p = self.0.join(name);
        fs::write(&p, body).unwrap();
        p.to_string_lossy().into_owned()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The runner, or None (with a printed reason) when quarter-cli is not installed.
fn runner(test: &str) -> Option<ProcessRunner> {
    let named = std::env::var(QUARTER_BIN_ENV).ok().filter(|s| !s.trim().is_empty());
    match find_engine(named.as_deref(), &std::env::var_os("PATH").unwrap_or_default()) {
        Ok((r, version)) => {
            eprintln!("{test}: using {} (quarter-cli {version})", r.program);
            Some(r.with_timeout(Duration::from_secs(120)))
        }
        Err(e @ (ProcessError::NotFound(_) | ProcessError::Another(_))) if named.is_none() => {
            eprintln!("SKIPPED {test}: {e}");
            None
        }
        Err(e) => panic!("{test}: {QUARTER_BIN_ENV}={named:?}: {e}"),
    }
}

/// The search itself, with small scripts in place of the programs.
#[cfg(unix)]
mod search {
    use super::*;
    use std::ffi::{OsStr, OsString};
    use std::os::unix::fs::PermissionsExt;

    const OURS: &str = "echo 'quarter 0.2.0.dev1'";
    /// As the older Quarter Hub does: a page of help, and exit code 2. Its words begin with "quarter" too.
    const HUB: &str = "echo 'quarter flows check PIPELINE.toml'; exit 2";
    const BROKEN: &str = "echo \"ModuleNotFoundError: No module named 'quarter_cli'\" >&2; exit 1";

    /// One folder for each script, and a PATH of them in this order.
    fn path(dir: &TempDir, scripts: &[&str]) -> OsString {
        let folders = scripts.iter().enumerate().map(|(k, script)| {
            let folder = dir.0.join(k.to_string());
            fs::create_dir_all(&folder).unwrap();
            let text = folder.join("text");
            fs::write(&text, format!("#!/bin/sh\n{script}\n")).unwrap();
            fs::set_permissions(&text, fs::Permissions::from_mode(0o755)).unwrap();
            // Copied by another process: Linux starts no file that a thread of this one may still hold open to write.
            assert!(std::process::Command::new("cp").arg("-p").arg(&text).arg(folder.join("quarter")).status().unwrap().success());
            folder
        });
        std::env::join_paths(folders).unwrap()
    }

    #[test]
    fn ours_is_found_behind_another_program() {
        let dir = TempDir::new("behind");
        let (r, version) = find_engine(None, &path(&dir, &[HUB, "exit 0", "echo 'quarter of a pound'", OURS, BROKEN])).unwrap();
        assert_eq!((r.program, version.as_str()), (dir.0.join("3/quarter").to_string_lossy().into_owned(), "0.2.0.dev1"));
    }

    #[test]
    fn only_another_program_is_as_good_as_none_and_is_named() {
        let dir = TempDir::new("other");
        let e = find_engine(None, &path(&dir, &[HUB])).unwrap_err();
        assert!(matches!(&e, ProcessError::Another(p) if p.ends_with("0/quarter")), "{e:?}");
        assert!(e.to_string().contains("0/quarter is called quarter but is another program, not quarter-cli"), "{e}");
        assert!(matches!(find_engine(None, OsStr::new("/nonexistent")), Err(ProcessError::NotFound(_))));
        // A folder that depends on where one stands is not looked in, so no project can put its own quarter there.
        assert!(matches!(find_engine(None, OsStr::new(".:bin:")), Err(ProcessError::NotFound(_))));
    }

    #[test]
    fn ours_that_does_not_work_is_never_skipped() {
        for (tag, script) in [("import", BROKEN), ("code", "echo 'quarter 0.2.0'; exit 1"), ("signal", "kill -9 $$")] {
            let dir = TempDir::new(tag);
            let e = find_engine(None, &path(&dir, &[script, OURS])).expect_err(tag);
            assert!(matches!(e, ProcessError::Spawn(_) | ProcessError::UnknownExit { .. }), "{tag}: {e}");
        }
    }

    #[test]
    fn a_named_program_has_to_be_ours() {
        let dir = TempDir::new("named");
        let good = path(&dir, &[OURS, HUB, BROKEN]);
        let at = |k: usize| dir.0.join(format!("{k}/quarter")).to_string_lossy().into_owned();
        assert_eq!(find_engine(Some(&at(0)), OsStr::new("")).unwrap().1, "0.2.0.dev1");
        for (p, want) in [(at(1), "is another program, not quarter-cli"), (at(2), "does not work"), (at(7), "was not found")] {
            let e = find_engine(Some(&p), &good).expect_err(want).to_string();
            assert!(e.contains(&p) && e.contains(want), "{e}");
        }
    }
}

fn request(a: String, b: String) -> CompareRequest {
    CompareRequest { a, b, key: vec!["id".into()], show_values: false }
}

fn ints(v: &serde_json::Value) -> Vec<Vec<i64>> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|k| k.as_array().unwrap().iter().map(|x| x.as_i64().unwrap()).collect())
        .collect()
}

#[test]
fn e2e_compare_two_csvs_is_different_with_the_right_counts() {
    let Some(r) = runner("e2e_compare_two_csvs") else { return };
    let dir = TempDir::new("diff");
    let req = request(dir.write("before.csv", BEFORE), dir.write("after.csv", AFTER));

    let out = r.compare(&req).unwrap_or_else(|e| panic!("compare failed: {e}"));
    assert_eq!(out.exit, ExitCode::Different, "stderr: {}", out.stderr);
    assert!(out.exit_matches_report());
    assert!(out.report.error.is_none(), "{:?}", out.report.error);
    assert_eq!(out.report.key, ["id"]);

    // Row 4 added, row 3 removed, one cell changed (row 2, qty 3 -> 4), row 1 the same.
    assert_eq!(out.report.added.len(), 1);
    assert_eq!(out.report.removed.len(), 1);
    assert_eq!(out.report.changed_total(), 1);
    assert_eq!(ints(&out.json["added"]), [[4]]);
    assert_eq!(ints(&out.json["removed"]), [[3]]);
    assert_eq!(out.json["changed"][0]["column"], "qty");
    assert_eq!(out.json["changed"][0]["key"], serde_json::json!([2]));
    assert_eq!(out.json["changed_count"], 1);
    assert_eq!(out.json["unchanged_count"], 1);
    assert_eq!(out.report.verdict(), "differs: 1 added, 1 removed, 1 changed");

    // The same call through the Engine trait.
    let report = ProcessEngine::new(r).compare(&req).unwrap();
    assert_eq!(report.exit_code(), ExitCode::Different);
    eprintln!("e2e ran: exit {:?}, {}", out.exit, report.verdict());
}

#[test]
fn e2e_same_files_are_fine() {
    let Some(r) = runner("e2e_same_files") else { return };
    let dir = TempDir::new("same");
    let req = request(dir.write("a.csv", BEFORE), dir.write("b.csv", BEFORE));
    let out = r.compare(&req).unwrap_or_else(|e| panic!("compare failed: {e}"));
    assert_eq!(out.exit, ExitCode::Fine, "stderr: {}", out.stderr);
    assert!(out.exit_matches_report());
    assert_eq!(out.report.verdict(), "same");
}

#[test]
fn e2e_duplicate_key_is_refused_with_exit_2() {
    let Some(r) = runner("e2e_duplicate_key") else { return };
    let dir = TempDir::new("dup");
    let req = request(dir.write("a.csv", DUPLICATE), dir.write("b.csv", BEFORE));
    let out = r.compare(&req).unwrap_or_else(|e| panic!("compare failed: {e}"));
    assert_eq!(out.exit, ExitCode::Error, "stderr: {}", out.stderr);
    assert!(out.exit_matches_report());
    assert_eq!(out.report.error.as_ref().unwrap().kind, "duplicate_key");
}

#[test]
fn e2e_missing_file_gives_a_result_or_a_clear_error() {
    let Some(r) = runner("e2e_missing_file") else { return };
    let dir = TempDir::new("missing");
    let a = dir.write("a.csv", BEFORE);
    let b = Path::new(&dir.0).join("not-there.csv").to_string_lossy().into_owned();
    match r.compare(&request(a, b)) {
        Ok(out) => {
            assert_eq!(out.exit, ExitCode::Error, "stderr: {}", out.stderr);
            assert!(out.report.error.is_some());
        }
        Err(ProcessError::Parse { .. }) => {} // refused before a report was printed
        Err(e) => panic!("unexpected: {e}"),
    }
}
