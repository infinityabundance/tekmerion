# T11.138 — widest-first modular reduction, reduced residuals and parity classes

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `2266d96f`
  (edits left in the working tree; **nothing committed or pushed**).
- **Date:** 2026-12-24.
- **Scope:** `tools/bridge_fwd_mont.ml`, `src/tools/branch_explain.rs`
  (`--mode paired`), `tests/bridge_fwd_cert_selftest_driver.ml`,
  `tests/bridge_fwd_cert_selftest.sh`, `tests/t11_138_paired_carry_inference.rs`,
  `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}`, this
  receipt and `research/receipts/t11_138_widest_first_measurements/`.
- No dependency was added. No protected/sealed path was read, named or spent.
  No Python was invoked in any form. Every heavy command ran through
  `tools/cap.sh` / `tools/cap_cargo.sh` one at a time; `free -g` before the live
  runs showed 80 GiB available (`dev_free_before.txt`, `tomont_free_before.txt`).

## 1. Concrete reviewer fix (production, `tools/bridge_fwd_mont.ml`)

`fwd_modular_reduce rows residual modulus tbl`:

1. After collecting and deduplicating `atoms` from the working rows and residual,
   atoms are stably sorted by certified bound width, **widest first** (unbounded
   atoms are widest; ties keep the original atom order). Pivots therefore fall
   on wide atoms and the remainder concentrates on narrow (e.g. 0/1) atoms.
2. When the modular remainder is nonzero, the routine now computes the exact
   centered row multipliers, the exact combination, and returns
   `("reduced", residual - combination, multiplier_count)` after the same kernel
   replay check (`fwd_elim_combine_theorems`) used for the closed case. An empty
   multiplier list is the trivial zero replay. Every refusal path still returns
   the original residual fail-closed.
3. `solve_residual` passes `tbl_acc` and accepts both `"closed"` and `"reduced"`
   residuals (`match ... | ("closed", r', _) | ("reduced", r', _) -> r'`), so
   `bad` classification, pair inference, split planning and dumps see the
   reduced residual. `fwd_split_limit = 4` is unchanged.

## 2. Parity-aware equivalence/complement classes (Phase 3)

Production helper `fwd_parity_reduce rows tbl residual` (word block, wired into
`solve_residual` after modular reduction):

- Scans working rows with exactly two terms whose coefficients are ±1, whose
  constant is integral, and whose two atoms are both certified 0/1; normalises
  each row to `a - b = 0` (parity 0) or `a + b - 1 = 0` (parity 1).
- Runs a union-find with parity over those atoms (caps: 256 atoms / 256
  relations; conflict and overflow fail closed).
- For every canonical representative, derives each atom's relation to the
  representative by BFS/parity composition with an **explicit integer witness**
  over the source row indices, replays that witness through
  `fwd_elim_combine_theorems`, and verifies the replayed form equals
  `v - s*root - d = 0`. Hypothesis preservation is inherited from the kernel
  combiner; an unverifiable relation is skipped/substitution stays exact.
- Rewrites the residual by subtracting exact verified relation forms
  (`residual - k * relation`), an exact combination of existing rows, so
  target/row equivalence and the final certified linear solve are preserved.
- Measures classes and independent decisions offline (below). It inspects no
  atom name, target, modulus literal or routine.

Rust offline mirror (`--mode paired`):

- `paired_modular_reduce` mirrors the widest-first basis ordering (deterministic
  ties by atom id, matching the existing mirror's grouping order) and returns
  the exact `reduced` residual with an independent replay check
  (`comb mod p = residual mod p - remainder`).
- `paired_parity_reduce` mirrors the parity union-find with canonical
  representative substitution and independent exact witness recomputation via
  `combine_rows`; a witness mismatch refuses the rewrite fail-closed.
- The final closure still recomputes against the original dump residual and the
  extended row set, so every emitted multiplier certificate is verified against
  the original residual (`verify_certificate` unchanged).

### Measured dimensionality reduction on the dumps

All binary atoms in parity classes are counted from the dump rows and 0/1
bounds; `independent_binary_decisions_total = binary_atoms_total -
atoms_in_classes + classes`; residual independent decisions are the distinct
representatives among unresolved binary bad atoms.

```text
dump                     binary_atoms  classes  atoms_in_classes  independent_total  residual_bad_binary  residual_independent  reduction_residual  substituted
root_new_dump            95            6        12                89                 12                   12                    0                   0
old root_dump            92            6        18                80                 2                    2                     0                   5
tomont_refusal (branch3) 89            6        17                78                 3                    3                     0                   5
```

**Honest finding:** parity classes reduce the global binary decision space on
every dump (95→89, 92→80, 89→78), and canonical substitution rewrites 5 residual
atoms for the root/branch-3 dumps. However, on these residual supports the
number of independent residual decisions is already equal to the unresolved
binary bad-atom count (reduction 0): the existing modular quotient reduction
over odd p already collapses any parity class that has a linear witness row.
Parity canonicalisation is therefore retained as a sound, kernel-replayed
equation/`equivalence-class` step and as an explicit measurement of independent
decisions; it is **not** claimed as a capability increase beyond the existing
quotient calculus.

## 3. Offline dump verification (final binary, verbatim fields)

Fixtures: `tests/fixtures/t11_138/root_new_dump.txt` (sha256
`f53e33f00d2ef21c868087652a88526a75fb303c9c63e32000e8d1b3b7c50428`),
`tests/fixtures/t11_137_2/root_dump.txt` (sha256
`25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c`) and the
branch-3 `tests/fixtures/t11_138/tomont_refusal_dump.txt` (sha256
`768517c9f788496c576b6aa99bade28af747817f1c9fd85a1ed2d5c665ab4ef1`, byte
identical to `research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt`).

Commands (run sequentially under the cap):

```text
target/debug/branch_elim --mode paired tests/fixtures/t11_138/root_new_dump.txt
target/debug/branch_elim --mode paired tests/fixtures/t11_137_2/root_dump.txt
target/debug/branch_elim --mode paired tests/fixtures/t11_138/tomont_refusal_dump.txt
```

Verbatim selected fields (full JSON in `paired_*_dump.json`):

```text
root_new:   paired_modular_reduction.status=reduced multiplier_count=0 remainder=13
            initial_bad_atoms=12  facts_derived=6  groups=6
            grouping.ordered_candidates=12
            modular_closure_direct.status=closed_by_exact_modular_row_combination
            multiplier_count=6  certificate_verification.all_ok=true  criterion.met=true
old root:   paired_modular_reduction.status=reduced multiplier_count=0
            initial_bad_atoms=2   facts_derived=2  groups=2
            multiplier_count=2  closed=true  criterion.met=true
branch 3:   paired_modular_reduction.status=reduced multiplier_count=17 remainder=4
            initial_bad_atoms=[92 carry_s67, 99 carry_s78, 245 &(val (word_and (word 4294967295) sum_s37))]
            grouping.ordered_candidates=3  groups=2  facts_derived=2
            fact 1: group_size=2 shared_sum=1 atoms={92 carry_s67, 99 carry_s78}
                    excluded=[0,0],[1,1] survivors=[1,0],[0,1] row = s67+s78-1
            fact 2: group_size=1 shared_sum=0 atom={245 low-half sum_s37}
                    excluded=[1] survivors=[0] row = 245
            modular_closure_direct.status=closed_by_exact_modular_row_combination
            multiplier_count=19  certificate_verification.all_ok=true  criterion.met=true
```

The new test reconstructs the dump rows plus emitted fact rows with exact
`BigRat`, recomputes `residual - sum(multiplier_i * row_i)` and requires every
coefficient and constant divisible by the candidate modulus; all three pass
(`residual_minus_combination_divisible_by_modulus=true`, `remainder 0 mod p`).
The exact emitted multiplier lists are stored in the JSON receipts.

## 4. Tests (verbatim)

OCaml bridge selftest (`tests/bridge_fwd_cert_selftest.sh`, `selftest.out`):

```text
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=420 failures=0)
```

New selftest cases: `modular: widest-first pivot returns reduced residual on
narrow atom`; `modular: atom outside row span returns reduced residual`;
`parity: equivalence/complement classes canonicalise residual`. The existing
modular refusal/closed cases remain.

Rust tests (`rust_tests.out`):

```text
target/debug/deps/t11_134_14_branch_elim:             6 passed; 0 failed
target/debug/deps/t11_134_14_branch_explain:           6 passed; 0 failed
target/debug/deps/t11_138_conflict_generalisation:     4 passed; 0 failed
target/debug/deps/t11_138_paired_carry_inference:      5 passed; 0 failed
```

New paired test `t11_138_tomont_refusal_branch3_reduces_to_three_atoms_and_closes`
checks the 3-atom branch-3 reduction, both facts, closure, certificate
verification and the parity measurements above. The synthetic arbitrary-name
test now uses `2x+2y=2` (modulus candidate 2, so the row vanishes mod 2), proving
the pair fact is still derived by bounds propagation and not by modular closure.

## 5. Live validation (unchanged inputs, specs and caps; one run at a time)

### 5.1 Private witness `dev_real_p384` — kernel checked

`dev_free_before.txt`: 80 GiB available. Command (4G outer cap, 2G inner,
timeout 900):

```text
tools/cap.sh --timeout 900 4G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_138_widest/dev_real_p384_b --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_138_widest/dev_real_p384_b.json
```

Verbatim (`dev_real_p384.out`, `dev_real_verdict.txt`):

```text
cap.sh: preflight memory available_gb=80 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_138_widest/dev_real_p384_b.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=240268 gc_live_words=15076731 gc_heap_words=16026817 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=539878 rc=0 sampled_group_peak_rss_kb=359000 max_process_vmhwm_kb=313784 elapsed_s=201.771
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

Inner cgroup payload (from `capture.log`): `memory.peak_bytes=400363520`,
`memory.events.max=0`, `oom=0`, `oom_kill=0`, `rc=0`.

### 5.2 Development `tomont_p384` — advanced, inner timeout, **no verdict**

`tomont_free_before.txt`: 80 GiB available. Command (8G cap, 3000 s wrapper,
2800/2850 inner/outer, development copies under `.bench/t11_138_exp/`):

```text
tools/cap.sh --timeout 3000 8G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest .bench/t11_138_exp/harness-manifest.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_138_widest/tomont_p384 --full-gc off --trace --skip-decoded \
  --objects 0 --top-relations 1 --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --out .bench/t11_138_widest/tomont_p384.json
```

Verbatim (`tomont_p384.out`, `tomont_p384_timeout.txt`):

```text
cap.sh: preflight memory available_gb=80 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=26758 out=.bench/t11_138_widest/tomont_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=1048652 gc_live_words=73786677 gc_heap_words=83523443 unique_nodes=13265 total_nodes=25011 sharing_ratio=1.885488
tomont_memory_diagnosis: tree_counters=outer_branches=19 branch_completions=18 split_nodes=2 max_binary_atoms_per_branch=12
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: TIMEOUT after 2800s; process group 559054 signalled (TERM then KILL)
cap.sh: group=559054 rc=124 sampled_group_peak_rss_kb=1051572 max_process_vmhwm_kb=1051572 elapsed_s=2801.035 rlimit_as=disabled
cap.sh: group=557799 rc=1 sampled_group_peak_rss_kb=1100980 max_process_vmhwm_kb=1051572 elapsed_s=2897.295
cgroup memory.peak_bytes=1146482688 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0
```

Interpretation: 19 outer branches, 18 kernel-completed branches, 2 split nodes,
maximum 12 binary bad atoms per branch; the remaining branch hit the 2800 s
inner timeout (`kernel rc=124`). This is a **timeout, not mathematical
infeasibility**, and there is **no kernel verdict** and no coverage claim.
Relative to the previous conflict receipt (17 outer / 16 completions / 2 split
/ max 17 binary atoms, 2887.3 s timeout), the widest-first + reduced-residual
revision adds one outer branch and one completed branch (18 vs 16) and lowers
max binary atoms per branch from 17 to 12, while still hitting the timeout.
No refusal dump was written on this timeout (no `FWD_SPLIT_LIMIT` occurred in
the captured transcript).

## 6. Blockers and next inference

- `tomont_p384` still does not produce a verdict under the 2800 s inner timeout;
  the observed stall is in `solve_residual` (`TEK_MEM label=bridge:solve_residual:2`
  at wall 2747 s, `bad_nonempty:12`, force atom 306), not a certified
  infeasibility. The next general inference/optimisation target is the cost or
  branching of the remaining residual (max 12 binary atoms, split limit 4);
  widening caps was not attempted and no target-specific shortcut was added.
- Parity canonicalisation adds no further residual-decision reduction on these
  dumps because quotient reduction over odd p already collapses linear parity
  witnesses; any future capability gain must come from deriving parity facts
  that are not yet rows (e.g. bounds-propagated relations, which the paired rule
  already turns into rows) or reducing branching/timeout cost.
- OCaml production uses the reviewer-specified stable tie order on its atom list;
  the Rust mirror uses deterministic atom-id ties (matching its existing
  grouping order), so mirror and production may choose different valid
  canonical reduced supports on equal-width ties. Both were verified sound and
  closed on the fixtures; no divergence in acceptance/refusal was observed.

## 7. Changed/added files (working tree, uncommitted)

- `tools/bridge_fwd_mont.ml` — widest-first ordering + `reduced` status in
  `fwd_modular_reduce`; `solve_residual` uses `closed`/`reduced`; new
  `fwd_parity_reduce` wired into `solve_residual`.
- `src/tools/branch_explain.rs` — `paired_modular_reduce`,
  `paired_parity_reduce`, JSON fields, `--mode paired` wiring.
- `tests/bridge_fwd_cert_selftest_driver.ml`, `tests/bridge_fwd_cert_selftest.sh` —
  modular widest-first/reduced and parity selftests.
- `tests/t11_138_paired_carry_inference.rs` — branch-3 test and synthetic
  behavioural test update.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}`.
- `research/receipts/t11_138_widest_first_reduction.md` and
  `research/receipts/t11_138_widest_first_measurements/`.
