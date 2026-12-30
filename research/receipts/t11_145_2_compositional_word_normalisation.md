# T11.145.2 — compositional word normalisation (development receipt)

Date: 2026-12-30
Repository: `/mnt/1tb_kingston/Tekmerion`
Branch: `staging` at HEAD `81d9c7b42f96a466d715b0e88425e3edb2e2e658` (no commit, no push;
the orchestrator owns git).

All numbers below come from the command outputs stored under
`research/receipts/t11_145_2_measurements/` and their SHA-256 digests in
`research/receipts/t11_145_2_measurements/SHA256SUMS.txt`.  No hand-typed
measurement is asserted without a stored output.

## 1. Files changed and scope

Only these files were written:

- `tools/bridge_cmul.ml` — modified (`git diff --stat`:
  `1 file changed, 356 insertions(+), 1 deletion(-)`).
  sha256 `4e709386a7c18fe2037a56dd1ee1f961abbdab06838d11b4599a9ca698e4b0e3`.
- `tests/t11_145_2_compositional_word_normalisation_selftest.sh` — new.
  sha256 `7a09ebd942e05551cd8ea2f9b4750603e5b0d1e72d2c4e204a98efaeb1969966`.
- `tests/t11_145_2_compositional_word_normalisation_selftest_driver.ml` — new.
  sha256 `2c2e1b10dbc1fe4ec46c58fad93f08b9269fbd0f854c4fdc8d712f68b00f1b3c`.
- `research/receipts/t11_145_2_compositional_word_normalisation.md` — this receipt.
- `research/receipts/t11_145_2_measurements/**` — stored outputs listed in §7.

No edits were made to `tools/bridge_fwd_mont.ml` or `tools/bridge.ml`
(`git diff -- tools/bridge_fwd_mont.ml tools/bridge.ml | wc -l` = `0`).
No edits were made to `src/**`, `TODO.md`, `README.md`, `CHANGELOG`, other
bridges, or coverage/ledger/answer/observation/evidence files.  The two
pre-existing untracked files (`Tekmerion 898 proof compiler roadmap.md`,
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
left untouched.  No refreeze, no official evaluator, no sealed/reserve target
was touched.  Every heavy command was run sequentially through `tools/cap.sh`
(outer preflight/cap lines recorded in the measurement outputs).

**Python disclosure (AGENTS.md §11).**  Two accidental no-op Python
invocations occurred, neither used for any computation, edit, build, test or
measurement, and neither wrote or edited a `.py` file:
(1) the pre-compaction exploration left an empty-stdin `python3 - <<'PY'`
invocation (no Python code executed);
(2) in this session a command ended with the accidental no-op
`python3 -c 'pass' 2>/dev/null; true` whose output was discarded and not used.
All actual code changes, extraction, compilation, kernel checks, measurements
and analysis used OCaml/HOL Light and shell/awk only; no Python was used for
any work, and no `.py` file was edited.

## 2. General mechanisms implemented in `tools/bridge_cmul.ml`

All mechanisms are generic over word width `N`, shift `k`, operands and
modulus; no task, register, modulus or atom literal was added.

### 2.1 Proved kernel identities (zero hypotheses)

Added inside `CMR_QUOT_STANDALONE`, each proved in the HOL Light kernel from
the word library (their hygiene is also checked by the new selftest):

- `CMQ_VAL_WORD_NOT_GEN`:
  `&(val(word_not x)):int = &(2 EXP dimindex(:N)) - &1 - &(val x)`
- `CMQ_MOD_POW_SHIFT`:
  `k <= N ==> (2 EXP k * v) MOD (2 EXP N) = 2 EXP k * (v MOD 2 EXP (N - k))`
- `CMQ_VAL_SHL_SUBWORD_GEN_NUM` / `CMQ_VAL_SHL_SUBWORD_GEN`:
  `k <= dimindex(:N) ==> val(word_shl x k) =
     2 EXP k * val(word_subword x (0,dimindex(:N)-k):N word)`
  (and its integer form)
- `CMQ_VAL_SHL_USHR_RECON_NUM` / `CMQ_VAL_SHL_USHR_RECON`:
  `k <= dimindex(:N) ==> &(2 EXP k) * &(val x) =
      &(val(word_shl x k)) + &(2 EXP dimindex(:N)) *
        &(val(word_ushr x (dimindex(:N)-k)))`
- `CMQ_VAL_WORD_ADD_AND_XOR_INT`:
  `&(val x) + &(val y) = &2 * &(val(word_and x y)) + &(val(word_xor x y))`
- `CMQ_VAL_WORD_SUB_BORROW`:
  `&(val(word_sub x y)) = &(val x) - &(val y) +
      &(2 EXP dimindex(:N)) * &(bitval (~(&(val y):int <= &(val x):int)))`
- `CMQ_VAL_WORD_NEG_INT`:
  `&(val(word_neg x)) = &(2 EXP dimindex(:N)) * &(bitval(~(x = word 0))) - &(val x)`
- `CMQ_VAL_WORD_JOIN_INT`:
  `dimindex(:M) + dimindex(:N) = dimindex(:P) ==>
      &(val(word_join v w)) = &(2 EXP dimindex(:N)) * &(val v) + &(val w)`

The shift identities were proved in the exact form that HOL Light's word
library supports (`VAL_WORD_SHL`, `VAL_WORD_USHR`, `VAL_WORD_SUBWORD`,
`DIVISION_SIMP`, `EXP_ADD`, `MOD_MULT2`); no false identity was assumed.

### 2.2 Certified constant folding before residual atom collection

- `cmr_q_val_word_const_conv` reduces `val(word n)` for closed `n` at the
  word's width using the library `VAL_WORD` and `DIMINDEX_CONV` /
  `NUM_REDUCE_CONV` (self-contained; does not rely on bridge-only helpers, so
  the standalone selftests compile against the same block).
- `cmr_q_norm_conv` now applies `NUM_REDUCE_CONV` and
  `cmr_q_val_word_const_conv` on closed `num` subterms.
- `cmr_q_word_const_fold_conv` recursively folds closed word/num/int subterms
  (bounded by `cmr_q_fold_max_nodes = 512`) using `cmr_q_norm_conv`,
  `WORD_REDUCE_CONV`, `cmr_q_val_word_const_conv` and a final
  `cmr_q_norm_conv`; every step is a kernel equality.
- `BRIDGE_CMUL_TAC` applies
  `RULE_ASSUM_TAC (CONV_RULE cmr_q_word_const_fold_conv)` after
  `cmr_split_conditions_tac` and before `cmr_close_branch_tac`, i.e. before
  residual atom collection in the close.  This eliminated the three
  identically-zero word atoms in the ARM P384 capture.

### 2.3 Compositional linearisation pass

Extended the existing `cmr_q_linearise_word_ops` (no new solver):

- Walks reachable word subterms of the collected atoms and of word equalities
  (`walk_term` checks word type first, then recursively visits arguments).
- Adds complement, `word_shl` subword/reconstruction, `word_ushr`
  reconstruction (`j = N - k`), XOR/AND, subtraction-with-borrow, negation,
  join and mixed-width subword (`WORD_SUBWORD_AS_USHR`) rows from the proved
  identities.
- Complement rows are added before the other new rows so that, after the
  final reversal, shift rows precede the complement row in the elimination
  basis.
- Exact unary bitval-mask rows (the existing `word_neg`/`word_not` of
  `word(bitval b)` composition family) remain canonical: the general
  complement/negation rows are skipped for an atom already handled by
  `cmr_q_unary_bitval_thm`, preserving existing selftest semantics.
- `word_ushr` terms now also instantiate the reconstruction identity with
  `j = N - k`, so shift/reconstruction applies directly to residual shift
  expressions independently of a contextual word equality.

### 2.4 Using the quiet-pass progress for exact quotient closes

In `cmr_q_try_quotient_error`, the pre-existing `cmr_q_quiet_pass` was already
forcing the residual binary atoms (on ARM P384 it forced `carry_s48 = 1`,
`carry_s22 = 0`, ...), but when its quotient-error candidate list failed the
progress was discarded and `solve_residual` restarted from the unforced rows.
Added a general exact-quotient close immediately after the quiet pass:

```
let residual = cmr_q_residual_form target_form free_atoms rows in
let q_form = cmr_quotient pnum residual in
Some(finish_branch "exact" extra_facts rows tbl q_form)
```

If the quiet-pass rows already reduce the target to an exact nonnegative
multiple of the modulus, this closes directly with the existing
`finish_branch` proof construction; otherwise behaviour falls through to the
existing quotient-error branches.  No task-specific atoms are named.

### 2.5 Diff summary

`git diff --stat`:

```
 tools/bridge_cmul.ml | 357 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++++-
 1 file changed, 356 insertions(+), 1 deletion(-)
```

The pre-existing `cmr_try_force_atom` attempt list is unchanged from HEAD
(the earlier exploratory `(48,16)` addition was reverted).

## 3. ARM captures

The capture invocation for both targets (sequential, one at a time, 4G outer
cap, 4G/900 s inner cap, same permitted development driver as T11.144.1):

```sh
free -g
tools/cap.sh --timeout 1100 4G -- tools/capture_emitted.sh \
  --task <task> --arch arm \
  --object /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/<p>/<obj>.o \
  --query /mnt/1tb_kingston/Tekmerion/.bench/t11_144_1/queries/<task>.txt \
  --mode answer --emit-bin /mnt/1tb_kingston/Tekmerion/target/release/emit \
  --outcome-bin /mnt/1tb_kingston/Tekmerion/target/release/capture_outcome \
  --cap 4G --timeout 900 --workdir <workdir>
```

Baseline (from `research/receipts/t11_144_1_arm_development_baselines.md`,
sha256 in `SHA256SUMS.txt`):

| target | baseline status | baseline failure |
|---|---|---|
| `arm.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` | `TacticFailed` | `CMR_REAL: cannot force residual quotient atoms count=6 ... rows=43` |
| `arm.bignum_cmul_p256.BIGNUM_CMUL_P256_CORRECT` | `TacticFailed` | `CMR_REAL: cannot force residual quotient atoms count=16 ... rows=29` |

### 3.1 ARM P384 — development kernel closure

Final capture output:
`research/receipts/t11_145_2_measurements/arm_cmul_p384_final_capture.out`
(sha256 `32ecbf0a76e220ee8e93e60e45e64cfc58008f2bcdf77b704505daa9cf644ba5`).

Key lines:

```
cap.sh: preflight memory available_gb=34 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
emitted tactic: /tmp/t11_145_2_captures/p384_final3/emitted.tactic bytes=673492 sha256=a6a2570b8b9068e83bb33881559bee245990f82b9dac5a34c15811cdd7305927
CAPTURE_PROBLEM_ID=157deaa35c3c5e082a0829b393a9a081b960464cd1c0231d677478da37b54f3a
CAPTURE_ATTEMPT_ID=68bf2796e49f812d4e67c75e6439b1964c0f87b91adbeddf79872d74c46da32a
===CLOSED===
cap.sh: group=2228850 rc=0 sampled_group_peak_rss_kb=308096 max_process_vmhwm_kb=308096 elapsed_s=64.227
CAPTURE_OUTCOME={"outcome":"Residual",...,"subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=2224584 rc=20 sampled_group_peak_rss_kb=705444 max_process_vmhwm_kb=688080 elapsed_s=88.481
```

Interpretation: the emitted tactic was accepted by the kernel and left **0
subgoals** (`===CLOSED===`), a development kernel closure for a previously
unsupported target.  `capture_outcome` classifies an unadjudicated empty-goal
print as `Residual` / `verified_close=false` (per `src/bin/capture_outcome.rs`
entitlement rules); **no admission is claimed** and the orchestrator handles
admission/bindings.

Residual simplification along the way (all stored):
- baseline: 6 residual atoms, `rows=43`;
- after certified constant folding + compositional rows, before the exact
  quiet-pass close: 2 residual atoms (`carry_s48`, `carry_s22`), `rows=31`
  (`arm_cmul_p384_intermediate_before_exact_quotient.out`, sha256
  `ff85ff37a0d12bf45ce0312a512658878f39417612b89a93644d48bde13b1bbc`);
- after the exact-quotient close: kernel `===CLOSED===`, 0 subgoals.

The intermediate capture also recorded `cap.sh: group=1892980 rc=21
sampled_group_peak_rss_kb=719832 max_process_vmhwm_kb=683544 elapsed_s=92.682`.

### 3.2 ARM P256 — still open, residual reduced

Final capture output:
`research/receipts/t11_145_2_measurements/arm_cmul_p256_final_capture.out`
(sha256 `5a11042e775b3ea2b2b46a4b5721ec1905278b2235f3b8322a9a5549f35f32b3`).

Key lines:

```
cap.sh: preflight memory available_gb=34 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
emitted tactic: /tmp/t11_145_2_captures/p256_final/emitted.tactic bytes=673467 sha256=8ca0d04c6dacc9742fff19b83cae504a8b092458de7bc83082c9b026f790d2c4
CAPTURE_PROBLEM_ID=fdf01957dbf3a9a63d141a425254de1d046accee7d3068e34b702caed58f285b
CAPTURE_ATTEMPT_ID=0bd59c912ae7a37c64a1e917043828e5297a78e1c8a553000c976a1a0243397c
===TACTIC EXCEPTION===
Failure("CMR_REAL: cannot force residual quotient atoms count=11 ... rows=37")
CAPTURE_OUTCOME={"outcome":"TacticFailed",...}
EMITTED_SUBGOALS=unknown reason=the emitted tactic raised (TacticFailed)
cap.sh: group=2258106 rc=21 sampled_group_peak_rss_kb=708584 max_process_vmhwm_kb=694556 elapsed_s=74.088
```

Residual simplification:
- baseline: 16 residual atoms, `rows=29`;
- intermediate after the exact-quotient + word-constant folding changes:
  13 residual atoms (`arm_cmul_p256_intermediate_13_atoms.out`, sha256
  `b1522cd1980730451f4c3293930e3a7526095d83ded51e824a62325c40f0df5f`,
  cap line `group=2034711 rc=21 peak=740360 vmhwm=685296 elapsed_s=66.645`);
- final: still `TacticFailed`, **11 residual atoms**, `rows=37`.

Remaining P256 bad atoms (verbatim from the final log):
`&(bitval carry_s39)`, `&(val(word_and (word 18446744069414584321) sum_s31))`,
`&(bitval carry_s31)`, `&(bitval carry_s30)`,
`&(val(word_ushr sum_s19 32))`, `&(bitval carry_s23)`,
`&(bitval carry_s22)`, `&(bitval carry_s19)`,
`&(val(word_ushr sum_s14 32))`, `&(bitval carry_s17)`,
`&(val(word_ushr sum_s31 32))`; free `a_0..a_3`.

## 4. Selftests (final tree, capped, sequential)

Each command was run as
`free -g && tools/cap.sh --timeout 900 4G -- bash tests/<selftest>.sh`.
Stored outputs are in `research/receipts/t11_145_2_measurements/selftest_*.out`.

| selftest | exact result line | cap line |
|---|---|---|
| `bridge_cmul_cert_selftest.sh` | `OK: bridge_cmul_cert_selftest (#   #   BRIDGE_CMUL_CERT_OK checks=79 failures=0)` | `group=2302089 rc=0 sampled_group_peak_rss_kb=247332 max_process_vmhwm_kb=222472 elapsed_s=65.105` |
| `bridge_cmul_quot_selftest.sh` | `OK: bridge_cmul_quot_selftest (#   BRIDGE_CMUL_QUOT_OK checks=170 failures=0)` | `group=2243442 rc=0 sampled_group_peak_rss_kb=266536 max_process_vmhwm_kb=241708 elapsed_s=66.350` |
| `simplex_zero_skip_selftest.sh` | `OK: simplex_zero_skip_selftest (#   SIMPLEX_ZERO_SKIP_OK checks=384 failures=0)` | `group=2314250 rc=0 sampled_group_peak_rss_kb=9604 max_process_vmhwm_kb=4844 elapsed_s=0.442` |
| `t11_142_1_goal_directed_selftest.sh` | `OK: t11_142_1_goal_directed_selftest (#   T11_142_1_GOALDIR_OK checks=27 failures=0)` | `group=2314448 rc=0 sampled_group_peak_rss_kb=261756 max_process_vmhwm_kb=236948 elapsed_s=64.416` |
| `t11_143_1_redundant_solve_selftest.sh` | `OK: t11_143_1_redundant_solve_selftest (#     #   T11_143_1_REDUNDANT_SOLVE_OK checks=71 failures=0)` | `group=2328260 rc=0 sampled_group_peak_rss_kb=270380 max_process_vmhwm_kb=245648 elapsed_s=69.276` |
| new `t11_145_2_compositional_word_normalisation_selftest.sh` | `OK: t11_145_2_compositional_word_normalisation_selftest (#   T11_145_2_WORD_NORM_OK checks=62 failures=0)` | `group=2291625 rc=0 sampled_group_peak_rss_kb=265036 max_process_vmhwm_kb=240180 elapsed_s=66.076` |

The new selftest (62 checks, 0 failures) covers:
- all new proved lemmas have zero hypotheses and bounded stamp counts;
- satisfiable instantiations at widths 16 and 64 with `k ∈ {0,1,N/2,N-1,N}`;
- certified folding of degenerate zero `word_and`, nested zero `word_xor`/
  `word_and`, closed `word_subword` of `word 0`, closed `word_not(word 0)`,
  closed `word_shl(word 1,3)`, closed integer arithmetic, and a free
  expression left unchanged;
- exact linearisation rows for complement, negation borrow, XOR/AND,
  subtraction borrow, shift/subword and reconstruction rows at all boundary
  shifts, direct `word_ushr` split rows, and mixed-width joins;
- negative controls: a shift past the word width and a closed XOR atom add
  no rows or bounds.

## 5. Honest remaining obstructions

- **P256 is not closed.** The final kernel still raises
  `CMR_REAL: cannot force residual quotient atoms count=11`.  The quiet pass
  inside `cmr_q_try_quotient_error` forces only some small-domain atoms for
  P256 (5 in the pre-`solve_residual` instrumentation); 11 atoms remain,
  including conditional carry bits and three `word_ushr ... 32` word values
  plus the constant-mask `word_and (word 18446744069414584321) sum_s31` atom.
  For an unconditional quotient close these must be forced or related to the
  free digits; the current generic row set and linear/interval forcing do not
  do so.  No target-specific rule was added.
- **P384 closed only as a development kernel closure.** The capture driver
  has no sanctioned statement/artifact binding for this unsupported task, so
  `capture_outcome` reports `Residual` / `verified_close=false` with
  `subgoals=0`; it is not a `CheckedVerdict` and no admission or coverage
  change is claimed here.
- The exact-quotient close uses the pre-existing `cmr_q_quiet_pass` progress;
  it does not itself improve the forcing heuristics when the quiet pass
  cannot reduce the residual to a nonnegative multiple of the modulus.
- Note on an earlier experimental attempt: adding `(48,16)` to
  `cmr_try_force_atom` did not close P384 and was reverted; the shipped diff
  does not include it.

## 6. Commands and cap discipline

Every heavy command was run one at a time after `free -g` and through
`tools/cap.sh` with an explicit cap/timeout; the exact preflight and
`cap.sh: group=...` lines are in the stored measurement logs.  No cap fired
on any command (`rc=0` for selftests and kernel capture process; capture
driver exit codes are the typed outcome codes: `20` for unadjudicated
zero-goal `Residual`, `21` for `TacticFailed`).  No two heavy operations were
run concurrently.

## 7. Measurement files (all < 8,388,608 bytes)

`research/receipts/t11_145_2_measurements/SHA256SUMS.txt` is the authoritative
digest list.  Largest file: `arm_cmul_p256_intermediate_13_atoms.out` — 4841
bytes.  Files:

- `arm_cmul_p384_final_capture.out` (2423 bytes)
- `arm_cmul_p256_final_capture.out` (4634 bytes)
- `arm_cmul_p384_intermediate_before_exact_quotient.out` (3001 bytes)
- `arm_cmul_p256_intermediate_13_atoms.out` (4841 bytes)
- `selftest_bridge_cmul_cert.out` (324 bytes)
- `selftest_bridge_cmul_quot.out` (321 bytes)
- `selftest_simplex_zero_skip.out` (318 bytes)
- `selftest_t11_142_1_goal_directed.out` (328 bytes)
- `selftest_t11_143_1_redundant_solve.out` (344 bytes)
- `selftest_t11_145_2_word_normalisation.out` (349 bytes)
- `SHA256SUMS.txt`

No measurement file exceeds the 8 MiB limit.
