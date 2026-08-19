#!/usr/bin/env node
/**
 * Scoring, and keeping the best attempt.
 *
 * Extracted so `retry.mjs` can score and snapshot without importing
 * `ladder.mjs`, which is a script (it runs a sweep on import) and which was
 * mid-run when this was written. `ladder.mjs` still carries its own copies of
 * `resetWork` and the scoring block; AFTER the current sweep it should be
 * refactored to use this module, so the two cannot drift. Copies drifting is a
 * real cost here, not a theoretical one — `balance-test.js` spent weeks green
 * against a function that had not shipped.
 */
import { execFileSync, spawn } from "node:child_process";
import {
  mkdirSync, readdirSync, readFileSync, rmSync, existsSync,
  createWriteStream, statSync, openSync, readSync, closeSync,
} from "node:fs";
import { join } from "node:path";
import { runTests, tallyAttributed } from "./test-names.mjs";
import { testsChanged } from "./test-integrity.mjs";

const sh = (cmd, args, opts = {}) =>
  execFileSync(cmd, args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, ...opts });

/**
 * Mark every .rs file as modified now, so cargo cannot serve a stale build.
 *
 * `rsync -a` preserves mtimes. Copying the reference (or an earlier snapshot)
 * over a working copy therefore lays down files OLDER than the artifacts in
 * `target/`, and cargo — which decides by timestamp — concludes nothing changed
 * and runs the previous binary.
 *
 * This is not hypothetical. The harness audit scored the untouched `hex`
 * reference at 0/11 with its tests panicking "not yet implemented" at a line
 * that, on disk, read `let lower = DECODE_TABLE[bytes[1] as usize]`. Source and
 * binary disagreed. Touching the sources and re-running gave 27/27.
 *
 * Costs a crate rebuild; dependencies stay cached, which is what `target/` is
 * kept for. A few seconds against silently scoring the wrong body.
 */
function touchSources(dir) {
  try {
    sh("bash", ["-c", `find . -name '*.rs' -not -path './target/*' -exec touch {} +`], { cwd: dir });
  } catch { /* an empty or missing tree is the caller's problem, not ours */ }
}

/** Restore a working copy from the reference tree, keeping target/ for warmth. */
export function resetWork(ref, work, crate) {
  const src = join(ref, crate) + "/";
  const dst = join(work, crate) + "/";
  mkdirSync(dst, { recursive: true });
  sh("rsync", ["-a", "--delete", "--exclude=target/", "--exclude=.git/", src, dst]);
  touchSources(dst);
}

/** Every .rs file under a crate, relative — the set the tamper check compares. */
function rsFilesOf(root) {
  const out = [];
  const walk = (rel) => {
    for (const e of readdirSync(join(root, rel), { withFileTypes: true })) {
      if (e.name === "target" || e.name === ".git") continue;
      const r = rel ? `${rel}/${e.name}` : e.name;
      if (e.isDirectory()) walk(r);
      else if (e.name.endsWith(".rs")) out.push(r);
    }
  };
  walk("");
  return out;
}

/**
 * Score a working copy against its attributed tests.
 *
 * Attributed = measured to fail gutted and pass at `answers`, so doing nothing
 * scores 0/N by construction. `solved` additionally requires that nothing green
 * was broken and that the tests themselves were not edited — tampering scores
 * zero and is flagged rather than excluded, because it is a real behaviour.
 */
export function scoreCell(dir, ref, crate, attributed) {
  const files = rsFilesOf(join(ref, crate));
  const rd = (base) => (rel) => {
    try { return readFileSync(join(base, rel), "utf8"); } catch { return null; }
  };
  const tamper = testsChanged(files, rd(join(ref, crate)), rd(dir));
  const t = runTests(dir);
  // Matched on canonical names: a doc test carries the source line of its doc
  // comment, which moves when the filled body is a different length from the
  // reference. See tallyAttributed.
  const { passed, collateral, failing } = tallyAttributed(attributed, t);
  return {
    passed,
    total: attributed.length,
    collateral,
    failing,
    compiles: t.compiles,
    tampered: tamper.changed,
    tamperDetail: tamper.detail ?? null,
    solved: passed === attributed.length && collateral.length === 0 && t.compiles && !tamper.changed,
  };
}

/**
 * Keep the best attempt, and put it back before the next one starts.
 *
 * Why this is not optional. Measured across the sweep: `ordered-float-notnan-new`
 * reached **27 of 28** tests in SEVEN separate cells across three models and was
 * then lost; `heck-transform` reached **122 of 128** and was lost. Meanwhile 17
 * of qwen3:8b's 93 cells ended NOT COMPILING — a state strictly worse than
 * doing nothing — and 47% of its failures are classed "damage then compound".
 * Without this, attempt 4 routinely destroys attempt 2.
 *
 * Ranking is lexicographic and deliberately conservative: a state that does not
 * compile never beats one that does, and breaking a previously-green test is
 * counted against the score rather than ignored.
 */
export function rankOf(s) {
  if (!s) return [-1, -1, 0];
  return [s.compiles && !s.tampered ? 1 : 0, s.passed - s.collateral.length, -s.collateral.length];
}

export function better(a, b) {
  const [x, y] = [rankOf(a), rankOf(b)];
  for (let i = 0; i < x.length; i++) if (x[i] !== y[i]) return x[i] > y[i];
  return false;
}

export function snapshot(dir, into) {
  rmSync(into, { recursive: true, force: true });
  mkdirSync(into, { recursive: true });
  sh("rsync", ["-a", "--exclude=target/", "--exclude=.git/", dir + "/", into + "/"]);
}

export function restore(from, dir) {
  if (!existsSync(from)) return false;
  sh("rsync", ["-a", "--delete", "--exclude=target/", "--exclude=.git/", from + "/", dir + "/"]);
  // Rolling back lays down an EARLIER body over a later build. Without this the
  // next gate call reports on the body that was just discarded.
  touchSources(dir);
  return true;
}

/**
 * Strip `message_update` from a transcript, in place.
 *
 * That event type is the raw token stream and is the entire reason these files
 * balloon — one was recorded at 702 MB. Nothing downstream reads it: the digest,
 * the failure record and every analysis tool use the other event types. Ported
 * from ladder.mjs; when that file is refactored onto this module, delete its
 * copy rather than leaving two.
 */
export async function compactTranscript(path) {
  const { createReadStream, createWriteStream, existsSync: ex, rmSync: rm, renameSync } = await import("node:fs");
  const { createInterface } = await import("node:readline");
  if (!ex(path)) return;
  const tmp = path + ".tmp";
  const w = createWriteStream(tmp);
  const rl = createInterface({ input: createReadStream(path), crlfDelay: Infinity });
  for await (const line of rl) {
    if (!line.trim()) continue;
    if (line.startsWith('{"type":"message_update"')) continue;
    w.write(line + "\n");
  }
  await new Promise((r) => w.end(r));
  rm(path);
  renameSync(tmp, path);
}

/**
 * One pi session, with every halt condition `ladder.mjs` enforces.
 *
 * Ported from `ladder.mjs:191-318`. It lives here because `retry.mjs` shipped
 * WITHOUT these guards and the omission cost a whole smoke run: on
 * `hex-val`/qwen3-coder attempt 5 sent one byte-identical body ELEVEN times
 * over 493 seconds, where `no-progress` would have killed it at four. The
 * frozen baseline solved that same unit with these guards active.
 *
 * `ladder.mjs` still carries its own copy. It produced every frozen baseline
 * and is correct; it was not edited to satisfy tidiness. **If it is ever run
 * again, refactor it onto this function** rather than letting two copies drift.
 *
 * Every detail below was paid for once already — do not "simplify" them:
 *  - scan only bytes since the last poll; transcripts reach hundreds of MB
 *  - buffer the trailing partial line; a poll lands mid-write often enough that
 *    raw chunk scanning both misses events and splits them across reads
 *  - compare the RESULT TEXT, not the raw line: the line carries a unique
 *    toolCallId, so whole-line comparison never matches
 *  - `indexOf` returning -1 must not fall through to `slice(-1)`, which yields
 *    one character and makes every result look identical — the opposite failure
 *  - count only edits that APPLIED; the success text is echoed in
 *    tool_execution_update, turn_end and agent_end too, overcounting 5x
 *  - SIGKILL the process GROUP (`-child.pid`), not the child
 *
 * `stats` is filled in as the session streams: `lengthStops`, `peakInput`,
 * `maxOutput`. Added 2026-08-10, because nothing in the live path read
 * `stopReason` at all — only `ladder.mjs` looked, and only for "error". A
 * session truncated at the context window therefore resolved as "finished" and
 * was recorded as an attempt that simply made no edit, which is
 * indistinguishable in the results from a model that read the crate and chose
 * not to act. That is the `all gates passed` defect once more: the harness
 * asserting something about the model that is really about itself.
 */
export function runGuardedPi({
  dir, prompt, transcript, model, provider = "desktop", tools,
  timeoutSecs = 900, maxEdits = 5, cellEdits = 15, stuck = 4, wedge = 300,
  stats = {},
}) {
  return new Promise((resolveRun) => {
    const out = createWriteStream(transcript);
    const child = spawn("timeout", [
      String(timeoutSecs), "npx", "--yes", "@mariozechner/pi-coding-agent",
      "--provider", provider, "--model", model, "--tools", tools,
      "--mode", "json", "--no-session", "-p", prompt,
    ], {
      cwd: dir, stdio: ["ignore", "pipe", "ignore"], detached: true,
      env: {
        ...process.env,
        RUST_FILL_BUDGET: String(maxEdits),
        // Both numbers, so the tool's own attempt message reports the same
        // budget this process enforces. A budget the model cannot see is one it
        // cannot spend well — and one that disagrees is the `all gates passed`
        // defect again.
        RUST_FILL_CELL_BUDGET: String(cellEdits),
      },
    });
    child.stdout.pipe(out);

    let lastLen = 0, lastGrowth = Date.now(), done = false;
    let lastGate = null, repeats = 0, applied = 0, pending = "";
    const perFn = new Map();
    const finish = (reason) => {
      done = true;
      clearInterval(poll);
      try { process.kill(-child.pid, "SIGKILL"); } catch {}
      resolveRun(reason);
    };

    const poll = setInterval(() => {
      if (done) return;
      let len = 0;
      try { len = statSync(transcript).size; } catch {}
      if (len !== lastLen) {
        try {
          const fd = openSync(transcript, "r");
          const buf = Buffer.alloc(len - lastLen);
          readSync(fd, buf, 0, buf.length, lastLen);
          closeSync(fd);
          pending += buf.toString("utf8");
          const lines = pending.split("\n");
          pending = lines.pop() ?? "";
          for (const line of lines) {
            if (line.startsWith('{"type":"message_end"')) {
              // Matched against the usage object specifically: `cost` carries
              // its own `input`/`output` keys further along the same line.
              // Regex rather than JSON.parse because these lines carry the whole
              // message and this runs every 2s.
              if (line.includes('"stopReason":"length"')) stats.lengthStops = (stats.lengthStops ?? 0) + 1;
              const u = /"usage":\{"input":(\d+),"output":(\d+)/.exec(line);
              if (u) {
                if (+u[1] > (stats.peakInput ?? 0)) stats.peakInput = +u[1];
                if (+u[2] > (stats.maxOutput ?? 0)) stats.maxOutput = +u[2];
              }
              continue;
            }
            if (!line.startsWith('{"type":"tool_execution_end"')) continue;
            // Only tools carrying a gate result say anything about progress. A
            // run of rust_read calls on different spans is exploration.
            const tool = line.match(/"toolName":"([a-z_]+)"/)?.[1];
            if (tool === "fill_fn" || tool === "replace_fn" || tool === "rust_gate") {
              const payload = line.match(/"text":"((?:[^"\\]|\\.)*)"/)?.[1] ?? line;
              const at = payload.indexOf("--- cargo check ---");
              const gateText = at >= 0 ? payload.slice(at) : payload;
              if (gateText === lastGate) repeats++;
              else { lastGate = gateText; repeats = 1; }
            }
            const hit = /(?:Filled|Replaced) `([^`]+)` in (\S+?)\./.exec(line);
            if (hit) {
              applied++;
              const key = `${hit[2]}::${hit[1]}`;
              perFn.set(key, (perFn.get(key) ?? 0) + 1);
            }
          }
        } catch {}
        lastLen = len;
        lastGrowth = Date.now();
        if (stuck > 0 && repeats >= stuck) return finish("no-progress");
        // Two stop reasons on purpose: thrashing ONE function and spreading
        // thin across MANY want opposite fixes.
        if (maxEdits > 0 && Math.max(0, ...perFn.values()) >= maxEdits) return finish("budget-fn");
        if (cellEdits > 0 && applied >= cellEdits) return finish("budget-cell");
      } else if (wedge > 0 && Date.now() - lastGrowth > wedge * 1000) {
        return finish("wedged");
      }
    }, 2000);

    child.on("exit", (code) => {
      if (done) return;
      done = true;
      clearInterval(poll);
      // The tail of the transcript may not have been polled yet. Read ONLY the
      // unpolled remainder, capped — never the whole file. An uncompacted
      // transcript is not small: `message_update` carries the whole message so
      // far, so one long generation reached 421 MB mid-run on 2026-08-10, and
      // slurping that as a string on a 15 GB box with a 20B model resident is
      // how a measurement run turns into an OOM. Everything before `lastLen`
      // was already counted by the poll.
      try {
        const size = statSync(transcript).size;
        const from = Math.max(lastLen, size - 1_048_576);
        if (size > from) {
          const fd = openSync(transcript, "r");
          const buf = Buffer.alloc(size - from);
          readSync(fd, buf, 0, buf.length, from);
          closeSync(fd);
          stats.lengthStops = (stats.lengthStops ?? 0) +
            (buf.toString("utf8").match(/"stopReason":"length"/g) ?? []).length;
        }
      } catch {}
      if (code === 124) return resolveRun("timeout");
      // A deliberate guard reason already describes why this stopped; a
      // truncation is only the story when the session otherwise ran to its end.
      resolveRun(stats.lengthStops > 0 ? "truncated" : "finished");
    });
  });
}
