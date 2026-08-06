//! Diagnostic compaction.
//!
//! This is the point of the tool. Raw `cargo check` output on a failing
//! workspace is thousands of lines, most of it repetition, dependency noise,
//! and rendered ASCII art. A model needs: the error code, what it says, where,
//! a few lines of surrounding source, and the compiler's own suggestion.
//! Everything else is tokens spent to make the model worse at its job.

use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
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
    /// The declaration of the type rustc named but did not describe. See
    /// [`wants_definition`].
    pub definition: Option<TypeDefinition>,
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

/// A type or function declaration lifted out of the file rustc pointed at.
#[derive(Debug, Clone, Serialize)]
pub struct TypeDefinition {
    pub file: String,
    pub line: usize,
    pub lines: Vec<String>,
    pub truncated: bool,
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
    /// Lints dropped as artifacts of an unwritten body. Counted, not hidden:
    /// the policy gate reports the placeholders themselves.
    pub suppressed_as_stub_noise: usize,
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

    fn lines_of(&mut self, file: &str) -> Option<&Vec<String>> {
        let root = &self.root;
        self.files
            .entry(file.to_string())
            .or_insert_with(|| {
                std::fs::read_to_string(root.join(file))
                    .ok()
                    .map(|s| s.lines().map(|l| l.to_string()).collect())
            })
            .as_ref()
    }

    fn window(&mut self, file: &str, start: usize, end: usize, pad: usize) -> Vec<ContextLine> {
        let Some(lines) = self.lines_of(file) else {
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

    /// Captures the declaration at `line` — an enum with its variants, a struct
    /// with its fields, or a bare function signature.
    ///
    /// For the "name not found" error family rustc points at the definition
    /// site and stops, so the reader is told a name is wrong but never what the
    /// right ones are. Measured on the `hex` kata: qwen3:8b spent seven of nine
    /// turns guessing `FromHexError` variants it could have read here.
    ///
    /// Doc comments and blank lines are dropped. Variant and field *names* are
    /// the payload; at a 16k context every other line is one not spent on code.
    fn item_block(
        &mut self,
        file: &str,
        line: usize,
        max_lines: usize,
    ) -> Option<(Vec<String>, bool)> {
        item_block_in(self.lines_of(file)?, line, max_lines)
    }

    fn file_has_placeholder(&mut self, file: &str) -> bool {
        self.lines_of(file)
            .is_some_and(|lines| lines.iter().any(|l| is_placeholder_line(l)))
    }

    fn fn_has_placeholder(&mut self, file: &str, line: usize) -> bool {
        self.lines_of(file)
            .is_some_and(|lines| fn_has_placeholder_in(lines, line))
    }
}

/// See [`SourceCache::item_block`]. Split out from the cache so the scanner can
/// be tested against literal source without touching the filesystem.
fn item_block_in(lines: &[String], line: usize, max_lines: usize) -> Option<(Vec<String>, bool)> {
    let head = lines.get(line.checked_sub(1)?)?;

    // Match on whole tokens: `fn` must be the keyword, not a fragment of an
    // identifier that happens to contain it.
        let is_fn = match head.split_whitespace().find_map(|t| match t {
            "enum" | "struct" | "union" | "trait" => Some(false),
            "fn" => Some(true),
            _ => None,
        }) {
            Some(is_fn) => is_fn,
            None => return None,
        };

        let mut out: Vec<String> = Vec::new();
        let mut depth = 0i32;
        let mut opened = false;
        let mut truncated = false;

        for raw in lines.iter().skip(line - 1) {
            let trimmed = raw.trim();
            if !(trimmed.starts_with("///") || trimmed.starts_with("//!") || trimmed.is_empty()) {
                if out.len() >= max_lines {
                    truncated = true;
                    break;
                }
                out.push(raw.clone());
            }

            // Comment text must not move the brace count — doc comments on enum
            // variants routinely contain braces inside code examples.
            let code = raw.split_once("//").map_or(raw.as_str(), |(before, _)| before);
            for c in code.chars() {
                match c {
                    '{' => {
                        depth += 1;
                        opened = true;
                    }
                    '}' => depth -= 1,
                    _ => {}
                }
            }

            if is_fn {
                // A signature only: drop the brace and everything after it.
                if opened {
                    if let Some(last) = out.last_mut() {
                        if let Some(i) = last.rfind('{') {
                            last.truncate(i);
                        }
                        *last = last.trim_end().to_string();
                    }
                    break;
                }
                if code.contains(';') {
                    break;
                }
            } else if opened && depth <= 0 {
                break;
            } else if !opened && code.contains(';') {
                // A unit or tuple declaration, terminated before any brace.
                break;
            }
        }

    (!out.is_empty()).then_some((out, truncated))
}

/// Whether the function enclosing `line` is still a stub.
///
/// Walks back to the nearest signature, then brace-matches its body. A warning
/// about a parameter of an unwritten function describes the stub, not the code.
fn fn_has_placeholder_in(lines: &[String], line: usize) -> bool {
    let Some(idx) = line.checked_sub(1).filter(|i| *i < lines.len()) else {
        return false;
    };

    let Some(start) = (0..=idx).rev().take(200).find(|i| declares_fn(&lines[*i])) else {
        return false;
    };

    let mut depth = 0i32;
    let mut opened = false;
    for l in lines.iter().skip(start) {
        if opened && is_placeholder_line(l) {
            return true;
        }
        let code = l.split_once("//").map_or(l.as_str(), |(before, _)| before);
        for c in code.chars() {
            match c {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' => depth -= 1,
                _ => {}
            }
        }
        if opened && depth <= 0 {
            break;
        }
    }
    false
}

/// True when a line *declares* a function, rather than mentioning `fn` in
/// prose. The `hex` kata's hint block contains "this fn and decode_in_slice";
/// a loose token scan treats that as a signature and then walks the wrong
/// function's body.
fn declares_fn(line: &str) -> bool {
    let t = line.trim_start();
    if t.starts_with("//") || t.starts_with('*') {
        return false;
    }
    for tok in t.split_whitespace() {
        match tok {
            "fn" => return true,
            "default" | "const" | "async" | "unsafe" | "extern" => continue,
            // `pub`, `pub(crate)`, and the ABI string of `extern "C"`.
            _ if tok.starts_with("pub") || tok.starts_with('"') => continue,
            _ => return false,
        }
    }
    false
}

fn is_placeholder_line(l: &str) -> bool {
    let t = l.trim();
    if t.starts_with("//") {
        return false;
    }
    t.contains("todo!(") || t.contains("unimplemented!(")
}

/// Lints that fire *because* a body is missing, and say nothing about the code.
///
/// Verified on `hex`: with both functions stubbed, `cargo check` reports four
/// unused-parameter warnings that occupied the model's context for all seven
/// turns of a failed run. `cargo fix` is the wrong answer — run on a pristine
/// copy it rewrites the stubs to `fn val(_bytes: &[u8], _idx: usize)`,
/// sabotaging the task and silently changing a public signature.
///
/// Suppression lifts on its own: it only applies while a placeholder is
/// present, and a run with placeholders left has not finished by definition.
fn stub_noise_lint(code: Option<&str>, message: &str) -> Option<StubScope> {
    let name = code.unwrap_or("");
    match name {
        "unused_variables" | "unused_mut" | "unused_assignments" => Some(StubScope::Function),
        "dead_code" | "unused_imports" => Some(StubScope::File),
        _ if message.starts_with("unused variable") => Some(StubScope::Function),
        _ if message.starts_with("never used") || message.starts_with("unused import") => {
            Some(StubScope::File)
        }
        _ => None,
    }
}

enum StubScope {
    /// The enclosing function must still be a stub.
    Function,
    /// Anywhere in the same file, since what is dead depends on unwritten code.
    File,
}

/// Error classes where rustc names a type but never says what it contains.
///
/// E0599 on an enum is the motivating case: it renders a `:::` note pointing at
/// `pub enum FromHexError {` and lists none of the variants, which leaves
/// guessing as the only available strategy.
fn wants_definition(code: Option<&str>, message: &str) -> bool {
    const CODES: &[&str] = &[
        "E0026", "E0027", "E0063", "E0433", "E0559", "E0560", "E0599", "E0609", "E0610", "E0624",
    ];
    if code.is_some_and(|c| CODES.contains(&c)) {
        return true;
    }
    message.starts_with("no variant")
        || message.starts_with("no method named")
        || message.starts_with("no field")
        || message.starts_with("no associated item")
        || message.contains("not found for this")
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
    let mut stub_noise = 0usize;

    // Dedup key includes the line; baseline key does not, so a pre-existing
    // upstream warning stays suppressed when unrelated edits shift it around.
    let mut by_key: HashMap<String, CompactDiagnostic> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    // A definition is inlined once per run. Five errors against the same enum
    // need the variant list once, not five times.
    let mut definitions_shown: HashSet<(String, usize)> = HashSet::new();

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

        // Drop lints that exist only because a body is still `todo!()`.
        if let (Some(scope), Some(f), Some(s)) =
            (stub_noise_lint(code.as_deref(), &d.message), &file, primary)
        {
            let is_noise = match scope {
                StubScope::Function => cache.fn_has_placeholder(f, s.line_start),
                StubScope::File => cache.file_has_placeholder(f),
            };
            if is_noise {
                stub_noise += 1;
                continue;
            }
        }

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

        let definition = if wants_definition(code.as_deref(), &d.message) {
            d.spans
                .iter()
                .filter(|s| !s.is_primary)
                .find_map(|s| {
                    if !definitions_shown.insert((s.file_name.clone(), s.line_start)) {
                        return None;
                    }
                    cache
                        .item_block(&s.file_name, s.line_start, 40)
                        .map(|(lines, truncated)| TypeDefinition {
                            file: s.file_name.clone(),
                            line: s.line_start,
                            lines,
                            truncated,
                        })
                })
        } else {
            None
        };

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
            definition,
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
        suppressed_as_stub_noise: stub_noise,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn src(s: &str) -> Vec<String> {
        s.lines().map(String::from).collect()
    }

    fn block(s: &str, line: usize) -> Vec<String> {
        item_block_in(&src(s), line, 40).expect("expected an item").0
    }

    /// The motivating case, taken verbatim from `hex`: nineteen source lines
    /// carrying three variant names.
    #[test]
    fn enum_keeps_variants_and_drops_docs() {
        let out = block(
            "\
pub enum FromHexError {
    /// An invalid character was found. Valid ones are: `0...9`, `a...f`
    /// or `A...F`.
    InvalidHexCharacter { c: char, index: usize },

    /// A hex string's length needs to be even.
    OddLength,

    InvalidStringLength,
}",
            1,
        );
        assert_eq!(
            out,
            vec![
                "pub enum FromHexError {",
                "    InvalidHexCharacter { c: char, index: usize },",
                "    OddLength,",
                "    InvalidStringLength,",
                "}",
            ]
        );
    }

    /// A doc comment may contain an unbalanced brace. Counting it would run the
    /// scanner off the end of the file.
    #[test]
    fn unbalanced_brace_in_doc_comment_is_ignored() {
        let out = block(
            "\
enum E {
    /// written as X { y
    A,
    B,
}
struct After;",
            1,
        );
        assert_eq!(out, vec!["enum E {", "    A,", "    B,", "}"]);
    }

    #[test]
    fn fn_yields_signature_without_body() {
        let out = block(
            "\
pub fn decode_to_slice<T: AsRef<[u8]>>(data: T, out: &mut [u8]) -> Result<(), FromHexError> {
    todo!()
}",
            1,
        );
        assert_eq!(
            out,
            vec!["pub fn decode_to_slice<T: AsRef<[u8]>>(data: T, out: &mut [u8]) -> Result<(), FromHexError>"]
        );
    }

    #[test]
    fn tuple_struct_stops_at_semicolon() {
        let out = block("pub struct Wrapper(pub u8);\nstruct After;", 1);
        assert_eq!(out, vec!["pub struct Wrapper(pub u8);"]);
    }

    #[test]
    fn non_item_line_yields_nothing() {
        assert!(item_block_in(&src("let x = 1;"), 1, 40).is_none());
        // `fn` must be a whole token, not a fragment of an identifier.
        assert!(item_block_in(&src("static CONFN: u8 = 0;"), 1, 40).is_none());
    }

    #[test]
    fn long_definition_is_truncated_and_flagged() {
        let mut s = String::from("enum Big {\n");
        for i in 0..60 {
            s.push_str(&format!("    V{i},\n"));
        }
        s.push('}');
        let (out, truncated) = item_block_in(&src(&s), 1, 10).unwrap();
        assert_eq!(out.len(), 10);
        assert!(truncated);
    }

    #[test]
    fn placeholder_detected_only_inside_the_enclosing_fn() {
        let s = src("\
fn stubbed(a: u8) -> u8 {
    todo!()
}

fn written(b: u8) -> u8 {
    b + 1
}");
        assert!(fn_has_placeholder_in(&s, 1));
        assert!(fn_has_placeholder_in(&s, 2));
        assert!(!fn_has_placeholder_in(&s, 5));
        assert!(!fn_has_placeholder_in(&s, 6));
    }

    /// Prose mentioning `fn` is not a signature. This exact line, from the
    /// `hex` kata's hint block, made a sibling scanner report a function
    /// called `and`.
    #[test]
    fn prose_is_not_a_declaration() {
        assert!(declares_fn("fn val(bytes: &[u8]) -> u8 {"));
        assert!(declares_fn("    pub async fn go() {"));
        assert!(declares_fn("pub(crate) unsafe fn raw() {"));
        assert!(!declares_fn("    //   - both call sites (this fn and decode_in_slice);"));
        assert!(!declares_fn("/// mentions fn in passing"));
        assert!(!declares_fn("let f = 1;"));
    }

    /// `todo!` appearing in a comment is prose, not a stub.
    #[test]
    fn commented_placeholder_does_not_count() {
        let s = src("\
fn written(a: u8) -> u8 {
    // was todo!() until yesterday
    a
}");
        assert!(!fn_has_placeholder_in(&s, 1));
    }

    #[test]
    fn definition_wanted_for_name_not_found_errors() {
        assert!(wants_definition(Some("E0599"), "no variant named `X`"));
        assert!(wants_definition(Some("E0609"), "no field `y` on type `T`"));
        assert!(wants_definition(None, "no method named `foo` found"));
        assert!(!wants_definition(Some("E0308"), "mismatched types"));
        assert!(!wants_definition(None, "cannot borrow as mutable"));
    }

    #[test]
    fn stub_lints_are_scoped_correctly() {
        assert!(matches!(
            stub_noise_lint(Some("unused_variables"), ""),
            Some(StubScope::Function)
        ));
        assert!(matches!(
            stub_noise_lint(Some("dead_code"), ""),
            Some(StubScope::File)
        ));
        // A real defect must never be filed as stub noise.
        assert!(stub_noise_lint(Some("E0308"), "mismatched types").is_none());
        assert!(stub_noise_lint(None, "unused `Result` that must be used").is_none());
    }
}
