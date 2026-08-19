#!/usr/bin/env bash
# gemma4:26b-a4b-it-qat, appended to the sweep — but only if it earns a place.
#
# Waits for the main sweep to exit first. It cannot run alongside it: the box is
# 15 GB of RAM with a 12 GB RTX 3060, so a 16 GB model loaded next to
# qwen3-coder's 18 GB would thrash, and the sweep is measuring WALL TIME, which
# any co-tenant would corrupt. Both runs also drive the same bench-work crates.
#
# Then preflights ONE cell before committing 48 chains. gemma4:12b reports
# `tools` in `ollama show` and still produced zero edits in 364 seconds — it
# reasoned for 24,630 characters and ended its turn on an intention. Metadata
# has lied about capability three times now. The only check that works is
# running a real cell and seeing whether an edit lands.
set -u
# Rescued from an ephemeral Claude job dir 2026-08-10. Override with J=... to
# keep writing logs elsewhere; defaults to this script's own directory.
J="${J:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
M="gemma4:26b-a4b-it-qat"
MANIFEST="$J/sweep-manifest.tsv"
UNITS="arena-remove hex-val rctree-append semver-numeric-identifier textwrap-dedent glob-matches-from heck-transform ordered-float-notnan-new"
CONFIGS="FLAT8:8:1 WIDE2:2:4"

echo "=== waiting for the main sweep to finish $(date -Is) ==="
while ps -eo cmd --no-headers | awk '/run-sweep-ab\.sh/ && !/awk/' | grep -q .; do sleep 60; done
echo "=== main sweep done, starting $M preflight $(date -Is) ==="

# One cell. Capped tighter than the sweep: the 12b burned 364s to do nothing,
# and there is no point paying that twice to learn the same thing.
out=$(timeout 600 node bench/retry.mjs --model "$M" --unit hex-val \
        --attempts 1 --max-edits 4 --timeout 420 --no-stop-if-stale 2>&1)
echo "$out" | tail -5
path=$(echo "$out" | sed -n 's/^results: //p' | tail -1)

edits=0
if [ -n "${path:-}" ] && [ -f "$path" ]; then
  edits=$(node -e 'const o=JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"));
                   console.log(o.attempts.reduce((a,x)=>a+x.edits,0));' "$path")
fi
echo "preflight applied edits: $edits"

if [ "$edits" -lt 1 ]; then
  echo "=== SKIP $M — preflight produced no edits, same failure as gemma4:12b ==="
  exit 0
fi

echo "=== $M passed preflight, running the full grid $(date -Is) ==="
for CFG in $CONFIGS; do
  name=${CFG%%:*}; rest=${CFG#*:}; att=${rest%%:*}; ed=${rest##*:}
  for U in $UNITS; do
    for REP in 1 2 3; do
      echo "--- $M / $name / $U / rep$REP $(date -Is) ---"
      o=$(node bench/retry.mjs --model "$M" --unit "$U" \
            --attempts "$att" --max-edits "$ed" --no-stop-if-stale 2>&1)
      echo "$o" >> "$J/sweep-logs/gemma4-26b-a4b-it-qat-$name.log"
      echo "$o" | grep -E '^\[a[0-9]|^best kept|^SOLVED' | tail -3
      p=$(echo "$o" | sed -n 's/^results: //p' | tail -1)
      printf '%s\t%s\t%s\t%s\t%s\n' "$M" "$name" "$U" "$REP" "$p" >> "$MANIFEST"
    done
  done
done
echo "=== $M COMPLETE $(date -Is) ==="
node "$J/sweep-report.mjs" || true
