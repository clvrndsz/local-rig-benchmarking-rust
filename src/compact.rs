//! Diagnostic compaction.
//!
//! This is the point of the tool. Raw `cargo check` output on a failing
//! workspace is thousands of lines, most of it repetition, dependency noise,
//! and rendered ASCII art. A model needs: the error code, what it says, where,
//! a few lines of surrounding source, and the compiler's own suggestion.
//! Everything else is tokens spent to make the model worse at its job.

use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cargo_json::Diagnostic;

#[derive(Debug, Clone, Serialize)]
pub struct CompactDiagnostic {
    pub level: String,
    pub code: Option<String>,
    pub message: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub column: Option<usize>,
    /// Label rustc attached to the primary span ("mutable borrow occurs here").
    pub label: Option<String>,
    /// Non-primary spans, which are usually the other half of a borrow or
    /// type error and are useless to omit.
    pub secondary: Vec<SecondarySpan>,
    pub context: Vec<ContextLine>,
    pub help: Vec<String>,
    pub suggestion: Option<String>,
    /// How many identical diagnostics collapsed into this one.
    pub occurrences: usize,
    #[serde(skip)]
    pub baseline_key: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SecondarySpan {
    pub file: String,
    pub line: usize,
    pub label: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ContextLine {
    pub number: usize,
    pub text: String,
    pub primary: bool,
}

pub struct CompactOptions {
    pub context_lines: usize,
    pub max_diagnostics: usize,
    /// Only keep diagnostics whose primary span is under one of these path
    /// prefixes (relative to workspace root). Empty means keep everything.
    pub scope: Vec<String>,
    pub include_warnings: bool,
}

#[derive(Debug, Serialize)]
pub struct Compacted {
    pub diagnostics: Vec<CompactDiagnostic>,
    pub total_errors: usize,
    pub total_warnings: usize,
    pub suppressed_by_baseline: usize,
    /// Dropped by the scope filter. Tracked separately from baseline
    /// suppression because it says nothing about whether the code is correct —
    /// only that the failure is somewhere we were told not to look.
    pub suppressed_by_scope: usize,
    pub truncated: usize,
}

/// Reads source files once and caches them; a failing build tends to point at
/// the same handful of files repeatedly.
struct SourceCache {
    root: PathBuf,
    files: HashMap<String, Option<Vec<String>>>,
}

impl SourceCache {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            files: HashMap::new(),
        }
    }

    fn window(&mut self, file: &str, start: usize, end: usize, pad: usize) -> Vec<ContextLine> {
        let lines = self.files.entry(file.to_string()).or_insert_with(|| {
            let path = self.root.join(file);
            std::fs::read_to_string(path)
                .ok()
                .map(|s| s.lines().map(|l| l.to_string()).collect())
        });

        let Some(lines) = lines else {
            return Vec::new();
        };

        // Diagnostic lines are 1-indexed.
        let lo = start.saturating_sub(pad).max(1);
        let hi = (end + pad).min(lines.len());
        if lo > hi {
            return Vec::new();
        }

        (lo..=hi)
            .map(|n| ContextLine {
                number: n,
                text: lines[n - 1].clone(),
                primary: n >= start && n <= end,
            })
            .collect()
    }
}

fn hash_of(parts: &[&str]) -> String {
    let mut hasher = DefaultHasher::new();
    for p in parts {
        p.hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

pub fn compact(
    raw: &[Diagnostic],
    root: &Path,
    baseline: &[String],
    opts: &CompactOptions,
) -> Compacted {
    let mut cache = SourceCache::new(root);
    let mut total_errors = 0usize;
    let mut total_warnings = 0usize;
    let mut suppressed = 0usize;
    let mut out_of_scope = 0usize;

    // Dedup key includes the line; baseline key does not, so a pre-existing
    // upstream warning stays suppressed when unrelated edits shift it around.
    let mut by_key: HashMap<String, CompactDiagnostic> = HashMap::new();
    let mut order: Vec<String> = Vec::new();

    for d in raw {
        match d.level.as_str() {
            "error" => total_errors += 1,
            "warning" => {
                total_warnings += 1;
                if !opts.include_warnings {
                    continue;
                }
            }
            // "note"/"help" at top level are always children of something else.
            _ => continue,
        }

        // rustc emits a bare "aborting due to N previous errors" with no span.
        if d.message.starts_with("aborting due to")
            || d.message.starts_with("For more information about an error")
            || d.message
                .starts_with("Some errors have detailed explanations")
        {
            continue;
        }

        let primary = d.primary_span();

        // Follow macro expansion back to the call site in user code.
        let primary = primary.map(|s| {
            let mut span = s;
            let mut depth = 0;
            while let Some(exp) = &span.expansion {
                if depth > 8 {
                    break;
                }
                span = &exp.span;
                depth += 1;
            }
            span
        });

        let file = primary.map(|s| s.file_name.clone());

        if !opts.scope.is_empty() {
            let in_scope = file
                .as_deref()
                .is_some_and(|f| opts.scope.iter().any(|p| f.starts_with(p.as_str())));
            if !in_scope {
                out_of_scope += 1;
                continue;
            }
        }

        let code = d.code_str().map(|c| c.to_string());
        let baseline_key = hash_of(&[
            code.as_deref().unwrap_or(""),
            file.as_deref().unwrap_or(""),
            &d.message,
        ]);

        if baseline.iter().any(|b| b == &baseline_key) {
            suppressed += 1;
            continue;
        }

        let line = primary.map(|s| s.line_start);
        let dedup_key = hash_of(&[
            &baseline_key,
            &line.map(|l| l.to_string()).unwrap_or_default(),
        ]);

        if let Some(existing) = by_key.get_mut(&dedup_key) {
            existing.occurrences += 1;
            continue;
        }

        let context = match (primary, &file) {
            (Some(s), Some(f)) => cache.window(f, s.line_start, s.line_end, opts.context_lines),
            _ => Vec::new(),
        };

        let secondary = d
            .spans
            .iter()
            .filter(|s| !s.is_primary)
            .take(3)
            .map(|s| SecondarySpan {
                file: s.file_name.clone(),
                line: s.line_start,
                label: s.label.clone(),
            })
            .collect();

        let mut help = Vec::new();
        let mut suggestion = None;
        for child in &d.children {
            if child.message.is_empty() {
                continue;
            }
            if suggestion.is_none() {
                suggestion = child
                    .spans
                    .iter()
                    .find_map(|s| s.suggested_replacement.clone())
                    .map(|s| s.trim_end().to_string());
            }
            if matches!(child.level.as_str(), "help" | "note") && help.len() < 3 {
                help.push(child.message.clone());
            }
        }

        let compact = CompactDiagnostic {
            level: d.level.clone(),
            code,
            message: d.message.clone(),
            file,
            line,
            column: primary.map(|s| s.column_start),
            label: primary.and_then(|s| s.label.clone()),
            secondary,
            context,
            help,
            suggestion,
            occurrences: 1,
            baseline_key,
        };

        order.push(dedup_key.clone());
        by_key.insert(dedup_key, compact);
    }

    let mut diagnostics: Vec<_> = order
        .into_iter()
        .filter_map(|k| by_key.remove(&k))
        .collect();

    // Errors before warnings; otherwise preserve compiler order, which is
    // roughly dependency order and puts root causes first.
    diagnostics.sort_by_key(|d| if d.level == "error" { 0 } else { 1 });

    let truncated = diagnostics.len().saturating_sub(opts.max_diagnostics);
    diagnostics.truncate(opts.max_diagnostics);

    Compacted {
        diagnostics,
        total_errors,
        total_warnings,
        suppressed_by_baseline: suppressed,
        suppressed_by_scope: out_of_scope,
        truncated,
    }
}

impl Compacted {
    /// True when the build failed but every diagnostic was already present in
    /// the baseline — i.e. nothing new was introduced. Scope-filtered runs are
    /// excluded: those hide failures without excusing them.
    pub fn only_pre_existing(&self) -> bool {
        self.diagnostics.is_empty()
            && self.suppressed_by_baseline > 0
            && self.suppressed_by_scope == 0
    }
}
