This crate works. Every test passes right now and must keep passing after every
edit you make. The exercise is not fixing it — it is making it idiomatic.

Read `PATTERNS.md` in the crate root first. It is the checklist for this
refactor and it names specific functions and line numbers to hunt.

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
