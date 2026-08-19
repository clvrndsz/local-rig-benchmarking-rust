#!/usr/bin/env node
/**
 * Where does the 32,768-token budget actually go, and what spends it?
 *
 *   node bench/ctx-budget.mjs [--dir bench/results/retry]
 *
 * Written 2026-08-10 to test a claim that had been recorded as a finding: that
 * FLAT8 (`--attempts 8 --max-edits 1`) hurts verbose models because the DIGEST
 * grows across eight attempts. The digest does grow — linearly, one record per
 * prior attempt, which is the mechanism working. It is not what kills sessions.
 *
 * The three cuts below are what separate those two claims, and they disagree
 * with each other unless the cause is generation volume:
 *
 *   1. digestTokens by attempt        — is growth linear (by design) or worse?
 *   2. died vs survived, per model    — does a BIGGER digest predict death?
 *   3. stopReason=="length" messages  — input wall, or shared budget?
 *
 * Everything is read from what the sweep already wrote. Nothing is re-run.
 */
import { readFileSync, readdirSync, existsSync } from "node:fs";

const dir = process.argv.includes("--dir")
  ? process.argv[process.argv.indexOf("--dir") + 1]
  : "bench/results/retry";

const med = (v) => { const s = [...v].sort((a, b) => a - b); return s[Math.floor(s.length / 2)] ?? 0; };
const q = (v, p) => { const s = [...v].sort((a, b) => a - b); return s[Math.min(s.length - 1, Math.floor(p * s.length))] ?? 0; };

/**
 * Chain shape is INFERRED, not recorded — the chain summary has no field for
 * it. `--max-edits 1` caps every attempt at one edit, so >2 attempts with no
 * attempt above one edit is FLAT8. This is a heuristic and the denominators it
 * produces do not match the sweep-time script exactly (qwen3.6: 54 sessions
 * here against 111 there). It does not need to: every conclusion below is a
 * comparison WITHIN a shape, and the sharpest one — death rate on attempt 1,
 * where the digest is zero by construction — does not depend on the split at
 * all. Recording the shape in the chain JSON would remove the caveat.
 */
function loadChains() {
  const out = [];
  for (const f of readdirSync(dir).filter((f) => /^\d+-[a-z0-9-]+\.json$/.test(f))) {
    let d;
    try { d = JSON.parse(readFileSync(`${dir}/${f}`, "utf8")); } catch { continue; }
    if (!d.attempts?.length) continue;
    const maxEdits = Math.max(...d.attempts.map((x) => x.edits ?? 0));
    const shape = d.attempts.length > 2
      ? (maxEdits <= 1 ? "FLAT8" : "other")
      : (maxEdits > 1 ? "WIDE2" : "WIDE2-short");
    out.push({ stem: f.replace(/\.json$/, ""), model: d.model, unit: d.unit, shape, attempts: d.attempts });
  }
  return out;
}

/** Per-session token facts, straight from `message_end.usage`. */
function session(stem, n) {
  const p = `${dir}/${stem}-a${n}.jsonl`;
  if (!existsSync(p)) return null;
  const msgs = [];
  let died = false, maxOut = 0, firstIn = 0, peakIn = 0;
  for (const line of readFileSync(p, "utf8").split("\n")) {
    if (!line) continue;
    let o; try { o = JSON.parse(line); } catch { continue; }
    if (o.type !== "message_end") continue;
    const u = o.message?.usage ?? {};
    const stop = o.message?.stopReason;
    msgs.push({ stop, input: u.input ?? 0, output: u.output ?? 0, total: (u.input ?? 0) + (u.output ?? 0) });
    if (stop === "length") died = true;
    if ((u.output ?? 0) > maxOut) maxOut = u.output;
    if ((u.input ?? 0) > peakIn) peakIn = u.input;
    if (!firstIn && u.input) firstIn = u.input;
  }
  return { died, maxOut, firstIn, peakIn, msgs };
}

const chains = loadChains();
const rows = [];
const allMsgs = [];
for (const c of chains) {
  for (const at of c.attempts) {
    const s = session(c.stem, at.attempt);
    if (!s) continue;
    for (const m of s.msgs) allMsgs.push({ ...m, model: c.model });
    rows.push({ model: c.model, unit: c.unit, shape: c.shape, attempt: at.attempt,
      digest: at.digestTokens ?? 0, died: s.died, maxOut: s.maxOut, firstIn: s.firstIn, peakIn: s.peakIn });
  }
}
console.log(`${chains.length} chains, ${rows.length} sessions with transcripts, ${allMsgs.length} assistant messages\n`);

// ---- 1. Is digest growth linear (by design) or worse? ------------------------
console.log("== 1. DIGEST GROWTH BY ATTEMPT — one record per prior attempt, so linear is correct");
for (const shape of ["FLAT8", "WIDE2"]) {
  const r = rows.filter((x) => x.shape === shape);
  if (!r.length) continue;
  console.log(`\n  ${shape}`);
  console.log("  att   n    medDigest   medFirstIn   medPeakIn   in-session growth");
  const by = {};
  for (const x of r) (by[x.attempt] ??= []).push(x);
  for (const k of Object.keys(by).sort((a, b) => a - b)) {
    const v = by[k], mf = med(v.map((x) => x.firstIn)), mp = med(v.map((x) => x.peakIn));
    console.log(`  ${String(k).padEnd(5)} ${String(v.length).padEnd(4)} ${String(med(v.map((x) => x.digest))).padEnd(11)} ${String(mf).padEnd(12)} ${String(mp).padEnd(11)} ${mp - mf}`);
  }
}

// ---- 2. Does a bigger digest predict death? ----------------------------------
console.log("\n\n== 2. DIED vs SURVIVED (FLAT8) — if the digest were the cause, died would carry MORE of it");
console.log("model                     died  medDigest  medMaxOut  |  alive  medDigest  medMaxOut");
const byModel = {};
for (const r of rows.filter((x) => x.shape === "FLAT8")) (byModel[r.model] ??= []).push(r);
for (const [m, v] of Object.entries(byModel).sort((a, b) => b[1].length - a[1].length)) {
  const D = v.filter((x) => x.died), S = v.filter((x) => !x.died);
  const cell = (a) => a.length ? `${String(a.length).padEnd(5)} ${String(med(a.map((x) => x.digest))).padEnd(10)} ${String(med(a.map((x) => x.maxOut))).padEnd(10)}` : `${"0".padEnd(5)} ${"-".padEnd(10)} ${"-".padEnd(10)}`;
  console.log(`${m.padEnd(25)} ${cell(D)} |  ${cell(S)}`);
}

// ---- 3. What is a "length" stop actually made of? ---------------------------
console.log("\n\n== 3. LENGTH STOPS — input wall, or one budget shared with generation?");
const L = allMsgs.filter((m) => m.stop === "length");
console.log(`${L.length} length-stopped messages of ${allMsgs.length}`);
const totals = new Set(L.map((m) => m.total));
console.log(`distinct input+output values among them: ${[...totals].join(", ")}`);
console.log("\nmodel                     n     medInput  medOutput  p90Output");
const byL = {};
for (const m of L) (byL[m.model] ??= []).push(m);
for (const [m, v] of Object.entries(byL).sort((a, b) => b[1].length - a[1].length)) {
  console.log(`${m.padEnd(25)} ${String(v.length).padEnd(5)} ${String(q(v.map((x) => x.input), .5)).padEnd(9)} ${String(q(v.map((x) => x.output), .5)).padEnd(10)} ${q(v.map((x) => x.output), .9)}`);
}

// ---- The arithmetic that explains it ----------------------------------------
console.log("\n\n== THE BUDGET, per model that dies");
console.log("A session is truncated when input + output reaches contextWindow. Reserving");
console.log("nothing for generation means a seed above (window - typical output) cannot finish.\n");
console.log("model                     medFirstIn  p90MaxOut  need(in+out)  headroom vs 32768");
for (const [m, v] of Object.entries(byModel).sort((a, b) => b[1].length - a[1].length)) {
  const fi = med(v.map((x) => x.firstIn)), o9 = q(v.map((x) => x.maxOut), .9);
  const need = med(v.map((x) => x.peakIn)) + o9;
  console.log(`${m.padEnd(25)} ${String(fi).padEnd(11)} ${String(o9).padEnd(10)} ${String(need).padEnd(13)} ${32768 - need > 0 ? "+" : ""}${32768 - need}`);
}
