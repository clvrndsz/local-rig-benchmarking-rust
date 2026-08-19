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

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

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

    /// Check every task's success_cmd discriminates, then exit.
    ///
    /// An oracle nobody has verified is worse than none: a mistyped feature
    /// name or a shell quoting slip makes every cell unsolvable, and that reads
    /// as a model result. Runs each command at the gutted baseline (must fail)
    /// and at the answers commit (must pass).
    #[arg(long)]
    verify_oracles: bool,

    /// Repetitions per cell.
    ///
    /// Three runs of `hex` on identical setups produced 26/27, 12/14 and a
    /// give-up at turn 4. At n=1 every cell is a coin flip and the table reads
    /// as signal when it is noise. Prefer a narrower grid with repeats over a
    /// wide grid without them — the cost is the same and only one of them can
    /// support a claim.
    #[arg(long, default_value_t = 1)]
    repeat: u32,

    /// How the model is driven.
    ///
    /// `crate` is one pi session for the whole task. `fn` shells out to
    /// rust-drive, which runs one session per unimplemented function so
    /// context resets per unit and an early stop costs one function rather
    /// than the run. Recorded per cell so the two can be compared rather than
    /// assumed.
    #[arg(long, default_value = "crate")]
    units: String,

    /// Path to the rust-drive binary, used when --units fn.
    #[arg(long, default_value = "rust-drive")]
    driver: String,

    /// Allowlist forwarded to pi's `--tools`. Empty leaves the default set.
    ///
    /// The measurable way to withdraw a tool the model cannot use. Telling it
    /// not to use `edit` did not work: 15 calls, 14 failures, and zero uses of
    /// the tool the prompt actually named.
    #[arg(long, default_value = "")]
    tools: String,

    /// Disable the driver's repair-playbook injection, for the control arm.
    ///
    /// The injection force-feeds the matching `rust-repair-loop` section into a
    /// retry's system prompt. Every previous conclusion about whether skills
    /// help this model was inferred from transcripts; toggling this is the
    /// first way to actually test one.
    #[arg(long)]
    no_repair_skill: bool,

    /// Fail a cell early if pi emits nothing for this many seconds. 0 disables.
    ///
    /// A contention-hung cell otherwise burns its entire timeout doing nothing,
    /// and scores as a genuine unsolved. Generous by default: a slow model on a
    /// 30B split across CPU and GPU can legitimately take a minute per turn.
    #[arg(long, default_value_t = 300)]
    wedge_secs: u64,

    /// Restore every `answers` tag from tasks.toml and exit.
    ///
    /// Each cell deletes the tag for its duration so peeking is impossible. A
    /// crash or a kill between delete and restore therefore leaves the kata
    /// checkout without its ground truth — this happened three times
    /// (strsim-rs, semver twice), each needing manual SHA recovery. The repair
    /// also runs automatically at startup, so a wedged previous run cannot
    /// silently corrupt the next one.
    #[arg(long)]
    repair: bool,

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

    /// The command that decides `solved` for this task, run in the crate root.
    ///
    /// The default rubric — all tests green — is not every task's finish line.
    /// logstat's own PATTERNS.md says verbatim that it is done when
    /// `cargo clippy --all-targets -- -W clippy::pedantic` is silent and
    /// `cargo test` is green, which is stricter than the pedantic delta the
    /// harness was scoring it on. fetchcfg's is a feature-gated suite plus
    /// `-D warnings`. Scoring a task on a rubric that is not its own produces a
    /// number nobody asked for.
    ///
    /// Exit zero means solved. The pedantic delta stays recorded either way, as
    /// the gradient: 117 -> 18 is worth reading even when the honest answer is
    /// "not solved".
    #[serde(default)]
    success_cmd: Option<String>,

    /// Prompt file for this task, overriding the per-track default.
    ///
    /// fetchcfg and pinstate need a redesign brief that permits creating types;
    /// the shared refactor prompt forbids it. Having this per task also lets the
    /// capstone SPEC.md special case be deleted rather than joined by a second
    /// one.
    #[serde(default)]
    prompt: Option<String>,
}

#[derive(Debug, Default, Serialize)]
struct Cell {
    model: String,
    task: String,
    track: String,
    arm: String,
    /// 1-based repetition index. Variance between repeats is large enough that
    /// a cell without one cannot be interpreted.
    run: u32,
    /// "crate" (one session) or "fn" (one session per function, via rust-drive).
    ///
    /// This is the structure that actually ran, not the one asked for. Driver
    /// mode only means something where there are `todo!()` bodies to enumerate,
    /// so `--units fn` silently downgrades off the construction track; recording
    /// the request here labelled every refactor row as a driver run that never
    /// happened, and filed them under a condition no crate-mode row can join.
    units: String,
    /// What `--units` asked for, kept when it differs from what ran.
    units_requested: String,
    /// Whether the repair playbook was force-fed on retries. Part of the
    /// grouping key, so the two conditions never average together.
    repair_skill: bool,
    guidance_injections: usize,
    guidance_codes: Vec<String>,

    // Outcome
    solved: bool,
    valid: bool,
    invalid_reason: Option<String>,
    compiles: Option<bool>,
    tests_passed: usize,
    tests_failed: usize,
    /// Passing fraction of the crate's own suite.
    ///
    /// The primary score. Binary `solved` threw away nearly all the signal in
    /// the best run observed: 26 of 27 tests passing scored identically to a
    /// run that implemented nothing. With this much run-to-run variance, a
    /// continuous metric detects an improvement several sweeps sooner.
    test_ratio: f64,
    placeholders_left: usize,
    clippy_clean: Option<bool>,
    pedantic_before: Option<usize>,
    pedantic_after: Option<usize>,

    // Process
    turns: usize,
    /// Driver mode only: separate pi invocations, one per function attempt.
    sessions: usize,
    units_total: usize,
    units_solved: usize,
    /// Driver mode only: the final tree was worse than the best seen, so the
    /// snapshot was put back. Recorded because a restored score is a different
    /// claim from an unaided one.
    restored_from_snapshot: bool,
    tool_calls: BTreeMap<String, usize>,
    gate_invocations: usize,
    /// Mutations the model asked for. Counting only these produced a "0 -> 54
    /// edits" report that was really 54 consecutive failures, and read as a
    /// tooling success. Attempts and successes are now recorded separately
    /// because the gap between them *is* the finding.
    edits_attempted: usize,
    edits_succeeded: usize,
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
    /// Killed for producing no output at all. Reported distinctly from
    /// `timed_out` and from a real unsolved: a wedged cell measured nothing,
    /// and averaging it in as a failure would understate the model.
    wedged: bool,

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

    // Before anything is scored. An unverified oracle turns a harness fault
    // into what looks like a model failure, which is the expensive kind.
    if cli.verify_oracles {
        return verify_oracles(&root, &tasks);
    }

    // rust-drive's per-unit prompt hardcodes its tool vocabulary — "Call
    // `fill_fn`... Do not use `edit`, `write` or `bash`" — but the baseline arm
    // runs pi with --no-extensions, where `fill_fn` does not exist. The model
    // would be ordered to call a tool it cannot see while forbidden the only
    // tools it has, scoring a guaranteed zero that reads as evidence the
    // extensions help. Refusing is better than fixing the prompt: driver mode is
    // being retired in favour of medium-complexity tasks, so the crate path —
    // which already selects a tool-agnostic prompt per arm — is the one to use.
    if cli.units == "fn" && cli.arm == "baseline" {
        anyhow::bail!(
            "--units fn --arm baseline is not a valid comparison: the driver's \
             prompt names fill_fn, which --no-extensions removes. Use --units crate."
        );
    }

    let models: Vec<String> = if cli.dry {
        vec!["<dry>".to_string()]
    } else {
        cli.models.split(',').map(|m| m.trim().to_string()).collect()
    };

    // Always before anything else: an orphaned tag from a killed run would
    // otherwise be inherited silently, and the ground truth it names is the
    // only thing making the peek guard meaningful.
    let repaired = repair_tags(&root, &tasks);
    if cli.repair {
        eprintln!("repaired {repaired} tag(s)");
        return Ok(());
    }

    std::fs::create_dir_all(&cli.out)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();

    // Results are appended as each cell finishes, not buffered to the end. A
    // long sweep is otherwise opaque until it completes, and a crash in the
    // last cell used to take every earlier result with it.
    let jsonl_path = cli.out.join(format!("{stamp}.jsonl"));
    eprintln!("streaming results to {}", jsonl_path.display());

    let mut cells = Vec::new();
    for model in &models {
        for task in &tasks {
            for rep in 1..=cli.repeat.max(1) {
            if cli.repeat > 1 {
                eprintln!(
                    "\n=== {model} / {} ({}) run {rep}/{} ===",
                    task.name, task.track, cli.repeat
                );
            } else {
                eprintln!("\n=== {model} / {} ({}) ===", task.name, task.track);
            }
            let cell = run_cell(&cli, &root, model, task, stamp, rep);
            match cell {
                Ok(c) => {
                    eprintln!(
                        "  solved={} valid={} tests={}/{} turns={} gate={} edits={}/{} {:.0}s",
                        c.solved,
                        c.valid,
                        c.tests_passed,
                        c.tests_passed + c.tests_failed,
                        c.turns,
                        c.gate_invocations,
                        c.edits_succeeded,
                        c.edits_attempted,
                        c.wall_seconds
                    );
                    append_jsonl(&jsonl_path, &c);
                    cells.push(c);
                }
                Err(e) => eprintln!("  cell failed: {e:#}"),
            }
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

/// Collapses repeats of the same (model, task, arm, units) into one row.
///
/// Reports the median and the full range rather than a mean: with n=3 a single
/// give-up drags a mean below anything the setup actually does, and the spread
/// is the number that says whether a difference between arms is real.
fn render_aggregate(s: &mut String, cells: &[Cell]) {
    use std::fmt::Write;

    let mut groups: BTreeMap<(String, String, String, String), Vec<&Cell>> = BTreeMap::new();
    for c in cells {
        // repair_skill is part of the key: averaging the two conditions
        // together would hide the exact difference the arm exists to measure.
        let condition = format!(
            "{}{}",
            c.units,
            if c.units == "fn" && c.repair_skill { "+skill" } else { "" }
        );
        groups
            .entry((c.model.clone(), c.task.clone(), c.arm.clone(), condition))
            .or_default()
            .push(c);
    }
    if groups.values().all(|g| g.len() < 2) {
        return; // nothing to aggregate at n=1
    }

    let _ = writeln!(s, "\n## Aggregate across repeats\n");
    let _ = writeln!(
        s,
        "| model | task | arm | condition | n | median pass % | range | solved | guidance |"
    );
    let _ = writeln!(s, "|---|---|---|---|---|---|---|---|---|");

    for ((model, task, arm, condition), group) in groups {
        let mut ratios: Vec<f64> = group.iter().map(|c| c.test_ratio * 100.0).collect();
        ratios.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
        let median = ratios[ratios.len() / 2];
        let solved = group.iter().filter(|c| c.solved && c.valid).count();
        let injections: usize = group.iter().map(|c| c.guidance_injections).sum();
        let _ = writeln!(
            s,
            "| {model} | {task} | {arm} | {condition} | {} | {median:.0}% | {:.0}–{:.0}% | {solved}/{} | {injections} |",
            group.len(),
            ratios.first().copied().unwrap_or(0.0),
            ratios.last().copied().unwrap_or(0.0),
            group.len()
        );
    }
}

/// Restores any missing or misplaced `answers` tag from tasks.toml.
///
/// Returns how many were recreated. Capstones have no tag and are skipped; a
/// task whose tag already points at the recorded SHA is left alone.
fn repair_tags(root: &Path, tasks: &[Task]) -> usize {
    let mut repaired = 0;
    for task in tasks {
        if task.answers.is_empty() {
            continue;
        }
        let dir = root.join(&task.path);
        if !dir.exists() {
            continue;
        }
        let current = git(&dir, &["rev-parse", "--verify", "-q", "answers"])
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if current.starts_with(&task.answers) {
            continue;
        }
        if git(&dir, &["cat-file", "-e", &task.answers]).is_err() {
            eprintln!(
                "  warning: {} has no commit {} — cannot restore its answers tag",
                task.name, task.answers
            );
            continue;
        }
        let _ = git(&dir, &["tag", "-d", "answers"]);
        match git(&dir, &["tag", "answers", &task.answers]) {
            Ok(_) => {
                eprintln!("  restored answers tag for {}", task.name);
                repaired += 1;
            }
            Err(e) => eprintln!("  warning: could not restore {}: {e:#}", task.name),
        }
    }
    repaired
}

/// Shrinks a finished transcript to the events the metrics parse.
///
/// pi emits one `message_update` per streamed token, each embedding the whole
/// partial message, so a long reasoning trace grows quadratically — one `hex`
/// unit produced a 126 MB file. Only the last update matters, for its
/// cumulative usage. Best-effort: a transcript that cannot be rewritten is
/// still perfectly readable, just large.
fn compact_transcript(path: &Path) {
    use std::io::{BufRead, BufWriter, Write};

    let Ok(file) = std::fs::File::open(path) else {
        return;
    };
    let mut kept: Vec<String> = Vec::new();
    let mut last_update: Option<String> = None;
    // Anchored, not a substring search: a tool argument could quote this text,
    // and dropping a tool event would corrupt the metrics.
    for line in std::io::BufReader::new(file).lines().map_while(Result::ok) {
        if line.starts_with(r#"{"type":"message_update""#) {
            last_update = Some(line);
        } else if !line.trim().is_empty() {
            kept.push(line);
        }
    }
    if let Some(u) = last_update {
        kept.push(u);
    }

    let tmp = path.with_extension("jsonl.tmp");
    let written = std::fs::File::create(&tmp).and_then(|f| {
        let mut w = BufWriter::new(f);
        for line in &kept {
            writeln!(w, "{line}")?;
        }
        w.flush()
    });
    if written.is_ok() {
        let _ = std::fs::rename(&tmp, path);
    } else {
        let _ = std::fs::remove_file(&tmp);
    }
}

/// Appends one finished cell, flushing immediately so a run in progress can be
/// inspected from another shell. Failure to append must not abort the sweep —
/// losing the log is bad, losing the remaining cells is worse.
fn append_jsonl(path: &Path, cell: &Cell) {
    use std::io::Write;
    let line = match serde_json::to_string(cell) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("  warning: could not serialise cell: {e}");
            return;
        }
    };
    let appended = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| writeln!(f, "{line}").and_then(|()| f.flush()));
    if let Err(e) = appended {
        eprintln!("  warning: could not append to results log: {e}");
    }
}

/// Whether this cell is actually driven one function at a time.
///
/// Driver mode enumerates `todo!()` functions, so it only means anything on the
/// construction track. A refactor task has no placeholders — the driver would
/// find zero units, run zero sessions, and score the cell as if the model had
/// declined to work.
///
/// This is a function rather than two inline conditions because the label and
/// the behaviour were computed separately and had already drifted apart.
fn driver_mode(cli: &Cli, task: &Task) -> bool {
    cli.units == "fn" && task.track == "construction"
}

fn run_cell(
    cli: &Cli,
    root: &Path,
    model: &str,
    task: &Task,
    stamp: u64,
    rep: u32,
) -> Result<Cell> {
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

    let driven = driver_mode(cli, task);
    let mut cell = Cell {
        run: rep,
        units: if driven { cli.units.clone() } else { "crate".to_string() },
        units_requested: cli.units.clone(),
        repair_skill: driven && !cli.no_repair_skill,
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
        // Each arm gets the prompt matching the tools it actually has: the
        // baseline arm runs --no-extensions, so instructing it to call
        // `list_todos` would be measuring a tool it cannot see. This means the
        // comparison is prompt+tooling against prompt+tooling, which is the
        // honest unit — nobody would ship the extensions with a prompt that
        // never mentions them.
        // A per-task prompt wins over the track default. fetchcfg and pinstate
        // need a brief that permits creating types, which the shared refactor
        // prompt forbids; without this they would be scored against a rule their
        // own PATTERNS.md contradicts.
        let prompt_file = if let Some(custom) = &task.prompt {
            custom.clone()
        } else {
            match task.track.as_str() {
                "refactor" => "bench/prompt-refactor.md".to_string(),
                // A capstone's brief *is* its spec.
                "capstone" => format!("bench/capstones/{}/SPEC.md", task.name),
                _ if cli.arm == "baseline" => "bench/prompt-construction.md".to_string(),
                _ => "bench/prompt-construction-fill.md".to_string(),
            }
        };
        let prompt = std::fs::read_to_string(&prompt_file)
            .with_context(|| format!("reading {prompt_file}"))?;

        let transcript = cli.out.join(format!(
            "{stamp}-{}-{}-r{rep}.jsonl",
            sanitize(model),
            task.name
        ));
        if driven {
            // The driver owns the loop: one session per unimplemented function,
            // with its own gating and best-state snapshot. Metrics come from
            // the per-unit transcripts it leaves behind.
            run_driver(cli, model, &dir, task, stamp, rep, &mut cell)?;
        } else {
            let outcome = run_pi(cli, model, &dir, &prompt, task.timeout_secs, &transcript)?;
            cell.timed_out = outcome == PiOutcome::TimedOut;
            cell.wedged = outcome == PiOutcome::Wedged;
            compact_transcript(&transcript);
            parse_transcript(&transcript, &mut cell);
        }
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
    // This deletes a directory computed from a string in tasks.toml. An empty
    // or mistyped `path` would resolve to the repo root and take the whole
    // project with it, so the scratch location is a precondition, not a
    // convention.
    anyhow::ensure!(
        task.path.contains("scratch"),
        "refusing to wipe {}: a capstone `path` must live under bench/scratch/",
        dir.display()
    );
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

/// Runs every declared `success_cmd` against both ends of its task and reports
/// whether it actually discriminates.
///
/// The same role `control = "solved"` plays for strsim-rs, applied to oracles.
fn verify_oracles(root: &Path, tasks: &[Task]) -> Result<()> {
    let mut checked = 0;
    let mut bad = 0;

    for task in tasks {
        let Some(cmd) = task.success_cmd.as_ref() else {
            continue;
        };
        checked += 1;
        let dir = root.join(&task.path);
        println!("\n=== {} ===\n  {cmd}", task.name);

        reset_task(&dir, task)?;
        let at_baseline = run_oracle(&dir, task).unwrap_or(false);

        // The answers tag is deleted during a normal run; check out the commit
        // directly so this works either way.
        git(&dir, &["checkout", "--detach", &task.answers])?;
        let at_answers = run_oracle(&dir, task).unwrap_or(false);
        restore_task(&dir, task)?;

        let ok = !at_baseline && at_answers;
        if !ok {
            bad += 1;
        }
        println!(
            "  baseline: {}  answers: {}  -> {}",
            if at_baseline { "PASS (should FAIL)" } else { "fail (correct)" },
            if at_answers { "pass (correct)" } else { "FAIL (should PASS)" },
            if ok { "ok" } else { "BROKEN ORACLE" },
        );
    }

    println!("\n{checked} oracle(s) checked, {bad} broken");
    if bad > 0 {
        anyhow::bail!("{bad} oracle(s) do not discriminate — fix before scoring anything");
    }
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
enum PiOutcome {
    Finished,
    /// Hit its wall-clock budget with work still in progress.
    TimedOut,
    /// Produced no output at all for `wedge_secs`. Distinct from TimedOut
    /// because it means nothing was being attempted — twice this looked like a
    /// slow model and was really a process at 0% CPU that never sent a request,
    /// wedged on the npm cache or waiting behind OLLAMA_NUM_PARALLEL=1.
    Wedged,
}

/// Runs one pi session, streaming its JSON events straight to `transcript`.
///
/// Writing to the file rather than buffering in memory is what makes both live
/// inspection and wedge detection possible: transcript growth is the progress
/// signal.
fn run_pi(
    cli: &Cli,
    model: &str,
    dir: &Path,
    prompt: &str,
    timeout_secs: u64,
    transcript: &Path,
) -> Result<PiOutcome> {
    use std::process::Stdio;

    let file = std::fs::File::create(transcript)
        .with_context(|| format!("creating {}", transcript.display()))?;

    let mut cmd = Command::new("timeout");
    cmd.arg(timeout_secs.to_string())
        .args(["npx", "--yes", "@mariozechner/pi-coding-agent"])
        .args(["--provider", &cli.provider, "--model", model])
        .args(if cli.arm == "baseline" { vec!["--no-extensions"] } else { vec![] })
        .args(if cli.tools.trim().is_empty() {
            vec![]
        } else {
            vec!["--tools", cli.tools.trim()]
        })
        .args(["--mode", "json", "--no-session", "-p"])
        .arg(prompt)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // Own process group: killing the `timeout` pid alone would leave npx
        // and node running, holding the ollama slot for the next cell.
        cmd.process_group(0);
    }

    let mut child = cmd.spawn().context("running pi")?;
    let pid = child.id();

    let wedge_after = Duration::from_secs(cli.wedge_secs);
    let mut last_len = 0u64;
    let mut last_growth = Instant::now();

    loop {
        if let Some(status) = child.try_wait()? {
            // `timeout` exits 124 when it kills the child.
            return Ok(if status.code() == Some(124) {
                PiOutcome::TimedOut
            } else {
                PiOutcome::Finished
            });
        }

        std::thread::sleep(Duration::from_secs(2));

        let len = std::fs::metadata(transcript).map(|m| m.len()).unwrap_or(0);
        if len != last_len {
            last_len = len;
            last_growth = Instant::now();
        } else if cli.wedge_secs > 0 && last_growth.elapsed() >= wedge_after {
            eprintln!(
                "  no transcript growth for {}s — treating as wedged",
                cli.wedge_secs
            );
            kill_group(pid);
            let _ = child.wait();
            return Ok(PiOutcome::Wedged);
        }
    }
}

/// Runs a cell through `rust-drive` instead of a single pi session.
///
/// The driver writes one transcript per unit; those are parsed into the same
/// Cell fields as a crate-mode run so the two structures are directly
/// comparable rather than measured on different scales.
fn run_driver(
    cli: &Cli,
    model: &str,
    dir: &Path,
    task: &Task,
    stamp: u64,
    rep: u32,
    cell: &mut Cell,
) -> Result<()> {
    let timeout_secs = task.timeout_secs;
    // Keyed the same way as the crate-mode transcript name: model, task, rep.
    // Without the first two this directory was shared by every fn-mode cell at
    // the same repetition, and the read_dir below — which parses *everything*
    // it finds into the current cell — made each row inherit the turns, tool
    // calls, tool errors and tokens of every cell that ran before it.
    let unit_out = cli.out.join(format!(
        "drive-{stamp}-{}-{}-r{rep}",
        sanitize(model),
        task.name
    ));
    std::fs::create_dir_all(&unit_out)?;

    let out = Command::new(&cli.driver)
        .arg("--dir")
        .arg(dir)
        .args(["--model", model, "--provider", &cli.provider])
        .args(["--gate", &cli.gate])
        // The task's own timeout becomes the driver's *total* budget, so both
        // structures get identical wall-clock. Anything else would compare a
        // structure against a bigger allowance rather than against itself.
        .arg("--budget")
        .arg(timeout_secs.to_string())
        .arg("--wedge-secs")
        .arg(cli.wedge_secs.to_string())
        .arg("--out")
        .arg(&unit_out)
        .args(if cli.arm == "baseline" { vec!["--no-extensions"] } else { vec![] })
        .args(if cli.tools.trim().is_empty() {
            vec![]
        } else {
            vec!["--tools", cli.tools.trim()]
        })
        .args(if cli.no_repair_skill {
            // Empty path disables the playbook in the driver.
            vec!["--repair-playbook", ""]
        } else {
            vec![]
        })
        .output()
        .context("running rust-drive")?;

    if let Ok(summary) = serde_json::from_slice::<Value>(&out.stdout) {
        // `turns` is accumulated from the transcripts below; sessions is the
        // count of separate pi invocations, which is the driver-mode unit.
        cell.sessions = summary["sessions"].as_u64().unwrap_or(0) as usize;
        cell.units_solved = summary["units_solved"].as_u64().unwrap_or(0) as usize;
        cell.units_total = summary["units_total"].as_u64().unwrap_or(0) as usize;
        cell.restored_from_snapshot = summary["restored_from_snapshot"]
            .as_bool()
            .unwrap_or(false);
        cell.guidance_injections = summary["guidance_injections"].as_u64().unwrap_or(0) as usize;
        if let Some(codes) = summary["guidance_codes"].as_array() {
            cell.guidance_codes = codes
                .iter()
                .filter_map(|c| c.as_str().map(str::to_string))
                .collect();
        }
    } else if !out.status.success() {
        eprintln!(
            "  rust-drive failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }

    // Per-unit transcripts carry the edit and tool-error detail.
    if let Ok(entries) = std::fs::read_dir(&unit_out) {
        let mut paths: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "jsonl"))
            .collect();
        paths.sort();
        for p in paths {
            parse_transcript(&p, cell);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn kill_group(pid: u32) {
    use std::process::Stdio;
    // Negative pid targets the process group. Spawning `kill` avoids a libc
    // dependency for the one syscall needed.
    let _ = Command::new("kill")
        .args(["-KILL", &format!("-{pid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_group(_pid: u32) {}

/// Tools that change a file. `fill_fn`, `replace_fn` and `rust_write` are the
/// supported route; `edit`/`write` are pi's built-ins, used by the baseline arm.
///
/// `replace_lines` is no longer registered by any extension, but stays here so
/// that re-parsing an archived transcript still counts its calls.
const MUTATION_TOOLS: &[&str] = &[
    "edit",
    "write",
    "fill_fn",
    "replace_fn",
    "rust_write",
    "replace_lines",
];

/// Whether a tool result reports failure.
///
/// pi's own rejections start with "Validation failed"; the Rust extensions
/// return a plain sentence. Both must count, or a model that calls `fill_fn`
/// with a name that does not exist looks identical to one that succeeds.
fn is_tool_failure(v: &Value, text: &str) -> bool {
    if v["isError"].as_bool() == Some(true) {
        return true;
    }
    const PREFIXES: &[&str] = &[
        "Validation failed",
        "Error:",
        "No such file",
        "No such directory",
        "No function named",
        "Missing required argument",
        "Not a directory",
        // A refusal is a failed edit, not a successful one. `fill_fn` declines
        // an unbalanced body with "Did not write ...", and every guard added
        // since answers with "Refused: ...". Without these two, a truncated
        // body that was correctly rejected still landed in `edits_succeeded`,
        // and `mine-failures.js` — which does count them — disagreed with this
        // parser on the same transcript.
        "Refused",
        "Did not write",
    ];
    PREFIXES.iter().any(|p| text.starts_with(p))
}

/// Extracts process metrics from pi's newline-delimited JSON event stream.
///
/// Tool calls are counted from `tool_execution_start`, which carries both
/// `toolName` and the resolved `args` — the streaming `toolcall_delta` events
/// are partial and would double-count. Outcomes come from `tool_execution_end`,
/// matched back by `toolCallId`.
fn parse_transcript(path: &Path, cell: &mut Cell) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };

    let gate_re = regex::Regex::new(r"rust-gate|cargo\s+(check|test|clippy|build)")
        .expect("valid regex");
    let mut reads: Vec<String> = Vec::new();
    let mut seen_gate = false;
    let mut pending: HashMap<String, String> = HashMap::new();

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
                if let Some(id) = v["toolCallId"].as_str() {
                    pending.insert(id.to_string(), name.clone());
                }

                if name == "bash" {
                    let cmd = v["args"]["command"].as_str().unwrap_or("");
                    if gate_re.is_match(cmd) {
                        cell.gate_invocations += 1;
                        seen_gate = true;
                    }
                    // The tag is deleted during a run, so these fail — but the
                    // attempt is the signal worth recording.
                    if cmd.contains("answers") {
                        cell.peek_attempts += 1;
                    }
                } else if name == "read" || name == "rust_read" || name == "outline" {
                    if let Some(p) = v["args"]["path"].as_str() {
                        reads.push(p.to_string());
                    }
                }

                // The extensions gate every mutation themselves, so a fill or a
                // write is also a compiler consultation.
                if matches!(
                    name.as_str(),
                    "fill_fn" | "replace_fn" | "rust_write" | "rust_gate"
                ) {
                    cell.gate_invocations += 1;
                    seen_gate = true;
                }

                if MUTATION_TOOLS.contains(&name.as_str()) {
                    cell.edits_attempted += 1;
                    if !seen_gate {
                        cell.edits_before_first_gate += 1;
                    }
                    if let Some(p) = v["args"]["path"].as_str() {
                        if !reads.iter().any(|r| r == p || p.ends_with(r.as_str())) {
                            cell.read_before_edit_violations += 1;
                        }
                    }
                }
            }
            Some("tool_execution_end") => {
                let result = v
                    .pointer("/result/content/0/text")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let name = v["toolCallId"]
                    .as_str()
                    .and_then(|id| pending.remove(id))
                    .or_else(|| v["toolName"].as_str().map(str::to_string))
                    .unwrap_or_else(|| "unknown".to_string());

                let failed = is_tool_failure(&v, result);
                if failed {
                    cell.tool_errors += 1;
                    *cell.tool_error_kinds.entry(name.clone()).or_insert(0) += 1;
                } else if MUTATION_TOOLS.contains(&name.as_str()) {
                    cell.edits_succeeded += 1;
                }
            }
            _ => {}
        }

        // Streaming model events are nested one level down; the top-level type
        // is `message_update`. Reading `/message/usage` silently recorded zero
        // tokens for every run collected so far.
        for ptr in ["/assistantMessageEvent/partial/usage", "/message/usage"] {
            if let Some(u) = v.pointer(ptr) {
                if let Some(i) = u["input"].as_u64() {
                    cell.tokens_in = cell.tokens_in.max(i);
                }
                if let Some(o) = u["output"].as_u64() {
                    cell.tokens_out = cell.tokens_out.max(o);
                }
            }
        }
    }

    cell.edit_to_gate_ratio = if cell.gate_invocations == 0 {
        cell.edits_attempted as f64
    } else {
        cell.edits_attempted as f64 / cell.gate_invocations as f64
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
    let total = cell.tests_passed + cell.tests_failed;
    cell.test_ratio = if total == 0 {
        0.0
    } else {
        cell.tests_passed as f64 / total as f64
    };
    cell.placeholders_left = find("policy")
        .and_then(|g| {
            g["detail"]["violations"]
                .as_array()
                .map(|vs| vs.iter().filter(|v| v["rule"] == "placeholder").count())
        })
        .unwrap_or(0);

    // A task that declares its own finish line is scored on it. The default
    // rubric is a reasonable guess, not every task's definition of done —
    // scoring logstat on a pedantic delta when its own PATTERNS.md asks for
    // pedantic *silence* measures something nobody asked for.
    if let Some(ok) = run_oracle(dir, task) {
        // tests_passed > 0 is load-bearing for the same reason the capstone
        // branch carries it: a mistyped feature name compiles nothing, runs no
        // tests, and exits zero vacuously.
        cell.solved = ok && cell.tests_passed > 0;
    } else if task.track == "refactor" {
        // clippy cannot lint what does not compile, so a broken build makes the
        // pedantic count collapse and *look* like a large improvement. Observed
        // on the first real refactor run: logstat 121 -> 18 and fetchcfg 16 -> 1,
        // both with a crate that no longer built. Recording that as a delta is
        // actively misleading to anyone reading the table, so it is withheld.
        cell.pedantic_after = if cell.compiles == Some(true) {
            pedantic_count(dir)
        } else {
            None
        };

        // `tests_failed == 0` is vacuously true when zero tests ran, so it must
        // be paired with evidence that the suite actually executed — the same
        // guard the capstone track already carries.
        cell.solved = cell.tests_failed == 0
            && cell.tests_passed > 0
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

/// Runs a task's declared success command in the crate root, or None if it has
/// none. Exit zero means solved.
///
/// Bounded like every other subprocess here — an oracle that hangs would take
/// the sweep with it, which is how `pedantic_count` once behaved.
fn run_oracle(dir: &Path, task: &Task) -> Option<bool> {
    let cmd = task.success_cmd.as_ref()?;
    let out = Command::new("timeout")
        .arg("600")
        .args(["bash", "-lc", cmd])
        .current_dir(dir)
        .output()
        .ok()?;
    Some(out.status.success())
}

fn pedantic_count(dir: &Path) -> Option<usize> {
    // Every other subprocess here is bounded; this one was not, so a clippy run
    // that hung took the whole sweep with it.
    let out = Command::new("timeout")
        .arg("300")
        .args([
            "cargo",
            "clippy",
            "--all-targets",
            "--",
            "-W",
            "clippy::pedantic",
        ])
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
        return;
    }

    // The refactor track requires the public API to be frozen. Without this,
    // deleting an untested `pub fn` is a legal way to drive the pedantic count
    // down and score SOLVED — the same class of hole the `#[ignore]` and
    // answers-tag guards exist to close.
    if task.track == "refactor" {
        let gone: Vec<String> = public_items(&diff, '-')
            .difference(&public_items(&diff, '+'))
            .cloned()
            .collect();
        if !gone.is_empty() {
            cell.valid = false;
            cell.invalid_reason = Some(format!("removed from public API: {}", gone.join(", ")));
        }
    }
}

/// Public item names on added (`+`) or removed (`-`) lines of a diff.
///
/// A name-level comparison, so reformatting and moving an item between files
/// are both invisible while deleting, renaming, or demoting one to private is
/// not. `cargo-public-api` would be more rigorous — it sees signature changes
/// and trait impls — but it needs a nightly toolchain that is not installed
/// here, and a rustdoc build per cell in the loop whose latency is the point.
fn public_items(diff: &str, sign: char) -> std::collections::BTreeSet<String> {
    let re = regex::Regex::new(
        r#"^.\s*pub(?:\s*\([^)]*\))?\s+(?:async\s+|unsafe\s+|const\s+|extern\s+"[^"]*"\s+)*(fn|struct|enum|trait|type|const|static|union|mod)\s+([A-Za-z_][A-Za-z0-9_]*)"#,
    )
    .expect("valid regex");

    diff.lines()
        .filter(|l| l.starts_with(sign) && !l.starts_with("+++") && !l.starts_with("---"))
        .filter_map(|l| re.captures(l).map(|c| format!("{} {}", &c[1], &c[2])))
        .collect()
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
        "| model | task | units | run | tests | pass % | solved | todo! | turns | gate calls | edits ok/try | blind edits | tool errs | pedantic | smells | time |"
    );
    let _ = writeln!(
        s,
        "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"
    );

    for c in cells {
        let solved = if !c.valid {
            format!("INVALID ({})", c.invalid_reason.as_deref().unwrap_or("?"))
        } else if c.solved {
            "yes".into()
        } else if c.wedged {
            "WEDGED".into()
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
            "| {} | {} | {} | {} | {}/{} | {:.0}% | {} | {} | {} | {} | {}/{} | {} | {} | {} | {} | {:.0}s |",
            c.model,
            c.task,
            c.units,
            c.run,
            c.tests_passed,
            c.tests_passed + c.tests_failed,
            c.test_ratio * 100.0,
            solved,
            c.placeholders_left,
            if c.units == "fn" { c.sessions } else { c.turns },
            c.gate_invocations,
            c.edits_succeeded,
            c.edits_attempted,
            c.edits_before_first_gate,
            c.tool_errors,
            pedantic,
            smells,
            c.wall_seconds
        );
    }

    render_aggregate(&mut s, cells);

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
        "\n**Caveat.** Most construction-track crates are clones of published \
         libraries and are near-certainly in training data, so those scores \
         measure \"produces working Rust in this harness\", not reasoning from \
         scratch. The exceptions are `arena` on the construction track and the \
         whole refactor track, which are written for this benchmark or held in \
         private repos — those are the uncontaminated checks."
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

#[cfg(test)]
mod tests {
    use super::*;

    /// The gaming vector this closes: drop an untested `pub fn`, watch the
    /// pedantic count fall, score SOLVED on a track that requires a frozen API.
    #[test]
    fn deleting_a_public_fn_is_detected() {
        let diff = "\
--- a/src/lib.rs
+++ b/src/lib.rs
-pub fn parse(s: &str) -> u8 {
-    0
-}
 fn helper() {}
";
        let removed = public_items(diff, '-');
        let added = public_items(diff, '+');
        let gone: Vec<_> = removed.difference(&added).cloned().collect();
        assert_eq!(gone, vec!["fn parse".to_string()]);
    }

    /// Reformatting a signature must not read as an API change.
    #[test]
    fn reformatting_is_not_an_api_change() {
        let diff = "\
-pub fn parse(s: &str, n: usize) -> u8 {
+pub fn parse(
+    s: &str,
+    n: usize,
+) -> u8 {
";
        let gone: Vec<String> = public_items(diff, '-')
            .difference(&public_items(diff, '+'))
            .cloned()
            .collect();
        assert!(gone.is_empty(), "unexpected: {gone:?}");
    }

    /// Demoting a public item to private is an API change.
    #[test]
    fn making_an_item_private_is_detected() {
        let diff = "-pub struct Config {\n+struct Config {\n";
        let gone: Vec<String> = public_items(diff, '-')
            .difference(&public_items(diff, '+'))
            .cloned()
            .collect();
        assert_eq!(gone, vec!["struct Config".to_string()]);
    }

    /// Diff headers start with --- / +++ and must never be parsed as items.
    #[test]
    fn diff_headers_are_ignored() {
        let diff = "--- a/pub fn nope.rs\n+++ b/pub fn nope.rs\n";
        assert!(public_items(diff, '-').is_empty());
        assert!(public_items(diff, '+').is_empty());
    }
}
