/**
 * Body-splicing tools for pi — the narrowest possible editing primitive.
 *
 * Measured failure this addresses: at 16k context, qwen3:8b made 54 edit
 * attempts on the `hex` kata and landed none. Every observed outcome was
 * "Could not find the exact text ... must match exactly including all
 * whitespace and newlines." pi's edit anchors by reproducing existing text;
 * these models cannot recall whitespace byte-for-byte.
 *
 * `replace_lines` (in rust-agent.ts) fixes that by addressing lines instead of
 * reproducing text, but still asks the model to do arithmetic on line numbers
 * that shift after every edit.
 *
 * This goes one step further and removes editing from the model's job
 * entirely. `list_todos` hands back a work queue of unimplemented functions
 * with their signatures and doc contracts; `fill_fn` takes a function name and
 * a body, and does the placement itself. The model's hardest task becomes
 * "write a function body", which is the one thing a small code model is
 * actually good at.
 *
 * Install: copy to ~/.pi/agent/extensions/rust-fill.ts
 */

import type { ExtensionAPI } from "@mariozechner/pi-coding-agent";
import { withFileMutationQueue } from "@mariozechner/pi-coding-agent";
import { Type } from "typebox";
import { execFile } from "node:child_process";
import { mkdtemp, readdir, readFile, rm, stat, writeFile } from "node:fs/promises";
import { homedir, tmpdir } from "node:os";
import { join, relative, resolve } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);

/**
 * Applied edits per function, for this session.
 *
 * The budget is attempts, not seconds. A wall-clock budget grades verbosity:
 * measured across the ladder, gemma4:12b spends 8384 output tokens per edit
 * against qwen3-coder's 722, so 300 seconds bought gemma4 0.6 attempts and
 * qwen3-coder ~10. Counting attempts asks every model the same question —
 * "how many compiler round-trips do you need" — which is the loop the Rust
 * toolchain is actually built for.
 *
 * Reported, not enforced, here: the harness decides when a cell ends. A tool
 * that refuses would make us measure the refusal instead of the model.
 */
const EDIT_BUDGET = Number(process.env.RUST_FILL_BUDGET ?? 5);
/**
 * Edits made on this function in EARLIER sessions of the same retry chain.
 *
 * `attemptsByFn` lives in this process, so it restarts at 1 every session. On
 * attempt 3 the tool was telling the model "attempt 1 of 5 on `val`" directly
 * beneath a seed listing ten bodies already tried for `val`. Both statements
 * were true and together they read as a contradiction — the same defect class
 * as `all gates passed`, which cost 53% of one model's failures. The harness
 * knows the real number, so it passes it in.
 */
const PRIOR_EDITS = Number(process.env.RUST_FILL_PRIOR_EDITS ?? 0);
// 0 = unset, meaning no cell ceiling is being enforced and none is reported.
const CELL_BUDGET = Number(process.env.RUST_FILL_CELL_BUDGET ?? 0);
const attemptsByFn = new Map<string, number>();
let cellEdits = 0;

/**
 * The attempt counter, reported on every applied edit.
 *
 * TWO numbers, always, and this is not cosmetic. `attemptsByFn` is keyed per
 * function, but the harness (`ladder.mjs`) kills the cell on a count of ALL
 * applied edits. Those agreed only while every unit had exactly one gutted
 * function; the moment `helpers` exists they diverge, and a per-function
 * "attempt 1 of 5" would be reported to a model one edit from having its cell
 * killed.
 *
 * That is the shape of the `all gates passed` defect — our own tool stating
 * something untrue — which accounted for 53% of one model's failures. A budget
 * the model cannot see is a budget it cannot spend well, so both are shown.
 */
function noteAttempt(rel: string, fnName: string): string {
  const key = `${rel}::${fnName}`;
  const n = (attemptsByFn.get(key) ?? 0) + 1;
  attemptsByFn.set(key, n);
  cellEdits += 1;

  const fnPart =
    n < EDIT_BUDGET
      ? `attempt ${n} of ${EDIT_BUDGET} on \`${fnName}\``
      : n === EDIT_BUDGET
        ? `attempt ${n} of ${EDIT_BUDGET} on \`${fnName}\` — LAST attempt on this function`
        : `attempt ${n} on \`${fnName}\`, past its budget of ${EDIT_BUDGET}`;

  const priorPart = PRIOR_EDITS
    ? ` · ${PRIOR_EDITS} earlier attempt${PRIOR_EDITS === 1 ? "" : "s"} on this function are listed in your seed`
    : "";

  if (!CELL_BUDGET) return fnPart + priorPart;
  const left = CELL_BUDGET - cellEdits;
  const cellPart =
    left > 0
      ? `${cellEdits} of ${CELL_BUDGET} edits used in this cell`
      : `${cellEdits} of ${CELL_BUDGET} edits used — the cell budget is SPENT`;
  return `${fnPart} · ${cellPart}${priorPart}`;
}

function text(t: string) {
  return { content: [{ type: "text" as const, text: t }], details: {} };
}

/**
 * The error-code playbook, attached to diagnostics at the moment they appear.
 *
 * Measured: telling the model to read ERRORS.md does not work. On a `hex` cell
 * qwen3:8b reasoned about the playbook 21 times — "I need to refer to the
 * ERRORS.md playbook to find the correct fix" — and never called a single tool
 * to read it. Across 163 transcripts its contents have reached a model zero
 * times, under both the driver's --append-system-prompt injection (which fired
 * 3 times in 43 cells, because the codes were missing from the headings) and an
 * unconditional "read this path" line in the prompt. Guidance the model has to
 * choose to fetch is guidance it does not fetch.
 *
 * Attaching the entry to the diagnostic removes the choice — a tool result
 * cannot be declined. Only codes actually present in the diagnostics are
 * attached, so a passing check costs nothing.
 */
const PLAYBOOK_PATH = join(
  homedir(),
  ".agents",
  "skills",
  "rust-repair-loop",
  "ERRORS.md",
);

// A many-error attempt must not bury the diagnostics under playbook prose.
const PLAYBOOK_CAP = 1400;

let playbookIndex: Map<string, string> | null = null;

/**
 * Index the playbook by error code. Mirrors rust-drive's index_error_playbook:
 * a section is reachable only if its `###` heading contains a bare `E\d{4}`,
 * and one heading may carry several codes ("E0597 / E0505 / E0716").
 */
async function loadPlaybook(): Promise<Map<string, string>> {
  if (playbookIndex) return playbookIndex;

  const index = new Map<string, string>();
  const raw = await readFile(PLAYBOOK_PATH, "utf8").catch(() => "");

  let codes: string[] = [];
  let body: string[] = [];
  const flush = () => {
    const entry = body.join("\n").trim();
    if (entry) for (const c of codes) index.set(c, entry);
    codes = [];
    body = [];
  };

  for (const line of raw.split("\n")) {
    if (line.startsWith("### ")) {
      flush();
      codes = line.match(/\bE\d{4}\b/g) ?? [];
      continue;
    }
    // A new `##` group ends the current entry; its prose belongs to no code.
    if (line.startsWith("## ")) {
      flush();
      continue;
    }
    if (codes.length) body.push(line);
  }
  flush();

  playbookIndex = index;
  return index;
}

/** Playbook entries for the codes in `diagnostics`, first-seen order, capped. */
async function playbookFor(diagnostics: string): Promise<string | null> {
  const index = await loadPlaybook();
  if (index.size === 0) return null;

  const seen = new Set<string>();
  const parts: string[] = [];
  let budget = PLAYBOOK_CAP;

  for (const m of diagnostics.matchAll(/\bE\d{4}\b/g)) {
    const code = m[0];
    if (seen.has(code)) continue;
    seen.add(code);

    const entry = index.get(code);
    if (!entry) continue;
    if (entry.length > budget) break;
    budget -= entry.length;
    parts.push(entry);
  }

  return parts.length ? parts.join("\n\n") : null;
}

async function gate(cwd: string, tier = "fast"): Promise<string | null> {
  const out = await runGate(cwd, tier);
  if (!out) return out;
  const guidance = await playbookFor(out);
  return guidance ? `${out}\n\n--- playbook ---\n\n${guidance}` : out;
}

/**
 * The per-cell baseline, if the harness left one beside the crate.
 *
 * Without it the model is billed for faults that were in the fixture before it
 * arrived: three reference crates are not rustfmt-clean (textwrap 11 diffs,
 * iterkata 4, arena 2) and three are not clippy-clean (rctree 9, textwrap 5,
 * glob 4), in files it never opens. Suppressing those is what makes
 * `RESULT: FAIL` mean "you broke something".
 */
async function baselineArgs(cwd: string): Promise<string[]> {
  const p = join(cwd, ".rg-baseline.json");
  try {
    await stat(p);
    return ["--baseline", p];
  } catch {
    return [];
  }
}

async function runGate(cwd: string, tier = "fast"): Promise<string | null> {
  try {
    const { stdout } = await run(
      "rust-gate",
      ["--tier", tier, "--format", "model", "--max-diagnostics", "5",
       ...(await baselineArgs(cwd))],
      { cwd, timeout: 180_000, maxBuffer: 4 * 1024 * 1024 },
    );
    return stdout.trim();
  } catch (e: unknown) {
    const err = e as { stdout?: string };
    return typeof err.stdout === "string" && err.stdout.trim()
      ? err.stdout.trim()
      : null;
  }
}

/**
 * Reports the first unbalanced delimiter in a candidate body, or null if it is
 * well-formed.
 *
 * Measured failure this prevents: on the `hex` kata qwen3:8b ran out of output
 * budget mid-expression and sent a body ending `Ok(()`. It was spliced
 * verbatim, the file stopped parsing, and the three remaining turns re-sent the
 * identical truncated text — destroying a working state that had 26 of 27 tests
 * passing. A body that fails this check could never have compiled, so refusing
 * it costs nothing and keeps the file intact for the next attempt.
 */
/**
 * Format a body through rustfmt before it is spliced in — format on save.
 *
 * Why this exists. `rust_gate --tier full` runs a fmt gate, and passing gates
 * print nothing, so a crate whose ONLY fault was formatting came back as a bare
 * `RESULT: FAIL`. Measured across every recorded gate call: 431 of 719 (60%)
 * were green crates reported as failures, and the model could not tell that
 * from "your logic is wrong". One run spent three whole attempts on a correct
 * `hex-val` body whose only defect was a trailing space in a comment.
 *
 * Whitespace stripping is NOT enough: of 344 recorded bodies rustfmt changes,
 * only 16 differ by trailing whitespace alone. It has to be the real formatter.
 *
 * Scoped to the BODY, never the file. Three of the reference crates are not
 * rustfmt-clean to begin with (textwrap 11 diffs, iterkata 4, arena 2), so
 * running rustfmt over the file would rewrite code the model never touched —
 * including tests that live in the same file, which the tamper check would then
 * score as zero.
 *
 * On any rustfmt failure the body is used exactly as the model sent it. That
 * covered 22 of 521 recorded bodies, all of them unparseable and so unable to
 * compile either way; formatting must never be able to lose an edit.
 */
async function rustfmtSource(source: string, edition: string): Promise<string | null> {
  let dir: string | null = null;
  try {
    dir = await mkdtemp(join(tmpdir(), "rust-fill-fmt-"));
    const file = join(dir, "probe.rs");
    await writeFile(file, source, "utf8");
    // In place, then read back: `--emit stdout` prefixes the path and a blank
    // line, and parsing that back out is one more thing that can silently
    // return the wrong text.
    await run("rustfmt", ["--edition", edition, file], {
      timeout: 20_000,
      maxBuffer: 8 * 1024 * 1024,
    });
    return await readFile(file, "utf8");
  } catch {
    return null;
  } finally {
    if (dir) await rm(dir, { recursive: true, force: true }).catch(() => {});
  }
}

/** A function BODY, formatted by wrapping it in a probe fn and unwrapping. */
async function rustfmtBody(body: string, edition: string): Promise<string | null> {
  const out = await rustfmtSource(`fn __probe() {\n${body}\n}\n`, edition);
  const m = out?.match(/fn __probe\(\) \{\n([\s\S]*)\n\}\n?$/);
  return m ? m[1] : null;
}

/**
 * A whole function ITEM, formatted at column zero.
 *
 * Formatted at top level rather than inside a probe `impl`: rustfmt parses
 * `fn next(&mut self)` at file scope quite happily — `self` outside an impl is
 * a resolution error, not a parse error — and staying at column zero means
 * `reindent` has nothing to strip but the formatter's own base.
 */
async function rustfmtItem(code: string, edition: string): Promise<string | null> {
  const out = await rustfmtSource(`${code.replace(/\n+$/, "")}\n`, edition);
  return out ? out.replace(/\n+$/, "") : null;
}

/** The edition rustfmt should parse with. The crates in play span 2018-2024. */
async function crateEdition(cwd: string): Promise<string> {
  let dir = resolve(cwd);
  for (let i = 0; i < 6; i++) {
    try {
      const toml = await readFile(join(dir, "Cargo.toml"), "utf8");
      const m = toml.match(/^\s*edition\s*=\s*"(\d+)"/m);
      // Stop at the FIRST manifest, present or absent. An absent edition key
      // means 2015, which is what Cargo does — `rctree` is exactly this case.
      // Walking past it to a parent would answer for the wrong crate.
      return m ? m[1] : "2015";
    } catch { /* no manifest here; keep walking up */ }
    const up = resolve(dir, "..");
    if (up === dir) break;
    dir = up;
  }
  return "2021";
}

/** Re-indent a rustfmt-normalised body (4-space base) to its real nesting. */
function shiftIndent(body: string, indent: string): string {
  return body
    .split("\n")
    .map((l) => (l.trim() ? indent + l.replace(/^\s{0,4}/, "") : ""))
    .join("\n");
}

function unbalancedDelimiter(body: string): string | null {
  const pairs: Record<string, string> = { ")": "(", "]": "[", "}": "{" };
  const stack: string[] = [];
  let i = 0;

  while (i < body.length) {
    const c = body[i];
    const next = body[i + 1];

    if (c === "/" && next === "/") {
      const nl = body.indexOf("\n", i);
      i = nl < 0 ? body.length : nl;
      continue;
    }
    if (c === "/" && next === "*") {
      let nest = 1;
      i += 2;
      while (i < body.length && nest > 0) {
        if (body[i] === "/" && body[i + 1] === "*") { nest++; i += 2; continue; }
        if (body[i] === "*" && body[i + 1] === "/") { nest--; i += 2; continue; }
        i++;
      }
      continue;
    }
    if (c === "r" && (next === '"' || next === "#")) {
      let j = i + 1;
      let hashes = 0;
      while (body[j] === "#") { hashes++; j++; }
      if (body[j] === '"') {
        const terminator = '"' + "#".repeat(hashes);
        const end = body.indexOf(terminator, j + 1);
        if (end < 0) return "unterminated raw string";
        i = end + terminator.length;
        continue;
      }
    }
    if (c === '"') {
      i++;
      let closed = false;
      while (i < body.length) {
        if (body[i] === "\\") { i += 2; continue; }
        if (body[i] === '"') { i++; closed = true; break; }
        i++;
      }
      if (!closed) return "unterminated string literal";
      continue;
    }
    if (c === "'") {
      // `'a` is a lifetime, not the start of a char literal.
      const isLifetime = /[A-Za-z_]/.test(next ?? "") && body[i + 2] !== "'";
      if (isLifetime) { i += 2; continue; }
      i++;
      let closed = false;
      while (i < body.length) {
        if (body[i] === "\\") { i += 2; continue; }
        if (body[i] === "'") { closed = true; i++; break; }
        // A char literal cannot span a line. Hitting a newline first means the
        // escape was lost in transport — the model wrote '\n' and a real
        // newline arrived — so the quotes still pair up further down the body,
        // every delimiter balances, and only rustc objects (E0762).
        // Measured on `iterkata-second-line`: 9 occurrences in a THREE-line
        // unit, five identical retries, because nothing refused the write.
        if (body[i] === "\n") return "a character literal broken across a line";
        i++;
      }
      // Reaching the end without a closing quote means the reply was cut off
      // mid-literal. The string branch already reported this; chars did not,
      // which is how a body ending `if byte >= b'` was spliced verbatim and
      // left the file unparseable. Found by adversarial-test.js truncating real
      // recorded bodies — the hand-written suites all missed it.
      if (!closed) return "unterminated character literal";
      continue;
    }

    if (c === "(" || c === "[" || c === "{") stack.push(c);
    else if (c === ")" || c === "]" || c === "}") {
      const open = stack.pop();
      if (open !== pairs[c]) {
        return `unexpected \`${c}\``;
      }
    }
    i++;
  }

  if (stack.length) {
    const closers: Record<string, string> = { "(": ")", "[": "]", "{": "}" };
    const missing = stack.reverse().map((o) => closers[o]).join("");
    return `${stack.length} unclosed delimiter(s); missing \`${missing}\``;
  }

  // A body cannot legally END in a lifetime token. When it appears to, the
  // reply was cut off mid-literal: `'a` is indistinguishable from a truncated
  // char literal, so the lifetime heuristic above skips it — which meant an
  // unterminated CHAR sailed through while an unterminated STRING was caught.
  //
  // Measured cost of that gap: all three textwrap-deep cells in the tooled arm
  // of the first A/B ended at zero tests, because a truncated body was spliced
  // verbatim and the file stopped parsing (error[E0762] unterminated character
  // literal). Two earlier 0/0 cells were dismissed as outliers; they were this.
  if (/'[A-Za-z_][A-Za-z0-9_]*\s*$/.test(body)) {
    return "unterminated character literal — the body ends mid-literal, so it was cut off";
  }

  return null;
}

/**
 * Blanks the contents of comments and literals, preserving length and newlines.
 *
 * Offsets into the result map exactly onto the original, so a scanner can find
 * real items without `fn parse` inside a doc comment, a string, or a
 * commented-out block winning the match.
 *
 * Duplicated from rust-agent.ts rather than shared: pi discovers extensions as
 * independent modules and a relative import between them is not guaranteed to
 * resolve.
 */
function maskLiterals(src: string): string {
  const out = src.split("");
  const blank = (from: number, to: number) => {
    for (let k = from; k < to && k < out.length; k++) {
      if (out[k] !== "\n") out[k] = " ";
    }
  };

  let i = 0;
  while (i < src.length) {
    const c = src[i];
    const next = src[i + 1];

    if (c === "/" && next === "/") {
      const nl = src.indexOf("\n", i);
      const end = nl < 0 ? src.length : nl;
      blank(i, end);
      i = end;
      continue;
    }
    if (c === "/" && next === "*") {
      const start = i;
      let nest = 1;
      i += 2;
      while (i < src.length && nest > 0) {
        if (src[i] === "/" && src[i + 1] === "*") { nest++; i += 2; continue; }
        if (src[i] === "*" && src[i + 1] === "/") { nest--; i += 2; continue; }
        i++;
      }
      blank(start, i);
      continue;
    }
    if (c === "r" && (next === '"' || next === "#")) {
      let j = i + 1;
      let hashes = 0;
      while (src[j] === "#") { hashes++; j++; }
      if (src[j] === '"') {
        const start = i;
        const terminator = '"' + "#".repeat(hashes);
        const end = src.indexOf(terminator, j + 1);
        i = end < 0 ? src.length : end + terminator.length;
        blank(start, i);
        continue;
      }
    }
    if (c === '"') {
      const start = i;
      i++;
      while (i < src.length) {
        if (src[i] === "\\") { i += 2; continue; }
        if (src[i] === '"') { i++; break; }
        i++;
      }
      blank(start, i);
      continue;
    }
    if (c === "'") {
      const isLifetime = /[A-Za-z_]/.test(next ?? "") && src[i + 2] !== "'";
      if (isLifetime) { i += 2; continue; }
      const start = i;
      i++;
      while (i < src.length) {
        if (src[i] === "\\") { i += 2; continue; }
        if (src[i] === "'") { i++; break; }
        // A char literal cannot span a line — unlike a string, which in Rust
        // legally can, so only this branch is bounded. Without the bound a lost
        // escape (`'` followed by a real newline) runs the scan on to the NEXT
        // quote and blanks everything between, silently deleting real code from
        // the masked view that findFnItems and outlineOf navigate by.
        if (src[i] === "\n") break;
        i++;
      }
      blank(start, i);
      continue;
    }
    i++;
  }
  return out.join("");
}

/** Duplicated from rust-agent.ts, same reason as `maskLiterals`. */
function matchingBrace(mask: string, open: number): number {
  let depth = 0;
  for (let i = open; i < mask.length; i++) {
    if (mask[i] === "{") depth++;
    else if (mask[i] === "}" && --depth === 0) return i;
  }
  return mask.length - 1;
}

// One source of truth for "this is a function declaration", used both to scan a
// file (global) and to check that a replacement begins with one (anchored).
//
// The ABI string is optional *inside* the `extern` group rather than required:
// this pattern runs against masked text, where `extern "C"` has already had its
// literal blanked to spaces. Demanding the quotes made the whole prefix fail to
// match, and the scan then anchored on the bare `fn` — losing `pub async unsafe
// extern "C"` from the replaced span.
const FN_DECL_SOURCE =
  '(?:pub(?:\\s*\\([^)]*\\))?\\s+)?(?:default\\s+)?(?:const\\s+)?(?:async\\s+)?' +
  '(?:unsafe\\s+)?(?:extern\\s+(?:"[^"]*"\\s+)?)?fn\\s+([A-Za-z_][A-Za-z0-9_]*)';
const FN_DECL_RE = new RegExp("\\b" + FN_DECL_SOURCE, "g");
const FN_ANCHORED_RE = new RegExp("^" + FN_DECL_SOURCE);
const BLOCK_RE =
  /\b(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:unsafe\s+)?(impl|trait|mod)\b/g;
const PLACEHOLDER_RE = /\b(?:todo|unimplemented)!\s*\(/;

/** A `fn` item located in a file, with the span needed to replace it whole. */
type FnItem = {
  /** Offset of the item's first keyword (`pub`, `const`, ... or `fn`). */
  start: number;
  /** Offset of the `{` opening the body, or of the `;` ending a declaration. */
  headerEnd: number;
  /** Offset of the matching `}`, or of the `;` for a bodyless declaration. */
  close: number;
  /** Offset where the contiguous doc/attribute block above the item begins. */
  attrStart: number;
  attrs: string[];
  /** Header of the nearest enclosing `impl`/`trait`/`mod`, or "". */
  enclosing: string;
  /** 1-indexed line of `start`. */
  line: number;
  signature: string;
};

/**
 * Scans forward for the `{` or `;` that ends a signature, ignoring anything
 * inside parens or brackets. Return types, generics and where-clauses cannot
 * contain a brace at depth zero, which is what makes this safe — and it is why
 * a bodyless trait declaration terminates at its own `;` instead of running on
 * into the next item's body.
 */
function headerTerminator(mask: string, from: number): number {
  let paren = 0;
  for (let j = from; j < mask.length; j++) {
    const c = mask[j];
    if (c === "(" || c === "[") paren++;
    else if (c === ")" || c === "]") paren--;
    else if (paren === 0 && (c === "{" || c === ";")) return j;
  }
  return -1;
}

/** `impl` / `trait` / `mod` blocks, so a method can be attributed to one. */
function enclosingBlocks(src: string, mask: string) {
  const out: { header: string; open: number; close: number }[] = [];
  BLOCK_RE.lastIndex = 0;
  let m: RegExpExecArray | null;
  while ((m = BLOCK_RE.exec(mask))) {
    const term = headerTerminator(mask, BLOCK_RE.lastIndex);
    // `mod foo;` declares no block, so there is nothing to be inside of.
    if (term < 0 || mask[term] === ";") continue;
    out.push({
      header: src.slice(m.index, term).replace(/\s+/g, " ").trim(),
      open: term,
      close: matchingBrace(mask, term),
    });
  }
  return out;
}

/** The contiguous run of attribute and comment lines directly above an item. */
function attrBlockAbove(src: string, start: number): { attrStart: number; attrs: string[] } {
  let at = src.lastIndexOf("\n", start - 1) + 1;
  const attrs: string[] = [];
  while (at > 0) {
    const prevStart = src.lastIndexOf("\n", at - 2) + 1;
    const line = src.slice(prevStart, at - 1).trim();
    const isAttr = line.startsWith("#[") || line.startsWith("#![");
    if (!isAttr && !line.startsWith("//")) break;
    if (isAttr) attrs.unshift(line);
    at = prevStart;
  }
  return { attrStart: at, attrs };
}

/**
 * Every function in `src` declared with this exact name.
 *
 * Three defects of the older `bodySpan` die here. The name is **compared**
 * rather than interpolated into a pattern, so a `function` argument holding
 * regex metacharacters no longer throws. The scan runs on **masked** text, so a
 * mention in a comment or a string cannot win. And it returns **all** matches
 * instead of the first — `logstat/src/lib.rs` declares `fn fmt` three times,
 * and silently editing the topmost one is not a behaviour worth keeping.
 */
function findFnItems(src: string, fnName: string): FnItem[] {
  const mask = maskLiterals(src);
  const blocks = enclosingBlocks(src, mask);
  const out: FnItem[] = [];

  FN_DECL_RE.lastIndex = 0;
  let m: RegExpExecArray | null;
  while ((m = FN_DECL_RE.exec(mask))) {
    if (m[1] !== fnName) continue;

    const start = m.index;
    const headerEnd = headerTerminator(mask, FN_DECL_RE.lastIndex);
    if (headerEnd < 0) continue;
    const close =
      mask[headerEnd] === ";" ? headerEnd : matchingBrace(mask, headerEnd);

    const { attrStart, attrs } = attrBlockAbove(src, start);
    const enclosing =
      blocks
        .filter((b) => b.open < start && start < b.close)
        .sort((a, b) => b.open - a.open)[0]?.header ?? "";

    out.push({
      start,
      headerEnd,
      close,
      attrStart,
      attrs,
      enclosing,
      line: src.slice(0, start).split("\n").length,
      signature: src.slice(start, headerEnd).replace(/\s+/g, " ").trim(),
    });
  }
  return out;
}

/** Function names actually declared in the file, for a "did you mean" list. */
function declaredNames(src: string): string[] {
  const mask = maskLiterals(src);
  const names = new Set<string>();
  FN_DECL_RE.lastIndex = 0;
  let m: RegExpExecArray | null;
  while ((m = FN_DECL_RE.exec(mask))) names.add(m[1]);
  return [...names];
}

/** The leading blank/comment/attribute run of a candidate replacement. */
function leadingAttrBlock(code: string, mask: string) {
  const codeLines = code.split("\n");
  const maskLines = mask.split("\n");
  const attrs: string[] = [];
  let offset = 0;
  let present = false;

  for (let i = 0; i < maskLines.length; i++) {
    const masked = maskLines[i].trim();
    const original = (codeLines[i] ?? "").trim();
    if (masked === "") {
      // Blank, or a comment the mask blanked out. Block comments spanning
      // several lines fall out of this correctly because they are masked whole.
      if (original !== "") present = true;
      offset += (codeLines[i] ?? "").length + 1;
      continue;
    }
    if (masked.startsWith("#[") || masked.startsWith("#![")) {
      attrs.push(original);
      present = true;
      offset += (codeLines[i] ?? "").length + 1;
      continue;
    }
    break;
  }
  return { offset, attrs, present };
}

type ParsedReplacement =
  | { ok: true; attrs: string[]; hasAttrBlock: boolean }
  | { ok: false; reason: string };

/**
 * Checks that a replacement is exactly one complete function with the expected
 * name.
 *
 * The balance check comes first and is the same one `fill_fn` uses: models run
 * out of output budget mid-expression, and a truncated item spliced verbatim
 * stops the file parsing. The "nothing after the closing brace" rule kills the
 * other observed failure — pasting the remainder of the file after the function.
 */
/**
 * Repair advice specific to the imbalance found.
 *
 * The generic "it was cut off, send something shorter" is right for a
 * truncation and WRONG for a lost escape — and wrong advice is worse than
 * none. On `iterkata-second-line` the model sent `s.split('\n')`, the escape
 * arrived as a real newline, and it re-sent the identical body five times:
 * being told to shorten a three-line body leaves no move to make. Name what is
 * actually wrong and the repair is available.
 */
/**
 * A complete function declaration at the head of a supplied helper.
 *
 * Deliberately permissive about qualifiers and deliberately strict about the
 * name: the point is to (a) confirm the text really is a function rather than a
 * bare body or a stray `use`, and (b) recover the name so a collision with an
 * existing item can be refused before anything is written.
 */
const HELPER_DECL_RE =
  /^\s*(?:#\[[^\]]*\]\s*|\/\/[^\n]*\n\s*|\/\/\/[^\n]*\n\s*)*(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/;

/**
 * Write a new body into `target`, and place any helper functions after it.
 *
 * A named top-level function rather than inline in the tool closure so the
 * tests can exercise the REAL placement: scope is the part that would fail
 * every cell identically if it were wrong, and it is checkable only against a
 * real parse.
 *
 * Helpers land at the target's own column, which is what puts them at the
 * target's own SCOPE — a method inside an `impl` gets associated functions, a
 * free function gets free functions. `findFnItems` has already computed the
 * enclosing chain, so nothing new is parsed here.
 */
function spliceBodyAndHelpers(
  src: string,
  target: FnItem,
  bodyText: string,
  helpers: string[],
): string {
  // Read the indent OF the target's first line, rather than the text between
  // the line start and `attrStart`: attrStart can already sit at the line
  // start, and then that slice is empty and every helper lands at column 0 —
  // outside the `impl` it belongs to. Caught by helpers-test.js.
  const lineStart = src.lastIndexOf("\n", Math.max(0, target.attrStart - 1)) + 1;
  const indent = /^[ \t]*/.exec(src.slice(lineStart))?.[0] ?? "";
  const helperText = helpers.length
    ? helpers.map((h) => "\n\n" + reindent(h, indent)).join("") + "\n"
    : "";
  // src.slice(target.close) begins AT the closing brace, so helpers go one
  // character in — after the function, not inside it.
  const tail = src.slice(target.close);
  return (
    src.slice(0, target.headerEnd + 1) + "\n" + bodyText + "\n" +
    tail.slice(0, 1) + helperText + tail.slice(1)
  );
}

function imbalanceHint(imbalance: string): string {
  if (imbalance.includes("broken across a line")) {
    return (
      "A character literal cannot contain a real newline. If you meant the " +
      "newline character, write it escaped as '\\n' — backslash then n — or " +
      "use a double-quoted string."
    );
  }
  if (imbalance.startsWith("unterminated")) {
    return "This usually means the text was cut off — send a shorter, complete version.";
  }
  return "Check that every bracket opened is also closed.";
}

function parseFnItem(code: string, expected: string): ParsedReplacement {
  const imbalance = unbalancedDelimiter(code);
  if (imbalance) {
    return {
      ok: false,
      reason: `the replacement has ${imbalance}. The file is unchanged. ${imbalanceHint(imbalance)}`,
    };
  }

  const mask = maskLiterals(code);
  const { offset, attrs, present } = leadingAttrBlock(code, mask);
  const rest = mask.slice(offset);

  const m = FN_ANCHORED_RE.exec(rest);
  if (!m) {
    return {
      ok: false,
      reason:
        "the replacement does not begin with a function signature. Send the " +
        "whole function starting at `fn` or `pub fn`, including its braces. " +
        "To change only the body, use fill_fn instead.",
    };
  }
  if (m[1] !== expected) {
    return {
      ok: false,
      reason:
        `you asked to replace \`${expected}\` but the replacement declares ` +
        `\`${m[1]}\`. Renaming an item fails the API check — send the same name.`,
    };
  }

  const headerEnd = headerTerminator(rest, m[0].length);
  if (headerEnd < 0 || rest[headerEnd] === ";") {
    return {
      ok: false,
      reason:
        "the replacement is a signature with no body. Send the whole function, " +
        "braces included.",
    };
  }
  const close = matchingBrace(rest, headerEnd);
  if (rest.slice(close + 1).trim() !== "") {
    return {
      ok: false,
      reason:
        "the replacement contains more than one item. Send exactly one " +
        "function per call, and call replace_fn again for the rest.",
    };
  }
  return { ok: true, attrs, hasAttrBlock: present };
}

const normalizeAttr = (a: string) => a.replace(/\s+/g, "");

/**
 * Re-hangs a replacement under a given indent.
 *
 * The whole-item analogue of `fill_fn`'s body re-indent: a method sent at
 * column 0 lands correctly inside its `impl`, and the file stays rustfmt-clean
 * whether or not the model managed indentation itself.
 */
function reindent(code: string, indent: string): string {
  const lines = code.replace(/^\n+|\n+$/g, "").split("\n");
  const widths = lines
    .filter((l) => l.trim())
    .map((l) => ((l.match(/^[ \t]*/) ?? [""])[0]).length);
  const common = widths.length ? Math.min(...widths) : 0;
  return lines.map((l) => (l.trim() ? indent + l.slice(common) : "")).join("\n");
}

/** Whether a located item is a test, which may never be rewritten. */
function isTestItem(item: FnItem, rel: string): boolean {
  return (
    item.attrs.some((a) => /^#\[(test|bench)\]$/.test(normalizeAttr(a))) ||
    /\bmod\s+tests?\b/.test(item.enclosing) ||
    rel.split(/[\\/]/)[0] === "tests"
  );
}

/** The refusal shown when a name resolves to more than one function. */
function ambiguityMessage(fnName: string, rel: string, items: FnItem[]): string {
  const rows = items.map((c) => {
    const where = c.enclosing ? `in_impl="${c.enclosing}"` : `(top level)`;
    return `  ${where}  line ${c.line}  ${c.signature}`;
  });
  return (
    `Refused: \`${fnName}\` is declared ${items.length} times in ${rel}. ` +
    `Call replace_fn again with in_impl set to one of:\n${rows.join("\n")}`
  );
}

async function rustFiles(root: string): Promise<string[]> {
  const out: string[] = [];
  const stack = [root];
  while (stack.length) {
    const dir = stack.pop()!;
    let entries;
    try {
      entries = await readdir(dir, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const e of entries) {
      if (e.name === "target" || e.name === ".git") continue;
      const p = join(dir, e.name);
      if (e.isDirectory()) stack.push(p);
      else if (e.name.endsWith(".rs")) out.push(p);
    }
  }
  return out.sort();
}


// ---------------------------------------------------------------------------
// `contract` — the spec for one function, gathered in a single call.
//
// Measured on `arena-get-mut`. The crate keeps its tests inline in src/lib.rs
// at line 256 of 530; `get_mut` is at line 154. qwen3:8b read lines 150-160 —
// the doc comment, the signature, `todo!()` — then called rust_read on
// "tests/" and got "No such file: tests/". It stopped looking. The rule it
// needed (compare `slot.generation` to `handle.generation`) lives in
// `get_mut_rejects_a_stale_handle`, 100 lines further down the file it already
// had open. Its final body omitted the generation check, `cargo check` passed,
// and it reported success.
//
// It also guessed `handle.0` on a named-field struct — E0609, which was the
// single most frequent error code across the whole sweep at 38 occurrences,
// against 18 `outline` calls. Telling the model to go and look up names does
// not work; handing it the shapes does.
// ---------------------------------------------------------------------------

/** Types the model never needs a definition for. */
const WELL_KNOWN = new Set([
  "Self", "Option", "Result", "Vec", "String", "Box", "Rc", "Arc", "RefCell",
  "Cell", "HashMap", "HashSet", "BTreeMap", "BTreeSet", "VecDeque", "Cow",
  "PhantomData", "Iterator", "IntoIterator", "Item", "Into", "From", "TryFrom",
  "Ordering", "Duration", "Path", "PathBuf", "OsStr", "OsString", "Chars",
  "Lines", "Bytes", "Range", "RangeInclusive", "Default", "Clone", "Copy",
  "Debug", "Display", "Eq", "PartialEq", "Ord", "PartialOrd", "Hash", "Send",
  "Sync", "Sized", "Fn", "FnMut", "FnOnce", "Error", "Write", "Read",
]);

/** The doc comment and attribute block directly above an item. */
function docAbove(src: string, attrStart: number, start: number): string {
  return src.slice(attrStart, start).trimEnd();
}

/**
 * A `struct` / `enum` / `union` item in full, fields and variants included.
 *
 * Handles both brace and tuple/unit forms: `headerTerminator` reports the `{`
 * or the `;`, and only the former has a matching brace to find.
 */
function findTypeItem(src: string, name: string): string | null {
  const mask = maskLiterals(src);
  // `name` is always an identifier here — it is extracted with
  // /[A-Z][A-Za-z0-9_]*/ — so interpolating it cannot inject metacharacters.
  const re = new RegExp(
    `\\b(?:pub(?:\\s*\\([^)]*\\))?\\s+)?(?:struct|enum|union)\\s+${name}\\b`,
    "g",
  );
  const m = re.exec(mask);
  if (!m) return null;
  const term = headerTerminator(mask, m.index + m[0].length);
  if (term < 0) return null;
  const end = mask[term] === ";" ? term : matchingBrace(mask, term);
  if (end < 0) return null;
  const { attrStart } = attrBlockAbove(src, m.index);
  return src.slice(attrStart, end + 1).trim();
}

/** Every function item in a file, with its span. */
function allFnItems(src: string): FnItem[] {
  const out: FnItem[] = [];
  for (const n of declaredNames(src)) out.push(...findFnItems(src, n));
  return out.sort((a, b) => a.start - b.start);
}

type FoundTest = { rel: string; name: string; text: string; via: string | null };

/**
 * Tests that exercise `fnName`: directly, or one hop through a caller.
 *
 * The hop matters for private helpers — `hex::val` has no test of its own, and
 * without it the model was handed a bare signature and invented a contract.
 */
function testsFor(
  fnName: string,
  sources: Map<string, string>,
): FoundTest[] {
  const direct: FoundTest[] = [];
  const indirect: FoundTest[] = [];
  const mentions = (body: string, name: string) =>
    new RegExp(`\\b${name}\\s*\\(`).test(body);

  // Files containing something that calls the target. Macro-generated tests
  // cannot be linked by name — heck's table expands to `to_kebab_case()` while
  // the target is `transform`, three hops down through a Display impl — so
  // locality is the only workable link: tests sitting in the same file as a
  // caller are testing that caller, and therefore the target.
  const callerFiles = new Set<string>();

  for (const [rel, src] of sources) {
    const mask = maskLiterals(src);
    const items = allFnItems(src);
    for (const mt of macroTests(rel, src)) {
      // A generator whose body names the target directly is a DIRECT test.
      if (mentions(mt.text, fnName)) direct.push(mt);
    }
    for (const item of items) {
      const body = mask.slice(item.headerEnd, item.close + 1);
      const isTest = isTestItem(item, rel);
      const name = item.signature.match(/fn\s+([A-Za-z_][A-Za-z0-9_]*)/)?.[1] ?? "?";
      if (isTest && mentions(body, fnName)) {
        direct.push({ rel, name, text: src.slice(item.start, item.close + 1), via: null });
      } else if (!isTest && name !== fnName && mentions(body, fnName)) {
        callerFiles.add(rel);
        // This ordinary function calls the target; its tests are the next-best
        // contract. Collected only if nothing direct turns up.
        for (const [rel2, src2] of sources) {
          const mask2 = maskLiterals(src2);
          for (const t of allFnItems(src2)) {
            if (!isTestItem(t, rel2)) continue;
            const tbody = mask2.slice(t.headerEnd, t.close + 1);
            if (!mentions(tbody, name)) continue;
            const tname = t.signature.match(/fn\s+([A-Za-z_][A-Za-z0-9_]*)/)?.[1] ?? "?";
            indirect.push({ rel: rel2, name: tname, text: src2.slice(t.start, t.close + 1), via: name });
          }
        }
      }
    }
  }
  // Macro tables living beside a caller. Same fallback rule as the one-hop
  // path: only consulted when nothing names the target directly.
  if (!direct.length) {
    for (const rel of callerFiles) {
      for (const mt of macroTests(rel, sources.get(rel) ?? "")) {
        indirect.push({ ...mt, via: `callers in ${rel}` });
      }
    }
  }

  // One hop is a FALLBACK, not a supplement. Mixing caller-tests in beside
  // direct ones dilutes the spec and spends context on tests that specify a
  // different function — and it contradicts what this function's own comment
  // promises, which is the exact defect just fixed in rust-gate's reporting.
  const chosen = direct.length ? direct : indirect;
  const seen = new Set<string>();
  const uniq = chosen.filter((t) => !seen.has(t.rel + t.name) && seen.add(t.rel + t.name));
  return selectTests(uniq);
}

/**
 * Show every test. All of them.
 *
 * This was `.slice(0, 4)`, then briefly a token budget with a diversity
 * ranking. Both were wrong for the same reason: they were rationing a resource
 * that is no longer scarce. Measured cost of showing EVERYTHING —
 * 747 tokens for `arena-remove`, 908 for `dedent`, 1,427 for `rctree-append`,
 * 2,236 for `ordered-float`, the largest in the set. Against a 32,768 window
 * where the retry loop now resets context every attempt, that is noise.
 *
 * The cap was not free. `textwrap-dedent` declares ten `dedent` tests and every
 * one involving a tab sat past position four, so the model was shown four
 * space-only tests, told by the prompt that "those tests are the specification"
 * and "do not go hunting for tests yourself", then graded on all fifteen. It
 * scored exactly 8/15 on every rep of every config — a deterministic ceiling,
 * because it was correctly solving the problem it had been shown.
 *
 * The valve below is a SAFETY LIMIT, not a policy. It sits far above anything
 * measured so it never trips in practice; it exists because WIDE2 sessions were
 * observed peaking at 31,757 input tokens of a 32,768 window on qwen3-coder,
 * which carries no reasoning at all. gpt-oss:20b, which does, dies at exactly
 * 32,768. If it ever does trip, what was dropped is REPORTED — a model told its
 * spec is complete when it is not is the `all gates passed` defect again.
 */
function selectTests(all: FoundTest[]): FoundTest[] {
  const VALVE = Number(process.env.RUST_FILL_TEST_TOKENS ?? 8000);
  const out: FoundTest[] = [];
  let spent = 0;
  for (const t of all) {
    const cost = Math.ceil(t.text.length / 4);
    if (out.length && spent + cost > VALVE) continue;
    out.push(t);
    spent += cost;
  }
  (out as FoundTest[] & { withheld?: number }).withheld = all.length - out.length;
  return out;
}

/**
 * Tests generated by a `macro_rules!` table, which no `fn` scan can see.
 *
 * `heck` writes all 128 of its tests this way:
 *
 *     macro_rules! t {
 *         ($t:ident : $s1:expr => $s2:expr) => {
 *             #[test] fn $t() { assert_eq!($s1.to_kebab_case(), $s2) }
 *         };
 *     }
 *     t!(test1: "CamelCase" => "camel-case");
 *
 * `allFnItems` parses `fn` declarations, and `t!(...)` is not one, so `contract`
 * reported "no test mentions `transform`" and handed the model 260 tokens — a
 * signature and two neighbours — for a 78-line function graded on 128 tests. It
 * reached 92/128 by reverse-engineering the spec from gate failures alone.
 *
 * The macro plus its invocation list is a BETTER contract than the expanded
 * functions would be: it is a dense input-to-output table, about 50 characters
 * per case. Returned as one synthetic test per file so it reads as a unit.
 */
function macroTests(rel: string, src: string): FoundTest[] {
  const out: FoundTest[] = [];
  const decl = /macro_rules!\s+([A-Za-z_][A-Za-z0-9_]*)\s*\{/g;
  let m: RegExpExecArray | null;
  while ((m = decl.exec(src))) {
    const name = m[1];
    // Brace-match the macro body so nested braces do not end it early.
    let i = src.indexOf("{", m.index + m[0].length - 1), depth = 0, close = i;
    for (; i < src.length; i++) {
      if (src[i] === "{") depth++;
      else if (src[i] === "}") { depth--; if (!depth) { close = i; break; } }
    }
    const body = src.slice(m.index, close + 1);
    if (!/#\[(test|bench)\]/.test(body)) continue;   // not a test generator

    // Every invocation of it in this file.
    const calls: string[] = [];
    const inv = new RegExp(String.raw`^[ \t]*${name}!\s*[({\[][\s\S]*?[)}\]]\s*;`, "gm");
    let c: RegExpExecArray | null;
    while ((c = inv.exec(src))) calls.push(c[0].trim());
    if (!calls.length) continue;

    out.push({
      rel,
      name: `${name}! x${calls.length}`,
      text: `${body}\n\n// ${calls.length} cases generated by \`${name}!\`:\n${calls.join("\n")}`,
      via: null,
    });
  }
  return out;
}

export default function (pi: ExtensionAPI) {

  pi.registerTool({
    name: "contract",
    label: "Show a function's contract",
    description:
      "Everything that specifies ONE function, in a single call: its signature " +
      "and doc comment, the definitions of every type it names with fields and " +
      "variants in full, and the tests that exercise it with their assertions. " +
      "Call this before writing a body. Tests frequently live inside the same " +
      "file rather than under tests/ — this finds them either way.",
    promptSnippet: "Show the contract for a function before implementing it",
    promptGuidelines: [
      "Call contract on the target function before your first fill_fn. The tests it returns are the specification, and the type shapes it returns are the exact field and variant names to use — do not guess them.",
    ],
    parameters: Type.Object({
      path: Type.String({
        description: 'File containing the function, e.g. "src/lib.rs"',
      }),
      function: Type.String({ description: "Name of the function" }),
      in_impl: Type.Optional(
        Type.String({
          description:
            'Disambiguator when the name is declared more than once, e.g. "impl<T> Arena<T>"',
        }),
      ),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rel = params.path as string;
      const fnName = params.function as string;
      if (!rel || !fnName) return text("contract needs both `path` and `function`.");

      const abs = resolve(ctx.cwd, rel);
      const src = await readFile(abs, "utf8").catch(() => null);
      if (src === null) return text(`No such file: ${rel}`);

      let items = findFnItems(src, fnName).filter((i) => src[i.headerEnd] === "{");
      const inImpl = params.in_impl as string | undefined;
      if (inImpl) items = items.filter((i) => i.enclosing.includes(inImpl));
      if (items.length === 0) {
        const near = declaredNames(src).slice(0, 20).join(", ");
        return text(`No function \`${fnName}\` in ${rel}. Declared there: ${near}`);
      }
      if (items.length > 1) return text(ambiguityMessage(fnName, rel, items));
      const item = items[0];

      // The whole crate, plus tests/, because a function's spec is wherever its
      // tests happen to live and the model should not have to guess.
      const sources = new Map<string, string>();
      for (const dir of ["src", "tests"]) {
        for (const f of await rustFiles(resolve(ctx.cwd, dir)).catch(() => [])) {
          const s = await readFile(f, "utf8").catch(() => null);
          if (s !== null) sources.set(relative(ctx.cwd, f), s);
        }
      }
      if (!sources.size) sources.set(rel, src);

      const out: string[] = [];
      out.push(`# contract for \`${fnName}\` — ${rel}:${item.line}`);
      if (item.enclosing) out.push(`in ${item.enclosing}`);
      out.push("");
      const doc = docAbove(src, item.attrStart, item.start);
      if (doc) out.push(doc);
      out.push(item.signature);

      // Type shapes. E0609 ("no field on type") was the most frequent error in
      // the whole sweep; every one of them is a field name the model could have
      // been shown instead of guessing.
      const named = new Set<string>();
      for (const m of item.signature.matchAll(/\b([A-Z][A-Za-z0-9_]*)\b/g)) {
        if (!WELL_KNOWN.has(m[1])) named.add(m[1]);
      }
      for (const m of (item.enclosing ?? "").matchAll(/\b([A-Z][A-Za-z0-9_]*)\b/g)) {
        if (!WELL_KNOWN.has(m[1])) named.add(m[1]);
      }
      const shapes: string[] = [];
      for (const name of named) {
        for (const [, s] of sources) {
          const t = findTypeItem(s, name);
          if (t) { shapes.push(t); break; }
        }
      }
      if (shapes.length) {
        out.push("", "## types named above", "", ...shapes.map((s) => s.slice(0, 700)));
      }

      const tests = testsFor(fnName, sources);
      const withheld = (tests as typeof tests & { withheld?: number }).withheld ?? 0;
      if (tests.length) {
        out.push("", `## tests that exercise \`${fnName}\` (${tests.length}${withheld ? ` of ${tests.length + withheld}` : ""})`, "");
        if (withheld) {
          // Never let a partial spec read as a complete one.
          out.push(
            `**${withheld} further test${withheld === 1 ? " was" : "s were"} not included here to save context.**`,
            "Treat the ones below as examples of the contract, not the whole of it.",
            "",
          );
        }
        for (const t of tests) {
          out.push(`// ${t.rel}${t.via ? `  (via \`${t.via}\`)` : ""}`);
          out.push(t.text.slice(0, 1200));
          out.push("");
        }
      } else {
        out.push(
          "",
          `## no test mentions \`${fnName}\``,
          "",
          "Nothing in src/ or tests/ calls it by name. Its contract is the doc",
          "comment and signature above; if a caller is tested, read that caller.",
        );
      }

      // The crate's own idioms, as the two nearest implemented neighbours.
      //
      // Information, not instruction — the distinction that has decided every
      // guidance change here. Telling a model to "write idiomatic Rust" does
      // nothing; showing it that this file answers the same question with an
      // iterator chain lets it match. `textwrap::dedent`'s reference body is
      // two hand-rolled index loops that `char_indices().find(..)` collapses to
      // one line each, and nothing in the tool output ever showed it that.
      //
      // Neighbours, not arbitrary functions: adjacency is what makes them the
      // same KIND of code. Placeholders are skipped — an unimplemented sibling
      // teaches nothing and on this ladder is often the next unit.
      const neighbours = allFnItems(src)
        .filter((f) => f.start !== item.start && !PLACEHOLDER_RE.test(src.slice(f.headerEnd, f.close)))
        .map((f) => ({ f, gap: Math.abs(f.start - item.start) }))
        .sort((a, b) => a.gap - b.gap)
        .slice(0, 2)
        .map(({ f }) => src.slice(f.start, f.close + 1))
        .filter((t) => t.split("\n").length <= 30);
      if (neighbours.length) {
        out.push(
          "",
          `## how ${rel} writes its other functions`,
          "",
          "Shown so the style you write matches the code around it.",
          "",
        );
        for (const n of neighbours) out.push(n.slice(0, 900), "");
      }

      return text(out.join("\n"));
    },
  });

  pi.registerTool({
    name: "list_todos",
    label: "List unimplemented functions",
    description:
      "List every function still containing todo!() or unimplemented!(), with " +
      "its file, line, signature and doc comment. This is the work queue — " +
      "call it first to see what needs implementing, instead of reading files " +
      "to hunt for them.",
    promptSnippet: "List functions that still need implementing",
    promptGuidelines: [
      "Start with list_todos to find the work, then fill_fn to do it. Do not read whole files looking for todo!().",
    ],
    parameters: Type.Object({
      path: Type.Optional(
        Type.String({ description: "Directory to scan; defaults to src" }),
      ),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rootRel = (params.path as string) ?? "src";
      const root = resolve(ctx.cwd, rootRel);
      try {
        if (!(await stat(root)).isDirectory()) return text(`Not a directory: ${rootRel}`);
      } catch {
        return text(`No such directory: ${rootRel}`);
      }

      const marker = /\b(todo|unimplemented)!\s*\(/;
      const fnSig = /^\s*(pub(\s*\([^)]*\))?\s+)?(async\s+)?(unsafe\s+)?(extern\s+"[^"]*"\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/;

      // Tests are the specification, but nothing told the model where they
      // are. Measured on `hex`: `val` is private with no doc comment, so the
      // work queue handed over a bare signature; the model invented a contract
      // (a bounds check) instead of the hex-digit decode the tests require, and
      // two tests failed on the wrong character and index. Naming the tests
      // that mention a function costs a few lines and points at the answer.
      const scanFiles = new Set([
        ...(await rustFiles(root)),
        ...(await rustFiles(resolve(ctx.cwd, "tests")).catch(() => [])),
      ]);

      // callee -> tests calling it directly, and callee -> ordinary callers.
      // A private helper like `val` has no direct test, so one hop through its
      // callers is what turns "no contract" into "read test_invalid_char".
      const testsByName = new Map<string, string[]>();
      const callersByName = new Map<string, Set<string>>();
      const anyFn = /^\s*(?:pub(?:\s*\([^)]*\))?\s+)?(?:async\s+)?(?:unsafe\s+)?(?:const\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/;

      for (const file of scanFiles) {
        const src = await readFile(file, "utf8").catch(() => "");
        const lines = src.split("\n");
        // Same rule as the placeholder scan below: detect on masked text, read
        // content from raw. Otherwise a commented-out call is recorded as a
        // test that exercises the function, and the model is pointed at prose.
        const masked = maskLiterals(src).split("\n");
        const rel = relative(ctx.cwd, file);
        let current: string | null = null;
        let currentLine = 0;
        let currentIsTest = false;

        for (let i = 0; i < lines.length; i++) {
          const sig = anyFn.exec(masked[i] ?? "");
          if (sig) {
            const preceding = lines.slice(Math.max(0, i - 4), i).join("\n");
            current = sig[1];
            currentLine = i + 1;
            currentIsTest = /#\[(?:\w+::)*test\]/.test(preceding);
            continue;
          }
          if (!current) continue;

          for (const id of (masked[i] ?? "").matchAll(/\b([A-Za-z_][A-Za-z0-9_]*)\s*\(/g)) {
            const callee = id[1];
            if (callee === current) continue;
            if (currentIsTest) {
              const entry = `${rel}:${currentLine} ${current}`;
              const list = testsByName.get(callee) ?? [];
              if (!list.includes(entry)) list.push(entry);
              testsByName.set(callee, list);
            } else {
              const set = callersByName.get(callee) ?? new Set<string>();
              set.add(current);
              callersByName.set(callee, set);
            }
          }
        }
      }

      /** Direct tests if any, otherwise the tests of this function's callers. */
      const contractFor = (name: string): string[] => {
        const direct = testsByName.get(name) ?? [];
        if (direct.length) return direct.slice(0, 4);
        const out: string[] = [];
        for (const caller of callersByName.get(name) ?? []) {
          for (const t of testsByName.get(caller) ?? []) {
            const entry = `${t}  (via ${caller})`;
            if (!out.includes(entry)) out.push(entry);
          }
        }
        return out.slice(0, 4);
      };

      const found: string[] = [];
      for (const file of await rustFiles(root)) {
        const src = await readFile(file, "utf8").catch(() => "");
        const lines = src.split("\n");
        // Detect on MASKED text so a comment or string that merely mentions
        // `todo!()` is not reported as work. maskLiterals blanks in place, so
        // line indices still line up with `lines` for reading content back.
        //
        // Measured: strsim-rs is solved at baseline and its curriculum comment
        // reads "appears with todo!() bodies". list_todos reported that as a
        // placeholder, the model dutifully "implemented" an already-correct
        // `generic_hamming`, and broke a working crate — twice in three runs.
        // The control task is precisely where this does the most damage.
        const masked = maskLiterals(src).split("\n");
        const rel = relative(ctx.cwd, file);

        for (let i = 0; i < lines.length; i++) {
          if (!marker.test(masked[i] ?? "")) continue;

          // Walk back to the enclosing signature, then collect its doc comment.
          let sigLine = -1;
          for (let j = i; j >= 0 && i - j < 80; j--) {
            // Masked, so a commented `// fn foo` cannot be picked as the owner
            // of a real placeholder further down the file.
            if (fnSig.test(masked[j] ?? "")) { sigLine = j; break; }
          }
          if (sigLine < 0) continue;

          const name = fnSig.exec(masked[sigLine] ?? "")?.[6] ?? "?";
          const docs: string[] = [];
          for (let d = sigLine - 1; d >= 0; d--) {
            const t = lines[d].trim();
            if (t.startsWith("///") || t.startsWith("//!")) docs.unshift(t);
            else if (t.startsWith("#[")) continue;
            else break;
          }

          const tests = contractFor(name);
          found.push(
            `${rel}:${sigLine + 1}  ${name}\n` +
              `    ${lines[sigLine].trim()}` +
              (docs.length ? `\n${docs.map((d) => `    ${d}`).join("\n")}` : "") +
              (tests.length
                ? `\n    contract — read these tests:\n${tests
                    .map((t) => `      ${t}`)
                    .join("\n")}`
                : ""),
          );
        }
      }

      return text(
        found.length
          ? `${found.length} unimplemented function(s):\n\n${found.join("\n\n")}`
          : "No todo!() or unimplemented!() found.",
      );
    },
  });

  pi.registerTool({
    name: "fill_fn",
    label: "Fill function body",
    description:
      "Replace the body of a named function with the code you provide, then " +
      "run cargo check and report the result. Give only the statements that go " +
      "inside the braces — do not repeat the signature and do not include the " +
      "outer braces. This is the preferred way to implement a function: you " +
      "never have to reproduce existing text or track line numbers. " +
      "You may also pass `helpers`: complete extra functions, each starting at " +
      "`fn`, which are placed beside this one. They are checked and written in " +
      "the same step, so a long body can be split rather than sent whole.",
    promptSnippet: "Replace a named function's body and re-check it",
    promptGuidelines: [
      "Use fill_fn to implement a function; supply only the body, without the signature or outer braces.",
      "fill_fn re-runs cargo check itself, so there is no need to compile separately afterwards.",
    ],
    parameters: Type.Object({
      path: Type.String({ description: "File containing the function" }),
      function: Type.String({ description: "Function name, e.g. \"from_hex\"" }),
      body: Type.String({
        description: "Statements to place inside the braces, without the braces",
      }),
      helpers: Type.Optional(
        Type.Array(Type.String(), {
          description:
            "Optional complete helper functions to add next to this one, each " +
            "starting at `fn` and including its braces. Use them to keep the " +
            "body short: move a nested type or a self-contained step out into " +
            "its own function instead of writing one long body.",
        }),
      ),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rel = (params.path ?? params.file) as string | undefined;
      const fnName = (params.function ?? params.name ?? params.fn) as string | undefined;
      if (!rel) return text("Missing required argument: path");
      if (!fnName) return text("Missing required argument: function");

      const abs = resolve(ctx.cwd, rel);
      return withFileMutationQueue(abs, async () => {
        let src: string;
        try {
          src = await readFile(abs, "utf8");
        } catch {
          return text(`No such file: ${rel}`);
        }

        const candidates = findFnItems(src, fnName);
        if (candidates.length === 0) {
          const names = declaredNames(src).slice(0, 25);
          return text(
            `No function named \`${fnName}\` in ${rel}. ` +
              `Functions found: ${names.join(", ") || "none"}.`,
          );
        }

        // Several functions can share a name. Where exactly one still holds a
        // placeholder, that one is unambiguously the target — which is free,
        // and strictly stronger than taking the first textual match:
        // `semver/src/parse.rs` declares `from_str` five times and the old code
        // hit the right one by luck. Refusing outright would regress it, so the
        // rule here is narrower than `replace_fn`'s.
        const open = candidates.filter((c) =>
          PLACEHOLDER_RE.test(src.slice(c.headerEnd, c.close)),
        );
        const target =
          candidates.length === 1 ? candidates[0] : open.length === 1 ? open[0] : null;
        if (!target) {
          return text(ambiguityMessage(fnName, rel, candidates));
        }
        if (src[target.headerEnd] === ";") {
          return text(
            `Refused: \`${fnName}\` in ${rel} is a declaration with no body ` +
              `(line ${target.line}). There is nothing to fill.`,
          );
        }
        const span = { open: target.headerEnd, close: target.close };

        // Refuse a body that cannot parse, rather than writing it and letting
        // the file break. Truncation at the output limit is the common cause.
        const raw = String(params.body ?? "");
        const imbalance = unbalancedDelimiter(raw);
        if (imbalance) {
          return text(
            `Did not write \`${fnName}\`: the body has ${imbalance}. ` +
              `The file is unchanged. ${imbalanceHint(imbalance)}`,
          );
        }

        // Optional helper functions, written in the same step as the body.
        //
        // Why this exists: `fill_fn` swaps a body inside a fixed signature, so
        // until now the model could not write a helper, could not hoist a
        // nested type to module scope, could not build a long body in stages.
        // Measured on qwen3:8b — 1 of 21 cells solved where the reference body
        // is >=17 lines, while zero of those failures were truncation. The long
        // band was unreachable by construction, not by inability.
        //
        // Validated as a SET before anything is written: a partially applied
        // batch is how a single bad body compounded into an unparseable file
        // and a run of 0/0 cells.
        const helperList = Array.isArray(params.helpers)
          ? (params.helpers as unknown[]).map((h) => String(h))
          : [];
        const helperNames: string[] = [];
        for (const h of helperList) {
          const bad = unbalancedDelimiter(h);
          if (bad) {
            return text(
              `Did not write \`${fnName}\`: a helper has ${bad}. ` +
                `The file is unchanged. ${imbalanceHint(bad)}`,
            );
          }
          const named = HELPER_DECL_RE.exec(h);
          if (!named) {
            return text(
              `Did not write \`${fnName}\`: every helper must be a complete ` +
                `function starting at \`fn\`, including its braces. One began ` +
                `${JSON.stringify(h.slice(0, 60))}. The file is unchanged.`,
            );
          }
          helperNames.push(named[1]);
        }
        const already = new Set(declaredNames(src));
        const clashing = [...new Set(helperNames.filter((n) => already.has(n)))];
        const repeated = [...new Set(helperNames.filter((n, k) => helperNames.indexOf(n) !== k))];
        if (clashing.length || repeated.length) {
          // A duplicate definition is E0428, which reads as a model failure
          // rather than the tool one it is. Name the collision instead.
          const parts = [
            clashing.length ? `\`${clashing.join("`, `")}\` already exist(s) in ${rel}` : "",
            repeated.length ? `\`${repeated.join("`, `")}\` given more than once` : "",
          ].filter(Boolean);
          return text(
            `Did not write \`${fnName}\`: ${parts.join("; ")}. The file is ` +
              `unchanged. Rename the helper, or call fill_fn on the existing ` +
              `function to change it.`,
          );
        }

        // Format on save, at the target's REAL nesting.
        //
        // The old code indented every body to a flat four spaces. Nine of the
        // twenty bench units are methods inside an `impl`, whose bodies belong
        // at eight — so those cells failed the fmt gate by construction, before
        // the model had written anything wrong.
        const bodyLineStart =
          src.lastIndexOf("\n", Math.max(0, target.attrStart - 1)) + 1;
        const ownIndent = /^[ \t]*/.exec(src.slice(bodyLineStart))?.[0] ?? "";
        const flat = raw
          .replace(/^\n+|\n+$/g, "")
          .split("\n")
          .map((l) => (l.trim() ? `    ${l.replace(/^\s{0,4}/, "")}` : ""))
          .join("\n");
        const bodyText = shiftIndent(
          (await rustfmtBody(flat, await crateEdition(ctx.cwd))) ?? flat,
          `${ownIndent}    `,
        );

        const updated = spliceBodyAndHelpers(src, target, bodyText, helperList);
        await writeFile(abs, updated, "utf8");

        const diagnostics = await gate(ctx.cwd);
        const added = helperNames.length
          ? ` Added ${helperNames.length} helper(s): \`${helperNames.join("`, `")}\`.`
          : "";
        return text(
          `Filled \`${fnName}\` in ${rel}.${added} ${noteAttempt(rel, fnName)}.` +
            (diagnostics ? `\n\n--- cargo check ---\n${diagnostics}` : ""),
        );
      });
    },
  });

  pi.registerTool({
    name: "replace_fn",
    label: "Replace a whole function",
    description:
      "Replace a named function entirely — signature, generics, return type " +
      "and body — with the code you provide, then run cargo check and report " +
      "the result. Send one complete function starting at `fn` or `pub fn`. " +
      "Use this to refactor; use fill_fn when only the body changes. Existing " +
      "doc comments and attributes above the function are kept.",
    promptSnippet: "Replace a named function, signature included",
    promptGuidelines: [
      "Use replace_fn to change a function's signature, types or shape; use fill_fn when only the body changes.",
      "replace_fn re-runs cargo check itself, so there is no need to compile separately afterwards.",
    ],
    parameters: Type.Object({
      path: Type.String({ description: "File containing the function" }),
      function: Type.String({ description: 'Function name, e.g. "parse_config"' }),
      code: Type.String({
        description:
          "The complete replacement function, starting at `fn` or `pub fn`, " +
          "including its signature, braces and body. Exactly one function.",
      }),
      in_impl: Type.Optional(
        Type.String({
          description:
            "Only needed when the file declares this name more than once: any " +
            'text from the enclosing impl/trait header, e.g. "Display for Level".',
        }),
      ),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rel = (params.path ?? params.file) as string | undefined;
      const fnName = (params.function ?? params.name ?? params.fn) as string | undefined;
      if (!rel) return text("Missing required argument: path");
      if (!fnName) return text("Missing required argument: function");
      // `code` is the declared key; the aliases catch the `fill_fn` habit
      // transferring across. Sending a bare body is safe to accept here only
      // because the item check below rejects it and names the right tool.
      const code = String(params.code ?? params.replacement ?? params.body ?? "");
      if (!code.trim()) return text("Missing required argument: code");

      const abs = resolve(ctx.cwd, rel);
      return withFileMutationQueue(abs, async () => {
        let src: string;
        try {
          src = await readFile(abs, "utf8");
        } catch {
          return text(`No such file: ${rel}`);
        }

        let candidates = findFnItems(src, fnName);
        if (candidates.length === 0) {
          const names = declaredNames(src).slice(0, 25);
          return text(
            `No function named \`${fnName}\` in ${rel}. ` +
              `Functions found: ${names.join(", ") || "none"}.`,
          );
        }

        const hint = (params.in_impl as string | undefined)?.trim();
        if (hint && candidates.length > 1) {
          const narrowed = candidates.filter((c) => c.enclosing.includes(hint));
          if (narrowed.length) candidates = narrowed;
        }
        // Unlike `fill_fn`, this refuses rather than guessing: a refactor edits
        // functions that compile fine, so there is no placeholder to single one
        // out, and picking the wrong `fmt` silently corrupts a working crate.
        if (candidates.length > 1) {
          return text(ambiguityMessage(fnName, rel, candidates));
        }

        const target = candidates[0];
        if (src[target.headerEnd] === ";") {
          return text(
            `Refused: \`${fnName}\` in ${rel} is a declaration with no body ` +
              `(line ${target.line}). Replacing it would change a trait's ` +
              `contract; implement it in the impl block instead.`,
          );
        }
        // A name that collides with a test costs the whole run: rewriting a
        // test scores the cell INVALID, and withdrawing the capability is the
        // only thing measured to work where forbidding it in prose does not.
        if (isTestItem(target, rel)) {
          return text(
            `Refused: \`${fnName}\` in ${rel} is a test (line ${target.line}). ` +
              `Tests may not be modified — a run that changes one is discarded.`,
          );
        }

        const parsed = parseFnItem(code, fnName);
        if (!parsed.ok) {
          return text(`Refused: ${parsed.reason} ${rel} is unchanged.`);
        }

        // Attributes and docs above the function are preserved by default. A
        // replacement that dropped `#[test]`, `#[cfg(...)]` or `#[must_use]`
        // would change behaviour with nothing to report it: no assertion is
        // removed and no test is renamed, so the count would just quietly fall.
        if (parsed.hasAttrBlock) {
          const sent = parsed.attrs.map(normalizeAttr);
          const lost = target.attrs.filter((a) => !sent.includes(normalizeAttr(a)));
          if (lost.length) {
            return text(
              `Refused: the replacement carries its own attributes but omits ` +
                `${lost.join(", ")}, which \`${fnName}\` has today. ${rel} is ` +
                `unchanged. Include them, or send the function without any ` +
                `attribute or doc lines and the existing ones will be kept.`,
            );
          }
        }

        // Replace from the start of the item's own line when nothing but
        // whitespace precedes it, so the existing indentation is consumed
        // rather than added to — otherwise a method sent at column 0 lands at
        // double indent. A one-liner like `impl A { fn f() {} }` has real code
        // before the item, so there the span starts at the item and the first
        // line gets no indent of its own.
        const lineStart = src.lastIndexOf("\n", target.start - 1) + 1;
        const ownsLine = src.slice(lineStart, target.start).trim() === "";
        const indent = ownsLine ? src.slice(lineStart, target.start) : "";
        const from = parsed.hasAttrBlock
          ? target.attrStart
          : ownsLine
            ? lineStart
            : target.start;

        const before = src.slice(0, from);
        const startLine = before.split("\n").length;
        // Format on save, same as fill_fn. A whole-item replacement carries the
        // model's own formatting for the signature and the where-clause too, so
        // this is if anything the noisier of the two paths.
        const itemCode = (await rustfmtItem(code, await crateEdition(ctx.cwd))) ?? code;
        const updated =
          before + reindent(itemCode, indent) + src.slice(target.close + 1);
        await writeFile(abs, updated, "utf8");

        const oldLines = src.slice(from, target.close + 1).split("\n").length;
        // itemCode, not code: the line count reported back must describe what
        // was actually written, which is the formatted text.
        const newLines = reindent(itemCode, "").split("\n").length;
        const diagnostics = await gate(ctx.cwd);
        return text(
          `Replaced \`${fnName}\` in ${rel} (line ${startLine}, ` +
            `${oldLines} lines -> ${newLines}). ${noteAttempt(rel, fnName)}.` +
            (diagnostics ? `\n\n--- cargo check ---\n${diagnostics}` : ""),
        );
      });
    },
  });
}
