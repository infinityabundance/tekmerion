# T11.141.5 — Spent-manifest policy fix and post-spend admission investigation for the successful P384 TOMONT proofs

- **Date (Coordinated Universal Time):** 2026-12-29
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch / HEAD:** `staging`, `ee49e2c539f594947aca83883bfa7d1f83f81351`
- **Task:** T11.141.5 (P0) — fix `admit_candidates::policy_guard` spent-manifest parsing; establish an explicit owner-authorised post-spend admission transition; investigate sanctioned admission of the successful ARM and x86 `bignum_tomont_p384` proofs.
- **Write set:** `src/tools/admit_candidates.rs`, `research/axis-a/post-spend-admission-allowlist.json`, `research/decisions/0058-post-spend-admission-transition.md`, this receipt and `research/receipts/t11_141_5_measurements/`. No coverage, ledger, observation, sealed-outcome, active-reserve or spent-manifest file was edited; no admission was applied.
- **Measurements:** `research/receipts/t11_141_5_measurements/` (`admit_candidates.diff`, `admit_candidates_help.out`, `digests.out`, `git_diff_stat.out`, `git_status.out`, `lib_tests.out`, `integration_tests.out`, `build_bin.out`, `static_report.json`, `static_report.out`, `receipt_lint.out`, `free_after.out`, `disk_after.out`). Every file is below 8,388,608 bytes.

**Abbreviations:** ARM means Advanced RISC Machine; HOL means Higher Order Logic; KB means kilobyte; SHA-256 means Secure Hash Algorithm 256-bit; TOMONT means Montgomery conversion; x86 means the Intel x86-64 instruction set family.

## 1. Compliance and resource record

- **Python rule (`AGENTS.md` §11):** no Python interpreter or Python tool was invoked for any inspection, edit, build, test or verification; no `.py` file was created or edited.
- **Protected and sealed state:** no locked proof tree was unlocked or read; no protected query or proof was read; no sealed/protected target was probed, emitted or spent; no official evaluator was run; no coverage/ledger/observation/sealed-outcome/reserve/spent-manifest file was modified.
- **Version control:** this subagent performed no git write. The orchestrator handles commits and pushes.
- **Pre-existing scratch files:** the two pre-existing files named in the brief were not touched.
- **Heavy-command discipline:** every cargo/test/build command ran through `tools/cap_cargo.sh` with an explicit `16G` cap and `--timeout 1800`, one at a time; `free -g` before each heavy invocation reported available memory 62–73 GiB (the 16G preflight requires 48 GiB) and `verdict=allow override=0`. No cap fired. The bounded static report ran under `tools/cap.sh --timeout 120 1G` (rc=1 as intended for blockers, peak 7,656 KB, elapsed 0.119 s); it launched no kernel capture and wrote no repository file other than `--out` under the measurement directory. Disk free after the work was 112G (`disk_after.out`).
- **Receipt lint:** `target/debug/receipt_lint research/receipts` reported `receipt_lint: 0 offender(s), 49 corrected receipt(s)` (verbatim in `receipt_lint.out`).

## 2. Defect fixed: spent-manifest object keys are now guarded by default

`src/tools/admit_candidates.rs::policy_guard` previously read only the `tasks` array from both `research/axis-a/sealed-reserve.json` and `research/axis-a/sealed-reserve-spent.json`. The spent manifest schema `tekmerion.sealed-reserve-spent/v1` stores its spent ids in the `spent` object mapping task id to reason, so spent targets were not collected through that manifest.

Changes in `src/tools/admit_candidates.rs`:

- `policy_guard` now collects the active `tasks` array from `sealed-reserve.json` and, from `sealed-reserve-spent.json`, both `tasks` (compatibility) and the `spent` object keys (plus a string-array form if present).
- Active-reserve targets are always refused. Spent targets are refused by default. A preregistered-sealed target is refused unless it is currently spent and has a valid owner-authorised post-spend admission allowlist entry, in which case it may pass `policy_guard` for official-corpus-admission checking only. Unreadable or malformed reserve/spent manifests fail closed (`policy:manifest-malformed:...` / `policy:manifest-unreadable:...`).
- Preregistration discovery now also recognises the committed nested forms (`target.task` and `targets[]` objects with `task`), strengthening the preregistered-sealed guard without weakening any check.
- A new `blind_attempt_guard` refuses any active-reserve, spent, or preregistered-sealed target for blind/protected evaluation or reserve spend. It never consults the post-spend allowlist, so a spent target cannot regain blind-evaluation eligibility.

## 3. Owner-authorised post-spend admission transition

The explicit transition record is `research/axis-a/post-spend-admission-allowlist.json` (`tekmerion.post-spend-admission-allowlist/v1`, task `T11.141.5`, SHA-256 `e9f72246700d5ca86f507d75c8f7438c6e931e514b3c315719640f9fed1cd15f`). It records the owner directive provenance (the T11.141.5 mentorship instruction of 2026-12-29) and references decision `research/decisions/0058-post-spend-admission-transition.md` (SHA-256 `8302c7612b4d0da626f7793bbe91fca5641306faa1db30634ee326d693f13288`).

`parse_post_spend_allowlist` / `load_post_spend_allowlist` enforce fail-closed validation:

- strict schema/task/owner-directive/description/entries fields, no unknown fields, no duplicate tasks;
- every entry must have `original_spend_status = "spent"`, `historical_outcome_preserved = true`, `scope = "official-corpus-admission-only"`, and all three eligibility flags false (`blind_evaluation_eligible`, `protected_evaluation_eligible`, `reserve_spend_eligible`);
- positive success evidence is mandatory: `outcome_class = "CheckedVerdict"`, matching theorem, lowercase 64-hex conclusion/answer/object digests, `hyp = 0`, `frees = 0`, `axiom_mask = [1, 2, 3]`, a committed receipt under `research/receipts/*.md`, its live SHA-256, and a `CheckedVerdict` line in that receipt matching the task, theorem and all three digests;
- a missing allowlist file yields no allowance (spent targets stay refused by default); a malformed record, missing/mismatched receipt, missing positive evidence, or any non-admission eligibility flag makes the record fail closed and `policy_guard` refuses.

A valid entry permits a spent target to pass **only** the spent-manifest refusal and, when that spent target is also named in a historical preregistration record, the preregistered-sealed refusal, so it can proceed to the next admission requirement for official-corpus-admission checking only. It never overrides the active-reserve guard (which remains unconditional), all other preregistered-sealed targets remain refused, and it never satisfies or weakens any admission requirement (fresh expected-statement derivation, artifact binding, frozen release-emitter determinism, self-containment, provenance, fresh sealed kernel `CheckedVerdict`, construction/evidence-cycle records, or decision-0043 official-evaluator receipt). `blind_attempt_guard` never consults the allowlist and still refuses every spent/preregistered/active-reserve target. Both entries preserve the original historical outcome, frozen identity and spent status.

A bounded read-only CLI mode `--static-only` (with optional `--answer-sha256`) was added for prerequisite reporting: it runs `policy_guard` and static evidence-row checks only, and explicitly does not perform derivation, emission, self-containment, proof-consultation, kernel capture, official evaluator, or repository writes.

## 4. Exact diff summary

Modified file:

```text
 src/tools/admit_candidates.rs | 1218 ++++++++++++++++++++++++++++++++++++++++++++++++++++++++++---
 1 file changed, 1169 insertions(+), 49 deletions(-)
```

Added files:

| Path | Note |
|---|---|
| `src/tools/admit_candidates.rs` | modified: spent parsing, post-spend parser/guard, blind guard, preregistration nested parsing, `--static-only`, five new unit tests |
| `research/axis-a/post-spend-admission-allowlist.json` | new owner-authorised transition record |
| `research/decisions/0058-post-spend-admission-transition.md` | new decision record |
| `research/receipts/t11_141_5_spent_policy_and_tomont_admission.md` | this receipt |
| `research/receipts/t11_141_5_measurements/` | measurement directory (diff, help, digests, status, test outputs, static report, free/disk) |

## 5. Tests and results

The new tests cover: spent manifest object keys refused by default; post-spend allowlisted successful target permitted to advance to the next admission requirement; active-reserve and unspent preregistered targets still refused even when listed; an allowlisted spent preregistered target permitted to advance to the next requirement while the static report reports the next missing admission requirements rather than a policy refusal; malformed/missing record and missing/mismatched positive evidence failing closed; and a spent allowlisted target still refused by `blind_attempt_guard`.

Command (unit tests):

```text
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --no-fail-fast --lib admit_candidates::tests
```

Result excerpt (verbatim tail in `lib_tests.out`):

```text
running 14 tests
test tools::admit_candidates::tests::policy_guard_refuses_spent_manifest_object_keys_by_default ... ok
test tools::admit_candidates::tests::post_spend_allowlist_advances_spent_preregistered_target_to_next_requirement ... ok
test tools::admit_candidates::tests::post_spend_allowlist_fails_closed_when_malformed_or_without_positive_evidence ... ok
test tools::admit_candidates::tests::post_spend_allowlist_never_overrides_active_reserve_or_unspent_preregistered ... ok
test tools::admit_candidates::tests::post_spend_allowlist_permits_advance_but_never_blind_eligibility ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 1388 filtered out; finished in 0.00s

cap.sh: group=1083161 rc=0 sampled_group_peak_rss_kb=5234760 max_process_vmhwm_kb=5253532 elapsed_s=131.448
```

Command (affected existing integration tests):

```text
tools/cap_cargo.sh --timeout 1800 16G -- cargo test --offline -j1 --no-fail-fast --test t11_139_admission_lifecycle --test t11_137_7_semantics_model_allowlist
```

Result excerpt (verbatim in `integration_tests.out`):

```text
running 4 tests
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

running 9 tests
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

cap.sh: group=1104364 rc=0 sampled_group_peak_rss_kb=11254556 max_process_vmhwm_kb=11277352 elapsed_s=354.979
```

The binary was built with `tools/cap_cargo.sh --timeout 1800 16G -- cargo build --offline -j1 --bin admit_candidates`, which reported `Finished dev profile [unoptimized] target(s) in 38.86s` and `cap.sh: group=1133629 rc=0 sampled_group_peak_rss_kb=8902972 max_process_vmhwm_kb=9148080 elapsed_s=38.880` (verbatim in `build_bin.out`).

## 6. Bounded static prerequisite investigation of the two P384 TOMONT targets

`target/debug/admit_candidates --help` reports the new `--static-only` mode:

```text
usage: admit_candidates [--root DIR] [--task TASK | --tasks TASK...] [--workdir DIR] [--cap 16G] [--timeout SECS] [--apply] [--static-only] [--answer-sha256 HEX] [--out FILE]
  --static-only: bounded read-only prerequisite report (policy guard + static evidence rows; no derivation, emission, self-containment, proof-consultation, kernel capture, official evaluator, or repository write)
```

Exact command and output (stored in `static_report.out` and `static_report.json`):

```text
tools/cap.sh --timeout 120 1G -- target/debug/admit_candidates --static-only \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT \
  --task x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT \
  --out research/receipts/t11_141_5_measurements/static_report.json
```

```text
cap.sh: preflight memory available_gb=73 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
admit_candidates: static-check arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
  blocked existing-admission:audit-identity-row-missing-or-answer-mismatch
  blocked existing-admission:dependency-closed-replay-row-missing
  blocked existing-admission:current-emission-row-missing
  blocked existing-admission:construction-record-missing
  blocked existing-admission:evidence-dimensions-row-missing
  blocked existing-admission:evidence-keys-row-missing
  blocked existing-admission:bound-observation-missing
  blocked existing-admission:text-provenance-measurement-missing (token-LCS measurement against the upstream proof cannot be produced while the proof tree is locked)
  blocked existing-admission:official-evaluator-ok-verdict-missing (the historical evaluator is Python-only and was not run; the fresh sealed CheckedVerdict is recorded as the substitute validity evidence)
  blocked expected-statements-row-missing (fresh sealed derivation required; not run in static mode)
  blocked artifact-binding-row-missing (fresh object binding required; not staged in static mode)
admit_candidates: static-check x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
  blocked existing-admission:audit-identity-row-missing-or-answer-mismatch
  blocked existing-admission:dependency-closed-replay-row-missing
  blocked existing-admission:current-emission-row-missing
  blocked existing-admission:construction-record-missing
  blocked existing-admission:evidence-dimensions-row-missing
  blocked existing-admission:evidence-keys-row-missing
  blocked existing-admission:bound-observation-missing
  blocked existing-admission:text-provenance-measurement-missing (token-LCS measurement against the upstream proof cannot be produced while the proof tree is locked)
  blocked existing-admission:official-evaluator-ok-verdict-missing (the historical evaluator is Python-only and was not run; the fresh sealed CheckedVerdict is recorded as the substitute validity evidence)
  blocked expected-statements-row-missing (fresh sealed derivation required; not run in static mode)
  blocked artifact-binding-row-missing (fresh object binding required; not staged in static mode)
admit_candidates: static-only prerequisite report: blocked 2 of 2 candidates (no kernel capture, no write)
cap.sh: group=1138660 rc=1 sampled_group_peak_rss_kb=7656 max_process_vmhwm_kb=7416 elapsed_s=0.119
```

The static report resolves `answer_sha256` from the allowlist entry (`b6e8e8e0e10f898df8f7cc39b380a057be16dc569491162c78c08b967d5093a9` ARM, `310629a33a740f7bde51bb938430712f5a917746d8a285f5576ec6f64d86fe03` x86). Both targets now pass `policy_guard` (spent and validly allowlisted, including their historical preregistration records), so the report shows no policy blocker and lists the next missing admission requirements. It confirms that both expensive steps that a full check would launch — fresh kernel capture (historical ARM inner time about 2026.6 s; historical x86 inner time 104.791 s) and the official evaluator — were not launched; both targets are spent and the ARM capture is long, so no unbounded check was started.

### 6.1 Honest per-target admission blocker table

| Admission prerequisite | ARM `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` | x86 `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` |
|---|---|---|
| Recorded positive `CheckedVerdict` in a committed receipt | present in `research/receipts/t11_139_seven_construction_verification.md` (conclusion `41ad628a…`, answer `b6e8e8e0…`, object `ae95ec05…`, `hyp=0`, `frees=0`, `mask=[1,2,3]`, inner 2026.6 s); receipt SHA-256 matches allowlist | present in `research/receipts/t11_139_final_spend.md` (conclusion `45a966b1…`, answer `310629a3…`, object `4db531ab…`, `hyp=0`, `frees=0`, `mask=[1,2,3]`, inner 104.791 s); receipt SHA-256 matches allowlist |
| Original spent status and frozen identity | preserved: key in `sealed-reserve-spent.json`; historical receipt freeze `ce512129…`; historical emitter `d703b3b4…` | preserved: key in `sealed-reserve-spent.json`; historical receipt freeze `4d3458d8…`; historical emitter `2a6a5706…` |
| Post-spend allowlist entry | present, valid, admission-only scope; spent guard passed; historical outcome/frozen identity preserved | present, valid, admission-only scope; spent guard passed; historical outcome/frozen identity preserved |
| Policy guard after the transition | **passes** (spent + valid allowlist entry; historical preregistration under `research/sealed/reserve3/` remains recorded; no policy blocker; proceeds to the next admission requirement) | **passes** (spent + valid allowlist entry; historical preregistration under `research/sealed/x86_bignum_tomont_p384/` remains recorded; no policy blocker; proceeds to the next admission requirement) |
| Blind/protected evaluation or reserve-spend eligibility | **ineligible** (`blind_attempt_guard` refuses every spent/preregistered/active-reserve target unconditionally) | **ineligible** (`blind_attempt_guard` refuses every spent/preregistered/active-reserve target unconditionally) |
| Coverage row | `unsupported` candidate row present (line 448 of `coverage.csv`); no status/arch blocker in static report | `unsupported` candidate row present (line 877 of `coverage.csv`); no status/arch blocker in static report |
| Expected-statement binding | **missing** row in `research/axis-a/expected-statements.csv`; requires fresh sealed derivation | **missing** row in `research/axis-a/expected-statements.csv`; requires fresh sealed derivation |
| Artifact binding | **missing** row in `research/axis-a/artifact-bindings.csv`; requires fresh unique-object binding; object file was not read or hashed by this work | **missing** row in `research/axis-a/artifact-bindings.csv`; requires fresh unique-object binding; object file was not read or hashed by this work |
| Frozen release-emitter deterministic reproduction | **not run** on the current frozen release (`frozen.json` SHA-256 `49b48df6…`, `emit`/`emit_x86` SHA-256 `8e1a911e…`/`bbc2eae1…`, different from historical `d703b3b4…`/`2a6a5706…`); required fresh double emission | **not run** on the current frozen release (`frozen.json` SHA-256 `49b48df6…`, `emit`/`emit_x86` SHA-256 `8e1a911e…`/`bbc2eae1…`, different from historical `d703b3b4…`/`2a6a5706…`); required fresh double emission |
| Answer self-containment | **not run**; requires the freshly emitted answer against the fresh statement | **not run**; requires the freshly emitted answer against the fresh statement |
| Provenance evidence (proof-consultation log empty; sealed manifest `upstream_proof` `reachable=no` `read=no`) | **not run** fresh; historical manifest recorded `reachable=no read=no`, but fresh capture evidence is required | **not run** fresh; historical manifest recorded `reachable=no read=no`, but fresh capture evidence is required |
| Fresh sealed kernel `CheckedVerdict` on the current frozen engine | **not run**; historical `CheckedVerdict` was on a prior freeze; fresh capture required and long (about 2000 s) | **not run**; historical `CheckedVerdict` was on a prior freeze; fresh capture required (historical inner 104.791 s) |
| Construction record, evidence dimensions/keys, bound observation, audit identity, dependency-closed replay row, current emission row, text-provenance locked-not-consulted record | **missing** in the committed tree (all listed by the static report); generated by the sanctioned apply only after a fresh capture passes | **missing** in the committed tree (all listed by the static report); generated by the sanctioned apply only after a fresh capture passes |
| Decision-0043 official-evaluator `OK` receipt | **missing** at `research/receipts/t11_139_official_eval/arm__bignum_tomont_p384__BIGNUM_TOMONT_P384_CORRECT.json`; orchestrator-only external judge, not run | **missing** at `research/receipts/t11_139_official_eval/x86__bignum_tomont_p384__BIGNUM_TOMONT_P384_CORRECT.json`; orchestrator-only external judge, not run |
| Admission / coverage outcome | **not admitted**; row remains `unsupported`; coverage stays 287/898 | **not admitted**; row remains `unsupported`; coverage stays 287/898 |

### 6.2 Next sanctioned steps (not performed here)

1. **Full sanctioned check, one target at a time and capped:** the orchestrator can run the existing check-only path with an absolute `--workdir` under `tools/cap.sh` (16 GiB, bounded timeouts; ARM capture is the long one): `target/debug/admit_candidates --root /mnt/1tb_kingston/Tekmerion --task <target> --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_141_5/<slug> --cap 16G --timeout 2400 --out <json>`. This performs fresh expected-statement derivation, unique-object binding, frozen release-emitter double emission, self-containment, provenance checks, fresh kernel capture and staged evidence generation. It was not launched here.
2. **Official evaluator:** after a fresh `CheckedVerdict` and emitted answer are available, the orchestrator runs the isolated decision-0043 official evaluator and writes the receipt under `research/receipts/t11_139_official_eval/<slug>.json`.
3. **Transactional apply:** only after the fresh verdict and the official-evaluator `OK` receipt are present can the sanctioned `admit_candidates --apply` admit the row, with all ledger/evidence updates performed by the sanctioned tool, not by hand.

No requirement was weakened, no official evaluator was run, no coverage or ledger row was modified, and no target was admitted by this work.

## 7. References

- `research/decisions/0058-post-spend-admission-transition.md`
- `research/axis-a/post-spend-admission-allowlist.json`
- `research/axis-a/sealed-reserve.json`, `research/axis-a/sealed-reserve-spent.json`
- `research/receipts/t11_139_seven_construction_verification.md`
- `research/receipts/t11_139_final_spend.md`
- `src/tools/admit_candidates.rs`
- `research/receipts/t11_141_5_measurements/`
- Decisions 0002, 0036, 0042, 0043, 0057
