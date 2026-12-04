# XCII.76 — Multi-exit tail obligations: per-exit `LoopExit`, kernel-checked seam (T7.22), tail exhaustion, zero-fill pad; the precise remaining obstruction

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `0ca6cf9`
  (`git --no-pager log --oneline -1` at start:
  `0ca6cf9 (HEAD -> staging, origin/staging) XCII.75: partial-candidate path and the arm.bignum_add trajectory (T7.18)`).
  Verified unchanged before work.
- **Resources:** `free -g` before the runs: total 125, **available 14 GB**; project
  volume 178 G free. `cap = min(12G, available/3) = min(12G, 4.66G) → 4G`. Every
  kernel attempt, build, gate and sweep ran through `tools/cap.sh --timeout <s> 4G --`,
  one at a time. Test builds used `CARGO_PROFILE_TEST_DEBUG=0
  CARGO_PROFILE_DEV_DEBUG=0` (XCII.75 needed it under 4 G).
- **Result (honest).**
  - **The multi-exit tail obligations are now first-class and differentiated.** For
    each stated exit PC the lowering determines from the plan which operand has run
    out and emits a `LoopExit` with that path's postcondition (the truncated sum
    `(a±b) MOD 2^(64 p)` and the carry/borrow return) **plus** a `TailExhaustion`
    fact (`exhausted=b from=n count=m-n`, `exhausted=a from=m count=n-m`) or a
    `PaddingFill` fact (`from=MAX m n, count=p-MAX m n`). Observed counts:
    `arm.add 26`, `x86.add 26`, `arm.sub 26`, `x86.sub 28` (3 paths).
  - **Seam composition is kernel-checked (T7.22).** `compose_phases` now compares the
    four facets of the surviving boundary term — **sign, weight, range and semantic
    identity** — and refuses on any disagreement; name matching is gone. The
    algebraic cancellation those facets require is *proved in the kernel* for both
    conservation signs, with **0 hypotheses** (`SEAM_CANCEL_ADD`, `SEAM_CANCEL_SUB`).
  - **Tail exhaustion is proved, not assumed.** `TailExhaustion` is emitted as an
    obligation and the general fact `a < 2^(64n) ∧ n ≤ j ⇒ highdigits a j = 0` is
    **kernel-proved with 0 hypotheses** (`TAIL_EXHAUSTION`).
  - **Tail induction obligations are emitted.** Each phase (principal loop and each
    unequal-length tail) contributes an `InductiveStep` carrying its per-limb
    recurrence from the decoded `adcs`/`adc` (`sbcs`/`sbc`) body, indexed over the
    tail's symbolic lower bound, plus its `Carry`/`BorrowConservation`.
  - **The loop resolves the exit residual through the new obligations.** Driven from
    the partial candidate, attempt 3's typed `ControlFlow{uncovered:[3]}` now carries
    the three concrete exit obligations instead of an opaque `{"exit"}` tag. The
    trajectory is at `.bench/xcii76/loop_add/trajectory.md` (attempts NF 2 → 2 → 6).
  - **`arm.bignum_add` is not closed.** It is now obstructed at a *different, precise*
    obligation: the per-tail **`InductiveStep` body** — the `ENSURES_WHILE_*` discharge
    of the per-limb carry/borrow recurrence over the *symbolic tail length* (the
    `B^(j+1)·c_{j+1}` term across the heterogeneous m/n/p tails). **No answer SHA-256
    exists** for any of the four; every one refuses with its exact obligation set.
  - **Non-regression:** 249 accepted rows, `MATCH=243`, `MISMATCH=4` (the four p25519
    identities, each `got` = its `answer_sha256_previous`), `EMIT_FAILED=2` (`madd`
    ×2). The four shift answers are byte-identical.

## 1. What changed

`src/tools/proof_ir.rs`:

- New `SeamFacets { boundary, sign, weight, range, identity }`.
- New obligations `TailExhaustion { operand, from, count, register }` and
  `PaddingFill { region, from, count }`; `Bound::Max` for `MAX m n`.
- `RelationalEquivalence` now carries `facets: SeamFacets`.
- `compose_phases` is a **checked** operation: it still requires contiguous bounds,
  then compares the outgoing surviving boundary `-B^b·c_b` (add) / `+B^b·bo_b` (sub)
  against the incoming surviving boundary term for equal weight, equal carried
  identity, and opposite coefficient — a sign/weight/identity/range disagreement is
  a `BoundaryMismatch`. Two new unit tests (`phase_sums_reject_a_sign_mismatch`,
  `phase_sums_reject_a_weight_mismatch`) and the contiguous test now assert the
  facets; six `proof_ir` tests pass.

`src/tools/emit.rs`:

- `lower_arith_close` builds each phase relation with correct carry weights
  (`B^j·c_j`, `-B^(j+1)·c_(j+1)`), the telescoped survivors (`+B^l·c_l`, `-B^u·c_u`
  for add; `-B^l·bo_l`, `+B^u·bo_u` for sub), and emits `Initialization`,
  per-phase `InductiveStep` + `Carry`/`BorrowConservation`, the checked seams, one
  `LoopExit` + `ModularReduction` per exit, and the `TailExhaustion`/`PaddingFill`.
- `arith_partial_tactic` now lowers and prints the obligations (`ARITH_EXIT`,
  `PARTIAL_OBLIGATIONS`); its signature gained `steps` (with a scoped
  `#[allow(clippy::too_many_arguments)]`).

`src/bin/residual_loop.rs`: reads the `ARITH_EXIT` lines from the partial-probe log
and, when the exit residual is reached, records those obligations as the resolved
exit obligations in the trajectory.

## 2. The per-exit obligations (quoted from the emit log)

No complete answer exists, so these are quoted from the lowering log (the
generated answer's obligation record), not from an answer file. `arm.bignum_add`
(`arms`; x86 the same shape at `0x5c/0x9e/0xb4`):

```
ARITH_EXIT exit_pc="pc + 0x68" phase=phase1 padding=false exhausted=b from=n count=(m) - (n) postcondition=bignum_from_memory(z,p)=(a + b) MOD 2^(64*p) + carry
ARITH_EXIT exit_pc="pc + 0xb8" phase=phase3 padding=false exhausted=a from=m count=(n) - (m) postcondition=bignum_from_memory(z,p)=(a + b) MOD 2^(64*p) + carry
ARITH_EXIT exit_pc="pc + 0xdc" phase=phase4 padding=true  exhausted=both from=MAX (m) (n) count=(p) - (MAX (m) (n)) postcondition=bignum_from_memory(z,p)=(a + b) MOD 2^(64*p) + carry
```

`arm.bignum_sub` (`0x68/0xb8/0xd4`): the same with `(a - b)` and the borrow return.
`x86.bignum_sub` (`0x65/0xa5`): both stated exits are the shared zero-fill pad
returns, so both name `exhausted=both, from=MAX m n, count=p-MAX m n`; its interior
a-tail/b-tail (path 1 loads `a`, path 2 loads `b`, path 3 loads neither) are covered
by their `InductiveStep`/`TailExhaustion` obligations instead.

These are *every permitted relation* between `m`, `n` and `p`, expressed symbolically:
the a-branch (`m ≥ n`, b exhausted at `n`), the b-branch (`n > m`, a exhausted at
`m`), and the pad (`p > max(m,n)`).

## 3. Seam composition, checked and proved in the kernel (T7.22)

`compose_phases` refuses unless the outgoing boundary of phase *i* and the incoming
boundary of phase *i+1* have the same weight `B^b`, the same carried identity
(`CF`/the borrow register), opposite coefficients, and a `b ≤ p` range. The
cancellation identity that this sign/weight match encodes is discharged by the
kernel — both signs, zero hypotheses:

```
$ tools/cap.sh --timeout 600 4G -- ./seam_check.exe
SEAM_CANCEL_ADD hyps=0
SEAM_CANCEL_SUB hyps=0
===KERNEL_SEAM_OK===
cap.sh: group=3754049 rc=0 sampled_group_peak_rss_kb=59048 max_process_vmhwm_kb=59048
```

The theorems (`tools/seam_check.ml`):

```
SEAM_CANCEL_ADD : !k c. --((&2 pow (64*k)) * c) + ((&2 pow (64*k)) * c) = &0
SEAM_CANCEL_SUB : !k c. ((&2 pow (64*k)) * c) + --((&2 pow (64*k)) * c) = &0
```

No seam was accepted on a name; all four add/sub tasks compose (no `REFUSED at
boundary`) under the semantic check.

## 4. Tail induction and the exhaustion fact

For each phase the lowering emits

```
InductiveStep { phase: Tail, invariant: <per-limb recurrence in j>, index: <tail lower bound> }
CarryConservation / BorrowConservation { index: <tail upper bound>, weight: B^upper }
TailExhaustion { operand: b, from: n, count: m-n }        (a-tail)
TailExhaustion { operand: a, from: m, count: n-m }        (b-tail)
```

The per-limb recurrence is the decoded body's `-B^j z_j + B^j a_j (± B^j b_j) + B^j c_j
- B^(j+1) c_(j+1) = 0` (`discover_arith`/`add_recurrence`/`sub_recurrence`, driven by
the `adcs`/`adc` and `sbcs`/`sbc` load pattern — the arithmetic analogue of
`extract_body`, which is the shift body model). The exhaustion fact is proved:

```
$ tools/cap.sh ... tail.exe        # base preamble + tools/tail_exhaustion_check.ml
TAIL_EXHAUSTION hyps=0
===KERNEL_TAIL_OK===
cap.sh: group=3737480 rc=0 sampled_group_peak_rss_kb=129096 max_process_vmhwm_kb=129128
TAIL_EXHAUSTION : !a n j. a < 2 EXP (64*n) /\ n <= j ==> highdigits a j = 0
```

`tools/tail_exhaustion_check.ml` proves it from `HIGHDIGITS_ZERO` + `LE_EXP`; it is
the shorter operand's zero-fill on the tail, not an assumption.

## 5. Zero-fill pad

When `p > max(m,n)` the pad phase loads neither operand; the lowering emits
`PaddingFill { region: bignum(z,p), from: MAX m n, count: p - MAX m n }` together
with the pad `LoopExit` and `ModularReduction` postcondition (`bignum_from_memory(z,p)
= (a±b) MOD 2^(64p)`). Observed as the third (arm/x86 add, arm sub) or both (x86 sub)
`ARITH_EXIT` records above.

## 6. The loop trajectory (real kernel)

```
$ TEKMERION_CAPTURE_CAP=4G tools/cap.sh --timeout 3000 4G -- ./target/debug/residual_loop \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm --source x --dest z --count m \
    --conjunct-names frame,highdigits,carry --enable frame \
    --out-dir .bench/xcii76/loop_add --max-iterations 4 --partial
LOOP_RESULT closed=false iterations=3 residual_driven=true trajectory=.bench/xcii76/loop_add/trajectory.md
cap.sh: group=3730020 rc=0 sampled_group_peak_rss_kb=709940 max_process_vmhwm_kb=660260
```

| attempt | enabled | residual NF | typed residual | resolution |
|---:|---|---:|---|---|
| 1 | `frame` | 2 | `specification … loop-prefix, deps=[(highdigits, Unaccounted)]` | typed candidate `{highdigits}` |
| 2 | `frame,highdigits` | 2 | `conservation … loop-boundary, deps=[(carry, Unaccounted)]` | typed candidate `{carry}` |
| 3 | `frame,highdigits,carry` | 6 | `control-flow uncovered=[104,184,220] obligation=loop-exit` | **resolved to the three `ARITH_EXIT` obligations** |

Attempt 3's refinement line (verbatim, truncated at the second obligation):

```
typed candidate {"exit"} -> selected None; no unenabled typed conjunct; resolved exit obligations:
[ARITH_EXIT exit_pc="pc + 0x68" ... exhausted=b from=n count=(m) - (n) ... |
 ARITH_EXIT exit_pc="pc + 0xb8" ... exhausted=a from=m count=(n) - (m) ... |
 ARITH_EXIT exit_pc="pc + 0xdc" ... padding=true exhausted=both from=MAX (m) (n) count=(p) - (MAX (m) (n)) ...]
```

No attempt printed `===VERDICT===`; none was accepted. The initial candidate is
built from machine semantics + the statement only (no complete answer exists).

## 7. The exact remaining obstruction

The exit residual is no longer opaque: it names the three tail postconditions and the
exhausted-operand facts. What is still missing is the **body discharge** — rendering
the `ENSURES_WHILE_*` tactic for each tail so that the per-limb recurrence is
inducted over the tail's symbolic length across the unequal `m`/`n`/`p` cases. The
seam (between phases) and the zero-fill/exhaustion facts are proved; the induction
over the tail body is the first undischarged obligation, `InductiveStep(tail)`. That
is a different, more precise obstruction than XCII.75's typed `{"exit"}` not in the
library, and no answer is claimed. Closing it requires generating the per-branch
`ENSURES_SEQUENCE_TAC`/`ENSURES_WHILE_UP_TAC` decomposition from the decoded branch
layout, not a template port of the upstream body.

## 8. Provenance (four properties, stated honestly)

No **complete add/sub answer** was produced, so the per-answer properties apply to
the artifacts that were produced (the obligation record and the two kernel lemmas):

1. **Emitted by the compiler / derived from the plan:** yes — the obligations and
   per-exit records are produced by `lower_arith_close` from the decoded
   `shape::LoopPlan`; no answer file exists.
2. **What was consulted:** the decoded plan (phases, exits, carry), the statement,
   `research/receipts/xcii70-proof-ir.md` and `xcii67-shr-add-sub.md` (recurrences),
   and — to understand the target and the half-loop/tail decomposition — the human
   proof `.bench/ix89/human/arm/proofs/bignum_add.ml` and its CHEAT_TAC benchmark
   edition `.bench/ml_files/arm/bignum_add.ml`. **No upstream proof body is emitted
   or transcribed**; the emitted relations are the decoded recurrences, and the two
   kernel lemmas are new (they use only core library facts `REAL_ADD_LINV`/
   `REAL_ADD_RINV`, `HIGHDIGITS_ZERO`, `LE_EXP`).
3. **Transfer:** the same `proof_ir` vocabulary, `compose_phases` check and
   `lower_arith_close` serve all four add/sub targets and the shift family (which
   still shares `compose_phases`-compatible `PhaseSum`s); the seam/tail obligations
   are family-independent.
4. **Foundational validity:** `SEAM_CANCEL_ADD/SUB` and `TAIL_EXHAUSTION` were
   replayed in a real HOL Light session with `hyp = []` under the 4 G cap. A full
   add/sub answer does not exist, so there is no answer replay to perform; the next
   task is the tail-body emission.

## 9. Shift answers (before = after)

Re-emitted with the current binary; SHA-256 identical to the accepted XCII.67 values:

| task | SHA-256 | before = after |
|---|---|---|
| `arm.bignum_shl_small` | `35a452fc087cfac9f7f1962d06d223b130a6709fa1389dcc3fffd7d9915cb596` | yes |
| `x86.bignum_shl_small` | `2b1b599bf8672c4bd6ef93a06d37f88640b3e2eec74054e17b89b36c58da1e59` | yes |
| `arm.bignum_shr_small` | `148a9c817a79605241bbeed93f8fdc43d7c760381e9e81377a498d9ffb058c90` | yes |
| `x86.bignum_shr_small` | `44e8c89d7e2f2133b29d93ae887de616c2fd8013b0baa720739981aedc937188` | yes |

## 10. Non-regression (249 accepted rows)

```
tools/cap.sh --timeout 3600 4G -- python3 .bench/xcii39/nonregress.py
accepted_rows=249
audit_entries_matching_rows=249
missing_from_audit=0 []
emitted_and_compared=247
MATCH=243
MISMATCH=4
EMIT_FAILED=2
```

The four mismatches are exactly the p25519 rows, each `got` = its
`answer_sha256_previous`:

| task | got = previous |
|---|---|
| `arm.bignum_add_p25519` | `990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1` |
| `arm.bignum_double_p25519` | `e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b` |
| `arm.bignum_neg_p25519` | `b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae` |
| `arm.bignum_sub_p25519` | `0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430` |

`EMIT_FAILED=2` is `arm.bignum_madd` and `x86.bignum_madd` only (name quoted above).
The script exits 1 on the four known mismatches — the recorded XCII.69 baseline, not
a new regression.

## 11. Per-task emission record

| task | binary / mode | cap.sh line | obligations | verdict | answer SHA-256 |
|---|---|---|---:|---|---|
| `arm.bignum_add` | `emit --mode answer` | `group=3753768 rc=1 …peak_rss=144568` | 26 | REFUSED (InductiveStep(tail) body) | none |
| `x86.bignum_add` | `emit_x86 --mode answer` | `group=3753832 rc=1 …peak_rss=145500` | 26 | REFUSED (InductiveStep(tail) body) | none |
| `arm.bignum_sub` | `emit --mode answer` | `group=3753877 rc=1 …peak_rss=144616` | 26 | REFUSED (InductiveStep(tail) body) | none |
| `x86.bignum_sub` | `emit_x86 --mode answer` | `group=3753922 rc=1 …peak_rss=139316` | 28 | REFUSED (InductiveStep(tail) body) | none |

## 12. Token coverage

No add/sub answer exists, so answer-vs-upstream coverage is **N/A** for a closure.
The partial candidate's coverage against the whole inlined reference file remains
0.6593 (XCII.75), which measures shared harness tokens (`X_GEN_TAC`,
`C_ARGUMENTS`, `ENSURES_WHILE_DOWN_TAC`) rather than a copied argument. The two new
kernel lemmas contain no `bignum_add.ml` proof text; they cite only core library
facts, as listed in §8.

## 13. Gates (actual)

```
tools/cap.sh --timeout 3600 4G -- env CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --offline
  rc=0; all suites ok (6 proof_ir tests incl. the 2 new)
tools/cap.sh --timeout 2400 4G -- env CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile; rc=0
tools/cap.sh --timeout 1800 4G -- bash tests/ix89/structure_routing_contract.sh \
  --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
  --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (rc=0)
```

## 14. Cap used

`C = 4G = min(12G, floor(14G/3))`; `--timeout` as shown per command. Every kernel
attempt, build, gate and sweep ran through `tools/cap.sh`, one at a time. The
residual-capture child honours `TEKMERION_CAPTURE_CAP=4G` (it refuses to raise the
inherited limit otherwise; the first, uncapped-child run produced 1 iteration and was
discarded, then re-run correctly at 3 iterations).

## 15. Files and commit

- Added: `src/tools/proof_ir.rs` additions (facets, `TailExhaustion`,
  `PaddingFill`, checked `compose_phases`); `tools/seam_check.ml`;
  `tools/tail_exhaustion_check.ml`; this receipt.
- Changed: `src/tools/emit.rs` (`lower_arith_close` full obligation set + per-exit
  classification, `arith_partial_tactic` lowering/printing, refusal wording),
  `src/bin/residual_loop.rs` (consume `ARITH_EXIT`).
- Not changed: statements, benchmark/setup/evaluator, objects, `Cargo.*`,
  `research/axis-a/**`. `.bench/xcii76/**` is git-ignored; no `.o`; nothing under
  `.bench/` committed (the seam/tail scripts are tracked copies under `tools/`).
- Commit on `staging`: `XCII.76:` (multi-exit tail obligations, kernel-checked seam).

## 16. Next target

Emit the `InductiveStep(tail)` body: the per-branch `ENSURES_SEQUENCE_TAC` /
`ENSURES_WHILE_UP_TAC` decomposition from the decoded branch layout, discharging the
per-limb carry/borrow recurrence over the symbolic tail length and closing each
`LoopExit`. Then `madd` (two-word carry) and `cmul` reuse the same `PhaseSum` /
`compose_phases` / `LoopExit` lowering. The `_WINDOWS` variants remain out of scope
(the verification-region concept, XCII.67 §9).
