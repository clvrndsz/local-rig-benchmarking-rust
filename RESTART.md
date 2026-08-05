# Restart notes

Last updated at the end of the second session. Written at the point of
stopping, not reconstructed later.

## Headline: the splice approach works

`fill_fn` produced correct, compiling Rust from `qwen3:8b` — the same model
that landed **zero** edits in 54 attempts the session before.

Captured verbatim in `filltest-partial-result.rs` (scratch dir), from the
harder of two test functions:

```rust
if s.len() % 2 != 0 { return None; }
let mut result = Vec::new();
for i in (0..s.len()).step_by(2) {
    let c1 = s.as_bytes()[i];
    let c2 = s.as_bytes()[i + 1];
    if let Some(high) = hex_val(c1) {
        if let Some(low) = hex_val(c2) { result.push((high << 4) | low); }
        else { return None; }
    } else { return None; }
}
Some(result)
```

Correct odd-length rejection, correct nibble packing, correct error
propagation. `cargo check` clean. File structure intact.

**Why it works:** the model never edits. It writes a function body;
`fill_fn` locates the function by name and splices it in. Nothing to
reproduce, no line numbers to track, no state carried between calls.

**Not yet done:** a full green `cargo test` run. The last attempt was killed
partway (deliberately, to establish a clean environment) after implementing one
of two functions. **First job next session: let one clean run finish.**

## Environment discipline — this cost hours twice

Both episodes that looked like "the model is slow" were contention, not model
behaviour. Symptoms: process alive, **0% CPU**, flat RSS, no TCP connection to
port 11434, zero `POST /v1/chat` in ollama's log.

Causes:
- **Concurrent `npx --yes`** invocations wedge each other on the npm cache.
- **`OLLAMA_NUM_PARALLEL=1`** — ollama serialises, so nothing else may touch
  the desktop during a run.

**Rule: exactly one pi or benchmark process at a time.** Verify clean before
trusting any result:

```sh
pgrep -af "pi-coding-agent|npm exec|kata-bench" | grep -v "pgrep\|bash -c"
ssh clvrndsz@192.168.1.225 'systemctl is-active ollama; ollama ps'
curl -s -o /dev/null -w "%{http_code}\n" http://192.168.1.225:11434/v1/models
```

Also: `pgrep -f "pi-coding-agent" | head -1` matches your own watcher shell.
That produced a wrong "it isn't running at all" call. Filter `bash -c`.

## Machine state at shutdown

- No pi / npx / kata-bench processes running. Verified.
- All seven kata `answers` tags present and matching `bench/tasks.toml`;
  every working tree clean.
- Desktop `192.168.1.225`: headless, ollama active, `CONTEXT 16384` applied.
- `qwen3:8b` 7.5 GB at 16k, 100% GPU. `gemma4:12b` 8.1 GB, 100% GPU.
  `qwen3-coder:30b` splits 42/58 CPU/GPU — keep it out of the fast loop.
- RAM upgrade abandoned (board would not POST). Assume 15 GB permanently.

## The toolset, and what was deleted

Shipped, all **stateless** — nothing requires the model to remember anything
between calls:

| tool | file | purpose |
|---|---|---|
| `list_todos` | rust-fill.ts | work queue: unimplemented fns with signature + docs |
| `fill_fn` | rust-fill.ts | replace a named function's body, auto cargo check |
| `rust_write` | rust-agent.ts | whole-file write, auto cargo check |
| `rust_read` | rust-agent.ts | read with line numbers, for orientation |
| `rust_gate` | rust-agent.ts | fast/full verification |

Two editing primitives were built and **deleted**, both for the same underlying
reason — they required a capability the model lacks:

1. **`rust_patch`** — required `find` to match byte-exactly. Identical flaw to
   pi's built-in `edit`, which is what models were already failing on.
2. **`replace_lines`** — addressed lines by number, which fixed the recall
   problem but introduced a worse one. Line numbers shift after every edit.
   `qwen3:8b` called it **72 times without re-reading**, splicing against stale
   numbering until the crate's test module appeared **three times**. Both
   functions were correctly implemented inside a file that no longer compiled.

**The lesson, twice learned: for small models, fewer stateless tools beat more
flexible ones.** Shipping `fill_fn` and `replace_lines` together let the model
pick the dangerous one — it chose `replace_lines` 72 times against `fill_fn`'s
12.

`fill_fn`'s brace matcher passes 8 hand-written edge cases (braces in strings,
`'}'` char literals, **lifetimes** — `'a` looks like an unterminated char
literal — nested block comments, raw strings with hashes, escaped quotes).
Test lives in the scratch dir as `/tmp/bs.js`; worth promoting into the repo.

## Known defects, unfixed

In `rust-gate/src/bin/kata-bench.rs`:

1. **Edit metric counts attempts, not successes.** Parses
   `tool_execution_start`. This produced a false "0 → 54 edits" report that was
   really 54 failures. Fix: count from `tool_execution_end`, split
   `edits_attempted` / `edits_succeeded`, record failure kinds.
2. **Results buffer until the run ends.** Cannot inspect a run in progress.
   Append per cell, print unbuffered.
3. **Reset/restore is not crash-safe.** Killing mid-cell orphans the deleted
   `answers` tag — happened three times (`strsim-rs`, `semver` ×2), each
   requiring manual SHA recovery. Add `kata-bench --repair` restoring all tags
   from `tasks.toml`; run it automatically at startup.
4. **No wedge detection.** A contention-hung cell burns its whole timeout doing
   nothing. Detect zero-progress (no transcript growth, no ollama request) and
   fail the cell early.

## Next steps, in order

1. **Finish one clean `fill_fn` run** to a green `cargo test`. Nothing else
   running. This is the claim that is nearly proven but not yet closed.
2. Fix the four `kata-bench` defects above.
3. Re-verify calibration: `kata-bench --dry` must show `strsim-rs` solved
   108/108 and `hex` unsolved 6/14.
4. Rewrite the bench prompts around the new primitives — `list_todos` then
   `fill_fn`, rather than the agentic framing that failed.
5. Run the 2×2: `hex,glob,semver` × `qwen3:8b,gemma4:12b` × baseline/tooled.
6. Only after a construction cell actually solves: Track B (refactor), then
   `typespeed`, then `tuneshell`.

## Design direction not yet built

From the research on making local models useful (see the conversation):

- **`outline`** — signatures without bodies. Twelve files at ~20 tokens each
  instead of ~2,000. The direct answer to a 16k ceiling that cannot be raised.
  Highest-value remaining tool.
- **Exact symbol index beats vector search for Rust.** rustdoc JSON into SQLite
  FTS gives exact signatures for the version actually depended on. Semantic
  search belongs over prose (docs, `PATTERNS.md`, past repair transcripts), not
  over type signatures — "semantically similar" is how hallucinated APIs happen.
- **Repair memory** — record every gate failure → fix pair. Compounds over
  time, and is exactly the SFT corpus for the repair-worker fine-tune.
- **`tui_snapshot`** — ratatui `TestBackend` renders a UI to inspectable text
  with no TTY. Proven in a scratch crate. Lets a model see its own interface.
- **`sccache` and `cargo nextest`** — the gate is the inner loop of everything,
  so its latency is the system's latency.

## Repos

- `~/Documents/Projects/rust-gate` — gate, `kata-score`, `kata-bench`, `bench/`
  (tasks, prompts, capstone specs + hidden acceptance tests).
- `~/Documents/Projects/rust-skills` — four skills, `pi-extensions/`
  (memory.ts, rust-agent.ts, rust-fill.ts), `INFERENCE-BOX.md`.
- Plan file: `~/.claude/plans/temporal-seeking-seahorse.md`

## Honest summary

The measurement infrastructure is sound and has repeatedly caught its author's
mistakes. The agent tooling took three attempts: two deleted dead ends and one
that works. The largest single improvement across both sessions was a one-line
config change (`OLLAMA_CONTEXT_LENGTH`) that should have been found in the
first hour — `ollama ps` prints the context length in its default output.
