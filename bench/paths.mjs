/**
 * Where the kata trees live, in one place.
 *
 * `RUST_KATAS` names the directory holding `bench-units/` — the reference
 * clones, each sitting at its `answers` tag — and `bench-work/`, the working
 * copies, which carry no `.git` on purpose. `katas/bootstrap.sh` builds both.
 *
 * The default keeps a fresh clone self-contained. The historical value on the
 * machine every published number was measured on was
 * `~/Documents/Projects/rust-katas`; export `RUST_KATAS` to point back at it.
 *
 * `FILL_TS` is the VENDORED extension, not the copy under `~/.pi`. Every
 * measurement depends on its exact behaviour, and `bench/extensions/README.md`
 * declares these copies canonical for that reason.
 */
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

export const BENCH = dirname(fileURLToPath(import.meta.url));
export const REPO = resolve(BENCH, "..");
export const KATAS = resolve(process.env.RUST_KATAS ?? join(REPO, "katas-build"));
export const REF = join(KATAS, "bench-units");
export const WORK = join(KATAS, "bench-work");
export const FILL_TS = join(BENCH, "extensions", "rust-fill.ts");
export const RESULTS = join(BENCH, "results");
