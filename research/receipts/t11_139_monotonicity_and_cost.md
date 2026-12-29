# T11.139.21 — Capability monotonicity and cost accounting

- **Date:** 2026-12-28 (UTC).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, HEAD
  `0fe6e9444a0f267f517f0288f3c217cb6ac5913d`.
- **Status:** measurement and receipt only. No commit, branch change or push
  was performed; no engine, bridge, freeze, coverage, admission ledger,
  `TODO.md`, `README.md`, `CHANGELOG.md`, decision, sealed or historical
  receipt was modified. No coverage or admission change is made.
- **Scope:** account for `x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`
  runtime under comparable conditions on the current frozen engine
  (`535daf1b…`) against recorded runs; measure the inference cost/benefit of
  the T11.139.29 certificate substitution from committed evidence; and compile
  an evidence-backed frozen-engine capability-monotonicity table.
- **Measurement directory:**
  `research/receipts/t11_139_monotonicity_and_cost_measurements/` (all files
  below 8 MiB; sizes and digests in `blob_sizes.txt` and `sha256sums.txt`).
- **Acceptance:** measurements plus this receipt.

## 1. Disclosures and compliance

**Python rule (`AGENTS.md` §11).** No Python was installed, invoked, scripted,
edited, built, tested, measured or used to verify any result; no `.py` file was
edited; no interpreter probe occurred. All commands were POSIX shell with
`awk`, `grep`, `sed`, `sha256sum`, `wc`, `cmp`, `jq`, the committed
`tools/cap.sh`, the committed capture driver
`research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh`
and the committed native Rust binaries `target/release/emit_x86`,
`target/debug/freeze_sealed_engine`, `target/debug/frozen_artifact`,
`target/debug/receipt_lint`, `target/debug/todo_lint`.

**Protected, sealed and held-out state.** No protected query, sealed answer or
sealed outcome evidence file was read, probed, changed or spent. The only
target accessed was the requested public development row
`x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT`; its public object
`.bench/s2n-bignum/x86/p256/bignum_tomont_p256.o` and its admitted public
statement (`.bench/t11_139_admission/apply/x86__bignum_tomont_p256__BIGNUM_TOMONT_P256_CORRECT/statement.txt`,
655 bytes, sha256 `9e8889c0…`) were the only target inputs. A 656-byte
trailing-newline query (`8db42bbe…`) reproduces the prior T11.139.27/T11.138
problem identity. `x86.bignum_tomont_p384` and all held-out-marker tasks were
not accessed. No official evaluator was run. The two pre-existing untracked
files were not read or touched.

**Resources and caps (`AGENTS.md` §7a).** `free -g` before both fresh runs
reported available **78 GiB** (`free_before_emit.txt`,
`free_before_capture.txt`; total 125 GiB), so the legacy 3× preflight for a
16G cap (48 GiB) passed with `verdict=allow override=0`; the reserve-policy
`cap_rss.sh` pattern was not needed. Both fresh commands ran one at a time
through `tools/cap.sh` at 16G; the capture used the documented inner cap
16G/timeout 600 s and outer cap 16G/timeout 900 s. No cap fired and
`CAP_GUARD_OVERRIDE` was not used. Scratch `.bench/t11_139_mono/` was removed
after evidence extraction. Disk free was 118 GiB before the runs (above the
3 GiB floor).

**Intermediate observation disclosed.** The standalone emission on the current
frozen engine produced 856,378 bytes (`542fff15…`), not the historical
821,641-byte admitted artifact (`194389dd…`). The same bytes and digest were
independently recorded in the committed T11.139.29 final gate row
`finalize/gate_286.tsv:283` (`856378`, `542fff15…`, `matches_current=no`)
because that engine's inlined bridge library changed. The fresh capture
re-emitted byte-identically (`cmp` identical) and kernel-closed with 0
subgoals. Both facts are reported as measured; the historical admission and
coverage ledgers are unchanged.

## 2. Anchors before and after

Verbatim anchors are in `anchors_before.txt` and `anchors_after.txt`. They
were identical before and after the fresh runs, apart from timestamps,
working-tree status reporting the new measurement directory, and host memory:

```text
HEAD 0fe6e9444a0f267f517f0288f3c217cb6ac5913d (staging)
research/sealed/frozen.json
  535daf1bf1ef065d1386225064e8be4362a97637a425f7fc5b00140abc165d68
freeze_sealed_engine: verify=ok manifest=/mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json
verify: emit ok digest=8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75 bytes=9474824 stored=3053420 path=research/sealed/artifacts/sha256/8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75.xz
verify: emit_x86 ok digest=bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f bytes=9615824 stored=3078540 path=research/sealed/artifacts/sha256/bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f.xz
verify=ok artifacts=2 store=research/sealed/artifacts
d361e6a415dc766f9bac08ab6e6963f03c6969946b63fbc9205ce1c5e484997e  tools/bridge.ml
c5eb5b67d93da45c68736227d673ed1d52d2a043477495930d6db6485be93b27  tools/bridge_cmul.ml
57bbddf2214d4e4ce66269ed7546ad66f18a2d6cd6cab46c77e757c47287d1e2  tools/bridge_fwd_mont.ml
8e1a911ef616c60dc8d9e5337d84fe3a8346f1fe0d9dfb25f7713813da2dbd75  target/release/emit
bbc2eae169a4e8502f45fd95b6716f101c8a98fe83a182a0e2abc9e9470de83f  target/release/emit_x86
coverage summary: 286 accepted / 898 rows
```

## 3. `tomont_p256` runtime accounting under comparable conditions

### 3.1 Fresh controlled emission and kernel capture on the current frozen engine

`free -g` before emission (`free_before_emit.txt`): available 78 GiB.
Emission command and verbatim output (`emission.out`):

```text
tools/cap.sh --timeout 120 16G -- target/release/emit_x86 \
  --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer \
  --out /mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_monotonicity_and_cost_measurements/emitted_standalone.tactic
cap.sh: preflight memory available_gb=78 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=4 last=117
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=89 total=384
wrote /mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_monotonicity_and_cost_measurements/emitted_standalone.tactic mode=answer task=x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT entry=8 last=117 neg=false accumulate=[3, 4, 5, 6, 7, 8, 9, 10, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 28, 29, 30, 31, 32, 33, 35, 36, 37, 38, 39, 40, 41, 42, 43, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 80, 81, 82, 83, 84, 85, 87, 88, 89, 90, 91, 92, 93, 94, 95, 99, 101, 103, 105, 107, 110, 111, 112, 113] bytes=856378
cap.sh: group=688461 rc=0 sampled_group_peak_rss_kb=64832 max_process_vmhwm_kb=67628 elapsed_s=0.238
```

Fresh emission result: **856,378 bytes**, sha256
`542fff15eea4cabe9503dfea7142f0616b5e6d9560dec9953e24af1806a3217c`,
elapsed 0.238 s, sampled group peak 64,832 KB, max process VmHWM 67,628 KB.

`free -g` before capture (`free_before_capture.txt`): available 78 GiB. Capture
command is the exact T11.139.27 command shape (same driver, object, trailing-
newline query, release emitter, caps and timeouts). Verbatim output in
`capture.out`:

```text
tools/cap.sh --timeout 900 16G -- \
  research/receipts/t11_138_mask_semantics_p256_measurements/capture_emitted_core.sh \
  --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --arch x86 \
  --object .bench/s2n-bignum/x86/p256/bignum_tomont_p256.o \
  --query /mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_monotonicity_and_cost_measurements/work/q.txt \
  --emit-bin target/release/emit_x86 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/t11_139_mono/p256_core --cap 16G --timeout 600
cap.sh: preflight memory available_gb=78 requested_cap_kb=16777216 required_available_kb=50331648 safety_factor=3 verdict=allow override=0
=== emitter ===
$ emit --task x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT --mode answer --out /mnt/1tb_kingston/Tekmerion/.bench/t11_139_mono/p256_core/emitted.tactic
ROUTE_SELECTION basis=conclusion class=forward-mont
ROUTE_REASON reason=forward-mont-x86 limbs=4 last=117
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=89 total=384
wrote /mnt/1tb_kingston/Tekmerion/.bench/t11_139_mono/p256_core/emitted.tactic mode=answer task=x86.bignum_tomont_p256.BIGNUM_TOMONT_P256_CORRECT entry=8 last=117 neg=false accumulate=[3, 4, 5, 6, 7, 8, 9, 10, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 28, 29, 30, 31, 32, 33, 35, 36, 37, 38, 39, 40, 41, 42, 43, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 80, 81, 82, 83, 84, 85, 87, 88, 89, 90, 91, 92, 93, 94, 95, 99, 101, 103, 105, 107, 110, 111, 112, 113] bytes=856378
emitted tactic: /mnt/1tb_kingston/Tekmerion/.bench/t11_139_mono/p256_core/emitted.tactic bytes=856378 sha256=542fff15eea4cabe9503dfea7142f0616b5e6d9560dec9953e24af1806a3217c
manifest=library closure=complete hashed=6 unhashed=0 missing=0
MANIFEST_library=complete
manifest=kernel closure=complete hashed=4 unhashed=0 missing=0
MANIFEST_kernel=complete
manifest=execution closure=open hashed=13 unhashed=3 missing=0
MANIFEST_execution=open
unhashed=findlib-stdlib-interfaces:/mnt/1tb_kingston/Tekmerion/.bench/hol-light/_opam/lib/ocaml
unhashed=system-linker:/usr/bin/ld
unhashed=system-libc
CAPTURE_PROBLEM_ID=0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891
CAPTURE_ATTEMPT_ID=ca087ede8db62bc5fd72b2c1b78d53693b6170c65ea539c0038f204d58947c3a
=== capture exit rc=0 ===
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=696084 rc=0 sampled_group_peak_rss_kb=422320 max_process_vmhwm_kb=422320 elapsed_s=74.882
CAPTURE_OUTCOME={"outcome":"Residual","problem":"0624b4a7d039554f0539494faeeb320c1971941313b6c9323b77916ab15d0891","attempt":"ca087ede8db62bc5fd72b2c1b78d53693b6170c65ea539c0038f204d58947c3a","subgoals":0,"snapshot_sha256":"5d678975adf6d69b49c55d633787bb44fa48da7f163529d205905249661ad34b","snapshot_bytes":14,"verified_close":false}
EMITTED_SUBGOALS=0
cap.sh: group=689764 rc=20 sampled_group_peak_rss_kb=888780 max_process_vmhwm_kb=872524 elapsed_s=98.808
outer_rc=20
```

Capture outcome: tactic kernel-closes the goal (`===CLOSED===`,
`EMITTED_SUBGOALS=0`, recorded subgoals 0), inner kernel exit rc=0, problem
identity `0624b4a7…` matching the prior T11.139.27/T11.138 identity. The outer
driver exits 20 by its documented Residual convention because no adjudicator
is run in this flow (`verified_close=false`), so no `CheckedVerdict` line is
produced here; the row remains `official_accepted` on its historical admitted
evidence and no fresh admission claim is made. Inner elapsed 74.882 s, sampled
inner group peak 422,320 KB; outer elapsed 98.808 s, sampled outer group peak
888,780 KB, max process VmHWM 872,524 KB.

Measured key files (copied from the capture workdir): `p256_emitted.tactic`
(856,378 B, `542fff15…`), `p256_emitted.console` (792,360 B,
`c8de7bf6…`), `p256_library.manifest`, `p256_kernel.manifest`,
`p256_execution.manifest`, `p256_emit.stdout`, `p256_emit.stderr`,
`p256_capture.ml`, `p256_query_nl.txt` (656 B `8db42bbe…`),
`p256_statement_655.txt` (655 B `9e8889c0…`). The standalone and
capture-emitted tactics are byte-identical (`cmp`). The program identity
`CAPTURE_PROBLEM_ID` and the two manifest closure statuses match the prior
run; `execution` remains open because findlib-stdlib-interfaces, system-linker
and system-libc are declared unhashed.

### 3.2 Recorded runs under comparable conditions

| Run | Engine / freeze identity | Command shape, cap / timeout | Tactic or answer bytes / sha256 | Inner elapsed / peak | Outer elapsed / peak | Outcome / attempts |
|---|---|---|---|---|---|---|
| T11.138/T11.139.10 (`t11_138_mask_semantics_p256.md`; `tomont_p256_final.out`) | earlier engine, debug `emit_x86`; worktree bridge `57bbddf2`; host available 97 GiB | `capture_emitted_core.sh`; 16G cap; inner 1200 s, outer timeout 1200 s | 717,683 B / `efd54c45…` | 62.577 s / 369,136 KB | 82.172 s / 627,640 KB | `===CLOSED===`, `EMITTED_SUBGOALS=0`, problem `0624b4a7…` |
| T11.139.27 (`t11_139_seven_construction_verification.md` §3.4; `p256_gate.out`) | freeze `ce512129…`; release `emit_x86` `2a6a5706…`; bridge `a24ac4c6` / `083e0bab` / `57bbddf2`; host available 74 GiB | identical `capture_emitted_core.sh`; 16G cap; inner 600 s, outer timeout 900 s | 821,641 B / `194389dd…` | 67.430 s / 421,948 KB | 90.392 s / 824,948 KB (VmHWM 775,680 KB) | `===CLOSED===`, `EMITTED_SUBGOALS=0`, problem `0624b4a7…` |
| T11.139.29 final gate row (`t11_139_certificate_substitution_measurements/finalize/gate_286.tsv` line 283) | current `535daf1b…` generation; release `emit_x86` `bbc2eae1…`; host available 78 GiB | emission replay only, 4G cap, gate timeout 1800 s | 856,378 B / `542fff15…` | gate total 78.436 s for 286 rows, peak 192,884 KB | n/a | emission rc=0; `matches_current=no` |
| **T11.139.21 fresh** (`emission.out`, `capture.out`) | freeze `535daf1b…`; release `emit_x86` `bbc2eae1…`; bridge `d361e6a4` / `c5eb5b67` / `57bbddf2`; host available 78 GiB | emission 120 s then identical `capture_emitted_core.sh`; 16G cap; inner 600 s, outer timeout 900 s | 856,378 B / `542fff15…` | 74.882 s / 422,320 KB | 98.808 s / 888,780 KB (VmHWM 872,524 KB) | `===CLOSED===`, `EMITTED_SUBGOALS=0`, problem `0624b4a7…` |

For `_alt` context: T11.139.27 `x86.bignum_tomont_p256_alt` on freeze
`ce512129…` closed with 0 subgoals (tactic 821,745 B `e5407bc8…`, inner
71.889 s / 428,228 KB, outer 94.467 s / 797,600 KB, problem `497694a5…`);
T11.139.35 admission capture on freeze `1a386754…` produced a fresh
`CheckedVerdict` (`hyp=0 frees=0 mask=[1,2,3]`, answer `e5407bc8…`, conclusion
`4826f38c…`, object `de302303…`; inner 71.932 s / 428,136 KB, outer 174.042 s
/ 829,464 KB with admission overhead and two constructor attempts). The
T11.139.29 gate row for `_alt` on the current engine is 856,482 B /
`8557a4a4…` (also `matches_current=no`).

### 3.3 Comparison of the comparable single-routine captures

The two directly comparable single-routine kernel captures are T11.139.27
(freeze `ce512129…`, release `emit_x86` `2a6a5706…`) and the fresh T11.139.21
capture (freeze `535daf1b…`, release `emit_x86` `bbc2eae1…`), both using the
same driver, object, query, 16G cap and 600 s inner / 900 s outer timeouts.
Derived deltas (`derived_runtime.txt`):

```text
inner_s 67.430 74.882 delta +7.452 (+11.05%)
inner_peak_kb 421948 422320 delta +372 (+0.09%)
outer_s 90.392 98.808 delta +8.416 (+9.31%)
outer_peak_kb 824948 888780 delta +63832 (+7.74%)
max_vmhwm_kb 775680 872524 delta +96844 (+12.49%)
bytes 821641 856378 delta +34737 (+4.23%)
```

Interpretation: on the current engine the same public routine still
kernel-closes with 0 subgoals under identical caps/timeouts, with a 4.23 %
larger emitted tactic (inlined bridge library growth: dependency assembly
kept 89 of 384 entries versus 86 of 351) and 11.05 % longer inner kernel time
(+7.452 s). The inner peak is nearly flat (+372 KB, +0.09 %); the outer
wrapper peak grew 63,832 KB (+7.74 %). This is an honest cost increase
observed under comparable conditions, not a regression in the mathematical
outcome.

## 4. Inference cost/benefit of the T11.139.29 certificate substitution

### 4.1 Callsite audit and historical per-callsite inference evidence

T11.139.29 (`research/receipts/t11_139_certificate_substitution.md` §2 and
`audit/summary.txt`, `audit/replaced_callsites.tsv`) classified 516 actual
`tools/bridge*.ml` callsites: 382 class (a) fixed kernel-lemma proofs, 134
class (b) bounded runtime proofs, 0 remaining class (c) variable-hypothesis
general arithmetic-search callsites. Twelve callsites were replaced or
guarded (ten in `tools/bridge.ml`, two in `tools/bridge_cmul.ml`). The
historical inference-count evidence recorded by the audit before substitution
is:

| Callsite(s) | Historical evidence (source) | Recorded cost |
|---|---|---|
| `BRIDGE_ORACLE_TAC` slim close (`bridge.ml:4639`) | `xxvii-sub-add-branch-classification.md` §3–§4 | `add` slim branches 56,296–109,733 inferences; `sub` slim branches 72,644–104,972; close deltas per branch recorded in the table |
| `BRIDGE_ORACLE_TAC` full close (`bridge.ml:4652`) | `xxvii-sub-add-branch-classification.md` §3–§4 | `add` full branch 126,614; `sub` full branches 168,496 / 175,772 / 178,866 (58-antecedent bundle) |
| `bridge_aggregate_facts` `prove_zero_lt` / `prove_fact` (`bridge.ml:3497-3499`, `3518-3519`) | `xxviii-neg-per-branch-cost.md` §3, §5 | fact phase 1,511,696 total across ten branches; individual facts 22,159–629,243 (B3 629,173; B5 629,243) over 29–32 premises; per-branch total 1,743,993 oracle entry→exit |
| `bridge_prove_from`, `bridge_try_value`, `bridge_carry_certificate`, `bridge_split_close` | audit `replaced_callsites.tsv` | class C replaced; historical cost evidence points to the same aggregate/premise family; `bridge_split_close` is dead code (definition only) |
| `cmr_forced_eqs` (`bridge_cmul.ml:2693`, 2 hyps) and close-branch linear bridge (`bridge_cmul.ml:4590`, 1 hyp) | audit `replaced_callsites.tsv` | class B bounded (2 or 1 hypothesis); replaced by `cmr_linear_cert_prove`; selftest 79/0 with new positive/refusal cases |

Additional historical cost context: T11.139.23
(`research/receipts/t11_139_cmul_closure_correction.md`) recorded that the
general `INT_ARITH_TAC` call in `cmr_try_force_atom_once` allocated 1.088 GB
in 0.481 s on a 57-hypothesis/23-atom closure and the next closure exceeded
the 6G cap. The T11.139.29 substitution replaces these unbounded general
searches with exact rational Phase-I simplex plus bounded Chvátal–Gomory
certificates and guarded fallback only at `n <= 8`.

### 4.2 Measured CMUL cost before and after substitution

Per-routine captures from T11.139.38 Stage B
(`t11_139_quotient_envelope_implementation.md` §5) versus T11.139.29
(`t11_139_certificate_substitution.md` §5). Before captures used the Stage B
release emitters (`d703b3b4…`/`2a6a5706…`); after captures used the
T11.139.29 release emitters (`8e1a911e…`/`bbc2eae1…`). The capture driver,
4 GiB caps and 900 s inner timeout were the same; the bridge/emitter source
changes between the two states are the subject of the comparison. `free -g`
available was recorded in each receipt.

| Routine | Before inner s / peak KB | After inner s / peak KB | Inner delta s / KB | Before outer s / peak KB | After outer s / peak KB | Outer delta s | Outcome |
|---|---:|---:|---:|---:|---:|---:|---|
| `x86.bignum_cmul_p256` | 68.946 / 406,916 | 69.911 / 405,072 | +0.965 / −1,844 | 87.314 / 672,424 | 90.165 / 717,572 | +2.851 | `===CLOSED===` both |
| `x86.bignum_cmul_p256_alt` | 77.139 / 413,960 | 79.648 / 415,484 | +2.509 / +1,524 | 95.397 / 689,808 | 98.854 / 661,804 | +3.457 | `===CLOSED===` both |
| `x86.bignum_cmul_p384_alt` | 65.971 / 417,024 | 66.825 / 417,364 | +0.854 / +340 | 83.726 / 683,476 | 85.533 / 743,608 | +1.807 | `===CLOSED===` both |
| `x86.bignum_cmul_p521_alt` | 704.907 / 532,584 | 731.177 / 538,796 | +26.270 / +6,212 | 722.674 / 670,532 | 749.810 / 660,884 | +27.136 | `===CLOSED===` both |

Derived deltas are in `derived_cmul_cost.txt`. All four routines remained
`===CLOSED===`; the certificate substitution did not reduce elapsed time or
memory in these captures. `x86.bignum_cmul_p521_alt` was the largest
increase (+26.270 s inner, +27.136 s outer; +6,212 KB inner peak). The
existing console logs contain only HOL state-stepping messages and the total
`cap.sh` elapsed line; there are no per-phase timers and no before/after
per-callsite inference counters in those capture logs, so the timing cost
cannot be localised beyond the total elapsed values. The substitution's
benefit is bounded, proof-producing, fail-closed certificate search and the
removal of class-(c) general search callsites; measured runtime benefit is
not demonstrated and the honest direction on these four captures is a small
cost increase.

### 4.3 Cost/benefit limitations

- `research/axis-a/marginal-cost.json` reports 5 of 286 accepted rows with a
  measured construction receipt; neither `x86.bignum_tomont_p256` nor
  `x86.bignum_tomont_p256_alt` has measured construction expenditure there
  (`construction_receipt_elapsed_s=null`,
  `construction_receipt_measured=false`). It has no per-inference or
  per-callsite field.
- The audit's historical inference counts come from `xxvii`, `xxviii` and
  `ix92` on earlier trees and earlier bridge revisions; they are evidence of
  the pre-substitution cost class, not a matched same-tree before/after
  experiment.
- No committed per-phase timer or inference counter was recorded for the
  T11.139.29 substitution captures; the comparison in §4.2 is total
  wall-clock/peak only.

## 5. Capability monotonicity across frozen engine generations

The frozen-engine digest chain and the documented capabilities at each
generation (all citations are committed receipts/decisions; a row marked
"historical" was not freshly kernel-replayed in this task and is not claimed
as fresh current-engine verification):

| Frozen `research/sealed/frozen.json` | Change / receipt | Newly documented capability on that generation | Retention evidence (previous capabilities) | Freshness scope |
|---|---|---|---|---|
| `ce512129…` | T11.139.25/27 freeze candidate (`seven_construction_verification.md`; release `emit` `d703b3b4…`, `emit_x86` `2a6a5706…`, closure `b2e7da41…`) | Seven constructions verified on this engine: `arm.bignum_tomont_p384` (CheckedVerdict), `x86.bignum_tomont_p384_alt`, `x86.bignum_tomont_p256_alt`, `x86.bignum_tomont_p256`, `dev_real_p384`, `x86.bignum_tomont_real_x86_p384`, `arm.bignum_tomont_real_p521`; 283-row emission gate (`RC0=283 EMITTED=283 MATCHES_FROZEN=279 FAILED=0`) | Baseline generation in this table | Fresh kernel/emission evidence on `ce512129…` (T11.139.27) |
| `4d3458d8…` | T11.139.28 generic quotient-error certificates, only `bridge_cmul.ml` `083e0bab→28d63a88` (decision 0045; `cmul_quotient_invariant.md`) | `x86.bignum_cmul_p256` `===CLOSED===` 61.3 s / 371,712 KiB inner; `x86.bignum_cmul_p256_alt` transfer `===CLOSED===` 71.7 s / 410,496 KiB inner | Seven T11.139.27 outputs re-emitted byte-identical on `4d3458d8…` (`final_engine_regression_evidence.md` §5, all seven digests match); fresh `CheckedVerdict` on `4d3458d8…` for `x86.bignum_tomont_p384_alt` (T11.139.32 realcap, inner 118.929 s / 675,484 KiB, outer 222.346 s / 939,232 KiB, conclusion `4f9c63a0…`, answer `86bafd9c…`) and the owner-authorised `x86.bignum_tomont_p384` attempt (T11.139.40, `final_spend.md`: `CheckedVerdict`, `hyp=0 frees=0 mask=[1,2,3]`, inner 104.791 s / 569,468 KiB, outer 208.000 s). T11.139.34 bounded refusals for `cmul_p384_alt`/`cmul_p521_alt` on `4d3458d8…` | Fresh captures/CheckedVerdict on `4d3458d8…`; seven-row retention is byte-identity re-emission, not a fresh kernel replay |
| `1a386754…` | T11.139.35 sanctioned admission + target-identity-only refreeze; engine closure `ff05e56c…` and release emitters unchanged (decision 0046; `admission35.md`) | Fresh `CheckedVerdict` for `x86.bignum_tomont_p256_alt`, `x86.bignum_cmul_p256`, `x86.bignum_cmul_p256_alt`; coverage 283→286/898, 286 accepted rows | Same engine binaries and 19-source closure as `4d3458d8…`; all previous engine capabilities carry unchanged; three fresh kernel verdicts added | Fresh kernel verdicts on `1a386754…` |
| `09eed656…` | T11.139.39 exact SBB/NOT mask composition; only `bridge_cmul.ml` `28d63a88→355788bd` (decision 0047; `sbb_not_mask.md`) | Generic SBB/NOT complement-mask lifting; `x86.bignum_cmul_p384_alt` residual reduced 9 atoms / 36 rows → 4 atoms / 42 rows; `p521_alt` unchanged 9/39; no new closure | `x86.bignum_cmul_p256` and `_alt` still `===CLOSED===` in the same receipt; engine change is confined to `bridge_cmul.ml` | Fresh captures for the four CMUL rows on `09eed656…`; tomont rows not replayed (historical) |
| `ae112db0…` | T11.139.20 general SHLD/join-subword and high-ones masks; only `bridge_cmul.ml` `355788bd→57655a1d` (decision 0048; `shld_sbb_mask.md`) | Generic SHLD split and high-ones mask lemmas/recognition; `x86.bignum_cmul_p521_alt` residual reduced 9 atoms / 39 rows → 4 atoms / 43 rows; `p384_alt` unchanged 4/42; no new closure | `p256`/`p256_alt` still `===CLOSED===`; `p384_alt` byte-identical refusal control | Fresh captures for the CMUL rows on `ae112db0…`; tomont rows not replayed (historical) |
| `28e4800c…` | T11.139.38 Stage B general quotient-error envelope; `bridge_cmul.ml` `57655a1d→306d637d` (decision 0049; `quotient_envelope_implementation.md`) | **New closures:** `x86.bignum_cmul_p384_alt` `===CLOSED===` (inner 65.971 s / 417,024 KiB) and `x86.bignum_cmul_p521_alt` `===CLOSED===` (inner 704.907 s / 532,584 KiB); all four primary CMUL captures closed | `p256` and `p256_alt` still `===CLOSED===` in the same four-capture set (inner 68.946 s / 406,916 KiB and 77.139 s / 413,960 KiB) | Fresh captures on `28e4800c…` for all four CMUL rows; tomont rows not replayed (historical) |
| `535daf1b…` (current) | T11.139.29 certificate substitution; `bridge.ml` `d361e6a4` (349,071 B), `bridge_cmul.ml` `c5eb5b67` (202,337 B), release `emit` `8e1a911e…`, `emit_x86` `bbc2eae1…` (decision 0050; `certificate_substitution.md`) | Class-(c) callsites removed (0 remaining); exact bounded certificate path; fresh `x86.bignum_tomont_p256` kernel close in this receipt (`===CLOSED===`, 0 subgoals, inner 74.882 s / 422,320 KiB, outer 98.808 s / 888,780 KiB, 856,378 B `542fff15…`); 286-row emission gate `RC0=286 EMITTED=286 FAILED=0` | Four CMUL captures on the same source/binary: `p256` 69.911 s / 405,072 KiB, `p256_alt` 79.648 s / 415,484 KiB, `p384_alt` 66.825 s / 417,364 KiB, `p521_alt` 731.177 s / 538,796 KiB, all `===CLOSED===` | Fresh tomont_p256 capture on `535daf1b…` in this receipt; CMUL four captures fresh on the same source/binary in T11.139.29; other tomont rows and the seven-construction set are historical (not fresh on `535daf1b…`) |

Monotonicity reading (scoped): each generation adds or preserves a documented
capability with a receipt: `4d3458d8…` adds the two P-256 CMUL closures;
`1a386754…` adds three admitted fresh verdicts at the same engine;
`09eed656…` and `ae112db0…` add generic mask/SHIFT capabilities and reduce
residuals without losing the P-256 CMUL closures; `28e4800c…` adds the P-384
and P-521 CMUL closures while retaining the P-256 CMUL closures; `535daf1b…`
executes the certificate substitution while retaining all four CMUL closures
and freshly closing `tomont_p256`. No tested row lost a capability. This is
not a proof that every untested row was freshly replayed on the current
engine; those rows are marked historical above. The current engine's emitted
artifacts can differ in bytes from older admitted answers because the inlined
bridge library changed (the T11.139.29 gate recorded 94 current-emission
differences and 73 frozen-row differences), while the tested kernel outcomes
remain closed.

## 6. Lints and final checks

Final verification outputs are under
`research/receipts/t11_139_monotonicity_and_cost_measurements/lints/`:
`target/debug/receipt_lint research/receipts` (0 offenders),
`target/debug/todo_lint --root .` (OK),
`target/debug/freeze_sealed_engine --verify` (verify=ok) and
`target/debug/frozen_artifact verify --manifest research/sealed/frozen.json`
(verify=ok artifacts=2). Their verbatim output is quoted in that directory.
No derived documentation or fixture output was hand-edited; none was found
stale by these checks.

## 7. Honest limits and negative results

- **Fresh capture is a 0-subgoal close, not a `CheckedVerdict`.** The
  `capture_emitted_core.sh` flow has no adjudicator, so it exits 20/Residual
  by convention and `verified_close=false`; the fresh evidence is
  `===CLOSED===` with 0 subgoals and the problem identity `0624b4a7…`. The
  existing `official_accepted` admission and `CheckedVerdict` remain that row's
  historical evidence; no fresh admission claim is made.
- **Emission bytes on the current engine differ from the admitted artifact.**
  The fresh emission and capture produced 856,378 B (`542fff15…`) versus the
  historically admitted 821,641 B (`194389dd…`), matching the committed
  T11.139.29 gate row (`matches_current=no`). The bytes are deterministic and
  the tactic closes; no coverage or admission ledger was changed.
- **Runtime cost increased under comparable conditions.** The same
  `tomont_p256` capture on the current engine took 74.882 s inner versus
  67.430 s on `ce512129…` (+7.452 s, +11.05 %) and 98.808 s outer versus
  90.392 s (+8.416 s, +9.31 %), with a 4.23 % larger tactic.
- **No runtime benefit from the certificate substitution was measured.** All
  four CMUL captures were slightly slower (inner +0.854 to +26.270 s) with
  mostly slightly higher peaks; no per-phase timer or before/after
  per-callsite inference counter exists in the capture logs. The historical
  inference-count evidence is from earlier trees, not a matched same-tree
  before/after experiment.
- **No fresh kernel replay of the untested rows.** Only `tomont_p256` (this
  receipt) and the four CMUL rows (T11.139.29, same source/binary as current)
  are fresh current-engine-closed evidence; the seven-construction rows,
  T11.139.32/T11.139.40 verdicts and earlier admissions are historical
  evidence recorded on their own freezes, not replayed here.
- **Host memory.** Available memory was 78 GiB before both runs, so the 16G
  legacy preflight passed without the reserve-policy path; the two fresh
  commands ran sequentially, one at a time.

## Orchestrator finalisation

- Orchestrator recorded decision
  `research/decisions/0052-monotonicity-and-cost-accounting.md`, moved
  T11.139.21 from `TODO.md` to `research/todo-archive/T11.139.md`, and updated
  `README.md` and `CHANGELOG.md`.
- Native derived-output regeneration and fixture refresh ran for the
  documentation/queue movement; all targeted checks, `receipt_lint`
  (0 offenders), `todo_lint` (OK), `freeze_sealed_engine --verify`
  (`verify=ok`) and `frozen_artifact verify` (`verify=ok artifacts=2`) passed.
  No coverage, admission, ledger or frozen-boundary change was made.
