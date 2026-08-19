#!/usr/bin/env node
/**
 * The retry loop: N fresh sessions per function, each seeded with what the
 * previous ones learned.
 *
 *   node bench/retry.mjs --model qwen3:8b --unit hex-val [--attempts 5] [--dry]
 *
 * Each attempt starts with an EMPTY context and is handed a digest instead:
 * the contract (captured once, never rediscovered) and every body already
 * tried with what the compiler said about it. Between attempts the best state
 * so far is restored, so a later attempt cannot destroy an earlier one.
 *
 * Why this shape, all measured on the 2026-08-07 sweep:
 *
 *  - CONTEXT. gpt-oss:20b runs at a p90 of 32,226 tokens against a 32,768
 *    window, and every one of its five truncations is `input + output = 32768`
 *    exactly. 76% of a dying cell's context is the model's own reasoning, and
 *    tool output is only ~7k with 0% duplication — so there is nothing to
 *    compact, only something to not re-send. A digest is ~535 tokens median.
 *
 *  - REPETITION. Dropping reasoning entirely is not the answer: the model that
 *    carries none (qwen3-coder:30b, 0% reasoning chars) re-sends byte-identical
 *    bodies at 52%, twice the rate of the two that do. What stops repetition is
 *    knowing what was already tried, which is what the digest states.
 *
 *  - REGRESSION. `ordered-float-notnan-new` hit 27/28 in seven cells across
 *    three models and lost it; `heck-transform` hit 122/128 and lost it.
 *
 * NOT a replacement for ladder.mjs. This drives ONE unit so the loop can be
 * measured against the frozen per-unit baselines before it is trusted.
 */
import { spawn, execSync, execFileSync } from "node:child_process";
import { createWriteStream, mkdirSync, existsSync, writeFileSync, readFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";
import { buildDigest, attemptBodies, lastAppliedIndex } from "./attempt-digest.mjs";
import { budgetFor, explain } from "./model-budget.mjs";
import { resetWork, scoreCell, snapshot, restore, better, rankOf, compactTranscript, runGuardedPi } from "./cell-lib.mjs";
import { REF, WORK as WORK_DEFAULT } from "./paths.mjs";

/**
 * Reset AND gut. `bench-units` sits at the `answers` tag — HEAD is the
 * solution — so a reset alone hands over the finished crate. ladder.mjs applies
 * the gut patch immediately after resetting; omitting it here made the
 * do-nothing floor read 128/128 instead of 0/128. That is exactly what --dry
 * exists to catch, and it caught it.
 */
function resetAndGut(ref, work, crate, patchPath, cwdRepo) {
  resetWork(ref, work, crate);
  const dir = join(work, crate);
  execFileSync("patch", ["-p1", "-s", "-i", join(cwdRepo, patchPath)], {
    cwd: dir, encoding: "utf8",
  });
  // Record what is already wrong BEFORE the model touches anything, so the
  // gate only ever reports what it newly introduced. Captured on the gutted
  // state, which is the state the model actually inherits.
  try {
    execFileSync("rust-gate", ["--write-baseline", ".rg-baseline.json"], {
      cwd: dir, encoding: "utf8", stdio: "pipe",
    });
  } catch (e) {
    console.error("WARNING: could not write gate baseline —", e.message.split("\n")[0]);
  }
}

/**
 * The full gate, run by the harness once a session ends.
 *
 * The model decides whether to call `rust_gate`, and across the recorded sweep
 * 46% of edits had no gate after them — so the digest could only report
 * "cargo check passed" for nearly half of what it listed. With a one-edit
 * budget it is total: the guard ends the session the moment the edit lands, so
 * the model never gets a turn in which to gate.
 *
 * Same binary, same flags, same baseline the tool uses, so what lands in the
 * digest is exactly what the model would have seen had it asked.
 */
function harnessGate(dir) {
  try {
    return execFileSync(
      "rust-gate",
      ["--tier", "full", "--format", "model", "--max-diagnostics", "5",
       "--baseline", ".rg-baseline.json"],
      { cwd: dir, encoding: "utf8", maxBuffer: 8 * 1024 * 1024 },
    );
  } catch (e) {
    // rust-gate exits non-zero whenever a gate fails, which is the case we
    // most want to carry forward.
    return typeof e.stdout === "string" && e.stdout.trim() ? e.stdout : null;
  }
}

const HERE = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const arg = (k, d) => { const i = argv.indexOf(`--${k}`); return i < 0 ? d : argv[i + 1]; };
const MODEL = arg("model", "qwen3:8b");
const UNIT = arg("unit");
/**
 * WIDE2 by default: two sessions of four edits.
 *
 * Measured over 229 chains, 5 models, budget-matched at 8 edits against FLAT8
 * (eight sessions of one):
 *
 *   FLAT8   solved 69/120 (58%)   33.9 h   318 s/edit
 *   WIDE2   solved 61/109 (56%)   11.3 h   125 s/edit
 *
 * The same solve rate for a THIRD of the wall clock. FLAT8 pays model startup
 * and crate re-reading eight times instead of twice, and buys nothing for it.
 *
 * It also loses on the axis it was designed to win. FLAT8 exists to stop
 * context growing by never iterating in-session — and it does; the growth moves
 * into the SEED instead, 4,034 -> 12,090 tokens across the eight attempts,
 * while in-session growth stays flat at ~5,000.
 *
 * CORRECTED 2026-08-10: this comment used to blame the digest for the length
 * stops below. It is not the cause. All 144 length stops in the corpus are
 * `input + output = 32768` — one budget shared with generation — and the two
 * models carrying the LARGEST digests never die at all. qwen3.6 dies on 63% of
 * its attempt-1 sessions, where the digest is zero by construction. See
 * `bench/ctx-budget.mjs`, `bench/model-budget.mjs`, and OPEN ISSUE 10 in
 * RESTART.md. `length` stops, sessions hitting the 32,768 wall:
 *
 *   qwen3.6:35b-a3b   FLAT8 69/111 (62%)   WIDE2 18/34 (53%)
 *   gemma4:26b        FLAT8 32/86  (37%)   WIDE2  4/16 (25%)
 *   gpt-oss:20b       FLAT8  3/72  ( 4%)   WIDE2  5/37 (14%)
 *
 * gpt-oss is the exception and the reason FLAT8 is worth keeping as an option:
 * it is the one model whose context pressure comes from its own reasoning
 * rather than from the seed, and it is the only one where FLAT8 wins on solves
 * (19/24 against 16/24). Reach for `--attempts 8 --max-edits 1` for models
 * like that; otherwise this default.
 */
const ATTEMPTS = Number(arg("attempts", 2));
const PROVIDER = arg("provider", "desktop");
const TOOLS = arg("tools", "read,grep,find,ls,rust_read,outline,contract,fill_fn,replace_fn,rust_gate");
// Same knobs, same defaults as ladder.mjs, so an ATTEMPT is governed exactly
// like a CELL. Shipping without these is what let one attempt send the same
// body eleven times over 493 seconds.
const TIMEOUT = Number(arg("timeout", 900));
const MAX_EDITS = Number(arg("max-edits", 4));
const CELL_EDITS = Number(arg("cell-edits", 15));
const STUCK = Number(arg("no-progress", 4));
const WEDGE = Number(arg("wedge-secs", 300));
// Chain-level guard the baseline cannot have: per-attempt guards stop thrashing
// INSIDE a session, nothing stops it ACROSS sessions. Measured: attempts 4 and
// 5 contributed zero bodies that had not already been tried.
const STOP_STALE = !argv.includes("--no-stop-if-stale");
const DRY = argv.includes("--dry");

const WORK = arg("work", WORK_DEFAULT);
const OUT = join(HERE, "results", "retry");
mkdirSync(OUT, { recursive: true });

const units = readUnits(join(HERE, "units.toml"));
const u = units.find((x) => x.name === UNIT);
if (!u) { console.error(`unknown unit: ${UNIT}\n  ${units.map((x) => x.name).join("\n  ")}`); process.exit(2); }

const crate = u.crate_path;
const dir = join(WORK, crate);
const stamp = Math.floor(Date.now() / 1000);
const best = join(OUT, `best-${stamp}-${UNIT}`);

const runPi = (prompt, transcript, stats) =>
  runGuardedPi({
    dir, prompt, transcript, model: MODEL, provider: PROVIDER, tools: TOOLS,
    timeoutSecs: TIMEOUT, maxEdits: MAX_EDITS, cellEdits: CELL_EDITS,
    stuck: STUCK, wedge: WEDGE, stats,
  });

/**
 * What this model can be handed before its own output no longer fits.
 *
 * Set BEFORE any digest is built, because `buildDigest` reads
 * DIGEST_MAX_TOKENS at call time. The old value was a flat 12,000 with no
 * relation to the window, the model, or how much the model generates — which
 * is how qwen3.6 came to be run 48 times in a window it cannot finish a turn
 * in. Nine minutes of preflight removed two models from a 16-hour sweep; this
 * costs nothing and removes a 16-hour sweep's worth of uninterpretable cells.
 */
const BUDGET = budgetFor(MODEL);
if (!process.env.DIGEST_MAX_TOKENS) process.env.DIGEST_MAX_TOKENS = String(BUDGET.digestMax);

// A sweep is driven by ladder.mjs against bench-work. Running here at the same
// time would rsync over a crate a live cell is editing and silently corrupt
// both — the same family as "never cargo build --release while a sweep runs".
// Refuse by default rather than rely on remembering.
const sweeping = (() => {
  try {
    return execSync("pgrep -af 'node bench/ladder(-next)?\\.mjs' || true", { encoding: "utf8" })
      .split("\n").some((l) => l.includes("ladder"));
  } catch { return false; }
})();
if (sweeping && WORK.includes("bench-work") && !argv.includes("--force")) {
  console.error(
    "REFUSING: a ladder sweep is running and --work points at bench-work.\n" +
    "  That would rsync over a crate a live cell is editing.\n" +
    "  Use --work <other-dir>, or --force if you are certain.",
  );
  process.exit(3);
}

console.log(`retry: ${MODEL} / ${UNIT} / up to ${ATTEMPTS} attempts`);
console.log(`guards: ${MAX_EDITS} edits/function, ${CELL_EDITS}/attempt, halt after ${STUCK} identical gate results, wedge ${WEDGE}s, wall ${TIMEOUT}s${STOP_STALE ? ", stop chain when an attempt adds nothing new" : ""}`);
console.log(`crate: ${crate}   attributed tests: ${u.attributed.length}`);
console.log(`budget: ${explain(BUDGET)}`);
if (!BUDGET.measured) {
  console.log("  (no measured output profile for this model — run one cell and add it to bench/model-budget.mjs)");
}
if (!BUDGET.feasible && !argv.includes("--force")) {
  console.error(
    `\nREFUSING: ${MODEL} generates more than this window can hold.\n` +
    "  Every session would be truncated mid-turn and scored as a failure to edit.\n" +
    "  Raise the window, pick a less verbose model, or --force to measure it anyway.",
  );
  process.exit(4);
}
if (DRY) {
  // The do-nothing floor. If this is not 0/N the unit or the scorer is broken,
  // and every number the loop produces afterwards is meaningless.
  resetAndGut(REF, WORK, crate, u.patch, join(HERE, ".."));
  const s = scoreCell(dir, REF, crate, u.attributed);
  console.log(`\n--dry (gutted, untouched): ${s.passed}/${s.total} passed, compiles=${s.compiles}, collateral=${s.collateral.length}`);
  console.log(s.passed === 0 ? "floor is 0 — correct" : "*** FLOOR IS NOT ZERO — do not trust any result ***");
  process.exit(s.passed === 0 ? 0 : 1);
}

resetAndGut(REF, WORK, crate, u.patch, join(HERE, ".."));
const transcripts = [];
const harnessGates = {};   // transcript path -> full-gate output for its end state
let bestScore = null;
// The prefix of transcripts up to and including the attempt whose state is
// currently restored in the crate. Its last applied edit is the body the next
// attempt will open the file on, and the digest numbers edits over the same
// prefix, so the two indices agree by construction.
let bestTranscripts = [];
const log = [];
const seenBodies = new Set();

for (let n = 1; n <= ATTEMPTS; n++) {
  const digest = transcripts.length
    ? buildDigest(transcripts, {
        inFileEdit: lastAppliedIndex(bestTranscripts),
        passed: bestScore?.passed,
        total: bestScore?.total,
        harnessGates,
      })
    : null;
  // The IDENTICAL baseline prompt, substituted exactly as ladder.mjs does it,
  // with the digest appended and nothing else changed. Writing a different
  // prompt here would confound the very comparison this driver exists to make:
  // any difference could be the retry loop or could be the wording. (`u.fn`
  // does not exist — the field is `u.function`; the old line rendered
  // "Implement `undefined`".)
  const prompt =
    readFileSync(join(HERE, "prompt-unit-insitu.md"), "utf8")
      .replaceAll("{{SIGNATURE}}", u.signature)
      .replaceAll("{{FILE}}", u.file)
      .replaceAll("{{LINE}}", String(u.line))
      .replaceAll("{{FN}}", u.function)
      // The prompt used to hardcode "FIVE" while the harness enforced whatever
      // --max-edits said, so a WIDE2 run told the model five and gave it four
      // — and the tool own attempt message reported four. A budget the model is
      // told that disagrees with the one enforced is the `all gates passed`
      // defect again. Substituted from the same constants that enforce it.
      .replaceAll("{{BUDGET}}", String(MAX_EDITS))
      .replaceAll("{{CELL_BUDGET}}", String(CELL_EDITS))
    + (digest ? `\n\n---\n\n# Carried forward from your earlier attempts\n\n${digest}` : "");
  writeFileSync(join(OUT, `${stamp}-${UNIT}-a${n}.prompt.md`), prompt);

  const transcript = join(OUT, `${stamp}-${UNIT}-a${n}.jsonl`);
  const t0 = Date.now();
  // The tool's attempt counter lives in the pi process and resets every
  // session, so attempt 3 was telling the model "attempt 1 of 5 on `val`"
  // while the seed above it listed ten bodies already tried for `val`. Both
  // were true and together they read as a contradiction — the same defect
  // class as `all gates passed`. Hand it the number so it can say so.
  // Count ALL prior bodies, not unique ones: the digest numbers every entry
  // it lists, repeats included, so these two must agree.
  process.env.RUST_FILL_PRIOR_EDITS = String(attemptBodies(transcripts).length);
  // The digest ladder bottoms out rather than cutting gate output — measured on
  // a 5-attempt glob-matches-from chain it floors at ~3,171 tokens however small
  // the budget. So the budget is a target, not a cap, and a seed can exceed it.
  // Say so when it happens: a preflight number that silently is not honoured is
  // the same defect as a gate that prints "all gates passed".
  const seedTokens = digest ? Math.round(digest.length / 4) : 0;
  if (seedTokens > BUDGET.digestMax) {
    console.log(
      `  NOTE: seed is ${seedTokens} tok against a digest budget of ${BUDGET.digestMax} — ` +
      "the ladder cannot compact further without cutting compiler output. " +
      "Expect truncation for this model.",
    );
  }
  const stats = {};
  const stop = await runPi(prompt, transcript, stats);
  const wall = Math.round((Date.now() - t0) / 1000);
  // Strip the token stream before the digest reads it, and before 360 of these
  // accumulate on disk.
  await compactTranscript(transcript);
  // BEFORE scoring: scoreCell does not mutate the crate, but restore() does,
  // and this must describe what the attempt actually left behind.
  const hg = harnessGate(dir);
  if (hg) harnessGates[transcript] = hg;
  transcripts.push(transcript);

  const s = scoreCell(dir, REF, crate, u.attributed);
  const kept = better(s, bestScore);
  if (kept) { snapshot(dir, best); bestScore = s; bestTranscripts = [...transcripts]; }
  else restore(best, dir);   // roll back: this attempt did not improve on the best

  // How much of this attempt was genuinely new? Uses the digest's own
  // normaliser, so "0 new" here and "byte-identical to attempt N" there can
  // never disagree.
  const bodies = attemptBodies([transcript]);
  const fresh = bodies.filter((b) => !seenBodies.has(b)).length;
  bodies.forEach((b) => seenBodies.add(b));

  log.push({ attempt: n, ...s, collateral: s.collateral.length, kept, stop, wall,
             edits: bodies.length, newBodies: fresh,
             digestTokens: seedTokens,
             // Recorded per attempt so the next analysis does not have to
             // re-parse 2,500 transcripts to ask whether the window was the
             // reason. `lengthStops > 0` means this attempt was cut off.
             lengthStops: stats.lengthStops ?? 0,
             peakInput: stats.peakInput ?? 0,
             maxOutput: stats.maxOutput ?? 0 });
  console.log(
    `[a${n}] ${s.passed}/${s.total}  compiles=${s.compiles}  collateral=${s.collateral.length}` +
    `  ${kept ? "KEPT (new best)" : "rolled back"}  ${bodies.length} edits (${fresh} new)` +
    `  seed ${seedTokens} tok  ${wall}s  ${stop}` +
    (stats.lengthStops ? `  *** ${stats.lengthStops} TRUNCATED (peak in ${stats.peakInput}, max out ${stats.maxOutput}) ***` : ""),
  );
  if (s.solved) { console.log(`\nSOLVED on attempt ${n}`); break; }
  // An attempt that produced nothing it had not already tried will not produce
  // one next time either — it is re-deriving from the same seed. Measured:
  // attempts 4 and 5 of the first smoke chain, 15 edits between them, 0 new.
  if (STOP_STALE && bodies.length && fresh === 0) {
    console.log(`\nSTOPPED: attempt ${n} produced ${bodies.length} edits and none were new.`);
    log[log.length - 1].stop = "stale";
    break;
  }
}

restore(best, dir);
const final = bestScore ?? { passed: 0, total: u.attributed.length, solved: false };
writeFileSync(join(OUT, `${stamp}-${UNIT}.json`),
  JSON.stringify({ model: MODEL, unit: UNIT, attempts: log, best: final }, null, 2));
console.log(`\nbest kept: ${final.passed}/${final.total}  solved=${!!final.solved}`);
console.log(`results: ${join(OUT, `${stamp}-${UNIT}.json`)}`);
