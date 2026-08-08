# Ladder findings — running log

Appended automatically as each model's sweep lands
(`bench/ladder-report.mjs --model X --append`).

**These are hunches, not conclusions.** Anything here rests on one model until
it appears for a second. The purpose is to have a written record of what looked
true early, so that when tool work starts we can check whether the early read
survived — rather than reconstructing it from memory afterwards.

Scoring is by attributed tests (fail gutted, pass at `answers`), so do-nothing
is 0/N by construction. `collateral` counts tests that were green and are not.

**The pre-fix corpus has been moved to `FINDINGS-prefix.md`.** Every number it
contains is void — `rust-gate` printed `all gates passed` after running only
`cargo check`, and one model believed it in 53% of its failures. This file
contains only sections measured on the corrected instrument, i.e. runs from the
sweep that started 2026-08-07 12:53 local. Section timestamps are **UTC**.

---

# The open questions

Each is a claim about *why* models fail here, carried forward from the pre-fix
analysis. The numbers that produced them are void; the claims are not. Named by
what they mean — the H-numbers are just tags for cross-referencing
`FINDINGS-prefix.md`, where the derivations live.

### It stops at "it compiles" rather than "it passes" *(H1)*

The model writes a body, sees a clean `cargo check`, and reports success without
ever running a test. **Killed if** other models reach `rust_gate` at the same
rate whether they succeed or fail. Pre-fix this was qwen3:8b's single biggest
failure mode — and the cause was ours: `rust-gate` printed `all gates passed`
after running only `cargo check`.

### A pile of edits means it is lost, not that it is trying hard *(H2)*

Edit count read as a distress signal, not an effort signal. **Killed if** a model
iterates heavily and still lands. **Already refuted as stated** — it was monotone
for qwen3 and inverted for gemma4. What survives: solved cells make about one
edit, in every model seen so far.

### How long the function is beats how hard we labelled it *(H3)*

Reference body length predicts success far better than the assigned tier.
**Killed if** a model solves the long units at a rate the short ones do not
dwarf. This is the one with a real consequence attached: if it holds, no single
`fill_fn` call can ever produce a long body, and the missing tool is
decomposition — nothing in the current set makes a long body reachable.

### It obeys the first instruction and ignores every conditional one *(H4)*

"Do this first" is followed every time; "if X happens, do Y" is not, wherever it
is written. **Killed if** a model honours the conditional steps. Sharpened
already into the design rule: **give the model what it was missing, don't tell
it what to do instead.** Handing over information works; asking for different
behaviour fails in prompts and tool responses alike.

### The whole-function editor is dead weight *(H5)*

**Refuted.** The "6 calls in 60 cells" figure was qwen3-only; `qwen3-coder:30b`
uses `replace_fn` as its *primary* editing tool. Keep it.

### The contamination column cannot be read *(H6)*

Whether a crate was in training data is confounded with how hard it is — 6 of
the 7 contaminated units have long reference bodies, so length explains them on
its own. Needs a contaminated *short* unit or an uncontaminated *long* one before
any leakage claim is possible.

### Choosing a better model is not the lever *(H7)*

If a specialised 30B lands near the small models, the binding constraint is the
harness and the tools, and further model shopping is not worth the box time.
**Suspended, and its threshold must be rebuilt** — the old "both scored 26/60"
rested on the void instrument, and one of those two had the wall clock binding
65% of its cells. Set the bar from this sweep; do not carry 26/60 forward.

## The long-function test set

The length claim lives or dies on seven units whose reference body is 17 lines
or more — 21 in-situ cells per model, and **no cold twin is anywhere near this
long**:

| unit | tier | ref lines |
|---|---|---|
| `arena-remove` | 5 | 17 |
| `hex-val` | 3 | 21 |
| `rctree-append` | 5 | 24 |
| `semver-numeric-identifier` | 3 | 25 |
| `textwrap-dedent` | 2 | 48 |
| `glob-matches-from` | 4 | 73 |
| `heck-transform` | 4 | 78 |

The cliff crosses tiers — a T2 unit at 48 lines, a T3 at 21, a T5 at 24 — which
is what makes it length rather than difficulty in disguise. All 11 cold twins
sit below it, 9 of them under 7 lines, which is why the size table is split by
mode and never pooled.

---

## qwen3:8b — 2026-08-07 21:04 UTC — insitu

60 valid cells, modes: insitu. Median 7 turns, 162s per cell. Collateral damage: 9 tests.
Source: 1786125223-qwen3-8b-tooled.jsonl

### Solved by tier

| tier | insitu     |
|------|------------|
| T1   | 7/9        |
| T2   | 6/12       |
| T3   | 3/12       |
| T4   | 6/12       |
| T5   | 6/15       |
| all  | 28/60      |

### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

| ref body lines | insitu     | units |
|---|---|---|
| 0-6 | 23/33 (70%) | 11 |
| 7-16 | 4/6 (67%)  | 2 |
| 17-30 | 1/12 (8%)  | 4 |
| 31+ | 0/9 (0%)   | 3 |

### Tool usage

```
qwen3:8b: 60 cells with transcripts (28 solved, 32 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| contract      |           28 |   1.0 |             35 |   1.1 |          0% |            0% |
| fill_fn       |           46 |   1.6 |            124 |   3.9 |          0% |            2% |
| outline       |            0 |   0.0 |              7 |   0.2 |           - |            0% |
| replace_fn    |            0 |   0.0 |              9 |   0.3 |           - |            0% |
| rust_gate     |           63 |   2.3 |             42 |   1.3 |          0% |            0% |
| rust_read     |            0 |   0.0 |              1 |   0.0 |           - |            0% |

tool calls per cell — solved median 4, unsolved median 7
reached rust_gate at all — solved 27/28, unsolved 16/32

first tool called:
  solved    contract:28
  unsolved  contract:32

--- the split that matters ---
  solved                 n= 28  reached rust_gate 27/28 (96%)  median fill_fn 1
  wrote, never tested    n= 15  reached rust_gate 0/15 (0%)  median fill_fn 5
  wrote, tested, wrong   n= 16  reached rust_gate 16/16 (100%)  median fill_fn 4
  never wrote            n=  1  reached rust_gate 0/1 (0%)  median fill_fn 0
  >> 15 cell(s) wrote code and never ran the tests: arena-get-mut, arena-remove, glob-matches-from, iterkata-dedup-count-next, iterkata-numbered, iterkata-parse-all, iterkata-windows-mut-next, rctree-append
  >> 1 cell(s) made no edit at all

cells with ZERO tool calls: solved 0, unsolved 0
```

### Terminal state of unsolved cells

```
terminal state of unsolved cells — qwen3:8b

qwen3:8b — 32 unsolved
   16 ( 50%)  spent all 5 edit attempts
    8 ( 25%)  declared done, tests still red
    6 ( 19%)  halted — compiler said the same thing 4x
    1 (  3%)  stopped in thought, no edit
    1 (  3%)  wedged (no output)
```

### Failure taxonomy

```
32 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| damage then compound     |    15 |  47% | T1,T2,T3,T4,T5 | arena-get-mu |
| misread contract         |    10 |  31% | T2,T3,T4,T5  | arena-remove |
| wrong API reached for    |     5 |  16% | T1,T2,T3,T4  | glob-matches |
| gave up / never started  |     1 |   3% | T4           | glob-matches |
| repair thrash            |     1 |   3% | T2           | textwrap-ded |

coverage: 32/32 classified

error codes seen (10 distinct, 54 occurrences):
  E0609:17  E0599:10  E0308:8  E0425:6  E0277:4  E0515:2  E0507:2  E0615:2  E0382:2  E0282:1
  borrow/lifetime codes: E0515:2 E0507:2
```


## qwen3:8b — 2026-08-07 22:31 UTC — insitu+cold

93 valid cells, modes: insitu+cold. Median 7 turns, 138s per cell. Collateral damage: 9 tests.
Source: 1786125223-qwen3-8b-tooled.jsonl, 1786136538-qwen3-8b-tooled.jsonl

### Solved by tier

| tier | insitu     | cold       |
|------|------------|------------|
| T1   | 7/9        | 7/9        |
| T2   | 6/12       | 7/9        |
| T3   | 3/12       | 3/3        |
| T4   | 6/12       | 5/6        |
| T5   | 6/15       | 3/6        |
| all  | 28/60      | 25/33      |

### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

| ref body lines | insitu     | cold       | units |
|---|---|---|---|
| 0-6 | 23/33 (70%) | 22/27 (81%) | 11 |
| 7-16 | 4/6 (67%)  | 3/6 (50%)  | 2 |
| 17-30 | 1/12 (8%)  | -          | 4 |
| 31+ | 0/9 (0%)   | -          | 3 |

### Tool usage

```
qwen3:8b: 93 cells with transcripts (53 solved, 40 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| contract      |           53 |   1.0 |             43 |   1.1 |          0% |            0% |
| fill_fn       |           95 |   1.8 |            158 |   4.0 |          0% |            2% |
| outline       |            0 |   0.0 |              7 |   0.2 |           - |            0% |
| replace_fn    |            6 |   0.1 |             10 |   0.3 |          0% |            0% |
| rust_gate     |          137 |   2.6 |             50 |   1.3 |          0% |            0% |
| rust_read     |            1 |   0.0 |              1 |   0.0 |          0% |            0% |

tool calls per cell — solved median 5, unsolved median 7
reached rust_gate at all — solved 51/53, unsolved 21/40

first tool called:
  solved    contract:53
  unsolved  contract:40

--- the split that matters ---
  solved                 n= 53  reached rust_gate 51/53 (96%)  median fill_fn 1
  wrote, never tested    n= 18  reached rust_gate 0/18 (0%)  median fill_fn 5
  wrote, tested, wrong   n= 21  reached rust_gate 21/21 (100%)  median fill_fn 4
  never wrote            n=  1  reached rust_gate 0/1 (0%)  median fill_fn 0
  >> 18 cell(s) wrote code and never ran the tests: arena-get-mut, arena-remove, glob-matches-from, iterkata-dedup-count-next, iterkata-numbered, iterkata-parse-all, iterkata-windows-mut-next, rctree-append
  >> 1 cell(s) made no edit at all

cells with ZERO tool calls: solved 0, unsolved 0
```

### Terminal state of unsolved cells

```
terminal state of unsolved cells — qwen3:8b

qwen3:8b — 40 unsolved
   22 ( 55%)  spent all 5 edit attempts
   10 ( 25%)  declared done, tests still red
    6 ( 15%)  halted — compiler said the same thing 4x
    1 (  3%)  stopped in thought, no edit
    1 (  3%)  wedged (no output)
```

### Failure taxonomy

```
40 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| damage then compound     |    20 |  50% | T1,T2,T3,T4,T5 | arena-get-mu |
| misread contract         |    11 |  28% | T2,T3,T4,T5  | arena-remove |
| wrong API reached for    |     4 |  10% | T2,T3,T4     | glob-matches |
| inference gap            |     3 |   8% | T1,T2        | iterkata-num |
| gave up / never started  |     1 |   3% | T4           | glob-matches |
| repair thrash            |     1 |   3% | T2           | textwrap-ded |

coverage: 40/40 classified

error codes seen (11 distinct, 74 occurrences):
  E0609:17  E0599:14  E0308:11  E0762:9  E0425:7  E0507:5  E0277:4  E0515:2  E0615:2  E0382:2  E0282:1
  borrow/lifetime codes: E0507:5 E0515:2
```


## qwen3-coder:30b — 2026-08-08 00:28 UTC — insitu+cold

63 valid cells, modes: insitu+cold. Median 13 turns, 76s per cell. Collateral damage: 0 tests.
Source: 1786141912-qwen3-coder-30b-tooled.jsonl, 1786148816-qwen3-coder-30b-tooled.jsonl

### Solved by tier

| tier | insitu     | cold       |
|------|------------|------------|
| T1   | 9/9        | 3/3        |
| T2   | 7/12       | -          |
| T3   | 5/12       | -          |
| T4   | 6/12       | -          |
| T5   | 13/15      | -          |
| all  | 40/60      | 3/3        |

### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

| ref body lines | insitu     | cold       | units |
|---|---|---|---|
| 0-6 | 28/33 (85%) | 3/3 (100%) | 11 |
| 7-16 | 6/6 (100%) | -          | 2 |
| 17-30 | 6/12 (50%) | -          | 4 |
| 31+ | 0/9 (0%)   | -          | 3 |

### Tool usage

```
qwen3-coder:30b: 63 cells with transcripts (43 solved, 20 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| call          |            0 |   0.0 |              2 |   0.1 |           - |          100% |
| cargo         |            1 |   0.0 |              0 |   0.0 |        100% |             - |
| contract      |           50 |   1.2 |             25 |   1.3 |          0% |            0% |
| fill_fn       |          191 |   4.4 |             89 |   4.5 |          0% |            0% |
| grep          |           29 |   0.7 |             26 |   1.3 |          3% |           15% |
| ls            |           29 |   0.7 |              7 |   0.3 |          0% |           14% |
| outline       |            1 |   0.0 |              9 |   0.5 |          0% |            0% |
| read          |            3 |   0.1 |              2 |   0.1 |          0% |            0% |
| replace_fn    |           33 |   0.8 |             11 |   0.6 |          0% |            0% |
| rs            |            0 |   0.0 |              1 |   0.1 |           - |          100% |
| run           |            0 |   0.0 |              4 |   0.2 |           - |          100% |
| rust_gate     |          137 |   3.2 |             51 |   2.5 |          0% |            0% |
| rust_read     |           53 |   1.2 |             76 |   3.8 |          0% |            0% |
| shell         |            3 |   0.1 |              0 |   0.0 |        100% |             - |

tool calls per cell — solved median 11, unsolved median 16
reached rust_gate at all — solved 42/43, unsolved 16/20

first tool called:
  solved    contract:42
  unsolved  contract:17

--- the split that matters ---
  solved                 n= 43  reached rust_gate 42/43 (98%)  median fill_fn 5
  wrote, never tested    n=  1  reached rust_gate 0/1 (0%)  median fill_fn 5
  wrote, tested, wrong   n= 16  reached rust_gate 16/16 (100%)  median fill_fn 5
  never wrote            n=  3  reached rust_gate 0/3 (0%)  median fill_fn 0
  >> 1 cell(s) wrote code and never ran the tests: heck-transform
  >> 3 cell(s) made no edit at all

cells with ZERO tool calls: solved 1, unsolved 3
```

### Terminal state of unsolved cells

```
terminal state of unsolved cells — qwen3-coder:30b

qwen3-coder:30b — 20 unsolved
   13 ( 65%)  spent all 5 edit attempts
    3 ( 15%)  stopped in thought, no edit
    3 ( 15%)  declared done, tests still red
    1 (  5%)  halted — compiler said the same thing 4x
```

### Failure taxonomy

```
20 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| misread contract         |     9 |  45% | T2,T3,T4     | glob-matches |
| damage then compound     |     4 |  20% | T3,T4        | glob-matches |
| gave up / never started  |     3 |  15% | T2,T5        | iterkata-par |
| type mismatch            |     2 |  10% | T3,T4        | glob-matches |
| wrong API reached for    |     1 |   5% | T4           | heck-transfo |
| repair thrash            |     1 |   5% | T5           | rctree-appen |

coverage: 20/20 classified

error codes seen (9 distinct, 27 occurrences):
  E0308:9  E0382:5  E0599:4  E0433:3  E0425:2  E0004:1  E0610:1  E0503:1  E0505:1
  borrow/lifetime codes: E0505:1
```


## qwen3-coder:30b — 2026-08-08 01:01 UTC — insitu+cold

93 valid cells — insitu 60, cold 33. Median 12 turns, 60s per cell. Collateral damage: 0 tests.
Source: 1786141912-qwen3-coder-30b-tooled.jsonl, 1786148816-qwen3-coder-30b-tooled.jsonl

### Solved by tier

| tier | insitu     | cold       |
|------|------------|------------|
| T1   | 9/9        | 9/9        |
| T2   | 7/12       | 9/9        |
| T3   | 5/12       | 3/3        |
| T4   | 6/12       | 6/6        |
| T5   | 13/15      | 6/6        |
| all  | 40/60      | 33/33      |

### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

| ref body lines | insitu     | cold       | units |
|---|---|---|---|
| 0-6 | 28/33 (85%) | 27/27 (100%) | 11 |
| 7-16 | 6/6 (100%) | 6/6 (100%) | 2 |
| 17-30 | 6/12 (50%) | -          | 4 |
| 31+ | 0/9 (0%)   | -          | 3 |

### Tool usage

```
qwen3-coder:30b: 93 cells with transcripts (73 solved, 20 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| call          |            0 |   0.0 |              2 |   0.1 |           - |          100% |
| cargo         |            1 |   0.0 |              0 |   0.0 |        100% |             - |
| contract      |           86 |   1.2 |             25 |   1.3 |          0% |            0% |
| exec          |            3 |   0.0 |              0 |   0.0 |        100% |             - |
| fill_fn       |          306 |   4.2 |             89 |   4.5 |          0% |            0% |
| grep          |           30 |   0.4 |             26 |   1.3 |          3% |           15% |
| ls            |           41 |   0.6 |              7 |   0.3 |          0% |           14% |
| outline       |            4 |   0.1 |              9 |   0.5 |          0% |            0% |
| read          |            7 |   0.1 |              2 |   0.1 |          0% |            0% |
| replace_fn    |           50 |   0.7 |             11 |   0.6 |          0% |            0% |
| rs            |            0 |   0.0 |              1 |   0.1 |           - |          100% |
| run           |            0 |   0.0 |              4 |   0.2 |           - |          100% |
| rust_gate     |          238 |   3.3 |             51 |   2.5 |          0% |            0% |
| rust_read     |           77 |   1.1 |             76 |   3.8 |          0% |            0% |
| shell         |            7 |   0.1 |              0 |   0.0 |        100% |             - |

tool calls per cell — solved median 11, unsolved median 16
reached rust_gate at all — solved 72/73, unsolved 16/20

first tool called:
  solved    contract:72
  unsolved  contract:17

--- the split that matters ---
  solved                 n= 73  reached rust_gate 72/73 (99%)  median fill_fn 5
  wrote, never tested    n=  1  reached rust_gate 0/1 (0%)  median fill_fn 5
  wrote, tested, wrong   n= 16  reached rust_gate 16/16 (100%)  median fill_fn 5
  never wrote            n=  3  reached rust_gate 0/3 (0%)  median fill_fn 0
  >> 1 cell(s) wrote code and never ran the tests: heck-transform
  >> 3 cell(s) made no edit at all

cells with ZERO tool calls: solved 1, unsolved 3
```

### Terminal state of unsolved cells

```
terminal state of unsolved cells — qwen3-coder:30b

qwen3-coder:30b — 20 unsolved
   13 ( 65%)  spent all 5 edit attempts
    3 ( 15%)  stopped in thought, no edit
    3 ( 15%)  declared done, tests still red
    1 (  5%)  halted — compiler said the same thing 4x
```

### Failure taxonomy

```
20 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| misread contract         |     9 |  45% | T2,T3,T4     | glob-matches |
| damage then compound     |     4 |  20% | T3,T4        | glob-matches |
| gave up / never started  |     3 |  15% | T2,T5        | iterkata-par |
| type mismatch            |     2 |  10% | T3,T4        | glob-matches |
| wrong API reached for    |     1 |   5% | T4           | heck-transfo |
| repair thrash            |     1 |   5% | T5           | rctree-appen |

coverage: 20/20 classified

error codes seen (9 distinct, 27 occurrences):
  E0308:9  E0382:5  E0599:4  E0433:3  E0425:2  E0004:1  E0610:1  E0503:1  E0505:1
  borrow/lifetime codes: E0505:1
```


---

# Predictions registered BEFORE models 5-7 ran (2026-08-07 ~23:55)

Written while gpt-oss:20b was at 46/60 and gemma4:12b, qwen3.6:35b-a3b and
devstral:24b had not started. Recorded because a prediction made after the data
is not a prediction, and this ladder has already had two "findings" that were
artifacts of the instrument.

Standing at the time — in-situ, complete models only:

| model | in-situ | >=17 lines | >=31 lines |
|---|---|---|---|
| qwen3:8b | 28/60 | 1/21 | 0/9 |
| qwen3-coder:30b | 40/60 | 6/21 | 0/9 |
| gpt-oss:20b | 33/45 so far | 6/15 | **3/9** |

## Clive's calls

**1. `qwen3.6:35b-a3b` will be the best of the lot.**
For: newest (2026-04-16), largest (36B), Qwen lineage is performing well here,
and its biggest generational gain was reported as Rust, +23.3 points.
Against: **256 experts at Q4_K_M**, the most quant-sensitive configuration in
the set — the existing note that 128-expert MoE is more quant-sensitive than
dense applies double. It also carries a 27-block **vision tower** it never uses,
inside the worst-fitting model here (23 GB on a 12 GB card). And its
`reasoning` flag was wrong until 20:05 today, so it has never run correctly
configured.
**Settled by:** beating qwen3-coder's 40/60 in-situ.

**2. `gemma4:12b` will surprise.**
For: her 26/60 was never a capability measurement. The wall clock killed **65%
of her cells including 15 she had already solved**, the output cap truncated
18% of failures, and the gate message was lying. All three are fixed, and she
is one of only two models with **zero CPU spill** (7.6 GB, 100% GPU).
Against: a general multimodal model, not a coder, and the smallest of the
remaining three.
**Settled by:** clearing 26/60 by a margin larger than the repeat-3 spread.

## Mine, so they can be wrong on the record too

- **gemma4 posts the largest delta against her own pre-fix score** of any model,
  and still does not top the table. Most of her old failures were budget, not
  capability, and removing a handicap cannot add skill.
- **qwen3.6 does not beat qwen3-coder**, and the reason is quantisation rather
  than capability — 8-of-256 routing at Q4 loses more per expert than 8-of-128.
  Refuted if it wins, and if it does, the quant-sensitivity note should be
  struck rather than kept.
- **`glob-matches-from` (73 lines) and `ordered-float-notnan-new` (4 lines) stay
  at 0/3 for every remaining model.** They are 0/9 and 0/9 so far across three
  very different models. A four-line function that nobody solves is a statement
  about the unit, not the models — that one should be re-read before the next
  sweep regardless of how this ends.

**None of these are acted on. They are here to be checked.**

## gpt-oss:20b — 2026-08-08 06:11 UTC — insitu+cold

66 valid cells — insitu 60, cold 6. Median 18 turns, 277s per cell. Collateral damage: 1 tests.
Source: 1786151111-gpt-oss-20b-tooled.jsonl, 1786169328-gpt-oss-20b-tooled.jsonl

> **Still running: cold.** That column covers only the units finished so far and will be superseded by a later section. Do not read it as a result.

### Solved by tier

| tier | insitu     | cold       |
|------|------------|------------|
| T1   | 9/9        | 6/6        |
| T2   | 12/12      | -          |
| T3   | 6/12       | -          |
| T4   | 6/12       | -          |
| T5   | 11/15      | -          |
| all  | 44/60      | 6/6        |

### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

| ref body lines | insitu     | cold       | units |
|---|---|---|---|
| 0-6 | 27/33 (82%) | 6/6 (100%) | 11 |
| 7-16 | 5/6 (83%)  | -          | 2 |
| 17-30 | 9/12 (75%) | -          | 4 |
| 31+ | 3/9 (33%)  | -          | 3 |

### Tool usage

```
gpt-oss:20b: 66 cells with transcripts (50 solved, 16 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| contract      |           28 |   0.6 |              9 |   0.6 |          0% |            0% |
| fill_fn       |          101 |   2.0 |             23 |   1.4 |          0% |            0% |
| find          |           35 |   0.7 |             23 |   1.4 |          3% |            4% |
| functions     |            3 |   0.1 |              0 |   0.0 |        100% |             - |
| grep          |           44 |   0.9 |             21 |   1.3 |          9% |            5% |
| ls            |           55 |   1.1 |             12 |   0.8 |          0% |            0% |
| open          |            2 |   0.0 |              2 |   0.1 |        100% |          100% |
| open?         |            0 |   0.0 |              1 |   0.1 |           - |          100% |
| open_file     |            7 |   0.1 |              0 |   0.0 |        100% |             - |
| outline       |            1 |   0.0 |              0 |   0.0 |          0% |             - |
| read          |          140 |   2.8 |             53 |   3.3 |          6% |            4% |
| replace_fn    |           58 |   1.2 |             13 |   0.8 |          0% |            0% |
| rust_find     |            0 |   0.0 |              2 |   0.1 |           - |          100% |
| rust_gate     |          122 |   2.4 |             15 |   0.9 |          0% |            0% |
| rust_read     |          235 |   4.7 |             57 |   3.6 |          1% |            5% |
| rust_search   |            1 |   0.0 |              0 |   0.0 |        100% |             - |
| search        |           34 |   0.7 |             64 |   4.0 |        100% |          100% |
| search?       |            1 |   0.0 |              1 |   0.1 |        100% |          100% |

tool calls per cell — solved median 19, unsolved median 17
reached rust_gate at all — solved 50/50, unsolved 6/16

first tool called:
  solved    ls:20  find:16  read:8  contract:5  search:1
  unsolved  find:7  ls:3  read:2  contract:2

--- the split that matters ---
  solved                 n= 50  reached rust_gate 50/50 (100%)  median fill_fn 2
  wrote, tested, wrong   n=  6  reached rust_gate 6/6 (100%)  median fill_fn 4
  never wrote            n= 10  reached rust_gate 0/10 (0%)  median fill_fn 0
  >> 0 cell(s) wrote code and never ran the tests
  >> 10 cell(s) made no edit at all

cells with ZERO tool calls: solved 0, unsolved 2
```

### Terminal state of unsolved cells

```
terminal state of unsolved cells — gpt-oss:20b

gpt-oss:20b — 16 unsolved
    9 ( 56%)  stopped in thought, no edit
    2 ( 13%)  output cap hit mid-message
    2 ( 13%)  declared done, tests still red
    2 ( 13%)  spent all 5 edit attempts
    1 (  6%)  wedged (no output)
       (3 message(s) across these cells hit the output cap)
```

### Failure taxonomy

```
16 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| gave up / never started  |    10 |  63% | T3,T4,T5     | arena-get-mu |
| misread contract         |     3 |  19% | T3           | hex-val |
| damage then compound     |     2 |  13% | T5           | iterkata-ded |
| wrong API reached for    |     1 |   6% | T4           | heck-transfo |

coverage: 16/16 classified

error codes seen (2 distinct, 5 occurrences):
  E0308:4  E0425:1
  borrow/lifetime codes: NONE — still unexercised
```


## gpt-oss:20b — 2026-08-08 07:26 UTC — insitu+cold

93 valid cells — insitu 60, cold 33. Median 17 turns, 230s per cell. Collateral damage: 1 tests.
Source: 1786151111-gpt-oss-20b-tooled.jsonl, 1786169328-gpt-oss-20b-tooled.jsonl

### Solved by tier

| tier | insitu     | cold       |
|------|------------|------------|
| T1   | 9/9        | 9/9        |
| T2   | 12/12      | 9/9        |
| T3   | 6/12       | 3/3        |
| T4   | 6/12       | 6/6        |
| T5   | 11/15      | 6/6        |
| all  | 44/60      | 33/33      |

### Solved by how long the reference body is

Cold twins reuse their in-situ gut patch for this line count — the twin is a
standalone rewrite of the same function, so the figure is the in-situ reference
body, not the twin's own.

| ref body lines | insitu     | cold       | units |
|---|---|---|---|
| 0-6 | 27/33 (82%) | 27/27 (100%) | 11 |
| 7-16 | 5/6 (83%)  | 6/6 (100%) | 2 |
| 17-30 | 9/12 (75%) | -          | 4 |
| 31+ | 3/9 (33%)  | -          | 3 |

### Tool usage

```
gpt-oss:20b: 93 cells with transcripts (77 solved, 16 unsolved)

| tool          | solved calls | /cell | unsolved calls | /cell | err% solved | err% unsolved |
|---------------|--------------|-------|----------------|-------|-------------|---------------|
| contract      |           40 |   0.5 |              9 |   0.6 |          0% |            0% |
| fill_fn       |          189 |   2.5 |             23 |   1.4 |          0% |            0% |
| find          |           41 |   0.5 |             23 |   1.4 |          2% |            4% |
| functions     |            3 |   0.0 |              0 |   0.0 |        100% |             - |
| grep          |           54 |   0.7 |             21 |   1.3 |          9% |            5% |
| ls            |           84 |   1.1 |             12 |   0.8 |          0% |            0% |
| open          |            2 |   0.0 |              2 |   0.1 |        100% |          100% |
| open?         |            0 |   0.0 |              1 |   0.1 |           - |          100% |
| open_file     |            7 |   0.1 |              0 |   0.0 |        100% |             - |
| outline       |            1 |   0.0 |              0 |   0.0 |          0% |             - |
| read          |          177 |   2.3 |             53 |   3.3 |          5% |            4% |
| replace_fn    |           80 |   1.0 |             13 |   0.8 |          1% |            0% |
| rust_find     |            0 |   0.0 |              2 |   0.1 |           - |          100% |
| rust_gate     |          212 |   2.8 |             15 |   0.9 |          0% |            0% |
| rust_read     |          296 |   3.8 |             57 |   3.6 |          1% |            5% |
| rust_search   |            1 |   0.0 |              0 |   0.0 |        100% |             - |
| search        |           36 |   0.5 |             64 |   4.0 |        100% |          100% |
| search?       |            1 |   0.0 |              1 |   0.1 |        100% |          100% |

tool calls per cell — solved median 16, unsolved median 17
reached rust_gate at all — solved 76/77, unsolved 6/16

first tool called:
  solved    ls:34  find:19  read:13  contract:8  search:1  rust_read:1
  unsolved  find:7  ls:3  read:2  contract:2

--- the split that matters ---
  solved                 n= 77  reached rust_gate 76/77 (99%)  median fill_fn 2
  wrote, tested, wrong   n=  6  reached rust_gate 6/6 (100%)  median fill_fn 4
  never wrote            n= 10  reached rust_gate 0/10 (0%)  median fill_fn 0
  >> 0 cell(s) wrote code and never ran the tests
  >> 10 cell(s) made no edit at all

cells with ZERO tool calls: solved 1, unsolved 2
```

### Terminal state of unsolved cells

```
terminal state of unsolved cells — gpt-oss:20b

gpt-oss:20b — 16 unsolved
    9 ( 56%)  stopped in thought, no edit
    2 ( 13%)  output cap hit mid-message
    2 ( 13%)  declared done, tests still red
    2 ( 13%)  spent all 5 edit attempts
    1 (  6%)  wedged (no output)
       (3 message(s) across these cells hit the output cap)
```

### Failure taxonomy

```
16 unsolved cells with failure records, in /home/clive/Documents/Projects/rust-gate/bench/results/ladder

| failure class            | cells | %    | tiers        | example unit |
|--------------------------|-------|------|--------------|--------------|
| gave up / never started  |    10 |  63% | T3,T4,T5     | arena-get-mu |
| misread contract         |     3 |  19% | T3           | hex-val |
| damage then compound     |     2 |  13% | T5           | iterkata-ded |
| wrong API reached for    |     1 |   6% | T4           | heck-transfo |

coverage: 16/16 classified

error codes seen (2 distinct, 5 occurrences):
  E0308:4  E0425:1
  borrow/lifetime codes: NONE — still unexercised
```

