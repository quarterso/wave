//! The launcher under an app's name starts the app's program with its word in front, passes everything on both ways,
//! and ends with the app's exit code. The app here is a small script: the real ones are tried on Windows.
#![cfg(unix)]

use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};

/// The tests take turns. Each one copies a program and starts it, and a process that the other test starts in that moment
/// holds the copy open for writing for an instant: Linux then refuses to start it ("Text file busy").
fn turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    TURN.lock().unwrap_or_else(|e| e.into_inner())
}

fn tree(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("quarter-launch-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Entropy/cli")).unwrap();
    std::fs::copy(env!("CARGO_BIN_EXE_quarter-launch"), root.join("Entropy/cli/entropy")).unwrap();
    root
}

#[test]
fn words_input_output_and_the_exit_code_all_pass() {
    let _turn = turn();
    let root = tree("pass");
    let app = root.join("Entropy/Entropy");
    std::fs::write(&app, "#!/bin/sh\necho \"got: $*\"\nread line\necho \"read: $line\"\necho \"to the other one\" >&2\nexit 7\n").unwrap();
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut c = Command::new(root.join("Entropy/cli/entropy")).args(["check", "my file.csv", "--json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    c.stdin.take().unwrap().write_all(b"typed\n").unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "got: --cli check my file.csv --json\nread: typed\n");
    assert_eq!(String::from_utf8_lossy(&o.stderr), "to the other one\n");
    assert_eq!(o.status.code(), Some(7));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn without_its_app_it_says_so_and_starts_nothing() {
    let _turn = turn();
    let root = tree("alone");
    let o = Command::new(root.join("Entropy/cli/entropy")).arg("check").stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("Entropy is not beside this program"), "{}", String::from_utf8_lossy(&o.stderr));
    // Under a name it does not know, it starts nothing either.
    let other = root.join("Entropy/cli/voltage");
    std::fs::copy(env!("CARGO_BIN_EXE_quarter-launch"), &other).unwrap();
    let o = Command::new(&other).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&o.stderr).contains("does not know an app by this name"));
    let _ = std::fs::remove_dir_all(&root);
}
