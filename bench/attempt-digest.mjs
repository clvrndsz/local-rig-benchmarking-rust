#!/usr/bin/env node
/**
 * Build the seed a RETRY attempt starts from.
 *
 *   node bench/attempt-digest.mjs <transcript.jsonl> [more.jsonl ...]
 *
 * The retry loop this serves: each attempt is a FRESH session (empty context),
 * seeded with this digest, up to N attempts or success. Two things make that
 * work rather than just repeat itself, and both are measured:
 *
 * 1. FACTS ARE CARRIED, NOT REDISCOVERED. gpt-oss:20b spends 10-20k tokens
 *    re-reading the crate before its first edit on the hard units
 *    (ordered-float 19,949; semver 12,932; rctree 10,688). Five attempts each
 *    paying that is the whole context saving, spent learning the same crate
 *    five times. So `contract` output is captured once and replayed.
 *
 * 2. ATTEMPTS ARE CARRIED, SO THE MODEL CANNOT SILENTLY REPEAT ITSELF.
 *    Measured across the sweep: 52% of qwen3-coder:30b's edits are byte-
 *    identical re-sends of a body it already tried (236 of 456, worst case 11x
 *    the same text). qwen3:8b 25%, gpt-oss:20b 33%. The single worst case is
 *    `iterkata-second-line`, where the same broken body went out FIVE times
 *    because nothing ever told the model it had already sent it.
 *
 * Deliberately MECHANICAL — no summariser model, no embeddings, no inference.
 * Everything here is already in the transcript; it is reformatting, not
 * generation. That keeps it deterministic, free, and impossible to hallucinate.
 *
 * It is INFORMATION, not instruction: it states what was tried and what the
 * compiler said. It does not tell the model what to do differently. Every
 * instruction-shaped intervention in this project has failed; every
 * information-shaped one has worked.
 */
import { readFileSync } from "node:fs";

const ELIDE = Number(process.env.DIGEST_ELIDE ?? 40);
const MAX_DIAG = 400;      // chars of diagnostic kept per attempt

const ANSI = /\x1b\[[0-9;]*m/g;

/**
 * The gate output, VERBATIM.
 *
 * Not summarised, not truncated. Every hand-rolled condenser here has thrown
 * away the payload: the first kept only `cargo check`, so failures read as
 * "compiled"; the second truncated at 220 chars and stopped at
 * `InvalidHexCharacter {`, cutting off `got index: 1, expected index: 3` — the
 * actual repair. rustc and libtest already format for someone who has to act on
 * the output, and `rust-gate` already bounds itself with `--max-diagnostics 5`.
 *
 * Measured over 702 real gate results: median 152 chars, p90 1,542, worst 5,689
 * (~1,422 tokens) on textwrap-dedent. Five worst-case attempts is ~7k tokens
 * against a 32,768 window. There was never anything to save.
 *
 * ANSI escapes are stripped because terminal colour codes are noise in a
 * prompt, not information. That is the only alteration.
 */
function gateText(raw) {
  return raw.replace(ANSI, "").trim();
}

/** One applied edit, what the compiler said, and what the TESTS said. */
function readAttempts(file) {
  const out = [];
  let contract = null, pending = null, pendingArgs = null;
  for (const line of readFileSync(file, "utf8").split("\n").filter(Boolean)) {
    let o; try { o = JSON.parse(line); } catch { continue; }
    if (o.type === "tool_execution_start") { pending = o.toolName; pendingArgs = o.args ?? {}; continue; }
    if (o.type !== "tool_execution_end") continue;
    // Drop the playbook block: the live gate re-attaches it on every edit, so
    // carrying it forward is duplicated tokens for information the model is
    // about to be handed again anyway.
    const text = (o.result?.content ?? o.content ?? [])
      .map((c) => c?.text ?? "").join("\n").split("--- playbook ---")[0];
    if (pending === "contract" && !contract) contract = text;
    if (pending === "fill_fn" || pending === "replace_fn") {
      const body = String(pendingArgs?.body ?? pendingArgs?.code ?? "");
      // The tool refuses malformed bodies without writing them. A refusal is
      // an attempt the model made and must not repeat, so it is recorded — but
      // marked, because the file was never changed.
      const applied = /^Filled `|^Replaced `/.test(text.trim());
      out.push({ tool: pending, fn: pendingArgs?.function ?? "?", body, applied, result: text, gate: null });
    }
    // A gate result belongs to the edit that preceded it — that is what it is
    // reporting on. Attach it there so the digest can say what the tests did,
    // not merely that it compiled.
    if (pending === "rust_gate" && out.length) out[out.length - 1].gate = gateText(text);
    pending = null; pendingArgs = null;
  }
  return { contract, attempts: out };
}


const norm = (s) => s.replace(/\s+/g, " ").trim();

/**
 * Shorten a body that is too long to carry whole.
 *
 * ELIDE was 12. Measured across 1,053 recorded bodies: median 8 lines, p75 15,
 * p90 33 — so 12 cut the middle out of 30% of them, and on `hex-val` every
 * body shared its opening and its `Ok(...)` tail while differing ONLY in the
 * error path, which is precisely what the middle window removed. The model was
 * shown five near-identical snippets whose real differences had been deleted.
 *
 * Removing elision altogether was measured too and is wrong: the worst
 * simulated chain (`glob-matches-from`) goes to 35,688 tokens against a 32,768
 * window. At 40 the same chain lands at 18,865 and 90% of bodies pass through
 * untouched, which is the balance this takes.
 */
function elide(body, ELIDE) {
  const lines = body.replace(/^\n+|\n+$/g, "").split("\n");
  if (lines.length <= ELIDE) return lines.join("\n");
  const head = ELIDE - 4;
  const tail = 3;
  return [
    ...lines.slice(0, head),
    // Count the lines actually dropped. The old marker said `length - ELIDE + 4`
    // and overstated it by three on every body it touched.
    `    // ... ${lines.length - head - tail} lines elided ...`,
    ...lines.slice(-tail),
  ].join("\n");
}

/** Longest common subsequence of two line arrays, as an index pair list. */
function lcs(a, b) {
  const n = a.length, m = b.length;
  const dp = Array.from({ length: n + 1 }, () => new Uint32Array(m + 1));
  for (let i = n - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      dp[i][j] = a[i] === b[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1]);
    }
  }
  const pairs = [];
  let i = 0, j = 0;
  while (i < n && j < m) {
    if (a[i] === b[j]) { pairs.push([i, j]); i++; j++; }
    else if (dp[i + 1][j] >= dp[i][j + 1]) i++;
    else j++;
  }
  return pairs;
}

/**
 * A body rendered as its difference from an earlier attempt.
 *
 * The failure this fixes, measured on the smoke chain: five `hex-val` bodies
 * that differed in two lines were each printed in full and each had those two
 * lines elided, so the digest showed the model five blocks it could not tell
 * apart. A diff states the one thing that changed, and states it in less space
 * than the body it replaces.
 *
 * Only used when the bodies are mostly shared. Below that threshold a diff is
 * longer and harder to read than just showing the code.
 */
function diffLines(prev, cur, maxLines = Infinity) {
  const a = prev.replace(/^\n+|\n+$/g, "").split("\n");
  const b = cur.replace(/^\n+|\n+$/g, "").split("\n");
  const pairs = lcs(a, b);
  const shared = pairs.length / Math.max(a.length, b.length);
  if (shared < 0.5) return null;
  const keepA = new Set(pairs.map((p) => p[0]));
  const keepB = new Set(pairs.map((p) => p[1]));
  const out = [];
  let i = 0, j = 0;
  const flush = () => {
    while (i < a.length && !keepA.has(i)) out.push(`- ${a[i++]}`);
    while (j < b.length && !keepB.has(j)) out.push(`+ ${b[j++]}`);
  };
  for (const [pa, pb] of pairs) {
    while (i < pa || j < pb) flush();
    // Context is one unchanged line either side of a change, so the diff reads
    // as code rather than as a list of fragments.
    const last = out[out.length - 1];
    if (last === undefined || last.startsWith("+") || last.startsWith("-")) out.push(`  ${a[pa]}`);
    i = pa + 1; j = pb + 1;
  }
  flush();
  // Trim runs of pure context down to the changes plus their neighbours.
  const keep = out.map((l, k) =>
    !l.startsWith("  ") ||
    (out[k - 1] && !out[k - 1].startsWith("  ")) ||
    (out[k + 1] && !out[k + 1].startsWith("  ")));
  const trimmed = [];
  let gap = false;
  out.forEach((l, k) => {
    if (keep[k]) { trimmed.push(l); gap = false; }
    else if (!gap) { trimmed.push("  ..."); gap = true; }
  });
  if (trimmed.length > maxLines) {
    // A diff of two long bodies is not automatically short. Keep the head,
    // where the change almost always is, and say how much was dropped.
    const head = trimmed.slice(0, maxLines);
    return [...head, `  ... ${trimmed.length - maxLines} more diff lines ...`].join("\n");
  }
  return trimmed.join("\n");
}

/**
 * Every body tried across these transcripts, normalised.
 *
 * Exported so the chain-level staleness check and the digest's repeat detection
 * use ONE implementation. Two normalisers that disagree would mean the digest
 * says "byte-identical to attempt 1" while the chain thinks the attempt was
 * novel, or the reverse — and neither error would be visible.
 */
export function attemptBodies(files) {
  const out = [];
  for (const f of files) for (const a of readAttempts(f).attempts) if (a.body) out.push(norm(a.body));
  return out;
}

/**
 * The 1-based index, in the digest's numbering, of the last edit that actually
 * reached the file. Refused edits are numbered but never written, so the body
 * sitting in the crate is the last APPLIED one.
 */
export function lastAppliedIndex(files) {
  let n = 0, last = 0;
  for (const f of files) {
    for (const a of readAttempts(f).attempts) {
      if (!a.body) continue;
      n++;
      if (a.applied) last = n;
    }
  }
  return last;
}

/**
 * @param {string[]} files      transcripts of every attempt so far, in order
 * @param {object}   [state]    what the next attempt will find in the crate
 * @param {number}   [state.inFileEdit]  digest index of the body now in the file
 * @param {number}   [state.passed]      attributed tests that body passes
 * @param {number}   [state.total]       attributed tests in this unit
 */
function renderDigest(files, state, elideAt, keepDetail = Infinity) {
  let contract = null;
  const attempts = [];
  for (const f of files) {
    const r = readAttempts(f);
    if (!contract && r.contract) contract = r.contract;
    // The harness runs the full gate itself once the session ends, and that
    // result describes the state the LAST APPLIED edit left behind. Attach it
    // there.
    //
    // Why it exists at all: the model chooses whether to call `rust_gate`, and
    // 46% of recorded edits have no gate after them — so nearly half the digest
    // could only say "cargo check passed" while asserting the attempt failed.
    // Under a one-edit budget it is worse: the guard ends the session the
    // instant the edit lands, so the model never gets the chance, and NO entry
    // would ever carry a test result. This does not ask the model to do
    // anything differently; it supplies the outcome it could not observe.
    const mine = r.attempts;
    const lastApplied = [...mine].reverse().find((a) => a.applied);
    const hg = state.harnessGates?.[f];
    if (lastApplied && hg) lastApplied.harnessGate = gateText(hg);
    attempts.push(...mine);
  }
  if (!attempts.length && !contract) return null;

  const out = [];
  if (contract) {
    out.push("## What is already known about this code", "",
      "Captured on an earlier attempt — you do not need to re-read it.", "",
      contract.trim(), "");
  }

  if (attempts.length) {
    const seen = new Map();
    const bodies = [];
    out.push(`## Already attempted (${attempts.length})`, "",
      "Each entry is a body that was sent, and what the tools said about it.",
      "The tool output is quoted exactly as it was returned.", "");
    const stubFrom = Math.max(0, attempts.length - keepDetail);
    attempts.forEach((a, i) => {
      const key = norm(a.body);
      if (i < stubFrom) {
        // Superseded by later attempts and the seed will not otherwise fit.
        // The whole RECORD is dropped, not condensed: the first line of the
        // tool result is quoted as-is, and no diagnostic is ever rewritten or
        // cut mid-message. Every summariser this project has written destroyed
        // the payload it was shortening, so nothing here shortens one.
        const first = gateText(a.gate ?? a.result).split("\n").find((l) => l.trim()) ?? "";
        out.push(`### ${i + 1}. \`${a.fn}\` via ${a.tool} — earlier attempt, detail dropped to fit`,
          "", `> ${first.trim()}`, "");
        if (seen.get(key) === undefined) seen.set(key, i + 1);
        return;
      }
      const first = seen.get(key);
      if (first === undefined) seen.set(key, i + 1);
      out.push(`### ${i + 1}. \`${a.fn}\` via ${a.tool}${a.applied ? "" : "  (refused — file unchanged)"}`);
      if (first !== undefined) {
        out.push("", `**Byte-identical to attempt ${first}.** It produced the same result then.`, "");
      } else {
        // Prefer a diff against the nearest earlier attempt it resembles. On
        // the smoke chain every `hex-val` body differed from its predecessor in
        // two lines; printed whole they were indistinguishable at a glance, and
        // the elision window removed exactly those two lines.
        let rendered = null;
        for (let k = bodies.length - 1; k >= 0; k--) {
          const d = diffLines(bodies[k].body, a.body, elideAt * 2);
          if (d) {
            out.push("", `Same as attempt ${bodies[k].n} apart from these lines:`, "",
              "```diff", d, "```", "");
            rendered = true;
            break;
          }
        }
        if (!rendered) out.push("", "```rust", elide(a.body, elideAt), "```", "");
      }
      if (first === undefined) bodies.push({ n: i + 1, body: a.body });
      // Compiler first, then what the TESTS did. The test line is the one that
      // tells the next attempt whether this body was actually wrong.
      // Both tool results, as the tools wrote them.
      out.push("```", gateText(a.result), "```");
      if (a.gate) out.push("", "then `rust_gate`:", "", "```", a.gate, "```");
      if (a.harnessGate) {
        out.push("", "and the full gate, run on the crate this left behind:", "",
          "```", a.harnessGate, "```");
      } else if (!a.gate) {
        // Say what is and is not known. The old header asserted every entry
        // "did not succeed", while 46% of recorded edits have no test result at
        // all and show only `cargo check passed` — so the digest was
        // contradicting its own evidence on nearly half its entries.
        out.push("", "_No `rust_gate` run followed this edit, so whether it passes the tests is unknown._");
      }
      out.push("");
    });
    const dups = attempts.length - seen.size;
    if (dups) out.push(`_${dups} of these ${attempts.length} were repeats of an earlier attempt._`, "");
  }

  // What the crate actually contains right now.
  //
  // Between attempts the harness restores the best-scoring state, so the next
  // attempt opens a file that already holds one of the bodies listed above —
  // while the list reads as a record of things that did not work. On the smoke
  // chain attempt 3 opened on a body that passes every test, was told it was a
  // failure, and spent the whole attempt replacing it. Saying which one is in
  // the file, and how it scored, is the fact that was missing.
  if (state.inFileEdit) {
    out.push("## What is in the file right now", "",
      `The crate currently holds the body from attempt ${state.inFileEdit} above — ` +
      "the best-scoring one so far, restored for you.",
      typeof state.passed === "number"
        ? `It passes ${state.passed} of ${state.total} tests for this function.`
        : "",
      "", "It is a starting point, not a verdict. Read its result above before replacing it.", "");
  }
  return out.join("\n");
}

/**
 * The seed for one retry attempt, rendered as wide as the context can afford.
 *
 * Bodies go through whole wherever possible: at ELIDE=40 that is 94% of the
 * 1,051 recorded bodies, against 70% at the old 12. But widening the window
 * without a ceiling took the worst simulated chain (`glob-matches-from`,
 * 73-line bodies) to 24,996 tokens against a 32,768 window — and gpt-oss:20b
 * already dies at exactly 32,768, with 76% of a dying cell being its own
 * reasoning. A seed that leaves no room to think is worse than a narrower one.
 *
 * So: render at the widest setting, and only if that overflows re-render
 * narrower, stepping down until it fits. What shrinks is BODIES — never the
 * compiler and test output, which goes through verbatim. Every hand-rolled
 * condenser in this project destroyed the payload it was summarising, and the
 * gate output is the payload.
 */
export function buildDigest(files, state = {}) {
  const budget = Number(process.env.DIGEST_MAX_TOKENS ?? 12000);
  // Widest first. Each step gives up something less valuable than the step
  // before: first the middle of long bodies, then the tail of long diffs, and
  // only last the RECORDS of attempts that later ones have superseded. The most
  // recent attempts keep full verbatim tool output at every step.
  const ladder = [
    [ELIDE, Infinity], [30, Infinity], [20, Infinity], [12, Infinity],
    [12, 12], [12, 8], [8, 5], [6, 3],
  ];
  let last = null;
  for (const [elideAt, keepDetail] of ladder) {
    last = renderDigest(files, state, elideAt, keepDetail);
    if (last === null) return null;
    if (Math.round(last.length / 4) <= budget) return last;
  }
  return last;
}

if (process.argv[1]?.endsWith("attempt-digest.mjs")) {
  const files = process.argv.slice(2);
  if (!files.length) { console.error("usage: attempt-digest.mjs <transcript.jsonl> ..."); process.exit(2); }
  const d = buildDigest(files);
  console.log(d ?? "(nothing to digest — no contract call and no edits)");
}
