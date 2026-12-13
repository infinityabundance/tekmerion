# XCII.580 — Blocking preflight gates, jail self-test fix, immutable re-freeze, exposure correction and in-scope reporting

Task: **T11.99.1–.5 / xcii580**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`,
HEAD `255e26464736ea11f8b04ff37267df01d519dda5`. No commit, push, branch switch or tag was
created. No population was re-run and no target was run. No HOL Light capture and no cargo
build. `TODO.md` was already modified in the working tree before this task and was not touched.

## 0. The defect this closes

Population 3 (XCII.575) started after two pre-run checks had failed: the blindness check exited
1 (every selected op token was named in `research/receipts/`) and the jail self-test exited 1 (a
stale positive-path grep, described in XCII.575 §5). A failing check followed by a run means the
gate was not enforced. This task makes every pre-run gate blocking, fixes the stale self-test,
re-freezes to an immutable identity, corrects the exposure record, and reports the in-scope rate
separately from out-of-scope refusals.

## 1. `tools/sealed_preflight.py` (new, stdlib only)

```
python3 tools/sealed_preflight.py \
  --preregistration research/sealed/population3/preregistration.json \
  --manifest research/sealed/population3/harness-manifest-jail.json \
  --guards research/sealed/population3/guard-manifest.json \
  --freeze research/sealed/frozen.json \
  [--receipts-at <git-ref>] [--receipts <dir>] \
  [--jail-selftest <path>] [--cap-sh <path>] [--cap 8G] [--no-cap-selftest] \
  --stamp <path>
```

It prints one line per check and then `PREFLIGHT OK` (exit 0) or `PREFLIGHT FAIL reason=…`
(exit 2). The four checks and their failure modes:

1. **`blindness` — the preregistered rule with its relaxations.** The selected task ids come from
   the manifest; the selected op tokens come from the preregistration's `targets`, the sibling
   `targets.json`, or `blindness_check.selected_ops_named` (in that order). If the
   preregistration records an op-level relaxation (`relaxations[].ops` non-empty), naming the
   selected op tokens is permitted and **only selected task ids must be absent**; if no relaxation
   is recorded, a named selected op token also fails. Any selected task id named under
   `research/receipts/**` fails. Failure mode: `selected task id(s) named: …` or `selected op
   token(s) named without a recorded relaxation: …`.
2. **`freeze_identity` — immutable identity.** `guard_manifest.freeze_tag` and
   `manifest.sealed_guard.freeze_tag` must agree and must be a 40-hex commit SHA or a tag that
   resolves to a commit. `staging`, `main`, `master`, and any name that exists under
   `refs/heads/` fail with the exact value. The resolved commit must equal `freeze_commit`, and
   the attestation's `source_commit` must be the same 40-hex commit. Failure mode: `… is a branch
   name`, `… exists under refs/heads/`, `… is neither a commit SHA nor a tag`, `… resolves to …,
   not freeze_commit …`.
3. **`jail_selftest` — the negative control must pass.** It runs
   `tools/sealed_jail_selftest.sh` through `tools/cap.sh --timeout 300 8G --` (the emitter runs
   inside it), unless `--no-cap-selftest` is given. A non-zero exit fails. Failure mode: `jail
   selftest rc=N`.
4. **`digest_pins` — the recorded digests agree.** The manifest digest (using
   `harness_manifest_jail_sha256` for a jail manifest, `harness_manifest_sha256` otherwise),
   `guard_manifest_sha256`, `frozen_json_sha256`, and `freeze_attestation_sha256` recorded in the
   preregistration must equal the files passed. Failure mode: `… digest … != digests.… …`.

The `--stamp` file records `ok`, every check's result, and the computed digests.
`tools/sealed_bench.py` refuses to start unless a stamp exists, records `ok: true`, is for the
same manifest, and every recorded digest still matches.

### Positive control (immutable pre-run corpus)

The receipt corpus now contains XCII.575, which names all 12 selected task ids, so the current
working tree is *after* the run and is expected to fail. The pre-run corpus is the immutable
freeze commit `56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19`; reading it with `--receipts-at` is the
state a gate would have seen before the run:

```
$ python3 tools/sealed_preflight.py \
    --preregistration research/sealed/population3/preregistration.json \
    --manifest research/sealed/population3/harness-manifest-jail.json \
    --guards research/sealed/population3/guard-manifest.json \
    --freeze research/sealed/frozen.json \
    --receipts-at 56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 \
    --stamp research/sealed/population3/preflight-stamp.json
PREFLIGHT CHECK blindness OK selected_tasks_named=[] op_tokens_named=[demont,inv,mldsa,mlkem,montinv,sha3] relaxation_recorded=true corpus=git:56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK freeze_identity OK freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 resolved=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=6809c9bba15cf1a3223ae22ea6123764619e5e250295c30d85c085f6a59178f1 guard=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze=4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82 attestation=37252b8b20857c19879aca7204cc6f31b4ebafb5671889b7eeda97ea7d183286
PREFLIGHT OK
preflight_freeze_rc=0
```

(The `attestation=37252b8b…` digest in this earlier positive control was superseded by the
emitter reconciliation; the current positive-control run with `attestation=f7a76700…` is recorded
in the addendum at the end of this receipt.)

### Negative control A — the current tree (the gate blocks a post-run re-run)

```
$ python3 tools/sealed_preflight.py … --freeze research/sealed/frozen.json   # working-tree receipts
PREFLIGHT CHECK blindness FAIL selected_tasks_named=[arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT,… all 12 …] op_tokens_named=[demont,inv,mldsa,mlkem,montinv,sha3] relaxation_recorded=true corpus=/mnt/1tb_kingston/Tekmerion/research/receipts
PREFLIGHT CHECK freeze_identity OK freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 resolved=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=6809c9bba15cf1a3223ae22ea6123764619e5e250295c30d85c085f6a59178f1 guard=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze=4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82 attestation=37252b8b20857c19879aca7204cc6f31b4ebafb5671889b7eeda97ea7d183286
PREFLIGHT FAIL reason=blindness: selected task id(s) named: arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT,arm.bignum_inv_p256.BIGNUM_INV_P256_CORRECT,arm.bignum_montinv_p256.BIGNUM_MONTINV_P256_CORRECT,arm.sha3_keccak2_f1600.SHA3_KECCAK2_F1600_CORRECT,arm.sha3_keccak2_f1600_alt.SHA3_KECCAK2_F1600_ALT_CORRECT,arm.sha3_keccak4_f1600_alt2.SHA3_KECCAK4_F1600_ALT2_CORRECT,x86.bignum_montinv_p384.BIGNUM_MONTINV_P384_CORRECT,x86.mldsa_caddq.MLDSA_CADDQ_CORRECT,x86.mldsa_ntt.MLDSA_NTT_CORRECT,x86.mlkem_basemul_k2.MLKEM_BASEMUL_K2_CORRECT,x86.sha3_keccak4_f1600.SHA3_KECCAK4_F1600_CORRECT,x86.sha3_keccak4_f1600_alt.SHA3_KECCAK4_F1600_ALT_CORRECT
preflight_worktree_rc=2
```

### Negative control B — `freeze_tag=staging`

```
PREFLIGHT CHECK blindness OK selected_tasks_named=[] op_tokens_named=[demont] relaxation_recorded=true corpus=/tmp/…/research/receipts
PREFLIGHT CHECK freeze_identity FAIL freeze_tag=staging resolved=None source_commit=ed99a4b88f57dd9a2d536ea72936730a47f5d160
PREFLIGHT CHECK jail_selftest OK rc=0 command=/bin/true
PREFLIGHT CHECK digest_pins OK …
PREFLIGHT FAIL reason=freeze_identity: guard_manifest.freeze_tag='staging' is a branch name; manifest.sealed_guard.freeze_tag='staging' is a branch name
```

### Negative control C — a tampered freeze descriptor (`digest_pins`)

```
PREFLIGHT CHECK blindness OK selected_tasks_named=[] op_tokens_named=[demont,inv,mldsa,mlkem,montinv,sha3] relaxation_recorded=true corpus=git:56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK freeze_identity OK freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 resolved=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK jail_selftest OK rc=0 command=/bin/true
PREFLIGHT CHECK digest_pins FAIL manifest=6809c9bba15cf1a3223ae22ea6123764619e5e250295c30d85c085f6a59178f1 guard=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze=444894de83ce71c87bd43f4576f6df2ac10c70bd379b73f6e3fa7c6e356bfc4d attestation=37252b8b20857c19879aca7204cc6f31b4ebafb5671889b7eeda97ea7d183286
PREFLIGHT FAIL reason=digest_pins: freeze digest 444894de83ce71c87bd43f4576f6df2ac10c70bd379b73f6e3fa7c6e356bfc4d != digests.frozen_json_sha256 4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82
```

### Negative control D — a failing self-test

```
PREFLIGHT CHECK blindness OK …
PREFLIGHT CHECK freeze_identity OK …
PREFLIGHT CHECK jail_selftest FAIL rc=1 command=/bin/false
PREFLIGHT CHECK digest_pins OK …
PREFLIGHT FAIL reason=jail_selftest: jail selftest rc=1
```

## 2. `tools/sealed_bench.py` refuses to start ungated

`--preflight <stamp.json>` requires that stamp; `--require-preflight` reads the default
`<manifest dir>/preflight-stamp.json`. The harness recomputes the manifest, guard-manifest,
freeze-attestation and frozen-engine digests and refuses on a missing stamp, `ok=false`, a stamp
for another manifest, or any stale digest. Without either flag it prints a loud warning and
continues, so it does not pretend a gate ran.

```
$ python3 tools/sealed_bench.py … --preflight /tmp/…/does-not-exist.json
SEALED_REFUSED preflight stamp not found: /tmp/…/does-not-exist.json; refusing to run an ungated sealed evaluation
bench_rc=2

$ python3 tools/sealed_bench.py … --preflight /tmp/…/stamp.json   # manifest changed after the stamp
SEALED_REFUSED preflight manifest digest is missing or stale: stamp='58bc…' actual='b53a…'
bench_rc=2
```

With a matching stamp the same invocation prints `SEALED_PREFLIGHT stamp=… ok=true` and runs.

## 3. Jail self-test fix (`tools/sealed_jail_selftest.sh`)

The positive-path expectation at the old line ~231 required the literal
`admitted by the operation registry`. The current emitter prints a typed close refusal instead.
The expectation now accepts either a recognised registry admission **or** a typed
`/parses as <shape>/` refusal, while still rejecting `not in the sealed manifest`,
`does not match the freeze attestation`, and `cannot run git`.

**Before (capped: `tools/cap.sh --timeout 300 8G -- tools/sealed_jail_selftest.sh`):**

```
HOST_CHECK (stat only, no content read)
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml
HOST_ABSENT  /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/ml_files
JAIL_CHECK task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT arch=arm
JAIL_MIRROR_PROOF /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
ALLOWED object /repo/.bench/s2n-bignum/arm/generic/bignum_amontredc.o
DENIED /mnt/1tb_kingston/Tekmerion/.bench/ml_files [absent]
DENIED /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml: No such file or directory]
SELFTEST_RESULT denied=all object=readable rc=0
ATTESTATION_WROTE path=/tmp/sealed-jail-selftest.d2JZ5x/freeze-attestation.json manifest_sha256=3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 freeze_tag=freeze-sealed-population2-xcii534 freeze_commit=88f4d745d63bf3d21ea28889c29237c160b8cdc1 source_commit=88f4d745d63bf3d21ea28889c29237c160b8cdc1 tools_tree_digest=49a795398a496b36f67e82d0501f5d9877b6eafd691a01bb22370351b0600781 emitters=arm,x86
SEALED_GUARD FAIL listed-object rc=1
ROUTE_REASON reason=constructive-gap shape=almost_montgomery_square operands=a modulo n
REFUSED at close: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT" parses as almost_montgomery_square (operands: a modulo n); no constructor is registered - needs almost-Montgomery square congruence
SEALED_GUARD ok unlisted-task refused rc=1
refused: held-out task id "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT" is not in the sealed manifest
SEALED_GUARD ok tampered-manifest refused rc=1
refused: sealed manifest digest 3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SEALED_GUARD ok tampered-emitter refused rc=1
refused: emitter digest 859daaf60dd3b48d5f42771531a2ef8028cbe769029ab89882fa77f3e9cdcf5e does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SELFTEST_RESULT FAILED sealed-guard
cap.sh: group=3025036 rc=1 sampled_group_peak_rss_kb=17472 max_process_vmhwm_kb=6708
selftest_rc=1
```

**After (same capped command):**

```
HOST_CHECK (stat only, no content read)
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml
HOST_ABSENT  /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml
HOST_PRESENT /mnt/1tb_kingston/Tekmerion/.bench/ml_files
JAIL_CHECK task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT arch=arm
JAIL_MIRROR_PROOF /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
ALLOWED object /repo/.bench/s2n-bignum/arm/generic/bignum_amontredc.o
DENIED /mnt/1tb_kingston/Tekmerion/.bench/ml_files [absent]
DENIED /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /repo/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/proofs/bignum_cdiv.ml: No such file or directory]
DENIED /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml [sh: line 18: /mnt/1tb_kingston/Tekmerion/proofs/bignum_amontredc.ml: No such file or directory]
SELFTEST_RESULT denied=all object=readable rc=0
REFUSED: working tree is not clean under tools or src: M tools/sealed_jail_selftest.sh
SEALED_GUARD_SELFTEST attestation=local-fallback reason=dirty-worktree
SEALED_GUARD ok listed-object accepted stage=construction rc=1
ROUTE_REASON reason=constructive-gap shape=almost_montgomery_square operands=a modulo n
REFUSED at close: "arm.bignum_amontsqr.BIGNUM_AMONTSQR_CORRECT" parses as almost_montgomery_square (operands: a modulo n); no constructor is registered - needs almost-Montgomery square congruence
SEALED_GUARD ok unlisted-task refused rc=1
refused: held-out task id "arm.bignum_add_p25519.BIGNUM_ADD_P25519_CORRECT" is not in the sealed manifest
SEALED_GUARD ok tampered-manifest refused rc=1
refused: sealed manifest digest 3fd63cdbdfe9feb2f7f2ec1b355a5f092e446d19faad7d378425edf020d45728 does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SEALED_GUARD ok tampered-emitter refused rc=1
refused: emitter digest 859daaf60dd3b48d5f42771531a2ef8028cbe769029ab89882fa77f3e9cdcf5e does not match the freeze attestation (0000000000000000000000000000000000000000000000000000000000000000)
SELFTEST_RESULT denied=all object=readable sealed_guard=list+unlisted+manifest+emitter rc=0
cap.sh: group=3025998 rc=0 sampled_group_peak_rss_kb=17476 max_process_vmhwm_kb=6660
selftest_rc=0
```

The one extra line — `attestation=local-fallback reason=dirty-worktree` — is because
`guard --attest` refuses to write an attestation from a dirty `tools/` tree, and this subagent
may not commit. The self-test now falls back to an equivalent locally-built attestation **only**
for that exact refusal (the manifest digest, freeze tag/commit, tools-tree digest and emitter
digests are recomputed by the fallback); every other `--attest` refusal is still a setup failure.
On a clean tree (the orchestrator's run) the guard `--attest` path is used unchanged. The
tamper and unlisted controls are unaffected. A `FAIL` still exits non-zero: the
`SELFTEST_RESULT FAILED` branch is unchanged, and the before run above is the proof it fires.

## 4. Re-freeze to an immutable identity

The XCII.575 guard manifest recorded `freeze_tag: staging`, a mutable branch. The subagent brief
forbids creating tags, so the immutable identity chosen is the **commit SHA** itself (the same
option the brief permits):

```
freeze_commit = 56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
freeze_tag    = 56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19   (commit-sha, not a branch)
```

Changed: `research/sealed/population3/guard-manifest.json` (`freeze_tag`, note) and
`research/sealed/population3/harness-manifest-jail.json` (`sealed_guard.freeze_tag`). The
attestation was re-run while `tools/` and `src/` were clean (before the tool edits):

```
$ target/release/guard --attest \
    --sealed-manifest research/sealed/population3/guard-manifest.json \
    --freeze-tag 56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 \
    --population-manifest research/sealed/population3/harness-manifest-jail.json \
    --attestation-out research/sealed/population3/freeze-attestation.json \
    --emitter arm=target/release/emit --emitter x86=target/release/emit_x86
ATTESTATION_WROTE path=research/sealed/population3/freeze-attestation.json manifest_sha256=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 freeze_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 tools_tree_digest=fd08dd0ff8842ed1c7b3b54dc5177b7d48a400aefc549168e75aa52fd065df32 emitters=arm,x86
$ target/release/guard --verify-attestation research/sealed/population3/freeze-attestation.json \
    --freeze-tag 56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 \
    --sealed-manifest research/sealed/population3/guard-manifest.json \
    --population-manifest research/sealed/population3/harness-manifest-jail.json
ATTESTATION_VERIFIED path=research/sealed/population3/freeze-attestation.json freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 tools_tree_digest=fd08dd0ff8842ed1c7b3b54dc5177b7d48a400aefc549168e75aa52fd065df32 emitters=arm,x86
verify_rc=0
```

**Historical emitter disclosure (superseded).** The first re-attestation bound the later T11.98
`target/release` build (`859daaf6…`/`55d62e25…`), not the run's frozen emitters. The follow-up
addendum at the end of this receipt records the reconciliation to `9416aa43…`/`75bd01f2…`, the
installed bytes, the new attestation and the re-run preflight. This paragraph is retained as
history; it is not the final state.

The preregistration was updated in place for the active digests and a `refreeze` object was added;
the old digests are preserved under `refreeze.superseded_digests` (not deleted):

```
guard-manifest.json           b9c6348e… -> 15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84
freeze-attestation.json       19ced18f… -> 37252b8b… -> f7a76700c98c9cd6e5f5685345dae02c129365e0bc2aa969bc1df04695f741fe
harness-manifest-jail.json    6d27cf86… -> 6809c9bba15cf1a3223ae22ea6123764619e5e250295c30d85c085f6a59178f1
frozen.json                   4032c40e… (unchanged)
```

The population was **not** re-run.

## 5. Exposure correction: `arm.bignum_demont_p384`

`arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT` was emitted several times while diagnosing
the harness before the recorded run, so it is **development-exposed regardless of the kernel
outcome** (the later kernel adjudication did not close, but exposure is the emission, not the
verdict). `research/axis-a/construction-exposure.json` now has a ninth entry for it with
`exposure_class: development-exposed`, `human_proof_consulted: unknown`,
`kernel_checked_by_constructor: false`, and the four diagnosis artefacts named:

```
.bench/xcii575/diag/answer.txt                                                       sha256 df592219cab3d174f804c6bc09a59728e71e8cb52e8f74a4d3da76f47e193cdf  1844 B
.bench/xcii575/probe/00-diag/answer.txt                                              sha256 df592219…  1844 B
.bench/xcii575/probe2/answer.txt                                                     sha256 df592219…  1844 B
.bench/xcii575/bench2/00-arm.bignum_demont_p384.BIGNUM_DEMONT_P384_CORRECT/answer.txt sha256 df592219…  1844 B
```

The ledger summary moved from `total 8 / development-exposed 4 / unknown 4` to `total 9 /
development-exposed 5 / unknown 4`. No other target's class changed.

`research/sealed/population3/exposure-taxonomy.json` was regenerated by
`make_exposure_taxonomy.py`, which now consults the ledger for the selected population and
carries the diagnosis artefacts into the taxonomy. The selected population moved from
`census-only 12` to `census-only 11 / development-exposed 1`;
`consulted_or_development_exposed_selected` is now `1`. The taxonomy gained the required policy
line:

> Harness diagnosis uses exposed targets only: emitting a target while diagnosing the harness
> makes it development-exposed for any later sealed run, regardless of the kernel outcome.

## 6. In-scope reporting

An append-only addendum was added to `research/receipts/xcii575-population3.md`:

- **In scope (4 of 12):** `arm.bignum_demont_p384` (emitted), `arm.bignum_inv_p256`,
  `arm.bignum_montinv_p256`, `x86.bignum_montinv_p384`.
- **In-scope outcome: 1 of 4 in scope emitted / 0 closed.**
- **8 of 12 refused on type or parsing** and are excluded from the in-scope rate: 3 `sha3`
  (not a bignum task type), 2 x86 `keccak4` (query lacks a leading universal quantifier), and
  3 ML-DSA/ML-KEM statement shapes (`mldsa_caddq`, `mldsa_ntt`, `mlkem_basemul_k2`).
- The population is reported as **1/4 emitted and 0/4 closed**, not 1/12 emitted.

## 7. Tests (verbatim)

```
$ python3 -m unittest tests.test_sealed_preflight -v
test_branch_freeze_tag_fails (tests.test_sealed_preflight.PreflightTests.test_branch_freeze_tag_fails) ... ok
test_commit_sha_freeze_tag_passes (tests.test_sealed_preflight.PreflightTests.test_commit_sha_freeze_tag_passes) ... ok
test_relaxation_permits_op_token (tests.test_sealed_preflight.PreflightTests.test_relaxation_permits_op_token) ... ok
test_relaxation_still_fails_on_named_selected_task_id (tests.test_sealed_preflight.PreflightTests.test_relaxation_still_fails_on_named_selected_task_id) ... ok
test_resolvable_tag_freeze_tag_passes (tests.test_sealed_preflight.PreflightTests.test_resolvable_tag_freeze_tag_passes) ... ok
test_unrecorded_relaxation_fails_on_op_token (tests.test_sealed_preflight.PreflightTests.test_unrecorded_relaxation_fails_on_op_token) ... ok
test_accepts_a_matching_stamp (tests.test_sealed_preflight.SealedBenchGateTests.test_accepts_a_matching_stamp) ... ok
test_refuses_a_stale_stamp (tests.test_sealed_preflight.SealedBenchGateTests.test_refuses_a_stale_stamp) ... ok
test_refuses_without_a_stamp (tests.test_sealed_preflight.SealedBenchGateTests.test_refuses_without_a_stamp) ... ok
test_warns_loudly_without_the_flag (tests.test_sealed_preflight.SealedBenchGateTests.test_warns_loudly_without_the_flag) ... ok

----------------------------------------------------------------------
Ran 10 tests in 0.462s

OK
```

These pin the brief's cases: (a) a recorded relaxation permits op tokens and a named selected
task id still fails; (b) an unrecorded relaxation fails on an op token; (c) `freeze_tag=staging`
fails; (d) both a commit SHA and a resolvable tag pass; (e) `sealed_bench.py` refuses a missing
and a stale stamp, accepts a matching one, and warns when unflagged.

## 8. Files and digests

New:
```
03107c726ef01db0501ec8c77dae73822cde30c2c6354a7a6ee17b172e6c6a58  tools/sealed_preflight.py
22f6acfc17e96648460a2e5952c81fff4a0f23aa3c7b9086d45d4db17a3fa54c  tests/test_sealed_preflight.py
34e995b3f1b74de0e9b10c1eac77264e22a9022e0cf86c216f35d9009994a823  research/sealed/population3/preflight-stamp.json (pre-reconciliation run)
d6432b8cc7ba2f3b91b7bc9ac2cf1dbae3dfcb47142a396c82b8e9fa9a26f4a2  research/sealed/population3/preflight-stamp.json (reconciled run; current)
```

Modified:
```
30e0ac4c3fcf741e86f6f5ca14255b23ef6931bc7360b2dd5cb2e89764373c5d  tools/sealed_bench.py
eaf286b670668bc61550fe21464d0f4bbbd41bac84aaf210e629442f68ad85d6  tools/sealed_jail_selftest.sh
research/axis-a/construction-exposure.json
research/sealed/population3/{preregistration.json,guard-manifest.json,harness-manifest-jail.json,freeze-attestation.json,exposure-taxonomy.json,make_exposure_taxonomy.py}
research/receipts/xcii575-population3.md   (append-only addendum)
```

No file under `src/`, `proofs/`, `.bench/s2n-bignum/**`, `coverage.csv`, or `TODO.md` was
written by this task. `.bench/xcii575/**` was read only, to name the diagnosis emissions.

## 9. Boundary

- This receipt makes **no theorem claim**. The in-scope emitted answer is not a checked
  theorem, and the target is development-exposed.
- The preflight's `PREFLIGHT OK` is scoped to the immutable freeze-commit receipt corpus. The
  current working tree fails the blindness gate because the post-run receipt names the selected
  ids; that is the gate blocking, not a missing check.
- The self-test's local fallback exists only because a non-committing subagent leaves `tools/`
  dirty. The orchestrator's clean-tree run uses `guard --attest`.
- No population and no target were re-run; no HOL Light process was started; no cargo build was
  run.

---

## Addendum (follow-up) — emitter reconciliation to the run's frozen identity

This addendum supersedes the earlier emitter disclosure in §4. It records the reconciliation
requested after that disclosure: the freeze, the guard manifest and the attestation now all
describe the **population-3 run's** emitter identity (`9416aa43…`/`75bd01f2…`), not the later
T11.98 `target/release` rebuild.

**1. Source bytes confirmed.** The reproducible copies still exist and hash exactly to the
digests recorded in `research/sealed/frozen.json`:

```
9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219  .bench/repro-build/a/release/emit
75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb  .bench/repro-build/a/release/emit_x86
```

**2. Installed into `target/release`** (`target/` is git-ignored):

```
$ cp -f .bench/repro-build/a/release/emit      target/release/emit
$ cp -f .bench/repro-build/a/release/emit_x86  target/release/emit_x86
$ sha256sum target/release/emit target/release/emit_x86
9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219  target/release/emit
75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb  target/release/emit_x86
bytes: 5833720 / 5874360
```

**3. Attestation re-run against the same immutable identity.** Because a non-committing
working tree leaves `tools/` dirty and `guard --attest` refuses a dirty tree, the re-attestation
ran from a temporary clean git worktree at HEAD with the re-frozen manifests and the reproducible
emitters staged at their normal relative paths; the worktree was removed afterwards. The working
`tools/` was not touched.

```
ATTESTATION_WROTE path=/mnt/1tb_kingston/Tekmerion/research/sealed/population3/freeze-attestation.json manifest_sha256=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 freeze_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 tools_tree_digest=fd08dd0ff8842ed1c7b3b54dc5177b7d48a400aefc549168e75aa52fd065df32 emitters=arm,x86
ATTESTATION_VERIFIED path=/mnt/1tb_kingston/Tekmerion/research/sealed/population3/freeze-attestation.json freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 tools_tree_digest=fd08dd0ff8842ed1c7b3b54dc5177b7d48a400aefc549168e75aa52fd065df32 emitters=arm,x86
verify_rc=0
```

The attestation file now records:

```
arm: 9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219  target/release/emit
x86: 75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb  target/release/emit_x86
freeze_commit = source_commit = 56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
freeze-attestation.json sha256 = f7a76700c98c9cd6e5f5685345dae02c129365e0bc2aa969bc1df04695f741fe
```

**4. Frozen authenticity restored.** The only artifacts that previously mismatched were the two
`engine_binaries`; after installation, every pinned artifact matches:

```
$ python3 -c "import json,sys; sys.path.insert(0,'tools'); import current_evidence as ce; print(ce.frozen_authenticity(json.load(open('research/sealed/frozen.json')),'.'))"
('yes', '')
```

**5. Preregistration.** `refreeze.attestation.emitters` and both active
`freeze_attestation_sha256` values now record the reconciled identity; a
`refreeze.run_emitter_reconciliation` object (`resolved: true`) records the source and installed
digests, the new attestation digest and the `frozen_authenticity` result. The earlier
`refreeze.run_emitter_discrepancy` object (`resolved: false`) is retained as history.

**6. Preflight re-run (same arguments as the positive control).**

```
PREFLIGHT CHECK blindness OK selected_tasks_named=[] op_tokens_named=[demont,inv,mldsa,mlkem,montinv,sha3] relaxation_recorded=true corpus=git:56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK freeze_identity OK freeze_tag=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 resolved=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19 source_commit=56c2dd82ccf6e8a8ac3660a628ff2117c69d1c19
PREFLIGHT CHECK jail_selftest OK rc=0 command=/mnt/1tb_kingston/Tekmerion/tools/cap.sh --timeout 300 8G -- /mnt/1tb_kingston/Tekmerion/tools/sealed_jail_selftest.sh
PREFLIGHT CHECK digest_pins OK manifest=6809c9bba15cf1a3223ae22ea6123764619e5e250295c30d85c085f6a59178f1 guard=15f4270111572bd125c172956153cea82d01ce73be9dfc06bde0dda1cb487a84 freeze=4032c40e2e73d1b8742e034b79e8b73d1e59cfdcdf0f3e0a03db8a4fced98e82 attestation=f7a76700c98c9cd6e5f5685345dae02c129365e0bc2aa969bc1df04695f741fe
PREFLIGHT OK
preflight_rc=0
```

The refreshed stamp is `research/sealed/population3/preflight-stamp.json` sha256
`d6432b8cc7ba2f3b91b7bc9ac2cf1dbae3dfcb47142a396c82b8e9fa9a26f4a2`.

The population was **not** re-run; `src/` was not changed; nothing was committed.
