# Final proof — what the kernel accepted and what it did not

The sealed capture (`tools/capture_emitted.sh`, 3 G cap) runs the
emitted `madd` tactic against the stamped kernel `.bench/hol-light-stamp3`. The
last capture is XCII.185's:

```
emitted tactic: …/emitted.tactic bytes=400537 sha256=45a33956ffce6a220da161b5e19c5a1ec16d02728c6f1d1091bd6bb90782daac
CAPTURE_OUTCOME={"outcome":"Residual",…,"subgoals":5,
  "snapshot_sha256":"c2865cfa407c5d19df440cbe1f47694f4641961fad6e0a0133592eb9b6afc042",
  "snapshot_bytes":25975,"verified_close":false}
EMITTED_SUBGOALS=5
```

(`.bench/xcii185/final/capture.log`; `research/receipts/xcii185-inner-premises.md:82-97`.)

So the honest headline is: **`Residual` at 5 subgoals, `verified_close:false`.**
The `madd` theorem is not proved and no evaluator was run.

---

## 1. What the kernel accepted — the four exit obligations

XCII.180 wired the discovered invariant into the emitted exit and emitted the four
T11.39.7 obligations as real `SUBGOAL_THEN`s; XCII.181 discharged the two that
were still open. All four are kernel-accepted:

| obligation | emitted term | status |
|---|---|---|
| **init** | `2 EXP (64 * 0) = 1` | accepted (appears as a hypothesis) |
| **back edge** | `2 EXP (64 * (v + 1)) = 2 EXP 64 * 2 EXP (64 * v)` | accepted (appears as a hypothesis) |
| **exactness** | `val (read X6 s3) + 2 EXP 64 * val (read X7 s3) < 2 EXP 128` | accepted (XCII.181) |
| **exit conservation** | `2 EXP (64 * val X9) * C + Z = c + S` | accepted (XCII.181) |

Source: `research/receipts/xcii181-exit-transport.md:3-13`, `:107-189`.
The mechanism for exactness is recorded there: `ARITH_TAC` is
`CONV_TAC(EQT_INTRO o ARITH_RULE)`, which does **not** read the goal's hypotheses,
so the earlier attempt failed; the fix proves
`a < B /\ b < B ==> a + B*b < B*B` as a *term* (where the bounds are visible),
derives each register bound from `VAL_BOUND`, and instantiates
(`research/receipts/xcii181-exit-transport.md:71-137`).

Because XCII.185's artifact changed only labels/premise text and a `TRY`-guarded
zero-trip attempt, and its snapshot is **byte-identical** to XCII.181's, the four
exit obligations remain discharged in the final artifact.

**Scope.** "Accepted" means the kernel closed these four `SUBGOAL_THEN`s. It does
**not** mean `D_T I = W*(pass)` was discharged end to end: the four obligations
are the exit *statement* of `I`, not the whole theorem.

---

## 2. What the kernel did not accept — the five inner goals

The residual is 5 goals, all on the **inner loop** (the exit branch contributes
none after XCII.181). From
`research/receipts/xcii185-inner-premises.md:99-124` (`.bench/xcii185/final/goals.list`):

| # | goal signature | construction identity | rule | result |
|---|---|---|---|---|
| 1 | `exists A C Zi. A = C + Zi + nsum …` | `region=inner-exit … component=carriers` | Exit | **open** |
| 2 | `exists s. … bignum_from_memory(z,p) s = 2 EXP (64*i)*val(…) + Rghost` | `region=inner-exit … component=simulation` | Exit | **open** |
| 3 | `val (read X6 s8) + 2 EXP 64*… + 2 EXP 128*… = …` | `region=inner-body … component=accumulator` | Preservation | **open** |
| 4 | `ensures arm …` (`pc + 80`) | `region=inner-initial … component=accumulator` | Initialisation | **open** |
| 5 | `ensures arm …` (`pc + 132`) | `region=inner-zero … component=conservation` | ZeroTrip | **open** |

The zero-trip attempt (goal 5) is the only new proof action in XCII.185; because
the snapshot is byte-identical, its `TRY` did not attach and the goal remained.
No hidden tactic, no hand-supplied witness, no `FAIL_TAC`
(`grep -c FAIL_TAC .bench/xcii185/final/emitted.tactic` → `0`).

## 3. Why the remaining goals are stopped, not faked

XCII.185 records the two reasons the inner goals were not closed
(`research/receipts/xcii185-inner-premises.md:126-138`):

- **Goal 3** needs the exact congruence modulus and the accumulator relation's
  witness terms, which must come from the decoded body goal; the renderer does not
  expose them in Rust, and injecting a hand-supplied instantiation is forbidden.
- **Goals 1–2** are produced from the simulation, not a static template; a
  `TRY`-guarded `EXISTS_TAC` with guessed witnesses would either do nothing or
  change the goal shape without kernel diagnostics.

The sub-attempts were **stopped rather than hand-supplied**. That is the correct
result for this artefact: a partial close reported honestly.

## 4. What the final state does and does not license

- It **licenses** the claim that the mechanism (`I = Z + W*C − S`) is wired into
  the emitted exit and the kernel accepts its four exit obligations.
- It **does not license** a proof of `madd`, a coverage change, an evaluator `OK`,
  or an independence claim. Both `madd` rows stay `superseded`; coverage stays
  `253/898` (`results/coverage.md`).
- It **does not license** an advantage claim: `madd` is contaminated and no
  comparative run exists (`CLAIMS.md` §3).
