#!/usr/bin/env node
/**
 * How much of the context window a seed is allowed to use.
 *
 * The defect this exists to fix, measured 2026-08-10 (`bench/ctx-budget.mjs`):
 * a session dies when `input + output` reaches the context window — ONE budget
 * covering both, not an input wall. All 144 length stops in the sweep corpus
 * are `input + output = 32768` exactly. Nothing reserved room for generation,
 * so `~/.pi/agent/models.json` could declare `contextWindow 32768` and
 * `maxTokens 16384` and have both satisfied individually while a 20k input made
 * them jointly impossible.
 *
 * The seed budget is therefore what is LEFT after the model's own output:
 *
 *     seedMax = window - reserve - growth
 *
 *   reserve  the model's measured p90 per-session output. Not a guess and not
 *            the declared maxTokens, which is unenforced — qwen3.6's p90 output
 *            is 21,750 against a declared 16,384.
 *   growth   how much the input grows WITHIN a session after the seed, from
 *            tool results and the model's own turns. Measured median 4,836-6,774
 *            across FLAT8 attempts; 6,000 is the conservative end of that range.
 *
 * `reserve` is a LOWER BOUND for the two models that die: their outputs were
 * cut off at the window, so the true p90 is higher than what was recorded.
 * Censored data biases this optimistic, never pessimistic.
 */

/** Measured over the 2026-08-08 sweep, FLAT8 sessions. Regenerate with `node bench/ctx-budget.mjs`. */
export const MEASURED = {
  "qwen3-coder:30b":       { window: 32768, reserve: 1004 },
  "qwen3:8b":              { window: 32768, reserve: 7978 },
  "gpt-oss:20b":           { window: 32768, reserve: 10950 },
  "gemma4:26b-a4b-it-qat": { window: 32768, reserve: 16891 },
  "qwen3.6:35b-a3b":       { window: 32768, reserve: 21750 },
};

/** What DIGEST_MAX_TOKENS was before this module existed. A ceiling, never a floor. */
export const LEGACY_DIGEST_MAX = Number(process.env.DIGEST_LEGACY_MAX ?? 12000);

export const GROWTH = Number(process.env.CTX_GROWTH ?? 6000);
/**
 * For a model with no measurement yet. Deliberately pessimistic: an unmeasured
 * model is more likely to be a reasoner than not, and the cost of guessing low
 * is a silently truncated run, which is the failure this module exists to stop.
 */
export const RESERVE_UNKNOWN = Number(process.env.CTX_RESERVE_DEFAULT ?? 12000);

/**
 * What this model can afford to be handed, and whether it can work at all.
 *
 * `feasible` false means no seed size makes the session safe — the model's own
 * output plus in-session growth already exceeds the window before a single
 * token of prompt. That is qwen3.6's situation and it is not fixable by
 * compacting anything; it needs a larger window or a shorter reasoner. Saying
 * so before a 16-hour run is the entire point.
 */
export function budgetFor(model, opts = {}) {
  const m = MEASURED[model];
  const window = opts.window ?? m?.window ?? 32768;
  const reserve = opts.reserve ?? m?.reserve ?? RESERVE_UNKNOWN;
  const growth = opts.growth ?? GROWTH;
  const seedMax = window - reserve - growth;
  return {
    model, window, reserve, growth, seedMax,
    measured: Boolean(m),
    feasible: seedMax > 0,
    // A digest crushed to near-nothing disables the retry loop without saying
    // so: attempt 2 opens knowing almost nothing about attempt 1, which is the
    // whole mechanism. Name it rather than letting it look like a model result.
    tight: seedMax > 0 && seedMax - Number(opts.fixedPrompt ?? 3500) < 2000,
    // Room for the fixed prompt and the contract, which the digest does not
    // control. What is left is what buildDigest may spend.
    //
    // CAPPED AT THE LEGACY 12,000, deliberately. This fix exists because the
    // budget was too LARGE for verbose models, so it may only ever tighten.
    // Letting it grow — qwen3-coder computes 22,264 — would change what every
    // safe model receives and cost comparability against the sweep and the
    // frozen baselines, buying nothing measured in return. Only the two models
    // with negative headroom move: gemma4:26b to 6,377 and qwen3.6 to 1,518.
    digestMax: Math.min(LEGACY_DIGEST_MAX, Math.max(0, seedMax - Number(opts.fixedPrompt ?? 3500))),
  };
}

/** One line, for a preflight log. Says the arithmetic, not a verdict. */
export function explain(b) {
  const src = b.measured ? "measured" : `UNMEASURED, assuming ${b.reserve}`;
  return `${b.model}: window ${b.window} - reserve ${b.reserve} (${src}) - growth ${b.growth}` +
    ` = seed budget ${b.seedMax}, digest budget ${b.digestMax}` +
    (!b.feasible ? "   *** INFEASIBLE: this model cannot finish a turn in this window ***"
      : b.tight ? "   *** TIGHT: digest budget is under 2k, the retry loop is effectively disabled ***"
      : "");
}

if (process.argv[1]?.endsWith("model-budget.mjs")) {
  const names = process.argv.slice(2).length ? process.argv.slice(2) : Object.keys(MEASURED);
  for (const n of names) console.log(explain(budgetFor(n)));
}
