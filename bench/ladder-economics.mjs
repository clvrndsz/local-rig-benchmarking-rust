#!/usr/bin/env node
/**
 * Where does a cell's output budget actually go: reasoning, or attempts?
 *
 *   node bench/ladder-economics.mjs
 *
 * A wall-clock budget silently grades these two very differently. A model that
 * spends 80% of its tokens thinking and 20% acting gets fewer attempts per
 * second than one that acts immediately, so "score in 300 seconds" is partly a
 * measure of verbosity. This separates the two so the budget can be set on
 * something fairer than time.
 */
import { readFileSync, readdirSync, createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIR = join(HERE, "results", "ladder");
const UNITS = readUnits(join(HERE, "units.toml")).map((u) => u.name);
const RES = readdirSync(DIR).filter((f) => f.endsWith(".jsonl") && !f.includes("-insitu-") && !f.includes("-cold-"));
const STAMPS = new Set(RES.map((f) => f.split("-")[0]));
const rows = RES.flatMap((f) => readFileSync(join(DIR, f), "utf8").split("\n").filter(Boolean).map(JSON.parse))
  .filter((r) => r.valid !== false);

const per = {};
for (const f of readdirSync(DIR)) {
  if (!/-r\d+\.jsonl$/.test(f) || !STAMPS.has(f.split("-")[0])) continue;
  const t = f.match(/-(insitu|cold)-r(\d+)\.jsonl$/);
  if (!t) continue;
  const unit = UNITS.find((u) => f.includes(`-${u}-${t[1]}-r${t[2]}.jsonl`));
  if (!unit) continue;
  const row = rows.find((r) => r.unit === unit && r.mode === t[1] && r.rep === Number(t[2]) &&
    f.includes(`-${r.model.replace(/[^A-Za-z0-9._-]+/g, "-")}-`));
  if (!row) continue;

  let outTok = 0, thinkChars = 0, textChars = 0, argChars = 0, msgs = 0, edits = 0, calls = 0;
  const rl = createInterface({ input: createReadStream(join(DIR, f)), crlfDelay: Infinity });
  for await (const line of rl) {
    let o; try { o = JSON.parse(line); } catch { continue; }
    if (o.type === "tool_execution_start") {
      calls++;
      if (o.toolName === "fill_fn" || o.toolName === "replace_fn") edits++;
      argChars += JSON.stringify(o.args ?? {}).length;
    } else if (o.type === "message_end" && o.message?.role === "assistant") {
      msgs++;
      outTok += o.message.usage?.output ?? 0;
      for (const c of o.message.content ?? []) {
        if (c.type === "thinking") thinkChars += (c.thinking ?? c.text ?? "").length;
        else if (c.type === "text") textChars += (c.text ?? "").length;
      }
    }
  }
  (per[row.model] ??= []).push({ solved: row.solved, outTok, thinkChars, textChars, argChars, msgs, edits, calls, wall: row.wall_seconds });
}

const sum = (a, k) => a.reduce((s, x) => s + x[k], 0);
const med = (a) => (a.length ? [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)] : 0);

console.log(`| model | cells | out tok/cell | % chars reasoning | tok per tool call | tok per EDIT | edits/cell | tok/sec |`);
console.log(`|---|---|---|---|---|---|---|---|`);
for (const [m, a] of Object.entries(per)) {
  const think = sum(a, "thinkChars"), text = sum(a, "textChars"), args = sum(a, "argChars");
  const tok = sum(a, "outTok"), calls = sum(a, "calls"), edits = sum(a, "edits"), wall = sum(a, "wall");
  console.log(
    `| ${m} | ${a.length} | ${Math.round(tok / a.length)} | ` +
    `${Math.round((100 * think) / (think + text + args || 1))}% | ` +
    `${calls ? Math.round(tok / calls) : "-"} | ${edits ? Math.round(tok / edits) : "-"} | ` +
    `${(edits / a.length).toFixed(1)} | ${(tok / (wall || 1)).toFixed(1)} |`,
  );
}

console.log(`\nsolved vs unsolved, per cell:`);
for (const [m, a] of Object.entries(per)) {
  for (const b of [true, false]) {
    const s = a.filter((x) => x.solved === b);
    if (!s.length) continue;
    console.log(`  ${m.padEnd(16)} ${(b ? "solved" : "unsolved").padEnd(9)} ` +
      `median out tok ${String(med(s.map((x) => x.outTok))).padStart(5)}   ` +
      `median edits ${med(s.map((x) => x.edits))}   ` +
      `median reasoning chars ${med(s.map((x) => x.thinkChars))}`);
  }
}
