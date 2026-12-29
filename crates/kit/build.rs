//! Puts the short commit of the build into the kit, so the status bar of every app can say which build it is. Nobody
//! types it: it comes from QUARTER_COMMIT when the build sets that, as a build on another computer does, or else from
//! Git. Without either it is "unknown".

use std::process::Command;

fn git(args: &[&str]) -> Option<String> {
    let out = Command::new("git").args(args).output().ok()?;
    let s = String::from_utf8(out.stdout).ok()?.trim().to_string();
    (out.status.success() && !s.is_empty()).then_some(s)
}

fn main() {
    println!("cargo:rerun-if-env-changed=QUARTER_COMMIT");
    let given = std::env::var("QUARTER_COMMIT").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let commit = match given {
        Some(c) => c,
        None => {
            // A new commit changes the file of the branch, not HEAD, so both are watched.
            for f in [git(&["rev-parse", "--git-path", "HEAD"]), git(&["symbolic-ref", "-q", "HEAD"]).and_then(|r| git(&["rev-parse", "--git-path", &r]))].into_iter().flatten() {
                println!("cargo:rerun-if-changed={f}");
            }
            git(&["rev-parse", "--short=7", "HEAD"]).unwrap_or_else(|| "unknown".into())
        }
    };
    // Only letters, digits and dashes reach the program: "59ef129", or "59ef129-dirty" for files with changes beyond it.
    let commit: String = commit.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(20).collect();
    println!("cargo:rustc-env=QUARTER_COMMIT={}", if commit.is_empty() { "unknown" } else { &commit });
}
