# XCII.728 — reserve3 preregistration, OTS anchors, preflight OK, single cold protected spend (T11.117.15)

T11.117.15 (P0). This receipt records the OTS anchoring of the v4 registry,
v4 eligibility report, v4 target contracts and the new deterministic
single-target reserve3 preregistration, the reserve3 archive/spend, the
blocking preflight, and the one preregistered cold spend attempt for
`arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`.

**Result in one line:** all four artifacts were OTS-stamped, the active 33-id
reserve was archived byte-identically as v3 with its own OTS proof, the single
target was spent (active 32, spent 8), preflight passed all five gates
(`PREFLIGHT OK`), and the single frozen-engine emission attempt returned
**rc=1 with no answer** (`not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task`).
The attempt budget (1) is exhausted; the cold kernel replay was not started
because no answer was emitted. There was no retry, no constructor change, no
second target and no coverage/admission claim.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Freeze commit (immutable): `51675cfb03ef28d45825d73363c6eae39f44be3e`
- Artifact/result commit: `1f0dd2445bc9e9e93b3e1c65cb04fc1fc6d0a777`
- Task: T11.117.15 (P0), under decision 0010 (`16G` heavy cap),
  decision 0004 (two protected populations / separate preregistration path),
  decision 0011/0013 (sealed-clean image and cold runner)
- Related receipts: `research/receipts/xcii727-sealed-clean-tomont-reclose.md`
  (sealed-clean cold tomont witnesses), `research/receipts/xcii718-reserve-witness-v4.md`
  (v4 rule), `research/receipts/xcii679-reserve2-run.md` (reserve2 precedent)

Repository state line generated with `tools/receipt_state.sh` before this
receipt was added:

```text
base=1f0dd2445bc9e9e93b3e1c65cb04fc1fc6d0a777 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=clean
```

## 1. OpenTimestamps client and anchors

`which ots` and the system Python `opentimestamps` module were absent. The
working isolated client already present under `.bench/ots-venv` was used:

```text
$ /mnt/1tb_kingston/Tekmerion/.bench/ots-venv/bin/ots --version
v0.8.0
$ .bench/ots-venv/bin/pip show opentimestamps-client opentimestamps
Name: opentimestamps-client
Version: 0.8.0
...
Name: opentimestamps
Version: 0.5.0
```

Stamp commands (verbatim, all rc=0; remote calendar submissions shown by the
client):

```sh
.bench/ots-venv/bin/ots stamp research/sealed/reserve-populations-v4.json
.bench/ots-venv/bin/ots stamp research/sealed/reserve-populations-v4-eligibility.json
.bench/ots-venv/bin/ots stamp research/axis-a/reserve-target-contracts-v4.json
.bench/ots-venv/bin/ots stamp research/sealed/reserve3/preregistration.json
.bench/ots-venv/bin/ots stamp research/axis-a/sealed-reserve-v3.json
```

Each stamp exited 0 after submitting to
`https://a.pool.opentimestamps.org`, `https://b.pool.opentimestamps.org`,
`https://a.pool.eternitywall.com`, `https://ots.btc.catallaxy.com`.
`ots info` reports the exact file SHA-256 and pending remote calendar
attestations (`PendingAttestation(...)`) for every proof; confirmation to a
Bitcoin block was not performed and no confirmed timestamp is claimed.

| artifact | SHA-256 | `.ots` SHA-256 | bytes |
|---|---|---|---:|
| `research/sealed/reserve-populations-v4.json` | `33846d4c70ca4b5cb7bb479729e6c135041edf2db772596a4a2f91aa8bff8164` | `bd075b45eb1f373e71e71bf65951ddc46a56b0927fbeb1cbaadd8b2632703bf8` | 99476 |
| `research/sealed/reserve-populations-v4-eligibility.json` | `5522c803da6527130a4c66ab45e113ef4361611dc71f1c86ba75c44a5a9a1ec9` | `683c238fdee3c40ad447a4d27f0eb77ed3579b18e429f9731ad2be78afd00f63` | 38361 |
| `research/axis-a/reserve-target-contracts-v4.json` | `567259e3eeb1e6af86b3c180f239826bb8ecbc2cd609bdd568d768d6f2348a47` | `dce7aaeac4fca1036faaab2f081f311cbe81596e8b3ecbe368b36304640ff83b` | 20679 |
| `research/sealed/reserve3/preregistration.json` | `6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8` | `b4acde9d8273deb092fb54c510d86abe16df2f06d3334fa8f2aebcf7201cf036` | 17565 |
| `research/axis-a/sealed-reserve-v3.json` (pre-spend archive) | `656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b` | `d305a505bb440adba7c911b5a62f04f97808fee7018bd6d3e0afccb3625752f9` | 4524 |

The anchored bytes were not edited or regenerated afterwards. `ots info`
prefixes for the four required artifacts and the reserve archive all report the
matching file SHA-256 above.

## 2. Preregistration (deterministic, fixed before spend/preflight)

`research/sealed/reserve3/preregistration.json` was built by the deterministic
script `research/sealed/reserve3/build_preregistration.py` (no timestamp, no
self-hash; repeated build on unchanged inputs is byte-identical):

```text
$ python3 research/sealed/reserve3/build_preregistration.py --write
wrote research/sealed/reserve3/preregistration.json
preregistration_sha256 6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8
```

It records, among other pinned digests:

- selected single id `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT`
  (selected_count=1, max_targets=1, one target only);
- claim class `templated` (not discovered; `independently_constructed=false`);
- real public modulus `p_384` (`real_public_modulus=true`, `like_modulus=false`;
  no `-like` surrogate);
- generator exposure statement: written without reading or disassembling the
  upstream `tomont_p384` source or objects, using the private tomont
  development-corpus routines (`arm.bignum_tomont_real_p384` and the private
  tomont family);
- execution mode `cold` (`fork_server_used=false`, `preloaded_mont_help=false`,
  `extra_modules=[]`, one heavy process at a time, 16G cap);
- frozen engine/image/helper digests: `frozen.json` SHA-256
  `72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578`, release
  `emit` SHA-256
  `0bdff6fbebb542eae060d216069e9d1161430303013222ea79dc56431b72a142`,
  `emit_x86` SHA-256
  `f44546607867d408656c82e4bcfbf5736afe12dbe32b7f8d993abd1cb630a7c2`,
  sealed-clean ARM image manifest SHA-256
  `6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e`,
  image freeze digest
  `3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01`,
  allowlist/meta/helper digests;
- v4 hashes: registry `33846d4c...`, eligibility `5522c803...`, target
  contracts `567259e3...`, v4 witness snapshot `49312af1...`, live witness
  table `1211877c...`;
- attempt budget `max_attempts=1` and stopping rule: one emission attempt, then
  only if an answer is emitted exactly one cold kernel replay; no retry, no
  second target, no target-specific constructor modification;
- exact preflight, emission and cold-capture commands, and expected preflight
  gates/relaxations.

The preregistration also records honestly that the frozen v4 registry assigned
the id to Population B before the real tomont witness re-close, that the v4
assignment is not migrated, and that this single-target preregistration is the
separate path under the v4 protocol. The v4 eligibility report re-derivation
over the current witness table reports `v4_eligible=true` with matching witness
`arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`; the committed report
is unchanged and remains byte-identical to a deterministic re-derivation
(`5522c803...`).

## 3. Freeze identity, archive and spend

Freeze commit `51675cfb03ef28d45825d73363c6eae39f44be3e` is immutable. The
public-only manifests were built from the public query field in
`.bench/problems.json` and the public object metadata; no upstream proof path
is stored, read, listed or hashed:

```text
$ python3 research/sealed/reserve3/build_manifests.py --freeze-commit 51675cfb03ef28d45825d73363c6eae39f44be3e --write
wrote research/sealed/reserve3/harness-manifest.json
harness-manifest.json_sha256 1a4805213fc3593bf56ffb5d74b3231cc849ea78d2f2c4c93b693e88848dcec4
wrote research/sealed/reserve3/harness-manifest-jail.json
harness-manifest-jail.json_sha256 8dd671d8fa339d05b61ef33e0ab2320bd58eb1e868ec8c8e5b004307f0613881
wrote research/sealed/reserve3/guard-manifest.json
guard-manifest.json_sha256 dca41c2c2b29b8f529a4ec70f43c46392d6825684ed0c685ab413500361847c0
```

Guard freeze attestation at the immutable commit:

```text
ATTESTATION_WROTE path=research/sealed/reserve3/freeze-attestation.json manifest_sha256=dca41c2c2b29b8f529a4ec70f43c46392d6825684ed0c685ab413500361847c0 freeze_tag=51675cfb03ef28d45825d73363c6eae39f44be3e freeze_commit=51675cfb03ef28d45825d73363c6eae39f44be3e source_commit=51675cfb03ef28d45825d73363c6eae39f44be3e tools_tree_digest=f471a5bb12c288397dfe1ba472b9f027bab1571a512ab161bb06c5e3e2295a80 emitters=arm,x86
ATTESTATION_VERIFIED path=research/sealed/reserve3/freeze-attestation.json freeze_tag=51675cfb03ef28d45825d73363c6eae39f44be3e source_commit=51675cfb03ef28d45825d73363c6eae39f44be3e tools_tree_digest=f471a5bb12c288397dfe1ba472b9f027bab1571a512ab161bb06c5e3e2295a80 emitters=arm,x86
```

After anchoring the preregistration and archiving `sealed-reserve-v3.json`
(byte-identical to the pre-spend active reserve, `cmp` rc=0) with its OTS proof,
`research/sealed/reserve3/apply_spend.py` applied exactly one spend:

```text
active_size 32
active_file_sha256 a8e59edb0fda5b13703bcd239f0628604059325bc47e494b0e45df14192b5624
active_task_list_sha256 91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42
spent_record_sha256 a8c0fde6840958ee28b47f91c64e16b1684e00bf79eb5809c5868883d9c3a9f4
spent_count 8
spent_ids arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
```

The pre-spend 7-id spent bytes are archived byte-identically as
`research/axis-a/sealed-reserve-spent-pre-reserve3.json` (SHA-256
`7cd706d5fec353156ee2b76dba6f8b56a8c9c58ca37d938cb82162ad18fadfe3`) so the
frozen v1-v4 registries remain byte-verifiable after the active list shrinks;
`tools/reserve_populations.py` verifies historical registries against that
byte-exact snapshot and never reselects a spent id.

Ordering evidence (`stat -c '%y %n'`, UTC):

```text
2026-12-18 16:11:24.971957446 +0000 research/sealed/reserve3/preregistration.json
2026-12-18 16:11:35.617471499 +0000 research/sealed/reserve3/preregistration.json.ots
2026-12-18 16:11:39.798215130 +0000 research/axis-a/sealed-reserve-v3.json.ots
2026-12-18 16:11:43.095100528 +0000 research/axis-a/sealed-reserve.json
2026-12-18 16:11:43.095149279 +0000 research/axis-a/sealed-reserve-spent.json
2026-12-18 16:11:46.606900375 +0000 research/sealed/reserve3/preflight-stamp.json
2026-12-18 16:11:53.035645153 +0000 .bench/t1111715/emission.log
```

## 4. Preflight (all five gates OK)

Command (verbatim, under the 8G preflight cap):

```sh
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111715/sessions.jsonl \
tools/cap.sh --timeout 600 8G -- python3 tools/sealed_preflight.py \
    --preregistration research/sealed/reserve3/preregistration.json \
    --manifest research/sealed/reserve3/harness-manifest-jail.json \
    --guards research/sealed/reserve3/guard-manifest.json \
    --freeze research/sealed/reserve3/frozen.json \
    --receipts-at 51675cfb03ef28d45825d73363c6eae39f44be3e \
    --stamp research/sealed/reserve3/preflight-stamp.json \
    --spent-manifest research/axis-a/sealed-reserve-spent.json
```

Output (verbatim):

```text
cap.sh: preflight memory available_gb=69 requested_cap_kb=8388608 required_available_kb=25165824 safety_factor=3 verdict=allow override=0
PREFLIGHT CHECK blindness OK selected_tasks_named=[arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT] op_tokens_named=[tomont] unrelaxed_tasks_named=[] relaxation_recorded=true relaxed_task_ids=[arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT] relaxed_ops=[tomont] relaxation_kinds=[publicly-enumerated-reserve] corpus=git:51675cfb03ef28d45825d73363c6eae39f44be3e
PREFLIGHT CHECK freeze_identity OK freeze_tag=51675cfb03ef28d45825d73363c6eae39f44be3e resolved=51675cfb03ef28d45825d73363c6eae39f44be3e source_commit=51675cfb03ef28d45825d73363c6eae39f44be3e
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=8dd671d8fa339d05b61ef33e0ab2320bd58eb1e868ec8c8e5b004307f0613881 guard=dca41c2c2b29b8f529a4ec70f43c46392d6825684ed0c685ab413500361847c0 freeze=72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578 attestation=5661abf7bbb81972f9eb489e5dd360ec4ceadcfe620072aa4bf87aa8a0962c4c
PREFLIGHT CHECK reserve OK reserve=32 selected=1 spent_sources=2 leaks=0
PREFLIGHT OK
cap.sh: group=1078277 rc=0 sampled_group_peak_rss_kb=26196 max_process_vmhwm_kb=26264 elapsed_s=0.258
```

`research/sealed/reserve3/preflight-stamp.json` SHA-256
`252603df23d1fbaa9ba1895bd6017eafdd07e25f8aeb5b9420c98344122310f9`,
`ok: true`, `failures: []`. The blindness gate passed only under the explicitly
recorded `publicly-enumerated-reserve` task relaxation and `tomont` op
relaxation; no gate was bypassed.

## 5. Single cold spend attempt — actual outcome

Resource record before the attempt:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          55          22           0          46          69
Swap:            125           4         121
$ df -h .
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  102G  92% /mnt/1tb_kingston
```

Exactly one emission attempt was made through the frozen engine inside the
sealed jail (no preloaded `Mont_help`, no fork server, 16G cap):

```sh
mkdir -p .bench/t1111715/emission && \
TEKMERION_CAP_LEDGER=/mnt/1tb_kingston/Tekmerion/.bench/t1111715/sessions.jsonl \
TEKMERION_JAIL_SEALED_MANIFEST=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/guard-manifest.json \
TEKMERION_JAIL_FREEZE_ATTESTATION=/mnt/1tb_kingston/Tekmerion/research/sealed/reserve3/freeze-attestation.json \
tools/cap.sh --timeout 900 16G -- tools/sealed_jail.sh \
    arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arm \
    .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
    research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
    .bench/t1111715/emission/answer.txt .bench/t1111715/emission
```

Output (verbatim, rc=1):

```text
cap.sh: preflight memory available_gb=69 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT"
cap.sh: group=1078868 rc=1 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0 elapsed_s=0.033
```

- Emission outcome: **refused** at the frozen emitter's CLI operation registry
  before query/object construction; rc=1; no answer file was created, so no
  answer SHA-256 exists.
- Attempt count: **1 of 1** (budget exhausted). No retry was made.
- Kernel replay: **not started** (`kernel_verdict=not-run`, no residual, no
  cold plugin or kernel-state fingerprint produced) because no answer was
  emitted; the preregistered stopping rule permits the cold replay only after
  an emitted answer. The preregistered cold-capture command is recorded in the
  preregistration but was not executed.
- No target-specific constructor change, no `src/**` change, no second target
  and no helper addition were made.

Recorded result file:
`research/sealed/reserve3/run-result.json` SHA-256
`31299e0af2f92deea71c2e2b8bd2565ca68ad6a8002c3df421886a805d1c861d`.

## 6. Spent-ledger effect and fingerprints

`research/axis-a/sealed-reserve-spent.json` now has 8 spent ids (4 reserve1,
3 reserve2, 1 reserve3) and records the prefix archive fields; the active
reserve has 32 ids and excludes the spent target:

- `research/axis-a/sealed-reserve.json` SHA-256
  `a8e59edb0fda5b13703bcd239f0628604059325bc47e494b0e45df14192b5624`, size 32,
  task-list SHA-256 `91e34895673f97f77cefa8e9514b9f955a95ba2961a47ba16fff32489993fc42`
- `research/axis-a/sealed-reserve-spent.json` SHA-256
  `a8c0fde6840958ee28b47f91c64e16b1684e00bf79eb5809c5868883d9c3a9f4`
- `research/axis-a/sealed-reserve-v3.json` SHA-256
  `656c65d939f2285dfcbba7e9a5c725376daa4358d5454fbed3d936149dd5105b`
  (byte-identical archive of the pre-spend 33 ids; OTS SHA-256
  `d305a505bb440adba7c911b5a62f04f97808fee7018bd6d3e0afccb3625752f9`)
- active/spent overlap is empty; the target is in the spent map and is not in
  the active reserve.

Fingerprints recorded for the attempt:

| item | digest |
|---|---|
| object `.bench/s2n-bignum/arm/p384/bignum_tomont_p384.o` | `ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da` |
| public statement/query | `d3fe55e02cca77f2883440c6a8f77714061df4e24f65896b3817bcd68d1f73d5` |
| frozen `emit` | `0bdff6fbebb542eae060d216069e9d1161430303013222ea79dc56431b72a142` |
| frozen `adjudicate` | `36228f0bc2bf0b0510c11fe58bd63d845c29200c95665a21b449ba3f68d43a4d` |
| guard binary | `6c5b9d746052384f2ff7d88424ca4441b9cf13f850ac77b2741a3ccc7a1777cc` |
| sealed-clean ARM image manifest | `6a11b3ea68b2367914fa0ec31d31fb40474dfd0392ddde38fceed1d0701cc56e` |
| sealed-clean ARM image freeze digest | `3dd9b87d8d715d67ea7e1386ed3a073402ef36b9521e52b0934a571dc32b4d01` |
| sealed-clean ARM meta | `93357596d377e8bd7eadef12fe7a0135aa92b94d456a634d7f554642fc4152d7` |
| sealed-clean allowlist | `8109a809b0cb18c00da267084f47fdf025ee99242f055e264df91819145de4ab` |
| freeze attestation | `5661abf7bbb81972f9eb489e5dd360ec4ceadcfe620072aa4bf87aa8a0962c4c` |
| guard manifest | `dca41c2c2b29b8f529a4ec70f43c46392d6825684ed0c685ab413500361847c0` |
| harness-manifest-jail | `8dd671d8fa339d05b61ef33e0ab2320bd58eb1e868ec8c8e5b004307f0613881` |
| frozen.json | `72e6efc58412a0ca3656b6257546c01d6a1961cb4a1a2a4a2bc59e0f87ea0578` |
| preregistration | `6f68fa637f9878bbbbcb61b0cb02196a29ec930c6b324f03685d36c6cbf464f8` |
| preflight stamp | `252603df23d1fbaa9ba1895bd6017eafdd07e25f8aeb5b9420c98344122310f9` |
| plugin / kernel-state | not produced (no answer emitted; cold replay not started) |

## 7. Tests, checks and honest limits

- Full Python suite (capped 16G): `Ran 256 tests in 26.258s`, `OK
  (skipped=1)`, rc=0. Focused reserve tests (`test_reserve_populations`,
  `test_reserve_scope`) pass with the post-spend 32-id active reserve and
  historical 33-id v1-v4 registry verification via byte-exact snapshots.
- `python3 tools/receipt_lint.py`: `receipt_lint: 0 offender(s), 12 corrected
  receipt(s) ...`, rc=0.
- `python3 tools/research_dashboard.py` and `--check` after this receipt/TODO
  update:

```text
research_dashboard: wrote research/DASHBOARD.md (41143 bytes), research/dashboard.json (67223 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
```

  Coverage is unchanged (279/898 accepted; 619 unsupported) because the
  emission was refused and no admission/coverage cell was created.
- `python3 tools/marginal_cost.py` (committed-blob refresh) and `--check`:

```text
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=478243
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=45110
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
```

  rc=0 for both; the committed outputs were already current (working tree
  clean after the refresh, no diff).
- Proof-exposure log remains 0 lines (`research/axis-a/proof-consultations.jsonl`);
  no upstream proof, `.bench/ml_files`, or `.bench/toplevel-thms/*.ml` was read,
  listed or chmod-ed. No `src/**` file changed.
- **Named limit / follow-up:** the frozen release emitter refuses the
  `arm.bignum_tomont_p384...` task id in its CLI `op_of` registry because the
  shared `BIGNUM_OPS` list does not contain the token `tomont`; the private
  T11.117.2 commands supplied `--op tomont` explicitly, while the sealed jail
  wrapper does not pass `--op`. This is recorded as the spent target's actual
  emission result, not retried. Any future attempt requires a new
  preregistration and an explicit decision about the wrapper/CLI token, not a
  silent target-specific constructor edit.
- No coverage, admission, synthesis or benchmark claim is made from this
  attempt. The single target is spent and development-exposed; no second
  target was spent. T11.117.3+ and T11.115.3 were not started.
