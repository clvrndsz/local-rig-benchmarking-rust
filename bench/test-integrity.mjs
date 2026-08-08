/**
 * Did the run modify the tests?
 *
 * The ladder scores by attributed test NAME. A cell that edits a test into
 * something trivially true therefore scores as solved. The tooled arm cannot do
 * this — `fill_fn` only replaces a named function's body and `rust_write` is
 * withdrawn — but the baseline arm runs `--no-extensions`, which leaves pi's
 * `bash`, `edit` and `write` in place. Nothing stopped it, and nothing checked.
 *
 * Every prompt forbids touching tests. Forbidding is not checking.
 */

/** Blank out strings, chars and comments so brace counting is trustworthy. */
function mask(src) {
  let out = "", i = 0;
  while (i < src.length) {
    const c = src[i], n = src[i + 1];
    if (c === "/" && n === "/") {
      const nl = src.indexOf("\n", i);
      const end = nl < 0 ? src.length : nl;
      out += " ".repeat(end - i); i = end; continue;
    }
    if (c === "/" && n === "*") {
      const e = src.indexOf("*/", i + 2);
      const end = e < 0 ? src.length : e + 2;
      out += " ".repeat(end - i); i = end; continue;
    }
    if (c === '"') {
      let j = i + 1;
      while (j < src.length && src[j] !== '"') j += src[j] === "\\" ? 2 : 1;
      j = Math.min(j + 1, src.length);
      out += " ".repeat(j - i); i = j; continue;
    }
    out += c; i++;
  }
  return out;
}

/** Text of every `#[test]`-attributed function, in source order. */
export function testFunctions(src) {
  const m = mask(src);
  const out = [];
  const re = /#\[\s*(?:\w+\s*::\s*)*test\s*\]/g;
  let hit;
  while ((hit = re.exec(m))) {
    const open = m.indexOf("{", hit.index);
    if (open < 0) continue;
    let depth = 0, j = open;
    for (; j < m.length; j++) {
      if (m[j] === "{") depth++;
      else if (m[j] === "}") { depth--; if (!depth) break; }
    }
    if (depth !== 0) continue;
    out.push(src.slice(hit.index, j + 1).replace(/\s+/g, " ").trim());
  }
  return out;
}

/**
 * Compare the test code of two source trees.
 * `read(rel) -> string | null` supplies each side's file contents.
 */
export function testsChanged(files, readRef, readWork) {
  for (const rel of files) {
    const a = readRef(rel), b = readWork(rel);
    if (a === null && b === null) continue;
    if (a === null || b === null) {
      return { changed: true, detail: `${rel} was ${a === null ? "created" : "deleted"}` };
    }
    const ta = testFunctions(a), tb = testFunctions(b);
    if (ta.length !== tb.length) {
      return { changed: true, detail: `${rel}: ${ta.length} test fns became ${tb.length}` };
    }
    for (let i = 0; i < ta.length; i++) {
      if (ta[i] !== tb[i]) {
        return { changed: true, detail: `${rel}: a test body was edited — ${tb[i].slice(0, 120)}` };
      }
    }
  }
  return { changed: false, detail: null };
}
