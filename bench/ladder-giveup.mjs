#!/usr/bin/env node
/**
 * Why did a cell stop? Terminal state of every unsolved cell.
 *
 *   node bench/ladder-giveup.mjs [--model gemma4:12b] [--show 3]
 *
 * Retroactive: reads the saved transcripts, so it covers runs that finished
 * before this existed.
 *
 * The reason this is worth its own tool: "gave up / never started" was 94% of
 * gemma4's failures, and it turned out to be at least three different things —
 * a wall-clock kill mid-exploration, a `length` stop where reasoning blew the
 * 8192-token output cap inside one message, and a `stop` where the model
 * emitted a thought, called no tool, and ended its turn. Those need three
 * different fixes and only one of them is a tool change.
 *
 * gemma4 writes `thinking` blocks rather than `text`, which is why an earlier
 * pass reported "no final message": it was looking for the wrong content type.
 * The give-up explanation was in the transcripts the whole time.
 */
import { readFileSync, readdirSync, createReadStream } from "node:fs";
import { createInterface } from "node:readline";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIR = join(HERE, "results", "ladder");
const argv = process.argv.slice(2);
const MODEL = argv.includes("--model") ? argv[argv.indexOf("--model") + 1] : null;
const SHOW = argv.includes("--show") ? Number(argv[argv.indexOf("--show") + 1]) : 0;

const UNITS = readUnits(join(HERE, "units.toml")).map((u) => u.name);
const RESULT_FILES = readdirSync(DIR).filter((f) => f.endsWith(".jsonl") && !f.includes("-insitu-") && !f.includes("-cold-"));
const STAMPS = new Set(RESULT_FILES.map((f) => f.split("-")[0]));
const rows = RESULT_FILES
  .flatMap((f) => readFileSync(join(DIR, f), "utf8").split("\n").filter(Boolean).map(JSON.parse))
  .filter((r) => r.valid !== false && (!MODEL || r.model === MODEL));
const outcome = new Map(rows.map((r) => [`${r.model}|${r.unit}|${r.mode}|${r.rep}`, r]));

const buckets = {};
const samples = [];

for (const f of readdirSync(DIR)) {
  if (!/-r\d+\.jsonl$/.test(f) || !STAMPS.has(f.split("-")[0])) continue;
  const t = f.match(/-(insitu|cold)-r(\d+)\.jsonl$/);
  if (!t) continue;
  const unit = UNITS.find((u) => f.includes(`-${u}-${t[1]}-r${t[2]}.jsonl`));
  if (!unit) continue;
  const row = [...outcome.values()].find(
    (r) => r.unit === unit && r.mode === t[1] && r.rep === Number(t[2]) &&
           f.includes(`-${r.model.replace(/[^A-Za-z0-9._-]+/g, "-")}-`),
  );
  if (!row || row.solved) continue;

  let lastStop = null, lastThought = "", lengthStops = 0, lastTool = null, edits = 0, turns = 0;
  const rl = createInterface({ input: createReadStream(join(DIR, f)), crlfDelay: Infinity });
  for await (const line of rl) {
    let o; try { o = JSON.parse(line); } catch { continue; }
    if (o.type === "tool_execution_start") {
      lastTool = o.toolName;
      if (o.toolName === "fill_fn" || o.toolName === "replace_fn") edits++;
    } else if (o.type === "message_end" && o.message?.role === "assistant") {
      turns++;
      lastStop = o.message.stopReason;
      if (lastStop === "length") lengthStops++;
      const c = o.message.content ?? [];
      const th = c.filter((x) => x.type === "thinking").map((x) => x.thinking ?? x.text ?? "").join("\n");
      const tx = c.filter((x) => x.type === "text").map((x) => x.text).join("\n");
      if ((th || tx).trim()) lastThought = (tx || th).trim();
    }
  }

  // The terminal state, named by what actually ended the session.
  const why =
    row.stop === "timeout" ? (edits ? "wall clock (had edited)" : "wall clock (still exploring)")
    : row.stop === "wedged" ? "wedged (no output)"
    // New stop reasons. Without these they fall into "other", and the two
    // deliberate halts would read as unexplained failures.
    // `budget` is the flat per-cell counter used up to and including this
    // sweep. `budget-fn` and `budget-cell` come from ladder-next.mjs, which
    // splits it: thrashing ONE function and spreading thin across MANY want
    // opposite fixes and must not share a label. Kept side by side so the
    // existing corpus keeps classifying.
    : row.stop === "budget" ? "spent all 5 edit attempts"
    : row.stop === "budget-fn" ? "spent every attempt on a single function"
    : row.stop === "budget-cell" ? "spent the cell's whole edit budget"
    : row.stop === "no-progress" ? "halted — compiler said the same thing 4x"
    : lastStop === "length" ? "output cap hit mid-message"
    : lastStop === "stop" && !edits ? "stopped in thought, no edit"
    : lastStop === "stop" ? "declared done, tests still red"
    : `other (${lastStop})`;

  (buckets[`${row.model}|${why}`] ??= []).push({ unit, lengthStops, turns, lastTool });
  if (SHOW && lastThought) samples.push({ model: row.model, unit, why, turns, text: lastThought.slice(-500) });
}

console.log(`terminal state of unsolved cells${MODEL ? ` — ${MODEL}` : ""}\n`);
const models = [...new Set(Object.keys(buckets).map((k) => k.split("|")[0]))];
for (const m of models) {
  const mine = Object.entries(buckets).filter(([k]) => k.startsWith(m + "|"));
  const tot = mine.reduce((s, [, v]) => s + v.length, 0);
  console.log(`${m} — ${tot} unsolved`);
  for (const [k, v] of mine.sort((a, b) => b[1].length - a[1].length)) {
    console.log(`  ${String(v.length).padStart(3)} (${String(Math.round((100 * v.length) / tot)).padStart(3)}%)  ${k.split("|")[1]}`);
  }
  const lens = mine.reduce((s, [, v]) => s + v.reduce((a, x) => a + x.lengthStops, 0), 0);
  if (lens) console.log(`       (${lens} message(s) across these cells hit the output cap)`);
  console.log();
}

for (const s of samples.slice(0, SHOW)) {
  console.log(`\n--- ${s.model} / ${s.unit} / ${s.why} / ${s.turns} turns ---\n${s.text}`);
}
