# T11.146.1 — ARM CMUL P256 correction: mask-run decomposition, certified bidirectional feedback, quotient branch fixes (development receipt)

Date: 2026-12-31
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` at HEAD `27a08e018cd1d05d51880f63e2fba80603b06f0e` (no commit, no push;
the orchestrator owns git).

All measurements below come from the command outputs stored under
`research/receipts/t11_146_1_measurements/` and their SHA-256 digests in
`research/receipts/t11_146_1_measurements/SHA256SUMS.txt`. The pre-existing
baseline statement (`cannot force residual quotient atoms count=11 ... rows=37`)
is quoted from the stored earlier receipt output
`research/receipts/t11_145_2_measurements/arm_cmul_p256_final_capture.out`
(line 25), not typed from memory.

## 1. Files changed and scope

Only these files were written:

- `tools/bridge_cmul.ml` — modified (`git diff --stat`:
  `1 file changed, 1025 insertions(+), 27 deletions(-)`).
  sha256 `a28f3b16ce2d25f6432d7be705f1542b7a3f00e7526f4be0375722766fcfb8b0`.
  This includes the opt-in diagnostic logging gated by `TEKMERION_CMR_DEBUG=1`
  (default off) plus all mechanisms in §2.
- `tests/t11_146_1_correction_selftest.sh` — new.
  sha256 `0928f85385734011127c443189f744eb1035da7daa4ef262d40cbb9d80a36250`.
- `tests/t11_146_1_correction_selftest_driver.ml` — new.
  sha256 `1bee209e3a7887543b18323b0f7d1cbef9c45aa3d5c88cb282b85e02971b1f05`.
- `research/receipts/t11_146_1_arm_p256_correction.md` — this receipt.
- `research/receipts/t11_146_1_measurements/**` — stored outputs listed in §7
  (largest file 39,274 bytes, all under 8,388,608 bytes).

No edits were made to `tools/bridge_fwd_mont.ml` or `tools/bridge.ml`
(`git diff -- tools/bridge_fwd_mont.ml tools/bridge.ml | wc -l` = `0`).
No edits were made to `src/**`, `TODO.md`, `README.md`, `CHANGELOG`, other
bridges, or coverage/ledger/answer/observation/evidence files. The two
pre-existing untracked files (`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
left untouched. No refreeze, no official evaluator, no protected/sealed/reserve
target was touched. Every heavy command ran sequentially through `tools/cap.sh`
with an explicit cap/timeout; `free -g` was checked before every run and every
preflight reported `verdict=allow override=0`. No cap fired.

**Python disclosure (AGENTS.md §11).** Two accidental no-op Python
invocations occurred, neither used for any computation, edit, build, test or
measurement, and neither wrote or edited a `.py` file: (1) a prior handoff
recorded an accidental no-op invocation; (2) in this session one accidental
no-op `python3 - <<'PY'` ran only `print("placeholder no-op")`, whose output was
discarded. All actual code changes, extraction, compilation, kernel checks,
measurements and analysis used OCaml/HOL Light and shell/awk/sed only; no
Python was used for any work, and no `.py` file was edited.

## 2. General mechanisms implemented in `tools/bridge_cmul.ml`

No task, register, modulus, limb or atom literal was added; every rule is
driven by term structure, word widths and the supplied modulus.

### 2.1 Zero-hypothesis kernel lemmas (proved in the HOL Light kernel)

Added inside `CMR_QUOT_STANDALONE`; hygiene (zero hypotheses and bounded
stamps) is checked by the new selftest:

- `CMQ_VAL_DIV_MOD_RUN`:
  `s + l <= dimindex(:N) ==> (val x DIV 2 EXP s) MOD 2 EXP l =
      nsum {i | s <= i /\ i < s + l} (\i. 2 EXP (i - s) * bitval(bit i x))`
- `CMQ_LE_EXP2`, `CMQ_SUM_POW2_LT`, `CMQ_RUN_MASK_SUM`,
  `CMQ_VAL_BITS_OF_WORD`, `CMQ_RUN_INTERVAL_DISJOINT`, `CMQ_RUN_IMAGE_SUM`,
  `CMQ_RUN_UNION_SET`, `CMQ_RUN_BITS_SUM`, `CMQ_SUBSET_INTER_COMM` —
  supporting arithmetic/set lemmas for the run decomposition.
- `CMQ_VAL_WORD_AND_MASK_RUNS` (general constant-mask run decomposition,
  zero hypotheses): for finite `R`, positive lengths `len`, in-width runs and
  disjoint intervals,
  `val(word_and (word(nsum R (\s. 2 EXP s * (2 EXP len s - 1)))) x) =
     nsum R (\s. 2 EXP s * ((val x DIV 2 EXP s) MOD 2 EXP (len s)))`.
- `CMQ_VAL_WORD_AND_MASK_RUNS_SYM`: the same with `word_and x mask` argument
  order (via `WORD_AND_SYM`).
- `CMQ_VAL_RUN_SUBWORD`:
  `s + l <= dimindex(:N) ==> (val x DIV 2 EXP s) MOD 2 EXP l =
      val(word_subword x (s,l):N word)`.
- `CMQ_VAL_RUN_USHR`:
  `s + l = dimindex(:N) ==> (val x DIV 2 EXP s) MOD 2 EXP l =
      val(word_ushr x s)`.
- `CMQ_VAL_SUBWORD_USHR`:
  `s <= dimindex(:N) ==> val(word_subword x (s,dimindex(:N)-s)) =
      val(word_ushr x s)`.
- `CMQ_WORD_EQ_OF_VAL` (word injectivity):
  `val x = n ==> x = word n`.

### 2.2 Certified constant-mask run decomposition (production wiring)

Helpers `cmr_q_mask_runs`, `cmr_q_mask_runs_to_terms`, `cmr_q_word_ushr_tm`,
`cmr_q_val_num_tm`, `cmr_q_strip_conj`, `cmr_q_find_app_const`,
`cmr_q_mk_in_num`, `cmr_q_nsum_clauses_num`, `cmr_q_mk_set_num`,
`cmr_q_nsum_expand`, `cmr_q_num_int_th`, and the row builder
`cmr_q_mask_runs_row atom x mask_num const_left` specialise
`CMQ_VAL_WORD_AND_MASK_RUNS`/`_SYM` to concrete disjoint runs of an arbitrary
constant mask and produce a kernel theorem
`&(val(word_and mask x)) = sum_i 2^s_i * &(val(shared_i))`.
Low/internal runs share `word_subword x (s,l)`; a run reaching the top
(`s > 0 /\ s + l = width`) reuses `word_ushr x s`; no fresh independent variable
is introduced for an existing shift/subword atom. Wired into `mask_row` inside
`cmr_q_linearise_word_ops` after the existing single-low-mask path, for both
`word_and` orientations, with run-driven split registration.

Observed in the P256 debug capture (`arm_cmul_p256_debug_console_excerpt.txt`,
from `arm_cmul_p256_debug_cmr_dbg.log`):
`QUIET_ROW[34] 1*&(val (word_and (word 18446744069414584321) sum_s31)) +
-1*&(val (word_subword sum_s31 (0,1))) +
-4294967296*&(val (word_ushr sum_s31 32)) + 0`
— the mask `0xFFFFFFFF00000001` is decomposed into the low bit and the upper
32-bit run, and the upper run reuses the existing `word_ushr sum_s31 32` atom
(coefficient `2^32 = 4294967296`).

### 2.3 Bounded certified bidirectional feedback loop

`cmr_q_feedback_pass max_rounds max_new atoms rows extra_facts` and helpers
(`cmr_q_lf_of_eq_th`, `cmr_q_lf_is_zero`, `cmr_q_int_val_eq_info`,
`cmr_q_val_eq_to_word_eq`, `cmr_q_word_eq_info`, `cmr_q_replace_word_term`,
`cmr_q_fold_atom_with_rule`, `cmr_q_word_eq_to_int_val_eq`):

- `&(val x) = &n` derives `x = word n` via `CMQ_WORD_EQ_OF_VAL`;
- `x = word n` derives the certified integer valuation equality;
- derived word rules rewrite dependent closed word subterms (e.g. `word_ushr`,
  `word_and`) and fold them to certified constants;
- every derived theorem is obtained only by kernel inference (`EQ_MP`, `MP`,
  `MK_COMB`, `TRANS`, `AP_TERM`), hypotheses (branch-local assumptions) are
  carried through and preserved;
- the loop is deterministic and bounded by `max_rounds` and `max_new`
  (wired as `cmr_q_feedback_pass 3 12 atoms rows extra_facts` in
  `cmr_close_branch_tac`; feedback-added unit-coefficient rows are propagated
  into the bound table via `cmr_prove_imps`).

### 2.4 Defect A — initial quotient-error sign assumptions

In `cmr_q_try_quotient_error`, `branch_for`/`close_rec` previously called
`cmr_q_branch_force` only when `extra_assumes <> []`; the initial sign
assumption supplied through `assumes` could therefore bypass certified
propagation. The condition is now
`if extra_assumes = [] && assumes = [] && extra_extra = [] then ... else
 cmr_q_branch_force ("cmr_q_" ^ tag) ...`, so any non-empty initial sign or
extra assumption triggers the certified propagation.

### 2.5 Defect B — `try_add` bounds passed to branch contexts

`try_add` now calls
`branch_for "neg" [r_ge; r_lt] [neg_tm] q_neg_form` and
`branch_for "pos" [r_ge; r_lt] [pos_tm] q_form`, passing the proved
quotient-error bounds into the branch contexts exactly as `try_sub` and
`try_either` do. The previous `ignore (r_ge, r_lt)` is removed (asserted
absent by the selftest source checks).

### 2.6 Quotient candidates and obligation logging

`cmr_q_quotient_candidates` is capped at 64 and adds a generic structural probe
(for a row with a coefficient equal to `2^maxbits` for its word-valued atoms,
unit-overlap atoms become candidates). No routine/modulus literal is used.
Under `TEKMERION_CMR_DEBUG=1`, `cmr_q_try_quotient_error` logs each candidate
(`TRY_CAND`), each candidate form (`QUOT_CAND`), and each individually failed
strategy obligation (`OBLIGATION_FAIL`, with the strategy tag and failure
reason). Default logging is off and does not affect proofs.

## 3. Quotient-error mathematics and decoded semantics (investigation)

- The decoded ARM rows were inspected from the actual emitted context
  (`emitted.console` in the P256 debug run; the relevant excerpt is stored in
  `arm_cmul_p256_debug_console_excerpt.txt` and the extracted debug lines in
  `arm_cmul_p256_debug_cmr_dbg.log`). The flag-setting instruction sequence in
  `.bench/s2n-bignum/arm/p256/bignum_cmul_p256.S` lines 73-77 is
  `subs xzr,xzr,xzr; extr q,h,d3,#32; adcs xzr,d3,q; lsr q,h,#32; adcs q,h,q`.
- The decoded semantics retains the complete carry relationship including
  `carry_s17`. Evidence from the stored debug excerpt
  (`arm_cmul_p256_debug_console_excerpt.txt`):
  `ASL[18] &18446744073709551616 * &(bitval carry_s17) + &(val sum_s17) =
    &(val sum_s13) + &(val (word_subword (word_join sum_s14 sum_s13) (32,64))) + &1`
  and `ROW0[14] ... + -1*&(bitval carry_s17) + 0`,
  `ROW0[15] 18446744073709551616*&(bitval carry_s17) + 1*&(val sum_s17) + ...`.
  No semantic lifting/restoration change was therefore required.
- Quotient-error bounds and individual obligations are proved by the existing
  `cmr_q_prove_all` dependency-directed premise selection (T11.142.1
  machinery); no new premise-ordering mechanism or routine-specific ordering
  was added. `try_add` now supplies the proved bounds to the branch contexts
  (Defect B), and initial sign assumptions trigger certified propagation
  (Defect A).
- The mentorship candidate coefficient groups (`H19 - H14 + c22 - c30 - c17`
  and `c23 - c31`) were examined in an earlier approximate OCaml/Zarith model
  (exploration only, not committed); they were not exact identities there and
  were **not** hardcoded. The residual-directed generic structural probe is the
  implemented candidate mechanism. Candidate relationships are not assumed;
  the capture's kernel reconstruction is the evidence.

## 4. Selftests (exact commands and result lines)

Each command was run sequentially as
`free -g && tools/cap.sh --timeout 900 4G -- bash tests/<name>.sh`, with the
output stored under `research/receipts/t11_146_1_measurements/selftest_<name>.out`
(and the matching `*_free.txt`).

| test | stored output | exact result line | cap line |
|---|---|---|---|
| `bridge_cmul_cert_selftest` | `selftest_bridge_cmul_cert.out` | `OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `cap.sh: group=3392005 rc=0 sampled_group_peak_rss_kb=252872 max_process_vmhwm_kb=228312 elapsed_s=64.689` |
| `bridge_cmul_quot_selftest` | `selftest_bridge_cmul_quot.out` | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `cap.sh: group=3400049 rc=0 sampled_group_peak_rss_kb=271336 max_process_vmhwm_kb=246360 elapsed_s=67.764` |
| `simplex_zero_skip_selftest` | `selftest_simplex_zero_skip.out` | `OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)` | `cap.sh: group=3407664 rc=0 sampled_group_peak_rss_kb=9552 max_process_vmhwm_kb=4780 elapsed_s=0.453` |
| `t11_142_1_goal_directed_selftest` | `selftest_t11_142_1_goal_directed.out` | `OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)` | `cap.sh: group=3407954 rc=0 sampled_group_peak_rss_kb=262884 max_process_vmhwm_kb=238276 elapsed_s=65.142` |
| `t11_143_1_redundant_solve_selftest` | `selftest_t11_143_1_redundant_solve.out` | `OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)` | `cap.sh: group=3414072 rc=0 sampled_group_peak_rss_kb=270372 max_process_vmhwm_kb=245552 elapsed_s=69.040` |
| `t11_145_2_compositional_word_normalisation_selftest` | `selftest_t11_145_2_compositional_word_normalisation.out` | `OK: t11_145_2_compositional_word_normalisation_selftest (#   T11_145_2_WORD_NORM_OK checks=62 failures=0)` | `cap.sh: group=3421316 rc=0 sampled_group_peak_rss_kb=268256 max_process_vmhwm_kb=242948 elapsed_s=68.610` |

All six existing selftests pass unchanged.

### New T11.146.1 test

Command:
`free -g && tools/cap.sh --timeout 900 4G -- bash tests/t11_146_1_correction_selftest.sh`

Stored output `selftest_t11_146_1_correction.out`:
- `OK: t11_146_1_correction_selftest (#   T11_146_1_CORRECTION_OK checks=60 failures=0 #   source_checks=7 kernel_checks=53)`
- `cap.sh: group=3453358 rc=0 sampled_group_peak_rss_kb=268612 max_process_vmhwm_kb=243656 elapsed_s=66.936`
- preflight: `available_gb=57 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0`.

The new test checks: zero-hypothesis lemmas and width 16/64 instances; run
parsing and row construction for generic multi-run masks at widths 16 and 64
(`(0,2),(5,3),(10,5)`; `(0,2),(5,11)`; `(0,3),(16,5),(48,8)`; `(4,60)`), both
`word_and` orientations, shared-atom reuse (`word_ushr` only for a top-reaching
run), linearisation wiring, and negative controls (zero mask, mask above width,
plain atom); `&(val x) = &n -> x = word n` both orientations and malformed
refusal; `x = word n -> &(val x) = &n` both orientations and free-rhs refusal;
the bounded bidirectional loop (valuation folds a dependent `word_ushr` atom,
derives a certified word equality, word equality derives a certified valuation,
zero-round and zero-budget boundedness, deterministic repetition), with
branch-local hypotheses preserved; and 7 source-level assertions for Defects A
and B and the production wiring (`if extra_assumes = [] && assumes = [] &&
extra_extra = []`, `branch_for "neg" [r_ge; r_lt] [neg_tm] q_neg_form`,
`branch_for "pos" [r_ge; r_lt] [pos_tm] q_form`, absence of
`ignore (r_ge, r_lt)`, presence of `cmr_q_branch_force ("cmr_q_" ^ tag)`,
`cmr_q_feedback_pass 3 12 atoms rows extra_facts`,
`cmr_q_mask_runs_row atom x m const_left`).

## 5. ARM CMUL captures (development kernel closure; no admission claim)

All captures used the permitted invocation:
`tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh --task <task> --arch arm --object <o> --query <q> --mode answer --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome --cap 4G --timeout 900 --workdir <tmp>`
sequentially, one at a time. `free -g` before each run is stored in the
matching `*_free.txt` (e.g. `arm_cmul_p256_final_free.txt`,
`arm_cmul_p384_final_free.txt`).

### 5.1 P256 final

Stored output: `arm_cmul_p256_final_capture.out`. Exact status lines:

```
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=1097b6d225bf987d0634bcfabbda3bb26a6715f6de99783eddc258feca2a8931
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3472850 rc=0 sampled_group_peak_rss_kb=309104 max_process_vmhwm_kb=309124 elapsed_s=141.007
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"1097b6d225bf987d0634bcfabbda3bb26a6715f6de99783eddc258feca2a8931","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=3467921 rc=20 sampled_group_peak_rss_kb=999048 max_process_vmhwm_kb=926528 elapsed_s=173.078
```

This is a **development kernel closure** (`===CLOSED===`, emitted subgoals 0)
from the development capture wrapper. It is **not** an admission claim: the
outcome wrapper still classifies `outcome":"Residual"`, `verified_close:false`;
admission is decided by the orchestrator and independent evaluator.

### 5.2 P256 debug run (candidate/failed-obligation logging)

Same capture invocation with `TEKMERION_CMR_DEBUG=1`; stored outputs
`arm_cmul_p256_debug_capture.out` and extracted debug lines
`arm_cmul_p256_debug_cmr_dbg.log` (355 lines, 39,274 bytes):

```
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3527526 rc=0 sampled_group_peak_rss_kb=308296 max_process_vmhwm_kb=308296 elapsed_s=176.438
CAPTURE_OUTCOME={"outcome":"Residual","problem":"fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b","attempt":"1097b6d225bf987d0634bcfabbda3bb26a6715f6de99783eddc258feca2a8931","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=3523707 rc=20 sampled_group_peak_rss_kb=944888 max_process_vmhwm_kb=927636 elapsed_s=208.803
```

Debug log contents (counts from `grep -c` on the stored file): 80 `QUOT_CAND`
lines, 12 `TRY_CAND` lines, 47 `OBLIGATION_FAIL` lines (all 47 reasons
`CMR_CERT_NOMATCH: no explicit linear certificate for cmr_q_*_r_ge/r_lt`
with `197 assumptions`), and 2 `QUIET_RESIDUAL` lines.

### 5.3 Residual reduction (from the stored debug log)

- Baseline (quoted from
  `research/receipts/t11_145_2_measurements/arm_cmul_p256_final_capture.out`,
  line 25): `Failure("CMR_REAL: cannot force residual quotient atoms
  count=11 ... rows=37")`, with bad atoms including
  `&(val (word_and (word 18446744069414584321) sum_s31))`.
- First `QUIET_RESIDUAL` in `arm_cmul_p256_debug_cmr_dbg.log`: 11 residual
  atoms (counted as 11 `*&(` occurrences on the stored line), with the
  `word_and` atom already decomposed into `word_subword`/`word_ushr` atoms
  (`QUIET_ROW[34]` above).
- Second `QUIET_RESIDUAL` on the same stored log:
  `115792089210356248762697446949407573530086143415290314195533631308867097853951*&(val mulhi_s6) + 0`
  (1 atom, with the stored leading coefficient), and the capture closes with
  `===CLOSED===`, `EMITTED_SUBGOALS=0`.

### 5.4 P384 regression capture

Stored output: `arm_cmul_p384_final_capture.out`:

```
CAPTURE_PROBLEM_ID=157deaa35c3c5e082a0829b393a9a081b960464cd1c0231d677478da37b54f3a
CAPTURE_ATTEMPT_ID=125ce11c432691a7b4d6e74ec02a4086a1b0c5b9bd6eca12cadebf9f14922d37
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3510304 rc=0 sampled_group_peak_rss_kb=301816 max_process_vmhwm_kb=301816 elapsed_s=64.885
CAPTURE_OUTCOME={"outcome":"Residual","problem":"157deaa35c3c5e082a0829b393a9a081b960464cd1c0231d677478da37b54f3a","attempt":"125ce11c432691a7b4d6e74ec02a4086a1b0c5b9bd6eca12cadebf9f14922d37","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=3505230 rc=20 sampled_group_peak_rss_kb=1001784 max_process_vmhwm_kb=925288 elapsed_s=97.440
```

P384 remains a development kernel closure with 0 subgoals (no regression).

## 6. Honest remaining obstructions

- **No admission claim.** Both P256 and P384 captures are development kernel
  closures (`===CLOSED===`, `EMITTED_SUBGOALS=0`). The capture outcome record
  still reports `outcome":"Residual"` and `verified_close:false`; admission is
  outside this subagent's authority and is handled by the orchestrator and the
  independent evaluator.
- **Quotient-error branch obligations still fail individually.** In the debug
  P256 run, 12 `TRY_CAND` candidates produced 47 `OBLIGATION_FAIL` entries, all
  `CMR_CERT_NOMATCH: no explicit linear certificate for cmr_q_*_r_ge/r_lt` with
  197 assumptions. Closure was reached through the other certified paths (the
  quiet residual reduction to `p * &(val mulhi_s6)` and the exact branch /
  propagation), not by a successful quotient-error branch. Improving the
  explicit linear certificate availability for those branch obligations remains
  future work.
- **Mentorship candidate coefficient groups were not exact identities** in the
  exploratory model and are not hardcoded; no residual-directed identity was
  assumed. The implemented candidate probe is structural and generic.
- **Carry-order mechanism:** no new ordering or semantic-lifting mechanism was
  required for `carry_s17`; the decoded semantics already contains the complete
  carry relation (`ASL[18]`, `ROW0[14]`, `ROW0[15]`), and bounds are discharged
  by the existing `cmr_q_prove_all` dependency-directed premise selection.
- **Python-free boundary** (AGENTS.md §11): see the disclosure in §1; no Python
  was used for any work in this task.

## 7. Measurement inventory

`research/receipts/t11_146_1_measurements/SHA256SUMS.txt` lists every stored
measurement file with its SHA-256 digest. All files are smaller than
8,388,608 bytes (largest: `arm_cmul_p256_debug_cmr_dbg.log`, 39,274 bytes).
