//! The key for trying licences (QUARTER_ACCOUNT_TRY) never reaches a shipped app. quarter-kit reads it only with its
//! feature "account-try" and only in a build with debug assertions. This test reads the files that could change that:
//! every Cargo.toml of the workspace, the cargo config, the release scripts, and the gate in quarter-kit.
//! It lives here and not in quarter-kit, so it runs without building GPUI.

use std::fs;
use std::path::{Path, PathBuf};

const GATE: &str = r#"#[cfg(all(feature = "account-try", debug_assertions))]"#;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(p: &Path) -> String {
    fs::read_to_string(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

/// The root Cargo.toml and the one of every package in crates/, apps/ and spikes/.
fn manifests() -> Vec<PathBuf> {
    let r = root();
    let mut all = vec![r.join("Cargo.toml")];
    for group in ["crates", "apps", "spikes", "services"] {
        let Ok(dir) = fs::read_dir(r.join(group)) else { continue };
        for e in dir.flatten() {
            let m = e.path().join("Cargo.toml");
            if m.is_file() {
                all.push(m);
            }
        }
    }
    all.sort();
    assert!(all.len() > 20, "too few manifests found: {}", all.len());
    all
}

/// The lines of a TOML file, each with the header of its table. Lines in a dev-dependencies table are left out:
/// cargo build --release builds no dev-dependency, so a feature turned on there reaches no shipped app.
fn shipped_lines(toml: &str) -> Vec<(String, String)> {
    let mut table = String::new();
    let mut out = Vec::new();
    for l in toml.lines() {
        let t = l.trim();
        if t.starts_with('[') {
            table = t.to_string();
            continue;
        }
        if t.starts_with('#') || table.contains("dev-dependencies") {
            continue;
        }
        out.push((table.clone(), t.to_string()));
    }
    out
}

/// No manifest turns the feature on outside dev-dependencies. quarter-kit only declares it, empty and off.
#[test]
fn no_manifest_turns_the_try_key_on() {
    let kit = root().join("crates/kit/Cargo.toml");
    let mut declared = 0;
    for m in manifests() {
        for (table, line) in shipped_lines(&read(&m)) {
            if !line.contains("account-try") {
                continue;
            }
            if m == kit && table == "[features]" && line == "account-try = []" {
                declared += 1;
                continue;
            }
            panic!("{} turns the key for trying on, in {table}: {line}", m.display());
        }
    }
    assert_eq!(declared, 1, "quarter-kit declares the feature account-try once, as account-try = []");
    let kit_toml = read(&kit);
    for (table, line) in shipped_lines(&kit_toml) {
        assert!(!(table == "[features]" && line.starts_with("default")), "quarter-kit has default features: {line}");
    }
}

/// No release script passes the feature, or all features, to cargo.
#[test]
fn no_release_script_turns_the_try_key_on() {
    let dir = root().join("tools/release");
    let mut seen = 0;
    for e in fs::read_dir(&dir).unwrap().flatten() {
        let p = e.path();
        if !p.is_file() {
            continue;
        }
        let Ok(text) = fs::read_to_string(&p) else { continue };
        seen += 1;
        for bad in ["account-try", "--all-features", "QUARTER_ACCOUNT_TRY", "DEBUG_ASSERTIONS", "debug-assertions"] {
            assert!(!text.contains(bad), "{} has {bad}", p.display());
        }
    }
    assert!(seen > 3, "too few release scripts found: {seen}");
}

/// The gate is debug_assertions too. Nothing may turn debug assertions on in a release build: no [profile.release]
/// table (or one per package), no profile that inherits from release, and no flag in the cargo config.
#[test]
fn the_release_profile_keeps_debug_assertions_off() {
    for m in manifests().into_iter().chain([root().join(".cargo/config.toml")]) {
        let Ok(text) = fs::read_to_string(&m) else { continue };
        for (table, line) in shipped_lines(&text) {
            if table.starts_with("[profile") {
                assert!(!line.starts_with("debug-assertions"), "{} sets {line} in {table}", m.display());
                assert!(!line.starts_with("inherits"), "{} makes a profile from another in {table}: {line}", m.display());
            }
            for bad in ["debug-assertions", "debug_assertions", "account-try"] {
                assert!(!(line.contains("flags") && line.contains(bad)), "{} passes {bad} in {table}: {line}", m.display());
            }
        }
    }
}

/// quarter-kit reads QUARTER_ACCOUNT_TRY in one place only, and that place stands behind the gate. No other Rust
/// file of the workspace reads it.
#[test]
fn only_the_gated_function_reads_the_try_key() {
    let account = read(&root().join("crates/kit/src/account.rs"));
    let lines: Vec<&str> = account.lines().collect();
    let reads: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.contains(r#"env::var("QUARTER_ACCOUNT_TRY")"#)).map(|(i, _)| i).collect();
    assert_eq!(reads.len(), 1, "quarter-kit reads QUARTER_ACCOUNT_TRY in {} places", reads.len());
    let i = reads[0];
    assert!(i >= 2 && lines[i - 1].trim_start().starts_with("fn try_text()") && lines[i - 2].trim() == GATE, "the read of QUARTER_ACCOUNT_TRY in quarter-kit is not behind {GATE}");
    let mut stack = vec![root().join("crates"), root().join("apps")];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if p.file_name().is_some_and(|n| n != "target" && n != "node_modules") {
                    stack.push(p);
                }
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("crates/kit/src/account.rs") && !p.ends_with("crates/account/tests/try_key_gate.rs") {
                let text = fs::read_to_string(&p).unwrap_or_default();
                assert!(!text.contains(r#"var("QUARTER_ACCOUNT_TRY")"#) && !text.contains(r#"var_os("QUARTER_ACCOUNT_TRY")"#), "{} reads QUARTER_ACCOUNT_TRY", p.display());
            }
        }
    }
}
