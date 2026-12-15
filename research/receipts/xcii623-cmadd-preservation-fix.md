# XCII.623 — `cmadd` principal preservation repaired and kernel-closed (residual 5 → 4)

**Outcome (one line):** the cross-array non-overlap helper is fixed and kernel-checked, the source-suffix conjunct is added to the principal loop invariant and discharged in the principal initialisation and preservation routes, and **principal preservation (`pc+45` → `pc+78`) is kernel-closed in the scratch answer**, reducing the residual from **5 to 4 subgoals**; the four remaining goals are the untouched tail goals and `MIN p n = 1`.

Work branch `staging`, HEAD `a0d4365`. **No commit, push, branch or tag**; changes are left in the working tree. `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, existing receipts and `.bench/s2n-bignum/**` were not modified. The only tracked-tree change is this new receipt; all answer/log work is in git-ignored `.bench/xcii623/**`.

---

## 0. Resource record

`free -g` at the start of this round (`.bench/xcii623/resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          28          44           0          54          97
Swap:            125          22         102
```

Available memory (97 G) was over 3× the 3 G cap. Every HOL process ran one at a time through `tools/cap.sh --timeout 900 3G -- .bench/xcii522/capture.sh ... --cap 3G --timeout 900 --workdir ...` for runs 1–2; for the remaining debug/final runs the same wrapper was used with `--timeout 180` and `--cap 3G --timeout 180` to bound a divergence localisation quickly. The cap was always 3 G. Peak kernel RSS in the successful run was ≈ 0.34 GiB (`341600` KB max process VmHWM).

### Verbatim `cap.sh:` lines (all runs this round)

From `.bench/xcii623/main1.log` … `main17.log`:

```text
# main1.log (cross helper fixed; pinit suffix Failure("find")) — 6 subgoals
cap.sh: group=1575079 rc=0 sampled_group_peak_rss_kb=317380 max_process_vmhwm_kb=317380
cap.sh: group=1574791 rc=5 sampled_group_peak_rss_kb=36656 max_process_vmhwm_kb=6264

# main2.log (diverged in pinit suffix; inner cap timeout; outer wrapper line not emitted after manual termination) — residual 6
cap.sh: TIMEOUT after 900s; process group 1578693 signalled (TERM then KILL)
cap.sh: group=1578693 rc=124 sampled_group_peak_rss_kb=1626928 max_process_vmhwm_kb=1626928

# main3.log (pinit suffix closes; preservation Failure("find")) — 5 subgoals
cap.sh: group=1628155 rc=0 sampled_group_peak_rss_kb=341244 max_process_vmhwm_kb=341244
cap.sh: group=1627848 rc=5 sampled_group_peak_rss_kb=39720 max_process_vmhwm_kb=8352

# main4.log (ASM_EXACT_MISS on ZF10 type variable) — 5 subgoals
cap.sh: group=1631757 rc=0 sampled_group_peak_rss_kb=340876 max_process_vmhwm_kb=340876
cap.sh: group=1631443 rc=5 sampled_group_peak_rss_kb=27648 max_process_vmhwm_kb=6180

# main5.log (SRC0 MATCH_MP_TAC: No match, suffix at s6) — 5 subgoals
cap.sh: group=1635455 rc=0 sampled_group_peak_rss_kb=340936 max_process_vmhwm_kb=340936
cap.sh: group=1635141 rc=5 sampled_group_peak_rss_kb=36712 max_process_vmhwm_kb=6280

# main6.log (SUFF state printed as s6; same failure) — 5 subgoals
cap.sh: group=1639105 rc=0 sampled_group_peak_rss_kb=340928 max_process_vmhwm_kb=340928
cap.sh: group=1638791 rc=5 sampled_group_peak_rss_kb=48592 max_process_vmhwm_kb=6204

# main7.log (SRC0_GOAL vs SUFF s6 mismatch confirmed) — 5 subgoals
cap.sh: group=1642784 rc=0 sampled_group_peak_rss_kb=340616 max_process_vmhwm_kb=340616
cap.sh: group=1642467 rc=5 sampled_group_peak_rss_kb=39692 max_process_vmhwm_kb=6264

# main8.log (AX20 orientation: MATCH_MP_TAC: No match in READ_OVER_WRITE_ORTHOGONAL_TAC) — 5 subgoals
cap.sh: group=1646431 rc=0 sampled_group_peak_rss_kb=341964 max_process_vmhwm_kb=341964
cap.sh: group=1646117 rc=5 sampled_group_peak_rss_kb=36536 max_process_vmhwm_kb=6180

# main9.log (AX20 goal inspected; 142 KB post-rewrite term) — 5 subgoals
cap.sh: group=1650066 rc=0 sampled_group_peak_rss_kb=339504 max_process_vmhwm_kb=339504
cap.sh: group=1649752 rc=5 sampled_group_peak_rss_kb=39792 max_process_vmhwm_kb=6200

# main10.log (AX20 fixed; INV0 ASM_EXACT_MISS bignum s0 vs nsum) — 5 subgoals
cap.sh: group=1653736 rc=0 sampled_group_peak_rss_kb=341116 max_process_vmhwm_kb=341116
cap.sh: group=1653422 rc=5 sampled_group_peak_rss_kb=32120 max_process_vmhwm_kb=6248

# main11.log (nsum assumption printed; same INV0) — 5 subgoals
cap.sh: group=1657359 rc=0 sampled_group_peak_rss_kb=341016 max_process_vmhwm_kb=341016
cap.sh: group=1657045 rc=5 sampled_group_peak_rss_kb=48388 max_process_vmhwm_kb=6224

# main12.log (CMADD_BIGNUM_NSUM added; alpha binder difference) — 5 subgoals
cap.sh: group=1661011 rc=0 sampled_group_peak_rss_kb=341692 max_process_vmhwm_kb=341692
cap.sh: group=1660697 rc=5 sampled_group_peak_rss_kb=39836 max_process_vmhwm_kb=6216

# main13.log (PREDEC GSYM mismatch: ACCEPT_TAC) — 5 subgoals
cap.sh: group=1664655 rc=0 sampled_group_peak_rss_kb=340892 max_process_vmhwm_kb=340892
cap.sh: group=1664322 rc=5 sampled_group_peak_rss_kb=39612 max_process_vmhwm_kb=6196

# main14.log (PREDEC forward LAND_CONV fix; KI_SUC ACCEPT_TAC) — 5 subgoals
cap.sh: group=1668304 rc=0 sampled_group_peak_rss_kb=341724 max_process_vmhwm_kb=341724
cap.sh: group=1667990 rc=5 sampled_group_peak_rss_kb=32008 max_process_vmhwm_kb=6216

# main15.log (all markers through PRES_FINAL; arithmetic residual identity) — 5 subgoals
cap.sh: group=1672036 rc=0 sampled_group_peak_rss_kb=347940 max_process_vmhwm_kb=348092
cap.sh: group=1671722 rc=5 sampled_group_peak_rss_kb=39676 max_process_vmhwm_kb=6156

# main16.log (old states discarded; smaller main equality residual) — 5 subgoals
cap.sh: group=1675905 rc=0 sampled_group_peak_rss_kb=346236 max_process_vmhwm_kb=346236
cap.sh: group=1675591 rc=5 sampled_group_peak_rss_kb=39804 max_process_vmhwm_kb=6200

# main17.log (final: QBP/PJ1/KI_SUC removed, POSTINV in read-bytes form) — 4 subgoals
cap.sh: group=1679805 rc=0 sampled_group_peak_rss_kb=339680 max_process_vmhwm_kb=341600
cap.sh: group=1679472 rc=5 sampled_group_peak_rss_kb=39748 max_process_vmhwm_kb=6244
```

Note on main2: the shell tooling timeout (900 s) raced the outer wrapper; the inner kernel cap fired at 900 s as recorded above, and after the tool timeout the remaining process group was manually terminated (`kill -TERM` then `kill -KILL` on pgid 1578405 and pid 1578693). The outer `cap.sh` summary line for that run was therefore not emitted. No second HOL process was run concurrently (the hung group was stopped before starting main3).

---

## 1. Leak-free helper fixes and kernel-checked lemmas

All helpers were reported by `.bench/xcii623/main17.log` (kernel `rc=0`, no failure lines):

```text
H_CMADD_BIGNUM_NSUM_OK
LEM_OLD_OK
LEM_WORD_OK
LEM_WITHIN_OK
LEM_FRAME0_OK
LEM_ALG_OK
H_CMADD_WORD_ADD_WORD_OK
H_CMADD_SUB_NEG_BITVAL_OK
H_CMADD_HIGH_BOUND_OK
H_CMADD_PRES_ALGEBRA_OK
H_CMADD_STORE_STABILITY_CROSS_OK
H_CROSS_OK
H_CMADD_BIGNUM_SPLIT_LIMB_OK
HELPERS_NEW_OK
CMADD_WORD_ADD_WORD hyps=0 mask=[1,2,3]
CMADD_SUB_NEG_BITVAL hyps=0 mask=[1,2,3]
CMADD_HIGH_BOUND hyps=0 mask=[1,2,3]
CMADD_PRES_ALGEBRA hyps=0 mask=[1,2,3]
CMADD_STORE_STABILITY_CROSS hyps=0 mask=[1,2,3]
CMADD_LIMBS_NONOVERLAPPING_CROSS hyps=0 mask=[1,2,3]
CMADD_BIGNUM_NSUM hyps=0 mask=[1,2,3]
CMADD_BIGNUM_SPLIT_LIMB hyps=0 mask=[1,2,3]
```

All eight reported lemmas have `hyps=0` and axioms/mask `[1,2,3]`. The twelve XCII.621 lemmas (`CMADD_BYTES64_BRIDGE`, `CMADD_BIGDIGIT_BYTES64`, `WITHIN_ARRAY_NONOVERLAPPING(_0)`, `CMADD_ORTHOGONAL_BYTES64`, `CMADD_MEMORY_BYTES64_ORTHOGONAL`, `CMADD_STORE_STABILITY`, `CMADD_POINTWISE_FRAME(_0)`, `CMADD_WORD_SUB_WORD`, `CMADD_CARRY_ALGEBRA`, `CMADD_NO_BOUND`) remain kernel-checked in the same prelude (their `LEM_*_OK` markers are in the log).

### Exact statements of new / newly kernel-checked lemmas

1. **Fixed cross-array non-overlap** (was `Failure("tryfind")` in XCII.622):

```hol
CMADD_LIMBS_NONOVERLAPPING_CROSS:
  !x z n p l k:num.
     nonoverlapping_modulo (2 EXP 64) (x,8 * n) (z,8 * p) /\
     l < n /\ k < p
     ==> nonoverlapping ((word_add (word x) (word (8 * l))):int64,8)
                       ((word_add (word z) (word (8 * k))):int64,8)
```

The fix: the earlier proof ended with `REWRITE_TAC[NONOVERLAPPING_MODULO; DIMINDEX_64]`, which rewrites `nonoverlapping_modulo` → `nonoverlapping` (wrong direction), so `FIRST_ASSUM ACCEPT_TAC` failed. Replaced with `REWRITE_TAC[GSYM WORD_ADD; GSYM NONOVERLAPPING_MODULO; DIMINDEX_64]` and direct `MATCH_MP_TAC NONOVERLAPPING_MODULO_SUBREGIONS` + `CONTAINED_MODULO_SIMPLE` / `SIMPLE_ARITH_TAC`.

2. **New bridge `bignum_from_memory` ↔ bridge `nsum`**:

```hol
CMADD_BIGNUM_NSUM:
  !base:int64 p (s:x86state).
     bignum_from_memory (base,p) s =
     nsum {j | j < p}
       (\j. 2 EXP (64 * j) *
            val (read (memory :> bytes64 (word_add base (word (8 * j)))) s))
```

Proved by `REWRITE_TAC[BIGNUM_FROM_MEMORY_BYTES; CMADD_BYTES64_BRIDGE]`.

3. **`CMADD_PRES_ALGEBRA`** was re-verified in the form used by the answer (`Q = P * B`, as in `.bench/xcii622/helpers.txt`, not only the XCII.622 `Q = B * P` form):

```hol
CMADD_PRES_ALGEBRA:
  !B P Q r m b0 b1 A L h c xj b2 N r11new d Pj Pj1 B0 R B1:num.
     B = 2 EXP 64 /\ Q = P * B /\
     r + m + b0 = B * b1 + A /\
     L + B * h = c * xj /\
     L + A = B * b2 + N /\
     r11new = h + b1 /\
     Pj1 = Pj + P * xj /\
     B0 = P * m + R /\
     B1 = P * N + R /\
     B0 + P * (r + b0) = d + c * Pj
     ==> B1 + Q * (r11new + b2) = d + c * Pj1
```

`CMADD_WORD_ADD_WORD`, `CMADD_SUB_NEG_BITVAL`, `CMADD_HIGH_BOUND`, `CMADD_STORE_STABILITY_CROSS`, `CMADD_BIGNUM_SPLIT_LIMB` are unchanged from XCII.622 and re-checked here.

---

## 2. What was repaired in the answer tactic

Scratch answer: `.bench/xcii623/main.answer` (sha256 `6e86a4c0424dacc9d3f66cf408e888f8f1efeb2779cf047106049cc93b1304a3`, derived from `.bench/xcii622/main.answer`). Debug markers/prints remain in the scratch answer; they do not alter the obligations.

Changes by defect:

1. **Invariant strengthening already present**: added the source-suffix conjunct to the principal invariant:
   ```hol
   (!l. (MIN p n - i) <= l /\ l < MIN p n
        ==> val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s)
            = bigdigit a l)
   ```
   The principal initialisation (`pc+1` → `pc+45`) now proves this suffix at `i = MIN p n - 1` (bounds `1 <= l < MIN p n`) from `bignum_from_memory (word x,n) s7 = a` using `CMADD_BIGDIGIT_BYTES64`; it closes on both `p < n` / `~(p < n)` branches (`CMADD_PINIT_FAIL` absent in main3–main17).

2. **Cross non-overlap helper fixed** (see §1).

3. **Type annotations for quoted terms**: `word x = word z` in the suffix/OUTSUFF subgoals was unannotated and invented a fresh word type variable (log `ASM_EXACT_MISS: ... ?412585`); annotated `(word x:int64) = word z` and `(word (i + 1):int64)` in the `ZF10` literal. Also `REWRITE_TAC[VAL_WORD_EQ]` was replaced by `ASM_SIMP_TAC[VAL_WORD_EQ; DIMINDEX_64]` for `VALJ`/`VALI`.

4. **`MATCH_MP_TAC` existential witnesses**: added `EXISTS_TAC p` after `MATCH_MP_TAC WITHIN_ARRAY_NONOVERLAPPING(_0)` in the suffix and preservation `OTHER`/`OUTSUFF` proofs (the helpers' `p` occurs only in the antecedent and `MATCH_MP_TAC` leaves `?p`).

5. **Expensive contradiction searches removed**: the `ASM_MESON_TAC[]` branches (which included all stepped state assumptions) were replaced by targeted `CMADD_CONTR_EQ_TAC` (resolving `P` with `~P` via `NOT_ELIM`) for the `x = z \/ ...` disjunction, and the `HSUM` arithmetic step was replaced by a direct `MATCH_MP_TAC` of the linear arithmetic lemma with `HBOUND`/`B1LE1`. A divergence in XCII.622/main2 was localized to this and removed.

6. **State numbering / auto-update fixes**:
   - `X86_STEP_TAC`'s `ASSUMPTION_STATE_UPDATE_TAC` advances state facts across register-only steps; the source-suffix assumption at `pc+45` is at `s6` (state before the store), not `s0`. `SRC0`/`AX20`/`SRCL0`/`MEML`/`MEMLV` were aligned to `s6`.
   - `AX20` is oriented with the longer state chain on the left (`s6 = s2`) so `READ_OVER_WRITE_ORTHOGONAL_TAC` can peel writes; `SRCJ` uses `SYM`.
   - `INV0` is proved by rewriting with the new `CMADD_BIGNUM_NSUM` and `CMADD_ASM_EXACT` now uses `aconv` (so alpha-equivalent `nsum` binders match).
   - `PREDEC` now rewrites only the LHS of `B0SPLIT` with `CONV_RULE (LAND_CONV (REWRITE_CONV[BIGNUM_FROM_MEMORY_BYTES]))` (the `GSYM` form rewrote inner bignums too).
   - `KI_SUC` uses `REWRITE_TAC[ADD1]` then accepts `SYM J_SUC`.
   - Final preservation close: discard assumptions mentioning `s0`–`s9` (which prevented recursive unfolding through intermediate-state equations), remove the rewrite assumptions `QBP`, `PJ1`, `KI_SUC` that would change the factor/nsum before `POSTINV` matches, convert `POSTINV` to `read (memory :> bytes (word z,8*p)) s10` form with `BIGNUM_FROM_MEMORY_BYTES`, then `ASM_REWRITE_TAC[]` closes the final goal.

The suffix is also disabled in the `OUTSUFF` proof for `l >= MIN p n - i` using `WITHIN_ARRAY_NONOVERLAPPING` (in-place `x = z`) or `CMADD_LIMBS_NONOVERLAPPING_CROSS` (`x ≠ z`).

---

## 3. Verbatim final kernel output (run main17)

Log `.bench/xcii623/main17.log` (kernel `rc=0`):

```text
CMADD_WORD_ADD_WORD hyps=0 mask=[1,2,3]
CMADD_SUB_NEG_BITVAL hyps=0 mask=[1,2,3]
CMADD_HIGH_BOUND hyps=0 mask=[1,2,3]
CMADD_PRES_ALGEBRA hyps=0 mask=[1,2,3]
CMADD_STORE_STABILITY_CROSS hyps=0 mask=[1,2,3]
CMADD_LIMBS_NONOVERLAPPING_CROSS hyps=0 mask=[1,2,3]
CMADD_BIGNUM_NSUM hyps=0 mask=[1,2,3]
CMADD_BIGNUM_SPLIT_LIMB hyps=0 mask=[1,2,3]
...
MARK PRES_FINAL
===RESIDUAL===
4 subgoals (4 total)
```

No `CMADD_PINIT_FAIL`, `CMADD_PRES_FAIL`, `CMADD_PBACK_FAIL`, `CMADD_TERMINAL_FAIL`, `CMADD_EXIT_ROUTE_REFUSED`, `MARK` failure or `ASM_EXACT_MISS` line appears in `main17.log`. The marker sequence includes all pinit suffix markers twice (`P_SRCL7`) and all 62 preservation subgoal markers `SB_1` … `SB_373`, ending with `MARK PRES_FINAL`.

The residual file `.bench/xcii623/main17.residual.txt` has exactly four goals:

1. `forall i.` — tail preservation (`pc+107` → `pc+117`)
2. `ensures x86` — tail initialisation (`pc+78` → `pc+107`), now with the source-suffix conjunct in the loop invariant precondition
3. `0 < p - MIN p n - 1` — tail boundary
4. `ensures x86` — `MIN p n = 1` (`pc+1` → `pc+126`)

The principal preservation obligation (`forall i. ... pc+45 → pc+78`) is absent (closed). The principal initialisation obligation (`pc+1` → `pc+45`) is also closed. The adjudicator wrapper still refuses with `MissingVerdict` (`kernel rc=0`, wrapper `rc=5`) because four subgoals remain:

```text
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

---

## 4. Per-transition status

| transition | status | evidence / residual |
|---|---|---|
| principal initialisation (`pc+1` → `pc+45`) | **kernel-closed** with strengthened invariant, both `p<n` / `~(p<n)` branches | `CMADD_PINIT_FAIL` absent; pinit suffix markers `P_L` … `P_SRCL7` twice; residual excludes it |
| principal preservation (`pc+45` → `pc+78`) | **kernel-closed** in scratch answer | all markers through `PRES_FINAL`; residual 5 → 4 |
| principal back edge (`pc+78` → `pc+45`) | settled (pback tactic succeeds; no `CMADD_PBACK_FAIL`) | unchanged from XCII.590; preserved under strengthened invariant |
| tail initialisation (`pc+78` → `pc+107`) | **open** | residual goal 2 (now carries suffix conjunct in precondition) |
| tail preservation (`pc+107` → `pc+117`) | **open** | residual goal 1 |
| tail boundary (`0 < p - MIN p n - 1`) | **open** | residual goal 3 |
| `MIN p n = 1` (`pc+1` → `pc+126`) | **open** | residual goal 4 |
| tail back edge (`pc+117` → `pc+107`) | settled in XCII.590 | not reopened |

---

## 5. Run table and failures (verbatim)

All runs used `.bench/xcii623/main.answer` (except that main1 had the fixed cross helper and unannotated-word bug, etc.; each iteration is the previous answer plus the listed fix). Command shape:

```sh
tools/cap.sh --timeout 900 3G -- .bench/xcii522/capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer .bench/xcii623/main.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --cap 3G --timeout 900 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii623/sealed_main17
```

Runs 1–2 used `--timeout 900`; runs 3–17 used `--timeout 180` (both outer and `--cap 3G --timeout 180`) to bound debug iterations. Workdir was `sealed_mainN` for run N. Final run command used `--timeout 180` and is recorded in the manifest as `mode=sealed`, `kernel rc=0`, `answer sha256=6e86a4c...`.

| run | change | result |
|---|---|---|
| main1 | cross helper fixed | `CMADD_PINIT_FAIL: Failure("find")`; `CMADD_PRES_FAIL: Failure("ACCEPT_TAC")`; 6 subgoals |
| main2 | annotated word-x equality, EXISTS_TAC, VAL_WORD_EQ; pinit suffix diverged | `cap.sh: TIMEOUT after 900s...`; peak 1.6 GiB; killed group |
| main3 | targeted NOXZ contradiction + markers | pinit closes; `CMADD_PRES_FAIL: Failure("find")`; 5 subgoals |
| main4 | diagnose ASM exact | `ASM_EXACT_MISS: read ZF s10 <=> ... ?412585 ...`; `CMADD_PRES_FAIL: Failure("ASM_EXACT_MISS")` |
| main5 | annotate ZF10 | `CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match")` at SRC0 (`SUFF_FOUND` s6) |
| main6 | print SUFF/SRC0 | `SRC0_GOAL` at s0 vs `SUFF_FOUND` at s6; same MATCH_MP_TAC failure |
| main7 | same diagnostic | same |
| main8 | align SRC0/AX20 to s6 | `CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match")` in AX20's `READ_OVER` (s2 shorter than s6) |
| main9 | print AX20 post-rewrite goal (142 KB) | same match failure |
| main10 | AX20 oriented `s6 = s2`, SRCJ SYM | `ASM_EXACT_MISS: bignum_from_memory (word z,p) s0 + ...` at INV0 |
| main11 | print nsum assumptions | assumption is bridge-rewritten `nsum ... s0 = ...`; same INV0 miss |
| main12 | add `CMADD_BIGNUM_NSUM`, rewrite INV0 | `ASM_EXACT_MISS: nsum {j | j < p} ...` (binder `l` vs `j`) |
| main13 | `CMADD_ASM_EXACT` uses `aconv` | reaches `SB_211` (PREDEC) then `CMADD_PRES_FAIL: Failure("ACCEPT_TAC")` |
| main14 | PREDEC `LAND_CONV` rewrite | `CMADD_PRES_FAIL: Failure("ACCEPT_TAC")` at KI_SUC (`SB_257`) |
| main15 | KI_SUC uses `REWRITE_TAC[ADD1]` | all markers through `PRES_FINAL`; residual 5, one huge arithmetic equality |
| main16 | discard old states `s0..s9`, align `nsum` binders | all markers through `PRES_FINAL`; residual 5, smaller main equality (`read bytes` vs `POSTINV` form) |
| main17 | remove QBP/PJ1/KI_SUC, convert POSTINV to read-bytes form | **4 subgoals; principal preservation closed** |

Additional verbatim diagnostics retained in logs:

```text
main1: CMADD_PINIT_FAIL: Failure("find")
main1: CMADD_PRES_FAIL: Failure("ACCEPT_TAC")
main2: cap.sh: TIMEOUT after 900s; process group 1578693 signalled (TERM then KILL)
main3: CMADD_PRES_FAIL: Failure("find")
main4: ASM_EXACT_MISS: read ZF s10 <=>
       (val:(?412585)word->num)
       ((word_sub:(?412585)word->(?412585)word->(?412585)word)
        ((word:num->(?412585)word) (i + 1))
        ((word:num->(?412585)word) 1)) =
       0
main4: CMADD_PRES_FAIL: Failure("ASM_EXACT_MISS")
main5: SUFF_FOUND: forall l.
           MIN p n - (i + 1) <= l /\ l < MIN p n
           ==> val (read (memory :> bytes64 (word_add (word x) (word (8 * l)))) s6) =
               bigdigit a l
main5: CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match")
main10: ASM_EXACT_MISS: bignum_from_memory (word z,p) s0 +
         2 EXP (64 * (MIN p n - (i + 1))) * (val (read R11 s0) + bitval (read CF s0)) =
         d + c * nsum {l | l < MIN p n - (i + 1)} (\l. 2 EXP (64 * l) * bigdigit a l)
main12: ASM_EXACT_MISS: nsum {j | j < p} ... = ... nsum {l | ...}
main13/14: CMADD_PRES_FAIL: Failure("ACCEPT_TAC")
main15/16: ===RESIDUAL=== 5 subgoals (5 total)
main17: ===RESIDUAL=== 4 subgoals (4 total)
```

Other failures preserved in `.bench/xcii623/` include `EQ_MISS`/`FLIP_START`/`FLIP_ASM` debug markers and the early `MATCH_MP_TAC: No match` messages; no attempt weakened a statement.

---

## 6. Files and git state

Files written this round:

* `research/receipts/xcii623-cmadd-preservation-fix.md` (this new receipt)
* `.bench/xcii623/**` (git-ignored scratch): `main.answer`, `resources.txt`, `main1.log` … `main17.log`, `main15.residual.txt`, `main16.residual.txt`, `main17.residual.txt`, `summary.txt`, and `sealed_main1/**` … `sealed_main17/**`.

`tools/cmadd_principal_check.ml` was **not** modified (no standalone stamped-image load check is claimed or needed); `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, existing receipts and `.bench/s2n-bignum/**` were not modified. Therefore no `cargo build/test/clippy`, no 30-answer non-regression, and no census refresh apply or are claimed.

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii623-cmadd-preservation-fix.md
```

(Scratch `.bench/xcii623/**` is git-ignored.)

## 7. Honest boundary

* **Established in-kernel:** `CMADD_LIMBS_NONOVERLAPPING_CROSS` (fixed, `hyps=0 mask=[1,2,3]`), `CMADD_BIGNUM_NSUM` (`hyps=0 mask=[1,2,3]`), and `CMADD_PRES_ALGEBRA` in `Q = P * B` form (`hyps=0 mask=[1,2,3]`), together with the XCII.621/XCII.622 helpers re-checked in the same run; the strengthened invariant (with source suffix) is proved in kernel; and **principal preservation (`pc+45` → `pc+78`) is kernel-closed**, reducing the residual from **5 to 4**.
* **Not established:** the remaining four subgoals (tail preservation, tail initialisation, tail boundary, `MIN p n = 1`) are still open; no full `BIGNUM_CMADD_CORRECT` verdict; no `src/**` change, non-regression or census refresh. The scratch answer still carries debug print/marker tactics and was run with a 180 s debug cap (all kernel peaks ≈ 0.34 GiB, well under 3 G).
