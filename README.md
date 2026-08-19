# Which local model actually writes correct Rust?

A benchmark, and the tools it needed. Five local models were run against 20 real
Rust functions gutted to `todo!()`, with the compiler in the loop and a fixed
edit budget, scored on tests that were **measured** to depend on the missing
body — so a model that does nothing scores zero rather than 67%.

| model | solved | edits | wall | s/solve |
|---|---|---|---|---|
| `gpt-oss:20b` | **35/48** | 75 | 5.1 h | 521 |
| `gemma4:26b-a4b-it-qat` | 34/48 | 79 | 12.5 h | 1321 |
| `qwen3.6:35b-a3b` | 29/48 | 61 | 18.5 h | 2298 |
| `qwen3-coder:30b` | 25/48 | 245 | 3.8 h | 542 |
| `qwen3:8b` | 11/48 | 264 | 8.0 h | 2628 |

240 chains, on a single RTX 3060. **[RESULTS.md](RESULTS.md)** has the per-unit
breakdown, the chain-shape A/B, the models that were excluded and why, and the
caveats. **[SETUP.md](SETUP.md)** is the exact instrument.

## What the numbers say

**Model size does not predict tool use.** `qwen3:8b` at 5 GB drove the agent loop
correctly while `qwen3-coder:30b` at 19 GB emitted its calls as literal text.
`ollama show` reporting `tools` was true for two models that then failed to emit
a single structured call. Test the loop, not the spec sheet.

**There is a wall at about 73 reference lines and nothing crosses it.**
`glob-matches-from` is 0/30 across every model and both chain shapes;
`heck-transform` is 1/30. The cliff cuts across assigned difficulty tiers — a
tier-2 unit at 48 lines, a tier-5 at 24 — which is what makes it a property of
the task rather than of the labelling.

**Edit count is a distress signal, not an effort signal.** Solved cells take
about one edit, in every model measured. The two models that spent the most edits
solved the least.

**The biggest single defect found was in the harness, not in any model.**
`rust-gate` printed "all gates passed" after running `cargo check` alone, so
models reported passing tests they had never run — 53% of one model's failures.
Every number measured before that fix is void and quarantined in
`bench/FINDINGS-prefix.md`. This is why the repo leads with how the instrument is
verified, and why `--dry` runs before anything else.

## The tools

Four, each built against an observed failure. Two more were built, measured, and
deleted.

**`rust-gate`** — the verification layer, and useful on its own. Five gates over
a workspace (policy, fmt, check, test, clippy) whose real job is **diagnostic
compaction**: raw cargo output on a broken workspace is thousands of lines of
repetition and rendered ASCII art, and feeding that to a model makes it *worse*
at repair. The gate emits the error code, the message, the location, a few lines
of source, and rustc's own suggestion. It also inlines type declarations rustc
merely points at, and suppresses warnings that describe the stub rather than the
code. See [docs/rust-gate.md](docs/rust-gate.md).

**`bench/retry.mjs`** — the measurement. N fresh sessions per function, each
handed a **digest** of what previous attempts tried and what the compiler said,
rather than an accumulated context. Between attempts the best state so far is
restored, so a later attempt cannot destroy an earlier one — measured necessity:
one unit hit 27/28 across seven cells and lost it.

**`bench/ladder.mjs`** — the same loop across all 20 units, two modes, N repeats.

**`rust-drive`** — fills a crate's `todo!()` functions by running one agent
session *per function*, because the model cannot be trusted to decide when the
job is done. It stopped early with work outstanding and context to spare, and
rewording the prompt did not fix it, because it is a termination problem rather
than a comprehension one.

**`bench/extensions/`** — the agent tools themselves. `fill_fn` takes a function
*name* and a *body* and splices it in; the model never edits, because writing a
body is the one thing a small code model reliably does well. A body whose
delimiters do not balance is **refused**, not written — models run out of output
budget mid-expression, and one run sent a body ending `Ok(()` that was spliced
verbatim and destroyed a state with 26 of 27 tests passing.

Two primitives were deleted after measurement: `rust_patch` needed byte-exact
matching, and `replace_lines` needed the model to track line drift across calls
— `qwen3:8b` called it 72 times without re-reading and duplicated a test module
three times. **For small models, fewer stateless tools beat more flexible ones.**

## Reproduce it

```sh
cargo install --path .                  # rust-gate must be on PATH
export RUST_KATAS=~/katas
./katas/bootstrap.sh                    # clone upstream at pinned commits, build the units
cp bench/extensions/*.ts ~/.pi/agent/extensions/
mkdir -p ~/.agents/skills && cp -r bench/skills/rust-repair-loop ~/.agents/skills/

node bench/ladder.mjs --dry             # PROVE THE FLOOR: every unit must read 0/N
node bench/retry.mjs --model gpt-oss:20b --unit hex-val --attempts 2 --max-edits 4
node bench/sweep-report.mjs
```

The floor check is not ceremony. It has caught three defects that would have made
every score meaningless — see [SETUP.md](SETUP.md).

Windows: run the harness under **WSL2** with ollama native on Windows. The
harness needs `rsync`, `patch`, `timeout`, `bash` and POSIX process-group kills;
`kill_group` is a no-op under `#[cfg(not(unix))]`, so a hung test binary would
survive its own timeout.

## Layout

| path | what |
|---|---|
| `src/` | `rust-gate`, `rust-drive`, `kata-bench`, `kata-score` |
| `bench/` | the harness, the units, the prompts, the reports |
| `bench/extensions/` | the pi tools the benchmark measures — canonical copies |
| `bench/skills/` | `ERRORS.md`, part of the instrument |
| `bench/results/` | every scored chain behind [RESULTS.md](RESULTS.md) |
| `katas/` | upstream pins, vendored crates, `bootstrap.sh` |
| [`PROJECT.md`](PROJECT.md) | the architecture and why each layer exists |
| [`RESTART.md`](RESTART.md) | the working log — state, open issues, traps |
| [`bench/FINDINGS.md`](bench/FINDINGS.md) | per-model findings as they landed |

`RESTART.md` and `FINDINGS.md` are session notes, not polished prose. They are
here because the reasoning behind a number is worth more than the number, and
because they record what was believed *before* it was checked — including the
predictions that turned out wrong.

## Provenance and licence

Upstream crates, pinned commits and licences: [THIRD-PARTY.md](THIRD-PARTY.md).
**No `LICENSE` file yet** — until one is added, no reuse rights are granted.
