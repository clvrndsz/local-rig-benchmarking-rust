#!/usr/bin/env node
/**
 * Did ADVERTISING the `helpers` capability move usage — and if it did, did it
 * move solves?
 *
 * Stage 1 first. Solves are secondary and only readable if usage moved:
 * reporting solves from an arm where the capability went unused would be
 * measuring nothing and calling it a result.
 *
 * THE CONTROL IS THE SWEEP, not a re-run (Clive's call, 2026-08-10). The
 * 2026-08-08 sweep ran these same units on these same models under WIDE2, three
 * reps each, on this prompt — 2 helper-supplying `fill_fn` calls out of 1,193.
 * Any chain in `results/retry` that matches the arm's units and models, has the
 * WIDE2 shape, and is NOT in the manifest is control data. Re-deriving it would
 * cost 2.6h of box time to rediscover 0/3 on glob and heck.
 *
 * The confound that buys, stated rather than buried: the budget is templated
 * now, so the prompt says "4" where the sweep said "FIVE" while enforcing 4.
 * Stage 1 is unaffected — the budget text never mentions helpers. A stage-2
 * solve has two changed variables behind it.
 */
import { readFileSync, readdirSync, existsSync } from "node:fs";
const J = (process.env.J ?? new URL(".", import.meta.url).pathname).replace(/\/?$/, "/");
const R = new URL("../results/retry/", import.meta.url).pathname;
const ANSI = /\x1b\[[0-9;]*m/g;

const manifest = existsSync(J + "helpers-manifest.tsv")
  ? readFileSync(J + "helpers-manifest.tsv", "utf8").split("\n").slice(1).filter(Boolean)
      // Re-anchor the recorded absolute path on THIS checkout's results dir —
      // the file name is the identity, and a clone elsewhere must still read
      // the corpus it shipped with.
      .map((l) => {
        const [arm, model, unit, rep, p] = l.split("\t");
        return { arm, model, unit, rep, path: p ? R + p.replace(/.*\//, "") : p };
      })
      .filter((r) => r.path && existsSync(r.path))
  : [];
if (!manifest.length) { console.log("no chains yet"); process.exit(0); }

const UNITS = [...new Set(manifest.map((r) => r.unit))];
const MODELS = [...new Set(manifest.map((r) => r.model))];
const inManifest = new Set(manifest.map((r) => r.path.replace(/.*\//, "")));

/** fill_fn calls and how many carried a non-empty `helpers` array. */
function scan(path) {
  const base = path.replace(/.*\//, "").replace(/\.json$/, "");
  let fill = 0, withHelpers = 0, helpers = 0;
  for (const f of readdirSync(R).filter((x) => x.startsWith(base + "-a") && x.endsWith(".jsonl"))) {
    for (const l of readFileSync(R + f, "utf8").split("\n")) {
      if (!l.startsWith('{"type":"tool_execution_start"')) continue;
      let o; try { o = JSON.parse(l); } catch { continue; }
      if (o.toolName !== "fill_fn") continue;
      fill++;
      const h = o.args?.helpers;
      if (Array.isArray(h) && h.length) { withHelpers++; helpers += h.length; }
    }
  }
  return { fill, withHelpers, helpers };
}

/**
 * Sweep chains for the same cells, taken from the sweep's OWN manifest.
 *
 * Not inferred from the chain JSON: shape is not recorded there, and inferring
 * it from "did any attempt make more than one edit" silently drops every WIDE2
 * chain that solved in a single edit — which is most of the easy cells. That
 * heuristic found 6 control chains where the manifest finds 30.
 * `sweep-manifest.tsv` columns are model, config, unit, rep, path.
 */
function controlChains() {
  const f = J + "sweep-manifest.tsv";
  if (!existsSync(f)) {
    console.error("WARNING: no sweep-manifest.tsv at " + f + " — no control data. Set J= to the sweep's dir.");
    return [];
  }
  return readFileSync(f, "utf8").split("\n").slice(1).filter(Boolean)
    .map((l) => { const [model, config, unit, rep, path] = l.split("\t"); return { arm: "SWEEP", model, config, unit, rep, path }; })
    .filter((r) => r.config === "WIDE2" && UNITS.includes(r.unit) && MODELS.includes(r.model))
    .filter((r) => r.path && existsSync(r.path) && !inManifest.has(r.path.replace(/.*\//, "")));
}

function tally(rows) {
  const s = rows.map((r) => scan(r.path)).reduce((t, x) => ({
    fill: t.fill + x.fill, withHelpers: t.withHelpers + x.withHelpers, helpers: t.helpers + x.helpers,
  }), { fill: 0, withHelpers: 0, helpers: 0 });
  const solved = rows.filter((r) => { try { return JSON.parse(readFileSync(r.path, "utf8")).best.solved; } catch { return false; } }).length;
  return { ...s, solved, cells: rows.length };
}

const control = controlChains();
const groups = [{ name: "SWEEP (control)", rows: control },
  ...[...new Set(manifest.map((r) => r.arm))].map((a) => ({ name: a, rows: manifest.filter((r) => r.arm === a) }))];

console.log("STAGE 1 — did usage move? (the whole question)\n");
console.log("arm               chains  fill_fn  with-helpers    rate   helpers written");
const t = {};
for (const g of groups) {
  if (!g.rows.length) continue;
  const x = t[g.name] = tally(g.rows);
  console.log(`${g.name.padEnd(18)}${String(x.cells).padStart(6)}${String(x.fill).padStart(9)}` +
    `${String(x.withHelpers).padStart(14)}${(100 * x.withHelpers / Math.max(1, x.fill)).toFixed(2).padStart(8)}%` +
    `${String(x.helpers).padStart(17)}`);
}

const base = t["SWEEP (control)"], told = t.TOLD;
if (base && told) {
  const bRate = base.withHelpers / Math.max(1, base.fill), tRate = told.withHelpers / Math.max(1, told.fill);
  console.log(`\n${tRate > bRate * 3 && told.withHelpers >= 3
    ? "USAGE MOVED — stage 2 is now readable."
    : "USAGE DID NOT MOVE — advertising is not the constraint. Do NOT read the solves\n" +
      "below as a verdict on decomposition: the capability went unused, so they say\n" +
      "nothing about whether decomposing would have helped."}`);
}

console.log("\nStage 2 — solves per cell (only meaningful if usage moved)\n");
const pad = Math.max(...UNITS.map((u) => u.length)) + 2;
for (const m of MODELS) {
  console.log(`  ${m}`);
  console.log(`  ${"unit".padEnd(pad)}${"sweep".padStart(8)}${"TOLD".padStart(8)}`);
  for (const u of UNITS) {
    const c = control.filter((r) => r.model === m && r.unit === u);
    const a = manifest.filter((r) => r.arm === "TOLD" && r.model === m && r.unit === u);
    const n = (rows) => rows.length ? `${tally(rows).solved}/${rows.length}` : "-";
    console.log(`  ${u.padEnd(pad)}${n(c).padStart(8)}${n(a).padStart(8)}`);
  }
  console.log("");
}
