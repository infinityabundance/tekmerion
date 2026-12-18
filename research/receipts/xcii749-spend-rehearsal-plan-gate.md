# XCII.749 — T11.118.4 spend-driver rehearsal, jail `--plan-only`, and plan-only routing gate

T11.118.4 (P0). This receipt records the exact reserve3 jail/spend entry path,
the rehearsal of the same driver on all three private `tomont-real` witnesses,
the missing jail route-support sources and generic `--plan-only` driver mode,
the plan-only routing gate on the target's public query, the pre-spend gate
enforced in `apply_spend.py`, the failure-aborts-spend tests, and the checks.

**Result in one line:** the same `tools/sealed_jail.sh` emitter driver ran on all
three private `tomont-real` witnesses with only task/arch/object/query/answer
changed, each returned rc=0 on `ROUTE_SELECTION basis=conclusion class=forward-mont`
and reproduced the XCII.727 answer digests; the public reserve3 query in
`--plan-only` returned rc=0 `class=forward-mont` with no answer written; the new
`tools/sealed_spend_gate.py` maps `tomont` to `forward-mont` and `cmul` to
`const-mul-mod`, refuses on any error/route mismatch/written answer, and
`research/sealed/reserve3/apply_spend.py` now runs that gate before any active/
spent write. No reserve spend, no coverage claim, no `src/**` change and no
refreeze.

- Repository: `/mnt/1tb_kingston/Tekmerion`
- Branch: `staging`
- Task: T11.118.4 (P0)
- Related: `research/receipts/xcii748-tomont-routing-plan-only-refreeze.md`
  (generic `tomont` routing + plan-only emitter), `research/receipts/xcii728-reserve3-cold-spend.md`
  (attempt 1 refusal being repaired), `research/receipts/xcii727-sealed-clean-tomont-reclose.md`
  (prior witness answers), `TODO.md` T11.118.4, decision 0010 (`16G` heavy cap)

Repository state line generated with `sh tools/receipt_state.sh` before this
receipt was added:

```text
base=80154394f4e773b310dc792087b065a005b42193 branch=staging remote=8a767064163aea57ceb29a177b84555cb74fcba0 worktree=dirty
```

## 1. Exact spend/jail entry path

Reserve3/attempt1's preregistration (`research/sealed/reserve3/preregistration.json`,
`exact_commands.emission`) invoked:

```sh
tools/cap.sh --timeout 900 16G -- tools/sealed_jail.sh \
    arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arm \
    .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
    research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
    .bench/t1111715/emission/answer.txt .bench/t1111715/emission
```

with `TEKMERION_JAIL_SEALED_MANIFEST` and `TEKMERION_JAIL_FREEZE_ATTESTATION`
set to the anchored reserve3 guard/attestation. The driver is generic
(`<task> <arch> <object> <statement> <out> <workdir>`), and runs the frozen
release emitter (`target/release/emit` / `emit_x86`) inside the bubblewrap jail.
It lacked a non-writing/rehearsal mode, and its stub omitted two route-support
sources required by the post-T11.118.3 routes.

## 2. Driver fixes (`tools/sealed_jail.sh`)

- `build_stub` now stages `tools/bridge_fwd_mont.ml` and `tools/bridge_cmul.ml`
  in addition to the existing non-proof `ANSWER_SOURCES`/route-support files.
  Without `bridge_fwd_mont.ml` the witness run failed after route selection with
  `No such file or directory (os error 2)` (rc=1).
- Emitter mode accepts an optional leading `--plan-only`, passing `--plan-only`
  through the exact same stub/builder/staging/jail argv to the frozen emitter.
  It writes no answer and mutates no reserve state. All existing 6-argument
  spend invocations are unchanged.

`tools/sealed_jail.sh` sha256 `3102d1d4fea2b170adc5c8d145766689f547431dab4db5b5f1dfd7199a3c8d0c`
(13,454 B). Frozen release emitters remain `target/release/emit`
`3c644e6b5f40afc3dfd06f9e0d722de81569f5a013f32dc52a09d3088292e6d9` and
`target/release/emit_x86`
`ab32d706686c5b8bdc25f706f6a4deb4c53e8de71a19ada3eb8394f7d904b5c1`, matching
`research/sealed/frozen.json` sha256
`38d6a0087251e865fb71dedda4eba52dc6b776f82f4dbafc88d4c75b452ca4e6`.

## 3. Rehearsal on the three private `tomont-real` witnesses

Resource record before the capped rehearsal (available memory 12 GiB, so the
3× cap preflight permits a 4 GiB cap; justified smaller than the 16G default
because available RAM was below 48G; no cap fired):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125         112           8           0           5          12
Swap:            125         123           1
$ df -h /mnt/1tb_kingston | tail -1
/dev/nvme1n1p1  1.3T  1.2T  100G  93% /mnt/1tb_kingston
```

One heavy process at a time; same driver command, changing only the task id /
arch / object / query / answer path. The reserve3 anchored sealed-eval
attestation pins the pre-T11.118.3 emitter digests and its manifest lists only
the public reserve id, so the rehearsal runs the same frozen release emitters
and same jail in the driver's develop-mode invocation (no sealed env), with the
private witness ids and the active reserve untouched.

### Witness `arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT`

```sh
tools/cap.sh --timeout 120 4G -- tools/sealed_jail.sh arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT arm research/dev-corpus/tomont-real/bignum_tomont_real_p384.o research/dev-corpus/tomont-real/query_bignum_tomont_real_p384.txt .bench/t1111184/rehearsal_w1/answer.txt .bench/t1111184/rehearsal_w1
```

Actual output (verbatim; rc=0):

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=6 last=224
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=80 total=346
wrote /mnt/1tb_kingston/Tekmerion/.bench/t1111184/rehearsal_w1/answer.txt mode=answer task=arm.bignum_tomont_real_p384.P_TOMONT_REAL_P384_CORRECT accumulate=[19, 20, 23, 24, 26, 27, 28, 29, 30, 31, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 110, 111, 112, 113, 115, 116, 119, 120, 122, 123, 124, 125, 126, 127, 130, 131, 132, 133, 134, 135, 136, 137, 138, 139, 140, 141, 142, 143, 146, 147, 148, 149, 150, 151, 152, 153, 154, 155, 158, 159, 160, 161, 162, 163, 164, 165, 166, 167, 194, 195, 196, 197, 198, 199, 206, 207, 208, 209, 210, 211] bytes=428113
cap.sh: group=2743113 rc=0 sampled_group_peak_rss_kb=8732 max_process_vmhwm_kb=6296 elapsed_s=0.060
```

Answer: `.bench/t1111184/rehearsal_w1/answer.txt` sha256 `9c759dfca8826f02d94198804576dc34ff0465bfb63cf0ca9aea2dbdc1977824` (428113 B); this matches the XCII.727 sealed-clean answer digest for this witness.

### Witness `arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT`

```sh
tools/cap.sh --timeout 120 4G -- tools/sealed_jail.sh arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT arm research/dev-corpus/tomont-real/bignum_tomont_real_p521.o research/dev-corpus/tomont-real/query_bignum_tomont_real_p521.txt .bench/t1111184/rehearsal_w2/answer.txt .bench/t1111184/rehearsal_w2
```

Actual output (verbatim; rc=0):

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=9 last=167
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=80 total=346
wrote /mnt/1tb_kingston/Tekmerion/.bench/t1111184/rehearsal_w2/answer.txt mode=answer task=arm.bignum_tomont_real_p521.P_TOMONT_REAL_P521_CORRECT accumulate=[18, 19, 22, 23, 25, 26, 29, 30, 31, 32, 33, 34, 37, 38, 39, 40, 41, 42, 45, 46, 47, 48, 49, 50, 53, 54, 55, 56, 57, 58, 61, 62, 63, 64, 65, 66, 69, 70, 71, 72, 73, 74, 77, 78, 79, 80, 81, 82, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 109, 114, 119, 124, 129, 134, 139, 144, 149] bytes=427882
cap.sh: group=2743231 rc=0 sampled_group_peak_rss_kb=6304 max_process_vmhwm_kb=6308 elapsed_s=0.082
```

Answer: `.bench/t1111184/rehearsal_w2/answer.txt` sha256 `5c418e83b680d87a8e73e2bbb512d8d250b4679f270472f3de4145ef14c815e2` (427882 B); this matches the XCII.727 sealed-clean answer digest for this witness.

### Witness `x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT`

```sh
tools/cap.sh --timeout 120 4G -- tools/sealed_jail.sh x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT x86 research/dev-corpus/tomont-real/bignum_tomont_real_x86_p384.o research/dev-corpus/tomont-real/query_bignum_tomont_real_x86_p384.txt .bench/t1111184/rehearsal_w3/answer.txt .bench/t1111184/rehearsal_w3
```

Actual output (verbatim; rc=0):

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=6 last=340
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=80 total=346
wrote /mnt/1tb_kingston/Tekmerion/.bench/t1111184/rehearsal_w3/answer.txt mode=answer task=x86.bignum_tomont_real_x86_p384.P_TOMONT_REAL_X86_P384_CORRECT entry=10 last=340 neg=false accumulate=[14, 16, 17, 21, 22, 24, 26, 27, 29, 31, 32, 36, 37, 38, 39, 40, 41, 43, 45, 46, 48, 50, 51, 55, 56, 57, 58, 59, 60, 62, 64, 65, 67, 69, 70, 74, 75, 76, 77, 78, 79, 81, 83, 84, 86, 88, 89, 93, 94, 95, 96, 97, 98, 100, 102, 103, 105, 107, 108, 112, 113, 114, 115, 116, 117, 119, 121, 122, 125, 126, 127, 128, 136, 138, 139, 141, 143, 144, 145, 150, 151, 153, 155, 156, 158, 160, 161, 163, 165, 166, 167, 172, 173, 174, 175, 176, 177, 179, 181, 182, 184, 186, 187, 189, 191, 192, 193, 198, 199, 200, 201, 202, 203, 205, 207, 208, 210, 212, 213, 214, 219, 220, 221, 222, 224, 226, 227, 228, 233, 234, 239, 242, 245, 248, 251, 254, 256, 261, 263, 264, 265, 275, 277, 278, 279, 289, 291, 292, 293, 303, 305, 306, 307, 317, 319, 320, 321, 331, 333, 334, 335] bytes=396139
cap.sh: group=2743346 rc=0 sampled_group_peak_rss_kb=6284 max_process_vmhwm_kb=6312 elapsed_s=0.053
```

Answer: `.bench/t1111184/rehearsal_w3/answer.txt` sha256 `9061691b5e8ea250f2a544403b005d7aa1a19854e7c2ac22040c1863fed4432e` (396139 B); this matches the XCII.727 sealed-clean answer digest for this witness.

## 4. Plan-only routing gate on the public query

New tool `tools/sealed_spend_gate.py` sha256
`b9460f25dcaea709ed541ae28e3a4e2895728b48c59dfa06befaadd98a612ee6`
(17,830 B). It:

- maps the preregistered operation to its route (`tomont` -> `forward-mont`,
  `cmul` -> `const-mul-mod`); an op without a preregistered route refuses;
- verifies the arch emitter digest against `research/sealed/frozen.json` before
  running (a mismatch refuses before any jail process starts);
- runs `tools/sealed_jail.sh --plan-only <task> <arch> <object> <query> <out> <workdir>`
  in a fresh temporary workdir (no sealed env unless explicitly supplied; the
  jail hides the repository tree, and the target remains in the active reserve);
- requires rc=0, exactly one `ROUTE_SELECTION basis=conclusion class=<expected>`,
  a matching `PLAN_ONLY arch=<arch> task=<task> op=<op> out=unwritten`, no answer
  at the `--out` path, and an empty workdir; any violation refuses.

Direct plan-only on the reserve3 public query (frozen driver path; rc=0 ):

```sh
tools/cap.sh --timeout 120 4G -- tools/sealed_jail.sh --plan-only \
    arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arm \
    .bench/s2n-bignum/arm/p384/bignum_tomont_p384.o \
    research/sealed/reserve3/queries/arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT.txt \
    .bench/t1111184/plan_gate_direct/answer.txt .bench/t1111184/plan_gate_direct
```

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont limbs=6 last=201
PLAN_ONLY arch=arm task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT op=tomont out=unwritten
cap.sh: group=2743492 rc=0 sampled_group_peak_rss_kb=6308 max_process_vmhwm_kb=6308 elapsed_s=0.065
answer_not_written
```

Gate CLI on the same preregistration (rc=0 ):

```sh
tools/cap.sh --timeout 120 4G -- python3 tools/sealed_spend_gate.py \
    --preregistration research/sealed/reserve3/preregistration.json
```

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
  ROUTE_SELECTION basis=conclusion class=forward-mont
  ROUTE_REASON reason=forward-mont limbs=6 last=201
  PLAN_ONLY arch=arm task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT op=tomont out=unwritten
PLAN_GATE OK task=arm.bignum_tomont_p384.BIGNUM_TOMONT_P384_CORRECT arch=arm op=tomont expected_route=forward-mont observed_route=forward-mont rc=0 answer_written=no workdir_entries=0
PLAN_GATE_ALL_OK count=1
cap.sh: group=2743609 rc=0 sampled_group_peak_rss_kb=24300 max_process_vmhwm_kb=27188 elapsed_s=0.103
```

### `cmul` route mapping and current frozen-engine finding

The gate expects `const-mul-mod` for `cmul`. Running it on the public
`x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT` query through the same driver
currently returns rc=1 because the frozen emitter
defers the missing `cmul` task token and cannot derive an x86 family from the
object; the gate refuses and therefore aborts any spend (target stays active):

```sh
tools/cap.sh --timeout 120 4G -- python3 tools/sealed_spend_gate.py \
    --task x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT --arch x86 --op cmul \
    --object .bench/s2n-bignum/x86/p384/bignum_cmul_p384.o \
    --query .bench/t1111184/cmul_public_query.txt
```

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
  ROUTE_REASON reason=deferred-op task=x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT
  stderr: cannot derive an x86 family from object /repo/.bench/s2n-bignum/x86/p384/bignum_cmul_p384.o (op="")
PLAN_GATE REFUSED task=x86.bignum_cmul_p384.BIGNUM_CMUL_P384_CORRECT arch=x86 op=cmul reason=jail-rc=1
PLAN_GATE REFUSED count=1 reason=jail-rc=1
cap.sh: group=2743724 rc=1 sampled_group_peak_rss_kb=24840 max_process_vmhwm_kb=27096 elapsed_s=0.077
```

This is reported honestly as a fail-closed refusal, not a pass. No `src/**`
change or refreeze was made for it in this task.

## 5. Spend abort enforcement and tests

`research/sealed/reserve3/apply_spend.py` sha256
`6cfbe42b9d9992642736dae5cf00cca0504f1623c5c975ff294861ba4a0fcd65`
(11,215 B) now calls `sealed_spend_gate.require_preregistration_gate` before any
reserve/spent write (including the pre-spend snapshot); a refusal propagates and
leaves the active reserve and spent ledger byte-unchanged. Added `--check-only`
which validates the archive/preregistration and runs the gate without writing.

New tests `tests/test_sealed_spend_gate.py` sha256
`64b3d8d0ef02b5d70d7e2a9f58fac37f263ea29e756e8c04782df4273b8f4d7e`
(15,218 B), 7 tests, rc=0:

```text
test_cmul_expects_const_mul_mod_and_wrong_route_refuses (tests.test_sealed_spend_gate.SealedSpendGateTests.test_cmul_expects_const_mul_mod_and_wrong_route_refuses) ... ok
test_jail_script_exposes_plan_only_and_route_support_sources (tests.test_sealed_spend_gate.SealedSpendGateTests.test_jail_script_exposes_plan_only_and_route_support_sources) ... ok
test_plan_only_success_uses_frozen_jail_and_writes_no_answer (tests.test_sealed_spend_gate.SealedSpendGateTests.test_plan_only_success_uses_frozen_jail_and_writes_no_answer) ... ok
test_real_public_tomont_plan_only_gate_if_release_emitter_present (tests.test_sealed_spend_gate.SealedSpendGateTests.test_real_public_tomont_plan_only_gate_if_release_emitter_present) ... ok
test_refusal_aborts_spend_and_leaves_target_in_active_reserve (tests.test_sealed_spend_gate.SealedSpendGateTests.test_refusal_aborts_spend_and_leaves_target_in_active_reserve) ... ok
test_refusal_on_nonzero_or_written_answer_or_summary_mismatch (tests.test_sealed_spend_gate.SealedSpendGateTests.test_refusal_on_nonzero_or_written_answer_or_summary_mismatch) ... ok
test_unknown_op_and_frozen_emitter_mismatch_refuse_before_running (tests.test_sealed_spend_gate.SealedSpendGateTests.test_unknown_op_and_frozen_emitter_mismatch_refuse_before_running) ... ok

----------------------------------------------------------------------
Ran 7 tests in 0.058s

OK
```

They prove: frozen-jail plan-only success writes no answer/leaves workdir empty;
`cmul` expects `const-mul-mod` and wrong routes refuse; nonzero rc, answer write,
and plan-summary mismatch refuse; unknown op and frozen-emitter mismatch refuse
before launching; a refusal injected into `apply_spend.apply_spend` leaves the
target in the 33-task active reserve, absent from spent, and no snapshot; and
`--check-only` with approval writes nothing while approval still performs the
existing 33->32 spend transition on the temporary fixture.

## 6. Checks

- Full Python suite: `tools/cap.sh --timeout 600 4G -- python3 -m unittest discover -s tests -p 'test_*.py'`
  -> `Ran 441 tests in 72.922s`, `OK (skipped=1)`, rc=0.
- `research/axis-a/proof-consultations.jsonl` remains 0 lines; no file under
  `.bench/s2n-bignum/*/proofs`, `.bench/ml_files` or `.bench/toplevel-thms/*.ml`
  was read, listed, or hashed by this task.

### `tools/receipt_lint.py` (rc=0)

```text
receipt_lint: 12 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
  corrected xcii572-x86-p384.md
  corrected xcii576-p384-witness.md
  corrected xcii582-dev-recurrence.md
  corrected xcii583-benchmark-folds.md
  corrected xcii589-montmul-core.md
receipt_lint: 0 offender(s), 12 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

### Dashboard refresh/check

```sh
tools/cap.sh --timeout 300 4G -- python3 tools/research_dashboard.py
tools/cap.sh --timeout 300 4G -- python3 tools/research_dashboard.py --check
```

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
research_dashboard: wrote research/DASHBOARD.md (39490 bytes), research/dashboard.json (64998 bytes), updated research/CLAIMS.md metrics block; accepted=279/898 unsupported=619
cap.sh: group=2748259 rc=0 sampled_group_peak_rss_kb=24920 max_process_vmhwm_kb=27248 elapsed_s=0.265
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
research_dashboard: OK (accepted=279/898, unsupported=619; metrics match research/DASHBOARD.md, research/dashboard.json, research/CLAIMS.md)
cap.sh: group=2748306 rc=0 sampled_group_peak_rss_kb=25096 max_process_vmhwm_kb=27784 elapsed_s=0.266
```

rc refresh=0 check=0.  The refresh updated the derived
TODO open count in `research/DASHBOARD.md` and `research/dashboard.json`
(1973 -> 1972 open items) after T11.118.4 was marked done.

### Marginal-cost refresh/check

```sh
tools/cap.sh --timeout 300 4G -- python3 tools/marginal_cost.py
tools/cap.sh --timeout 300 4G -- python3 tools/marginal_cost.py --check
```

```text
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: wrote research/axis-a/marginal-cost.json bytes=490373
marginal_cost: wrote research/axis-a/marginal-cost.md bytes=48449
cap.sh: group=2748453 rc=0 sampled_group_peak_rss_kb=94324 max_process_vmhwm_kb=75088 elapsed_s=3.929
cap.sh: preflight memory available_gb=12 requested_cap_kb=4194304 required_available_kb=12582912 safety_factor=3 verdict=allow override=0
marginal_cost: accepted=279/898 windows=9 measured_receipts=60 measured_kernel_sessions=2737 measured_elapsed_s=105424.339 construction_linked_rows=5 unmeasured_rows=274 construction_records=7
marginal_cost: check=ok json=research/axis-a/marginal-cost.json md=research/axis-a/marginal-cost.md
cap.sh: group=2750303 rc=0 sampled_group_peak_rss_kb=94888 max_process_vmhwm_kb=75140 elapsed_s=3.925
```

rc refresh=0 check=0.  Both derived files remained
byte-identical to their prior committed contents.

### Blob-size check

Staged changed/new blobs (size, blob sha, path):

```text
2001302 8aa41f0b370ec1c94137ee2ad7bdbc4ea46f6774 TODO.md
64998 6a3cb350171b4f7172c64923ff4e289e3cc22fcc research/dashboard.json
39490 1dec65eaeb0e09142483c17ec42c898aa4f41068 research/DASHBOARD.md
18050 a9ea5d46ea428bf0d6a6440cbaaaa3fb958c9888 research/receipts/xcii749-spend-rehearsal-plan-gate.md
17830 963631c6e86974e71fb028eab033b884213bef8b tools/sealed_spend_gate.py
15218 a0ce7aa2d9b6e2205cec0afcd4a6e4aab9908c05 tests/test_sealed_spend_gate.py
13454 2fe0b81b7f8a150fffe8d10964ef8ef2a074cacc tools/sealed_jail.sh
11215 34e57bd5ecf57fb5041a4003a32fd9186e927e6d research/sealed/reserve3/apply_spend.py
max_blob_bytes 2001302
limit_bytes 8388608
all_under_limit True
```

All changed/new blobs are below 8,388,608 B (largest is the pre-existing
`TODO.md` at 2,001,302 B; the new receipt is 18,050 B before this check block).

## 7. Scope and honesty

No reserve target was spent, no coverage/admission claim was made, no active or
spent ledger was modified, and no `src/**` file changed, so no refreeze was
performed. The three witness runs used the same `tools/sealed_jail.sh` driver
and frozen release emitters, in develop mode inside the jail because the
anchored reserve3 sealed-eval attestation pins the pre-refreeze emit digests and
its manifest lists only the public reserve id. T11.118.5+ were not started.
