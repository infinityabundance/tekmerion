# T11.139.40 — owner-authorised single sealed protected attempt on `x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`

T11.139.40 (P0). This receipt records the completion of the final sealed-evaluation
readiness steps and the single owner-authorised protected attempt on
`x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` under the superseding
preregistration and stopping rule. **The protected kernel replay closed with an
independent `CheckedVerdict`** (`hyp=0`, `frees=0`, `mask=[1, 2, 3]`), with one
automatic structural constructor retry and `hand_choice_count=0`.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.139.40 (P0)
- Clean freeze/tool commit A: `21a7212beeb4a97a4b47d59259873d1645d7b3d0`
- Clean finalisation commit B: `217af9f51b17581c29b2ddf7bdbf82fbe24d81e2`
- Frozen engine: `research/sealed/frozen.json` SHA-256
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`
  (`sealed-engine-freeze/v2`, construction closure
  `ff05e56c97cde5b89028b963a3fcb1373edcd14c64decfb8679a0e4f9d8c6bc8`)
- Active preregistration: `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule_finalised.json`
  (68,029 B, SHA-256 `7bb0521855fba9c19a9b04164d7a24bcdef00b8c04c8f87b08adacca070ac150`),
  a cryptographically linked finalisation copy of the preserved original
  `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule.json`
  (65,483 B, SHA-256 `42a436f2dab77f7f20926985e1e89092f1fd84c1dbfa6552319bc697a0240129`,
  byte-identical and untouched)
- Evidence directory: `research/receipts/t11_139_final_spend/`
- No Python interpreter or Python tool was invoked. No `CAP_GUARD_OVERRIDE` was
  used. No mathematical engine edits or refreeze occurred. The protected query
  text remains excluded from the git tree via `.git/info/exclude`.

## 1. Owner authorisation and finalisation

The owner directive conditionally authorised one sealed attempt on
`x86.bignum_tomont_p384` under superseding preregistration `42a436f2`, freeze
`4d3458d8` and construction closure `ff05e56c`, conditional on all registered
readiness requirements passing. The authorisation wording is recorded in the
finalised copy's `owner_authorization` and `finalises` blocks; the preserved
original's `owner_authorization` remains unchanged (`granted=false`,
`status=awaiting_owner_authorization`).

| Finalisation artifact | Bytes | SHA-256 |
|---|---:|---|
| `research/sealed/x86_bignum_tomont_p384/guard-manifest.json` | 785 | `1c87148278de49c9d66a3029cf9b2ac4a97641f7f0e1ab16f60b2a89e8f85f95` |
| `research/sealed/x86_bignum_tomont_p384/harness-manifest-jail.json` | 1,648 | `b055f053e7eee21f5eeb9e95331734ab43694065889124171f2bff5ee5d64ec5` |
| `research/sealed/x86_bignum_tomont_p384/freeze-attestation.json` | 962 | `0b0d53044209db3da66f9ce7fc73f9839cc49d1ea3dd4c5887ffcd7922ebcdb7` |
| `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_superseding_stopping_rule_finalised.json` | 68,029 | `7bb0521855fba9c19a9b04164d7a24bcdef00b8c04c8f87b08adacca070ac150` |

`target/release/guard --attest` wrote the attestation and
`--verify-attestation` printed `ATTESTATION_VERIFIED` with
`freeze_tag=source_commit=21a7212beeb4a97a4b47d59259873d1645d7b3d0`,
`tools_tree_digest=9ddf92927bbb7b954c7c7fa9166070fbeda6b191ae63137aa33203a5b686d5c4`,
`emitters=arm,x86`.

### 1.1 Protected identity binding

- Object: `.bench/s2n-bignum/x86/p384/bignum_tomont_p384.o`, 2,232 bytes,
  SHA-256 `4db531ab86c688e26d19b0f9d72b1586c612ec0578ea50bacb49c54cd1663838`
  (hashed only; not decoded, disassembled or printed).
- Pre-registered query path:
  `research/sealed/queries/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt`.
  The path was absent at finalisation; the orchestrator staged it from the
  preregistered public query source `.bench/problems.json#query` using the native
  `target/debug/sealed_population2_build_artifacts` extractor in a scratch
  directory, then copied it to the preregistered path. The digest matched the
  preregistered `query_sha256` exactly:
  `5e676f7bf0c98055e76884d608d3d8cd3b6986b863758e4be21a45f9133b2335`
  (665 bytes). The query file is kept out of git via `.git/info/exclude`.

## 2. Native plan gate and preflight

The target was removed from the active reserve through the new generic native
apply-spend tool (commit `21a7212b`) before the sealed-eval guard path:

| Reserve state | Before | After |
|---|---|---|
| `research/axis-a/sealed-reserve.json` | 32 tasks, SHA-256 `8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba` | 31 tasks, SHA-256 `8f82dd710c9eb336d0a16c74410dfbf6b231239dbc11fcfacf6072c119bf5fa3`, task-list SHA-256 `1f95f310170508428b84eb3e6b09dab1947a158174d9857f25b5a9f46e7e0197` |
| Archive | — | `research/axis-a/sealed-reserve-v6.json` byte-identical to pre-spend active (`8341623d…`) |
| `research/axis-a/sealed-reserve-spent.json` | 8 ids, SHA-256 `bedc2b8307700934f2b279461a45426e7f447333484672185916697af4ba7de9` | 9 ids, SHA-256 `c6d65b639453c6e5c013cb6b49bfdf491b76444aa1ef3396d18da9263dce2431` |
| Pre-spend spent snapshot | — | `research/axis-a/sealed-reserve-spent-pre-t11-139-final-spend.json` (`bedc2b83…`) |

The plan-only route gate printed:

```text
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=242
PLAN_ONLY arch=x86 task=x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT op=tomont out=unwritten
PLAN_GATE OK task=x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arch=x86 op=tomont expected_route=forward-mont observed_route=forward-mont rc=0 answer_written=no workdir_entries=0
PLAN_GATE_ALL_OK count=1
```

`target/debug/sealed_spend_gate` reported attempt budget 1 (`--require-attempt-budget`).

`target/debug/sealed_preflight` at the registered 8G / 600 s condition (using
`--receipts-at 217af9f51b17581c29b2ddf7bdbf82fbe24d81e2`) printed:

```text
PREFLIGHT CHECK blindness OK selected_tasks_named=[x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT] op_tokens_named=[tomont] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT] relaxed_ops=[tomont] relaxation_kinds=[publicly-enumerated-reserve] corpus=git:217af9f51b17581c29b2ddf7bdbf82fbe24d81e2
PREFLIGHT CHECK freeze_identity OK freeze_tag=21a7212beeb4a97a4b47d59259873d1645d7b3d0 resolved=21a7212beeb4a97a4b47d59259873d1645d7b3d0 source_commit=21a7212beeb4a97a4b47d59259873d1645d7b3d0
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=b055f053e7eee21f5eeb9e95331734ab43694065889124171f2bff5ee5d64ec5 guard=1c87148278de49c9d66a3029cf9b2ac4a97641f7f0e1ab16f60b2a89e8f85f95 freeze=4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea attestation=0b0d53044209db3da66f9ce7fc73f9839cc49d1ea3dd4c5887ffcd7922ebcdb7
PREFLIGHT CHECK reserve OK reserve=31 selected=1 spent_sources=2 leaks=0
PREFLIGHT OK
```

The clean-image audit printed:

```text
sealed_clean_image: audit OK arch=x86 freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
```

Host memory available was 95 GiB before emission and 95 GiB before the cold
capture (the 16G cap's 3× preflight requires 48 GiB); disk had 135 GB free.

## 3. SINGLE protected emission attempt

The registered emission command ran once at the 16G / 900 s condition. Exact
output:

```text
cap.sh: preflight memory available_gb=95 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=242
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=86 total=351
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_139_final_spend/emission/answer.txt mode=answer task=x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT entry=9 last=242 neg=true accumulate=[2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 17, 20, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31, 32, 33, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 60, 63, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 103, 106, 108, 109, 110, 111, 112, 113, 114, 115, 116, 117, 118, 119, 123, 124, 125, 126, 127, 128, 129, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 146, 149, 151, 152, 153, 154, 155, 156, 157, 158, 159, 160, 161, 162, 164, 165, 166, 167, 168, 169, 170, 171, 174, 177, 179, 180, 181, 182, 183, 184, 185, 186, 187, 188, 189, 190, 194, 197, 199, 200, 201, 202, 203, 204, 205, 206, 207, 208, 209, 210, 215, 217, 219, 221, 223, 225, 226, 231, 232, 233, 234, 235, 236] bytes=822001
cap.sh: group=234682 rc=0 sampled_group_peak_rss_kb=6340 max_process_vmhwm_kb=6340 elapsed_s=0.078
```

Emitted answer: `.bench/t11_139_final_spend/emission/answer.txt`, 822,001 bytes,
SHA-256 `310629a33a740f7bde51bb938430712f5a917746d8a285f5576ec6f64d86fe03`.
The exact bytes were preserved and fed unchanged to the cold capture;
`answer.fed` is byte-identical (same SHA-256).

## 4. ONE cold kernel capture and independent adjudication

The cold capture ran once at the registered 16G outer cap / 1200 s outer
timeout, inner kernel 900 s. Its complete outcome:

```text
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=45a966b1731ceff8b0b67c0fe29b5032106daf4a704684b3b8fd84b3d29cc7ef hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=4db531ab86c688e26d19b0f9d72b1586c612ec0578ea50bacb49c54cd1663838
===COLD_DONE===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=249161 rc=0 sampled_group_peak_rss_kb=569468 max_process_vmhwm_kb=569468 elapsed_s=104.791
CheckedVerdict theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=45a966b1731ceff8b0b67c0fe29b5032106daf4a704684b3b8fd84b3d29cc7ef answer_sha256=310629a33a740f7bde51bb938430712f5a917746d8a285f5576ec6f64d86fe03 object_sha256=4db531ab86c688e26d19b0f9d72b1586c612ec0578ea50bacb49c54cd1663838 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
===KERNEL ATTEMPT=== attempts=2 final=2 outcome=checked hand_choice_count=0
===KERNEL ATTEMPT=== attempt 1 constructor=X86_MK_EXEC_RULE rc=0 adjudicator_rc=None status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_final_spend/cold/run/verdict.attempt1.transcript sha256=1e31bf292cc3ea1d3f216170097dccb886e845dd4b9994933e3d647452fa907f failure_class=structural_signature message_bytes=324 message_lines=3
===KERNEL ATTEMPT=== attempt 2 constructor=X86_MK_CORE_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_final_spend/cold/run/verdict.attempt2.transcript sha256=b92d68362dc7a0008a329e3b6354b81887c8ec5de5e69aa1b860595a972eecb7 failure_class=- message_bytes=- message_lines=-
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=234830 rc=0 sampled_group_peak_rss_kb=941408 max_process_vmhwm_kb=857916 elapsed_s=208.000
```

The automatic retry is the single standard structural `bytes_loaded` constructor
retry preregistered in `attempt_budget.stopping_rule` and observed in the
T11.139.32 rehearsal: no manual switch, no second capture, no hand choice.

Cold-capture manifest highlights:

```text
cold_bin=.../cold_build/sealed_clean_cold.exe sha256=84b1413387e4a1c9e673e429affd516b75a2a56ddb16da2088f42326a656148d
exec_ctor=X86_MK_CORE_EXEC_RULE
exec_ctor_default=X86_MK_EXEC_RULE
exec_ctor_explicit=false
exec_ctor_attempts=2
exec_ctor_manual_switch=0
hand_choice_count=0
object=.../bignum_tomont_p384.o sha256=4db531ab86c688e26d19b0f9d72b1586c612ec0578ea50bacb49c54cd1663838
statement=.../x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt sha256=5e676f7bf0c98055e76884d608d3d8cd3b6986b863758e4be21a45f9133b2335
expected_statement_source=sealed-manifest (conclusion derived in capture)
expected_statement_sha256=45a966b1731ceff8b0b67c0fe29b5032106daf4a704684b3b8fd84b3d29cc7ef
expected_object_sha256=4db531ab86c688e26d19b0f9d72b1586c612ec0578ea50bacb49c54cd1663838
upstream_proof=.../bignum_tomont_p384.ml reachable=no read=no
answer=.../answer.txt sha256=310629a33a740f7bde51bb938430712f5a917746d8a285f5576ec6f64d86fe03
answer_fed=.../answer.fed sha256=310629a33a740f7bde51bb938430712f5a917746d8a285f5576ec6f64d86fe03
adjudicator=.../target/debug/adjudicate sha256=1c58b4fe56a1930338c0139dc5c45737a4c626c9a249608c5c41427b48c5c587
cold_wall_s=104.793879
cold_exit_code=0
```

Independent adjudication (`target/debug/adjudicate`, preregistered arguments)
printed the `CheckedVerdict` line above and exited 0.

## 5. Stopping-rule outcome and disclosures

- **Outcome class:** successful `CheckedVerdict` (target-dependent, final). No
  retry, no second target, no changed condition or engine.
- **Infrastructure events:** none during the attempt; no stopping-rule recovery
  was invoked.
- **Protected target access before the experiment:** none by the frozen engine.
  Orchestrator operations before the attempt were limited to the preregistered
  public query staging and object/query identity hashing (no decode,
  disassembly, content print or proof consultation).
- **Provenance/identity disclosure (debug tooling):** commit `21a7212b` added the
  generic native reserve apply-spend tool and tests; building it transiently
  rebuilt the debug tooling with dev-profile binaries, changing hashes away from
  the preregistered values. Before any engine target access, the seven pinned
  debug tools were rebuilt at the pre-change commit `61ced1ad` with the
  repository test profile (`opt-level=1`, `debug=0`, one codegen unit) and all
  seven hashes match the preregistration exactly:
  `adjudicate 1c58b4fe…`, `capture_outcome a2578706…`,
  `sealed_clean_capture 9448737c…`, `sealed_preflight 50427a3e…`,
  `sealed_spend_gate e15b379e…`, `sealed_clean_image bf23fd18…`,
  `freeze_sealed_engine 2fb3c85c…`. Release `emit` (`d703b3b4…`) and `emit_x86`
  (`2a6a5706…`), `guard` (`c7016eee…`) and `frozen.json` (`4d3458d8…`) were
  unchanged throughout. The prereg's `frozen_engine_pin` binary hashes were
  therefore matched by the attempt; the full identity list is in
  `research/receipts/t11_139_final_spend/engine_identity_post.txt`.
- **Engine/freeze integrity:** `freeze_sealed_engine --verify` printed
  `verify=ok` before emission and after the attempt.
- **Reserve accounting:** the target is recorded as spent in
  `research/axis-a/sealed-reserve-spent.json`; the pre-spend active reserve is
  archived byte-identically as `research/axis-a/sealed-reserve-v6.json`; the
  pre-spend spent ledger is snapshotted as
  `research/axis-a/sealed-reserve-spent-pre-t11-139-final-spend.json`. No OTS
  stamp was created (the old OTS stamper is a Python venv and Python is banned;
  no OTS was required by the preregistration).
- **Evidence extraction:** the `.bench/t11_139_final_spend/` scratch was deleted
  after copying the evidence files listed in `evidence_digests.txt`. All
  committed evidence files are below 8 MiB. The protected query text and the
  oversized cold loader binary remain outside the committed evidence set.
- **No coverage change:** this receipt records a protected construction/kernel
  outcome; it does not admit the target. Official coverage remains 283/898.
  Admission work is queued after the evaluation (T11.139.35).

## 6. Scientific reading

Under the frozen engine, the fixed superseding preregistration and the
registered resource conditions, the autonomous engine emitted an answer for the
protected `x86.bignum_tomont_p384` target on its single attempt, and the
independent cold kernel replay closed it with `hyp=0`, `frees=0`, axiom mask
`[1, 2, 3]`, `hand_choice_count=0`, and independent adjudicator exit status 0.
This is evidence of blind autonomous generalisation on this protected target.
It does not by itself establish generalisation across all unseen arithmetic
implementations, and it is not an admission or coverage claim.
