# XCII.634 — `cmadd` `MIN p n = 1` obligation closed (residual 1 → 0; sealed ADMITTED)

**Outcome (one line):** the last open `cmadd` obligation (`MIN p n = 1`, `pc+1` → `pc+126`) is kernel-closed in the scratch answer; the residual drops from **1 to 0** (`===CLOSED===`), and the sealed capture is **ADMITTED** by the independent adjudicator with `CheckedVerdict ... hyp=0 frees=0 mask=[1, 2, 3]`, `kernel rc=0, adjudicator rc=0`.

Work branch `staging`, HEAD `bd27f033d0428a7e15a0a4e7cb15eea76d7aa726` at dispatch. **No commit, push, branch or tag**; all changes are left in the working tree. Only git-ignored scratch `.bench/xcii634/**` and this new receipt were written. `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, existing receipts, `.bench/s2n-bignum/**`, `.bench/ml_files/**`, `src/tools/emit.rs` and generated dashboard files were not modified. The only tracked-tree change is this new receipt. No standalone `tools/cmadd_principal_check.ml` change was needed.

---

## 0. Resource record

`free -g` at the start of the round (`.bench/xcii634/resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          39          44           0          41          86
Swap:            125          34          90
```

Snapshots during the round:

```text
# before main56
Mem:             125          45          27           0          50          79
Swap:            125          34          90
# before main57
Mem:             125          46          26           0          50          78
Swap:            125          34          90
```

Available memory was over 3× the 3 G cap at every run. Every HOL process ran one at a time under `tools/cap.sh --timeout 240 3G -- ...` (and the capture wrapper was invoked with `--cap 3G --timeout 240`). No cap fired in the final round; final kernel peak RSS was `sampled_group_peak_rss_kb=364340` / `max_process_vmhwm_kb=364340` (≈ 0.35 GiB), far below 3 G.

### Verbatim `cap.sh:` lines (this round: main55 baseline … main61)

From `.bench/xcii634/main55.log` … `main61.log` (all earlier `main1..main54.log` remain in `.bench/xcii634/` with their own verbatim outputs and `cap.sh:` lines; see the attempt log below):

```text
# main55.log (pre-existing baseline before this round: route failures; residual 3 split leaves)
cap.sh: group=2879899 rc=0 sampled_group_peak_rss_kb=364724 max_process_vmhwm_kb=364724
cap.sh: group=2878929 rc=5 sampled_group_peak_rss_kb=39876 max_process_vmhwm_kb=6280

# main56.log (R0 RCXASSERT2; R1/R2 RDI ACCEPT_TAC; residual 3)
cap.sh: group=2905690 rc=0 sampled_group_peak_rss_kb=363200 max_process_vmhwm_kb=363200
cap.sh: group=2904827 rc=5 sampled_group_peak_rss_kb=39788 max_process_vmhwm_kb=6220

# main57.log (R0/R1 seqapply Length mismatch; R2 NE0 ACCEPT_TAC)
cap.sh: group=2913075 rc=0 sampled_group_peak_rss_kb=365084 max_process_vmhwm_kb=365084
cap.sh: group=2912204 rc=5 sampled_group_peak_rss_kb=39996 max_process_vmhwm_kb=6204

# main58.log (compile error: lambda type mismatch in diagnostic wrapper)
cap.sh: group=2920931 rc=2 sampled_group_peak_rss_kb=62172 max_process_vmhwm_kb=56424
cap.sh: group=2920876 rc=1 sampled_group_peak_rss_kb=23436 max_process_vmhwm_kb=6264

# main59.log (R0/R1 R10 assertion leftover; R2 NE0 double word_sub)
cap.sh: group=2922843 rc=0 sampled_group_peak_rss_kb=367520 max_process_vmhwm_kb=367520
cap.sh: group=2921460 rc=5 sampled_group_peak_rss_kb=39788 max_process_vmhwm_kb=6172

# main60.log (R0/R1 R10 stale one-th; R2 stale s0 RDI duplicate not filtered)
cap.sh: group=2932977 rc=0 sampled_group_peak_rss_kb=362244 max_process_vmhwm_kb=362244
cap.sh: group=2931781 rc=5 sampled_group_peak_rss_kb=35712 max_process_vmhwm_kb=6260

# main61.log (FINAL: residual 0; sealed ADMITTED CheckedVerdict hyp=0 frees=0 mask=[1,2,3])
cap.sh: group=2942671 rc=0 sampled_group_peak_rss_kb=364340 max_process_vmhwm_kb=364340
cap.sh: group=2941730 rc=0 sampled_group_peak_rss_kb=39988 max_process_vmhwm_kb=6248
```

---

## 1. Root cause and fix

The base `cmadd` answer (`.bench/xcii633/main.answer`, sha256 `58c0ded09396fa57cafb15fdb18c9440f1d0434ebea85850b5199b78dd0ee21e`, residual 1) left only the `MIN p n = 1` branch. The scratch builder splits that branch on `p - MIN p n = 0 / = 1 / >= 2` and runs the existing `R0/R1/R2` route bodies after a shared `_m1_init` single-limb preamble.

Two issues prevented closure:

1. **Goal postcondition rewritten by the active branch equality.** During `_m1_init` the branch equality `p = 1` (R0) or `n = 1` (R1/R2), produced by `SUBST_ALL_TAC MIN p n = ...` from the outer case assumption, remained in the goal's assumption list while `X86_STEP_KEEP_TAC` ran. `X86_STEP_TAC` calls `ASSEMBLER_SIMPLIFY_TAC`, which runs `ASM_REWRITE_TAC` on the current goal, rewriting the pending postcondition `p` (or `n+1` in R1) to `1` / `1+1`. That desynchronised the goal postcondition from the `p`/`n` facts used by the existing route blocks (`BND_MEM`, `INV0M`, `CMADD_FINAL_LOW`, `MONOTONE_MAYCHANGE_TAC`), so the final `low`/`high` proofs saw `1`/`1+1` while the hypotheses and maychange accumulated for `p`/`n`, and the R1 final goal retained a `MAYCHANGE` conjunct (causing `SYM_CONV` failure on a conjunction).
   **Fix:** added `CMADD_M1_CAPTURE_TAC` (in `.bench/xcii634/build.py` extra prelude), which finds the branch-equality theorem in `asl`, stores it in a ref `CMADD_M1_ONE`, and removes it from `asl` before the first `q1` step. The q1/q2/q12 rewrite lambdas, the `BASE_M1`/`INV0` proof, and the RDI/R10 assertion proofs now use `!CMADD_M1_ONE` from the ref instead of looking it up in `asl`. Because the dereference inside non-lambda tactic arguments would happen before the capture, the R10 assertion is wrapped in a run-time `(fun g -> ...)`, and its rewrite rule is built as `SYM (AP_TERM `word:num->int64` (!CMADD_M1_ONE))`.
2. **Stale duplicate `s0` register equations after `DISCARD_ASSUMPTIONS_TAC`.** Propagated q-state read equations such as `read R10 s0 = word 1` / `read RDI s0 = word_sub (word p) (word 1)` survived the final discard (they mention no `q`), and the later `dec rdi`/memory-index steps could pick them instead of the canonical asserted facts (`read RDI s0 = word (p - n)`, `read R10 s0 = word n`), producing double `word_sub` terms in R2 and broken R10 goals.
   **Fix:** the final `DISCARD_ASSUMPTIONS_TAC` predicate now also drops any `read r s0` equation/iff for `r ∈ {RDI, RCX, RSI, R8, R9, R10, ZF}` (and for `read ZF s0` itself) that is not one of the canonical asserted facts (using `dest_var` name comparison, not an untyped `aconv` quotation). `R0`'s local `~(p < n)` fallback also uses the newly proven `n = 1` fact in its rewrite list so `read RCX q2 = word 1` closes.

The route bodies and all helper statements are unchanged; no statement was weakened.

---

## 2. Files changed / exact commands

- `.bench/xcii634/min1_lib.py` — MIN=1 route builder updates (capture/deref of `CMADD_M1_ONE`, q1/q2/q12 lambdas, `INV0` meq, RDI/R10 assertions, canonical `s0` filter, R0 local fallback, diagnostics).
- `.bench/xcii634/build.py` — added `CMADD_M1_ONE` ref, `CMADD_M1_CAPTURE_TAC`, `CMADD_DBG_GOALS` diagnostics (scratch prelude only).
- `.bench/xcii634/main.answer` — generated scratch answer, sha256 `4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7` (this exact hash is what the sealed capture fed and adjudicated). Diagnostic prints remain in this scratch answer; they are non-semantic `Printf.printf`/markers. `src/tools/emit.rs` was not touched.
- `.bench/xcii634/main56.log` … `main61.log` and `.bench/xcii634/sealed_main56/` … `sealed_main61/` (scratch logs/workdirs).
- `research/receipts/xcii634-cmadd-min-case.md` (this receipt).

Build and capture commands used:

```sh
python3 .bench/xcii634/build.py
mkdir -p .bench/xcii634/sealed_main61
timeout 280 tools/cap.sh --timeout 240 3G -- .bench/xcii522/capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer .bench/xcii634/main.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --cap 3G --timeout 240 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii634/sealed_main61 \
  > .bench/xcii634/main61.log 2>&1
```

---

## 3. Verbatim kernel / adjudicator output (main61.log)

Residual state:

```text
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
===RESIDUAL===
===CLOSED===
===END===
```

Sealed manifest / adjudication:

```text
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii634/main.answer sha256=4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii634/sealed_main61/answer.fed sha256=4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7
===END MANIFEST===
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e answer_sha256=4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7 object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Helper lemma reports (same kernel run, `main61.log`):

```text
CMADD_WORD_ADD_WORD hyps=0 mask=[1,2,3]
CMADD_SUB_NEG_BITVAL hyps=0 mask=[1,2,3]
CMADD_HIGH_BOUND hyps=0 mask=[1,2,3]
CMADD_PRES_ALGEBRA hyps=0 mask=[1,2,3]
CMADD_STORE_STABILITY_CROSS hyps=0 mask=[1,2,3]
CMADD_LIMBS_NONOVERLAPPING_CROSS hyps=0 mask=[1,2,3]
CMADD_BIGNUM_NSUM hyps=0 mask=[1,2,3]
CMADD_BIGNUM_SPLIT_LIMB hyps=0 mask=[1,2,3]
CMADD_TAIL_ALGEBRA hyps=0 mask=[1,2,3]
CMADD_SNEXT_BOUND_HARD hyps=0 mask=[1,2,3]
CMADD_SNEXT_BOUND hyps=0 mask=[1,2,3]
CMADD_ROUTE0_LOW hyps=0 mask=[1,2,3]
CMADD_FINAL_LOW hyps=0 mask=[1,2,3]
CMADD_FINAL_HIGH hyps=0 mask=[1,2,3]
CMADD_WORD_ADD_BITVAL hyps=0 mask=[1,2,3]
CMADD_VAL_WORD_ADD_BITVAL hyps=0 mask=[1,2,3]
CMADD_NE0_OF_GE2 hyps=0 mask=[1,2,3]
CMADD_NE0_OF_GE1 hyps=0 mask=[1,2,3]
CMADD_TAIL_INIT_ALGEBRA hyps=0 mask=[1,2,3]
```

---

## 4. Residual state

- Before this continuation: **1** subgoal (`.bench/xcii633/main19.residual.txt` / `.bench/xcii634/base.residual.txt`): `ensures x86` `MIN p n = 1` (`pc+1` → `pc+126`); base answer sha256 `58c0ded09396fa57cafb15fdb18c9440f1d0434ebea85850b5199b78dd0ee21e`.
- After `main61`: **0** residual subgoals (`===RESIDUAL===` immediately followed by `===CLOSED===`), and sealed capture `hyp=0 frees=0 mask=[1,2,3]`.
- Note: `main55` partitioned the outer `MIN p n = 1` branch into three failing cases (`p - MIN p n = 0`, `= 1`, `>= 2`), so its residual display listed 3 split subgoals; all collapse to the single closed branch in `main61`.

---

## 5. Attempt record (including prior scratch runs main1…main55)

Earlier sessions in `.bench/xcii634/` (logs `main1.log` … `main55.log`) recorded compile failures (`main1`, `main27`, `main28`), residual states 3/4, a 3G-capped allocation abort (`main29`, rc=134), a 240 s cap timeout (`main38`, rc=124), and iterative route/init fixes; their full verbatim outputs remain in `.bench/xcii634/main1.log` … `main55.log`. `main55` had the baseline route failures at R0 `ACCEPT_TAC`, R1 `SYM_CONV`, R2 `ACCEPT_TAC`, with residual 3 split leaves.

This round's verbatim failure lines:

```text
# main55 (baseline before this round)
CMADD_M1_R0_FAIL: Failure("ACCEPT_TAC") ...
CMADD_M1_R1_FAIL: Failure("SYM_CONV") ...
CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC") ...

# main56: R0 local q2 fallback lacked n=1; R1/R2 RDI proof matched only the raw chain equation
M1ONE: p = 1
CMADD_M1_R0_FAIL: Failure("RCXASSERT2") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
M1ONE: n = 1
RDIASSERT R1 eq=read RDI s0 = read RDI q13 th=read RDI s0 = read RDI q13
CMADD_M1_R1_FAIL: Failure("ACCEPT_TAC") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
RDIASSERT R2 eq=read RDI s0 = read RDI q13 th=read RDI s0 = read RDI q13
CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33

# main57: ASM_REWRITE_TAC RDI/R10 proofs left subgoals (seqapply mismatch); R2 NE0 still double word_sub
MARK R0_M1_RDI
MARK R0_M1_RDI
CMADD_M1_R0_FAIL: Failure("seqapply: Length mismatch") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
CMADD_M1_R1_FAIL: Failure("seqapply: Length mismatch") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33

# main58: compile error in diagnostic wrapper (lambda precedence)
File "sealed.ml", line 2712, characters 125-224:
Error: This expression has type Hol_lib.goalstate = ... but an expression was expected of type Hol_lib.tactic = Hol_lib.goal -> Hol_lib.goalstate

# main59: R10 assertion still left word 1 = word p/n; R2 NE0_PREM had stale inner word_sub
LEFT R10_R0: word 1 = word p
CMADD_M1_R0_FAIL: Failure("seqapply: Length mismatch") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
LEFT R10_R1: word 1 = word n
CMADD_M1_R1_FAIL: Failure("seqapply: Length mismatch") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
WSUBR_PREM: word_sub (word (p - n)) (word 1) = word (p - n - 1)
LE1: 1 <= p - n
NE0_PREM: ~(val (word_sub (word_sub (word p) (word 1)) (word 1)) = 0)
LE1SUB: 1 <= p - n - 1
CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33

# main60: R10 ref dereferenced before capture; canonical-filter s0 type bug left stale duplicates
LEFT R10_R0: word 1 = word p
CMADD_M1_R0_FAIL: Failure("seqapply: Length mismatch") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
LEFT R10_R1: word p = word n
CMADD_M1_R1_FAIL: Failure("seqapply: Length mismatch") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33
WSUBR_PREM: word_sub (word (p - n)) (word 1) = word (p - n - 1)
LE1: 1 <= p - n
NE0_PREM: ~(val (word_sub (word_sub (word p) (word 1)) (word 1)) = 0)
LE1SUB: 1 <= p - n - 1
CMADD_M1_R2_FAIL: Failure("ACCEPT_TAC") TRACE: Raised at Stdlib.failwith in file "stdlib.ml", line 29, characters 17-33

# main61: FINAL (all markers clean; no FAIL lines; residual CLOSED)
R10ONE R0: word 1 = word p
R10ONE R1: word 1 = word n
R10ONE R2: word 1 = word n
WSUBR_PREM: word_sub (word (p - n)) (word 1) = word (p - n - 1)
LE1: 1 <= p - n
NE0_PREM: ~(p - n - 1 = 0)
LE1SUB: 1 <= p - n - 1
LE2_PREM: ~(p - n <= 1)
LE2: 2 <= p - n
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
===RESIDUAL===
===CLOSED===
===END===
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

---

## 6. Working tree status

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii634-cmadd-min-case.md
```

(After writing this receipt; `.bench/xcii634/**` is git-ignored and does not appear.)
