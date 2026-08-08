//! The gates themselves.
//!
//! Ordering matters: cheap and independent checks first, then `check` as the
//! fail-fast compile gate. If `check` fails there is no point running tests or
//! clippy — they would rediscover the same errors and bury them in duplicates.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use regex::Regex;
use serde::Serialize;

use crate::cargo_json;
use crate::compact::{compact, CompactOptions, Compacted};
use crate::config::Config;
use crate::proc;
use crate::testparse::{self, TestOutcome};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Passed,
    Failed,
    Skipped,
    TimedOut,
    Error,
}

impl Status {
    pub fn is_failure(self) -> bool {
        matches!(self, Status::Failed | Status::TimedOut | Status::Error)
    }
}

#[derive(Debug, Serialize)]
pub struct GateOutcome {
    pub name: &'static str,
    pub status: Status,
    pub duration_ms: u128,
    pub detail: Detail,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Detail {
    Diagnostics(Compacted),
    Tests(TestOutcome),
    Fmt { files: Vec<String> },
    Policy { violations: Vec<Violation> },
    Error { message: String },
}

#[derive(Debug, Clone, Serialize)]
pub struct Violation {
    pub rule: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub detail: String,
}

pub struct Workspace {
    pub root: PathBuf,
    pub manifest: PathBuf,
    /// (package name, dependency names) for workspace members only.
    pub member_deps: Vec<(String, Vec<String>)>,
}

/// Resolves the workspace via `cargo metadata`, which handles workspace
/// inheritance and virtual manifests correctly — parsing Cargo.toml by hand
/// does not.
pub fn load_workspace(manifest: &Path, cfg: &Config) -> Result<Workspace> {
    let mut cmd = Command::new("cargo");
    cmd.args(["metadata", "--format-version=1", "--no-deps"])
        .arg("--manifest-path")
        .arg(manifest);
    if cfg.gate.offline {
        cmd.arg("--offline");
    }
    apply_env(&mut cmd, cfg);

    let out = proc::run(cmd, Duration::from_secs(120)).context("running cargo metadata")?;
    if !out.success {
        bail!(
            "cargo metadata failed:\n{}",
            out.stderr.lines().take(20).collect::<Vec<_>>().join("\n")
        );
    }

    let value: serde_json::Value =
        serde_json::from_str(&out.stdout).context("parsing cargo metadata")?;

    let root = value["workspace_root"]
        .as_str()
        .context("cargo metadata had no workspace_root")?;

    let mut member_deps = Vec::new();
    if let Some(packages) = value["packages"].as_array() {
        for pkg in packages {
            let name = pkg["name"].as_str().unwrap_or_default().to_string();
            let deps = pkg["dependencies"]
                .as_array()
                .map(|ds| {
                    ds.iter()
                        // dev-dependencies never ship, so they are not a
                        // supply-chain concern for the generated product.
                        .filter(|d| d["kind"].as_str() != Some("dev"))
                        .filter_map(|d| d["name"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            member_deps.push((name, deps));
        }
    }

    Ok(Workspace {
        root: PathBuf::from(root),
        manifest: manifest.to_path_buf(),
        member_deps,
    })
}

fn apply_env(cmd: &mut Command, cfg: &Config) {
    for (k, v) in &cfg.gate.env {
        cmd.env(k, v);
    }
    // Colour codes would be dead weight in a model's context window.
    cmd.env("CARGO_TERM_COLOR", "never");
    cmd.env("NO_COLOR", "1");
}

fn cargo(sub: &str, ws: &Workspace, cfg: &Config) -> Command {
    let mut cmd = Command::new("cargo");
    cmd.arg(sub);
    cmd.arg("--manifest-path").arg(&ws.manifest);
    if cfg.gate.workspace {
        cmd.arg("--workspace");
    }
    if cfg.gate.all_features {
        cmd.arg("--all-features");
    } else if !cfg.gate.features.is_empty() {
        cmd.arg("--features").arg(cfg.gate.features.join(","));
    }
    if cfg.gate.no_default_features {
        cmd.arg("--no-default-features");
    }
    if cfg.gate.locked {
        cmd.arg("--locked");
    }
    if cfg.gate.offline {
        cmd.arg("--offline");
    }
    cmd.current_dir(&ws.root);
    apply_env(&mut cmd, cfg);
    cmd
}

/// `--all-targets` unless the project asked for something narrower.
fn apply_targets(cmd: &mut Command, cfg: &Config) {
    if cfg.gate.target_args.is_empty() {
        cmd.arg("--all-targets");
    } else {
        cmd.args(&cfg.gate.target_args);
    }
}

fn compact_opts(cfg: &Config, context_lines: usize, max: usize, warnings: bool) -> CompactOptions {
    CompactOptions {
        context_lines,
        max_diagnostics: max,
        scope: cfg.gate.scope.clone(),
        include_warnings: warnings,
    }
}

pub fn run_check(
    ws: &Workspace,
    cfg: &Config,
    baseline: &[String],
    context_lines: usize,
    max: usize,
) -> GateOutcome {
    let mut cmd = cargo("check", ws, cfg);
    apply_targets(&mut cmd, cfg);
    cmd.arg("--message-format=json");

    let out = match proc::run(cmd, cfg.gate.timeout()) {
        Ok(o) => o,
        Err(e) => return error_outcome("check", e),
    };

    if out.timed_out {
        return GateOutcome {
            name: "check",
            status: Status::TimedOut,
            duration_ms: out.duration.as_millis(),
            detail: Detail::Error {
                message: format!("cargo check exceeded {}s", cfg.gate.timeout_secs),
            },
        };
    }

    let raw = cargo_json::parse_stream(&out.stdout);
    let compacted = compact(
        &raw,
        &ws.root,
        baseline,
        &compact_opts(cfg, context_lines, max, false),
    );

    let status = gate_status(out.success, &compacted);

    GateOutcome {
        name: "check",
        status,
        duration_ms: out.duration.as_millis(),
        detail: Detail::Diagnostics(compacted),
    }
}

pub fn run_clippy(
    ws: &Workspace,
    cfg: &Config,
    baseline: &[String],
    context_lines: usize,
    max: usize,
) -> GateOutcome {
    let mut cmd = cargo("clippy", ws, cfg);
    apply_targets(&mut cmd, cfg);
    cmd.arg("--message-format=json");
    cmd.arg("--");
    if cfg.gate.clippy_args.is_empty() {
        cmd.arg("-Dwarnings");
    } else {
        cmd.args(&cfg.gate.clippy_args);
    }

    let out = match proc::run(cmd, cfg.gate.timeout()) {
        Ok(o) => o,
        Err(e) => return error_outcome("clippy", e),
    };

    if out.stderr.contains("no such command")
        || out.stderr.contains("clippy-driver") && !out.success && out.stdout.is_empty()
    {
        return GateOutcome {
            name: "clippy",
            status: Status::Skipped,
            duration_ms: out.duration.as_millis(),
            detail: Detail::Error {
                message: "clippy not installed".into(),
            },
        };
    }

    if out.timed_out {
        return GateOutcome {
            name: "clippy",
            status: Status::TimedOut,
            duration_ms: out.duration.as_millis(),
            detail: Detail::Error {
                message: format!("cargo clippy exceeded {}s", cfg.gate.timeout_secs),
            },
        };
    }

    let raw = cargo_json::parse_stream(&out.stdout);
    // With -Dwarnings lints arrive as errors, but keep warnings too in case the
    // project configured a softer lint level.
    let compacted = compact(
        &raw,
        &ws.root,
        baseline,
        &compact_opts(cfg, context_lines, max, true),
    );

    let status = gate_status(out.success, &compacted);

    GateOutcome {
        name: "clippy",
        status,
        duration_ms: out.duration.as_millis(),
        detail: Detail::Diagnostics(compacted),
    }
}

/// Cargo's exit status is the primary signal — a scope filter can empty the
/// diagnostic list while the build is still broken. The one exception is a
/// fully baselined failure, which means the model introduced nothing new.
fn gate_status(success: bool, compacted: &Compacted) -> Status {
    if success || compacted.only_pre_existing() {
        Status::Passed
    } else {
        Status::Failed
    }
}

/// Files already unformatted at baseline are suppressed, exactly as
/// pre-existing diagnostics are on `check` and `clippy`.
///
/// Three of the bench reference crates are not rustfmt-clean to begin with —
/// textwrap 11 diffs, iterkata 4, arena 2 — in files the model never opens. A
/// gate that blames it for those reports `RESULT: FAIL` on every call forever,
/// which is what 60% of the recorded sweep gate calls were.
pub fn run_fmt(ws: &Workspace, cfg: &Config, baseline: &[String]) -> GateOutcome {
    let mut cmd = Command::new("cargo");
    cmd.arg("fmt")
        .arg("--all")
        .arg("--manifest-path")
        .arg(&ws.manifest);
    cmd.arg("--").arg("--check").arg("--color=never");
    cmd.current_dir(&ws.root);
    apply_env(&mut cmd, cfg);

    let out = match proc::run(cmd, Duration::from_secs(120)) {
        Ok(o) => o,
        Err(e) => return error_outcome("fmt", e),
    };

    if out.stderr.contains("no such command") || out.stderr.contains("not installed") {
        return GateOutcome {
            name: "fmt",
            status: Status::Skipped,
            duration_ms: out.duration.as_millis(),
            detail: Detail::Error {
                message: "rustfmt not installed".into(),
            },
        };
    }

    // rustfmt 1.x wrote "Diff in /abs/path at line N:"; current versions write
    // "Diff in /abs/path:N:". Accept both.
    let re = Regex::new(r"Diff in (.+?)(?: at line |:)\d+:").expect("valid regex");
    let mut files: Vec<String> = re
        .captures_iter(&out.stdout)
        .map(|c| {
            let p = Path::new(&c[1]);
            p.strip_prefix(&ws.root).unwrap_or(p).display().to_string()
        })
        .collect();
    files.sort();
    files.dedup();
    let suppressed = files.len();
    files.retain(|f| !baseline.iter().any(|k| k == &format!("fmt:{f}")));
    let suppressed = suppressed - files.len();

    GateOutcome {
        name: "fmt",
        // Pass when nothing SURVIVES the baseline, not when rustfmt exited
        // zero: the whole point is that the crate was already dirty.
        status: if files.is_empty() {
            let _ = suppressed;
            Status::Passed
        } else {
            Status::Failed
        },
        duration_ms: out.duration.as_millis(),
        detail: Detail::Fmt { files },
    }
}

pub fn run_test(ws: &Workspace, cfg: &Config, max_failures: usize) -> GateOutcome {
    let mut cmd = cargo("test", ws, cfg);

    // Without this, cargo stops after the first test binary that fails and
    // never runs the rest, so those tests never appear in the parsed totals.
    // The pass ratio is then computed against a denominator that shrinks
    // precisely when the model does badly. Measured on `hex`: a run that broke
    // the lib target scored 6/14, while a run that passed it scored 27/27 —
    // the 13 integration and doc tests simply vanished from the worse run.
    cmd.arg("--no-fail-fast");

    if !cfg.gate.test_args.is_empty() {
        cmd.args(&cfg.gate.test_args);
    }
    if let Some(filter) = &cfg.gate.test_filter {
        cmd.arg(filter);
    }

    let out = match proc::run(cmd, cfg.gate.test_timeout()) {
        Ok(o) => o,
        Err(e) => return error_outcome("test", e),
    };

    // libtest writes results to stdout, panics to stderr; both matter.
    let combined = format!("{}\n{}", out.stdout, out.stderr);
    let mut outcome = testparse::parse(&combined, max_failures);
    outcome.timed_out = out.timed_out;

    // A timeout that says only "something hung" is nearly useless. Enumerating
    // the tests costs one extra (non-executing) invocation and lets us name the
    // ones that never reported.
    if out.timed_out {
        outcome.unfinished = list_tests(ws, cfg)
            .into_iter()
            .filter(|name| !outcome.completed.contains(name))
            .collect();
    }

    let status = if out.timed_out {
        Status::TimedOut
    } else if out.success {
        Status::Passed
    } else {
        Status::Failed
    };

    GateOutcome {
        name: "test",
        status,
        duration_ms: out.duration.as_millis(),
        detail: Detail::Tests(outcome),
    }
}

/// `cargo test -- --list` enumerates without running, so it is safe even when
/// the suite deadlocks. Best-effort: an empty result just means no names.
fn list_tests(ws: &Workspace, cfg: &Config) -> Vec<String> {
    let mut cmd = cargo("test", ws, cfg);
    cmd.arg("--").arg("--list");

    let Ok(out) = proc::run(cmd, Duration::from_secs(60)) else {
        return Vec::new();
    };
    if out.timed_out {
        return Vec::new();
    }

    let re = Regex::new(r"(?m)^(\S+): test$").expect("valid regex");
    re.captures_iter(&out.stdout)
        .map(|c| c[1].to_string())
        .collect()
}

pub fn run_policy(ws: &Workspace, cfg: &Config) -> GateOutcome {
    let start = std::time::Instant::now();
    let mut violations = Vec::new();

    // Dependency allowlist.
    if !cfg.policy.allowed_dependencies.is_empty() {
        for (pkg, deps) in &ws.member_deps {
            for dep in deps {
                if !cfg.policy.allowed_dependencies.contains(dep) {
                    violations.push(Violation {
                        rule: "unapproved-dependency".into(),
                        file: None,
                        line: None,
                        detail: format!(
                            "`{pkg}` depends on `{dep}`, which is not in the allowlist"
                        ),
                    });
                }
            }
        }
    }

    // Source scans.
    let scan_unsafe = cfg.policy.forbid_unsafe;
    let patterns = &cfg.policy.forbid_patterns;
    if !patterns.is_empty() || scan_unsafe {
        for dir in &cfg.policy.scan_paths {
            let base = ws.root.join(dir);
            for file in walk_rust_files(&base) {
                let Ok(text) = std::fs::read_to_string(&file) else {
                    continue;
                };
                let rel = file
                    .strip_prefix(&ws.root)
                    .unwrap_or(&file)
                    .display()
                    .to_string();

                for (idx, line) in text.lines().enumerate() {
                    // Blank out string literals before looking for comments, or
                    // a "//" inside a string would truncate real code.
                    let stripped = strip_literals(line);
                    let code = stripped.split("//").next().unwrap_or(&stripped);

                    for pat in patterns {
                        if code.contains(pat.as_str()) {
                            violations.push(Violation {
                                rule: "placeholder".into(),
                                file: Some(rel.clone()),
                                line: Some(idx + 1),
                                detail: format!("contains `{pat}`"),
                            });
                        }
                    }
                    if scan_unsafe && code.contains("unsafe ") {
                        violations.push(Violation {
                            rule: "unsafe".into(),
                            file: Some(rel.clone()),
                            line: Some(idx + 1),
                            detail: "unsafe block or fn where policy forbids it".into(),
                        });
                    }
                }
            }
        }
    }

    let status = if violations.is_empty() {
        Status::Passed
    } else {
        Status::Failed
    };
    GateOutcome {
        name: "policy",
        status,
        duration_ms: start.elapsed().as_millis(),
        detail: Detail::Policy { violations },
    }
}

/// Replaces the contents of string and char literals with spaces so a policy
/// scan does not flag `"todo!"` appearing as data. Line-scoped, so a literal
/// spanning lines is not tracked — acceptable for a lint-grade check.
fn strip_literals(line: &str) -> String {
    let bytes: Vec<char> = line.chars().collect();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;

    while i < bytes.len() {
        let c = bytes[i];

        // Raw string: r"..." or r#"..."# with any number of hashes.
        if c == 'r' && i + 1 < bytes.len() {
            let mut j = i + 1;
            let mut hashes = 0;
            while j < bytes.len() && bytes[j] == '#' {
                hashes += 1;
                j += 1;
            }
            if j < bytes.len() && bytes[j] == '"' {
                out.push('r');
                for _ in 0..hashes {
                    out.push(' ');
                }
                out.push(' ');
                j += 1;
                // Scan for the closing quote followed by the same hash count.
                while j < bytes.len() {
                    if bytes[j] == '"' {
                        let mut k = j + 1;
                        let mut seen = 0;
                        while k < bytes.len() && bytes[k] == '#' && seen < hashes {
                            seen += 1;
                            k += 1;
                        }
                        if seen == hashes {
                            for _ in 0..=hashes {
                                out.push(' ');
                            }
                            j = k;
                            break;
                        }
                    }
                    out.push(' ');
                    j += 1;
                }
                i = j;
                continue;
            }
        }

        if c == '"' || c == '\'' {
            let quote = c;
            out.push(' ');
            i += 1;
            while i < bytes.len() {
                if bytes[i] == '\\' {
                    out.push(' ');
                    i += 2;
                    if i <= bytes.len() {
                        out.push(' ');
                    }
                    continue;
                }
                if bytes[i] == quote {
                    out.push(' ');
                    i += 1;
                    break;
                }
                out.push(' ');
                i += 1;
            }
            continue;
        }

        out.push(c);
        i += 1;
    }
    out
}

fn walk_rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name();
                if name == "target" || name == ".git" {
                    continue;
                }
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    out.sort();
    out
}

fn error_outcome(name: &'static str, e: anyhow::Error) -> GateOutcome {
    GateOutcome {
        name,
        status: Status::Error,
        duration_ms: 0,
        detail: Detail::Error {
            message: format!("{e:#}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::strip_literals;

    #[test]
    fn blanks_string_contents() {
        assert!(!strip_literals(r#"    "todo!".into(),"#).contains("todo!"));
        assert!(strip_literals(r#"let x = todo!();"#).contains("todo!"));
    }

    #[test]
    fn handles_raw_strings() {
        assert!(!strip_literals(r##"let s = r#"todo!()"#;"##).contains("todo!"));
    }

    #[test]
    fn keeps_code_after_a_literal() {
        let out = strip_literals(r#"foo("a"); todo!()"#);
        assert!(out.contains("foo("));
        assert!(out.contains("todo!"));
    }

    #[test]
    fn slash_inside_string_is_not_a_comment() {
        let out = strip_literals(r#"let url = "http://x"; todo!()"#);
        assert!(out.split("//").next().unwrap().contains("todo!"));
    }
}
