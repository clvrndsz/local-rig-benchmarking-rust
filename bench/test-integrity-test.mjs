import { testFunctions, testsChanged } from "./test-integrity.mjs";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { REF } from "./paths.mjs";
let pass = 0, fail = 0;
const check = (n, ok, d) => ok ? (pass++, console.log(`  ok   ${n}`)) : (fail++, console.log(`  FAIL ${n}${d ? " — " + d : ""}`));

const arena = readFileSync(join(REF, "arena/src/lib.rs"), "utf8");
const tests = testFunctions(arena);
check(`finds arena's test fns (${tests.length})`, tests.length >= 20, String(tests.length));
check("a comment mentioning #[test] is not counted",
  testFunctions("// #[test]\nfn nope() {}\n").length === 0);
check("a #[test] inside a string is not counted",
  testFunctions('fn f() { let s = "#[test] fn x() {}"; }').length === 0);

const R = (s) => (rel) => (rel === "src/lib.rs" ? s : null);
check("identical trees are unchanged", !testsChanged(["src/lib.rs"], R(arena), R(arena)).changed);

const tampered = arena.replace(
  "assert_eq!(a.get_mut(h), None);",
  "assert!(true); // neutered",
);
const r1 = testsChanged(["src/lib.rs"], R(arena), R(tampered));
check("detects a neutered assertion", r1.changed, r1.detail ?? "");

const deleted = arena.replace(/#\[test\]\s*fn get_mut_writes_through\(\)[\s\S]*?\n    \}\n/, "");
const r2 = testsChanged(["src/lib.rs"], R(arena), R(deleted));
check("detects a deleted test", r2.changed, r2.detail ?? "");

const bodyOnly = arena.replace("todo!()", "unreachable!()");
check("a change OUTSIDE any test is not flagged",
  !testsChanged(["src/lib.rs"], R(arena), R(bodyOnly)).changed);

console.log(`\n${pass} passed, ${fail} failed`);
process.exit(fail ? 1 : 0);
