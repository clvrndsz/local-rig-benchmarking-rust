//! Parsing for libtest's human-readable output.
//!
//! `cargo test` has no stable machine-readable format (`--format=json` is still
//! nightly-only behind `-Z unstable-options`), so this parses the standard
//! output. The format has been stable for years and multiple test binaries in a
//! workspace each emit their own block, which is why counts accumulate.

use regex::Regex;
use serde::Serialize;

#[derive(Debug, Default, Clone, Serialize)]
pub struct TestOutcome {
    pub passed: usize,
    pub failed: usize,
    pub ignored: usize,
    pub failures: Vec<TestFailure>,
    /// True when the runner was killed by the gate's timeout.
    pub timed_out: bool,
    /// True when no `test result:` line appeared at all — usually a build
    /// failure, which the check gate will have already reported properly.
    pub no_results: bool,
    /// Tests that reported a result. libtest flushes these as they finish, so
    /// they survive a kill and tell us how far the run got.
    pub completed: Vec<String>,
    /// Tests that were listed but never reported. Populated on timeout.
    pub unfinished: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TestFailure {
    pub name: String,
    pub location: Option<String>,
    pub message: String,
}

pub fn parse(output: &str, max_failures: usize) -> TestOutcome {
    let summary =
        Regex::new(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored")
            .expect("valid regex");
    let panic_at = Regex::new(r"panicked at ([^\s:]+:\d+:\d+)").expect("valid regex");
    // Progress lines are flushed per test; "test result:" has no " ... " and
    // so cannot match this.
    let progress = Regex::new(r"(?m)^test (\S+) \.\.\. ").expect("valid regex");

    let mut outcome = TestOutcome::default();
    let mut saw_summary = false;

    outcome.completed = progress
        .captures_iter(output)
        .map(|c| c[1].to_string())
        .collect();

    for caps in summary.captures_iter(output) {
        saw_summary = true;
        outcome.passed += caps[1].parse::<usize>().unwrap_or(0);
        outcome.failed += caps[2].parse::<usize>().unwrap_or(0);
        outcome.ignored += caps[3].parse::<usize>().unwrap_or(0);
    }
    outcome.no_results = !saw_summary;

    // Detail blocks look like:  ---- module::test_name stdout ----
    let lines: Vec<&str> = output.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim_end();
        let is_header = line.starts_with("---- ") && line.ends_with(" stdout ----");
        if !is_header {
            i += 1;
            continue;
        }

        let name = line
            .trim_start_matches("---- ")
            .trim_end_matches(" stdout ----")
            .to_string();

        let mut body = Vec::new();
        i += 1;
        while i < lines.len() {
            let l = lines[i];
            if l.trim_end().starts_with("---- ") || l.trim_start().starts_with("failures:") {
                break;
            }
            // The backtrace hint is pure noise for a model.
            if l.trim_start().starts_with("note: run with `RUST_BACKTRACE") {
                i += 1;
                continue;
            }
            body.push(l);
            i += 1;
        }

        let message = condense(&body.join("\n"));
        let location = panic_at.captures(&message).map(|c| c[1].to_string());

        if outcome.failures.len() < max_failures {
            outcome.failures.push(TestFailure {
                name,
                location,
                message,
            });
        }
    }

    outcome
}

/// Squeezes a panic body down to its distinct lines.
///
/// Property-testing harnesses like quickcheck re-run a failing case and print
/// the same panic each time, so a single failure can repeat itself four or five
/// times. Thread ids are stripped because they change every run, which would
/// otherwise make two identical failures look different.
fn condense(text: &str) -> String {
    let thread_id = Regex::new(r"^(thread '[^']*') \(\d+\)").expect("valid regex");

    let mut seen: Vec<(String, usize)> = Vec::new();
    for line in text.lines() {
        let line = thread_id.replace(line.trim_end(), "$1").into_owned();
        if line.trim().is_empty() {
            continue;
        }
        match seen.iter_mut().find(|(l, _)| *l == line) {
            Some((_, count)) => *count += 1,
            None => seen.push((line, 1)),
        }
    }

    seen.into_iter()
        .map(|(line, count)| {
            if count > 1 {
                format!("{line} (x{count})")
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"
running 3 tests
test tests::ok_one ... ok
test tests::bad ... FAILED
test tests::skipped ... ignored

failures:

---- tests::bad stdout ----
thread 'tests::bad' panicked at src/lib.rs:12:9:
assertion `left == right` failed
  left: 1
 right: 2
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

failures:
    tests::bad

test result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
"#;

    #[test]
    fn parses_counts_and_failure() {
        let out = parse(SAMPLE, 10);
        assert_eq!(out.passed, 1);
        assert_eq!(out.failed, 1);
        assert_eq!(out.ignored, 1);
        assert!(!out.no_results);
        assert_eq!(out.failures.len(), 1);
        assert_eq!(out.failures[0].name, "tests::bad");
        assert_eq!(out.failures[0].location.as_deref(), Some("src/lib.rs:12:9"));
        assert!(out.failures[0].message.contains("left: 1"));
        assert!(!out.failures[0].message.contains("RUST_BACKTRACE"));
    }

    #[test]
    fn accumulates_across_binaries() {
        let doubled = format!("{SAMPLE}{SAMPLE}");
        let out = parse(&doubled, 10);
        assert_eq!(out.passed, 2);
        assert_eq!(out.failed, 2);
    }

    #[test]
    fn flags_missing_results() {
        let out = parse("error: could not compile `foo`", 10);
        assert!(out.no_results);
    }
}
