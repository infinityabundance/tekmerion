# T11.139.32 — Real-cap sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`

- **Status:** working tree; version control, commit and push are handled by the
  orchestrator (no git write was performed in this task).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `ee9206762ff6d6e49e36ccb064b74a3c266fb7f4`.
- **Target:** `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`
  (permitted development/admitted target, `official_accepted`, absent from
  `research/axis-a/sealed-reserve.json`; **not** the protected sealed target
  `x86.bignum_tomont_p384`).
- **Final freeze:** `research/sealed/frozen.json`, schema
  `sealed-engine-freeze/v2`, SHA-256 (Secure Hash Algorithm, 256-bit)
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`.
- **Receipt:** this file. Verbatim evidence is under
  `research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/`; every
  individual file there is below 8,388,608 bytes (largest
  `cold_sealed_plugin.ml`, 834,643 B).
- **Scope:** native-only real-cap rehearsal of the sealed pipeline on the
  permitted development/admitted target with final freeze `4d3458d8`, at the
  registered real resource conditions that the earlier rehearsal could not run
  (16G cap for sealed-jail emission and cold kernel capture, 8G cap for native
  preflight, 900 s kernel/emission timeout, 1200 s outer timeout, 600 s
  preflight timeout, attempt budget 1). This new receipt and evidence directory
  are separate from the preserved prior 2G host-compliant diagnostic
  (`research/receipts/t11_139_sealed_pipeline_rehearsal.md` and
  `research/receipts/t11_139_sealed_pipeline_rehearsal/`), which was not
  modified. No engine, bridge, kernel, HOL Light (Higher-Order Logic) library,
  freeze, admission, coverage, reserve, protected target or historical receipt
  was modified.

## 1. Result in one paragraph (honest)

The full native sealed pipeline ran end-to-end at the **registered real
resource conditions** on `x86.bignum_tomont_p384_alt` with clean HEAD
`ee920676` and final freeze `4d3458d8`, and every stage succeeded without a
cap fire, timeout, refusal or override. With 106 GiB of available memory
recorded at preregistration, the mandatory `tools/cap.sh` 3x preflight allowed
the real 8G preflight, 16G emission and 16G cold-capture commands:

- freeze verification before and after: `verify=ok` both times;
- guard manifest attestation and verification: `attestation_rc=0`,
  `verify_attestation_rc=0`;
- native `target/debug/sealed_preflight` under the real **8G** cap:
  `PREFLIGHT OK` for blindness, freeze_identity, jail_selftest, digest_pins
  and reserve (group peak 141,700 KiB, elapsed 2.126 s);
- native `target/debug/sealed_spend_gate --require-attempt-budget`: route
  `forward-mont`, attempt budget 1, plan-only (`answer_written=no`,
  `workdir_entries=0`);
- sealed-clean image audit: `SEALED_CLEAN_IMAGE_AUDIT_OK`, image manifest and
  meta byte-identical to the committed pins;
- sealed-jail emission at the real **16G** cap / **900 s** timeout through the
  frozen release `emit_x86`: 822,139 B, SHA-256
  `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131`,
  byte-identical to the verified `p384_alt` tactic (group peak 6,348 KiB,
  elapsed 0.073 s);
- sealed-clean cold kernel capture at the real **16G** cap (inner **900 s**,
  outer **1200 s**): the existing audited sealed-clean x86 image returned
  `CheckedVerdict theorem=BIGNUM_TOMONT_P384_ALT_CORRECT ... hyp=0 frees=0
  mask=[1, 2, 3]`, the independent `target/debug/adjudicate` returned rc=0,
  and the recorded ledger has `outcome=checked`, `hand_choice_count=0`, with
  the standard structural x86 `bytes_loaded` constructor automatic retry
  (`exec_ctor=X86_MK_CORE_EXEC_RULE`, attempts 2). The outer cold-capture
  group peak was 939,232 KiB (max process VmHWM 862,884 KiB), elapsed 222.346 s;
  the inner cold loader peak was 675,484 KiB, elapsed 118.929 s. No cap fired.

No protected target was accessed, probed, decoded or spent; no protected
preregistration was written; no reserve, freeze, query, engine or coverage file
changed. No Python (interpreter) was used to create, edit, build, test, measure
or verify any result; no `.py` file was edited.

## 2. Native-only pipeline map and executed stages

Every stage used the committed native Rust binaries and shell wrappers; no
Python helper was run.

| Stage | Command / native path used | Cap, timeout | Outcome |
|---|---|---|---|
| freeze verify pre | `target/debug/freeze_sealed_engine --verify --manifest research/sealed/frozen.json` | 2G light wrapper, 120 s | `verify=ok`, rc=0 |
| guard attestation | `target/release/guard --attest ... --freeze-tag ee920676... --emitter arm=... --emitter x86=...` | uncapped light | `ATTESTATION_WROTE`, rc=0 |
| guard verification | `target/release/guard --verify-attestation ...` | uncapped light | `ATTESTATION_VERIFIED`, rc=0 |
| native preflight | `target/debug/sealed_preflight` (default 8G light jail self-test) | **8G**, 600 s | `PREFLIGHT OK`, rc=0 |
| launch routing gate | `target/debug/sealed_spend_gate --require-attempt-budget` | 8G light wrapper, 180 s outer / 120 s inner | `PLAN_GATE_ALL_OK`, rc=0 |
| image audit | `target/debug/sealed_clean_image audit` | uncapped light | `SEALED_CLEAN_IMAGE_AUDIT_OK`, rc=0 |
| launch / emission | `tools/sealed_jail.sh` in sealed-eval mode with frozen release `emit_x86` | **16G**, 900 s | 822,139 B `86bafd9c...`, rc=0 |
| cold kernel capture | `target/debug/sealed_clean_capture --mode cold` | **16G**, inner 900 s, outer 1200 s | `CheckedVerdict`, rc=0 |
| independent adjudication | `target/debug/adjudicate` on final transcript/fed answer | uncapped light | `CheckedVerdict`, rc=0 |
| freeze verify post | `target/debug/freeze_sealed_engine --verify` | 2G light wrapper, 120 s | `verify=ok`, rc=0 |

The plan-only routing gate and the two freeze verifications are light stages
and were run under their previously registered light wrapper caps; the
registered heavy conditions are the 8G preflight and the 16G emission and
cold capture, and all three ran at those real caps. No cap was raised above
16G and `CAP_GUARD_OVERRIDE` was never used.

## 3. Preregistration, manifests and digests

The fresh preregistration carries the explicit markers `rehearsal: true`,
`protected_target: false`, `reserve_spend: false`, pins clean HEAD
`ee9206762ff6d6e49e36ccb064b74a3c266fb7f4` and freeze
`4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`, binds the
target, object, statement source, expected statement/artifact/answer digests,
the exact commands, the real resource conditions, and records 106 GiB
available at preregistration (`MemAvailable` 111,369,980 kB).

| File (under `research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/`) | Bytes | SHA-256 |
|---|---:|---|
| `preregistration.json` | 17,687 | `4ab1a2495850abc462a29dbf0f060b45e1095d887800b04245b940ecc6c15f90` |
| `harness-manifest-jail.json` | 1,384 | `5347aa831fd00f28a321030faa38301f8565f6090eef9bff9bed1398d600f516` |
| `guard-manifest.json` | 504 | `b630139e75952aa8bd675cebdb8541aecfc5b6bf5f5515fdd12b2fcc75fb89cf` |
| `freeze-attestation.json` | 1,004 | `c8a2e72000c11ffa0db347038e09c5a0e7982a5af84c1e78b35fda85cc704433` |
| `statement.txt` | 669 | `becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0` |
| `preflight-stamp.json` | 4,409 | `912cc687d5ceba4a933464055971c13f146b4458f3e4b2ed9f7e0273cafa5dc0` |
| `guard_attestation.out` | 3,009 | `2d570175528eefcd747a35f6c2adf36bdc26a03221b3906ee8b946cf7386d688` |
| `image_audit.out` | 286 | `06a926f61e18519d6a5849513ae9543972c2e7eb8f12e9aa1c4663e193abfd82` |
| `image_pins.txt` | 555 | `7edaad664281c566a52b05f73775723d97fbae390cab3ce10e9f1f5084f49a4a` |

Guard attestation highlights (verbatim from `guard_attestation.out`):

```text
ATTESTATION_WROTE path=research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/freeze-attestation.json manifest_sha256=b630139e75952aa8bd675cebdb8541aecfc5b6bf5f5515fdd12b2fcc75fb89cf freeze_tag=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 freeze_commit=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 source_commit=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 tools_tree_digest=9ddf92927bbb7b954c7c7fa9166070fbeda6b191ae63137aa33203a5b686d5c4 emitters=arm,x86
ATTESTATION_VERIFIED path=research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/freeze-attestation.json freeze_tag=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 source_commit=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 tools_tree_digest=9ddf92927bbb7b954c7c7fa9166070fbeda6b191ae63137aa33203a5b686d5c4 emitters=arm,x86
```

Pinned statement and artifact inputs (recorded in `engine_identity_pre.txt`,
`engine_identity_post.txt` and `cold_manifest_real_16g.txt`):

```text
statement          research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/statement.txt
                   sha256=becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0 (669 bytes)
object             .bench/s2n-bignum/x86/p384/bignum_tomont_p384_alt.o
                   sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d (2240 bytes)
expected statement sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066
expected object    sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
expected answer    sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131 (822139 bytes)
```

## 4. Engine, freeze and image identity before and after

`research/sealed/frozen.json` remained
`4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea` before and
after; native freeze verification reported `verify=ok` both times. Release
emitter digests, native pipeline binaries, tools scripts, bridge sources and
image pins were byte-identical before and after (`engine_identity_pre.txt`,
`engine_identity_post.txt`):

```text
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
1c58b4fe56a1930338c0139dc5c45737a4c626c9a249608c5c41427b48c5c587  target/debug/adjudicate
2fb3c85c8bc43dfac6d67d9297af05d8bb7eae516f34bc63ab38ed6a5ec64b18  target/debug/freeze_sealed_engine
50427a3e2fce74c1452becbd5d7d26b3145ca1f8bf7abaf9e6027ff0278fcac4  target/debug/sealed_preflight
9448737cc7afbd64bd53ffdfdbc8681024684b1373caee3a1c67096c673625fc  target/debug/sealed_clean_capture
bf23fd18de7e27bcbf857281c9b60b001511f171f4880535391e2e1fe97ed195  target/debug/sealed_clean_image
e15b379ee1cb55e3748b4f4b365919104e0471c2f61afbbc307b4e8998e5b5f5  target/debug/sealed_spend_gate
c7016eee78624ef423596e9811fc34d2fd8d22ef31a518d399745c23637f6214  target/release/guard
7f2a16d291a978b1c0113d4059dbf5f70891ff53b30db199ff252ab3f8fedf8c  tools/sealed_jail.sh
ab25daa1cf79d1b709b3ce0b6d783782e73b11f2946e5d4a9e16546ec8b669f0  tools/sealed_capture.sh
28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17  tools/bridge_cmul.ml
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a  tools/bridge.ml
```

The native freeze-v2 verifier output before and after (verbatim):

```text
cap.sh: preflight memory available_gb=106 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=19237 rc=0 sampled_group_peak_rss_kb=6164 max_process_vmhwm_kb=17624 elapsed_s=0.104
freeze_verify_pre_rc=0
cap.sh: preflight memory available_gb=101 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=49865 rc=0 sampled_group_peak_rss_kb=6208 max_process_vmhwm_kb=17872 elapsed_s=0.102
freeze_verify_post_rc=0
```

The existing sealed-clean x86 image was audited natively (`image_audit.out`):

```text
sealed_clean_image: audit OK arch=x86 freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
image_audit_rc=0
```

and its manifest/meta are byte-identical to the committed pins
(`image_pins.txt`): both manifests hash to
`06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a` and both
metas to `672164a096befbc8438cbaf998bc0cbe5dfe70a1a4913e62cc22847985ed5c21`.

Tracked diffs were empty apart from this receipt and the task's documentation
updates (`TODO.md`, `README.md`, `CHANGELOG.md`); the regenerated
`research/todo-index.*` matched HEAD byte-for-byte, and no
engine/bridge/kernel/library file changed. The
protected target `x86.bignum_tomont_p384` was **not accessed, probed, decoded
or spent**: no command opened, read, decoded, listed or printed any file under
`research/sealed/queries/` or `research/sealed/x86_bignum_tomont_p384/`, no
protected object/proof/query was used, and no protected preregistration was
written. The tracked reserve and freeze files show no diff
(`research/sealed/frozen.json` `4d3458d8...`,
`research/axis-a/sealed-reserve.json`
`8341623d7775259a99ed3fffd15d8536a1dd7e8af5926b7df7fbdeec4295ba`,
`research/axis-a/sealed-reserve-spent.json`
`bedc2b8307700934f2b279461a45426e7f447333484672185916697af4ba7de9`). Because
the required native `freeze_sealed_engine --verify` recomputes digests over
the frozen `target_identity` inputs (which include the sealed query manifest),
that verifier read those inputs to hash them by design; its output surfaced
only `verify=ok` and the manifest path, and no query content was decoded,
printed or used.

## 5. Stage-by-stage verbatim outcomes

### 5.1 Real native preflight (8G cap, 600 s timeout)

`preflight_real_8g.out` and `preflight-stamp.json`:

```text
cap.sh: preflight memory available_gb=106 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
PREFLIGHT CHECK blindness OK selected_tasks_named=[x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT] op_tokens_named=[tomont] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT] relaxed_ops=[tomont] relaxation_kinds=[rehearsal-development-target] corpus=git:ee9206762ff6d6e49e36ccb064b74a3c266fb7f4
PREFLIGHT CHECK freeze_identity OK freeze_tag=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 resolved=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4 source_commit=ee9206762ff6d6e49e36ccb064b74a3c266fb7f4
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=5347aa831fd00f28a321030faa38301f8565f6090eef9bff9bed1398d600f516 guard=b630139e75952aa8bd675cebdb8541aecfc5b6bf5f5515fdd12b2fcc75fb89cf freeze=4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea attestation=c8a2e72000c11ffa0db347038e09c5a0e7982a5af84c1e78b35fda85cc704433
PREFLIGHT CHECK reserve OK reserve=32 selected=1 spent_sources=2 leaks=0
PREFLIGHT OK
cap.sh: group=20313 rc=0 sampled_group_peak_rss_kb=141700 max_process_vmhwm_kb=138508 elapsed_s=2.126
preflight_real_8g_rc=0
```

### 5.2 Launch routing gate (plan-only, 8G light wrapper)

`plan_gate_real_8g.out`:

```text
cap.sh: preflight memory available_gb=105 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
  ROUTE_SELECTION basis=conclusion class=forward-mont
  ROUTE_REASON reason=forward-mont-x86 limbs=6 last=304
  PLAN_ONLY arch=x86 task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT op=tomont out=unwritten
PLAN_GATE OK task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT arch=x86 op=tomont expected_route=forward-mont observed_route=forward-mont rc=0 answer_written=no workdir_entries=0
PLAN_GATE_ALL_OK count=1
cap.sh: group=21144 rc=0 sampled_group_peak_rss_kb=9852 max_process_vmhwm_kb=6396 elapsed_s=0.144
plan_gate_rc=0
```

### 5.3 Sealed-jail emission at the real 16G cap / 900 s timeout

`emission_real_16g.out`, sealed-eval mode with the rehearsal guard manifest
and freeze attestation and the frozen release `emit_x86`:

```text
cap.sh: preflight memory available_gb=105 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=304
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=86 total=351
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/emission/answer.txt mode=answer task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT entry=9 last=304 neg=true accumulate=[3, 7, 9, 10, 12, 14, 15, 17, 19, 20, 22, 24, 25, 27, 29, 30, 34, 37, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 54, 55, 56, 57, 59, 60, 61, 62, 63, 65, 66, 67, 68, 69, 71, 72, 73, 74, 75, 77, 78, 79, 80, 81, 83, 84, 85, 86, 87, 91, 94, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 111, 112, 113, 114, 116, 117, 118, 119, 120, 122, 123, 124, 125, 126, 128, 129, 130, 131, 132, 134, 135, 136, 137, 138, 140, 141, 142, 143, 144, 148, 151, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 168, 169, 170, 171, 173, 174, 175, 176, 177, 179, 180, 181, 182, 183, 185, 186, 187, 188, 189, 191, 192, 193, 194, 195, 197, 198, 199, 200, 201, 205, 208, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 222, 224, 225, 226, 227, 228, 229, 230, 231, 234, 237, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 255, 258, 261, 262, 263, 264, 265, 266, 267, 268, 269, 270, 271, 272, 277, 279, 281, 283, 285, 287, 288, 293, 294, 295, 296, 297, 298] bytes=822139
cap.sh: group=21533 rc=0 sampled_group_peak_rss_kb=6348 max_process_vmhwm_kb=6348 elapsed_s=0.073
emission_real_16g_rc=0
```

The emitted answer is 822,139 B, SHA-256
`86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131`;
`cmp` against the verified `p384_alt` tactic
(`research/receipts/t11_139_seven_construction_verification_measurements/p384_alt_emitted.tactic`)
reported `BYTE_IDENTICAL_TO_VERIFIED_P384_ALT_TACTIC=yes`.

### 5.4 Cold kernel capture at the real 16G cap (inner 900 s / outer 1200 s)

`cold_capture_real_16g.out`, `cold_manifest_real_16g.txt`,
`cold_attempt-ledger_real_16g.json`. The driver compiled the cold loader and
per-obligation plugin under the 16G cap (build cap lines in
`cold_loader_build.log`, `cold_plugin_build.log`,
`cold_plugin_attempt1.build.log`; the largest build peak was 883,708 KiB
during the first plugin compile, well below 16G), then ran the sealed-clean
x86 image. Verbatim manifest highlights:

```text
mode=sealed-clean-cold
task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
arch=x86
image_dir=/mnt/1tb_kingston/Tekmerion/.bench/sealed-clean/x86/image
image_manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a
image_freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f
cold_bin=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/cold/cold_build/sealed_clean_cold.exe sha256=84b1413387e4a1c9e673e429affd516b75a2a56ddb16da2088f42326a656148d
exec_ctor=X86_MK_CORE_EXEC_RULE
exec_ctor_default=X86_MK_EXEC_RULE
exec_ctor_explicit=false
exec_ctor_attempts=2
exec_ctor_manual_switch=0
hand_choice_count=0
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_tomont_p384_alt.o sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
statement=/mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/statement.txt sha256=becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0
expected_statement_source=expected-statements.csv
expected_statement_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066
expected_object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_tomont_p384_alt.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/emission/answer.txt sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/cold/run/answer.fed sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131
plugin=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/cold/plugin_build/sealed_plugin.cmxs sha256=f84fd343bdd5641ab20a85fa6da4c7b609b103b3daf96fa5f6cd2e186d70ab60
cold_pid=36804
cold_wall_s=118.931277
cold_exit_code=0
isolation_manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a
isolation_freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f
isolation_kernel_state_constants=1740
isolation_kernel_state_axioms=3
isolation_kernel_state_definitions=1662
adjudicator=/mnt/1tb_kingston/Tekmerion/target/debug/adjudicate sha256=1c58b4fe56a1930338c0139dc5c45737a4c626c9a249608c5c41427b48c5c587
```

The verdict/console tail (verbatim; the final transcript is
`cold_verdict_real_16g.transcript`):

```text
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_ALT_CORRECT conclusion_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
===COLD_DONE===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=36834 rc=0 sampled_group_peak_rss_kb=675484 max_process_vmhwm_kb=675484 elapsed_s=118.929
CheckedVerdict theorem=BIGNUM_TOMONT_P384_ALT_CORRECT conclusion_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066 answer_sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131 object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
===KERNEL ATTEMPT=== attempts=2 final=2 outcome=checked hand_choice_count=0
===KERNEL ATTEMPT=== attempt 1 constructor=X86_MK_EXEC_RULE rc=0 adjudicator_rc=None status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/cold/run/verdict.attempt1.transcript sha256=02cff87f74a8cd7f06281b6e5c9633496b4046c1f3cd258dfc78a5fcc2070e93 failure_class=structural_signature message_bytes=336 message_lines=3
===KERNEL ATTEMPT=== attempt 2 constructor=X86_MK_CORE_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_pipeline_rehearsal_realcap/cold/run/verdict.attempt2.transcript sha256=7f8827e6ead2d45563c6b1eaec562ce65b3f27d94fe45196a7875dd8a35cdd48 failure_class=- message_bytes=- message_lines=-
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=24542 rc=0 sampled_group_peak_rss_kb=939232 max_process_vmhwm_kb=862884 elapsed_s=222.346
cold_capture_real_16g_rc=0
```

The console's pre-adjudication interim ledger summary shows
`outcome=incomplete` / attempt 2 `status=unknown reason=kernel-exit-0` before
the adjudicator runs; the saved final ledger
`cold_attempt-ledger_real_16g.json` has `outcome=checked`, attempt 1
`status=failed reason=bytes_loaded-constructor-mismatch`, attempt 2
`status=passing reason=adjudicated-checked adjudicator_rc=0`. This is the same
expected native-driver ordering as the prior rehearsal and the admitted
observation; `hand_choice_count=0`.

### 5.5 Independent adjudicate

`adjudicate_independent.out`, re-run directly on the final transcript and fed
answer bytes:

```text
CheckedVerdict theorem=BIGNUM_TOMONT_P384_ALT_CORRECT conclusion_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066 answer_sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131 object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
adjudicate_independent_rc=0
```

`capture_outcome role --transcript ...` (diagnostic only, not on the verdict
path) returned rc=0 (`capture_outcome_role.out`).

## 6. Saved evidence

All files are under
`research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/`. Every file is
below 8,388,608 bytes; the largest is `cold_sealed_plugin.ml` at 834,643 B.
Per-file SHA-256 for every evidence file is in `evidence_digests.txt`. The
exact executed command lines are saved in `commands.txt`. Key artifacts:

| File | Bytes | SHA-256 |
|---|---:|---|
| `commands.txt` | 5,666 | `df8cb668035b1949a0f7c773ad09cc96925ed3ce5296e3b8002228b437e5c9ea` |
| `preregistration.json` | 17,687 | `4ab1a2495850abc462a29dbf0f060b45e1095d887800b04245b940ecc6c15f90` |
| `harness-manifest-jail.json` | 1,384 | `5347aa831fd00f28a321030faa38301f8565f6090eef9bff9bed1398d600f516` |
| `guard-manifest.json` | 504 | `b630139e75952aa8bd675cebdb8541aecfc5b6bf5f5515fdd12b2fcc75fb89cf` |
| `freeze-attestation.json` | 1,004 | `c8a2e72000c11ffa0db347038e09c5a0e7982a5af84c1e78b35fda85cc704433` |
| `statement.txt` | 669 | `becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0` |
| `preflight-stamp.json` | 4,409 | `912cc687d5ceba4a933464055971c13f146b4458f3e4b2ed9f7e0273cafa5dc0` |
| `preflight_real_8g.out` | 1,415 | `10a94db8b6bcd72c1d4afb98cb5ffd0893b577722543974544c97fc4c99c44f4` |
| `plan_gate_real_8g.out` | 687 | `50ec9eb854c1d7aceaa4f26df67245516ede79bb4499d02c7b98a4679347cd12` |
| `emission_real_16g.out` | 1,645 | `41edfd47ab72b2670a1a914652f1d7ab289da375a3d669ef25912572bb495b71` |
| `emitted_answer_real_16g.fed` | 822,139 | `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131` |
| `cold_capture_real_16g.out` | 810,111 | `63248b211ed3626298cd174dbc73f8cadcda43bf5ce34530d14c70857ce28d9c` |
| `cold_manifest_real_16g.txt` | 4,393 | `8d4d5f9d947c0227686ca30e10d6b60f1235111f4b9e8331aa64db783d8934de` |
| `cold_attempt-ledger_real_16g.json` | 2,192 | `c9520eeba282f9fd64723f27488b58d03e07fb197908c576115d6346c776b629` |
| `cold_verdict_real_16g.transcript` | 802,325 | `7f8827e6ead2d45563c6b1eaec562ce65b3f27d94fe45196a7875dd8a35cdd48` |
| `cold_verdict_attempt1.transcript` | 788,347 | `02cff87f74a8cd7f06281b6e5c9633496b4046c1f3cd258dfc78a5fcc2070e93` |
| `cold_isolation_real_16g.txt` | 902 | `4971f0c91cc3875078c1c54c918d8e9703dc5f177a8e9668ffa678559232a963` |
| `cold_sealed_plugin.ml` | 834,643 | `338f3220230bfda580728ae92c5ef4991a63883b3680655e4d2f594877a923d0` |
| `answer_fed_real_16g.fed` | 822,139 | `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131` |
| `adjudicate_independent.out` | 417 | `4b983dd5f56c360406cc04561a1bfa9d8d6a7475615b7ee33fef4c5f4d471d14` |
| `verdict_lines_real_16g.txt` | 2,496 | `5fce7cfb68507d819fb46c5259db61e04e432b25282861d3968cb127e574e809` |
| `guard_attestation.out` | 3,009 | `2d570175528eefcd747a35f6c2adf36bdc26a03221b3906ee8b946cf7386d688` |
| `freeze_verify_pre.out` | 357 | `b07602a382bd262c94d05680bc80eb0cd1a489edb652471e4fabcc23e6237970` |
| `freeze_verify_post.out` | 358 | `715dea9820d57f1049eb1209d5ec934c1970c68f3e6a2202e3dfdcb95134ce04` |
| `engine_identity_pre.txt` | 3,498 | `9efd5ecf9e94033fae9b97c5e8f8d34ea4dcbdaddcefae12e6cc1ac3a19cabcb` |
| `engine_identity_post.txt` | 7,405 | `8aff18a92d4993933780c3ae65df73c54bd0206e17ee8200524c774f956f8ebe` |
| `image_audit.out` | 286 | `06a926f61e18519d6a5849513ae9543972c2e7eb8f12e9aa1c4663e193abfd82` |
| `image_pins.txt` | 555 | `7edaad664281c566a52b05f73775723d97fbae390cab3ce10e9f1f5084f49a4a` |
| `cold_loader_build.log` | 1,189 | `9f1200636c0da4fd16777a56760c2e0b4a33194091e8d3cdf616c8ae882de7d6` |
| `cold_plugin_build.log` | 546 | `e90fb2d67cc3b7d391ad67d1026aab3b6e6b53766ff343bfd9f2fb385e05d7f5` |
| `cold_plugin_attempt1.build.log` | 545 | `13b1e0c469b056589596d08b92e74dbcc8f90daec94a8dc4d5bbd46aef5134aa` |
| `cold_setup.stub` | 134 | `7c1b69dc5612045b42e9fa993decebede7275f6a929009893e9316ed92fb52e3` |
| `cap_ledger.jsonl` | 123 | `1e2428508749c7f1adbf2410396aac79974d12cb5ff29f2554a211fe6e8cb68e` |
| `capture_outcome_role.out` | 26 | `f99fef212dde453f49e550106c2be824ce1fcea163bba50b7194b88ba484a3e2` |
| `rehearsal_summary_lines.txt` | 12,554 | `dd428682da894cc4315b5867ba514f0bb8a938dcae1545de862ff0966855450f` |
| `scratch_evidence_digests.txt` | 7,202 | `0aba4fe4da2b50f45dc12445c3dfff4c1b43d0c248b9eb366694cbcd646f9127` |
| `checks.out` | 3,711 | `c3c258accc04510d80b4e772de537abc2d361e85e1acd3e641049afb127c5c8e` |

(Byte sizes and SHA-256 for every file, including the remaining free-memory
snapshots and `checks.out`, are in `evidence_digests.txt`.) `cap_ledger.jsonl`
is the outer emission cap ledger (the cold-capture cap lines are in
`cold_capture_real_16g.out` and the build logs). Scratch under
`.bench/t11_139_sealed_pipeline_rehearsal_realcap/` was deleted after evidence
extraction; the cleanup line and hashes of scratch-only binaries
(`sealed_clean_cold.exe` `84b14133...`, `sealed_plugin.cmxs` `f84fd343...`)
are recorded in `scratch_evidence_digests.txt`.

## 7. Resource record

`free -g` was recorded before every heavy or capped stage and after the cold
capture (`free_before_*.txt`, `free_after_cold_real_16g.txt`,
`free_after_all.txt`). At preregistration and the start of the real-cap run the
host reported total 125 GiB, used 19 GiB, free 96-97 GiB, shared 3 GiB,
buff/cache 13 GiB, **available 106 GiB** (`MemAvailable` 111,369,980 kB);
available stayed 100-106 GiB through preflight, emission and cold capture and
was 100-101 GiB after all stages. This is well above the 48 GiB required by the
3x rule for a 16G cap and the 24 GiB required for the 8G preflight. The project
volume had 138G free before and after (above the 3 GiB floor). Every heavy
command ran through `tools/cap.sh`, one at a time, with the single
heavy-session lock; no cap fired and `CAP_GUARD_OVERRIDE` was never used. Peak
usage was far below the caps: 16G cap stages peaked at 6,348 KiB (emission
group), 883,708 KiB (plugin compile group), 675,484 KiB (inner cold loader),
and 939,232 KiB (outer cold capture group, max process VmHWM 862,884 KiB).
The captured cap lines for each stage are:

```text
freeze_verify_pre:  cap.sh: preflight memory available_gb=106 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0; cap.sh: group=19237 rc=0 sampled_group_peak_rss_kb=6164 max_process_vmhwm_kb=17624 elapsed_s=0.104
preflight_real_8g:  cap.sh: preflight memory available_gb=106 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0; cap.sh: group=20313 rc=0 sampled_group_peak_rss_kb=141700 max_process_vmhwm_kb=138508 elapsed_s=2.126
plan_gate_real_8g:  cap.sh: preflight memory available_gb=105 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0; cap.sh: group=21144 rc=0 sampled_group_peak_rss_kb=9852 max_process_vmhwm_kb=6396 elapsed_s=0.144
emission_real_16g:  cap.sh: preflight memory available_gb=105 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0; cap.sh: group=21533 rc=0 sampled_group_peak_rss_kb=6348 max_process_vmhwm_kb=6348 elapsed_s=0.073
cold_capture_inner: cap.sh: preflight memory available_gb=101 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0; cap.sh: group=36834 rc=0 sampled_group_peak_rss_kb=675484 max_process_vmhwm_kb=675484 elapsed_s=118.929
cold_capture_outer: cap.sh: preflight memory available_gb=105 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0; cap.sh: group=24542 rc=0 sampled_group_peak_rss_kb=939232 max_process_vmhwm_kb=862884 elapsed_s=222.346
freeze_verify_post: cap.sh: preflight memory available_gb=101 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0; cap.sh: group=49865 rc=0 sampled_group_peak_rss_kb=6208 max_process_vmhwm_kb=17872 elapsed_s=0.102
```

## 8. Honest notes, deviations and disclosures

- **Real condition actually executed.** Unlike the prior rehearsal (whose
  primary 16G/8G commands were refused at 8 GiB available), every registered
  primary stage here was allowed by the live 3x preflight and ran: 8G native
  preflight, 16G/900 s emission, and 16G cold capture (inner 900 s, outer
  1200 s). No stage was refused, capped, timed out or retried under a changed
  condition, and no override was used.
- **Plan-gate and freeze-verify caps.** The plan-only route gate (a light
  wrapper stage) and the two freeze verifications are not heavy stages; they
  ran under the 8G/2G light wrapper caps recorded in `commands.txt`, while the
  registered heavy conditions remained 8G preflight and 16G emission/cold
  capture. The preregistration records this explicitly.
- **Attempt budget flag.** Neither native `sealed_clean_capture` nor the
  historical `tools/sealed_clean_capture.py` exposes an `--attempt-budget`
  flag; the preregistered attempt budget 1 is enforced by the preregistration
  stopping rule. The single logical cold capture made two recorded kernel
  attempts because the first transcript showed the structural x86
  `bytes_loaded` constructor mismatch and the driver automatically rebuilt
  with `X86_MK_CORE_EXEC_RULE`, exactly as the admitted observation did; no
  manual switch and no second capture occurred, and `hand_choice_count=0`.
- **Digest differences from the prior 2G diagnostic are path/timing only.**
  The cold plugin source differs from the prior diagnostic only in the scratch
  `TEKMERION_CAPTURE_SETUP` path (verified by diff, 834,643 B vs 834,628 B), so
  the compiled plugin digest and the transcript digests differ accordingly;
  transcripts additionally contain timing lines. The cold-loader executable
  digest `84b14133...` is identical to the prior run, and the manifest/verdict
  semantics, object/statement/answer digests and `CheckedVerdict` are
  identical. The prior rehearsal directory and receipt are preserved
  untouched.
- **Preregistration builder adaptation.** No generic native preregistration
  builder exists for a new rehearsal target; the JSON was authored from
  command-derived digests and verified natively. The rehearsal relaxation and
  rehearsal manifests are dev-target adaptations and do not modify any active
  reserve, protected, admission, coverage or freeze file.
- **Preflight jail self-test cap.** At the real 8G condition the preflight's
  light jail self-test ran at its default 8G cap (`--cap` not overridden), and
  its cap line shows `available_gb=105 ... verdict=allow`; all preflight gates
  passed.
- **Interim console line.** The console's pre-adjudication `===KERNEL
  ATTEMPT===` summary shows `outcome=incomplete` / attempt 2 `status=unknown`
  before the adjudicator runs; the final ledger and post-adjudication console
  summary show `outcome=checked` / `status=passing adjudicator_rc=0`. This is
  expected driver ordering, not an unresolved verdict.
- **`capture_outcome role` diagnostic.** It returned rc=0 and is not on the
  verdict path; the verdict path is the independent `adjudicate` binary, whose
  output is saved separately.
- **Protected target and sealed state.** `x86.bignum_tomont_p384` and
  `research/sealed/queries/` were not accessed, probed, decoded or spent; no
  protected object/proof/query was used; no protected preregistration was
  written; no reserve or coverage file changed. The native freeze verifier's
  required digest recomputation over `target_identity` is disclosed in §4.
- **Python disclosure (`AGENTS.md` §11).** No Python interpreter was used to
  create, edit, build, test, measure or verify any result, and no `.py` file
  was edited; all stages used shell plus the committed native Rust binaries
  and shell wrappers listed in `commands.txt`.
- **Pre-existing files.** The two pre-existing files
  `Tekmerion 898 proof compiler roadmap.md` and
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were
  not touched. No git write was performed by this task.

## 9. Checks

Native checks were run after the receipt and documentation updates; verbatim
output is saved as `checks.out` (3,711 B, SHA-256
`c3c258accc04510d80b4e772de537abc2d361e85e1acd3e641049afb127c5c8e`) in the
rehearsal directory and reproduced here:

```text
=== todo_index --root . ===
todo_index: wrote research/todo-index.json (2176255 B) and research/todo-index.md (1306501 B); total=3689 open=2074 done=1615 active=119 open_backlog=1955 archive=1615
todo_index_rc=0
=== receipt_lint research/receipts (final line) ===
receipt_lint: 49 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected ix52-two-guard-modes.md
  corrected t11_118_13_lemma_tidy.md
  corrected t11_118_16_construction_context.md
  corrected t11_118_19_cmul_registration.md
  corrected t11_118_19_production_convergence.md
  corrected t11_120_9_snapshot_provenance_invalidation.md
  corrected t11_125_127_128_completion_audit.md
  corrected t11_127_1_7_9_proper_completion.md
  corrected t11_131_8b-python-test-batch.md
  corrected t11_131_8c-python-test-batch.md
  corrected t11_132_1_oracle_parity.md
  corrected t11_132_4-5-7_acceptance_independence_benchmark.md
  corrected t11_132_6_rust_quality_audit.md
  corrected t11_133_4_ai_contract.md
  corrected t11_133_6_plan_estimator.md
  corrected t11_133_7_obstruction_intelligence.md
  corrected t11_133_8_flight_recorder.md
  corrected t11_133_9_evidence_intelligence.md
  corrected t11_134_1-4-7_reuse_safety.md
  corrected t11_134_5-6_receipt_lint_observability.md
  corrected t11_137_2_root_and_rows.md
  corrected t11_137_2_sum_s37_and_output_write_check.md
  corrected t11_137_intake_and_montmul_width_regression.md
  corrected t11_138_279_regression_kernel_and_13_unsupported.md
  corrected t11_138_p384alt_word_congruence.md
  corrected t11_138_pairs_off_validation_and_p384alt.md
  corrected xcii184-representation.md
  corrected xcii1b-structure-dispatch.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-bound-adjudication.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii453-modular-madd.md
  corrected xcii455-modular-close.md
  corrected xcii488-source-identity.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
  corrected xcii612-bridge-v2-live.md
  corrected xcii618-n25519-reduce-step.md
  corrected xcii640-preflight-fixes.md
  corrected xcii641-reserve-run.md
  corrected xcii646-n25519-five-round.md
  corrected xcii679-reserve2-run.md
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
=== todo_lint --root . ===
todo_lint: OK TODO.md=99647 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_lint_rc=0
=== blob sizes > 8 MiB in realcap rehearsal dir ===
over8MB_count=0
largest five:
834643 research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/cold_sealed_plugin.ml
822139 research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/emitted_answer_real_16g.fed
822139 research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/answer_fed_real_16g.fed
810111 research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/cold_capture_real_16g.out
802325 research/receipts/t11_139_sealed_pipeline_rehearsal_realcap/cold_verdict_real_16g.transcript
=== sizes of touched repository files (excluding receipts) ===
  99647 TODO.md
 179952 README.md
 291885 CHANGELOG.md
2176255 research/todo-index.json
1306501 research/todo-index.md
4054240 total
=== staged entries (none expected) ===
=== tracked diff stat ===
 CHANGELOG.md | 15 +++++++++++++++
 README.md    |  2 ++
 TODO.md      |  2 +-
 3 files changed, 18 insertions(+), 1 deletion(-)
```

The `receipt_lint` line reports 0 offenders; its 49 "corrected" entries are
pre-existing historical receipts already carrying correction markers, not files
modified by this task. The tracked diff contains only `CHANGELOG.md`,
`README.md` and `TODO.md`; regenerating `research/todo-index.*` produced no
change against HEAD, and the new receipt and rehearsal directory are additions.
The native freeze verify before and after is recorded in §4; the protected
target, reserve and freeze files show no tracked diff. No blob exceeds 8 MiB.
