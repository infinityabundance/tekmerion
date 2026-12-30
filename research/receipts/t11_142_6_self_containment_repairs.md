# T11.142.6 — Self-containment repair path for the sixteen repairable pending-admission rows

- **Date (UTC):** 2026-12-30
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `fd1492588400945c2801431ec27c09c3c44a1909`. No commit, push, branch change, tag or source edit was made; the orchestrator owns git.
- **Task:** attempt the sanctioned repair/admission path for the sixteen `repairable_pending_admission` rows classified by T11.141.8, using only native tools and bounded compliant commands; record per-row actual outcome (repaired / refused / blocked) and keep strict and clean-provenance counts separate.
- **Status:** **0 of 16 repaired.** All 16 rows were refused by the sanctioned evidence gate (`self_containment_repair --evidence`: incomplete evidence) and by the sanctioned existing-row admission path (`re_adjudicate --current-artifact`: `semantics-model-missing:<arch>/proofs/base.ml` after a fresh sealed capture). Committed `answer.fed` bytes, coverage, observations, allowlist, evidence-refusals, ledgers and source are unchanged. No row's status was changed.
- **Measurements:** `research/receipts/t11_142_6_self_containment_repairs_measurements/` (40 files before the manifest; every file below 8,388,608 bytes; largest is 89,086 bytes).

**Abbreviations:** API means application programming interface; ARM means Advanced RISC Machine; ASCII means American Standard Code for Information Interchange; CLI means command-line interface; CSV means comma-separated values; GiB means gibibyte; HOL means Higher Order Logic; JSON means JavaScript Object Notation; KiB means kibibyte; SHA-256 means Secure Hash Algorithm 256-bit; TSV means tab-separated values; UTC means Coordinated Universal Time; x86 means the Intel x86-64 instruction set family.

## 0. Compliance and resource record

- **Rust-only rule (AGENTS.md §11).** No Python interpreter was invoked for work, and no `.py` file was read, edited or executed. All inspection/loops used shell/coreutils (`sha256sum`, `awk`, `jq`, `gzip`, `stat`, `sed`, `grep`, `ls`) and committed native Rust binaries. No `.py` file was edited.
- **Authority.** No official evaluator was run and no protected/sealed/reserve target was accessed or probed. No coverage cell, answer.fed, observation, scanner/status report, allowlist, evidence-refusal, ledger, expected-statement or artifact-binding file was edited. No `src/**` or `tests/**` file was edited. The two pre-existing untracked files were not touched.
- **Write scope.** This receipt and `research/receipts/t11_142_6_self_containment_repairs_measurements/**`; scratch outputs only under the git-ignored `target/t11_142_6_*` and the tool-owned `.bench/x364/capture/<slug>` workdirs used by the sanctioned `re_adjudicate` invocation and its `sealed_capture.sh` children. No repository report was regenerated because no tracked input or derived admission state changed; all `--check` tools stayed clean (except the pre-existing census/provenance and memory-ledger issues recorded below).
- **Memory preflight and caps (AGENTS.md §7a).** `free -g` before the work: `total 125 used 26 free 65 available 99` (`free_g_before.txt`). Before the final test runs available was 97–98 GiB (`free_g_after.txt` and cap preflight lines). Every 16G run therefore satisfied the three-times preflight (`available_gb >= 48`), and every cap line recorded `verdict=allow override=0`. All heavy commands ran through `tools/cap.sh` or `tools/cap_cargo.sh` with explicit cap/timeout; no memory cap fired. The first batched `re_adjudicate` invocation hit its **outer 900 s timeout** (`rc=124`), recorded below as a timeout result, not retried silently. The last two short test invocations were issued in one assistant tool batch; both `cap.sh` runs reported separate successful groups (9.500 s and 0.046 s) with no reported heavy-session lock overlap, and all other heavy runs were sequential. The test profile used `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8` as required.

## 1. The sixteen rows and their current committed state

The row list is exactly the 16 `repairable_pending_admission` rows of `research/receipts/t11_141_8_self_containment_repair_measurements/pending_repair_census.tsv` (verified: 16 rows, list identical to the census; `per_row_state.tsv`). For all 16:

- the committed `research/axis-a/observations/<slug>/answer.fed` is still the old **unbound** answer (byte-identical to committed `emitted.answer`, 667–729 bytes), and the observation directory contains `refusal.json` and **no** `observation.json` (`refusal.json` records the historical `capture-refused: ... Unbound value BIGNUM_FROM*_CORRECT`);
- the current working-tree emitter produces a **different, self-contained** answer (`target/t11_142_6_probe/<task>.answer`);
- the committed census row already records the new `emitted_sha256`, the old `audit_sha256`, and `matches=no`; the census audit digest equals the old committed `answer.fed` digest;
- the historical audit answer digest (`xcii329-accepted-identity-audit.json`) equals the old `answer.fed` digest;
- the dependency-closed replay row (`xcii25-dependency-closed-replay.json`) records a third, different answer digest;
- no `research/receipts/t11_139_official_eval/<slug>.json` receipt exists for any of the 16. `research/receipts/xcii33-official-eval-byte-order.csv` contains historical `OK` rows for the *old* answers (not the new self-contained bytes), and `research/receipts/t11_120_8_byte_order_kernel_admission.md` records kernel checks and an evaluator **rehearsal** 16/16 OK for the new digests, not a decision-0043 isolated official-evaluator receipt.

## 2. Sanctioned path identified (read-only inspection)

The sanctioned path exposed by the native tools is:

1. **Generation scan:** `target/debug/self_containment_repair --root . --probe-generation --probe-out <staging>` — reproduces emitter output for the 33 pending rows into a staging directory and scans self-containment; never promotes an answer and never changes the strict headline.
2. **Evidence-gated repair transition:** `target/debug/self_containment_repair --root . --evidence <json> --task <task>` — calls `pending_repair_ledger::require_sanctioned_repair`, which requires all nine keys `emitter_commit, emission_receipt, evaluator_verdict, evaluator_receipt, sealed_replay_receipt, admission_channel, admission_receipt, new_answer_sha256, live_scanner_status`; non-empty `evaluator_verdict == "OK"`, `admission_channel == "sanctioned"`, `live_scanner_status == "self_contained"`, `new_answer_sha256` a 64-hex digest different from the row's `answer_sha256`, and four non-empty receipt files under `research/receipts/`. It is validation-only: it never mutates raw artifacts and reports `strict_headline_unchanged=true`.
3. **Existing-row admission / observation writer:** `target/debug/re_adjudicate --tasks … --current-artifact --out-dir <scratch>` — re-emits the answer, checks the audit/census/replay rows, runs `tools/sealed_capture.sh`, builds the bound observation, and calls the native bound-observation admission; default `--out-dir` is `research/axis-a/observations`.
4. **Read-only prerequisite report:** `target/debug/admit_candidates --static-only --task … --answer-sha256 …` — reports existing-admission requirements without derivation, capture, evaluator or repository write.

No other native tool writes an existing accepted row's observation `answer.fed`: `admit_candidates` refuses any coverage row whose status is not `unsupported` (`coverage-status-not-candidate:official_accepted`), and `self_containment_status`/`answer_self_containment` only scan committed bytes.

## 3. Sanctioned generation probe (verbatim)

```text
$ tools/cap.sh --timeout 900 16G -- target/debug/self_containment_repair --root . --probe-generation --probe-out target/t11_142_6_probe
cap.sh: preflight memory available_gb=98 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
self_containment_repair: probe self_contained=16 unbound=17
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=17 repairable=16 repaired=0 pending_after=33 strict_headline="255 self-contained accepted + 33 pending repair" headline_updated=false
cap.sh: group=47430 rc=0 sampled_group_peak_rss_kb=190740 max_process_vmhwm_kb=187888 elapsed_s=9.040
rc=0
```

The 16 staged self-contained digests equal the census `emitted_sha256` values for all 16 rows and equal the kernel-checked digests in the T11.120.8 receipt. They differ from the committed `answer.fed` digests (table in §4). No staged answer was promoted.

## 4. Per-row attempts and actual outcomes

### 4.1 Evidence-gated sanctioned repair (`self_containment_repair --evidence`): 16/16 REFUSED

For each row an evidence JSON was prepared from the facts actually available:
`emitter_commit = fd1492588400945c2801431ec27c09c3c44a1909`, `new_answer_sha256 = <probe new digest>`, `live_scanner_status = "self_contained"`, `emission_receipt` and `sealed_replay_receipt = research/receipts/t11_120_8_byte_order_kernel_admission.md`. `evaluator_verdict`, `evaluator_receipt`, `admission_channel` and `admission_receipt` were deliberately **not** supplied: no decision-0043 isolated official-evaluator receipt exists for the new bytes, the official evaluator was not run (prohibited for this task), and no admission occurred. All 16 invocations produced the same refusal shape (full verbatim log `repair_evidence_attempts.txt`):

```text
$ target/debug/self_containment_repair --root . --evidence target/t11_142_6_evidence/arm_bignum_bigendian_4_BIGNUM_BIGENDIAN_4_CORRECT.json --task arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
self_containment_repair: REFUSED: raw-repair-refused:incomplete-evidence:task=arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT:missing=evaluator_verdict,evaluator_receipt,admission_channel,admission_receipt
rc=2
```

Counts in that log: 16 `REFUSED`, 16 `rc=2`, every one `missing=evaluator_verdict,evaluator_receipt,admission_channel,admission_receipt`. No row was marked repaired; `strict_headline_unchanged` remains true.

### 4.2 Sanctioned existing-row admission path (`re_adjudicate --current-artifact`): 16/16 REFUSED at the locked semantics model

All 16 rows were run with a **scratch `--out-dir`** (`target/t11_142_6_re_adjudicate*`) so that no repository observation could be written. Each row re-emitted the new self-contained answer, passed the audit/census/replay gates, ran `tools/sealed_capture.sh`, and produced a fresh foundation-mask kernel verdict in scratch:

```text
CheckedVerdict theorem=BIGNUM_BIGENDIAN_4_CORRECT conclusion_sha256=4f8e4e3623ae2354614fc90e8b0517c7355acef5897f5638feb4bc1301c176f1 answer_sha256=8409b5d95818738c323010dd81453ae305ff566612f62637e2ba021270a2e23e object_sha256=8af6abdcffa56647cc490fbbc7f71251497800255ba9de2665a828995dfaba4c hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
```

It then refused, before writing any bound observation, with:

```text
  refuse arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT: semantics-model-missing:arm/proofs/base.ml
```

Per-row sealed-capture/refusal summary (`re_adjudicate_sealed_capture_summary.txt`): 16 `attempt_outcome=checked`, 16 `CheckedVerdict` lines with `hyp=0 frees=0 mask=[1, 2, 3]`, 16 `sealed: CHECKED: kernel rc=0, adjudicator rc=0` lines, 16 `refusal=semantics-model-missing:<arch>/proofs/base.ml` lines. x86 rows used the documented structural constructor switch (`sealed: RETRY: ... rebuilding with X86_MK_CORE_EXEC_RULE` followed by `CHECKED`).

Bounded run record:

- Batched 16-row invocation: `$ tools/cap.sh --timeout 900 16G -- target/debug/re_adjudicate --tasks <all 16> --out-dir target/t11_142_6_re_adjudicate --current-artifact --cap 16G --timeout 600` produced 13 refusals, then hit the **outer timeout**: `cap.sh: TIMEOUT after 900s; process group 52031 signalled (TERM then KILL)` / `cap.sh: group=52031 rc=124 sampled_group_peak_rss_kb=553468 max_process_vmhwm_kb=307700 elapsed_s=901.030` (`re_adjudicate_attempt.txt`). The interrupted row left no completed result.
- Remaining rows were completed in bounded follow-up invocations with the same scratch-only pattern: `re_adjudicate_attempt_missing_rows.txt` (2 rows; `group=209317 rc=1 ... elapsed_s=229.098`), `re_adjudicate_attempt_last6.txt` (1 row; `group=242522 rc=1 ... elapsed_s=111.639`), and `re_adjudicate_attempt_last_row.txt` (1 extra run of a row already covered; `group=188205 rc=1 ... elapsed_s=113.275`). Every one printed `refuse <task>: semantics-model-missing:<arch>/proofs/base.ml`; `rc=1` is the tool's refused-row summary status, not a cap failure.
- Exact lock evidence (`semantics_lock_evidence.txt`): `stat -c '%a %n' .bench/s2n-bignum/arm/proofs .bench/s2n-bignum/x86/proofs` → mode `0` for both; `stat`/`test -r` on each `base.ml` → `Permission denied` / `rc=1`. `src/tools/re_adjudicate.rs` (`sed -n '3024,3039p'`) still requires `semantics_path.is_file()` and returns `semantics-model-missing`. The T11.137.7 hash-only allowlist `research/axis-a/isa-semantics-model-allowlist.json` is wired only into `src/tools/admission_lifecycle.rs` and `src/tools/admit_candidates.rs` (grep output in `semantics_lock_evidence.txt`); it is not consulted by `re_adjudicate`.

### 4.3 Read-only admission prerequisite report (`admit_candidates --static-only`): 16/16 BLOCKED

`admit_candidates_static_only.txt` records 16 invocations using each row's committed (old) `answer.fed` digest. Every row reports the same four blockers:

```text
$ target/debug/admit_candidates --root . --task arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT --answer-sha256 ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76 --static-only --out target/t11_142_6_static_arm_bignum_bigendian_4_BIGNUM_BIGENDIAN_4_CORRECT.json
admit_candidates: static-check arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT
  blocked existing-admission:current-emission-row-does-not-bind-emitted-answer:matches=no
  blocked existing-admission:construction-record-missing
  blocked existing-admission:bound-observation-missing
  blocked coverage-status-not-candidate:official_accepted
admit_candidates: static-only prerequisite report: blocked 1 of 1 candidates (no kernel capture, no write)
rc=1
```

Counts: 16 each for the four blocker lines. The `coverage-status-not-candidate:official_accepted` line reflects that `admit_candidates` is the new-candidate admission tool (it intentionally refuses already-accepted rows). `construction-record-missing` and `bound-observation-missing` reflect the absent committed `observation.json`/construction record for these rows; `current-emission-row-does-not-bind-emitted-answer:matches=no` reflects the census recording the new digest while committed `answer.fed` is old.

### 4.4 Per-row before/after (all 16 rows)

- **Before strict classification:** every row is `official_accepted` and `pending_repair_unbound` (T11.141.8 census; `unbound_count = 1`, single unbound `BIGNUM_FROM*` identifier).
- **After:** unchanged for every row. Committed `answer.fed` digest is unchanged, status remains `pending_repair_unbound`, and the strict headline is unchanged. Full digests and census/audit/replay data are in `per_row_state.tsv`.

| task | old committed `answer.fed` sha256 | new emitter/scratch sha256 | re_adjudicate outcome |
|---|---|---|---|
| `arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76` | `8409b5d95818738c323010dd81453ae305ff566612f62637e2ba021270a2e23e` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `c0d14f2360f7be4bf840e052e896bed3b6a72eab063b5b4c26e5c46ac9daa3d9` | `2feffd26d84de72036b5fd842e9b137905ae84665acffce64fc067cfb520c77e` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `cf545752f08a4ebf2cb90f6e3e1ba41082f2af8260f8065bf3df43fa80aa5741` | `5cb71a1f6b4851a44c729819a4f3b44306b10364f5282a9cacba3ec84e9171ae` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `704777d95ae02a1f68cbc6f70b4a0183e330010f406eab9eb324559d032f058d` | `c4d809800aa4dcbe2c77c508d8ffe2c01fb27789e20e3e9b320430b3911aeaea` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `86621364a0d397a2213092e7c72e5f3359fccb414d69e809bb0a21ca8e73a3be` | `d12d11e919330e995f34f133b175d3a144a35d2f0b21fc29d49f2cc748c42c84` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `21562d9290083ae325189d8416993c2fc318d5d1619d2993d1e36b4920458804` | `520d21c750a04a4a0d8ed9b2607a7ba63e46fc00360b3db98a50729c201c4efd` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `63000d1eb80f9831a7840499b4a93aacb78ea5dd3ceb7a2638ed119d24345efd` | `03a6f6821639b871588e1f9a4f379fb87e20167b1587c4729dcf7920c7c6f8bb` | `semantics-model-missing:arm/proofs/base.ml` |
| `arm.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `88dd0a609bf1042661bb95b23a273f9ce8b21f527ffe31c0eb369d21aa83cc39` | `6f70272561f6e402eefbc4c582c8117207dc7c6cf5c702de2c2ba980d14d756a` | `semantics-model-missing:arm/proofs/base.ml` |
| `x86.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT` | `ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76` | `b7857c23a74a43e58259e3cacc9d03b8c7f1703f0a0200ffb32fd694c7dbb164` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_bigendian_4.BIGNUM_TOBEBYTES_4_CORRECT` | `c0d14f2360f7be4bf840e052e896bed3b6a72eab063b5b4c26e5c46ac9daa3d9` | `1608afb992ee3b9d46aa8f82f56b1677eba8e445bcfa6472ba2d92155a2000f9` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_bigendian_6.BIGNUM_BIGENDIAN_6_CORRECT` | `cf545752f08a4ebf2cb90f6e3e1ba41082f2af8260f8065bf3df43fa80aa5741` | `e1feaa8874fb60b2566f6025e3a59d962753357676883456f83c0a9566a09f25` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_bigendian_6.BIGNUM_TOBEBYTES_6_CORRECT` | `704777d95ae02a1f68cbc6f70b4a0183e330010f406eab9eb324559d032f058d` | `8fa17d2d3ef2f57f0e748520f18cf723c18057dc9b6706ac11bdc411016c0017` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_littleendian_4.BIGNUM_LITTLEENDIAN_4_CORRECT` | `86621364a0d397a2213092e7c72e5f3359fccb414d69e809bb0a21ca8e73a3be` | `cd4c6373c3f6005e7318453896b439b5e452765a2e6f5ba1b9f043110e8567aa` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_littleendian_4.BIGNUM_TOLEBYTES_4_CORRECT` | `21562d9290083ae325189d8416993c2fc318d5d1619d2993d1e36b4920458804` | `777c13180c1670a2265aee8a933325445830fa05f6c4dcca9a44802ff5098aaa` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_littleendian_6.BIGNUM_LITTLEENDIAN_6_CORRECT` | `63000d1eb80f9831a7840499b4a93aacb78ea5dd3ceb7a2638ed119d24345efd` | `3af2f458420b891dfce8f9d270afbe74e8693b7d16646562ca48261e685052ff` | `semantics-model-missing:x86/proofs/base.ml` |
| `x86.bignum_littleendian_6.BIGNUM_TOLEBYTES_6_CORRECT` | `88dd0a609bf1042661bb95b23a273f9ce8b21f527ffe31c0eb369d21aa83cc39` | `eb412c0e345654b29ae0707d5308af0702d1e50e0976c5ac9de5055969691839` | `semantics-model-missing:x86/proofs/base.ml` |

### 4.5 Outcome classification and exact remaining prerequisites

- **Repaired:** **0 / 16**.
- **Refused by sanctioned tools:** **16 / 16** — `self_containment_repair --evidence` refused each with `raw-repair-refused:incomplete-evidence` (missing `evaluator_verdict,evaluator_receipt,admission_channel,admission_receipt`); `re_adjudicate --current-artifact` refused each with `semantics-model-missing:<arch>/proofs/base.ml` after a fresh sealed `CheckedVerdict` in scratch.
- **Blocked on exact prerequisites (same 16 rows):**
  1. **Complete sanctioned repair evidence** (`sanctioned-repair-evidence-missing`): no decision-0043 isolated official-evaluator `OK` receipt for the new self-contained digest at `research/receipts/t11_139_official_eval/<slug>.json` (all 16 absent; `official_evaluator_receipts_check.txt`), no admission receipt, and the official evaluator is outside this task's authority. The historical `xcii33-official-eval-byte-order.csv` `OK` entries and the T11.120.8 evaluator rehearsal are bound to the old/new bytes respectively but are not decision-0043 isolated receipts and were not substituted.
  2. **Locked semantics model in the existing-row admission path:** `.bench/s2n-bignum/{arm,x86}/proofs` is mode `0000`; `re_adjudicate.rs` reads `base.ml` via `is_file()` and refuses `semantics-model-missing`, while the T11.137.7 allowlist is wired only into `admission_lifecycle`/`admit_candidates`. Wiring the allowlist into `re_adjudicate` or authorising another existing-row admission channel is a source/policy decision outside this task (source edits were not made).
  3. **Missing bound observation and construction record** for the 16 rows (`admit_candidates_static_only.txt`), and the census/audit mismatch with the committed old answer (`current-emission-row-does-not-bind-emitted-answer:matches=no`) that only a sanctioned admission transaction can reconcile.
  4. **Pre-existing global census staleness:** `current-emission.csv` records `emitter_source_sha256` `f82990ba…`/`a0c8d2ca…` while the working tree is `fd33edc8…`; `evidence_dimensions --check-emission` reports `rows 288 currently_reproducible_yes 0 currently_reproducible_not_yes 288` (`rc=1`) and `template_provenance --check` reports `CENSUS ERROR` (`rc=1`). This was already recorded by T11.142.5; no partial refresh was written.

## 5. Checks after the attempts (verbatim summary; files in measurements dir)

All outputs are unchanged from baseline; no repository derived state was modified.

```text
$ target/debug/pending_repair_ledger --root . --check
pending_repair_ledger: OK pending_repair_rows=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 official_coverage=288/898 dry_run_unchanged=true
rc=0

$ target/debug/self_containment_status --root .
self_containment_status: official_accepted=288 self_contained_accepted=255 pending_repair_unbound=33 distinct_unbound_identifiers=12 unbound_identifier_occurrences=37 strict_headline='255 self-contained accepted + 33 pending repair'
rc=0

$ target/debug/answer_self_containment --root . --check
answer_self_containment: OK accepted=288 self_contained=255 unbound_rows=33 distinct_unbound=12
rc=0

$ target/debug/self_containment_repair --root . --check
self_containment_repair: pending=33 needs_emitter_change_and_refreeze=33 repairable=0 repaired=0 pending_after=33 strict_headline="255 self-contained accepted + 33 pending repair" headline_updated=false
self_containment_repair: OK plan drift=false
rc=0

$ target/debug/semantic_coverage_metrics --root . --check
semantic_coverage_metrics: OK accepted=288 strict_self_contained=255
rc=0

$ target/debug/research_dashboard --root . --check
research_dashboard: OK (accepted=288/898, unsupported=610; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
rc=0

$ target/debug/fixture_refresh --root . --check
fixture_refresh: OK entries=12 manifest=./research/fixture-refresh-manifest.json
rc=0
```

`clean_provenance_status --root . --check` (separate dimension, not combined with strict):

```text
clean_provenance_status: OK official_accepted=288 strict_self_contained=255 included=1 post_lock_rows=12 excluded=11 headline='1 post-lock clean-provenance self-contained accepted row(s) (x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT)'
rc=0
```

**Honest headline before and after:** strict self-containment **255 self-contained accepted + 33 pending repair** over **288/898** official accepted rows (unchanged); clean-provenance separately **1** included post-lock self-contained accepted row (`x86.bignum_deamont_p256_alt.BIGNUM_DEAMONT_P256_ALT_CORRECT`), 12 post-lock rows, 11 excluded (unchanged).

## 6. Tests run (verbatim result lines)

All runs used `CARGO_PROFILE_DEV_CODEGEN_UNITS=8 CARGO_PROFILE_TEST_CODEGEN_UNITS=8 tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --test <target>`:

```text
tests/t11_120_8_pending_self_containment_repair:            test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 12.13s
tests/t11_131_8f_python_test_batch:                         test result: FAILED. 235 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 17.42s
tests/t11_131_7d_cache_prediction_snapshot_report_tools:    test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.96s
tests/evidence_lifecycle:                                   test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.09s
tests/t11_131_8c_python_test_batch:                         test result: ok. 135 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 9.46s
tests/t11_137_7_semantics_model_allowlist:                  test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The single failure is **pre-existing at HEAD** and unrelated to this task: `memory_ledger::committed_ledger_if_present_is_fresh_and_valid` reports `memory_ledger: adjudicate=FAIL ledger mismatch stored_sha256=1dd099ce… recomputed_sha256=9090ae1b…`. `pre_existing_memory_ledger_failure.txt` shows HEAD `fd149258` changed `research/axis-a/lifecycle-perf-receipt.json` (current sha256 `60e232d0…`) while `research/axis-a/mathematical-memory-ledger.json` still pins `602141b2…`; both tracked files are clean in `git status`, and no file changed by this task is involved. The stale memory ledger was not hand-edited or rebuilt (outside this task's sanctioned scope).

## 7. Files written with SHA-256

No tracked repository file other than this receipt and the measurement directory was written. The complete per-file SHA-256 manifest of all written measurement files and this receipt is in `research/receipts/t11_142_6_self_containment_repairs_measurements/files_written_sha256.txt` (the manifest excludes itself; its own digest and this receipt's digest are reported in the final response). Git status after the work lists only the two pre-existing untracked files plus this receipt directory (`git_status_after.txt`).

Key measurement files: `per_row_state.tsv`, `probe_generation.txt`, `repair_evidence_attempts.txt`, `re_adjudicate_attempt*.txt`, `re_adjudicate_sealed_capture_summary.txt`, `admit_candidates_static_only.txt`, `semantics_lock_evidence.txt`, `official_evaluator_receipts_check.txt`, `census_check_emission.txt`, `baseline_*.txt`, `post_*.txt`, `test_*.txt`, `free_g_before.txt`, `free_g_after.txt`, `head.txt`, `git_status_before.txt`, `git_status_after.txt`, `pre_existing_memory_ledger_failure.txt`.

## 8. Stop condition and remaining work

- Task executed the sanctioned repair path as far as bounded conditions allow: generation probe confirmed 16 self-contained emitter outputs; evidence-gated repair refused all 16 for missing evaluator/admission evidence; existing-row admission ran fresh sealed kernel checks in scratch for all 16 and refused all 16 at the locked semantics model; read-only prerequisite reports listed the remaining admission blockers.
- Remaining work requires authority outside this subagent: (a) an orchestrator decision-0043 isolated official-evaluator run and receipt for the new self-contained digests (evaluator forbidden here); (b) a sanctioned existing-row admission mechanism that does not fail on the locked proof-tree `base.ml` (or a decision to wire the T11.137.7 allowlist into `re_adjudicate`/another existing-row path); (c) a sanctioned admission transaction to write the new `answer.fed`/bound observation and reconcile the census/audit; (d) the separate global 288-row emission-census refresh (pre-existing staleness). No gate was weakened and no row was marked repaired.
