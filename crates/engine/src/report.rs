//! The report shape, as `quarter diff --format json` prints it today
//! (`quarter_diff/core.py`, `diff()`): a, b, key, added, removed, changed,
//! possible_rekey, schema, error. Rows stay raw JSON values for now; the shared
//! report (verdict, counts, not checked) replaces this when the Python side has it.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::ExitCode;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SchemaChanges {
    #[serde(default)]
    pub renamed: Vec<Value>,
    #[serde(default)]
    pub added_columns: Vec<Value>,
    #[serde(default)]
    pub removed_columns: Vec<Value>,
    #[serde(default)]
    pub type_changed: Vec<Value>,
}

/// A refused compare: the lists are empty and this says why.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReportError {
    /// no_key, missing_key, duplicate_key, read_error, timeout, internal_error, ...
    pub kind: String,
    #[serde(default)]
    pub message: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    #[serde(default)]
    pub a: String,
    #[serde(default)]
    pub b: String,
    #[serde(default)]
    pub key: Vec<String>,
    #[serde(default)]
    pub added: Vec<Value>,
    #[serde(default)]
    pub removed: Vec<Value>,
    #[serde(default)]
    pub changed: Vec<Value>,
    /// When the CLI caps the changed list, the full count.
    #[serde(default)]
    pub changed_count: Option<u64>,
    #[serde(default)]
    pub possible_rekey: Vec<Value>,
    #[serde(default)]
    pub schema: SchemaChanges,
    #[serde(default)]
    pub error: Option<ReportError>,
}

impl Report {
    /// Parse one line of the CLI's JSON output.
    pub fn from_json_line(line: &str) -> Result<Report, serde_json::Error> {
        serde_json::from_str(line.trim())
    }

    pub fn changed_total(&self) -> u64 {
        self.changed_count.unwrap_or(self.changed.len() as u64)
    }

    pub fn has_differences(&self) -> bool {
        !self.added.is_empty()
            || !self.removed.is_empty()
            || self.changed_total() > 0
            || !self.schema.renamed.is_empty()
            || !self.schema.added_columns.is_empty()
            || !self.schema.removed_columns.is_empty()
            || !self.schema.type_changed.is_empty()
    }

    /// The exit code the CLI gives for this report: 2 refused, 1 differs, 0 same.
    pub fn exit_code(&self) -> ExitCode {
        if self.error.is_some() {
            ExitCode::Error
        } else if self.has_differences() {
            ExitCode::Different
        } else {
            ExitCode::Fine
        }
    }

    /// The one-line verdict a person, a PR comment, an app and an agent all read.
    pub fn verdict(&self) -> String {
        if let Some(e) = &self.error {
            return format!("refused: {}", if e.message.is_empty() { &e.kind } else { &e.message });
        }
        if !self.has_differences() {
            return "same".to_string();
        }
        format!(
            "differs: {} added, {} removed, {} changed",
            self.added.len(),
            self.removed.len(),
            self.changed_total()
        )
    }
}
