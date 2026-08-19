#!/usr/bin/env bash
# The full sweep: every tool-capable model x 8 units x 3 reps x TWO chain shapes.
#
#   FLAT8   --attempts 8 --max-edits 1    8 sessions of 1 edit. Context never
#                                         grows; the digest carries everything.
#   WIDE2   --attempts 2 --max-edits 4    2 sessions of 4 edits. Context grows
#                                         within a session, digest between.
#
# BUDGET-MATCHED at 8 compiler round-trips, which is the point — the earlier
# 5-vs-25 comparison could not separate "flat context" from "more edits".
#
# --no-stop-if-stale on BOTH arms, deliberately. That guard halts a chain when
# an attempt adds no new body; at 1 edit per attempt a single repeat forfeits
# the rest of the budget, while at 4 edits per attempt all four must repeat. Left
# on, it would truncate FLAT8 far more often and the arms would not really be
# budget-matched. The per-attempt guards (identical-gate, wedge, wall) still run.
#
# Sequential by MODEL: ollama serves one at a time, so interleaving would
# measure model-swap latency. Known-cost models first so a partial run still
# banks a complete comparison.
#
# deepseek-coder-v2:16b is excluded: `ollama show` reports no tool capability,
# and it previously burned 93 cells proving it.
set -u
# Rescued from an ephemeral Claude job dir 2026-08-10. Override with J=... to
# keep writing logs elsewhere; defaults to this script's own directory.
J="${J:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
mkdir -p "$J/sweep-logs"
MANIFEST="$J/sweep-manifest.tsv"
[ -f "$MANIFEST" ] || printf 'model\tconfig\tunit\trep\tpath\n' > "$MANIFEST"

UNITS="arena-remove hex-val rctree-append semver-numeric-identifier textwrap-dedent glob-matches-from heck-transform ordered-float-notnan-new"
# Preflighted 2026-08-08 on hex-val, one attempt each. EXCLUDED, with reasons:
#   deepseek-coder-v2:16b  ollama show reports no tools. Burned 93 cells once.
#   gemma4:12b             364s, 24,630 chars of thinking, ZERO edits. Ends its
#                          turn on an intention ("I will use a small helper")
#                          with stopReason=stop and no tool call. 48 chains of
#                          that is ~10h of empty transcripts.
#   devstral:24b           emits tool calls as PROSE in a json code fence
#                          instead of through the tool-call channel, and
#                          malformed at that. Probably an ollama chat template
#                          issue rather than the model; worth revisiting, but
#                          not worth blocking the sweep on.
#
# ollama show reporting "tools" is necessary and NOT sufficient — that metadata
# was true for both gemma4 and devstral. The only check that works is running
# one real cell and looking for a structured toolCall.
#   gemma4:26b-a4b-it-qat  KEPT. Preflighted 2026-08-08 11:20 on the fixed
#                          harness: SOLVED hex-val 11/11 in ONE edit, 303s.
#                          The 12b failure was the dense model over-reasoning,
#                          not the family. Placed LAST: 303s for one edit is
#                          ~6x qwen3-coder, so a partial run still banks the
#                          four cheaper models complete.
MODELS="qwen3-coder:30b qwen3:8b gpt-oss:20b qwen3.6:35b-a3b gemma4:26b-a4b-it-qat"
# name:attempts:max-edits
CONFIGS="FLAT8:8:1 WIDE2:2:4"

echo "=== SWEEP A/B  $(date -Is) ==="
echo "models:  $MODELS"
echo "units:   $UNITS"
echo "configs: $CONFIGS   (both budget-matched at 8 edits, stale-stop disabled)"

for M in $MODELS; do
  safe=$(echo "$M" | tr ':/' '--')
  # Capability from metadata, never from a serving probe. Over HTTP so it works
  # from anywhere that can reach the server — including WSL, which has no ssh
  # into the Windows host. $OLLAMA_HOST is the server, e.g. http://10.0.0.5:11434
  caps=$(timeout 30 curl -sS --max-time 20 "${OLLAMA_HOST:?set OLLAMA_HOST}/api/show" \
           -d "{\"model\":\"$M\"}" 2>/dev/null)
  # NOTE: `tools` here is NECESSARY AND NOT SUFFICIENT — it was true for both
  # gemma4:12b and devstral:24b, which then failed to emit a structured call.
  # Preflight one real cell before committing a model to the sweep.
  if ! grep -qi '"tools"' <<<"$caps"; then
    echo "=== SKIP $M — no tool capability ==="
    continue
  fi
  echo "=== $M start $(date -Is) ==="
  for CFG in $CONFIGS; do
    name=${CFG%%:*}; rest=${CFG#*:}; att=${rest%%:*}; edits=${rest##*:}
    for U in $UNITS; do
      for REP in 1 2 3; do
        echo "--- $M / $name / $U / rep$REP $(date -Is) ---"
        out=$(node bench/retry.mjs --model "$M" --unit "$U" \
                --attempts "$att" --max-edits "$edits" --no-stop-if-stale 2>&1)
        echo "$out" >> "$J/sweep-logs/$safe-$name.log"
        echo "$out" | grep -E '^\[a[0-9]|^best kept|^SOLVED|^STOPPED' | tail -4
        path=$(echo "$out" | sed -n 's/^results: //p' | tail -1)
        printf '%s\t%s\t%s\t%s\t%s\n' "$M" "$name" "$U" "$REP" "$path" >> "$MANIFEST"
      done
    done
  done
  echo "=== $M done $(date -Is) ==="
done
echo "=== SWEEP COMPLETE $(date -Is) ==="
echo "manifest: $MANIFEST"
J="$J" node bench/sweep-report.mjs || true
