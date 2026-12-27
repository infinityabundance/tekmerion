# T11.139.32 — Exact sealed-pipeline rehearsal on `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`

- **Status:** working tree; version control, commit and push are handled by the
  orchestrator (no git write was performed in this task).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49`.
- **Target:** `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT`
  (permitted development/admitted target, `official_accepted`, absent from
  `research/axis-a/sealed-reserve.json`; **not** the protected sealed target
  `x86.bignum_tomont_p384`).
- **Final freeze:** `research/sealed/frozen.json`, schema
  `sealed-engine-freeze/v2`, SHA-256 (Secure Hash Algorithm, 256-bit)
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`.
- **Receipt:** this file. Verbatim evidence is under
  `research/receipts/t11_139_sealed_pipeline_rehearsal/`; every individual file
  there is below 8,388,608 bytes (largest `cold_sealed_plugin.ml`, 834,628 B).
- **Scope:** native-only rehearsal of the sealed pipeline on the permitted
  development/admitted target with final freeze `4d3458d8`: preregistration,
  guard manifest/attestation, native preflight, native plan-only route gate,
  sealed-jail launch/emission on the frozen release emitter, sealed-clean cold
  kernel run, `CheckedVerdict`, independent adjudication, and saved evidence.
  No engine, bridge, kernel, HOL Light (Higher-Order Logic) library, freeze,
  admission, coverage, reserve, protected target or historical receipt was
  modified.

## 1. Result in one paragraph (honest)

The complete native pipeline path was identified and exercised on
`x86.bignum_tomont_p384_alt` with the final freeze `4d3458d8`: the
preregistration and rehearsal manifests were created, the guard attestation was
produced and verified by the native `target/release/guard`, the native
`target/debug/sealed_preflight` passed all of its gates (blindness,
freeze_identity, jail_selftest, digest_pins, reserve), the native
`target/debug/sealed_spend_gate` plan-only route gate returned
`forward-mont` with the preregistered attempt budget, `tools/sealed_jail.sh`
in sealed-eval mode emitted the frozen release answer, and the native
`target/debug/sealed_clean_capture --mode cold` ran the existing audited
sealed-clean x86 image and returned the expected
`CheckedVerdict theorem=BIGNUM_TOMONT_P384_ALT_CORRECT ... hyp=0 frees=0
mask=[1, 2, 3]` (independent `target/debug/adjudicate` rc=0, automatic x86
`bytes_loaded` constructor retry recorded, `hand_choice_count=0`).

**Honest host blocker:** the primary real-condition commands (16G cap for
emission and cold capture, 8G cap for the preflight) were **attempted first and
refused by the mandatory `tools/cap.sh` 3x available-memory preflight** because
`free -g` reported available memory 8 GiB (`MemAvailable` 8,510,588 kB at
preregistration, against 48 GiB required for 16G and 24 GiB required for 8G;
`rc=3`, `verdict=refuse`, `override=0`, nothing launched). No override, cap
raise or weakening was used. The `CheckedVerdict` above is from the
**preregistered host-compliant 2G diagnostic** (the largest whole-GiB cap
satisfying the live 3x rule at 8 GiB available; same 900 s kernel timeout,
1200 s outer timeout and 600 s preflight timeout; attempt budget 1), not from
the real 16G condition. The exact real-cap condition therefore remains
unverified on this host state and needs a rerun when at least 48 GiB is
available; the TODO item is left in progress for that reason.

**Python disclosure (`AGENTS.md` §11).** No Python (interpreter) was used to
create, edit, build, test, measure or verify any result, and no `.py` file was
edited. One incidental probe line occurred during initial orientation:
`python3 -c 'print(1)' >/dev/null 2>&1` with output discarded and unused; it is
logged here and the work continued. All stages used shell plus the committed
native Rust binaries and shell wrappers listed below.

## 2. Native-only pipeline map and adaptations

The historical reserve3 sealed preregistration invoked Python helper scripts
(`tools/sealed_preflight.py`, `tools/sealed_clean_capture.py`). Every stage
used in this rehearsal has a native Rust port binary, and no Python helper was
run:

| Stage | Historical example | Native path used here |
|---|---|---|
| preregistration | builder script | hand-authored JSON pinned to clean HEAD and freeze; verified by native `sealed_preflight` and native `sealed_spend_gate --require-attempt-budget` |
| freeze verify | script | `target/debug/freeze_sealed_engine --verify --manifest research/sealed/frozen.json` |
| guard manifest / attestation | `guard --attest` | `target/release/guard --attest` and `--verify-attestation` |
| preflight | `tools/sealed_preflight.py` | `target/debug/sealed_preflight` |
| launch routing gate | `tools/sealed_spend_gate.py` | `target/debug/sealed_spend_gate --require-attempt-budget` |
| launch / emission | `tools/sealed_jail.sh` | `tools/sealed_jail.sh` in sealed-eval mode with the rehearsal guard manifest and freeze attestation; release `target/release/emit_x86` |
| image audit | `tools/sealed_clean_image.py` | `target/debug/sealed_clean_image audit` |
| cold kernel run | `tools/sealed_clean_capture.py --mode cold` | `target/debug/sealed_clean_capture --mode cold` |
| verdict adjudication | `adjudicate` | `target/debug/adjudicate` (invoked by the capture driver and re-run independently) |

**Adaptations and exact native-only limits, disclosed precisely.**

- There is no generic native preregistration builder for an arbitrary rehearsal
  target: the committed native builders are fixed to the historical reserve2 /
  reserve3 paths. The rehearsal `preregistration.json` is therefore an authored
  JSON object whose digests were computed by shell commands from the actual
  files and verified by the native preflight and spend-gate. No active reserve
  preregistration or reserve file was read for writing, touched or modified.
- The blind-list relaxation entries (`rehearsal-development-target` and
  `rehearsal-development-target-op-relaxation`) are a dev-target adaptation:
  the healthy blindness gate correctly found the target id and `tomont` token
  named in committed receipts, and the native preflight accepted the explicit
  rehearsal relaxation (`unrelaxed_tasks_named=[]`).
- The rehearsal manifests live only in the new rehearsal directory; the active
  `research/axis-a/sealed-reserve.json`, `sealed-reserve-spent.json`,
  `disclosed-development-allowlist.json` and `research/sealed/frozen.json` had
  no tracked diff (`reserve_and_freeze_tracked_diff_rc=0`).
- The sealed-clean x86 image already existed under `.bench/sealed-clean/x86/`;
  no image build was needed. Native `sealed_clean_image audit` reported OK and
  the image manifest and meta are byte-identical to the committed pins
  `research/sealed/sealed-clean/manifest.x86.json` and `meta.x86.ml`.
- The native `sealed_clean_capture` (like the historical Python helper) has no
  `--attempt-budget` command-line flag; the attempt budget 1 is preregistered
  in the preregistration and enforced by the single-run protocol. The capture
  recorded two kernel attempts because the first transcript showed the
  structural x86 `bytes_loaded` constructor mismatch and the driver performed
  its standard automatic retry with `X86_MK_CORE_EXEC_RULE`; this is the same
  structural rule and outcome as the admitted observation. `hand_choice_count`
  is 0.
- `tools/sealed_capture.sh` (the development shell path) exists and was not
  used for the kernel stage because the final sealed pipeline uses the
  sealed-clean cold runner; the discharge of its own independent adjudicator is
  covered by the native `adjudicate` stage above.

## 3. Preregistration, manifests and digests

The preregistration carries explicit markers `rehearsal: true`,
`protected_target: false`, `reserve_spend: false`, pins clean HEAD
`cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49` and freeze
`4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`, binds the
target, object, statement source, expected statement/artifact/answer digests,
exact commands, the real conditions (16G cap, 900 s kernel timeout, 1200 s
outer timeout, 600 s preflight timeout, attempt budget 1) and the
`host_memory_contingency` policy under which the 16G/8G primary commands are
attempted first and the 2G diagnostic is allowed only under its own explicit
label.

| File (under `research/receipts/t11_139_sealed_pipeline_rehearsal/`) | Bytes | SHA-256 |
|---|---:|---|
| `preregistration.json` | 18,873 | `78e14bdf8681ff9b242d36431d142a86b50c1c2dbec499fb1fbc897bde18df0c` |
| `harness-manifest-jail.json` | 1,375 | `3af33dd0161a0080edaf8fe06a40b6874fa32fe7bbda2dea3cc545fd89e594c6` |
| `guard-manifest.json` | 501 | `1ab24886eba205f220d4ad328761a86e303da36fc4996989963e0f7c43e62958` |
| `freeze-attestation.json` | 988 | `617b2274124d1bcf8580a1f40682fcd85a92e98214f44d588c17ee85890efa06` |
| `statement.txt` | 669 | `becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0` |
| `preflight-stamp.json` | 4,376 | `1524192f347fe452ae9ea0e661c427bff92f2dd6a1fc28a6b6075b8637d3a184` |
| `guard_attestation.out` | 2,921 | `65e4cd67d0a555c76e582a1fe033090cb540126939b7850afd1ea951812163f9` |
| `image_audit.out` | 286 | `06a926f61e18519d6a5849513ae9543972c2e7eb8f12e9aa1c4663e193abfd82` |
| `image_pins.txt` | 555 | `7edaad664281c566a52b05f73775723d97fbae390cab3ce10e9f1f5084f49a4a` |

Pinned statement and artifact inputs (recorded in `engine_identity_pre.txt`,
`engine_identity_post.txt` and `cold_manifest_host_compliant_2g.txt`):

```text
statement          research/receipts/t11_139_sealed_pipeline_rehearsal/statement.txt
                   sha256=becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0 (669 bytes)
object             .bench/s2n-bignum/x86/p384/bignum_tomont_p384_alt.o
                   sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d (2240 bytes)
expected statement sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066
expected object    sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
expected answer    sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131 (822139 bytes)
```

Guard attestation (verbatim highlights from `guard_attestation.out`):

```text
ATTESTATION_WROTE path=research/receipts/t11_139_sealed_pipeline_rehearsal/freeze-attestation.json manifest_sha256=1ab24886eba205f220d4ad328761a86e303da36fc4996989963e0f7c43e62958 freeze_tag=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 freeze_commit=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 source_commit=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 tools_tree_digest=9ddf92927bbb7b954c7c7fa9166070fbeda6b191ae63137aa33203a5b686d5c4 emitters=arm,x86
ATTESTATION_VERIFIED path=research/receipts/t11_139_sealed_pipeline_rehearsal/freeze-attestation.json freeze_tag=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 source_commit=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 tools_tree_digest=9ddf92927bbb7b954c7c7fa9166070fbeda6b191ae63137aa33203a5b686d5c4 emitters=arm,x86
```

## 4. Engine, freeze and image identity before and after

`sha256sum research/sealed/frozen.json` was `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`
before and after; native freeze verification reported `verify=ok` both times
(`freeze_verify_pre.out`, `freeze_verify_post.out`). Release emitter digests
and construction sources were unchanged before and after
(`engine_identity_pre.txt`, `engine_identity_post.txt`):

```text
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  target/release/emit
2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  target/release/emit_x86
1c58b4fe56a1930338c0139dc5c45737a4c626c9a249608c5c41427b48c5c587  target/debug/adjudicate
9448737cc7afbd64bd53ffdfdbc8681024684b1373caee3a1c67096c673625fc  target/debug/sealed_clean_capture
28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17  tools/bridge_cmul.ml
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a  tools/bridge.ml
ab25daa1cf79d1b709b3ce0b6d783782e73b11f2946e5d4a9e16546ec8b669f0  tools/sealed_capture.sh
7f2a16d291a978b1c0113d4059dbf5f70891ff53b30db199ff252ab3f8fedf8c  tools/sealed_jail.sh
```

The native freeze-v2 verifier output before and after (verbatim):

```text
cap.sh: preflight memory available_gb=8 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=3333171 rc=0 sampled_group_peak_rss_kb=7456 max_process_vmhwm_kb=17736 elapsed_s=0.107
```

(`freeze_verify_pre.out` has the pre-run line `freeze_sealed_engine: verify=ok
manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json`, 0.132 s.)

The existing sealed-clean x86 image was audited natively (`image_audit.out`):

```text
sealed_clean_image: audit OK arch=x86 freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a files=16 external=27 preloaded_guard=allow
SEALED_CLEAN_IMAGE_AUDIT_OK
```

and its manifest/meta are byte-identical to the committed pins
(`image_pins.txt`): both manifests hash to
`06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a` and both
metas to `672164a096befbc8438cbaf998bc0cbe5dfe70a1a4913e62cc22847985ed5c21`.

Tracked diffs were empty apart from this receipt and the task's documentation
updates; no engine/bridge/kernel/library file changed. The protected target
`x86.bignum_tomont_p384` was **not accessed, probed, decoded or spent**: no
command opened, read, decoded, listed or printed any file under
`research/sealed/queries/` or `research/sealed/x86_bignum_tomont_p384/`, no
protected object/proof/query was used, and no protected preregistration was
written (T11.139.33 stays untouched). The tracked reserve manifest was only
used read-only by the native preflight reserve check, which reported
`reserve=32 selected=1 ... leaks=0`, confirming the rehearsal target is not a
protected reserve id. Because the required native
`freeze_sealed_engine --verify` recomputes digests over the frozen
`target_identity` inputs (which include the sealed query manifest), that
verifier read those inputs to hash them by design; its output surfaced only
`verify=ok` and the manifest path, and no query content was decoded, printed or
used. No reserve file was modified (`reserve_and_freeze_tracked_diff_rc=0`).

## 5. Stage-by-stage verbatim outcomes

### 5.1 Primary real-condition commands (16G / 8G): refused by preflight

These are the real documented conditions (`frozen.json` resource_conditions:
16G proof/capture cap, 900 s kernel timeout, 1200 s outer; native preflight
default light-selftest cap 8G). Each was attempted first and refused before
launch because available memory was 8 GiB; no override was used and the
workdirs remained empty.

Preflight primary (`preflight_primary.out`):

```text
cap.sh: REFUSE: available=8G (8388608 kB) < 3x requested cap (8388608 kB; need 25165824 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=8 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=refuse override=0
preflight_primary_rc=3
```

Emission primary (`emission_primary.out`):

```text
cap.sh: REFUSE: available=8G (8388608 kB) < 3x requested cap (16777216 kB; need 50331648 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=8 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=refuse override=0
emission_primary_rc=3
```

Cold-capture primary (`cold_capture_primary.out`):

```text
cap.sh: REFUSE: available=8G (8388608 kB) < 3x requested cap (16777216 kB; need 50331648 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=8 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=refuse override=0
cold_capture_primary_rc=3
```

### 5.2 Host-compliant 2G diagnostic stages (explicitly labelled, not the 16G condition)

These ran the same native binaries, same sealed manifest/guard/attestation,
same image, same timeouts (600 s preflight, 900 s emission/kernel, 1200 s
outer) and the same attempt budget 1, with cap 2G, the largest whole-GiB cap
satisfying the live 3x rule at 8 GiB available.

**Preflight** (`preflight_host_compliant_2g.out`, `preflight-stamp.json`):

```text
cap.sh: preflight memory available_gb=8 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
PREFLIGHT CHECK blindness OK selected_tasks_named=[x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT] op_tokens_named=[tomont] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT] relaxed_ops=[tomont] relaxation_kinds=[rehearsal-development-target] corpus=git:cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49
PREFLIGHT CHECK freeze_identity OK freeze_tag=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 resolved=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49 source_commit=cee0c4a061c31cd5e2cfea7356b6fc7e42ed5a49
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 2G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=3af33dd0161a0080edaf8fe06a40b6874fa32fe7bbda2dea3cc545fd89e594c6 guard=1ab24886eba205f220d4ad328761a86e303da36fc4996989963e0f7c43e62958 freeze=4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea attestation=617b2274124d1bcf8580a1f40682fcd85a92e98214f44d588c17ee85890efa06
PREFLIGHT CHECK reserve OK reserve=32 selected=1 spent_sources=2 leaks=0
PREFLIGHT OK
cap.sh: group=3308641 rc=0 sampled_group_peak_rss_kb=60648 max_process_vmhwm_kb=62456 elapsed_s=0.363
```

The preflight's light jail selftest was run under the host-compliant 2G cap
(`--cap 2G`) instead of its 8G default; the selftest itself is 60,648 KB peak
and passed.

**Launch routing gate** (`plan_gate_host_compliant_2g.out`, native
`sealed_spend_gate --require-attempt-budget`):

```text
cap.sh: preflight memory available_gb=8 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
  ROUTE_SELECTION basis=conclusion class=forward-mont
  ROUTE_REASON reason=forward-mont-x86 limbs=6 last=304
  PLAN_ONLY arch=x86 task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT op=tomont out=unwritten
PLAN_GATE OK task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT arch=x86 op=tomont expected_route=forward-mont observed_route=forward-mont rc=0 answer_written=no workdir_entries=0
PLAN_GATE_ALL_OK count=1
cap.sh: group=3309430 rc=0 sampled_group_peak_rss_kb=9824 max_process_vmhwm_kb=6376 elapsed_s=0.069
```

**Emission** (`emission_host_compliant_2g.out`, sealed-jail sealed-eval mode,
release `emit_x86`, frozen answer):

```text
cap.sh: preflight memory available_gb=8 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=304
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=86 total=351
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/emission2g/answer.txt mode=answer task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT entry=9 last=304 neg=true accumulate=[3, 7, 9, 10, 12, 14, 15, 17, 19, 20, 22, 24, 25, 27, 29, 30, 34, 37, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 54, 55, 56, 57, 59, 60, 61, 62, 63, 65, 66, 67, 68, 69, 71, 72, 73, 74, 75, 77, 78, 79, 80, 81, 83, 84, 85, 86, 87, 91, 94, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 111, 112, 113, 114, 116, 117, 118, 119, 120, 122, 123, 124, 125, 126, 128, 129, 130, 131, 132, 134, 135, 136, 137, 138, 140, 141, 142, 143, 144, 148, 151, 154, 155, 156, 157, 158, 159, 160, 161, 162, 163, 164, 165, 168, 169, 170, 171, 173, 174, 175, 176, 177, 179, 180, 181, 182, 183, 185, 186, 187, 188, 189, 191, 192, 193, 194, 195, 197, 198, 199, 200, 201, 205, 208, 211, 212, 213, 214, 215, 216, 217, 218, 219, 220, 221, 222, 224, 225, 226, 227, 228, 229, 230, 231, 234, 237, 240, 241, 242, 243, 244, 245, 246, 247, 248, 249, 250, 251, 255, 258, 261, 262, 263, 264, 265, 266, 267, 268, 269, 270, 271, 272, 277, 279, 281, 283, 285, 287, 288, 293, 294, 295, 296, 297, 298] bytes=822139
cap.sh: group=3309763 rc=0 sampled_group_peak_rss_kb=6380 max_process_vmhwm_kb=6380 elapsed_s=0.070
emission_diag_rc=0
```

The emitted answer is 822,139 B, SHA-256
`86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131`, and
`cmp` against the admitted `emitted.answer` reported
`BYTE_IDENTICAL_TO_ADMITTED_EMITTED_ANSWER=yes`; it also matches the verified
tactic digest `86bafd9c…` and byte count 822,139.

**Cold kernel capture** (`cold_capture_host_compliant_2g.out`,
`cold_manifest_host_compliant_2g.txt`,
`cold_attempt-ledger_host_compliant_2g.json`):

The driver's cold loader (`tools/sealed_clean_cold_main.ml` plus committed
`meta.x86.ml`) and per-obligation plugin were compiled under the 2G cap (build
cap lines in `cold_plugin_build.log`, `cold_plugin_attempt1.build.log`,
`cold_loader_build.log`), then the cold loader ran the sealed-clean x86 image.
Verbatim manifest highlights:

```text
mode=sealed-clean-cold
task=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
arch=x86
image_dir=/mnt/1tb_kingston/Tekmerion/.bench/sealed-clean/x86/image
image_manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a
image_freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f
cold_bin=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/cold2g/cold_build/sealed_clean_cold.exe sha256=84b1413387e4a1c9e673e429affd516b75a2a56ddb16da2088f42326a656148d
exec_ctor=X86_MK_CORE_EXEC_RULE
exec_ctor_default=X86_MK_EXEC_RULE
exec_ctor_explicit=false
exec_ctor_attempts=2
exec_ctor_manual_switch=0
hand_choice_count=0
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/p384/bignum_tomont_p384_alt.o sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
statement=/mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_sealed_pipeline_rehearsal/statement.txt sha256=becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0
expected_statement_source=expected-statements.csv
expected_statement_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066
expected_object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_tomont_p384_alt.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/emission2g/answer.txt sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/cold2g/run/answer.fed sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131
plugin=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/cold2g/plugin_build/sealed_plugin.cmxs sha256=019dac0bf75aaf7b6f1bb5ae4a898971d3be76e9e37d6df1278f5442fe7739d7
cold_pid=3319934
cold_wall_s=120.087087
cold_exit_code=0
isolation_manifest_sha256=06dbee0ac95c432c7a6bb9c9b5f174589b81696825ad427a3fc5bbdcf5f5f77a
isolation_freeze_digest=9b2d9bf5e89546407d8b1957adf6219ce523f91f704dec6c9158574dfbb0538f
isolation_kernel_state_constants=1740
isolation_kernel_state_axioms=3
isolation_kernel_state_definitions=1662
adjudicator=/mnt/1tb_kingston/Tekmerion/target/debug/adjudicate sha256=1c58b4fe56a1930338c0139dc5c45737a4c626c9a249608c5c41427b48c5c587
```

The verdict/console tail (verbatim from the console; the transcript itself is
`cold_verdict_host_compliant_2g.transcript`):

```text
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_ALT_CORRECT conclusion_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d
===COLD_DONE===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=3319964 rc=0 sampled_group_peak_rss_kb=674424 max_process_vmhwm_kb=674424 elapsed_s=120.085
CheckedVerdict theorem=BIGNUM_TOMONT_P384_ALT_CORRECT conclusion_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066 answer_sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131 object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
===KERNEL ATTEMPT=== attempts=2 final=2 outcome=checked hand_choice_count=0
===KERNEL ATTEMPT=== attempt 1 constructor=X86_MK_EXEC_RULE rc=0 adjudicator_rc=None status=failed reason=bytes_loaded-constructor-mismatch switch_kind=default automatic_retry=False manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/cold2g/run/verdict.attempt1.transcript sha256=3ba3a6ff894c455e35dd173186476db778c99976ceab36879627a44edc6be61d failure_class=structural_signature message_bytes=336 message_lines=3
===KERNEL ATTEMPT=== attempt 2 constructor=X86_MK_CORE_EXEC_RULE rc=0 adjudicator_rc=0 status=passing reason=adjudicated-checked switch_kind=automatic_retry automatic_retry=True manual_switch=False hand_choice=False transcript=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_sealed_rehearsal/cold2g/run/verdict.attempt2.transcript sha256=6164e90d36963cf00e896541c5f19d21090ba43929ed75688438a33807ba194d failure_class=- message_bytes=- message_lines=-
sealed_clean_capture: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3310191 rc=0 sampled_group_peak_rss_kb=918640 max_process_vmhwm_kb=861732 elapsed_s=222.091
```

The console also shows the driver's pre-adjudication interim ledger summary
(`outcome=incomplete`, attempt 2 `status=unknown reason=kernel-exit-0`) in the
lines printed before `adjudicate` runs; the saved
`cold_attempt-ledger_host_compliant_2g.json` is the final ledger after
`adjudicate` rc=0, with `outcome=checked`, attempt 1
`status=failed reason=bytes_loaded-constructor-mismatch`, attempt 2
`status=passing reason=adjudicated-checked adjudicator_rc=0`. This is the
expected native-driver ordering, and the verdict is bound to the independent
adjudicator, not to the interim ledger line.

**Independent adjudicate** (`adjudicate_independent.out`, re-run directly on
the final transcript and fed answer bytes):

```text
CheckedVerdict theorem=BIGNUM_TOMONT_P384_ALT_CORRECT conclusion_sha256=4f9c63a0474f02712beaafa4ddc8764441cb0a14288bc885e024834cab382066 answer_sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131 object_sha256=f4de5290857b7107186ac48c6a675e2dc68735b35ce1e51be1323dcbef228c2d hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT
adjudicate_independent_rc=0
```

`capture_outcome role --transcript ...` (diagnostic only) produced no lines and
`rc=0` (`capture_outcome_role.out`, 0 bytes); it is not on the cold-capture
verdict path, and the independent `adjudicate` is the verifier used.

## 6. Saved evidence

All files are under `research/receipts/t11_139_sealed_pipeline_rehearsal/`.
Every file is below 8,388,608 bytes; the largest is `cold_sealed_plugin.ml` at
834,628 B. Per-file SHA-256 for every evidence file is in `evidence_digests.txt`.
The exact executed command lines are saved in `commands.txt`. Key artifacts:

| File | Bytes | SHA-256 (from `evidence_digests.txt`) |
|---|---:|---|
| `commands.txt` | 7,054 | `19c01f5be29ac6e2a9d439a526f5692a01e796e88156947e5ab262238ad450bf` |
| `preregistration.json` | 18,873 | `78e14bdf8681ff9b242d36431d142a86b50c1c2dbec499fb1fbc897bde18df0c` |
| `harness-manifest-jail.json` | 1,375 | `3af33dd0161a0080edaf8fe06a40b6874fa32fe7bbda2dea3cc545fd89e594c6` |
| `guard-manifest.json` | 501 | `1ab24886eba205f220d4ad328761a86e303da36fc4996989963e0f7c43e62958` |
| `freeze-attestation.json` | 988 | `617b2274124d1bcf8580a1f40682fcd85a92e98214f44d588c17ee85890efa06` |
| `statement.txt` | 669 | `becd71f2a7f068f7f81b01ac4e07db47d5c6777c1b69219bfee48d243f3c70a0` |
| `preflight-stamp.json` | 4,376 | `1524192f347fe452ae9ea0e661c427bff92f2dd6a1fc28a6b6075b8637d3a184` |
| `preflight_primary.out` | 325 | `b5c0f07d93ae5bad8cab38555e27d357f059e6a13e8836fd47cdd2c079243b23` |
| `preflight_host_compliant_2g.out` | 1,409 | `1190893e5fb033df54442357f936526c2da2f5957940b91d8a0c21200af009a5` |
| `plan_gate_host_compliant_2g.out` | 691 | `9ab6b760b51b89ae0ba8ca3ed158382b7094fc84ee4b3fa3510df6550b801aa1` |
| `emission_primary.out` | 326 | `af769a11e0d9dd1a334b1d38b83d766490c946b0e425d4ce085e6ae9b3a43677` |
| `emission_host_compliant_2g.out` | 1,624 | `148c4a065f1a32e0886a9359ddd9d8195a42757d8632be052a6234dcf0e07ff1` |
| `emitted_answer_host_compliant_2g.fed` | 822,139 | `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131` |
| `answer_fed_host_compliant_2g.fed` | 822,139 | `86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131` |
| `cold_capture_primary.out` | 330 | `463bce80c60bcd2b708a698f46ea3839ce6295a1538de92cbc9eec1009154695` |
| `cold_capture_host_compliant_2g.out` | 809,960 | `97cbb17c03e0e86b65198ffe65d0ae79aa6df830b2183c4a09f2ffa88760d09c` |
| `cold_manifest_host_compliant_2g.txt` | 4,297 | `64ebe443deb714bb391d5eaef6f20c00fac0df4a64dff912ddb2046ba3717604` |
| `cold_attempt-ledger_host_compliant_2g.json` | 2,162 | `35e5bab304afdd03b5bc5d24429083ca08b8300168ca37374b2d64014482a9e2` |
| `cold_verdict_host_compliant_2g.transcript` | 802,334 | `6164e90d36963cf00e896541c5f19d21090ba43929ed75688438a33807ba194d` |
| `cold_verdict_attempt1.transcript` | 788,308 | `3ba3a6ff894c455e35dd173186476db778c99976ceab36879627a44edc6be61d` |
| `cold_isolation_host_compliant_2g.txt` | 895 | `0c02d002babd87f1cf6bdc215d4b5c82f73f0baefa54eda52b5fcdec1feb8429` |
| `cold_sealed_plugin.ml` | 834,628 | `c77bd051a6e0fed30a84e43363d429d3300c7d375edf7ae4b6742035d6134454` |
| `adjudicate_independent.out` | 417 | `4b983dd5f56c360406cc04561a1bfa9d8d6a7475615b7ee33fef4c5f4d471d14` |
| `verdict_lines_host_compliant_2g.txt` | 345 | `805f3db158a067194640387e3c5ddf72fa80b7b5f27fc92e49b4a9b0ca71a0da` |
| `freeze_verify_pre.out` | 334 | `b420cde61338e3a40a4ab7c53a0a642b0493fa1802a297cc55355c88f64c6698` |
| `freeze_verify_post.out` | 358 | `575d64c0b923ae98284786fec7d3fc1353d409ccf21efbf9f798cf0d927b59b6` |
| `engine_identity_pre.txt` | 2,953 | `466b37f18d50b2d9d909d9af056d7fd3e60ad2fa2ea3b123ab2e88681a573e6c` |
| `engine_identity_post.txt` | 6,419 | `1460dfed9d36d21c425337823f2dce0db2032d7a7bda53e7d7dfb517a970fe5e` |
| `image_audit.out` | 286 | `06a926f61e18519d6a5849513ae9543972c2e7eb8f12e9aa1c4663e193abfd82` |
| `image_pins.txt` | 555 | `7edaad664281c566a52b05f73775723d97fbae390cab3ce10e9f1f5084f49a4a` |
| `guard_attestation.out` | 2,921 | `65e4cd67d0a555c76e582a1fe033090cb540126939b7850afd1ea951812163f9` |
| `cap_ledger.jsonl` | 125 | `9ed5389e2afbd1ef22367a628ecb752ab7a2a8752929e4ab5e305d8c04e3a9ec` |
| `rehearsal_summary_lines.txt` | 8,975 | `5e2883853049534bb6f30cb4db8d29cf878ee20e50caeecf442940e7ec64c335` |
| `scratch_evidence_digests.txt` | 3,155 | `250f378e7f9ef66f876476109e362ee333ccd2a57e67cfeb899cef8bbc74f4e2` |

(Byte sizes for the last entries are in `evidence_digests.txt` and the `wc`
outputs; all evidence files are listed with their individual SHA-256 there.)

Scratch under `.bench/t11_139_sealed_rehearsal/` was deleted after extraction;
the cleanup line and the SHA-256 of the non-copied scratch binaries
(`sealed_clean_cold.exe` `84b14133…`, `sealed_plugin.cmxs` `019dac0b…`, and
others) are recorded in `scratch_evidence_digests.txt`. The cap ledger from the
diagnostic emission was copied to `cap_ledger.jsonl`.

## 7. Resource record

`free -g` was recorded before every heavy or capped stage
(`free_before_*.txt`), and after the cold capture (`free_after_cold_diag.txt`,
`free_after_all.txt`). At preregistration and throughout every stage the host
reported total 125 GiB, used 116 GiB, free 2 GiB, buff/cache 7 GiB, **available
8 GiB**; after the cold capture `free -g` reported free 3 GiB, available 9 GiB
(verbatim snapshot it fluctuates around 8-9 GiB). The project volume had 138G
free (above the 3 GiB floor) before and after. The host's `zed-editor` process
held about 42.5 GiB RSS (44,515,644 KB from `ps -eo rss`) and swap was full, so the 3x preflight refused the
real 16G (48 GiB required) and 8G (24 GiB required) conditions and allowed only
the 2G (6 GiB required) diagnostic. Every heavy command ran through
`tools/cap.sh` (or the driver's nested `tools/cap.sh` steps), one at a time,
with the single-heavy-session lock; no cap fired and `CAP_GUARD_OVERRIDE` was
never used. The 2G diagnostic peaks were well under the cap (largest process
VmHWM 861,732 KB during plugin compilation; outer cold-capture group peak
918,640 KB).

## 8. Honest blockers, deviations and disclosures

- **Real 16G condition not executed.** The primary preregistered commands
  (16G cap for emission and cold capture, 8G cap for preflight) were refused
  by the mandatory available-memory preflight at 8 GiB available (`rc=3`,
  `override=0`), before any command launched. The target acceptance wording
  ("real caps/timeouts") is therefore **not fully met** on this host state; the
  16G condition needs a rerun with at least 48 GiB available. No cap was
  raised, no override used, no weakened cap labelled as real.
- **Diagnostic cap is stricter, not the sealed condition.** The
  `CheckedVerdict` comes from the 2G host-compliant diagnostic (same timeouts
  900 s kernel / 1200 s outer / 600 s preflight, same attempt budget 1, same
  native stages, same image and guard/attestation). It is labelled
  `host_compliant_diagnostic` everywhere and must not be read as a 16G run.
  No cap fired under 2G; the largest observed process VmHWM was 861,732 KB.
- **Attempt budget flag.** Neither native `sealed_clean_capture` nor the
  historical `tools/sealed_clean_capture.py` exposes an `--attempt-budget`
  flag; the preregistered attempt budget 1 is enforced by the preregistration
  stopping rule. The capture made two recorded kernel attempts because the
  first transcript had the structural x86 `bytes_loaded` constructor mismatch
  and the driver automatically rebuilt with `X86_MK_CORE_EXEC_RULE`; the
  admitted observation used the same retry and `hand_choice_count=0`. No
  manual constructor switch and no second capture occurred.
- **Preflight light-selftest cap adaptation.** The native preflight's jail
  self-test ran under the host-compliant 2G cap (`--cap 2G`) instead of its 8G
  default, and the outer preflight ran under 2G; the primary 8G preflight was
  refused as shown above. The self-test peak was 60,648 KB and all preflight
  gates passed.
- **Preregistration builder adaptation.** No generic native preregistration
  builder exists for a new rehearsal target; the JSON was authored from
  command-derived digests and verified natively. The rehearsal relaxation and
  rehearsal manifests are dev-target adaptations and do not modify any active
  reserve, protected, admission, coverage or freeze file.
- **Image reuse.** The existing sealed-clean x86 image was audited and reused
  byte-identically to its committed manifest/meta; no image rebuild was needed.
  The cold loader and plugin were compiled fresh in scratch and their sizes and
  digests are recorded; the scratch directory was removed after evidence
  extraction.
- **Interim console line.** The console's pre-adjudication `===KERNEL ATTEMPT===`
  summary shows `outcome=incomplete` / attempt 2 `status=unknown` before the
  adjudicator runs; the final ledger and the post-adjudication console summary
  show `outcome=checked` / `status=passing adjudicator_rc=0`. This is expected
  driver ordering, not an unresolved verdict.
- **`capture_outcome role` diagnostic.** It produced no lines (`rc=0`); the
  verdict path is the independent `adjudicate` binary, whose output is saved
  separately.
- **Protected target and sealed state.** `x86.bignum_tomont_p384` and
  `research/sealed/queries/` were not accessed, probed, decoded or spent; no
  protected object/proof/query was used; no protected preregistration was
  written; no reserve or coverage file changed. The native freeze verifier's
  required digest recomputation over `target_identity` is disclosed in §4.
- **Pre-existing files.** The two pre-existing files
  `Tekmerion 898 proof compiler roadmap.md` and
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were
  not touched. No git write was performed by this task.

## 9. Checks

Native checks were run after the receipt and documentation updates; verbatim
output is saved as `checks.out` (1,611 B, SHA-256
`234eb518d764e88d4fd61832e0b80f668cb0ccb6567e41883780a6776dcb4f2d`) in the
rehearsal directory and reproduced here:

```text
=== todo_index --root . ===
todo_index: wrote research/todo-index.json (2173564 B) and research/todo-index.md (1304642 B); total=3685 open=2074 done=1611 active=119 open_backlog=1955 archive=1611
todo_index_rc=0
=== receipt_lint research/receipts (final line) ===
receipt_lint_rc=0
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
=== todo_lint --root . ===
todo_lint: OK TODO.md=98785 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_lint_rc=0
=== blob sizes > 8 MiB in rehearsal dir ===
over8MB_count=0
largest five:
834628 research/receipts/t11_139_sealed_pipeline_rehearsal/cold_sealed_plugin.ml
822139 research/receipts/t11_139_sealed_pipeline_rehearsal/emitted_answer_host_compliant_2g.fed
822139 research/receipts/t11_139_sealed_pipeline_rehearsal/answer_fed_host_compliant_2g.fed
809960 research/receipts/t11_139_sealed_pipeline_rehearsal/cold_capture_host_compliant_2g.out
802334 research/receipts/t11_139_sealed_pipeline_rehearsal/cold_verdict_host_compliant_2g.transcript
=== sizes of touched repository files (excluding this receipt) ===
  98785 TODO.md
 174629 README.md
 287357 CHANGELOG.md
2173564 research/todo-index.json
1304642 research/todo-index.md
4038977 total
=== staged entries (none expected) ===
=== tracked diff stat ===
 CHANGELOG.md             | 20 ++++++++++++++++++++
 README.md                |  2 ++
 TODO.md                  |  3 ++-
 research/todo-index.json | 12 +++++++-----
 research/todo-index.md   |  2 +-
 5 files changed, 32 insertions(+), 7 deletions(-)
```

The `receipt_lint` line reports 0 offenders; its 49 "corrected" entries are
pre-existing historical receipts already carrying correction markers, not files
modified by this task. The tracked diff contains only `CHANGELOG.md`,
`README.md`, `TODO.md` and the generated `research/todo-index.*`; the new
receipt and rehearsal directory are additions. The native freeze verify before
and after is recorded in §4; the protected target and reserve files show no
tracked diff. No blob exceeds 8 MiB.
