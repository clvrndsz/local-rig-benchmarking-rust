> **New here?** Read [PROJECT.md](PROJECT.md) for what this is and how it fits together.

# rust-gate

A verification gate for generated Rust. Runs the cargo toolchain against a
workspace and reports the result in a form small enough to hand straight back to
a model.

The problem it solves: raw `cargo check` output on a broken workspace is
thousands of lines of repetition, dependency noise, and rendered ASCII art.
Feeding that into a context window makes the model *worse* at repairing the
code. `rust-gate` extracts the error code, the message, the location, a few
lines of surrounding source, and the compiler's own suggestion — and drops
everything else.

## Usage

```sh
rust-gate                      # fast tier: cargo check only
rust-gate --tier full          # policy, fmt, check, test, clippy
rust-gate --format json        # structured output for a harness
```

Exit codes: `0` all gates passed, `1` a gate failed, `2` the tool itself failed.

### Output

```
GATE check FAILED (252ms)

error[E0502] cannot borrow `self.items` as mutable because it is also borrowed as immutable
  src/lib.rs:16:9
    14 |     pub fn drain_bad(&mut self) -> u32 {
    15 |         let first = self.items.values().next().unwrap();
  > 16 |         self.items.clear();
    17 |         first.qty
  ^ mutable borrow occurs here
  also: src/lib.rs:15 immutable borrow occurs here
  also: src/lib.rs:17 immutable borrow later used here
  [4 errors, 0 warnings]

RESULT: FAIL
```

Both halves of the borrow, in about fifteen lines. `--format text` adds a
summary header and lists passing gates; `--format model` shows only what needs
acting on.

## Design notes

**Gate ordering and short-circuiting.** Cheap independent checks (policy, fmt)
run first, then `check` as the fail-fast compile gate. If `check` fails, `test`
and `clippy` are skipped — they would rediscover the same errors and bury them
in duplicates.

**Timeouts are mandatory, not optional.** Generated worker loops and channel
code deadlock. Every command runs in its own process group and is SIGKILLed as a
group on timeout; killing only the cargo pid leaves the hung test binary alive.
On a test timeout the gate runs `cargo test -- --list` and diffs against the
tests that reported, so it can name what never returned rather than shrugging.

**Baselines vs. scope.** These sound similar and mean opposite things.

- `--baseline` records diagnostics that already existed before the model
  touched anything. If a run fails but *every* diagnostic is baselined, the gate
  **passes** — nothing new was introduced.
- `scope` in the config hides diagnostics outside the paths you care about. A
  scope-filtered failure stays **failed**: hiding a failure does not excuse it.

Baselines are what make this usable inside a large upstream crate you did not
write. Generate one with `--write-baseline <path>`.

**Deduplication.** The same error reported for `lib` and `lib test` collapses to
one entry with `(x2)`. Property-testing harnesses re-run failing cases and
reprint the same panic several times; those collapse too. Thread ids are
stripped because they change every run.

## Configuration

`rust-gate.toml`, discovered by walking up from the cwd:

```toml
[gate]
# Real crates need real quirks.
manifest_path = "embassy-sync/Cargo.toml"
timeout_secs = 300
test_timeout_secs = 120
features = ["bundled"]
target_args = ["--lib", "--tests"]   # default is --all-targets
test_filter = "layout::"
test_args = ["--no-fail-fast"]
scope = ["src/"]              # only report diagnostics under these prefixes
env = { RUSTUP_TOOLCHAIN = "stable" }

[policy]
allowed_dependencies = ["tokio", "serde", "axum"]   # empty disables the check
forbid_patterns = ["todo!", "unimplemented!", "#[ignore]"]
forbid_unsafe = false
scan_paths = ["src"]
```

The placeholder scan blanks out string and char literals before matching, so
`"todo!"` appearing as data is not a violation. It is line-scoped, so a literal
spanning multiple lines is not tracked — acceptable for a lint-grade check.

`target_args` matters more than it looks: the default `--all-targets` drags in
benches, and a bench carrying `#![feature(test)]` fails the gate on stable even
when the library under test is perfect.

## rust-drive

Fills a crate's `todo!()` functions by running **one pi session per function**
rather than one per crate.

```sh
rust-drive --list                          # the work queue, no model involved
rust-drive --model qwen3:8b --attempts 2    # drive it
```

The model is not asked to decide when the job is done, because measurement says
it cannot: across five runs `qwen3:8b` called only `list_todos` and `fill_fn`
(never `outline` or `rust_read`), and repeatedly stopped with work outstanding
and context to spare. A fresh session per function resets context per unit,
makes an early stop cost one function instead of the run, and bounds attempts.

The best tree seen is snapshotted whenever the gate improves and restored at
the end — one run peaked at 26 of 27 tests passing and then destroyed itself
with a body truncated at the model's output limit. Ordering is: compiles, then
tests passing, then fewer placeholders. `restored_from_snapshot` is reported,
because a restored result is a different claim from an unaided one.

Emits a JSON summary on stdout; per-unit transcripts land in `--out`.

## kata-score

Sweeps a rust-katas checkout and tabulates the baseline any model has to beat.

```sh
kata-score ~/Documents/Projects/rust-katas          # table
kata-score --json                                    # machine-readable
kata-score --filter itertools                        # one stage
```

```
 stage         compiles        tests   todo!   clippy     time
-------------------------------------------------------------
 itertools     yes           633/655       5    dirty    13.3s
*strsim-rs     yes           108/108       0    clean     1.3s
```

A stage counts as solved only when it builds, every test passes, *and* no
gutted function remains — tests alone are not enough, since a stage can be green
while a `todo!()` sits on an untested path.

## Status

Working: all five gates, compaction, dedup, baselines, scope filters, timeouts
with hung-test naming, three output formats.

Not yet built:

- **Sandboxing.** Nothing here isolates the build. `build.rs` scripts and proc
  macros execute arbitrary code at *compile* time, so any workspace you did not
  write should be gated inside a container or a `systemd-run` unit with
  `PrivateNetwork=yes` and no writable home.
- Incremental/`sccache` integration to cut the inner-loop latency.
- `cargo test --format=json` once it stabilises, replacing the output parser.
