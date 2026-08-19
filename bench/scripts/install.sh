#!/usr/bin/env bash
# Install the whole stack, AFTER the sweep is stopped. Order matters: stop
# first, or models 3-7 would run on tools models 1-2 never had.
set -eu
# Rescued from an ephemeral Claude job dir 2026-08-10. Override with J=... to
# keep writing logs elsewhere; defaults to this script's own directory.
J="${J:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"

echo "=== 1. stop the sweep (by PID; pkill -f matches its own command line) ==="
for pid in $(pgrep -f 'sweep-full\.sh' | grep -v $$ || true); do
  echo "  killing sweep-full.sh $pid"; kill "$pid" 2>/dev/null || true
done
for pid in $(pgrep -f 'node bench/ladder\.mjs' || true); do
  echo "  killing ladder.mjs $pid"; kill "$pid" 2>/dev/null || true
done
sleep 3
pgrep -f 'ladder\.mjs' >/dev/null && echo "  WARNING: a ladder is still alive" || echo "  sweep stopped"

echo "=== 2. back up what is being replaced ==="
cp ~/.pi/agent/extensions/rust-fill.ts "$J/rust-fill.ts.installed-backup"
cp bench/ladder.mjs "$J/ladder.mjs.backup"
echo "  backups in $J"

echo "=== 3. install the extension ==="
cp bench/extensions/rust-fill.ts ~/.pi/agent/extensions/rust-fill.ts
diff -q bench/extensions/rust-fill.ts ~/.pi/agent/extensions/rust-fill.ts \
  && echo "  rust-fill.ts installed (helpers, per-fn budget message, contract neighbours, char-literal fix)"

echo "=== 4. swap the harness ==="
mv bench/ladder.mjs bench/ladder-prev.mjs
mv bench/ladder-next.mjs bench/ladder.mjs
node --check bench/ladder.mjs && echo "  ladder.mjs swapped (per-function budget, budget-fn/budget-cell)"

echo "=== 5. prove the extension still loads and the floor still holds ==="
npx --yes esbuild ~/.pi/agent/extensions/rust-fill.ts --format=esm --outfile=/dev/null \
  && echo "  extension compiles"
node bench/retry.mjs --unit hex-val --work "$J/retry-work" --dry
