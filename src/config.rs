//! Per-project gate configuration (`rust-gate.toml`).
//!
//! Real crates need per-project quirks: embassy wants a pinned toolchain in the
//! environment and a subdirectory manifest, rusqlite needs `--features
//! bundled`, candle needs a test filter so ~70 unrelated failures don't drown
//! the two you care about.

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use serde::Deserialize;

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub gate: GateConfig,
    #[serde(default)]
    pub policy: PolicyConfig,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct GateConfig {
    /// Manifest to run against, relative to the config file.
    pub manifest_path: Option<String>,
    pub timeout_secs: u64,
    /// Per-gate timeout override; tests are the ones that hang.
    pub test_timeout_secs: Option<u64>,
    pub features: Vec<String>,
    /// Cargo target selection for check/clippy. Defaults to `--all-targets`,
    /// which is usually right but drags in benches — and a bench that needs
    /// `#![feature(test)]` fails the gate on stable even when the library is
    /// perfect. Set e.g. ["--lib", "--tests"] to override.
    pub target_args: Vec<String>,
    pub all_features: bool,
    pub no_default_features: bool,
    pub workspace: bool,
    /// Positional filter passed to `cargo test`.
    pub test_filter: Option<String>,
    pub test_args: Vec<String>,
    pub clippy_args: Vec<String>,
    pub offline: bool,
    pub locked: bool,
    /// Restrict reported diagnostics to these path prefixes.
    pub scope: Vec<String>,
    pub env: BTreeMap<String, String>,
}

impl Default for GateConfig {
    fn default() -> Self {
        Self {
            manifest_path: None,
            timeout_secs: 300,
            test_timeout_secs: Some(120),
            features: Vec::new(),
            target_args: Vec::new(),
            all_features: false,
            no_default_features: false,
            workspace: false,
            test_filter: None,
            test_args: Vec::new(),
            clippy_args: Vec::new(),
            offline: false,
            locked: false,
            scope: Vec::new(),
            env: BTreeMap::new(),
        }
    }
}

impl GateConfig {
    pub fn timeout(&self) -> Duration {
        Duration::from_secs(self.timeout_secs)
    }

    pub fn test_timeout(&self) -> Duration {
        Duration::from_secs(self.test_timeout_secs.unwrap_or(self.timeout_secs))
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct PolicyConfig {
    /// Crates the model is permitted to depend on. Empty disables the check.
    pub allowed_dependencies: Vec<String>,
    /// Macros/attributes that indicate an unfinished implementation.
    pub forbid_patterns: Vec<String>,
    pub forbid_unsafe: bool,
    /// Files the policy scan walks, relative to the workspace root.
    pub scan_paths: Vec<String>,
}

impl Default for PolicyConfig {
    fn default() -> Self {
        Self {
            allowed_dependencies: Vec::new(),
            forbid_patterns: vec!["todo!".into(), "unimplemented!".into(), "#[ignore]".into()],
            forbid_unsafe: false,
            scan_paths: vec!["src".into()],
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading config {}", path.display()))?;
        toml::from_str(&text).with_context(|| format!("parsing config {}", path.display()))
    }
}
