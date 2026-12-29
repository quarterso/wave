//! Puts the short commit of the build into the program, so `wave --version` says which build it is.
//! It comes from QUARTER_COMMIT when the build sets that, else from Git, else it is "unknown".

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/wavefront.ico");
    println!("cargo:rerun-if-env-changed=QUARTER_COMMIT");
    let given = std::env::var("QUARTER_COMMIT").ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let commit = given.unwrap_or_else(|| {
        Command::new("git")
            .args(["rev-parse", "--short=7", "HEAD"])
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".into())
    });
    let commit: String = commit.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(20).collect();
    println!("cargo:rustc-env=WAVEFRONT_COMMIT={}", if commit.is_empty() { "unknown" } else { &commit });
    // Windows only: the program's icon, the same way the other apps carry theirs.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/wavefront.ico").set("ProductName", "Wave").set("FileDescription", "Wave").set("CompanyName", "Quarter");
        if std::env::consts::OS != "windows" {
            r.set_windres_path("x86_64-w64-mingw32-windres").set_ar_path("x86_64-w64-mingw32-ar");
        }
        r.compile().expect("the Windows resources compile");
    }
}
