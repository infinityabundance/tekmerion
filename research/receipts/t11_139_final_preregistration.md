# T11.139.33 — Immutable sealed preregistration for `x86.bignum_tomont_p384` (clean commit, final freeze `4d3458d8`)

- **Status:** working tree; version control, commit and push are handled by the
  orchestrator (no git write was performed in this task).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `e6f198052c956cfe3dcf3416bd5d8876cdd20875`.
- **New preregistration:** `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json`
  (40,096 bytes, SHA-256 (Secure Hash Algorithm, 256-bit)
  `995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04`,
  `schema = tekmerion.preregistration.v1`,
  `status = awaiting_owner_authorization`, `protected_probe_performed = false`,
  `reserve_spend = false`, `owner_authorization.granted = false`).
- **Final freeze:** `research/sealed/frozen.json`, schema
  `sealed-engine-freeze/v2`, SHA-256
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`,
  last written at commit `feacad101fc409933e288b8ac9d5fbccd36b3db0`; verified
  unchanged on clean HEAD `e6f198052c956cfe3dcf3416bd5d8876cdd20875`.
- **Scope:** write the fresh immutable preregistration the owner inspects before
  authorisation; report the exact owner-facing spend pipeline; stop for owner
  authorisation. No spend, no protected probe, no protected query/answer/proof
  read, no engine edit, no refreeze, no reserve/coverage/freeze change.

## 1. Result in one paragraph

The new preregistration
`research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json`
was written (40,096 B, SHA-256 `995cb4a8…`) with `status =
awaiting_owner_authorization`, pinned to clean HEAD `e6f19805` and final freeze
`4d3458d8` (the freeze last written at `feacad10`), the 19-source loaded
construction closure `ff05e56c…`, the release `emit`/`emit_x86` digests, bridge,
adjudicator, capture-driver, native-tool and sealed-clean image identities, the
single protected target from committed public metadata only, the real 16G
emission/cold-capture cap and 900 s kernel/emission, 1200 s outer and 600 s
preflight timeouts, attempt budget 1, the expected `CheckedVerdict`
requirements (`hyp=0`, `frees=0`, mask `[1, 2, 3]`, independent adjudicate
rc=0), the honest T11.139.32 rehearsal status (native stages passed only at the
preregistered host-compliant 2G diagnostic on the permitted
`x86.bignum_tomont_p384_alt`; the real 16G rehearsal is host-memory-blocked
with 8–9 GiB available and needs ≥48 GiB), and the exact owner-facing native
pipeline. Both withdrawn-unspent predecessors are byte-identical and untouched.
The protected object and query were not opened, read, hashed, decoded,
disassembled or spent; `research/sealed/queries/` was not accessed; no Python
interpreter was invoked.

## 2. Files and digests

| File | Bytes | SHA-256 | State |
|---|---:|---|---|
| `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json` | 40,096 | `995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04` | **new**, `awaiting_owner_authorization` |
| `research/sealed/x86_bignum_tomont_p384/preregistration.json` | 7,870 | `478539527d24352744e5c60281131176b69e65f867c428c7ef68242fe21b144c` | withdrawn unspent, untouched |
| `research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json` | 8,947 | `12f7c09078c1b76f2d75c60c51dc50e5716844afe329db107505f07e76b60bed` | withdrawn unspent, untouched |
| `research/receipts/t11_139_final_preregistration.md` | this file | — | **new** |

No existing file under `research/sealed/**` was modified or deleted. The two
pre-existing untracked files (`Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`) were
not touched.

## 3. Schema and fields summary

The document keeps the `tekmerion.preregistration.v1` schema string and the
existing structure/field names, with additive fields for freeze v2 (decision
0044) and the exact native pipeline evidence (T11.139.32):

- `status`, `generated_for`, `generated_at_utc`, `generated_by`, `repository`,
  `branch`, `clean_head`, top-level `protected_probe_performed: false`,
  `reserve_spend: false`, `withdrawn_predecessors`;
- `target`: `task = x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`,
  `arch = x86`, `family = p384`, `op = tomont`, `operation_class` and
  `query_shape_class = forward_montgomery_conversion`, `query_sha256 =
  5e676f7bf0c98055e76884d608d3d8cd3b6986b863758e4be21a45f9133b2335`
  (from the withdrawn preregistrations/public ledger), `limb_count = 6`,
  modulus class `p_384` (bits 384, residue class `multi_limb`), active reserve
  `research/axis-a/sealed-reserve.json` SHA-256 `8341623d…` size 32 task-list
  SHA-256 `91e34895…`, `already_spent = false`, `protected_probe_performed =
  false`, and the pre-registered query/object paths;
- `targets` (single-element array consumed by `sealed_spend_gate` and
  `sealed_preflight` operation selection) with the same metadata and explicit
  `bindings_status` for the unavailable protected identities;
- `selected_task_ids`, `selected_count = 1`, `max_targets = 1`,
  `blindness_check` (not blind, matching the withdrawn preregistrations) and
  the two public-reserve-enumeration `relaxations` used by the reserve3
  attempt-2 protocol;
- `target_bindings`: the freeze-bound `expected-statements.csv` (SHA-256
  `385161c9…`) and `artifact-bindings.csv` (SHA-256 `b063d4a6…`) have no row
  for this unsupported/held-out protected target; `object_sha256`,
  `expected_statement_sha256`, `expected_answer_sha256` and
  `expected_answer_bytes` are `null` and not guessed because computing them
  would require reading/hashing the protected object or query; the sealed
  capture derives the expected conclusion digest in-capture from the statement
  under the prepared sealed-manifest binding;
- `frozen_engine_pin`: clean-commit pin `e6f19805` (working tree clean,
  tracked diff empty), `freeze_written_commit = feacad10`, native freeze verify
  `verify=ok`, freeze file schema/sha256/bytes/manifest digest, release
  `emit` (`d703b3b4…`, 9,435,568 B) and `emit_x86` (`2a6a5706…`, 9,576,552 B),
  adjudicator `1c58b4fe…`, `capture_outcome` `a2578706…`, native capture
  driver `9448737c…`, preflight `50427a3e…`, spend gate `e15b379e…`,
  sealed-clean image audit `bf23fd18…`, freeze verifier `2fb3c85c…`, guard
  `c7016eee…`, scripts, the full 19-source closure `ff05e56c…` with per-file
  digests, bridge digests (`tools/bridge_cmul.ml` `28d63a88…`,
  `tools/bridge_fwd_mont.ml` `57bbddf2…`, and the other seven bridges),
  sealed-clean image pins (`manifest.x86.json` `06dbee0a…`, `meta.x86.ml`
  `672164a0…`, `allowlist.json` `8109a809…`, cold loader `447969e2…`) and
  source/input digests (`src/tools/emit.rs` `1b4f3793…`, `tools/cap.sh`
  `d3e0a26f…`, `.bench/problems.json` `74f31444…`, `coverage.csv`
  `0fa5aa53…`, `sealed-reserve.json` `8341623d…`, `frozen.json` `4d3458d8…`);
- `digests`: `frozen_json_sha256 = 4d3458d8…`; the guard-manifest,
  harness-manifest-jail and freeze-attestation digests are `null` with an
  explicit pending-orchestrator status (those files were not created by this
  task and no digest is fabricated; `sealed_preflight` digest pins fail closed
  until the orchestrator completes them);
- `regression_gate` (279 accepted rows, 112 fresh clean kernel checks, receipts),
  `attempt_budget` (`max_attempts = 1`, `max_targets = 1`, one target, stopping
  rule, attempt-budget protocol), `execution_mode` (cold, 16G cap, 8G
  preflight, 900 s kernel/emission, 1200 s outer, 600 s preflight, no
  override/no diagnostic substitution), `expected_verdict_requirements`
  (`theorem = BIGNUM_TOMONT_P384_CORRECT`, `hyp = 0`, `frees = 0`,
  `foundational_axiom_mask = [1, 2, 3]`, independent adjudicate rc=0,
  `hand_choice_count = 0`), `exact_commands`,
  `pipeline_inputs_pending_orchestrator`, `rehearsal_status`, `claim_class`,
  `generator_exposure`, `owner_authorization`, `decisions_referenced` (0010,
  0018, 0019, 0026, 0027, 0037, 0042, 0043, 0044, 0045),
  `prohibited_access_statement`, `no_spend_statement`, `no_python`,
  `python_invoked: false`.

**Schema compatibility validation.** `jq -e .` accepts the JSON; the native
`target/debug/attempt_budget validate-preregistration` parses the full document
and validates the preregistered budget:

```text
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
```

The native `sealed_preflight` and `sealed_spend_gate` were deliberately **not**
run on this file: no orchestrator-prepared guard manifest, harness manifest or
freeze attestation exists yet, `sealed_preflight`'s digest pins would fail
closed on the deliberately null digests, and `sealed_spend_gate --preregistration`
runs its plan-only route gate, which would read the protected object and query
(prohibited). The preregistration carries every field those tools read
(`targets[].task/op/object/query/arch`, `relaxations[].kind/ops/tasks`,
`attempt_budget.max_attempts`, `blindness_check`, `digests`, `freeze_identity`
inputs), and stays fail-closed until the orchestrator finalises the bindings.

## 4. Clean commit and freeze verification (before and after)

The native freeze verifier was run before and after writing the new
preregistration, through `tools/cap.sh` at the 2G light-stage cap (free
reported 7 GiB available; 3× of 2G is 6 GiB):

```text
# before (16:32Z)
cap.sh: preflight memory available_gb=7 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=3341446 rc=0 sampled_group_peak_rss_kb=7696 max_process_vmhwm_kb=17004 elapsed_s=0.141
freeze_verify_pre_rc=0
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json

# after (16:35Z)
cap.sh: preflight memory available_gb=7 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=3342851 rc=0 sampled_group_peak_rss_kb=7480 max_process_vmhwm_kb=17880 elapsed_s=0.105
freeze_verify_post_rc=0
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json

# final check pass (16:47Z, after documentation and receipt checks)
cap.sh: preflight memory available_gb=6 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
cap.sh: group=3347474 rc=0 sampled_group_peak_rss_kb=3344 max_process_vmhwm_kb=12592 elapsed_s=0.217
final_freeze_verify_rc=0
4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea  research/sealed/frozen.json
```

`git --no-pager log -1 --format='%H %ci %s'`:

```text
e6f198052c956cfe3dcf3416bd5d8876cdd20875 2026-12-27 16:26:42 +0000 T11.139.32: native sealed-pipeline rehearsal on p384_alt; 2G diagnostic verdict; 16G blocked by host memory
feacad101fc409933e288b8ac9d5fbccd36b3db0 2026-12-27 15:32:17 +0000 T11.139.28: quotient-error bound and two-case correction; CMUL p256/alt tactic outcomes; freeze v2 refrozen
```

`git --no-pager diff --stat HEAD -- research/sealed/frozen.json` was empty; the
tracked worktree was clean apart from this task's documentation and the
generated todo index. (`research/sealed/frozen.json` is written at `feacad10`
and unchanged at `e6f19805`; the verification above ran on the clean
`e6f19805` tree.)

## 5. Rehearsal status and the honest 16G blocker

`research/receipts/t11_139_sealed_pipeline_rehearsal.md` (SHA-256
`ddcb9dea…`) and `research/receipts/t11_139_sealed_pipeline_rehearsal/`
(preregistration SHA-256 `78e14bdf…`) record the T11.139.32 native pipeline on
the **permitted development/admitted** target
`x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` (not the protected
target): freeze verify pre/post `verify=ok`, guard manifest and native
attestation, native `sealed_preflight` (blindness, freeze_identity,
jail_selftest, digest_pins, reserve: all OK), native `sealed_spend_gate`
plan-only route `forward-mont` with attempt budget 1, sealed-jail emission
(822,139 B, `86bafd9c…`, byte-identical to the admitted emitted answer),
sealed-clean image audit OK, sealed-clean cold capture returning
`CheckedVerdict` (`hyp=0 frees=0 mask=[1, 2, 3]`, independent `adjudicate`
rc=0, automatic x86 `bytes_loaded` constructor retry, `hand_choice_count=0`),
and saved evidence.

**The exact real 16G rehearsal did NOT pass.** The primary real-condition
commands (preflight 8G, emission 16G, cold capture 16G) were attempted first
and refused by the mandatory `tools/cap.sh` 3× available-memory preflight at
8 GiB available (required 48 GiB for 16G and 24 GiB for 8G; `rc=3`,
`verdict=refuse`, `override=0`, nothing launched). The `CheckedVerdict` above
is from the preregistered host-compliant 2G diagnostic (same timeouts 600 s
preflight / 900 s emission+kernel / 1200 s outer and same attempt budget 1),
not from the 16G condition; the 16G condition must be rerun when at least
48 GiB is available. The new preregistration records this honestly
(`rehearsal_status.real_16g_rehearsal_passed = false`), forbids lowering the
cap or substituting a diagnostic for the protected target, and treats a cap
refusal as the recorded result and stop.

## 6. Exact owner-facing spend pipeline (NOT executed)

These are the exact commands the orchestrator would run **only after explicit
owner authorisation and after the orchestrator prepares the guard/harness
manifests, commits the native freeze attestation and completes the three null
digest pins in a clean commit**. They were not executed; no command below was
run in this task. The protected query is referenced only by its pre-registered
path `research/sealed/queries/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt`;
its content was not read or printed, and the pre-registered query SHA-256 is
`5e676f7bf0c98055e76884d608d3d8cd3b6986b863758e4be21a45f9133b2335`. The
new preregistration path is
`research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json`
(SHA-256 `995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04`).
If the orchestrator commits this preregistration and uses that new clean
commit, substitute it for `e6f198052c956cfe3dcf3416bd5d8876cdd20875` in
`guard --attest --freeze-tag` and `preflight --receipts-at`.

```sh
# 0. freeze verify (before and after; light stage, 2G as in the rehearsal)
tools/cap.sh --timeout 120 2G -- target/debug/freeze_sealed_engine --verify --manifest research/sealed/frozen.json

# 1. guard manifest attestation and verification (native target/release/guard)
target/release/guard --attest \
  --sealed-manifest research/sealed/x86_bignum_tomont_p384/guard-manifest.json \
  --freeze-tag e6f198052c956cfe3dcf3416bd5d8876cdd20875 \
  --population-manifest research/sealed/x86_bignum_tomont_p384/harness-manifest-jail.json \
  --attestation-out research/sealed/x86_bignum_tomont_p384/freeze-attestation.json \
  --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
target/release/guard --verify-attestation research/sealed/x86_bignum_tomont_p384/freeze-attestation.json \
  --sealed-manifest research/sealed/x86_bignum_tomont_p384/guard-manifest.json \
  --population-manifest research/sealed/x86_bignum_tomont_p384/harness-manifest-jail.json

# 2. native preflight (real 8G condition, 600 s outer timeout; needs >= 24 GiB available)
tools/cap.sh --timeout 600 8G -- target/debug/sealed_preflight \
  --preregistration research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json \
  --manifest research/sealed/x86_bignum_tomont_p384/harness-manifest-jail.json \
  --guards research/sealed/x86_bignum_tomont_p384/guard-manifest.json \
  --freeze research/sealed/frozen.json \
  --receipts-at e6f198052c956cfe3dcf3416bd5d8876cdd20875 \
  --stamp research/sealed/x86_bignum_tomont_p384/preflight-stamp.json \
  --spent-manifest research/axis-a/sealed-reserve-spent.json

# 3. native plan-only route gate with required attempt budget (light stage)
tools/cap.sh --timeout 180 2G -- target/debug/sealed_spend_gate \
  --preregistration research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json \
  --frozen research/sealed/frozen.json \
  --sealed-manifest research/sealed/x86_bignum_tomont_p384/guard-manifest.json \
  --freeze-attestation research/sealed/x86_bignum_tomont_p384/freeze-attestation.json \
  --timeout 120 --require-attempt-budget

# 4. sealed-jail emission (real 16G condition, 900 s timeout; needs >= 48 GiB available)
mkdir -p .bench/t11_139_final_spend/emission
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_final_spend/sessions.jsonl \
TEKMERION_JAIL_SEALED_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/x86_bignum_tomont_p384/guard-manifest.json \
TEKMERION_JAIL_FREEZE_ATTESTATION=/mnt/1tb_kingston/Tekmerion/research/sealed/x86_bignum_tomont_p384/freeze-attestation.json \
tools/cap.sh --timeout 900 16G -- tools/sealed_jail.sh \
  x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT x86 \
  .bench/s2n-bignum/x86/p384/bignum_tomont_p384.o \
  research/sealed/queries/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  .bench/t11_139_final_spend/emission/answer.txt .bench/t11_139_final_spend/emission

# 5. sealed-clean image audit (light)
target/debug/sealed_clean_image audit \
  --image .bench/sealed-clean/x86/image \
  --meta .bench/sealed-clean/x86/build/sealed_clean_meta.ml

# 6. sealed-clean cold kernel capture (real 16G cap, 1200 s outer, 900 s kernel)
tools/cap.sh --timeout 1200 16G -- target/debug/sealed_clean_capture --mode cold \
  --task x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch x86 \
  --statement research/sealed/queries/x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
  --object .bench/s2n-bignum/x86/p384/bignum_tomont_p384.o \
  --answer .bench/t11_139_final_spend/emission/answer.txt \
  --image-dir .bench/sealed-clean/x86/image \
  --sealed-manifest research/sealed/x86_bignum_tomont_p384/harness-manifest-jail.json \
  --workdir .bench/t11_139_final_spend/cold \
  --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
  --cap 16G --timeout 900

# 7. independent adjudicate on the final transcript and fed answer
#    (digests are read from the capture manifest/answer at run time, not guessed here)
target/debug/adjudicate \
  --theorem BIGNUM_TOMONT_P384_CORRECT \
  --conclusion-sha256 <derived expected statement sha256 from the sealed capture> \
  --object-sha256 <object sha256 bound in the prepared sealed manifest> \
  --answer .bench/t11_139_final_spend/cold/run/answer.fed \
  --answer-digest <sha256 of answer.fed> \
  --transcript .bench/t11_139_final_spend/cold/run/verdict.transcript \
  --exit-code 0 \
  --source x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT

# 8. evidence save under research/receipts/t11_139_final_spend/
#    (preflight stamp, guard manifest, attestation, emission output, cold manifest,
#     transcript, attempt ledger, independent adjudicate output, freeze verify
#     pre/post, cap ledger; each file < 8,388,608 bytes; scratch deleted after)
```

Expected `CheckedVerdict` requirements: `theorem = BIGNUM_TOMONT_P384_CORRECT`,
`hyp = 0`, `frees = 0`, foundational axiom mask `[1, 2, 3]`, independent
`adjudicate` rc=0, `hand_choice_count = 0`; the answer/conclusion/object
digests are bound at capture time. Any refusal, residual, crash, cap, timeout
or non-checked verdict is the recorded result and stops.

## 7. Protected target and prohibited access

No file under `research/sealed/queries/` was listed, opened, read, decoded,
hashed or printed. No protected query, answer, evidence or proof was opened,
read, decoded or disassembled. The protected target
`x86.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` was not probed, decoded,
disassembled, emitted, kernel-checked or spent; `reserve_spend` is false. The
protected object `.bench/s2n-bignum/x86/p384/bignum_tomont_p384.o` was not
opened, read or hashed; the shared public bench directory
`.bench/s2n-bignum/x86/p384/` was listed during path-convention confirmation
(directory entry names only, no file content read). The native freeze verifier
recomputed digests over the freeze's `target_identity` metadata inputs by
design and surfaced only `verify=ok`; no query content was decoded or printed.
All target metadata came from committed public ledger and preregistration
metadata (`research/axis-a/sealed-reserve.json`,
`research/axis-a/reserve-target-contracts-v4.json`,
`research/axis-a/coverage.csv`, the two withdrawn preregistrations, and the
freeze target-identity files).

## 8. Resource record

No heavy run was needed. `free -g` at the start reported total 125 GiB, used
116 GiB, free 2 GiB, buff/cache 6 GiB, available 8 GiB; at the freeze
verifications it reported available 7 GiB (16:32–16:35Z) and 6 GiB (16:47Z,
enough for the 2G light-stage 3× preflight, which allowed); swap was full
throughout. The project volume had 138G free (well above the 3 GiB floor). The
only capped commands were the three native freeze verifications (`tools/cap.sh
--timeout 120 2G -- target/debug/freeze_sealed_engine --verify`), peaking at
7,696 KB, 7,480 KB and 3,344 KB sampled group RSS (max process `VmHWM`
17,004 KB, 17,880 KB and 12,592 KB), no cap fired, `CAP_GUARD_OVERRIDE` never
used.

## 9. Checks

```text
=== jq -e . preregistration ===
JQ_VALID=yes
=== sha256sum ===
995cb4a8c13b11b9332f76208f2d85d5b9b35629decdee1a918865bb26143b04  research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json
=== wc -c ===
40096 research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json
=== old withdrawn preregistrations untouched ===
478539527d24352744e5c60281131176b69e65f867c428c7ef68242fe21b144c  research/sealed/x86_bignum_tomont_p384/preregistration.json
12f7c09078c1b76f2d75c60c51dc50e5716844afe329db107505f07e76b60bed  research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_new_engine.json
=== native attempt_budget validate-preregistration ===
{"budget":1,"ok":true,"problems":[],"sources":["attempt_budget"]}
attempt_budget_rc=0
=== todo_index --root . ===
todo_index: wrote research/todo-index.json (2173571 B) and research/todo-index.md (1304649 B); total=3685 open=2074 done=1611 active=119 open_backlog=1955 archive=1611
todo_index_rc=0
=== todo_lint --root . ===
todo_lint: OK TODO.md=99335 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
todo_lint_rc=0
=== receipt_lint research/receipts (final line) ===
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
receipt_lint_rc=0
=== blob sizes > 8 MiB among touched/new files ===
over8MB_count=0
  40096 research/sealed/x86_bignum_tomont_p384/preregistration_t11_139_final_engine.json
=== tracked diff stat ===
 CHANGELOG.md             | 17 +++++++++++++++++
 README.md                |  2 ++
 TODO.md                  |  3 ++-
 research/todo-index.json |  8 ++++----
 research/todo-index.md   |  2 +-
 5 files changed, 26 insertions(+), 6 deletions(-)
=== staged entries (none expected) ===
```

The `receipt_lint` line reports 0 offenders; its 49 "corrected" entries are
pre-existing historical receipts already carrying correction markers, not files
modified by this task. The tracked diff contains only `CHANGELOG.md`,
`README.md`, `TODO.md` and the generated `research/todo-index.*`; the new
preregistration and this receipt are additions. No blob exceeds 8 MiB.

## 10. Disclosures and limits

- **No Python.** No Python interpreter was used to create, edit, build, test,
  measure or verify any result; no `.py` file was edited. All commands used
  shell utilities (`jq`, `sha256sum`, `wc`, `stat`, `free`, `df`, `date`) plus
  the committed native Rust binaries (`freeze_sealed_engine`, `attempt_budget`,
  `todo_index`, `todo_lint`, `receipt_lint`) and `tools/cap.sh`. `python_invoked
  = false` in the preregistration.
- **Version control left to the orchestrator.** No git write was performed in
  this task; all changes are left in the working tree for the orchestrator. The
  clean commit `e6f19805` is the tree verified by the native freeze verifier;
  the orchestrator must commit this preregistration and any finalisation before
  an authorised spend.
- **Pending identity bindings.** The protected object SHA-256, the expected
  statement/answer digests, the guard manifest, the harness-manifest-jail and
  the freeze attestation are not available without either orchestrator
  preparation/commit or reading the protected object/query (prohibited). They
  are recorded as `null`/pending with explicit status; no value is invented.
  The orchestrator must complete them (clean finalisation commit) and run
  native `sealed_preflight` and `sealed_spend_gate` before any spend.
- **Query path not verified.** The pre-registered query path is the
  `research/sealed/queries/<task>.txt` convention path; it was not listed,
  opened, hashed or verified. The orchestrator must confirm it matches
  `query_sha256 = 5e676f7b…` before launch.
- **Rehearsal honesty.** The native pipeline passed on the permitted
  `x86.bignum_tomont_p384_alt` at the host-compliant 2G diagnostic only; the
  real 16G rehearsal did not run because only 8 GiB was available (48 GiB
  required). This preregistration does not claim the 16G condition passed.
- **No engine/freeze/reserve edit.** No engine, bridge, kernel, freeze, reserve,
  coverage, admission or historical receipt was modified; no refreeze and no
  reserve spend.
