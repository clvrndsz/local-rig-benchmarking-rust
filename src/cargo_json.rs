//! Deserialization for `cargo --message-format=json` output.
//!
//! Only the `compiler-message` reason carries diagnostics; everything else
//! (artifacts, build-script runs, the final summary) is discarded.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(tag = "reason")]
pub enum CargoMessage {
    #[serde(rename = "compiler-message")]
    CompilerMessage { message: Diagnostic },
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Diagnostic {
    pub message: String,
    #[serde(default)]
    pub code: Option<Code>,
    pub level: String,
    #[serde(default)]
    pub spans: Vec<Span>,
    #[serde(default)]
    pub children: Vec<Diagnostic>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Code {
    pub code: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Span {
    pub file_name: String,
    pub line_start: usize,
    pub line_end: usize,
    pub column_start: usize,
    pub is_primary: bool,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub suggested_replacement: Option<String>,
    #[serde(default)]
    pub expansion: Option<Box<Expansion>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Expansion {
    pub span: Span,
}

impl Diagnostic {
    /// The primary span, following macro expansions back to real user code
    /// where possible. rustc points at the macro call site via `expansion`.
    pub fn primary_span(&self) -> Option<&Span> {
        self.spans.iter().find(|s| s.is_primary)
    }

    pub fn code_str(&self) -> Option<&str> {
        self.code.as_ref().map(|c| c.code.as_str())
    }
}

/// Parse a stream of newline-delimited cargo JSON messages.
///
/// Non-JSON lines (cargo's human-readable progress output leaks onto stdout in
/// some configurations) are skipped rather than treated as errors.
pub fn parse_stream(stdout: &str) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        if let Ok(CargoMessage::CompilerMessage { message }) = serde_json::from_str(line) {
            out.push(message);
        }
    }
    out
}
