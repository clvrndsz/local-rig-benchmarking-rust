//! rust-drive — fills a crate's `todo!()` functions, one pi session each.
//!
//! Why the loop lives here rather than inside the model:
//!
//! Measured over five `hex` runs with `qwen3:8b`, the model's effective tool
//! vocabulary is two calls — `list_todos` and `fill_fn`. `outline` and
//! `rust_read` were never invoked once, and `rust_gate` once in five runs. It
//! also stops early: one run quit at turn 4 having used 7.3k of its 16k
//! context, and a benchmark cell finished with a `todo!()` still in the file.
//! That is a termination problem, not a capability or context one, and
//! rewording the prompt ("you are done when list_todos returns nothing") did
//! not fix it.
//!
//! So control moves out. Each function gets its own session with a fresh
//! context, the driver decides when the work is finished, and a session that
//! gives up early costs one unit instead of the whole crate. This is also what
//! the project always claimed to want — the model only ever handed a task
//! small enough that it can actually do it.
//!
//! The best state reached is snapshotted and restored at the end. One run
//! peaked at 26 of 27 tests passing and then destroyed itself with a body
//! truncated at the output limit; only the wreckage was scored.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use clap::Parser;
use serde::Serialize;
use serde_json::Value;

#[derive(Parser, Debug)]
#[command(name = "rust-drive", about = "Drive a model through a crate's todo!() functions")]
struct Cli {
    /// Crate directory to work in.
    #[arg(long, default_value = ".")]
    dir: PathBuf,

    /// Model id, as named in ~/.pi/agent/models.json.
    #[arg(long, default_value = "qwen3:8b")]
    model: String,

    /// pi provider name.
    #[arg(long, default_value = "desktop")]
    provider: String,

    /// Directory to scan for placeholders.
    #[arg(long, default_value = "src")]
    src: String,

    /// Attempts per function before moving on.
    ///
    /// Sessions are cheap and independent; a second attempt starts from a clean
    /// context and frequently succeeds where the first gave up mid-way.
    #[arg(long, default_value_t = 2)]
    attempts: u32,

    /// Wall-clock seconds for a single function's session.
    #[arg(long, default_value_t = 300)]
    unit_timeout: u64,

    /// Total wall-clock budget across all units. 0 disables.
    #[arg(long, default_value_t = 2400)]
    budget: u64,

    /// Kill a session producing no output for this long. 0 disables.
    #[arg(long, default_value_t = 180)]
    wedge_secs: u64,

    /// Where per-unit transcripts are written.
    #[arg(long, default_value = "bench/results")]
    out: PathBuf,

    /// Path to the rust-gate binary.
    #[arg(long, default_value = "rust-gate")]
    gate: String,

    /// Run pi with --no-extensions, leaving only its built-in tools.
    #[arg(long)]
    no_extensions: bool,

    /// Allowlist passed to pi's `--tools`. Empty leaves the default set.
    ///
    /// Exists because prose does not stop a small model reaching for a tool
    /// that cannot work. `prompt-refactor.md` says "Do not use `edit`"; on
    /// logstat qwen3:8b called `edit` fifteen times — fourteen failing on
    /// byte-exact anchor matching — and called the suggested `rust_write`
    /// zero times. A one-shot named instruction is obeyed; a standing policy
    /// about which tool to reach for is not. So withdraw the tool instead.
    ///
    /// The extension API cannot do this under `-p`: `setActiveTools` is
    /// rejected during extension load, and `session_start` does not fire in
    /// print mode. Both verified by probe.
    #[arg(long, default_value = "")]
    tools: String,

    /// Print the work queue and exit without invoking a model.
    #[arg(long)]
    list: bool,

    /// Error-class playbook injected into a retry after a failed compile.
    ///
    /// pi's own answer to skills not being loaded is `/skill:name`, but that is
    /// implemented only in interactive and rpc modes — print mode, which this
    /// uses, has no such command. So the driver force-feeds the relevant
    /// section through `--append-system-prompt` instead. Empty disables.
    #[arg(long, default_value = "~/.agents/skills/rust-repair-loop/ERRORS.md")]
    repair_playbook: String,

    /// Byte cap on injected guidance, so a many-error attempt cannot crowd out
    /// the task itself.
    #[arg(long, default_value_t = 1500)]
    repair_cap: usize,
}

/// Maps a rustc error code to the playbook section that treats it.
///
/// The whole `rust-repair-loop` skill is ~7.5 KB, about 12% of a 16k window;
/// one section is roughly 100 tokens. Injecting only what matches the error
/// actually reported is the difference between help and context pressure.
///
/// Headings look like `### E0502 — cannot borrow ...` and some cover several
/// codes at once (`### E0597 / E0505 / E0716 — does not live long enough`), so
/// every code named in a heading maps to that one section.
fn index_error_playbook(markdown: &str) -> BTreeMap<String, String> {
    static CODE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let code_re = CODE.get_or_init(|| regex::Regex::new(r"\bE\d{4}\b").expect("valid regex"));

    let mut out = BTreeMap::new();
    let mut codes: Vec<String> = Vec::new();
    let mut body = String::new();

    let flush = |codes: &mut Vec<String>, body: &mut String, out: &mut BTreeMap<String, String>| {
        let text = body.trim_end().to_string();
        if !text.is_empty() {
            for c in codes.iter() {
                out.insert(c.clone(), text.clone());
            }
        }
        codes.clear();
        body.clear();
    };

    for line in markdown.lines() {
        if line.starts_with("### ") {
            flush(&mut codes, &mut body, &mut out);
            codes = code_re
                .find_iter(line)
                .map(|m| m.as_str().to_string())
                .collect();
            if !codes.is_empty() {
                body.push_str(line.trim_start_matches("### ").trim());
                body.push('\n');
            }
        } else if line.starts_with("## ") || line.starts_with("# ") {
            // A new top-level group ends the current section.
            flush(&mut codes, &mut body, &mut out);
        } else if !codes.is_empty() {
            body.push_str(line);
            body.push('\n');
        }
    }
    flush(&mut codes, &mut body, &mut out);
    out
}

/// Builds the text appended to the system prompt for a retry.
///
/// Capped so that a unit failing with many distinct errors cannot crowd out the
/// task itself. Returns None when nothing matched — injecting a generic pep
/// talk would be pure context cost.
fn repair_guidance(playbook: &BTreeMap<String, String>, codes: &[String], cap: usize) -> Option<String> {
    let mut seen: Vec<&str> = Vec::new();
    let mut out = String::from(
        "The last attempt did not compile. Guidance for the errors it produced:\n\n",
    );
    for code in codes {
        let Some(section) = playbook.get(code) else {
            continue;
        };
        if seen.contains(&code.as_str()) {
            continue;
        }
        if out.len() + section.len() > cap {
            break;
        }
        seen.push(code);
        out.push_str(section);
        out.push_str("\n\n");
    }
    (!seen.is_empty()).then(|| out.trim_end().to_string())
}

/// How good a working tree is. Ordered: compiling beats not compiling, then
/// more passing tests, then fewer placeholders left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize)]
struct Quality {
    compiles: bool,
    tests_passed: usize,
    /// Stored negated so that derived `Ord` prefers fewer.
    fewer_placeholders: isize,
}

#[derive(Debug, Default, Serialize)]
struct Summary {
    dir: String,
    model: String,
    units_total: usize,
    units_solved: usize,
    sessions: usize,
    tests_passed: usize,
    tests_failed: usize,
    test_ratio: f64,
    placeholders_left: usize,
    compiles: bool,
    restored_from_snapshot: bool,
    /// The run hit its clock, not its limits. Reported so a truncated cell is
    /// never read as the model failing.
    budget_exhausted: bool,
    /// Retries that carried playbook guidance, and which codes it covered.
    /// Recorded so the effect is auditable rather than assumed.
    guidance_injections: usize,
    guidance_codes: Vec<String>,
    /// Every session, guided or not. The raw material for a payoff rate.
    attempts_log: Vec<AttemptRecord>,
    wall_seconds: f64,
    tool_calls: BTreeMap<String, usize>,
    units: Vec<UnitResult>,
}

#[derive(Debug, Serialize)]
struct UnitResult {
    function: String,
    file: String,
    attempts: u32,
    solved: bool,
    seconds: f64,
}

/// One session's outcome, with whatever guidance it was given.
///
/// Recorded per *attempt* rather than per unit because that is the unit of the
/// question "did the skill pay for itself": the payoff is a rate — guided
/// attempts that succeeded against unguided ones — not a score difference,
/// which task variance (43–96% on hex alone) would swamp at any n this
/// hardware can reach.
#[derive(Debug, Serialize)]
struct AttemptRecord {
    function: String,
    attempt: u32,
    /// Which skill supplied the injected text, if any.
    guided_by: Option<String>,
    guidance_codes: Vec<String>,
    guidance_bytes: usize,
    /// "solved" | "broke_build" | "still_open"
    outcome: String,
    compiles_after: bool,
    tests_after: usize,
    seconds: f64,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let dir = cli.dir.canonicalize().unwrap_or_else(|_| cli.dir.clone());

    if cli.list {
        for unit in todo_functions(&dir, &cli.src)? {
            println!("{}:{}  {}", unit.file, unit.line, unit.name);
        }
        return Ok(());
    }

    std::fs::create_dir_all(&cli.out)?;
    let start = Instant::now();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();

    let mut summary = Summary {
        dir: dir.display().to_string(),
        model: cli.model.clone(),
        ..Default::default()
    };

    let playbook = if cli.repair_playbook.trim().is_empty() {
        BTreeMap::new()
    } else {
        let path = expand_tilde(&cli.repair_playbook);
        match std::fs::read_to_string(&path) {
            Ok(md) => {
                let idx = index_error_playbook(&md);
                eprintln!("repair playbook: {} codes from {}", idx.len(), path.display());
                idx
            }
            Err(e) => {
                eprintln!("repair playbook unavailable ({}): {e}", path.display());
                BTreeMap::new()
            }
        }
    };

    let snapshot = std::env::temp_dir().join(format!("rust-drive-{stamp}"));
    let mut best = measure(&cli, &dir);
    take_snapshot(&dir, &snapshot)?;
    eprintln!("start: {best:?}");

    // Re-enumerated every pass: implementing one function can reveal or remove
    // others, and the queue is cheap to rebuild.
    let mut attempted: BTreeMap<String, u32> = BTreeMap::new();
    // Error codes from each unit's last failing attempt, so a retry can be
    // given the playbook entry for what actually went wrong.
    let mut last_failure_codes: BTreeMap<String, Vec<String>> = BTreeMap::new();

    // A flat per-task budget truncates deep tasks mid-run, and a truncated cell
    // reads as a capability limit when it is a clock limit. Scale with the work
    // actually found, keeping the caller's value as a floor.
    let discovered = todo_functions(&dir, &cli.src)?.len().max(1) as u64;
    let scaled = discovered * cli.attempts as u64 * cli.unit_timeout;
    let budget = if cli.budget == 0 { 0 } else { cli.budget.max(scaled.min(cli.budget * 6)) };
    if budget != cli.budget {
        eprintln!(
            "budget: {}s -> {budget}s for {discovered} unit(s) x {} attempt(s)",
            cli.budget, cli.attempts
        );
    }

    loop {
        if budget > 0 && start.elapsed().as_secs() >= budget {
            eprintln!("budget exhausted after {}s", start.elapsed().as_secs());
            summary.budget_exhausted = true;
            break;
        }

        let queue = todo_functions(&dir, &cli.src)?;
        summary.units_total = summary.units_total.max(queue.len() + summary.units_solved);

        let Some(unit) = queue
            .into_iter()
            .find(|u| attempted.get(&u.name).copied().unwrap_or(0) < cli.attempts)
        else {
            break;
        };

        let tries = attempted.entry(unit.name.clone()).or_insert(0);
        *tries += 1;
        let attempt_no = *tries;

        let unit_start = Instant::now();
        eprintln!(
            "\n── {} ({}:{}) attempt {}/{} ──",
            unit.name, unit.file, unit.line, attempt_no, cli.attempts
        );

        let transcript = cli.out.join(format!(
            "{stamp}-drive-{}-{}-{attempt_no}.jsonl",
            sanitize(&cli.model),
            sanitize(&unit.name)
        ));
        // A retry carries the playbook entry for exactly the errors the
        // previous attempt produced. The codes come from that attempt, not from
        // the tree as it stands now: a regressing attempt is rolled back before
        // the retry, so reading the gate here would see a clean baseline and
        // find nothing to say. The first attempt gets no guidance — advice
        // about an error that has not happened is pure context cost.
        let mut injected_codes: Vec<String> = Vec::new();
        let guidance = if attempt_no > 1 && !playbook.is_empty() {
            let codes = last_failure_codes.get(&unit.name).cloned().unwrap_or_default();
            repair_guidance(&playbook, &codes, cli.repair_cap).inspect(|g| {
                eprintln!(
                    "  injecting {} bytes of guidance for {}",
                    g.len(),
                    codes.join(", ")
                );
                summary.guidance_injections += 1;
                injected_codes = codes
                    .iter()
                    .filter(|c| playbook.contains_key(*c))
                    .cloned()
                    .collect();
                for c in &injected_codes {
                    if !summary.guidance_codes.contains(c) {
                        summary.guidance_codes.push(c.clone());
                    }
                }
            })
        } else {
            None
        };

        let prompt = unit_prompt(&unit);
        run_pi(&cli, &dir, &prompt, &transcript, guidance.as_deref())?;
        summary.sessions += 1;
        if let Err(e) = compact_transcript(&transcript) {
            eprintln!("  warning: could not compact transcript: {e}");
        }
        collect_tool_calls(&transcript, &mut summary.tool_calls);

        let gate_after = gate_json(&cli, &dir);
        let now = quality_of(&gate_after);
        let placeholder_gone = !has_placeholder(&dir, &cli.src, &unit)?;

        // A unit is done only when the placeholder is gone *and* the crate
        // still builds. Accepting "placeholder gone" alone let a model delete
        // `todo!()`, write code that does not compile, and be recorded as
        // solved — which also meant the unit never retried, so repair guidance
        // could never fire. Measured on semver: units_solved 3/3 with all three
        // placeholders still present after the rollback.
        let solved = placeholder_gone && now.compiles;
        eprintln!(
            "  {} -> {now:?}",
            match (placeholder_gone, now.compiles) {
                (true, true) => "filled",
                (true, false) => "filled but broke the build",
                _ => "still open",
            }
        );

        if now > best {
            best = now;
            take_snapshot(&dir, &snapshot)?;
            eprintln!("  new best, snapshotted");
        } else if now < best {
            // Roll back before the next attempt or unit, so work continues from
            // the best known tree rather than from wreckage. Without this one
            // bad fill poisons every unit after it.
            restore_snapshot(&snapshot, &dir)?;
            eprintln!("  regressed — rolled back to best");
        }

        if !solved {
            // Captured before the rollback above, from the failing tree.
            let codes = error_codes(&gate_after);
            if !codes.is_empty() {
                last_failure_codes.insert(unit.name.clone(), codes);
            }
        }

        summary.attempts_log.push(AttemptRecord {
            function: unit.name.clone(),
            attempt: attempt_no,
            guided_by: guidance.as_ref().map(|_| "rust-repair-loop".to_string()),
            guidance_codes: injected_codes,
            guidance_bytes: guidance.as_ref().map_or(0, |g| g.len()),
            outcome: match (placeholder_gone, now.compiles) {
                (true, true) => "solved",
                (true, false) => "broke_build",
                _ => "still_open",
            }
            .to_string(),
            compiles_after: now.compiles,
            tests_after: now.tests_passed,
            seconds: unit_start.elapsed().as_secs_f64(),
        });

        if solved {
            summary.units_solved += 1;
            summary.units.push(UnitResult {
                function: unit.name.clone(),
                file: unit.file.clone(),
                attempts: attempt_no,
                solved: true,
                seconds: unit_start.elapsed().as_secs_f64(),
            });
        } else if attempt_no >= cli.attempts {
            summary.units.push(UnitResult {
                function: unit.name.clone(),
                file: unit.file.clone(),
                attempts: attempt_no,
                solved: false,
                seconds: unit_start.elapsed().as_secs_f64(),
            });
        }
    }

    // The final tree is not necessarily the best one seen.
    let final_quality = measure(&cli, &dir);
    if final_quality < best {
        restore_snapshot(&snapshot, &dir)?;
        summary.restored_from_snapshot = true;
        eprintln!("\nfinal state was worse than best seen — restored snapshot");
    }
    let _ = std::fs::remove_dir_all(&snapshot);

    let final_gate = gate_json(&cli, &dir);
    summary.tests_passed = gate_usize(&final_gate, "test", "passed");
    summary.tests_failed = gate_usize(&final_gate, "test", "failed");
    let total = summary.tests_passed + summary.tests_failed;
    summary.test_ratio = if total == 0 {
        0.0
    } else {
        summary.tests_passed as f64 / total as f64
    };
    summary.placeholders_left = placeholder_count(&final_gate);
    summary.compiles = gate_status(&final_gate, "check") == Some("passed");
    summary.wall_seconds = start.elapsed().as_secs_f64();

    println!("{}", serde_json::to_string_pretty(&summary)?);
    eprintln!(
        "\n{}/{} units, tests {}/{}, {} placeholders left, {:.0}s",
        summary.units_solved,
        summary.units_total,
        summary.tests_passed,
        total,
        summary.placeholders_left,
        summary.wall_seconds
    );
    Ok(())
}

#[derive(Debug, Clone)]
struct Unit {
    name: String,
    file: String,
    line: usize,
}

/// The prompt for a single function.
///
/// Deliberately built from the two tools the model actually calls. It is told
/// to reach for `outline` only in the one situation that provably defeats it —
/// a name that does not exist — because a tool mentioned unconditionally is one
/// more thing to ignore.
fn unit_prompt(unit: &Unit) -> String {
    format!(
        "Implement exactly one function: `{name}` in `{file}`. Its body is \
currently `todo!()`.\n\n\
Do this:\n\n\
1. Call `list_todos` to see the signature of `{name}` and the tests that \
define its contract.\n\
2. If those tests are listed, call `rust_read` on that file and line range to \
read the contract before writing anything.\n\
3. Call `fill_fn` with the path, the function name `{name}`, and the body. \
Supply only the statements inside the braces — no signature, no outer braces.\n\
4. `fill_fn` runs `cargo check` and returns the result. If it reports an \
error, call `fill_fn` again on `{name}` with a corrected body until it \
compiles.\n\n\
If a diagnostic says a variant, field, method or type was **not found**, you \
have the wrong name: call `outline` on the file the error points at and use a \
name that exists. Never guess the same kind of name twice.\n\n\
Keep the body short and complete. A body cut off part-way is rejected and \
wastes the attempt.\n\n\
Do not touch any other function. Do not modify tests. Do not use `edit`, \
`write` or `bash` to change files — `fill_fn` is the only way.\n\n\
You are finished when `fill_fn` reports that the check passed.",
        name = unit.name,
        file = unit.file
    )
}

/// Every function whose body still contains a placeholder.
///
/// Walks back from the placeholder to the nearest signature, the same way
/// `list_todos` does, so the driver and the model agree on the work queue.
fn todo_functions(dir: &Path, src: &str) -> Result<Vec<Unit>> {
    let root = dir.join(src);
    let mut out = Vec::new();
    let mut stack = vec![root];
    let mut files = Vec::new();

    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            let name = e.file_name();
            if name == "target" || name == ".git" {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                files.push(p);
            }
        }
    }
    files.sort();

    for file in files {
        let Ok(text) = std::fs::read_to_string(&file) else {
            continue;
        };
        let lines: Vec<&str> = text.lines().collect();
        let rel = file
            .strip_prefix(dir)
            .unwrap_or(&file)
            .display()
            .to_string();

        for (i, line) in lines.iter().enumerate() {
            if !is_placeholder(line) {
                continue;
            }
            // Nearest enclosing signature, searching back a bounded distance.
            let found = (0..=i)
                .rev()
                .take(200)
                .find_map(|j| fn_name_on(lines[j]).map(|n| (j, n)));
            if let Some((j, name)) = found {
                if !out.iter().any(|u: &Unit| u.name == name) {
                    out.push(Unit {
                        name,
                        file: rel.clone(),
                        line: j + 1,
                    });
                }
            }
        }
    }
    Ok(out)
}

fn is_placeholder(line: &str) -> bool {
    let t = line.trim();
    !t.starts_with("//") && (t.contains("todo!(") || t.contains("unimplemented!("))
}

/// The function declared on this line, if it declares one.
///
/// Anchored at the start of the line, which is what keeps prose out: the `hex`
/// kata's hint block contains "this fn and decode_in_slice", and a loose token
/// scan happily reported a function called `and`.
fn fn_name_on(line: &str) -> Option<String> {
    static RE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| {
        regex::Regex::new(
            r#"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)"#,
        )
        .expect("valid regex")
    });
    re.captures(line).map(|c| c[1].to_string())
}

/// Whether the unit's placeholder is still there.
///
/// Takes `src` rather than assuming it: hardcoding `"src"` here while the work
/// queue was built from `--src` would have made the done-check read a different
/// tree than the one being worked on.
fn has_placeholder(dir: &Path, src: &str, unit: &Unit) -> Result<bool> {
    Ok(todo_functions(dir, src)?.iter().any(|u| u.name == unit.name))
}

fn measure(cli: &Cli, dir: &Path) -> Quality {
    quality_of(&gate_json(cli, dir))
}

fn quality_of(v: &Value) -> Quality {
    Quality {
        compiles: gate_status(v, "check") == Some("passed"),
        tests_passed: gate_usize(v, "test", "passed"),
        fewer_placeholders: -(placeholder_count(v) as isize),
    }
}

fn gate_json(cli: &Cli, dir: &Path) -> Value {
    let out = Command::new(&cli.gate)
        .args(["--tier", "full", "--format", "json", "--max-failures", "0"])
        .current_dir(dir)
        .output();
    match out {
        Ok(o) => serde_json::from_slice(&o.stdout).unwrap_or(Value::Null),
        Err(_) => Value::Null,
    }
}

fn gate_of<'a>(v: &'a Value, name: &str) -> Option<&'a Value> {
    v["gates"].as_array()?.iter().find(|g| g["name"] == name)
}

fn gate_status<'a>(v: &'a Value, name: &str) -> Option<&'a str> {
    gate_of(v, name)?["status"].as_str()
}

fn gate_usize(v: &Value, gate: &str, field: &str) -> usize {
    gate_of(v, gate)
        .and_then(|g| g["detail"][field].as_u64())
        .unwrap_or(0) as usize
}

/// Error codes reported by the check gate, in the order rustc emitted them.
///
/// Errors only. A warning is not what the repair playbook is for, and the gate
/// already drops the ones that are artefacts of an unwritten body.
fn error_codes(v: &Value) -> Vec<String> {
    let Some(diags) = gate_of(v, "check").and_then(|g| g["detail"]["diagnostics"].as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for d in diags {
        if d["level"].as_str() != Some("error") {
            continue;
        }
        if let Some(code) = d["code"].as_str() {
            if !out.iter().any(|c| c == code) {
                out.push(code.to_string());
            }
        }
    }
    out
}

fn placeholder_count(v: &Value) -> usize {
    gate_of(v, "policy")
        .and_then(|g| g["detail"]["violations"].as_array())
        .map(|vs| vs.iter().filter(|x| x["rule"] == "placeholder").count())
        .unwrap_or(0)
}

fn take_snapshot(dir: &Path, snapshot: &Path) -> Result<()> {
    let _ = std::fs::remove_dir_all(snapshot);
    std::fs::create_dir_all(snapshot)?;
    // tar keeps this to one process and skips the build directory, which is
    // gigabytes and reproducible.
    let status = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "tar -cf - --exclude=target --exclude=.git -C {} . | tar -xf - -C {}",
            shell_quote(dir),
            shell_quote(snapshot)
        ))
        .status()
        .context("snapshotting")?;
    anyhow::ensure!(status.success(), "snapshot failed");
    Ok(())
}

fn restore_snapshot(snapshot: &Path, dir: &Path) -> Result<()> {
    let status = Command::new("sh")
        .arg("-c")
        .arg(format!(
            "tar -cf - -C {} . | tar -xf - -C {}",
            shell_quote(snapshot),
            shell_quote(dir)
        ))
        .status()
        .context("restoring snapshot")?;
    anyhow::ensure!(status.success(), "restore failed");
    Ok(())
}

fn shell_quote(p: &Path) -> String {
    format!("'{}'", p.display().to_string().replace('\'', r"'\''"))
}

fn run_pi(
    cli: &Cli,
    dir: &Path,
    prompt: &str,
    transcript: &Path,
    append_system: Option<&str>,
) -> Result<()> {
    let file = std::fs::File::create(transcript)?;

    let mut cmd = Command::new("timeout");
    cmd.arg(cli.unit_timeout.to_string())
        .args(["npx", "--yes", "@mariozechner/pi-coding-agent"])
        .args(["--provider", &cli.provider, "--model", &cli.model])
        .args(if cli.no_extensions { vec!["--no-extensions"] } else { vec![] });
    if !cli.tools.trim().is_empty() {
        cmd.arg("--tools").arg(cli.tools.trim());
    }
    if let Some(text) = append_system {
        cmd.arg("--append-system-prompt").arg(text);
    }
    cmd.args(["--mode", "json", "--no-session", "-p"])
        .arg(prompt)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::null());

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }

    let mut child = cmd.spawn().context("running pi")?;
    let pid = child.id();
    let mut last_len = 0u64;
    let mut last_growth = Instant::now();

    loop {
        if child.try_wait()?.is_some() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(2));
        let len = std::fs::metadata(transcript).map(|m| m.len()).unwrap_or(0);
        if len != last_len {
            last_len = len;
            last_growth = Instant::now();
        } else if cli.wedge_secs > 0
            && last_growth.elapsed() >= Duration::from_secs(cli.wedge_secs)
        {
            eprintln!("  no output for {}s — killing session", cli.wedge_secs);
            kill_group(pid);
            let _ = child.wait();
            return Ok(());
        }
    }
}

#[cfg(unix)]
fn kill_group(pid: u32) {
    let _ = Command::new("kill")
        .args(["-KILL", &format!("-{pid}")])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

#[cfg(not(unix))]
fn kill_group(_pid: u32) {}

/// Shrinks a finished transcript to the events anything downstream reads.
///
/// pi emits one `message_update` per streamed token, each carrying the *entire*
/// partial message, so a long reasoning trace grows quadratically — a single
/// `hex` unit produced a **126 MB** file. Only the last one is worth keeping,
/// for its cumulative usage counts; every event the metrics parse
/// (`turn_start`, `tool_execution_start`, `tool_execution_end`) lives at the
/// top level and is preserved untouched.
fn compact_transcript(path: &Path) -> Result<()> {
    use std::io::{BufRead, BufWriter, Write};

    let Ok(file) = std::fs::File::open(path) else {
        return Ok(());
    };
    let reader = std::io::BufReader::new(file);

    let mut kept: Vec<String> = Vec::new();
    let mut last_update: Option<String> = None;
    // Anchored rather than a substring search: a tool argument could in
    // principle quote this text, and dropping a tool event would corrupt the
    // metrics. pi writes `type` first on every line.
    for line in reader.lines().map_while(Result::ok) {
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
    {
        let mut w = BufWriter::new(std::fs::File::create(&tmp)?);
        for line in &kept {
            writeln!(w, "{line}")?;
        }
        w.flush()?;
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn collect_tool_calls(transcript: &Path, into: &mut BTreeMap<String, usize>) {
    let Ok(text) = std::fs::read_to_string(transcript) else {
        return;
    };
    for line in text.lines() {
        if !line.trim_start().starts_with('{') {
            continue;
        }
        let Ok(v): Result<Value, _> = serde_json::from_str(line) else {
            continue;
        };
        if v["type"] == "tool_execution_start" {
            if let Some(n) = v["toolName"].as_str() {
                *into.entry(n.to_string()).or_insert(0) += 1;
            }
        }
    }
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

fn sanitize(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_function_name_on_a_signature() {
        assert_eq!(fn_name_on("fn val(bytes: &[u8]) -> u8 {").as_deref(), Some("val"));
        assert_eq!(
            fn_name_on("pub fn decode_to_slice<T: AsRef<[u8]>>(d: T) {").as_deref(),
            Some("decode_to_slice")
        );
        assert_eq!(fn_name_on("    pub async fn go() {").as_deref(), Some("go"));
        assert_eq!(fn_name_on("let x = 1;"), None);
        // `fn` must be a token, not a fragment.
        assert_eq!(fn_name_on("static CONFN: u8 = 0;"), None);
        // Prose in a hint block is not a declaration. This exact line made the
        // driver report a function called `and`.
        assert_eq!(
            fn_name_on("    //   - grr on `val` -> both call sites (this fn and decode_in_slice);"),
            None
        );
        assert_eq!(fn_name_on("/// Calls fn helper internally"), None);
    }

    #[test]
    fn placeholder_in_a_comment_does_not_count() {
        assert!(is_placeholder("    todo!()"));
        assert!(is_placeholder("    unimplemented!(\"later\")"));
        assert!(!is_placeholder("    // todo!() one day"));
        assert!(!is_placeholder("    let x = 1;"));
    }

    const PLAYBOOK: &str = "\
# Error-class playbook

Intro prose that belongs to no section.

## Ownership and borrowing

### E0502 — cannot borrow as mutable
End the immutable borrow before mutating.

### E0597 / E0505 / E0716 — does not live long enough
Shorten the borrow.

## Traits and types

### E0308 — mismatched types
Read the expected type.

## Async

### Future is not `Send`
Not code-indexed.
";

    #[test]
    fn indexes_sections_by_code() {
        let idx = index_error_playbook(PLAYBOOK);
        assert!(idx["E0502"].contains("End the immutable borrow"));
        assert!(idx["E0308"].contains("Read the expected type"));
        // The heading itself is kept — it names the error in words.
        assert!(idx["E0502"].starts_with("E0502 — cannot borrow as mutable"));
    }

    /// One heading covering several codes must be reachable from each of them.
    #[test]
    fn multi_code_headings_map_from_every_code() {
        let idx = index_error_playbook(PLAYBOOK);
        for code in ["E0597", "E0505", "E0716"] {
            assert!(idx.contains_key(code), "{code} missing");
            assert!(idx[code].contains("Shorten the borrow"));
        }
    }

    /// A `##` group boundary must end the previous section, and a heading with
    /// no error code must not be indexed.
    #[test]
    fn section_boundaries_and_uncoded_headings() {
        let idx = index_error_playbook(PLAYBOOK);
        assert!(!idx["E0308"].contains("Future is not"));
        assert!(!idx.values().any(|v| v.contains("Intro prose")));
        assert!(!idx.contains_key("E9999"));
    }

    #[test]
    fn guidance_covers_only_matched_codes_and_respects_the_cap() {
        let idx = index_error_playbook(PLAYBOOK);
        let g = repair_guidance(&idx, &["E0308".into(), "E9999".into()], 1500).unwrap();
        assert!(g.contains("Read the expected type"));
        assert!(!g.contains("End the immutable borrow"));

        // Nothing matched: inject nothing rather than a generic pep talk.
        assert!(repair_guidance(&idx, &["E9999".into()], 1500).is_none());
        // A tiny cap admits nothing, so there is nothing to say.
        assert!(repair_guidance(&idx, &["E0308".into()], 10).is_none());
    }

    /// The real file is the one that matters — a parser that only handles the
    /// fixture is worth nothing.
    #[test]
    fn indexes_the_real_playbook_if_present() {
        let path = expand_tilde("~/.agents/skills/rust-repair-loop/ERRORS.md");
        let Ok(md) = std::fs::read_to_string(&path) else {
            return; // skill not installed in this environment
        };
        let idx = index_error_playbook(&md);
        for code in ["E0502", "E0382", "E0499", "E0597", "E0277", "E0599", "E0308", "E0106"] {
            assert!(idx.contains_key(code), "{code} not indexed from the real file");
        }
    }

    /// Compiling outranks passing tests, which outranks having fewer stubs.
    #[test]
    fn quality_orders_compiling_first() {
        let broken_but_full = Quality { compiles: false, tests_passed: 26, fewer_placeholders: 0 };
        let compiles_fewer_tests = Quality { compiles: true, tests_passed: 12, fewer_placeholders: 0 };
        assert!(compiles_fewer_tests > broken_but_full);

        let more_tests = Quality { compiles: true, tests_passed: 26, fewer_placeholders: -1 };
        assert!(more_tests > compiles_fewer_tests);
    }
}
