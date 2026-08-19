# iterkata

A from-scratch ramp from "iterators are magic" to "I write my own".

## The mental model (read this before ex01)

1. An iterator is just a **struct with a `next()` method** you can call yourself.
2. Adapters (`map`, `filter`, `take`, ...) are **structs wrapping structs** — all inert.
3. Consumers (`for`, `collect`, `sum`, ...) are the **only thing that pulls**.
4. Laziness = the wrapping is free; **nothing runs until the pull**.
5. Once you've written `impl Iterator` yourself, there is no magic left.

## The ramp

| ex | file | skill |
|----|------|-------|
| 01 | `ex01_pull` | iterators are cursors — advance them by hand with `.next()` |
| 02 | `ex02_drive` | let a consumer drive: `enumerate` + `map` + `collect` (collect builds MANY things) |
| 03 | `ex03_chain` | adapter vocabulary: `filter`/`sum`/`max_by_key`; your first `&&item` |
| 04 | `ex04_laziness` | PROVE laziness: `take(2)` pulls exactly 2 of 10 through `inspect` |
| 05 | `ex05_result` | the collect-Result flip: `Vec<Result<T,E>>` stream → `Result<Vec<T>,E>`, first error wins |
| 06 | `ex06_countdown` | your FIRST own iterator: the struct is the state, `next()` mutates it |
| 07 | `ex07_bigrams_struct` | your bigrams one-liner hand-rolled: a borrowing iterator (`Chars<'a>` + lookback) |
| 08 | `ex08_adapter` | a GENERIC adapter + extension trait + blanket impl — the itertools trick revealed |
| 09 | `ex09_tree` | iterator replaces recursion: in-order tree walk on an explicit stack; honest `size_hint` |
| 10 | `ex10_lending` | CAPSTONE (optional): why std can't lend, GATs, `windows_mut` over `&mut [i64]` |

## The rules

- **The tests are the spec.** Read them first, every time. Run one exercise with
  `cargo test ex04` (the module name filters for you).
- Replace each `todo!()` following its TODO hint block. Struct/trait skeletons
  are given; the bodies are yours.
- Work top to bottom — each exercise assumes the one before it.
- ex10 is a stretch goal. If it melts your brain, that's correct; come back later.
- Done when: `cargo test` all green, `cargo clippy` quiet.

## Spoilers, rationed

The complete solutions live at the `answers` tag, **one file per exercise**, so
you can leak exactly one answer without seeing the others:

```sh
git diff answers -- src/ex04*.rs     # spoil ONLY ex04
git diff answers                     # spoil everything (don't)
```

Per-file granularity is a feature: peeking at ex04 costs you ex04, not the ramp.

## Editor reps (NvChad)

- `K` on any adapter (`map`, `inspect`, `max_by_key`) — read the real docs in-buffer.
- Write chains **vertically**, one adapter per line — inlay hints then show the
  intermediate type of every stage, which is where the understanding lives.
- `<Space>rr` to run, or `bacon test` in the side pane.
- When a chain confuses you, split it: `let stage1 = ...;` and hover the binding.
