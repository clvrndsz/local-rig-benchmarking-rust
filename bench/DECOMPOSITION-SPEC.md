# Making short functions reachable — exact changes

Written 2026-08-07 while qwen3-coder:30b runs. Motivated by the question: if
functions followed single-responsibility, would the long-body problem go away?

**The measurement that shapes this.** qwen3:8b, 60 in-situ cells:

| | short bodies (<17 lines) | long bodies (>=17) |
|---|---|---|
| truncation (E0762, body cut off) | **9** | **0** |
| no such field (E0609) | 1 | **16** |
| no such method (E0599) | 6 | 8 |
| not found in scope (E0425) | 1 | 6 |

Long bodies do not fail by running out of runway — zero truncations above 17
lines. They fail on **names and shapes**. Decomposition does not shrink the API
surface that has to be named correctly; it spreads it over more calls, each of
which gets its own compile check. **So the predicted win is feedback
granularity and budget, not brevity.** Stated in advance so the experiment can
refute it.

---

## Change 1 — stop the budget message lying. Do this first.

Two counters already disagree:

- `rust-fill.ts:51` `noteAttempt` keys `attemptsByFn` on `${rel}::${fnName}` —
  **per function**.
- `bench/ladder.mjs:249` increments one `applied` counter on any
  `/Filled \`|Replaced \`/` and kills the cell at `MAX_EDITS` (`:260`) —
  **per cell**.

They agree today only because every unit has exactly one gutted function. The
moment helpers exist they diverge, and `fill_fn` will report *"attempt 1 of 5"*
to a model that is one edit from having its cell killed.

That is the same shape as `all gates passed` — our own tool telling the model
something untrue — which accounted for 53% of one model's failures. It must not
ship alongside change 2.

**Fix.** Add a module-level `cellEdits` counter in `rust-fill.ts` incremented in
`noteAttempt`, and a `RUST_FILL_CELL_BUDGET` env var set by `ladder.mjs`
alongside the existing `RUST_FILL_BUDGET` (`ladder.mjs:196`). Message becomes:

```
attempt 2 of 5 on `val` · 7 of 15 edits used in this cell
```

Both numbers, always, so neither can drift out of the model's view.

## Change 2 — `fill_fn` accepts helper functions

`rust-fill.ts:1084`, new optional parameter:

```ts
helpers: Type.Optional(Type.Array(Type.String(), {
  description:
    "Complete helper functions to add alongside this one, each starting at " +
    "`fn`. Use these to keep the body short.",
})),
```

In `execute`, after the existing `unbalancedDelimiter(raw)` guard (`:1140`):

1. **Validate every helper before writing any of them.** `unbalancedDelimiter`
   on each; require each to start at `fn` (reuse `replace_fn`'s signature
   check, `:1229` region). **All-or-nothing** — a partially written set is how
   the truncation bug compounded into `0/0` cells.
2. **Refuse name collisions.** Extract each helper's name with `FN_DECL_RE`,
   compare against `declaredNames(src)` (`:` see helper). A silent duplicate is
   `E0428` and would read as a model failure rather than a tool one.
3. **Place them correctly.** `findFnItems` already returns `enclosing` — the
   impl/mod chain. If it is empty, insert at module scope after `target.close`.
   If the target sits in an `impl`, insert inside that same block after the
   target so the helpers are associated functions. Getting this wrong puts a
   free `fn` inside an `impl` (or vice versa) and every cell fails identically.
4. One write, then one `gate()` as now.

Everything needed already exists: `unbalancedDelimiter`, `declaredNames`,
`findFnItems`, `FnItem.enclosing`, `maskLiterals`. No new parsing.

**This is what makes the length-reducing moves expressible at all.** Today
`fill_fn` swaps a body inside a fixed signature, so the model cannot write a
helper, cannot hoist `heck::transform`'s nested `enum WordMode` (19 of its 79
lines) to module scope, cannot build in stages.

## Change 3 — budget per function, with a cell ceiling

`ladder.mjs:249`, replace the flat counter:

```js
const m = line.match(/(?:Filled|Replaced) `([^`]+)` in (\S+?)\./);
if (m) { applied++; const k = `${m[2]}::${m[1]}`; perFn.set(k, (perFn.get(k) ?? 0) + 1); }
```

Kill rule at `:260`: stop when **any single function** exceeds `MAX_EDITS` (5)
**or** the cell exceeds a new `--cell-edits` (default 15). Record *which* rule
fired — `stop: "budget-fn"` vs `"budget-cell"` — or the give-up taxonomy cannot
separate "thrashed one function" from "spread thin over many", which need
opposite fixes.

Without the cell ceiling a model can mint helpers indefinitely and the cell
never terminates. Without the per-function budget, **decomposition is actively
punished**: six helpers still share five attempts, so the harness currently
penalises exactly the behaviour we want to enable.

Update the banner at `:306`.

## Change 4 — `contract` shows the crate's idioms

`rust-fill.ts:806`. Add to the returned block: the **two functions nearest the
target in the same file**, signature and body, capped around 40 lines total.

Information, not instruction — the distinction that has decided every guidance
change in this project. If `textwrap` writes iterator chains, the model sees
iterator chains and matches them; `dedent`'s reference body is two hand-rolled
index loops that `char_indices().find(..)` collapses to one line each.

Cheapest of the four and independent of the others.

---

## Sequencing

**Fix the `iterkata-second-line` truncation bug before measuring anything.**
All 9 E0762s in the run are that one three-line unit, in two cold cells. A body
cut off mid-literal gets spliced verbatim, the file stops parsing, and every
later edit compounds — that is the `damage then compound` class, 47% of
failures. Measuring decomposition on top of a live splicing bug wastes the run.

Then: change 1, change 3, change 2, change 4 — in that order, so the budget is
honest and per-function *before* helpers can exist.

## The experiment

Frozen baseline, qwen3:8b, in-situ, from this sweep:

| | value |
|---|---|
| >=17-line band solved | **1/21** |
| >=17-line band attributed tests | **115/663 (17.3%)** |
| `heck-transform` best | 78/128 |
| `textwrap-dedent` best | 8/15 |
| `arena-remove` best | 11/11 |

Re-run **the 7 long units only**, x3, same model, same everything else — 21
cells, roughly 1.5h. Predictions, stated before the run:

- Solves rise -> length was the constraint.
- Attributed tests rise but solves do not -> naming and shape were the
  constraint, as the error distribution says, and the win is feedback
  granularity.
- Neither moves -> decomposition is not the lever, and the tool ranking that
  put it first is wrong.

`heck-transform` is the sharpest single probe: 19 of its 79 lines are a nested
enum that change 2 addresses directly.

## Known risk

Decomposition makes **ownership harder in Rust**, not easier — splitting a
function means deciding what each helper borrows versus owns, and splitting
borrows across call boundaries. Ownership is already 6 of the 20 long-body
failure records, and `glob::matches_from` (73 lines, recursive, shared mutable
`follows_separator` and a cloned iterator) is the unit where this should bite
first. If the long band improves everywhere except `glob-matches-from`, that is
the reason and it is not a bug.
