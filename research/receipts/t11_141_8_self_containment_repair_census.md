# T11.141.8 — Pending self-containment repair census, sanctioned probe and exact blockers

- **Date (Coordinated Universal Time, UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `ee49e2c539f594947aca83883bfa7d1f83f81351` plus pre-existing working-tree changes for T11.141.3/.4/.5 and two pre-existing untracked files; none of that work was modified, and the two untracked files were not read.
- **Task:** T11.141.8 — work the pending-repair/unbound rows through sanctioned procedures, record exact per-row blockers, and keep strict and clean-provenance counts separate; no repair is claimed where complete sanctioned evidence is absent.
- **Status:** bounded census + sanctioned-tool check + bounded generation probe. No git write operation, no branch change, no push; no coverage, answer, observation, allowlist, evidence-refusal, ledger, reserve, expected-statement, artifact-binding or source/test file was edited.
- **Write set:** this receipt and `research/receipts/t11_141_8_self_containment_repair_measurements/`; probe staging outputs live only under the git-ignored `.bench/t11_141_foundations/probe/`. Every written blob is below 8,388,608 bytes.
- **Measurements:** `research/receipts/t11_141_8_self_containment_repair_measurements/` (`free_g_before.txt`, `free_g_before_probe.txt`, `sanctioned_checks.txt`, `drift_hashes.txt`, `clean_provenance_check.txt`, `probe_generation.txt`, `probe_scan.txt`, `pending_repair_census.tsv`, `status_summaries.txt`).

**Abbreviations:** API means application programming interface; JSON means JavaScript Object Notation; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; UTC means Coordinated Universal Time; ARM means Advanced RISC Machine; x86 means the Intel x86-64 instruction set family.

## 0. Compliance and resource record

- **Sanctioned native tools only.** The checks used the native ELF binaries `target/debug/self_containment_status`, `target/debug/answer_self_containment`, `target/debug/pending_repair_ledger`, `target/debug/self_containment_repair` and `target/debug/clean_provenance_status`. No Python interpreter was executed and no `.py` file was edited. No coverage cell, answer file, observation, allowlist, evidence-refusal or ledger was hand-edited.
- **Protected/sealed access.** No protected target, proof tree, sealed outcome or reserve was read or modified. The probe used the sanctioned `self_containment_repair --probe-generation` path, which reproduces the committed routing flags and writes only into a staging directory; no kernel, sealed replay or admission was run.
- **Memory preflight (`AGENTS.md` §7a).** `free -g` before the probe reported available 41 GiB (`free_g_before_probe.txt`). The probe ran under `tools/cap.sh --timeout 900 8G` (three-times preflight: `available_gb=41 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0`). No 16 GiB run was requested because available 41 GiB is below the 48 GiB three-times requirement. No cap override was used; no other heavy command ran concurrently.
- **Source drift disclosed.** Committed `research/axis-a/self-containment-pending-repair.json`, `.md`, `self-containment-pending-repair-plan.json` and `.md` pin `src/tools/emit.rs` SHA-256 `83f3e1c75e2bcf8b227d32f295eb599551c7e3632a6e070db0a1014534fcd0aa`. The current working-tree `src/tools/emit.rs` digest is `78563963e5b2dc239ed482901a88092c4944642c83d81ce0adb085be60c507ba` (pre-existing T11.141.3 change, not modified here). `src/tools/shift_ir.rs` remains `ad4ee38b30b718ccdaf0441cc97e5a86ac082048195118e63b27b37703cc58f0`, and the pinned coverage/answer/status hashes still match. This is why the `--check` commands below report drift; the committed reports were not regenerated because they are outside the allowed write set for this task.

## 1. Sanctioned status and check outputs (verbatim)

`sanctioned_checks.txt` records:

```text
$ target/debug/self_containment_status --root . --check
self_containment_status: OK official_accepted=287 self_contained_accepted=254 pending_repair_unbound=33 strict_headline='254 self-contained accepted + 33 pending repair'
rc=0
$ target/debug/answer_self_containment --root . --check
answer_self_containment: OK accepted=287 self_contained=254 unbound_rows=33 distinct_unbound=12
rc=0
$ target/debug/pending_repair_ledger --root . --check
pending_repair_ledger: DRIFT: research/axis-a/self-containment-pending-repair.json, research/axis-a/self-containment-pending-repair.md
rc=1
$ target/debug/self_containment_repair --root . --check
self_containment_repair: DRIFT: research/axis-a/self-containment-pending-repair-plan.json
rc=1
```

The drift is explained by the `src/tools/emit.rs` hash change recorded in §0 (`drift_hashes.txt`). The strict status and answer scanner themselves are clean and agree: 287 official accepted rows, 254 self-contained accepted rows, 33 pending-repair unbound rows and 12 distinct unbound identifiers.

The separate clean-provenance headline (`clean_provenance_check.txt`) is:

```text
$ target/debug/clean_provenance_status --root . --check
clean_provenance_status: OK official_accepted=287 strict_self_contained=254 included=1 post_lock_rows=11 excluded=10 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
rc=0
```

Strict self-containment (254 self-contained accepted plus 33 pending repair over 287 official accepted rows) and clean-provenance (1 post-lock clean-provenance self-contained accepted row) are reported separately; they are not combined or substituted for one another.

## 2. Bounded sanctioned generation probe

The bounded probe ran the current sanctioned emitter over all 33 pending rows into `.bench/t11_141_foundations/probe/`:

```text
$ tools/cap.sh --timeout 900 8G -- target/debug/self_containment_repair --root . --probe-generation --probe-out .bench/t11_141_foundations/probe
cap.sh: preflight memory available_gb=41 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
self_containment_repair: probe self_contained=16 unbound=17
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=17 repairable=16 repaired=0 pending_after=33 strict_headline="254 self-contained accepted + 33 pending repair" headline_updated=false
cap.sh: group=1926828 rc=0 sampled_group_peak_rss_kb=199824 max_process_vmhwm_kb=192752 elapsed_s=20.956
```

The probe wrote 33 staged answer files under the git-ignored probe directory only. Inspection of the staged files (`probe_scan.txt`; local definition check recorded in `pending_repair_census.tsv`) shows that the 16 self-contained outputs are the byte-order big/little-endian 4- and 6-limb ARM and x86 rows, whose generated answers now contain a local `let <helper> = prove ...` definition; the other 17 staged outputs still contain unbound helper uses (for example `mmlemma`, `swlemma`, `p256k1redlemma`, `lemma1`/`lemma2`, `ADK_36_TAC`, `WORD_NEGMODINV_SEED_LEMMA_16`, `BIGNUM_FROM_MEMORY_LT_P521`).

No row was marked repaired. The probe removes the `sanctioned-emitter-output-still-unbound` blocker for the 16 self-contained rows and classifies them `repairable_pending_admission` (never repaired without complete sanctioned evidence), while the strict headline remains `254 self-contained accepted + 33 pending repair` and `headline_updated=false`.

## 3. Per-row census (33 pending rows)

The machine-readable per-row table is `research/receipts/t11_141_8_self_containment_repair_measurements/pending_repair_census.tsv` (header plus 33 data rows). Columns are: `task`, `unbound_identifiers`, `unbound_count`, `classification`, `disposition`, `sanctioned_repair_available`, `probe_self_contained`, `exact_blockers`, `repair_sites`.

Summary from that TSV (derived from the committed plan plus the bounded probe):

- 33 pending-repair rows: 16 repairable_pending_admission and 17 needs_emitter_change_and_refreeze.
- Every row's classification remains `pending_repair_unbound`; every row has `repair_status=pending_repair` and `strict_admission_eligible=false` in the committed plan.
- The committed plan records 12 distinct unbound identifiers and 37 unbound-identifier occurrences across the 33 rows (`status_summaries.txt`).

Exact blockers:

- **For the 17 still-unbound rows**, the exact blockers are four: `sanctioned-emitter-output-still-unbound`, `sanctioned-repair-evidence-missing`, `src-change-requires-identity-refreeze-new-emission`, and `template-ported-from-consulted-proof`.
- **For the 16 probe-self-contained byte-order rows**, the current sanctioned emitter output is self-contained, so `sanctioned-emitter-output-still-unbound` no longer applies; the remaining exact blockers are three: `sanctioned-repair-evidence-missing`, `src-change-requires-identity-refreeze-new-emission`, and `template-ported-from-consulted-proof`.

No sanctioned repair is available that would actually change a row's status today: the 16 rows still need complete sanctioned repair evidence (emission commit/receipt, evaluator `OK`, sealed-replay receipt, sanctioned admission channel/receipt, new answer digest and clean live scanner status) plus the identity/refreeze protocol, and the 17 rows additionally need an emitter/template source change that defines or derives the unbound helper. The committed plan's own sanctioned workflow and raw-mutation policy were not weakened; `self_containment_repair` refuses raw edits and incomplete evidence.

## 4. Honest limits

- The probe result `self_contained=16` is a scanner result on staged emitter output under the current working tree, not a HOL kernel verdict, not an official evaluator result and not a sanctioned admission. No staged answer was promoted, and no coverage/admission/observation/ledger file changed.
- The committed plan and pending-repair reports currently report drift because they pin the pre-T11.141.3 `src/tools/emit.rs` digest. This task reports that drift rather than regenerating those reports outside its allowed write set; an orchestrator-sanctioned `self_containment_repair --root . --write` and `pending_repair_ledger --root . --write` would be required after the emitter/refreeze state is settled, and would still not repair any row without complete sanctioned evidence.
- The 16 self-contained byte rows remain `pending_repair_unbound` in the strict status because no sanctioned repair evidence is committed; lowering the strict gate to count probe output would be a gate weakening and was not done.
- No proof tree, protected target or sealed outcome was accessed; the probe used only the sanctioned tool and public committed plan metadata.
