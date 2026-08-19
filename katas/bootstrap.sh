#!/usr/bin/env bash
# Build the kata trees the benchmark measures against.
#
#   ./katas/bootstrap.sh              # into $RUST_KATAS, default <repo>/katas-build
#   RUST_KATAS=~/katas ./katas/bootstrap.sh
#
# Produces:
#   $RUST_KATAS/bench-units/    reference clones, each sitting at its `answers`
#                               tag — the pristine, solved state
#   $RUST_KATAS/bench-units/cold/   cold-start twins, generated and VERIFIED
#   $RUST_KATAS/bench-work/     working copies, created at run time, NO .git
#
# `answers` is the whole contract. Units are generated from it, attributed
# tests are measured against it, and every reset restores from it. The kata
# *teaching* patches in the rust-katas curriculum are irrelevant here: they add
# TODO blocks that would turn the easy tiers into transcription.
#
# bench-work carries no .git on purpose. In bench-units the solution is HEAD,
# so a single `git checkout -- src/lib.rs` — which the baseline arm has bash to
# run — would hand the model the answer. Resetting by rsync from a reference
# tree removes the possibility rather than forbidding it in a prompt.
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KATAS="${RUST_KATAS:-$REPO/katas-build}"
UNITS="$KATAS/bench-units"
mkdir -p "$UNITS" "$KATAS/bench-work"

echo "=== bootstrap into $KATAS ==="

for f in "$REPO"/katas/UPSTREAM/*; do
  name=$(basename "$f")
  url=$(grep '^url='  "$f" | cut -d= -f2-)
  base=$(grep '^base=' "$f" | cut -d= -f2-)
  dst="$UNITS/$name"
  if [ -d "$dst" ]; then echo "  $name: exists, skipping"; continue; fi
  echo "  $name: cloning $url @ ${base:0:8}"
  git clone --quiet "$url" "$dst"
  git -C "$dst" checkout --quiet "$base"
  git -C "$dst" tag -f answers >/dev/null
done

# Crates with no upstream: written for this benchmark, vendored whole. They get
# the same shape — a git repo whose HEAD is tagged `answers` — so nothing
# downstream has to know the difference.
for d in "$REPO"/katas/sources/*/; do
  name=$(basename "$d")
  dst="$UNITS/$name"
  if [ -d "$dst" ]; then echo "  $name: exists, skipping"; continue; fi
  echo "  $name: vendored source"
  mkdir -p "$dst"
  rsync -a --exclude=target/ --exclude=.git/ "$d" "$dst/"
  git -C "$dst" init --quiet
  git -C "$dst" add -A
  git -C "$dst" -c user.name=bootstrap -c user.email=bootstrap@localhost \
      commit --quiet -m "$name at the answers state"
  git -C "$dst" tag -f answers >/dev/null
done

echo "=== every reference tree sits at answers ==="
for d in "$UNITS"/*/; do
  n=$(basename "$d")
  [ -d "$d/.git" ] || continue
  h=$(git -C "$d" rev-parse --short HEAD)
  a=$(git -C "$d" rev-parse --short answers 2>/dev/null || echo "MISSING")
  [ "$h" = "$a" ] && echo "  ok   $n  $h" || { echo "  FAIL $n  HEAD=$h answers=$a"; exit 1; }
done

echo "=== cold-start twins ==="
if [ -d "$UNITS/cold" ]; then
  echo "  exists, skipping (delete $UNITS/cold to regenerate)"
else
  RUST_KATAS="$KATAS" node "$REPO/bench/build-cold.mjs"
fi

echo "=== every unit still resolves ==="
RUST_KATAS="$KATAS" node "$REPO/bench/build-units.mjs" --locate

cat <<EOF

=== done ===

Now prove the instrument before trusting a number. \`rust-gate\` must be on PATH
first — every mutation tool shells out to it by name, and a missing binary makes
the tools succeed while returning no diagnostics, which is writing blind:

  cargo install --path "$REPO"
  export RUST_KATAS="$KATAS"
  node bench/retry.mjs --unit hex-val --dry     # must read 0/N
  node bench/ladder.mjs --dry                   # must read 0 on all 20
EOF
