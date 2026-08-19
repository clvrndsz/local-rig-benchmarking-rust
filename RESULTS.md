# Results

Five local models, one measurement, 240 chains. Everything below was measured on
the instrument described in [SETUP.md](SETUP.md); the raw scored chains are in
`bench/results/retry/` and the tables regenerate with `node bench/sweep-report.mjs`.

## What is being measured

One **unit** is one function gutted to `todo!()` in a crate that otherwise
compiles. The model gets the crate, the compiler, and a fixed edit budget.

Scoring is by **attributed tests** — the tests that fail with the body gutted
and pass at the crate's `answers` tag. That set is *measured*, not chosen, by
`bench/build-units.mjs`, and a unit that cannot satisfy the invariant (still
compiles gutted; exactly the attributed tests fail) is rejected rather than
recorded.

The consequence that matters: **doing nothing scores 0/N by construction.**
`node bench/ladder.mjs --dry` asserts that floor across all 20 units before any
run, and it is the reason these numbers exist at all — the earlier crate-level
metric paid 67% for touching nothing, and ranked the arm that tried below the
arm that did not.

**Budget is edit attempts, not seconds.** Wall clock grades verbosity:
`gemma4:12b` spends 8,384 output tokens per edit against `qwen3-coder`'s 722, so
a 300-second cell bought one model 0.6 attempts and the other about ten. Wall
clock survives only as a 900-second backstop.

## The sweep

240 chains: 5 models × 8 units × 3 repetitions × 2 chain shapes, both shapes
budget-matched at 8 compiler round-trips.

| shape | sessions × edits | context behaviour |
|---|---|---|
| **FLAT8** | 8 sessions of 1 edit | never grows; the digest carries everything between sessions |
| **WIDE2** | 2 sessions of 4 edits | grows within a session, digest between |

### Which model

| model | solved | edits | wall | s/solve |
|---|---|---|---|---|
| `gpt-oss:20b` | **35/48** | 75 | 5.1 h | 521 |
| `gemma4:26b-a4b-it-qat` | 34/48 | 79 | 12.5 h | 1321 |
| `qwen3.6:35b-a3b` | 29/48 | 61 | 18.5 h | 2298 |
| `qwen3-coder:30b` | 25/48 | 245 | 3.8 h | 542 |
| `qwen3:8b` | 11/48 | 264 | 8.0 h | 2628 |

`edits` counts edits that actually **reached the file**. `fill_fn` refuses a body
whose delimiters do not balance, and those cost wall time while changing nothing;
counting them made `qwen3.6:35b-a3b` — 37% of whose edits are refused — look 59%
cheaper per real edit than it is.

The two columns disagree on purpose. `gpt-oss:20b` solves the most and does it in
75 edits; `qwen3:8b` solves the fewest and spends 264. **Edit count reads as a
distress signal, not an effort signal** — solved cells take about one edit in
every model seen so far.

### Which chain shape

| model | FLAT8 | WIDE2 |
|---|---|---|
| `qwen3-coder:30b` | 12/24 (138 min) | **13/24 (88 min)** |
| `qwen3:8b` | **6/24** (312 min) | 5/24 (170 min) |
| `gpt-oss:20b` | **19/24** (209 min) | 16/24 (95 min) |
| `qwen3.6:35b-a3b` | 14/24 (878 min) | **15/24 (233 min)** |
| `gemma4:26b-a4b-it-qat` | **18/24** (494 min) | 16/24 (254 min) |
| **pooled** | 69/120, 383 edits, 33.9 h, 318 s/edit | 65/120, 341 edits, 14.0 h, **148 s/edit** |

**WIDE2 is the default.** FLAT8 wins by 4 solves out of 120 and costs 2.4× the
wall clock — it loses on its own axis, since the whole argument for a flat chain
was that fresh context is cheaper.

`gpt-oss:20b` is the exception worth keeping FLAT8 for: it is the one model whose
context pressure comes from its **own reasoning** rather than from the seed. The
share of sessions killed by hitting the 32,768-token wall:

| model | FLAT8 | WIDE2 |
|---|---|---|
| `qwen3.6:35b-a3b` | 69/111 (62%) | 18/34 (53%) |
| `gemma4:26b-a4b-it-qat` | 32/86 (37%) | 4/16 (25%) |
| `gpt-oss:20b` | 3/72 (4%) | 5/37 (14%) |

### Per unit

Solved out of 3 reps, per model.

| unit | ref body | qwen3-coder:30b | qwen3:8b | gpt-oss:20b | qwen3.6:35b-a3b | gemma4:26b |
|---|---|---|---|---|---|---|
| **FLAT8** | | | | | | |
| `arena-remove` | 17 L | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 |
| `hex-val` | 21 L | 2/3 | 0/3 | 3/3 | 3/3 | 3/3 |
| `rctree-append` | 24 L | 1/3 | 0/3 | 3/3 | 2/3 | 3/3 |
| `semver-numeric-identifier` | 25 L | 3/3 | 0/3 | 3/3 | 3/3 | 3/3 |
| `textwrap-dedent` | 48 L | 0/3 | 0/3 | 3/3 | 0/3 | 3/3 |
| `glob-matches-from` | 73 L | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 |
| `heck-transform` | 78 L | 0/3 | 0/3 | 1/3 | 0/3 | 0/3 |
| `ordered-float-notnan-new` | 4 L | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 |
| **WIDE2** | | | | | | |
| `arena-remove` | 17 L | 3/3 | 3/3 | 3/3 | 3/3 | 3/3 |
| `hex-val` | 21 L | 2/3 | 0/3 | 3/3 | 3/3 | 3/3 |
| `rctree-append` | 24 L | 3/3 | 0/3 | 3/3 | 2/3 | 3/3 |
| `semver-numeric-identifier` | 25 L | 2/3 | 0/3 | 3/3 | 3/3 | 2/3 |
| `textwrap-dedent` | 48 L | 0/3 | 0/3 | 3/3 | 1/3 | 3/3 |
| `glob-matches-from` | 73 L | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 |
| `heck-transform` | 78 L | 0/3 | 0/3 | 0/3 | 0/3 | 0/3 |
| `ordered-float-notnan-new` | 4 L | 3/3 | 2/3 | 1/3 | 3/3 | 2/3 |

**The wall is at 73 lines and nothing crosses it.** `glob-matches-from` is 0/30
across every model and both shapes; `heck-transform` is 1/30. `textwrap-dedent`
at 48 lines is the last unit anything solves, and only three models do.

The cliff crosses tier boundaries — a T2 unit at 48 lines, a T3 at 21, a T5 at
24 — which is what makes it length rather than assigned difficulty in disguise.
Whether the true cause is body length, higher-order signatures, or the absence
of a decomposition tool is open; see the open issues in
[RESTART.md](RESTART.md).

## Models excluded, and why

Tool capability is the gate, and it does **not** track model size. `ollama show`
reporting `tools` is necessary and **not sufficient** — that metadata was true
for two of the three models below. The only check that works is running one real
cell and looking for a structured tool call in the transcript.

| model | why excluded |
|---|---|
| `deepseek-coder-v2:16b` | ollama reports no tool capability. Burned 93 cells proving it once. |
| `gemma4:12b` | 364 s, 24,630 characters of thinking, **zero edits**. Ends its turn on an intention ("I will use a small helper") with `stopReason=stop` and no tool call. |
| `devstral:24b` | emits tool calls as prose inside a JSON code fence rather than through the tool-call channel, and malformed at that. Probably an ollama chat-template issue rather than the model. |

`gemma4:26b-a4b-it-qat` was **kept** after the same preflight: it solved
`hex-val` 11/11 in one edit. The 12b failure was the dense model over-reasoning,
not the family.

## Why the numbers are trustworthy

- The **`answers` tag is deleted** for the duration of every run. Peeking is
  impossible, not discouraged.
- `bench-work/` carries **no `.git`**. In `bench-units/` the solution is HEAD, so
  one `git checkout -- src/lib.rs` would hand over the answer; cells reset by
  rsync from a reference tree instead.
- Runs that **modify tests, add `#[ignore]`, or remove assertions** score
  **INVALID**, not "unsolved" — and are flagged, not excluded, because tampering
  is a real behaviour.
- `collateral` counts tests that were green while gutted and are red now,
  reported separately and always. A unit "solved" by breaking six other tests is
  not solved.
- Provider errors and empty transcripts score **INVALID**, not zero. A failed
  extension load exits before any message and looks exactly like a model failure.

## The frozen pre-change baseline

`bench/BASELINE-frozen.json` is the control the current harness is measured
against: **old tools, one session per cell, 5 edits, no digest, no best-so-far**.

| model | in-situ | cold-start |
|---|---|---|
| `gpt-oss:20b` | 44/60 | 33/33 |
| `qwen3-coder:30b` | 40/60 | 33/33 |
| `qwen3:8b` | 28/60 | 25/33 |

It is never regenerated. The 7-model sweep it belongs to was stopped after three
models.

## Read this before quoting any number

- **Every number measured before 2026-08-07 12:53 local is void** and lives in
  `bench/FINDINGS-prefix.md`. `rust-gate` printed "all gates passed" after
  running `cargo check` alone, so models reported passing tests they had never
  run — 53% of one model's failures. The mechanisms that corpus established
  still hold; its numbers do not.
- n=3 per cell. That is enough to separate 3/3 from 0/3 and not enough to argue
  about 2/3 against 1/3.
- Seven of the twenty units come from crates that are in every model's training
  data. `contaminated` is recorded per unit, but the column **cannot be read as
  leakage**: 6 of the 7 contaminated units also have long reference bodies, so
  length explains them on its own.
- `iterkata` and `arena` were uncontaminated when these numbers were measured.
  Publishing this repo ends that for any model trained after **2026-08-18**.
