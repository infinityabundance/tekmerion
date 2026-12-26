# T11.138 — Reviewer 7-step revision: cap logging, row reduction, widest-first reduction, one-step lookahead, mod-p coefficient pairs, deterministic sampling, and kernel gate

- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging` (canonical), HEAD `af83d6d89026666f37bfcde5c43785ca519f01f9` (`main` also at `af83d6d8`). Changes committed and published to `main` with this receipt (see §9).
- **Scope:** the reviewer's seven generic steps on the forward-Montgomery bridge, keeping `fwd_split_limit = 4` and with no target/modulus/register special cases; live validation of `tomont_p384`, `x86.bignum_tomont_p256_alt`, `x86.bignum_tomont_p384_alt`, `x86.bignum_tomont_p256`, the three private routines `dev_real_p384`/`x86_p384`/`p521`, the 279-row gate, and refreeze.
- **Measurements:** `research/receipts/t11_138_wc_caps_lookahead_pairs_measurements/` (largest file `x86_p384_gate.out` 1,608,808 B; total 27 MB; every individual file < 8 MiB). Final gate artefacts are copied under `.../gate_evidence/`.
- **Trust boundary / protected state:** sealed `x86.bignum_tomont_p384` was **never accessed, probed, decoded or spent**; no new held-out evaluation was run; `x86.bignum_tomont_p256_alt` and `x86.bignum_tomont_p384_alt` are treated as development routines and their original held-out classification records were not modified. Official coverage/ledger, expected statements, admission policies, sealed answers and the read-only regression corpus were not modified. Coverage remains **279/898** (`research/axis-a/coverage.csv` sha256 `200b4406…`, `coverage-summary.json` sha256 `f09628d9…`). No new dependency; no `.py` file edited.

## 0. Rule compliance, disclosures and resource accounting

1. **Python rule (AGENTS.md §11).** No Python was used in this session for any script, edit, build, test, measurement or verification; no version/path probe was run; no `.py` file was edited. Tools used: shell, `grep`, `awk`, `sed`, `jq`, `sha256sum`, `wc`, `cp`, `rm`, `du`, `df`, `free`, and committed Rust/OCaml/HOL tools via `tools/cap.sh`/`tools/cap_cargo.sh`.
2. **Memory/cap discipline.** `free -g` was recorded before every heavy run (`free_before_*.txt`; e.g. `free_before_gate_tomont_p384_rerun4.txt`: `Mem: 125 total, 85 available`). Every heavy run went through `tools/cap.sh`, one at a time, at the largest cap whose 3× preflight passed (16G for the `tomont_p384` kernel capture, 8G for its emit, 2G for freeze/artifact tools; 16G/4G-class for the other captures). No override. Measured peaks were ≤ 645,460 KB (`tomont_p384`), 654,576 KB (`p384_alt`), 622,740 KB (`x86_p384`), 570,540 KB (`p521`), 430,508 KB (`p256_alt`), 424,728 KB (`p256`), 335,812 KB (`dev_real_p384`). Scratch trees `.bench/t11_138_wc_caps_gate/` (371 MB) and `.bench/t11_138_wc_caps/` (286 MB) were deleted after evidence extraction; disk free afterwards 14 GB (above the 3 GB floor).
3. **Intermediate failures disclosed, not hidden.**
   - `tomont_p384_rerun.out` (146.3 s, 358,120 KB): `ANSWER_EXCEPTION: Failure("DISJ_CASES")` — the branch theorems from `fwd_pair_refute_assignment` are implications; fixed by `MP r0 (ASSUME (a = 0))` / `MP r1 (ASSUME (a = 1))` before `DISJ_CASES`.
   - `tomont_p384_rerun2.out` (1314.8 s, 672,656 KB) and `tomont_p384_rerun3.out` (1307.0 s, 675,180 KB): refused `FWD_SPLIT_LIMIT: could not prove output < modulus within 4 split levels [wc_caps …]`; led to the `w_lt` one-step lookahead (Step 4).
   - A `sealed_capture.sh --workdir` relative-path invocation returned rc=127 before the absolute-path rerun; no result depended on it.
   - An earlier experiment raising `fwd_lc_row_limit`/`fwd_lc_atom_limit` and the mirror limits 512→1024 did not yield a Farkas certificate on the `w_lt` dump (`no_certificate_found`) and was reverted.
   - Old files in the measurements directory (`tomont_p384_full2.log`, `tomont_p384_full_nonint_bug.log`, `tomont_probe*.log`, `p256_alt.out`, `p384_alt.out`, `p256.out`, `selftest.out`, `rust_tests.out`, `gate_279.out`, `dev_real_p384.out`, `p521.out`, `x86_p384.out`, `wc_*_offline.json`) are prior-attempt outputs from earlier working-tree states, not the final gate evidence; this receipt cites the `*_rerun*`/`*_gate.out`/`*_gate_evidence` files.
4. **`tomont_p384` cap-line dump disclosure.** The gate capture's refusal dump (written under `.bench/t11_138_wc_caps_gate/` and verified before scratch deletion) contained a trailing `wc_caps <name>=<size> …` line emitted by `fwd_wc_cap_line`; the exact line is not retained after scratch deletion. The same cap rendering is retained verbatim inside the earlier refusal messages (`tomont_p384_rerun2.out`/`rerun3.out`, §1) and the dump-line hook is asserted by the Rust test token `"wc_caps "` (§6). No number in this receipt is taken from the deleted dump.
5. **Supported/unadmitted distinction.** `x86.bignum_tomont_p256_alt`, `x86.bignum_tomont_p384_alt` and `x86.bignum_tomont_p256` are **unsupported rows**: their emitted tactics kernel-close (`===CLOSED===`, `EMITTED_SUBGOALS=0`) but `CAPTURE_OUTCOME` is `Residual` with `verified_close=false` (no expected-statement digest/artifact binding), so no `CheckedVerdict` or admission is claimed and coverage is unchanged.

## 1. Step 1 — no silent give-ups: every cap/early exit logs name and size and prints with refusal/dump

Implementation in `tools/bridge_fwd_mont.ml`:

- `fwd_wc_caps`, `fwd_wc_cap name size`, `fwd_wc_cap_string ()`, `fwd_wc_cap_reset ()` record the observed size and a `wc_cap_<name>` statistics counter, and emit a debug line `cap <name> size=<n>` when `TEKMERION_FWC_DEBUG=1`.
- `fwd_wc_cap_line` is a hook assigned after `fwd_wc_cap_reset`; `fwd_dump_render` appends the trailing `wc_caps name=size …` line to every refusal dump when non-empty.
- The final `FWD_SPLIT_LIMIT: could not prove output < modulus within %d split levels` failure appends `[wc_caps …]`.
- Empty/oversized early exits in `fwd_wc_cong_infer`, `fwd_wc_sim_samples_of` and `fwd_wc_infer_stage` now record a named cap before returning (`fwd_wc_max_rows`, `wc_rows_disconnected`, `fwd_wc_max_atoms`, `wc_sim_free_atoms`, `wc_stage_budget`, `wc_rows_disconnected`, …); no early return is silent.

Verbatim cap output appended to a refusal (recorded before the Step-4 lookahead landed), from `tomont_p384_rerun2.out` (identical in `rerun3.out`):

```text
Failure("FWD_SPLIT_LIMIT: could not prove output < modulus within 4 split levels [wc_caps fwd_wc_max_cand_terms=7 wc_quot_empty=0 fwd_wc_lookahead_max_atoms=12 wc_sim_eval:FWD_WC_SIM_UNASSIGNED=1 wc_sim_eval:FWD_WC_SIM_ATOM=1 fwd_wc_sim_min_valid=0 wc_pair_budget=96]")
```

Verbatim cap counters in the final `tomont_p384` proof run (`tomont_p384_rerun4_fwd_stats_final.txt`):

```text
wc_cap_fwd_wc_lookahead_max_atoms=120:0:0.000 wc_cap_fwd_wc_max_cand_terms=187:0:0.000 wc_cap_fwd_wc_max_stage_facts=49:0:0.000 wc_cap_fwd_wc_quot_guard=154:0:0.000 wc_cap_fwd_wc_sim_min_valid=123:0:0.000 wc_cap_wc_cand_cap=28:0:0.000 wc_cap_wc_cong_budget=43:0:0.000 wc_cap_wc_pair_budget=94:0:0.000 wc_cap_wc_quot_empty=130:0:0.000 wc_cap_wc_sim_eval:FWD_WC_SIM_ATOM=113:0:0.000 wc_cap_wc_sim_eval:FWD_WC_SIM_UNASSIGNED=112:0:0.000 wc_cap_wc_stage_budget=45:0:0.000
```

The Rust wiring test asserts the presence of `let fwd_wc_cap name size =`, `let fwd_wc_cap_string () =`, `let fwd_wc_cap_reset () =`, `"fwd_wc_cap_string ()"`, `"cap %s size=%d"`, and `"wc_caps "` in the bridge (`tests/t11_138_wc_caps_lookahead_pairs.rs`, passing).

## 2. Step 2 — replace `fwd_wc_max_rows=512` with duplicate/dependent dropping, then rows connected to undecided atoms

Implementation in `tools/bridge_fwd_mont.ml`:

- `fwd_wc_dedup_indices`: drops exact proportional duplicate rows (exact rational sparse key).
- `fwd_wc_independent_indices`: Gaussian row-space elimination over atom and constant columns with exact rationals; dependent rows are dropped.
- `fwd_wc_connected_rows`: BFS from the undecided atoms through row-atom incidence; keeps the connected component(s).
- `fwd_wc_prepare_rows`: when the input exceeds `fwd_wc_max_rows`, drops duplicates, then dependent rows, then restricts to rows connected to the undecided atoms. A remaining connected-independent set above the cap records `fwd_wc_max_rows` with its size and returns an empty list **with a logged cap**; an empty connected set records `wc_rows_disconnected`; exceptions record `rowprep:<reason>`. There is no silent empty-list return.

Offline mirror row counts, verbatim (`wc_tomont_p384_mirror_rerun.json`, sha256 `20320196638f6f1fd9c2927d6990410ceb79fe75e28c1199dc77f6e4ff97cc27`; input `tomont_p384_refusal_dump.txt` sha256 `a6b165f5dc92ecd9fe463182e0f67a69040bc5b888eafc433a246cd4d438b5d2`):

```json
{"connected_all_fixed":655,"connected_base":239,"connected_fixed":239,"dropped_dependent_base":268,"dropped_dependent_fixed":268,"dropped_duplicate_base":12,"dropped_duplicate_fixed":156,"dump_rows":523,"fixed_rows":144,"independent_base":243,"independent_fixed":243,"with_fixed":667}
```

Offline mirror row counts, verbatim (`wc_p256_alt_mirror_rerun.json`, sha256 `6f5c079e9483d34644dfa101de9358a881e938fbd9f305c20d9938be6aba9f35`; input `p256_alt_refusal_dump.txt` sha256 `75b0ba3c67139e4288b5f6d5dce7c0054035dd3a44bd65f3021376865a4404b6`):

```json
{"connected_all_fixed":159,"connected_base":118,"connected_fixed":118,"dropped_dependent_base":31,"dropped_dependent_fixed":31,"dropped_duplicate_base":1,"dropped_duplicate_fixed":12,"dump_rows":151,"fixed_rows":11,"independent_base":119,"independent_fixed":119,"with_fixed":162}
```

Note: the rows passed may exceed 512 and the reduction yields 239 (tomont) / 118 (p256_alt) connected independent rows, so the former immediate refusal is replaced by a successful reduction; the 512 threshold remains only as a final named/logged fail-closed cap after reduction.

## 3. Step 3 — widest-first residual reduction over all rows and fixed values

`fwd_wc_mod_rows` builds the fixed-value equality rows from the certified bounds table, keeps all existing rows, and appends every fixed equality that enlarges the `F_p` row span; modular elimination then reduces the residual over all rows and fixed values.

Offline mirror on `tomont_p384_refusal_dump.txt` (`--mode wc --modulus <p384 prime>`), variant `fixed_all`, verbatim from `wc_tomont_p384_mirror_rerun.json`:

```json
{"label":"fixed_all","status":"reduced","bad_count_before_parity":1,"bad_before_parity":[{"atom":19,"name":"&(bitval carry_s126)"}],"closure_status":"reduced","closure_bad_count":1,"closure_bad_atoms":[{"atom":19,"name":"&(bitval carry_s126)"}],"proved_equal_pair_count":0}
```

Result: exactly **1 atom left**, `carry_s126`; Step 4 then forces it to `0` (below).

## 4. Step 4 — one-step lookahead (sound kernel replay)

Implementation in `tools/bridge_fwd_mont.ml`:

- `wlt_lookahead` inside `fwd_prove_w_lt_p`: constants `wlt_lookahead_max_rounds = 16`, `wlt_lookahead_max_tries = 512`. A numeric exact rational interval screen (`fwd_cert_interval_narrow`) selects candidates from all binary bound atoms (`atoms`, `tbl_aug`, `rows_aug`). Pinning `a = 0` or `a = 1` is infeasible for one value ⇒ that value is forced; both infeasible ⇒ contradiction.
- Every kept refutation is replayed in the kernel from the supplied rows/bounds: `fwd_pair_refute_assignment` produces `⊢ (a = v) ⇒ F`; `NOT_INTRO` turns it into `⊢ a ≠ v`; `fwd_cert_force_value_from_contradiction` derives the forced equality; for a contradiction, both values are refuted and `DISJ_CASES` over `FWD_INT_BINARY_CASES` (with `BRIDGE_BOUND_NONNEG` and `BRIDGE_BOUND_BITVAL_HI`) yields `F`. If any kernel replay fails, the pass returns `None` (fail-closed to the existing split/linear/refusal path).
- Soundness of the refutation of `x = 1`: assume `x = 1`; if for some other binary atom `b` both `b = 0` and `b = 1` lead (by kernel-proved contradiction) to `F`, then `x = 1` implies `F`; since `0 ≤ x ≤ 1` (`BRIDGE_BOUND_NONNEG`, `BRIDGE_BOUND_BITVAL_HI`), `x = 0`. Each kernel replay proves its `F` only from the assumed equality and the supplied rows/bounds.
- A second, `fwd_wc_*`-region lookahead (`fwd_wc_prove_value_lookahead`, caps `fwd_wc_lookahead_max_atoms = 4`, `fwd_wc_lookahead_max_tries = 128`) performs the same one-step check for residual wc atoms and logs `wc_lookahead_force` / `wc_lookahead_row_form` / cap names.

Offline mirror lookahead on `tomont_p384_refusal_dump.txt`, verbatim (`wc_tomont_p384_mirror_rerun.json`):

```json
{"bad_binary_count":1,"binary_atoms_examined":44,"results":[{"assumed":0,"closure_bad_atoms":[],"closure_bad_count":0,"closure_constant_bad":false,"direct_feasible":true,"forced_value":null,"witness_count":0,"witnesses":[],"x":19,"x_name":"&(bitval carry_s126)"},{"assumed":1,"closure_bad_atoms":[],"closure_bad_count":0,"closure_constant_bad":false,"direct_feasible":true,"forced_value":0,"witness_count":1,"witnesses":[{"atom":16,"name":"&(bitval carry_s123)"}],"x":19,"x_name":"&(bitval carry_s126)"}]}
```

On the `tomont_p384` final gate run, the lookahead fired 64 times (`w_lt_lookahead_hit=64:0:0.000 w_lt_lookahead_miss=3:0:0.000`; see §7).

## 5. Step 5 — before sampling, try every leftover pair whose coefficients are equal or cancel mod p

Implementation in `fwd_wc_infer_stage` (`tools/bridge_fwd_mont.ml`): computes each binary undecided atom's residual coefficient modulo the modulus (`bridge_lf_coeff` + `fwd_mod_norm`) and, before the sampling loop, tries every pair `(a, b)` where the residues are equal or sum to `0 mod p`. Each candidate pair is proved by `fwd_wc_prove_pair` from the bounds (independent kernel proof; no sampling assumption); the attempt budget `fwd_wc_mod_pair_attempts = 256` and state budgets are named/logged caps; debug prints `mod_pairs tried=<n> proven=<n>`.

Offline mirror on `p256_alt_refusal_dump.txt` (`--mode wc`), variant `fixed_all`, verbatim from `wc_p256_alt_mirror_rerun.json`:

```json
{"label":"fixed_all","status":"reduced","bad_count_before_parity":28,"closure_status":"closed","closure_bad_count":0,"closure_constant_bad":false,"proved_equal_pair_count":14,"pair_count":70}
```

The 14 bounds-proved equal pairs (verbatim `proved_equal_pairs`):

```text
3:&(bitval carry_s102) == 4:&(bitval carry_s106)
6:&(bitval carry_s108) == 7:&(bitval carry_s112)
9:&(bitval carry_s114) == 10:&(bitval carry_s118)
14:&(bitval carry_s126) == 15:&(bitval carry_s130)
17:&(bitval carry_s132) == 18:&(bitval carry_s138)
21:&(bitval carry_s140) == 22:&(bitval carry_s144)
35:&(bitval carry_s26) == 36:&(bitval carry_s30)
38:&(bitval carry_s32) == 39:&(bitval carry_s36)
46:&(bitval carry_s50) == 47:&(bitval carry_s54)
49:&(bitval carry_s56) == 50:&(bitval carry_s62)
52:&(bitval carry_s64) == 53:&(bitval carry_s68)
57:&(bitval carry_s77) == 58:&(bitval carry_s81)
60:&(bitval carry_s83) == 61:&(bitval carry_s87)
63:&(bitval carry_s89) == 65:&(bitval carry_s93)
```

Relation breakdown over the 70 tested pairs: `equal: 14`, `none: 56`; closure leaves **0 bad atoms** (`closure_status: "closed"`, `closure_constant_bad: false`), including `carry_s26 = carry_s30`. All 14 equal pairs have `feasible_01=false` and `feasible_10=false` (bounds exclude the unequal assignments); the proof rule does not inspect any atom name.

## 6. Step 6 — fixed deterministic sample count (no clock in the loop)

- `let fwd_wc_sim_samples = 64;;` and the sampling loop is `while !s < fwd_wc_sim_samples do`; sample `seed` seeds `Random.State.make [| 7919 + seed |]` deterministically (fixed small seeds 0–7 plus deterministic pseudo-random seeds). No `Sys.time ()` occurs in the `fwd_wc_*` region; `fwd_wc_timed` remains immediately before `let fwd_wc_debug msg =` and is used only to record durations in statistics.
- The Rust test `t11_138_wc_region_records_caps_lookahead_pairs_and_is_deterministic` asserts `!region.contains("Sys.time ()")` and the deterministic sampling/row-preparation/pair/lookahead/cap tokens, plus absence of target-specific tokens (`p_384`, `p_521`, `bignum_`, `tomont`, `carry_s`, and the p256/p384 moduli) and `let fwd_split_limit = 4;;`.
- `tomont_p384` final run sampling counters: `wc_sim=399:0:146.307`, `wc_sim_attempts=25536:0:0.000`, `wc_sim_rounds=69721:0:0.000`, `wc_sim_const=76:0:0.000`.

## 7. Step 7 — kernel gate and refreeze

All heavy commands ran sequentially through `tools/cap.sh` after `free -g`; preflight `free_before_*.txt` files are in the measurements directory. Gate order and results:

### 7.1 `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (development target)

Emit (`tomont_p384_rerun4_emit.out`, 8G cap, preflight available 85G) wrote `emitted.answer` 853,883 B. Capture (`tomont_p384_rerun4.out`, `tomont_p384_rerun4_manifest.txt`, `tomont_p384_rerun4_attempt-ledger.json`; 16G cap, preflight available 85G):

```text
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da
===RESIDUAL===
===CLOSED===
cap.sh: group=1581625 rc=0 sampled_group_peak_rss_kb=645460 max_process_vmhwm_kb=645460 elapsed_s=1978.170
CheckedVerdict theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c answer_sha256=b6e8e8e0e10f898df8f7cc39b380a057be16dc569491162c78c08b967d5093a9 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Answer sha256 `b6e8e8e0e10f898df8f7cc39b380a057be16dc569491162c78c08b967d5093a9`; manifest adjudicator sha256 `8e9059a3cfdefe41f9863c784811dd4b7fb9d6029dfe71a044b5f522ea01f687`; object `ae95ec05…`; log has 128 `branch_ok` and 63 `branch_exn` events. Verbatim final statistics (`tomont_p384_rerun4_fwd_stats_final.txt`):

```text
FWD_STATS event=branch_ok branches=191 duplicate_goal_branches=0 solver_states=820 distinct_state_hashes=542 cert_atoms=6155:89414:0.000 cert_calls=6155:6155:0.000 cert_eq=6155:7123:0.000 cert_ineq=6155:88399:0.000 cert_lp_ok=6155:0:1.932 combine_cache_hit=78036:0:0.000 combine_cache_miss=16773:0:0.000 cross_pair_infer=420:2501:222.821 derive_mask_pairs=169:0:0.000 eliminate_binary=545:8051:10.218 force_atom=9798:3:38.449 forced_binary_infer=419:3700:172.690 impl_conditions_explored=183:0:0.000 impl_probe_contra=29:0:0.000 impl_probe_ok=337:0:0.000 impl_probe_total=366:0:0.000 impl_probes=366:0:0.000 impl_rows_derived=6903:0:0.000 impl_rows_total=6874:0:0.000 intring_cache_hit=22179:0:0.000 intring_cache_miss=6126:0:0.000 lp_calls=6183:6183:0.000 lp_cols=6183:125384:0.000 lp_infeasible=28:28:0.000 lp_iterations=6183:105145:0.000 lp_rows=6183:97421:0.000 mask_infer=390:22:28.749 modular_reduce=753:0:21.358 modular_status_reduced=753:0:0.000 nonbinary_affine=820:136:4.094 pair_infer=423:1184:145.946 prove_imps=89288:89288:204.895 prove_imps_cache_hit=670245:0:0.000 prove_imps_cache_miss=90299:0:0.000 rel_congruence_eliminable=31:0:0.000 rel_congruence_exception=154:0:0.000 rel_congruence_necessary=154:0:0.000 rel_congruence_total=185:0:0.000 solve_linear=67:13101:4.889 solve_linear_cache_miss=67:0:0.000 unit_elim=820:0:29.134 w_lt_lookahead_hit=64:0:0.000 w_lt_lookahead_miss=3:0:0.000 wc_basis=15885:0:0.000 wc_cap_fwd_wc_lookahead_max_atoms=120:0:0.000 wc_cap_fwd_wc_max_cand_terms=187:0:0.000 wc_cap_fwd_wc_max_stage_facts=49:0:0.000 wc_cap_fwd_wc_quot_guard=154:0:0.000 wc_cap_fwd_wc_sim_min_valid=123:0:0.000 wc_cap_wc_cand_cap=28:0:0.000 wc_cap_wc_cong_budget=43:0:0.000 wc_cap_wc_pair_budget=94:0:0.000 wc_cap_wc_quot_empty=130:0:0.000 wc_cap_wc_sim_eval:FWD_WC_SIM_ATOM=113:0:0.000 wc_cap_wc_sim_eval:FWD_WC_SIM_UNASSIGNED=112:0:0.000 wc_cap_wc_stage_budget=45:0:0.000 wc_cong=454:0:81.756 wc_lookahead=62:0:5.956 wc_lookahead_plans=134:0:0.000 wc_meaning=454:0:8.648 wc_mod_pairs=399:0:25.527 wc_mod_rows=753:0:20.686 wc_pair=10824:0:0.000 wc_sim=399:0:146.307 wc_sim_attempts=25536:0:0.000 wc_sim_calls=399:0:0.000 wc_sim_const=76:0:0.000 wc_sim_rounds=69721:0:0.000 wc_stage=454:0:306.262 wc_wc_lookahead=67:0:0.000 wc_wc_mod_pair=32:0:0.000
```

### 7.2 `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT`

`p256_alt_gate.out`; emitted tactic 821,745 B sha256 `e5407bc871595e128d5156ff9ecf9ab24e83ab82dc8716f571b2d2a8a5b0b019`; problem `497694a5…`, attempt `f64a79eb…`:

```text
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=1651256 rc=0 sampled_group_peak_rss_kb=430508 max_process_vmhwm_kb=430508 elapsed_s=71.714
CAPTURE_OUTCOME={"outcome":"Residual","problem":"497694a541457f06afde4d2d1ff4a0f35d45fc8cfa63ab1c6ce0c4bc3a4b027f","attempt":"f64a79eb28575da407e83c5d7b6904d01c2f83de8e05b3458dd5994911d1685b","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
```

### 7.3 `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`

`p384_alt_gate.out`; emitted tactic 822,139 B sha256 `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131`; problem `638c5bb7…`, attempt `996ad2bd…`:

```text
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=1658884 rc=0 sampled_group_peak_rss_kb=654576 max_process_vmhwm_kb=654576 elapsed_s=119.754
CAPTURE_OUTCOME={"outcome":"Residual","problem":"638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9","attempt":"996ad2bdbb8c742fe384be4f31ef85e8a2b85ba9cbb784df152d485d86ff872d","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
```

### 7.4 `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`

`p256_gate.out`; emitted tactic 821,641 B sha256 `194389dd8607d8e07c1a18e8a45754b55ec31c51ee6befa699804bd3671c00cb`; problem `0624b4a7…`, attempt `8592da24…`:

```text
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=1665038 rc=0 sampled_group_peak_rss_kb=424696 max_process_vmhwm_kb=424728 elapsed_s=66.538
CAPTURE_OUTCOME={"outcome":"Residual","problem":"0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891","attempt":"8592da246a54cadb8896d4e5ef7a522fce632347568edd3d6551305f35c9dfb4","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
```

### 7.5 `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` (private)

`dev_real_p384_gate.out`: answer 853,939 B sha256 `04b1a911…`; emitted via `dev_real_p384_rerun_emit.out`; sealed capture `dev_real_p384_capture2`:

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
cap.sh: group=1668304 rc=0 sampled_group_peak_rss_kb=335812 max_process_vmhwm_kb=335812 elapsed_s=42.491
CheckedVerdict theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 answer_sha256=04b1a911c2804da783f7f87db3ff2604c92c9998edac17cfb77b168f2c4ee5de object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Final branch count 3 (`FWD_STATS event=branch_ok branches=3`).

### 7.6 `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT` (private)

`p521_gate.out`: answer 853,708 B sha256 `be7fee89…`; emitted via `p521_rerun_emit.out`:

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
cap.sh: group=1670536 rc=0 sampled_group_peak_rss_kb=570540 max_process_vmhwm_kb=570540 elapsed_s=140.759
CheckedVerdict theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 answer_sha256=be7fee89fe0e4801b4be245d953dffaf460238541dd47f63e4dbfbd492e4e626 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Final branch count 2 (`FWD_STATS event=branch_ok branches=2`).

### 7.7 `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT` (private)

`x86_p384_gate.out`: answer 821,965 B sha256 `8260fc0b…`; emitted via `x86_p384_rerun_emit.out`. Attempt 1 (`X86_MK_EXEC_RULE`) failed with `bytes_loaded-constructor-mismatch` (structural signature); automatic retry (`X86_MK_CORE_EXEC_RULE`, attempts=2, `switch_kind=automatic_retry`) checked:

```text
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
cap.sh: group=1688710 rc=0 sampled_group_peak_rss_kb=622740 max_process_vmhwm_kb=622740 elapsed_s=134.159
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=8260fc0bc7ed134d4484e5bcfac211745f65ee37c52c8775b6281c428e140910 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

Final branch count 6 (`FWD_STATS event=branch_ok branches=6`).

### 7.8 279-row gate

`gate_279_rerun.out` / `gate_279_rerun.tsv`:

```text
cap.sh: preflight memory available_gb=81 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
TOTAL=279 RC0=279 EMITTED=279 MATCHES_FROZEN=279 DIFFS=0 FAILED=0
cap.sh: group=1693419 rc=0 sampled_group_peak_rss_kb=194272 max_process_vmhwm_kb=186444 elapsed_s=76.432
```

### 7.9 Tests and selftest (verbatim)

Targeted Rust suites (`rust_tests_rerun.out`; `cap.sh` 16G, elapsed 168.399 s, sampled peak 3,703,964 KB, rc=0):

```text
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 112.94s   (t11_138_conflict_generalisation)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s     (t11_138_implication_rows)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.98s     (t11_138_mask_semantics)
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.15s     (t11_138_paired_carry_inference)
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.41s     (t11_138_propagation_fallback_linear_close)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 4.23s     (t11_138_wc_caps_lookahead_pairs)
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s     (t11_138_word_congruence)
cap.sh: group=1771147 rc=0 sampled_group_peak_rss_kb=3703964 max_process_vmhwm_kb=3782444 elapsed_s=168.399
```

New test names in `tests/t11_138_wc_caps_lookahead_pairs.rs` (all `ok`):

```text
test t11_138_p256_alt_dump_equal_cancel_pairs_close_to_zero_atoms ... ok
test t11_138_tomont_dump_reduces_to_one_atom_and_lookahead_refutes_it ... ok
test t11_138_wc_region_records_caps_lookahead_pairs_and_is_deterministic ... ok
```

Bridge selftest (`selftest_rerun.out`):

```text
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=445 failures=0)
```

### 7.10 Refreeze — ALL gate items passed, zero-delta confirmation

Because `tomont_p384` checked, all three x86 emitted tactics closed with 0 subgoals, the three private routines checked, and the 279-row gate matched 279/279, the refreeze was performed. The release binaries were unchanged (`d703b3b4…`/`2a6a5706…`), so the refreeze confirms the existing frozen state:

```text
freeze_sealed_engine: wrote .bench/t11_138_wc_caps_gate/freeze/frozen1.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
freeze_sealed_engine: wrote .bench/t11_138_wc_caps_gate/freeze/frozen2.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
BYTE_IDENTICAL
MATCHES_EXISTING_FROZEN
3e320999d32742a0e96434a1c2dff37943d479e67914b5f5f635d597cad86f69  .bench/t11_138_wc_caps_gate/freeze/frozen1.json
3e320999d32742a0e96434a1c2dff37943d479e67914b5f5f635d597cad86f69  research/sealed/frozen.json
```

Artifact store and verify (`frozen_artifact_store_rerun.out`, `frozen_artifact_verify_rerun.out`):

```text
store: emit digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f uncompressed=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
store: emit_x86 digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 uncompressed=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
store=ok stored=2 total_store_bytes=122923356 budget_bytes=20971520
verify: emit ok digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f bytes=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
verify: emit_x86 ok digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 bytes=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
verify=ok artifacts=2 store=research/sealed/artifacts
```

Recorded shas: `research/sealed/frozen.json` `3e320999d32742a0e96434a1c2dff37943d479e67914b5f5f635d597cad86f69`; bridge `tools/bridge_fwd_mont.ml` `57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2`; release `target/release/emit` `d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f`; `target/release/emit_x86` `2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163`; adjudicator `target/debug/adjudicate` `8e9059a3cfdefe41f9863c784811dd4b7fb9d6029dfe71a044b5f522ea01f687`; `research/axis-a/coverage.csv` unchanged `200b4406db2d49e3f2032bef86bada4a839452e113bdc538395b1e7bfcda8dd4`; `research/axis-a/coverage-summary.json` unchanged `f09628d9894a4347da937249f6d1f572feabb48b77f12a30bf8d8accd85092c7`.

## 8. PHASE 0 — TODO/docs intake and mentorship asks

Recorded (as tasks/notes) in `TODO.md` (T11.139.13) and docs:

1. The reviewer's seven steps (generic, keep `fwd_split_limit = 4`, no target/modulus/register special cases): (1) no silent give-ups — every `fwd_wc_*` cap/early exit logs its name and size and prints with any refusal/dump; (2) replace `fwd_wc_max_rows=512` — drop duplicate and dependent rows first, then run on rows connected to undecided atoms (no silent empty-list return); (3) widest-first residual reduction over all rows and fixed values (`tomont_p384_refusal_dump.txt` → 1 atom left, `carry_s126` forced 0); (4) one-step lookahead (`x=1` refuted when some remaining bit can be neither 0 nor 1 ⇒ `x=0`; proved soundly; used for impossible bits); (5) before sampling try every leftover equal/cancel-mod-p coefficient pair (`p256_alt_refusal_dump.txt` → 14 pairs, 0 atoms left; bounds prove every pair); (6) fixed deterministic sample count, no clock in the loop; (7) kernel gate and refreeze only if all pass.
2. Mentorship asks:
   - counterexample-directed conjecture refinement via DSFB (residual-directed discovery) residual analysis, quotient reasoning, lattice reasoning, and certificates;
   - simulation strictly outside the trust boundary (sampling may propose only; the kernel proves);
   - preserve word-congruence facts and simulation-proposed facts (no regression: restore previous capabilities and keep new ones — capability must accumulate);
   - mathematical strengthening ≠ computational strengthening;
   - `p256` runtime +49% under comparable conditions (to be accounted for in a comparable-condition measurement, not hidden);
   - admission P0 target **282/283** including `p384_alt` (separate admission track; coverage untouched here);
   - CMUL diagnosis (separate);
   - **no new held-out evaluation without owner authorization and immutable preregistration**.

## 9. Changed / added files (this commit)

- `M tools/bridge_fwd_mont.ml` — Steps 1–6: cap table/string/dump-line/refusal rendering; duplicate/dependent/connected row preparation; `fwd_wc_mod_rows` all-rows-plus-fixed reduction; `wlt_lookahead` kernel-replayed one-step lookahead; `fwd_wc_prove_value_lookahead`; equal/cancel-mod-p pair pass before sampling; deterministic `fwd_wc_sim_samples = 64`; `fwd_split_limit = 4` unchanged; no target/modulus/register special cases. New sha256 `57bbddf2…`.
- `M src/tools/branch_explain.rs` — offline `wc_mirror` implementation (row prep, mod rows, lookahead, coefficient pairs, modulus override) used by the tests and mirror JSONs.
- `M src/bin/branch_elim.rs` — `--mode wc|wc_mirror|word_congruence` and `--modulus N`.
- `M tests/t11_138_word_congruence.rs` — wiring tokens updated for the new signatures and cap/lookahead/row-prep/pair functions.
- `A tests/t11_138_wc_caps_lookahead_pairs.rs` — 3 tests: tomont one-atom reduction + lookahead refutation, p256_alt 14 equal pairs + 0 atoms, generic/deterministic wc region check.
- `A research/receipts/t11_138_wc_caps_lookahead_pairs_measurements/` — mirror JSONs, gate outputs, free-preflight files, tests/selftest, refreeze logs, `gate_evidence/` (emitted tactics/consoles/answers/manifests/attempt-ledgers); every file < 8 MiB; scratch `.bench/t11_138_wc_caps_gate/` and `.bench/t11_138_wc_caps/` deleted.
- `A research/receipts/t11_138_cap_lookahead_coeffpairs.md` — this receipt.
- `M TODO.md`, `M research/todo-index.md`, `M research/todo-index.json`, `M README.md`, `M CHANGELOG.md` — intake, status and index.
- Pre-existing untracked files left untouched: `Tekmerion 898 proof compiler roadmap.md`, `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`.

## 10. Blockers and limits (honest)

- **Coverage unchanged at 279/898.** No admission or ledger write; admission P0 target 282/283 (including `p384_alt`) remains a separate owner-authorised track.
- **`p256_alt`, `p384_alt`, `p256` are kernel-closed but not admitted.** `===CLOSED===` / `EMITTED_SUBGOALS=0` / `subgoals=0`, but `CAPTURE_OUTCOME` is `Residual` with `verified_close=false` because unsupported rows lack expected-statement digests/bindings. No admission claim, no coverage change.
- **`fwd_wc_max_rows = 512` is retained as a final fail-closed cap after reduction.** Exact rational duplicate/dependent dropping and connected-to-undecided filtering replace the old immediate bail; if a reduced connected-independent set still exceeds 512, a named `fwd_wc_max_rows` cap with its size is logged (not silent).
- **No new held-out evaluation.** `x86.bignum_tomont_p256_alt` and `x86.bignum_tomont_p384_alt` were run as development routines per the task; their original held-out classification records were preserved. No sealed preregistration was written or spent; sealed `x86.bignum_tomont_p384` remains untouched and unspent.
- **The mentorship asks are intake/planning only in this receipt** (counterexample-directed refinement, `p256` +49% runtime accounting, 282/283 admission, CMUL diagnosis) except where the seven steps themselves are implemented and gated above.
- **Python rule:** no Python used in this session; no `.py` edited; no version/path probe.

## 11. TODO/docs lint and index (verbatim)

```text
todo_index: wrote research/todo-index.json (2157132 B) and research/todo-index.md (1292476 B); total=3662 open=2076 done=1586 active=121 open_backlog=1955 archive=1586
todo_index: OK
todo_lint: OK TODO.md=99968 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

`research/todo-index.md` and `research/todo-index.json` were regenerated with the committed Rust tool `target/release/todo_index --root .` (not Python) and pass `--check`; `target/debug/todo_lint --root .` passes. `TODO.md` was condensed before adding T11.139.13 and is 99,968 bytes (< 100,000).
