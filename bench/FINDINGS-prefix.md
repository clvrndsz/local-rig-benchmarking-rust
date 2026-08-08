# Ladder findings — THE PRE-FIX CORPUS. EVERY NUMBER HERE IS VOID.

Split out of `FINDINGS.md` on 2026-08-07 so that the live sweep's sections
cannot be read alongside these by accident. Nothing in this file is a current
measurement.

**Why void.** `fill_fn` gates at `--tier fast`, which is `cargo check` only, and
on success `rust-gate` printed **`all gates passed`**. One gate ran; the message
claimed all of them. qwen3:8b read it and reported *"rust_gate confirmed the
implementation passes all tests"* **without ever calling rust_gate** — correctly,
given what it was told. That accounts for **18 of its 34 unsolved cells (53%)**.
Fixed in `src/report.rs`, which now prints `check passed. TESTS WERE NOT RUN`.

**The corpus** is preserved at `bench/results/ladder-prefix/` (210 files) and
`~/.claude/jobs/b6ef7c94/tmp/sweep-prefix/`. It must never move back into
`bench/results/ladder/` — every analysis tool globs that directory and would
average two different instruments.

**Two reading notes.**

- Section timestamps below are **UTC**, written by `ladder-report.mjs`. The
  local clock is CDT (UTC-5), so "13:56" and "14:40" are 08:56 and 09:40 on
  2026-08-07 — both before the 12:53 start of the corrected sweep. This looks
  impossible against the file mtime until you know the timezone.
- These sections predate two report changes: the H3 size table is missing from
  the qwen3:8b section entirely, and where it does appear it pools modes rather
  than splitting them.

**What survives.** The mechanisms and the hunch derivations — how qwen3:8b and
gemma4:12b failed in opposite ways, the budget finding, the refutation of H5.
Those are reasoning about behaviour that was really observed. The scores,
solve rates and tier tables are artifacts of the broken gate message.

The claims themselves, in testable form, live in `FINDINGS.md`.

---

## qwen3:8b — 2026-08-07 13:56

60 valid cells, modes: insitu. Median 7 turns, 166s per cell. Collateral damage: 9 tests.

### Solved by tier

| tier | insitu     |
|------|------------|
| T1   | 9/9        |
| T2   | 9/12       |
| T3   | 2/12       |
| T4   | 3/12       |
| T5   | 3/15       |
| all  | 26/60      |

### Tool usage

```
qwen3:8b: 60 cells with transcripts (26 solved, 34 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| fill_fn       |           51 |   2.0 |            154 |   4.5 |          0% |            0% |
| find          |            6 |   0.2 |             14 |   0.4 |          0% |           14% |
| grep          |            1 |   0.0 |              0 |   0.0 |          0% |             - |
| ls            |            8 |   0.3 |              6 |   0.2 |          0% |            0% |
| outline       |            2 |   0.1 |             16 |   0.5 |          0% |            0% |
| replace_fn    |            1 |   0.0 |              5 |   0.1 |          0% |            0% |
| rust_gate     |           50 |   1.9 |             21 |   0.6 |          0% |            0% |
| rust_read     |           58 |   2.2 |             58 |   1.7 |          0% |            0% |

tool calls per cell — solved median 6, unsolved median 7
reached rust_gate at all — solved 25/26, unsolved 8/34

first tool called:
  solved    rust_read:26
  unsolved  rust_read:34

--- the split that matters ---
  solved                 n= 26  reached rust_gate 25/26 (96%)  median fill_fn 1
  unsolved-but-COMPILES  n= 24  reached rust_gate 8/24 (33%)  median fill_fn 3
  unsolved-broken        n= 10  reached rust_gate 0/10 (0%)  median fill_fn 8
  >> 16 cell(s) COMPILED and never ran the tests: arena-get-mut, arena-remove, glob-matches-from, heck-transform, hex-val, iterkata-bigrams-next, iterkata-countdown-next, iterkata-dedup-count-next

cells with ZERO tool calls: solved 0, unsolved 0
```

### Failure taxonomy

```
34 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| damage then compound     |    13 |  38% | T3,T5        | arena-get-mu |
| misread contract         |     8 |  24% | T2,T3,T5     | iterkata-cou |
| wrong API reached for    |     4 |  12% | T4,T5        | arena-get-mu |
| gave up / never started  |     4 |  12% | T4,T5        | glob-matches |
| repair thrash            |     3 |   9% | T4,T5        | arena-remove |
| borrow/lifetime wall     |     1 |   3% | T5           | arena-remove |
| type mismatch            |     1 |   3% | T4           | iterkata-cou |

coverage: 34/34 classified

error codes seen (16 distinct, 109 occurrences):
  E0609:38  E0308:16  E0425:13  E0599:9  E0061:7  E0507:6  E0382:4  E0277:3  E0433:3  E0615:3  E0369:2  E0596:1  E0614:1  E0533:1  E0559:1  E0423:1
  borrow/lifetime codes: E0507:6 E0596:1
```


---

# Hunches (2026-08-07, qwen3:8b only — one model)

Each has: the claim, the evidence, what would refute it, and what it implies.
Nothing here is acted on until a second model either confirms or kills it.

## H1 — The model stops at "it compiles", never at "it passes"

**Evidence.** Of 34 unsolved cells, **16 wrote code that compiled and never ran
the tests.** Reached `rust_gate`: solved 25/26 (96%), unsolved-but-compiles
8/24 (33%), unsolved-broken 0/10 (0%).

**Refuted if** other models reach `rust_gate` at similar rates regardless of
outcome — that would make this a qwen3 habit, not a tool-shape problem.

**Implies.** `fill_fn` returns `cargo check` output, so clean diagnostics read as
"finished". Make it run the tests when check is clean. The stopping point
follows the signal the tool hands back.

## H2 — `fill_fn` call count is a failure signal, not an effort signal

**Evidence.** Median calls: solved **1**, compiles-but-wrong **3**, broken
**8**. Perfectly monotone, and total calls per cell are otherwise flat
(6 vs 7 median).

**Refuted if** another model shows solved cells iterating heavily and still
landing.

**Implies.** A cell past ~3 attempts is almost certainly lost. That is the
natural trigger for rollback-to-last-good, and it is a cheap early-abort signal
for the harness too.

## H3 — Reference body size predicts success far better than my tier assignment

**Evidence.** Solve rate by the size of the reference solution:

| ref body lines | solved | units |
|---|---|---|
| 0-6 | 24/33 (73%) | 11 |
| 7-16 | 2/6 (33%) | 2 |
| 17-30 | **0/12 (0%)** | 4 |
| 31+ | **0/9 (0%)** | 3 |

**Zero of 21 cells whose reference body is 17 lines or longer was solved** —
and that cliff crosses tiers, so it is not tier in disguise: `textwrap-dedent`
is T2 at 48 lines (0/3), `hex-val` is T3 at 21 (0/3), `rctree-append` is T5 at
24 (0/3). By contrast tier is monotone only down to T2 and then flat
(100 / 75 / 17 / 25 / 20).

Size is not the whole story — at ≤6 lines the conceptual tier still separates
(T1/T2 units go 3/3 while T4/T5 units of the same size go 1-2/3). But above ~16
lines nothing else matters, because nothing succeeds.

**Refuted if** a larger model solves the ≥17-line units. That is exactly what
`qwen3-coder:30b` and `devstral:24b` will tell us.

**Implies, and this is the uncomfortable one.** "One function at a time" is not
the real constraint. The real constraint looks like **one function of about
fifteen lines**. Seven of the twenty units (35% of the ladder) sit in the dead
zone for this model and carry no gradient at all — they are 0/3 every time.

It also implies a tool nobody has proposed yet: **decomposition**. No single
`fill_fn` call will ever produce `heck::transform` (78 lines). The model would
need to write helpers, or build the body in stages — and `fill_fn` replaces a
body atomically, so neither is currently expressible. Every tool in
RUST-LOOP.md §2 improves a single attempt; none of them make a long body
reachable.

## H4 — Turn-1 instructions are obeyed; conditional mid-loop instructions are not

**Evidence.** `rust_read` is the first tool call in **60/60** cells — step 1 of
the prompt, followed perfectly, every time. But: "call `outline` when a name is
not found" — E0609 fired **38** times, `outline` was called **18** times total.
"Call `rust_gate` at step 4" — skipped in 67% of the cells that compiled.

**Refuted if** another model honours the conditional steps.

**Implies.** This generalises the lesson already paid for twice ("do not use
`edit`" was ignored; naming `fill_fn` in a refusal did not redirect). Guidance
that must fire on a condition belongs in a **tool response**, not in the prompt.
Concretely: append the names that actually exist to the `fill_fn` diagnostic
rather than telling the model to go and look them up.

## H5 — `replace_fn` is dead weight

**Evidence.** 6 calls across 60 cells (0.1/cell). Built, wired, installed, named
in the prompt.

**Implies.** Withdraw it or find out why it is never reached. Every tool in the
list costs context on every turn.

## H6 — The contamination column is confounded and currently unreadable

**Evidence.** Uncontaminated 26/39 (67%), contaminated 0/21 (0%) — backwards
from what contamination predicts. But every contaminated unit is a real crate
chosen for a hard concept, and 6 of the 7 have reference bodies ≥21 lines,
which H3 says is fatal on its own.

**Implies.** Do not report this as a contamination effect. To disentangle it the
ladder needs either a contaminated *short* unit or an uncontaminated *long* one.
Worth adding before any claim about training-data leakage is made.

## H7 — Model choice may not be the lever at this granularity

**Evidence.** qwen3:8b 23/48 and gemma4:12b 22/46 on the cells both completed,
tier for tier, at n=3.

**Refuted if** `qwen3-coder:30b` (purpose-built coder, 4x parameters) or
`devstral:24b` (46.8% SWE-bench Verified) breaks away.

**Implies.** If a specialised 30B coder lands near 48% too, the binding
constraint is the harness and the tools, and further model shopping is not worth
the box time.

## gemma4:12b — 2026-08-07 14:40

60 valid cells, modes: insitu. Median 4 turns, 300s per cell. Collateral damage: 0 tests.

### Solved by tier

| tier | insitu     |
|------|------------|
| T1   | 9/9        |
| T2   | 8/12       |
| T3   | 2/12       |
| T4   | 3/12       |
| T5   | 4/15       |
| all  | 26/60      |

### Solved by reference body size (tests H3)

| ref body lines | solved | units |
|---|---|---|
| 0-6 | 21/33 (64%) | 11 |
| 7-16 | 3/6 (50%) | 2 |
| 17-30 | 2/12 (17%) | 4 |
| 31+ | 0/9 (0%) | 3 |

### Tool usage

```
gemma4:12b: 60 cells with transcripts (26 solved, 34 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| fill_fn       |           32 |   1.2 |              2 |   0.1 |          0% |            0% |
| find          |            0 |   0.0 |              9 |   0.3 |           - |            0% |
| grep          |            2 |   0.1 |             31 |   0.9 |          0% |            0% |
| ls            |            1 |   0.0 |             29 |   0.9 |          0% |           41% |
| outline       |            2 |   0.1 |              9 |   0.3 |          0% |            0% |
| read          |            6 |   0.2 |             18 |   0.5 |          0% |           22% |
| rust_gate     |           44 |   1.7 |              0 |   0.0 |          0% |             - |
| rust_read     |           34 |   1.3 |             74 |   2.2 |          0% |            0% |

tool calls per cell — solved median 4, unsolved median 3
reached rust_gate at all — solved 25/26, unsolved 0/34

first tool called:
  solved    rust_read:20  read:6
  unsolved  rust_read:21  read:13

--- the split that matters ---
  solved                 n= 26  reached rust_gate 25/26 (96%)  median fill_fn 1
  unsolved-but-COMPILES  n= 32  reached rust_gate 0/32 (0%)  median fill_fn 0
  unsolved-broken        n=  2  reached rust_gate 0/2 (0%)  median fill_fn 1
  >> 32 cell(s) COMPILED and never ran the tests: arena-get-mut, arena-remove, glob-matches-from, heck-transform, hex-val, iterkata-bigrams-next, iterkata-count-pulls, iterkata-dedup-count-next

cells with ZERO tool calls: solved 0, unsolved 0
```

### Failure taxonomy

```
34 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| gave up / never started  |    32 |  94% | T2,T3,T4,T5  | arena-get-mu |
| damage then compound     |     2 |   6% | T3,T5        | arena-get-mu |

coverage: 34/34 classified

error codes seen (2 distinct, 2 occurrences):
  E0596:1  E0308:1
  borrow/lifetime codes: E0596:1
```


---

# Second model in: gemma4:12b (2026-08-07)

## Correction to the qwen3:8b read

I bucketed unsolved cells on the `compiles` field. **A gutted crate compiles by
construction** — that is the ladder's own invariant — so `compiles: true` on an
unsolved cell does not mean "wrote code that built", it means "did not break
it", which includes doing nothing. The earlier figure of "16 cells compiled and
never ran the tests" was the wrong split. Rebucketed on what the model actually
did:

| | qwen3:8b | gemma4:12b |
|---|---|---|
| solved | 26 | 26 |
| wrote, never tested | **22** | 2 |
| wrote, tested, still wrong | 8 | 0 |
| **never wrote at all** | 4 | **32** |

Both models score **exactly 26/60**. They fail in opposite ways.

- **qwen3:8b writes and does not verify.** 22 of 34 unsolved cells produced a
  body and never ran a test, at a median of 5 `fill_fn` attempts.
- **gemma4:12b does not write.** 32 of 34 unsolved cells made **no edit at
  all** — its unsolved cells spend ~4.5 exploration calls each
  (`rust_read` 2.2, `grep` 0.9, `ls` 0.9, `read` 0.5) against 0.1 edits. It
  reads, and reads, and stops.

When gemma4 does commit, it is efficient and correct: median 1 `fill_fn`,
96% reach `rust_gate`. There is almost no middle ground — 2 cells.

This is the "gemma barely uses its tools" observation from the very start of
this project, finally measured on a metric that cannot be gamed by inaction.
It was never a context-window artifact alone.

## Hunch status after two models

| | status | note |
|---|---|---|
| **H1** stops at "compiles" | **qwen3 only** | gemma4's problem is upstream — it never starts. The `rust_gate` split (96% solved vs 0% unsolved) is even sharper for gemma4, but for a different reason. |
| **H2** `fill_fn` count = failure signal | **REFUTED as stated** | qwen3 is monotone (1 / 5 / 8). gemma4 is inverted: solved 1.2/cell, unsolved 0.1/cell. The surviving form: **solved cells make ~1 edit in both models**; failure is either too many or none. |
| **H3** body size beats tier | **holds, cliff is softer** | gemma4: 64% / 50% / 17% / 0% by size band. It cracked 2/12 in the 17-30 band where qwen3 got 0/12. Directionally confirmed, but ≥17 lines is not an absolute wall. |
| **H4** turn-1 obeyed, conditional ignored | **holds** | gemma4 also opens with `rust_read`; also skips `rust_gate` in every unsolved cell. |
| **H5** `replace_fn` dead | **confirmed harder** | gemma4 called it **zero** times in 60 cells. |
| **H6** contamination confounded | unchanged | |
| **H7** model choice not the lever | **strongly supported** | 26/60 and 26/60. Identical totals, near-identical tier profiles, at 2x the wall-clock for gemma4 (300s vs 155s median per cell). |

## What this does to the tool ranking

The two models want **different first tools**, and both are already in
RUST-LOOP.md §2 — but the evidence now points at them for specific reasons:

- **qwen3 → `fill_fn` must return test results.** It writes, believes `cargo
  check` silence means done, and stops. (§2b item 1, unchanged.)
- **gemma4 → a speculative, revertible attempt.** A model that reads five times
  and edits zero times is not confused about the contract; it is unwilling to
  commit. `try_body` — apply to a scratch copy, keep only on improvement — makes
  attempting free. That is a much better-motivated reason for that tool than the
  one I originally gave it (which was about damage control, a problem gemma4
  does not have: **0 collateral tests broken across 60 cells**, versus qwen3's 9).

Neither model is short of tool calls. Both are short of the *right* call at the
*right* moment, and in both cases the missing prompt is one that only a tool
response can deliver.

---

# The budget was binding — sweeps stopped 2026-08-07 ~14:50

Discovered while answering "why does gemma4 not write at all?". The answer is
mostly that **it never got the chance**, and the same check showed the ladder
was measuring the wall clock rather than capability for two of three models.

## Terminal state of every unsolved cell (`bench/ladder-giveup.mjs`)

| | qwen3:8b | gemma4:12b |
|---|---|---|
| declared done, tests still red | **18 (53%)** | 0 |
| wall clock, still exploring | 0 | **22 (65%)** |
| wall clock, had already edited | 12 (35%) | 2 (6%) |
| output cap hit mid-message | 0 | **6 (18%)** |
| stopped in thought, no edit | 4 (12%) | 4 (12%) |

Overall timeout rate: qwen3 13/60, **gemma4 39/60 — including 15 cells it
solved.**

## Three different termination pathologies, one per model

- **qwen3:8b — premature completion.** 53% of failures declare done with tests
  red. H1, confirmed and sharpened.
- **gemma4:12b — never reaches the edit.** Not unwillingness: it is throughput
  bound at ~33s per turn, so a 300s cell buys ~9 turns. Its *plans are correct* —
  the `arena-remove` transcript states the prescribed loop verbatim ("read the
  definition, identify the tests, implement using `fill_fn`, iterate until
  `rust_gate` passes") and is then killed during step 1. It is not looping:
  1-9 **distinct** calls per cell.
- **qwen3-coder:30b — cannot stop.** It solved `sum_of_evens`, a ONE-LINE
  function, then called `rust_gate` **33 consecutive times** until the wall clock
  killed it, at 47 turns. Raising the timeout would only buy it more repeats.

**This retracts "gemma4 is unwilling to commit"** from the previous section, and
with it the argument that `try_body` is the tool gemma4 needs. It needs budget
and a smaller reasoning footprint.

**It also suspends H7.** qwen3 26/60 and gemma4 26/60 looked like identical
capability; gemma4 reached that with the wall clock binding 65% of its cells
against qwen3's 22%. The comparison is not clean and cannot support the claim.

## The give-up data was already in the transcripts

gemma4 emits `thinking` blocks, not `text`. An earlier pass reported "no final
message" because it looked for the wrong content type. `ladder-giveup.mjs` now
extracts the terminal reasoning retroactively for every model, so no extra
"explain yourself" turn is needed for the mechanical cases — only the ~12% that
stop mid-thought have anything a follow-up could add.

## Fixed so far

- **Stuck detector** in `ladder.mjs` (`--stuck-repeats`, default 6): kill a cell
  that calls the same tool N times consecutively, recorded as `stop: "stuck"`.
  Applied identically to every model so a looper cannot eat the budget a
  slow-but-productive model needs.
- **gemma4 `maxTokens` 8192 -> 16384, `reasoning` false -> true.** It plainly
  reasons; 18% of its failures were the output cap. Same family as the context
  mismatch that voided an earlier sweep — a declared limit that does not fit the
  model.

**Note on parallelism:** raising `OLLAMA_NUM_PARALLEL` does not help here.
The constraint is per-cell *latency*, not throughput; running three cells at
once makes each one slower and re-introduces the same binding budget.

---

# H5 was wrong, and H4 needs sharpening (2026-08-07)

## What `replace_fn` actually tells the model

- **Description:** "Replace a named function entirely — signature, generics,
  return type and body... **Use this to refactor; use `fill_fn` when only the
  body changes.** Existing doc comments and attributes above the function are
  kept."
- **Guideline:** "Use `replace_fn` to change a function's signature, types or
  shape; use `fill_fn` when only the body changes."
- **Refusal when the code does not start at `fn`:** "Refused: the replacement
  does not begin with a function signature. Send the whole function starting at
  `fn` or `pub fn`, including its braces. **To change only the body, use
  `fill_fn` instead.**"

## H5 — "replace_fn is dead weight" — REFUTED

The "6 calls in 60 cells" figure was **qwen3:8b only**. Across all models there
are 29+, and **`qwen3-coder:30b` uses `replace_fn` as its primary editing
tool** — it sends whole functions, doc comment and attributes included, which is
exactly what a model emitting 0% reasoning characters and 722 tokens per edit
produces.

So the tool is not dead; its use is **model-specific**. And on this ladder it is
also correctly scoped out for the other two: only bodies ever change here, and
the tool's own description says to use `fill_fn` for that. It should be kept and
withdrawn only from construction-track allowlists — the refactor katas
(fetchcfg turning String errors into a `ConfigError` enum) are precisely its job.

## H4 needs a sharper statement

H4 said: put conditional guidance in tool RESPONSES rather than the prompt.
`heck-transform` refutes the simple form. The model sent `use alloc::vec::Vec;`
ahead of the function; `replace_fn` refused with a message naming the exact
alternative — and it repeated the identical call **five times** without
adapting. That is a tool response, and it did not work.

The distinction that survives is not prompt-vs-response, it is
**information vs instruction**:

- Handing over *information it did not have* works — `contract` supplies the
  field names and the tests, and the model uses them.
- Asking it to *behave differently* does not, wherever it appears. "Do not use
  `edit`", "call `outline` when a name is not found", "use `fill_fn` instead",
  and `rust_write`'s 90 refusals all failed the same way.

Design consequence: a tool should **give the model what it was missing**, not
tell it what to do instead.

## A bug I suspected and disproved

`replace_fn` calls showed a function going "7 lines -> 7" then "9 lines -> 9",
which looked like the doc comment and `#[allow]` being duplicated on each call
(the tool both preserves existing attributes and accepts them in `code`).
Tested directly: **it is idempotent** — applying the same doc-carrying
replacement twice yields byte-identical output, with one doc line and one
`#[allow]`. The growth was the model sending different code between calls.
Recorded because the 48-case `replacefn-test.js` had no idempotency case.
