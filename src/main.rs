//! rust-gate — compiler-in-the-loop verification for generated Rust.
//!
//! Runs fmt/check/test/clippy/policy against a workspace and reports the result
//! in a form small enough to hand straight back to a model. Exit code 0 means
//! every gate passed, 1 means a gate failed, 2 means the tool itself broke.

mod cargo_json;
mod compact;
mod config;
mod gates;
mod proc;
mod report;
mod testparse;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Parser, ValueEnum};

use config::Config;
use gates::{Detail, GateOutcome, Status};
use report::Format;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Tier {
    /// `cargo check` only — the repair-loop inner gate.
    Fast,
    /// Everything: policy, fmt, check, test, clippy.
    Full,
}

#[derive(Parser, Debug)]
#[command(
    name = "rust-gate",
    version,
    about = "Compiler-in-the-loop verification gate for generated Rust"
)]
struct Cli {
    /// Path to Cargo.toml. Defaults to the nearest one at or above the cwd.
    #[arg(long, value_name = "PATH")]
    manifest_path: Option<PathBuf>,

    #[arg(long, value_enum, default_value_t = Tier::Fast)]
    tier: Tier,

    #[arg(long, value_enum, default_value_t = Format::Model)]
    format: Format,

    /// Cap on diagnostics rendered. The rest are counted, not printed.
    #[arg(long, default_value_t = 10)]
    max_diagnostics: usize,

    /// Source lines of context on each side of a diagnostic's primary span.
    #[arg(long, default_value_t = 3)]
    context_lines: usize,

    #[arg(long, default_value_t = 5)]
    max_failures: usize,

    /// Explicit rust-gate.toml. Otherwise discovered by walking up from the cwd.
    #[arg(long, value_name = "PATH")]
    config: Option<PathBuf>,

    /// Suppress diagnostics recorded in this baseline file. Essential when
    /// gating edits inside a large upstream crate you did not write.
    #[arg(long, value_name = "PATH")]
    baseline: Option<PathBuf>,

    /// Record every current diagnostic to PATH and exit, instead of gating.
    #[arg(long, value_name = "PATH")]
    write_baseline: Option<PathBuf>,

    /// Wall-clock limit per gate, in seconds. Overrides the config file.
    #[arg(long, value_name = "SECS")]
    timeout: Option<u64>,

    #[arg(long)]
    offline: bool,

    #[arg(long)]
    locked: bool,

    #[arg(long)]
    no_fmt: bool,

    #[arg(long)]
    no_test: bool,

    #[arg(long)]
    no_clippy: bool,

    #[arg(long)]
    no_policy: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct BaselineFile {
    version: u32,
    keys: Vec<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(true) => ExitCode::from(0),
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("rust-gate: {e:#}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<bool> {
    let cwd = std::env::current_dir().context("resolving current directory")?;

    let (mut cfg, config_dir) = load_config(&cli, &cwd)?;

    // CLI flags win over the config file.
    if let Some(t) = cli.timeout {
        cfg.gate.timeout_secs = t;
        cfg.gate.test_timeout_secs = Some(t);
    }
    cfg.gate.offline |= cli.offline;
    cfg.gate.locked |= cli.locked;

    let manifest = resolve_manifest(&cli, &cfg, config_dir.as_deref(), &cwd)?;
    let ws = gates::load_workspace(&manifest, &cfg)?;

    if let Some(path) = &cli.write_baseline {
        let count = write_baseline(&ws, &cfg, path)?;
        eprintln!(
            "rust-gate: wrote {count} baseline entries to {}",
            path.display()
        );
        return Ok(true);
    }

    let baseline = load_baseline(cli.baseline.as_deref())?;

    let outcomes = run_gates(&cli, &cfg, &ws, &baseline);
    let passed = report::all_passed(&outcomes);
    print!("{}", report::render(&outcomes, cli.format));
    Ok(passed)
}

fn run_gates(
    cli: &Cli,
    cfg: &Config,
    ws: &gates::Workspace,
    baseline: &[String],
) -> Vec<GateOutcome> {
    let full = cli.tier == Tier::Full;
    let mut outcomes = Vec::new();

    if full && !cli.no_policy {
        outcomes.push(gates::run_policy(ws, cfg));
    }
    if full && !cli.no_fmt {
        outcomes.push(gates::run_fmt(ws, cfg, baseline));
    }

    let check = gates::run_check(ws, cfg, baseline, cli.context_lines, cli.max_diagnostics);
    let check_ok = check.status == Status::Passed;
    outcomes.push(check);

    if full {
        // Tests and clippy both need a compiling crate. Running them after a
        // failed check just replays the same errors in a noisier form.
        if !check_ok {
            if !cli.no_test {
                outcomes.push(skipped("test", "check failed"));
            }
            if !cli.no_clippy {
                outcomes.push(skipped("clippy", "check failed"));
            }
        } else {
            if !cli.no_test {
                outcomes.push(gates::run_test(ws, cfg, cli.max_failures));
            }
            if !cli.no_clippy {
                outcomes.push(gates::run_clippy(
                    ws,
                    cfg,
                    baseline,
                    cli.context_lines,
                    cli.max_diagnostics,
                ));
            }
        }
    }

    outcomes
}

fn skipped(name: &'static str, why: &str) -> GateOutcome {
    GateOutcome {
        name,
        status: Status::Skipped,
        duration_ms: 0,
        detail: Detail::Error {
            message: format!("skipped: {why}"),
        },
    }
}

fn load_config(cli: &Cli, cwd: &Path) -> Result<(Config, Option<PathBuf>)> {
    if let Some(path) = &cli.config {
        let cfg = Config::load(path)?;
        return Ok((cfg, path.parent().map(Path::to_path_buf)));
    }
    for dir in cwd.ancestors() {
        let candidate = dir.join("rust-gate.toml");
        if candidate.is_file() {
            return Ok((Config::load(&candidate)?, Some(dir.to_path_buf())));
        }
    }
    Ok((Config::default(), None))
}

fn resolve_manifest(
    cli: &Cli,
    cfg: &Config,
    config_dir: Option<&Path>,
    cwd: &Path,
) -> Result<PathBuf> {
    if let Some(p) = &cli.manifest_path {
        return Ok(p.clone());
    }
    if let (Some(rel), Some(dir)) = (&cfg.gate.manifest_path, config_dir) {
        return Ok(dir.join(rel));
    }
    for dir in cwd.ancestors() {
        let candidate = dir.join("Cargo.toml");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    anyhow::bail!("no Cargo.toml found at or above {}", cwd.display())
}

fn load_baseline(path: Option<&Path>) -> Result<Vec<String>> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    if !path.is_file() {
        // A missing baseline is not an error — it just means nothing is
        // suppressed yet, which is the correct behaviour on a fresh project.
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading baseline {}", path.display()))?;
    let file: BaselineFile = serde_json::from_str(&text)
        .with_context(|| format!("parsing baseline {}", path.display()))?;
    Ok(file.keys)
}

/// Records every diagnostic currently produced, with no scope filter and no
/// cap, so that a later run reports only what the model newly introduced.
fn write_baseline(ws: &gates::Workspace, cfg: &Config, path: &Path) -> Result<usize> {
    let mut wide = cfg.clone();
    wide.gate.scope.clear();

    let mut keys = Vec::new();
    for outcome in [
        gates::run_check(ws, &wide, &[], 0, usize::MAX),
        gates::run_clippy(ws, &wide, &[], 0, usize::MAX),
    ] {
        if let Detail::Diagnostics(c) = outcome.detail {
            keys.extend(c.diagnostics.into_iter().map(|d| d.baseline_key));
        }
    }
    // Files that do not satisfy rustfmt before anything has been edited.
    if let Detail::Fmt { files } = gates::run_fmt(ws, &wide, &[]).detail {
        keys.extend(files.into_iter().map(|f| format!("fmt:{f}")));
    }
    keys.sort();
    keys.dedup();

    let file = BaselineFile { version: 1, keys };
    let json = serde_json::to_string_pretty(&file)?;
    std::fs::write(path, json).with_context(|| format!("writing baseline {}", path.display()))?;
    Ok(file.keys.len())
}
