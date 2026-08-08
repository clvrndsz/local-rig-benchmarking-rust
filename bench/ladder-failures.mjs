#!/usr/bin/env node
/**
 * §1.8 — read the ladder's failures and turn them into a counted taxonomy.
 *
 *   node bench/ladder-failures.mjs [results/ladder]
 *   node bench/ladder-failures.mjs --freeze qwen3:8b   # write failing-<model>.json
 *
 * The score says WHICH cells fail. A tool can only be specified from WHY. This
 * reads the per-cell failure records ladder.mjs writes — final diff, the error
 * code at every gate call, the attributed tests still red, what got damaged —
 * and buckets them into classes that each imply a different tool.
 *
 * The rule this exists to enforce: a tool gets built only when the class it
 * targets shows up here with a count. The last three tool changes shipped
 * against classes nobody had counted, and none of them could be measured
 * afterwards.
 */

import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const argv = process.argv.slice(2);
const FREEZE = argv.includes("--freeze") ? argv[argv.indexOf("--freeze") + 1] : null;
const ONLY_MODEL = argv.includes("--model") ? argv[argv.indexOf("--model") + 1] : null;
const DIR = argv.find((a) => !a.startsWith("--") && a !== FREEZE && a !== ONLY_MODEL)
  ?? join(HERE, "results", "ladder");

const BORROW = new Set(["E0502", "E0499", "E0106", "E0597", "E0515", "E0507", "E0596", "E0505", "E0521"]);
const NAMES  = new Set(["E0599", "E0433", "E0425", "E0412", "E0574", "E0609", "E0560", "E0559"]);
const TYPES  = new Set(["E0308", "E0277", "E0061", "E0107", "E0605", "E0606"]);
const MUTATORS = new Set(["fill_fn", "replace_fn", "rust_write", "edit", "write", "str_replace"]);

const records = readdirSync(DIR)
  .filter((f) => f.startsWith("fail-") && f.endsWith(".json"))
  .map((f) => ({ file: f, ...JSON.parse(readFileSync(join(DIR, f), "utf8")) }))
  .filter((r) => !ONLY_MODEL || r.model === ONLY_MODEL);

// Every cell that ran, so "unclassified" can be checked against the total
// rather than against the top of a ranking — the mistake that produced a bogus
// "100% ERRORS.md coverage" claim earlier in this project.
const rows = readdirSync(DIR)
  .filter((f) => f.endsWith(".jsonl") && !f.includes("-insitu-") && !f.includes("-cold-"))
  .flatMap((f) => readFileSync(join(DIR, f), "utf8").split("\n").filter(Boolean).map((l) => JSON.parse(l)))
  .filter((r) => !ONLY_MODEL || r.model === ONLY_MODEL);

const solvedKey = new Set(rows.filter((r) => r.solved).map((r) => `${r.model}|${r.unit}|${r.mode}`));

function classify(r) {
  const codes = (r.error_trajectory ?? []).map((e) => e.first).filter(Boolean);
  const mutations = (r.tool_calls ?? []).filter((c) => MUTATORS.has(c.tool));

  if (mutations.length === 0) return "gave up / never started";
  if (r.compiles === false) return "damage then compound";
  if (r.collateral_broken > 0) return "damage then compound";

  // Same code three gate calls running: the repair loop is spinning, not
  // converging. This is the class one-diagnostic-at-a-time would target.
  for (let i = 0; i + 2 < codes.length; i++) {
    if (codes[i] && codes[i] === codes[i + 1] && codes[i] === codes[i + 2]) return "repair thrash";
  }

  // In-situ red where the cold-start twin of the same unit went green: the rule
  // it needed was in the surrounding code and it did not read it. Only the
  // two-mode design can see this one.
  if (r.mode === "insitu" && solvedKey.has(`${r.model}|${r.unit}|cold`)) return "inference gap";

  if (codes.some((c) => BORROW.has(c))) return "borrow/lifetime wall";
  if (codes.some((c) => NAMES.has(c))) return "wrong API reached for";
  if (codes.some((c) => TYPES.has(c))) return "type mismatch";
  if (codes.length === 0) return "misread contract";   // compiled clean, wrong answer
  return "unclassified";
}

const byClass = {};
for (const r of records) {
  const c = classify(r);
  (byClass[c] ??= []).push(r);
}

const total = records.length;
console.log(`${total} unsolved cells with failure records, in ${DIR}\n`);
console.log(`| failure class            | cells | %    | tiers        | example unit |`);
console.log(`|--------------------------|-------|------|--------------|--------------|`);
for (const [c, rs] of Object.entries(byClass).sort((a, b) => b[1].length - a[1].length)) {
  const tiers = [...new Set(rs.map((r) => `T${r.tier}`))].sort().join(",");
  console.log(
    `| ${c.padEnd(24)} | ${String(rs.length).padStart(5)} | ${String(Math.round((100 * rs.length) / total)).padStart(3)}% | ` +
    `${tiers.padEnd(12)} | ${rs[0].unit.slice(0, 12)} |`,
  );
}

const unclassified = (byClass["unclassified"] ?? []).length;
console.log(`\ncoverage: ${total - unclassified}/${total} classified` +
  `${unclassified ? ` — ${unclassified} UNCLASSIFIED, read these by hand` : ""}`);

// Which error codes actually fire. Every borrow-checker entry in ERRORS.md had
// fired zero times at crate level, because filling a body into an already-typed
// crate cannot produce an ownership error. This says whether that changed.
const codeCount = {};
for (const r of records) for (const e of r.error_trajectory ?? []) if (e.first) codeCount[e.first] = (codeCount[e.first] ?? 0) + 1;
const top = Object.entries(codeCount).sort((a, b) => b[1] - a[1]);
console.log(`\nerror codes seen (${top.length} distinct, ${top.reduce((s, [, n]) => s + n, 0)} occurrences):`);
console.log("  " + top.slice(0, 18).map(([c, n]) => `${c}:${n}`).join("  "));
const borrowSeen = top.filter(([c]) => BORROW.has(c));
console.log(`  borrow/lifetime codes: ${borrowSeen.length ? borrowSeen.map(([c, n]) => `${c}:${n}`).join(" ") : "NONE — still unexercised"}`);

if (FREEZE) {
  const cells = rows
    .filter((r) => r.model === FREEZE && r.valid && !r.solved)
    .map((r) => ({ unit: r.unit, mode: r.mode, rep: r.rep, tier: r.tier,
                   attributed_passed: r.attributed_passed, attributed_total: r.attributed_total,
                   class: classify(records.find((x) => x.unit === r.unit && x.mode === r.mode && x.rep === r.rep) ?? {}) }));
  const out = join(DIR, `failing-${FREEZE.replace(/[^a-z0-9]+/gi, "-")}.json`);
  writeFileSync(out, JSON.stringify({ model: FREEZE, frozen_at: new Date().toISOString(), cells }, null, 2) + "\n");
  console.log(`\nfrozen ${cells.length} failing cells -> ${out}`);
  console.log("This is the target Part 2 has to beat: these cells flip, nothing green regresses.");
}
