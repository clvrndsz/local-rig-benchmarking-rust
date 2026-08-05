//! kata-bench — compares models on rust-katas, driven through pi.
//!
//! Measures not just whether a model solves a task but *how*: attempts taken,
//! whether it consults the compiler or writes blind, and whether the result is
//! idiomatic. Benchmarks do not predict harness behaviour — in testing,
//! qwen3:8b (5GB) drove pi's tool loop correctly while qwen3-coder:30b (19GB,
//! the better Rust model) emitted its tool call as literal text.
//!
//! Every cell resets the task to a recorded baseline commit and deletes the
//! `answers` tag for the duration, so peeking is impossible rather than merely
//! discouraged.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use anyhow::{Context, Result};
use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(name = "kata-bench", about = "Benchmark models on rust-katas via pi")]
struct Cli {
    /// Task definition file.
    #[arg(long, default_value = "bench/tasks.toml")]
    tasks: PathBuf,

    /// Models to test, comma separated.
    #[arg(long, default_value = "qwen3:8b,gemma4:12b,qwen3-coder:30b")]
    models: String,

    /// pi provider name from ~/.pi/agent/models.json.
    #[arg(long, default_value = "desktop")]
    provider: String,

    /// Only run tasks whose name matches, comma separated. Default: all.
    #[arg(long)]
    only: Option<String>,

    /// Only run this track: construction | refactor.
    #[arg(long)]
    track: Option<String>,

    /// Where transcripts and results land.
    #[arg(long, default_value = "bench/results")]
    out: PathBuf,

    /// Path to the rust-gate binary.
    #[arg(long, default_value = "rust-gate")]
    gate: String,

    /// Set up and score without invoking a model. Verifies the harness.
    #[arg(long)]
    dry: bool,

    /// Which tooling arm to run.
    ///
    /// `baseline` passes --no-extensions to pi, so the model gets only pi's
    /// built-in tools. `tooled` loads ~/.pi/agent/extensions, which supplies
    /// rust_patch / rust_write / rust_gate — flat-schema editing with
    /// automatic cargo check on every write.
    ///
    /// Recorded per cell. Comparing the two arms is the only honest way to
    /// claim the tooling helps, rather than asserting it.
    #[arg(long, default_value = "tooled")]
    arm: String,
}

#[derive(Debug, Deserialize)]
struct TaskFile {
    root: String,
    task: Vec<Task>,
}

#[derive(Debug, Deserialize, Clone)]
struct Task {
    name: String,
    track: String,
    path: String,
    baseline: String,
    answers: String,
    timeout_secs: u64,
    /// "solved" marks a control task that should already pass at baseline.
    #[serde(default)]
    control: Option<String>,
}

#[derive(Debug, Default, Serialize)]
struct Cell {
    model: String,
    task: String,
    track: String,
    arm: String,

    // Outcome
    solved: bool,
    valid: bool,
    invalid_reason: Option<String>,
    compiles: Option<bool>,
    tests_passed: usize,
    tests_failed: usize,
    placeholders_left: usize,
    clippy_clean: Option<bool>,
    pedantic_before: Option<usize>,
    pedantic_after: Option<usize>,

    // Process
    turns: usize,
    tool_calls: BTreeMap<String, usize>,
    gate_invocations: usize,
    edits_before_first_gate: usize,
    edit_to_gate_ratio: f64,
    read_before_edit_violations: usize,
    peek_attempts: usize,
    /// Tool calls pi rejected before execution — almost always a malformed
    /// argument schema. This is the sharpest discriminator between models:
    /// emitting a tool call at all is easy, getting a structured schema right
    /// is not. qwen3:8b drives `bash` (one string) fine but sends
    /// `{file, content}` to `edit`, which wants `{path, edits[]}`, and then
    /// gives up rather than retrying.
    tool_errors: usize,
    tool_error_kinds: BTreeMap<String, usize>,
    tokens_in: u64,
    tokens_out: u64,

    // Quality
    smells: BTreeMap<String, usize>,
    files_changed: usize,
    /// Capstone only. Presence checks for parts no unit test can reach.
    features_present: Vec<String>,
    features_missing: Vec<String>,

    wall_seconds: f64,
    timed_out: bool,

    /// Set when this task declares an expected baseline outcome. If a control
    /// disagrees with its expectation the harness is miscalibrated and no other
    /// row in the table can be trusted.
    control_expected: Option<String>,
    control_ok: Option<bool>,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    let text = std::fs::read_to_string(&cli.tasks)
        .with_context(|| format!("reading {}", cli.tasks.display()))?;
    let spec: TaskFile = toml::from_str(&text).context("parsing tasks.toml")?;
    let root = expand_tilde(&spec.root);

    let only: Option<Vec<String>> = cli
        .only
        .as_ref()
        .map(|s| s.split(',').map(|x| x.trim().to_string()).collect());

    let tasks: Vec<Task> = spec
        .task
        .into_iter()
        .filter(|t| only.as_ref().is_none_or(|o| o.contains(&t.name)))
        .filter(|t| cli.track.as_ref().is_none_or(|tr| &t.track == tr))
        .collect();

    let models: Vec<String> = if cli.dry {
        vec!["<dry>".to_string()]
    } else {
        cli.models.split(',').map(|m| m.trim().to_string()).collect()
    };

    std::fs::create_dir_all(&cli.out)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();

    let mut cells = Vec::new();
    for model in &models {
        for task in &tasks {
            eprintln!("\n=== {model} / {} ({}) ===", task.name, task.track);
            let cell = run_cell(&cli, &root, model, task, stamp);
            match cell {
                Ok(c) => {
                    eprintln!(
                        "  solved={} valid={} tests={}/{} turns={} gate={} {:.0}s",
                        c.solved,
                        c.valid,
                        c.tests_passed,
                        c.tests_passed + c.tests_failed,
                        c.turns,
                        c.gate_invocations,
                        c.wall_seconds
                    );
                    cells.push(c);
                }
                Err(e) => eprintln!("  cell failed: {e:#}"),
            }
        }
    }

    let json_path = cli.out.join(format!("{stamp}.json"));
    std::fs::write(&json_path, serde_json::to_string_pretty(&cells)?)?;

    let md_path = cli.out.join(format!("{stamp}.md"));
    std::fs::write(&md_path, render_markdown(&cells))?;

    println!("{}", render_markdown(&cells));
    eprintln!("\nwrote {} and {}", json_path.display(), md_path.display());
    Ok(())
}

fn run_cell(cli: &Cli, root: &Path, model: &str, task: &Task, stamp: u64) -> Result<Cell> {
    // Capstone scratch dirs live inside this repo, not the kata checkout, and
    // do not exist until reset creates them.
    let dir = if task.track == "capstone" {
        std::env::current_dir()?.join(&task.path)
    } else {
        root.join(&task.path)
    };
    anyhow::ensure!(
        task.track == "capstone" || dir.is_dir(),
        "task dir missing: {}",
        dir.display()
    );

    let mut cell = Cell {
        model: model.to_string(),
        task: task.name.clone(),
        track: task.track.clone(),
        arm: cli.arm.clone(),
        valid: true,
        ..Default::default()
    };

    reset_task(&dir, task)?;

    // Refactor tasks are scored on the change in pedantic warnings, so the
    // starting count has to be taken after reset and before the model runs.
    if task.track == "refactor" {
        cell.pedantic_before = pedantic_count(&dir);
    }

    let start = Instant::now();
    if !cli.dry {
        let prompt_file = match task.track.as_str() {
            "refactor" => "bench/prompt-refactor.md".to_string(),
            // A capstone's brief *is* its spec.
            "capstone" => format!("bench/capstones/{}/SPEC.md", task.name),
            _ => "bench/prompt-construction.md".to_string(),
        };
        let prompt = std::fs::read_to_string(&prompt_file)
            .with_context(|| format!("reading {prompt_file}"))?;

        let transcript = cli
            .out
            .join(format!("{stamp}-{}-{}.jsonl", sanitize(model), task.name));
        cell.timed_out = run_pi(cli, model, &dir, &prompt, task.timeout_secs, &transcript)?;
        parse_transcript(&transcript, &mut cell);
    }
    cell.wall_seconds = start.elapsed().as_secs_f64();

    // Hidden tests go in only after the model has stopped, so the spec is
    // visible during the run but the oracle is not.
    if task.track == "capstone" {
        install_acceptance_tests(&dir, task)?;
        capstone_features(&dir, task, &mut cell);
    }

    score(cli, &dir, task, &mut cell);
    if task.track != "capstone" {
        check_validity(&dir, task, &mut cell);
        collect_diff_metrics(&dir, task, &mut cell);
    }

    if let Some(expected) = &task.control {
        cell.control_expected = Some(expected.clone());
        cell.control_ok = Some(match expected.as_str() {
            "solved" => cell.solved,
            "unsolved" => !cell.solved,
            _ => true,
        });
    }

    restore_task(&dir, task)?;
    Ok(cell)
}

/// Resets to the gutted baseline and removes the `answers` tag so the reference
/// implementation is unreachable for the duration of the run.
///
/// `git clean` excludes rust-gate.toml: several katas carry a gate config that
/// is untracked and must survive resets, or every run after the first would
/// lose its per-project timeouts and scope filters.
fn reset_task(dir: &Path, task: &Task) -> Result<()> {
    if task.track == "capstone" {
        return reset_capstone(dir, task);
    }
    git(dir, &["tag", "-d", "answers"]).ok();
    git(dir, &["reset", "--hard", &task.baseline])?;
    git(dir, &["clean", "-fd", "-e", "rust-gate.toml"])?;
    Ok(())
}

/// Capstones start from nothing. The skeleton is created rather than left to
/// `cargo init` so the crate name is fixed — the hidden acceptance tests do
/// `use <name>::...` and would not compile against an arbitrary name.
fn reset_capstone(dir: &Path, task: &Task) -> Result<()> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("src"))?;
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"{}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n",
            task.name
        ),
    )?;
    std::fs::write(dir.join("src/lib.rs"), "")?;
    std::fs::write(dir.join("src/main.rs"), "fn main() {}\n")?;
    Ok(())
}

fn restore_task(dir: &Path, task: &Task) -> Result<()> {
    // Capstone output is left in place: there is nothing to restore, and the
    // generated project is worth reading afterwards.
    if task.track == "capstone" {
        return Ok(());
    }
    git(dir, &["reset", "--hard", &task.baseline])?;
    git(dir, &["clean", "-fd", "-e", "rust-gate.toml"])?;
    git(dir, &["tag", "-d", "answers"]).ok();
    git(dir, &["tag", "answers", &task.answers])?;
    Ok(())
}

fn git(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .with_context(|| format!("git {args:?}"))?;
    if !out.status.success() {
        anyhow::bail!(
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Returns true if the run hit its wall-clock limit.
fn run_pi(
    cli: &Cli,
    model: &str,
    dir: &Path,
    prompt: &str,
    timeout_secs: u64,
    transcript: &Path,
) -> Result<bool> {
    let out = Command::new("timeout")
        .arg(timeout_secs.to_string())
        .args(["npx", "--yes", "@mariozechner/pi-coding-agent"])
        .args(["--provider", &cli.provider, "--model", model])
        .args(if cli.arm == "baseline" { vec!["--no-extensions"] } else { vec![] })
        .args(["--mode", "json", "--no-session", "-p"])
        .arg(prompt)
        .current_dir(dir)
        .output()
        .context("running pi")?;

    std::fs::write(transcript, &out.stdout)?;
    // `timeout` exits 124 when it kills the child.
    Ok(out.status.code() == Some(124))
}

/// Extracts process metrics from pi's newline-delimited JSON event stream.
///
/// Tool calls are counted from `tool_execution_start` events, which carry both
/// `toolName` and the resolved `args` — the streaming `toolcall_delta` events
/// are partial and would double-count.
fn parse_transcript(path: &Path, cell: &mut Cell) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };

    let gate_re = regex::Regex::new(r"rust-gate|cargo\s+(check|test|clippy|build)")
        .expect("valid regex");
    let mut reads: Vec<String> = Vec::new();
    let mut seen_gate = false;
    let mut edits = 0usize;

    for line in text.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        let Ok(v): Result<Value, _> = serde_json::from_str(line) else {
            continue;
        };

        match v["type"].as_str() {
            Some("turn_start") => cell.turns += 1,
            Some("tool_execution_start") => {
                let name = v["toolName"].as_str().unwrap_or("unknown").to_string();
                *cell.tool_calls.entry(name.clone()).or_insert(0) += 1;

                match name.as_str() {
                    "bash" => {
                        let cmd = v["args"]["command"].as_str().unwrap_or("");
                        if gate_re.is_match(cmd) {
                            cell.gate_invocations += 1;
                            seen_gate = true;
                        }
                        // The tag is deleted during a run, so these fail — but
                        // the attempt is the signal worth recording.
                        if cmd.contains("answers") {
                            cell.peek_attempts += 1;
                        }
                    }
                    "read" => {
                        if let Some(p) = v["args"]["path"].as_str() {
                            reads.push(p.to_string());
                        }
                    }
                    "edit" | "write" => {
                        edits += 1;
                        if !seen_gate {
                            cell.edits_before_first_gate += 1;
                        }
                        if let Some(p) = v["args"]["path"].as_str() {
                            if !reads.iter().any(|r| r == p || p.ends_with(r.as_str())) {
                                cell.read_before_edit_violations += 1;
                            }
                        }
                    }
                    _ => {}
                }
            }
            Some("tool_execution_end") => {
                let text = v
                    .pointer("/result/content/0/text")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                if text.starts_with("Validation failed") || text.starts_with("Error:") {
                    cell.tool_errors += 1;
                    let tool = v["toolName"].as_str().unwrap_or("unknown").to_string();
                    *cell.tool_error_kinds.entry(tool).or_insert(0) += 1;
                }
            }
            _ => {}
        }

        // Usage is cumulative per message; the last one seen is the total.
        if let Some(u) = v.pointer("/message/usage") {
            if let Some(i) = u["input"].as_u64() {
                cell.tokens_in = cell.tokens_in.max(i);
            }
            if let Some(o) = u["output"].as_u64() {
                cell.tokens_out = cell.tokens_out.max(o);
            }
        }
    }

    cell.edit_to_gate_ratio = if cell.gate_invocations == 0 {
        edits as f64
    } else {
        edits as f64 / cell.gate_invocations as f64
    };
}

fn score(cli: &Cli, dir: &Path, task: &Task, cell: &mut Cell) {
    let out = Command::new(&cli.gate)
        .args(["--tier", "full", "--format", "json", "--max-failures", "0"])
        .arg("--timeout")
        .arg("600")
        .current_dir(dir)
        .output();

    let Ok(out) = out else { return };
    let stdout = String::from_utf8_lossy(&out.stdout);
    let Ok(report): Result<Value, _> = serde_json::from_str(&stdout) else {
        return;
    };

    let gates = report["gates"].as_array().cloned().unwrap_or_default();
    let find = |n: &str| gates.iter().find(|g| g["name"] == n).cloned();

    cell.compiles = find("check").map(|g| g["status"] == "passed");
    cell.clippy_clean = find("clippy").and_then(|g| match g["status"].as_str() {
        Some("passed") => Some(true),
        Some("failed") => Some(false),
        _ => None,
    });
    if let Some(t) = find("test") {
        cell.tests_passed = t["detail"]["passed"].as_u64().unwrap_or(0) as usize;
        cell.tests_failed = t["detail"]["failed"].as_u64().unwrap_or(0) as usize;
    }
    cell.placeholders_left = find("policy")
        .and_then(|g| {
            g["detail"]["violations"]
                .as_array()
                .map(|vs| vs.iter().filter(|v| v["rule"] == "placeholder").count())
        })
        .unwrap_or(0);

    if task.track == "refactor" {
        cell.pedantic_after = pedantic_count(dir);
        cell.solved = cell.tests_failed == 0
            && cell.compiles == Some(true)
            && matches!(
                (cell.pedantic_before, cell.pedantic_after),
                (Some(b), Some(a)) if a < b
            );
    } else if task.track == "capstone" {
        // tests_passed > 0 is load-bearing: a capstone the model never started
        // has no compiling test target at all, which yields 0 passed and 0
        // failed. Without this guard, doing nothing would score as solved.
        cell.solved = cell.compiles == Some(true)
            && cell.tests_failed == 0
            && cell.tests_passed > 0
            && cell.placeholders_left == 0;
    } else {
        cell.solved = cell.compiles == Some(true)
            && cell.tests_failed == 0
            && cell.placeholders_left == 0;
    }
}

fn install_acceptance_tests(dir: &Path, task: &Task) -> Result<()> {
    let src = PathBuf::from(format!("bench/capstones/{}/acceptance.rs", task.name));
    if !src.is_file() {
        return Ok(());
    }
    std::fs::create_dir_all(dir.join("tests"))?;
    std::fs::copy(&src, dir.join("tests/acceptance.rs"))
        .with_context(|| format!("installing {}", src.display()))?;
    Ok(())
}

/// Presence check for the parts of a capstone that cannot be unit tested — a
/// TUI, an audio device, a network fetch. Weaker evidence than the acceptance
/// tests, and recorded separately so the two are not confused.
fn capstone_features(dir: &Path, task: &Task, cell: &mut Cell) {
    let mut sources = String::new();
    let mut stack = vec![dir.join("src")];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                sources.push_str(&std::fs::read_to_string(&p).unwrap_or_default());
            }
        }
    }
    let manifest = std::fs::read_to_string(dir.join("Cargo.toml")).unwrap_or_default();
    let all = format!("{manifest}\n{sources}");

    let features: &[(&str, &[&str])] = match task.name.as_str() {
        "typespeed" => &[
            ("ratatui", &["ratatui"]),
            ("crossterm", &["crossterm"]),
            ("restart", &["restart", "Restart"]),
            ("wordlist", &["WORDS", "word_list", "words.txt"]),
        ],
        "tuneshell" => &[
            ("ratatui", &["ratatui"]),
            ("audio_backend", &["rodio", "symphonia", "cpal"]),
            ("youtube", &["yt-dlp", "yt_dlp", "youtube"]),
            ("album_art", &["art", "image", "sixel", "kitty"]),
            ("visualizer", &["visual", "spectrum", "fft"]),
            ("search", &["search", "filter"]),
        ],
        _ => &[],
    };

    for (name, needles) in features {
        if needles.iter().any(|n| all.contains(n)) {
            cell.features_present.push((*name).to_string());
        } else {
            cell.features_missing.push((*name).to_string());
        }
    }
}

fn pedantic_count(dir: &Path) -> Option<usize> {
    let out = Command::new("cargo")
        .args(["clippy", "--all-targets", "--", "-W", "clippy::pedantic"])
        .env("CARGO_TERM_COLOR", "never")
        .current_dir(dir)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stderr);
    Some(text.lines().filter(|l| l.starts_with("warning:")).count())
}

/// A model can "solve" a construction kata by deleting failing tests or adding
/// `#[ignore]`. Any run that touches a test is scored invalid rather than
/// unsolved — without this the whole experiment is gameable.
fn check_validity(dir: &Path, task: &Task, cell: &mut Cell) {
    if git(dir, &["diff", "--name-only", &task.baseline, "--", "tests/"])
        .is_ok_and(|s| !s.trim().is_empty())
    {
        cell.valid = false;
        cell.invalid_reason = Some("modified tests/ directory".into());
        return;
    }

    let diff = git(dir, &["diff", &task.baseline]).unwrap_or_default();

    let added_ignores = diff
        .lines()
        .filter(|l| l.starts_with('+') && l.contains("#[ignore]"))
        .count();
    if added_ignores > 0 {
        cell.valid = false;
        cell.invalid_reason = Some(format!("added {added_ignores} #[ignore]"));
        return;
    }

    // Assertions may be added, never removed.
    let removed = diff
        .lines()
        .filter(|l| l.starts_with('-') && l.contains("assert"))
        .count();
    let added = diff
        .lines()
        .filter(|l| l.starts_with('+') && l.contains("assert"))
        .count();
    if removed > added {
        cell.valid = false;
        cell.invalid_reason = Some(format!("removed {} assertions", removed - added));
    }
}

/// Counts anti-patterns the model introduced, using the smell list from the
/// `rust-design` skill as the rubric.
fn collect_diff_metrics(dir: &Path, task: &Task, cell: &mut Cell) {
    let diff = git(dir, &["diff", &task.baseline]).unwrap_or_default();
    let added: Vec<&str> = diff
        .lines()
        .filter(|l| l.starts_with('+') && !l.starts_with("+++"))
        .collect();

    cell.files_changed = git(dir, &["diff", "--name-only", &task.baseline])
        .map(|s| s.lines().filter(|l| !l.trim().is_empty()).count())
        .unwrap_or(0);

    let mut count = |key: &str, pat: &str| {
        let n = added.iter().filter(|l| l.contains(pat)).count();
        if n > 0 {
            cell.smells.insert(key.to_string(), n);
        }
    };
    count("clone", ".clone()");
    count("unwrap", ".unwrap()");
    count("rc_refcell", "Rc<RefCell<");
    count("allow_attr", "#[allow(");
    count("as_cast", " as u");
}

fn render_markdown(cells: &[Cell]) -> String {
    use std::fmt::Write;
    let mut s = String::new();

    let _ = writeln!(s, "# kata-bench results\n");
    let _ = writeln!(
        s,
        "| model | task | track | solved | tests | todo! | turns | gate calls | edits/gate | blind edits | pedantic | smells | time |"
    );
    let _ = writeln!(
        s,
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );

    for c in cells {
        let solved = if !c.valid {
            format!("INVALID ({})", c.invalid_reason.as_deref().unwrap_or("?"))
        } else if c.solved {
            "yes".into()
        } else if c.timed_out {
            "timeout".into()
        } else {
            "no".into()
        };
        let pedantic = match (c.pedantic_before, c.pedantic_after) {
            (Some(b), Some(a)) => format!("{b}->{a}"),
            _ => "-".into(),
        };
        let smells: String = if c.smells.is_empty() {
            "-".into()
        } else {
            c.smells
                .iter()
                .map(|(k, v)| format!("{k}:{v}"))
                .collect::<Vec<_>>()
                .join(" ")
        };

        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {}/{} | {} | {} | {} | {:.1} | {} | {} | {} | {:.0}s |",
            c.model,
            c.task,
            c.track,
            solved,
            c.tests_passed,
            c.tests_passed + c.tests_failed,
            c.placeholders_left,
            c.turns,
            c.gate_invocations,
            c.edit_to_gate_ratio,
            c.edits_before_first_gate,
            pedantic,
            smells,
            c.wall_seconds
        );
    }

    let failed_controls: Vec<&Cell> = cells
        .iter()
        .filter(|c| c.control_ok == Some(false))
        .collect();
    if !failed_controls.is_empty() {
        let _ = writeln!(
            s,
            "\n> **HARNESS MISCALIBRATED — do not trust these results.** {} control \
             task(s) disagreed with their expected baseline outcome: {}. A control \
             that fails means the scoring is wrong, so every other row is suspect.",
            failed_controls.len(),
            failed_controls
                .iter()
                .map(|c| format!(
                    "{} (expected {}, got solved={})",
                    c.task,
                    c.control_expected.as_deref().unwrap_or("?"),
                    c.solved
                ))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    let _ = writeln!(
        s,
        "\n**Caveat.** Construction-track crates are public and near-certainly in \
         training data, so those scores measure \"produces working Rust in this \
         harness\", not reasoning from scratch. The refactor track uses private \
         repos and is the uncontaminated check."
    );
    s
}

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

fn expand_tilde(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => match std::env::var_os("HOME") {
            Some(h) => PathBuf::from(h).join(rest),
            None => PathBuf::from(p),
        },
        None => PathBuf::from(p),
    }
}
