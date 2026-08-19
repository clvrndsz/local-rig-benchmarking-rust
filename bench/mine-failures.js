#!/usr/bin/env node
/**
 * Mine recurring failure modes out of pi transcripts.
 *
 *   node mine-failures.js bench/results/**\/*.jsonl
 *
 * Every harness improvement this project has made came from the same manual
 * loop: read a transcript, name what went wrong, build against it. Variant
 * guessing became definition inlining; a truncated body became the balance
 * check; an invented contract became test surfacing; a give-up became the
 * driver. This automates the first half — the noticing — so the loop can run
 * faster than a person reading JSON.
 *
 * It deliberately reports *rates and costs*, not just counts: the question
 * worth answering is "what is burning the most attempts", because that is what
 * the next task or tool should target.
 */

import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const args = process.argv.slice(2);
const roots = args.filter((a) => !a.startsWith("--"));
if (!roots.length) {
  console.error("usage: mine-failures.js <dir-or-file> [...]");
  process.exit(2);
}

function collect(p, out = []) {
  let st;
  try {
    st = statSync(p);
  } catch {
    return out;
  }
  if (st.isDirectory()) {
    for (const e of readdirSync(p)) collect(join(p, e), out);
  } else if (p.endsWith(".jsonl")) {
    out.push(p);
  }
  return out;
}

const files = roots.flatMap((r) => collect(r));
if (!files.length) {
  console.error("no .jsonl transcripts found");
  process.exit(1);
}

// Each carries its payload under a different key: fill_fn `body`, replace_fn
// `code`, rust_write `content`. Miss one and its edits vanish from the counts.
const MUTATORS = new Set(["fill_fn", "replace_fn", "rust_write"]);

const findings = {
  sessions: 0,
  noMutation: [],        // session ended without changing anything
  repeatedBody: [],      // identical edit payload sent more than once
  stuckCode: [],         // same error code survived >= 3 consecutive fills
  toolErrors: new Map(), // tool -> count
  rejectedBodies: 0,     // balance check refused a write
  unknownName: new Map(),// name-not-found codes the model kept hitting
};

for (const file of files) {
  let lines;
  try {
    lines = readFileSync(file, "utf8").split("\n");
  } catch {
    continue;
  }

  const calls = new Map();
  const bodies = new Map();
  let mutations = 0;
  const codeRuns = [];

  for (const raw of lines) {
    const line = raw.trim();
    if (!line.startsWith("{")) continue;
    let v;
    try {
      v = JSON.parse(line);
    } catch {
      continue;
    }

    if (v.type === "tool_execution_start") {
      calls.set(v.toolCallId, v.toolName);
      if (MUTATORS.has(v.toolName)) {
        mutations++;
        const body = String(
          v.args?.body ?? v.args?.code ?? v.args?.content ?? "",
        ).replace(/\s+/g, " ").trim();
        if (body) bodies.set(body, (bodies.get(body) ?? 0) + 1);
      }
    }

    if (v.type === "tool_execution_end") {
      const name = calls.get(v.toolCallId) ?? v.toolName ?? "?";
      const text = v.result?.content?.map((c) => c.text).join("\n") ?? "";

      if (/^(Validation failed|Error:|No such|No function named|Missing required)/.test(text)) {
        findings.toolErrors.set(name, (findings.toolErrors.get(name) ?? 0) + 1);
      }
      if (/^Did not write/.test(text)) findings.rejectedBodies++;

      // Which error codes came back from this mutation's auto-check.
      const codes = [...text.matchAll(/error\[(E\d{4})\]/g)].map((m) => m[1]);
      if (name === "fill_fn" || name === "replace_fn") codeRuns.push(new Set(codes));
      for (const c of codes) {
        if (/no variant|no method named|no field|not found for this/.test(text)) {
          findings.unknownName.set(c, (findings.unknownName.get(c) ?? 0) + 1);
        }
      }
    }
  }

  findings.sessions++;
  const label = file.split("/").pop();

  if (mutations === 0) findings.noMutation.push(label);

  for (const [body, n] of bodies) {
    if (n >= 2) {
      findings.repeatedBody.push({ file: label, times: n, body: body.slice(0, 70) });
    }
  }

  // A code present in three or more consecutive fill results is not being
  // repaired — it is being retried.
  const streaks = new Map();
  for (const set of codeRuns) {
    for (const c of set) streaks.set(c, (streaks.get(c) ?? 0) + 1);
    for (const c of [...streaks.keys()]) if (!set.has(c)) streaks.delete(c);
    for (const [c, n] of streaks) {
      if (n === 3) findings.stuckCode.push({ file: label, code: c });
    }
  }
}

const line = (s) => console.log(s);
line(`transcripts: ${files.length}   sessions parsed: ${findings.sessions}\n`);

const rank = [];

if (findings.noMutation.length) {
  rank.push({
    cost: findings.noMutation.length,
    title: `${findings.noMutation.length} session(s) ended without changing a single file`,
    detail:
      "The model looked at the work and stopped. Whole sessions bought nothing — " +
      "the cheapest possible win is making these retry.",
    examples: findings.noMutation.slice(0, 4),
  });
}

if (findings.repeatedBody.length) {
  const worst = findings.repeatedBody.sort((a, b) => b.times - a.times).slice(0, 4);
  rank.push({
    cost: findings.repeatedBody.reduce((a, r) => a + r.times - 1, 0),
    title: `${findings.repeatedBody.length} case(s) of the same body sent more than once`,
    detail:
      "Identical text re-submitted after it already failed. The model is not " +
      "reading the diagnostic, or the diagnostic does not tell it what to change.",
    examples: worst.map((r) => `${r.file}: x${r.times}  ${r.body}`),
  });
}

if (findings.stuckCode.length) {
  const byCode = new Map();
  for (const s of findings.stuckCode) byCode.set(s.code, (byCode.get(s.code) ?? 0) + 1);
  rank.push({
    cost: findings.stuckCode.length * 3,
    title: `error codes that survived 3+ consecutive fills`,
    detail: "These are the codes the repair loop cannot shift. Prime targets for playbook content.",
    examples: [...byCode.entries()].map(([c, n]) => `${c} stuck in ${n} session(s)`),
  });
}

if (findings.unknownName.size) {
  rank.push({
    cost: [...findings.unknownName.values()].reduce((a, b) => a + b, 0),
    title: "name-not-found diagnostics",
    detail:
      "Should be near zero now that the gate inlines the declaration. If it is not, " +
      "the inlining is not reaching the cases that matter.",
    examples: [...findings.unknownName.entries()].map(([c, n]) => `${c} x${n}`),
  });
}

if (findings.rejectedBodies) {
  rank.push({
    cost: findings.rejectedBodies,
    title: `${findings.rejectedBodies} truncated body/bodies refused before writing`,
    detail: "The balance check earning its keep. Each one is a file that stayed intact.",
    examples: [],
  });
}

if (findings.toolErrors.size) {
  rank.push({
    cost: [...findings.toolErrors.values()].reduce((a, b) => a + b, 0),
    title: "tool call errors",
    detail: "Schema or argument mistakes — the sharpest discriminator between models.",
    examples: [...findings.toolErrors.entries()].map(([t, n]) => `${t} x${n}`),
  });
}

if (!rank.length) {
  line("No failure signatures found. Either the runs went unusually well, or the");
  line("transcripts predate the events this looks for.");
} else {
  line("ranked by attempts burned:\n");
  for (const r of rank.sort((a, b) => b.cost - a.cost)) {
    line(`  [${String(r.cost).padStart(3)}]  ${r.title}`);
    line(`         ${r.detail}`);
    for (const e of r.examples) line(`         - ${e}`);
    line("");
  }
}
