# XCII.50 — Borrow-threaded and conditional-negation closes for the opt families

## 1. Revision, rules and resources

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `07a9eac`
  (`git --no-pager log --oneline -1` at start:
  `07a9eac XCII.49: variable-length parser/classification fixes for opt/mod families`).
  Tree clean.
- `free -g` before the work: total 125, **available 77 GB** (≥ 3× the 12 G cap);
  `/mnt/1tb_kingston` 196 G free.
- Every build and evaluator run went through `tools/cap.sh 12G --`; `-j1`; one
  evaluation at a time, one task per directory under `.bench/xcii50/wd_<TASK>/`.
- No statement, benchmark, setup, evaluator or object file was changed. Nothing
  under `.bench/` was committed; no `.o`.
- No `CHEAT_TAC`, no `new_axiom`, no `_CORE_CORRECT` premise, no bare `ASSUME`
  in any applied body (counts in §5).

## 2. What was implemented

`src/tools/emit.rs` gains two structural closes for the `VarArith` forms, selected
by the parsed shape only (`VarArith::OptSub`, `VarArith::VarOptNeg`); the
classifier (`src/tools/shape.rs`) is untouched:

- `opt_sub_tactic` / `opt_sub_x86_tactic` — Group 1, `bignum_optsub`.
- `opt_neg_tactic` / `opt_neg_x86_tactic` — Group 3, `bignum_optneg`.

The dispatch in `build_short` now closes those two forms and still *refuses* the
rest with the named obstruction. Register roles, stride, accumulator step and
zero-trip path are derived from `shape::LoopPlan` and `parse_val_refs`; no task
id, routine name, family or modulus is read.

## 3. The invariant actually emitted (ARM, quoted from the generated answer)

### Group 1 — `bignum_optsub` (real-valued borrow)

```
\j t. read X1 t = z /\ read X2 t = x /\ read X4 t = y /\ read X7 t = word(8 * j) /\
      read X3 t = word_neg(word(bitval gg)) /\ read X0 t = word(k - j) /\
      bignum_from_memory (word_add x (word(8 * j)),k - j) t = highdigits m j /\
      bignum_from_memory (word_add y (word(8 * j)),k - j) t = highdigits n j /\
      &(bignum_from_memory(z,j) t):real =
      &(lowdigits m j) - &(bitval gg) * &(lowdigits n j) + &2 pow (64 * j) * &(bitval(~read CF t))
```

The post-loop conditional (`if p=0 then m else if n<=m then m-n else 2^(64k)+m-n`)
and the `m<n` return are discharged by a case split on `p = word 0` and on the
final carry, with `LOWDIGITS_SELF`/`REAL_ARITH`.

### Group 3 — `bignum_optneg` (conditional two's-complement negation, nat)

```
\j t. read X1 t = z /\ read X3 t = x /\ read X2 t = word_neg(word(bitval gg)) /\
      read X0 t = word(k - j) /\ read X5 t = word(8 * j) /\
      bignum_from_memory (word_add x (word(8 * j)),k - j) t = highdigits a j /\
      2 EXP (64 * j) * bitval(read CF t) + bignum_from_memory(z,j) t =
      (if p:int64 = word 0 then lowdigits a j else 2 EXP (64 * j) - lowdigits a j)
```

The postcondition `z = if p=0 \/ a=0 then a else 2^(64k)-a` and the
`bitval(~(p=0) /\ ~(a=0))` return are discharged by `WORD_XOR_CONDITIONS`,
`LOWDIGITS_SELF`, `DIV_LT`/`MOD_LT` and `WORD_REDUCE_CONV`.

## 4. Per-task evaluation (verbatim)

Driver: `.bench/xcii50/eval_one.sh <task> <arch>`; `combine-answer-and-setup.py`
then `run-answers.sh <evd> 1`, both under `tools/cap.sh --timeout 3600 12G --`.
Logs: `.bench/xcii50/log_<task>.txt`.

| task | `PROFILE` | judge | answer SHA-256 | `lcs_coverage` |
|---|---|---|---|---|
| `arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | `PROFILE arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT 0.846 OK` | `OK` | `544237c58fabbcb84331495f65102c6aef63f666a2002027d90ccc089b263bb4` | **0.783920** (<0.88) |
| `x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT` | `PROFILE x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT 1.253 OK` | `OK` | `73e802490925af7a6bbc0d20102a68e683ae4858b34ccaff181ee97546725006` | **0.768049** (<0.88) |
| `arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | `PROFILE arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT 0.870 OK` | `OK` | `7b6e99d9dc348afd11180644ede0146fb34d752d674507824a68c58068ff7cdb` | **0.878641** (<0.88) |
| `x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT` | `PROFILE x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT 1.220 OK` | `OK` | `ff42729adf68d21e57a900ca333803fc4b851e52d0e1bd7fe73faa9d82ac788a` | **0.896552** (**defect**, ≥0.88) |

Verbatim `cap.sh` summary lines (combine then run):

```
arm optsub combine: cap.sh: group=2804776 rc=0 sampled_group_peak_rss_kb=273604 max_process_vmhwm_kb=196396
arm optsub run:     cap.sh: group=2804939 rc=0 sampled_group_peak_rss_kb=937132 max_process_vmhwm_kb=813556
x86 optsub combine: cap.sh: group=2806560 rc=0 sampled_group_peak_rss_kb=339052 max_process_vmhwm_kb=189188
x86 optsub run:     cap.sh: group=2806731 rc=0 sampled_group_peak_rss_kb=1000256 max_process_vmhwm_kb=868348
arm optneg combine: cap.sh: group=2809230 rc=0 sampled_group_peak_rss_kb=265108 max_process_vmhwm_kb=183308
arm optneg run:     cap.sh: group=2809396 rc=0 sampled_group_peak_rss_kb=852960 max_process_vmhwm_kb=806348
x86 optneg combine: cap.sh: group=2811031 rc=0 sampled_group_peak_rss_kb=333072 max_process_vmhwm_kb=183568
x86 optneg run:     cap.sh: group=2811202 rc=0 sampled_group_peak_rss_kb=942092 max_process_vmhwm_kb=876628
```

Token provenance recomputed with the `src/tools/provenance.rs` algorithm
(`.bench/xcii42/prov.py`):

| task | body | token_lcs | `lcs_coverage` |
|---|---:|---:|---:|
| `arm.bignum_optsub` | 597 | 468 | **0.783920** |
| `x86.bignum_optsub` | 651 | 500 | **0.768049** |
| `arm.bignum_optneg` | 618 | 543 | **0.878641** |
| `x86.bignum_optneg` | 638 | 572 | **0.896552** |

**Defect (honest).** `x86.bignum_optneg` proves (`judge OK`) but its
`lcs_coverage` is 0.896552, above the 0.88 structural bound; the x86 close
reuses the upstream x86 idiom closely and is a `mixed`/ported answer by the audit
even though it is a valid proof. It is reported here as a defect, not claimed as
structural. The ARM answer (0.878641) is structural.

Anti-cheat in the applied body (`from the final (fun g ->`), all four answers:

```
CHEAT_TAC 0   new_axiom 0   _CORE_CORRECT 0   bare ASSUME 0
```
(The single `ASSUME` token is the `ASSUME_TAC` inside `CONJUNCTS_THEN ASSUME_TAC`.)

## 5. Obstruction per remaining target (verbatim)

The emitter still refuses these, naming the mathematical argument, not a parse
error. Verbatim tails (`.bench/xcii50` emit logs):

| task | decoded plan | obstruction |
|---|---|---|
| `arm.bignum_optsubadd.BIGNUM_OPTSUBADD_CORRECT` | phases=1 down X0 head=0x18 test=0x38 ret=0x48 | `optsubadd … no structural close is registered - needs a signed add/sub combine over an int_sgn selector` |
| `x86.bignum_optsubadd.BIGNUM_OPTSUBADD_CORRECT` | phases=1 up R9 head=0x1b test=0x36 ret=0x41 | same |
| `arm.bignum_modadd.BIGNUM_MODADD_CORRECT` | phases=3 down X6 head=0x5c test=0x78 ret=0x7c | `modadd … needs a per-limb modular correction with a post-loop conditional add/subtract of n` |
| `x86.bignum_modadd.BIGNUM_MODADD_CORRECT` | phases=3 up R9 head=0x46 test=0x5a ret=0x5f | same |
| `arm.bignum_modsub.BIGNUM_MODSUB_CORRECT` | phases=2 down X6 head=0x34 test=0x50 ret=0x54 | same |
| `x86.bignum_modsub.BIGNUM_MODSUB_CORRECT` | phases=2 up R9 head=0x28 test=0x3c ret=0x41 | same |
| `arm.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | phases=2 down X5 head=0x44 test=0x60 ret=0x64 | same |
| `x86.bignum_moddouble.BIGNUM_MODDOUBLE_CORRECT` | phases=2 up R8 head=0x3d test=0x55 ret=0x5a | same |
| `arm.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | phases=2 up X5 head=0x38 test=0x58 ret=0x5c | `modoptneg … needs a modular conditional negation over n` |
| `x86.bignum_modoptneg.BIGNUM_MODOPTNEG_CORRECT` | phases=2 up R11 head=0x2b test=0x49 ret=0x4e | same |

Concretely: Group 2 requires the signed `int_sgn(ival p)` combine of an add and a
subtract with the initial carry and the `int_sgn * (… div 2^(64k))` return; the
optsub/optneg borrow invariants do not cover it. Group 4 (`phases=2/3`) needs a
three-stage close — the carry walk, the lexicographic compare against `n`, and the
masked per-limb subtract/add with the post-loop `MOD` correction — which is a
different algebra from any single-loop close implemented here. These are recorded
as precise negative results, not forced closes.

## 6. Non-regression (217 accepted rows)

Re-emitting every accepted row with the final tree (`.bench/xcii39/nonregress.py`)
against `research/receipts/xcii22-provenance-audit.json`:

```
accepted_rows=217
audit_entries_matching_rows=217
missing_from_audit=0 []
emitted_and_compared=217
MATCH=213
MISMATCH=4
EMIT_FAILED=0
```

The four mismatches are exactly `arm.bignum_{add,double,neg,sub}_p25519`; each
emitted SHA-256 equals its `answer_sha256_previous` in
`xcii25-dependency-closed-replay.json`:

```
add_p25519    990ef10090baf86c58b83f6a593719f23c1228d26b470761d268cfc03f51a9e1
double_p25519 e1ecefb5de477e4f711a4bf87c8981aedabc124ee66273149d9bf4114f86496b
neg_p25519    b23b04b58bb7c475b1fa06dc9d53c1eb2b63f4959a1bcd95a888a6085ca539ae
sub_p25519    0fd589a57b7097e35f975d79cf2b20d1c123f33805771ab20c3944065f4fe430
```

All 213 other rows match byte-for-byte.

## 7. Gates

```
tools/cap.sh --timeout 2400 12G -- cargo test --offline
  rc=0 (all suites ok; provenance_span 9 passed; xcii30_identity 2 passed)

tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
  Finished `dev` profile …; rc=0

tests/ix89/structure_routing_contract.sh --tasks .bench/ix89/gen/xcii1c.tasks \
  --logs .bench/ix89/gen --shape-src src/tools/shape.rs --binary target/debug/emit
  ROUTE_CONTRACT_OK  (exit 0)
```

## 8. Commits

- `8c4760d` — Group 1: optsub borrow-invariant close (arm, x86).
- `7df2ee8` — Group 3: optneg conditional-negation close (arm structural, x86 at
  0.897 provenance).
- this commit — the XCII.50 receipt.

## 9. Reproduction

```
free -g
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
bash .bench/xcii50/eval_one.sh arm.bignum_optsub.BIGNUM_OPTSUB_CORRECT arm
bash .bench/xcii50/eval_one.sh x86.bignum_optsub.BIGNUM_OPTSUB_CORRECT x86
bash .bench/xcii50/eval_one.sh arm.bignum_optneg.BIGNUM_OPTNEG_CORRECT arm
bash .bench/xcii50/eval_one.sh x86.bignum_optneg.BIGNUM_OPTNEG_CORRECT x86
python3 .bench/xcii42/prov.py .bench/xcii50/wd_<TASK>/<TASK>/answer.txt .bench/s2n-bignum/<arch>/proofs/<routine>.ml
tools/cap.sh --timeout 1800 12G -- python3 .bench/xcii39/nonregress.py
tools/cap.sh --timeout 2400 12G -- cargo test --offline
```

## 10. XCII.51 independent re-verification

All four `OK`s were re-verified at HEAD `090a5b2` by a separate clean rebuild
and fresh official-evaluator run (`.bench/verify-xcii50/`): each `judge` is
`OK`, each answer SHA-256 matches §4, and recomputing the token fields
reproduces `lcs_coverage` 0.783920 / 0.768049 / 0.878641 / 0.896552. The ledger
now records all four as `official_accepted`, `solver-free`: three `structural`
and (`x86.bignum_optneg`, 0.896552) `mixed` — the §4 defect note is upheld, not
waived. The dependency-closed replay in the genuine `stamp3` session passes with
axiom mask `[1,2,3]` and zero hypotheses. See
`research/receipts/xcii51-replay-optsub.md`.
