# Setup — the exact instrument

Everything in [RESULTS.md](RESULTS.md) was measured with this configuration.
Changing any of it is legitimate, but it is a **new arm**, not a continuation:
report it separately rather than pooling it with the frozen numbers.

---

## The machine split

The harness and the model server are different machines, and conflating them
causes real confusion:

| | harness host | inference host |
|---|---|---|
| pi, `models.json`, extensions | ✓ (**pi runs here**) | — |
| kata crates, `rust-gate`, cargo | ✓ | — |
| skills, prompts | ✓ | — |
| ollama + weights | — | ✓ |

The inference host runs nothing but ollama. pi runs on the harness host and
sends HTTP. They can be the same machine; they were not for any published number.

**Reference hardware** for the published numbers — inference host: RTX 3060
12 GB, Ryzen 5 5600G, 16 GB DDR4-3200 (~27 GB/s, and a single core saturates it),
headless NixOS. Harness host: a laptop, ~140 ms over WiFi to the box.

---

## Inference host — ollama

```
OLLAMA_CONTEXT_LENGTH = "32768"
OLLAMA_FLASH_ATTENTION = "1"
OLLAMA_KV_CACHE_TYPE   = "q8_0"
OLLAMA_NUM_PARALLEL    = "1"
OLLAMA_HOST            = "0.0.0.0"     # only if the harness is on another machine
```

**`OLLAMA_CONTEXT_LENGTH` is the setting nobody mentions.** Ollama defaults
`num_ctx` to **4096** regardless of what the model declares. With pi's system
prompt, tool schemas and skill descriptions consuming 2–3k tokens, a 4k window
leaves no room to read a file and receive diagnostics, let alone emit an edit.
**At 4k these models made zero edit attempts; at 16k they began working.**
`ollama ps` prints the active context — check it before concluding anything
about model capability.

`q8_0` halves KV cache memory, so 32k costs what 16k used to: `qwen3:8b` went
7342 → 7442 MiB resident for double the context.

`OLLAMA_NUM_PARALLEL=1` and **exactly one pi process at a time**. Ollama
serialises anyway, and concurrent `npx --yes` invocations wedge each other on the
npm cache. Two separate incidents that looked like a slow model were in fact a
process at 0% CPU that never sent a request.

---

## Harness host

### Dependencies

- Rust toolchain, and `rust-gate` **on `PATH`** — `cargo install --path .`
- Node ≥ 20
- `git`, `rsync`, `patch`, `timeout` (coreutils), `pgrep` (procps), `bash`

`rust-gate` being on `PATH` is load-bearing and fails silently otherwise. Every
mutation tool shells out to it **by name**; when it is missing the tools still
succeed and simply return no diagnostics, so the loop degrades into writing
blind.

### POSIX, and what that means on Windows

The harness is POSIX-only, in ways that are not cosmetic:

- `rsync` for every cell reset, `patch` to gut, `timeout` to bound a session,
  `bash -c` to preserve the stdout/stderr interleaving of `cargo test`, `pgrep`
  to check nothing is already running.
- `src/proc.rs` puts each command in its own process group and SIGKILLs the
  **group** on timeout. Killing only the cargo pid leaves the hung test binary
  alive, and generated worker loops deadlock rather than fail. Under
  `#[cfg(not(unix))]` `kill_group` is a **no-op**, so on native Windows a hung
  test binary survives its own timeout.

**Run the harness under WSL2**, with ollama native on Windows so it gets the full
GPU:

1. Ollama for Windows, with the environment above set as user variables.
2. `.wslconfig` → `[wsl2]` `networkingMode=mirrored` (Windows 11 22H2+) lets WSL
   reach `http://localhost:11434` directly. Without it, use the default-gateway
   address (`ip route show default | awk '{print $3}'`) and open the Windows
   firewall for 11434.
3. Inside WSL: `rustup`, `cargo install --path .`, node, and
   `sudo apt install rsync git patch procps`.

### pi

pi is the agent harness — the npm package `@mariozechner/pi-coding-agent`,
invoked as `npx --yes @mariozechner/pi-coding-agent`. The harness spawns it
per cell as:

```
timeout <secs> npx --yes @mariozechner/pi-coding-agent \
  --provider desktop --model <model> --tools <allowlist> \
  --mode json --no-session -p <prompt>
```

**Provider** — `~/.pi/agent/models.json`:

```json
{ "providers": { "desktop": {
    "baseUrl": "http://<inference-host>:11434/v1",
    "api": "openai-completions",
    "apiKey": "ollama",
    "compat": { "supportsDeveloperRole": false, "supportsReasoningEffort": false },
    "models": [ { "id": "qwen3:8b", "contextWindow": 32768, "maxTokens": 8192,
                  "cost": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0 } } ]
} } }
```

`supportsDeveloperRole: false` is load-bearing — ollama's OpenAI-compatible
endpoint does not understand the `developer` role pi uses for reasoning models,
and without it **the system prompt is silently dropped**.

The provider must be named `desktop`; `--provider ollama` is a different,
laptop-local provider with different models, and pointing at it yields
`404 model not found`, which the harness scores INVALID rather than zero.

**Extensions** — the tools the benchmark measures:

```sh
cp bench/extensions/*.ts ~/.pi/agent/extensions/
```

`bench/extensions/` is canonical. Both files carry their own copy of `runGate`
and `baselineArgs` and **must stay identical**: the tier=full `rust_gate` tool
lives in `rust-agent.ts` while `fill_fn` gates from `rust-fill.ts`, so patching
one and not the other silently leaves half the gate calls unbaselined. That
happened once and cost a sweep restart.

**Skills** — see [bench/skills/README.md](bench/skills/README.md). `ERRORS.md`
is part of the instrument, not an optional extra:

```sh
mkdir -p ~/.agents/skills && cp -r bench/skills/rust-repair-loop ~/.agents/skills/
```

**Tool allowlist**, exactly:

```
read,grep,find,ls,rust_read,outline,contract,fill_fn,replace_fn,rust_gate
```

Withdrawing a tool has to happen on the command line. It cannot be done from an
extension (`pi.setActiveTools()` cannot be called during extension load, and
`session_start` never fires in print mode), and it cannot be done in prose:
`prompt-refactor.md` says "Do not use `edit`", and qwen3:8b called `edit` fifteen
times while calling the `rust_write` the prompt named zero times.

---

## Building the units

```sh
export RUST_KATAS=~/katas          # default is <repo>/katas-build
./katas/bootstrap.sh
```

This clones the seven upstream crates at their pinned base commits, tags each
`answers`, vendors `iterkata` and `arena` into the same shape, regenerates the
11 cold-start twins, and asserts all 20 units still resolve.

`answers` is the whole contract: units are generated from it, attributed tests
are measured against it, every reset restores from it. `bench-work/` carries no
`.git` on purpose — in `bench-units/` the solution is HEAD, and the baseline arm
has `bash`.

---

## Prove the instrument before trusting a number

Not optional. The entire pre-2026-08-07 corpus was voided by one harness defect,
and a fresh machine is exactly where that class of bug reappears.

```sh
cargo test                                  # 18/18
node bench/retry.mjs --unit hex-val --dry    # floor must read 0/N
node bench/ladder.mjs --dry                  # floor must read 0 on all 20 units
node bench/sweep-report.mjs                  # prints the frozen 240-chain table
```

`--dry` has already caught three defects that would have made every score
meaningless:

1. `^error:` is not a compile failure — cargo prints `error: test failed` for any
   red suite, so all 20 units read as "does not compile".
2. Test names are unique only *within* a test binary — `semver` declares
   `test_eq` in two of them, so one test was simultaneously passing and failing.
3. Cargo writes `Running tests/foo.rs` to **stderr** while libtest writes results
   to **stdout**. Capturing them as two pipes and concatenating destroys the
   interleaving and brings (2) back. Only `2>&1` in a shell preserves it.

On a new machine, add one more check: **replay a frozen cell.** Run
`gpt-oss:20b` on `hex-val` and `textwrap-dedent`, WIDE2, 3 reps, and confirm it
lands inside the frozen range (3/3 and 3/3). If it does not, the machine differs
in a way that invalidates every comparison.

---

## Running

One unit, one chain:

```sh
node bench/retry.mjs --model gpt-oss:20b --unit hex-val --attempts 2 --max-edits 4
```

The full ladder, one model, all 20 units:

```sh
node bench/ladder.mjs --model gpt-oss:20b --arm tooled --mode both --repeat 3
```

The 8-unit A/B sweep, both chain shapes:

```sh
OLLAMA_HOST=http://<inference-host>:11434 bench/scripts/run-sweep-ab.sh
```

Reports:

| command | answers |
|---|---|
| `node bench/sweep-report.mjs` | which model, which chain shape |
| `node bench/ladder-report.mjs --model X --append` | per-model report, appends to `FINDINGS.md` |
| `node bench/ladder-tools.mjs` | tool usage split by outcome |
| `node bench/ladder-giveup.mjs` | terminal state of every unsolved cell |
| `node bench/ladder-failures.mjs` | failure taxonomy |
| `node bench/ladder-economics.mjs` | tokens per edit, % reasoning, tok/s |

---

## Adding a model

1. Add it to the `models` array in `~/.pi/agent/models.json` with
   `contextWindow` matching `OLLAMA_CONTEXT_LENGTH`.
2. **Preflight one real cell.** `ollama show` reporting `tools` is necessary and
   not sufficient — it was true for both `gemma4:12b` and `devstral:24b`, which
   then failed to emit a structured tool call. Run
   `node bench/retry.mjs --model <new> --unit hex-val --attempts 1` and look for
   a tool call in the transcript before committing 48 chains to it.
3. After a first sweep, run `node bench/ctx-budget.mjs` and add the model's row
   to `MEASURED` in `bench/model-budget.mjs`. Until then it gets
   `RESERVE_UNKNOWN = 12000`, deliberately pessimistic. This matters:
   `qwen3.6:35b-a3b`'s p90 output is **21,750 tokens against a declared
   `maxTokens` of 16,384**, and without its row a session silently truncates —
   every `length` stop in the corpus is `input + output = 32768` exactly.
4. Default to **WIDE2** (`--attempts 2 --max-edits 4`). Reach for FLAT8
   (`--attempts 8 --max-edits 1`) only for a model whose context pressure is its
   own reasoning.
5. Run models **sequentially**.
