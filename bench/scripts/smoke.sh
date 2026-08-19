#!/usr/bin/env bash
# Smoke test before committing hours of box time.
#
#  A. easy unit       -> must solve on attempt 1 and stop early
#  B. hex-val         -> must SOLVE. This is the regression check for the two
#                        harness bugs fixed on 2026-08-08: the scorer capped it
#                        at 8/11 for any body that was not exactly the
#                        reference's line count, and rust_gate reported a green
#                        crate as `RESULT: FAIL` whenever the model left a
#                        trailing space. Under the old stack this unit could not
#                        be solved except by luck.
#  C. hard unit       -> must fail, build a digest, feed it forward, AND
#                        terminate every attempt on a real guard rather than the
#                        wall clock. rctree-append is 1/3 for this model on the
#                        rescored baseline, so the retry chain has real headroom.
#
# NO inline `node -e` assertions. Three consecutive runs reported false FAILs
# because the whole -e argument is single-quoted and an inner 'node:path'
# terminated the shell string, so node received `require(node:path)`. All
# checking now lives in verify.mjs — a FILE, which removes shell quoting from
# the problem entirely.
set -u
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Rescued from an ephemeral Claude job dir 2026-08-10. Override with J=... to
# keep writing logs elsewhere; defaults to this script's own directory.
J="${J:-$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)}"
M=qwen3-coder:30b

echo "=== A. easy unit: iterkata-sum-of-evens, 2 attempts max ==="
node bench/retry.mjs --model "$M" --unit iterkata-sum-of-evens --attempts 2 2>&1 | tail -10

echo
echo "=== B. regression: hex-val, 3 attempts — must solve ==="
node bench/retry.mjs --model "$M" --unit hex-val --attempts 3 2>&1 | tail -10

echo
echo "=== C. hard unit: rctree-append, 5 attempts (same as the real run) ==="
node bench/retry.mjs --model "$M" --unit rctree-append --attempts 5 2>&1 | tail -12

echo
echo "=== D. contract fix: textwrap-dedent, stuck at exactly 8/15 on every prior run ==="
node bench/retry.mjs --model "$M" --unit textwrap-dedent --attempts 2 --max-edits 4 --no-stop-if-stale 2>&1 | tail -8

echo
echo "=== E. macro-test fix: heck-transform, contract used to return ZERO tests ==="
node bench/retry.mjs --model "$M" --unit heck-transform --attempts 2 --max-edits 4 --no-stop-if-stale 2>&1 | tail -8

echo
echo "=== checks ==="
node "$J/verify.mjs"
