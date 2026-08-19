#!/usr/bin/env node
/**
 * Merge several kata-bench result files into one comparison.
 *
 * kata-bench renders an aggregate per invocation, but an A/B needs two
 * invocations (you cannot run `--units fn` and `--units fn --no-repair-skill`
 * in the same process). This joins them and groups by condition, so the two
 * arms sit in one table instead of two.
 *
 *   node compare.js bench/results/<a>.json bench/results/<b>.json
 *
 * Reports median and range, never a mean: with n=2 or n=3 a single give-up
 * drags a mean below anything the setup actually does.
 */

import { readFileSync } from "node:fs";

const files = process.argv.slice(2).filter((a) => !a.startsWith("--"));
if (!files.length) {
  console.error("usage: compare.js <result.json> [result.json ...]");
  process.exit(2);
}

const cells = [];
for (const f of files) {
  try {
    const parsed = JSON.parse(readFileSync(f, "utf8"));
    for (const c of parsed) cells.push(c);
  } catch (e) {
    console.error(`skipping ${f}: ${e.message}`);
  }
}
if (!cells.length) {
  console.error("no cells found");
  process.exit(1);
}

const conditionOf = (c) => {
  const units = c.units ?? "crate";
  if (units !== "fn") return units;
  return c.repair_skill ? "fn+skill" : "fn";
};

const groups = new Map();
for (const c of cells) {
  const key = [c.model, c.task, c.arm ?? "tooled", conditionOf(c)].join(" | ");
  if (!groups.has(key)) groups.set(key, []);
  groups.get(key).push(c);
}

const median = (xs) => {
  const s = [...xs].sort((a, b) => a - b);
  const m = Math.floor(s.length / 2);
  return s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2;
};

const rows = [];
for (const [key, group] of [...groups.entries()].sort()) {
  const [model, task, arm, condition] = key.split(" | ");
  const ratios = group.map((c) => (c.test_ratio ?? 0) * 100);
  rows.push({
    model,
    task,
    arm,
    condition,
    n: group.length,
    median: median(ratios),
    lo: Math.min(...ratios),
    hi: Math.max(...ratios),
    solved: group.filter((c) => c.solved && c.valid).length,
    todos: median(group.map((c) => c.placeholders_left ?? 0)),
    injections: group.reduce((a, c) => a + (c.guidance_injections ?? 0), 0),
    codes: [...new Set(group.flatMap((c) => c.guidance_codes ?? []))].join(","),
    secs: Math.round(median(group.map((c) => c.wall_seconds ?? 0))),
  });
}

const pad = (s, n) => String(s).padEnd(n);
console.log(
  `${pad("task", 10)}${pad("arm", 10)}${pad("condition", 11)}${pad("n", 3)}${pad("median", 8)}${pad("range", 12)}${pad("solved", 8)}${pad("todo", 6)}${pad("inject", 8)}${pad("codes", 22)}time`,
);
console.log("-".repeat(106));
for (const r of rows) {
  console.log(
    pad(r.task, 10) +
      pad(r.arm, 10) +
      pad(r.condition, 11) +
      pad(r.n, 3) +
      pad(`${r.median.toFixed(0)}%`, 8) +
      pad(`${r.lo.toFixed(0)}–${r.hi.toFixed(0)}%`, 12) +
      pad(`${r.solved}/${r.n}`, 8) +
      pad(r.todos, 6) +
      pad(r.injections, 8) +
      pad(r.codes || "—", 22) +
      `${r.secs}s`,
  );
}

// Do-nothing baselines, measured by checking out each task's baseline commit in
// a git worktree and running the suite with --no-fail-fast. A raw pass % is
// close to meaningless without these: on hex, 56% IS the untouched crate, so a
// run scoring 56% contributed nothing at all.
const DO_NOTHING = {
  "hex": 100 * 15 / 27,
  "textwrap-deep": 100 * 147 / 218,
  "arena": 100 * 2 / 27,
  "strsim-rs": 100, // control: solved at baseline by construction
};

// baseline arm (pi built-ins) vs tooled arm (the extensions), per task.
console.log();
const armTasks = [...new Set(rows.map((r) => r.task))];
for (const task of armTasks) {
  const tooled = rows.find((r) => r.task === task && r.arm === "tooled");
  const base = rows.find((r) => r.task === task && r.arm === "baseline");
  if (!tooled || !base) continue;

  const delta = tooled.median - base.median;
  const overlap = tooled.lo <= base.hi && base.lo <= tooled.hi;
  const floor = DO_NOTHING[task];

  let line =
    `${task}: tooled ${delta >= 0 ? "+" : ""}${delta.toFixed(0)} pts median ` +
    `(baseline ${base.median.toFixed(0)}% -> tooled ${tooled.median.toFixed(0)}%). `;

  if (floor !== undefined) {
    // What each arm actually contributed over doing nothing.
    line += `Do-nothing is ${floor.toFixed(0)}%, so gains are ` +
      `${(base.median - floor).toFixed(0)} vs ${(tooled.median - floor).toFixed(0)} pts. `;
  }

  line += overlap
    ? "Ranges overlap; n too small to call."
    : "Ranges disjoint.";
  console.log(line);
}

// The comparison the arms exist to make, stated only where both are present.
console.log();
const tasks = [...new Set(rows.map((r) => r.task))];
for (const task of tasks) {
  const withSkill = rows.find((r) => r.task === task && r.condition === "fn+skill");
  const without = rows.find((r) => r.task === task && r.condition === "fn");
  if (!withSkill || !without) continue;
  const delta = withSkill.median - without.median;
  const overlap = withSkill.lo <= without.hi && without.lo <= withSkill.hi;
  console.log(
    `${task}: skill ${delta >= 0 ? "+" : ""}${delta.toFixed(0)} pts median ` +
      `(${without.median.toFixed(0)}% -> ${withSkill.median.toFixed(0)}%), ` +
      `${withSkill.injections} injection(s). ` +
      (withSkill.injections === 0
        ? "NOT A TEST — guidance never fired."
        : overlap
          ? "Ranges overlap; n too small to call."
          : "Ranges disjoint."),
  );
}
