# XCII.750 — T11.118.5 append-only void of attempt 1, target return, attempt-2 preregistration and one cold spend

T11.118.5 (P0). **Second attempt; the first was refused at routing before the
kernel.** This receipt records the append-only voiding of reserve3 attempt 1
with its own OTS anchor, the return of `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`
to the active reserve through versioned snapshots, the deterministic attempt-2
preregistration pinned to the post-XCII.748 frozen engine, the plan-only routing
gate, the passing preflight, and the one preregistered cold emission + cold
kernel replay attempt whose replay hit the preregistered 2G cap.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.5 (P0)
- Related: `research/receipts/xcii728-reserve3-cold-spend.md` (attempt 1
  refusal), `research/receipts/xcii748-tomont-routing-plan-only-refreeze.md`
  (generic routing + new freeze), `research/receipts/xcii749-spend-rehearsal-plan-gate.md`
  (spend driver/plan-only gate), decision 0010 (`16G` heavy cap), decision 0004
  (protected populations)

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Append-only void of attempt 1 and OTS anchor

The anchored attempt-1 files were **not edited**:

| artifact | sha256 |
|---|---|
| `research/sealed/reserve3/preregistration.json` | `6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8` |
| `research/sealed/reserve3/preregistration.json.ots` | `b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036` |
| `research/sealed/reserve3/run-result.json` | `31299e0af2f92deea71c2e2b8bd2565ca68ad6a8002c3df421886a805d1c861d` |

New deterministic append-only void record
`research/sealed/reserve3/void-attempt1.json` (`3,883 B`, sha256
`abcf4c94a3c28f4de6fa45b6063a5041cb6f4be524950a1cc954e331ae84ec1b`) states:

- attempt 1 was refused before the kernel at `op_of`/CLI routing; only the
  object SHA-256 was computed;
- the object was **not decoded, disassembled or copied**;
- **no answer and no kernel state** were produced (emission attempts 1,
  kernel attempts 0);
- the anchored attempt-1 preregistration/OTS/run-result hashes above;
- the pre-void 32-id active reserve sha `a8e59edb...` and 8-id spent record sha
  `a8c0fde6...`;
- the return of the target to the 33-id active reserve (task-list sha
  `a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a`, spent 7).

OTS stamp command and result (rc=0; remote calendars submitted; proof pending,
no confirmed Bitcoin timestamp claimed):

```sh
.bench/ots-venv/bin/ots stamp research/sealed/reserve3/void-attempt1.json
.bench/ots-venv/bin/ots stamp research/axis-a/sealed-reserve-v4.json
```

| artifact | bytes | sha256 | `.ots` sha256 |
|---|---:|---|---|
| `research/sealed/reserve3/void-attempt1.json` | 3883 | `abcf4c94a3c28f4de6fa45b6063a5041cb6f4be524950a1cc954e331ae84ec1b` | `469ec344478173f0ecd9e26b0fa48f320832e9125086fb329eca55ca896410eb` |
| `research/axis-a/sealed-reserve-v4.json` | 5003 | `a8e59edb0fda5b13703bcd239f0628604059325bc47e494b0e45df14192b5624` | `20f37c57e8b4ee922ab0504611a3458f228ed2d1d012a1971d735abf3b6a2e40` |

`ots info` reports `File sha256 hash: abcf4c94...` for the void record and
pending remote calendar attestations; the stamped bytes were not edited after
stamping.

## 2. Target returned to the active reserve (append-only/versioned)

`research/sealed/reserve3/attempt2/void_attempt1.py` archived the post-attempt-1
live state byte-identically before applying the void:

- `research/axis-a/sealed-reserve-v4.json` = byte-identical copy of the 32-id
  active reserve (`a8e59edb...`, task-list `91e34895...`);
- `research/axis-a/sealed-reserve-spent-reserve3-attempt1.json` = byte-identical
  copy of the 8-id spent record (`a8c0fde6...`).

After applying the void:

```text
active_size 33
active_file_sha256 22c81e2e7553d14c56543162ee830eeccbc6b10a7e2d92162aa2010f3e190e29
active_task_list_sha256 a75e896a59444f12fd27d9e76e78db370a78d8b9e8a44b8cb753b4276173a77a
spent_record_sha256 b7b00bb0d98639f63c9e438f71a54dbc38dabd36e4dc6704ea517d8ecdd2e747
spent_count 7
void_record_sha256 abcf4c94a3c28f4de6fa45b6063a5041cb6f4be524950a1cc954e331ae84ec1b
void_record_ots_sha256 469ec344478173f0ecd9e26b0fa48f320832e9125086fb329eca55ca896410eb
```

The target was back in the active 33-id reserve and no longer in the live spent
map; the spent ledger retained `voids` and `attempts` entries for the voided
attempt 1. The temporary 33-id active state was archived byte-identically as
`research/axis-a/sealed-reserve-v5.json` (sha256 `22c81e2e...`, OTS
`2ad94298bc189805051f3a459f67e4a6f1b99aa8d8842f5985a0b5e764bd52a5`) and the
pre-attempt-2 7-id spent record as
`research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json` (sha256
`b7b00bb0d98639f63c9e438f71a54dbc38dabd36e4dc6704ea517d8ecdd2e747`).

## 3. Attempt-2 preregistration pinned to the current freeze

The attempt-2 manifests were generated by
`research/sealed/reserve3/attempt2/build_manifests.py` at the immutable commit
`2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1` and attested with the release guard:

```text
ATTESTATION_WROTE path=research/sealed/reserve3/attempt2/freeze-attestation.json manifest_sha256=dd4ce052481dd91a68c0f46c20ff71c0a0857c6b856a30f023cc335f38175b03 freeze_tag=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 freeze_commit=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 source_commit=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 tools_tree_digest=4ddeb10c3cd99d7c18c7de26f6dbe72b50cd02035e8cc1ddfe49a141410ea8a3 emitters=arm,x86
ATTESTATION_VERIFIED path=research/sealed/reserve3/attempt2/freeze-attestation.json freeze_tag=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 source_commit=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 tools_tree_digest=4ddeb10c3cd99d7c18c7de26f6dbe72b50cd02035e8cc1ddfe49a141410ea8a3 emitters=arm,x86
```

The frozen engine is the **actual post-XCII.748** `research/sealed/frozen.json`
(sha256 `38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6`),
not the old attempt-1 freeze (`72e6efc5...`):

- `target/release/emit` = `3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9`
- `target/release/emit_x86` = `ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1`
- `target/release/guard` = `2e92bbfcb1c15af43b8acbd1124eb98bbb3880d6936594eadebf181e81739484`
- `target/release/adjudicate` = `ffe7906cc194338caedba0d8280d4311296a374f1a8911ca8cca9236593ec77f`

`research/sealed/reserve3/attempt2/preregistration.json` (21,531 B) was built
deterministically by `research/sealed/reserve3/attempt2/build_preregistration.py`
(two builds byte-identical):

```text
wrote research/sealed/reserve3/attempt2/preregistration.json
preregistration_sha256 f9855d0b367f7f93d1178197f3e376a31961a14ad8c5d85482ddbb79ddbce42a
```

It records: attempt number 2; why attempt 1 was voided (refused before kernel at
`op_of`/CLI routing; only object SHA-256; not decoded/disassembled/copied; no
answer/kernel state) and the void record/OTS hashes; claim class `templated`
(not discovered, `independently_constructed=false`); real public `p_384`
modulus (`real_public_modulus=true`, `like_modulus=false`); the generator
exposure statement (private tomont routines only, no upstream source/object
read or disassembly); `cold` mode, `fork_server_used=false`,
`preloaded_mont_help=false`, `extra_modules=[]`, one heavy process at a time;
attempt budget `max_attempts=1`; the stopping rule (one emission, only if an
answer is emitted exactly one cold replay; no retry, no second target, no
constructor/routing change after result); exact preflight/emission/cold-capture
commands; one target only; void record/OTS hashes; and all new manifest,
attestation, frozen-engine, image and v4 artifact digests.

The 2G cap is recorded as a justified smaller cap: available RAM was about
11 GiB, below the 48 GiB required by AGENTS.md §7a's 3× rule for the 16G
default; 2G requires 6 GiB under the rule and exceeds the measured arm p384
tomont cold-replay peak RSS (~315 MiB, XCII.727) by more than six times.

OTS anchor (rc=0, submitted to the four calendars; proof pending):

```sh
.bench/ots-venv/bin/ots stamp research/sealed/reserve3/attempt2/preregistration.json
```

| artifact | bytes | sha256 |
|---|---:|---|
| `research/sealed/reserve3/attempt2/preregistration.json` | 21531 | `f9855d0b367f7f93d1178197f3e376a31961a14ad8c5d85482ddbb79ddbce42a` |
| `research/sealed/reserve3/attempt2/preregistration.json.ots` | 770 | `de115b0798c89725f99f99234e41fa0ee0c1731a6fa08d8c8abd69f1cf2fbfc8` |

`ots info` reports `File sha256 hash: f9855d0b...`. Existing v4 policy/contract
anchors remain in place (`reserve-populations-v4.json`, its eligibility report,
and `reserve-target-contracts-v4.json` each have `.ots`; they were not edited).

## 4. Plan-only gate and spend application

Plan-only gate on the attempt-2 preregistration (rc=0; `forward-mont` selected,
no answer written):

```text
$ TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111185/sessions.jsonl \
  tools/cap.sh --timeout 120 2G -- python3 tools/sealed_spend_gate.py \
    --preregistration research/sealed/reserve3/attempt2/preregistration.json \
    --frozen research/sealed/frozen.json
  ROUTE_SELECTION basis=conclusion class=forward-mont
  ROUTE_REASON reason=forward-mont limbs=6 last=201
  PLAN_ONLY arch=arm task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT op=tomont out=unwritten
PLAN_GATE OK task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arch=arm op=tomont expected_route=forward-mont observed_route=forward-mont rc=0 answer_written=no workdir_entries=0
PLAN_GATE_ALL_OK count=1
cap.sh: group=2754331 rc=0 sampled_group_peak_rss_kb=24780 max_process_vmhwm_kb=27236 elapsed_s=0.076
```

`research/sealed/reserve3/attempt2/apply_spend_attempt2.py` (same flow as
`research/sealed/reserve3/apply_spend.py`, with the plan-only gate enforced
before any write) was run `--check-only` rc=0 and then applied rc=0 after
archiving v5 and stamping its OTS:

```text
active_size 32
active_file_sha256 8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba
active_task_list_sha256 91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42
spent_record_sha256 bedc2b8307700934f2b279461a45426e7f447333484672185916697af4ba7de9
spent_count 8
spent_ids arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
attempt 2
void_record_sha256 abcf4c94a3c28f4de6fa45b6063a5041cb6f4be524950a1cc954e331ae84ec1b
plan_gate_ok true
wrote true
```

## 5. Preflight — all five gates OK

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111185/sessions.jsonl \
tools/cap.sh --timeout 600 2G -- python3 tools/sealed_preflight.py \
    --preregistration research/sealed/reserve3/attempt2/preregistration.json \
    --manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
    --guards research/sealed/reserve3/attempt2/guard-manifest.json \
    --freeze research/sealed/frozen.json \
    --receipts-at 2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 \
    --cap 2G \
    --stamp research/sealed/reserve3/attempt2/preflight-stamp.json \
    --spent-manifest research/axis-a/sealed-reserve-spent.json
```

Verbatim output:

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
PREFLIGHT CHECK blindness OK selected_tasks_named=[arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT] op_tokens_named=[tomont] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT] relaxed_ops=[tomont] relaxation_kinds=[publicly-enumerated-reserve] corpus=git:2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1
PREFLIGHT CHECK freeze_identity OK freeze_tag=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 resolved=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1 source_commit=2ce4f8db7933adf61b8c1176d6f5b3849c5fe8d1
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 2G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=16963cafe2363c5e61884b46b81474f2e931937eb599a878c1e911cc9fe0a328 guard=dd4ce052481dd91a68c0f46c20ff71c0a0857c6b856a30f023cc335f38175b03 freeze=38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6 attestation=6d1ce5d5eed3a6882d0b3833c2775a5f92a61492fce0df56b379ab6a6d3ac777
PREFLIGHT CHECK reserve OK reserve=32 selected=1 spent_sources=2 leaks=0
PREFLIGHT OK
cap.sh: group=2754843 rc=0 sampled_group_peak_rss_kb=24640 max_process_vmhwm_kb=25052 elapsed_s=0.262
```

`research/sealed/reserve3/attempt2/preflight-stamp.json` sha256
`699a799ea903e72a7a3add6b016603e690723cfbd5c36d9e7cee422991946bb7`, `ok: true`,
`failures: []`.

## 6. One cold attempt — actual outcome (capped at the 2G cap)

Resource record before the attempt (`free -g`): available **11 GiB** (swap
122–123 GiB used). The 2G cap satisfied the 3× preflight (6 GiB required) and no
retry was made.

### Emission (one attempt, rc=0, answer emitted)

```sh
mkdir -p .bench/t1111185/emission && \
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111185/sessions.jsonl \
TEKMERION_JAIL_SEALED_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/guard-manifest.json \
TEKMERION_JAIL_FREEZE_ATTESTATION=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/attempt2/freeze-attestation.json \
tools/cap.sh --timeout 900 2G -- tools/sealed_jail.sh \
    arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arm \
    .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
    research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
    .bench/t1111185/emission/answer.txt .bench/t1111185/emission
```

Verbatim key output:

```text
cap.sh: preflight memory available_gb=11 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=6 last=201
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=80 total=346
wrote /mnt/1tb_kingston/Tekmerion/.bench/t1111185/emission/answer.txt mode=answer task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT accumulate=[7, 8, 9, 10, 11, 12, 19, 21, 23, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 40, 42, 45, 46, 47, 48, 49, 51, 53, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 70, 72, 75, 76, 77, 78, 79, 81, 83, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 100, 102, 105, 106, 107, 108, 109, 111, 113, 118, 119, 120, 121, 122, 123, 124, 125, 126, 127, 130, 132, 135, 136, 137, 138, 139, 141, 143, 148, 149, 150, 151, 152, 153, 154, 155, 156, 157, 160, 162, 165, 166, 167, 168, 169, 171, 173, 178, 179, 180, 181, 182, 183, 184, 185, 186, 187, 190, 192, 195, 196, 197, 198] bytes=428057
cap.sh: group=2755455 rc=0 sampled_group_peak_rss_kb=8752 max_process_vmhwm_kb=6280 elapsed_s=0.054
```

Answer `.bench/t1111185/emission/answer.txt`: 428,057 B, sha256
`7ea3fd163afe0a851103596345e246c5e269c0b3d35767270839529a30bdb901`.

### Cold kernel replay (one attempt, cap fired)

Exact preregistered command:

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111185/sessions.jsonl \
tools/cap.sh --timeout 1200 2G -- python3 tools/sealed_clean_capture.py \
    --mode cold --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm \
    --statement research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
    --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
    --answer .bench/t1111185/emission/answer.txt \
    --image-dir .bench/sealed-clean/arm/image \
    --sealed-manifest research/sealed/reserve3/attempt2/harness-manifest-jail.json \
    --workdir .bench/t1111185/cold \
    --mc-name bignum_tomont_p384_mc --exec-name BIGNUM_TOMONT_P384_EXEC \
    --adjudicator target/release/adjudicate --cap 2G --timeout 900
```

Actual outcome (outer rc=5, adjudicator rejected):

- cold kernel child ran under the 2G cap for 50.043 s and aborted:
  `Fatal error: allocation failure during minor GC`, kernel rc=134, peak RSS
  **1,831,916 kB** (`sampled_group_peak_rss_kb=1831916`,
  `max_process_vmhwm_kb=1831916`);
- adjudicator: `Rejection: ProcessFailed { code: Some(134) }`,
  `sealed_clean_capture: REFUSED: adjudicator rejected (rc=1, kernel rc=134)`;
- outer cap line: `cap.sh: group=2755592 rc=5 sampled_group_peak_rss_kb=84628
  max_process_vmhwm_kb=30036 elapsed_s=59.410`;
- **recorded outcome: `capped`** (cap fired, limit 2G). No kernel verdict, no
  residual term, conclusion digest not produced. Per protocol/AGENTS §7a a cap
  firing is recorded as `capped`, not retried; attempt budget 1 is exhausted,
  no second target, no constructor/routing modification.

Cold/plugin/image digests actually observed:

| item | digest |
|---|---|
| cold loader binary | `57b5711e3e78985af8c8f1433992ef03e793ef6b55369d83bf37be394cf56bd2` |
| per-obligation plugin | `19104fb9165d36a38cfd1e591ffa6dec2b477ebe360be63a4692a7e69104aec9` |
| expected statement (derived in capture) | `41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c` (`sealed-manifest`) |
| image manifest / freeze digest | `6a11b3ea...` / `3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01` |
| kernel-state constants (1108) | `f9d0346a600504633ada69d094786b90c43d018c4a4d1119886a7b1411e2cd8e` |
| kernel-state axioms (3) | `5098ca5623fcb547ddb6c799d3c6a1a29f2a3e2635891cbaaa1511f15b6bf023` |
| kernel-state definitions (1050) | `ccd18f006bfee0d1cf56ada032cb8705e2c28769c1f6de6acbcdc60908c18417` |
| transcript | `.bench/t1111185/cold/run/verdict.transcript` |
| cold manifest | `.bench/t1111185/cold/manifest.txt` |

Recorded result file:
`research/sealed/reserve3/attempt2/run-result.json` sha256
`93be10e003b4863a99b90c44f6c24b93dfdc780c5c3f15242d7ae52655b80dbe`
(`outcome_class=capped`, `kernel_verdict=capped`, attempt 2, budget 1,
emission_attempts 1, kernel_replays_started 1, proof exposure 0).

## 7. Ledger effect and final fingerprints

- `research/axis-a/sealed-reserve.json`: size **32**, active file sha256
  `8341623d7775259a99ed3fffd15dac8536a1dd7e8af5926b7df7fbdeec4295ba`, task-list
  sha256 `91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42`.
- `research/axis-a/sealed-reserve-spent.json`: sha256
  `bedc2b8307700934f2b279461a45426e7f447333484672185916697af4ba7de9`, **8** spent
  (4 reserve1 + 3 reserve2 + 1 reserve3 attempt 2), active/spent overlap empty;
  `voids` retains attempt 1 (`returned_to_active_reserve=true`); `attempts`
  records `[(1, voided), (2, spent)]`.
- Archived versioned snapshots: v4 (32-id post-attempt-1) `a8e59edb...` + OTS
  `20f37c57...`; v5 (33-id restored pre-attempt-2) `22c81e2e...` + OTS
  `2ad94298...`; spent snapshots `a8c0fde6...` (8-id post-attempt-1) and
  `b7b00bb0...` (7-id post-void pre-attempt-2). Existing v1–v3 archives and
  `sealed-reserve-spent-pre-reserve3.json` remain byte-unchanged.
- Object `ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da`;
  query `d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5`;
  new frozen.json `38d6a008...`; emit `3c644e6b...`; emit_x86 `ab32d706...`;
  attestation `6d1ce5d5...`; guard manifest `dd4ce052...`; jail manifest
  `16963caf...`; preflight stamp `699a799e...`; answer `7ea3fd16...`.
- Coverage stays **279/898 accepted** (no evaluator run, no admission/coverage
  cell created; no coverage claim from this capped attempt).

## 8. Tests and checks

- New tests `tests/test_t11_118_5_void_attempt2.py` (6 tests): anchored
  attempt-1 bytes unchanged and void fields/OTS; restored reserve and versioned
  snapshots/void history; attempt-2 preregistration pinned to the new freeze and
  OTS-anchored; preflight stamp all five gates; capped result honesty and
  digests; `apply_spend_attempt2` refusal aborts before writes, check-only
  writes nothing, and approval reproduces the live final active/spent bytes.
- `python3 -m unittest tests.test_t11_118_5_void_attempt2 -v`: 6 passed, rc=0.
- Focused reserve/preflight/scope/spend-gate tests (`tests.test_t11_118_5_void_attempt2`
  `tests.test_reserve_populations` `tests.test_reserve_scope`
  `tests.test_sealed_spend_gate` `tests.test_sealed_preflight`): `Ran 61 tests`,
  `OK`, rc=0. `tools/test_research_dashboard.py`: `Ran 11 tests`, `OK`, rc=0
  after adding the attempt-2 preregistration path to its copied-file fixture.
- `python3 tools/failure_memory.py export --out research/failure-memory` then
  `check`: `check=ok dead_ends=3 events=10 obstruction_classes=6 linear_classes=6
  dropped_records=0 protected_targets=40 prohibited_terms=27`; its 6 tests pass.
- Full-suite run under 2G after refreshing derived reports: `Ran 447 tests`,
  29 failures = 27 environment memory-preflight refusals in tools that
  internally require a 4G cap (`available_mb=11662..11676 < required_mb=12288`;
  e.g. `sealed_clean_capture.py` plugin compile and `bounded_parallel`), plus 2
  stale `failure-memory` export comparisons since refreshed (now pass). No
  functional failure in the T11.118.5 path. Honest scope: full suite is not
  claimed rc=0 under this host's 11–12 GiB available RAM.
- Proof-exposure log remains **0 lines** (`research/axis-a/proof-consultations.jsonl`);
  no proof tree, `.bench/ml_files` or `.bench/toplevel-thms/*.ml` was read,
  listed or hashed by this task. No `src/**` file changed; no refreeze performed.
- `python3 tools/receipt_lint.py`: `receipt_lint: 0 offender(s), 12 corrected
  receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts`, rc=0.
- Dashboard refresh/check: wrote `research/DASHBOARD.md` (39539 bytes),
  `research/dashboard.json` (66856 bytes), updated `research/CLAIMS.md`;
  `--check`: `research_dashboard: OK (accepted=279/898, unsupported=619; metrics
  match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)`, rc=0.
- Marginal-cost refresh/check: `accepted=279/898 windows=9 measured_receipts=60
  measured_kernel_sessions=2737 measured_elapsed_s=105424.339
  construction_linked_rows=5 unmeasured_rows=274 construction_records=7`;
  wrote `research/axis-a/marginal-cost.json` (490373 B) and `.md` (48449 B);
  `check=ok`, rc=0.
- Coverage frontier refresh/check: `total=898 accepted=279 unsupported=619
  classified=619 capabilities=9`, `OK`, rc=0. Lifecycle perf receipt refresh/check:
  `runs=3 stages=10`, `check=ok`, rc=0. Performance ambitions refresh/check:
  `metrics=6`, `check=ok`, rc=0.
- Blob-size check after staging (`git ls-files -s -- <changed> | awk '{print $2" "$4}'
  | git cat-file --batch-check='%(objectsize) %(objectname) %(rest)' | sort -rn`):

```text
2002549 e02ca54b554c422943ad75df65f55e000200d444 TODO.md
651481 fe070454fccedcd43230f1670ed9ccfbce6ff70e research/axis-a/coverage-frontier.json
98519 e94c99efcaf419f6808602e2877d45ff85c414ea research/axis-a/performance-ambitions.json
83403 d83d1fbc0d1e308a572e2a5a74cd5cc2bf8e9a58 research/axis-a/lifecycle-perf-receipt.json
66856 55d8799dc9d62e13feabe5f0faaddea44c708fcb research/dashboard.json
45250 0b434f346da6530fbce1e8cbd33465b6f14d4262 research/axis-a/performance-ambitions.md
39539 041ccb2d98be668ab532a9907368bb4d51d8618f research/DASHBOARD.md
32640 b770a727cb00dea15888d48bc8bb99c49d6653c5 research/axis-a/lifecycle-perf-receipt.md
26144 84b25eae2df8d70076ba1023cc5146699fa8e7ed research/sealed/reserve3/attempt2/build_preregistration.py
23829 c99a5d285001668e32e65015734c279931de7ac0 research/failure-memory/export.json
23188 1d5c417335985286b89bb6738d7eb84545f4c044 research/receipts/xcii750-void-attempt1-attempt2-cold-spend.md
21531 69080d0b88f321da982297a6c7de39cc5dfac5d4 research/sealed/reserve3/attempt2/preregistration.json
20445 34030511bb1fa7ded8f7f7b42b00ab85665705ae tests/test_t11_118_5_void_attempt2.py
18102 684e875ac372f9b953e27b4689a24b93005e61c1 research/sealed/reserve3/attempt2/void_attempt1.py
17333 e2ee0bfb8c7e2e989e86b195094696b054ee9c83 research/axis-a/coverage-frontier.md
14040 d853b90e44d46f79df189ee01448f59dfc4f7090 research/sealed/reserve3/attempt2/build_run_result.py
12636 09f90d0a91828713834b0f637fed5438f3baff29 research/sealed/reserve3/attempt2/apply_spend_attempt2.py
12492 58594d54950679129452e4f6589c637ff2cede59 tools/test_research_dashboard.py
11366 017154d77ce6e91c0fe383f655b2b78b152f3cf3 research/sealed/reserve3/attempt2/run-result.json
9039 9eb4114c4a5d1929e3b188bc77f8a3efa762ce74 research/axis-a/sealed-reserve-spent.json
7087 c16e60baeca1b01e0588b56c236dc96a8d1a3bf3 research/axis-a/sealed-reserve-spent-pre-reserve3-attempt2.json
6832 5b891078c5c08101a8657c3df1de57f5a31e71a5 research/axis-a/sealed-reserve.json
6569 88dac2c83dd44f643229da4fe36951364b4499c4 research/sealed/reserve3/attempt2/build_manifests.py
6150 fef0554dac7f7215c22a3e7d453985d5f1c621fc research/axis-a/sealed-reserve-v5.json
5003 ec284b2f165ad66074b3bebff95f1bfdc44e4bb3 research/axis-a/sealed-reserve-v4.json
4301 3eb365a5291c22c0b7d23e9e2170a1b4d19c58fd research/sealed/reserve3/attempt2/preflight-stamp.json
4266 eb3c26b5a9b3d5f8a7bb511d7cb830359bd11254 research/axis-a/sealed-reserve-spent-reserve3-attempt1.json
3883 9d58e2023dedfbf0615d49a6b8a68a081c77c631 research/sealed/reserve3/void-attempt1.json
1356 82e3b8681a69343825422e04414f9774fc8bc99f research/sealed/reserve3/attempt2/targets.json
1106 dfc6e316c255b978acbc07b308fe45a4bfe9e055 research/sealed/reserve3/attempt2/harness-manifest-jail.json
952 2eb4c221e9e75ec7fd09657da495bdf5c29a98aa research/sealed/reserve3/attempt2/freeze-attestation.json
928 3ca89e5c18b4e8c04d3cc6c861b0658d959b317f research/sealed/reserve3/attempt2/harness-manifest.json
910 dd0d56628cb99c6a6201724b722895b877145ae1 research/axis-a/sealed-reserve-v4.json.ots
805 522d6ff520e6512da25a9f8350f495b4c53e5725 research/sealed/reserve3/void-attempt1.json.ots
770 76a1b13ea420d81dd976fef5538e1dc2a4ddcfc8 research/sealed/reserve3/attempt2/preregistration.json.ots
700 71b8a940ff854dc7b130d3ef24d9422799ccc491 research/axis-a/sealed-reserve-v5.json.ots
639 aec7ebebfbf193fa353d85e9841b34fac6f60e40 research/sealed/reserve3/attempt2/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt
464 6b3e94189d6789b13c806547d221e0dcf2cfe296 research/sealed/reserve3/attempt2/guard-manifest.json
max_blob_bytes 2002549
limit_bytes 8388608
all_under_limit True
```

All changed/new blobs are below 8,388,608 B (largest is the pre-existing
`TODO.md` at 2,002,549 B; the new receipt was 23,188 B before this check block).

## 9. Scope and honesty

This is the **second attempt; the first was refused at routing before the
kernel.** The void is append-only and the attempt-1 anchored preregistration and
run-result remain byte-identical. Attempt 2 emitted an answer through the
current frozen post-XCII.748 engine, then the one permitted cold kernel replay
hit the preregistered justified 2G cap and was recorded as `capped`, not
retried. No coverage, admission, synthesis or benchmark claim is made; no
hidden retry and no other target was spent. T11.118.6+ were not started.
