#!/usr/bin/env node
/**
 * Are the tools being used the way the prompt asks, and does using them help?
 *
 *   node bench/ladder-tools.mjs [--model qwen3:8b]
 *
 * Splits every metric by SOLVED vs UNSOLVED. A tool histogram alone cannot say
 * whether a tool helps — "fill_fn was called 300 times" is compatible with it
 * being the reason cells pass and with it being the reason they thrash.
 */
import { readFileSync, readdirSync, createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIR = join(HERE, "results", "ladder");
const MODEL = process.argv.includes("--model")
  ? process.argv[process.argv.indexOf("--model") + 1] : "qwen3:8b";
const slug = MODEL.replace(/[^A-Za-z0-9._-]+/g, "-");

const rows = readdirSync(DIR).filter((f) => f.endsWith(".jsonl") && !f.includes("-insitu-") && !f.includes("-cold-"))
  .flatMap((f) => readFileSync(join(DIR, f), "utf8").split("\n").filter(Boolean).map(JSON.parse))
  .filter((r) => r.model === MODEL && r.valid !== false);
const outcome = new Map(rows.map((r) => [`${r.unit}|${r.mode}|${r.rep}`, r]));

const UNITS = readUnits(join(HERE, "units.toml")).map((u) => u.name);
// Only transcripts belonging to a run whose results we loaded. Pilot
// transcripts share unit|mode|rep keys with the sweep and would otherwise be
// mapped onto sweep outcomes and counted twice.
const STAMPS = new Set(
  readdirSync(DIR)
    .filter((f) => f.endsWith(".jsonl") && !f.includes("-insitu-") && !f.includes("-cold-"))
    .map((f) => f.split("-")[0]),
);
const files = readdirSync(DIR).filter(
  (f) => f.includes(`-${slug}-`) && /-r\d+\.jsonl$/.test(f) && STAMPS.has(f.split("-")[0]),
);

const agg = { solved: {}, unsolved: {} };
const errs = { solved: {}, unsolved: {} };
const perCell = { solved: [], unsolved: [] };
const gateUse = { solved: 0, unsolved: 0 };
// The headline split. "Unsolved" hides two different failures: code that never
// compiled, and code that compiled and was never checked against the tests.
// They need opposite fixes, so they are never aggregated.
// Bucket on what the model DID, not on `compiles`. A gutted crate compiles by
// construction — that is the ladder's own invariant — so `compiles: true` on an
// unsolved cell conflates "wrote code that built" with "wrote nothing at all".
// Splitting on it reported gemma4's 32 no-op cells as though they had produced
// working code.
const three = { solved: [], "wrote, never tested": [], "wrote, tested, wrong": [], "never wrote": [] };
const firstTool = { solved: {}, unsolved: {} };
let cells = 0;

for (const f of files) {
  // Match the unit by NAME rather than by regex group: unit names contain
  // hyphens, so a greedy group swallows the model and arm too.
  const tail = f.match(/-(insitu|cold)-r(\d+)\.jsonl$/);
  if (!tail) continue;
  const unit = UNITS.find((u) => f.includes(`-${u}-${tail[1]}-r${tail[2]}.jsonl`));
  if (!unit) continue;
  const row = outcome.get(`${unit}|${tail[1]}|${tail[2]}`);
  if (!row) continue;
  const b = row.solved ? "solved" : "unsolved";
  cells++;

  let n = 0, sawGate = false, first = null, fillsCell = 0, editsCell = 0;
  const rl = createInterface({ input: createReadStream(join(DIR, f)), crlfDelay: Infinity });
  for await (const line of rl) {
    let o; try { o = JSON.parse(line); } catch { continue; }
    if (o.type === "tool_execution_start") {
      agg[b][o.toolName] = (agg[b][o.toolName] ?? 0) + 1;
      first ??= o.toolName;
      if (o.toolName === "rust_gate") sawGate = true;
      if (o.toolName === "fill_fn") fillsCell++;
      if (o.toolName === "fill_fn" || o.toolName === "replace_fn") editsCell++;
      n++;
    } else if (o.type === "tool_execution_end" && o.isError) {
      errs[b][o.toolName] = (errs[b][o.toolName] ?? 0) + 1;
    }
  }
  perCell[b].push(n);
  const k3 = row.solved ? "solved"
    : editsCell === 0 ? "never wrote"
    : sawGate ? "wrote, tested, wrong"
    : "wrote, never tested";
  three[k3].push({ unit: row.unit, gate: sawGate, fills: agg[b].__lastFills ?? 0, n,
                   passed: row.attributed_passed, total: row.attributed_total, fillsCell });
  if (sawGate) gateUse[b]++;
  if (first) firstTool[b][first] = (firstTool[b][first] ?? 0) + 1;
}

const med = (a) => (a.length ? [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)] : 0);
const nS = perCell.solved.length, nU = perCell.unsolved.length;

console.log(`${MODEL}: ${cells} cells with transcripts (${nS} solved, ${nU} unsolved)\n`);
console.log(`| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |`);
console.log(`|---------------|--------------|-------|----------------|-------|-------------|---------------|`);
const tools = [...new Set([...Object.keys(agg.solved), ...Object.keys(agg.unsolved)])].sort();
for (const t of tools) {
  const s = agg.solved[t] ?? 0, u = agg.unsolved[t] ?? 0;
  const es = errs.solved[t] ?? 0, eu = errs.unsolved[t] ?? 0;
  console.log(
    `| ${t.padEnd(13)} | ${String(s).padStart(12)} | ${(s / (nS || 1)).toFixed(1).padStart(5)} | ` +
    `${String(u).padStart(14)} | ${(u / (nU || 1)).toFixed(1).padStart(5)} | ` +
    `${(s ? ((100 * es) / s).toFixed(0) + "%" : "-").padStart(11)} | ${(u ? ((100 * eu) / u).toFixed(0) + "%" : "-").padStart(13)} |`,
  );
}
console.log(`\ntool calls per cell — solved median ${med(perCell.solved)}, unsolved median ${med(perCell.unsolved)}`);
console.log(`reached rust_gate at all — solved ${gateUse.solved}/${nS}, unsolved ${gateUse.unsolved}/${nU}`);
console.log(`\nfirst tool called:`);
for (const b of ["solved", "unsolved"]) {
  const e = Object.entries(firstTool[b]).sort((x, y) => y[1] - x[1]);
  console.log(`  ${b.padEnd(9)} ${e.map(([t, n]) => `${t}:${n}`).join("  ") || "(none)"}`);
}
console.log(`\n--- the split that matters ---`);
for (const [k, v] of Object.entries(three)) {
  if (!v.length) continue;
  const g = v.filter((x) => x.gate).length;
  console.log(
    `  ${k.padEnd(22)} n=${String(v.length).padStart(3)}  reached rust_gate ${g}/${v.length} ` +
    `(${Math.round((100 * g) / v.length)}%)  median fill_fn ${med(v.map((x) => x.fillsCell))}`,
  );
}
const nv = three["wrote, never tested"];
console.log(`  >> ${nv.length} cell(s) wrote code and never ran the tests` +
  (nv.length ? `: ${[...new Set(nv.map((x) => x.unit))].slice(0, 8).join(", ")}` : ""));
console.log(`  >> ${three["never wrote"].length} cell(s) made no edit at all`);

console.log(`\ncells with ZERO tool calls: solved ${perCell.solved.filter((x) => !x).length}, unsolved ${perCell.unsolved.filter((x) => !x).length}`);
