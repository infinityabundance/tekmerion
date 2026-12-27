# T11.139.27 — Seven-construction capability verification on one candidate engine

- **Status:** working tree; not committed or pushed (orchestrator handles version control).
- **Date:** 2026-12-27
- **Branch / starting HEAD:** `staging`, `93cf31c38fa2e2ea4a9b06cfb2e54300a3db262b`.
- **Scope:** verify, on one exact engine (the freeze-v2 candidate), the seven
  construction routines (`arm.bignum_tomont_p384`, `x86.bignum_tomont_p384_alt`,
  `x86.bignum_tomont_p256_alt`, `x86.bignum_tomont_p256`, `dev_real_p384`,
  `x86.bignum_tomont_real_x86_p384`, `arm.bignum_tomont_real_p521`) and the
  accepted-row emission gate (283 current rows, 279 historical frozen rows).
  Verification only: no engine, bridge, split limit, admission, coverage,
  ledger, sealed or frozen file was changed; no refreeze; not committed or pushed.
- **Receipt:** this file. Verbatim outputs are under
  `research/receipts/t11_139_seven_construction_verification_measurements/`
  (every individual file is below 8 MiB; largest is `x86_p384_gate.out` at
  1,600,631 bytes).

## 1. Disclosures and compliance

**Python rule (`AGENTS.md` §11).** No Python was installed, invoked, scripted,
edited, built, tested, measured or used to verify any result, and no `.py` file
was edited. All commands were shell plus native Rust binaries, the committed
OCaml/HOL Light (Higher-Order Logic) environment and the committed scripts
under `tools/`. The decision-0043 official evaluator was **not** run (it is
orchestrator-only); no version or path probe was performed. The capture
commands ran natively rather than wrapped in `tools/python_free_launch.sh`
(the brief allows native execution with documentation when Rust/OCaml/HOL and
cap compatibility inside the wrapper is unproven; prior T11.138 captures ran
natively as well), and no interpreter was called inside any of them.

**Protected, sealed and held-out state.** The sealed target
`x86.bignum_tomont_p384` was **never accessed, probed, decoded, disassembled,
spent or included in any evaluation**. No new held-out evaluation was run; no
preregistration was created or altered. The locked upstream proof tree was
never unlocked or read (`sealed_capture` prints `upstream_proof=... reachable=no
read=no`). No official evaluator, coverage file, admission ledger, expected
statement, artifact binding, sealed query/answer, kernel script, bridge,
emitter or inference switch was modified. The `arm.bignum_tomont_p384` capture
uses the development-only public query copy and development manifest
`.bench/t11_138_exp/harness-manifest.json` (sha256 `e3887b26…`), exactly as the
prior development capture did; it is not a reserve or sealed spend. The three
private routines use the private synthetic development corpus under
`research/dev-corpus/tomont-real/`, also as in the prior receipt. Coverage was
read only and is unchanged at **283 official accepted rows**; the committed
`research/axis-a/` tree is unmodified (`git status --short` after the runs is
shown in §2).

**Pre-existing files.** The two pre-existing untracked files
`Tekmerion 898 proof compiler roadmap.md` and
`research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out` were
not touched. The only repository addition is this receipt and its measurement
directory.

**Resources and caps (`AGENTS.md` §7a).** `free -g` was recorded before every
heavy run (`free_before_*.txt`); available memory was **74 GiB** throughout
(total 125 GiB), so both the 16G preflight (48 GiB required) and smaller caps
passed with `verdict=allow override=0`. Every heavy command ran through
`tools/cap.sh` (which holds the single-heavy-session lock), **one heavy run at
a time**: the 16G cap was used for all kernel captures and the gate, 8G for
the `tomont_p384` emission, and 4G for the other emissions, freeze/artifact
checks and verification. No cap fired and `CAP_GUARD_OVERRIDE` was not used.
Disk free after all runs was 137G on the project volume (well above the 3 GiB
floor). Scratch under `.bench/t11_139_seven/` (298 MB) and
`.bench/t11_139_seven_gate/` (30 MB) was deleted after evidence extraction.

**Intermediate command-construction issues disclosed (no mathematical result
depends on them).**

1. The first `arm.bignum_tomont_p384` emission invocation omitted the explicit
   `--object`/`--query` arguments required by the external-specification
   path; it returned `not an ARM bignum task id` with rc=1 before writing any
   answer. The corrected command (recorded in §3) wrote the byte-identical
   expected answer (`853,883` bytes, sha256 `b6e8e8e0…`). No answer or proof
   failed.
2. The first `x86.bignum_tomont_p256_alt` kernel attempt used the committed
   `tools/capture_emitted.sh` (default `X86_MK_EXEC_RULE`) with a 659-byte
   no-newline query. It failed structurally with
   `Failure("X86_CONV: can't find \`bytes_loaded .. .. bignum_tomont_p256_alt_tmc\` from ths")`
   (`TacticFailed`, rc=21, problem `ecfc6894…`) — the same constructor
   signature documented in T11.138 for x86 rows. It was rerun with the
   committed measurement driver `capture_emitted_core.sh` (identical to
   `tools/capture_emitted.sh` except `exec_ctor="X86_MK_CORE_EXEC_RULE"`) and
   the prior-gate 660-byte query (`a3a44f73…`), reproducing the prior problem
   identity `497694a5…` and closing with 0 subgoals. No engine edit followed
   either attempt. This intermediate outcome is preserved in
   `p256_alt_default_ctor_attempt.out` and disclosed in §3.3.
3. `target/release/freeze_sealed_engine` is from 2026-12-25, predates
   T11.139.25, does not accept `--verify`, and emits the legacy v1 document
   (`3e320999…`). The native freeze-v2 verifier is
   `target/debug/freeze_sealed_engine` (built 2026-12-27 for T11.139.25,
   sha256 `2fb3c85c…`). The initial invocation and its output are preserved in
   `freeze_verify_and_artifacts.out`; the authoritative v2 verification and
   byte-identical refreeze are in `freeze_verify_and_artifacts_v2.out`. No
   binary was rebuilt.

**Query-form note.** For the three x86 emitted-tactic rows the prior gate's
query files were reproduced from `.bench/problems.json` with a trailing
newline (`p256_alt` 660 B `a3a44f73…`; `p384_alt` 670 B `a89cace1…`; `p256`
656 B `8db42bbe…`). These reproduce the prior gate problem identities
(`497694a5…`, `638c5bb7…`, `0624b4a7…`). The admitted observation statements
are the same HOL term without the trailing newline (`p256` 655 B
`9e8889c0…`; `p384_alt` 669 B `becd71f2…`); the trailing whitespace changes
only the file-hash component `P` of the context key, not the parsed goal or
canonical conclusion digest. `x86.bignum_tomont_p256_alt` has no admission
row and remains `unsupported` in `research/axis-a/coverage.csv`; it is
verified here as kernel-closed only, with no admission claimed.

## 2. Exact candidate engine identity (before and after)

All identities were measured before (`engine_identity_pre.txt`) and after
(`engine_identity_post.txt`) the heavy runs and are identical. The native
freeze-v2 verifier accepts the recorded document both before and after, and a
fresh v2 freeze reproduces it byte-identically.

```text
HEAD 93cf31c38fa2e2ea4a9b06cfb2e54300a3db262b (staging)
research/sealed/frozen.json
  ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1
  schema sealed-engine-freeze/v2
  manifest_sha256 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
target/release/emit      d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f  9435568 bytes
target/release/emit_x86  2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163  9576552 bytes
tools/bridge_fwd_mont.ml 57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2
tools/bridge_cmul.ml     083e0babb00be5fe1e9feb7015ec1c3db63989dfb474d69c36db2f5efd07dcca
tools/bridge.ml          a24ac4c6c2095e290da5855a404eae5f7a637ba012cc1e8242ae19129a1bef3a
tools/csat_lib.ml        6b0a728fd42c76fa150f61c8b70de0105de1b88e407a402915b3e3398f2312d1
construction closure     19 files, 0 mismatches vs frozen.json,
                         aggregate b2e7da411812a4a55f0eaae91f6ceacbfed414841769edf6de3b6bfb07761e54
target/debug/adjudicate            1c58b4fe56a1930338c0139dc5c45737a4c626c9a249608c5c41427b48c5c587
target/debug/capture_outcome       a2578706918d032d6a9ec1877898c539aa83ba26560403f8a96c4d9cc77059a0
target/debug/freeze_sealed_engine  2fb3c85c8bc43dfac6d67d9297af05d8bb7eae516f34bc63ab38ed6a5ec64b18
target/debug/frozen_artifact        ee6bdffe28030e5b299a45e3a678d8820c767920d08bef53584e366969a3f424
```

Verbatim native verification (`freeze_verify_and_artifacts_v2.out`):

```text
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
freeze_sealed_engine: wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_139_seven/frozen_recheck.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1  .bench/t11_139_seven/frozen_recheck.json
ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1  research/sealed/frozen.json
BYTE_IDENTICAL
verify: emit ok digest=d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f bytes=9435568 stored=3034532 path=research/sealed/artifacts/sha256/d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f.xz
verify: emit_x86 ok digest=2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163 bytes=9576552 stored=3060452 path=research/sealed/artifacts/sha256/2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163.xz
verify=ok artifacts=2 store=research/sealed/artifacts
``` After all
runs, `research/sealed/frozen.json`, both release engine binaries, all 19
closure sources and every bridge source digest were unchanged, and
`git status --short` showed only the two pre-existing untracked files plus
this new measurement directory. The frozen document and both release engines
are therefore the exact candidate engine on which every result in §3 was
produced.

Note: the current debug adjudicator digest `1c58b4fe…` differs from the
`8e9059a3…` recorded in the T11.138 receipt because the debug binary was
rebuilt after T11.139.14; the adjudicator is not one of the
`engine_binaries` pinned by `frozen.json`, and each §3 manifest records the
actual adjudicator digest used.

## 3. Seven constructions (each one heavy run at a time)

Commands and outputs are verbatim from the measurement directory. All
captures ran under `tools/cap.sh` with the preflight line shown; the
`free -g` before each run reported available memory 74 GiB. For nested
captures both the inner kernel `cap.sh` line and the outer wrapper `cap.sh`
line are reported. `arm.bignum_tomont_p384` was run first, then the three x86
emitted-tactic rows, then the three private routines, then the gate.

### 3.1 `arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT` (development target)

Emit (`tomont_p384_emit.out`; 8G cap, preflight allow, peak 66,968 KB):

```text
tools/cap.sh --timeout 120 8G -- target/release/emit \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --mode answer \
  --out $PWD/.bench/t11_139_seven/tomont_p384.answer \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --query .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=6 last=201
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=86 total=351
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_139_seven/tomont_p384.answer mode=answer task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT accumulate=[...] bytes=853883
emitted answer: 853883 bytes
b6e8e8e0e10f898df8f7cc39b380a057be16dc569491162c78c08b967d5093a9  tomont_p384.answer
```

Capture (`tomont_p384_capture.out`, `tomont_p384_manifest.txt`,
`tomont_p384_attempt-ledger.json`; inner kernel timeout 2400 s, 16G cap;
outer wrapper timeout 2500 s, 16G cap, preflight allow):

```text
tools/cap.sh --timeout 2500 16G -- tools/sealed_capture.sh \
  --task arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT --arch arm \
  --statement .bench/t11_138_exp/query_arm.bignum_tomont_p384.txt \
  --library-dir .bench/xcii34/gen \
  --answer $PWD/.bench/t11_139_seven/tomont_p384.answer \
  --object .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
  --sealed-manifest .bench/t11_138_exp/harness-manifest.json \
  --cap 16G --timeout 2400 --workdir $PWD/.bench/t11_139_seven/tomont_p384_capture
===VERDICT=== status=checked theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da
===CLOSED===
cap.sh: group=2456214 rc=0 sampled_group_peak_rss_kb=569660 max_process_vmhwm_kb=569660 elapsed_s=2026.612
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0 attempts=1 manual_switch=0 hand_choice_count=0
CheckedVerdict theorem=BIGNUM_TOMONT_P384_CORRECT conclusion_sha256=41ad628aacb572737e5c5b12503e492e024dcfe974e628f796a54dac2edd497c answer_sha256=b6e8e8e0e10f898df8f7cc39b380a057be16dc569491162c78c08b967d5093a9 object_sha256=ae95ec058012102e63065662670f66789f0e0840b8bad0a2edef8473242623da hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2454293 rc=0 sampled_group_peak_rss_kb=814560 max_process_vmhwm_kb=791060 elapsed_s=2050.352
```

The expected statement digest was derived in capture from the sealed manifest
(`expected_statement_sha256=41ad628a…`); the answer was freshly emitted from
the frozen release `emit`. **Outcome: `CheckedVerdict`, `hyp=0`, `frees=0`,
`mask=[1,2,3]`; no regression** (the prior T11.138 run was 1978.2 s / 645,460
KB; this run completed in 2026.6 s inner / 2050.4 s outer with peaks 569,660
KB inner / 814,560 KB outer; timing and peaks are condition-scoped).

### 3.2 `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` (official_accepted)

Command (`p384_alt_gate.out`, `p384_alt_emitted.tactic`,
`p384_alt_emitted.console`, `p384_alt_{library,kernel,execution}.manifest`;
16G cap, preflight allow):

```text
tools/cap.sh --timeout 900 16G -- \
  research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh \
  --task x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT --arch x86 \
  --object .bench/s2n-bignum/x86/p384/bignum_tomont_p384_alt.o \
  --query $PWD/.bench/t11_139_seven/q_x86_bignum_tomont_p384_alt_BIGNUM_TOMONT_P384_ALT_CORRECT_nl.txt \
  --emit-bin target/release/emit_x86 \
  --workdir $PWD/.bench/t11_139_seven/p384_alt_core --cap 16G --timeout 600
emitted tactic: ... bytes=822139 sha256=86bafd9c77109d637f951112d8d350e658820e4355e492cbe3a89e109c99f131
CAPTURE_PROBLEM_ID=638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9
CAPTURE_ATTEMPT_ID=95f5aa90004b65ad6518e2100dbc5555b61a5e226e6f7b3fcb9a6e7ee4ddac6c
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2613880 rc=0 sampled_group_peak_rss_kb=653388 max_process_vmhwm_kb=653388 elapsed_s=118.910
CAPTURE_OUTCOME={"outcome":"Residual","problem":"638c5bb70864a11192295ea55751c5456b5bd04fdecd2b9e8288afdb7dcf12b9","attempt":"95f5aa90004b65ad6518e2100dbc5555b61a5e226e6f7b3fcb9a6e7ee4ddac6c","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2612090 rc=20 sampled_group_peak_rss_kb=777280 max_process_vmhwm_kb=755932 elapsed_s=141.764
```

The emitted tactic sha256 `86bafd9c…` equals the committed
`research/axis-a/current-emission.csv` accepted digest. The tactic
kernel-closes with 0 subgoals; `capture_emitted_core.sh` exits 20 by its
Residual convention because it does not run an adjudicator
(`verified_close=false`). This row is `official_accepted` since T11.139.14;
its official evaluator receipt is not re-run here (decision 0043).

### 3.3 `x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT` (unsupported in coverage)

Intermediate attempt (default `X86_MK_EXEC_RULE`, no-newline query;
`p256_alt_default_ctor_attempt.out`): `TacticFailed` with
`X86_CONV: can't find \`bytes_loaded .. .. bignum_tomont_p256_alt_tmc\``
(problem `ecfc6894…`, rc=21, 79.684 s, peak 792,944 KB). This is the
documented structural constructor signature, not a mathematical failure.

Established run (`p256_alt_gate.out`, emitted tactic 821,745 B sha256
`e5407bc8…`, `p256_alt_emitted.console`, context manifests; 16G cap,
preflight allow):

```text
tools/cap.sh --timeout 900 16G -- \
  research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh \
  --task x86.bignum_tomont_p256_alt.BIGNUM_TOMONT_P256_ALT_CORRECT --arch x86 \
  --object .bench/s2n-bignum/x86/p256/bignum_tomont_p256_alt.o \
  --query $PWD/.bench/t11_139_seven/q_x86_bignum_tomont_p256_alt_BIGNUM_TOMONT_P256_ALT_CORRECT_nl.txt \
  --emit-bin target/release/emit_x86 \
  --workdir $PWD/.bench/t11_139_seven/p256_alt_core --cap 16G --timeout 600
CAPTURE_PROBLEM_ID=497694a541457f06afde4d2d1ff4a0f35d45fc8cfa63ab1c6ce0c4bc3a4b027f
CAPTURE_ATTEMPT_ID=4a1b08f1b13e98a5dcc615c93a0522c0fd4afe2ae7f007632e7da9be1e823593
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2606947 rc=0 sampled_group_peak_rss_kb=428228 max_process_vmhwm_kb=428228 elapsed_s=71.889
CAPTURE_OUTCOME={"outcome":"Residual","problem":"497694a541457f06afde4d2d1ff4a0f35d45fc8cfa63ab1c6ce0c4bc3a4b027f","attempt":"4a1b08f1b13e98a5dcc615c93a0522c0fd4afe2ae7f007632e7da9be1e823593","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2605173 rc=20 sampled_group_peak_rss_kb=797600 max_process_vmhwm_kb=774324 elapsed_s=94.467
```

The problem identity matches the prior T11.138 gate (`497694a5…`) and the
tactic sha256 matches the prior gate (`e5407bc8…`). **Outcome: `===CLOSED===`
with `EMITTED_SUBGOALS=0`.** The row is `unsupported` in the committed
coverage ledger (it was not among the T11.139.14 admitted rows); no
`CheckedVerdict`, admission or coverage change is claimed.

### 3.4 `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT` (official_accepted)

Established run (`p256_gate.out`, emitted tactic 821,641 B sha256
`194389dd…`, `p256_emitted.console`, context manifests; 16G cap, preflight
allow):

```text
tools/cap.sh --timeout 900 16G -- \
  research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh \
  --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch x86 \
  --object .bench/s2n-bignum/x86/p256/bignum_tomont_p256.o \
  --query $PWD/.bench/t11_139_seven/q_x86_bignum_tomont_p256_BIGNUM_TOMONT_P256_CORRECT_nl.txt \
  --emit-bin target/release/emit_x86 \
  --workdir $PWD/.bench/t11_139_seven/p256_core --cap 16G --timeout 600
emitted tactic: ... bytes=821641 sha256=194389dd8607d8e07c1a18e8a45754b55ec31c51ee6befa699804bd3671c00cb
CAPTURE_PROBLEM_ID=0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891
CAPTURE_ATTEMPT_ID=de56df6ff42b8a00ac0a07b11e29b1728dbf965624f346baf70f65d16e6bd374
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=2624117 rc=0 sampled_group_peak_rss_kb=421948 max_process_vmhwm_kb=421948 elapsed_s=67.430
CAPTURE_OUTCOME={"outcome":"Residual","problem":"0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891","attempt":"de56df6ff42b8a00ac0a07b11e29b1728dbf965624f346baf70f65d16e6bd374","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2622326 rc=20 sampled_group_peak_rss_kb=824948 max_process_vmhwm_kb=775680 elapsed_s=90.392
```

Problem identity `0624b4a7…` and tactic sha256 `194389dd…` match the prior
T11.138 gate and the accepted `current-emission.csv` row. **Outcome:
`===CLOSED===`, `EMITTED_SUBGOALS=0`.** Row is `official_accepted`; the
official evaluator is not re-run.

### 3.5 `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT` (private)

Emission (`privates_emit.out`; 4G cap, preflight allow): 853,939 bytes, sha256
`04b1a911c2804da783f7f87db3ff2604c92c9998edac17cfb77b168f2c4ee5de`:

```text
tools/cap.sh --timeout 120 4G -- target/release/emit \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --op tomont --mode answer \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --theorem P_TOMONT_REAL_P384_CORRECT \
  --dev-object-root research/dev-corpus/tomont-real \
  --out $PWD/.bench/t11_139_seven/dev_real_p384.answer
```

Capture (`dev_real_p384_gate.out`, `dev_real_p384_manifest.txt`,
`dev_real_p384_attempt-ledger.json`; inner timeout 600 s, 16G cap; outer
timeout 900 s, 16G cap, preflight allow):

```text
tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh \
  --task arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT --arch arm \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt \
  --library-dir .bench/xcii34/gen \
  --answer $PWD/.bench/t11_139_seven/dev_real_p384.answer \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p384.o \
  --mc-name bignum_tomont_real_p384_mc --exec-name P_TOMONT_REAL_P384_EXEC \
  --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --cap 16G --timeout 600 --workdir $PWD/.bench/t11_139_seven/dev_real_p384_capture
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338
===CLOSED===
cap.sh: group=2631041 rc=0 sampled_group_peak_rss_kb=334632 max_process_vmhwm_kb=334632 elapsed_s=43.581
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0 attempts=1 manual_switch=0 hand_choice_count=0
CheckedVerdict theorem=P_TOMONT_REAL_P384_CORRECT conclusion_sha256=0a8ded2b3f39d04e29ee2557f3bee2b2dbc13eac3b9064f9cc63e9397d9af210 answer_sha256=04b1a911c2804da783f7f87db3ff2604c92c9998edac17cfb77b168f2c4ee5de object_sha256=b38a922c929886ce3467eb0bb5d8624c8306ce8ca7810b90469b06ff5047e338 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2629152 rc=0 sampled_group_peak_rss_kb=875400 max_process_vmhwm_kb=790412 elapsed_s=67.079
```

**Outcome: `CheckedVerdict`, `hyp=0`, `frees=0`, `mask=[1,2,3]`.**

### 3.6 `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT` (private)

Emission (`privates_emit.out`; 4G cap): 821,965 bytes, sha256
`8260fc0bc7ed134d4484e5bcfac211745f65ee37c52c8775b6281c428e140910`:

```text
tools/cap.sh --timeout 120 4G -- target/release/emit_x86 \
  --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --op tomont --mode answer \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o \
  --theorem P_TOMONT_REAL_X86_P384_CORRECT \
  --dev-object-root research/dev-corpus/tomont-real \
  --out $PWD/.bench/t11_139_seven/x86_p384.answer
```

Capture (`x86_p384_gate.out`, `x86_p384_manifest.txt`,
`x86_p384_manifest.attempt1.txt`, `x86_p384_manifest.attempt2.txt`,
`x86_p384_attempt-ledger.json`; inner timeout 600 s per attempt, 16G cap;
outer timeout 900 s, 16G cap, preflight allow):

```text
tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh \
  --task x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT --arch x86 \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt \
  --library-dir .bench/xcii34/gen \
  --answer $PWD/.bench/t11_139_seven/x86_p384.answer \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o \
  --mc-name bignum_tomont_real_x86_p384_mc --exec-name P_TOMONT_REAL_X86_P384_EXEC \
  --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --cap 16G --timeout 600 --workdir $PWD/.bench/t11_139_seven/x86_p384_capture
cap.sh: group=2647588 rc=0 sampled_group_peak_rss_kb=309252 max_process_vmhwm_kb=309252 elapsed_s=56.598
sealed: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE
===VERDICT=== status=checked theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93
===CLOSED===
cap.sh: group=2653429 rc=0 sampled_group_peak_rss_kb=620792 max_process_vmhwm_kb=620792 elapsed_s=136.171
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1 attempts=2 manual_switch=0 hand_choice_count=0
CheckedVerdict theorem=P_TOMONT_REAL_X86_P384_CORRECT conclusion_sha256=bef834eb4add1d336be1174ae2a1a021782ecb634a802e52311bc6f3122b3bac answer_sha256=8260fc0bc7ed134d4484e5bcfac211745f65ee37c52c8775b6281c428e140910 object_sha256=5e6701920150a407e3cff845523dc16fbf8a634d2d3b2e1a79d2b0d6b1fabd93 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2645742 rc=0 sampled_group_peak_rss_kb=881444 max_process_vmhwm_kb=857772 elapsed_s=239.022
```

The automatic retry (`switch_kind=automatic_retry`, `manual_switch=0`,
`hand_choice_count=0`) was required. **Outcome: `CheckedVerdict`, `hyp=0`,
`frees=0`, `mask=[1,2,3]`.**

### 3.7 `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT` (private)

Emission (`privates_emit.out`; 4G cap): 853,708 bytes, sha256
`be7fee89fe0e4801b4be245d953dffaf460238541dd47f63e4dbfbd492e4e626`:

```text
tools/cap.sh --timeout 120 4G -- target/release/emit \
  --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --op tomont --mode answer \
  --query research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o \
  --theorem P_TOMONT_REAL_P521_CORRECT \
  --dev-object-root research/dev-corpus/tomont-real \
  --out $PWD/.bench/t11_139_seven/p521.answer
```

Capture (`p521_gate.out`, `p521_manifest.txt`, `p521_attempt-ledger.json`;
inner timeout 600 s, 16G cap; outer timeout 900 s, 16G cap, preflight allow):

```text
tools/cap.sh --timeout 900 16G -- tools/sealed_capture.sh \
  --task arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT --arch arm \
  --statement research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt \
  --library-dir .bench/xcii34/gen \
  --answer $PWD/.bench/t11_139_seven/p521.answer \
  --object research/dev-corpus/tomont-real/bignum_tomont_real_p521.o \
  --mc-name bignum_tomont_real_p521_mc --exec-name P_TOMONT_REAL_P521_EXEC \
  --sealed-manifest research/dev-corpus/tomont-real/sealed-manifest.json \
  --cap 16G --timeout 600 --workdir $PWD/.bench/t11_139_seven/p521_capture
===VERDICT=== status=checked theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10
===CLOSED===
cap.sh: group=2636046 rc=0 sampled_group_peak_rss_kb=565544 max_process_vmhwm_kb=565544 elapsed_s=136.616
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0 attempts=1 manual_switch=0 hand_choice_count=0
CheckedVerdict theorem=P_TOMONT_REAL_P521_CORRECT conclusion_sha256=98ca83d52d400aec33297f38d79f3339ec54054727cde756df6184a73305a837 answer_sha256=be7fee89fe0e4801b4be245d953dffaf460238541dd47f63e4dbfbd492e4e626 object_sha256=cccee769a29654dd10e789d51e2cc2bf4292fb7017ff4fe0834576fcfe95ca10 hyp=0 frees=0 mask=[1, 2, 3] source=arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
cap.sh: group=2634186 rc=0 sampled_group_peak_rss_kb=889944 max_process_vmhwm_kb=866348 elapsed_s=159.933
```

**Outcome: `CheckedVerdict`, `hyp=0`, `frees=0`, `mask=[1,2,3]`.**

### 3.8 Summary of the seven constructions

| Routine | Outcome | Inner cap line (peak KB / s) | Outer cap line (peak KB / s) |
|---|---|---|---|
| `arm.bignum_tomont_p384` | `CheckedVerdict`, `hyp=0`, `frees=0`, `mask=[1,2,3]` | 569,660 / 2026.612 | 814,560 / 2050.352 |
| `x86.bignum_tomont_p384_alt` | `===CLOSED===`, `EMITTED_SUBGOALS=0` | 653,388 / 118.910 | 777,280 / 141.764 |
| `x86.bignum_tomont_p256_alt` | `===CLOSED===`, `EMITTED_SUBGOALS=0` | 428,228 / 71.889 | 797,600 / 94.467 |
| `x86.bignum_tomont_p256` | `===CLOSED===`, `EMITTED_SUBGOALS=0` | 421,948 / 67.430 | 824,948 / 90.392 |
| `dev_real_p384` | `CheckedVerdict`, `hyp=0`, `frees=0`, `mask=[1,2,3]` | 334,632 / 43.581 | 875,400 / 67.079 |
| `x86.bignum_tomont_real_x86_p384` | `CheckedVerdict` (auto CORE retry), `hyp=0`, `frees=0`, `mask=[1,2,3]` | 620,792 / 136.171 | 881,444 / 239.022 |
| `arm.bignum_tomont_real_p521` | `CheckedVerdict`, `hyp=0`, `frees=0`, `mask=[1,2,3]` | 565,544 / 136.616 | 889,944 / 159.933 |

For the three x86 emitted-tactic rows the inner kernel exit is rc=0; the outer
`capture_emitted_core.sh` exit is rc=20 (Residual convention) because no
adjudicator is run in that flow. For the CheckedVerdict rows both kernel and
adjudicator exits are 0.

## 4. Accepted-row emission gate (283 current rows; 279 historical frozen rows)

The committed T11.139.23 gate script (`research/receipts/t11_139_cmul_closure_correction_measurements/gate.sh`)
was copied to `gate.sh` in this measurement directory with only the scratch
path changed from `.bench/t11_139_cmul_fix` to `.bench/t11_139_seven_gate`;
the original script was not modified. It replays the recorded
`research/axis-a/current-emission.csv` commands with `--out` redirected to
scratch (object/query/spent arguments preserved), one process per row, under
one outer `tools/cap.sh --timeout 1800 16G`. `free -g` before: available 74
GiB. Verbatim output (`gate_279.out`; per-row table `gate_279.tsv`, 283 data
rows):

```text
tools/cap.sh --timeout 1800 16G -- bash research/receipts/t11_139_seven_construction_verification_measurements/gate.sh
cap.sh: preflight memory available_gb=74 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
TOTAL=283 RC0=283 EMITTED=283 MATCHES_CURRENT=194 MATCHES_FROZEN=279 DIFFS=89 FAILED=0
FROZEN_ACCEPTED_ROWS=279
cap.sh: group=2663739 rc=0 sampled_group_peak_rss_kb=197560 max_process_vmhwm_kb=187200 elapsed_s=72.545
```

Derived reading (`gate_identity_analysis.txt`):

- **279/279 historical frozen accepted rows** re-emitted with rc=0 and are
  byte-identical to
  `research/receipts/t11_138_regression_corpus_and_profile_measurements/results_frozen_898.tsv`
  (`matches_frozen=yes` for all 279; frozen mismatches 0).
- The **four newer admitted rows** present in `current-emission.csv` (not in
  the frozen 898 table) re-emitted rc=0 and match their current-emission
  digests 4/4:
  `arm.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT` (3,896 B,
  `297b8d16…`), `x86.bignum_montsqr_p256_alt.BIGNUM_AMONTSQR_P256_ALT_CORRECT`
  (3,936 B, `aac1507c…`), `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`
  (821,641 B, `194389dd…`), and
  `x86.bignum_tomont_p384_alt.BIGNUM_TOMONT_P384_ALT_CORRECT` (822,139 B,
  `86bafd9c…`).
- The script's `MATCHES_CURRENT=194` / `DIFFS=89` is the documented T11.139.23
  state: the 89 names with `matches_current=no` are exactly the 89 names with
  `identity_match=no` in `results_frozen_898.tsv` (set symmetric difference
  0). These are historical current-emission identity mismatches, not failed
  rows; `FAILED=0`, `RC0=283`, `EMITTED=283`.
- Gate scope: emission `rc=0` and byte identity only; no fresh 112-row HOL
  kernel replay was run in this session. The matched historical answer bytes
  are the bytes kernel-checked in the prior T11.138 receipt, and the kernel
  was unchanged; the four newer rows' bytes are their admitted/current-emission
  bytes.

## 5. Regression / ablation status

`arm.bignum_tomont_p384` returned a `CheckedVerdict` on the exact candidate
engine with the default frozen inference configuration (no environment
override), and every other routine and the gate passed. **No regression was
observed, so no controlled ablation was required and none was run.** No
engine, bridge source, split limit or frozen setting was changed; no refreeze
was performed.

## 6. Validated exact-engine candidate for freezing

All seven constructions and the accepted-row emission gate pass on the same
exact engine identified in §2:

```text
research/sealed/frozen.json sha256 ce512129f449f52704c85532c4ab78687ce84b60a7e7968e10130693e706bfe1
  schema sealed-engine-freeze/v2; native v2 --verify ok; fresh freeze BYTE_IDENTICAL
target/release/emit      sha256 d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f
target/release/emit_x86  sha256 2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163
tools/bridge_fwd_mont.ml sha256 57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2
tools/bridge_cmul.ml     sha256 083e0babb00be5fe1e9feb7015ec1c3db63989dfb474d69c36db2f5efd07dcca
construction closure (19 files) aggregate b2e7da411812a4a55f0eaae91f6ceacbfed414841769edf6de3b6bfb07761e54
```

This is reported as the validated exact-engine candidate for freezing; the
orchestrator decides any refreeze or publication, and no freeze change was
made here.

## 7. Honest limits

- **Emission gate is byte identity, not a fresh kernel replay.** The 279
  historical rows and four newer rows were re-emitted, not re-kernel-checked
  in this session; the kernel and answer bytes are unchanged from the prior
  kernel-validated receipts.
- **`x86.bignum_tomont_p256_alt` is not admitted.** Its tactic kernel-closes
  with 0 subgoals, but the committed coverage ledger lists it `unsupported`;
  no `CheckedVerdict` or admission is claimed for it. The brief's parenthetical
  "admitted" for this row does not match the committed ledger.
- **Adjudicator identity.** `target/debug/adjudicate` used here is
  `1c58b4fe…`, not the `8e9059a3…` in the older T11.138 receipt, because the
  debug binary was rebuilt after T11.139.14. The adjudicator is not an entry
  of `frozen.json` `engine_binaries`; each manifest records the actual digest.
- **Freeze tool version.** `target/release/freeze_sealed_engine` is a stale
  pre-v2 build; the v2 verification and deterministic re-freeze used
  `target/debug/freeze_sealed_engine` (`2fb3c85c…`, built for T11.139.25).
- **Query trailing newline.** The x86 gate queries used the prior gate's
  trailing-newline files to reproduce prior problem identities; the admitted
  observation statements differ only by that trailing newline and parse to the
  same goal (canonical conclusion digests unchanged).
- **Timing and memory are condition-scoped.** Elapsed times and sampled peaks
  reflect this host under sequential capped runs; they are not comparable
  across different revisions or concurrent loads.
- **Sandbox wrapper.** The delegated-agent launch wrapper was not used around
  these commands; they ran natively with no interpreter invocation.
- **Egress** remains unverified; no network was used.

## 8. Checks

The checks below are recorded verbatim in the measurement directory
(`checks.out`, `todo_checks.out`, `blob_sizes.txt`).

```text
=== todo_index ===
todo_index: wrote research/todo-index.json (2169450 B) and research/todo-index.md (1301705 B); total=3679 open=2073 done=1606 active=118 open_backlog=1955 archive=1606
=== todo_index --check ===
todo_index: OK
=== todo_lint ===
todo_lint: OK TODO.md=99116 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
=== receipt_lint ===
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The receipt-lint output also lists the 49 historical corrected receipts;
the summary line above is verbatim. Every file in the measurement directory
is below 8 MiB: the largest is `x86_p384_gate.out` at 1,600,631 bytes and
`find <dir> -type f -size +8388608c` is empty.

## 9. Files added

- `research/receipts/t11_139_seven_construction_verification.md` — this receipt.
- `research/receipts/t11_139_seven_construction_verification_measurements/` —
  engine identity before/after, freeze v2 verify and deterministic refreeze,
  artifact verify, per-routine emit/capture outputs, manifests,
  attempt-ledgers, emitted tactics/consoles, gate script/output/TSV, identity
  analysis, free-memory snapshots, resources/status, and check outputs. Every
  file is below 8 MiB.
- `TODO.md` — T11.139.27 progress note.
- `CHANGELOG.md` — short T11.139.27 entry.
- `research/todo-index.{md,json}` — regenerated via `target/debug/todo_index`.

No engine, bridge, kernel, admission, coverage, ledger, sealed, frozen or
protected file was changed; this subagent did not commit or push.
