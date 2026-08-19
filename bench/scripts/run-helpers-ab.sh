#!/usr/bin/env bash
# Does ADVERTISING the decomposition capability change anything?
#
# Of 1,147 `fill_fn` calls in the sweep, 2 supplied helpers. 0.2%. The `helpers`
# parameter has existed since 2026-08-07 and the prompt never mentions it; the
# only place it surfaces is a tool-schema line that used to read "use them to
# keep the body short" — instruction-shaped, and instruction-shaped guidance has
# failed every time it has been measured on this project.
#
# So "decomposition does not help" is UNTESTED. Decomposition has barely been
# attempted. This separates the two failures that 0.2% conflates:
#
#   the models will not decompose   vs   the models do not know they can
#
# STAGE 1 is the whole experiment. If usage does not move off 0.2%, the answer
# is "advertising is not the problem", and no decomposition measurement follows.
# Only if usage moves is there anything to say about decomposition itself.
#
# The advertisement is INFORMATION, not instruction. It states two facts the
# model cannot otherwise obtain — that `helpers` exists and what it does, and
# that the edit budget is counted PER FUNCTION so each helper carries its own
# five. Nothing tells the model to decompose. That distinction has decided every
# guidance change in this project.
set -u
# Rescued from an ephemeral Claude job dir 2026-08-10. Override with J=... to
# keep writing logs elsewhere; defaults to this script's own directory.
J="${J:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
mkdir -p "$J/helpers-logs"
MANIFEST="$J/helpers-manifest.tsv"
[ -f "$MANIFEST" ] || printf 'arm\tmodel\tunit\trep\tpath\n' > "$MANIFEST"

# WIDE2 shape: the sweep showed it matches FLAT8 on solves at a third of the
# wall, so it is the honest default to test on.
ATT=2; EDITS=4
# Both models that lead the sweep, so the result is not one model's quirk.
MODELS="gpt-oss:20b qwen3-coder:30b"
# The long units are where decomposition could matter, plus two mid ones as a
# control: if helper usage rises on units that plainly do not need helpers,
# the advertisement is being over-read.
UNITS="glob-matches-from heck-transform textwrap-dedent rctree-append semver-numeric-identifier"

run_arm () {
  local arm="$1"
  echo
  echo "############ ARM $arm ############"
  for M in $MODELS; do
    safe=$(echo "$M" | tr ':/' '--')
    for U in $UNITS; do
      for REP in 1 2 3; do
        echo "--- $arm / $M / $U / rep$REP $(date -Is) ---"
        out=$(node bench/retry.mjs --model "$M" --unit "$U" \
                --attempts $ATT --max-edits $EDITS --no-stop-if-stale 2>&1)
        echo "$out" >> "$J/helpers-logs/$arm-$safe.log"
        echo "$out" | grep -E '^\[a[0-9]|^best kept|^SOLVED' | tail -3
        p=$(echo "$out" | sed -n 's/^results: //p' | tail -1)
        printf '%s\t%s\t%s\t%s\t%s\n' "$arm" "$M" "$U" "$REP" "$p" >> "$MANIFEST"
      done
    done
  done
}

# Always start from a known SILENT tree, whatever the last run left behind.
cp "$J/prompt.bak" bench/prompt-unit-insitu.md
cp "$J/rust-fill.ts.pre-advertise" ~/.pi/agent/extensions/rust-fill.ts

# ARMS defaults to TOLD ALONE, by Clive's call 2026-08-10: the sweep already
# IS the silent arm. It ran these five units on these two models under WIDE2,
# three reps each, on this prompt, and gave 2 helper-supplying calls out of
# 1,193. Re-running a control to rediscover 0/3 on glob and heck costs 2.6h of
# box time to learn nothing. `ARMS="SILENT TOLD"` restores the full A/B.
#
# The one confound this accepts, stated rather than buried: the budget is now
# templated, so the prompt says "4" where the sweep said "FIVE" while enforcing
# 4. For STAGE 1 that is harmless — the budget text never mentions helpers — but
# a solve that appears on a unit sitting at 0/3 has two changed variables behind
# it, not one.
for ARM in ${ARMS:-TOLD}; do
  if [ "$ARM" = TOLD ]; then
    node "$J/patch-prompt-helpers.mjs" || { echo "PATCH FAILED — stopping"; exit 1; }
  fi
  run_arm "$ARM"
done

# Leave the tree in the advertised state and keep the vendored copy honest.
cp ~/.pi/agent/extensions/rust-fill.ts bench/extensions/rust-fill.ts

echo
echo "=== RESULT ==="
node "$J/helpers-report.mjs"
