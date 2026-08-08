This crate contains one function and the tests that specify it. The function's
body has been replaced with `todo!()`:

    {{SIGNATURE}}

It is in `{{FILE}}` at line {{LINE}}. Implement it so the tests pass.

Everything you need is in this crate. The doc comment states the contract and
the tests are the specification — read both before you write anything.

Before your first edit, read `~/.agents/skills/rust-repair-loop/ERRORS.md`. It
is a playbook of Rust error codes: each entry gives the canonical fix and a
`Resist:` line naming the wrong fix that looks easier. When the compiler hands
you an error code, look it up there before you change anything.

Follow this loop exactly:

1. Read `{{FILE}}` for the doc comment, the signature and the tests.
2. Replace the `todo!()` in `{{FN}}` with an implementation.
3. Run `cargo check`. If it reports an error, fix `{{FN}}` and check again.
   Stay in that loop until it compiles.
4. Run `cargo test`. If a test fails, read the failure and go back to step 2.

If a diagnostic says a variant, field, method or type was **not found**, you
have the wrong name. Read the file the error points at, find the names that
actually exist, and use one of them. Never guess a second name of the same
kind — the compiler has already told you where the answer is.

Rules:

- Change only the body of `{{FN}}`.
- Never modify a test — not an assertion, not a name, and never add
  `#[ignore]`.
- Do not add dependencies.
- No `todo!()` or `unimplemented!()` may remain.

You are done when `cargo test` passes. Report that output as your final message.
