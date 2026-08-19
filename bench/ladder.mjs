#!/usr/bin/env node
/**
 * Run the single-function ladder.
 *
 *   node bench/ladder.mjs --model qwen3:8b --arm tooled --mode both --repeat 3
 *   node bench/ladder.mjs --model qwen3:8b --tier 1,3 --dry
 *
 * One cell = one unit, one mode, one repetition = one pi session with exactly
 * one `todo!()` in front of it.
 *
 * Scoring is by ATTRIBUTED TESTS — the tests that fail with this function
 * gutted and pass at the crate's `answers` tag, measured by build-units.mjs.
 * A model that does nothing therefore scores 0/N. That is the whole reason this
 * exists: the crate-level metric paid 67% for touching nothing, and ranked the
 * arm that tried below the arm that didn't.
 *
 * `collateral` counts tests that were green while gutted and are red now. It is
 * reported separately and always: a unit "solved" by breaking six other tests is
 * not solved, and until now nothing measured that.
 *
 * The working copies under bench-work/ carry NO .git on purpose. In the
 * bench-units clones the pristine solution is HEAD, so a single
 * `git checkout -- src/lib.rs` — which the baseline arm has bash to run — hands
 * the model the answer. Resetting by rsync from a reference tree removes the
 * possibility rather than forbidding it in a prompt.
 */

import { execFileSync, spawn } from "node:child_process";
import {
  readFileSync, writeFileSync, mkdirSync, existsSync, createReadStream, readdirSync,
  createWriteStream, statSync, rmSync, openSync, readSync, closeSync,
} from "node:fs";
import { createInterface } from "node:readline";
import { join, dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";
import { runTests, tallyAttributed } from "./test-names.mjs";
import { testsChanged } from "./test-integrity.mjs";

// Cold-start twins, generated and VERIFIED by build-cold.mjs. A unit only
// appears here if its extracted crate compiled, was green with the real body,
// and failed a non-empty set once gutted. Absence means "no honest twin
// exists", not "not generated yet".
const COLD = JSON.parse(
  readFileSync(new URL("./units-cold.json", import.meta.url), "utf8"),
);

// REF is the reference tree (has .git, sits at `answers`); WORK the working
// copies (no .git). Both are derived from $RUST_KATAS — see bench/paths.mjs.
import { REF, WORK } from "./paths.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = resolve(HERE, "..");

// --- args ------------------------------------------------------------------
const argv = process.argv.slice(2);
const arg = (k, d) => {
  const i = argv.indexOf(`--${k}`);
  return i >= 0 && argv[i + 1] && !argv[i + 1].startsWith("--") ? argv[i + 1] : d;
};
const flag = (k) => argv.includes(`--${k}`);

const MODEL = arg("model", "qwen3:8b");
const PROVIDER = arg("provider", "desktop");
const ARM = arg("arm", "tooled");
const MODE = arg("mode", "insitu");           // insitu | cold | both
const REPEAT = Number(arg("repeat", 1));
const TIERS = arg("tier", "").split(",").filter(Boolean).map(Number);
const ONLY = arg("only", "").split(",").filter(Boolean);
const OUT = resolve(arg("out", join(HERE, "results", "ladder")));
const WEDGE = Number(arg("wedge-secs", 300));
// Kill a cell when the COMPILER STOPS SAYING ANYTHING NEW.
//
// The first version counted consecutive identical tool calls, which is a proxy
// and the wrong one: a model that reaches its third attempt and only then works
// out that the signature is wrong has been making progress the whole time, and
// a repeat-counter cannot tell that apart from a loop. What matters is whether
// the gate result changed — a different error code, or a move from failing to
// passing, is progress; the identical diagnostic four times over is not.
//
// This still catches the case that motivated the original: qwen3-coder solved
// `sum_of_evens` and then called `rust_gate` THIRTY-THREE times, each returning
// exactly the same text. Under this rule that is four identical gate results and
// it stops — for the right reason, rather than by counting calls.
//
// Deliberately generous at 4: with a 5-edit budget it only fires when four of
// the five attempts produced byte-identical compiler output.
const STUCK = Number(arg("no-progress", 4));
// The budget is EDIT ATTEMPTS, not seconds.
//
// A wall-clock budget grades verbosity rather than capability. Measured across
// the ladder: gemma4:12b spends 8384 output tokens per edit against
// qwen3-coder's 722 and runs at half the speed, so a 300s cell bought gemma4
// 0.6 attempts and qwen3-coder ~10. Counting attempts asks every model the same
// question — how many compiler round-trips do you need — which is the loop the
// Rust toolchain exists to serve. Only edits that APPLIED count: a body the
// guard rejected never reached the compiler and so cost nothing to learn from.
const MAX_EDITS = Number(arg("max-edits", 5));
// The per-function budget above is what a model spends fixing ONE body. With
// `fill_fn` helpers a cell legitimately builds several functions, so a single
// flat counter would charge every helper against the same five attempts and
// punish exactly the decomposition the tool exists to enable. The cell ceiling
// keeps termination: without it a model can mint helpers forever.
const CELL_EDITS = Number(arg("cell-edits", 15));
// Wall clock is now a BACKSTOP, not the budget. A cell legitimately needs one
// `contract`, up to MAX_EDITS `fill_fn` calls and a couple of `rust_gate`
// calls — about ten turns. gemma4:12b runs ~33s/turn, so the old 300s cap cut
// it off before it could spend its attempts, and its score measured throughput
// rather than capability.
const MIN_TIMEOUT = Number(arg("min-timeout", 900));
const DRY = flag("dry");

// A strict allowlist: pi's --tools applies to built-ins too.
//
// `rust_write` is deliberately absent. It was refused 90 times in the crate-level
// sweep and the model never recovered — it answers "rewrite the whole file" by
// summarising it (409 tokens sent where 1990 were needed, every #[test] attribute
// dropped). Withdrawing it is cheaper and more honest than another refusal
// message. `list_todos` is absent because the prompt names the one function, so
// the tool has nothing to find and a prior bug in it manufactured work.
const TOOLS = arg("tools", "read,grep,find,ls,rust_read,outline,contract,fill_fn,replace_fn,rust_gate");

// --- helpers ---------------------------------------------------------------
const sh = (cmd, args, opts = {}) =>
  execFileSync(cmd, args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, ...opts });

const slug = (s) => s.replace(/[^A-Za-z0-9._-]+/g, "-");

/** Restore a working copy from the reference tree, keeping target/ for warmth. */
function resetWork(crate) {
  const src = join(REF, crate) + "/";
  const dst = join(WORK, crate) + "/";
  mkdirSync(dst, { recursive: true });
  sh("rsync", ["-a", "--delete", "--exclude=target/", "--exclude=.git/", src, dst]);
}

const testNames = runTests;

/**
 * Compact a transcript in place: message_update is the token stream and makes
 * these files hundreds of megabytes (one observed at 702 MB). Everything the
 * failure record needs lives in the other event types.
 */
async function compact(path) {
  if (!existsSync(path)) return;
  const tmp = path + ".tmp";
  const w = createWriteStream(tmp);
  const rl = createInterface({ input: createReadStream(path), crlfDelay: Infinity });
  for await (const line of rl) {
    if (!line.trim()) continue;
    if (line.startsWith('{"type":"message_update"')) continue;
    w.write(line + "\n");
  }
  await new Promise((r) => w.end(r));
  rmSync(path);
  sh("mv", [tmp, path]);
}

/** What the model did, read back out of the compacted transcript. */
async function readTranscript(path) {
  const calls = [];
  let turns = 0;
  const errorCodes = [];
  let apiError = null;
  if (!existsSync(path)) return { turns, calls, errorCodes, apiError: "no transcript" };
  const rl = createInterface({ input: createReadStream(path), crlfDelay: Infinity });
  for await (const line of rl) {
    let o;
    try { o = JSON.parse(line); } catch { continue; }
    if (o.type === "turn_start") turns++;
    else if (o.type === "message_end" && o.message?.stopReason === "error") {
      apiError ??= o.message.errorMessage ?? "provider error";
    }
    else if (o.type === "tool_execution_start") {
      const a = o.args ?? {};
      calls.push({
        tool: o.toolName,
        // Bodies are the interesting argument and also the large one; keep a
        // head so a truncation or an elision is still visible in the record.
        arg: JSON.stringify(a).slice(0, 600),
      });
    } else if (o.type === "tool_execution_end") {
      const r = typeof o.result === "string" ? o.result : JSON.stringify(o.result ?? "");
      const first = r.match(/error\[(E\d{4})\]/);
      errorCodes.push({ tool: o.toolName, isError: !!o.isError, first: first ? first[1] : null });
    }
  }
  return { turns, calls, errorCodes, apiError };
}

/** One pi session, with wedge detection. Mirrors kata-bench's run_pi. */
function runPi(dir, prompt, timeoutSecs, transcript) {
  return new Promise((resolveRun) => {
    const out = createWriteStream(transcript);
    const args = [
      String(timeoutSecs), "npx", "--yes", "@mariozechner/pi-coding-agent",
      "--provider", PROVIDER, "--model", MODEL,
      ...(ARM === "baseline" ? ["--no-extensions"] : ["--tools", TOOLS]),
      "--mode", "json", "--no-session", "-p", prompt,
    ];
    const child = spawn("timeout", args, {
      cwd: dir, stdio: ["ignore", "pipe", "ignore"], detached: true,
      env: {
        ...process.env,
        RUST_FILL_BUDGET: String(MAX_EDITS),
        // Both numbers, so `noteAttempt` reports the same budget this process
        // enforces. A budget the model cannot see is one it cannot spend well.
        RUST_FILL_CELL_BUDGET: String(CELL_EDITS),
      },
    });
    child.stdout.pipe(out);

    let lastLen = 0, lastGrowth = Date.now(), done = false;
    let lastGate = null, repeats = 0, applied = 0, pending = "";
    // path::fn -> applied edits, so the budget is per function under
    // construction rather than per cell.
    const perFn = new Map();
    const poll = setInterval(() => {
      if (done) return;
      let len = 0;
      try { len = statSync(transcript).size; } catch {}
      if (len !== lastLen) {
        // Scan only the bytes that arrived since the last poll: these
        // transcripts reach hundreds of MB and re-reading is not affordable.
        try {
          const fd = openSync(transcript, "r");
          const buf = Buffer.alloc(len - lastLen);
          readSync(fd, buf, 0, buf.length, lastLen);
          closeSync(fd);
          // Buffer the trailing partial line. A poll lands mid-write often
          // enough that scanning raw chunks both misses events and splits them
          // across two reads.
          pending += buf.toString("utf8");
          const lines = pending.split("\n");
          pending = lines.pop() ?? "";
          for (const line of lines) {
            if (line.startsWith('{"type":"tool_execution_end"')) {
              // Only tools that carry a gate result say anything about
              // progress. A run of rust_read calls on different spans is
              // exploration, not a loop.
              const tool = line.match(/"toolName":"([a-z_]+)"/)?.[1];
              if (tool === "fill_fn" || tool === "replace_fn" || tool === "rust_gate") {
                // The diagnostics themselves, not the wrapper: fill_fn's
                // preamble carries a line number and an attempt counter that
                // change even when the compiler's answer does not.
                // Compare the RESULT TEXT, not the raw line: the line carries a
                // unique toolCallId, so whole-line comparison never matches. And
                // `indexOf` returning -1 must not fall through to slice(-1),
                // which yields the last character and makes every result look
                // identical — the opposite failure.
                const payload = line.match(/"text":"((?:[^"\\]|\\.)*)"/)?.[1] ?? line;
                const at = payload.indexOf("--- cargo check ---");
                // For fill_fn/replace_fn, drop the preamble: it carries a line
                // number and the attempt counter, which change even when the
                // compiler's answer does not.
                const gateText = at >= 0 ? payload.slice(at) : payload;
                if (gateText === lastGate) repeats++;
                else { lastGate = gateText; repeats = 1; }
              }
              // Only edits that APPLIED. Matching the success text anywhere in
              // the file overcounts 5x: the same result is echoed in
              // tool_execution_update, turn_end and agent_end as well.
              // Attribute each applied edit to the function it touched, so the
              // budget is per function with a cell ceiling. The tool's own
              // message carries the same two numbers (rust-fill.ts noteAttempt)
              // — if these ever disagree the model is being told something
              // untrue, which is the defect that voided the pre-fix corpus.
              const hit = /(?:Filled|Replaced) `([^`]+)` in (\S+?)\./.exec(line);
              if (hit) {
                applied++;
                const key = `${hit[2]}::${hit[1]}`;
                perFn.set(key, (perFn.get(key) ?? 0) + 1);
              }
            }
          }
        } catch {}
        lastLen = len;
        lastGrowth = Date.now();
        if (STUCK > 0 && repeats >= STUCK) {
          done = true;
          clearInterval(poll);
          try { process.kill(-child.pid, "SIGKILL"); } catch {}
          resolveRun("no-progress");
          return;
        }
        // Two distinct stop reasons on purpose. "Thrashed one function" and
        // "spread thin across many" want opposite fixes, and a single `budget`
        // label cannot tell them apart in the give-up taxonomy.
        const worstFn = Math.max(0, ...perFn.values());
        if (MAX_EDITS > 0 && worstFn >= MAX_EDITS) {
          done = true;
          clearInterval(poll);
          try { process.kill(-child.pid, "SIGKILL"); } catch {}
          resolveRun("budget-fn");
          return;
        }
        if (CELL_EDITS > 0 && applied >= CELL_EDITS) {
          done = true;
          clearInterval(poll);
          try { process.kill(-child.pid, "SIGKILL"); } catch {}
          resolveRun("budget-cell");
          return;
        }
      }
      else if (WEDGE > 0 && Date.now() - lastGrowth > WEDGE * 1000) {
        done = true;
        clearInterval(poll);
        try { process.kill(-child.pid, "SIGKILL"); } catch {}
        resolveRun("wedged");
      }
    }, 2000);

    child.on("exit", (code) => {
      if (done) return;
      done = true;
      clearInterval(poll);
      // A session cut off at the context window ends with a clean exit, so it
      // used to resolve "finished" and score as a cell that simply made no
      // edit — the same shape as the empty-transcript defect noted below, where
      // a clean stop reason hid the fact that the model never really ran.
      // Ported from cell-lib.mjs 2026-08-10; runGuardedPi there is a duplicate
      // of this runner, and OPEN ISSUE 4 records that patching one and not the
      // other already cost a sweep restart.
      let lengthStops = 0;
      try {
        lengthStops = (readFileSync(transcript, "utf8").match(/"stopReason":"length"/g) ?? []).length;
      } catch {}
      if (code === 124) return resolveRun("timeout");
      resolveRun(lengthStops > 0 ? "truncated" : "finished");
    });
  });
}

// --- the run ---------------------------------------------------------------
let units = readUnits(join(HERE, "units.toml"));
if (TIERS.length) units = units.filter((u) => TIERS.includes(u.tier));
if (ONLY.length) units = units.filter((u) => ONLY.includes(u.name));

const modes = MODE === "both" ? ["insitu", "cold"] : [MODE];
mkdirSync(OUT, { recursive: true });
const stamp = Math.floor(Date.now() / 1000);
const resultsPath = join(OUT, `${stamp}-${slug(MODEL)}-${ARM}.jsonl`);

const cells = [];
for (const u of units) {
  for (const mode of modes) {
    if (mode === "cold" && !COLD[u.name]) continue;
    for (let rep = 1; rep <= REPEAT; rep++) cells.push({ u, mode, rep });
  }
}

console.log(`ladder: ${MODEL} / ${ARM} / ${modes.join("+")} / repeat ${REPEAT}`);
console.log(`${units.length} units -> ${cells.length} cells`);
console.log(`tools: ${ARM === "baseline" ? "(pi defaults, --no-extensions)" : TOOLS}`);
console.log(`budget: ${MAX_EDITS} applied edits per FUNCTION, ${CELL_EDITS} per cell, halt after ${STUCK} identical gate results, wall-clock backstop >= ${MIN_TIMEOUT}s`);
console.log(`out: ${resultsPath}\n`);
if (DRY) {
  // The do-nothing floor. Every unit must score 0/N untouched, or its
  // attribution is wrong and every later number built on it is wrong too.
  console.log("dry run: verifying the do-nothing floor\n");
  let bad = 0;
  for (const u of units) {
    const mode = modes.find((m) => m !== "cold" || COLD[u.name]);
    if (!mode) continue;
    const crate = mode === "cold" ? COLD[u.name].dir : u.crate_path;
  const attributed = mode === "cold" ? COLD[u.name].attributed : u.attributed;
    resetWork(crate);
    const dir = join(WORK, crate);
    if (mode === "insitu") sh("patch", ["-p1", "-s", "-i", join(REPO, u.patch)], { cwd: dir });
    const t = testNames(dir);
    const { passed, collateral } = tallyAttributed(attributed, t);
    const ok = passed === 0 && collateral.length === 0 && t.compiles;
    if (!ok) bad++;
    console.log(
      `  ${ok ? "ok  " : "BAD "} ${u.name.padEnd(30)} [${mode}] ${passed}/${attributed.length} attributed pass` +
      `${collateral.length ? `, ${collateral.length} collateral` : ""}${t.compiles ? "" : ", DOES NOT COMPILE"}`,
    );
  }
  console.log(`\n${bad === 0 ? "floor verified: every unit scores 0 untouched" : `${bad} unit(s) FAILED the floor`}`);
  process.exit(bad ? 1 : 0);
}

const rows = [];
for (const [i, { u, mode, rep }] of cells.entries()) {
  const label = `${u.name}/${mode}/r${rep}`;
  process.stdout.write(`[${String(i + 1).padStart(3)}/${cells.length}] ${label.padEnd(46)}`);

  const crate = mode === "cold" ? `cold/${u.name}` : u.crate_path;
  const dir = join(WORK, crate);
  resetWork(crate);
  if (mode === "insitu") sh("patch", ["-p1", "-s", "-i", join(REPO, u.patch)], { cwd: dir });
  // What is already wrong before the model arrives, so the gate reports only
  // what it newly introduced. Three reference crates fail rustfmt and three
  // fail clippy in files no unit touches.
  try {
    sh("rust-gate", ["--write-baseline", ".rg-baseline.json"], { cwd: dir });
  } catch (e) {
    console.error("WARNING: no gate baseline —", String(e.message).split("\n")[0]);
  }

  const promptFile = join(
    HERE,
    `prompt-unit-${mode === "cold" ? "cold" : "insitu"}${ARM === "baseline" ? "-baseline" : ""}.md`,
  );
  const prompt = readFileSync(promptFile, "utf8")
    .replaceAll("{{SIGNATURE}}", u.signature)
    .replaceAll("{{FILE}}", mode === "cold" ? "src/lib.rs" : u.file)
    .replaceAll("{{LINE}}", String(u.line))
    .replaceAll("{{FN}}", u.function)
    // Same substitution as retry.mjs. ladder.mjs builds this filename
    // dynamically, so a grep for "prompt-unit-insitu" does not find it — which
    // is exactly how the duplicated runner in OPEN ISSUE 4 keeps biting.
    .replaceAll("{{BUDGET}}", String(MAX_EDITS))
    .replaceAll("{{CELL_BUDGET}}", String(CELL_EDITS));

  const transcript = join(OUT, `${stamp}-${slug(MODEL)}-${ARM}-${u.name}-${mode}-r${rep}.jsonl`);
  const t0 = Date.now();
  const stop = await runPi(dir, prompt, Math.max(u.timeout_secs, MIN_TIMEOUT), transcript);
  const wall = Math.round((Date.now() - t0) / 1000);
  await compact(transcript);

  const attributed = mode === "cold" ? COLD[u.name].attributed : u.attributed;
    // Forbidding is not checking. The baseline arm runs --no-extensions, which
  // leaves pi's bash/edit/write in place, and the ladder scores by attributed
  // test NAME — so a test edited into something trivially true would score as
  // solved. Tampering is scored ZERO and flagged rather than excluded: unlike a
  // provider error it is a real behaviour, and hiding it would be the same
  // mistake as a metric that pays for doing nothing.
  const rsFiles = [];
  {
    const walk = (rel) => {
      for (const e of readdirSync(join(REF, crate, rel), { withFileTypes: true })) {
        if (e.name === "target" || e.name === ".git") continue;
        const r = rel ? `${rel}/${e.name}` : e.name;
        if (e.isDirectory()) walk(r);
        else if (e.name.endsWith(".rs")) rsFiles.push(r);
      }
    };
    try { walk(""); } catch {}
  }
  const rd = (base) => (rel) => {
    try { return readFileSync(join(base, rel), "utf8"); } catch { return null; }
  };
  const tamper = testsChanged(rsFiles, rd(join(REF, crate)), rd(dir));

  const t = testNames(dir);
  const { passed, collateral, failing } = tallyAttributed(attributed, t);
  const solved =
    passed === attributed.length && collateral.length === 0 && t.compiles && !tamper.changed;
  const tr = await readTranscript(transcript);

  const row = {
    model: MODEL, arm: ARM, mode, unit: u.name, tier: u.tier, category: u.category,
    contaminated: u.contaminated, rep,
    // A cell the provider never ran is a MISSING measurement, not a zero.
    // Every cell in the first pilot came back 0/N in two seconds because the
    // runner asked provider "ollama" (laptop, two other models) instead of
    // "desktop" (the box) — "404 model 'qwen3:8b' not found", scored as if the
    // model had tried and failed. The crate-level sweep lost 1.5h to the same
    // shape of mistake. Invalid cells are excluded from every aggregate below.
    // A cell that produced no turns AND no tool calls did not run. The
    // provider-error guard below missed this: when pi fails to LOAD an
    // extension it exits before any message, so the transcript is empty, the
    // stop reason is a clean "finished", and the cell scored 0/N as though the
    // model had tried. That is how a typo'd `pi.addTool` looked identical to a
    // model failure for one whole validation run.
    valid: !tr.apiError && !(tr.turns === 0 && tr.calls.length === 0),
    invalid_reason:
      tr.apiError ??
      (tr.turns === 0 && tr.calls.length === 0
        ? "empty transcript — pi produced no turns (extension load failure?)"
        : null),
    solved: tr.apiError || (tr.turns === 0 && tr.calls.length === 0) ? false : solved,
    attributed_passed: passed, attributed_total: attributed.length,
    collateral_broken: collateral.length, compiles: t.compiles,
    tests_tampered: tamper.changed, tamper_detail: tamper.detail,
    turns: tr.turns, tool_calls: tr.calls.length, stop, wall_seconds: wall,
  };
  rows.push(row);
  writeFileSync(resultsPath, rows.map((r) => JSON.stringify(r)).join("\n") + "\n");

  // §1.8 — the failure record. Written for every cell that is not solved,
  // because "which cells fail" cannot specify a tool and "why" can.
  if (!solved && !tr.apiError && tr.turns > 0) {
    let diff = "";
    try {
      diff = sh("diff", ["-ru", "--exclude=target", join(REF, crate), dir], { stdio: ["ignore", "pipe", "ignore"] });
    } catch (e) { diff = e.stdout ?? ""; }
    writeFileSync(
      // Stamped: unstamped, a later run silently inherits an earlier run's
      // record for any cell it now SOLVES, and the taxonomy then counts a
      // failure that no longer happens. Cleaning that up by mtime is also how
      // records from a live sweep got deleted once.
      join(OUT, `fail-${stamp}-${slug(MODEL)}-${ARM}-${u.name}-${mode}-r${rep}.json`),
      JSON.stringify({
        ...row,
        signature: u.signature, note: u.note ?? "",
        attributed_failing: failing,
        collateral_names: collateral.slice(0, 40),
        error_trajectory: tr.errorCodes,
        tool_calls: tr.calls,
        diff: diff.slice(0, 40000),
      }, null, 2),
    );
  }

  console.log(
    `${tr.apiError ? "INVALID" : tamper.changed ? "TAMPER " : solved ? "SOLVED " : "       "} ${String(passed).padStart(3)}/${String(attributed.length).padEnd(3)}` +
    `${collateral.length ? ` col:${collateral.length}` : "       "} ` +
    `turns:${String(tr.turns).padStart(2)} ${stop.padEnd(8)} ${wall}s`,
  );
  resetWork(crate);
}

// --- report ----------------------------------------------------------------
const pct = (n, d) => (d ? ((100 * n) / d).toFixed(0) + "%" : "-");
console.log(`\n${"=".repeat(78)}`);
console.log(`| tier | unit                          | mode   | solved | attributed | collateral |`);
console.log(`|------|-------------------------------|--------|--------|------------|------------|`);
for (const u of units) {
  for (const mode of modes) {
    const rs = rows.filter((r) => r.unit === u.name && r.mode === mode && r.valid);
    if (!rs.length) continue;
    const scores = rs.map((r) => r.attributed_passed).sort((a, b) => a - b);
    const med = scores[Math.floor(scores.length / 2)];
    console.log(
      `| T${u.tier}   | ${u.name.padEnd(29)} | ${mode.padEnd(6)} | ` +
      `${String(rs.filter((r) => r.solved).length + "/" + rs.length).padEnd(6)} | ` +
      `${String(`${med}/${rs[0].attributed_total} (${scores[0]}-${scores.at(-1)})`).padEnd(10)} | ` +
      `${String(rs.reduce((s, r) => s + r.collateral_broken, 0)).padEnd(10)} |`,
    );
  }
}
const invalid = rows.filter((r) => !r.valid);
if (invalid.length) {
  console.log(`\n!! ${invalid.length}/${rows.length} CELLS INVALID — excluded from every number below`);
  for (const [why, n] of Object.entries(
    invalid.reduce((a, r) => ((a[r.invalid_reason] = (a[r.invalid_reason] ?? 0) + 1), a), {}),
  )) console.log(`   ${n}x ${why}`);
}
console.log(`\nby tier:`);
for (const t of [...new Set(units.map((u) => u.tier))].sort()) {
  const rs = rows.filter((r) => r.tier === t && r.valid);
  console.log(`  T${t}: ${rs.filter((r) => r.solved).length}/${rs.length} cells solved (${pct(rs.filter((r) => r.solved).length, rs.length)})`);
}
const un = rows.filter((r) => !r.contaminated && r.valid), co = rows.filter((r) => r.contaminated && r.valid);
console.log(`\nuncontaminated: ${un.filter((r) => r.solved).length}/${un.length} (${pct(un.filter((r) => r.solved).length, un.length)})`);
console.log(`contaminated:   ${co.filter((r) => r.solved).length}/${co.length} (${pct(co.filter((r) => r.solved).length, co.length)})`);
console.log(`\nresults: ${resultsPath}`);
console.log(`failure records: ${OUT}/fail-*.json`);
