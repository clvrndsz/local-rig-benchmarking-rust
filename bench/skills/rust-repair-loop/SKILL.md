---
name: rust-repair-loop
description: Compiler-driven repair loop for Rust. Use when Rust code fails to compile, when cargo reports borrow-checker/lifetime/trait-bound/type errors, or when a cargo test or clippy run needs fixing.
---

# Rust Repair Loop

Rust's compiler is a semantic oracle, not a syntax checker. It finds what other
languages need tests to find, and its diagnostics usually contain the fix. So
the loop inverts: compile first, test later.

## The feedback ladder

```
cargo check --message-format=json   ~200ms   inner loop, almost always
cargo test <filter>                 seconds  after it compiles
cargo test                          minutes  before declaring done
cargo clippy -- -D warnings         exit gate only
cargo fmt --all -- --check          exit gate only
```

**Never climb a rung to find something the rung below catches.** Running the
full suite to discover a type error is the most common waste in agentic Rust.

If `rust-gate` is on PATH, `rust-gate --tier fast` is rung one and
`rust-gate --tier full` is the exit gate; it compacts diagnostics and enforces
timeouts. Otherwise use raw cargo — this skill does not depend on it.

## The loop

1. **Get a signal.** Run rung one. If it passes, climb.
2. **Read the first error only.** Rust errors cascade: one wrong type produces
   a dozen downstream complaints. Fix the root, re-run, and watch the rest
   evaporate. Fixing downstream errors first is how a repair budget gets burned.
3. **Classify it.** Look up the error code in [ERRORS.md](ERRORS.md) before
   editing. Each class has a canonical fix and a *lazy* fix that rustc itself
   often suggests.
4. **Apply the real fix.** `help:` is a hint, not an instruction — rustc's
   `.clone()` suggestions are right maybe a third of the time and paper over
   ownership design the rest.
5. **Re-run rung one.** Repeat from step 2.

## Escalation — when to stop patching

Patching has a budget. Stop and propose a restructure instead when any of these
hold:

- The same error code at the same location survives **three** attempts.
- The fix requires `Rc<RefCell<T>>` in single-threaded code.
- The fix requires `.clone()` inside a loop that runs per-item.
- The fix requires adding lifetime parameters to a struct that could own its
  data instead.
- You are working toward a self-referential struct.

Each of these means the *design* is wrong, not the code. Say so plainly, name
the ownership shape that would work, and ask before rewriting broadly.

## Never assert a crate API from memory

Crate versions move faster than any model's training data. Before using an API
you have not seen in this repo:

1. Read the pinned version from `Cargo.lock`.
2. Check docs.rs **for that version**, not latest.
3. Prefer what the codebase already imports over what you recall.

A hallucinated method that "should" exist costs a full repair cycle.

## Completion criterion

Done means: **name one command you have already run, and paste its invocation
and output.** Not "it should compile now" — the actual gate output, showing
every rung you claimed to reach passing. If tests were filtered, say which
filter and why the unfiltered suite was not run.
