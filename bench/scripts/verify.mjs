import { readFileSync, readdirSync } from "node:fs";
import { attemptBodies } from "../attempt-digest.mjs";
const R = new URL("../results/retry", import.meta.url).pathname;
const latest = (suffix) => readdirSync(R).filter((f) => f.endsWith(suffix)).sort().pop();
let fail = 0;
const chk = (n, ok, d = "") => { console.log(`  ${ok ? "ok  " : "FAIL"} ${n}${d ? "   " + d : ""}`); if (!ok) fail++; };
const GUARDED = ["finished", "no-progress", "budget-fn", "budget-cell", "wedged", "stale"];
const ANSI = /\x1b\[[0-9;]*m/g;

/** Every rust_gate result text in a transcript. */
const gateResults = (file) => {
  const out = [];
  let pend = null;
  for (const l of readFileSync(file, "utf8").split("\n")) {
    if (!l) continue;
    let o; try { o = JSON.parse(l); } catch { continue; }
    if (o.type === "tool_execution_start") { pend = o.toolName; continue; }
    if (o.type === "tool_execution_end") {
      if (pend === "rust_gate") {
        out.push((o.result?.content ?? o.content ?? []).map((c) => c?.text ?? "").join("\n").replace(ANSI, ""));
      }
      pend = null;
    }
  }
  return out;
};
/**
 * The transcripts of THIS run only, keyed off the summary file's stamp.
 *
 * Taking the newest few by name pulls in earlier runs of the same unit — and
 * those were recorded before the fixes, so a "no fmt failure" check would read
 * their old `GATE fmt FAILED` and fail for the right reason at the wrong time.
 */
const transcriptsFor = (unit) => {
  const summary = latest(`${unit}.json`);
  const stamp = summary.split("-")[0];
  return readdirSync(R)
    .filter((f) => f.startsWith(`${stamp}-${unit}-a`) && f.endsWith(".jsonl"))
    .sort().map((f) => `${R}/${f}`);
};

const A = JSON.parse(readFileSync(`${R}/${latest("iterkata-sum-of-evens.json")}`, "utf8"));
console.log("A. easy unit");
chk("solved on attempt 1", A.attempts[0].solved === true);
chk("stopped early (ran 1, not 2)", A.attempts.length === 1, `ran ${A.attempts.length}`);
chk("attempt 1 seed empty", A.attempts[0].digestTokens === 0, `${A.attempts[0].digestTokens} tok`);

console.log("\nB. hex-val — REGRESSION CHECK for the scorer and gate fixes");
const B = JSON.parse(readFileSync(`${R}/${latest("hex-val.json")}`, "utf8"));
chk("solved", B.best.solved === true, `${B.best.passed}/${B.best.total} in ${B.attempts.length} attempt(s)`);
chk("scored full marks, not the old 8/11 cap", B.best.passed === B.best.total,
  `${B.best.passed}/${B.best.total}`);
const hexGates = transcriptsFor("hex-val").flatMap(gateResults);
chk("every rust_gate result carries a `gates:` summary line",
  hexGates.length > 0 && hexGates.every((t) => /^gates: /m.test(t)), `${hexGates.length} gate calls`);
chk("format-on-save: no fmt failure in a crate that starts rustfmt-clean",
  !hexGates.some((t) => /^GATE fmt FAILED/m.test(t)));

console.log("\nC. hard unit — the mechanism");
const C = JSON.parse(readFileSync(`${R}/${latest("rctree-append.json")}`, "utf8"));
chk("more than one attempt ran", C.attempts.length > 1, `ran ${C.attempts.length}`);
chk("attempt 1 seed empty", C.attempts[0].digestTokens === 0, `${C.attempts[0].digestTokens} tok`);
if (C.attempts[1]) chk("attempt 2 got a digest", C.attempts[1].digestTokens > 0, `${C.attempts[1].digestTokens} tok`);
chk("best-so-far snapshot exists", readdirSync(R).some((f) => f.startsWith("best-") && f.endsWith("rctree-append")));
const worse = C.attempts.find((a) => a.kept === false);
if (worse) chk("a non-improving attempt was rolled back", worse.kept === false, `a${worse.attempt} ${worse.passed}/${worse.total}`);
const cGates = transcriptsFor("rctree-append").flatMap(gateResults);
chk("format-on-save: no fmt failure in a crate that starts rustfmt-clean",
  !cGates.some((t) => /^GATE fmt FAILED/m.test(t)), `${cGates.length} gate calls`);

console.log("\nGUARDS — the regression this run exists to catch");
for (const a of C.attempts)
  chk(`a${a.attempt} stopped on a real guard`, GUARDED.includes(a.stop), `stop=${a.stop} ${a.wall}s ${a.edits} edits (${a.newBodies} new)`);
chk("no attempt ran to the bare wall clock", !C.attempts.some((a) => a.stop === "timeout"));
const stale = C.attempts.findIndex((a) => a.edits > 0 && a.newBodies === 0);
chk("chain stopped at the first stale attempt",
  stale < 0 || stale === C.attempts.length - 1,
  stale < 0 ? "no stale attempt" : `stale at a${stale + 1} of ${C.attempts.length}`);

console.log("\nrepetition inside attempts");
for (const unit of ["hex-val", "rctree-append"]) {
  for (const f of transcriptsFor(unit)) {
    const b = attemptBodies([f]);
    let run = 1, worstRun = b.length ? 1 : 0;
    for (let i = 1; i < b.length; i++) { run = b[i] === b[i - 1] ? run + 1 : 1; worstRun = Math.max(worstRun, run); }
    chk(`${f.replace(/.*\//, "")}: longest run of identical edits < 5`, worstRun < 5,
      `${b.length} edits, longest run ${worstRun}`);
  }
}

const big = readdirSync(R).filter((f) => f.endsWith(".jsonl")).some((f) => readFileSync(`${R}/${f}`).length > 50e6);
console.log();
chk("no transcript over 50MB", !big);
console.log(`\n${fail ? `${fail} CHECK(S) FAILED — do not start the full run` : "ALL CHECKS PASSED — safe to start the full run"}`);
process.exit(fail ? 1 : 0);
