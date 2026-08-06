#!/usr/bin/env node
/**
 * Does a skill pay for itself?
 *
 * Reads rust-drive attempt logs and reports the success rate of *guided*
 * attempts against *unguided* ones.
 *
 *   node skill-payoff.js <drive-summary.json> [more.json ...]
 *
 * Why a rate and not a score difference: identical `hex` setups have scored
 * 43%, 86%, 93% and 96%. A skill worth a few points is invisible under that
 * variance at any n this hardware can reach in a night. The per-attempt
 * outcome is far less noisy — it asks only "did this session fix the unit",
 * and every session is one sample instead of one run being one sample.
 *
 * The comparison is still not a clean experiment: guided attempts are by
 * construction *retries*, so they follow a failure and may be harder than a
 * first attempt. Retry number is therefore reported alongside, and the honest
 * comparison is guided retries against unguided retries — never against first
 * attempts. The tool prints both and labels which is which.
 */

import { readFileSync } from "node:fs";

const files = process.argv.slice(2).filter((a) => !a.startsWith("--"));
if (!files.length) {
  console.error("usage: skill-payoff.js <summary.json> [...]");
  process.exit(2);
}

const attempts = [];
for (const f of files) {
  try {
    const s = JSON.parse(readFileSync(f, "utf8"));
    const logs = Array.isArray(s) ? s.flatMap((x) => x.attempts_log ?? []) : (s.attempts_log ?? []);
    for (const a of logs) attempts.push(a);
  } catch (e) {
    console.error(`skipping ${f}: ${e.message}`);
  }
}
if (!attempts.length) {
  console.error("no attempt records found — rust-drive must be new enough to emit attempts_log");
  process.exit(1);
}

const rate = (rows) => {
  if (!rows.length) return null;
  const solved = rows.filter((a) => a.outcome === "solved").length;
  return { n: rows.length, solved, pct: (solved / rows.length) * 100 };
};

const fmt = (r) => (r ? `${r.solved}/${r.n} (${r.pct.toFixed(0)}%)` : "—");

const first = attempts.filter((a) => a.attempt === 1);
const retries = attempts.filter((a) => a.attempt > 1);
const guidedRetries = retries.filter((a) => a.guided_by);
const unguidedRetries = retries.filter((a) => !a.guided_by);

console.log(`attempts recorded: ${attempts.length}\n`);
console.log(`first attempts (never guided)   ${fmt(rate(first))}`);
console.log(`retries, unguided               ${fmt(rate(unguidedRetries))}`);
console.log(`retries, guided                 ${fmt(rate(guidedRetries))}   <- the comparison`);

const g = rate(guidedRetries);
const u = rate(unguidedRetries);
console.log();
if (!g || g.n === 0) {
  console.log("VERDICT: no guided attempts recorded — nothing was tested.");
} else if (!u || u.n === 0) {
  console.log(
    `VERDICT: ${g.n} guided attempt(s) but no unguided retries to compare against. ` +
      `Run the control arm (--no-repair-skill) on the same tasks.`,
  );
} else if (g.n < 10 || u.n < 10) {
  console.log(
    `VERDICT: underpowered. guided ${g.pct.toFixed(0)}% vs unguided ${u.pct.toFixed(0)}%, ` +
      `but n=${g.n} and n=${u.n}. Need roughly 10+ per side before this means anything.`,
  );
} else {
  const delta = g.pct - u.pct;
  console.log(
    `VERDICT: guided ${g.pct.toFixed(0)}% vs unguided ${u.pct.toFixed(0)}% ` +
      `(${delta >= 0 ? "+" : ""}${delta.toFixed(0)} pts) over n=${g.n}/${u.n}.`,
  );
}

// Per-code breakdown: a playbook entry that never precedes a success is a
// candidate for rewriting, which is the actionable half of this.
const byCode = new Map();
for (const a of guidedRetries) {
  for (const c of a.guidance_codes ?? []) {
    if (!byCode.has(c)) byCode.set(c, []);
    byCode.get(c).push(a);
  }
}
if (byCode.size) {
  console.log("\nby injected error code:");
  for (const [code, rows] of [...byCode.entries()].sort()) {
    console.log(`  ${code.padEnd(8)} ${fmt(rate(rows))}`);
  }
}
