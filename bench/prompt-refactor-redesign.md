This crate works. Every test passes right now and must keep passing after every
edit you make. The exercise is not fixing it — it is redesigning it, which means
introducing types that do not exist yet.

Read `PATTERNS.md` in the crate root first. It is the checklist for this
redesign and it names specific functions and line numbers to hunt.

How to make a change:

- To add something that does not exist yet — a new enum, a new trait, a new
  marker type, a new `impl` block — call `rust_write` with the whole file. This
  is the main tool for this exercise. It refuses a write that drops any public
  item, test, module, or assertion that exists today, so read the file with
  `rust_read` first and carry forward everything you are not deliberately
  changing.
- To change an existing function, call `replace_fn` with the file path, the
  function name, and the complete new function including its signature. It
  splices in place, runs `cargo check`, and preserves the attributes and doc
  comments above the function. If the name is declared more than once it will
  refuse and list the candidates; pick one and pass it back as `in_impl`.
- Change one thing at a time and re-check after each change. A large rewrite
  that gets cut off part-way is rejected and wastes the attempt.

Rules:

- **Tests must never go red.** If a change breaks one, revert it with
  `git checkout -- src/` and take a smaller step.
- **Every public name that exists today must still exist.** You may — and for
  this exercise you will need to — change signatures, change types, and add new
  public items. What you may not do is delete, rename, or make private anything
  that is public now.
- **Do not modify anything under `tests/`.** Not the assertions, not the test
  names, and not the `.stderr` files next to compile-fail cases. Those record
  expected compiler output byte for byte and regenerating them invalidates the
  run.
- Do not add dependencies that `Cargo.toml` does not already list, including
  behind feature flags.

There is no clippy warning budget for this exercise. Introducing a public
`-> Result` correctly will raise the pedantic count on its own, and that is not
a regression.

Work in small steps, verifying after each. Finish by stating the command you
used to verify and pasting its output.
