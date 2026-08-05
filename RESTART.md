# Restart notes — 2026-08-05

Where to pick up. Written at the point of stopping, not reconstructed later.

## State of the machine

- **Desktop `192.168.1.225`** — headless NixOS, RTX 3060 12 GB, ollama 0.32.5
  on CUDA, serving on the LAN. SSH by key as `clvrndsz` or `root`.
- **`OLLAMA_CONTEXT_LENGTH = 16384`** is applied and confirmed in effect
  (`ollama ps` shows `CONTEXT 16384`). This was the single biggest fix of the
  day and every result collected before it is void.
- Models pulled: `qwen3:8b` (7.5 GB at 16k, 100% GPU), `gemma4:12b`,
  `qwen3-coder:30b` (19 GB, splits 42/58 CPU/GPU — too slow for the fast loop).
- **No benchmark is running.** All kata `answers` tags verified present and
  correct against `bench/tasks.toml`. Working trees clean.

## The one thing to do first

**Test `replace_lines`.** Everything else is downstream of whether it works.

```sh
cp ~/Documents/Projects/rust-skills/pi-extensions/rust-agent.ts \
   ~/.pi/agent/extensions/rust-agent.ts
cd /tmp && mkdir -p linetest/src && cd linetest
# Cargo.toml with name = "linetest", then:
cat > src/lib.rs <<'EOF'
pub fn double(x: i32) -> i32 {
    todo!()
}
EOF
export PATH="$HOME/Documents/Projects/rust-gate/target/debug:$PATH"
npx --yes @mariozechner/pi-coding-agent --provider desktop --model qwen3:8b \
  --no-session -p "Implement the todo!() in src/lib.rs to return x*2. Use rust_read then replace_lines."
cat src/lib.rs && cargo check
```

The rewritten `rust-agent.ts` is **written but never executed even once.** Do
not trust it until this passes.

**If it fails:** the answer is that these models cannot do agentic editing at
this size regardless of tool design. Recommendation becomes single-shot
generation locally, agentic loop on a hosted model. Report that rather than
building a third round of tooling.

## What is actually known to work

- **`rust-gate`** — verified, self-hosting, swept 23 kata crates. Diagnostic
  compaction, baselines vs scope, process-group timeouts, hung-test naming.
- **`kata-bench` guards** — control calibration, `answers`-tag blinding,
  INVALID-not-unsolved scoring, vacuous-capstone guard. These caught my own
  errors repeatedly; they are the part that earned its keep.
- **memory extension** for pi — verified writing and indexing.
- **`TestBackend` TUI snapshot** — proven in a scratch crate: renders a ratatui
  UI to inspectable text with no TTY. Not yet built into a tool.
- **Desktop setup** — documented in `~/Documents/Projects/rust-skills/INFERENCE-BOX.md`,
  including the channels-profile repair (`nix-channel --update` had never
  worked on that box since install).

## What is known broken or unbuilt

1. **`kata-bench` edit metric counts attempts, not successes.** Parses
   `tool_execution_start`. This produced a false "0 → 54 edits" result that was
   really 54 failures. Fix in `parse_transcript`: count from
   `tool_execution_end`, split `edits_attempted` / `edits_succeeded`, record
   failure kinds.
2. **Results are buffered.** `main` only writes JSON at the very end, so a
   running benchmark cannot be inspected. Append per cell, print unbuffered.
3. **Reset/restore is not crash-safe.** Killing mid-cell orphans the deleted
   `answers` tag — happened three times (`strsim-rs`, `semver` ×2), each needing
   manual SHA recovery. Add `kata-bench --repair` restoring all tags from
   `tasks.toml`, and run it automatically at startup.
4. **`outline` tool not built.** Signatures without bodies. The highest-value
   remaining tool for anything project-sized: twelve files at ~20 tokens each
   instead of ~2,000.
5. **`cargo_add` and `tui_snapshot` not built.** Both sketched, neither started.

## Chronology of diagnoses — so the same ground is not re-walked

Three root causes, each superseding the last:

1. "Edit schema too complex" — from one transcript where `qwen3:8b` sent
   `{file, content}` instead of `{path, edits[]}`. Built `rust_patch` around
   it. **Wrong.**
2. "Context starved" — ollama defaulted to 4k while `qwen3:8b` supports 40960.
   **Real and fixed**, but not sufficient. At 4k, models made *zero* edit
   attempts; `gemma4:12b` thrashed 54 turns without one.
3. "No way to address a location" — pi's `read` gives no line numbers and its
   `edit` requires byte-exact reproduction of existing text. At 16k the models
   attempt edits and fail: 54 attempts on `hex`, all
   `Could not find the exact text`. **This is the current hypothesis** and what
   `replace_lines` tests.

`rust_patch` was deleted because it carried the identical exact-match flaw as
the tool it was meant to replace.

## Restart sequence

1. Test `replace_lines` (above). Everything hinges on it.
2. Fix the three `kata-bench` defects — metric, streaming, `--repair`.
3. Verify metric against a hand count: re-parse
   `bench/results/1785913867-qwen3-8b-hex.jsonl`; expect `edits_attempted` 54,
   `edits_succeeded` 0.
4. `kata-bench --dry` must still show `strsim-rs` solved 108/108 and `hex`
   unsolved 6/14 before trusting anything.
5. Run the 2×2: `hex,glob,semver` × `qwen3:8b,gemma4:12b` × baseline/tooled,
   all at 16k.
6. Only if a construction cell actually solves: Track B (refactor), then
   `typespeed`, then `tuneshell`.

## Repos

- `~/Documents/Projects/rust-gate` — gate, `kata-score`, `kata-bench`, `bench/`
  (tasks, prompts, capstone specs + hidden acceptance tests). Committed.
- `~/Documents/Projects/rust-skills` — four skills, `pi-extensions/`,
  `INFERENCE-BOX.md`. Committed except tonight's `rust-agent.ts` rewrite.
- Plan file: `~/.claude/plans/temporal-seeking-seahorse.md`

## Honest summary

The measurement infrastructure is sound and repeatedly caught my mistakes. The
agent tooling built on top of it is, so far, one deleted dead end and one
untested rewrite. The largest real improvement all day was a one-line config
change that should have been found in the first hour — `ollama ps` prints the
context length in its default output.
