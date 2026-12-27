# T11.139.37 — Superseding immutable sealed preregistration with corrected stopping rule for `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`

- **Status:** working tree; version control, commit and push are handled by the
  orchestrator (no git write was performed in this task).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`,
  `37f72a6c4b5f49289377512de65c80d10e1d82c0`.
- **New superseding preregistration:**
  `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json`
  (65,483 bytes, SHA-256 (Secure Hash Algorithm, 256-bit)
  `42a436f2dab77f7f20926985e1e89092f1fd84c1dbfa6552319bc697a0240129`,
  `schema = tekmerion.preregistration.v1`,
  `status = awaiting_owner_authorization`, `protected_probe_performed = false`,
  `reserve_spend = false`, `owner_authorization.required = true`,
  `owner_authorization.granted = false`).
- **Preserved previous preregistration:**
  `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json`
  (40,096 bytes, SHA-256
  `995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04`),
  **unchanged and byte-identical**.
- **Final freeze:** `research/sealed/frozen.json`, schema
  `sealed-engine-freeze/v2`, SHA-256
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`,
  unchanged.
- **Scope:** write a new immutable superseding preregistration that corrects
  only the stopping/recovery policy (the previous record is preserved
  immutable), with an explicit owner-qualified stopping rule and infrastructure
  recovery policy; validate it with native tools; report honestly. No spend, no
  protected probe, no protected query/answer/object/proof read or hash, no
  engine/freeze/reserve/coverage/admission edit, no git write.

## 1. Result in one paragraph

The new superseding preregistration
`research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json`
was written (65,483 B, SHA-256 `42a436f2…`) with
`status = awaiting_owner_authorization`, `protected_probe_performed = false`,
`reserve_spend = false`, `owner_authorization.required = true` and
`owner_authorization.granted = false`. It carries the same target/query
metadata, frozen engine pin, freeze `4d3458d8`, 19-source closure `ff05e56c…`,
release `emit` (`d703b3b4…`) / `emit_x86` (`2a6a5706…`), registered 16G/8G caps
and 2G light stage, 900 s kernel/emission, 1200 s outer and 600 s preflight
timeouts, attempt budget 1, target bindings, regression gate, pending digest
fields, honest rehearsal status and prohibited-access/no-Python statements as
the previous preregistration. It adds an explicit top-level `stopping_rule`
and an identical `infrastructure_recovery_policy`, plus a `supersedes` block
naming the preserved previous record and its SHA-256, and a
`superseding_change` description. The corrected rule states: the experiment
begins when the engine accesses the target (emission included); infrastructure
failures (host-memory preflight refusal, jail launch failure before target
execution, independently established infrastructure failure) permit
retry/controlled recovery only under the identical frozen engine,
configuration, target, resource conditions and evaluation policy, with no
engine edits and no condition changes; all target-dependent outcomes (pre-kernel
emission refusal, emission timeout/resource exhaustion, construction resource
exhaustion; kernel refusal/residual obligations, kernel timeout/resource
exhaustion, successful `CheckedVerdict`) are final; a completed emission
preserves exact answer bytes and SHA-256 and is reused unmodified; the
development agent must not inspect protected target-dependent intermediate
results during recovery; recovery is recorded as an infrastructure event with
evidence of the independent infrastructure failure while experimental outcome
recording remains unchanged. The previous preregistration and both withdrawn
predecessors are byte-identical and untouched. No protected target, object,
query, answer or proof was accessed, read, listed, hashed, decoded, disassembled
or spent; `research/sealed/queries/` was not accessed; no Python interpreter was
invoked.

## 2. Files and digests

| File | Bytes | SHA-256 | State |
|---|---:|---|---|
| `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json` | 65,483 | `42a436f2dab77f7f20926985e1e89092f1fd84c1dbfa6552319bc697a0240129` | **new**, `awaiting_owner_authorization` |
| `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json` | 40,096 | `995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04` | preserved immutable, byte-identical |
| `research/sealed/x86_bignum_tomont_p384/preregistration.json` | 7,870 | `478539527d24352744e5c60281131176b69e65f867c428c7ef68242fe21b144c` | withdrawn unspent, untouched |
| `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json` | 8,947 | `12f7c09078c1b76f2d75c60c51dc50e5716844afe329db107505f07e76b60bed` | withdrawn unspent, untouched |
| `research/sealed/frozen.json` | 17,985 | `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea` | unchanged |
| `research/receipts/t11_139_superseding_preregistration.md` | this file | — | **new** |

No existing file under `research/sealed/**` was modified or deleted; the new
preregistration is an added file. The two pre-existing untracked files
(`Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
not touched.

## 3. Superseding change and field-level diff vs the previous preregistration

The new file carries a `supersedes` object naming
`research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json`
(SHA-256 `995cb4a8…`, 40,096 B), with `preserved_immutable = true` and
`preserved_byte_identical = true`, and a statement that this file only
corrects/supersedes the stopping/recovery policy. It also carries a
`superseding_change` description and a `supersedes.unchanged_conditions` block
recording the unchanged freeze, closure, engine binaries, caps, timeouts,
attempt budget and evaluation policy.

Field-level diff summary derived from the two JSON documents:

| Field | Change |
|---|---|
| `schema`, `status`, `repository`, `branch`, `protected_probe_performed`, `reserve_spend`, `withdrawn_predecessors`, `target`, `targets`, `selected_task_ids`, `selected_count`, `max_targets`, `blindness_check`, `relaxations`, `target_bindings`, `frozen_engine_pin`, `regression_gate`, `rehearsal_status`, `claim_class`, `claim_class_detail`, `generator_exposure`, `decisions_referenced`, `prohibited_access_statement`, `no_spend_statement`, `no_python`, `python_invoked` | **unchanged / byte-identical** |
| `generated_for` | updated to describe the superseding record and stop for owner authorisation |
| `generated_at_utc` | updated to `2026-12-27T17:00:49Z` |
| `generated_by` | updated to record the superseding native generation and validation |
| `clean_head` | updated to starting HEAD `37f72a6c4b5f49289377512de65c80d10e1d82c0` |
| `supersedes` | **added** (previous path/SHA-256/bytes, preservation and unchanged-conditions statement) |
| `superseding_change` | **added** |
| `stopping_rule` | **added** (owner-qualified stopping/recovery rule) |
| `infrastructure_recovery_policy` | **added** (identical to `stopping_rule`) |
| `attempt_budget.stopping_rule` | updated to the corrected classification; `max_attempts = 1`, `max_targets = 1`, `one_target_only = true`, `attempt_number = 1`, `spent_targets_planned` and `protocol` unchanged |
| `execution_mode.cap_policy` | updated so a host-memory preflight refusal is an infrastructure failure retryable only under identical conditions; `memory_cap = 16G`, `preflight_memory_cap = 8G`, `light_stage_cap = 2G`, `kernel_timeout_s = 900`, `emission_timeout_s = 900`, `outer_timeout_s = 1200`, `preflight_timeout_s = 600` and all other execution-mode fields unchanged |
| `expected_verdict_requirements.note` | clarified target-dependent finality and reference to the stopping rule; theorem, `hyp = 0`, `frees = 0`, mask `[1, 2, 3]`, adjudicate rc and hand-choice count unchanged |
| `digests.status` | wording updated to record T11.139.33 and T11.139.37 did not create the pending manifests; `frozen_json_sha256` unchanged and the other three digests remain `null` (not fabricated) |
| `exact_commands.preflight_primary`, `exact_commands.plan_gate` | active preregistration path updated to the superseding file; caps, timeouts and all other command fields unchanged |
| `exact_commands.command_commit_pin_note` | updated to name the superseding file and preserve the owner-authorisation/commit-pin requirement |
| `pipeline_inputs_pending_orchestrator.preregistration` | updated to the superseding file |
| `pipeline_inputs_pending_orchestrator.digest_fill_requirement` | wording updated to the superseding file; the pending manifests/attestation remain pending after owner authorisation |
| `owner_authorization.note` | updated to name the superseding record; `required = true`, `granted = false`, `withdrawn_unspent = false`, `status = awaiting_owner_authorization` unchanged |

Verified unchanged pinned identities: freeze SHA-256 `4d3458d8…`, 19-source
closure SHA-256 `ff05e56c…`, release `emit` SHA-256 `d703b3b4…`, release
`emit_x86` SHA-256 `2a6a5706…`, adjudicator/bridge/image/source digests,
`target.query_sha256 = 5e676f7bf0c98055e76884d608d3d8cd3b6986b863758e4be21a45f9133b2335`,
and the null protected-identity binding fields (`object_sha256`,
`expected_statement_sha256`, `expected_answer_sha256`,
`expected_answer_bytes`).

## 4. Stopping rule and infrastructure recovery policy (full table)

`stopping_rule` and `infrastructure_recovery_policy` are identical objects in
the new preregistration (`stopping_equals_infra_policy = true`).
`rule_version = T11.139.37-superseding-stopping-rule-1`,
`schema = tekmerion.stopping-rule.v1`.

**Experiment start.** The experiment begins when the frozen engine accesses
the protected target (its object/statement) inside the sealed jail; it does not
begin merely when the kernel, wrapper, jail, preflight or cap process starts.
Emission is part of autonomous construction by the engine.

| Category | Outcome class | Rule | Recording / effect |
|---|---|---|---|
| Infrastructure failure | `host_memory_preflight_refusal` | Retry/controlled recovery permitted ONLY under identical frozen engine, configuration, target, resource conditions and evaluation policy; no engine edits, no condition changes; pre-target failure (nothing target-dependent ran) | Recorded as an infrastructure event with evidence of the independent infrastructure failure; not a target-dependent experimental outcome; host must pass the same preflight (no cap lowering, no `CAP_GUARD_OVERRIDE`) |
| Infrastructure failure | `jail_launch_failure_before_target_execution` | Same identical-condition retry/recovery rule; failure before the engine accesses the target | Recorded as an infrastructure event with the failing command/stage, `rc` and evidence; experimental outcome recording unchanged |
| Infrastructure failure | `independently_established_infrastructure_failure` | Same identical-condition retry/recovery rule; failure independently established as infrastructure-caused (for example host crash, lost mount or harness failure) and not target-dependent | Recorded as an infrastructure event with independent evidence; experimental outcome recording unchanged |
| Target-dependent (pre-kernel emission) | `target_dependent_emission_refusal` | **Final**; no retry under any condition or engine | Recorded as the experimental result and stops |
| Target-dependent (pre-kernel emission) | `emission_timeout_or_resource_exhaustion` | **Final**; no retry under any condition or engine | Recorded as the experimental result and stops |
| Target-dependent (pre-kernel emission) | `construction_resource_exhaustion` | **Final**; no retry under any condition or engine | Recorded as the experimental result and stops |
| Target-dependent (kernel) | `kernel_refusal_or_residual_obligations` | **Final**; no retry under any condition or engine | Recorded as the experimental result and stops |
| Target-dependent (kernel) | `kernel_timeout_or_resource_exhaustion` | **Final**; no retry under any condition or engine | Recorded as the experimental result and stops |
| Target-dependent (kernel) | `successful_checked_verdict` | **Final**; the recorded result | Recorded unchanged (only a verdict meeting the expected requirements counts as checked) |

Pre-kernel emission outcome classes are also listed explicitly under
`pre_kernel_emission_outcome_classes`: `target_dependent_emission_refusal`,
`emission_timeout_or_resource_exhaustion`, `construction_resource_exhaustion`.

Additional policy components:

- **Completed emission preservation.** If emission completed, preserve the
  exact emitted answer bytes at
  `.bench/t11_139_final_spend/emission/answer.txt` and its SHA-256 digest.
  Infrastructure recovery must reuse that exact answer and must NOT regenerate,
  rewrite, re-emit or modify it.
- **Development-agent inspection restriction during recovery.** The development
  agent must not read, list, copy, hash, decode, print, grep or otherwise
  inspect protected target-dependent intermediate results during recovery.
  Protected intermediate paths recorded: `.bench/t11_139_final_spend/emission/`,
  `.bench/t11_139_final_spend/emission/answer.txt`,
  `.bench/t11_139_final_spend/cold/`,
  `.bench/t11_139_final_spend/cold/run/answer.fed`,
  `.bench/t11_139_final_spend/cold/run/verdict.transcript`, and any other
  protected target-dependent intermediate output under
  `.bench/t11_139_final_spend/` or `research/receipts/t11_139_final_spend/`.
  Only the owner-authorised orchestrator/supervising process, the committed
  native sealed pipeline tools it executes (`sealed_preflight`,
  `sealed_spend_gate`, `sealed_clean_capture`, `adjudicate`,
  `freeze_sealed_engine`, `guard`), and the trusted proof kernel/independent
  adjudicator may inspect them. The development agent, its subagents/delegated
  processes, and any process or person editing engine/bridge/constructor/routing
  code must not inspect them. Future recovery must preserve this restriction.
- **Recovery event recording.** Record recovery as an `infrastructure_event`
  with evidence of the independent infrastructure failure (failing stage,
  command, `rc`, captured output/ledger entry; independent evidence of the
  infrastructure cause; confirmation that no target-dependent result was
  produced or that a completed emitted answer is preserved byte-identical with
  its SHA-256). Experimental outcome recording remains unchanged.
- **Prohibited actions during recovery.** No engine edits, no configuration,
  cap or timeout changes, no target or query changes, no regeneration or
  modification of an emitted answer, no retry of a target-dependent outcome
  under any condition, no development-agent inspection of protected
  target-dependent intermediate results, and no protected probe, access or
  spend without explicit owner authorisation.
- **Attempt budget.** Infrastructure recovery is not a second experimental
  attempt: `max_attempts = 1` remains the experimental attempt budget for the
  single authorised experiment, and infrastructure events are recorded
  separately.

## 5. Native validations and freeze verification

`jq -e .` accepts the new JSON. The native
`target/debug/attempt_budget validate-preregistration` parses the full document
and validates the preregistered budget:

```text
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
```

The native `target/debug/sealed_preflight` and
`target/debug/sealed_spend_gate` were deliberately **not** run: no
orchestrator-prepared guard manifest, harness manifest or freeze attestation
exists yet, the digest pins are deliberately `null`, and the plan gate's
plan-only route path would read the protected object and query (prohibited).
The preregistration keeps every field those tools read from the previous
record unchanged.

Freeze verification before documentation/other edits (after writing the new
preregistration), through the mandatory capped wrapper:

```text
free -g: total 125, used 108, free 14, shared 0, buff/cache 4, available 17; Swap total 125, used 104, free 21
cap.sh: preflight memory available_gb=17 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=3514407 rc=0 sampled_group_peak_rss_kb=12600 max_process_vmhwm_kb=12600 elapsed_s=0.336
freeze_verify_pre_rc=0
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
```

Freeze verification after all edits is recorded in §8. `research/sealed/frozen.json`
remains SHA-256 `4d3458d8…` before and after.

## 6. Protected target and prohibited access

No file under `research/sealed/queries/` was accessed, listed, read, decoded,
hashed or printed. No protected query, answer, evidence or proof was opened,
read, copied, hashed, decoded, disassembled or printed. The protected target
`x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` and its object
`.bench/s2n-bignum/x86/p384/bignum_tomont_p384.o` were not opened, read, hashed,
decoded, disassembled, emitted or kernel-checked. No protected spend was
performed (`reserve_spend = false`, `protected_probe_performed = false`). All
metadata was taken from the committed previous preregistration and public
ledger metadata; the native freeze verifier reads the freeze's `target_identity`
metadata inputs by design and surfaced only `verify=ok`. No engine, bridge,
kernel, freeze, reserve, coverage, admission or historical receipt was
modified.

## 7. Resource record

No heavy run was needed. `free -g` at the start reported total 125 GiB, used
107 GiB, free 14 GiB, shared 0 GiB, buff/cache 4 GiB and available 17 GiB
(swap total 125 GiB, used 104 GiB, free 21 GiB); disk on the project volume had
138G free (well above the 3 GiB floor). The only capped command was the native
freeze verification at the 2G light-stage cap through `tools/cap.sh`
(`sampled_group_peak_rss_kb=12600`, `max_process_vmhwm_kb=12600`, no cap fired,
`CAP_GUARD_OVERRIDE` never used). No proof build, emission, kernel run or
protected probe was run.

## 8. Checks

```text
=== jq -e . preregistration ===
JQ_VALID=yes
=== sha256sum new / previous / withdrawn / frozen ===
42a436f2dab77f7f20926985e1e89092f1fd84c1dbfa6552319bc697a0240129  research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json
995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04  research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json
478539527d24352744e5c60281131176b69e65f867c428c7ef68242fe21b144c  research/sealed/x86_bignum_tomont_p384/preregistration.json
12f7c09078c1b76f2d75c60c51dc50e5716844afe329db107505f07e76b60bed  research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
=== wc -c new preregistration ===
65483 research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json
=== native attempt_budget validate-preregistration ===
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
=== freeze verify (after all edits) ===
free -g: total 125, used 108, free 14, shared 0, buff/cache 4, available 17; Swap total 125, used 103, free 21
cap.sh: preflight memory available_gb=17 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=3515160 rc=0 sampled_group_peak_rss_kb=17096 max_process_vmhwm_kb=17096 elapsed_s=0.114
freeze_verify_post_rc=0
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
=== todo_index --root . ===
todo_index: wrote research/todo-index.json (2176046 B) and research/todo-index.md (1306198 B); total=3689 open=2076 done=1613 active=121 open_backlog=1955 archive=1613
todo_index_rc=0
=== todo_lint --root . ===
todo_lint: OK TODO.md=99991 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_lint_rc=0
=== receipt_lint research/receipts (final line) ===
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
=== blob sizes > 8 MiB among touched/new files ===
over8MB_count=0
  65483 research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json
  99991 TODO.md
=== tracked diff stat ===
 CHANGELOG.md             | 15 +++++++++++++++
 README.md                |  2 ++
 TODO.md                  |  3 ++-
 research/todo-index.json |  2 +-
 research/todo-index.md   |  2 +-
 5 files changed, 21 insertions(+), 3 deletions(-)
=== new untracked files (not staged) ===
research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json
research/receipts/t11_139_superseding_preregistration.md
=== staged entries (none expected) ===
```

## 9. Disclosures and limits

- **No Python (AGENTS.md §11).** No Python interpreter was used to create,
  edit, build, test, measure or verify any result; no `.py` file was edited.
  All commands used shell utilities (`jq`, `sha256sum`, `wc`, `stat`, `free`,
  `df`, `date`, `diff`, `grep`) plus committed native Rust binaries
  (`attempt_budget`, `freeze_sealed_engine`, `todo_index`, `todo_lint`,
  `receipt_lint`) and `tools/cap.sh`. `python_invoked = false` in the
  registration.
- **Version control left to the orchestrator.** No git write was performed in
  this task; the new preregistration, this receipt and the documentation/TODO
  changes are left in the working tree. The orchestrator must verify and
  commit the superseding preregistration and any finalisation before an
  authorised spend.
- **Pending identity bindings.** The protected object SHA-256, the expected
  statement/answer digests, the guard manifest, the harness-manifest-jail and
  the freeze attestation remain pending (`null`) with explicit status; no value
  is fabricated. They are to be completed by the orchestrator after owner
  authorisation in a clean finalisation commit before any preflight.
- **Query path not verified.** The pre-registered query path
  `research/sealed/queries/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt`
  was not listed, opened, hashed or verified; its content and the
  pre-registered `query_sha256 = 5e676f7b…` must be confirmed by the
  orchestrator before launch.
- **Rehearsal honesty.** Unchanged from the previous preregistration: the
  native pipeline passed on the permitted `x86.bignum_tomont_p384_alt` at the
  preregistered host-compliant 2G diagnostic only; the real-cap 16G rehearsal
  has not passed and remains pending compliant host memory (at least 48 GiB
  available for 16G, 24 GiB for 8G preflight).
- **TODO size.** `TODO.md` is at the 100,000-byte hard limit; this task
  condensed its own T11.139.37 entry/progress to
  **99,991 bytes** without weakening other tasks. Orchestration should archive
  completed work when convenient.
- **No engine/freeze/reserve edit.** No engine, bridge, kernel, freeze,
  reserve, coverage, admission or historical receipt was modified; no refreeze,
  no reserve spend, no owner authorisation granted.
