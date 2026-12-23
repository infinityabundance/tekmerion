# T11.120.8 — Pending self-containment repair plan, sanctioned-only tooling and honest strict headline

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (base HEAD `e80a6c24`; worktree edits prepared for orchestrator verification, not committed/pushed).
- **Task:** T11.120.8 (P0), review priority 1: repair/replace the 33 pending self-containment rows through sanctioned generation/admission tooling, or record exact blockers, keeping the rows explicitly pending and the strict headline honest.
- **Outcome in one line:** native `self_containment_repair` derives a deterministic per-row plan over the 33 pending rows: **0 repairable via the current sanctioned emitter, 33 `blocked_exact`, 0 repaired, 33 still pending**; the strict headline remains **`246 self-contained accepted + 33 pending repair`** and official coverage remains **`279/898`**. Each of the 33 rows has exact blocker codes and reasons; protected raw edits are refused; 7 new tests pass.
- **Resource discipline:** `free -g` before heavy runs showed available 84 GB (>= 48 GB required for the 16 GB cap); the build and test ran one at a time through `tools/cap_cargo.sh --timeout 900 16G -- cargo ... --offline`. No Python was invoked; no `.py` file was created/edited; no protected/sealed path, answer, coverage ledger, observation or OCaml WIP was edited. `research/axis-a/proof-consultations.jsonl` remains 0 lines.

## 1. Deterministic repair plan (grounded in committed data)

Tool: `src/tools/self_containment_repair.rs` + `src/bin/self_containment_repair.rs`.
Committed reports: `research/axis-a/self-containment-pending-repair-plan.json` (113,308 B) and `.md` (13,430 B).

The plan reads committed data only: the live pending-repair ledger derived from `coverage.csv`, `answer-self-containment.json`, `self-containment-admission-status.json`, `evidence-refusals.csv`, the allowlist, `src/tools/emit.rs` and `src/tools/shift_ir.rs`; plus each row's committed `emitted.answer`, `emit.log` and `statement.txt`. It never edits an answer or ledger cell.

Summary (`jq '.summary' research/axis-a/self-containment-pending-repair-plan.json`):

```json
{
  "blocked_exact_rows": 33,
  "blocker_counts": {
    "sanctioned-emitter-output-still-unbound": 33,
    "sanctioned-repair-evidence-missing": 33,
    "spent-manifest-not-committed": 2,
    "src-change-requires-identity-refreeze-new-emission": 33,
    "template-ported-from-consulted-proof": 33
  },
  "disposition_counts": {"blocked_exact": 33},
  "distinct_unbound_identifiers": 12,
  "pending_after_repair": 33,
  "pending_repair_rows": 33,
  "repair_change_class_counts": {
    "define_or_derive_proof_local_helper": 16,
    "inline_derived_from_bytes_core": 16,
    "replace_proof_local_tactic": 1
  },
  "repair_status_counts": {"pending_repair": 33},
  "repairable_via_existing_generation": 0,
  "repaired_by_sanctioned_tooling": 0,
  "strict_admission_eligible_rows_in_plan": 0,
  "unbound_identifier_occurrences": 37
}
```

### Exact blockers and reasons

| blocker code | rows | exact reason |
|---|---:|---|
| `template-ported-from-consulted-proof` | 33 | The unbound name originates in an emitter/template ported from earlier consulted-proof work; `research/axis-a/evidence-refusals.csv` classifies the upstream helper `forbidden/target-local` and decisions 0015/0016 forbid loading or copying it. |
| `src-change-requires-identity-refreeze-new-emission` | 33 | The repair site is in `src/tools/emit.rs` or `src/tools/shift_ir.rs`; changing it requires the identity/refreeze protocol, a fresh sanctioned emission and re-verification. |
| `sanctioned-emitter-output-still-unbound` | 33 | The current sanctioned emitter output (committed `emitted.answer`, matched to `answer.fed`) still contains the unbound proof-local identifiers. A live `--probe-generation` run over all 33 rows produced `probe unbound=33`; every probe output was non-self-contained. |
| `sanctioned-repair-evidence-missing` | 33 | No complete sanctioned repair evidence is committed: emission commit/receipt, evaluator `OK`/receipt, sealed-replay receipt, sanctioned admission channel/receipt, new answer digest and clean live scanner status are all required. |
| `spent-manifest-not-committed` | 2 | Committed `emit.log` for the two `p256k1` rows requires `--spent-manifest .bench/xcii39/spent-union.json`; `.bench/` is git-ignored and outside the committed tree. The probe reproduced the committed flags and still emitted an unbound answer. |

No row is genuinely repairable through the existing generation/admission path today: regenerating with the current emitter reproduces the same unbound bytes, and removing the unbound names requires an emitter/template source change followed by fresh emission, evaluator `OK`, sealed replay and sanctioned admission. The tool's `classify_repair_outcome` would classify a future self-contained emitter output as `repairable_pending_admission` (not repaired); `probe_updated_report` recomputes per-row dispositions and counts from live probe outcomes (tested with a fake emitter that returns a self-contained answer for all 33 rows: `probe self_contained=33`, `blocked_exact=0`, `repairable=33`, `repaired=0`, `pending_after=33`, `headline_updated=false`); and `apply_sanctioned_evidence` refuses anything without complete sanctioned evidence and never mutates raw artifacts.

### Sanctioned-only enforcement

- `refuse_raw_mutation` / `refuse_raw_edit` refuse `coverage.csv`, `answer-self-containment.json`, `self-containment-admission-status.json`, the allowlist, `evidence-refusals.csv`, `src/tools/emit.rs`, `src/tools/shift_ir.rs`, `research/axis-a/observations/**` and any `*/answer.fed`.
- `sanctioned_write_text` refuses absolute paths, `..`, `.bench` and protected roots.
- `apply_sanctioned_evidence` calls `pending_repair_ledger::require_sanctioned_repair` (refuses missing/incomplete evidence, unchanged answer digest, non-clean live scanner, non-`OK` evaluator, non-`sanctioned` channel) and additionally requires the four receipt paths to exist as non-empty files under `research/receipts/`. On success it returns only an evidence-complete transition with `raw_mutation=false` and `strict_headline_unchanged=true`.
- `probe_row_generation` refuses staging destinations under protected roots before launching the emitter.

### Honest strict headline

```text
strict headline (status report): 246 self-contained accepted + 33 pending repair
headline_updated: false
headline_update.statement: Strict headline remains "246 self-contained accepted + 33 pending repair": 0 sanctioned repairs applied, 33 rows still pending, 33 exact-blocked, 0 repairable via current sanctioned generation. It is not raised toward 279 without sanctioned evidence.
headline_update.reason: No row has complete sanctioned repair evidence; raw answer/ledger edits are refused, so the strict headline is reported unchanged rather than inflated.
```

The official coverage ledger is untouched at `279/898`; the strict status report remains the authoritative 246 + 33.

### Per-row plan summary (33 rows)

| task | unbound | disposition | exact blocker codes |
|---|---|---|---|
| `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `BIGNUM_FROMBEBYTES_4_CORRECT` x1 | `blocked_exact` | `sanctioned-emitter-output-still-unbound`, `sanctioned-repair-evidence-missing`, `src-change-requires-identity-refreeze-new-emission`, `template-ported-from-consulted-proof` |
| `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `BIGNUM_FROMBEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `BIGNUM_FROMBEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `BIGNUM_FROMBEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `BIGNUM_FROMLEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `BIGNUM_FROMLEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `BIGNUM_FROMLEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `BIGNUM_FROMLEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | `mmlemma` x1 | `blocked_exact` | same four |
| `arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | `mmlemma` x1 | `blocked_exact` | same four |
| `arm.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT` | `BIGNUM_FROM_MEMORY_LT_P521` x1 | `blocked_exact` | same four |
| `arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | `mmlemma` x1 | `blocked_exact` | same four |
| `arm.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT` | `BIGNUM_FROM_MEMORY_LT_P521` x1 | `blocked_exact` | same four |
| `arm.bignum_mul_6_12.BIGNUM_MUL_6_12_CORRECT` | `ADK_36_TAC` x3 | `blocked_exact` | same four |
| `arm.bignum_mul_p256k1_alt.BIGNUM_MUL_P256K1_ALT_CORRECT` | `p256k1redlemma` x1 | `blocked_exact` | same four + `spent-manifest-not-committed` |
| `arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT` | `lemma1` x1 | `blocked_exact` | same four |
| `arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT` | `lemma1` x2, `lemma2` x1 | `blocked_exact` | same four |
| `arm.bignum_sqr_p256k1_alt.BIGNUM_SQR_P256K1_ALT_CORRECT` | `p256k1redlemma` x1 | `blocked_exact` | same four + `spent-manifest-not-committed` |
| `arm.word_negmodinv.WORD_NEGMODINV_CORRECT` | `WORD_NEGMODINV_SEED_LEMMA_16` x1 | `blocked_exact` | same four |
| `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `BIGNUM_FROMBEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `BIGNUM_FROMBEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `BIGNUM_FROMBEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `BIGNUM_FROMBEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `BIGNUM_FROMLEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `BIGNUM_FROMLEBYTES_4_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `BIGNUM_FROMLEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `BIGNUM_FROMLEBYTES_6_CORRECT` x1 | `blocked_exact` | same four |
| `x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT` | `swlemma` x1 | `blocked_exact` | same four |
| `x86.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT` | `swlemma` x1 | `blocked_exact` | same four |
| `x86.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT` | `swlemma` x1 | `blocked_exact` | same four |
| `x86.bignum_montsqr_p384.BIGNUM_MONTSQR_P384_CORRECT` | `swlemma` x1 | `blocked_exact` | same four |
| `x86.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT` | `swlemma` x1 | `blocked_exact` | same four |
| `x86.word_negmodinv.WORD_NEGMODINV_CORRECT` | `WORD_NEGMODINV_SEED_LEMMA_16` x1 | `blocked_exact` | same four |

("same four" = `sanctioned-emitter-output-still-unbound`, `sanctioned-repair-evidence-missing`, `src-change-requires-identity-refreeze-new-emission`, `template-ported-from-consulted-proof`.) Per-row repair sites and exact reason strings are in the committed plan JSON/MD.

## 2. Validation (verbatim)

Preflight memory (`research/receipts/t11_120_8-measurements/free_g_before.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          41          79           0           5          84
Swap:            125         108          16
```

Build (`tools/cap_cargo.sh --timeout 900 16G -- cargo build --offline --bin self_containment_repair`, log `build_self_containment_repair.txt`, tail):

```text
warning: `tekmerion` (lib) generated 249 warnings (run `cargo fix --lib -p tekmerion` to apply 127 suggestions)
    Finished `dev` profile [unoptimized] target(s) in 52.83s
cap.sh: group=1481427 rc=0 sampled_group_peak_rss_kb=8413156 max_process_vmhwm_kb=8586068 elapsed_s=52.873
```

New tests (`tools/cap_cargo.sh --timeout 900 16G -- cargo test --offline --test t11_120_8_pending_self_containment_repair`, log `test_t11_120_8.txt`, tail):

```text
     Running tests/t11_120_8_pending_self_containment_repair.rs (target/debug/deps/t11_120_8_pending_self_containment_repair-bd7ff8e594332b29)

running 7 tests
test cli_write_check_tamper_and_protected_path_refusal ... ok
test outcome_classification_never_fakes_repair ... ok
test probe_cli_identifies_repairable_candidates_without_marking_repaired ... ok
test repair_plan_is_deterministic_and_accounts_all_33_rows ... ok
test sanctioned_generation_probe_scans_output_and_refuses_protected_destinations ... ok
test sanctioned_only_enforcement_refuses_raw_edits_and_incomplete_evidence ... ok
test strict_headline_is_unchanged_and_reported_honestly ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 7.21s

cap.sh: group=1513538 rc=0 sampled_group_peak_rss_kb=284340 max_process_vmhwm_kb=248616 elapsed_s=10.860
```

Plan write and freshness check:

```text
$ target/debug/self_containment_repair --root . --write
self_containment_repair: wrote research/axis-a/self-containment-pending-repair-plan.json (113308 bytes), research/axis-a/self-containment-pending-repair-plan.md (13430 bytes)
self_containment_repair: pending=33 blocked_exact=33 repairable=0 repaired=0 pending_after=33 strict_headline="246 self-contained accepted + 33 pending repair" headline_updated=false
$ target/debug/self_containment_repair --root . --check
self_containment_repair: pending=33 blocked_exact=33 repairable=0 repaired=0 pending_after=33 strict_headline="246 self-contained accepted + 33 pending repair" headline_updated=false
self_containment_repair: OK plan drift=false
```

Sanctioned emitter probe over all 33 rows into `/tmp` (`--probe-generation --probe-out /tmp/t11_120_8_probe_final`; no committed output written):

```text
self_containment_repair: probe unbound=33
self_containment_repair: pending=33 blocked_exact=33 repairable=0 repaired=0 pending_after=33 strict_headline="246 self-contained accepted + 33 pending repair" headline_updated=false
```

TODO lint after adding the compact progress note (condensed T11.120.7/T11.120.8 to stay under the hard limit):

```text
todo_lint: OK TODO.md=99995 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
```

Relevant existing pending-repair regression checks (unchanged tooling):

- `cargo test --offline --test t11_131_8f_python_test_batch pending_repair_ledger`: **6 passed; 1 failed** — the failure is `no_mutation_of_coverage_evidence_answer_inputs` with `pending_repair_ledger: DRIFT: research/axis-a/self-containment-pending-repair.json, research/axis-a/self-containment-pending-repair.md`.
- `cargo test --offline --test t11_131_7d_cache_prediction_snapshot_report_tools pending_repair`: **0 passed; 1 failed** — `pending_repair_ledger_cli_api_parity`, same DRIFT.
- **Pre-existing and unrelated:** the committed pending-repair report pins `src/tools/emit.rs` sha256 `d2ff7629...`, while the current committed `src/tools/emit.rs` is `553547b8...` (last touched at `f9cf6217`); this task did not edit `emit.rs`, `pending_repair_ledger.rs` or the committed pending-repair reports. The new plan derives the live ledger and records the live `emit.rs` hash (`553547b8...`) in its own `source_hashes`.

Proof/sealed access:

```text
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
$ git diff --name-only HEAD -- research/sealed/queries research/axis-a/proof-consultations.jsonl research/axis-a/observations tools/bridge_fwd_mont.ml
(empty)
```

The probe reproduced the committed `emit.log` routing flags for the two `p256k1` rows (`--spent --spent-manifest .bench/xcii39/spent-union.json`); no proof file was opened or listed.

Blob sizes of changed/added working-tree files (limit 8,388,608 bytes; all below):

```text
217 src/bin/self_containment_repair.rs
9416 src/tools/mod.rs
13430 research/axis-a/self-containment-pending-repair-plan.md
22722 tests/t11_120_8_pending_self_containment_repair.rs
63346 src/tools/self_containment_repair.rs
99995 TODO.md
113308 research/axis-a/self-containment-pending-repair-plan.json
1279121 research/todo-index.md
2138166 research/todo-index.json
```

## 3. Changed / added files

| path | role | sha256 |
|---|---|---|
| `src/tools/self_containment_repair.rs` | deterministic plan, sanctioned probe, evidence guard, CLI logic | `600c16e13e2aeea7fb1e1102d891656df529bf3a80ca1541f7c9d7a5a27400a5` |
| `src/bin/self_containment_repair.rs` | native CLI binary | `fa936f575bee4fb438d0e8b876dabca4d06e85b0661d1bd2a4e8e2573231d019` |
| `src/tools/mod.rs` | module wiring (`pub mod self_containment_repair;`) | `4f9fe41f42a60fbc8600180e3e68f2ab5ba8df5beb639da01dcdcba1f055ed1e` |
| `tests/t11_120_8_pending_self_containment_repair.rs` | 7 tests: determinism, CLI write/check/tamper, raw-edit refusal, sanctioned evidence, outcome classification, probe (library + CLI accounting), honest headline | `fef81404b62dff25fbdc42e08f074874a496b76fb7db6a656e3049c4eac37f2e` |
| `research/axis-a/self-containment-pending-repair-plan.json` | committed deterministic plan | `bbcd50fa86b1c8592ae979a2eacb55b655a94ea0217fafa071716bc306c349b9` |
| `research/axis-a/self-containment-pending-repair-plan.md` | human-readable plan | `98633acd60889118d07b48f0b809db231a63e12f941a568a17cb05910fb99f6d` |
| `research/receipts/t11_120_8-measurements/` | raw command outputs (build, tests, probe, plan, lint, regressions) | (see files) |
| `research/receipts/t11_120_8_pending_self_containment_repair.md` | this receipt | (this file) |
| `TODO.md` | compact progress note under T11.120.8 (99,995 bytes; under 100,000) | `e40851d6770290aa70b7571bff0366cd4bdfc9a4cb93735af258cec9f2e475e5` |
| `research/todo-index.json`, `research/todo-index.md` | derived todo index refresh required by `todo_lint` | (generated) |

No `answer.fed`, `coverage.csv`, scanner/status report, allowlist, evidence refusals, `src/tools/emit.rs`, `src/tools/shift_ir.rs`, sealed path or OCaml WIP was modified; no dependency file or Python file was touched; nothing was committed or pushed.

## 4. Honest limitations

- Repair of the 33 rows is **not** claimed and no answer was replaced. All 33 remain explicitly `pending_repair_unbound`; the strict headline stays `246 self-contained accepted + 33 pending repair`.
- `probe_row_generation` executed the current sanctioned emitter for each row into `/tmp` and confirmed all 33 outputs remain unbound; it did not run the HOL Light evaluator, sealed replay or admission, and the committed plan itself uses committed `emitted.answer` bytes only (no `.bench` or proof reads).
- The pre-existing pending-repair report drift noted above is reported, not silently repaired; repairing that stale committed report is outside T11.120.8 and would change an unrelated committed derived artifact.

## 5. Review correction — 2026-12-23 intake

- Relabel the pending disposition from "blocked_exactly" to **"needs emitter
  change and refreeze"**; keep strict count and clean-provenance count separate.
- 16 of 33 rows are big/little-endian byte routines at 4 and 6 limbs; they need
  four missing theorems per architecture (`FROMBEBYTES`/`FROMLEBYTES`), no
  carries/modulus/loops. First check whether a self-contained proof of
  `FROMBEBYTES`/`FROMLEBYTES` already exists; closing this group moves strict
  count **246 → 262**.
- `swlemma`/`mmlemma` cover 8 p384 rows; leave for the mod-p solve (it may make
  both lemmas unnecessary). `BIGNUM_FROM_MEMORY_LT_P521` (2 rows) is a small
  comparison bound.
- Two p256k1 rows depend on a git-ignored `.bench/` manifest — commit it or
  regenerate rows without it; audit other accepted rows for `.bench/` reliance.
- Two regression tests fail because `emit.rs` changed; refreeze once before any
  sealed run after solver work. The counts in this receipt are unchanged.
