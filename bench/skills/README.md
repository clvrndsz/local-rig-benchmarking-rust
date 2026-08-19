# Skills — the canonical copies

`rust-repair-loop/ERRORS.md` is **part of the instrument**, not an optional
extra. Every unit prompt in `bench/` contains the line:

> Before your first edit, read `~/.agents/skills/rust-repair-loop/ERRORS.md`.

Install it where that path resolves:

    mkdir -p ~/.agents/skills
    cp -r bench/skills/rust-repair-loop ~/.agents/skills/

Install to **one** location only. pi scans both `~/.agents/skills/` and
`~/.pi/agent/skills/` and would load everything twice.

## Why the prompt names the path instead of relying on the skills mechanism

pi injects skills into the system prompt as name, description and *path*, and
expects the model to `read` the path when a task matches. Measured here, it never
does: `rust-repair-loop` appears **156 times in qwen3:8b's own reasoning** —
"if there are errors, use rust-repair-loop" — and `SKILL.md` was read **zero**
times across 53 transcripts. The model treats the description as the skill.

The discriminator is not whether an action is required. It is whether the model
has to make a **judgement call about relevance**:

| how it reaches the model | reliable? |
|---|---|
| arrives in output it already reads | **yes** — definition inlining, the contract in `list_todos` |
| an unconditional instruction to read a named path | **yes** — obeyed in every cell |
| a conditional fetch it must judge relevant | **no** — 0 reads against 156 stated intentions |

So the path is named unconditionally. Moving that line, or removing it, changes
the instrument and breaks comparability with everything in [RESULTS.md](../../RESULTS.md).
