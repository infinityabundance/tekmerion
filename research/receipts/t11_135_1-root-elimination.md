# T11.135.1 — Root and per-split elimination for development `tomont_p384`

Repository: `/mnt/1tb_kingston/Tekmerion`, branch `staging`, start HEAD
`17da31a1b75567bb17035ee2c40555a18cb4ec87`. Work is in the current working
tree; nothing was committed or pushed in this task. This is development /
diagnostic work only: no sealed verdict, no coverage/admission change.

Measurement evidence: `research/receipts/t11_135_1-measurements/`.

## Files changed or created in the working tree

- `src/tools/branch_explain.rs` — joint binary elimination mode over every
  binary column, generic one-hot select-pair detection, carries-first /
  select-flags-last target ordering, exact `2^32` quotient/remainder and
  low-half mask remainder refinement rows/bounds, pin forcing, per-select-flag
  split evaluation and direct modular-closure reporting.
- `src/bin/branch_elim.rs` — `--mode joint`, `--no-joint-word-rows`,
  `--no-joint-flag-splits`, `--no-joint-pin-forcing` options wired to the
  native explainer (no Python, no new crate dependency).
- `tools/bridge_fwd_mont.ml` — removed `FWD_WC_TEL_2` and `FWD_WC_TEL_3`;
  added generic `FWD_WORD_AND_MASK_SUBWORD`, `FWD_VAL_MASK_LOW_HALF`,
  `FWD_VAL_MASK_LOW_HALF_SYM`; added structural `fwd_elim_one_hot_row` /
  `fwd_elim_pair_atoms`, `fwd_elim_target_order`, `fwd_elim_mask_exponent`;
  generic low-half mask linearisation and quotient/remainder rows; general
  all-binary elimination now runs ahead of split planning at the root and at
  every split point (inside `solve_residual`, before `fwd_split_plan` and
  before `split_cands` handling); splits prefer remaining select-flag
  candidates and stay bounded by `fwd_split_limit = 4` with fail-closed
  refusal.
- `src/tools/tomont_memory_diagnosis.rs` — `tree_counters` parsed from actual
  markers (`outer_branches`, `branch_completions`, `split_nodes`,
  `max_binary_atoms_per_branch`), `bridge:split:node` trace patch, unit test
  `tree_counters_from_markers_are_derived_not_invented`.
- `tests/bridge_fwd_cert_selftest_driver.ml` / `tests/bridge_fwd_cert_selftest.sh`
  — selftest token/check updates for the new lemmas and structural helpers;
  removed `FWD_WC_TEL_2`/`FWD_WC_TEL_3` tokens; synthetic add/sub/select-pair,
  target-ordering, mask-exponent and bounded-cap checks.
- `tests/t11_134_14_branch_elim.rs` — two T11.135.1 tests added (6 total).
- `research/rust-port-acceptance-matrix.json` — regenerated with
  `port_acceptance --root . --write` because the Python runtime gate's
  scanned line count changed from 12500 to 12504 when the Rust tool changed;
  subsequent `--check` passes.
- `research/receipts/t11_135_1-root-elimination.md` and
  `research/receipts/t11_135_1-measurements/*` — this receipt and raw outputs.

No `.py` file was created, edited, renamed or deleted.

## 1. Offline refined joint-binary experiment

Tool: `./target/debug/branch_elim --mode joint <dump>` (JSON; `--human` for
the summary shown below). All three dumps were read from their committed
locations; the parsed dumps had 64-bit word width and 18 derived word-row
entries each: 12 exact quotient/remainder rows (`q = sum div 2^32`,
`r = sum mod 2^32`, `0 <= r < 2^32`, `sum = 2^32*q + r` style) and 6 generic
low-half mask remainder rows. Derived rows added before elimination: 24 each.
All numbers below are from the JSON files in the measurements directory;
dumps' SHA-256 in `dump_sha256.txt`.

Success criterion used here: **zero bad binary atoms and residual constant
divisible by the candidate modulus in every active select-flag split case**
(or unsplit). This is an offline diagnostic criterion, not a claim that the
branch's full modular closure is proved: the residual still contains synthetic
quotient/remainder terms (which are not original binary atoms), so
`modular_closure_direct.closed = false` for all three dumps.

| dump | width | derived entries/rows | rounds | elimination rows added | final bad binary | final bad atoms | constant bad | unsplit met | active flag split cases | modular closure |
|---|---:|---:|---:|---:|---:|---:|---|---|---|---|
| `run11_dump.txt` (branch 53) | 64 | 18 / 24 | 2 | 26 | 0 | 2 synthetic (`rem_32(sum_s157)`, `quo_32(sum_s157)`) | false | true | pair 275 (value 0/1), pair 277 (0/1): all met; pair 276 inactive | closed=false (`not_in_row_span_mod_candidate_modulus`, basis 258, remainder 1) |
| `branch19_dump.txt` | 64 | 18 / 24 | 2 | 32 (31 + 1, then `bounded_row_cap`) | 0 | 4 synthetic (`rem/quo_32(sum_s127)`, `rem/quo_32(sum_s37)`) | false | true | pair 244 (0/1), pair 245 (0/1): all met; pairs 246, 247 inactive | closed=false (basis 237, remainder 2) |
| `tests/fixtures/t11_131_7i/run7_dump.txt` | 64 | 18 / 24 | 2 | 25 | 0 | 4 synthetic (`rem/quo_32(sum_s157)`, `rem/quo_32(sum_s37)`) | false | true | pair 277 (0/1): all met; pairs 278, 279 inactive | closed=false (basis 253, remainder 2) |

### Per-dump detail

**run11 / branch 53** (`run11_joint.json`, `run11_joint.human.txt`):

- Initial residual: 12 bad binary (all bitvals), 16 bad atoms, constant good.
- Round 0: 18 target columns, 44 relevant rows, rank 18, left nullity 26,
  26 rows added (not capped).
- Round 1: status `no_bad_binary_atoms`; 0 bad binary, 2 bad atoms
  (`&synthetic rem_32(sum_s157)`, `&synthetic quo_32(sum_s157)`),
  `constant_bad=false`, `divisible=false`.
- `mode=joint` result: `rows_added_total=26`, `rows_summary` initial 305 /
  final 355 rows, derived rows 24.
- Select-flag split cases: pair 275 flag `&(bitval carry_s187)` with partner
  `&(bitval carry_s198)`, values 0 and 1, both `final_residual_bad_binary_count=0`,
  `constant_bad=false`, criterion met; pair 276 (`carry_s108`/`carry_s97`)
  skipped fixed pair; pair 277 flag `&(bitval carry_s37)` with partner
  `&(bitval carry_s48)`, values 0 and 1, both criterion met.
- `pin_forcing_events`: none.
- `modular_closure_direct`: available, basis dimension 258, closed=false,
  remainder nonzero count 1, status `not_in_row_span_mod_candidate_modulus`.

**branch 19** (`branch19_joint.json`, `branch19_joint.human.txt`):

- Initial residual: 12 bad binary, 13 bad atoms, `constant_bad=true`.
- Round 0: 20 target columns, 51 relevant rows, rank 20, left nullity 31,
  31 rows added.
- Round 1: 10 target columns, 34 relevant rows, rank 10, left nullity 24;
  `bounded_row_cap` at global cap 32 with 1 row added, combinations capped.
- Two pin-forcing events (bounded interval propagation contradiction on a
  binary bound 0..1 atom): `&(bitval carry_s138) = 0` and
  `&(bitval carry_s48) = 0`, each with a row added.
- Final residual: 4 bad atoms, all synthetic (`rem/quo_32(sum_s127)`,
  `rem/quo_32(sum_s37)`), 0 bad binary, constant good, `divisible=false`.
- Result after the summary accounting fix: 2 rounds, `rows_added_total=32`
  (matches `rows_summary.elimination_rows_added=32`; initial 264 / final 322
  rows).
- Select-flag split cases: pair 244 (`carry_s187`/`carry_s198`) values 0/1
  met; pair 245 (`carry_s157`/`carry_s168`) values 0/1 met; pairs 246, 247
  skipped fixed pairs.
- `modular_closure_direct`: basis 237, closed=false, remainder nonzero count 2.

**run7** (`run7_joint.json`, `run7_joint.human.txt`):

- Initial residual: 8 bad binary, 9 bad atoms, `constant_bad=true`.
- Round 0: 14 target columns, 39 relevant rows, rank 14, left nullity 25,
  25 rows added.
- Round 1: status `no_bad_binary_atoms`; 0 bad binary, 4 synthetic bad atoms,
  constant good, `divisible=false`; final 350 rows (initial 301).
- Select-flag split cases: pair 277 (`carry_s187`/`carry_s198`) values 0/1
  both met; pairs 278, 279 skipped fixed pairs.
- `modular_closure_direct`: basis 253, closed=false, remainder nonzero count 2.

### Control: no low-half word rows on run11

`run11_joint_no_word_rows.json` (`--mode joint --no-joint-word-rows`):
status `bounded_row_cap`, 3 rounds, 32 rows added, `criterion_met=false`,
final bad binary count 1 = atom 63
`&(val (word_and (word 4294967295) sum_s157))` (bounds 0..1). This confirms
the generic low-half mask refinement is required to remove atom 63; it is not
supplied by the carry-column elimination alone.

## 2. Atom 63 and the live run13 path

Atom 63 in the branch-53 dump is
`&(val (word_and (word 4294967295) sum_s157))`, bounds 0..1 — a 32-bit mask /
low-half row, not the `word_ushr ... 32` shift. The failure of the control
above is exactly because this atom is a `val (word_and ...)` term, not a
`bitval` term, so the carry/quotient-refinement rows alone do not remove it.
The new generic mask linearisation recognizes a constant `word (2^k - 1)`
operand structurally (`fwd_elim_mask_exponent`), applies
`FWD_WORD_AND_MASK_SUBWORD` / `FWD_VAL_MASK_LOW_HALF(__SYM)` to relate the mask
atom to `word_subword x (0,k)`, and adds the exact quotient/remainder subword
identity (`FWD_VAL_DIVMOD_SUBWORD`). This removes atom 63 without splitting
on it (offline: 0 bad binary in round 1 with word rows; 1 bad binary without).

How the old stage-B live run (`run13`) passed branch 53 despite the offline
"does not close" control: evidence is in
`live_run13_branch53_markers.txt` (from `.bench/t11_134_14/run13/capture.log`).
The 53rd `bridge:entry` is at line 222896 and the next entry at 232831; within
that branch `solve_residual` bad counts stream `27 -> 26 -> 17 -> 16 -> 10 -> 1`
and, after a re-entry/tight sequence, `25 -> 16 -> 15`, then `2`, then `1`,
then `done`; the capture log has no `FWD_SPLIT_LIMIT`, no `ANSWER_EXCEPTION`,
no `FWD_WORD_OP_REFUSED`. Old `capture/sealed.ml` (the stage-B answer) had
`split_cands` filter accepting any residual bad atom with table bounds 0/1
(line 12565) and `split_req := Some (a, lo_th, hi_th)` (line 12674). Since
`fwd_split_plan` only selects `int_of_num(bitval _)` and returns `"none"` when
there are no such bits, a sole 0..1-bound non-bitval atom such as atom 63
falls through to the general `split_cands` fallback and is split; after that
split one branch can reach 0 bad binary atoms and close. **Caveat:** the live
capture log records marker labels and counts only; it does not log per-atom
term names (`word_and`/`carry_s156` string hits in `capture.log` are 0).
Atom 63's identity on the live path is therefore an inference from the
dump/control plus the code path, not a directly logged term name. The new
bridge avoids relying on splitting a mask atom at all by deriving its low-half
row generically.

## 3. Bridge implementation and selftest

Implementation in `tools/bridge_fwd_mont.ml`:

- General binary-column elimination (`fwd_eliminate_binary_rows`,
  `FWD_ELIM_MUL_CANCEL`, `fwd_elim_normalize_row`, bounded by
  `fwd_elim_max_columns`, `fwd_elim_max_rows`, `fwd_elim_max_added`,
  `fwd_elim_max_rounds`, `fwd_elim_max_total_rows`) is called from
  `solve_residual` before `fwd_split_plan` and before `split_cands`/probe
  splitting at the root and at every split recursion. `elim_base_residual`
  captures the first residual target so later derived rows compose on the
  reduced target; soundness is preserved because every step is an integer row
  combination of proved theorems.
- Structural one-hot pair detection (`fwd_elim_pair_atoms`) inspects row shape
  (`int_of_num (bitval _)` atoms with `+1/+1/-1` constant) with no atom names
  or target/modulus/literal special cases; `fwd_elim_target_order` orders
  carries first and select flags last. Elimination targets all bad binary
  atoms plus select atoms; splits select a remaining candidate with
  `fwd_split_limit = 4` and fail closed with `FWD_SPLIT_LIMIT` when
  caps/levels/limits are exhausted.
- Generic mask exponent detection `fwd_elim_mask_exponent` recognizes
  `word (2^k - 1)` for `1 <= k <= bits`; the linearisation adds no axioms and
  every derived row is constructed from proved lemmas through
  `fwd_norm_word_th` / `fwd_row_add_row`. `FWD_WC_TEL_2` and `FWD_WC_TEL_3`
  were removed; the selftest token list and driver lemma list were updated,
  and the `tests/t11_131_8d_batch/bridge_fwd_cert.rs` structural tests check
  behaviour rather than old names.
- `tools/bridge_fwd_mont.ml` `solve_residual` still fails closed on caps,
  refused word operations, uncertifiable atoms and over-limit splits; no new
  axioms or trusted verdict path were added.

Selftest command and actual output
(`selftest_final.out`):

```bash
tools/cap.sh --timeout 300 4G -- bash tests/bridge_fwd_cert_selftest.sh
```

```text
cap.sh: preflight memory available_gb=110 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=276 failures=0)
cap.sh: group=3469550 rc=0 sampled_group_peak_rss_kb=273680 max_process_vmhwm_kb=304992 elapsed_s=66.733
```

## 4. Development `tomont_p384` run (new bridge, fresh workdir)

`free -g` before the run (`free_before_dev_run.txt`): total 125, used 13,
free 107, available 112 GiB; disk 25G available. The run used the validated
aggregate cgroup mechanism (`cap_rss.sh --policy reserve --cap 8G --reserve 8G`),
one heavy session at a time, with a fresh workdir and output path. The phase
answer was generated from the updated `target/debug/emit` (the default
`target/release/emit` is older than the bridge change, so `--emit
target/debug/emit` was passed explicitly; `target/debug/emit` mtime is newer
than `tools/bridge_fwd_mont.ml`). The pinned answer path was passed only as a
flag and never read (`pinned_answer.text_read=false`).

Exact command (wrapper stdout/stderr in `dev_run.out`):

```bash
tools/cap_rss.sh --timeout 3000 --policy reserve --cap 8G --reserve 8G -- \
  target/debug/tomont_memory_diagnosis \
  --emit target/debug/emit \
  --workload tomont_p384_trace --kind spent \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm --op tomont \
  --query research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --spent-manifest research/receipts/t11_123_1-spent-dev-manifest.json \
  --workdir .bench/t11_135_1/run_t11_135_1 \
  --full-gc off --trace --skip-decoded --objects 0 --top-relations 1 \
  --cap 8G --policy reserve --reserve 8G \
  --inner-timeout 2800 --outer-timeout 2850 --limb-width 6 \
  --pinned-answer .bench/t1111185/emission/answer.txt \
  --out .bench/t11_135_1/tomont_p384_run.json \
  > research/receipts/t11_135_1-measurements/dev_run.out 2>&1
```

Actual wrapper / diagnosis output (verbatim from `dev_run.out`):

```text
mem_policy: policy=reserve exclusive_host=0 cap_bytes=8589934592 cap_kb=8388608 available_bytes=120738770944 available_kib=117908956 available_gib=112.447 reserve_bytes=8589934592 reserve_kb=8388608 margin_bytes=8589934592 margin_kb=8388608 required_available_bytes=17179869184 required_available_kb=16777216 max_safe_cap_bytes=112148836352 max_safe_cap_gb=104 psi_some_avg10=0.00 psi_full_avg10=0.00 psi_full_max=10.00 psi_some_max=50.00 psi_state=ok cgroup_v2=yes cgroup_memory_controller=yes cgroup_path=/user.slice/user-1000.slice/user@1000.service/app.slice/app-dev.zed.Zed@756238889e28472b9199ac687ab1381f.service cgroup_current_bytes=6393450496 cgroup_effective_max=max containment=cgroup_only swap_active=yes swap_devices=/dev/zram0 lock_state=not_checked lock_detail=none heavy_threshold_bytes=1073741824 heavy_competitors=0 heavy_pids=none baseline_pids=none exclusive_intent=none verdict=allow reason=ok blockers=none
cap.sh: cgroup-only mode: RLIMIT_AS is NOT applied (memory is enforced by the outer cgroup v2 memory.max)
tomont_memory_diagnosis: markers=119172 out=.bench/t11_135_1/tomont_p384_run.json
tomont_memory_diagnosis: peak_marker=bridge:prove_bound:0:2:entry rss_kb=1098880 gc_live_words=86952177 gc_heap_words=93898354 unique_nodes=0 total_nodes=0 sharing_ratio=0.0
tomont_memory_diagnosis: tree_counters=outer_branches=33 branch_completions=32 split_nodes=40 max_binary_atoms_per_branch=34
tomont_memory_diagnosis: verdict_checked=False run_rc=5
cap_rss.sh: cgroup=/user.slice/user-1000.slice/user@1000.service/app.slice/run-p3248190-i24206217.scope rss_cap_bytes=8589934592 rss_cap=8G rc=1 memory.max=8589934592 memory.swap.max=0 memory.peak_bytes=4259205120 memory.peak_kb=4159380 memory.events.max=0 memory.events.oom=0 memory.events.oom_kill=0 memory.events.oom_group_kill=0 rss_log=none rss_samples=0 rss_sampler_rc=na decision=none rlimit_as=unlimited
cap.sh: group=3248165 rc=1 sampled_group_peak_rss_kb=4088328 max_process_vmhwm_kb=4071580 elapsed_s=2500.478 rlimit_as=disabled
```

No OOM occurred (`memory.events.oom=0`, `oom_kill=0`); peak cgroup memory
for the outer run was 4,259,205,120 bytes (compilation + kernel), inner capture
cgroup peak in the JSON was 1,533,374,464 bytes. Metadata (`tomont_p384_run.json`
is 442,358,108 bytes and remains in ignored `.bench/`): schema
`tekmerion.tomont-memory-diagnosis/v1`, emitter sha256
`a23808a017d2a965e9e433f050e8f2df085f11ab44d37989dbb03ef8ad639237`,
phase answer sha256 `3a645c684fc13b778a524d6875fdb7768cda87f17f7b2691d383b2682b73043e`
(583,026 bytes), patched answer sha256
`76f6bc5954a1d8c85201ea91fad5ca8cd8d0ffa8dadaa951d0a8541b9c721059`,
query sha256 `d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5`,
object sha256 `ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da`,
pinned answer sha256 `7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`
(regenerated answer contains 7 hits for the new mask lemma names and 0 hits
for `FWD_WC_TEL`; sha256 file: `dev_run_sha256.txt`).

**Outcome: no kernel verdict; exact blocker is a fail-closed split refusal.**
`parsed.checked=false`, `parsed.verdict_line=null`, `meta.run.rc=5`,
`meta.run.wall_s=2458.53`. The transcript ends with:

```text
ANSWER_EXCEPTION: Failure("FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)")
===TACTIC EXCEPTION===
Failure("FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)")
```

The exception message's count is `fwd_split_plan`'s `bits` count (only
`int_of_num(bitval _)` terms) exceeding `fwd_split_limit=4`; the last
`bridge:solve_residual:bad_nonempty` marker on the final branch is 9, so 5 of
those residual bad atoms are `bitval` terms and the others are not selected by
`fwd_split_plan`. Marker summary (`dev_run_marker_summary.txt`):
entries=33, dones=32, split_nodes=40, before_linear=17, bad_nonempty histogram
(one 34, two 31/30/27, one 22, two 19/18, three 17/16/15, ...). Per-outer-branch
table (`dev_run_branch_table.tsv`): 32 branches completed; branch 33 did not
complete (`done=0`, 0 split nodes, max bad_nonempty=11). Note that
`summarize_tree_counters` computes `max_binary_atoms_per_branch=34` from the
maximum `bridge:solve_residual:bad_nonempty:N` marker in a branch; `bad` in
the bridge is the full residual non-divisible atom list before the binary
filter, so 34 is an upper bound on residual binary atom count per branch, not a
pure bitval count. The 40 split nodes and 33 outer branches are direct marker
counts.

Progress versus the prior stage-B run13: old run13 capture log has 59
`bridge:entry` and 58 `bridge:done` markers, 0 split-node markers (the stage-B
bridge had no split-node trace), and hit inner timeout at 2800 s / outer 3000s;
the new run has 33 outer branches and 32 completions, 40 split nodes, and
terminates in 2458.5s by the explicit 5-bitval refusal rather than timeout.
The branch count fell (59 to 33) and tree runtime fell, but the development row
is **not closed** and no verdict is claimed.

## 5. Tests run (actual counts)

- `tomont_memory_diagnosis::tests` under `tools/cap.sh --timeout 900 8G -- env
  CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_TEST_CODEGEN_UNITS=16
  CARGO_PROFILE_TEST_OPT_LEVEL=0 cargo test -j1 --offline --lib
  tomont_memory_diagnosis::tests`: **5 passed, 0 failed** (`tomont_unit_tests.out`).
- `t11_134_14_branch_elim` and `t11_134_14_branch_explain` under the same
  capped test profile: **6 passed, 0 failed** and **6 passed, 0 failed**
  (`rust_branch_tests.out`), including the new T11.135.1 tests for joint
  elimination, exact q/r/low-half rows, select-flag split criterion and
  determinism.
- `t11_131_8d_python_test_batch bridge_fwd_cert` under the same capped test
  profile: **15 passed, 0 failed** (`rust_bridge_cert_tests.out`); the batch
  was not modified.
- `tests/bridge_fwd_cert_selftest.sh`: `BRIDGE_FWD_CERT_OK checks=276
  failures=0` (fresh run above).

The cargo commands used `-j1`, `--offline`, and bounded caps; the last
`cargo build --bin branch_elim` used `CARGO_PROFILE_DEV_DEBUG=0
CARGO_PROFILE_DEV_CODEGEN_UNITS=16` under `tools/cap.sh --timeout 900 8G`.

## 6. Governance and resource checks

- `./target/debug/schema_conformance --root . --json` (exit 0):
  `"ok":true`, `breaking_changes:0`, `additive_changes:0`, 50 schemas; text
  `schema_conformance: ok (50 schema(s), breaking=0, additive=0)`
  (`schema_conformance.json`, `schema_conformance.txt`). No baseline update
  was needed.
- `./target/debug/port_inventory --check`:
  `PORT_INVENTORY_CHECK_OK files=322 bytes=9163054 lines=222794
  json_bytes=539247 markdown_bytes=51091`.
- `./target/debug/port_acceptance --root . --check`:
  `PORT_ACCEPTANCE_CHECK_OK rows=322 ported=297 pending=25 json_bytes=1112175
  markdown_bytes=68348` after regenerating the stale matrix with
  `port_acceptance --root . --write` (`PORT_ACCEPTANCE_WRITE_OK rows=322
  ported=297 pending=25 ...`).
- `git --no-optional-locks status --porcelain -- '*.py'`: empty (0 lines).
- `wc -l research/axis-a/proof-consultations.jsonl`: `0`.
- Blob limit: 0 files over 8,388,607 bytes in
  `research/receipts/t11_135_1-measurements/` and
  `research/receipts/t11_135_1-root-elimination.md` after the receipt was
  written (`blob_threshold_final.txt`, `count=0`; this receipt is about 24 kB,
  measurements directory 1.4M). The large `.bench` run artefacts (run JSON
  442,358,108 B, capture.log 282,539,252 B, transcript 282,532,571 B) are
  ignored and referenced by path/sizes/sha256, not copied into evidence.
- `./target/debug/receipt_lint` after writing this receipt (exit 0,
  `receipt_lint_final.txt`): `receipt_lint: 0 offender(s), 36 corrected
  receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`. `receipt_lint`
  scans every `.md` in `research/receipts`, so this new receipt was included
  in the scan.
- `free -g` final (`free_final.txt`): total 125, used 13, free 106, available
  111 GiB; disk 23G available. No second heavy run was started after the
  development run.

### Pending retirement / `.py` note

`tests/test_bridge_fwd_cert.py` still mentions the removed names
`FWD_WC_TEL_2` and `FWD_WC_TEL_3` (lines 341, 342, 413). Per the brief, no
`.py` file was edited; that Python test is pending retirement (T11.135.6) and
was not run or claimed green here. The Rust structural test
`tests/t11_131_8d_batch/bridge_fwd_cert.rs` checks behaviour rather than
those names and passes in the batch above.

## 7. Unverified / blocked items (explicit)

- The development `tomont_p384` run did **not** produce a kernel verdict:
  `FWD_SPLIT_LIMIT: refusing to split 5 residual binary atoms (limit 4)` on
  the final branch after 33 outer branches / 40 split nodes. The offline
  criterion is met for the three dumps, but the live tree still has a branch
  with 5 `bitval` residual atoms, above the limit 4. No unsound or over-limit
  split logic was added; the fail-closed refusal stands.
- Offline full residual divisibility/modular closure is not proved:
  `final_residual.divisible=false` and
  `modular_closure_direct.closed=false` for run11, branch19 and run7; only
  the criterion "zero bad binary atoms and constant divisible by p" is
  satisfied, with synthetic quotient/remainder terms remaining.
- Atom 63's live identity in the old run13 log is inferred from code path and
  dump evidence, not directly logged as a term name (markers carry counts
  only); this qualification is stated in §2.
- `tests/test_bridge_fwd_cert.py` is pending retirement and still names
  `FWD_WC_TEL_2`/`FWD_WC_TEL_3`; it was not modified or run.
- `port_acceptance` matrix was regenerated (additive unchanged, scanned lines
  12504); the modified matrix is part of this working-tree change.
