# XCII.757 — T11.118.10 full mathematical-state snapshots with trust fence

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.10 (P0)
- Related: `AGENTS.md` §4/§7a/§7b/§8, `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`,
  `research/decisions/0009-preloaded-image-trust-fence.md`,
  `research/decisions/0011-sealed-clean-image-and-fork-server.md`,
  `research/decisions/0012-bounded-parallel-sealed-batch.md`,
  `research/decisions/0014-sealed-safe-acceleration-architecture-and-cache-policy.md`,
  `research/receipts/xcii722-sealed-clean-image-fork-server.md`,
  `research/receipts/xcii732-sealed-safe-acceleration-policy.md`
- supersedes: []
- superseded_by: null

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=63eaff3d3f2b1aa428802f2d1404c92598e4a146 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. Result in one line

T11.118.10 now has a standalone content-addressed layered mathematical-state
snapshot prototype (`tools/math_state_snapshot.py`) over nine immutable layers
including the residual-directed discovery (DSFB) layer, with a fail-closed
creation/restore trust fence, proof-carrying branch/fork/rollback/diff/merge
transitions and deterministic replay, executable development/admitted/reserve/
sealed tier policy, periodic cold-vs-restored firing control, isolation and
adversarial tamper tests; 29 tests pass, four capped verification sessions all
returned 0, the proof exposure log is 0, and the measured prototype restore
median is 2.641475 ms versus cold rebuild 2.670305 ms (speedup multiplier
1.0109) on the synthetic nine-layer fixture.  No HOL kernel-state
serialization, theorem-value marshaling, coverage, reserve, admission or HOL
speedup is claimed.

## 2. Files added

- `tools/math_state_snapshot.py` — standalone prototype (stdlib only; no HOL
  invocation, no network, no human proof file access).
- `research/sealed/math-state-snapshot-policy.json` — layers, creation
  sources/flags, trust-fence checks, tier policy, firing-control period,
  isolation rules and prohibited source references.
- `tests/test_math_state_snapshot.py` — 29 permanent tests.
- `research/receipts/xcii757-math-state-snapshot-results.json` — actual
  benchmark output (4,058 bytes, SHA-256
  `c98712465111e435ae1b083710a97838a8e910c1199a687f56d51c64a261146f`).
- `research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md`
- `research/receipts/xcii757-math-state-snapshots-with-trust-fence.md` — this
  receipt.

No `src/**` file changed; the sealed-clean image allowlist, manifests, metas
and frozen trusted-base pins are unchanged.

## 3. Layers, trust fence and transition rules

The snapshot stores nine canonical JSON layers: `foundational`, `semantic`,
`structural`, `relational`, `algebraic`, `dsfb` (residual-directed discovery
(DSFB)), `mathematical-knowledge`, `construction` and `adjudication`.  Layers
live at `objects/<sha256>.json`, manifests at `snapshots/<sha256>.json` and
transition sidecars at `transitions/<sha256>.json`; all are write-once 0444 and
verified by raw SHA-256 plus canonical-JSON equality on every load.  Snapshot
identity is the SHA-256 of the canonical manifest.

Creation is refused unless a `kernel_replay` or `approved_deterministic_build`
witness pins the committed sealed-clean `manifest_sha256`,
`image_freeze_digest` and `build_inputs_digest` (the manifest/allowlist/
toolchain/external-input/dependency-closure summary), includes a `state_digest`
binding all layer digests and assumption/dependency declarations, and binds
the foundational layer's kernel fingerprint.  The witness flags
`development_session_deletion`, `target_specific_knowledge` and
`prohibited_knowledge_included` must be false; the 118-name prohibited theorem
table, prohibited module/file names, preloaded/Marshal tokens and forbidden
flags are refused fail-closed.

Restore checks, in order and before any obligation callback: prohibited
environment variables/value tokens; inherited FD set (declared or detected);
fresh private 0700 scratch directory; snapshot raw hash and canonical bytes;
layer object hashes/sizes; creation witness digest/pins/flags; full transition
chain via deterministic replay; semantic-context equality; knowledge-policy
equality; tier/task/worker/run isolation; kernel-state fingerprint equality;
and unchanged immutable store fingerprint.  The verdict and manifest record
the fingerprint's `constants`, `axioms`, `definitions`, `constants_sha256`,
`axioms_sha256` and `definitions_table_digest`, the snapshot/state digests,
the image/build pins and `kernel_fingerprint_verified_before_obligation: true`.
The permitted development detail and the admitted/reserve/sealed policy are
enforced as described in decision 0017.

Create/branch/fork/rollback/merge write proof-carrying transition sidecars;
verification deterministically replays each transition from its inputs (merge
reruns the three-way rule) and recomputes the resulting snapshot digest.
Merge checks assumption, dependency, layer-requirement and ancestry
compatibility and refuses conflicts.  `FiringControl` replays the snapshot
independently every policy period (default 3), fails closed on mismatch or
cold-provider error and refuses further restores on that control.

## 4. Tests and security evidence (actual outputs)

Targeted permanent tests (capped `2G`, one process at a time):

```text
$ TEKMERION_CAP_LEDGER=.bench/t11_118_10/final_sessions.jsonl tools/cap.sh --timeout 600 2G -- python3 -m unittest tests.test_math_state_snapshot -q
cap.sh: preflight memory available_gb=11 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
----------------------------------------------------------------------
Ran 29 tests in 0.370s

OK
cap.sh: group=2999948 rc=0 sampled_group_peak_rss_kb=22452 max_process_vmhwm_kb=25276 elapsed_s=0.416
```

The tests cover content-addressed immutable layers; creation refusals for
development-session deletion/target flags, prohibited theorem names/modules/
files/tokens, wrong image pins/build inputs/source/protocol and missing
fingerprint/state-digest binding; restore recording the fingerprint in verdict
and manifest; fingerprint mismatches before obligation; modified snapshot/
layer/transition refusal; forged root/witness/image-pin/dependency refusal;
cross-policy/cross-task/cross-worker/cross-run restore refusal; cheap
branch/fork, diff, rollback ancestry, disjoint merge, conflicts and
assumption/dependency compatibility; proof-carrying transition tamper and
parent contamination; deterministic replay; tier policy including persisted
sealed refusal, same-trusted-run admission, cold replay and
`persisted_snapshot_used: false`; periodic firing-control match/mismatch/
failure; environment/FD/temp/shared-temp/frozen-image isolation; and no human
proof path reference.

Policy and compatibility checks (capped `1G`):

```text
$ TEKMERION_CAP_LEDGER=.bench/t11_118_10/final_sessions.jsonl tools/cap.sh --timeout 300 1G -- python3 tools/math_state_snapshot.py validate-policy
cap.sh: preflight memory available_gb=12 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
math_state_snapshot: OK layers=9 tiers=admitted,development,production,reserve,sealed prohibited_theorem_names=118 arm_manifest=6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e arm_freeze=3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01
cap.sh: group=3000000 rc=0 sampled_group_peak_rss_kb=27676 max_process_vmhwm_kb=29596 elapsed_s=0.050
$ TEKMERION_CAP_LEDGER=.bench/t11_118_10/final_sessions.jsonl tools/cap.sh --timeout 300 1G -- python3 tools/acceleration_policy.py validate
cap.sh: preflight memory available_gb=12 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
{"capabilities": ["approved-immutable-kernel-image", "content-addressed-lemma", "foundational-build", "generic-instruction-effect", "task-local-interning-factorisation", "task-local-prefix-simulation"], "manifests_verified": 2, "modes": ["development", "production", "sealed"], "ok": true, "permitted_content_classes": ["approved_immutable_kernel_image", "foundational_builds", "generic_decoder_tables", "task_local_interning_factorisation"], "policy": "research/sealed/acceleration-policy.json", "prohibited_content_classes": ["cross_task_learned_relationships", "dev_hints", "mont_help_preloaded_image", "obstructions", "prohibited_theorem_names", "target_certificates", "target_specific_proofs"], "prohibited_theorem_names": 118}
cap.sh: group=3000049 rc=0 sampled_group_peak_rss_kb=25024 max_process_vmhwm_kb=26328 elapsed_s=0.050
```

Proof access and exposure log:

```text
$ python3 tools/proof_access.py status | grep -E '"locked"|"content_read"'
  "content_read": false,
  "locked": true,
      "locked": true,
      "locked": true,
      "locked": true,
$ wc -l research/axis-a/proof-consultations.jsonl
0 research/axis-a/proof-consultations.jsonl
```

Capped session ledger for the final verification commands:

```text
$ python3 tools/session_budget.py --ledger .bench/t11_118_10/final_sessions.jsonl
kernel_sessions=4 elapsed_s=1.690 max_session_s=1.174 nonzero_rc=0
```

## 5. Measurements (actual output, honest scope)

Measurement command (capped `1G`, synthetic nine-layer fixture with 16 entries
per non-foundational layer, 50 iterations, image pins from the committed ARM
sealed-clean meta/manifest):

```text
$ TEKMERION_CAP_LEDGER=.bench/t11_118_10/final_sessions.jsonl tools/cap.sh --timeout 600 1G -- python3 tools/math_state_snapshot.py bench --workdir .bench/t11_118_10/bench_final --iterations 50 --entries 16 --out research/receipts/xcii757-math-state-snapshot-results.json
cap.sh: preflight memory available_gb=11 requested_cap_kb=1048576 required_available_kb=3145728 safety_factor=3 verdict=allow override=0
math_state_snapshot bench: snapshot=c16a95d679d300840bc397ec9a02e4d1a0348ce0f177ca9f02ac20c09a5725ed restore_median_ms=2.641475 startup_pin_verify_median_ms=0.527053 cold_rebuild_median_ms=2.670305 speedup_multiplier=1.0109 restore_over_cold_ratio=0.9892 branch_median_ms=3.840762 diff_median_ms=5.632694 merge_median_ms=20.855803 replay_median_ms=1.756029 verify_median_ms=1.829031 firing_match=True state_digest=754f03ad120b012f246023f971dd39fcec3aeb2bb1fbaee566f95e6872f2f430
cap.sh: group=2999838 rc=0 sampled_group_peak_rss_kb=31528 max_process_vmhwm_kb=31528 elapsed_s=1.174
```

Matched scope: cold is creating a fresh content-addressed store from scratch
for the same synthetic state; restored is the full trust-fence restore
(snapshot/layer hashes, witness pins, transition replay, fingerprint,
isolation).  At this fixture size and overhead the restore/cold ratio is
approximately 0.99 with the multiplier approximately 1.01; no meaningful
speedup is claimed.  The fixture kernel fingerprint is explicitly synthetic and
not a HOL kernel run; no theorem value is marshaled, no HOL kernel-state
serialization exists, and no HOL end-to-end restoration multiplier, coverage,
reserve or admission claim is made (the blocker is the no-marshal rule plus
the absence of a production witness producer; cold replay remains the
approved source of a real kernel fingerprint, with existing sealed-clean
startup measurements recorded in XCII.722).

## 6. Derived reports, lint and blob-size check

Derived reports refreshed after the receipt/TODO commit (dashboard, marginal
cost, lifecycle performance and performance ambitions) and checked
byte-current:

```text
$ python3 tools/research_dashboard.py --check
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
$ python3 tools/marginal_cost.py --check
marginal_cost: accepted=279/898 windows=9 measured_receipts=62 measured_kernel_sessions=2748 measured_elapsed_s=105504.033 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
$ python3 tools/lifecycle_perf_receipt.py --check
lifecycle_perf_receipt: check=ok runs=3 stages=10 json=research/axis-a/lifecycle-perf-receipt.json md=research/axis-a/lifecycle-perf-receipt.md
$ python3 tools/performance_ambitions_report.py --check
performance_ambitions_report: check=ok metrics=6 kernel_startup=gap, exact_certificate=achieved_stretch, relationship_discovery=achieved_initial, peak_memory=gap, end_to_end_sealed=gap, multi_task_throughput=gap
$ python3 tools/receipt_lint.py --self-test
receipt_lint self-test ok: 19 cases
$ python3 tools/receipt_lint.py
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

Blob sizes in bytes (descending) of the new/changed paths, all below the
8,388,608-byte limit (this receipt itself is also verified below the limit by
the same final `git ls-files -s`/`git cat-file` check):

```text
$ git ls-files -s -- TODO.md tools/math_state_snapshot.py tests/test_math_state_snapshot.py research/sealed/math-state-snapshot-policy.json research/receipts/xcii757-math-state-snapshot-results.json research/decisions/0017-full-mathematical-state-snapshots-with-trust-fence.md research/DASHBOARD.md research/dashboard.json research/CLAIMS.md research/axis-a/marginal-cost.json research/axis-a/marginal-cost.md research/axis-a/lifecycle-perf-receipt.json research/axis-a/lifecycle-perf-receipt.md research/axis-a/performance-ambitions.json research/axis-a/performance-ambitions.md | awk '{print $2}' | git cat-file --batch-check='%(objectsize)' | sort -rn
2011566
492591
113095
98519
83403
66856
56533
53567
49065
45250
39539
32640
10844
6195
4058
```

<!-- TEKMERION_HARNESS_SESSIONS -->
kernel_sessions=4 elapsed_s=1.690 max_session_s=1.174 nonzero_rc=0
<!-- END TEKMERION_HARNESS_SESSIONS -->
