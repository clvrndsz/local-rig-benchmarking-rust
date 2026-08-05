# Local Rust generation — what this is and how it fits together

A single overview of the whole system: the goal, the hardware it has to live
within, how pi is wired up, what each tool exists for, and what the metrics
actually mean. Individual components have their own docs; this is the map.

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

### Extensions

TypeScript modules in `~/.pi/agent/extensions/`, auto-discovered:

- `memory.ts` — persistent memory across sessions. One fact per file under
  `~/.agents/memory/`, with a `MEMORY.md` index injected into the system
  prompt. Only the index is injected; bodies are read on demand, so N memories
  cost N lines rather than N files.
- `rust-agent.ts` — `rust_read`, `rust_write`, `rust_gate`
- `rust-fill.ts` — `list_todos`, `fill_fn`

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

### The agent tools — three attempts

**What works: `list_todos` → `fill_fn`.**

`list_todos` returns a work queue — every function still holding `todo!()`,
with its signature and doc contract. The model never navigates the crate.

`fill_fn` takes a function *name* and a *body*. The tool locates the function
and splices the body in. **The model never edits.** It writes a body, which is
the one thing a small code model reliably does well. Every mutation runs
`cargo check` and returns diagnostics inline, so compiler feedback costs no
separate decision.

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
| `solved` | per-track definition (below) |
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
  Evidence in `bench/filltest-partial-result.rs`.
- Context length was the binding constraint, and it was invisible until checked.
- Tool-call reliability is per-tool, not per-model, and does not track size.
- DeepSeek-Coder-V2 cannot be used agentically at all.

## What is not

- A full green `cargo test` from an unattended run. Nearly closed, not closed.
- Any trustworthy cross-model scores. Everything collected before the context
  fix is void, and the runs since have been interrupted deliberately.
- Whether any of this scales past single functions to a capstone.

Current status and the ordered next steps are in `RESTART.md`.
