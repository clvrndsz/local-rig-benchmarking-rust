# Restart notes

Written at the point of stopping. Everything here was measured, not reasoned
about; where a claim rests on one run it says so.

**Read `PROJECT.md` first** for what the system is and why. This file is state,
findings, and what to do next.

Last session: **2026-08-08 12:00**.

---

## STATE, 2026-08-08 12:00 — read this before touching anything

**The sweep has still not started, and the reason is good.** Diagnosing the
digest turned up two defects in the harness itself, both upstream of it, both
present in every number in `BASELINE-frozen.json`. They are fixed. The digest
was never the problem.

### The scorer could not recognise a correct answer

`cargo test` names a doc test after the line its doc comment starts on
(`doc::src/lib.rs - decode (line 294)`). `attributed` was computed at the
`answers` tag. **Fill the gutted function with a body of a different line count
and every doc comment below it shifts, renaming those tests**, so they can never
match and a green crate scores short.

- `hex-val`'s kept "8/11" crate runs **27/27 green**. The three misses were
  `decode`, `decode_in_slice` and `decode_to_slice`, each off by one line.
- **11 of the 76 recorded ladder failures were green crates**, failed solely
  this way.
- All seven `ordered-float-notnan-new` cells that "reached 27/28 and lost it"
  were correct, one line-numbered doc test short. That unit was never the
  4-line mystery — it was solved **7 times out of 9**.

Fixed in `test-names.mjs::tallyAttributed`, used by `cell-lib.mjs` and both
scoring blocks in `ladder.mjs`. **Exact names first, position only as a
fallback.** Stripping the line number outright is too lossy and the floor check
caught it: `ordered-float` has three doc tests called `NotNan` (lines 1208,
1219, 1236), two of which fail gutted and are attributed while the third passes
and is not. Collapsed into one bucket the passing one satisfies an attributed
slot, and the do-nothing floor read **1/28 instead of 0**. So a test is resolved
by its exact name whenever that name is in the results at all; only a name in
NEITHER the pass nor the fail set has actually drifted, and only those are
matched by position within their canonical group. Doc comments never reorder, so
the k-th `decode` in line order is the k-th `decode` in the reference.

An intermediate theory — that those doc tests were *phantom attributions* that
never exercised the function — was wrong, and `bench/units.toml` was edited and
reverted on the strength of it. They fail gutted; they are genuinely attributed.
**`node bench/ladder.mjs --dry` is what caught both the bug and the bad fix.
Run it after any change to scoring.** It now reports: floor verified, every unit
0/N untouched, all 20.

### `rust_gate` told a green crate it had failed, two thirds of the time

Passing gates print nothing in `--format model`, so a crate whose only fault was
formatting came back as a bare `RESULT: FAIL`.

```
431  59.9%  fmt:FAILED                  <- green by the scorer, reported FAIL
 43   6.0%  fmt:FAILED+clippy:FAILED    <- green by the scorer, reported FAIL
 66   9.2%  (ALL PASS)
474 of 719 gate calls = 66% reported FAIL on a crate whose tests all passed
```

The prompt says *"You are done when `rust_gate` reports the test gate passing"* —
a line that only ever appeared when fmt and clippy passed too. **The stated
success condition was unobservable.** In the smoke chain, attempt 2 edit 4 was
the correct `hex-val` answer; the gate said FAIL over a trailing space in a
comment, and three attempts went on re-sending it.

Three causes, all fixed:

| cause | fix |
|---|---|
| passing gates invisible | `report.rs` now always emits `gates: policy ok, fmt FAILED, check ok, test ok (27 passed), clippy ok` |
| the model's own body unformatted | **format on save** in `fill_fn`/`replace_fn` — rustfmt through a probe wrapper, scoped to the body, falling back to the text as sent |
| bodies indented to a flat 4 | `fill_fn` now indents to the target's real nesting. **9 of the 20 units are `impl` methods**, whose bodies belong at 8 — those cells failed the fmt gate by construction |

Trailing-whitespace stripping was measured and rejected: of 344 recorded bodies
rustfmt changes, only 16 differ by whitespace alone. It has to be the real
formatter. The probe succeeds on 95.8% of 521 recorded bodies; the 22 failures
are unparseable and could not have compiled either.

**The fixture itself is dirty, and the gate used to bill the model for it.**
Three reference crates fail rustfmt in files no unit touches (textwrap 11
diffs, iterkata 4, arena 2) and three fail clippy (rctree 9, textwrap 5,
glob 4). `rust-gate` already had a `--baseline` mechanism for exactly this, and
the bench was not using it; `run_fmt` did not support it at all. Now:
`write_baseline` records unformatted files as `fmt:<path>` keys, `run_fmt`
suppresses them, and `retry.mjs`/`ladder.mjs` write `.rg-baseline.json` into the
crate **after reset+gut** — the state the model actually inherits — which the
extension picks up automatically. On the gutted `iterkata` the gate went from
`fmt FAILED` plus noise to exactly two true statements: the `todo!` placeholder
and the 4 failing attributed tests.

**`cargo fmt --all` is NOT the way to do format-on-save here.** Because those
crates are already dirty, formatting the file would rewrite code the model never
touched — including tests living in the same file, which the tamper check scores
as zero. Hence body-scoped only: rustfmt sees the body inside a probe wrapper
and nothing else in the crate can move.

### The baseline, re-scored

`bench/BASELINE-rescored.json` — same runs, **re-scored not re-run**, produced by
`bench/rescore-baseline.mjs`. `BASELINE-frozen.json` is untouched and remains the
raw record.

| model | in-situ recorded | corrected |
|---|---|---|
| qwen3:8b | 28/60 | **31/60** |
| qwen3-coder:30b | 40/60 | **45/60** |
| gpt-oss:20b | 44/60 | **47/60** |

Ranking holds, the coder/gpt-oss gap halves. `hex-val` 1/3 -> 3/3 and
`ordered-float-notnan-new` 0/3 -> 3/3 for qwen3-coder. A cell is corrected only
when every `attributed_failing` entry is a line-numbered doc test AND
`collateral_broken` is 0 AND it compiled AND tests were untampered — sufficient,
because a renamed doc test that genuinely failed would have landed in collateral
under its new name.

### Smoke test — ALL CHECKS PASSED, 2026-08-08 12:00

`bash $J/smoke.sh`, qwen3-coder:30b. Three units now, not two: `hex-val` is the
REGRESSION check (it was only ever "hard" because of the two bugs) and
`rctree-append` is the hard unit that exercises the digest chain.

```
A  iterkata-sum-of-evens   4/4  SOLVED attempt 1   1 edit    29s  finished
B  hex-val                11/11 SOLVED attempt 1   4 edits  178s  finished
C  rctree-append
   [a1] 0/9  compiles=false  KEPT  6 edits (6 new)  seed    0 tok  201s  budget-fn
   [a2] 9/9  compiles=true   KEPT  2 edits (2 new)  seed 4874 tok   95s  finished
   SOLVED on attempt 2
```

`hex-val`, same model and unit, against the pre-fix chain:

| | before | after |
|---|---|---|
| attempts | 4 | **1** |
| edits | 19 | 4 |
| wall | 732s | 178s |
| result | 8/11 `solved=false` | **11/11 `solved=true`** |
| stop | `stale` (chain gave up) | `finished` (model concluded) |

**The first evidence FOR the digest, and it is n=1.** `rctree-append` attempt 1
spent its whole budget and left the crate NOT COMPILING; attempt 2 opened on a
4,874-token seed and solved it in 2 edits and 95 seconds. The rescored baseline
has this unit at 1/3 for this model, so one solve is inside the noise. It is a
datapoint consistent with the mechanism working, not proof of it.

Every gate call in the run carried a `gates:` line, and no fmt failure appeared
in either rustfmt-clean crate — format-on-save and the baseline both hold in a
live run.

### The digest, revisited

Its four leads resolve as: it was read, and then overridden by a gate that
reported a correct answer as a failure. Two real defects of its own, fixed:

- **Elision removed exactly what differed.** `ELIDE` was 12 against a median body
  of 8 and p90 of 33, cutting the middle out of 30.4% of bodies — and on
  `hex-val` every body shared its head and its `Ok(...)` tail, differing only in
  the error path that got cut. Now 40, so **5.9%** are touched, and
  near-duplicates render as a diff naming the changed lines.
- **It asserted every entry "did not succeed"** while 46.1% of edits have no
  `rust_gate` after them and showed only `cargo check passed`. It now says what
  is and is not known per entry.
- It now also states **what is in the file right now** — after a rollback the
  next attempt opens on a body the list calls a failure.

Sizes measured over 93 simulated 5-attempt chains: median 2,373 tok, p90 6,183,
**max 11,114** under a 12k ceiling. Removing elision outright was tried and is
wrong — `glob-matches-from` went to 35,688 against a 32,768 window. The ceiling
shrinks bodies first, then long diffs, and only last drops the RECORDS of
superseded attempts. **No diagnostic is ever rewritten or cut mid-message.**

### Model preflight, 2026-08-08 — three never-run models, one cell each

One attempt on `hex-val`, `--max-edits 4 --timeout 420`. This cost 9 minutes and
removed two models from a 16-hour run.

| model | wall | edits | result | why |
|---|---|---|---|---|
| **qwen3.6:35b-a3b** | 142s | — | **SOLVED 11/11 attempt 1** | keep — beat qwen3-coder on the same cell |
| gemma4:12b | 364s | **0** | 0/11 | drop |
| devstral:24b | 45s | **0** | 0/11 | drop |

**gemma4:12b reasons itself to a halt.** Turn 4 was 9,190 output tokens and
24,630 characters of thinking, `stopReason: "stop"`, and **no tool call** — it
ended on an intention ("I'll use a small helper to find the value of a hex
digit") rather than an action. It had read the call sites correctly early on
(`val(data, 2 * i)`), then 20k characters later re-derived them from memory as
`val(data, i)` and concluded `index: 2 * idx + j`, double-counting, when `idx`
is already a byte offset and the answer is `idx + j`. **It got the fact right by
reading and then lost it by re-deriving** — which is the case the digest exists
for, except no tool reaches a model that never edits. Also a live demonstration
that `maxTokens` is not enforced: 9,190 output tokens in one turn.

**devstral:24b writes tool calls as prose.** It emitted
```` ```json {"name":"contract","arguments":{...}) ```` ````
as message TEXT instead of through the tool-call channel, malformed closing
included. Probably an ollama chat-template problem rather than the model, and
worth revisiting — but not worth blocking a sweep on.

**The rule this establishes.** `ollama show` reporting `tools` is NECESSARY AND
NOT SUFFICIENT. It was true for gemma4 and devstral, both of which produce zero
edits. Metadata has now lied about capability three times (deepseek reported a
healthy 42.7 tok/s and failed 93 cells). **The only check that works is running
one real cell and looking for a structured `toolCall` in the transcript.** Nine
minutes, before every sweep, for every model that has not run.

### The sweep now running

`bash $J/run-sweep-ab.sh`, launched 2026-08-08 05:59, under `nohup`.
4 models x 8 units x 3 reps x 2 chain shapes = 192 chains, ~16h estimated.

The two shapes are **budget-matched at 8 compiler round-trips**:

- `FLAT8` — `--attempts 8 --max-edits 1`. Eight sessions of one edit. Context
  never grows; the digest carries everything.
- `WIDE2` — `--attempts 2 --max-edits 4`. Two sessions of four. Context grows
  within a session, the digest compacts between.

`--no-stop-if-stale` on BOTH, deliberately: that guard halts a chain when an
attempt adds no new body, and at one edit per attempt a single repeat forfeits
the remaining budget while at four edits all four must repeat. Left on it would
truncate `FLAT8` far more often and the arms would not really be matched.

**A follow-on is QUEUED** (`$J/run-gemma26-followon.sh`, log `$J/gemma26.log`).
It idles until the main sweep exits, then preflights **gemma4:26b-a4b-it-qat**
(15 GB, 25.2B params, 4B active, pulled 2026-08-08) on one cell and runs its 48
chains ONLY if an edit actually lands. It cannot run alongside the sweep: the box
is 15 GB RAM with a 12 GB RTX 3060, so two large models thrash, both runs drive
the same `bench-work` crates, and the sweep is measuring wall time, which any
co-tenant would corrupt.

The 26b is Clive's question: is the 12b's reason-then-stop failure the dense
model, or the whole gemma4 family? The 26b carries the same `thinking`
capability, so it is a real question and not a formality.


Read partial results at any time with `node $J/sweep-report.mjs` — it answers
"which model" and "which shape, per model" from whatever has landed.

**Why 8 edits and why both shapes.** The earlier 5-vs-25 comparison could not
separate the two variables. Budget-matched at 8, on one rep of three units, the
shapes tied exactly — same two units solved, same one missed, 47s per edit in
both arms. Wall clock tracks EDITS, not sessions, so "5 interactions instead of
25" does not by itself save time. That tie is what this sweep has the sample
size to confirm or overturn.

### The frontier blocker: `contract` shows 4 tests and calls it the specification

Found 2026-08-08 while asking whether the new stack solves anything the old one
could not. Answer: it converts flaky solves into reliable ones
(`rctree-append` 1/3 -> 3/3, `semver-numeric-identifier` 1/3 -> 3/3 under WIDE2)
but it does **not** move the frontier. `textwrap-dedent` lands on **exactly** 8/15 on every rep of both configs.
(`glob-matches-from` was quoted here as a fixed 12/15; that was a MAX across
reps and is corrected below — it ranges 0-12.)

`testsFor(fnName, sources, limit = 4)` caps at four, in file order.
`src/indentation.rs` declares TEN `dedent` tests:

```
dedent_empty                            shown
dedent_multi_line                       shown
dedent_empty_line                       shown
dedent_blank_line                       shown
dedent_whitespace_line                  CUT
dedent_mixed_whitespace                 CUT   <- tabs
dedent_tabbed_whitespace                CUT   <- tabs
dedent_mixed_tabbed_whitespace          CUT   <- tabs
dedent_mixed_tabbed_whitespace2         CUT   <- tabs
dedent_preserve_no_terminating_newline  CUT
```

Every test involving a tab sits past the cutoff. `tests/indent.rs` adds
`test_roundtrip_{spaces,tabs,mixed}`; `rustFiles` does walk `tests/`, but sorted
order fills all four slots from `src/indentation.rs` first, so the integration
file is never reached.

The unit is graded on 15 attributed tests. The prompt tells the model:

> Those tests are the specification — read them before writing anything.
> **Do not go hunting for tests yourself.**

So the harness shows a truncated spec, forbids looking further, and grades on
the full one. **This is the `all gates passed` defect again** — a tool asserting
something untrue. `contract` says "the tests that specify this function" and
returns a subset. It cost 53% of one model's failures last time.

`glob-matches-from` is the same shape: the three it never passes are
`require_literal_leading_dot`, `require_literal_separator` and
`test_recursive_wildcards` — all `MatchOptions` flags and `**` semantics.

**FIXED 2026-08-08 10:00.** `selectTests()` replaces `.slice(0, 4)`:

- **A token budget, not a count** (`RUST_FILL_TEST_TOKENS`, default 2500). The
  constraint is real even though the old number was wrong — gpt-oss:20b runs at
  a p90 of 32,226 against a 32,768 window and dies at exactly 32,768, so
  "show everything" would tip more of its cells into context death. Measured
  cost of everything: 747 tok `arena-remove`, 908 `dedent`, 1,427
  `rctree-append`, 2,236 `ordered-float`. The old cap was saving 500-1,400
  tokens of a 32,768 window and costing the frontier.
- **Selected for difference, not file order.** Greedy on lowest word-overlap
  with what is already chosen, so a tab case beats a fourth space case.
- **Whatever does not fit is REPORTED** — "N further tests were not included",
  "treat these as examples of the contract, not the whole of it". A model told
  its spec is complete when it is not is the `all gates passed` defect again.

Verified on the unit that motivated it. `dedent` now returns **13 tests, 910
tokens**, up from 4, including every tab case AND `tests/indent.rs`
integration tests that the file-order cap could never reach:

```
## tests that exercise `dedent` (13)
   dedent_empty
   test_roundtrip_spaces            <- different file, previously unreachable
   dedent_tabbed_whitespace         <- tabs
   dedent_multi_line
   dedent_mixed_whitespace          <- tabs
   dedent_mixed_tabbed_whitespace   <- tabs
   ...
```

Note the ordering interleaves files and shapes rather than walking the
directory — that is the diversity selection working.

**THE SPEC WAS NOT THE BINDING CONSTRAINT ON `textwrap-dedent`. Tested and disproven, 2026-08-08 11:00.**

The prediction above was that the 8/15 ceiling came from the 4-test cap hiding
every tab case. `contract` now delivers 13 tests and 1,160 tokens including all
four tab tests and the three `tests/indent.rs` roundtrips. qwen3-coder:30b, two
attempts, eight edits, scored **7/15 — one BELOW the old ceiling** — and attempt
2 read the contract and made no edit at all.

What it wrote with the full spec in front of it:

```rust
.map(|line| line.chars().take_while(|c| c.is_whitespace()).count())
```

Counting whitespace CHARACTERS without distinguishing tabs from spaces, which is
precisely what `dedent_mixed_whitespace` and `dedent_tabbed_whitespace` specify
against. The string "tab" does not appear anywhere in its body. It also lost
`dedent_empty_line`, which it used to pass — hence 7 rather than 8.

So the information arrived and went unused. **The ceiling is a model limit on
this unit, not an information limit.** Fixing the cap was still right — a tool
must not call a partial spec complete, and that defect is the `all gates passed`
pattern — but it buys reliability and honesty, not reach. Do not expect the
`contract` work to move any frontier unit; if `textwrap-dedent` or
`glob-matches-from` is to be solved, something other than more tests is needed.

One observation worth a second look rather than a conclusion: attempt 2 made
ZERO edits after reading a 13-test contract, where the 4-test version always
produced edits. A larger spec discouraging an attempt is plausible and
unmeasured. n=1.

**CORRECTION: only `textwrap-dedent` ever had a deterministic ceiling.** The
claim that `glob-matches-from` sat at exactly 12/15 was a MAX across reps read
as if it were a fixed value. Per-rep bests, pre-fix, qwen3-coder:

```
textwrap-dedent   FLAT8  8, 8, 8      WIDE2  8, 8, 8     <- genuinely fixed
glob-matches-from FLAT8  0, 9, 12     WIDE2  7, 12, 9    <- range 0-12
heck-transform    FLAT8 50, 0, 78     WIDE2 54, 40, 92   <- range 0-92
```

`heck-transform` swings from 0 to 92 of 128 between reps of the same
configuration. Any single run of it says nothing at all. The post-fix smoke got
12/128, which is inside that range and is therefore NOT evidence the macro-table
fix hurt — nor that it helped.

**The one real signal from the post-fix smoke is narrower and more interesting.**
Pre-fix WIDE2 on `textwrap-dedent` went `7 -> 8` on all three reps: attempt 1
scored 7, attempt 2 always edited and improved it to 8. Post-fix, with contract
grown from 4 tests to 13, attempt 1 again scored 7 and **attempt 2 made ZERO
edits** — it called `contract`, read the file twice, and ended its turn.

So the hypothesis worth testing is not "does more spec help the model solve" but
**"does more spec make it less likely to attempt at all"**. n=1 against a
3-for-3 pre-fix pattern. The sweep has the reps to settle it; watch the count of
attempts that end with zero edits, per configuration.

**The sweep was RESTARTED for this.** qwen3-coder:30b had finished all 48 of its
chains under the old 4-test cap (05:59-09:47) and that run is archived at
`$J/prefix-control/manifest-pre-contract-fix.tsv`. Re-running it with the fix
makes it a clean before/after of the contract change on a complete model — so
the 3h48m is a control, not waste. `textwrap-dedent` and `glob-matches-from`
are the units to watch: both sat on a deterministic ceiling (8/15 and 12/15 on
every rep of every config), so any movement is unambiguous.

### Next

1. **The sweep is RUNNING** (launched 2026-08-08 05:59, `$J/run-sweep-ab.sh`,
   nohup, log at `$J/sweep.log`). Do not start a second one — ollama serves one
   model at a time. Read partial results with `node $J/sweep-report.mjs`.
   Compare per unit against `bench/BASELINE-rescored.json` (and
   `BASELINE-frozen.json` for the raw record), remembering the baseline was
   measured at a 5-edit single-session budget, not 8.
2. Re-run `bash $J/smoke.sh` after any driver change, and
   `node bench/ladder.mjs --dry` after any change to SCORING. The floor check
   caught both the doc-test bug and a wrong fix for it.
3. The unit list in `run-retry.sh` is unchanged, deliberately, so the per-unit
   A/B still lines up. But with the scorer fixed, `hex-val`,
   `ordered-float-notnan-new` and `arena-remove` are all 3/3 for qwen3-coder —
   no headroom left on those for that model. Worth swapping for harder units if
   the question becomes "how good can the harness get" rather than "did this
   change help".
4. A win is still **not attributable** to any single change: the retry loop, the
   digest, best-so-far, format-on-save, the gate summary and the gate baseline
   all went in together, by Clive's explicit call that instrument quality beats
   experimental purity. The ablation, if wanted, is `--attempts 1`, which
   disables the retry loop and leaves every tool change in place.

### The chain shape is settled: WIDE2 is the default

229 chains, 5 models, 8 units, 3 reps, the two shapes budget-matched at 8
compiler round-trips.

```
        solves        wall     s/edit
FLAT8   69/120 (58%)  33.9 h    318
WIDE2   61/109 (56%)  11.3 h    125
```

**Same solve rate for a third of the wall.** Per model the gap is wider still —
qwen3.6 878 min against 233, gemma4:26b 494 against 94, gpt-oss 209 against 95.
FLAT8 pays model startup and crate re-reading eight times instead of twice and
buys nothing for it. `bench/retry.mjs` now defaults to `--attempts 2
--max-edits 4`.

**FLAT8 also loses on the axis it was built to win, which was the surprise.** It
exists to stop context growing by never iterating in-session. It does — and the
DIGEST grows across eight attempts instead. For verbose models that is worse
than the in-session growth it replaced:

```
                   FLAT8 length-stops   WIDE2 length-stops   peak input
qwen3.6:35b-a3b        69/111 (62%)          18/34 (53%)        32,765
gemma4:26b             32/86  (37%)           4/16 (25%)        32,735
gpt-oss:20b             3/72  ( 4%)           5/37 (14%)        32,709
qwen3-coder:30b         0/129                 0/36              28,586
qwen3:8b                0/155                 0/43              23,966
```

qwen3.6 loses **62% of its FLAT8 sessions** to the 32,768 wall and still solves
29/48, which says something about the model and nothing good about the shape.

**gpt-oss is the exception and the reason to keep FLAT8 available.** It is the
one model whose context pressure comes from its own reasoning rather than from
the seed — 4% deaths under FLAT8 against 14% under WIDE2 — and the only one
where FLAT8 wins on solves, 19/24 against 16/24. Reach for `--attempts 8
--max-edits 1` for that profile; otherwise the default.

**Caveats.** gpt-oss's +3 is one unit's worth of reps and is not significant on
its own. gemma4:26b's WIDE2 arm was still finishing at 229/240, so its
comparison is incomplete.

**Untested and worth a look:** the middle, `--attempts 3 --max-edits 3` — enough
in-session iteration to repair a compile error without a whole round-trip, few
enough attempts that the digest does not balloon. Neither arm here tests it.

**Resolves OPEN ISSUE 1.** gpt-oss did not collapse under the larger contract:
3 length stops in 72 FLAT8 sessions, 5 in 37 WIDE2, against a p90 of 25,235 and
28,407. Its 35/48 is a real model result, not an artifact of a blown window.

## OPEN ISSUES — opened 2026-08-08, to be worked after the sweep lands

Ordered by how much damage each can do. Numbers are pointers to evidence, not
opinions; every one of these is reproducible from what is already on disk.

### 1. The contract fix may have broken gpt-oss, and it will look like the model

Showing every test grew the input substantially on half the sweep units:

```
heck-transform     260 -> 2,275 tok   (+2,015)
rctree-append      933 -> 1,949       (+1,016)
textwrap-dedent    549 -> 1,160         (+611)
arena-remove       748 -> 1,260         (+512)
hex-val, semver, glob, ordered-float:  unchanged
```

`gpt-oss:20b` has **five recorded `length` stops at exactly 32,768** and an old
p90 of 32,226. WIDE2 sessions were observed peaking at **31,757** on
qwen3-coder, which carries ZERO reasoning tokens; gpt-oss carries a lot. So up
to 2k tokens were added to the input of the one model already dying at the
window, immediately before running it.

**Watch:** `length` stops in the gpt-oss arm, and input-token peaks per session
(`message_end.usage.input`, see `$J/ctxgrow.mjs`).
**Fix if it fires:** lower `RUST_FILL_TEST_TOKENS` for that model only, and say
so — it costs comparability with the other four.
**Do not** read a gpt-oss collapse as a model result until this is excluded.

### 2. The digest is still not proven

Three good anecdotes on 2026-08-08 — `rctree-append` twice and `hex-val` once,
the best being a chain that left the crate NOT COMPILING for three attempts and
then solved it in ONE edit from a 9,991-token seed. That is suggestive and it is
not a measurement.

**The ablation is `--attempts 1`**, which disables the retry loop while leaving
every tool change in place. It has never been run. Until it is, "the digest
helps" is an anecdote.

### 3. Nothing moves the frontier and the cause is now unknown

`textwrap-dedent`, `glob-matches-from`, `heck-transform`: unsolved by every
model on both stacks. The spec-starvation theory was tested and DISPROVEN for
textwrap — shown all 13 tests including four tab cases, qwen3-coder wrote
`.take_while(|c| c.is_whitespace()).count()` and never mentioned a tab.

Related and unexplained: **`heck-transform` swings 0 to 92 of 128 between reps
of an identical configuration.** A unit that varies that much is telling us
something about the harness or the unit, not about the model. Start there.

### 4. Harness debt that has already cost a restart

- **Two copies of `runGate` and `baselineArgs`**, in `rust-fill.ts` and
  `rust-agent.ts`. The tier=full `rust_gate` tool lives in one and `fill_fn`
  gates from the other. Patching one and not the other on 2026-08-08 left half
  the gate calls unbaselined and cost a sweep restart. They must be extracted
  or checked.
- **`bench/extensions/` can drift from `~/.pi/agent/extensions/`.** Identical as
  of the commit; nothing enforces it. A `diff` in the audit would do.
- **`ladder.mjs` still carries its own copies** of scoring and reset logic
  beside `cell-lib.mjs`.
- **`maxTokens` is not enforced.** gemma4:12b emitted 9,190 output tokens in one
  turn from a model declared far lower.

### 5. The audit claims a check it does not have

`audit-harness.mjs` documented a SPEC check — contract coverage against
attributed count — and never implemented it. That is precisely the gap that hid
both contract bugs, and it was missing from the tool built to catch such gaps.
The header now says NOT YET IMPLEMENTED. Writing it needs a real `contract`
call, so it wants the tool extracted from the pi extension so it can be invoked
without a model.

### 6. Two models parked; one is probably a cheap fix

- **`devstral:24b`** emits tool calls as PROSE in a json code fence, malformed,
  rather than through the tool-call channel. That smells like an ollama chat
  template rather than the model. Nobody has looked. It is 14 GB of a capable
  coding model sitting unused.
- **`gemma4:12b`** over-reasons into silence. Excluded by choice, not a bug to
  fix. The MoE `gemma4:26b-a4b-it-qat` solves `hex-val` in ONE edit, so the
  failure was the dense model, not the family.

### 7. A win from this sweep is not attributable to any single change

The baseline was measured on the old scorer, the old gate, the old contract, at
5 edits in ONE session. The sweep runs a fixed scorer, an honest gate, a
baselined fixture, format-on-save, a full contract, and 8 edits across two
chain shapes. Every conclusion has to carry that caveat. This was an explicit
choice — instrument quality over experimental purity — not an oversight.

### 8. The complexity wall is higher-order signatures, not length

Full sweep, 5 models x 8 units x 3 reps x 2 shapes. Two units are never solved
by anything:

```
glob-matches-from    0/30    every model, both shapes, old stack and new
heck-transform       1/30    one gpt-oss cell
```

Length is NOT the discriminator. Reference body sizes:

```
heck::transform          91 lines   NEVER SOLVED
glob::matches_from       84 lines   NEVER SOLVED
--------------------------------------------- the wall sits here
textwrap::dedent         56 lines   gpt-oss 6/6, gemma4:26b 3/3
semver::numeric_id       29 lines   3/3 on three models
rctree::append           28 lines   3/3 on three models
```

A 56-line function is solved reliably; 84 and 91 never are. What changes is
what the parameters ARE:

- Everything solved takes **plain data** and **returns a value**.
- Both walls take **behaviour or consumable state** and produce results by
  **side effect**:
  - `fn transform<F, G>(s, mut with_word: F, mut boundary: G, f: &mut fmt::Formatter) -> fmt::Result where F: FnMut(...), G: FnMut(...)`
  - `fn matches_from(&self, mut follows_separator: bool, mut file: std::str::Chars, i, options: MatchOptions) -> MatchResult`

Two `FnMut` closures; a `Chars` iterator taken by value; a recursive custom
enum. This matches the failure distribution in `DECOMPOSITION-SPEC.md`, written
2026-08-07: long bodies fail on **names and shapes** (E0609 no-such-field x16,
E0599 no-such-method x8, E0425 not-in-scope x6) and NEVER on truncation. A
closure type and a consumed iterator are exactly "shape" problems.

**Testable next step:** add a mid-length unit (30-50 lines) that takes a closure.
If it fails, the wall is higher-order signatures and length is a red herring. If
it passes, the two walls are something else and this hypothesis is dead.

### 9. Decomposition is BUILT and essentially never used — 0.2%

`bench/DECOMPOSITION-SPEC.md` (2026-08-07) proposed four changes to make short
functions reachable. **All four shipped:** `fill_fn` takes `helpers`, the budget
is per-function with a cell ceiling, the attempt message reports both numbers,
and `contract` shows neighbouring functions as crate idiom.

**Its experiment was never run, and the capability is dead on arrival:**

```
fill_fn calls across every retry transcript : 1,147
    ...of which supplied helpers            :     2   (0.2%)
total helper functions ever written         :     2
```

So "decomposition does not help" has NOT been tested. Decomposition has barely
been attempted. Before running that experiment, understand why it is unused:

- **The prompt never mentions helpers exist.** `prompt-unit-insitu.md` walks the
  model through `contract` -> `fill_fn` -> `rust_gate` and says "supply only the
  statements that go inside the braces". A model following those steps literally
  has no reason to know the parameter is there.
- The only place it is surfaced is the tool schema description, which reads
  "Use them to keep the body short" — instruction-shaped, and this project has
  measured instruction-shaped guidance failing every single time.

The information-shaped move is to state the capability as a fact about the
tool rather than as advice about what to do, and to check whether usage moves at
all before concluding anything about decomposition itself.

**The spec also predicted today's result and should be read before touching
this.** Its Known Risk section, written before any of these models ran:

> Decomposition makes ownership HARDER in Rust, not easier. `glob::matches_from`
> (recursive, shared mutable `follows_separator`, a cloned iterator) is the unit
> where this should bite first. If the long band improves everywhere except
> `glob-matches-from`, that is the reason and it is not a bug.

`glob-matches-from` is 0/30. It called it exactly.

**Where the Rust type-thinking angle fits.** `~/.agents/skills` carries
`rust-design` (type-driven design: generics vs trait objects, error types) and
`rust-plan` (compile a skeleton before implementing). Neither is wired into the
bench prompt or tools. If decomposition is to be tried seriously, the question
is whether a *planning* step that fixes the type shape first — what each helper
borrows versus owns, which is precisely where the spec predicts trouble — beats
handing the model a `helpers` array it does not know it has.

### Also worth watching in this sweep

**Does a bigger contract make the model less likely to try?** Pre-fix WIDE2 on
`textwrap-dedent` went `7 -> 8` on all three reps: attempt 2 always edited and
improved. Post-fix, with contract at 13 tests instead of 4, attempt 2 called
`contract`, read twice, and made **ZERO edits**. n=1 against a 3-for-3 pattern.
Count attempts ending with zero edits, per configuration.

---

## SUPERSEDED — state at 2026-08-08 03:00

Kept for the record. Its headline finding, "the digest looks unhelpful", was
correct about the symptom and wrong about the cause: the chain landed on a
CORRECT `hex-val` body on attempt 2 and the harness scored it 8/11 and reported
it as FAIL. Read the section above first.

**The 7-model sweep is STOPPED.** Three models finished and are frozen as the
control. The new retry stack is BUILT, INSTALLED and mid-verification. A smoke
test may still be running — check before starting anything:

```
ps -eo pid,cmd --no-headers | awk '/retry\.mjs|run-retry|smoke\.sh|mariozechner/ && !/awk/'
```

### What is banked

`bench/BASELINE-frozen.json` — per-unit, pre-change, **this is the control and
the only thing that can show the new stack is better**. Do not regenerate it.

| model | in-situ | cold | >=17 lines | >=31 lines |
|---|---|---|---|---|
| qwen3:8b | 28/60 | 25/33 | 1/21 | 0/9 |
| qwen3-coder:30b | 40/60 | 33/33 | 6/21 | 0/9 |
| **gpt-oss:20b** | **44/60** | 33/33 | **12/21** | **3/9** |

- `deepseek-coder-v2:16b` — **cannot run**, no tool-calling capability.
- `gemma4:12b`, `qwen3.6:35b-a3b`, `devstral:24b` — **never ran**. No baseline
  and, since the old harness is superseded, probably never will have one.

### What is installed (was NOT during the baselines)

| file | change |
|---|---|
| `~/.pi/agent/extensions/rust-fill.ts` | `fill_fn` accepts `helpers`; char-literal fix; `contract` returns neighbouring functions; attempt message reports per-function AND per-cell budget |
| `bench/ladder.mjs` | budget per FUNCTION with a cell ceiling; stop reasons split `budget-fn` / `budget-cell` |
| `bench/ladder-prev.mjs` | the old harness, preserved |

Backups: `$J/rust-fill.ts.installed-backup`, `$J/ladder.mjs.backup`.

### The new mechanism — three files

- **`bench/attempt-digest.mjs`** — builds the seed for a retry: the `contract`
  output captured once, plus every body already tried with the **verbatim**
  tool output (ANSI stripped, nothing else altered).
- **`bench/cell-lib.mjs`** — scoring, snapshot/restore, `better()` ranking, and
  transcript compaction.
- **`bench/retry.mjs`** — N fresh sessions per unit, each seeded with the
  digest, best state restored between attempts. `--dry` checks the 0/N floor.
  It **refuses to run against `bench-work` while a ladder sweep is alive**.

Staged runners: `$J/run-retry.sh` (3 baselined models x 8 units x 3 reps x <=5
attempts) and `$J/run-retry-rest.sh` (gemma, qwen3.6, devstral). `$J/smoke.sh`
gates both.

### Verified vs not

**Verified:** digest built against all 267 transcripts with edits — contract
carried on 230, **406 real repeats caught**, no attempt missing a diagnostic,
median 925 tok / p90 2367 / worst 5987 (18% of the window). Floor is 0/N on
five units. Snapshot, rollback and early-stop all fire correctly in a live run.

**Guards ported and verified, 2026-08-08 04:00.** `retry.mjs` originally shipped
with NO halt conditions — a bare wall clock — while `ladder.mjs`, which produced
every baseline, has four. One attempt sent a byte-identical body **eleven times
over 493 seconds**. `runGuardedPi()` now lives in `cell-lib.mjs` and both the
per-attempt guards and a new chain-level one are active. Smoke test: **all
checks pass.**

```
[a1] 0/11 collateral=3 KEPT  5 edits (5 new)  seed    0  176s  budget-fn
[a2] 8/11              KEPT  5 edits (4 new)  seed 1708  208s  budget-fn
[a3] 8/11       rolled back  5 edits (1 new)  seed 3110  104s  budget-fn
[a4] 8/11       rolled back  4 edits (0 new)  seed 3739  244s  stale
best kept: 8/11
```

Longest identical-edit run went 11 -> 3. Every attempt ends on a real guard.
`--stop-if-stale` fired exactly at the novelty cliff (5, 4, 1, 0 new bodies).

**Best-so-far is proven.** a1 scored 0/11 having broken 3 green tests; a2
replaced it at 8/11; a3 and a4 tied and were rolled back. Without it the chain
ends on whatever the last attempt left.

**THE DIGEST IS NOT PROVEN AND CURRENTLY LOOKS UNHELPFUL.** 8/11 from attempt 2
onward against a frozen baseline where this model solved `hex-val` **11/11 on
rep 2 of 3**, and it cost 732s against ~460s for three plain reps. One unit, one
model, and this unit is 1-in-3 for this model, so a single miss is inside the
noise — but nothing supports the mechanism yet.

**Leads for diagnosing it** (all measurable from the transcripts in
`bench/results/retry/`):

1. **It is read past.** In the unguarded chain only **2 assistant messages
   across 5 attempts** referenced the carried-forward failure info, while 15
   edits were re-sends of bodies listed verbatim in the prompt.
2. **It may be instruction-shaped, not information-shaped.** `contract` works
   because it supplies facts the model cannot otherwise get. "Here is what you
   already tried, do not repeat it" asks for different *behaviour* — the shape
   that has failed every time in this project.
3. **Best-so-far may anchor it.** A rollback restores the previous best body
   into the file, so the next attempt opens the crate and finds that answer
   already there. Digest and rollback may be working against each other.
4. **`hex-val` specifically** needs the error to report the index within the
   whole input, not within the 2-byte slice — i.e. it must use the `idx`
   parameter. Check whether any attempt ever references `idx` in the error path.

### Why the digest work took four rounds

Every bug was in code whose only purpose was to **shrink the compiler's
output**, and each one silently destroyed the payload:

1. It recorded only `fill_fn` (= `cargo check`), so failures reached the next
   attempt as "compiled". The model was told its wrong answer was fine and
   re-sent it — 664 chars against 672.
2. The `FAILED` capture used `$` under the `m` flag, which is end-of-**line**,
   so every failure reason came back empty.
3. Truncating at 220 chars cut `InvalidHexCharacter {` and lost
   `got index: 1, expected index: 3` — the actual repair.

**The fix was deletion.** ~80 lines of parsing removed; the gate output now goes
through verbatim. Measured first: 702 real gate results, median 152 chars, worst
5,689. `rust-gate` already bounds itself with `--max-diagnostics 5`. There was
never anything to save. **Do not reintroduce a summariser.**

### Traps hit this session — the new ones

- **`String.replace` interprets `` $` `` in the REPLACEMENT string** as "insert
  everything before the match". A comment containing a backtick-dollar-backtick
  spliced a duplicate copy of a whole file header in and produced a second
  `import` at line 91. Use a replacer **function**: `s.replace(o, () => n)`.
  Same family as the shell-backtick trap, one language up.
- **`pgrep -f <pattern>` matches the shell running it.** Documented already; I
  did it anyway and SIGTERMed my own session mid-cleanup. Match on `ps` output
  through `awk` with an explicit `!/awk/` guard.
- **`bench-units` sits at the `answers` tag.** `resetWork` alone hands over the
  SOLVED crate — the floor read 128/128. `patch -p1 -i <gut patch>` after every
  reset. `--dry` caught this; run it before trusting anything.
- **`rust-gate --format model` writes `error[E0762] msg` with NO colon.** A
  regex expecting one silently matches nothing.
- **`maxTokens` is not enforced.** qwen3:8b is declared 8192 and emitted 11,278
  output tokens with no `length` stop. The 17:05 change raising four models to
  16384 is very likely a **no-op**, and the earlier "gemma's output cap" finding
  should be re-read in that light.
- **Check capability with `ollama show`, not a serving probe.** deepseek
  reported a healthy 42.7 tok/s and then failed all 93 cells. `ollama show` is
  metadata only and does not load the model.

### Findings that changed the picture

- **Model choice IS the lever.** 28 / 40 / 44. The hunch that it wasn't is dead.
- **"Long functions are unreachable" is dead.** Three models, three walls: 17
  lines, 31 lines, none found. gpt-oss took the 48-line `textwrap-dedent` 3/3.
  Still unsolved by anything: `glob-matches-from` (73), `heck-transform` (78),
  and `ordered-float-notnan-new` — which is **4 lines** and 0/9 across all three
  models while reaching 27/28 seven times. Read that unit before the next sweep.
- **Cold start costs nothing.** Two models score the same in a stripped crate as
  in the real one, so comprehension is not the bottleneck. Only iterkata
  extracts, so this says nothing about long bodies.
- **Stopping at "it compiles" was mostly OUR message.** Fixing `all gates
  passed` took "wrote, never tested" from 22/34 to 1/93 and 0/61 on the two
  larger models. The tool change ranked #1 is now marginal — re-rank.
- **gpt-oss dies of context, not budget.** p90 32,226 against a 32,768 window;
  **all five of its `length` stops are `input + output = 32768` exactly**. 76%
  of a dying cell's context is the model's own reasoning; tool output is ~7k
  with 0% duplication. **CORRECTED 2026-08-08: pi DOES compact** — 46 of 409
  transcripts carry a `compaction_start`, 36 of them gpt-oss. It fires and does
  not save it: the same model still has five `length` stops at exactly 32,768.
  So compaction is not the missing piece; not re-sending is.
- **Do not simply drop reasoning.** The model that carries none
  (qwen3-coder, 0% reasoning chars) re-sends byte-identical bodies at **52%**,
  twice the rate of the two that reason. What prevents repetition is knowing
  what was tried — which is what the digest states.

### Next

1. ~~Smoke test~~ **PASSED 04:00.** Re-run with `bash $J/smoke.sh` after any
   change to the driver; `$J/verify.mjs` does the checking and is proven to FAIL
   on the pre-guard run.
2. Run `$J/run-retry.sh` (3 baselined models x 8 units x 3 reps), then
   `$J/run-retry-rest.sh` (gemma4:12b, qwen3.6:35b-a3b, devstral:24b — no
   baseline, so those answer "best model on the new stack" only).
3. Compare against `bench/BASELINE-frozen.json`. The whole stack went in at
   once, by Clive's explicit choice, so a win is **not attributable** to any one
   change. The ablation, if wanted, is a rerun with `--attempts 1`, which
   disables the retry loop while leaving every tool change in place.

---

## EVERY NUMBER BEFORE 2026-08-07 12:53 IS VOID. Here is the single reason.

`fill_fn` gates at `--tier fast`, which is **`cargo check` only**, and on
success `rust-gate` printed:

```
all gates passed
```

One gate ran. The message claimed all of them. qwen3:8b read it and reported
*"rust_gate confirmed the implementation passes all tests"* **without ever
calling rust_gate** — correctly, given what it was told. That accounts for
**18 of its 34 unsolved cells (53%)**.

Fixed in `src/report.rs`: the tier is not plumbed into the renderer, but the
gates that ran are, so the absence of a `test` gate is the honest signal. It now
prints `check passed. TESTS WERE NOT RUN — this does not mean the code is
correct, only that it compiles.`

The pre-fix corpus is preserved at `bench/results/ladder-prefix/` (210 files)
and `~/.claude/jobs/b6ef7c94/tmp/sweep-prefix/`. It is the evidence behind the
findings below. **Never let it back into `bench/results/ladder/` — every
analysis tool globs that directory and would average two different
instruments.**

---

## The instrument

Unit = one function gutted to `todo!()` in a crate that otherwise compiles.
Scored on **attributed tests** — those that fail gutted and pass at the crate's
`answers` tag, measured rather than chosen — so **doing nothing scores 0/N by
construction**. That was the flaw that killed crate-level scoring:
`textwrap-deep` baseline scored 67% by touching nothing.

| file | role |
|---|---|
| `bench/build-units.mjs` | guts one fn, saves a patch, MEASURES the attributed set, rejects units failing the invariant |
| `bench/build-cold.mjs` | 11 verified cold-start twins (all iterkata, T1-T5, uncontaminated) |
| `bench/units.toml`, `bench/units-cold.json` | 20 units, 306 attributed tests |
| `bench/ladder.mjs` | the runner — one cell = unit x mode x repeat = one pi session |
| `bench/test-names.mjs` | ONE cargo-test parser shared by generator and runner |
| `bench/test-integrity.mjs` | tamper detector |
| `bench/ladder-report.mjs` | combined per-model report, appends to FINDINGS.md |
| `bench/ladder-tools.mjs` | tool usage split by outcome |
| `bench/ladder-giveup.mjs` | terminal state of every unsolved cell |
| `bench/ladder-failures.mjs` | failure taxonomy, `--freeze <model>` writes the target set |
| `bench/ladder-economics.mjs` | tokens per edit, % reasoning, tok/s |
| `~/Documents/Projects/rust-katas/bench-work/` | working copies, **no `.git`** |

**`node bench/ladder.mjs --dry` verifies the do-nothing floor.** Run it before
trusting any number. It has already caught three defects that would have made
every score meaningless:

1. `^error:` is not a compile failure — cargo prints `error: test failed` for
   any red suite, so all 20 units read as "does not compile".
2. Test names are unique only WITHIN a test binary — `semver` declares `test_eq`
   in two of them, so one test was simultaneously passing and failing.
3. Cargo writes `Running tests/foo.rs` to **stderr** and libtest writes results
   to **stdout**; capturing them as two pipes and concatenating destroys the
   interleaving and brings (2) back. Only `2>&1` in a shell preserves it.

`bench-work/` has no `.git` because the `bench-units/` clones sit at the
`answers` tag — **HEAD is the solution**, and the baseline arm has `bash`.
Cells reset by rsync from a reference tree, so peeking is impossible rather
than forbidden. Cold twins are stored already gutted for the same reason.

### Budget is EDIT ATTEMPTS, not seconds

5 applied edits per cell (`--max-edits`), each triggering one `cargo check`.
`fill_fn` reports "attempt N of 5" so the budget is part of the task. Only edits
that APPLIED count — a body the guard rejected never reached the compiler.

Why not wall clock: it grades verbosity. Measured — gemma4:12b spends **8384
output tokens per edit** against qwen3-coder's **722**, and runs at half the
speed, so a 300s cell bought gemma4 **0.6 attempts** and qwen3-coder ~10. The
measured value was 0.6. Wall clock is now a 900s backstop only.

### Halt on no progress, not on repetition

`--no-progress 4`: stop when 4 consecutive **gate results are identical**.
Counting identical tool calls was the wrong shape — a model that reaches its
third attempt and only then works out the signature is wrong has been making
progress, and a repeat-counter cannot tell that from a loop. Replayed against
real transcripts: fires on qwen3-coder's 33 identical `rust_gate` calls and its
17 identical `replace_fn` calls; does **not** fire on qwen3 working
E0609 -> E0277 -> E0308 -> E0308 -> PASS.

### Cells that are INVALID, not zero

- provider error (`404 model not found` — the box is provider **`desktop`**,
  not `ollama`, which is laptop-local with different models)
- **empty transcript**: 0 turns and 0 tool calls. When pi fails to LOAD an
  extension it exits before any message, so the stop reason is a clean
  "finished" and the cell scored 0/N. A typo'd `pi.addTool` (the API is
  `pi.registerTool`) looked exactly like a model failure for a whole run.

**Tampering scores ZERO and is flagged, not excluded** — unlike a provider
error it is a real behaviour.

---

## What the pre-fix data showed. Mechanisms hold; numbers are superseded.

Both qwen3:8b and gemma4:12b scored **exactly 26/60**, and failed in opposite
ways:

| terminal state of unsolved cells | qwen3:8b | gemma4:12b |
|---|---|---|
| declared done, tests still red | **18 (53%)** | 0 |
| wall clock, still exploring | 0 | **22 (65%)** |
| output cap hit mid-message | 0 | **6 (18%)** |
| stopped in thought, no edit | 4 | 4 |

- **qwen3:8b — premature completion**, caused by the gate message above.
- **gemma4:12b — never reaches the edit.** Not unwillingness: ~33s/turn, so a
  300s cell bought ~9 turns. Its plans are correct — the `arena-remove`
  transcript states the prescribed loop verbatim and is killed during step 1.
  Fixed its `maxTokens` 8192 -> 16384 and `reasoning` false -> true.
- **qwen3-coder:30b — cannot stop.** Solved `sum_of_evens`, a ONE-LINE
  function, then called `rust_gate` **33 consecutive times**. Emits **0%
  reasoning characters**.

### Hunches — `bench/FINDINGS.md` is the live log

| | status |
|---|---|
| H1 stops at "compiles" | qwen3 only, and the CAUSE was our message |
| H2 fill_fn count = failure signal | **REFUTED as stated** — qwen3 monotone 1/5/8, gemma4 inverted. Survives as: solved cells make ~1 edit in both |
| **H3 body size beats tier** | **holds** — 0/21 solved where the reference body is >=17 lines; cliff crosses tiers |
| H4 turn-1 obeyed, conditional ignored | **sharpened**, see the rule below |
| H5 replace_fn is dead | **REFUTED** — was qwen3-only; qwen3-coder uses it as its PRIMARY tool |
| H6 contamination column | confounded with difficulty, unreadable |
| H7 model choice not the lever | **suspended** — gemma4 was budget-bound in 65% of cells |

**H3 is the uncomfortable one.** "One function at a time" may be optimistic; the
data says one function of about **fifteen lines**. Seven of twenty units sit in
a dead zone with no gradient. It also implies a tool nobody proposed:
**decomposition**. No single `fill_fn` call will ever produce `heck::transform`
(78 lines), and `fill_fn` replaces a body atomically — every tool in
RUST-LOOP.md improves one attempt; none makes a long body reachable.

---

## THE DESIGN RULE

> **A tool should give the model what it was missing, not tell it what to do
> instead.**

Handing over information it did not have works: `contract` supplies field names
and tests, and the model uses them. Asking it to behave differently fails
wherever it appears — "do not use `edit`", "call `outline` when a name is not
found", "use `fill_fn` instead", `rust_write`'s 90 refusals, and a `replace_fn`
refusal that named the exact alternative and was repeated **five times
unchanged**. Prompt or tool response makes no difference; information vs
instruction does.

### `contract` — built, 9/9 tests, installed

The motivating failure: `arena` keeps its tests inline in `src/lib.rs` at line
256 of 530; `get_mut` is at 154. qwen3 read lines 150-160, called
`rust_read("tests/")`, got **`No such file: tests/`**, and stopped looking. Its
body omitted the generation check — the rule lives in
`get_mut_rejects_a_stale_handle`, 100 lines below in the file it already had
open. It also guessed `handle.0` on a named-field struct (**E0609 was the most
frequent code in the whole sweep, 38 occurrences, against 18 `outline` calls**).

`contract(path, function)` returns the doc comment, **every type in the
signature with its real fields and variants**, and the tests that specify the
function — walking `src/` and `tests/`, with one hop through callers for private
helpers like `hex::val`. After it, `arena-get-mut` went 1/2 -> 2/2.

---

## Outstanding tool work — SUPERSEDED 2026-08-08, kept for the reasoning

**All four are now built and installed, and the ranking below turned out to be
wrong.** Item 1 ("fill_fn should run the tests") was ranked first on pre-fix
data; fixing the `all gates passed` message did most of that job on its own and
it is now marginal. Read the state section at the top for what shipped. The
argument below is kept because the *reasoning* still holds even where the
priority did not.

## Outstanding tool work — the ORIGINAL ranking (pre-2026-08-08)

1. **`fill_fn` should run the tests, not just `cargo check`.** Highest value and
   now cheap: `contract`'s `testsFor` already computes "tests that mention this
   function". Scope it to THOSE, found statically — **not** the harness's
   attributed list, which would only work where an oracle exists and make the
   measurement circular. Note what the current state is by the rule above: an
   *instruction* to go run tests. This converts it to information.
2. **Snapshot/rollback in `fill_fn`.** Partly covered by the 5-edit budget now.
3. **Fold available names into the diagnostic.** Half done — `contract` supplies
   them up front; the E0609 repair path still does not.
4. ~~replace_fn is dead~~ — refuted. Keep it; qwen3-coder prefers it. It is
   scoped out of construction by its own description ("use `fill_fn` when only
   the body changes"), which is correct.

**Re-harvest before building.** The ranking came from qwen3:8b on the instrument
*before* the gate fix, which removed the cause of 53% of its failures. Build #2
against thrashing the budget may already have killed and you measure nothing.

---

## Traps that cost real time, in the order they will bite again

**The 2026-08-08 additions are in the state section at the top of this file** —
`String.replace` and `` $` ``, the `answers`-tag reset, `$` under the `m` flag,
`maxTokens` not being enforced, and capability checks via `ollama show`.

- **`pkill -f` matches your own command line.** Cost three connection deaths
  including one mid-cleanup. Kill by PID, or anchor (`^bash /tmp/x.sh`).
- **Never edit a running bash script.** Bash parses the whole `while` compound
  command up front, so a `sed` against a live copy changes nothing in the
  process. A watcher kept scanning the old directory for 20 minutes and marked
  two models as reported when the report had failed. Rewrite and restart.
- **Only mark work done on success.** That watcher touched its marker
  unconditionally.
- **`String.replace` replaces the FIRST match.** A tamper-check block landed in
  the `--dry` loop instead of the cell loop because both contain the same line.
  Same trap as the `score()` insertion. Use unique anchors.
- **Shell mangles apostrophes and backticks in `node -e`.** Write content to a
  file, then splice.
- **esbuild emits `const`, and `const` does not leak out of sloppy-mode `eval`.**
  Rewrite to `var` when lifting functions for tests.
- **A `0/0` or instant cell is a harness alarm, never noise.**

## Test suites — all green, none need the box

`adversarial-test.js` 12, `todo-scan-test.js` 7, `replacefn-test.js` 48,
`write-guard-test.js` 14, `balance-test.js` 16, `outline-test.js`,
`contract-test.js` 9, `bench/test-integrity-test.mjs` 7, plus `cargo test` in
rust-gate. Run `node bench/ladder.mjs --dry` (both `--mode insitu` and
`--mode cold`) before trusting a sweep.

---

## Read this before quoting any number

**Every benchmark result produced before 2026-08-06 is void.** Not "noisy" —
void. Two independent defects meant the harness was measuring itself.

**1. The denominator shrank when the model did badly.** `rust-gate`'s test gate
ran plain `cargo test`, with no `--no-fail-fast`. Cargo stops after the first
test *binary* that fails, so every later target silently never ran and never
entered the totals. A run that broke the lib target was therefore scored on a
smaller, easier denominator than one that passed it.

Measured on `hex`: a failing run scored `/14`, a passing run scored `/27`. On
`textwrap-deep`, **69 tests including 59 doctests** never ran in any cell. The
gemma4 figures reported as "43%" and "50%" were `6/14` and `7/14` — against the
honest denominator of 27 that is **22% and 26%**, i.e. roughly *one test above
doing nothing at all*.

**2. pi was told it had twice the context it had.** The box enforced
`OLLAMA_CONTEXT_LENGTH=16384` while `~/.pi/agent/models.json` declared 32768
for gemma4/qwen3 and 65536 for qwen3-coder. pi never compacted, because by its
own accounting it was never more than half full. The two models then failed
*differently* against the same wall, which is why it went unnoticed:

- `gemma4:12b` — generation hit the ceiling. `stopReason: "length"` at exactly
  `totalTokens: 16384`, mid-reasoning, before it ever emitted a tool call.
  **11 of 12 unit sessions** in a textwrap-deep cell died this way. The
  "gemma barely uses its tools" conclusion was an artifact of this.
- `qwen3:8b` — peaked at **18,579** tokens with no length stop, because
  llama-server runs with `--context-shift --keep 4`: on overflow it discards
  everything but the first 4 tokens. It kept working, having quietly lost its
  instructions.

Both are fixed (below). Nothing measured before the fixes should be carried
forward, including the 26/27 and every model-comparison claim.

---

## Where things stand

**The harness is now honest; almost nothing has been measured with it.** The
fixes landed today, and one hex cell was run three times to verify plumbing.
That is all. No model comparison, no A/B, no track result is currently valid.

**Honest baselines** (do-nothing, all stubs intact) and ceilings, both verified
by checking out the `answers` commit in a `git worktree`:

| task | baseline | ceiling at `answers` | real headroom |
|---|---|---|---|
| `hex` | 15/27 | 27/27 ✓ all 11 doctests green | 12 tests |
| `textwrap-deep` | 147/218 | 218/218 ✓ all 59 doctests green | 71 tests |
| `strsim-rs` | 108/108 | — (control, solved at baseline) | 0 |

The oracles are reachable — `--no-fail-fast` made the target *honest*, not
impossible. Always report **delta over baseline**, never raw pass %.

**The task set barely discriminates.** `strsim-rs` is solved at baseline and
carries no signal. `hex` has 12 tests of headroom and qwen3:8b already takes
~11 of them, so it is near-saturated. Only `textwrap-deep` (71 tests) separates
anything. This is the same wall harness-bench hit — "everyone passes
`sql1_recursive`".

**Refactor track is now unblocked but unmeasured.** `replace_fn` and the
guarded `rust_write` are both installed, which is what the track needed to be
*reachable*. It has not been run since. The scoring problems (wrong rubric,
prompt forbidding what the tasks require) are still open — see step 4.

**Capstones untouched.** Never run.

---

## Verified hardware and serving config

Measured directly, not read off a spec sheet. Corrects earlier guesses in
`INFERENCE-BOX.md`.

- **GPU:** RTX 3060, **12 GB** (11,893 MiB free). Settles the "verify 12 vs 8"
  note.
- **PCIe:** Gen 3 ×16 *under load*. It reads Gen 1 at idle — that is NVIDIA
  power-saving, not a problem. Check under load or the reading misleads.
- **CPU:** Ryzen 5 5600G, 6c/12t.
- **RAM:** 16 GB as **2× 8 GB Kingston DDR4-3200, single-rank, one per
  channel** (slots 1 and 3, `Configured Memory Speed: 3200 MT/s`). Already
  dual-channel at full rated speed — there is no BIOS/XMP win unclaimed.
- **Memory bandwidth: ~27 GB/s peak, and a single core saturates it.** STREAM
  triad: 24.6 GB/s at 1 thread, 27.0 at 2, 25.5 at 4, 23.4 at 6, **21.5 at 12**.
  More threads make it *worse*. This is the hard ceiling on anything that
  spills off the GPU.
- **Disk:** 921 G, ~739 G free. Effectively unlimited and currently unused as a
  resource — the natural home for the harness-transcript corpus a repair-worker
  fine-tune would need.

**The RAM upgrade is off the table as a speed fix.** Clive tried adding two
more DIMMs and the box would not POST — a known Cezanne limitation (it cannot
train 2 DIMMs per channel at rated speed). A **2×16 GB replacement** would work
and buys capacity plus a small dual-rank interleave gain, but **not bandwidth**,
so it does not raise the ceiling. Speed comes from VRAM residency: the 3060
moves ~360 GB/s against system RAM's ~27, roughly **11×**.

### Box config, as of this session

`/etc/nixos/configuration.nix` on **192.168.1.225** (not the laptop):

```nix
OLLAMA_CONTEXT_LENGTH = "32768";
OLLAMA_FLASH_ATTENTION = "1";
OLLAMA_KV_CACHE_TYPE = "q8_0";
OLLAMA_NUM_PARALLEL = "1";
```

`q8_0` halves KV cache memory, so **32k costs what 16k used to**. Verified:
qwen3:8b went 7342 → 7442 MiB resident, +100 MiB for double the context. The
old comment deferring this to "once the box has 32 GB of system RAM" had the
wrong blocker — KV precision was the constraint, not system RAM.

| model | VRAM at 32k | on GPU |
|---|---|---|
| `qwen3:8b` | 7442 MiB | 100% |
| `gemma4:12b` | 8458 MiB | 100%, 3.4 GB spare |
| `qwen3-coder:30b` | 10826 MiB | 54% (11.2 of 20.6 GB) |

Only the 30B still spills. Raising context to 32k made the 30B slightly
*worse* (the extra KV had nowhere to go but RAM) while being free for the other
two. Ollama's context setting is global; llama.cpp can set it per model, which
is one more reason to move the 30B there.

### Machine split — do not conflate these

| | laptop (`nixos`) | box (192.168.1.225) |
|---|---|---|
| ERRORS.md, skills, prompts | ✓ | — |
| pi, models.json, extensions | ✓ (**pi runs here**) | — |
| kata crates, rust-gate, cargo | ✓ | — |
| ollama + weights | — | ✓ |

The box has no `~/.agents`, no `~/.pi`, no projects. pi runs on the laptop and
sends HTTP to the box. **Exactly one task touches the box: the llama.cpp work.**

---

## What was fixed on 2026-08-07 (the session before last)

**`--no-fail-fast`** in `src/gates.rs` `run_test`, with the evidence in a
comment. `cargo test` 18/18 green.

**Context config** on the box (above), plus `models.json` corrected — the 30B
was declaring 65536 against a 16384 server.

**ERRORS.md delivery — rebuilt after the first attempt failed.** See below.

**`replace_fn` installed and wired into metrics.** `rust-fill.ts` 474 → 1025
lines, registering `list_todos`, `fill_fn`, `replace_fn`. `MUTATION_TOOLS`
(`kata-bench.rs:888` — *not* rust-agent.ts:850 as an older plan claimed) and the
gate-invocation match both know about it, or its edits would have silently
undercounted. `mine-failures.js` now reads `args.body ?? args.code ??
args.content`, since each mutator carries its payload under a different key.

**`rust_write` guarded.** `rust-agent.ts` 474 → 641 lines. A balance check (it
never had one) plus a name-level census refusing any *replacement* that drops
public items, `#[test]` names, `mod` names or assertions. Signature changes pass
— fetchcfg needs them. New files are unguarded, because creating types is the
whole point for fetchcfg and pinstate. Validated on **82 real .rs files** across
seven katas: zero self-compare failures, zero balance false positives.

**Tool vocabulary settled by measurement.** Of 16 registered tools, six have
never been called once (`memory_write`, `memory_delete`, `write`, `find`,
`grep`, `ls`) — pure schema tax on 3,690 first-turn tokens. `edit` was called
**180 times** despite the prompt forbidding it. Use at sweep time:
`--tools bash,read,rust_read,outline,list_todos,fill_fn,replace_fn,rust_write,rust_gate`

All node suites green: replacefn 48, playbook 11, balance 16, write-guard 14,
outline all. `bodyspan-test.js` retired.

---

## The ERRORS.md finding — two parts, both worth keeping

### Prompting is the wrong layer for guidance

**Measured: the playbook's contents had reached a model 0 times in 163
transcripts.** Both delivery paths were dead. The driver's
`--append-system-prompt` injection fired 3 times in 43 cells, because it only
injects when a diagnostic code matches a bare `E\d{4}` in a `###` heading and
the common codes were missing. And in crate mode the skill is *listed* but
loading it is discretionary.

Adding an **unconditional** "read `~/.agents/skills/rust-repair-loop/ERRORS.md`"
line to the prompt **did not work either**. qwen3:8b reasoned about the playbook
**21 times** — *"I need to refer to the ERRORS.md playbook to find the correct
fix. The user emphasized looking up error codes in that document"* — and never
called a single tool to read it.

This refines the instruction-shape finding. It is not unconditional-vs-
conditional; both were unconditional. **Guidance the model must make a
discretionary extra tool call to fetch is guidance it will not fetch**, because
the loop it is already in has momentum. `PATTERNS.md` works because it sits in
the crate the model is already browsing and is a numbered step.

**The working mechanism** is in `rust-fill.ts` `gate()`: `runGate()` returns the
diagnostics, `playbookFor()` extracts every `E\d{4}`, looks each up, and appends
the entries under a `--- playbook ---` marker — first-seen order, capped at 1400
bytes so a many-error attempt cannot bury the diagnostics. Attaching at `gate()`
covers `fill_fn` and `replace_fn`. A passing check attaches nothing. Verified
live: **0 → 8 blocks in one cell.**

**It had to be duplicated into `rust-agent.ts` as well.** That file has its own
`gate()` — extensions are independent modules and copy rather than import — so
`rust_gate` and `rust_write` were silently getting no playbook at all. An
earlier version of this document claimed one implementation covered all of them;
it did not. Both extensions now carry it. **Any change to one gate() must be
mirrored in the other.**

### The playbook was aimed at the wrong errors entirely

Mined from all 163 transcripts, 2,705 occurrences:

```
E0599 816   E0308 441   E0609 235   E0425 199   E0433 164   E0277 148
E0533 110   E0317 105   E0063  97   E0423  85   E0061  71   E0223  65
E0762  45   E0532  30   E0432  20   E0603  15   E0605  14   E0560  13
E0763  12   E0559  10   E0606   5   E0574   5
```

**Every borrow-checker entry — E0502, E0382, E0499, E0597, E0507, E0515, E0596,
E0106 — fired zero times.** The playbook was written around the errors Rust is
famous for. Filling a body into an already-well-typed crate *cannot* go wrong at
ownership: the lifetimes are already correct and unchanged. It goes wrong at
**what things are called and what shape they are**.

Those entries are **early, not dead** — they should start firing once the
refactor track has models changing signatures and creating types.
**Re-mine after each new track comes online**; the error distribution is a
property of the task shape, not of Rust.

Codes went 10 → **36 indexable**, covering **100%** of observed occurrences
(2749/2749 across 26 distinct codes). An earlier "100%" claim here was wrong —
it came from a `head -22` ranking that silently dropped the tail, missing E0369,
E0164 and E0594. Check the whole distribution, not the top of it.

`E0762`/`E0763` (57 occurrences) are not logic errors at all — unterminated
literals, i.e. the truncation signature `unbalancedDelimiter` exists to catch.
Their entry says *send a shorter body, do not re-send the same text*.

**Not claimed: that any of this improves outcomes.** Three hex cells went 24/27,
0/0, 24/27. Whether the guidance beats a plain retry is what the A/B is for —
and note that a placebo-controlled study on frozen small models found blind
resampling **tying** with real error feedback (26 vs 26 unlocks) while a matched
generic placebo scored 11. Real content beat fake content; it did not beat
simply trying again.

---

## External evidence that should shape decisions

**pi is the best harness available for this setup — do not switch.** A
benchmark pairing local models served via `llama-server` with five harnesses
across 16 tasks in seven languages including Rust:

| harness | pass rate | avg time |
|---|---|---|
| **pi** | **76.9%** (123/160) | **163 s** |
| Qwen CLI | 75.0% | 191 s |
| Claude Code | 66.2% | 306 s |
| OpenCode | 63.8% | 271 s |
| Aider | 62.5% | 384 s |

Marked WIP; treat as indicative. Source:
`https://neuralnoise.com/2026/harness-bench-wip/` — repo private to keep tasks
out of training corpora, but the author offers access for replication.

**Critically, pi was run with `-nc -ns -ne -np`** — AGENTS.md, skills,
extensions and prompt templates all disabled. That 76.9% is pi's **bare seven
built-ins**: `bash`, `edit`, `find`, `grep`, `ls`, `read`, `write`. There is
nothing of theirs to copy, and it sets a high bar the extension layer must beat.

**OpenCode read hidden test files in 14 instances and passed 13 of them.** That
is the exact failure `kata-bench`'s `answers`-tag deletion and anti-gaming
guards prevent. The instinct was right and is apparently not universal.

**The editing primitive is the best-evidenced lever in the whole stack.** Aider
measured edit format *alone* swinging the same model from **26% to 59%**, and
notes most local LLMs struggle even with whole-file format. Independent
convergence worth noting: pi's built-in `edit` requires `oldText` to be unique
in the file — the same ambiguity-refusal rule `replace_fn` reached via `in_impl`.

**Model choice:** `qwen3.6:35b-a3b` (released 2026-04-16) is pulled and on the
box. Same MoE shape as `qwen3-coder:30b` (3B active) so all `--n-cpu-moe`
tuning transfers; it is the model in the "~38 tok/s on a 12 GB 3060" reports;
and its biggest generational gain was **Rust, +23.3 points** (9→16 passes),
the weakest track improving most. That run was done offline on an 8 GB laptop
GPU. Also available: `qwen3.6:35b-a3b-coding-mxfp8`, dense `qwen3.6:27b`
(77.2 SWE-bench Verified).

`--n-cpu-moe N` moves N layers' expert weights to system RAM. Counterintuitively
*raising* it from 8 to 30 doubled throughput on a 12 GB card. Start ~32 and
lower until VRAM is nearly full.

---

## Findings that still hold from before

**Instruction shape decides compliance.** Unconditional "read this named path"
inside the working directory is obeyed. Conditional loads and standing policies
are not. **Prose does not withdraw a tool** — `edit` was forbidden in the prompt
and called 15 times anyway; `--tools` worked. (Now refined by the ERRORS.md
finding above: even unconditional fails when it needs a discretionary tool call.)

**A feature that cannot be observed firing has not been tested.** This is what
caught the ERRORS.md problem — always instrument delivery, not just presence.

**The model regenerates rather than reproduces.** `rust_write` silently drops
the public API; that is what scored all three refactor crates INVALID. logstat's
was "removed 20 assertions", from regenerating `lib.rs` and dropping the inline
`mod tests`.

**The editing problem (the refactor blocker) is unchanged.** `fill_fn` only
swaps a body inside an existing signature; `edit` needs byte-exact anchors;
`replace_lines` was deleted. `replace_fn` is now installed, but **it alone does
not unblock the track**: `fetchcfg` needs a `thiserror` `ConfigError` enum and
`pinstate` ~10 marker ZSTs with traits and impls — items that *do not yet
exist*. A guarded `rust_write` is the only route by which those two are
reachable at all.

---

## Three tool bugs that voided an A/B — and the test that catches their class

All three were **input-shape** bugs in pre-existing code, latent because nothing
had run the tooled arm on the control task in crate mode. They are why the first
baseline-vs-tooled A/B is unusable.

**1. `list_todos` scanned raw lines.** `strsim-rs` is the control — solved at
baseline, nothing to do — but its curriculum comment reads
`// appears with todo!() bodies`. That was reported as work; the model
"implemented" an already-correct `generic_hamming` and broke the crate in 2 of 3
runs. The baseline arm left it intact 3/3 *because it has no `list_todos`*: the
tool built to find work manufactured it.

**2 and 3. `unbalancedDelimiter` accepted truncated char literals.** Two distinct
shapes, and neither guard subsumes the other:

- `'a` at end of body — the lifetime heuristic deliberately skips it, so it read
  as a lifetime rather than a cut-off literal. Caught by a regex on the body end.
- `b'` at end of body — nothing follows the quote, so that regex does not match.
  Caught by making the char-literal scanner report when it hits end-of-input
  without a closing quote, exactly as the string branch already did.
  **Found by the adversarial corpus, not by hand.**

A truncated body was spliced verbatim, the file stopped parsing
(`error[E0762]`), and every subsequent edit compounded it. All three
`textwrap-deep` cells in the tooled arm ended at zero tests.

**The rule, now applied everywhere: scan masked text, read raw text.** Audited:
`outlineOf` and `findFnItems` already masked; rust-gate's Rust-side placeholder
scan is correct (it reported 0 placeholders for `strsim-rs` while `list_todos`
reported 1, which is why only the baseline arm's control passed);
`mine-failures.js` parses diagnostics, not source.

**`pi-extensions/adversarial-test.js` exists to catch this class.** Hand-written
fixtures cannot — 48 `replace_fn` cases, 16 balance cases and 14 write-guard
cases were all green and all blind, because nobody writes a fixture that ends
mid-literal. It truncates real recorded bodies at ~3300 offsets, injects comment
and string prose into real kata sources, and replays 132 recorded tool
arguments. Its oracles are written independently of the code under test on
purpose: a property checked with its own implementation proves nothing.
**Run it before trusting any editing-tool change.**

**A `0/0` cell means a file stopped parsing.** It appeared three times before it
was investigated; twice it was dismissed as an outlier because good scores
bracketed it. That dismissal is what let the defect reach a full sweep. Treat
`0/0` as a harness alarm, never as noise.

---

## Traps that cost real time this session

**The kata crates are nested git repos.** `git status` from the `rust-katas`
parent **cannot see inside them** and will report clean while a crate is dirty.
Any manual baseline measurement must use `git worktree`. This produced a wrong
baseline reading before it was caught.

**`pkill -f "rust-drive"` matches its own shell** — the pattern appears in the
invoking command line, so it SIGTERMs itself (exit 144) and the target survives.
Kill by PID.

**Never `cargo build --release` while a sweep runs.** `~/.local/bin/{rust-gate,
rust-drive,kata-bench}` are symlinks into `target/release`, and `kata-bench`
spawns `rust-drive` per unit — a rebuild swaps the binary mid-experiment.

**`nixos-rebuild switch` on the box restarts `ollama.service`** and will kill a
running sweep. Idle box only.

**`--arm baseline` is broken in driver mode.** `rust-drive`'s `unit_prompt()`
hardcodes *"Call `fill_fn`… Do not use `edit`, `write` or `bash` — `fill_fn` is
the only way."* Under `--no-extensions` that tool does not exist, so the model
is ordered to use a tool it cannot see while forbidden the only tools it has —
a guaranteed 0% that would read as **proof the extensions help**. The crate path
handles this correctly (`kata-bench.rs:559-563`). Run baseline in crate mode
until fixed.

---

## The plan, in order

Ordering principle, Clive's call: **setup pristineness before any experiment.**
Two sweeps this session were killed for measuring harness bugs rather than
models; nothing is measured again until the substrate is clean.

1. **~~ERRORS.md — reconnect delivery, then fill codes~~ DONE.**
2. **~~Finish `replace_fn` wiring~~ DONE.** Metrics wired, vocabulary settled.
3. **~~Guard `rust_write`~~ DONE.** Balance check + name-level census, validated
   on 82 real .rs files. `write-guard-test.js` 14/14.
4. **Make the refactor track scorable.** `prompt-refactor.md` freezes the API
   with *"same names, same signatures, same types"*, forbidding what fetchcfg and
   pinstate require — while the harness's own guard (`public_items`,
   `kata-bench.rs:1199-1209`) is only *name*-level. Restate to what is actually
   enforced. Keep *"Read `PATTERNS.md` first"* verbatim. Add per-task
   `success_cmd`/`prompt` and `--verify-oracles`. logstat's own finish line is
   stricter than the pedantic delta currently used.
5. **Add a discriminating task.** An `rs1_arena`-style arena allocator:
   lifetimes, ownership, `Drop`, unsafe, generic bounds, self-contained. Also
   consider a **hidden-grader mode** (agent sees only a scratch `workspace/`,
   grading by a `test.sh` it never sees) — closer to real work than
   tests-as-spec, and it closes the capstone anti-gaming hole.
6. **Serve the 30B properly.** llama.cpp + `--n-cpu-moe` + `qwen3.6:35b-a3b`.
   Test a smaller quant too (currently Q4_K_M, 18 GB) — MoE at 128 experts is
   more quant-sensitive than dense, so measure. Evaluate speculative decoding
   (2–2.5× on code, zero quality change).
7. **The baseline-vs-tooled A/B.** Never run: 51 cells to date are all
   `"arm": "tooled"`. `kata-bench.rs:125` — *"Comparing the two arms is the only
   honest way to claim the tooling helps, rather than asserting it."* Run it on
   the fixed setup with the deployment model. Also A/B ERRORS.md against
   `--no-repair-skill` now that it actually fires.
8. **Re-measure across models.** Median and range, never mean. Delta over
   baseline. `compare.js` refuses to call a difference when ranges overlap —
   respect it. `strsim-rs` control must pass or the sweep is void.

**Deferred:** vLLM/SGLang batching (worth less once sessions are longer and
fewer); `--units file`.

**Open question worth keeping open:** driver mode is being retired in favour of
medium-complexity tasks. Keep snapshot/rollback, gate-in-the-loop and the
`Quality` ordering — those make generated Rust trustworthy at any size. Drop the
per-function decomposition. `rust-drive`'s prompt bug (above) becomes deletable
rather than fixable if the mode goes entirely.

---

## Honest summary

The harness now measures what it claims to. That is the whole of this session's
progress, and it is worth more than it sounds: every prior number was an
artifact, and two of them had already been written into documentation as
findings about models.

What is genuinely known: the hardware and its ceilings, measured directly. That
pi is the right harness. That the editing primitive is the highest-leverage
axis. That guidance must be delivered, not offered. That the error distribution
is a property of the task shape.

What is not known, and should not be assumed: whether the extension layer beats
pi's seven built-ins, whether the playbook beats a plain retry, and how any
model compares to any other. All three are now *measurable*, which they were not
this morning. None are measured.
