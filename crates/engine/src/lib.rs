//! The shared engine for every Quarter app.
//!
//! One trait, [`Engine`], with the three capabilities: Compare, Checkpoints and Runs.
//! Every app (Voltage, Pilot, Statics, Kernel, Entropy) calls the engine only through it.
//!
//! During the move to Rust the engine is the Python `quarter` CLI, run as a sidecar
//! process that prints one JSON report per line on stdout ([`SidecarEngine`]).
//! Each reader then moves to Rust behind the same trait, one format at a time.

pub mod exit;
pub mod git;
pub mod place;
pub mod reach;
pub mod report;
pub mod sidecar;

pub use exit::ExitCode;
pub use report::{Report, ReportError, SchemaChanges};
pub use sidecar::{SidecarCommand, SidecarEngine};

use std::fmt;

/// What to compare: two versions of one thing, matched by key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompareRequest {
    pub a: String,
    pub b: String,
    pub key: Vec<String>,
    /// Asks for the values of the changed cells. The JSON of `quarter diff` has
    /// them always and the program has no flag for it, so none is passed on.
    pub show_values: bool,
}

/// Save the state of a path (file, folder or database) so it can be put back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRequest {
    pub target: String,
    pub label: Option<String>,
}

/// Compare two recorded runs and say which inputs changed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunsCompareRequest {
    pub run_a: String,
    pub run_b: String,
}

/// An engine call that gave no report.
#[derive(Debug)]
pub enum EngineError {
    /// The sidecar could not start or stopped early.
    Spawn(String),
    /// The output was not one JSON report.
    Parse(String),
    /// This capability is not in this engine yet.
    NotYet(&'static str),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::Spawn(m) => write!(f, "engine did not run: {m}"),
            EngineError::Parse(m) => write!(f, "engine output was not a report: {m}"),
            EngineError::NotYet(what) => write!(f, "{what} is not in this engine yet"),
        }
    }
}

impl std::error::Error for EngineError {}

/// The one way an app talks to the engine.
pub trait Engine {
    fn compare(&self, req: &CompareRequest) -> Result<Report, EngineError>;
    fn checkpoint(&self, req: &CheckpointRequest) -> Result<Report, EngineError>;
    fn runs_compare(&self, req: &RunsCompareRequest) -> Result<Report, EngineError>;
}
pub mod process;
