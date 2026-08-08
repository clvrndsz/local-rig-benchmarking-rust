#!/usr/bin/env node
/**
 * Generate the cold-start twin of each unit: a scratch crate holding the target
 * function and the tests that specify it, and nothing else.
 *
 *   node bench/build-cold.mjs
 *
 * The in-situ minus cold-start delta is the measurement this whole two-mode
 * design exists for. In-situ asks "can it write this function inside a real
 * crate"; cold-start asks "can it write this function at all". A unit that
 * fails in-situ and passes cold is a COMPREHENSION failure — the rule it needed
 * was in the surrounding code and it did not read it — and that is a completely
 * different tool from one that fixes a generation failure.
 *
 * Extraction is attempted, then VERIFIED, never assumed:
 *   1. the extracted crate must compile and be fully green with the real body
 *   2. gutted, it must fail a non-empty set of tests
 * A unit whose file leans on the rest of its crate fails step 1 and is simply
 * not given a twin — recorded, not papered over. Every iterkata exercise file
 * is self-contained (zero `crate::` or `super::` references), which is why the
 * uncontaminated spine of the ladder is exactly the part that extracts.
 */

import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdirSync, rmSync, existsSync } from "node:fs";
import { join, dirname, basename } from "node:path";
import { fileURLToPath } from "node:url";
import { readUnits } from "./units-read.mjs";
import { runTests } from "./test-names.mjs";

const HERE = dirname(fileURLToPath(import.meta.url));
const REF = "/home/clive/Documents/Projects/rust-katas/bench-units";
const COLD = join(REF, "cold");
const FILL_TS = "/home/clive/Documents/Projects/rust-skills/pi-extensions/rust-fill.ts";

// Same lift as build-units.mjs. Duplicated deliberately: both pull from the one
// source of truth in rust-fill.ts, so they cannot drift from the shipped
// span-finding code even though the loader appears twice.
const js = execFileSync("npx", ["--yes", "esbuild", FILL_TS, "--format=esm"], {
  encoding: "utf8", stdio: ["ignore", "pipe", "ignore"], maxBuffer: 32 * 1024 * 1024,
});
const lift = (re, what) => {
  const m = js.match(re);
  if (!m) throw new Error(`could not lift ${what}`);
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

/** Identical rule to build-units.mjs: preserve line count, silence unused params. */
function gut(src, item) {
  const lineStart = src.lastIndexOf("\n", item.start) + 1;
  const indent = src.slice(lineStart, item.start).match(/^[ \t]*/)[0];
  const allow = `${indent}#[allow(unused_variables, unused_mut)]\n`;
  const head = src.slice(0, lineStart) + allow + src.slice(lineStart, item.headerEnd + 1);
  const tail = src.slice(item.close);
  const before = src.split("\n").length;
  let body = `\n${indent}    todo!()\n${indent}`;
  let out = head + body + tail;
  const short = before - out.split("\n").length;
  if (short > 0) out = head + `\n${indent}    todo!()\n` + "\n".repeat(short) + indent + tail;
  return out;
}

const units = readUnits(join(HERE, "units.toml"));
mkdirSync(COLD, { recursive: true });
const map = {};
const skipped = [];

for (const u of units) {
  const srcCrate = join(REF, u.crate_path);
  const isCrateRoot = u.file === "src/lib.rs" || u.file === "src/main.rs";
  if (isCrateRoot) {
    // The file IS the crate: extracting it produces the crate back, so there is
    // no context to remove and no contrast to measure. Saying so beats
    // generating a "cold" twin that is the in-situ run wearing a hat.
    skipped.push([u.name, "target file is the crate root — extraction removes nothing"]);
    continue;
  }
  const file = join(srcCrate, u.file);
  if (!existsSync(file)) { skipped.push([u.name, "source file missing"]); continue; }

  const dir = join(COLD, u.name);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(join(dir, "src"), { recursive: true });

  const edition = (readFileSync(join(srcCrate, "Cargo.toml"), "utf8")
    .match(/^edition\s*=\s*"(\d+)"/m) ?? [, "2021"])[1];
  writeFileSync(join(dir, "Cargo.toml"),
    `[package]\nname = "${u.name.replace(/[^a-z0-9]+/gi, "_")}"\nversion = "0.1.0"\nedition = "${edition}"\n\n[dependencies]\n`);

  const src = readFileSync(file, "utf8");
  writeFileSync(join(dir, "src", "lib.rs"), src);

  // 1. green with the real body, or the extraction is not faithful.
  const pristine = runTests(dir);
  if (!pristine.compiles || pristine.fail.size > 0) {
    skipped.push([u.name, pristine.compiles
      ? `${pristine.fail.size} test(s) fail in the extracted crate`
      : "extracted crate does not compile (leans on the rest of its crate)"]);
    rmSync(dir, { recursive: true, force: true });
    continue;
  }

  // 2. gut it and measure this crate's own attribution.
  let items = findFnItems(src, u.function).filter((i) => src[i.headerEnd] === "{");
  if (u.enclosing) items = items.filter((i) => i.enclosing.includes(u.enclosing));
  items = items.filter((i) => !i.attrs.some((a) => a.startsWith("#[test")));
  if (items.length !== 1) {
    skipped.push([u.name, `expected 1 match for ${u.function}, found ${items.length}`]);
    rmSync(dir, { recursive: true, force: true });
    continue;
  }
  writeFileSync(join(dir, "src", "lib.rs"), gut(src, items[0]));

  const gutted = runTests(dir);
  const attributed = [...gutted.fail].filter((n) => pristine.pass.has(n)).sort();
  const unexplained = [...gutted.fail].filter((n) => !pristine.pass.has(n));
  if (!gutted.compiles || attributed.length === 0 || unexplained.length > 0) {
    skipped.push([u.name, !gutted.compiles ? "gutted twin does not compile"
      : attributed.length === 0 ? "nothing fails when gutted"
      : `${unexplained.length} unexplained failure(s)`]);
    rmSync(dir, { recursive: true, force: true });
    continue;
  }

  // The reference tree is left GUTTED: ladder.mjs copies it straight to the
  // working dir for cold cells and applies no patch, so the answer must not be
  // anywhere in this crate.
  map[u.name] = {
    dir: `cold/${u.name}`,
    attributed,
    lines_insitu: readFileSync(file, "utf8").split("\n").length,
    tests_insitu: u.attributed.length + u.untouched_tests,
    tests_cold: pristine.pass.size,
  };
  console.log(`  ok    ${u.name.padEnd(30)} ${attributed.length} attributed, ` +
    `${pristine.pass.size} tests in twin (vs ${u.attributed.length + u.untouched_tests} in crate)`);
}

writeFileSync(join(HERE, "units-cold.json"), JSON.stringify(map, null, 2) + "\n");
console.log(`\n${Object.keys(map).length} cold-start twins -> bench/units-cold.json`);
for (const [n, why] of skipped) console.log(`  no twin  ${n.padEnd(30)} ${why}`);
