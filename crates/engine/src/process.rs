//! A real child-process runner for the `quarter` CLI (quarter-cli).
//!
//! [`crate::SidecarEngine`] builds the command and parses canned output. This module
//! runs it: it spawns `quarter` (or `QUARTER_BIN`, or a path you give), closes stdin,
//! reads stdout and stderr on their own threads so a full pipe never blocks the child,
//! kills it after a timeout, maps the exit status to [`ExitCode`] and parses stdout
//! into a [`Report`] (and a raw [`serde_json::Value`] for fields `Report` does not have).
//!
//! The CLI prints `--format json` as one indented JSON document, not one line,
//! so stdout is parsed whole. (`--json FILE` is a different flag: it writes a copy
//! of the report to FILE. It is not used here.)

use std::ffi::OsStr;
use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::{
    CheckpointRequest, CompareRequest, Engine, EngineError, ExitCode, Report, RunsCompareRequest,
};

/// The env var that names the `quarter` executable.
pub const QUARTER_BIN_ENV: &str = "QUARTER_BIN";

/// How long one call may run before it is killed.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(120);

/// How often the runner checks whether the child has stopped.
const POLL: Duration = Duration::from_millis(20);

/// The `quarter` executable to run: an explicit path, else `QUARTER_BIN`, else `quarter` on PATH.
pub fn resolve_program(explicit: Option<&str>) -> String {
    if let Some(p) = explicit {
        return p.to_string();
    }
    match std::env::var(QUARTER_BIN_ENV) {
        Ok(p) if !p.trim().is_empty() => p,
        _ => "quarter".to_string(),
    }
}

/// The arguments for one compare: `diff A B [--key K] --format json`. `quarter diff` has no `--values` and refuses it. Its JSON has the
/// values of the changed cells in any case, so `show_values` asks for what is there already.
pub fn compare_args(req: &CompareRequest) -> Vec<String> {
    let mut args = vec!["diff".to_string(), req.a.clone(), req.b.clone()];
    if !req.key.is_empty() {
        args.push("--key".to_string());
        args.push(req.key.join(","));
    }
    args.push("--format".to_string());
    args.push("json".to_string());
    args
}

/// Why a run gave no usable result.
#[derive(Debug)]
pub enum ProcessError {
    /// The program is not there (not installed, or `QUARTER_BIN` is wrong).
    NotFound(String),
    /// There are programs of that name, and none is quarter-cli. They are named.
    Another(String),
    /// It could not start for another reason, or a pipe failed.
    Spawn(String),
    /// It ran past the timeout and was killed.
    TimedOut(Duration),
    /// It stopped with a status that is not one of the six codes (a signal, 127, ...).
    UnknownExit { status: String, stderr: String },
    /// Stdout was not one JSON report.
    Parse { message: String, stderr: String },
}

impl fmt::Display for ProcessError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProcessError::NotFound(p) => write!(f, "{p} was not found (install quarter-cli or set {QUARTER_BIN_ENV})"),
            ProcessError::Another(p) => write!(f, "{p} is called quarter but is another program, not quarter-cli. Set {QUARTER_BIN_ENV} to the quarter of quarter-cli"),
            ProcessError::Spawn(m) => write!(f, "could not run the engine: {m}"),
            ProcessError::TimedOut(d) => write!(f, "the engine ran past {}s and was stopped", d.as_secs_f64()),
            ProcessError::UnknownExit { status, stderr } => {
                write!(f, "the engine stopped with {status}")?;
                if !stderr.trim().is_empty() {
                    write!(f, ": {}", stderr.trim())?;
                }
                Ok(())
            }
            ProcessError::Parse { message, stderr } => {
                write!(f, "the engine output was not a report: {message}")?;
                if !stderr.trim().is_empty() {
                    write!(f, " (stderr: {})", stderr.trim())?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ProcessError {}

impl From<ProcessError> for EngineError {
    fn from(e: ProcessError) -> Self {
        match e {
            ProcessError::Parse { .. } => EngineError::Parse(e.to_string()),
            other => EngineError::Spawn(other.to_string()),
        }
    }
}

/// What one finished run gave back, before any parsing.
#[derive(Debug, Clone)]
pub struct RawOutput {
    pub exit: ExitCode,
    pub stdout: String,
    pub stderr: String,
    pub elapsed: Duration,
}

/// One compare that produced a report.
#[derive(Debug, Clone)]
pub struct CompareOutcome {
    /// The exit code the CLI gave.
    pub exit: ExitCode,
    /// The report, typed.
    pub report: Report,
    /// The same report as raw JSON, with every field the CLI printed
    /// (`changed_count`, `unchanged_count`, `changed_truncated`, ...).
    pub json: Value,
    /// What the CLI wrote to stderr (a guessed key, a warning).
    pub stderr: String,
}

impl CompareOutcome {
    /// True when the CLI's exit code is the one its report implies.
    pub fn exit_matches_report(&self) -> bool {
        self.exit == self.report.exit_code()
    }
}

/// Runs the `quarter` CLI as a child process.
#[derive(Debug, Clone)]
pub struct ProcessRunner {
    pub program: String,
    pub timeout: Duration,
    /// Working folder for the child. None keeps the caller's.
    pub cwd: Option<PathBuf>,
}

impl Default for ProcessRunner {
    fn default() -> Self {
        ProcessRunner { program: resolve_program(None), timeout: DEFAULT_TIMEOUT, cwd: None }
    }
}

impl ProcessRunner {
    pub fn new(program: impl Into<String>) -> Self {
        ProcessRunner { program: program.into(), ..ProcessRunner::default() }
    }

    pub fn with_timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    /// Run the program with `args`. A status of 0 to 5 is a result (including 2, an
    /// error the CLI reported); anything else is a [`ProcessError`].
    pub fn run(&self, args: &[String]) -> Result<RawOutput, ProcessError> {
        let start = Instant::now();
        let mut cmd = Command::new(&self.program);
        cmd.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        if let Some(dir) = &self.cwd {
            cmd.current_dir(dir);
        }
        // Python's pipes are not UTF-8 on Windows unless asked.
        cmd.env("PYTHONUTF8", "1").env("PYTHONIOENCODING", "utf-8");
        // A program this one starts by a bare name is never looked for in its current folder, which may be a project's
        // (Windows looks there first otherwise; audit A38).
        cmd.env("NoDefaultCurrentDirectoryInExePath", "1");
        #[cfg(windows)]
        {
            // CREATE_NO_WINDOW: a window app must not flash a console for each call.
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let mut child = cmd.spawn().map_err(|e| match e.kind() {
            std::io::ErrorKind::NotFound => ProcessError::NotFound(self.program.clone()),
            _ => ProcessError::Spawn(format!("{}: {e}", self.program)),
        })?;

        let out_reader = drain(child.stdout.take());
        let err_reader = drain(child.stderr.take());

        let status = match wait_until(&mut child, start + self.timeout) {
            Ok(Some(s)) => s,
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                // Not joined: a grandchild could still hold the pipes open.
                drop(out_reader);
                drop(err_reader);
                return Err(ProcessError::TimedOut(self.timeout));
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(ProcessError::Spawn(format!("waiting for {}: {e}", self.program)));
            }
        };

        // The pipes end only when nothing holds them any more, and a child of the child can. Then what was printed
        // may not be all of it, so there is no result. A child that stopped at the last moment still gets read.
        let until = (start + self.timeout).max(Instant::now() + Duration::from_secs(2));
        let (Some(stdout), Some(stderr)) = (read_until(out_reader, until), read_until(err_reader, until)) else {
            return Err(ProcessError::TimedOut(self.timeout));
        };
        let exit = status
            .code()
            .and_then(ExitCode::from_code)
            .ok_or_else(|| ProcessError::UnknownExit { status: status.to_string(), stderr: stderr.clone() })?;
        Ok(RawOutput { exit, stdout, stderr, elapsed: start.elapsed() })
    }

    /// Run one compare and parse its report.
    pub fn compare(&self, req: &CompareRequest) -> Result<CompareOutcome, ProcessError> {
        let raw = self.run(&compare_args(req))?;
        parse_compare(raw)
    }
}

/// What a program called `quarter` is, by its answer to `--version`.
enum Who {
    /// quarter-cli, with its version.
    Ours(String),
    /// quarter-cli, but it does not work here.
    Broken(String),
    Another,
}

/// quarter-cli answers with one line, `quarter 0.2.0`, and exit code 0 (quarter-cli, `cli.py`, `main`). When it
/// fails before that, Python's words name its package, `quarter_cli`.
fn who(out: &RawOutput) -> Who {
    let version = out.stdout.trim_end().strip_prefix("quarter ").filter(|v| v.starts_with(|c: char| c.is_ascii_digit()) && !v.contains(char::is_whitespace));
    match version {
        Some(v) if out.exit == ExitCode::Fine => Who::Ours(v.to_string()),
        _ if version.is_some() || out.stdout.contains("quarter_cli") || out.stderr.contains("quarter_cli") => {
            Who::Broken(format!("exit {}: {}{}", out.exit.code(), out.stdout, out.stderr))
        }
        _ => Who::Another,
    }
}

/// The programs called `quarter` in the folders of `path`, in the order in which a call by name looks for them. A
/// folder without a whole path is left out: what it means depends on where one stands.
fn every_quarter(path: &OsStr) -> Vec<PathBuf> {
    let can_start = |p: &PathBuf| {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        }
        #[cfg(not(unix))]
        p.is_file()
    };
    std::env::split_paths(path).filter(|d| d.is_absolute()).map(|d| d.join(format!("quarter{}", std::env::consts::EXE_SUFFIX))).filter(can_start).collect()
}

/// quarter-cli and its version. Other programs are called `quarter` too, such as the older Quarter Hub, so each one is
/// asked first: `named`, or the first one on `path` that is ours. One that is ours and does not work is an error, and
/// never passed over.
pub fn find_engine(named: Option<&str>, path: &OsStr) -> Result<(ProcessRunner, String), ProcessError> {
    let some = match named {
        Some(p) => vec![p.to_string()],
        None => every_quarter(path).iter().map(|p| p.to_string_lossy().into_owned()).collect(),
    };
    let mut others = vec![];
    for p in some {
        let r = ProcessRunner::new(p.clone());
        match who(&r.run(&["--version".to_string()])?) {
            Who::Ours(version) => return Ok((r, version)),
            Who::Broken(why) => return Err(ProcessError::Spawn(format!("{p} does not work: {}", why.trim()))),
            Who::Another => others.push(p),
        }
    }
    Err(if others.is_empty() { ProcessError::NotFound("quarter".into()) } else { ProcessError::Another(others.join(", ")) })
}

/// quarter-cli, looked for at the first call and kept once it was found. Named by the person, else by `QUARTER_BIN`,
/// else on PATH.
#[derive(Debug, Default)]
pub struct Found {
    named: Option<String>,
    runner: Mutex<Option<ProcessRunner>>,
}

impl Found {
    pub fn new(named: Option<String>) -> Found {
        Found { named, runner: Mutex::new(None) }
    }

    pub fn runner(&self) -> Result<ProcessRunner, ProcessError> {
        let mut kept = self.runner.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(r) = &*kept {
            return Ok(r.clone());
        }
        let named = self.named.clone().or_else(|| std::env::var(QUARTER_BIN_ENV).ok().filter(|p| !p.trim().is_empty()));
        let (r, _) = find_engine(named.as_deref(), &std::env::var_os("PATH").unwrap_or_default())?;
        Ok(kept.insert(r).clone())
    }
}

/// Parse a finished compare run. Stdout is one JSON document (the CLI indents it).
pub fn parse_compare(raw: RawOutput) -> Result<CompareOutcome, ProcessError> {
    let text = raw.stdout.trim();
    if text.is_empty() {
        let message = format!("no output (exit {})", raw.exit.code());
        return Err(ProcessError::Parse { message, stderr: raw.stderr });
    }
    let json: Value = serde_json::from_str(text)
        .map_err(|e| ProcessError::Parse { message: e.to_string(), stderr: raw.stderr.clone() })?;
    let report: Report = serde_json::from_value(json.clone())
        .map_err(|e| ProcessError::Parse { message: e.to_string(), stderr: raw.stderr.clone() })?;
    Ok(CompareOutcome { exit: raw.exit, report, json, stderr: raw.stderr })
}

/// Read a pipe to the end on its own thread.
fn drain<R: Read + Send + 'static>(pipe: Option<R>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        String::from_utf8_lossy(&buf).into_owned()
    })
}

/// What a reader got, or None when its pipe is still open at `deadline`. The reader is then left to end by itself.
fn read_until(reader: thread::JoinHandle<String>, deadline: Instant) -> Option<String> {
    while !reader.is_finished() {
        if Instant::now() >= deadline {
            return None;
        }
        thread::sleep(POLL);
    }
    Some(reader.join().unwrap_or_default())
}

/// Wait for the child until `deadline`. `Ok(None)` means it is still running.
fn wait_until(child: &mut Child, deadline: Instant) -> std::io::Result<Option<ExitStatus>> {
    loop {
        if let Some(s) = child.try_wait()? {
            return Ok(Some(s));
        }
        let now = Instant::now();
        if now >= deadline {
            return Ok(None);
        }
        thread::sleep(POLL.min(deadline - now));
    }
}

/// The engine, backed by a real `quarter` process.
#[derive(Debug, Clone, Default)]
pub struct ProcessEngine {
    pub runner: ProcessRunner,
}

impl ProcessEngine {
    pub fn new(runner: ProcessRunner) -> Self {
        ProcessEngine { runner }
    }
}

impl Engine for ProcessEngine {
    fn compare(&self, req: &CompareRequest) -> Result<Report, EngineError> {
        let out = self.runner.compare(req)?;
        // Only the report goes on from here. When it does not say what the exit code said (tables of a database,
        // something not checked, a shape from a newer CLI), reading it would give "same" for files that differ.
        if !out.json.is_object() || !out.exit_matches_report() {
            let message = format!("the engine stopped with {} and its report reads as {}, so this version cannot read that report", out.exit.code(), out.report.exit_code().code());
            return Err(EngineError::Parse(message));
        }
        Ok(out.report)
    }

    fn checkpoint(&self, _req: &CheckpointRequest) -> Result<Report, EngineError> {
        Err(EngineError::NotYet("checkpoint"))
    }

    fn runs_compare(&self, _req: &RunsCompareRequest) -> Result<Report, EngineError> {
        Err(EngineError::NotYet("runs compare"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req() -> CompareRequest {
        CompareRequest { a: "old.csv".into(), b: "new.csv".into(), key: vec!["id".into()], show_values: false }
    }

    #[test]
    fn compare_args_ask_for_json_on_stdout() {
        assert_eq!(compare_args(&req()), ["diff", "old.csv", "new.csv", "--key", "id", "--format", "json"]);
    }

    /// `quarter diff` has no `--values` and ends with 2 for it. Its JSON has the values of the changed rows without being asked.
    #[test]
    fn compare_args_ask_for_nothing_that_the_program_refuses() {
        let shown = CompareRequest { show_values: true, ..req() };
        assert_eq!(compare_args(&shown), ["diff", "old.csv", "new.csv", "--key", "id", "--format", "json"]);
    }

    #[test]
    fn explicit_program_wins() {
        assert_eq!(resolve_program(Some("/opt/q/bin/quarter")), "/opt/q/bin/quarter");
    }

    #[test]
    fn a_missing_program_is_not_found() {
        let r = ProcessRunner::new("/nonexistent/quarter-cli-missing").run(&[]);
        assert!(matches!(r, Err(ProcessError::NotFound(_))), "{r:?}");
    }

    #[test]
    fn indented_json_parses_whole() {
        let raw = RawOutput {
            exit: ExitCode::Different,
            stdout: "{\n  \"a\": \"x\",\n  \"b\": \"y\",\n  \"key\": [\"id\"],\n  \"added\": [[4]],\n  \"changed_count\": 0,\n  \"unchanged_count\": 2,\n  \"error\": null\n}\n".into(),
            stderr: String::new(),
            elapsed: Duration::ZERO,
        };
        let o = parse_compare(raw).unwrap();
        assert_eq!(o.report.added.len(), 1);
        assert_eq!(o.json["unchanged_count"], 2);
        assert!(o.exit_matches_report());
    }

    #[test]
    fn empty_stdout_is_a_parse_error() {
        let raw = RawOutput { exit: ExitCode::Error, stdout: "\n".into(), stderr: "usage".into(), elapsed: Duration::ZERO };
        assert!(matches!(parse_compare(raw), Err(ProcessError::Parse { .. })));
    }

    #[cfg(unix)]
    #[test]
    fn exit_codes_map_to_the_table() {
        let r = ProcessRunner::new("sh").run(&["-c".into(), "echo hi; exit 4".into()]).unwrap();
        assert_eq!(r.exit, ExitCode::Plan);
        assert_eq!(r.stdout.trim(), "hi");
        let r = ProcessRunner::new("sh").run(&["-c".into(), "exit 9".into()]);
        assert!(matches!(r, Err(ProcessError::UnknownExit { .. })), "{r:?}");
    }

    #[cfg(unix)]
    #[test]
    fn stdin_is_closed() {
        // `cat` with stdin closed sees end of file at once instead of waiting.
        let r = ProcessRunner::new("cat").with_timeout(Duration::from_secs(5)).run(&[]).unwrap();
        assert_eq!(r.exit, ExitCode::Fine);
        assert!(r.stdout.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn a_slow_child_is_killed_at_the_timeout() {
        let t = Duration::from_millis(200);
        let start = Instant::now();
        let r = ProcessRunner::new("sleep").with_timeout(t).run(&["30".into()]);
        assert!(matches!(r, Err(ProcessError::TimedOut(_))), "{r:?}");
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    /// A stand-in for the CLI: `sh diff A B ...` runs the file named `diff` in the working folder.
    #[cfg(unix)]
    fn stand_in(tag: &str, script: &str) -> (ProcessEngine, PathBuf) {
        let dir = std::env::temp_dir().join(format!("quarter-engine-standin-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("diff"), script).unwrap();
        (ProcessEngine::new(ProcessRunner { cwd: Some(dir.clone()), ..ProcessRunner::new("sh") }), dir)
    }

    /// The trait hands on the report alone, so the report has to say what the exit code said.
    /// For two SQLite files the CLI prints tables, not rows (quarter-cli, `sqlite_diff.py`, `diff_databases`),
    /// and exits 1 when they differ (`cli.py`, `main`). Exit 5 is "something could not be checked" (`exit.rs`).
    #[cfg(unix)]
    #[test]
    fn a_report_that_does_not_say_what_the_exit_code_said_is_never_same() {
        let sqlite = r#"echo '{"a":"a.db","b":"b.db","mode":"sqlite","tables_added":["runs"],"tables_removed":[],"tables":[],"warnings":[],"error":null}'; exit 1"#;
        let unchecked = r#"echo '{"a":"a.csv","b":"b.csv","key":["id"],"added":[],"removed":[],"changed":[],"error":null}'; exit 5"#;
        let no_report = "echo '[]'; exit 0";
        for (tag, script) in [("sqlite", sqlite), ("unchecked", unchecked), ("list", no_report)] {
            let (engine, dir) = stand_in(tag, script);
            let got = engine.compare(&req());
            let _ = std::fs::remove_dir_all(dir);
            assert!(matches!(got, Err(EngineError::Parse(_))), "{tag}: {:?}", got.map(|r| r.verdict()));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_report_that_agrees_with_the_exit_code_goes_through() {
        let (engine, dir) = stand_in("agree", r#"echo '{"a":"a.csv","b":"b.csv","key":["id"],"added":[[4]],"removed":[],"changed":[],"error":null}'; exit 1"#);
        let got = engine.compare(&req());
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(got.unwrap().verdict(), "differs: 1 added, 0 removed, 0 changed");
    }

    /// A program can leave a child of its own behind that keeps the pipes open (a daemon, a server, a watcher).
    /// The call ends when its time is over, not when that child does.
    #[cfg(unix)]
    #[test]
    fn a_child_that_leaves_something_running_does_not_hold_the_call() {
        let start = Instant::now();
        let r = ProcessRunner::new("sh").with_timeout(Duration::from_millis(300)).run(&["-c".into(), "sleep 20 & echo done".into()]);
        let took = start.elapsed();
        assert!(took < Duration::from_secs(10), "waited {took:?} for a pipe that a child of the child held");
        assert!(matches!(r, Err(ProcessError::TimedOut(_))), "{r:?}");
    }
}
