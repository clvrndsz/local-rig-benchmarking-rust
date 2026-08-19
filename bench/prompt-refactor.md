This crate works. Every test passes right now and must keep passing after every
edit you make. The exercise is not fixing it — it is making it idiomatic.

Read `PATTERNS.md` in the crate root first. It is the checklist for this
refactor and it names specific functions and line numbers to hunt.

How to make a change:

- To change a function, call `replace_fn` with the file path, the function
  name, and the complete new function including its signature. It splices the
  function in place, runs `cargo check`, and reports the result. Attributes and
  doc comments above the function are preserved — you do not resend them.
- If a name is declared more than once, `replace_fn` will refuse and list the
  candidates. Pick one and pass it back as `in_impl`.
- To add something that does not exist yet — a new type, a new trait, a new
  `impl` block — call `rust_write` with the whole file. It will refuse a write
  that drops any public item, test, module, or assertion that exists today, so
  read the file with `rust_read` first and keep everything you are not
  deliberately changing.
- Change one thing at a time and re-check after each change. A large rewrite
  that gets cut off part-way is rejected and wastes the attempt.

Rules:

- **Tests must never go red.** If a change breaks one, revert it with
  `git checkout -- src/` and take a smaller step.
- **The pedantic warning count only goes down.** Measure with:
  `cargo clippy --all-targets -- -W clippy::pedantic 2>&1 | grep -c '^warning:'`
  Re-run it after each step; it may never increase.
- **Every public name that exists today must still exist.** You may change a
  signature, change a type, and add new items. You may not delete, rename, or
  make private anything that is public now.
- **Do not modify any test.** A run that changes a test is discarded.

Work in small steps, verifying after each. Report the starting and final
pedantic counts, and paste the command you used to measure them.
