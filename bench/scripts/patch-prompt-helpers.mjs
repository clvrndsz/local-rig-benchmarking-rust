import { readFileSync, writeFileSync } from "node:fs";

// 1. The prompt: state the budget shape and the capability as FACTS.
const P = new URL("../prompt-unit-insitu.md", import.meta.url).pathname;
let p = readFileSync(P, "utf8");

const a1 = `**You have {{BUDGET}} \`fill_fn\` attempts on this function.** Each one runs
\`cargo check\` and hands back the diagnostics — that compiler round-trip is the
loop, and {{BUDGET}} of them is plenty if you spend the first one well. Read the
contract before you spend any of them.`;
if (!p.includes(a1)) { console.error("prompt anchor 1 missing"); process.exit(1); }
p = p.replace(a1, () => `**You have {{BUDGET}} \`fill_fn\` attempts on this function.** Each one runs
\`cargo check\` and hands back the diagnostics — that compiler round-trip is the
loop, and {{BUDGET}} of them is plenty if you spend the first one well. Read the
contract before you spend any of them.

That budget is counted **per function, not per cell**. Any helper function you
add gets its own {{BUDGET}} attempts and its own compiler round-trips, up to
{{CELL_BUDGET}} edits in total here.`);

const a2 = `2. Call \`fill_fn\` with the file \`{{FILE}}\`, the function \`{{FN}}\`, and the body.
   Supply only the statements that go inside the braces — no signature, no
   outer braces.`;
if (!p.includes(a2)) { console.error("prompt anchor 2 missing"); process.exit(1); }
p = p.replace(a2, () => `2. Call \`fill_fn\` with the file \`{{FILE}}\`, the function \`{{FN}}\`, and the body.
   Supply only the statements that go inside the braces — no signature, no
   outer braces.
   \`fill_fn\` also takes an optional \`helpers\` array: complete functions,
   each starting at \`fn\` and including its braces. They are written beside
   \`{{FN}}\` at the same scope — inside its \`impl\` if it has one — and are
   checked in the same round-trip.`);

writeFileSync(P, p);

// 2. The schema: describe what it DOES, not what to do with it.
const F = process.env.PI_FILL_TS
  ?? `${process.env.HOME}/.pi/agent/extensions/rust-fill.ts`;
let s = readFileSync(F, "utf8");
const a3 = `            "Optional complete helper functions to add next to this one, each " +
            "starting at \`fn\` and including its braces. Use them to keep the " +`;
if (!s.includes(a3)) { console.error("schema anchor missing — check by hand"); process.exit(1); }
const rest = s.slice(s.indexOf(a3) + a3.length);
const tail = rest.slice(0, rest.indexOf("})"));
s = s.replace(a3 + tail, () => `            "Optional complete helper functions to add next to this one, each " +
            "starting at \`fn\` and including its braces. They are written at the " +
            "same scope as the target — inside its \`impl\` if it has one — and " +
            "checked in the same round-trip. The edit budget is counted per " +
            "function, so each helper carries its own.",
        `);

writeFileSync(F, s);
console.log("prompt and schema updated: capability and budget stated as facts");
