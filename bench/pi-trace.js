#!/usr/bin/env node
/**
 * Read a pi `--mode json` transcript and print what actually happened.
 *
 * kata-bench parses the same stream for scoring, but only after a run ends.
 * This exists to watch a run in progress: `node pi-trace.js transcript.jsonl`
 * is safe to call repeatedly against a file still being appended to.
 *
 * Prints one line per tool call with its arguments abbreviated, the result
 * status, and a summary. `--full` shows complete tool results; `--think` also
 * shows reasoning text, which is where a stuck model reveals itself.
 */

import { readFileSync } from "node:fs";

const args = process.argv.slice(2);
const full = args.includes("--full");
const think = args.includes("--think");
const path = args.find((a) => !a.startsWith("--"));
if (!path) {
  console.error("usage: pi-trace.js <transcript.jsonl> [--full] [--think]");
  process.exit(2);
}

const clip = (s, n) => {
  const t = String(s ?? "").replace(/\s+/g, " ").trim();
  return t.length > n ? `${t.slice(0, n)}…` : t;
};

const events = readFileSync(path, "utf8")
  .split("\n")
  .filter((l) => l.trim().startsWith("{"))
  .flatMap((l) => {
    try {
      return [JSON.parse(l)];
    } catch {
      return []; // a partial trailing line while the run is still writing
    }
  });

const calls = new Map(); // toolCallId -> name
const counts = new Map();
let turns = 0;
let thinkChars = 0;
let errors = 0;
let usage = null;

for (const raw of events) {
  // Streaming model output arrives wrapped: the interesting `type` is one
  // level down, on `assistantMessageEvent`. Tool and turn events are top-level.
  const e = raw.type === "message_update" ? raw.assistantMessageEvent ?? raw : raw;
  if (e?.partial?.usage) usage = e.partial.usage;

  switch (e.type) {
    case "turn_start":
      turns++;
      console.log(`\n── turn ${turns} ──`);
      break;

    case "thinking_delta":
      thinkChars += (e.delta ?? e.text ?? "").length;
      break;

    case "text_delta":
      if (think && e.delta) process.stdout.write(e.delta);
      break;

    case "text":
      if (e.text?.trim()) console.log(`  say: ${clip(e.text, full ? 4000 : 200)}`);
      break;

    case "tool_execution_start": {
      calls.set(e.toolCallId, e.toolName);
      counts.set(e.toolName, (counts.get(e.toolName) ?? 0) + 1);
      const a = e.args ?? {};
      const shown = Object.entries(a)
        .map(([k, v]) => `${k}=${clip(v, k === "body" || k === "content" ? 120 : 60)}`)
        .join(" ");
      console.log(`  → ${e.toolName} ${shown}`);
      break;
    }

    case "tool_execution_end": {
      const name = calls.get(e.toolCallId) ?? "?";
      const out = e.result?.content?.map((c) => c.text).join("\n") ?? e.error ?? "";
      const failed = e.isError === true || /^(No such|Missing required|No function named)/.test(out);
      if (failed) errors++;
      console.log(`  ← ${name}${failed ? " ERROR" : ""}: ${clip(out, full ? 8000 : 300)}`);
      break;
    }
  }

  if (think && e.type === "thinking" && e.text?.trim()) {
    console.log(`  ...${clip(e.text, 300)}`);
  }
}

const tools = [...counts.entries()].map(([k, v]) => `${k}×${v}`).join(" ");
const tokens = usage ? ` | ${usage.input} in / ${usage.output} out` : "";
console.log(
  `\n== ${events.length} events | ${turns} turns | ${tools || "no tool calls"} | ` +
    `${errors} tool errors | ${Math.round(thinkChars / 1000)}k chars reasoning${tokens}`,
);
