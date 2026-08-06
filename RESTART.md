# Restart notes

Written at the point of stopping. Everything here was measured, not reasoned
about; where a claim rests on one run it says so.

**Read `PROJECT.md` first** for what the system is and why. This file is state,
findings, and what to do next.

---

## Where things stand

**Construction track works.** `hex` reliably reaches zero placeholders under
the driver; best cell 26/27 tests. Nothing is solved end-to-end on the strict
definition (all tests green), and the remaining `hex` failure is a semantic
edge in `val`.

**Refactor track does not work.** Zero of three crates solved, across three
runs. The diagnosis is complete — see "The editing problem" — and the fix is
specified but not built.

**Capstones untouched.** Never run.

**Only one model has ever been benchmarked.** `qwen3:8b`, 21 scored cells. No
other model has produced a single cell. `kata-bench` exists to compare models
and has so far compared none — see "The model gap" below, which is the largest
unexamined assumption in the project.

### The number that should govern everything

Four `hex` runs, identical setup: **43%, 86%, 93%, 96%.**

A 53-point spread. No single run means anything. Any claim from one cell — mine
included — is a draw from that distribution. `--repeat 3` exists for this, and
`compare.js` refuses to call a difference when ranges overlap.

---

## The model gap

Every finding in this file is a statement about **one 5 GB model**.

| model | where | status |
|---|---|---|
| **`qwen3:8b`** | box, 7.5 GB @16k, 100% GPU | **the only one measured** — 21 cells |
| `gemma4:12b` | box, pulled, 100% GPU | configured, **never run** |
| `qwen3-coder:30b` | box, pulled, 42/58 CPU/GPU | configured, **never run** |
| `qwen2.5-coder:7b` | laptop `localhost` (up, 200) | configured, never run |
| `qwen3.5:4b` | laptop `localhost` (up, 200) | configured, never run |
| `deepseek-coder-v2:16b` | — | removed; ollama rejects it, "does not support tools" |

Two of these deserve a run before anything else is concluded:

**`gemma4:12b` is the cheap control.** Fully GPU-resident, comparable speed,
and it answers the question the whole document begs: are these findings about
*small models*, or about *this* model? If the instruction-shape results and the
tool-vocabulary collapse reproduce on gemma, they are structural. If they do
not, much of this file is a qwen3 quirk.

**`qwen3-coder:30b` should be re-tested under the driver.** It was excluded on
latency — ~34 s/turn, and a whole-crate session needs many turns. **The driver
changes that arithmetic**: one function at ~5 turns is roughly three minutes.
It is the best Rust model on the box and the reason it was rejected no longer
holds. This has never been measured, only assumed.

The exclusion also predates every tooling improvement here. It was judged on a
harness where `fill_fn` did not exist.

## Findings that should shape decisions

### 1. Instruction shape decides whether a small model complies

This is the most portable thing learned, and it was arrived at by being wrong
twice.

| how it reaches the model | complies? | evidence |
|---|---|---|
| arrives in output it already reads | **yes** | definition inlining; contract in `list_todos` |
| unconditional "read this named path" | **yes** | "Read `PATTERNS.md` first" — read in every refactor cell |
| conditional "load it when relevant" | no | `SKILL.md`: **0 reads in 53 transcripts** |
| standing policy about future choices | no | "Do not use `edit`" — used **15 times** anyway |
| withdrawing the tool entirely | **yes** | `--tools` allowlist: `edit` usage → 0, edits landed 0/3 → 6/6 |

The discriminator is **not** whether an action is required. It is whether the
model must **judge relevance** or **apply a rule at a future decision point**.
A one-shot named action lands. A policy does not.

`rust-repair-loop` appears **156 times in qwen3:8b's own reasoning** ("if there
are errors, use rust-repair-loop") against **zero** `SKILL.md` reads. It treats
the description as the skill.

**Consequence not yet tested (task 39):** the skills problem may need one line —
"Read `~/.agents/skills/rust-repair-loop/SKILL.md` first" — rather than the
injection subsystem that was built. pi's own docs list prompting as the first
remedy. Test the cheap version before trusting the expensive one.

### 2. The guards are what make numbers mean anything

Not overhead. Load-bearing, and repeatedly vindicated:

- The **API-frozen check** was added against a purely hypothetical gaming
  vector and caught two real crate-destroying runs **the same day**.
- **clippy cannot lint what does not compile**, so a broken build collapses the
  pedantic count and looks like a triumph: logstat 121→18, fetchcfg 16→1, with
  neither crate building. The delta is now withheld unless the crate compiles.
- `tests_failed == 0` is **vacuously true when zero tests ran**. Refactor now
  also requires `tests_passed > 0`.

Anything autonomous will find these surfaces faster than a model does. Re-audit
before running an unattended loop (task 35).

### 3. A feature that cannot be observed firing has not been tested

The first skill-injection A/B ran eight cells and recorded **zero injections**.
It measured nothing. Only the `guidance_injections` counter revealed that —
without it, it would have shipped as "measured, no effect".

The cause was two bugs: `solved` meant "placeholder gone" without requiring the
crate to build, so units never retried and guidance could not fire; and broken
fills stayed in the tree, poisoning every later unit. Both fixed.

### 4. The model regenerates rather than reproduces

`fetchcfg/src/lib.rs` was rewritten at **32, then 34, then 77 lines** against a
170-line crate — three complete, syntactically valid files that simply omit most
of the code. Not truncation. The model rebuilds a file from memory rather than
preserving what it did not mean to change.

Whole-file write is therefore wrong **at any size**, not merely for large files.

---

## The editing problem (the refactor blocker)

Every primitive tried, and why each fails:

| primitive | status | why |
|---|---|---|
| `edit` (pi built-in) | unusable | byte-exact anchors; 14/15 failed |
| `rust_patch` | deleted | same anchor flaw |
| `replace_lines` | deleted | line numbers shift; called 72× against stale numbering, duplicated a test module 3× |
| `fill_fn` | **works** | body-only, located by name; cannot express a refactor |
| `rust_write` | dangerous | regenerates the file, silently drops the API |

**Nothing left can refactor.** `fill_fn` only swaps a body inside an existing
signature.

**The fix (task 40): `replace_fn`** — replace an entire named function
including its signature. Function-sized output gives the model far less to
lose, and it is the only shape not already eliminated. Do **not** revisit
line-addressed editing.

---

## Environment and traps

- **`rust-gate` must be on `PATH`.** The mutation tools shell out to it by
  name; when missing they still succeed and return no diagnostics, silently
  degrading the loop into writing blind. Symlinked in `~/.local/bin`.
- **Isolate runs with a git-free copy**, not by deleting the `answers` tag:
  `tar -cf - --exclude=.git . | (cd "$RUN" && tar -xf -)`. Peeking becomes
  impossible rather than guarded, and there is no restore step to crash midway.
- **`cargo fix` is actively harmful** over stubs — verified: it rewrites
  `fn val(bytes, idx)` to `fn val(_bytes, _idx)`, sabotaging the task and
  changing a public signature.
- **`rust-analyzer` is not installed** — `/run/current-system/sw/bin/rust-analyzer`
  is a rustup shim with no component behind it.
- **One pi process at a time.** ollama runs `OLLAMA_NUM_PARALLEL=1`.
- **`pgrep -f` matches your own watcher.** A wait-loop whose condition contains
  the process name never exits — this cost 1h40m of a spinning shell this
  session. Filter `grep -v "bash -c"` or use a PID file.
- **pi transcripts are enormous** — a `message_update` per token, each carrying
  the whole partial message. One unit produced **126 MB**. Both binaries now
  compact on session end (74 MB → 151 KB); anything older is just large.

### pi's extension API under `-p` (verified by probe)

- `setActiveTools` / `getAllTools` **throw during extension load** —
  "Extension runtime not initialized."
- `session_start` **never fires in print mode**. A probe extension loaded and
  its handler never ran.
- Therefore **`--tools <allowlist>`** on the command line is the only way to
  withdraw a tool. It spans built-in and extension tools.

---

## What exists

**`rust-gate`** — five gates, diagnostic compaction. Inlines the declaration
for name-not-found errors (rustc points at it and lists nothing). Suppresses
lints caused by unwritten bodies. 18 tests.

**`rust-drive`** — one pi session per function. Snapshots the best tree and
restores it at the end; rolls back a regressing attempt; bounded attempts;
injects the matching `ERRORS.md` section on a retry. 8 tests.

**`kata-bench`** — `--repeat N` with median/range, `--units crate|fn`,
`--tools`, `--arm`, `--no-repair-skill`, `--repair`, wedge detection,
per-cell streaming. 4 tests.

**pi extensions** — `list_todos` (work queue + the tests that define each
contract), `fill_fn` (body splice, refuses unbalanced input), `outline`,
`rust_read`, `rust_write`, `rust_gate`. 36 node test cases.

**bench tooling** — `pi-trace.js` (live transcript), `compare.js` (joins arms,
says "NOT A TEST" when a feature never fired), `skill-payoff.js` (guided vs
unguided retry rate, refuses below n=10), `mine-failures.js` (ranks failure
signatures by attempts burned).

**`textwrap-deep`** — bench-only clone under `bench-deep/`, six stubs, 98/149
at baseline. The kata crates are untouched; ROADMAP.md ordering is unaffected.

---

## Next steps, in order

1. **`replace_fn`** (task 40). Nothing else unblocks refactor, and refactor is
   the only track that can test `rust-design`. Also the uncontaminated holdout —
   private crates, not in training data.
2. **Guard `rust_write`** (task 42) — refuse writes that drop public items,
   same shape as the balance check. Makes it safe, not good.
3. **The cheap skill test** (task 39) — one-line "read this path" against the
   injection subsystem. Possibly deletes a subsystem.
4. **Sweep with repeats** — `--only hex,textwrap-deep --repeat 3` across
   `--units crate|fn`. First trustworthy numbers. Nothing before this should be
   quoted as a result.
5. **Run a second model.** See "The model gap" — after all this work,
   `kata-bench` has compared none. `gemma4:12b` is the cheap control (resident,
   comparable speed) and tells you whether these findings are structural or a
   qwen3 quirk. `qwen3-coder:30b` is the interesting one: excluded on latency
   under a harness where `fill_fn` did not exist, and the driver changes the
   arithmetic from a whole-crate session to ~3 minutes per function.

   Ready to run as-is:

   ```sh
   kata-bench --only hex --models qwen3:8b,gemma4:12b --units fn --repeat 3
   kata-bench --only hex --models qwen3-coder:30b --units fn --repeat 3
   ```

   Keep `qwen3-coder:30b` in its own invocation — at 18 GB it evicts the others
   from GPU, and mixing them in one sweep makes every timing incomparable.
6. Capstones (task 33), restructured as walking-skeleton-then-slices so they
   score incrementally instead of 0/1.
7. Autoresearch loop (tasks 34–36), only after the guards audit.

### Also open

- **Task 28** — `fill_fn` takes the *first* function of a given name.
  `semver/src/parse.rs` declares `from_str` five times. Harmless there by luck.
  Refuse ambiguity rather than guess.
- **Task 38** — `mine-failures.js` found E0609, E0061, E0317, E0223 survive 3+
  consecutive fills and have **no playbook entry**. `ERRORS.md` is Clive's
  curriculum tooling; ask before editing.
- **Task 27** — `outline` was never called for most of the session, then *was*
  called under the driver's per-unit prompt, in a retry that succeeded. Same
  story as `rust_read`. Keep it; measure its call rate.

---

## Autoresearch, if it gets built

Karpathy's loop: one file the agent may change, one metric, a time box, git as
the accept/reject ledger. The part that matters most here is the **transfer
check** — improvements found at depth=12 had to survive at depth=24. That maps
directly onto the contamination problem: **tune on the public construction
crates, verify on the private refactor crates.** An improvement that helps the
tuning set and not the holdout is overfitting the eval.

Throughput is the binding constraint and should be stated before starting: a
cell is 200–800s against one serialised ollama slot, so at n=3 a hypothesis
costs 15–40 minutes. That is tens of experiments per night, not the ~700 that
loop ran. Screen with a cheap proxy; reserve full sweeps for candidates.

---

## Honest summary

Every improvement this session came from the same loop: read a transcript, name
the failure, build against it, measure. None came from a better model, more
tools, or better prose. Three of the four fixes that worked were "show the model
something the toolchain already knew"; the fourth was refusing to write
something that could not compile.

The measurement caught four of my own bugs, including one that would have
shipped `pedantic 121→18` as a win when it was a broken build hiding warnings
from clippy. Two predictions were written down in advance and both were wrong,
which is recorded above rather than quietly dropped.

What remains is not subtle. The refactor track needs a primitive that edits at
function granularity. Everything else is downstream of that.
