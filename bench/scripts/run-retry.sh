#!/usr/bin/env bash
# The retry experiment. Sequential by MODEL — ollama serves one at a time, so
# interleaving would measure model-swap latency.
set -u
# Rescued from an ephemeral Claude job dir 2026-08-10. Override with J=... to
# keep writing logs elsewhere; defaults to this script's own directory.
J="${J:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
mkdir -p "$J/retry-logs"

# The 8 units where this should show: every unit >=17 reference lines, plus
# ordered-float-notnan-new, which is 4 lines, 0/9 across all three models, and
# reached 27/28 in SEVEN separate cells.
UNITS="arena-remove hex-val rctree-append semver-numeric-identifier textwrap-dedent glob-matches-from heck-transform ordered-float-notnan-new"
MODELS="qwen3-coder:30b qwen3:8b gpt-oss:20b"

echo "=== RETRY EXPERIMENT $(date -Is) ==="
for M in $MODELS; do
  safe=$(echo "$M" | tr ':/' '--')
  for U in $UNITS; do
    for REP in 1 2 3; do
      echo "--- $M / $U / rep$REP $(date -Is) ---"
      node bench/retry.mjs --model "$M" --unit "$U" --attempts 5 \
        >> "$J/retry-logs/$safe.log" 2>&1
      echo "    rc=$?"
    done
  done
  echo "=== $M done $(date -Is) ==="
done
echo "=== RETRY EXPERIMENT COMPLETE $(date -Is) ==="
