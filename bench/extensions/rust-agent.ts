/**
 * Rust agent tooling for pi — built against measured failures.
 *
 * The failure this exists to fix, observed on rust-katas at 16k context:
 * models attempt edits and cannot land them. qwen3:8b made 54 edit attempts on
 * `hex`, and every observed outcome was
 *
 *   "Could not find the exact text in src/lib.rs. The old text must match
 *    exactly including all whitespace and newlines."
 *
 * The cause is a tooling gap, not a model deficiency. pi's `read` returns raw
 * file content with no line numbers, and pi's `edit` anchors changes by
 * reproducing existing text byte-for-byte. So the only editing route available
 * demands a capability these models do not have: exact whitespace recall.
 *
 * Two editing primitives have been tried and removed:
 *
 * - `rust_patch` required `find` to match exactly — the identical flaw as the
 *   tool it was meant to replace.
 * - `replace_lines` addressed lines by number, which fixed the recall problem
 *   but introduced a worse one. Line numbers shift after every edit, and in
 *   testing qwen3:8b called it 72 times without re-reading, splicing against
 *   stale numbering until it had duplicated the crate's test module three
 *   times. Anything requiring the model to track state across calls is unsafe
 *   at this size.
 *
 * What remains is stateless: whole-file writes here, and body-splicing by
 * function name in rust-fill.ts. Neither requires remembering anything.
 *
 * Every mutation runs cargo check and returns the diagnostics inline, so
 * compiler feedback costs the model no separate decision.
 *
 * Install: copy to ~/.pi/agent/extensions/rust-agent.ts
 */

import type { ExtensionAPI } from "@mariozechner/pi-coding-agent";
import { withFileMutationQueue } from "@mariozechner/pi-coding-agent";
import { Type } from "typebox";
import { execFile } from "node:child_process";
import { mkdir, readdir, readFile, stat, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, join, relative, resolve } from "node:path";
import { promisify } from "node:util";

const run = promisify(execFile);

function text(t: string) {
  return { content: [{ type: "text" as const, text: t }], details: {} };
}

/**
 * The error-code playbook, attached to diagnostics at the moment they appear.
 *
 * Duplicated from rust-fill.ts rather than shared, per the note on
 * `maskLiterals` below: pi discovers extensions as independent modules.
 *
 * Measured: telling the model to read ERRORS.md does not work. On a hex cell
 * qwen3:8b reasoned about the playbook 21 times and never called a tool to
 * read it; across 163 transcripts its contents had reached a model zero times.
 * Guidance the model must choose to fetch is guidance it does not fetch.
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

/** Runs the fast gate and returns compact diagnostics, or null if unavailable. */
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
 * glob 4), in files it never opens.
 *
 * NOTE: rust-fill.ts carries its own copy of this and of `runGate`. They must
 * stay identical — the tier=full `rust_gate` tool lives HERE while `fill_fn`
 * gates from THERE, so patching one and not the other silently leaves half the
 * gate calls unbaselined. That is exactly how this was missed the first time.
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
    // rust-gate exits 1 when a gate fails — the interesting case, and its
    // diagnostics are on stdout.
    const err = e as { stdout?: string };
    return typeof err.stdout === "string" && err.stdout.trim()
      ? err.stdout.trim()
      : null;
  }
}

async function withGate(cwd: string, message: string) {
  const diagnostics = await gate(cwd);
  return text(
    diagnostics ? `${message}\n\n--- cargo check ---\n${diagnostics}` : message,
  );
}

/**
 * Delimiter balance over masked text, so a brace in a string or comment does
 * not count. `rust_write` has never had this check; a body truncated mid-item
 * is written verbatim and the file stops parsing.
 */
function unbalancedIn(masked: string): string | null {
  const pairs: Record<string, string> = { ")": "(", "]": "[", "}": "{" };
  const stack: string[] = [];
  for (const c of masked) {
    if (c === "(" || c === "[" || c === "{") stack.push(c);
    else if (c in pairs) {
      const want = pairs[c];
      if (stack.pop() !== want) return `unbalanced ${c}`;
    }
  }
  return stack.length ? `unclosed ${stack[stack.length - 1]}` : null;
}

/**
 * A name-level census of what a file declares.
 *
 * Measured failure this prevents: `rust_write` regenerates rather than edits,
 * and silently drops the public API. That is what scored all three refactor
 * crates INVALID. logstat's was "removed 20 assertions" — it regenerated
 * lib.rs and dropped the inline `mod tests` entirely, which no compile check
 * can catch because the result still builds.
 *
 * Deliberately name-level only, so signature changes pass: fetchcfg must be
 * able to change `Result<_, String>` to `Result<_, ConfigError>`. Additions are
 * always allowed — that is what makes creating new types possible at all.
 * Everything is read from MASKED text, so a commented-out `// pub fn load_with`
 * cannot satisfy the census.
 */
type Census = {
  publicItems: Set<string>;
  tests: Set<string>;
  mods: Set<string>;
  assertions: number;
};

const PUB_ITEM =
  /^[ \t]*pub(?:\s*\([^)]*\))?\s+(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+(?:"[^"]*"\s+)?)?(fn|struct|enum|trait|type|const|static|mod|union)\s+([A-Za-z_][A-Za-z0-9_]*)/;
const MOD_DECL = /^[ \t]*(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+([A-Za-z_][A-Za-z0-9_]*)/;
const FN_DECL = /^[ \t]*(?:pub(?:\s*\([^)]*\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/;
const TEST_ATTR = /#\[(?:\w+(?:::\w+)*::)?test(?:\([^)]*\))?\]/;
const ASSERT = /\b(?:debug_)?assert(?:_eq|_ne)?\s*!/g;

function censusOf(src: string): Census {
  const masked = maskLiterals(src);
  const lines = masked.split("\n");
  const c: Census = {
    publicItems: new Set(),
    tests: new Set(),
    mods: new Set(),
    assertions: (masked.match(ASSERT) ?? []).length,
  };

  let testPending = false;
  for (const line of lines) {
    if (TEST_ATTR.test(line)) {
      testPending = true;
      continue;
    }

    const pub = PUB_ITEM.exec(line);
    if (pub) c.publicItems.add(`${pub[1]} ${pub[2]}`);

    const mod = MOD_DECL.exec(line);
    if (mod) c.mods.add(mod[1]);

    const fn = FN_DECL.exec(line);
    if (fn) {
      // Attributes may stack between #[test] and the fn; only a non-attribute,
      // non-blank line in between clears the flag.
      if (testPending) c.tests.add(fn[1]);
      testPending = false;
      continue;
    }
    if (testPending && line.trim() !== "" && !line.trim().startsWith("#[")) {
      testPending = false;
    }
  }
  return c;
}

/** What the replacement drops, or null if it drops nothing. */
function censusLoss(before: string, after: string): string | null {
  const a = censusOf(before);
  const b = censusOf(after);
  const missing = (from: Set<string>, to: Set<string>) =>
    [...from].filter((x) => !to.has(x));

  const lostItems = missing(a.publicItems, b.publicItems);
  const lostTests = missing(a.tests, b.tests);
  const lostMods = missing(a.mods, b.mods);
  const lostAsserts = a.assertions - b.assertions;

  const parts: string[] = [];
  if (lostItems.length) parts.push(`public items removed: ${lostItems.join(", ")}`);
  if (lostTests.length) parts.push(`tests removed: ${lostTests.join(", ")}`);
  if (lostMods.length) parts.push(`modules removed: ${lostMods.join(", ")}`);
  if (lostAsserts > 0) parts.push(`${lostAsserts} assertion(s) removed`);
  if (!parts.length) return null;

  return (
    parts.join("; ") +
    ". Rewrite the file with these kept — you may change signatures and add new " +
    "items, but nothing that exists today may be deleted or renamed."
  );
}

/** Accepts `file` as an alias for `path`; a wrong key should not cost a turn. */
function pathOf(params: Record<string, unknown>): string | undefined {
  return (params.path ?? params.file) as string | undefined;
}

/**
 * Blanks the contents of comments, strings, raw strings and char literals,
 * preserving length and newlines so indices still map back to the original.
 *
 * Scanning masked text means braces inside `"}"` or `// }` cannot move the
 * depth count. Lifetimes are the subtle case: `'a` is indistinguishable from
 * the start of an unterminated char literal, so a quote followed by an
 * identifier with no closing quote is treated as a lifetime.
 *
 * Duplicated from rust-fill.ts rather than shared: pi discovers extensions as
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
        i++;
      }
      blank(start, i);
      continue;
    }
    i++;
  }
  return out.join("");
}

function matchingBrace(mask: string, open: number): number {
  let depth = 0;
  for (let i = open; i < mask.length; i++) {
    if (mask[i] === "{") depth++;
    else if (mask[i] === "}" && --depth === 0) return i;
  }
  return mask.length - 1;
}

const ITEM_RE =
  /\b(?:pub(?:\s*\([^)]*\))?\s+)?(?:default\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?(?:extern\s+"[^"]*"\s+)?(fn|struct|enum|union|trait|impl|mod|type|static|const|macro_rules!)\b/g;

/**
 * The shape of a Rust file with function bodies removed.
 *
 * Type definitions are printed *in full* — variant and field names are the
 * whole point, and they are what a model otherwise guesses at. `impl`, `trait`
 * and `mod` blocks are descended into so their members appear; `fn` bodies are
 * skipped entirely, which also removes locals and closures from the output.
 */
function outlineOf(src: string, maxItemLines: number): string[] {
  const mask = maskLiterals(src);
  const lines = src.split("\n");

  // Byte offset -> 0-indexed line, built once.
  const lineAt = new Int32Array(mask.length + 1);
  for (let i = 0, ln = 0; i <= mask.length; i++) {
    lineAt[i] = ln;
    if (mask[i] === "\n") ln++;
  }

  const keep = (l: string) => {
    const t = l.trim();
    return t !== "" && !t.startsWith("///") && !t.startsWith("//!") && !t.startsWith("//");
  };

  const out: string[] = [];
  const emit = (from: number, to: number, cap: number) => {
    let shown = 0;
    for (let n = from; n <= to && n < lines.length; n++) {
      if (!keep(lines[n])) continue;
      if (shown >= cap) {
        out.push(`${String(n + 1).padStart(5)} |     ...`);
        return;
      }
      out.push(`${String(n + 1).padStart(5)} | ${lines[n].trimEnd()}`);
      shown++;
    }
  };

  let i = 0;
  while (i < mask.length) {
    ITEM_RE.lastIndex = i;
    const m = ITEM_RE.exec(mask);
    if (!m) break;

    const kind = m[1];
    const start = m.index;

    // Header runs to the first `{` or `;` outside parentheses or brackets.
    let j = ITEM_RE.lastIndex;
    let paren = 0;
    let terminator = -1;
    while (j < mask.length) {
      const c = mask[j];
      if (c === "(" || c === "[") paren++;
      else if (c === ")" || c === "]") paren--;
      else if (paren === 0 && (c === "{" || c === ";")) { terminator = j; break; }
      j++;
    }
    if (terminator < 0) break;

    const headerEnd = lineAt[terminator];

    if (mask[terminator] === ";") {
      emit(lineAt[start], headerEnd, maxItemLines);
      i = terminator + 1;
      continue;
    }

    const close = matchingBrace(mask, terminator);

    if (kind === "fn") {
      // Signature only; the body is what we are here to omit.
      emit(lineAt[start], headerEnd, maxItemLines);
      i = close + 1;
    } else if (kind === "struct" || kind === "enum" || kind === "union") {
      emit(lineAt[start], lineAt[close], maxItemLines);
      i = close + 1;
    } else {
      // impl / trait / mod: show the header, then walk the members.
      emit(lineAt[start], headerEnd, maxItemLines);
      i = terminator + 1;
    }
  }

  return out;
}

export default function (pi: ExtensionAPI) {
  // Withdrawing `edit` is done with pi's `--tools` allowlist, not from here.
  // The extension route does not work in print mode, which is what the bench
  // uses: `setActiveTools` cannot be called during extension loading
  // ("Extension runtime not initialized"), and `session_start` never fires
  // under `-p`. Verified by probe, not assumed.

  pi.registerTool({
    name: "rust_read",
    label: "Read with line numbers",
    description:
      "Read a source file with line numbers, for orientation. Optionally pass " +
      "start and end to read part of a large file. To change a function, use " +
      "fill_fn rather than editing by hand.",
    promptSnippet: "Read a file with line numbers",
    parameters: Type.Object({
      path: Type.String({ description: "File to read, relative to the project root" }),
      start: Type.Optional(Type.Number({ description: "First line, 1-indexed" })),
      end: Type.Optional(Type.Number({ description: "Last line, inclusive" })),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rel = pathOf(params);
      if (!rel) return text("Missing required argument: path");

      let content: string;
      try {
        content = await readFile(resolve(ctx.cwd, rel), "utf8");
      } catch {
        return text(`No such file: ${rel}`);
      }

      const lines = content.split("\n");
      const from = Math.max(1, (params.start as number) ?? 1);
      const to = Math.min(lines.length, (params.end as number) ?? lines.length);
      const width = String(to).length;

      const body = lines
        .slice(from - 1, to)
        .map((l, i) => `${String(from + i).padStart(width)} | ${l}`)
        .join("\n");

      return text(
        `${rel} (lines ${from}-${to} of ${lines.length})\n\n${body}`,
      );
    },
  });


  pi.registerTool({
    name: "outline",
    label: "Outline Rust code",
    description:
      "Show the shape of Rust code with function bodies removed: every type " +
      "with its fields and variants in full, and every function signature. " +
      "Call this whenever the compiler says a variant, field, method or type " +
      "was not found — it lists the names that do exist. Far cheaper than " +
      "reading the file: a 700-line module comes back as about 40 lines.",
    promptSnippet: "List the types and signatures in a file or directory",
    promptGuidelines: [
      "When a diagnostic says a name was not found, call outline on the file it points at before writing another body. Never guess the same kind of name twice.",
    ],
    parameters: Type.Object({
      path: Type.String({
        description: "File or directory to outline, e.g. \"src/error.rs\" or \"src\"",
      }),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rel = pathOf(params);
      if (!rel) return text("Missing required argument: path");
      const abs = resolve(ctx.cwd, rel);

      let targets: string[];
      try {
        if ((await stat(abs)).isDirectory()) {
          targets = [];
          const stack = [abs];
          while (stack.length) {
            const dir = stack.pop()!;
            for (const e of await readdir(dir, { withFileTypes: true })) {
              if (e.name === "target" || e.name === ".git") continue;
              const p = join(dir, e.name);
              if (e.isDirectory()) stack.push(p);
              else if (e.name.endsWith(".rs")) targets.push(p);
            }
          }
          targets.sort();
        } else {
          targets = [abs];
        }
      } catch {
        return text(`No such file or directory: ${rel}`);
      }

      const sections: string[] = [];
      for (const file of targets) {
        const source = await readFile(file, "utf8").catch(() => null);
        if (source === null) continue;
        const body = outlineOf(source, 40);
        if (!body.length) continue;
        sections.push(
          `${relative(ctx.cwd, file)}\n${body.join("\n")}`,
        );
      }

      return text(
        sections.length ? sections.join("\n\n") : `Nothing to outline in ${rel}.`,
      );
    },
  });

  pi.registerTool({
    name: "rust_write",
    label: "Write whole file",
    description:
      "Write a file in full, replacing any existing contents, then run cargo " +
      "check and report the result. Use for new files, or when a change is " +
      "large enough that rewriting is simpler than editing ranges.",
    promptSnippet: "Write a whole Rust file and re-check it",
    parameters: Type.Object({
      path: Type.String({ description: "File to write, relative to the project root" }),
      content: Type.String({ description: "Full contents of the file" }),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const rel = pathOf(params);
      if (!rel) return text("Missing required argument: path");
      const abs = resolve(ctx.cwd, rel);

      const content = String(params.content ?? "");

      return withFileMutationQueue(abs, async () => {
        const bad = unbalancedIn(maskLiterals(content));
        if (bad) {
          return text(
            `Did not write ${rel}: ${bad}. The content is truncated or ` +
              `malformed; it could not have compiled. Send it complete.`,
          );
        }

        // Only guard a replacement. A brand-new file has nothing to drop, and
        // refusing it would make creating types impossible — which is exactly
        // what fetchcfg and pinstate need this tool for.
        const existing = await readFile(abs, "utf8").catch(() => null);
        if (existing !== null) {
          const lost = censusLoss(existing, content);
          if (lost) return text(`Did not write ${rel}: ${lost}`);
        }

        await mkdir(dirname(abs), { recursive: true });
        await writeFile(abs, content, "utf8");
        return withGate(ctx.cwd, `Wrote ${rel}.`);
      });
    },
  });

  pi.registerTool({
    name: "rust_gate",
    label: "Run gate",
    description:
      "Verify the project. tier=fast runs cargo check only and is what to use " +
      "while iterating; tier=full also runs fmt, tests, clippy and a " +
      "placeholder scan, and is how you confirm the work is finished.",
    promptSnippet: "Compile, test and lint the Rust project",
    promptGuidelines: [
      "Finish by running rust_gate with tier=full and reporting its output.",
    ],
    parameters: Type.Object({
      tier: Type.String({ description: '"fast" or "full"' }),
    }),
    async execute(_id, params: Record<string, unknown>, _s, _u, ctx) {
      const tier = params.tier === "full" ? "full" : "fast";
      const out = await gate(ctx.cwd, tier);
      return text(out ?? "rust-gate is not on PATH; fall back to cargo directly.");
    },
  });
}
