# XCII.732 — Sealed-safe acceleration architecture, cache policy and adversarial contamination suite

T11.116.10.  This receipt records the machine-readable three-mode acceleration
policy and invariant, the permitted/prohibited cache-content and
provenance/capability/namespace boundary, the executable fail-closed checker,
the permanent adversarial contamination suite, the cached-vs-uncached firing
control and the bounded noninterference statement (decision 0014).  No file
under `src/`, no frozen emitter, no kernel/prelude/definition byte, no
sealed-clean allowlist/manifest/meta pin, no coverage row and no reserve
population changed or was used.  No human proof file was read or listed
(`research/axis-a/proof-consultations.jsonl` is 0 lines).  No coverage,
admission, reserve, synthesis, soundness or kernel-speedup claim is made; no
MAC or mechanised formal proof is claimed.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`, implementation commit `6b82e668`
  (`6b82e668344ae4d7bc17118e21198fd7c4003520`)
- supersedes: []
- superseded_by: null
- Task: T11.116.10 (P0), under decision 0010 (`16G` heavy cap)
- Related: `AGENTS.md` §4/§7a/§7b, `TODO.md` T11.116.10, decisions
  0005/0009/0011/0012/0013, XCII.717/722/724/725 receipts, `tools/library_trust_guard.py`,
  `tools/instruction_sim_cache.py`, `tools/lemma_cache.py`,
  `research/sealed/sealed-clean/allowlist.json`

Repository state line generated with `tools/receipt_state.sh` after the
implementation commit and before this receipt was added:

```text
base=6b82e668344ae4d7bc17118e21198fd7c4003520 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

Added the machine-readable policy `research/sealed/acceleration-policy.json`,
fail-closed validator/checker `tools/acceleration_policy.py`, permanent
adversarial suite `tests/test_acceleration_policy.py` (13 tests) and decision
0014: three modes (`development`, `production`, independent `sealed`), the
invariant that acceleration changes speed only, explicit permitted/prohibited
content, provenance/capabilities, immutable task-local namespaces and
process/FD/temp/environment/cross-worker isolation; all 13 new tests pass and
full Python discovery passes (297 tests, skipped=1); the cached-vs-uncached
firing control reports 2/2 identical rows matching the committed XCII.724
baseline; no `src/**` change and frozen manifests unchanged.

## 2. Files added/changed (implementation commit `6b82e668`)

Digests are `sha256sum` outputs on the committed implementation tree:

| path | role | sha256 |
|---|---|---|
| `research/sealed/acceleration-policy.json` | machine-readable three-mode policy, permitted/prohibited content, provenance/capability/namespace/isolation/boundary | `fa1750b9d4a548a796edbb5e93d2c55e6037db5d34f7c1a4ed8e71ec91939292` |
| `tools/acceleration_policy.py` | policy validator, entry/manifest/environment/isolation checker, firing-control CLI | `e167b811118c2201b1079edfd246bcf84da50969e83527ceca9d45ce7e29b9e4` |
| `tests/test_acceleration_policy.py` | 13 permanent adversarial contamination/firing-control tests | `a4239ee1c268ef89da193220181b8af233de947008be10f9e77459b047bf145b` |
| `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md` | decision and bounded noninterference statement | `6ee465d7adb10b4fa426c4d350d0e60d89e2d455df5bdac07749fd3dd2e79735` |
| `research/receipts/xcii732-sealed-safe-acceleration-firing-control.json` | deterministic firing-control report | `d3de16ec2c1ce20d143986cbfd610310fa6cb0e4fec22b09b568431a50c0b4a6` |
| `research/sealed/sealed-clean/README.md` | policy/checker/test documentation | `213fa0402c06df34c21181c9fa7009f56e0d9818375bbdcc5cef455e6ec3b42e` |

No `src/**` file changed (no refreeze/source-identity protocol triggered):

```text
$ git --no-pager diff --name-only 404c17e6 -- src | wc -l
0
```

The frozen sealed-clean allowlist/manifests/metas and `research/sealed/frozen.json`
are unchanged (`git --no-pager diff --stat 404c17e6 -- <pins>` is empty):

```text
$ sha256sum research/sealed/sealed-clean/allowlist.json research/sealed/sealed-clean/manifest.arm.json research/sealed/sealed-clean/manifest.x86.json research/sealed/sealed-clean/meta.arm.ml research/sealed/sealed-clean/meta.x86.ml research/sealed/frozen.json
8109a809b0cb18c00da267084f47fdf025ee99242f055e264df91819145de4ab  research/sealed/sealed-clean/allowlist.json
6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e  research/sealed/sealed-clean/manifest.arm.json
e2536457b75a45cee58e10986ae57fe5cfa7c03c56dd2f756d08c0959f0f131e  research/sealed/sealed-clean/manifest.x86.json
93357596d377e8bd7eadef12fe7a0135aa92b94d456a634d7f554642fc4152d7  research/sealed/sealed-clean/meta.arm.ml
638fd71d913e44b568fbba27ebcccf568e9ae48f3d6f2f6fb27f7ee88c52cb17  research/sealed/sealed-clean/meta.x86.ml
72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578  research/sealed/frozen.json
```

## 3. Modes, invariant, content and enforcement

1. **Modes and invariant.**  The policy declares `development`, `production`
   and `sealed` (`independent_sealed: true`; `independent sealed`,
   `independent-sealed` and `independent_sealed` normalize to `sealed`).  The
   invariant is *acceleration may change execution speed only; it never
   introduces information unavailable under the sealed policy*.  The policy
   states this as a bounded policy-plus-tests formality, explicitly not a MAC
   and not a mechanised formal proof.
2. **Permitted sealed content classes.**
   `approved_immutable_kernel_image` (allowlisted sealed-clean kernel image
   pinned by frozen manifest/meta digests), `foundational_builds`,
   `generic_decoder_tables` (instruction bytes + architecture + context
   digests), and `task_local_interning_factorisation` (task-local prefix
   reuse/factorisation/content-addressed lemma re-checking).
3. **Prohibited sealed content classes.**
   `target_certificates`, `obstructions`, `dev_hints`,
   `cross_task_learned_relationships`, `prohibited_theorem_names` (the 118
   committed `Mont_help`/`Dev_moduli` helper theorem names),
   `mont_help_preloaded_image` and `target_specific_proofs`.  These are refused
   in sealed mode and, for defense in depth, as cache content in all modes;
   development retains only the separately fenced development-corpus
   `Mont_help` trust-guard opt-in (decisions 0005/0009), never a sealed-safe
   cache entry, while production/sealed refuse the preloaded image.
4. **Provenance, capabilities and immutable namespaces.**  Entries require
   exact `source`/`basis`/`tags` provenance and a declared capability
   (`approved-immutable-kernel-image`, `foundational-build`,
   `generic-instruction-effect`, `task-local-prefix-simulation`,
   `content-addressed-lemma`,
   `task-local-interning-factorisation`).  Capability/content/mode/source/basis
   must match; sealed requires its exact source and `task-<task_id>` scope;
   cross-task/shared reuse is refused.  Entries are write-once 0444 with
   `O_CREAT|O_EXCL|O_NOFOLLOW` and load-time entry/payload hash and key
   recomputation.  `tools/acceleration_policy.py validate` aligns the policy
   with the committed theorem-name table, allowlist/frozen manifests/metas,
   existing cache constants and server/driver/library-guard markers:

```text
$ python3 tools/acceleration_policy.py validate
{"capabilities": ["approved-immutable-kernel-image", "content-addressed-lemma", "foundational-build", "generic-instruction-effect", "task-local-interning-factorisation", "task-local-prefix-simulation"], "manifests_verified": 2, "modes": ["development", "production", "sealed"], "ok": true, "permitted_content_classes": ["approved_immutable_kernel_image", "foundational_builds", "generic_decoder_tables", "task_local_interning_factorisation"], "policy": "research/sealed/acceleration-policy.json", "prohibited_content_classes": ["cross_task_learned_relationships", "dev_hints", "mont_help_preloaded_image", "obstructions", "prohibited_theorem_names", "target_certificates", "target_specific_proofs"], "prohibited_theorem_names": 118}
```

## 4. Adversarial contamination suite and firing control

The 13 permanent tests in `tests/test_acceleration_policy.py` exercise every
required attack and assert a named refusal/isolation reason:

| attack | refusal / isolation evidence |
|---|---|
| prohibited theorem names | `MONT_PIN`/`DEV_B64_EQ` in provenance tags refused `prohibited-theorem-name` by checker; ordinary target task id accepted |
| poisoned caches | tampered instruction/lemma payload and malformed JSON refused by existing loaders (`entry-hash-mismatch`/`payload-hash-mismatch`/`malformed-entry`) and checker |
| modified image manifests | appended manifest refused `manifest-sha256-mismatch` (plus `meta_pin_check`); mutated freeze digest refused `freeze-digest-mismatch` |
| inherited file descriptors | reported inherited/open fds above 2 refused `inherited-fd-open`; missing server `close_fds_above_two` marker refused `server-enforcement-missing` |
| shared temp directories | duplicate/overlapping workdir or `shared_temp_dirs` refused `shared-temp-directory`; non-0700/non-fresh/unpurged/overlapping paths refused with named reasons |
| environment variables | prohibited names (`LD_PRELOAD`, `LD_AUDIT`, `TEKMERION_PRELOADED_IMAGE*`, `MONT_HELP_IMAGE`) refused `prohibited-env`; value tokens/theorem names refused `prohibited-env-value-token`/`prohibited-theorem-name-in-env` |
| cross-worker communication | channels/setsid/pgrp/plugin-in-parent/parent-mutation/duplicate-pid refused with named reasons; server retains no `Unix.setsid`/`Marshal.from_string` |
| cross-task cache entries | copied sealed entry across tasks refused `sealed-cross-task-reuse` by both `instruction_sim_cache` and `lemma_cache`; checker refuses task mismatch |
| `Mont_help`/preloaded image | trust guard exits 3 with `preloaded-image-forbidden`; policy refuses module/file/preloaded tags; allowlist and capture allowlist exclude `Mont_help` |
| sealed hit without valid provenance | wrong source, missing provenance, wrong capability refused by checker and existing loaders (`sealed-provenance-refused`, `entry-schema-mismatch`, `capability-refused`, `missing-provenance`) |

Firing control runs a sealed-mode committed-fixture sample (arm/x86
`bignum_add.o`) through cached, cached-replay and uncached paths and compares
each row to the committed XCII.724 report:

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111610/sessions.jsonl tools/cap.sh --timeout 120 16G -- python3 tools/acceleration_policy.py firing-control --workdir .bench/t11111610/firing --mode sealed --out research/receipts/xcii732-sealed-safe-acceleration-firing-control.json
cap.sh: preflight memory available_gb=57 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
acceleration_policy: firing_control rows=2 matching=2 verdict_identical=True matches_committed=True
cap.sh: group=1272419 rc=0 sampled_group_peak_rss_kb=26136 max_process_vmhwm_kb=27744 elapsed_s=0.072
```

Committed firing-control report rows: both arm and x86 objects have
`cached_state_sha256 == uncached_state_sha256 == cached_replay_state_sha256`
(arm `fdb75c1e...`, x86 `fd7610fe...`), `verdict=identical`,
`matches_committed_report=true`, `matching_rows=2`, `mismatching_rows=0`.
This is an isolated effect-level control, not a HOL/kernel run.

## 5. Tests and actual outputs

New deterministic tests (13 passed):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111610/sessions.jsonl tools/cap.sh --timeout 120 16G -- python3 -m unittest tests.test_acceleration_policy -v
...
Ran 13 tests in 0.208s

OK
cap.sh: group=1272269 rc=0 sampled_group_peak_rss_kb=20952 max_process_vmhwm_kb=26600 elapsed_s=0.271
```

Targeted cache/sealed/guard tests (52 passed):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111610/sessions.jsonl tools/cap.sh --timeout 180 16G -- python3 -m unittest tests.test_acceleration_policy tests.test_instruction_sim_cache tests.test_lemma_cache tests.test_sealed_clean_image tests.test_sealed_clean_batch tests.test_mont_help_preloaded_image -v
...
Ran 52 tests in 2.052s

OK
cap.sh: group=1272515 rc=0 sampled_group_peak_rss_kb=74492 max_process_vmhwm_kb=43464 elapsed_s=2.111
```

Full Python discovery (297 tests, skipped=1):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11111610/sessions.jsonl tools/cap.sh --timeout 300 16G -- python3 -m unittest discover -s tests -p 'test_*.py'
...
Ran 297 tests in 27.846s

OK (skipped=1)
cap.sh: group=1272897 rc=0 sampled_group_peak_rss_kb=267572 max_process_vmhwm_kb=255784 elapsed_s=27.917
```

## 6. Resource record, proof access, lint, dashboard and blob sizes

`free -g` at write time: total 125, used 68, free 2, buff/cache 52, available
57 GiB (>= 3 x 16 GiB = 48 GiB); `df -BG /mnt/1tb_kingston` available 101 GiB.
Every measurement/test ran through `tools/cap.sh ... 16G`, one heavy process at
a time; no cap fired.  The ledger
(`.bench/t11111610/sessions.jsonl`) records 10 capped invocations (including
two earlier development debugging invocations: one initial test assertion
casing failure and one relative-workdir CLI refusal, both fixed before the
final runs; all final tests/firing runs `rc=0`):

```text
$ python3 tools/session_budget.py --ledger .bench/t11111610/sessions.jsonl
kernel_sessions=10 elapsed_s=31.264 max_session_s=27.917 nonzero_rc=2
```

Proof access/exposure (§4/§7):

```text
$ python3 tools/proof_access.py status
{"content_read": false, "counts": {"dirs": 7, "files": 1393}, "exposure_log": "research/axis-a/proof-consultations.jsonl", "locked": true, ...}
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

No file under `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or
`.bench/toplevel-thms/*.ml` was read, listed or used; no HOL run was performed.
Existing live fork/parallel selftests (XCII.722/XCII.723) remain the live
process/FD/scratch isolation evidence and were not modified.

Pre-commit checks (actual; receipt_lint and dashboard check on the staged
receipt/TODO/dashboard tree):

```text
$ python3 tools/receipt_lint.py
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
dashboard_check_rc=0
$ python3 tools/session_budget.py --ledger .bench/t11111610/sessions.jsonl --receipt research/receipts/xcii732-sealed-safe-acceleration-policy.md --check
kernel_sessions=10 elapsed_s=31.264 max_session_s=27.917 nonzero_rc=2
session_budget: check=ok path=research/receipts/xcii732-sealed-safe-acceleration-policy.md
session_check_rc=0
```

Blob-size check over the implementation and receipt paths (all below the
8,388,608-byte limit; exact output appended after staging):

```text
$ { git diff --name-only 6b82e668^ 6b82e668; git diff --cached --name-only; } | sort -u > /tmp/t11111610_paths.txt
$ git ls-files -s -- $(cat /tmp/t11111610_paths.txt) | while read mode sha stage path; do printf '%s %s\n' "$(git cat-file -s "$sha")" "$path"; done | sort -rn | head -30
1966918 TODO.md
67223 research/dashboard.json
50506 tools/acceleration_policy.py
41143 research/DASHBOARD.md
31040 tests/test_acceleration_policy.py
20803 research/sealed/acceleration-policy.json
15846 research/receipts/xcii732-sealed-safe-acceleration-policy.md
14891 research/sealed/sealed-clean/README.md
9096 research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md
2437 research/receipts/xcii732-sealed-safe-acceleration-firing-control.json
```

Max blob size 1,966,918 bytes (`TODO.md`) < 8,388,608-byte limit; the receipt
itself grows only slightly by this appended verbatim output and remains far
below the limit.

## 7. Honest limits and boundary statement

- **Not a MAC and not a mechanised proof.**  The checker, namespace identity
  and hashes detect corruption and in-boundary tampering; there is no secret
  key, cryptographic signature, remote authenticated storage or formal
  noninterference proof.  The boundary statement in decision 0014 lists
  assumptions (trusted in-repo code, host OS isolation, no hostile kernel/uid
  peer, exact task-local sealed namespace), what tests demonstrate, and limits.
- **Static markers plus executable tests, not arbitrary binaries.**  The
  inherited-FD/temp/env/cross-worker checks validate isolation requests and
  require the existing server/driver/guard enforcement markers; the live
  fork/parallel selftests are the OS-isolation controls.  An adversary able to
  replace binaries or the checker/allowlist outside the boundary is out of
  scope.
- **Isolated cache layer.**  Instruction/lemma caches are not wired into the
  HOL kernel proof path; firing control is effect-level over committed fixture
  objects and makes no kernel wall-time speedup claim.
- **No coverage/reserve/soundness claim.**  No coverage cell, admission,
  reserve population, trusted base, frozen manifest or kernel semantics
  changed; proof exposure log remains 0 lines.

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=10 elapsed_s=31.264 max_session_s=27.917 nonzero_rc=2
<!-- END TEKMERION_HARNESS_SESSIONS -->
