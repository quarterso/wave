//! What the tests of round 2 share: files in a folder of their own, and the real program.
#![allow(dead_code)]

use std::path::PathBuf;
use std::process::Command;

pub struct Run {
    pub code: i32,
    pub out: String,
    pub err: String,
}

impl Run {
    /// The line of the output that holds this text.
    pub fn line(&self, what: &str) -> &str {
        self.out.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no line with {what:?} in:\n{}{}", self.out, self.err))
    }
}

pub struct Dir(pub PathBuf);
impl Dir {
    pub fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("wavefront-two-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    pub fn file(&self, name: &str, text: &str) -> String {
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

pub fn wavefront(args: &[&str]) -> Run {
    let o = Command::new(env!("CARGO_BIN_EXE_wavefront")).args(args).output().expect("run wavefront");
    Run { code: o.status.code().expect("exit code"), out: String::from_utf8_lossy(&o.stdout).into_owned(), err: String::from_utf8_lossy(&o.stderr).into_owned() }
}

pub fn example(name: &str) -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("example").join(name).to_string_lossy().into_owned()
}

/// Writes the two files and runs `wave check` on them.
pub fn check(name: &str, spec: &str, rows: &str, more: &[&str]) -> Run {
    let d = Dir::new(name);
    let (s, m) = (d.file("spec.csv", spec), d.file("measured.csv", &format!("quantity,frequency,field,value,unit\n{rows}")));
    let mut args = vec!["check", s.as_str(), m.as_str()];
    args.extend_from_slice(more);
    wavefront(&args)
}

/// One requirement: its result line, after a look at the exit code that goes with its word.
pub fn one(name: &str, spec: &str, rows: &str) -> String {
    let r = check(name, &format!("{spec}\n"), rows, &[]);
    assert!(r.code != 2, "{spec} was refused: {}", r.err);
    let l = r.out.lines().find(|l| l.starts_with("PASS ") || l.starts_with("FAIL ") || l.starts_with("Not checked ")).unwrap_or_else(|| panic!("no result in:\n{}", r.out)).to_string();
    let want = if l.starts_with("PASS") { 0 } else if l.starts_with("FAIL") { 3 } else { 5 };
    assert_eq!(r.code, want, "{l}");
    l
}

/// A spec line that is refused with exit code 2: the message.
pub fn refused(name: &str, spec: &str) -> String {
    let r = check(name, &format!("{spec}\n"), "eye relief,,,12,mm\n", &[]);
    assert!(r.code == 2 && r.out.is_empty(), "{spec} should be refused: {} {}", r.code, r.out);
    assert!(r.err.contains("line 1"), "{}", r.err);
    r.err
}
