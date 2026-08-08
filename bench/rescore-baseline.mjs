#!/usr/bin/env node
/**
 * Re-score the frozen baseline for the doc-test naming defect. RE-SCORE, NOT
 * RE-RUN — `BASELINE-frozen.json` is the only pre-change control that exists
 * and is never regenerated. Output goes to `BASELINE-rescored.json`.
 *
 * The defect: `cargo test` names a doc test after the line its doc comment
 * starts on, and `attributed` was computed at the `answers` tag. A filled body
 * of a different length shifts every doc comment below it, renaming those
 * tests, so they can never match and a green crate scores short.
 *
 * A recorded cell is corrected when ALL of these hold:
 *   - every `attributed_failing` entry is a line-numbered doc test
 *   - `collateral_broken` is 0
 *   - the crate compiled and the tests were not tampered with
 *
 * That combination is sufficient, not merely suggestive. `collateral` is every
 * FAILING test not in `attributed`. If a renamed doc test had genuinely failed
 * it would have landed there under its new name, so zero collateral means the
 * renamed test passed. Verified directly on `hex-val`: the kept crate reported
 * 8/11, runs 27/27 green, and scores 11/11 under the fixed matcher.
 */
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const LADDER = join(HERE, "results", "ladder");
const isLineNumberedDoc = (n) => /^doc::.*\(line \d+\)$/.test(n);

const frozen = JSON.parse(readFileSync(join(HERE, "BASELINE-frozen.json"), "utf8"));

// `${model} ${mode} ${unit}` -> reps that were wrongly scored as unsolved
const fixed = new Map();
const detail = [];
for (const f of readdirSync(LADDER).filter((x) => x.startsWith("fail-") && x.endsWith(".json"))) {
  const o = JSON.parse(readFileSync(join(LADDER, f), "utf8"));
  const failing = o.attributed_failing ?? [];
  if (!failing.length || !failing.every(isLineNumberedDoc)) continue;
  if (o.collateral_broken !== 0 || !o.compiles || o.tests_tampered) continue;
  const key = `${o.model} ${o.mode} ${o.unit}`;
  fixed.set(key, (fixed.get(key) ?? 0) + 1);
  detail.push({
    model: o.model, mode: o.mode, unit: o.unit, rep: o.rep,
    was: `${o.attributed_passed}/${o.attributed_total}`, renamed: failing,
  });
}

const out = {
  rescored_at: new Date().toISOString(),
  source: "BASELINE-frozen.json",
  note:
    "Same runs as BASELINE-frozen.json, re-scored with line-number-insensitive " +
    "doc-test matching (test-names.mjs::tallyAttributed). No cell was re-run. " +
    "The frozen file is unchanged and remains the raw record.",
  corrected_cells: detail.length,
  corrections: detail,
  models: {},
};

for (const [model, mv] of Object.entries(frozen.models)) {
  const units = {};
  let addInsitu = 0;
  let addCold = 0;
  for (const [unit, u] of Object.entries(mv.units)) {
    const gain = fixed.get(`${model} insitu ${unit}`) ?? 0;
    const gainCold = fixed.get(`${model} cold ${unit}`) ?? 0;
    addInsitu += gain;
    addCold += gainCold;
    units[unit] = {
      ...u,
      solved: u.solved + gain + gainCold,
      best: gain || gainCold ? u.total : u.best,
      ...(gain || gainCold ? { rescored_from: u.solved } : {}),
    };
  }
  const bump = (s, n) => {
    const [a, b] = s.split("/").map(Number);
    return `${a + n}/${b}`;
  };
  out.models[model] = {
    insitu: bump(mv.insitu, addInsitu),
    cold: bump(mv.cold, addCold),
    units,
  };
  console.log(
    `${model.padEnd(16)} in-situ ${mv.insitu} -> ${out.models[model].insitu}` +
      `   cold ${mv.cold} -> ${out.models[model].cold}`,
  );
}

writeFileSync(join(HERE, "BASELINE-rescored.json"), JSON.stringify(out, null, 2));
console.log(`\n${detail.length} cells corrected. Wrote bench/BASELINE-rescored.json (frozen file untouched).`);
