# T11.138 — Mission governance and controlled baseline-vs-new comparison

- **Task:** T11.138.1 / T11.138.2 / T11.138.3 / T11.138.4 (review intake
  2026-12-23: mission governance, controlled comparison `3446a71c` vs
  `aaeec970`, `carry_s48` offline asks, architecture-extension gate).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
  `main`/`staging` HEAD `aaeec970`; baseline revision `3446a71c`.
- **Date:** 2026-12-24.
- **Scope:** `AGENTS.md`, `TODO.md`, `README.md`, `CHANGELOG.md`,
  `research/todo-index.*`, this receipt and its measurements under
  `research/receipts/t11_138_measurements/`. No source, fixture, preregistration,
  protected/sealed target, evaluator or admission file was modified. No
  dependency was added. The orchestrator handles commits and pushes; this subtask
  leaves its edits in the working tree.
- **Honest process deviations (reported, not hidden):**
  1. one accidental shell probe `python3 --version` was typed while inspecting
     the environment (no Python code, script, test, fixture or measurement was
     run or relied on; no `.py` file was read or edited). This is a violation of
     `AGENTS.md` §11, exactly as the earlier self-reported deviation in
     `t11_137_2_sum_s37_and_output_write_check.md`.
  2. one `sha256sum` command named the sealed reserve3 query path
     `research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt`
     while comparing its digest with the already-public dev copy in
     `.bench/t11_137_root/` (both `d3fe55e0…`); only the digest was read, no
     sealed content was decoded, and both experiment runs used the dev copy
     under `.bench/t11_138_exp/` as `--query`/`--statement`, never the sealed
     path. No protected target was probed or spent.

## 1. Governance change (Phase 1)

`AGENTS.md` now has:

- **§12 renamed/updated** to "TODO Completion and Priority Directive
  (standing)": `TODO.md` remains the single queue and acceptance conditions
  stay binding, rigid chronological execution is abandoned, selection is by
  mathematical leverage and genuine dependencies (not "closest to closing"),
  foundational multi-session research without immediate scoreboard gain is
  permitted, one item at a time with no parallel work, and every existing
  bookkeeping rule is retained.
- **New §13 "Mission, authority and capability governance (standing)"** with
  subsections 13.1 Mission, 13.2 Development discipline, 13.3 Authority,
  13.4 Progress, 13.5 Evaluation populations and 13.6 Priority, implementing the
  reviewer's text: deterministic engine independently constructing valid proofs
  for unfamiliar machine code without human or AI-agent intervention during
  construction, ultimately the successor to s2n-bignum; the development agent
  builds mathematical intelligence into Tekmerion and never substitutes its own
  intelligence for the engine; current authoritative evaluation first; greatest
  general capability limitation; general mechanisms integrated in the
  production path; unchanged specifications/proof-access/resource budgets;
  preserve correctness/regression guarantees; agent proposes but may not
  independently certify success (validity = trusted proof checker, capability =
  independent evaluator, generalisation = unseen populations; evaluator, blind
  corpus, expected specifications and admission policies outside modification
  authority); volume/documentation/receipts/prototypes/named blockers are not
  capability evidence; research not yet improving evaluated capability is
  research in progress; prefer general advances over routine-specific solutions
  and easy wins; failed experiment is knowledge not capability; never weaken
  specifications, add routine-specific shortcuts, consult prohibited proofs,
  manipulate evaluation conditions or redefine success; the objective is an
  engine whose capabilities make the scoreboard pass naturally; three
  populations (development full access; regression read-only preserving
  898/898; blind no access, periodically refreshed with fresh routines,
  incorrect implementations and unseen combinations); priority selection by
  leverage/dependencies with acceptance conditions binding.

`TODO.md` gained **T11.138.1–.4** (governance, controlled experiment,
`carry_s48` offline asks remaining from T11.137.8, and the architecture gate
"do not extend the architecture following `e984db0` until the experiment
establishes contribution"; `e984db0` is not a valid object in this clone,
`git cat-file -t e984db0` fails, recorded verbatim). T11.137.7 progress now
records that `aaeec970` also leaves two `t11_118_20_cross_family_transfer`
preregistration tests failing (`emit.rs` sha `459646aa…` vs frozen
`957f331f…`). `TODO.md` is **98,808 bytes** (limit 100,000); generated index
updated.

Verbatim checks:

```text
$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=98808 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
$ target/debug/todo_index --root . --check
todo_index: OK
```

## 2. Controlled experiment setup (Phase 2)

Two detached git worktrees were created from the canonical repository:
`/tmp/tekmerion-baseline-3446a71c` (`3446a71c`) and
`/tmp/tekmerion-new-aaeec970` (`aaeec970`). Each has read-only `.bench`
symlinks to the shared `hol-light-stamp3`, `hol-light`, `s2n-bignum` and
`xcii34` trees. The main working tree was not altered.

Both worktrees were built with the same command under the same wrapper
(`CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1`, 16G cap, timeout 1800 s):

```text
tools/cap_cargo.sh --timeout 1800 16G -- cargo build --offline --manifest-path <wt>/Cargo.toml \
  --bin emit --bin emit_x86 --bin tomont_memory_diagnosis --bin adjudicate \
  --bin sealed_capture_binding --bin library_trust_guard --bin attempt_ledger \
  --bin script_support --bin branch_elim
```

Then the same wrapper built `--bin rss_sampler --bin mem_policy`.
Build results: baseline `rc=0`, `elapsed_s=66.330`,
`max_process_vmhwm_kb=9369484`; new `rc=0`, `elapsed_s=66.481`,
`max_process_vmhwm_kb=9259996`. Binary digests (both worktrees):

```text
baseline emit 9488e84334d84fa1f617f8a0bafd9d0cad4b297f3d6a3bd56dca14d70300217b
new      emit 963234920d881462a45773f771612e5ca8960589be83444685c0a7b5fa10d661
baseline tomont_memory_diagnosis a007cab2ccf3d069a04ff1b772612924968c4a994e941d5786c30669904c73a0
new      tomont_memory_diagnosis c82ec246b3d0b3397063509231bf5cb86c282aeb95771c1869c309ea2be6e44f
baseline adjudicate 1c5c11e1288d5367a7fbd953e3cc4b686ef3ea92bc4460dfdfeb04bbdcd86ef5
new      adjudicate e620b0eb09c975c1447891caa20f9fae477a20ea2c5aab4d7466b30492db54a9
baseline tools/bridge_fwd_mont.ml 1f07c9037c1e1ed6bc9e20e8b223ee6a38eef5babfa8fdadba4d34b45b1ba70d
new      tools/bridge_fwd_mont.ml 1e925fffd8a4a3c6432117cc6dd687e48ffc7e4881c1b000917fcdbd806686ee
```

Both versions received byte-identical inputs: the committed private dev corpus
under `research/dev-corpus/tomont-real/`; the development `tomont_p384` query
copy `.bench/t11_138_exp/query_arm.bignum_tomont_p384.txt` (sha256
`d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5`) and
development manifest `.bench/t11_138_exp/harness-manifest.json`; the same
spent-development manifest `research/receipts/t11_123_1-spent-dev-manifest.json`
(passed as a flag only). No protected target was probed and no new spend was
performed.

`free -g` before the heavy runs recorded available memory 57–73 GiB (>= 48 GiB
required for the 16G cap; the dev runs used a 4G outer / 2G inner cap and the
`tomont_p384` runs used the validated 8G cgroup reserve, `MemAvailable` far
above `cap + reserve`); the verbatim `free -g` outputs are the
`*free_before.txt` files in `research/receipts/t11_138_measurements/`. All
executions were one at a time under `cap.sh` / `cap_rss.sh` (and
`cap_cargo.sh` for builds/tests); no OOM occurred (`memory.events.oom=0`,
`oom_kill=0`). The bridge selftest script carries its own 4G inner cap (as in
the prior receipt) and ran through `cap.sh` with 4G at 67–68 GiB available.

## 3. Controlled results (identical specs, caps and budgets)

### 3.1 Private witness `dev_real_p384` (4G outer cap, inner 2G, timeout 1200 s)

Both revisions produce an actual kernel-checked verdict:

```text
baseline: cap.sh: group=3433521 rc=0 sampled_group_peak_rss_kb=332700 max_process_vmhwm_kb=286796 elapsed_s=176.107
baseline: tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
baseline: tomont_memory_diagnosis: verdict_checked=True run_rc=0
new:      cap.sh: group=3455609 rc=0 sampled_group_peak_rss_kb=352328 max_process_vmhwm_kb=306096 elapsed_s=203.841
new:      tomont_memory_diagnosis: tree_counters=outer_branches=4 branch_completions=4 split_nodes=0 max_binary_atoms_per_branch=0
new:      tomont_memory_diagnosis: verdict_checked=True run_rc=0
```

Identical verdict line (both):

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
```

| metric | baseline `3446a71c` | new `aaeec970` |
|---|---:|---:|
| kernel checked | true | true |
| `outer_branches` / `branch_completions` / `split_nodes` / `max_binary_atoms_per_branch` | 4 / 4 / 0 / 0 | 4 / 4 / 0 / 0 |
| outer elapsed | 176.107 s | 203.841 s |
| `sampled_group_peak_rss_kb` | 332,700 | 352,328 |
| `max_process_vmhwm_kb` | 286,796 | 306,096 |
| peak marker (from `.out`) | `bridge:combined rss_kb=239400 unique_nodes=42108 total_nodes=160707 sharing_ratio=3.816543` | `bridge:propagated rss_kb=238748 unique_nodes=16953 total_nodes=32574 sharing_ratio=1.92143` |

The verdict and branch counts are unchanged; the new bridge spends extra
pre-split work on the chain/select passes (the peak markers are at different
stages, so the node counts are not a same-stage comparison).

### 3.2 Development `tomont_p384` — matched 3000 s wrapper / 2800 s inner / 2850 s outer, 8G reserve

Identical command shape at both revisions, fresh workdirs, 8G cgroup reserve:

```text
baseline: cap.sh: group=3597221 rc=1 sampled_group_peak_rss_kb=4520436 max_process_vmhwm_kb=4508112 elapsed_s=2992.245
baseline: tomont_memory_diagnosis: markers=131985
baseline: tomont_memory_diagnosis: tree_counters=outer_branches=35 branch_completions=34 split_nodes=46 max_binary_atoms_per_branch=34
baseline: tomont_memory_diagnosis: verdict_checked=False run_rc=5
baseline: cap_rss.sh: ... memory.peak_bytes=4651458560 memory.peak_kb=4542440 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 ... rc=1
new:      cap.sh: group=3843391 rc=1 sampled_group_peak_rss_kb=842960 max_process_vmhwm_kb=780248 elapsed_s=140.970
new:      tomont_memory_diagnosis: markers=737
new:      tomont_memory_diagnosis: tree_counters=outer_branches=1 branch_completions=0 split_nodes=0 max_binary_atoms_per_branch=12
new:      tomont_memory_diagnosis: verdict_checked=False run_rc=5
new:      cap_rss.sh: ... memory.peak_bytes=76468224 memory.peak_kb=74676 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 ... rc=1
```

Exact refusal lines (from each capture transcript):

```text
baseline: ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split atom &(bitval carry_s48) beyond 4 split levels")
new:      ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 12 residual binary atoms (limit 4)")
```

Refusal dumps (committed under `research/receipts/t11_138_measurements/`):

```text
baseline_tomont_refusal_dump.txt: n_atoms=296 n_rows=292 n_bounds=592 bad=7 split=7 forced=81 tag=split_depth_limit
new_tomont_refusal_dump.txt:      n_atoms=297 n_rows=278 n_bounds=594 bad=12 split=12 forced=20 tag=split_refuse
```

Baseline bad atoms (7): `carry_s48`, `carry_s47`, `carry_s35`, `carry_s34`,
`val a_3`, `word_ushr(word_sub(word 0) sum_s81) 32`,
`word_subword(word_sub(word 0) sum_s81)(0,32)`.
New bad atoms (12): all binary carries `carry_s198/s168/s138/s108/s78/s48`
and `carry_s187/s157/s127/s97/s67/s37`.

| metric | baseline `3446a71c` | new `aaeec970` | change |
|---|---:|---:|---:|
| kernel verdict | none (refused) | none (refused) | — |
| refusal | split depth limit on `carry_s48` | 12 residual binary atoms (limit 4) | — |
| outer branches / completions / split nodes / max binary atoms | 35 / 34 / 46 / 34 | 1 / 0 / 0 / 12 | 34 fewer outer branches, 46 fewer split nodes, 22 fewer max bad atoms |
| outer elapsed | 2,992.245 s | 140.970 s | 21.2× faster to exact fail-closed refusal |
| sampled group peak RSS | 4,520,436 KB | 842,960 KB | 5.36× lower |
| max process VmHWM | 4,508,112 KB | 780,248 KB | 5.78× lower |
| cgroup `memory.peak_bytes` | 4,651,458,560 | 76,468,224 | 60.8× lower (cumulative sampling note) |

The identical **1200 s** matched budget was also run: baseline was killed at
the timeout (`rc=124`, `elapsed_s=1201.029`, `sampled_group_peak_rss_kb=1171832`,
`max_process_vmhwm_kb=1108756`) with partial markers only (21 entries / 20
completions / 26 split nodes / max `bad_nonempty=21`); new finished with the
same refusal and counters as above in 141.283 s. The 3000 s pair is the
complete baseline refusal measurement.

### 3.3 Unfamiliar/transfer population (`t11_118_20` 11 plan-only fixtures)

Both revisions' production `emit`/`emit_x86` binaries were run on the same 11
committed fixtures with identical arguments (`--plan-only`, absolute
query/object/theorem/dev-object-root). All **11/11 stdout outputs are
byte-identical** between baseline and new (`diff -r` exit 0, 11 `SAME` lines),
and both give:

| metric | baseline | new |
|---|---:|---:|
| fixtures | 11 | 11 |
| accepted / refused | 8 / 3 | 8 / 3 |
| `verdict_ok` | 11/11 | 11/11 |
| false accepts / false refusals | 0 / 0 | 0 / 0 |

The three refusals are the two deliberately incorrect `incorrect_nostore`
fixtures (plan-only output-write gate) and `cmul_x86_n7_bad_guard` (missing
full-reduction guard). Thus the new bridge/preflight machinery does **not**
change accept/refuse behaviour on this transfer population; it transfers no
new closure there (and no regression).

## 4. Derivability before branching and eliminated decisions

### 4.1 Root-only bridge dumps (same obligation, 8G reserve)

```text
baseline root: 177.380 s, peak 812,532 KB, sha256 25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c
  n_atoms=297 n_rows=262 n_bounds=594 bad=2 split=2 forced=42 tag=root_state
  bad = carry_s48, word_and(4294967295) sum_s37
new root:      139.958 s, peak 781,644 KB, sha256 f53e33f00d2ef21c868087652a88526a75fb303c9c63e32000e8d1b3b7c50428
  n_atoms=297 n_rows=278 n_bounds=594 bad=12 split=12 forced=20 tag=root_state
  bad = the 12 select/carry flags listed in §3.2
```

Changed files `aaeec970` vs `3446a71c`: `tools/bridge_fwd_mont.ml` +626 lines
(exact modular closure `fwd_modular_reduce`, proved select/binary-product
lemmas, carry-chain compression, select resolution, pre-split closure call),
`src/tools/conditional_select.rs` +120, `src/tools/constraint_propagation.rs`
+341, `src/tools/emit.rs` +136 (production preflight wiring).
`tests/bridge_fwd_cert_selftest.sh` reports **343 checks** baseline vs **389
checks** new, both `failures=0`.

The new bridge adds **16 pre-branch rows** at the root (262 → 278) by exact
carry-chain telescoping and exposes the 12 residual carry/select flags. The
baseline root residual has 2 bad atoms but the bridge does not have the chain
compression/modular closure/select passes, so it splits: 35 outer branches and
46 split nodes by the time it reaches depth 4. Offline joint elimination on
the baseline root dump still closes under the pinned case assumption with 3
multipliers (290 rows, basis 229), forcing `carry_s48=0` and
`rem_32(sum_s37)=0`; on the new root dump it does **not** close (322 rows,
basis 214, 13 nonzero remainders, 12 unsplit bad binary atoms). Both facts are
recorded: the new machinery removes 34 outer branches / 46 split nodes /
5.4× peak RSS and 21× elapsed, but changes the residual obstruction from a
small pinned root to the 12 genuine two-way carry/select flags.

### 4.2 Production preflight trace (new revision, baseline has none)

`TEKMERION_PROP_TRACE=1` on the same 11 fixtures (baseline emits no trace):
10 fixtures reach the preflight (the bad-guard fixture refuses earlier); the
traces derive (aggregated from `propagation_new.tsv` by `propagation_totals.txt`):

```text
traced_fixtures=10 facts=1478 derived=284 select_chains=78 select_carries_cancelled=239 original_affine=317
```

Per-fixture examples (verbatim):

```text
cmul_arm_n5_baseline: facts=125 derived=21 iterations=3 eliminated=0 original_affine=26 remaining_affine=26 select_chains=8 select_carries_cancelled=18 select_lemma=true binary_product=true
cmul_x86_n7_baseline:  facts=169 derived=38 iterations=3 eliminated=0 original_affine=36 remaining_affine=36 select_chains=10 select_carries_cancelled=26 select_lemma=true binary_product=true
tomont_arm_n7_altreg:  facts=177 derived=40 iterations=3 eliminated=0 original_affine=40 remaining_affine=40 select_chains=5 select_carries_cancelled=35 select_lemma=true binary_product=true
```

On the two real development obligations the new production preflight records:

```text
dev_real_p384: facts=390 derived=59 iterations=2 eliminated=0 original_affine=100 remaining_affine=100 select_chains=44 select_carries_cancelled=56 select_lemma=true binary_product=true forward_mont=-
tomont_p384:   facts=466 derived=96 iterations=3 eliminated=0 original_affine=108 remaining_affine=108 select_chains=25 select_carries_cancelled=83 select_lemma=true binary_product=true forward_mont=-
```

`forward_mont=-` is a measured production gap: the query modulus is the named
symbol `p_384` and `emit::production_construction_preflight` only runs
`propagate_forward_mont_obligation` when `BigInt::from_decimal(modulus)`
succeeds; the Rust unit test with the decimal literal derives 7 facts and
eliminates 4 variables (`T11_127_9_FORWARD_MONT facts=10 derived=7
iterations=3 eliminated=4`), but the live named-modulus obligations skip it.
A generic resolver already exists (`sampled_mutation::modulus_value`); wiring
it would change frozen `emit.rs` and require refreshing the frozen T11.118.20
preregistration, so it is recorded as a follow-up blocker, not implemented in
this experiment.

### 4.3 Transfer conclusion

On the 11-fixture transfer population the new machinery changes no emitted
byte, no accept/refuse verdict and no false-accept count; its preflight
derivations (1478 facts, 284 derived, 78 select chains, 239 cancelled carries)
are recorded for every modelled fixture but do not change the plan-only
verdict. The transfer claim is therefore **zero new transfer closures on this
population**; the measured beneficiary is the development `tomont_p384` tree
shape/time/memory (and the same is true for the other 10 traced fixtures only
in preflight accounting).

## 5. `carry_s48` offline tests (T11.138.3 / T11.137.8 asks)

### 5.1 (a) keep `rem_32(sum_s37)=0` and set `carry_s48=1`

Input: committed root dump `tests/fixtures/t11_137_2/root_dump.txt` (sha
`25ec3005…`) with two added rows: `row 262 c=-1 80:1` (`carry_s48=1`, atom 80)
and `row 263 c=0 245:1` (`245 = word_and(4294967295) sum_s37 = 0`, i.e. the
low-half/`rem_32(sum_s37)` requirement; rows 145/269 identify it with
`carry_s36`). `branch_elim --mode infeasibility` (16G cap, 120 s):

```text
mode=linear_infeasibility
status=infeasible, infeasible=true, rounds=3
certificate.verified=true
equality_rows_used=9, bound_inequalities_used=17, variables_checked=24
recomputed_weighted_sum: sum(lambda_i * row_i) + sum(mu_j * bound_j) = 0 <= -1/18446744073709551616
normalized_inequality: 0 <= -1  (equivalent contradiction 1 <= 0)
contradiction_atom: &(bitval carry_s42)
```

The control keeping only `rem_32(sum_s37)=0` returns
`status=no_certificate_found`, `infeasible=null` (so the contradiction needs
the `carry_s48=1` assumption). The control keeping only `carry_s48=1` timed
out at the 120 s cap (recorded as a timeout, not a result).

### 5.2 (b) top-limb-not-max case, `carry_s48=1` then `0`

The root dump's `a_5` (atom 119) bounds are both `18446744073709551615`
(top-limb-maximal case). Offline case dumps were produced from the committed
root dump by tightening that bound to `[0, 18446744073709551614]`, adding the
header token `case=top_limb_not_max` and the case-condition line (unknown dump
lines are ignored by the parser; the header `case` is parsed and appears in
the JSON under `parsed.header["case"]`), and adding the
`carry_s48=1`/`carry_s48=0` row. Both dumps are committed:

```text
top_not_max_carry_s48_1.txt sha256 aa7971760bcb7279e66c4f8d0cfd58d3e3dd0d6a6ae3039ab5bb300880f2fb02
top_not_max_carry_s48_0.txt sha256 13c46f7b822f6eca27ec4df812838326fef39258c7b8c7fd8fb123286e75aed7
```

`branch_elim --mode joint` on each:

```text
carry_s48=1: met=false, forced rem_32(sum_s37)=1 (pin contradiction), 291 rows, basis 229,
  closure status=not_in_row_span_mod_candidate_modulus, 1 remainder:
  &synthetic rem_32((word_sub (word 0) sum_s21)) (atom 1317)
  blocker: unsplit_bad_atoms=[quo_32(sum_s37)], unsplit_constant_bad=true
carry_s48=0: met=false, forced rem_32(sum_s37)=1 (pin contradiction), 291 rows, basis 229,
  closure status=not_in_row_span_mod_candidate_modulus, 1 remainder:
  &synthetic rem_32((word_sub (word 0) sum_s21)) (atom 1317)
  blocker: unsplit_bad_atoms=[quo_32(sum_s37)], unsplit_constant_bad=true
```

Both sides of the two-way choice leave the same non-binary word-negation
remainder; this is an exact blocker, not a closure, and the case condition is
recorded in both dumps (the general live-bridge dump field remains open under
T11.137.6).

## 6. Smallest missing general mathematical inference

Construction of development `tomont_p384` remains unsuccessful (no verdict).
The exact residual in the new root state is **12 binary carry/select flags**,
`carry_s(36+30i)` and `carry_s(48+30i)` for `i=0..5` (after the unit-row
identities `carry_s37=carry_s36`, `s67=s66`, `s97=s96`, `s127=s126`,
`s157=s156`, `s187=s186`; the second family is `s48,s78,s108,s138,s168,s198`).
They are the two carry/compare flags at each of the six limb positions of the
decoded forward-Montgomery routine. The existing select resolution only fires
when a single-term row already forces the flag to 0/1; at the root no flag is
forced (20 forced rows, none of the 12), and the split planner refuses because
12 > `fwd_split_limit=4`. Offline linear/modular elimination cannot derive the
values: `root_new_joint.json` gives 322 rows, basis 214, 13 nonzero
remainders and 12 unsplit bad binary atoms, and both top-limb-not-max
`carry_s48` sides leave `rem_32((word_sub (word 0) sum_s21))`.

**Smallest missing general inference (recorded, not implemented):** a sound
generic *conditional-select/carry case split with per-case exact certificate*
for the live bridge — derive the two-way case rows for a select/compare flag
through the already-proved select/carry lemmas (`FWD_SELECT_WORD_*`,
`FWD_LIMB_SELECT_LEMMA`, `FWD_BINARY_PRODUCT_LEMMA`) and close each residual
select-flag case with an exact modular/linear combination, instead of
requiring all residual binary atoms to be split at once by the depth-4
planner. The offline evidence supports this as the smallest general step (12
flags = six two-way pairs; a handful of small per-case certificates rather
than 35 branches), but implementing it requires new bridge tactic/certificate
plumbing and a production-wired, kernel-checked replay; it was not implemented
here rather than risking an unsound or prototype-only change. The secondary
measurable gap (`forward_mont=-` for the named `p_384` symbol in the live
production preflight, §4.2) is smaller and sound but touches frozen
`emit.rs` and the frozen T11.118.20 preregistration, so it is likewise
recorded rather than silently refrozen.

## 7. Tests run (verbatim result lines)

Commands (capped one at a time; outputs in `research/receipts/t11_138_measurements/`):

```text
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline --no-fail-fast \
  --test t11_127_part2_select --test t11_127_part2_propagation \
  --test t11_137_2_carry_s36_contradiction --test t11_137_2_synthetic_bounds \
  --test t11_137_2_modular_closure_solve --test t11_118_20_cross_family_transfer
tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --test tools_emit answers_are_byte_identical
tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline \
  --test t11_118_19_production_convergence t11_127_9 -- --nocapture
tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline --test t11_131_5_governance_tools
```

Actual result lines:

```text
t11_118_20_cross_family_transfer: FAILED. 3 passed; 2 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s
t11_127_part2_propagation: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
t11_127_part2_select: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
t11_137_2_carry_s36_contradiction: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
t11_137_2_modular_closure_solve: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.56s
t11_137_2_synthetic_bounds: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.75s
tools_emit (answers_are_byte_identical): ok. 2 passed; 0 failed; 0 ignored; 0 measured; 16 filtered out; finished in 0.28s
t11_118_19_production_convergence (t11_127_9): ok. 1 passed; 0 failed; 0 ignored; 0 measured; 8 filtered out; finished in 0.02s
t11_131_5_governance_tools: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.64s
receipt_lint: 0 offender(s), 2 corrected receipt(s)
```

The two `t11_118_20` failures are the committed-preregistration freeze check
at `aaeec970`: `src/tools/emit.rs` is `459646aace44e621bfcd130a1678d850bac2ff480ab9435405f0d5ce6576af91`
while `research/receipts/t11_118_20_preregistration.json` records
`957f331fe2cf30bfa678aba41d05b5cea48b2c992ff7cdd303c7ff13becb1bee` (the
other 11 frozen source digests match). No preregistration or fixture was
refreshed by this task; this is recorded as an exact blocker/regression in
`TODO.md` T11.137.7.

Bridge certificate selftests (HOL Light kernel, 4G cap, 300 s):

```text
baseline: OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=343 failures=0) elapsed_s=66.751
new:      OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=389 failures=0) elapsed_s=71.803
```

## 8. Changed / added files (working-tree edits)

- `AGENTS.md` — §12 priority update and new §13 mission/authority/progress/
  populations/priority governance.
- `TODO.md`, `research/todo-index.json`, `research/todo-index.md` — T11.138
  items and progress, T11.137.7/8 progress.
- `README.md`, `CHANGELOG.md` — governance and controlled-experiment summary
  with receipt link.
- `research/receipts/t11_138_governance_and_baseline_vs_new_experiment.md`
  (this receipt) and `research/receipts/t11_138_measurements/` (small verbatim
  outputs, compact summaries, refusal/root/case dumps, transfer and propagation
  TSVs, JSON certificates). Every committed artifact is below 8 MB.
