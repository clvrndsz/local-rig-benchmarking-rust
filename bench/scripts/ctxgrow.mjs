import { readFileSync, existsSync, readdirSync } from "node:fs";
// $J holds the manifest this reads. It was an ephemeral Claude job dir when
// this was written; point it wherever the manifest lives now.
const J = (process.env.J ?? new URL(".", import.meta.url).pathname).replace(/\/?$/, "/");
const R = new URL("../results/retry/", import.meta.url).pathname;
const rows = readFileSync(J + "prefix-control/manifest-pre-contract-fix.tsv", "utf8")
  .split("\n").slice(1).filter(Boolean)
  .map((l) => { const [model, config, unit, rep, path] = l.split("\t"); return { model, config, unit, path }; })
  .filter((r) => r.path && existsSync(r.path));

const stats = {};
for (const r of rows) {
  const base = r.path.replace(/.*\//, "").replace(/\.json$/, "");
  const ts = readdirSync(R).filter((f) => f.startsWith(base + "-a") && f.endsWith(".jsonl")).sort();
  ts.forEach((f, ai) => {
    let first = null, last = 0, turns = 0;
    for (const l of readFileSync(R + f, "utf8").split("\n")) {
      if (!l) continue; let o; try { o = JSON.parse(l); } catch { continue; }
      if (o.type !== "message_end" || o.message?.role !== "assistant") continue;
      const inp = o.message.usage?.input;
      if (typeof inp !== "number") continue;
      if (first === null) first = inp;
      last = Math.max(last, inp); turns++;
    }
    if (first === null) return;
    const k = r.config;
    (stats[k] ??= []).push({ attempt: ai + 1, first, last, turns, grow: last - first });
  });
}
for (const [cfg, a] of Object.entries(stats)) {
  const q = (arr, p) => { const s = [...arr].sort((x, y) => x - y); return s[Math.floor(s.length * p)]; };
  const peaks = a.map((x) => x.last), firsts = a.map((x) => x.first), grows = a.map((x) => x.grow);
  console.log(`\n${cfg}  (${a.length} sessions)`);
  console.log(`  input at FIRST turn : median ${q(firsts,.5)}  p90 ${q(firsts,.9)}  max ${Math.max(...firsts)}`);
  console.log(`  input at PEAK turn  : median ${q(peaks,.5)}  p90 ${q(peaks,.9)}  max ${Math.max(...peaks)}`);
  console.log(`  growth within session: median ${q(grows,.5)}  p90 ${q(grows,.9)}  max ${Math.max(...grows)}`);
  console.log(`  sessions over 32768 : ${peaks.filter((p) => p >= 32768).length}`);
}
