//! The Python engine as a sidecar: run `quarter ... --format json`, read one JSON line.
//!
//! Stub. It builds the command and parses the line. Running it is a plain
//! `std::process::Command`; the app ships a relocatable Python for this later.

use std::process::Command;

use crate::{
    CheckpointRequest, CompareRequest, Engine, EngineError, Report, RunsCompareRequest,
};

/// A command line, kept as data so it can be tested without running anything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidecarCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl SidecarCommand {
    pub fn to_command(&self) -> Command {
        let mut c = Command::new(&self.program);
        c.args(&self.args);
        c
    }
}

#[derive(Debug, Clone)]
pub struct SidecarEngine {
    /// The `quarter` executable (from quarter-cli). Defaults to `quarter` on PATH.
    pub program: String,
}

impl Default for SidecarEngine {
    fn default() -> Self {
        SidecarEngine { program: "quarter".to_string() }
    }
}

impl SidecarEngine {
    pub fn compare_command(&self, req: &CompareRequest) -> SidecarCommand {
        SidecarCommand { program: self.program.clone(), args: crate::process::compare_args(req) }
    }

    /// Parse the first non-empty line of stdout as one report.
    pub fn parse_output(stdout: &str) -> Result<Report, EngineError> {
        let line = stdout
            .lines()
            .find(|l| !l.trim().is_empty())
            .ok_or_else(|| EngineError::Parse("no output".to_string()))?;
        Report::from_json_line(line).map_err(|e| EngineError::Parse(e.to_string()))
    }

    fn run(&self, cmd: &SidecarCommand) -> Result<Report, EngineError> {
        let out = cmd
            .to_command()
            .output()
            .map_err(|e| EngineError::Spawn(e.to_string()))?;
        Self::parse_output(&String::from_utf8_lossy(&out.stdout))
    }
}

impl Engine for SidecarEngine {
    fn compare(&self, req: &CompareRequest) -> Result<Report, EngineError> {
        self.run(&self.compare_command(req))
    }

    fn checkpoint(&self, _req: &CheckpointRequest) -> Result<Report, EngineError> {
        // quarter undo / quarter-db checkpoint: not wired yet.
        Err(EngineError::NotYet("checkpoint"))
    }

    fn runs_compare(&self, _req: &RunsCompareRequest) -> Result<Report, EngineError> {
        // `quarter runs compare A B` is Runs slice 1; not in the CLI yet.
        Err(EngineError::NotYet("runs compare"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExitCode;

    const CHANGED: &str = r#"{"a": "old.csv", "b": "new.csv", "key": ["id"], "added": [{"key": [4]}], "removed": [], "changed": [{"key": [2], "column": "qty"}], "possible_rekey": [], "schema": {"renamed": [], "added_columns": [], "removed_columns": [], "type_changed": []}, "error": null}"#;
    const REFUSED: &str = r#"{"a": "old.csv", "b": "new.csv", "key": ["id"], "added": [], "removed": [], "changed": [], "possible_rekey": [], "schema": {"renamed": [], "added_columns": [], "removed_columns": [], "type_changed": []}, "error": {"kind": "duplicate_key", "side": "a", "key": [7], "message": "key [7] appears 2 times in file a"}}"#;

    fn req() -> CompareRequest {
        CompareRequest {
            a: "old.csv".into(),
            b: "new.csv".into(),
            key: vec!["id".into(), "region".into()],
            show_values: false,
        }
    }

    #[test]
    fn builds_the_diff_command() {
        let cmd = SidecarEngine::default().compare_command(&req());
        assert_eq!(cmd.program, "quarter");
        assert_eq!(
            cmd.args,
            ["diff", "old.csv", "new.csv", "--key", "id,region", "--format", "json"]
        );
    }

    #[test]
    fn a_wish_for_values_adds_no_word_that_quarter_diff_refuses() {
        let mut r = req();
        r.show_values = true;
        assert_eq!(SidecarEngine::default().compare_command(&r), SidecarEngine::default().compare_command(&req()));
    }

    #[test]
    fn parses_a_canned_changed_line() {
        let r = SidecarEngine::parse_output(&format!("\n{CHANGED}\n")).unwrap();
        assert_eq!(r.key, ["id"]);
        assert_eq!(r.exit_code(), ExitCode::Different);
        assert_eq!(r.verdict(), "differs: 1 added, 0 removed, 1 changed");
    }

    #[test]
    fn parses_a_refused_line() {
        let r = SidecarEngine::parse_output(REFUSED).unwrap();
        assert_eq!(r.error.as_ref().unwrap().kind, "duplicate_key");
        assert_eq!(r.exit_code(), ExitCode::Error);
        assert!(r.verdict().starts_with("refused: key [7]"));
    }

    #[test]
    fn empty_output_is_a_parse_error() {
        assert!(matches!(SidecarEngine::parse_output("  \n"), Err(EngineError::Parse(_))));
        assert!(matches!(SidecarEngine::parse_output("not json"), Err(EngineError::Parse(_))));
    }

    #[test]
    fn same_files_are_fine() {
        let r = Report::from_json_line(r#"{"a":"x","b":"y","key":["id"],"error":null}"#).unwrap();
        assert_eq!(r.exit_code(), ExitCode::Fine);
        assert_eq!(r.verdict(), "same");
    }
}
