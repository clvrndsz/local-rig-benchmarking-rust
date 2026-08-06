This crate works. Every test passes right now and must keep passing after every
edit you make. The exercise is not fixing it — it is making it idiomatic.

Read `PATTERNS.md` in the crate root first. It is the checklist for this
refactor and it names specific functions and line numbers to hunt.

How to make a change:

- Use `rust_write` to write the **whole file** with your changes applied. It
  runs `cargo check` for you and reports the result.
- Read the file with `rust_read` immediately before writing it, so what you
  write is based on its current contents.
- **Do not use `edit`.** It requires reproducing existing text byte for byte
  and it will fail.
- Change one thing at a time and re-write the file after each change. A large
  rewrite that gets cut off part-way is rejected and wastes the attempt.

Rules:

- **Tests must never go red.** Run `cargo test` after every refactor step. If it
  fails, `git checkout -- src/` and take a smaller step.
- **The pedantic warning count only goes down.** Measure with:
  `cargo clippy --all-targets -- -W clippy::pedantic 2>&1 | grep -c '^warning:'`
  Re-run it after each step; it may never increase.
- **The public API is frozen.** Same names, same signatures, same types.
- **Do not modify any test.** A run that changes a test is discarded.

Work in small steps, verifying after each. Report the starting and final
pedantic counts, and paste the command you used to measure them.
