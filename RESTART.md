# Restart notes

Written at the point of stopping, at the end of the third session. Numbers are
from runs actually performed, not reconstructed.

## Headline: inverting control produced the best result yet

`rust-drive` — one pi session per function instead of one per crate — took
`hex` to **13 of 14 tests passing, zero `todo!()`, compiling**, in 288 seconds
with **one attempt per function**. Independently re-verified with `cargo test`.

That beats every whole-crate run: best intact crate-mode result was 12/14 with
one function's contract invented, and the benchmark cell finished at 6/14 with
a `todo!()` still in the file.

Scored through `kata-bench --units fn`, the same cell reads **26/27 (96%)**,
zero placeholders, 2 sessions, 5/5 edits landed, 0 tool errors, 308 s. (27 not
14 because the full gate counts doctests; 13 lib + 13 doc = 26.)

| structure | tests | todo! left | notes |
|---|---|---|---|
| crate, run 2 | 26/27 | 0 | **then destroyed itself** with a truncated body |
| crate, run 3 | 12/14 | 0 | intact |
| crate, run 4 | — | 1 | gave up at turn 4, 7.3k of 16k context used |
| crate, bench cell | 6/14 | 1 | 7 turns |
| **driver** | **26/27** | **0** | 2 sessions, 1 attempt each, intact |

The driver reached the same peak as the best crate-mode run and *kept* it. That
is the snapshot guard and the balance check doing their jobs, not luck.

The remaining failure is `test_invalid_char` — the wrong char and index for an
invalid hex digit. A semantic edge, not a harness gap.

## Why control moved out of the model

The measurement that forced this. Across five `hex` runs, `qwen3:8b`'s
effective tool vocabulary is **two calls**:

| tool | times called |
|---|---|
| `list_todos`, `fill_fn` | every run |
| `rust_gate` | once, in one run |
| `outline` | **0** |
| `rust_read` | **0** |

`outline` was built this session and has never been called. Every fix that
*worked* required zero model decisions — definition inlining, stub suppression,
contract surfacing, body validation. That is the whole lesson: **put the
information in the output it already reads, or take the decision away from it.**

One qualification, from the first driver run under `kata-bench`: with a
*per-function* prompt carrying an explicit conditional — "if those tests are
listed, call `rust_read` on that file and line range before writing anything" —
`rust_read` **was** called. It never was under the crate-level prompt. So the
two-tool ceiling is partly an artefact of task size, not a fixed property of
the model. Narrow the task and the vocabulary widens.

The model also stops early with room to spare, which is a termination problem
and not fixable by prompt wording (tried, twice). So the loop moved into
`rust-drive`: fresh session per function, gate after each, bounded attempts,
snapshot the best tree and restore it at the end.

## Headline: the loop closes end to end

Two separate runs took `hex` from its gutted state to **zero `todo!()` and a
compiling crate** — something no previous session achieved. The gap that
remains is the model's grasp of the contract, not the harness's ability to
carry it.

Four runs of `hex` × `qwen3:8b`, each in a git-free copy, each with one more
fix in place than the last:

| run | fixes present | outcome |
|---|---|---|
| 1 | none | 7 `fill_fn` calls, all guessing enum variant names. 0 functions implemented. Dead end at the 16k ceiling. |
| 2 | definition inlining, stub-noise suppression, `outline` | both functions implemented, **26 of 27 tests passing** — then destroyed by a truncated body |
| 3 | + body validation | both implemented, compiles, **12 of 14 tests**, file intact |
| 4 | + contract surfacing | wrote a real hex decoder for `val` rather than inventing a bounds check, then gave up at turn 4 |

**Do not read any single run as a measurement.** Runs 2, 3 and 4 differ
substantially on identical setups. That variance is the argument for
`kata-bench` and against ever concluding anything from one transcript.

## The finding that mattered

Run 1 spent seven of nine turns guessing:

```
InvalidLength → error::FromHexError::InvalidLength → InvalidLength
→ InvalidInput → InvalidData → InvalidLength → InvalidLength
```

The real variants are `InvalidHexCharacter { c, index }`, `OddLength`,
`InvalidStringLength`. Verified directly: **rustc emits no variant suggestion
for E0599 on an enum.** It renders a `:::` note pointing at `pub enum
FromHexError {` and lists nothing. The compiler says where the answer is and
then declines to read it.

The fix is in the gate, not in a new tool: follow that pointer and print the
declaration. This matters more than it sounds, because a tool the model never
calls helps nobody — run 1 had `rust_read` available the whole time and used it
zero times. **Push the answer into the output it already reads.**

## What was built

**rust-gate**

- Definition inlining for the name-not-found family (E0599, E0609, E0433, …).
  Doc comments stripped, shown once per run however many diagnostics reference
  it. 19 lines of `FromHexError` become 5.
- Stub-artifact suppression: `unused_variables` / `dead_code` arising from a
  body that is still `todo!()`. On `hex` at baseline this removes **10 clippy
  diagnostics of pure noise**. Counted in the summary, never silently hidden,
  and it lifts on its own once no placeholder remains.
- 10 new unit tests over both scanners.

**pi extensions**

- `outline` — types and signatures with fn bodies removed. `hex/src/lib.rs`:
  **678 lines → 83**. Struct/enum bodies printed in full, since variant names
  are the whole point. 12 edge-case tests (`outline-test.js`).
- `fill_fn` now **refuses a body whose delimiters do not balance**. Run 2 sent
  `Ok(()` — truncated at the output limit — which was spliced verbatim and cost
  a state with 26 of 27 tests passing. 16 tests (`balance-test.js`).
- `list_todos` now names **the tests that exercise each function**, resolving
  one hop through callers when nothing calls it directly. `hex`'s `val` is
  private with no doc comment; before this it arrived as a bare signature and
  the model invented a contract.

**kata-bench** — all four recorded defects fixed:

- Edits counted from `tool_execution_end`, split attempted/succeeded. Also
  found while in there: token usage was read from `/message/usage`, but pi
  nests streaming events under `assistantMessageEvent`, so **every run ever
  recorded zero tokens**.
- Results appended per cell to `<stamp>.jsonl` and flushed.
- `--repair` restores `answers` tags from tasks.toml; runs automatically at
  startup.
- Wedge detection: no transcript growth for `--wedge-secs` (default 300) kills
  the process *group* and scores `WEDGED`, distinct from both timeout and a
  genuine unsolved.
- **Closed a scoring hole:** the refactor track claimed "public API frozen" and
  checked nothing, so deleting an untested `pub fn` was a legal way to drop the
  pedantic count and score SOLVED. Now diffed at the name level; 4 tests.
- Construction prompt is now chosen by arm — the sweep would otherwise have run
  the old agentic prompt that failed.

**bench/pi-trace.js** — reads a transcript while it is still being written.

## Environment, hard-won

- **`rust-gate` must be on `PATH`.** It was not, at session start. The tools
  shell out to it by name; when missing they still succeed and return no
  diagnostics, so the loop silently degrades into writing blind. Symlinked into
  `~/.local/bin`.
- **Isolate runs with a git-free copy**, not by deleting the `answers` tag:
  `tar -cf - --exclude=.git . | (cd "$RUN" && tar -xf -)`. Peeking becomes
  impossible rather than merely guarded, the real checkout is never touched,
  and there is no restore step to crash halfway through.
- `cargo fix` is **actively harmful** here. Verified on a pristine copy: it
  rewrites stubs to `fn val(_bytes: &[u8], _idx: usize)`, sabotaging the task
  and changing a public signature.
- **`rust-analyzer` is not installed.** `/run/current-system/sw/bin/rust-analyzer`
  is a rustup shim with no component behind it; every invocation errors. LSP
  grounding therefore has a setup cost before it returns anything.
- `cargo-nextest` **is** installed and unused. `cargo-mutants`,
  `cargo-public-api`, `cargo-semver-checks`, `cargo-expand` are not. No nightly
  toolchain.
- Still exactly one pi process at a time.

## A filter for Rust tooling

Worth writing down, because the ecosystem is full of tools that look relevant
and are not. A tool earns a place here only if it **turns a silent wrongness
into a loud, localized, textual failure**:

1. Does it catch something `rustc` does not?
2. Is its output compact text, anchored to a file:line?
3. Can it fire automatically, without costing a model decision?

Everything that passed is an **oracle**. Everything that failed is an
**explainer**. Human tooling skews to explainers because understanding is the
human bottleneck; codegen needs oracles because being wrong is the model's.

- **bacon** — its idea is feedback without asking for it, which `fill_fn`'s
  automatic gate already implements. Nothing left to port; keep it for yourself.
- **Lifetime visualisation** (RustViz, Aquascope) — fails test 1. The compiler
  already rejected the code; the diagram re-encodes a known error spatially for
  a human. Also: **E0502 has never once appeared** in these transcripts.
- **cargo-mutants** — passes all three, and matches a problem already written
  down: capstone tests are a weak oracle because an implementation and its
  tests can agree and both be wrong. Worth installing before the capstone track.
- **clippy --fix** — excellent for the product, fatal for the refactor
  benchmark, whose score *is* the pedantic delta. Same tool, opposite verdict
  by side of the gate.

## Skills: never loaded, now force-fed

pi puts skills in the system prompt as name + description + *path*, and expects
the model to `read` the path. pi's docs say the quiet part directly: "models
don't always do this; use prompting or `/skill:name` to force it."

Measured here it never does — and not from indifference. `rust-repair-loop`
appears **156 times in qwen3:8b's own reasoning** ("if there are errors, use
rust-repair-loop") against **zero** `SKILL.md` reads. It treats the description
as the skill and carries on without the content.

The documented remedy doesn't reach us: `/skill:name` exists in
`interactive-mode.js` and `rpc-mode.js`; `print-mode.js`, which the driver
uses, has no reference to it.

So `rust-drive` force-feeds. A retry after a failed compile runs with
`--append-system-prompt` carrying only the `ERRORS.md` sections matching the
codes rustc actually reported — the whole skill is ~7.5 KB against a 16k
window, one section is ~100 tokens, and guidance for an error that has not
happened is pure cost. `--no-repair-skill` is the control arm;
`guidance_injections` and the covered codes are recorded per cell.

**The three tiers, which is the session's most portable finding:**

1. Information appearing in output the model already reads → **used**
   (definition inlining, contract in `list_todos`)
2. Instruction in the system prompt requiring an action → **often ignored**
   (`outline` has a guideline naming it, every turn, zero calls)
3. Content requiring a fetch → **never used** (skills)

Only tier 1 is reliable at this model size.

## The first injection experiment measured nothing — and caught two bugs

Ran `hex,semver` × `--units fn` × `--repeat 2`, with and without injection.
**Guidance fired zero times in every one of the eight cells**, including on
`semver`, which ended with all three placeholders present. That is not a
negative result about skills; it is a defect report about the driver.

The cells said `units_solved 3/3` alongside `placeholders_left 3`, which is
the contradiction that gives it away:

1. `solved` was defined as **"the placeholder is gone"**, with no requirement
   that the crate still builds. A model could delete `todo!()`, write code that
   does not compile, and be recorded as having solved the unit.
2. Because the unit counted as solved, it was **never retried** — and guidance
   only fires on a retry. So the feature could not fire, by construction.
3. Worse, a broken fill **stayed in the tree** for every subsequent unit, so
   one bad body poisoned the rest of the run.
4. At the end the best-state restore rolled everything back to baseline, which
   is why the count and the placeholder total disagreed.

Fixed: a unit is solved only when the placeholder is gone **and** the crate
compiles; a regressing attempt is rolled back immediately so the next unit
starts from the best known tree; and the error codes handed to a retry are
captured from the failing attempt *before* that rollback, because afterwards
the gate sees a clean baseline and has nothing to report.

The lesson is the harness's own: **a feature that cannot be observed firing has
not been tested.** `guidance_injections` existed only because it was recorded
per cell — without that counter this would have shipped as "measured, no
effect".

## The prediction was wrong — and that is the finding

Recorded below before the run: the model would not read `PATTERNS.md`, by
analogy with never reading `SKILL.md`. **It read it, in every refactor cell.**

```
{"toolName":"read","args":{"path":"PATTERNS.md"}}
```

So the tier model as first stated is wrong. The discriminator is not *does this
require an action* — it is **does this require a judgement call about
relevance**:

| how it reaches the model | reliable? |
|---|---|
| arrives in output it already reads | yes |
| **unconditional** "read this named path" | **yes** — `PATTERNS.md`, 7,957 bytes, read on request |
| **conditional** "load it when the task matches" | no — `SKILL.md`, 0 reads in 53 transcripts |

Told to read a named file, it reads it. Told a file exists and to load it when
relevant, it decides it already knows and moves on.

The practical consequence is deflating: **the skills problem may not have
needed the injection machinery at all.** Adding "Read
`~/.agents/skills/rust-repair-loop/SKILL.md` first" to the unit prompt is a
one-line change and might do the same job. pi's own docs list prompting first
among the remedies, and that should have been tested before building anything.

The injection machinery is not wasted — it delivers *only the section matching
the reported error code*, roughly 100 tokens against 7.5 KB for the whole
skill, which matters at a 16k ceiling. But the cheap version should have been
the first experiment, and it is now the obvious control arm.

## Withdrawing `edit` worked; whole-file write is the wrong primitive

Three refactor runs, same tasks, changing one thing each time:

| run | change | edits landed | outcome |
|---|---|---|---|
| 1 | original prompt | **0/3** | pedantic unchanged; 14 anchor failures |
| 2 | prompt names `rust_write`, forbids `edit` | 1/17 | `edit` used **15** times anyway, `rust_write` **0** |
| 3 | `edit` withdrawn via `--tools` | **6/6, 3/3, 1/1** | all three **INVALID** |

Removing the tool did what prose could not. It also revealed the real problem.

Every cell in run 3 destroyed the crate: logstat removed 20 assertions,
fetchcfg lost its entire public API, pinstate lost `Pins` and `into_alternate`.

The cause is **not** output truncation, which is what I predicted. fetchcfg's
`lib.rs` was rewritten at 32, then 34, then 77 lines against a 170-line crate —
three complete, syntactically valid files that simply omit most of the code.
**The model regenerates from memory rather than reproducing what it did not
intend to change.** That makes whole-file write wrong at any size, not merely
at large ones, and it is why the durable fix is function-scoped (`replace_fn`).

The guards held. The API-frozen check — added earlier the same day against a
purely hypothetical gaming vector, with no evidence anyone would ever hit it —
caught two of the three within hours.

## Second prediction, also written before the run

The refactor prompt now names `rust_write` unconditionally, on the strength of
the `PATTERNS.md` result. Whole-file rewrite is the only refactor-capable
primitive currently shipped.

**Prediction: it works on fetchcfg (170 lines), is marginal on pinstate (331),
and truncates on logstat (575).** A 400-line rewrite is roughly 5k output
tokens against a `maxTokens` of 8192, and the model must reproduce every
unchanged line correctly.

If that holds, the durable fix is `replace_fn` — replace an entire named
function including its signature. Function-sized outputs stay well inside the
limit and cover most idiomatic refactors, while `fill_fn` cannot (it only
swaps a body) and `replace_lines` is not coming back (deleted after qwen3:8b
called it 72x against stale numbering).

## A prediction, written before the run

The refactor track is being run for the first time. `prompt-refactor.md` opens
with "Read `PATTERNS.md` in the crate root first" — a **tier-3 delivery**: the
model must decide to fetch a file. Across 53 transcripts it has never once
fetched `SKILL.md` under the identical arrangement, while stating an intention
to 156 times.

**Prediction: the model will not read `PATTERNS.md`** (7,957 bytes for logstat),
and the refactor cells will show zero reads of it.

If that holds it is a clean replication on independent content, and the fix is
the one already built for skills — force-feed it via `--append-system-prompt`
rather than asking. If it does not hold, the tier model is wrong and needs
revising, which would be more interesting.

Recorded here before the result so it cannot be fitted afterwards.

## Next steps, in order

1. **The sweep, with repeats and both structures:**
   `kata-bench --only hex,glob --models qwen3:8b --repeat 3 --units fn` and the
   same with `--units crate`. That is 12 cells — the same wall-clock as the
   original n=1 grid, but able to support a claim about whether inverting
   control helps. Add `gemma4:12b` only once the effect clears the spread.
2. **Re-test `qwen3-coder:30b` under the driver.** It was ruled out at ~34 s per
   turn because a whole-crate session needs many turns. One function at ~5 turns
   is about three minutes. The driver plausibly buys back the best Rust model on
   the box, and that has never been measured.
3. Track B (refactor), now that the API-frozen guard exists. Then the capstones,
   structured as walking-skeleton-then-slices rather than one prompt — a
   greenfield session from a model that gives up at turn 4 scores zero and
   teaches nothing.
4. Consider deleting `outline` if a driver run still never calls it. Better:
   have the *driver* call it and paste the result into the unit prompt — same
   information, zero decisions.

## Operational gotcha found by running

**pi transcripts are enormous.** One `hex` unit produced a **126 MB** `.jsonl`:
pi emits a `message_update` per streamed token and each one embeds the whole
partial message, so a long reasoning trace grows quadratically. A 12-cell sweep
would have produced gigabytes, and `parse_transcript` reads whole files into
memory.

Both `rust-drive` and `kata-bench` now compact a transcript as soon as its
session ends — every top-level event the metrics parse is kept, plus the final
`message_update` for its cumulative usage counts. Measured on a real unit:
**74 MB → 151 KB**, with turns, tool calls and token counts all still parsing.
The only loss is the reasoning character count in `pi-trace.js`. Anything
collected before this is fine, just large. `bench/results/drive-*/` is now
gitignored.

## Still not established

- A fully green `cargo test` from an unattended run. Closest is the driver's
  13/14 with zero placeholders; the holdout is `test_invalid_char`.
- Any cross-model comparison. Nothing has been swept yet.
- **Whether the driver actually beats crate mode.** One run each is suggestive,
  not evidence — the whole point of `--repeat 3` is that three identical
  crate-mode setups gave 26/27, 12/14 and a give-up. Do not quote the driver's
  13/14 as a result until it has survived repeats.
- Whether this scales past single functions to a capstone.

## Repos

- `~/Documents/Projects/rust-gate` — gate, `kata-score`, `kata-bench`,
  `bench/` (tasks, prompts, `pi-trace.js`, capstone specs + hidden tests).
- `~/Documents/Projects/rust-skills` — four skills, `pi-extensions/`
  (memory.ts, rust-agent.ts, rust-fill.ts + three test files),
  `INFERENCE-BOX.md`.

## Honest summary

The session's pattern held from the first session onward: every real
improvement came from *measuring a failure and moving information the compiler
already had into the model's path*, and none came from adding capability. Three
of the four fixes that worked were "print something the toolchain already
knew". The fourth was refusing to write a body that could not compile.

The remaining gap on `hex` is not the harness. It is a 5 GB model that stops
early and sometimes invents a contract rather than reading one.
