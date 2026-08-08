#!/usr/bin/env node
/**
 * One combined per-model report, appended to FINDINGS.md.
 *
 *   node bench/ladder-report.mjs --model qwen3:8b [--append]
 *
 * Runs on every model as its sweep lands, so the comparison is built up
 * mechanically rather than whenever someone remembers to look. The point is to
 * accumulate HUNCHES while the runs are still going, so that when tool work
 * starts there is a written record of what looked true early and whether it
 * survived the next three models.
 */
import { execFileSync } from "node:child_process";
import { readFileSync, readdirSync, appendFileSync, existsSync, writeFileSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const DIR = join(HERE, "results", "ladder");
const OUT = join(HERE, "FINDINGS.md");
const MODEL = process.argv[process.argv.indexOf("--model") + 1];
const APPEND = process.argv.includes("--append");
if (!MODEL || MODEL.startsWith("--")) { console.error("usage: --model <id> [--append]"); process.exit(2); }

const run = (script, args) => {
  try {
    return execFileSync("node", [join(HERE, script), ...args], { encoding: "utf8", maxBuffer: 32 * 1024 * 1024 });
  } catch (e) { return (e.stdout ?? "") + (e.stderr ?? "") || `(${script} failed)`; }
};

// Summary files only — the per-cell transcripts carry -insitu-/-cold- in the
// name. Which files contributed is recorded so a section can be traced back to
// the run that produced it: FINDINGS.md accumulates several sections per model
// (one when in-situ lands, another once cold has run) and they are otherwise
// distinguishable only by timestamp.
const SUMMARY = readdirSync(DIR).filter((f) => f.endsWith(".jsonl") && !f.includes("-insitu-") && !f.includes("-cold-"));
const srcFiles = [];
const rows = SUMMARY.flatMap((f) => {
  const rs = readFileSync(join(DIR, f), "utf8").split("\n").filter(Boolean).map(JSON.parse)
    .filter((r) => r.model === MODEL && r.valid !== false);
  if (rs.length) srcFiles.push(f);
  return rs;
});

if (!rows.length) { console.error(`no valid rows for ${MODEL}`); process.exit(1); }

const med = (a) => (a.length ? [...a].sort((x, y) => x - y)[Math.floor(a.length / 2)] : 0);
const modes = [...new Set(rows.map((r) => r.mode))];
let scores = `| tier | ${modes.map((m) => m.padEnd(10)).join(" | ")} |\n`;
scores += `|------|${modes.map(() => "-".repeat(12)).join("|")}|\n`;
for (const t of [1, 2, 3, 4, 5]) {
  const cells = modes.map((m) => {
    const rs = rows.filter((r) => r.tier === t && r.mode === m);
    return (rs.length ? `${rs.filter((r) => r.solved).length}/${rs.length}` : "-").padEnd(10);
  });
  if (cells.every((c) => c.trim() === "-")) continue;
  scores += `| T${t}   | ${cells.join(" | ")} |\n`;
}
scores += `| all  | ${modes.map((m) => {
  const rs = rows.filter((r) => r.mode === m);
  return `${rs.filter((r) => r.solved).length}/${rs.length}`.padEnd(10);
}).join(" | ")} |\n`;

// H3 in FINDINGS.md: reference body size looked like a better predictor of
// success than the tier I assigned. Computed for every model automatically so
// the hunch is tested rather than remembered. Body size = lines the gut patch
// removed.
//
// SPLIT BY MODE, exactly like the tier table above. Pooling them is not a
// presentation choice, it breaks the hunch: all 11 cold twins sit in the two
// bands BELOW H3's 17-line cliff (9 in 0-6, 2 in 7-16) and there is not one
// cold twin at 17+. A pooled table therefore almost doubles the low bands with
// a different task presentation while leaving the high bands pure in-situ, and
// the resulting gradient is part size effect and part mode effect — the same
// confound that already has H6 suspended.
const units = readUnits(join(HERE, "units.toml"));
const sizeOf = new Map(units.map((u) => [u.name,
  readFileSync(join(HERE, "..", u.patch), "utf8").split("\n")
    .filter((l) => l.startsWith("-") && !l.startsWith("---")).length]));
let bysize = `| ref body lines | ${modes.map((m) => m.padEnd(10)).join(" | ")} | units |\n`;
bysize += `|---|${modes.map(() => "---").join("|")}|---|\n`;
for (const [lo, hi, label] of [[0,6,"0-6"],[7,16,"7-16"],[17,30,"17-30"],[31,1e9,"31+"]]) {
  const all = rows.filter((r) => { const n = sizeOf.get(r.unit); return n >= lo && n <= hi; });
  if (!all.length) continue;
  const cells = modes.map((m) => {
    const rs = all.filter((r) => r.mode === m);
    const s = rs.filter((r) => r.solved).length;
    return (rs.length ? `${s}/${rs.length} (${Math.round((100 * s) / rs.length)}%)` : "-").padEnd(10);
  });
  bysize += `| ${label} | ${cells.join(" | ")} | ${new Set(all.map((r) => r.unit)).size} |\n`;
}

// Per-mode cell counts in the heading, and a warning when a mode is still
// running. The watcher fires when the IN-SITU log completes, and the cold run
// starts seconds later — so the first section for a model routinely catches a
// handful of cold rows and renders them as a finished column. Measured: the
// qwen3-coder:30b section landed reading "cold 3/3 (100%)" off three cells.
// The later cold-triggered section supersedes it, but until then the number is
// there to be misread. Nothing is dropped; it is labelled.
const EXPECTED = { insitu: units.length, cold: 11 };
const modeCounts = modes
  .map((m) => `${m} ${rows.filter((r) => r.mode === m).length}`)
  .join(", ");
const incomplete = modes.filter(
  (m) => new Set(rows.filter((r) => r.mode === m).map((r) => r.unit)).size < (EXPECTED[m] ?? 0),
);
const partial = incomplete.length
  ? `\n\n> **Still running: ${incomplete.join(", ")}.** That column covers only the ` +
    `units finished so far and will be superseded by a later section. Do not read it as a result.`
  : "";

const section = `
## ${MODEL} — ${new Date().toISOString().slice(0, 16).replace("T", " ")} UTC — ${modes.join("+")}

${rows.length} valid cells — ${modeCounts}. Median ${med(rows.map((r) => r.turns))} turns, ${med(rows.map((r) => r.wall_seconds))}s per cell. Collateral damage: ${rows.reduce((s, r) => s + (r.collateral_broken ?? 0), 0)} tests.
Source: ${srcFiles.join(", ")}${partial}

### Solved by tier

${scores}
### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

${bysize}
### Tool usage

\`\`\`
${run("ladder-tools.mjs", ["--model", MODEL]).trim()}
\`\`\`

### Terminal state of unsolved cells

\`\`\`
${run("ladder-giveup.mjs", ["--model", MODEL]).trim()}
\`\`\`

### Failure taxonomy

\`\`\`
${run("ladder-failures.mjs", ["--model", MODEL]).trim()}
\`\`\`

`;

if (!existsSync(OUT)) {
  writeFileSync(OUT, `# Ladder findings — running log

Appended automatically as each model's sweep lands
(\`bench/ladder-report.mjs --model X --append\`).

**These are hunches, not conclusions.** Anything here rests on one model until
it appears for a second. The purpose is to have a written record of what looked
true early, so that when tool work starts we can check whether the early read
survived — rather than reconstructing it from memory afterwards.

Scoring is by attributed tests (fail gutted, pass at \`answers\`), so do-nothing
is 0/N by construction. \`collateral\` counts tests that were green and are not.
`);
}
if (APPEND) { appendFileSync(OUT, section); console.log(`appended ${MODEL} -> ${OUT}`); }
else console.log(section);
