# T11.137.2 — root-state dump, exact mod-p solve at the root, and rows 319/320 trace

- **Task:** `T11.137.2` (P0) review follow-up: root-state experiment, derived-row
  trace (rows 319 and 320), kernel-replay description/blocker, plus the
  review-intake tidy for `T11.118.13` and `T11.135.1`.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `c4a12b32` (worktree left uncommitted; no commit or push performed).
- **Date:** 2026-12-23.
- **Scope:** `tools/bridge_fwd_mont.ml` (T11.135.1 WIP, explicitly allowed),
  selftest/Rust test coverage, `TODO.md`, `research/todo-index.*`, `README.md`,
  `CHANGELOG.md`, and this receipt plus raw measurements. No Python was
  invoked; no protected/sealed path was read or modified; no sealed reserve was
  spent; no dependency was added; no kernel verdict is claimed.

## 1. TODO and docs intake (Phase 1)

`TODO.md` was updated (99,999 bytes, limit 100,000) with:

- **T11.137.2**: the review's circular-wait resolution — mod-p closure wiring is
  part of `T11.135.1` (so `T11.135.1` does not wait on itself), generic modular
  closure **before every split**, then `dev_real_p384`, then `tomont_p384`; the
  saved branch closed offline in ~7 s with 22 independent-checked multipliers;
  the root experiment ask (dump before first split, safe path guard, no
  protected paths); rows 319/320 trace ask (only rows beyond original 292 among
  the 22 used rows; confirm each kernel proof because a certificate is only as
  good as the rows combined); kernel replay ask (multiply each row theorem by
  its integer, add, conclude divisibility by p — short linear proof, no
  search).
- **T11.118.13**: the four tidy asks — (a) `WEIGHTED_WORDLIST_WIDTH` is fixed to
  64-bit words while Rust states any base, so prove the general form or note
  the difference (the routine also works in 32-bit halves); (b) restate the
  composition lemmas with abstract variables instead of powers of B and prove
  one real case (joining widths 2 and 4 -> 6); (c) label the ten lemmas as
  hand-supplied statements under decision 0038 (proofs new, statements not
  engine-discovered); (d) note they may be less needed if the mod-p solve
  works and frame them as the perfect discovery test (hide them; see if the
  engine generalises its certificates into the same statements).
- **T11.135.1**: progress updated with the new selftest count and the mod-p
  wiring scope/circular-wait resolution.

`README.md` and `CHANGELOG.md` now record the development-only modular-closure
result, the root experiment failure (exact remainders), and the hand-supplied
statement label for the ten width lemmas, concisely and with receipt links.

Verbatim TODO/index checks after the edits:

```text
$ target/debug/todo_index --root .
todo_index: wrote research/todo-index.json (2138976 B) and research/todo-index.md (1280382 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569

$ target/debug/todo_index --root . --check
todo_index: OK

$ target/debug/todo_lint --root .
todo_lint: OK TODO.md=99999 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

## 2. Generic root-state dump in `tools/bridge_fwd_mont.ml`

Added in the `FWD_WORD_STANDALONE` block (and the `solve_residual` split point,
outside the extracted selftest blocks):

- `fwd_root_dump_resolve`, `fwd_root_dump_select_path` and
  `fwd_root_dump_only`: opt-in via `TEKMERION_FWD_ROOT_DUMP` (empty/unset =
  no write) and `TEKMERION_FWD_ROOT_DUMP_ONLY=1` (stops the proof fail-closed
  with `FWD_ROOT_DUMP_ONLY` immediately after the dump, so a root-dump run does
  not build the branch tree).
- `fwd_dump_write_to` (shared bounded writer, returns whether the right file
  was written); `fwd_dump_refusal_to` now uses it. The existing safe-path guard
  was extended to refuse `research/sealed` and `proof-consultations.jsonl` in
  addition to `.py`/`.ml`, `ml_files`, `toplevel-thms`, `s2n-bignum`+`proofs`,
  `research/axis-a/observations`, `answer.fed`, `answer.txt`.
- In `solve_residual`, `root_branch = (extra = [])` and `root_dump_written` are
  per-attempt; immediately before the first `fwd_split_plan` call (after
  `try_binary_elimination ()` returns `None`), the root state is written with
  `~tag:"root_state"` using the same bounded `fwd_dump_render` format. No
  target, modulus, routine or atom name is inspected; refusal remains
  fail-closed.

Tests added: 4 selftest checks (root resolver unset/empty, root env override,
root writer bounded `root_state` file, root writer refuses protected
destination; protected guard extended checks) and a Rust structural test
`bridge_fwd_cert::root_state_dump_is_generic_guarded_and_before_first_split`.

## 3. Root dump production (Phase 2.2)

The development query statement was copied from the public ignored
`.bench/problems.json` (no sealed path opened); it is 639 bytes and has
sha256 `d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5`,
matching the recorded query digest. A development manifest under
`.bench/t11_137_root/harness-manifest.json` points at that copy and the
public `.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o` object; the committed
development spent manifest `research/receipts/t11_123_1-spent-dev-manifest.json`
was passed as before. The run used `tools/cap_rss.sh --policy reserve --cap 8G
--reserve 8G` with explicit timeout, one heavy run at a time; `free -g` before
the run (also `root_measurements/free_before_run.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          34          58           0          32          90
Swap:            125          93          32
```

Command (stdout/stderr verbatim in
`research/receipts/t11_137_2_root_measurements/root_run.out`):

```bash
tools/cap_rss.sh --timeout 600 --policy reserve --cap 8G --reserve 8G -- \
  env TEKMERION_FWD_ROOT_DUMP=/mnt/1tb_kingston/Tekmerion/.bench/t11_137_root/root_dump.txt \
      TEKMERION_FWD_ROOT_DUMP_ONLY=1 \
  target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query .bench/t11_137_root/query_arm.bignum_tomont_p384.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement .bench/t11_137_root/query_arm.bignum_tomont_p384.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest .bench/t11_137_root/harness-manifest.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_137_root/run_root --full-gc off --trace --skip-decoded \
  --objects 0 --top-relations 1 --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 480 --outer-timeout 540 --limb-width 6 \
  --out .bench/t11_137_root/root_run.json
```

Actual output (verbatim from `root_run.out`):

```text
mem_policy: policy=reserve exclusive_host=0 cap_bytes=8589934592 cap_kb=8388608 available_bytes=97310171136 available_kib=95029464 available_gib=90.627 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=17179869184 required_available_kb=16777216 max_safe_cap_bytes=88720236544 max_safe_cap_gb=82 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@6b1e70ed2278471f85d93bc58d777386.service cgroup_current_bytes=36205875200 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
tomont_memory_diagnosis: markers=4511 out=.bench/t11_137_root/root_run.json
tomont_memory_diagnosis: peak_marker=bridge:solve_residual:1 rss_kb=814908 gc_live_words=82806435 gc_heap_words=84130155 unique_nodes=19929 total_nodes=61800 sharing_ratio=3.101009
tomont_memory_diagnosis: tree_counters=outer_branches=3 branch_completions=2 split_nodes=0 max_binary_atoms_per_branch=2
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p2133862-i35655437.scope rss_cap_bytes=8589934592 rss_cap=8G rc=1 memory.max=8589934592 memory.swap.max=0 memory.peak_bytes=244834304 memory.peak_kb=239096 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=2133837 rc=1 sampled_group_peak_rss_kb=875220 max_process_vmhwm_kb=814908 elapsed_s=142.872 rlimit_as=disabled
```

The capture log shows the stop is our fail-closed diagnostic:

```text
ANSWER_EXCEPTION: Failure("FWD_ROOT_DUMP_ONLY")
===TACTIC EXCEPTION===
Failure("FWD_ROOT_DUMP_ONLY")
```

Root dump (`research/receipts/t11_137_2_root_measurements/root_dump.txt`, copy
at `tests/fixtures/t11_137_2/root_dump.txt`): 39,981 bytes, sha256
`25ec30051261005e8bdbc97f50884c882812fdd69c203ac1f0f7e96137a97d4c`, header and
line counts:

```text
n_atoms=297 n_rows=262 n_bounds=594 bad=2 split=2 forced=42 tag=root_state
```

`split_nodes=0` in the capture counters confirms this state was dumped before
the first split. The run produced no verdict (`verdict_checked=False`, rc=5)
and no sealed path was read.

## 4. Exact mod-p solve on the root dump (Phase 2.3) — FAIL witness

Commands (capped, one at a time; verbatim JSON in `root_modular_raw.json` and
`root_joint_raw.json`):

```bash
tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode modular research/receipts/t11_137_2_root_measurements/root_dump.txt
tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode joint   research/receipts/t11_137_2_root_measurements/root_dump.txt
```

### `--mode modular` (262 dump rows)

```json
{
  "closed": false,
  "status": "not_in_row_span_mod_candidate_modulus",
  "rows": 262,
  "basis": 203,
  "remainder_nonzero_count": 14,
  "remainder_complete": true,
  "first_remainder": {
    "atom": 189,
    "name": "&(val sum_s32)",
    "remainder_coefficient_centered": "340282367000166625977638945021017194497",
    "remainder_coefficient_mod_modulus": "340282367000166625977638945021017194497"
  }
}
```

### `--mode joint` (288 working+derived rows; 24 word rows + 1 elimination row + 1 forced row)

```json
{
  "modular_closure_direct": {
    "status": "not_in_row_span_mod_candidate_modulus",
    "closed": false,
    "rows": 288,
    "basis": 228,
    "remainder_nonzero_count": 1,
    "remainder_entries": [
      {
        "atom": 1302,
        "name": "<unknown atom 1302>",
        "remainder_coefficient_centered": "-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049",
        "remainder_coefficient_mod_modulus": "39402006178046490282222480971336136560036437859448742249152197921975366975659558169573418429548890804718170665910270"
      }
    ]
  },
  "criterion": {
    "met": true,
    "modular_closure_direct_met": false,
    "unsplit_zero_bad_binary_atoms": true,
    "unsplit_constant_divisible_by_modulus": true
  },
  "result": {
    "status": "no_bad_binary_atoms",
    "final_residual_bad_binary_count": 0,
    "final_residual_bad_atoms_count": 2,
    "final_residual_constant_bad": false,
    "final_residual_divisible": false,
    "unsplit_met": true
  },
  "rows_summary": {
    "initial_dump_rows": 262,
    "final_rows": 288,
    "derived_rows_added": 24,
    "elimination_rows_added": 1,
    "forced_rows": [
      {"atom": {"atom": 80, "name": "&(bitval carry_s48)"}, "forced_value": "0", "added_row": true}
    ]
  }
}
```

**Root experiment result: FAIL as a single modular-closure certificate.**
Neither the raw 262-row system nor the 288-row working+derived system closes
mod p. The joint mode's `criterion.met=true` is only the weaker unsplit
diagnostic (`0` bad binary atoms and a divisible constant); its own
`modular_closure_direct.closed=false` and `final_residual_divisible=false`.
The exact missing fact is the single remainder atom `1302`,
`&synthetic rem_32(sum_s37)`, with centered coefficient
`-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049`
(mod p: `39402006178046490282222480971336136560036437859448742249152197921975366975659558169573418429548890804718170665910270`).
The root state does not disappear into one certificate on this snapshot; the
35+ branch tree hypothesis is not confirmed. (The raw modular mode reports 14
remainders, first at atom 189 `&(val sum_s32)` with coefficient
`340282367000166625977638945021017194497`; all 14 are in
`root_modular_raw.json`.)

## 5. Row trace (Phase 2.4): saved rows 319 and 320, and root equivalents

### Saved-dump derived system (322 rows)

Row-id ordering from the saved dump (`joint_raw.json`): initial dump rows
`0..291` (292); 24 derived word rows `292..315` (6 low-half mask entries each
add a quotient/remainder row plus a mask relation row, then 12
quotient/remainder rows); joint elimination round 0 adds rows `316, 317, 318`;
then `joint_pin_forcing` appends two forced rows:

| row | statement | origin in `joint_raw.json` | multiplier in 22-row certificate |
|---:|---|---|---|
| 319 | `1 * &(bitval carry_s48) + 0 = 0` (i.e. `carry_s48 = 0`) | `rows_summary.forced_rows[0]`: atom 79 `&(bitval carry_s48)`, forced value `0`, method "bounded interval propagation contradiction on a binary bound 0..1 atom", `added_row: true` | `-9173994461824299010522373498813326057016707842064142870855392903561812018905262760116949630663922240454656` |
| 320 | `1 * &(bitval carry_s36) + 0 = 0` (i.e. `carry_s36 = 0`) | `rows_summary.forced_rows[1]`: atom 72 `&(bitval carry_s36)`, forced value `0`, same method, `added_row: true` | `-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049` |

These are the only two rows among the 22 certificate rows whose id exceeds
292; rows `70,71,72,78,79,91,96,98,115,116,117,125,126,135,137,168,181,220,223,225`
are original dump rows. The saved-dump final residual still contains atom 72
(`carry_s36`) with bounds `0..0`; atom 79 was eliminated through row 319.

**Kernel-proof status (honest):** neither row 319 nor row 320 has a recorded
per-atom kernel theorem from the live run. Run3 reached the split-depth refusal
at depth 4 before the bridge's pin-forcing/probe path ran for these atoms; the
saved dump's `forced` list contains 81 other atoms, not atoms 79/72. The bridge
does have generic kernel-producing machinery for exactly this inference:
`fwd_try_prove_binary_force` invokes `fwd_cert_interval_contradiction`
(`fwd_cert_int_plan` + guarded linear certificate) and
`fwd_cert_force_value_from_contradiction` (using kernel theorem
`FWD_INT_BINARY_CASES`, proved by `INT_ARITH`), with fallback
`fwd_try_force_atom`/`fwd_forced_eqs` through `fwd_prove_imps` (guarded linear
certificate, no new axioms). The HOL selftest verifies the generic mechanism:
checks `int_plan: infeasible pin yields contradiction plan`,
`int_contra: infeasible pin yields negation theorem`,
`int_contra: hypotheses drawn from inputs`, `int_contra: stamps bounded`,
`int_force: derives forced binary value`, `int_force: hypotheses drawn from
inputs`, `int_force: stamps bounded`, and `word: FWD_INT_BINARY_CASES closed`
/ `stamps bounded`. That verifies the generic lemmas/rules on synthetic rows,
not these two dump atoms; therefore rows 319/320 are **kernel-replayable in
principle but not yet kernel-proved for these atoms**, and the saved-dump
certificate is not yet a kernel proof (its validity cannot exceed the validity
of the combined rows).

### Root-dump equivalent derived rows

Root joint (`root_joint_raw.json`) has initial rows `0..261` (262), derived
word rows `262..285` (24), elimination row `286` (source rows 95 and derived
row 269, origin `derived:low_half_mask_relation:245`), and forced row `287`
(atom 80 `&(bitval carry_s48) = 0`). There is no `carry_s36` forced row in the
root snapshot. The root remainder atom `1302` is
`&synthetic rem_32(sum_s37)`, created by the low-half mask derivation for
`x_atom` 194 `&(val sum_s37)` (bounds `0..1`); derived row 269 is
`&(val (word_and (word 4294967295) sum_s37)) - &synthetic rem_32(sum_s37) = 0`.
Thus the root failure is in the same synthetic low-half family, not in an
unproved original atom; the corresponding kernel lemma
`FWD_VAL_MASK_LOW_HALF_SYM` / `FWD_VAL_DIVMOD_SUBWORD` exists and is selftest
checked, while the forced elimination step at root still has no live kernel
theorem in this diagnostic run.

## 6. Kernel replay (Phase 2.5): recipe and remaining blocker

The linear replay is short and search-free once the certificate multipliers
are supplied by the solver:

1. Each row is already a kernel theorem whose linear form is `row_form_i`
   (the bridge's `bridge_lf_row_of_thm`).
2. Multiply row theorem `i` by its integer multiplier `m_i` using the existing
   `fwd_eq_scale` and add the resulting equalities using `fwd_eq_add` /
   `fwd_combine_theorems` (already in the bridge, integer weights only).
3. Form `comb_form = sum m_i * row_form_i`; compute
   `residual_form = target_form - comb_form`; check every coefficient and the
   constant are integers divisible by `p` (the Rust certificate already
   guarantees this) and form the integer quotient `q_form = residual_form / p`.
4. The existing close then uses `q_int_tm = bridge_lf_term q_form` and
   `want_int_tm = (left_int = p * q_int_tm + w_int)`, proving it from the
   combined row theorem via the guarded linear certificate; the final
   `fwd_quotient_signed`/`FWD_MOD_UNIQ_CURRY` step gives the modular
   conclusion.

**Remaining blocker (not faked):** the OCaml bridge has no call site that
consumes the Rust modular-closure certificate; live wiring is part of
`T11.135.1` (and none of the recorded runs emitted a per-atom kernel proof for
rows 319/320). Therefore no kernel verdict or kernel-checked divisibility
claim is made here. The replay is a linear combination with no search, but it
is not yet executed in a kernel session on the saved or root certificates.

## 7. Tests and selftest (Phase 2.6)

Preflight `free -g` before the selftest and tests (`free_before_selftest.txt`,
`free_before_tests.txt`): `available 90 GiB` (16G cap preflight allowed).

Selftest (`selftest.out`):

```text
$ tools/cap.sh --timeout 400 16G -- bash tests/bridge_fwd_cert_selftest.sh
cap.sh: preflight memory available_gb=90 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=343 failures=0)
cap.sh: group=2149506 rc=0 sampled_group_peak_rss_kb=276160 max_process_vmhwm_kb=307224 elapsed_s=66.774
```

Rust tests (`targeted_tests.txt`):

```text
$ tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_137_2_modular_closure_solve
running 5 tests
test t11_137_2_dump_matches_saved_digest_and_receipt_copy ... ok
test t11_137_2_joint_modular_closure_certificate_verifies_independently ... ok
test t11_137_2_modular_closure_has_no_target_modulus_or_atom_name_special_cases ... ok
test t11_137_2_modular_mode_fails_closed_with_exact_remainder ... ok
test t11_137_2_root_dump_matches_receipt_and_fails_closed_with_exact_remainder ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 3.47s

$ tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_131_8d_python_test_batch bridge_fwd_cert
running 17 tests
test bridge_fwd_cert::root_state_dump_is_generic_guarded_and_before_first_split ... ok
... (all 17 bridge_fwd_cert tests ok)
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 178 filtered out; finished in 0.02s
```

The new root fixture test asserts the root dump digest (39,981 B), header,
`--mode joint` fail-closed remainder (atom 1302 exact coefficient), and
`--mode modular` fail-closed 14 remainders / rows 262 / basis 203.

## 8. Files changed

- `tools/bridge_fwd_mont.ml` — bounded generic root-state dump before the
  first split, env opt-in, stop-after-root-dump fail-closed mode, protected
  path guard extended, shared bounded writer.
- `tests/bridge_fwd_cert_selftest_driver.ml`,
  `tests/bridge_fwd_cert_selftest.sh` — 4 new root-dump/guard checks and tokens.
- `tests/t11_131_8d_batch/bridge_fwd_cert.rs` — new structural root-dump test.
- `tests/t11_137_2_modular_closure_solve.rs`,
  `tests/fixtures/t11_137_2/root_dump.txt` — root-dump regression test/fixture.
- `research/receipts/t11_137_2_root_and_rows.md` and
  `research/receipts/t11_137_2_root_measurements/*` — this receipt and raw
  outputs (largest blob 220,448 B, well under 8 MiB).
- `TODO.md`, `research/todo-index.json`, `research/todo-index.md`,
  `README.md`, `CHANGELOG.md` — intake, progress and concise docs updates.

## 9. Blockers / limitations

- Root modular closure failed with the exact remainder above; no single
  certificate was obtained at the root snapshot.
- Rows 319/320 have no recorded per-atom kernel proof; only the generic
  bridge proof machinery and its synthetic selftest are verified.
- Live wiring of the modular solver into the OCaml bridge and the kernel replay
  remain blocked on `T11.135.1`; no kernel verdict is claimed.
- No protected/sealed path was read or modified; no sealed spend occurred; no
  commit or push was performed; no Python was invoked.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
