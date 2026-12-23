# T11.137.2 — `sum_s37` root chase, forced-row status, and plan-only output-write gate

- **Task:** T11.137.2 follow-up (root `sum_s37` remainder; forced rows
  `carry_s48=0`/`carry_s36=0`) plus T11.118.20/T11.120.8/T11.118.13 review
  intake and the cheap plan-only output-word write check.
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD
  `bae7b3c8` (worktree left uncommitted; no commit or push performed).
- **Date:** 2026-12-23.
- **Scope:** `src/tools/branch_explain.rs` (remainder atom-name reporting),
  `src/tools/emit.rs` (generic plan-only output-write gate),
  `src/tools/cross_family_transfer.rs`/`src/bin/cross_family_transfer.rs` and
  its tests/fixtures receipt (scope wording plus re-frozen measurement),
  `tests/t11_137_2_plan_only_output_write_gate.rs`,
  `tests/t11_137_2_modular_closure_solve.rs`, `TODO.md`,
  `research/todo-index.*`, `README.md`, `CHANGELOG.md`, and this receipt plus
  raw measurements. No protected/sealed path was read, probed or spent; no
  sealed reserve was spent; no dependency was added; no kernel verdict is
  claimed.
- **Self-reported process deviation:** during this session one accidental
  shell probe `python3 --version` was typed while inspecting the environment.
  No Python code, script, test, fixture or measurement was run or relied on,
  and no `.py` file was read or edited; the probe is nevertheless a violation
  of `AGENTS.md` §11 and is reported rather than hidden.

Raw measurements are under
`research/receipts/t11_137_2_sum_s37_and_output_write_check_measurements/`.
Preflight `free -g` before the capped runs (`free_g.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          44          76           0           5          81
Swap:            125         122           3
```

## 1. Phase 1 — TODO and docs intake

`TODO.md` (99,822 bytes, limit 100,000) was updated and older progress notes
condensed to make room. Captured asks:

- **T11.137.2 progress:** root `sum_s37` chase result (enumerated atoms; no
  duplicate-name gap; free carry `carry_s36`; forced rows still unproved),
  with the receipt link.
- **T11.118.13 progress:** the 0/10 lemma-discovery negative came from small
  base-10/constructed examples; follow-up ask records feeding the engine the
  real 22-multiplier certificate and others like it (also noted in
  `research/receipts/t11_118_13_lemma_tidy.md`).
- **T11.118.20:** renamed to transfer **within linear carry arithmetic**
  (36 generated tasks in three related families, not cross-family); plan-only
  false-accept gap closed by the generic output-word gate; protocol/receipt/
  README/CHANGELOG wording updated; preregistration and measurement re-frozen.
- **T11.120.8:** the four asks to claim strict 262 — (a) check all 16
  byte-order rows through the kernel (only 4 sampled), (b) refreeze once
  (`emit.rs` changed today), re-emit, run official evaluator, then sealed
  replay and admission, (c) investigate the x86 kernel check's second attempt
  (kernel deterministic; record first failure next to pass), (d) `.bench`
  audit note mapping old `.bench/xcii39/spent-union.json` to committed
  `research/axis-a/spent-union.json`. The mapping note was added to
  `research/receipts/t11_120_8_byte_order_repair.md`; 17 rows remain, 8 need
  p384 `swlemma`/`mmlemma` (possibly supplied by mod-p solve work).
- `README.md` and `CHANGELOG.md` record the corrected transfer scope, the
  generic plan-only gate (`false_accepts 2→0`), the root chase conclusion,
  the forced-row kernel gap, the byte-order strict-262 conditions/17 rows,
  and the discovery-example explanation.

Verbatim TODO checks (`todo_check.txt`):

```text
todo_index: wrote research/todo-index.json (2138966 B) and research/todo-index.md (1280361 B); total=3634 open=2065 done=1569 active=110 open_backlog=1955 archive=1569
todo_lint: OK TODO.md=99822 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_index: OK
99822 TODO.md
```

## 2. Phase 2 — `sum_s37` root chase

### 2.1 Every atom built from `sum_s37`

Root dump (`atom_enumeration.txt`; saved dump has analogous ids
193/238/244/292 and synthetic 1301/1302):

| dump id | expression | root bounds | meaning |
|---:|---|---|---|
| 194 | `&(val sum_s37)` | `0..1` | the value |
| 239 | `&(val (word_and (word 18446744073709551614) sum_s37))` | `0..0` | mask `2^64−2` (clears bit 0; forced 239=0) |
| 245 | `&(val (word_and (word 4294967295) sum_s37))` | `0..1` | low 32-bit half (`word_and` mask `2^32−1`) |
| 293 | `&(val (word_xor (word_and (word 4294967295) sum_s37) sum_s37))` | `0..1` | high 32-bit half in place (`= 2^32·high`) |
| 1302 | `&synthetic rem_32(sum_s37)` | `0..4294967295` | synthetic low half (joint derived) |
| 1303 | `&synthetic quo_32(sum_s37)` | `0..4294967295` | synthetic high half/shifted down (joint derived) |

There are no `word_subword`/`word_ushr` atoms built from `sum_s37` in either
dump (those exist for the six other groups `sum_s113/143/173/23/53/83`).
Derived rows for this state:

- low-half mask row 269: `245 − 1302 = 0`
  (`derived:low_half_mask_relation:245`);
- quotient/remainder row (`quotient_remainder_row_added=true`):
  `194 − 2^32·1303 − 1302 = 0`;
- dump rows: `135`: `194 − 73 = 0`; `145`: `245 − 73 = 0`;
  `151`: `293 − 194 + 245 = 0`; `139`/`218`: `239 = 0`;
  `96`: `2^64·74 + 194 − 235 − 73 = 0`.

**Hypothesis test — duplicate 32-bit half under two names with no equality
row:** **FALSE.** The low 32-bit half appears as 245 (`word_and`) and 1302
(`synthetic rem_32`), and they already have the equality row 269. The high
32-bit half appears as 293 (in place) and 1303 (shifted down); their relation
`293 = 2^32·1303` is implied by rows 151, 269, the quotient/remainder row and
rows 135/145 (and 194=245 from 135/145). Adding the control row
`194 − 245 = 0` changes nothing in the row space (below). What remains is
genuinely the free binary carry `73` (`carry_s36`) via row 145: the residual's
remainder coefficient equals the residual's coefficient on 245, and
`245 = 73`. Separately, the derived synthetic bounds ignore `x_bounds`
(`sum_s37` is 0..1, so `rem_32` should be 0..1 and `quo_32` 0..0); this is why
the root joint diagnostic reports `unsplit` criterion `met=true` despite no
modular closure. Recorded as a generic bound-tightening opportunity, not a
naming fix.

### 2.2 Exact root solve (verbatim key JSON)

Commands (capped, one at a time):

```bash
tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode modular tests/fixtures/t11_137_2/root_dump.txt
tools/cap.sh --timeout 300 16G -- target/debug/branch_elim --mode joint   tests/fixtures/t11_137_2/root_dump.txt
```

`--mode modular` (262 dump rows; full JSON `root_modular_raw.json`):

```json
{
  "criterion": { "closed": false, "met": true },
  "result": {
    "closed": false,
    "closure": {
      "status": "not_in_row_span_mod_candidate_modulus",
      "rows": 262,
      "basis_dimension": 203,
      "remainder_nonzero_count": 14,
      "remainder_complete": true
    }
  }
}
```

`--mode joint` (288 working+derived rows; full JSON `root_joint_raw.json`):

```json
{
  "criterion": {
    "met": true,
    "modular_closure_direct_met": false,
    "unsplit_zero_bad_binary_atoms": true,
    "unsplit_constant_divisible_by_modulus": true
  },
  "modular_closure_direct": {
    "closed": false,
    "status": "not_in_row_span_mod_candidate_modulus",
    "rows": 288,
    "basis_dimension": 228,
    "remainder_nonzero_count": 1,
    "remainder_entries": [
      {
        "atom": 1302,
        "name": "&synthetic rem_32(sum_s37)",
        "remainder_coefficient_centered": "-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049",
        "remainder_coefficient_mod_modulus": "39402006178046490282222480971336136560036437859448742249152197921975366975659558169573418429548890804718170665910270"
      }
    ]
  },
  "rows_summary": {
    "derived_rows_added": 24,
    "elimination_rows_added": 1,
    "final_rows": 288
  }
}
```

Control adding `194 − 245 = 0` (row 262; `root_equality_control.json`):

```json
{
  "criterion": { "met": true, "modular_closure_direct_met": false },
  "modular_closure_direct": {
    "closed": false,
    "status": "not_in_row_span_mod_candidate_modulus",
    "rows": 290,
    "basis_dimension": 228,
    "remainder_nonzero_count": 1,
    "remainder_entries": [
      {
        "atom": 1302,
        "name": "&synthetic rem_32(sum_s37)",
        "remainder_coefficient_centered": "-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049"
      }
    ]
  }
}
```

**Result: FAIL as a single certificate; not a naming issue.** The same
remainder appears after adding the already-implied equality (row count rises
290, basis stays 228). As a diagnostic only, adding the assumed split branch
`73 = 0` (`row 262 c=0 73:1`; `root_force_carry_s36.json`) closes exactly:

```json
{
  "criterion": { "met": true, "modular_closure_direct_met": true },
  "modular_closure_direct": {
    "available": true,
    "closed": true,
    "status": "closed_by_exact_modular_row_combination",
    "rows": 289,
    "basis_dimension": 229,
    "multiplier_count": 3,
    "multipliers": [
      { "row_id": 145, "origin": "working_row:145", "multiplier": "-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049" },
      { "row_id": 262, "origin": "working_row:262", "multiplier": "-18347988930056559128807477245043301411016704418796095482270354795837312159473847658710047197143436307202049" },
      { "row_id": 288, "origin": "working_row:288", "multiplier": "-9173994461824299010522373498813326057016707842064142870855392903561812018905262760116949630663922240454656" }
    ],
    "certificate_verification": {
      "all_ok": true,
      "coefficients_checked": 20,
      "constant_divisible_by_modulus": true,
      "multipliers_are_integers": true,
      "recomputed_combination_identity": true,
      "residual_minus_combination_divisible_by_modulus": true,
      "row_indices_valid": true,
      "rows_checked": 289,
      "rows_valid": true
    }
  }
}
```

This is an assumption on a split branch, **not** a proof of the root state;
it confirms the obstruction is the free binary carry `carry_s36` (atom 73),
so the generic solve before splits should split on that carry rather than
search for a missing equality row.

### 2.3 Forced rows `carry_s48=0` and `carry_s36=0` — kernel status

Saved-dump forced rows (`saved_joint_raw.json`, rows 319/320 of the 322-row
certificate): atom 79 `&(bitval carry_s48) = 0` and atom 72
`&(bitval carry_s36) = 0`, each derived by the solver's bounded interval
propagation/pin forcing (`method: bounded interval propagation contradiction
on a binary bound 0..1 atom`).

**No kernel proof was produced for these two rows.** The generic mechanism
was exercised in the real kernel through the existing bridge selftest (capped,
`bridge_fwd_cert_selftest.txt`):

```text
$ tools/cap.sh --timeout 600 16G -- bash tests/bridge_fwd_cert_selftest.sh
OK: bridge_fwd_cert_selftest (#   BRIDGE_FWD_CERT_OK checks=343 failures=0)
cap.sh: group=2773624 rc=0 sampled_group_peak_rss_kb=276264 max_process_vmhwm_kb=307604 elapsed_s=66.647
```

That verifies the generic `fwd_cert_interval_contradiction` /
`fwd_cert_force_value_from_contradiction` mechanism on synthetic rows, not
these two dump atoms. Exact blocker and plan:

- The offline dump records atom display strings and linear rows, not the
  instantiated HOL terms (`bitval carry_s48`, `val sum_s48`, ...) and their
  row theorems against `bignum_tomont_p384_mc`; those exist only inside the
  live OCaml proof state. `tools/bridge_fwd_mont.ml` has render-only dump
  helpers and no replay-from-dump entry point; it was not edited (forbidden
  unless strictly required for this proof, and adding a replay path is a
  larger WIP change).
- In the live dev run3, the proof stopped at `FWD_SPLIT_LIMIT` depth 4 before
  `fwd_try_prove_binary_force` was reached for these atoms; the two rows were
  produced offline by the Rust `branch_elim` pin forcing. Reaching that state
  requires a fresh live dev `tomont_p384` proof run (run3: 3285.9 s, ~1.6 GB
  peak, command in `t11_137_2_root_and_rows.md`), not an offline step.
- Planned kernel replay when the live state is available: call
  `fwd_try_prove_binary_force rows tbl target 6` with the accumulated row
  theorems/bounds for atoms 79/72; it replays `fwd_cert_int_plan` through
  `fwd_guarded_int_arith` to obtain `~(target = pin)`, applies
  `FWD_INT_BINARY_CASES` via `fwd_cert_force_value_from_contradiction`, and
  yields `target = 0` whose hypotheses are the input rows/bounds and whose
  stamps lie in `[1;2;3]`. No fake verdict is recorded here.

## 3. Phase 3 — generic plan-only output-word write check

`src/tools/emit.rs` now computes a generic plan-only preflight refusal in the
decoded bignum builders and enforces it in both `emit_arm` and `emit_x86`
`--plan-only`:

- recovers the result pointer register from `C_ARGUMENTS` by ABI order (no
  task/routine/target/register-name special cases);
- tracks constant pointer offsets through decoded `mov`, `add`/`sub`
  immediate and x86 `lea`, and handles ARM `str`/`strb`/`strh`/`stp` (with
  pre/post writeback) and x86 `mov`/`movabs` memory stores (width from the
  stored register or explicit `QWORD/DWORD/WORD/BYTE PTR`);
- records per-byte last access (store/load): each declared output word must
  have every byte last written by a store, so a word written earlier and then
  only read (the `cmul` last-store removal) is refused as a missing final
  write, and a never-written word (the `tomont` removal) is refused too;
- unknown/indexed addressing, missing ABI mapping, or zero/non-word span
  fails open (`None`) rather than refusing on an analysis limitation; real
  emission bytes are unchanged (plan-only gate only).

Direct fixture outputs (`fixture_gate_outputs.txt`):

```text
=== cmul_arm_n5_baseline ===
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod limbs=5 last=92
PLAN_ONLY arch=arm task=arm.bignum_cmul_cross_arm_n5.P_CROSS_CMUL_ARM_N5_CORRECT op=cmul out=unwritten
rc=0
=== cmul_arm_n5_incorrect_nostore ===
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod limbs=5 last=92
REFUSED by structure: plan-only output-write check: output word(s) [4] of 5 (8-byte words) at result pointer `z` are not fully written by the decoded routine (last accessed by a load after their last store: [4]; covered store byte ranges relative to the pointer: [[0..40)])
rc=1
=== tomont_arm_n5_baseline ===
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=5 last=60
PLAN_ONLY arch=arm task=arm.bignum_tomont_cross_arm_n5.P_CROSS_TOMONT_ARM_N5_CORRECT op=tomont out=unwritten
rc=0
=== tomont_arm_n5_incorrect_nostore ===
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=5 last=60
REFUSED by structure: plan-only output-write check: output word(s) [4] of 5 (8-byte words) at result pointer `z` are not fully written by the decoded routine (never written: [4]; covered store byte ranges relative to the pointer: [[0..32)])
rc=1
=== cmul_x86_n7_baseline ===
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=7 last=136
PLAN_ONLY arch=x86 task=x86.bignum_cmul_cross_x86_n7.P_CROSS_CMUL_X86_N7_CORRECT op=cmul out=unwritten
rc=0
```

Because `src/tools/emit.rs` and `src/tools/cross_family_transfer.rs` are
frozen T11.118.20 sources, the preregistration was re-written through the
sanctioned path and re-verified; the measurement was re-run (`false_accepts`
2→0, `accepted=8`, `refused=3`):

```text
cross_family_transfer: wrote preregistration research/receipts/t11_118_20_preregistration.json protocol_digest=1a496ada27eaa3a36ec8365aa5f89a0bda7334144e0d9b88c958124092c083a8
cross_family_transfer: preregistration OK
cross_family_transfer: wrote research/receipts/t11_118_20_measurements/measurement.json
```

Final prereg sha256 `ad6312a496cda265647a6c0ec55414441e5f35247a903c0c7658864fc0379849`;
`emit.rs` digest `82e098289073c4095f8cbbdeda5500f05e557fffb596a7eb6354bf2087e97370`;
measurement sha256 `a4af9dc9d95d8e8110635cd2ad81b0e6f6779be44fcdafe13a3dba891820b740`.

### Tests (verbatim counts, `targeted_tests.txt`)

```text
$ tools/cap_cargo.sh --timeout 1200 16G -- cargo test --offline \
    --test t11_118_20_cross_family_transfer \
    --test t11_137_2_modular_closure_solve \
    --test t11_137_2_plan_only_output_write_gate \
    --test t11_134_14_branch_elim --test t11_134_14_branch_explain \
    --test t111_118_3_tomont_routing --test t11_118_19_production_convergence \
    --test t11_120_dev_row_freeze_census
t111_118_3_tomont_routing:            4 passed; 0 failed
t11_118_19_production_convergence:    8 passed; 0 failed
t11_118_20_cross_family_transfer:     5 passed; 0 failed
t11_120_dev_row_freeze_census:        3 passed; 0 failed
t11_134_14_branch_elim:               6 passed; 0 failed
t11_134_14_branch_explain:            6 passed; 0 failed
t11_137_2_modular_closure_solve:      5 passed; 0 failed
t11_137_2_plan_only_output_write_gate: 8 passed; 0 failed
total: 45 passed; 0 failed; 0 ignored
```

New tests `tests/t11_137_2_plan_only_output_write_gate.rs` cover missing and
complete ARM stores, pointer copies, `stp`, post-index writeback, x86
store/load distinction, x86 `lea` pointer copies, the earlier-store-then-load
case, unknown indexed addressing fail-open, and missing ABI/non-word spans.
`tests/t11_137_2_modular_closure_solve.rs` additionally asserts the root
remainder now names `&synthetic rem_32(sum_s37)` rather than `<unknown atom
1302>`.

## 4. Changed / added files (working tree; not committed)

- `src/tools/emit.rs` — generic plan-only output-write preflight and public
  `output_write_refusal_with` helper.
- `src/tools/branch_explain.rs` — remainder atom names prefer the derived
  `names` map (synthetic atoms no longer reported as `<unknown atom …>`).
- `src/tools/cross_family_transfer.rs`, `src/bin/cross_family_transfer.rs` —
  scope wording within linear carry arithmetic (protocol text updated).
- `src/tools/emit.rs` re-freeze also updated
  `research/receipts/t11_118_20_preregistration.json`.
- `tests/t11_118_20_cross_family_transfer.rs` — expects `false_accepts=0` and
  the two store-removal fixtures refused with the output-write refusal.
- `tests/t11_137_2_modular_closure_solve.rs` — synthetic remainder-name
  assertion.
- `tests/t11_137_2_plan_only_output_write_gate.rs` — 8 new generic gate tests.
- `research/receipts/t11_118_20_cross_family_transfer.md`,
  `research/receipts/t11_118_20_measurements/*` (re-run measurement and
  tables), `research/receipts/t11_118_13_lemma_tidy.md`,
  `research/receipts/t11_120_8_byte_order_repair.md`.
- `TODO.md`, `research/todo-index.json`, `research/todo-index.md`,
  `README.md`, `CHANGELOG.md`.
- This receipt and `research/receipts/t11_137_2_sum_s37_and_output_write_check_measurements/`
  (atom enumeration, root modular/joint/control/force JSON, selftest, TODO
  check, targeted tests, free-memory record; all blobs < 8 MB).

## 5. Blockers / remaining work

- **Kernel proof of forced rows** `carry_s48=0`/`carry_s36=0`: not produced;
  blocker and replay plan in §2.3 (needs live proof-state row theorems; no
  dump replay path in `tools/bridge_fwd_mont.ml`; run3 stopped at split limit).
- **Root bound tightening:** synthetic `rem_32`/`quo_32` bounds should be
  intersected with `x_bounds` generically (would make the root diagnostic
  honestly report the binary carry); recorded as a TODO follow-up, not applied
  here to avoid changing the saved-dump certificate/receipt counts.
- **T11.118.20 kernel:** still 0; plan-only remains a construction/route check.
- **Byte-order strict 262:** all 16 kernel checks, one refreeze/re-emission,
  official evaluator, sealed replay and admission remain as recorded in
  `TODO.md` T11.120.8; 17 rows remain (8 p384 `swlemma`/`mmlemma`).
- **Push:** not performed by this subagent.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
