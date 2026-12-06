# XCII.236–240 — the T11.44 intake: positive controls, the strict falsification, and madd's last two goals

Session date: 2026-12-06. Branch `staging`. Everything in the 18:54 and 19:57 assessments and both
follow-ups was filed in `TODO.md` §T11.44 before work began.

## What changed, by cycle

| Receipt | Scope | Key result |
|---|---|---|
| `xcii236-strict-controls.md` | T11.44.1/.2 | Positive controls run. P3 control: `TacticFailed` (parse error). **ACC control: `Residual` at 3 — the strict-ACC claim was FALSIFIED.** |
| same, append-only §11–22 | T11.44.1 fix | Strict mode no longer wraps the body in `TRY`; the `noop` break exercises `NO_TAC`. Both controls now `TacticFailed` with `Failure "NO_TAC"`; clean strict captures stay at 2. |
| `xcii237-last-two.md` | T11.44.3 | Goal 1's `word_add` conjunct closes; the conservation is blocked because `CONSERV_ZERO`'s premise `I(i)` is pre-store and the residual is post-store. |
| `xcii238-last-two-keepstep.md` | T11.44.3/.4 | Keep-step prologue and back edge. `I(i)` now survives to `s11`; the carry facts survive at `s16`. Both goals still need one arithmetic link. |
| `xcii239-close.md` | T11.44.3/.4 | The prologue accumulator recovery is emitted but reverts; no goal closed. |

## Verified by the orchestrator

- `xcii236` 6, `xcii237` 3, `xcii238` 4, `xcii239` 4, `xcii224` 4 — each re-run here.
- Full suite: 163 `test result: ok` blocks, no failures; clippy clean at each commit.
- The strict positive controls are now real: `STRICT_P3=1 BREAK_P3=noop` → `TacticFailed`
  `Failure("NO_TAC")` rc=21; `STRICT_ACC=1 BREAK_ACC=noop` → the same; clean strict → `Residual` 2,
  snapshot `d3d73df5…` identical.

## The falsification, stated plainly

The XCII.236 positive control showed that a deliberately broken strict accumulator produced
`Residual` at 3, not `TacticFailed`, because the enclosing `TRY (body_step)` swallowed the
`NO_TAC`. That falsifies the XCII.229 claim as written. The fix (unguarded strict body, `noop`
break mode) was verified before the claim was reinstated. The append-only receipt preserves both
the falsification and the fix.

## Honest limits

- `madd` remains at **2 goals**. Goal 0 needs the boolean link between the two carry facts and a
  tactic that decides the `if`/`MIN` pointer equalities; goal 1 needs the store-frame rewrite and
  `CONSERV_ZERO` instantiation.
- The keep-step contexts are large (766 and 591 hypotheses); selective dependency closure
  (T11.44/9) is still the right remedy and is not implemented.
- Only one of the two routes the reviewer named (goal 1 via the certificate) was attempted;
  the certificate does not attach because of the pre/post-store state difference.
- The `madd`-specific template audit, the re-freeze, the pilot endpoint/baseline, the `c = −1`
  ghost orientation, Gemel-as-Episteme-domain and the accumulator semantic-origin layer are **not**
  started.

## Next, in order

1. Goal 1: rewrite `Z(s15)` with `BIGNUM_FROM_MEMORY_POINTWISE_FRAME`, then instantiate
   `CONSERV_ZERO` with `A = B*h0+l0+z_i`, `C = B*h0+l0`, `Zi = z_i(s11)`.
2. Goal 0: instrument the prologue close unguarded once to locate the failing step (`MOD_UNIQ` vs
   `MADD_ACC_FOLD`), then replace raw `WORD_RULE` for the pointer equalities.
3. Then the pilot endpoint, the audit/re-freeze, and the evaluator.
