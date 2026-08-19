#!/usr/bin/env node
/**
 * Generate the single-function ladder: one gutted function per unit, plus the
 * set of tests that function is responsible for.
 *
 *   node bench/build-units.mjs --locate    # find every target, change nothing
 *   node bench/build-units.mjs             # generate patches + units.toml
 *
 * Why a generator rather than hand-written baselines: the attributed test set
 * is the entire point of the ladder, and it has to be *computed* — a hand-picked
 * list would encode the same guesswork the crate-level metric encoded. Here it
 * is measured twice (gutted, then pristine) and the difference is the answer.
 *
 * Everything starts from each crate's `answers` tag, which is the pristine
 * upstream/solved state. That matters: the kata baseline commits carry Clive's
 * TODO teaching blocks ("call .next() once and throw the result away"), which
 * would turn tier 1 and 2 into transcription. Working from `answers` means the
 * model gets the crate's own doc comments and nothing else.
 *
 * The invariant every unit must satisfy, asserted here and not assumed:
 *   1. with the patch applied, the crate still COMPILES (one todo!(), no cascade)
 *   2. exactly the attributed tests fail, and nothing else does
 * A unit that cannot meet both is rejected, loudly, rather than recorded.
 */

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import { runTests } from "./test-names.mjs";
import { REF, FILL_TS } from "./paths.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, "..");
const KATAS = REF;   // the reference tree; every unit is generated from `answers`
const PATCH_DIR = join(HERE, "units");

// ---------------------------------------------------------------------------
// Lift the real span-finding code out of rust-fill.ts rather than reimplementing
// it. adversarial-test.js established this pattern for exactly one reason: a
// hand-copied literal state machine goes stale silently, and these functions are
// the ones that decide where a function body begins and ends.
// ---------------------------------------------------------------------------
const js = execFileSync("npx", ["--yes", "esbuild", FILL_TS, "--format=esm"], {
  encoding: "utf8",
  stdio: ["ignore", "pipe", "ignore"],
  maxBuffer: 32 * 1024 * 1024,
});
const lift = (re, what) => {
  const m = js.match(re);
  if (!m) throw new Error(`could not lift ${what} from rust-fill.ts`);
  return m[0];
};
const SRC = [
  lift(/^const FN_DECL_SOURCE = .*$/m, "FN_DECL_SOURCE"),
  lift(/^const FN_DECL_RE = .*$/m, "FN_DECL_RE"),
  lift(/^const BLOCK_RE = .*$/m, "BLOCK_RE"),
  lift(/function maskLiterals[\s\S]*?\n}/, "maskLiterals"),
  lift(/function matchingBrace[\s\S]*?\n}/, "matchingBrace"),
  lift(/function headerTerminator[\s\S]*?\n}/, "headerTerminator"),
  lift(/function enclosingBlocks[\s\S]*?\n}/, "enclosingBlocks"),
  lift(/function attrBlockAbove[\s\S]*?\n}/, "attrBlockAbove"),
  lift(/function findFnItems[\s\S]*?\n}/, "findFnItems"),
].join("\n");
const { findFnItems } = await import(
  "data:text/javascript," + encodeURIComponent(SRC + "\nexport { findFnItems };")
);

// ---------------------------------------------------------------------------
// The ladder.
// ---------------------------------------------------------------------------
const U = (name, tier, cat, crate, file, fn, opts = {}) => ({
  name, tier, cat, crate, file, fn,
  enclosing: opts.enclosing ?? null,
  cold: opts.cold !== false,
  contaminated: opts.contaminated === true,
  note: opts.note ?? "",
});

const UNITS = [
  // T1 — one std call, no carried state, no error path.
  U("iterkata-second-line",   1, ["ALG"], "iterkata", "src/ex01_pull.rs", "second_line",
    { note: "two .next() calls" }),
  U("iterkata-first-two-chars", 1, ["OWN"], "iterkata", "src/ex01_pull.rs", "first_two_chars",
    { note: "chars, not bytes" }),
  U("iterkata-sum-of-evens",  1, ["API"], "iterkata", "src/ex03_chain.rs", "sum_of_evens",
    { note: "the &&item wall on filter" }),

  // T2 — 2-4 chained operations with exactly one known gotcha.
  U("iterkata-numbered",      2, ["API"], "iterkata", "src/ex02_drive.rs", "numbered",
    { note: "enumerate counts from zero, output is 1-based" }),
  U("iterkata-longest-word",  2, ["OWN"], "iterkata", "src/ex03_chain.rs", "longest_word",
    { note: "returns a borrow of the input" }),
  U("textwrap-dedent",        2, ["OWN"], "textwrap", "src/indentation.rs", "dedent",
    { contaminated: true, note: "&str vs String" }),
  U("iterkata-parse-all",     2, ["CONTRACT"], "iterkata", "src/ex05_result.rs", "parse_all",
    { note: "collect-Result flip; FIRST error wins and later lines are never parsed" }),

  // T3 — boundary/error semantics the tests pin exactly.
  U("iterkata-count-pulls",   3, ["STATE"], "iterkata", "src/ex04_laziness.rs", "count_pulls",
    { note: "laziness, proved by counting pulls: take(2) must move exactly two elements" }),
  U("hex-val",                3, ["CONTRACT"], "hex", "src/lib.rs", "val",
    { contaminated: true, note: "exact FromHexError payloads, guard ordering" }),
  U("semver-numeric-identifier", 3, ["CONTRACT"], "semver", "src/parse.rs", "numeric_identifier",
    { contaminated: true, note: "leading-zero rule" }),
  U("ordered-float-notnan-new", 3, ["LAW"], "ordered-float", "src/lib.rs", "new",
    { enclosing: "impl<T: FloatCore> NotNan", contaminated: true, note: "std total_cmp fails these tests on purpose" }),

  // T4 — mutable state carried across calls, or backtracking.
  U("iterkata-countdown-next", 4, ["STATE"], "iterkata", "src/ex06_countdown.rs", "next",
    { enclosing: "Countdown", note: "first hand-written Iterator" }),
  U("iterkata-bigrams-next",  4, ["STATE", "OWN"], "iterkata", "src/ex07_bigrams_struct.rs", "next",
    { enclosing: "Bigrams", note: "borrowing iterator, one char of lookback" }),
  U("heck-transform",         4, ["ALG"], "heck", "src/lib.rs", "transform",
    { cold: false, contaminated: true, note: "state-machine boss; 128 tests hang off it" }),
  U("glob-matches-from",      4, ["ALG"], "glob", "src/lib.rs", "matches_from",
    { cold: false, contaminated: true, note: "** backtracking" }),

  // T5 — correctness depends on an invariant held by other code or by types.
  U("arena-remove",           5, ["LAW"], "arena", "src/lib.rs", "remove",
    { note: "generational invariant; insert/get left visible to be inferred from" }),
  U("arena-get-mut",          5, ["LAW"], "arena", "src/lib.rs", "get_mut",
    { note: "same invariant, read side" }),
  U("iterkata-dedup-count-next", 5, ["API", "LAW"], "iterkata", "src/ex08_adapter.rs", "next",
    { enclosing: "DedupCount", note: "generic adapter over any Iterator" }),
  U("rctree-append",          5, ["OWN"], "rctree", "src/lib.rs", "append",
    { cold: false, contaminated: true, note: "Rc/Weak/RefCell borrow-scope surgery" }),
  U("iterkata-windows-mut-next", 5, ["OWN", "LAW"], "iterkata", "src/ex10_lending.rs", "next",
    { enclosing: "WindowsMut", note: "GAT lending iterator" }),
];

// ---------------------------------------------------------------------------
const git = (dir, ...args) =>
  execFileSync("git", ["-C", dir, ...args], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });

/** Locate the one function this unit targets, or explain why we cannot. */
function locate(unit) {
  const dir = join(KATAS, unit.crate);
  const abs = join(dir, unit.file);
  if (!existsSync(abs)) return { err: `no such file: ${unit.file}` };
  const src = readFileSync(abs, "utf8");
  let items = findFnItems(src, unit.fn).filter((i) => src[i.headerEnd] === "{");
  if (unit.enclosing) {
    items = items.filter((i) => i.enclosing.includes(unit.enclosing));
  }
  // A #[test] fn is never the target; the tests are the oracle.
  items = items.filter((i) => !i.attrs.some((a) => a.startsWith("#[test")));
  // `-> impl Trait` cannot be gutted: the opaque type is inferred from the
  // return expression, and `todo!()` has type `!`, which is not an Iterator
  // (E0277). Nothing to do about it — the unit has to target a function with a
  // nameable return type instead.
  for (const i of items) {
    if (/->\s*impl\s/.test(i.signature)) {
      return { err: `returns \`impl Trait\`, which cannot be gutted with todo!()` };
    }
  }
  if (items.length === 0) return { err: `no match for fn ${unit.fn}` };
  if (items.length > 1) {
    return { err: `ambiguous (${items.length}): ` + items.map((i) => `${i.enclosing || "<free>"}@${i.line}`).join(", ") };
  }
  return { dir, abs, src, item: items[0] };
}

/**
 * Replace the body with todo!(), preserving signature, attrs and doc block.
 *
 * Two details that are not cosmetic:
 *
 * **Line count is preserved.** Doctests are named by line number
 * (`src/lib.rs - decode (line 255)`), so shortening a body renames every
 * doctest below it. Attribution then reads those as "tests that fail while
 * gutted but did not exist at answers" and throws the unit away. Measured on
 * `hex`, which lost 3 units of attribution to exactly this.
 *
 * **`#[allow(unused_variables)]` goes in.** `todo!()` uses none of the
 * parameters, and a crate that denies warnings — ordered-float does — then
 * fails to compile for a reason that has nothing to do with the exercise. The
 * kata sources already carry this attribute on their own stubs for the same
 * reason, so this matches the curriculum rather than inventing a convention.
 */
function gut(src, item) {
  const lineStart = src.lastIndexOf("\n", item.start) + 1;
  const indent = src.slice(lineStart, item.start).match(/^[ \t]*/)[0];
  const allow = `${indent}#[allow(unused_variables, unused_mut)]\n`;
  const head = src.slice(0, lineStart) + allow + src.slice(lineStart, item.headerEnd + 1);
  const tail = src.slice(item.close);
  const before = src.split("\n").length;
  let body = `\n${indent}    todo!()\n${indent}`;
  let out = head + body + tail;
  // Pad inside the body until the file is the length it started at.
  const short = before - out.split("\n").length;
  if (short > 0) {
    body = `\n${indent}    todo!()\n` + "\n".repeat(short) + indent;
    out = head + body + tail;
  }
  return out;
}

const testResults = runTests;

function compiles(dir) {
  try {
    execFileSync("cargo", ["check", "--all-targets"], {
      cwd: dir, stdio: "ignore", timeout: 600_000,
    });
    return true;
  } catch { return false; }
}

// ---------------------------------------------------------------------------
const LOCATE_ONLY = process.argv.includes("--locate");

console.log(`${UNITS.length} units\n`);
const located = [];
for (const u of UNITS) {
  const r = locate(u);
  if (r.err) {
    console.log(`  MISS  ${u.name.padEnd(30)} ${r.err}`);
    continue;
  }
  const body = r.src.slice(r.item.headerEnd + 1, r.item.close);
  console.log(
    `  ok    ${u.name.padEnd(30)} T${u.tier} ${String(u.cat.join("+")).padEnd(12)} ` +
    `line ${String(r.item.line).padStart(4)}  body ${String(body.split("\n").length).padStart(3)}L  ` +
    `${r.item.enclosing ? r.item.enclosing.slice(0, 40) : "<free fn>"}`,
  );
  located.push({ u, r });
}
console.log(`\n${located.length}/${UNITS.length} located`);
if (LOCATE_ONLY) process.exit(located.length === UNITS.length ? 0 : 1);

// --- generate ---
mkdirSync(PATCH_DIR, { recursive: true });
const baseline = new Map();   // crate -> passing test names at answers
const rows = [];
const rejected = [];

for (const { u, r } of located) {
  process.stdout.write(`\n[${u.name}] `);
  git(r.dir, "checkout", "--", ".");

  if (!baseline.has(u.crate)) {
    process.stdout.write("baseline… ");
    const b = testResults(r.dir);
    if (!compiles(r.dir)) {
      console.log(`\n  REJECT ${u.crate}: does not compile at answers — nothing here is attributable`);
      rejected.push([u.name, "crate does not compile at answers"]);
      continue;
    }
    if (b.fail.size > 0) {
      console.log(`\n  REJECT ${u.crate}: ${b.fail.size} test(s) already fail at answers`);
      rejected.push([u.name, `crate red at answers: ${[...b.fail].slice(0, 3).join(", ")}`]);
      continue;
    }
    baseline.set(u.crate, b.pass);
  }
  const pristine = baseline.get(u.crate);
  if (!pristine) { rejected.push([u.name, "crate red at answers"]); continue; }

  writeFileSync(r.abs, gut(r.src, r.item));

  process.stdout.write("check… ");
  if (!compiles(r.dir)) {
    console.log("REJECT — crate does not compile with the body gutted");
    rejected.push([u.name, "gutted crate does not compile"]);
    git(r.dir, "checkout", "--", ".");
    continue;
  }

  process.stdout.write("attribute… ");
  const g = testResults(r.dir);
  const attributed = [...g.fail].filter((n) => pristine.has(n)).sort();
  const stillPassing = [...g.pass];
  const unexplained = [...g.fail].filter((n) => !pristine.has(n));

  if (attributed.length === 0) {
    console.log("REJECT — no test fails when this function is gutted (nothing to score)");
    rejected.push([u.name, "attributed set empty"]);
    git(r.dir, "checkout", "--", ".");
    continue;
  }
  if (unexplained.length > 0) {
    console.log(`REJECT — ${unexplained.length} test(s) fail that also fail at answers`);
    rejected.push([u.name, "unexplained failures"]);
    git(r.dir, "checkout", "--", ".");
    continue;
  }

  const patch = git(r.dir, "diff", "--", u.file);
  writeFileSync(join(PATCH_DIR, `${u.name}.patch`), patch);
  git(r.dir, "checkout", "--", ".");

  console.log(`OK — ${attributed.length} attributed, ${stillPassing.length} untouched`);
  rows.push({ u, attributed, untouched: stillPassing.length, line: r.item.line, sig: r.item.signature });
}

// --- units.toml ---
const esc = (s) => JSON.stringify(s);
let toml = `# Generated by bench/build-units.mjs — do not hand-edit.
#
# One function per unit. \`attributed\` is MEASURED, not chosen: the tests that
# fail with the body gutted and pass at the crate's \`answers\` tag. Do-nothing
# therefore scores 0/N by construction, which is the flaw that voided the
# crate-level A/B.
#
# \`untouched\` is the number of tests that stay green while the unit is gutted.
# Any of those failing during a run is collateral damage and is scored as such.

# root is $RUST_KATAS/bench-units, resolved at run time by bench/paths.mjs.
# Recorded here as it stood when this file was generated:
root = "${REF}"

`;
for (const { u, attributed, untouched, line, sig } of rows) {
  toml += `[[unit]]
name = ${esc(u.name)}
tier = ${u.tier}
category = [${u.cat.map(esc).join(", ")}]
crate_path = ${esc(u.crate)}
file = ${esc(u.file)}
function = ${esc(u.fn)}
${u.enclosing ? `enclosing = ${esc(u.enclosing)}\n` : ""}signature = ${esc(sig)}
line = ${line}
patch = ${esc(`bench/units/${u.name}.patch`)}
cold_start = ${u.cold}
contaminated = ${u.contaminated}
untouched_tests = ${untouched}
timeout_secs = ${u.cold ? 300 : 420}
${u.note ? `note = ${esc(u.note)}\n` : ""}attributed = [
${attributed.map((n) => `  ${esc(n)},`).join("\n")}
]

`;
}
writeFileSync(join(HERE, "units.toml"), toml);

console.log(`\n${"=".repeat(70)}`);
console.log(`${rows.length}/${UNITS.length} units generated -> bench/units.toml`);
console.log(`attributed tests total: ${rows.reduce((s, r) => s + r.attributed.length, 0)}`);
for (const [name, why] of rejected) console.log(`  REJECTED ${name}: ${why}`);
process.exit(rejected.length ? 1 : 0);
