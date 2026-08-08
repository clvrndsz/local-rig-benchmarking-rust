#!/usr/bin/env node
/**
 * Mechanical checks on the measurement apparatus itself.
 *
 * Every bug found on 2026-08-08 was in the harness, not the model, and every
 * one was invisible until somebody looked directly at it:
 *
 *   - doc tests renamed by body length, so a green crate scored 8/11
 *   - `rust_gate` reporting green crates as FAIL in 66% of calls
 *   - `contract` showing 4 of 15 tests and calling it the specification
 *   - `contract` finding 0 of 128 tests because they are macro-generated
 *
 * None of these needed a model to detect. They needed someone to compare what
 * the harness CLAIMS against what it DOES. That is what this file automates, so
 * the next one is caught by running a script rather than by noticing.
 *
 *   node bench/audit-harness.mjs [--unit NAME]
 *
 * Checks, in order of how badly a failure invalidates results:
 *
 *   CEILING   the reference solution scores N/N. If the `answers` tag cannot
 *             pass a unit's own attributed tests, that unit is unwinnable and
 *             every number from it is noise.
 *   FLOOR     the gutted crate scores 0/N. If not, the unit pays for nothing.
 *   FIXTURE   the reference crate passes its own fmt and clippy gates. If not,
 *             the model is billed for faults it did not cause.
 * NOT YET IMPLEMENTED: a SPEC check comparing how many tests `contract`
 * surfaces against how many the unit is graded on. That gap is what hid the
 * 4-test cap and the macro-generated tests, and it is the one dimension here
 * still checked by hand. It needs a real `contract` call, so it needs either a
 * model run or the tool extracted from the pi extension.
 */
import { execFileSync } from "node:child_process";
import { existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";
import { runTests, tallyAttributed } from "./test-names.mjs";
import { resetWork } from "./cell-lib.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, "..");
const REF = join(process.env.HOME, "Documents/Projects/rust-katas/bench-units");
const WORK = join(process.env.HOME, "Documents/Projects/rust-katas/bench-work");
const argv = process.argv.slice(2);
const only = argv.includes("--unit") ? argv[argv.indexOf("--unit") + 1] : null;

const units = readUnits(join(HERE, "units.toml")).filter((u) => !only || u.name === only);
const sh = (cmd, args, opts = {}) =>
  execFileSync(cmd, args, { encoding: "utf8", maxBuffer: 64 * 1024 * 1024, ...opts });

let bad = 0;
const say = (ok, unit, label, detail) => {
  if (!ok) bad++;
  console.log(`  ${ok ? "ok  " : "FAIL"} ${unit.padEnd(28)} ${label.padEnd(9)} ${detail}`);
};

console.log("CEILING — can the reference solution pass this unit's own attributed tests?\n");
const ceilingFails = [];
for (const u of units) {
  const dir = join(WORK, u.crate_path);
  resetWork(REF, WORK, u.crate_path);          // reference, NOT gutted
  const t = runTests(dir);
  const { passed, collateral } = tallyAttributed(u.attributed, t);
  const ok = passed === u.attributed.length && collateral.length === 0 && t.compiles;
  if (!ok) ceilingFails.push(u.name);
  say(ok, u.name, "ceiling", `${passed}/${u.attributed.length}` +
    (collateral.length ? `, ${collateral.length} collateral` : "") +
    (t.compiles ? "" : ", DOES NOT COMPILE"));
}

console.log("\nFLOOR — does the gutted crate score zero?\n");
for (const u of units) {
  const dir = join(WORK, u.crate_path);
  resetWork(REF, WORK, u.crate_path);
  sh("patch", ["-p1", "-s", "-i", join(REPO, u.patch)], { cwd: dir });
  const t = runTests(dir);
  const { passed, collateral } = tallyAttributed(u.attributed, t);
  say(passed === 0 && collateral.length === 0, u.name, "floor",
    `${passed}/${u.attributed.length}` + (collateral.length ? `, ${collateral.length} collateral` : ""));
}

console.log("\nFIXTURE — does the untouched reference crate pass its own gates?\n");
const crates = [...new Set(units.map((u) => u.crate_path))];
for (const c of crates) {
  resetWork(REF, WORK, c);
  const dir = join(WORK, c);
  let out = "";
  try { out = sh("rust-gate", ["--tier", "full", "--format", "model", "--max-diagnostics", "5"], { cwd: dir }); }
  catch (e) { out = e.stdout ?? ""; }
  const failed = [...out.matchAll(/^GATE (\w+) (FAILED|TIMED OUT|ERROR)/gm)].map((m) => m[1]);
  if (!failed.length) { say(true, c, "fixture", "clean"); continue; }
  // Dirty is tolerable IF the per-cell baseline neutralises it, which is what
  // the harness writes after reset+gut. Dirty AND unsuppressed is not: the
  // model then sees RESULT: FAIL forever for faults it did not cause, which was
  // 60% of every gate call in the recorded sweep.
  try { sh("rust-gate", ["--write-baseline", ".rg-baseline.json"], { cwd: dir }); } catch { /* reported below */ }
  let out2 = "";
  try { out2 = sh("rust-gate", ["--tier", "full", "--format", "model", "--max-diagnostics", "5", "--baseline", ".rg-baseline.json"], { cwd: dir }); }
  catch (e) { out2 = e.stdout ?? ""; }
  const left = [...out2.matchAll(/^GATE (\w+) (FAILED|TIMED OUT|ERROR)/gm)].map((m) => m[1]);
  say(left.length === 0, c, "fixture",
    left.length
      ? `${left.join(", ")} STILL fail with the baseline applied — the model is billed for fixture dirt`
      : `dirty (${failed.join(", ")}) but fully suppressed by .rg-baseline.json`);
}

console.log(`\n${bad ? `${bad} CHECK(S) FAILED` : "all mechanical checks passed"}`);
if (ceilingFails.length) {
  console.log(`\n*** UNWINNABLE UNITS: ${ceilingFails.join(", ")} ***`);
  console.log("The reference cannot pass its own attributed tests. Any score from these is noise.");
}
process.exit(bad ? 1 : 0);
