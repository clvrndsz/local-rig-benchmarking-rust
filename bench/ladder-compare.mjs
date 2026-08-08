#!/usr/bin/env node
/**
 * Cross-model view of the ladder.
 *
 *   node bench/ladder-compare.mjs [--mode insitu]
 *
 * Compares models only on the (unit, mode) cells they have BOTH completed.
 * A partial sweep otherwise flatters whichever model has not yet reached the
 * hard tiers — gemma4 read 4 points ahead of qwen3 mid-run purely because it
 * was still in tier 2.
 */
import { readFileSync, readdirSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIR = join(HERE, "results", "ladder");
const MODE = process.argv.includes("--mode")
  ? process.argv[process.argv.indexOf("--mode") + 1] : null;

const rows = readdirSync(DIR)
  .filter((f) => f.endsWith(".jsonl"))
  .flatMap((f) => readFileSync(join(DIR, f), "utf8").split("\n").filter(Boolean).map(JSON.parse))
  .filter((r) => r.valid !== false && (!MODE || r.mode === MODE));

const models = [...new Set(rows.map((r) => r.model))];
const key = (r) => `${r.unit}|${r.mode}`;
const cellsPer = Object.fromEntries(models.map((m) => [m, new Set(rows.filter((r) => r.model === m).map(key))]));
const common = [...cellsPer[models[0]] ?? []].filter((k) => models.every((m) => cellsPer[m].has(k)));

console.log(`models: ${models.join(", ")}`);
console.log(`cells each: ${models.map((m) => `${m}=${cellsPer[m].size}`).join("  ")}`);
console.log(`comparable on ${common.length} (unit,mode) pairs\n`);

const stat = (m, filter) => {
  const rs = rows.filter((r) => r.model === m && common.includes(key(r)) && filter(r));
  if (!rs.length) return "-";
  return `${rs.filter((r) => r.solved).length}/${rs.length}`;
};

console.log(`| tier | ${models.map((m) => m.padEnd(16)).join(" | ")} |`);
console.log(`|------|${models.map(() => "-".repeat(18)).join("|")}|`);
for (const t of [1, 2, 3, 4, 5]) {
  const cells = models.map((m) => stat(m, (r) => r.tier === t).padEnd(16));
  if (cells.every((c) => c.trim() === "-")) continue;
  console.log(`| T${t}   | ${cells.join(" | ")} |`);
}
console.log(`| all  | ${models.map((m) => stat(m, () => true).padEnd(16)).join(" | ")} |`);

console.log(`\ncollateral damage (tests broken that were green):`);
for (const m of models) {
  const rs = rows.filter((r) => r.model === m && common.includes(key(r)));
  console.log(`  ${m.padEnd(18)} ${rs.reduce((s, r) => s + (r.collateral_broken ?? 0), 0)} across ${rs.length} cells`);
}
console.log(`\nmedian turns / wall seconds per cell:`);
const med = (a) => (a.length ? a.sort((x, y) => x - y)[Math.floor(a.length / 2)] : 0);
for (const m of models) {
  const rs = rows.filter((r) => r.model === m && common.includes(key(r)));
  console.log(`  ${m.padEnd(18)} turns ${String(med(rs.map((r) => r.turns))).padStart(3)}   ${med(rs.map((r) => r.wall_seconds))}s`);
}
