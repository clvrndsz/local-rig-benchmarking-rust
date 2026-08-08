# pi extensions — the canonical copies

These are the tools the benchmark measures: `contract`, `fill_fn`, `replace_fn`,
`rust_gate`, `outline`, `rust_read`. They run inside
`@mariozechner/pi-coding-agent`, which loads them from `~/.pi/agent/extensions/`.

**The copies here are canonical. Install with:**

    cp bench/extensions/*.ts ~/.pi/agent/extensions/

They were vendored on 2026-08-08 because they lived *only* in
`~/.pi/agent/extensions/`, which is not a git repository and never has been.
Every measurement in `bench/` depends on their exact behaviour, and eight
harness bugs were found in a single day — losing them, or being unable to say
which version produced a number, would have cost more than the duplication does.

**Both files carry their own copy of `runGate` and `baselineArgs`.** They must
stay identical: the tier=full `rust_gate` tool lives in `rust-agent.ts` while
`fill_fn` gates from `rust-fill.ts`, so patching one and not the other silently
leaves half the gate calls unbaselined. That happened on 2026-08-08 and cost a
sweep restart.
