/**
 * Parse `cargo test` output into per-test results, qualified by test target.
 *
 * Test names are only unique WITHIN a test binary. `semver` declares `test_eq`
 * in both tests/test_version.rs and tests/test_version_req.rs; a flat set of
 * bare names therefore reported the same test as simultaneously passing and
 * failing, and the do-nothing floor caught it as "1 of 31 attributed tests
 * passes with the function gutted". Qualifying by target removes the collision.
 *
 * Shared by build-units.mjs (which computes attribution) and ladder.mjs (which
 * scores against it). They must parse identically or the scores are nonsense,
 * which is why this is one module and not two copies.
 */
import { execFileSync } from "node:child_process";

export function parseTests(out) {
  const pass = new Set(), fail = new Set();
  let target = "?";
  for (const line of out.split("\n")) {
    const run = line.match(/^\s+Running (?:unittests )?(\S+) \(/);
    if (run) { target = run[1]; continue; }
    if (/^\s+Doc-tests /.test(line)) { target = "doc"; continue; }
    const m = line.match(/^test (.+?) \.\.\. (ok|FAILED|ignored)$/);
    if (!m) continue;
    const name = `${target}::${m[1]}`;
    if (m[2] === "ok") pass.add(name);
    else if (m[2] === "FAILED") fail.add(name);
  }
  // A compile failure is an error CODE, or cargo saying so. NOT `^error:` —
  // cargo prints "error: test failed, to rerun pass ..." on any red suite,
  // which read as "does not compile" for all 20 units on the first floor check.
  const compiles = !/^error\[E\d+\]:/m.test(out) && !/could not compile/.test(out);
  return { pass, fail, compiles, raw: out };
}

export function runTests(dir) {
  let out;
  try {
    // `2>&1` in a shell, deliberately: cargo writes "Running tests/foo.rs" to
    // STDERR and libtest writes "test bar ... ok" to STDOUT. Capturing them as
    // two pipes and concatenating puts every Running line after every result,
    // so the target is unknown for the whole file and names collide again —
    // which is precisely what the floor check caught on semver. Only a merged
    // stream preserves the interleaving the parser depends on.
    out = execFileSync("bash", ["-c", "cargo test --no-fail-fast 2>&1"], {
      cwd: dir, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024, timeout: 900_000,
    });
  } catch (e) {
    out = (e.stdout ?? "") + (e.stderr ?? "");
  }
  return parseTests(out);
}

/** Guard: a name that never got a target means the merge broke again. */
export function assertTargets(r, where) {
  const orphan = [...r.pass, ...r.fail].filter((n) => n.startsWith("?::"));
  if (orphan.length) {
    throw new Error(`${where}: ${orphan.length} test(s) with no test target — ` +
      `stdout/stderr interleaving is broken. e.g. ${orphan.slice(0, 3).join(", ")}`);
  }
}

/**
 * A doc test's name, with the source line of its doc comment removed.
 *
 * `cargo test` names a doc test after the line the doc comment starts on:
 *
 *     doc::src/lib.rs - decode (line 294)
 *
 * `attributed` was computed against the crate at the `answers` tag. Filling the
 * gutted function with a body of a DIFFERENT line count shifts every doc
 * comment below it, so those tests come back under new names and can never
 * match — a fully green crate scores short by however many doc tests sit below
 * the target.
 *
 * Measured before this existed: 11 of the 76 recorded ladder failures were
 * green crates failed solely this way. All seven `ordered-float-notnan-new`
 * cells that "reached 27/28" were correct solutions, one line-numbered doc test
 * short; `hex-val` capped at 8/11 for any body that was not exactly the
 * reference's length. Both units read as unsolved in every baseline.
 *
 * Only the trailing `(line N)` is dropped. The item path stays, so
 * `decode` and `decode_to_slice` remain distinct.
 */
export function canonicalTestName(name) {
  return name.replace(/ \(line \d+\)$/, "");
}

/** The line a doc test's name ends with, or -1 for a normal test. */
const lineOf = (n) => Number(/\(line (\d+)\)$/.exec(n)?.[1] ?? -1);

/**
 * Score a result set against an attributed list.
 *
 * EXACT NAMES FIRST, and only then by position. Stripping the line number
 * outright is too lossy: `ordered-float` has three doc tests called `NotNan`,
 * at lines 1208, 1219 and 1236. Two fail gutted and are attributed; the third
 * passes and is not. Collapsed to one bucket, the passing one satisfies an
 * attributed slot and the do-nothing floor reads 1/28 instead of 0 — which is
 * exactly how a first attempt at this went wrong.
 *
 * So an attributed test is resolved by its exact name whenever that name is in
 * the results at all. Only a name that appears in NEITHER the pass nor the fail
 * set has actually drifted — its doc comment moved because the filled body is a
 * different length from the reference — and only those are matched by position
 * within their canonical group. Doc comments never reorder, so the k-th
 * `decode` in line order is the k-th `decode` in the reference.
 *
 * A failing test is collateral only if nothing claimed it, so an attributed
 * test that legitimately fails is never also counted as damage.
 */
export function tallyAttributed(attributed, res) {
  const passSet = res.pass instanceof Set ? res.pass : new Set(res.pass);
  const failSet = res.fail instanceof Set ? res.fail : new Set(res.fail);

  const claimed = new Set();
  const drifted = [];
  const failing = [];
  let passed = 0;

  for (const a of attributed) {
    if (passSet.has(a)) { passed++; claimed.add(a); }
    else if (failSet.has(a)) { claimed.add(a); failing.push(a); }
    else drifted.push(a);
  }

  if (drifted.length) {
    // Results nobody has claimed yet, grouped by name-without-line.
    const spare = new Map();
    for (const n of [...passSet, ...failSet]) {
      if (claimed.has(n)) continue;
      const k = canonicalTestName(n);
      if (!spare.has(k)) spare.set(k, []);
      spare.get(k).push(n);
    }
    for (const arr of spare.values()) arr.sort((x, y) => lineOf(x) - lineOf(y));

    const byKey = new Map();
    for (const a of drifted) {
      const k = canonicalTestName(a);
      if (!byKey.has(k)) byKey.set(k, []);
      byKey.get(k).push(a);
    }
    for (const [k, arr] of byKey) {
      arr.sort((x, y) => lineOf(x) - lineOf(y));
      const cands = spare.get(k) ?? [];
      arr.forEach((a, i) => {
        const c = cands[i];
        if (c === undefined) { failing.push(a); return; }
        claimed.add(c);
        if (passSet.has(c)) passed++;
        else failing.push(a);
      });
    }
  }

  const collateral = [...failSet].filter((n) => !claimed.has(n));
  return { passed, total: attributed.length, collateral, failing };
}
