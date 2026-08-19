#!/usr/bin/env node
/**
 * Read the sweep manifest and answer the two questions it was run for:
 * which MODEL is best, and which CHAIN SHAPE is best for each model.
 *
 * Safe to run mid-sweep — it reports whatever has landed so far.
 */
import { readFileSync, existsSync } from "node:fs";

// The sweep manifest, rescued from an ephemeral job dir to bench/scripts/.
// Override with $J to read a manifest a run is still appending to.
const J = (process.env.J ?? new URL("./scripts/", import.meta.url).pathname).replace(/\/?$/, "/");
const MANIFEST = J + "sweep-manifest.tsv";
if (!existsSync(MANIFEST)) { console.error("no manifest yet"); process.exit(0); }

import { readdirSync } from "node:fs";
const RDIR = new URL("./results/retry/", import.meta.url).pathname;
const ANSI_RE = /\x1b\[[0-9;]*m/g;
/**
 * Edits that actually REACHED the file.
 *
 * `attempt.edits` counts every body sent, including ones `fill_fn` refused as
 * malformed and never wrote. Those cost wall time but change nothing, and the
 * guards do not charge them against the budget either. Counting them made
 * qwen3.6:35b-a3b — 37% of whose edits are refused — look 59% cheaper per real
 * edit than it is (687 s/edit reported against 1,093 actual).
 */
function appliedEdits(path) {
  const base = path.replace(/.*\//, "").replace(/\.json$/, "");
  let n = 0;
  for (const f of readdirSync(RDIR).filter((x) => x.startsWith(base + "-a") && x.endsWith(".jsonl"))) {
    let pend = null;
    for (const l of readFileSync(RDIR + f, "utf8").split("\n")) {
      if (!l) continue;
      let o; try { o = JSON.parse(l); } catch { continue; }
      if (o.type === "tool_execution_start") { pend = o.toolName; continue; }
      if (o.type !== "tool_execution_end") continue;
      if (pend === "fill_fn" || pend === "replace_fn") {
        const t = (o.result?.content ?? o.content ?? []).map((c) => c?.text ?? "").join("\n").replace(ANSI_RE, "");
        if (/^Filled `|^Replaced `/.test(t.trim())) n++;
      }
      pend = null;
    }
  }
  return n;
}
// The manifest records the absolute path each chain was written to. Re-anchor
// it on THIS checkout's results dir: the file name is the identity, and a
// clone somewhere else must still be able to read the corpus it shipped with.
const rows = readFileSync(MANIFEST, "utf8").split("\n").slice(1).filter(Boolean)
  .map((l) => {
    const [model, config, unit, rep, p] = l.split("\t");
    return { model, config, unit, rep, path: p ? RDIR + p.replace(/.*\//, "") : p };
  })
  .filter((r) => r.path && existsSync(r.path))
  .map((r) => ({ ...r, j: JSON.parse(readFileSync(r.path, "utf8")), applied: appliedEdits(r.path) }));

if (!rows.length) { console.log("no completed chains yet"); process.exit(0); }

const models = [...new Set(rows.map((r) => r.model))];
const configs = [...new Set(rows.map((r) => r.config))];
const units = [...new Set(rows.map((r) => r.unit))];
const sum = (xs, f) => xs.reduce((a, x) => a + f(x), 0);
const pick = (m, c) => rows.filter((r) => r.model === m && (c ? r.config === c : true));

console.log(`\n${rows.length} chains recorded, ${models.length} model(s), ${units.length} unit(s)\n`);

console.log("WHICH MODEL — solved cells, both configs pooled");
console.log("model                  solved   cells   edits   wall      s/solve");
const modelTotals = models.map((m) => {
  const xs = pick(m);
  const solved = xs.filter((x) => x.j.best.solved).length;
  const edits = sum(xs, (x) => x.applied);
  const wall = sum(xs, (x) => sum(x.j.attempts, (a) => a.wall));
  return { m, solved, cells: xs.length, edits, wall };
}).sort((a, b) => b.solved / b.cells - a.solved / a.cells);
for (const t of modelTotals) {
  console.log(
    `${t.m.padEnd(22)} ${String(`${t.solved}/${t.cells}`).padEnd(8)} ` +
    `${String(t.cells).padStart(5)}   ${String(t.edits).padStart(5)}   ` +
    `${String(`${(t.wall / 3600).toFixed(1)}h`).padStart(6)}   ` +
    `${t.solved ? (t.wall / t.solved).toFixed(0) + "s" : "-"}`,
  );
}

console.log("\nWHICH SHAPE — per model, budget-matched at 8 edits");
console.log("model                  " + configs.map((c) => c.padEnd(20)).join(""));
for (const m of models) {
  const cells = configs.map((c) => {
    const xs = pick(m, c);
    if (!xs.length) return "-".padEnd(20);
    const solved = xs.filter((x) => x.j.best.solved).length;
    const wall = sum(xs, (x) => sum(x.j.attempts, (a) => a.wall));
    return `${solved}/${xs.length}  ${(wall / 60).toFixed(0)}min`.padEnd(20);
  });
  console.log(m.padEnd(22) + cells.join(""));
}

console.log("\nWHICH SHAPE — pooled across models");
for (const c of configs) {
  const xs = rows.filter((r) => r.config === c);
  const solved = xs.filter((x) => x.j.best.solved).length;
  const edits = sum(xs, (x) => x.applied);
  const wall = sum(xs, (x) => sum(x.j.attempts, (a) => a.wall));
  console.log(`${c.padEnd(8)} solved ${String(`${solved}/${xs.length}`).padEnd(8)} ` +
    `${edits} edits   ${(wall / 3600).toFixed(1)}h   ${edits ? (wall / edits).toFixed(0) : "-"}s/edit`);
}

console.log("\nPER UNIT — solved out of reps, model x config");
const w = Math.max(...units.map((u) => u.length)) + 2;
console.log("  " + "unit".padEnd(w) + models.map((m) => m.slice(0, 9).padEnd(11)).join(""));
for (const c of configs) {
  console.log(`  [${c}]`);
  for (const u of units) {
    const cells = models.map((m) => {
      const xs = rows.filter((r) => r.model === m && r.config === c && r.unit === u);
      if (!xs.length) return "-".padEnd(11);
      return `${xs.filter((x) => x.j.best.solved).length}/${xs.length}`.padEnd(11);
    });
    console.log("  " + u.padEnd(w) + cells.join(""));
  }
}
