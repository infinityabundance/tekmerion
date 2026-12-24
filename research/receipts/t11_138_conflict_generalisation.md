# T11.138.T2 — conflict generalisation, cross-residue inference and non-binary affine elimination

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `c5ad0d1b` (working tree edits only; **nothing committed or pushed**).
- **Date:** 2026-12-24.
- **Scope:** `tools/bridge_fwd_mont.ml` (production OCaml bridge),
  `src/tools/branch_explain.rs` + `src/bin/branch_elim.rs` (`--mode conflict`
  offline mirror), `tests/bridge_fwd_cert_selftest_driver.ml`,
  `tests/t11_138_conflict_generalisation.rs`, fixture
  `tests/fixtures/t11_138/tomont_refusal_dump.txt`, `TODO.md`, `README.md`,
  `CHANGELOG.md`, `research/todo-index.{json,md}`, this receipt and
  `research/receipts/t11_138_conflict_measurements/`.
- No dependency was added. No protected/sealed path was read, named or spent.
  The live development run used the development copies under
  `.bench/t11_138_exp/` and the public development corpus.
- **Process note (reported, not hidden):** an early read-only exploratory
  shell command included `python3 -V` (a version probe only; it printed
  `Python 3.14.10`). No Python script, harness, test, hook or project code
  was executed or created, and no `.py` file was edited; the probe is
  nevertheless a breach of the standing no-Python-invocation rule and is
  recorded verbatim here. After that probe all arithmetic analysis used
  native Rust/OCaml/HOL and small read-only Node/BigInt shell one-liners.
- **Process note (test infrastructure):** the existing selftest check
  `reclaim: helper triggers on >32 MiB transient growth` depends on OCaml's
  `Gc.quick_stat` being refreshed during the probe allocation. The added
  functions changed the heap schedule so the large array was allocated in the
  major heap without a collection. The driver now forces one major collection
  while the holder keeps the array live before reading `big_quick`; the
  threshold and helper assertions are unchanged.

## 1. Refusal dump fixture and enumeration

The latest T11.138 development `tomont_p384` refusal dump was copied byte-for-byte:

- `tests/fixtures/t11_138/tomont_refusal_dump.txt` (57,826 B, sha256
  `768517c9f788496c576b6aa99bade28af747817f1c9fd85a1ed2d5c665ab4ef1`)
  is byte-identical to
  `research/receipts/t11_138_paired_measurements/tomont_p384_refusal_dump.txt`
  and to the sha256 recorded in `paired_tomont_refusal_dump.json`.

Header: `n_atoms=297 n_rows=315 n_bounds=594 bad=8 split=6 forced=45 tag=split_refuse`.

Immediate bad atoms (8 = 6 binary 0/1 + 2 non-binary) and coefficient
residues modulo the candidate modulus
`39402006196394479212279040100143613805079739270465446667948293404245721771496870329047266088258938001861606973112319`:

```text
99  &(bitval carry_s78)  residue=9173994459688311974104140180124309798009969514739640412788049932656749482125881974783865655514570063609856  bounds=0..1
92  &(bitval carry_s67)  residue=27521983385472897031069797260377567796768449544325501667987867546546857069779495622225428569791672916901888  bounds=0..1
98  &(bitval carry_s77)  residue=18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049  bounds=0..1
90  &(bitval carry_s65)  residue=18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049  bounds=0..1
72  &(bitval carry_s35)  residue=39402006196394479208007066028301793640289695858207222278738059177175184589549665757227032076990453718995273519202302  bounds=0..1
71  &(bitval carry_s34)  residue=18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049  bounds=0..1
117 &(val a_3)                                   residue=18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049  bounds=0..18446744073709551615
259 &(val (word_sub (word 0) sum_s81))           residue=18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049  bounds=1..18446744073709551615
```

Same-residue binary groups have sizes **1, 1, 3, 1**:
`{99}`, `{92}`, `{98, 90, 71}`, `{72}`. The group-3 residue also contains the
two non-binary leftovers `117` (`&(val a_3)`, input-range bound) and `259`
(`&(val (word_sub (word 0) sum_s81))`, two's-complement word-sub bound). The
old paired rule derived 0 facts because the only multi-atom same-residue group
has survivors with sums `{0,1,2}` (no shared sum) and singletons are not
forced; the dump is therefore `bad=8, split=6` and refuses at
`fwd_split_limit=4`.

Bounds-propagation cross-residue restrictions: all 12 cross-residue unordered
pairs of the 6 binary bad atoms were tested. Only `(92, 99)` has survivors
sharing one sum: both `(0,0)` and `(1,1)` are infeasible, `(1,0)` and `(0,1)`
survive, so `92 + 99 = 1` (`carry_s67 + carry_s78 = 1`). The other 11 pairs
each forbid one assignment only, and are recorded as checkable conflict
clauses:
`71+72 (0,1)`, `71+92 (1,1)`, `71+99 (1,0)`, `72+90 (1,1)`,
`72+92 (1,1)`, `72+98 (1,0)`, `72+99 (1,0)`, `90+92 (0,1)`,
`90+99 (0,0)`, `92+98 (1,1)`, `98+99 (1,0)`. The group of three
`{71,90,98}` excludes `(0,0,0)`, `(1,0,0)`, `(1,1,0)`, `(1,1,1)` but has
survivors with different sums.

## 2. Production implementation (`tools/bridge_fwd_mont.ml`)

Added inside the extracted `FWD_CERT_STANDALONE` / `FWD_WORD_STANDALONE` blocks:

- `fwd_cert_explain forms bounds target pin` (cert block): traces the
  dependency DAG of the existing `fwd_cert_int_plan` from the contradictory
  lower/upper fact pair to its base premises, returns
  `(premises, verified)` where propositions are `(kind, atom option, index/side,
  pin value)` tuples, and minimises the premise list by single-deletion replay
  through the same exact integer plan. `verified` re-runs the exact plan with
  only the remaining premises. Premises keep row ids and atom/side identities so
  kernel hypotheses can be checked against the explanation; a pin is never
  silently dropped from the explanation.
- `fwd_cross_pair_infer_rows rows tbl residual modulus bad_atoms`: for every
  cross-residue unordered pair of certified 0/1 bad atoms (ordered widest bound
  first, capped at 16 pairs), cheaply screens all four 0/1 assignments with
  `fwd_cert_interval_narrow`; only if survivors share one sum does it build one
  kernel contradiction theorem per excluded assignment
  (`fwd_pair_refute_assignment`) and the shared-sum row
  (`fwd_pair_prove_shared_sum`). Hypothesis preserving; proportional duplicate
  rows are skipped.
- `fwd_forced_binary_infer_rows rows tbl atoms modulus`: failed-literal probing
  over every certified 0/1 atom (cap 64 facts). A cheap exact interval probe
  (`fwd_cert_probe_binary`) selects atoms with exactly one refuted value; the
  excluded value is turned into a kernel contradiction
  (`fwd_cert_interval_contradiction`) and then into the forced equality
  (`fwd_cert_force_value_from_contradiction`, binary bound theorem). Existing
  single-term rows are skipped before probing.
- `fwd_nonbinary_affine_eliminate rows tbl residual modulus`: for at most 3
  non-binary mod-p bad residual atoms and at most 4 unit-coefficient rows per
  atom, searches bounded integer affine substitutions and accepts one only when
  it strictly reduces the total mod-p bad atom count without increasing the
  non-binary bad atom count. The new residual differs from the old by an exact
  integer combination of existing rows, preserving target/row equivalence; no
  atom names or literals are inspected. Bound/affine candidates are reported
  via the Rust mirror and the production path uses only the unit-coefficient
  affine rows (e.g. input-range digit rows and the `word_sub (word 0) x`
  two's-complement row).
- `solve_residual` wiring: applies non-binary affine elimination to the
  post-unit-elimination residual (identity is row equivalence), and before any
  split runs `fwd_pair_infer_rows` + `fwd_cross_pair_infer_rows` +
  `fwd_forced_binary_infer_rows`, deduplicates proportional rows, adds all
  derived equality rows and re-solves. `fwd_split_limit = 4` is unchanged and
  remains fail-closed. Every derived row keeps only the hypotheses of the
  rows/bounds it used (branch-local assumptions are never promoted to
  unconditional).

## 3. Offline Rust mirror (`branch_elim --mode conflict`)

Added `EliminationMode::ConflictGeneralisation` (`--mode conflict|conflict_generalisation|generalised`)
with the same generic steps:

1. exact BigInt/rational one-sided interval propagation with premise provenance
   (`propagate_explained`), returning the union of premises actually used by the
   contradictory bounds, then single-deletion minimisation with independent
   re-verification (`minimize_conflict`);
2. same-residue multi-atom groups plus all cross-residue pairs of binary bad
   atoms; every excluded case carries its explanation;
3. failed-literal probing over all certified 0/1 atoms with per-excluded-value
   explanation;
4. non-binary bound/affine candidate enumeration and identity-verified residual
   elimination (accepted only when total bad count drops without increasing
   non-binary bad count);
5. exact modular closure over the extended row set with certificate
   verification.

Verbatim wrapper and selected results:

```text
cap.sh: preflight memory available_gb=81 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=415572 rc=0 sampled_group_peak_rss_kb=7788 max_process_vmhwm_kb=7792 elapsed_s=46.972
```

From `paired_tomont_refusal_dump.json`:

```text
mode=conflict_generalisation
facts_derived=12  (1 cross-residue shared-sum + 11 forced-binary)
rows_before=315 rows_added=12 rows_after=327
groups_total=13 groups_checked=13 (same_residue_groups_tested=1, cross_residue_pairs_tested=12)
conflict_clauses=17 (all independently_verified=true)
nonbinary residual_elimination: accepted=true, row_ids=[98], bad_counts 8->6 (nonbinary 2->2), identity_verified=true
modular_closure_direct: closed=true, status=closed_by_exact_modular_row_combination, multiplier_count=18
criterion: explanations_verified=true, affine_identity_verified=true, modular_closure_closed=true, certificate_verification_all_ok=true, met=true
```

Derived forced-binary facts: atoms `13, 32, 50, 73, 76, 77, 85, 105, 194, 245, 293` all forced to `0`;
in particular the previously missing `245 = &(val (word_and (word 4294967295) sum_s37)) = 0`.
The cross-residue fact is `92 + 99 = 1` (`carry_s67 + carry_s78 = 1`).
Explanation traces for every excluded case are in
`research/receipts/t11_138_conflict_measurements/explanation_traces.txt`
(rows, bound sides, pins, premise count, `minimal_by_single_deletion=true`,
`independently_verified=true`); the shared fact's excluded cases are `(0,0)`
with rows `72,78` and `(1,1)` with rows `78,79,80,81,140,146,152,193`.
The modular certificate and every fact row were independently reconstructed and
recomputed in `tests/t11_138_conflict_generalisation.rs`; the remainder is zero
modulo the candidate modulus (all coefficients and the constant divisible).

### 3.1 Rust tests (verbatim)

```text
tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline \
  --test t11_138_conflict_generalisation --test t11_138_paired_carry_inference \
  --test t11_134_14_branch_elim --test t11_134_14_branch_explain
```

Result (`rust_tests.out`):

```text
running 6 tests  (t11_134_14_branch_elim)              test result: ok. 6 passed; 0 failed
running 6 tests  (t11_134_14_branch_explain)           test result: ok. 6 passed; 0 failed
running 4 tests  (t11_138_conflict_generalisation)     test result: ok. 4 passed; 0 failed
running 4 tests  (t11_138_paired_carry_inference)      test result: ok. 4 passed; 0 failed
```

The conflict tests are:
`t11_138_t2_refusal_dump_derives_cross_residue_and_forced_facts_and_closes`,
`t11_138_t2_conflict_inference_is_behavioural_with_arbitrary_names`,
`t11_138_t2_conflict_inference_has_no_name_or_literal_special_cases`,
`t11_138_t2_conflict_inference_is_deterministic`.
The earlier two root-dump paired tests remain green (6 pair facts on the new
root dump, 2 forced-zero facts on the old root dump).

## 4. OCaml kernel selftest

```text
tools/cap.sh --timeout 900 8G -- bash tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=81 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=418 failures=0)
cap.sh: group=144622 rc=0 sampled_group_peak_rss_kb=350048 max_process_vmhwm_kb=316172 elapsed_s=71.880
```

New selftest checks (all passing): explanation returned/verified, includes the
used row/pin/lower bound and excludes the unused upper bound, feasible pin
returns none; cross-residue shared-sum row with conclusion/hypotheses/stamps;
failed-literal forced-binary row with conclusion `t=0`; non-binary affine
elimination dropping the mod-p bad coefficient. The earlier pair/singleton
kernel checks remain green.

## 5. Live validation (unchanged specifications/caps, one run at a time)

### 5.1 Private witness `dev_real_p384` — kernel-checked

`free -g` before (`dev_free_before.txt`): 81 GiB available.

```text
cap.sh --timeout 900 4G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload dev_real_p384 --kind dev \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm --op tomont \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --dev-object-root research/dev-corpus/tomont-real \
  --workdir .bench/t11_138_conflict/dev_real_p384_b --full-gc all --cap 2G \
  --inner-timeout 480 --outer-timeout 600 --objects 8 --top-relations 8 \
  --limb-width 6 --out .bench/t11_138_conflict/dev_real_p384_b.json
```

Verbatim output (`dev_real_p384.out`):

```text
cap.sh: preflight memory available_gb=81 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=320 out=.bench/t11_138_conflict/dev_real_p384_b.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=239476 gc_live_words=15076712 gc_heap_words=16063681 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143
tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
tomont_memory_diagnosis: verdict_checked=True run_rc=0
cap.sh: group=150678 rc=0 sampled_group_peak_rss_kb=367616 max_process_vmhwm_kb=310732 elapsed_s=200.952
```

Verdict (`dev_real_verdict.txt`):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

### 5.2 Development `tomont_p384` — advanced, then inner timeout (no verdict)

`free -g` before (`tomont_free_before.txt`): 81 GiB available.

```text
cap.sh --timeout 3000 8G -- target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest .bench/t11_138_exp/harness-manifest.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_138_conflict/tomont_p384 --full-gc off --trace --skip-decoded \
  --objects 0 --top-relations 1 --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --out .bench/t11_138_conflict/tomont_p384.json
```

Verbatim output (`tomont_p384.out`):

```text
cap.sh: preflight memory available_gb=81 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
tomont_memory_diagnosis: markers=24151 out=.bench/t11_138_conflict/tomont_p384.json
tomont_memory_diagnosis: peak_marker=bridge:propagated rss_kb=1057568 gc_live_words=75100579 gc_heap_words=85382636 unique_nodes=13265 total_nodes=25011 sharing_ratio=1.885488
tomont_memory_diagnosis: tree_counters=outer_branches=17 branch_completions=16 split_nodes=2 max_binary_atoms_per_branch=17
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap.sh: group=168563 rc=1 sampled_group_peak_rss_kb=1110288 max_process_vmhwm_kb=1060484 elapsed_s=2887.326
```

Capture (`tomont_capture_tail.txt`): the inner kernel stage hit the 2800 s
inner timeout and returned rc=124 (`cap_rss.sh ... rc=124 ... elapsed_s=2801.036`),
the adjudicator rejected the timed-out capture (`adjudicator rc=1, kernel rc=124`),
and the wrapper exited rc=1. Peak cgroup RSS was `1,142,403,072 B`
(1,115,628 KB), `memory.events.oom=0`, `oom_kill=0`.

**Status:** refusal is an **inner timeout** (`kernel rc=124`), not a mathematical
infeasibility. Relative to T11.138b's 3 outer branches / 2 completions / 0 split
nodes / max 19 binary atoms in 542.2 s, the new inference advanced the tree to
17 outer branches / 16 completions / 2 split nodes / max 17 binary atoms before
the unchanged 2800 s inner budget expired, with no kernel verdict. The
`tomont_p384` obligation remains open; this is not a coverage or kernel-verdict
claim.

## 6. Blockers and next general inference

1. The live development run now hits the 2800 s inner timeout after 17 outer
   branches / 16 completions / 2 split nodes; no fresh refusal dump from that
   later timeout state was captured (the fixture is the earlier T11.138
   `split_refuse` dump with 6 binary bad atoms). The next blocker is
   performance/branch cost rather than a missing inference on that dump.
2. On the committed refusal dump the remaining non-binary residue class is
   handled by unit-affine elimination (one row) and exact modular closure; the
   non-binary candidates `117` (input-range row) and `259` (word-sub row) show
   no strict bound tightening under single-row interval evaluation. A later
   branch where the remaining remainder is non-binary after closure would need
   a genuine inequality/cut mechanism, not an equality row.
3. **Mentorship asks recorded in `TODO.md`:** independent checkability of
   learned restrictions, exact premise dependencies, and an
   unfamiliar-obligation demonstration. The offline explanations and kernel
   contradiction plan give independent re-verification of each excluded case;
   the unfamiliar-obligation demonstration remains open.

## 7. Checks and changed files

```text
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99994 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
```

Changed/added files (working tree, uncommitted):

- `tools/bridge_fwd_mont.ml` — `fwd_cert_explain`, cross-residue pair inference,
  forced-binary probing, non-binary affine elimination, `solve_residual` wiring.
- `src/tools/branch_explain.rs`, `src/bin/branch_elim.rs` — `--mode conflict`
  offline mirror.
- `tests/bridge_fwd_cert_selftest_driver.ml` — new kernel selftests + GC probe
  determinism fix.
- `tests/t11_138_conflict_generalisation.rs`,
  `tests/fixtures/t11_138/tomont_refusal_dump.txt` — offline tests/fixture.
- `TODO.md`, `README.md`, `CHANGELOG.md`, `research/todo-index.{json,md}` — progress/docs/index.
- `research/receipts/t11_138_conflict_generalisation.md` and
  `research/receipts/t11_138_conflict_measurements/` (`dev_free_before.txt`,
  `dev_real_p384.out`, `dev_real_verdict.txt`, `explanation_traces.txt`,
  `group_analysis.txt`, `paired_tomont_refusal_dump.json`,
  `paired_tomont_refusal_dump.err`, `rust_tests.out`, `selftest.out`,
  `tomont_free_before.txt`, `tomont_p384.out`, `tomont_capture_tail.txt`; all
  far below 8 MB).
