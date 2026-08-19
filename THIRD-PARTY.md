# Provenance

The benchmark measures models against **real upstream crates**, gutted one
function at a time. That means this repository carries third-party source, and
which source, at exactly which commit, is part of the measurement rather than an
administrative detail — a unit generated against a different revision is a
different unit.

## Upstream crates

Each is cloned by `katas/bootstrap.sh` at the commit pinned in
`katas/UPSTREAM/<crate>` and tagged `answers`. That commit is the pristine,
solved state every score is measured against.

| crate | upstream | pinned base | licence |
|---|---|---|---|
| `glob` | github.com/rust-lang/glob | `cfa2a58f2e44373573f657ec25b3621e44714dee` | MIT OR Apache-2.0 |
| `heck` | github.com/withoutboats/heck | `252c1906cefefb8d13ecad7fce7b8f27ce6437e0` | MIT OR Apache-2.0 |
| `hex` | github.com/KokaKiwi/rust-hex | `e25a8701f7f6b5ec4acedffcb4a45cfb69cc34eb` | MIT OR Apache-2.0 |
| `ordered-float` | github.com/reem/rust-ordered-float | `ccf51f5c9dc768f6dca15a018a8004fa6dc191a7` | MIT |
| `rctree` | github.com/RazrFalcon/rctree | `b904373a48d4d97cf9f17f7e96d7136d984f1aa7` | MIT |
| `semver` | github.com/dtolnay/semver | `280ebcb6edac3aa4cdc545dbff8a26c5ac4861fe` | MIT OR Apache-2.0 |
| `textwrap` | github.com/mgeisler/textwrap | `e29daecac5298f7b712df0c0a35d6981e91209f7` | MIT |

**The crates themselves are not vendored** — only the pins. Their licence files
travel with the clone.

`bench/units/*.patch` **do** embed upstream source: each is a diff that replaces
one function body with `todo!()`, and the removed body appears in the patch as
context. Those hunks are covered by the licence of the crate they came from, as
listed above.

`bench/results/**` transcripts contain model output written against these crates,
and in places reproduce upstream function bodies the model reconstructed.

## Crates written for this benchmark

Vendored whole under `katas/sources/`, and covered by this repository's terms:

| crate | what it is | units |
|---|---|---|
| `iterkata` | ten graded iterator exercises, written for the Rust Book kata curriculum | 11 in-situ, and all 11 cold-start twins |
| `arena` | a generational-index arena, one of the private production katas | 2 |

Both were **uncontaminated by training data** when [RESULTS.md](RESULTS.md) was
measured — no public copy existed. Publishing this repository on **2026-08-18**
ends that for any model trained after it. The dated claim stays checkable; the
property does not survive.

## Tooling

- **pi** — `@mariozechner/pi-coding-agent`, the agent harness the benchmark runs
  models through. Not vendored; fetched by `npx` at run time.
- **ollama** — the model server. Not vendored.
- `bench/extensions/*.ts` and `bench/skills/rust-repair-loop/` are written for
  this project and vendored deliberately: every measurement depends on their
  exact behaviour, and they otherwise lived only in `~/.pi` and `~/.agents`,
  which are not version-controlled.

## Licence

**Not yet chosen.** Until a `LICENSE` file is added, GitHub's default applies and
no reuse rights are granted. The obvious choice for the Rust ecosystem is
`MIT OR Apache-2.0`, which would also sit cleanly alongside the upstream crates
above.
