Some functions in this crate have had their bodies replaced with `todo!()`.
Implement them so the crate's own tests pass.

Before your first edit, read `~/.agents/skills/rust-repair-loop/ERRORS.md`.
It is a playbook of Rust error codes: each entry gives the canonical fix and a
`Resist:` line naming the wrong fix that looks easier. When the compiler hands
you an error code, look it up there before you change anything.

Follow this loop exactly:

1. Call `list_todos`. That is the work queue. Do not read files to hunt for
   `todo!()`.
2. Take the first function in the queue. If you need its contract, call
   `rust_read` on the test file or test module with `start` and `end` to read
   only the relevant test. Never read a whole file.
3. Call `fill_fn` with the file path, the function name, and the body. Supply
   only the statements that go inside the braces — no signature, no outer
   braces.
4. `fill_fn` runs `cargo check` itself and returns the diagnostics. If it
   reports an error, call `fill_fn` again on that same function with a
   corrected body. That is the repair loop; stay in it until the function
   compiles.
5. Go back to step 1 for the next function.

If a diagnostic says a variant, field, method or type was **not found**, you
have the wrong name. Call `outline` on the file the error points at, read the
names that actually exist, and use one of them. Never guess a second name of
the same kind — the compiler has already told you where the answer is.

`fill_fn` is the only way you may change code. Do not use `edit`, `write`, or
`bash` to modify a file.

Rules:

- Never modify a test — not an assertion, not a name, and never add
  `#[ignore]`.
- Do not add dependencies.
- No `todo!()` or `unimplemented!()` may remain when you finish.

You are done when `list_todos` returns nothing and `rust_gate` with tier=full
reports the test gate passing. Report that output as your final message.
