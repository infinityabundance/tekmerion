# T11.138 — Frozen four-routine + regression evaluation and carry-chain lemma exploration

- Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, frozen commit `0a443748` (current canonical main).
- Raw outputs: `research/receipts/t11_138_frozen_regression_measurements/`.
- Status: frozen evaluation completed and all four development routines checked; regression suites passed; carry-chain select aggregation lemma exploration is research in progress (`.bench/t11_138_explore/`, git-ignored) and NOT yet integrated into production code.

## 1. Frozen four-routine evaluation (commit `0a443748`, no engine edits)

All runs used the capped wrapper with recorded `free -g` preflight files in the same measurement directory.

| Routine | Result | Evidence |
|---|---|---|
| `dev_real_p384` | `===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT hyp=0 frees=0 axiom_mask=1,2,3`; `tree_counters=outer_branches=3 branch_completions=3 split_nodes=0 max_binary_atoms_per_branch=0` | `frozen_dev_real_p384_verdict.txt`, `frozen_dev_real_p384.out` |
| `x86_p384` (`bignum_tomont_real_x86_p384`) | `===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT hyp=0 frees=0 axiom_mask=1,2,3`; `attempts=2 final=2 outcome=checked hand_choice_count=0`; attempt 1 `X86_CONV: can't find bytes_loaded ...` then automatic switch to `X86_MK_CORE_EXEC_RULE` | `frozen_x86_capture.out`, `frozen_x86_emit.out` |
| `p521` (`bignum_tomont_real_p521`) | `===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT hyp=0 frees=0 axiom_mask=1,2,3`; `tree_counters=outer_branches=2 branch_completions=2 split_nodes=0` | `frozen_p521_verdict.txt`, `frozen_p521.out` |
| `tomont_p384` | `===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT hyp=0 frees=0 axiom_mask=1,2,3`; `tree_counters=outer_branches=191 branch_completions=128 split_nodes=0 max_binary_atoms_per_branch=0` | `frozen_tomont_p384_verdict.txt`, `frozen_tomont_p384.out` |

## 2. Frozen regression suites

- `frozen_regression_suite_a.out`: `test result: ok. 7 passed; 0 failed; ...`, `cap.sh ... rc=0 ... elapsed_s=382.923`
- `frozen_regression_suite_b.out`: `test result: ok. 5 passed; 0 failed; ...`, `cap.sh ... rc=0 ... elapsed_s=10.413`

## 3. Carry-chain select aggregation exploration (research in progress)

Exploration artefacts live under the git-ignored `.bench/t11_138_explore/` (`carry_lemmas.ml`, `carry_clean.ml`, `hol_carry.ml`, `hol_out.txt`, `rows.txt`, `score.ml`, `span.ml`, etc.). The HOL exploration reached `# PRODUCT_DONE` with `d = (1 - b) * g` (`cap.sh ... rc=0 ... elapsed_s=65.174`). No production bridge code, tests, or TODO code changes were made from this exploration in the interrupted session; integration of the weighted per-limb select-row aggregation and the `b * borrow_out = 0` binary-product step remains open.

## 4. Outstanding / blockers

- Sealed `x86.bignum_tomont_p384` spend not attempted: no preregistration/authorization (owner decision), and no protected target was probed.
- Conditional interval envelopes (`L0 + (L1-L0)b <= x`, `x <= U0 + (U1-U0)b`) and the range-relevance completion remain unimplemented.
- `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` is >8 MB and remains excluded from git.
