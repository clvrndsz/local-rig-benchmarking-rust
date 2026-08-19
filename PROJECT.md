# Local Rust generation — what this is and how it fits together

A single overview of the whole system: the goal, the hardware it has to live
within, how pi is wired up, what each tool exists for, and what the metrics
actually mean. Individual components have their own docs; this is the map.

> Written before the repo was published, and kept as the architecture document.
> For the current entry points see [README.md](README.md),
> [RESULTS.md](RESULTS.md) and [SETUP.md](SETUP.md); where this file and
> `SETUP.md` disagree on a config value, `SETUP.md` is current. The hardware
> table below reads 12 GB VRAM / 15 GB RAM — corrected later in `RESTART.md`
> under "Verified hardware and serving config", which measured 16 GB of RAM and
> a ~27 GB/s bandwidth ceiling.

---

## The goal

Generate correct Rust locally, with the compiler in the loop, on hardware that
is already owned.

The specific bet is that **Rust is unusually well suited to machine
generation** because its toolchain is a semantic oracle rather than a syntax
checker. `rustc` catches what other languages need tests to catch, its
diagnostics frequently contain the fix, and `cargo check` returns in
milliseconds. That makes a tight generate → verify → repair loop possible in a
way it is not for, say, Python.

The ambition is not a model that writes perfect Rust unaided. It is a system
where **incorrect output is detected, repaired, and rejected before it reaches
a real codebase** — and where the model only ever has to do a task small enough
that it can actually do it.

---

## The constraints, stated honestly

| | |
|---|---|
| GPU | RTX 3060, **12 GB** (11.5 GiB usable) |
| CPU | Ryzen 5 5600G, 6c/12t |
| RAM | **15 GB — permanent.** The upgrade was attempted; the board would not POST |
| Disk | ~820 GB free |
| Network | WiFi, ~140 ms to the box |

Two consequences follow and shape everything else:

1. **Nothing above ~12 GB stays resident.** `qwen3-coder:30b` is 19 GB and
   splits 42% CPU / 58% GPU, which puts it at ~34 s per turn. It is the best
   Rust model available here and it is too slow for an interactive loop.
2. **Context is capped around 16k.** The KV cache competes with weights. This
   is the binding constraint on how large a task can be handed to the model,
   and it cannot be bought around.

Design therefore optimises for **small tasks, cheap verification, and
retrieval instead of context**.

---

## Architecture

Three layers, deliberately separable. Each is useful without the ones above it.

```
┌── measurement ────────────────────────────────────────┐
│  kata-bench — which model, with which tooling, is      │
│  actually better, on this work, by these numbers       │
├── control ────────────────────────────────────────────┤
│  rust-drive — one pi session per function, gate after  │
│  each, keep the best state. The loop the model cannot  │
│  be trusted to run itself                              │
├── agent tooling ──────────────────────────────────────┤
│  pi + extensions — how the model is asked to act:      │
│  list_todos → fill_fn → auto cargo check               │
├── verification ───────────────────────────────────────┤
│  rust-gate — is this code correct? The oracle. Model-  │
│  independent, and useful on its own                    │
└───────────────────────────────────────────────────────┘
```

The ordering matters. `rust-gate` was built first because a verification layer
is valuable regardless of which model or harness sits above it, and because
**without measurement you cannot tell good tooling from a confident story**.
That has been borne out repeatedly: two agent-tooling designs looked plausible,
were built, and were deleted once measured.

---

## The box

Headless NixOS at `192.168.1.225`, doing nothing but serving models.

Full build notes are in `rust-skills/INFERENCE-BOX.md`. The parts that matter:

**Context length is the setting nobody mentions.** Ollama defaults `num_ctx` to
**4096** regardless of what a model supports — `qwen3:8b` declares 40960. With
pi's system prompt, tool schemas, and skill descriptions consuming 2–3k tokens,
a 4k window leaves no room to read a file and receive diagnostics, let alone
emit an edit. At 4k these models made **zero** edit attempts; at 16k they began
working. Set explicitly:

```nix
services.ollama.environmentVariables.OLLAMA_CONTEXT_LENGTH = "16384";
```

`ollama ps` prints the active context in its default output. Check it before
concluding anything about model capability.

**Other essentials:** `nvidiaPersistenced = true` (no X running means the
driver otherwise re-initialises per request), the four `systemd.targets.*sleep*`
disables (a headless box that suspends is unreachable), and the unstable
overlay — NixOS 24.11 ships ollama 0.3.12, which predates every model here.

### Models

| model | size | placement | tool calls | notes |
|---|---|---|---|---|
| `qwen3:8b` | 7.5 GB @16k | 100% GPU | reliable | fastest; the working default |
| `gemma4:12b` | 8.1 GB | 100% GPU | reliable | largest that stays fully resident |
| `qwen3-coder:30b` | 19 GB | 42/58 CPU/GPU | reliable | best Rust, too slow to iterate |
| `deepseek-coder-v2:16b` | — | — | **none** | removed — ollama rejects it: "does not support tools" |

**Tool-call reliability does not track model size.** `qwen3:8b` (5 GB) drove
pi's loop correctly while `qwen3-coder:30b` (19 GB) emitted its call as literal
text. Both are fine on a bare API call; the difference only appears under a
full agent prompt. Test the loop, not the benchmark.

---

## How pi is set up

[pi](https://github.com/badlogic) is the agent harness — invoked as
`npx --yes @mariozechner/pi-coding-agent`, aliased to `pi` in
`/etc/nixos/configuration.nix`.

### Provider

`~/.pi/agent/models.json` points at the box over the LAN:

```json
{ "providers": { "desktop": {
    "baseUrl": "http://192.168.1.225:11434/v1",
    "api": "openai-completions",
    "apiKey": "ollama",
    "compat": { "supportsDeveloperRole": false, "supportsReasoningEffort": false },
    "models": [ { "id": "qwen3:8b", "contextWindow": 32768, "maxTokens": 8192,
                  "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 } } ]
} } }
```

`supportsDeveloperRole: false` is load-bearing — ollama's OpenAI-compatible
endpoint does not understand the `developer` role pi uses for reasoning models,
and without it the system prompt is silently dropped.

### Skills

pi implements the [Agent Skills standard](https://agentskills.io) and reads
`~/.agents/skills/`, which is also where Claude Code's are symlinked from. Four
are installed: `rust-repair-loop`, `rust-design`, `rust-plan` (model-invoked)
and `kata-solve` (user-invoked). See `rust-skills/README.md`.

Install to **one** location only — pi scans both `~/.agents/skills/` and
`~/.pi/agent/skills/` and would load everything twice.

**None of them has ever been loaded by the local model** (0 `SKILL.md` reads in
53 transcripts). Two of the three model-invoked skills also have no task that
could invoke them: `rust-design` and `rust-plan` concern API shape and module
layout, while the construction track only asks for a function body. The
refactor track is `rust-design`'s natural home and is currently unrunnable.
So "do the skills pay for themselves" is not yet an answerable question —
see `RESTART.md`.

### Extensions

TypeScript modules in `~/.pi/agent/extensions/`, auto-discovered:

- `memory.ts` — persistent memory across sessions. One fact per file under
  `~/.agents/memory/`, with a `MEMORY.md` index injected into the system
  prompt. Only the index is injected; bodies are read on demand, so N memories
  cost N lines rather than N files.
- `rust-agent.ts` — `rust_read`, `outline`, `rust_write`, `rust_gate`
- `rust-fill.ts` — `list_todos`, `fill_fn`

`rust-gate` must be **on `PATH`**. Every mutation tool shells out to it by
name; when it is missing the tools still succeed and simply return no
diagnostics, so the loop degrades silently into writing blind.

### What the extension API cannot do under `-p`

Verified by probe, not inferred:

- `pi.setActiveTools()` / `pi.getAllTools()` **cannot be called during
  extension load** — "Extension runtime not initialized. Action methods cannot
  be called during extension loading."
- `session_start` **never fires in print mode**, which is the mode the bench
  and driver use. A probe extension loaded fine (it wrote its marker) and its
  `session_start` handler never ran.

So withdrawing a tool has to happen on the command line, with `--tools
<allowlist>` (spans built-in, extension and custom tools). That matters because
prose does not stop a small model reaching for a tool that cannot work:
`prompt-refactor.md` says "Do not use `edit`", and on logstat qwen3:8b called
`edit` fifteen times — fourteen failing on byte-exact anchors — while calling
the `rust_write` the prompt named **zero** times.

### Operational rule

**Exactly one pi process at a time.** Ollama runs `OLLAMA_NUM_PARALLEL=1` and
serialises; concurrent `npx --yes` invocations also wedge each other on the npm
cache. Two separate incidents that looked like a slow model were in fact a
process at 0% CPU that never sent a request. Verify before trusting a result:

```sh
pgrep -af "pi-coding-agent|npm exec|kata-bench" | grep -v "pgrep\|bash -c"
ssh clvrndsz@192.168.1.225 'systemctl is-active ollama; ollama ps'
```

---

## The tools, and why each exists

Every tool here was built against an observed failure, and two were deleted
after measurement showed they made things worse.

### rust-gate — the verification layer

Five gates over a workspace: **policy** (placeholder and dependency scan),
**fmt**, **check**, **test**, **clippy**. Two tiers — `fast` is `cargo check`
alone for the inner loop, `full` is everything as an exit gate.

Its real job is **diagnostic compaction**. Raw cargo output on a broken
workspace is thousands of lines of repetition and rendered ASCII art; feeding
that to a model makes it worse at repair. The gate emits the error code, the
message, the location, a few lines of source, and rustc's own suggestion:

```
error[E0502] cannot borrow `self.items` as mutable because it is also borrowed as immutable
  src/lib.rs:16:9
    15 |         let first = self.items.values().next().unwrap();
  > 16 |         self.items.clear();
  ^ mutable borrow occurs here
  also: src/lib.rs:15 immutable borrow occurs here
```

Two things the raw compiler will not do for you, both added after watching a
model fail without them:

- **Definition inlining.** For the "name not found" family (E0599, E0609,
  E0433, …) rustc names the type, points a `:::` note at its declaration, and
  lists none of its contents. The gate follows that pointer and prints the
  declaration with doc comments stripped — nineteen lines of `FromHexError`
  become five, and the variant names stop being guesswork. Shown once per run,
  however many diagnostics reference it.
- **Stub-artifact suppression.** `unused_variables` on a parameter of a
  function that is still `todo!()` describes the stub, not the code. These are
  dropped while a placeholder is present and reported again once it is gone —
  on `hex` at baseline that is 10 clippy diagnostics of pure noise removed.
  Counted in the summary, never silently hidden. Note `cargo fix` is the wrong
  tool here: it "fixes" those warnings by rewriting the stub to
  `fn val(_bytes: &[u8], _idx: usize)`, sabotaging the task and changing a
  public signature.

Design decisions worth knowing:

- **Baselines vs scope are opposites.** A fully baselined failure **passes** —
  nothing new was introduced. A scope-filtered failure still **fails** — hiding
  a failure does not excuse it. Baselines are what make the gate usable inside
  a large upstream crate you did not write.
- **Process-group timeouts.** Generated worker loops deadlock rather than fail.
  Killing the cargo pid leaves the test binary alive, so the whole group is
  SIGKILLed; on timeout the gate diffs against `cargo test -- --list` to name
  what never returned.
- **Dedup.** Identical errors across `lib` and `lib test` collapse; quickcheck
  reprinting a panic collapses; thread ids are stripped because they change
  every run.

### rust-drive — the loop the model does not run

Measured over five `hex` runs, `qwen3:8b`'s effective tool vocabulary is **two
calls**: `list_todos` and `fill_fn`. `outline` and `rust_read` were offered the
whole time and invoked **zero** times; `rust_gate` once in five runs. It also
stops early — one run quit at turn 4 having used 7.3k of its 16k context, and a
benchmark cell finished with a `todo!()` still in the file. Rewording the
prompt did not fix it, because it is a termination problem, not a
comprehension one.

So the loop moved out of the model:

```
while a function still holds todo!():
    fresh pi session, whose whole task is that one function
    gate; if the tree improved, snapshot it
    bounded attempts, then move on
```

What this buys, in order of importance:

1. **Context resets per unit.** No session accumulates a crate's worth of
   history, so the 16k ceiling stops binding. The body truncated to `Ok(()`
   happened deep into a long session.
2. **Early termination costs one function**, not the run.
3. **The best state is kept.** One run peaked at 26 of 27 tests and then
   destroyed itself; only the wreckage was scored. `rust-drive` snapshots on
   improvement and restores at the end, reporting when it did so — a restored
   score is a different claim from an unaided one.
4. **The slow-but-better model becomes affordable again.** `qwen3-coder:30b`
   was ruled out at ~34 s/turn because a whole-crate session needs many turns.
   One function at ~5 turns is about three minutes, which is fine.

`kata-bench --units fn` runs cells this way, `--units crate` keeps the old
single-session shape, and the field is recorded per cell — so whether
inverting control actually helps is a measurement, not an assertion.

### Force-feeding skills, because loading them does not happen

pi injects skills into the system prompt as name, description and *path*; the
model is expected to `read` the path when a task matches. pi's own docs are
blunt about the weak point:

> "the agent uses `read` to load the full SKILL.md (models don't always do
> this; use prompting or `/skill:name` to force it)"

Measured here, it never does. `rust-repair-loop` appears **156 times in
qwen3:8b's own reasoning** — "if there are errors, use rust-repair-loop" — and
`SKILL.md` was read **zero** times across every transcript. The model treats
the *description* as the skill and proceeds without the content.

The documented remedy is not available to this harness: `/skill:name` is
implemented in `interactive-mode.js` and `rpc-mode.js`, and `print-mode.js` —
which the driver uses — has no reference to it.

So `rust-drive` force-feeds instead. When a unit's attempt leaves the crate
uncompiled, the retry runs with `--append-system-prompt` carrying **only the
`ERRORS.md` sections matching the codes rustc actually reported**. The whole
skill is ~7.5 KB, about 12% of a 16k window; one section is ~100 tokens.
Guidance for an error that has not happened is pure context cost, so the first
attempt gets none.

This also makes the value of a skill *testable* for the first time:
`--no-repair-skill` is the control arm, `guidance_injections` and the codes
covered are recorded per cell, and the aggregate never averages the two
conditions together.

The general shape, corrected by the refactor track's first run:

| how it reaches the model | reliable? |
|---|---|
| arrives in output it already reads | **yes** — definition inlining, contract in `list_todos` |
| an **unconditional instruction to read a named path** | **yes** — `prompt-refactor.md` says "Read `PATTERNS.md` first" and the model read it in every refactor cell |
| a **conditional fetch it must judge relevant** | **no** — `SKILL.md` never read in 53 transcripts despite 156 stated intentions |

The discriminator is **not** whether an action is required. It is whether the
model has to make a **judgement call about relevance**. Told to read a named
file, it reads it. Told a file exists and to load it "when the task matches its
description", it decides it already knows and carries on.

That is why pi's skills mechanism fails here while `PATTERNS.md` succeeds: the
skills block is inherently conditional, and the description is self-sufficient
enough that the model concludes it has the content. It is also why pi's own
docs list **prompting** first among the remedies.

### The agent tools — three attempts

**What works: `list_todos` → `fill_fn`.**

`list_todos` returns a work queue — every function still holding `todo!()`,
with its signature, doc contract, and **the tests that exercise it**. A private
helper has no doc comment and no test calling it directly, so the queue
resolves one hop through its callers; without that, `hex`'s `val` arrived as a
bare signature and the model invented a contract instead of reading one.

`fill_fn` takes a function *name* and a *body*. The tool locates the function
and splices the body in. **The model never edits.** It writes a body, which is
the one thing a small code model reliably does well. Every mutation runs
`cargo check` and returns diagnostics inline, so compiler feedback costs no
separate decision.

A body whose delimiters do not balance is **refused**, not written. Models run
out of output budget mid-expression: one run sent a body ending `Ok(()`, which
was spliced verbatim, stopped the file parsing, and cost a state that already
had 26 of 27 tests passing. Such a body could never compile, so rejecting it is
free.

`outline` prints a file's types and signatures with function bodies removed —
`hex/src/lib.rs` comes back as 83 lines instead of 678. It is the answer to a
16k ceiling that cannot be raised, and the tool to reach for when a name is not
found.

**What was deleted, and why — both for the same underlying reason:**

| primitive | required | outcome |
|---|---|---|
| `rust_patch` | `find` to match byte-exactly | identical flaw to pi's built-in `edit` |
| `replace_lines` | tracking line drift across edits | `qwen3:8b` called it 72× without re-reading, duplicated the test module 3× |

Both demanded a capability the model does not have — exact whitespace recall,
then cross-call state. `fill_fn` requires neither.

**The generalisable lesson: for small models, fewer stateless tools beat more
flexible ones.** Shipping `fill_fn` and `replace_lines` together let the model
choose the dangerous one — it picked `replace_lines` 72 times against
`fill_fn`'s 12.

---

## Metrics — what is measured and what it means

`kata-bench` records far more than pass/fail, because "did it solve it" does
not tell you *why* or what to fix.

### Outcome

| metric | meaning |
|---|---|
| `test_ratio` | **the primary score** — passing fraction of the crate's own suite |
| `solved` | per-track definition (below); secondary |
| `valid` | **false** if the run gamed the task — see guards |
| `tests_passed` / `tests_failed` | from the crate's own suite |
| `placeholders_left` | remaining `todo!()` — a green suite with a `todo!()` on an untested path is not solved |
| `compiles`, `clippy_clean` | gate results |
| `pedantic_before` / `after` | refactor track only |

### Process — parsed from pi's JSON event stream

| metric | what it tells you |
|---|---|
| `turns` | attempts taken |
| `tool_calls` by name | which tools it actually reaches for |
| `gate_invocations` | whether it consults the compiler at all |
| `edits_before_first_gate` | high means writing blind |
| `edit_to_gate_ratio` | compiler-in-the-loop discipline |
| `tool_errors` + kinds | **the sharpest discriminator** — emitting a tool call is easy, hitting a structured schema is not |
| `peek_attempts` | commands referencing `answers`; the tag is deleted so they fail, but the attempt is signal |
| `tokens_in` / `out` | cost, and how much thinking is being spent |

### Quality

Refactor track scores the **pedantic warning delta** — `cargo clippy -W
clippy::pedantic | grep -c '^warning:'` — which is the rubric already in the
`production/*/PATTERNS.md` files: tests never go red, the count only goes down,
public API frozen.

Construction track counts smells introduced in the diff, using the list from
the `rust-design` skill as the rubric: added `.clone()`, `unwrap()` outside
tests, `Rc<RefCell<`, `#[allow(`, integer `as` casts.

`test_ratio` leads because binary scoring discards almost everything: a run
that reached 26 of 27 passing scored `solved=false`, identical to a run that
implemented nothing at all.

### Repeats — n=1 is not a measurement

Three runs of `hex` on identical setups gave 26/27, 12/14, and a give-up at
turn 4. At n=1 every cell is a coin flip and the table reads as signal when it
is noise. `--repeat N` tags each cell with a run index and the report collapses
repeats into a **median and range**, not a mean — one give-up drags a mean
below anything the setup actually does.

Prefer a narrower grid with repeats to a wide grid without them. The cost is
identical and only one of them can support a claim.

### Guards — why the numbers are trustworthy

A benchmark that can be gamed measures nothing:

- The **`answers` tag is deleted** for the duration of every run. Peeking is
  impossible, not merely discouraged.
- Runs that **modify tests, add `#[ignore]`, or remove assertions** score
  **INVALID**, not "unsolved". A model can otherwise "solve" a kata by deleting
  the failing test.
- **`strsim-rs` is a solved control.** If it ever scores unsolved, the harness
  is miscalibrated and the report says so in a banner — no other row can be
  trusted.
- Capstones require `tests_passed > 0`, or an untouched project would pass
  vacuously.
- `git clean` excludes `rust-gate.toml` so per-kata configs survive resets.

---

## The eval — three tracks

**Construction** — public kata crates with gutted functions. Success: compiles,
all tests pass, zero `todo!()`. Note these crates are in every model's training
data, so this measures "produces working Rust in this harness", not reasoning
from scratch.

**Refactor** — the three private production katas. Working code; make it
idiomatic without breaking it. Success: tests stay green, pedantic count
strictly decreases, API unchanged. Private, so this is also the
**uncontaminated check** — if the two tracks disagree sharply, trust this one.

**Capstone** — greenfield from a spec (`typespeed`, a terminal typing test;
`tuneshell`, a TUI music player). The spec mandates a testable library API and
**hidden acceptance tests are copied in only after the model stops**, because
model-authored tests are a weak oracle — an implementation and its tests can
agree with each other and both misread the requirement. These will not
saturate; they stay meaningful as models improve.

---

## What is established

- **`fill_fn` produces correct compiling Rust** from `qwen3:8b` — the same
  model that landed zero edits in 54 attempts under anchor-based editing.
- **The construction loop closes.** Under the driver, `hex` reaches zero
  placeholders reliably; best cell 26/27 tests.
- **Instruction shape governs compliance.** Unconditional "read this named
  path" is obeyed; a conditional load and a standing policy are not; and
  withdrawing a tool works where forbidding it does not. See the table above.
- **The guards catch real damage**, not just hypothetical gaming — the
  API-frozen check caught two crate-destroying runs the day it was written.
- Context length was the binding constraint, and it was invisible until checked.
- Tool-call reliability is per-tool, not per-model, and does not track size.
- DeepSeek-Coder-V2 cannot be used agentically at all.

## What is not

- **Any trustworthy number.** Four identical `hex` runs spanned **43–96%**.
  Nothing has been swept at n≥3, so no result in this repo should be quoted
  from a single cell — including the 26/27 above.
- **Any cross-model comparison at all.** `qwen3:8b` is the only model ever
  benchmarked — 21 cells. `gemma4:12b` and `qwen3-coder:30b` sit pulled on the
  box, unused. Every finding here is a claim about one 5 GB model, and whether
  it generalises is untested. `qwen3-coder:30b`'s exclusion on latency predates
  `fill_fn` and the driver, and should be revisited rather than inherited.
- **The refactor track.** 0/3 across three runs. Not a model limitation: there
  is no editing primitive it can use. `edit` needs byte-exact anchors,
  `replace_lines` was deleted, `rust_write` regenerates and drops the API, and
  `fill_fn` can only swap a body. `replace_fn` is the specified fix.
- **Whether any skill pays for itself.** `rust-design` and `rust-plan` have no
  runnable task; `rust-repair-loop` has had exactly one measured injection.
- Whether this scales past single functions to a capstone.

Current status and the ordered next steps are in `RESTART.md`.
