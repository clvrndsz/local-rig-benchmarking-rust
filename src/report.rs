//! Rendering.
//!
//! The `model` format is the one that matters — it is what goes back into a
//! context window, so every line has to earn its tokens.

use std::fmt::Write;

use crate::compact::{CompactDiagnostic, Compacted};
use crate::gates::{Detail, GateOutcome, Status, Violation};
use crate::testparse::TestOutcome;

#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Format {
    /// Compact, token-efficient; intended to be fed back to a model.
    Model,
    /// Same content with a human-facing summary header.
    Text,
    /// Full structured output for a harness to consume.
    Json,
}

pub fn render(gates: &[GateOutcome], format: Format) -> String {
    match format {
        Format::Json => serde_json::to_string_pretty(&Summary::new(gates))
            .unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}")),
        Format::Model => render_model(gates, false),
        Format::Text => render_model(gates, true),
    }
}

#[derive(serde::Serialize)]
struct Summary<'a> {
    passed: bool,
    gates: &'a [GateOutcome],
}

impl<'a> Summary<'a> {
    fn new(gates: &'a [GateOutcome]) -> Self {
        Self {
            passed: all_passed(gates),
            gates,
        }
    }
}

pub fn all_passed(gates: &[GateOutcome]) -> bool {
    !gates.iter().any(|g| g.status.is_failure())
}

fn status_word(s: Status) -> &'static str {
    match s {
        Status::Passed => "ok",
        Status::Failed => "FAILED",
        Status::Skipped => "skipped",
        Status::TimedOut => "TIMED OUT",
        Status::Error => "ERROR",
    }
}

fn render_model(gates: &[GateOutcome], verbose: bool) -> String {
    let mut out = String::new();

    if verbose {
        let line = gates
            .iter()
            .map(|g| format!("{} {}", g.name, status_word(g.status)))
            .collect::<Vec<_>>()
            .join(", ");
        let _ = writeln!(out, "{line}\n");
    }

    for gate in gates {
        // Passing gates get one line; there is nothing to act on.
        if gate.status == Status::Passed {
            if verbose {
                // Say so when the gate only passed because everything failing
                // was already in the baseline; that is worth knowing.
                let note = match &gate.detail {
                    Detail::Diagnostics(c) if c.only_pre_existing() => {
                        format!(" ({} pre-existing suppressed)", c.suppressed_by_baseline)
                    }
                    _ => String::new(),
                };
                let _ = writeln!(
                    out,
                    "GATE {} ok ({}ms){}",
                    gate.name, gate.duration_ms, note
                );
            }
            continue;
        }
        if gate.status == Status::Skipped && !verbose {
            continue;
        }

        let _ = writeln!(
            out,
            "GATE {} {} ({}ms)",
            gate.name,
            status_word(gate.status),
            gate.duration_ms
        );

        match &gate.detail {
            Detail::Diagnostics(c) => render_diagnostics(&mut out, c),
            Detail::Tests(t) => render_tests(&mut out, t),
            Detail::Fmt { files } => render_fmt(&mut out, files),
            Detail::Policy { violations } => render_policy(&mut out, violations),
            Detail::Error { message } => {
                let _ = writeln!(out, "  {message}");
            }
        }
        out.push('\n');
    }

    if out.is_empty() {
        out.push_str("all gates passed\n");
    } else {
        let _ = writeln!(
            out,
            "RESULT: {}",
            if all_passed(gates) { "PASS" } else { "FAIL" }
        );
    }
    out
}

fn render_diagnostics(out: &mut String, c: &Compacted) {
    for d in &c.diagnostics {
        render_one(out, d);
    }

    let mut notes = Vec::new();
    notes.push(format!(
        "{} error{}, {} warning{}",
        c.total_errors,
        if c.total_errors == 1 { "" } else { "s" },
        c.total_warnings,
        if c.total_warnings == 1 { "" } else { "s" }
    ));
    if c.truncated > 0 {
        notes.push(format!("{} more not shown", c.truncated));
    }
    if c.suppressed_by_baseline > 0 {
        notes.push(format!(
            "{} pre-existing suppressed",
            c.suppressed_by_baseline
        ));
    }
    if c.suppressed_by_scope > 0 {
        notes.push(format!("{} out of scope", c.suppressed_by_scope));
    }
    if c.suppressed_as_stub_noise > 0 {
        notes.push(format!(
            "{} from unwritten bodies",
            c.suppressed_as_stub_noise
        ));
    }
    let _ = writeln!(out, "  [{}]", notes.join("; "));
}

fn render_one(out: &mut String, d: &CompactDiagnostic) {
    let code = d
        .code
        .as_deref()
        .map(|c| format!("[{c}]"))
        .unwrap_or_default();
    let _ = write!(out, "\n{}{} {}", d.level, code, d.message);
    if d.occurrences > 1 {
        let _ = write!(out, " (x{})", d.occurrences);
    }
    out.push('\n');

    if let (Some(f), Some(l)) = (&d.file, d.line) {
        let col = d.column.map(|c| format!(":{c}")).unwrap_or_default();
        let _ = writeln!(out, "  {f}:{l}{col}");
    }

    // Right-align line numbers so the source column stays readable.
    let width = d
        .context
        .iter()
        .map(|c| c.number.to_string().len())
        .max()
        .unwrap_or(1);
    for line in &d.context {
        let marker = if line.primary { '>' } else { ' ' };
        let _ = writeln!(
            out,
            "  {marker} {:>width$} | {}",
            line.number,
            line.text,
            width = width
        );
    }

    if let Some(label) = &d.label {
        let _ = writeln!(out, "  ^ {label}");
    }
    for s in &d.secondary {
        match &s.label {
            Some(l) => {
                let _ = writeln!(out, "  also: {}:{} {}", s.file, s.line, l);
            }
            None => {
                let _ = writeln!(out, "  also: {}:{}", s.file, s.line);
            }
        }
    }
    // The declaration rustc pointed at but declined to quote. This is the line
    // that stops a reader guessing variant names.
    if let Some(def) = &d.definition {
        let _ = writeln!(out, "  {}:{} declares:", def.file, def.line);
        for l in &def.lines {
            let _ = writeln!(out, "  | {}", l.trim_end());
        }
        if def.truncated {
            let _ = writeln!(out, "  | ...");
        }
    }
    for h in &d.help {
        let _ = writeln!(out, "  help: {h}");
    }
    if let Some(s) = &d.suggestion {
        // Multi-line suggestions are common for trait imports; keep them short.
        let flat: String = s.lines().take(3).collect::<Vec<_>>().join(" / ");
        let _ = writeln!(out, "  suggested: {flat}");
    }
}

fn render_tests(out: &mut String, t: &TestOutcome) {
    if t.timed_out {
        let _ = writeln!(
            out,
            "  test run timed out — likely a deadlock or infinite loop"
        );
        if !t.unfinished.is_empty() {
            let _ = writeln!(out, "  never returned:");
            for name in t.unfinished.iter().take(10) {
                let _ = writeln!(out, "    {name}");
            }
            if t.unfinished.len() > 10 {
                let _ = writeln!(out, "    ... and {} more", t.unfinished.len() - 10);
            }
        }
        if !t.completed.is_empty() {
            let _ = writeln!(
                out,
                "  {} test(s) completed before the timeout",
                t.completed.len()
            );
        }
    }
    if t.no_results && !t.timed_out {
        let _ = writeln!(out, "  no test results (the test target failed to build)");
        return;
    }

    let _ = writeln!(
        out,
        "  {} passed, {} failed, {} ignored",
        t.passed, t.failed, t.ignored
    );

    for f in &t.failures {
        let loc = f
            .location
            .as_deref()
            .map(|l| format!(" at {l}"))
            .unwrap_or_default();
        let _ = writeln!(out, "\n  FAILED {}{}", f.name, loc);
        for line in f.message.lines().take(12) {
            let _ = writeln!(out, "    {line}");
        }
    }
}

fn render_fmt(out: &mut String, files: &[String]) {
    if files.is_empty() {
        let _ = writeln!(out, "  formatting differs (run `cargo fmt --all`)");
        return;
    }
    let _ = writeln!(out, "  unformatted files (run `cargo fmt --all`):");
    for f in files.iter().take(20) {
        let _ = writeln!(out, "    {f}");
    }
    if files.len() > 20 {
        let _ = writeln!(out, "    ... and {} more", files.len() - 20);
    }
}

fn render_policy(out: &mut String, violations: &[Violation]) {
    for v in violations.iter().take(25) {
        match (&v.file, v.line) {
            (Some(f), Some(l)) => {
                let _ = writeln!(out, "  {} {}:{} — {}", v.rule, f, l, v.detail);
            }
            _ => {
                let _ = writeln!(out, "  {} — {}", v.rule, v.detail);
            }
        }
    }
    if violations.len() > 25 {
        let _ = writeln!(out, "  ... and {} more", violations.len() - 25);
    }
}
