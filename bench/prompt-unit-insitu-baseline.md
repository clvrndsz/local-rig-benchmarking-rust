Exactly one function in this crate has had its body replaced with `todo!()`:

    {{SIGNATURE}}

It is in `{{FILE}}` at line {{LINE}}. Implement it so the crate's tests pass.

Nothing else in this crate is broken. Every other function is already correct,
and the surrounding code is often where the rule you need is written down.

Before your first edit, read `~/.agents/skills/rust-repair-loop/ERRORS.md`. It
is a playbook of Rust error codes: each entry gives the canonical fix and a
`Resist:` line naming the wrong fix that looks easier. When the compiler hands
you an error code, look it up there before you change anything.

Follow this loop exactly:

1. Read `{{FILE}}` around line {{LINE}} for the doc comment and signature, and
   the test module for the tests that exercise `{{FN}}`.
2. Replace the `todo!()` in `{{FN}}` with an implementation.
3. Run `cargo check`. If it reports an error, fix `{{FN}}` and check again.
   Stay in that loop until it compiles.
4. Run `cargo test`. If a test fails, read the failure and go back to step 2.

If a diagnostic says a variant, field, method or type was **not found**, you
have the wrong name. Read the file the error points at, find the names that
actually exist, and use one of them. Never guess a second name of the same
kind — the compiler has already told you where the answer is.

Rules:

- Change only the body of `{{FN}}`. Do not edit any other function, in this
  file or any other.
- Never modify a test — not an assertion, not a name, and never add
  `#[ignore]`.
- Do not add dependencies.
- No `todo!()` or `unimplemented!()` may remain.

You are done when `cargo test` passes. Report that output as your final message.
