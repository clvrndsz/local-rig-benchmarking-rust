//! kata-score — runs `rust-gate` across every kata stage and tabulates it.
//!
//! This is the benchmark harness. Point it at the rust-katas checkout and it
//! reports, per stage, whether the crate compiles, how many of its own tests
//! pass, and how many gutted functions remain. That table is the baseline any
//! model has to beat, and re-running it after a generation pass is the score.
//!
//! It shells out to `rust-gate --format json` rather than linking it, because
//! that is exactly how an agent harness will drive the gate.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;
use serde::Serialize;
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(name = "kata-score", about = "Score rust-katas stages with rust-gate")]
struct Cli {
    /// Directory holding the kata checkouts.
    #[arg(default_value = "~/Documents/Projects/rust-katas")]
    root: String,

    /// Path to the rust-gate binary.
    #[arg(long, default_value = "rust-gate")]
    gate: String,

    /// Per-stage wall-clock limit, in seconds.
    #[arg(long, default_value_t = 300)]
    timeout: u64,

    /// Only score stages whose directory name contains this string.
    #[arg(long)]
    filter: Option<String>,

    /// Emit JSON instead of a table.
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Serialize)]
struct StageScore {
    stage: String,
    /// None when the gate could not run at all.
    compiles: Option<bool>,
    tests_passed: usize,
    tests_failed: usize,
    placeholders: usize,
    clippy_clean: Option<bool>,
    solved: bool,
    seconds: f64,
    note: Option<String>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let root = expand_tilde(&cli.root);

    let stages = discover_stages(&root, cli.filter.as_deref())
        .with_context(|| format!("scanning {}", root.display()))?;

    if stages.is_empty() {
        anyhow::bail!("no crates with a Cargo.toml found under {}", root.display());
    }

    let mut scores = Vec::new();
    for dir in &stages {
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();

        if !cli.json {
            eprint!("scoring {name} ... ");
        }
        let score = score_stage(&cli, dir, name.clone());
        if !cli.json {
            eprintln!("{:.1}s", score.seconds);
        }
        scores.push(score);
    }

    if cli.json {
        println!("{}", serde_json::to_string_pretty(&scores)?);
    } else {
        print_table(&scores);
    }
    Ok(())
}

fn score_stage(cli: &Cli, dir: &Path, stage: String) -> StageScore {
    let start = Instant::now();

    let output = Command::new(&cli.gate)
        .args(["--tier", "full", "--format", "json"])
        .arg("--timeout")
        .arg(cli.timeout.to_string())
        .arg("--max-failures")
        .arg("0")
        .current_dir(dir)
        .output();

    let seconds = start.elapsed().as_secs_f64();

    let output = match output {
        Ok(o) => o,
        Err(e) => {
            return StageScore {
                stage,
                compiles: None,
                tests_passed: 0,
                tests_failed: 0,
                placeholders: 0,
                clippy_clean: None,
                solved: false,
                seconds,
                note: Some(format!("could not run rust-gate: {e}")),
            }
        }
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let Ok(report): Result<Value, _> = serde_json::from_str(&stdout) else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return StageScore {
            stage,
            compiles: None,
            tests_passed: 0,
            tests_failed: 0,
            placeholders: 0,
            clippy_clean: None,
            solved: false,
            seconds,
            note: Some(first_line(&stderr)),
        };
    };

    let gates = report["gates"].as_array().cloned().unwrap_or_default();
    let find = |name: &str| gates.iter().find(|g| g["name"] == name).cloned();

    let compiles = find("check").map(|g| g["status"] == "passed");
    let clippy_clean = find("clippy").and_then(|g| match g["status"].as_str() {
        Some("passed") => Some(true),
        Some("failed") => Some(false),
        // Skipped because check failed — unknown, not clean.
        _ => None,
    });

    let (tests_passed, tests_failed) = find("test")
        .map(|g| {
            (
                g["detail"]["passed"].as_u64().unwrap_or(0) as usize,
                g["detail"]["failed"].as_u64().unwrap_or(0) as usize,
            )
        })
        .unwrap_or((0, 0));

    let placeholders = find("policy")
        .and_then(|g| {
            g["detail"]["violations"]
                .as_array()
                .map(|vs| vs.iter().filter(|v| v["rule"] == "placeholder").count())
        })
        .unwrap_or(0);

    let timed_out = find("test")
        .map(|g| g["status"] == "timed_out")
        .unwrap_or(false);

    StageScore {
        stage,
        compiles,
        tests_passed,
        tests_failed,
        placeholders,
        clippy_clean,
        // A stage counts as solved when it builds, every test passes, and no
        // gutted function remains. Tests alone are not enough: a stage can be
        // green while a `todo!()` sits on an untested path.
        solved: compiles == Some(true) && tests_failed == 0 && placeholders == 0 && !timed_out,
        seconds,
        note: timed_out.then(|| "test run timed out".to_string()),
    }
}

fn discover_stages(root: &Path, filter: Option<&str>) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root)?.flatten() {
        let path = entry.path();
        if !path.is_dir() || !path.join("Cargo.toml").is_file() {
            continue;
        }
        if let Some(f) = filter {
            if !path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().contains(f))
            {
                continue;
            }
        }
        out.push(path);
    }
    out.sort();
    Ok(out)
}

fn print_table(scores: &[StageScore]) {
    let width = scores
        .iter()
        .map(|s| s.stage.len())
        .max()
        .unwrap_or(5)
        .max(5);

    println!();
    // Leading space matches the solved-marker column on data rows.
    println!(
        " {:<width$} {:<8} {:>12}  {:>6}  {:>7}  {:>7}",
        "stage",
        "compiles",
        "tests",
        "todo!",
        "clippy",
        "time",
        width = width
    );
    println!("{}", "-".repeat(width + 48));

    for s in scores {
        let compiles = match s.compiles {
            Some(true) => "yes",
            Some(false) => "NO",
            None => "?",
        };
        let tests = if s.tests_passed + s.tests_failed == 0 {
            "-".to_string()
        } else {
            format!("{}/{}", s.tests_passed, s.tests_passed + s.tests_failed)
        };
        let clippy = match s.clippy_clean {
            Some(true) => "clean",
            Some(false) => "dirty",
            None => "-",
        };
        let mark = if s.solved { "*" } else { " " };

        println!(
            "{mark}{:<width$} {:<8} {:>12}  {:>6}  {:>7}  {:>6.1}s",
            s.stage,
            compiles,
            tests,
            s.placeholders,
            clippy,
            s.seconds,
            width = width
        );
        if let Some(note) = &s.note {
            println!("{:width$}   {}", "", note, width = width);
        }
    }

    let solved = scores.iter().filter(|s| s.solved).count();
    println!("{}", "-".repeat(width + 48));
    println!("{solved}/{} stages solved  (* = solved)", scores.len());
}

fn first_line(s: &str) -> String {
    s.lines().next().unwrap_or("no output").trim().to_string()
}

fn expand_tilde(path: &str) -> PathBuf {
    match path.strip_prefix("~/") {
        Some(rest) => match std::env::var_os("HOME") {
            Some(home) => PathBuf::from(home).join(rest),
            None => PathBuf::from(path),
        },
        None => PathBuf::from(path),
    }
}
