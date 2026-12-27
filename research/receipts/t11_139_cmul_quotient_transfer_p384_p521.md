# T11.139.34 — Quotient-inference transfer on the frozen engine: `cmul_p384_alt` and `cmul_p521_alt`

- **Date:** 2026-12-27 (Coordinated Universal Time (UTC)).
- **Repository:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, starting
  commit `b108eec5bd79c60d3e92818ed66e5c8232942f52`.
- **Scope:** run the constant-multiply-modulo (CMUL) rows
  `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT` and
  `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT` once each on the
  frozen release engine (`research/sealed/frozen.json` digest `4d3458d8…`, no
  engine edits, no retuning, no re-emission changes), with one emission and one
  bounded tactic/kernel capture per target, recording the verdict or the exact
  refusal and dump.
- **Measurement directory:**
  `research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/`
  (all files below 8 MiB; largest `capture_p521_alt_console.out` 794,449 bytes
  and `capture_p384_alt_attempt2_console.out` 792,664 bytes; file digests in
  `sha256sums.txt`).
- **No protected or sealed target, query, answer, proof or ledger was read,
  probed, modified or spent.** Both rows are public development rows marked
  `unsupported` in `research/axis-a/coverage.csv` (lines 500 and 502). Only the
  public development objects
  `.bench/objfiles/x86/p384/bignum_cmul_p384_alt.o` and
  `.bench/objfiles/x86/p521/bignum_cmul_p521_alt.o`, the public queries from
  `.bench/problems.json`, the pinned HOL Light (Higher-Order Logic) development
  image, the frozen release emitters and the existing measurement driver were
  used. No held-out evaluation and no official evaluator (decision 0043) was
  run. No refreeze was performed. No engine, bridge, emitter, admission,
  coverage or ledger file was changed.
- **Git:** this subagent performed no git write operation; commit and push
  remain with the orchestrator. The two pre-existing untracked files
  (`Tekmerion 898 proof compiler roadmap.md`,
  `research/receipts/t11_138_frozen_measurements/rust_tests_fallback.out`)
  were not read, added or modified.

## 0. Summary

Both development rows were emitted once with the frozen release emitter and
captured with the same documented capture driver used by T11.139.17/T11.139.23/
T11.139.28. Both tactics **completed without a cap fire and refused the goal**
(no closure, no kernel verdict):

- `x86.bignum_cmul_p384_alt`: emitted tactic 496,710 bytes, SHA-256 (Secure
  Hash Algorithm 256-bit) `3c45b3682e9e17ba238d7de0517f9d6a3b5eccfee8a216b524dc7b4c13c309ee`;
  capture exited `rc=0` with tactic refusal
  `CMR_REAL: cannot force residual quotient atoms count=9` and `rows=36`,
  leaving the original one-goal residual state (exact dump saved). Under the
  2 GiB cap the inner capture ran 57.764 s (peak 372,356 KiB) and the outer
  driver 71.124 s (peak 465,584 KiB).
- `x86.bignum_cmul_p521_alt`: emitted tactic 496,716 bytes, SHA-256
  `5c0507e79f08c0139bffcd66d9c69d90e8abf783996bcefd290e21f6bf28b88a`;
  capture exited `rc=0` with tactic refusal
  `CMR_REAL: cannot force residual quotient atoms count=9` and `rows=39`,
  leaving the original one-goal residual state (exact dump saved). Under the
  2 GiB cap the inner capture ran 59.754 s (peak 412,084 KiB) and the outer
  driver 73.015 s (peak 465,488 KiB).

Thus the generic quotient-error certificate route that closed
`x86.bignum_cmul_p256` and `x86.bignum_cmul_p256_alt` does **not** close these
two rows on freeze `4d3458d8`. This is a negative transfer result: both
development rows remain `unsupported`; no coverage, admission or ledger change
is claimed.

## 1. Freeze and engine identity before and after

`identity_before.txt` and `identity_after.txt` record the same immutable
identities before and after the runs (the only difference in the two files is
the UTC timestamp line):

- `research/sealed/frozen.json` SHA-256
  `4d3458d8951d78ad93969f6860eef6ce7d92309abbb15db33343eb5d3cbaf6ea`
  (unchanged, freeze `4d3458d8…`);
- `target/release/emit_x86` SHA-256
  `2a6a57068e91bbedd647838c1d417c6cff1282b78ccd01701c5bf973d8b35163`
  (the frozen release emitter);
- `target/release/emit` SHA-256
  `d703b3b43be7867b0bd1e29142354496d8ecbce5ed5b37042aaadf18a59a7f3f`;
- `target/debug/emit_x86` SHA-256
  `dd7221877942cb76d5781494be0ea8541642260cdfff5ea14d184ec7f7127452`
  (present, not used for these emissions);
- `tools/bridge_cmul.ml` SHA-256
  `28d63a883328d07b2da97b4a7e931a116d0564ab0d664481cbb8f5612044ef17`;
- HEAD `b108eec5bd79c60d3e92818ed66e5c8232942f52`, branch `staging`.

`git status --porcelain=v1` before and after showed only the two pre-existing
untracked files plus this new measurement directory (and, after this receipt,
the new receipt and permitted documentation/index edits). No tracked engine,
bridge, emitter, admission, coverage, ledger, sealed, frozen or historical
receipt file changed.

## 2. Public queries

The public queries were extracted from `.bench/problems.json` with `jq -r`
into `query_cmul_p384_alt.txt` (657 bytes, SHA-256
`91d0130bf3c69edfc87ca070a13e4526c0dadb217f8d1645b280094dd3827888`)
and `query_cmul_p521_alt.txt` (695 bytes, SHA-256
`906fddf0f542107e0c030734d03d8388b0f751dfde70818cd0c23ddd81de007d`).
The extraction method was validated against the saved T11.139.17 query by
regenerating the `x86.bignum_cmul_p256` query and comparing byte-for-byte with
`research/receipts/t11_139_cmul_allocation_diagnosis_measurements/query_cmul_p256.txt`
(`cmp` produced `P256_QUERY_MATCH`; the temporary file was deleted).

## 3. Target 1 — `x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT`

### 3.1 Emission (frozen release emitter, 2 GiB cap)

`free -g` before emission (`free_before_emit_p384_alt.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         118           3           1           5           6
Swap:            125         124           0
```

Command:

```text
tools/cap.sh --timeout 60 2G -- target/release/emit_x86 \
  --task x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT \
  --mode answer \
  --out research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic
```

Verbatim output (`emit_p384_alt.out`):

```text
cap.sh: preflight memory available_gb=6 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=6 last=64
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=45 total=351
wrote research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic mode=answer task=x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT entry=2 last=64 neg=true accumulate=[3, 7, 9, 10, 12, 14, 15, 17, 19, 20, 22, 23, 24, 27, 29, 30, 32, 33, 34, 35, 37, 40, 41, 42, 43, 44, 45, 46, 51, 53, 55, 57, 59, 61, 63] bytes=496710
cap.sh: group=3356360 rc=0 sampled_group_peak_rss_kb=57952 max_process_vmhwm_kb=60816 elapsed_s=0.452
```

Tactic retained at
`research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic`
(496,710 bytes, SHA-256
`3c45b3682e9e17ba238d7de0517f9d6a3b5eccfee8a216b524dc7b4c13c309ee`).

### 3.2 Capture attempt 1 — nested compile-stage preflight refusal

The capture command was the documented T11.139.17/T11.139.28 driver with the
2 GiB cap (the largest cap whose 3× preflight passed at 6 GiB available):

```text
tools/cap.sh --timeout 900 2G -- bash \
  research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p384/bignum_cmul_p384_alt.o \
  --query research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p384_alt.txt \
  --tactic research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic \
  --workdir .bench/t11_139_34/p384_alt --cap 2G --timeout 300
```

`free -g` before attempt 1 (`free_before_capture_p384_alt.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         118           3           1           5           6
Swap:            125         124           1
```

Verbatim attempt-1 output (`capture_p384_alt_attempt1_preflight_refused.out`):

```text
cap.sh: preflight memory available_gb=6 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
=== tactic ===
tactic=/mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic sha256=3c45b3682e9e17ba238d7de0517f9d6a3b5eccfee8a216b524dc7b4c13c309ee bytes=496710
tactic_fed=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_34/p384_alt/tactic.fed sha256=3c45b3682e9e17ba238d7de0517f9d6a3b5eccfee8a216b524dc7b4c13c309ee
COMPILE FAILED
    * HOL-Light syntax in effect *

cap.sh: REFUSE: available=5G (5242880 kB) < 3x requested cap (2097152 kB; need 6291456 kB); stop and report instead of running (CAP_GUARD_OVERRIDE=1 is test-only)
cap.sh: preflight memory available_gb=5 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=refuse override=0
cap.sh: group=3356598 rc=1 sampled_group_peak_rss_kb=66432 max_process_vmhwm_kb=43316 elapsed_s=2.041
```

The probe compilation had succeeded under an inner preflight that saw
`available_gb=6` (`capture_p384_alt_attempt1_probe_compile.log`); the next
inner preflight (capture-module compilation) saw `available=5G` and refused
before compiling or running the kernel tactic. No override was used, no cap
fired, and no proof or kernel run occurred in attempt 1. The scratch workdir
was removed and a fresh workdir was used for attempt 2 after available memory
rose to 7 GiB; no higher cap was requested.

### 3.3 Capture attempt 2 (explicitly labelled, same 2 GiB cap) — tactic refusal

`free -g` before attempt 2
(`free_before_capture_p384_alt_attempt2.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         118           3           1           5           7
Swap:            125         121           3
```

Command (identical to attempt 1 except `--workdir`):

```text
tools/cap.sh --timeout 900 2G -- bash \
  research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p384_alt.BIGNUM_CMUL_P384_ALT_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p384/bignum_cmul_p384_alt.o \
  --query research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p384_alt.txt \
  --tactic research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic \
  --workdir .bench/t11_139_34/p384_alt_attempt2 --cap 2G --timeout 300
```

Verbatim outer output (`capture_p384_alt_attempt2_outer.out`; the full
792,664-byte console is `capture_p384_alt_attempt2_console.out`):

```text
cap.sh: preflight memory available_gb=7 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
=== tactic ===
tactic=/mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p384_alt_emitted.tactic sha256=3c45b3682e9e17ba238d7de0517f9d6a3b5eccfee8a216b524dc7b4c13c309ee bytes=496710
tactic_fed=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_34/p384_alt_attempt2/tactic.fed sha256=3c45b3682e9e17ba238d7de0517f9d6a3b5eccfee8a216b524dc7b4c13c309ee
=== capture exit rc=0 ===
...
===TACTIC EXCEPTION===
Failure("CMR_REAL: cannot force residual quotient atoms count=9 ... rows=36")
===RESIDUAL===
1 subgoal (1 total)
...
===END===
cap.sh: group=3360783 rc=0 sampled_group_peak_rss_kb=372356 max_process_vmhwm_kb=372356 elapsed_s=57.764
cap.sh: group=3358343 rc=0 sampled_group_peak_rss_kb=465584 max_process_vmhwm_kb=442452 elapsed_s=71.124
```

The exact refusal line (`refusal_p384_alt.txt`, verbatim):

```text
ANSWER_EXCEPTION: Failure("CMR_REAL: cannot force residual quotient atoms count=9 bad=[&(bitval carry_s63) coeff=-39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816; &(bitval carry_s51) coeff=18446744073709551616; &(bitval carry_s45) coeff=39402006196394479212279040100143613805079739270465446667948293404245721771497210611414266254884915640806627990306816; &(val (word_neg (word_neg (word (bitval carry_s35))))) coeff=-6277101735386680763835789423207666416102355444464034512896; &(bitval carry_s35) coeff=6277101735386680763835789423207666416102355444464034512896; &(bitval carry_s30) coeff=6277101736848182401166692341332123086322820870600132657152; &(val (word_subword (word_not (word_neg (word (bitval carry_s45)))) (0,1))) coeff=340282366920938463481821351505477763071; &(val (word_ushr (word_not (word_neg (word (bitval carry_s45)))) 32)) coeff=-79228162514264337589248983040; &(val (word_ushr (word_not (word_neg (word (bitval carry_s45)))) 1)) coeff=36893488147419103230] free=[&(val a_0), &(val a_1), &(val a_2), &(val a_3), &(val a_4), &(val a_5)] rows=36")
```

The residual state is the original single `ensures x86` goal (one subgoal,
with `MAYCHANGE`, bytes exactly as in the query); `===CLOSED===` was not
emitted and no tactic exception other than the bounded refusal above occurs.
Outcome recorded as **tactic refusal, not closed, 2 GiB cap not reached**.

## 4. Target 2 — `x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT`

### 4.1 Emission (frozen release emitter, 2 GiB cap)

`free -g` before emission (`free_before_emit_p521_alt.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         117           2           1           6           8
Swap:            125         121           3
```

Command:

```text
tools/cap.sh --timeout 60 2G -- target/release/emit_x86 \
  --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT \
  --mode answer \
  --out research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p521_alt_emitted.tactic
```

Verbatim output (`emit_p521_alt.out`):

```text
cap.sh: preflight memory available_gb=8 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
ROUTE_SELECTION basis=conclusion class=const-mul-mod
ROUTE_REASON reason=const-mul-mod-x86 limbs=9 last=79
ROUTE_REASON reason=dependency-assembly-nonempty-fallback kept=45 total=351
wrote research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p521_alt_emitted.tactic mode=answer task=x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT entry=6 last=79 neg=false accumulate=[3, 7, 9, 10, 12, 14, 15, 17, 19, 20, 22, 24, 25, 27, 29, 30, 32, 34, 35, 37, 38, 41, 42, 44, 45, 56, 58, 60, 61, 63, 65, 67, 69, 71, 73, 75, 77] bytes=496716
cap.sh: group=3368804 rc=0 sampled_group_peak_rss_kb=71204 max_process_vmhwm_kb=74272 elapsed_s=0.219
```

Tactic retained at
`research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p521_alt_emitted.tactic`
(496,716 bytes, SHA-256
`5c0507e79f08c0139bffcd66d9c69d90e8abf783996bcefd290e21f6bf28b88a`).

### 4.2 Capture (sole capture attempt, 2 GiB cap) — tactic refusal

`free -g` before capture (`free_before_capture_p521_alt.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125         117           2           1           6           8
Swap:            125         121           3
```

Command:

```text
tools/cap.sh --timeout 900 2G -- bash \
  research/receipts/t11_139_cmul_allocation_diagnosis_measurements/run_capture.sh \
  --task x86.bignum_cmul_p521_alt.BIGNUM_CMUL_P521_ALT_CORRECT --arch x86 \
  --object .bench/objfiles/x86/p521/bignum_cmul_p521_alt.o \
  --query research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/query_cmul_p521_alt.txt \
  --tactic research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p521_alt_emitted.tactic \
  --workdir .bench/t11_139_34/p521_alt --cap 2G --timeout 300
```

Verbatim outer output (`capture_p521_alt_outer.out`; the full 794,449-byte
console is `capture_p521_alt_console.out`):

```text
cap.sh: preflight memory available_gb=8 requested_cap_kb=2097152 required_available_kb=6291456 safety_factor=3 verdict=allow override=0
=== tactic ===
tactic=/mnt/1tb_kingston/Tekmerion/research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/cmul_p521_alt_emitted.tactic sha256=5c0507e79f08c0139bffcd66d9c69d90e8abf783996bcefd290e21f6bf28b88a bytes=496716
tactic_fed=/mnt/1tb_kingston/Tekmerion/.bench/t11_139_34/p521_alt/tactic.fed sha256=5c0507e79f08c0139bffcd66d9c69d90e8abf783996bcefd290e21f6bf28b88a
=== capture exit rc=0 ===
...
===TACTIC EXCEPTION===
Failure("CMR_REAL: cannot force residual quotient atoms count=9 ... rows=39")
===RESIDUAL===
1 subgoal (1 total)
...
===END===
cap.sh: group=3370587 rc=0 sampled_group_peak_rss_kb=412084 max_process_vmhwm_kb=412084 elapsed_s=59.754
cap.sh: group=3369094 rc=0 sampled_group_peak_rss_kb=465488 max_process_vmhwm_kb=442440 elapsed_s=73.015
```

The exact refusal line (`refusal_p521_alt.txt`, verbatim):

```text
ANSWER_EXCEPTION: Failure("CMR_REAL: cannot force residual quotient atoms count=9 bad=[&(val mulhi_s37) coeff=13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096; &(val mulhi_s42) coeff=247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136; &(val mullo_s42) coeff=13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096; &(val (word_subword (word_join sum_s45 sum_s44) (9,64))) coeff=-1; &(bitval carry_s60) coeff=-1; &(bitval carry_s38) coeff=13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096; &(val (word_ushr sum_s77 9)) coeff=6864797660130609714981900799081393217269435300143305409394463459185543183397656052122559640661454554977296311391480858037121987999716643812574028291115057152; &(bitval carry_s77) coeff=247330401473104534060502521019647190035131349101211839914063056092897225106531867170316401061243044989597671426016139339351365034306751209967546155101893167916606772148699136; &(val (word_or sum_s44 (word 18446744073709551104))) coeff=-13407807929942597099574024998205846127479365820592393377723561443721764030073546976801874298166903427690031858186486050853753882811946569946433649006084096] free=[&(val a_0), &(val a_1), &(val a_2), &(val a_3), &(val a_4), &(val a_5), &(val a_6), &(val a_7), &(val a_8)] rows=39")
```

The residual state is the original single `ensures x86` goal (one subgoal);
`===CLOSED===` was not emitted. Outcome recorded as **tactic refusal, not
closed, 2 GiB cap not reached**.

## 5. Interpretation and honest limits

- The generic quotient-error certificate inference added in T11.139.28 and the
  CMUL closure route are not sufficient for these
  two primes on the frozen engine: both rows stop at the bounded
  `CMR_REAL: cannot force residual quotient atoms` refusal with nine residual
  quotient atoms and more rows than the p256 rows. The residual atom lists in
  the saved refusal dumps include carries, masks, subwords and shifted words
  for the respective 6-limb and 9-limb layouts. No workaround, retuning, engine
  edit or extra heuristic was attempted, per the brief.
- Both rows remain development `unsupported` rows in
  `research/axis-a/coverage.csv`; no verdict, admission, coverage or ledger
  claim is made. The measurement is scoped to freeze `4d3458d8` with the
  frozen release emitters and the recorded 2 GiB cap; no claim is made about
  other engines, caps or timing budgets.
- `p384_alt` capture attempt 1 is recorded separately as a nested compile-stage
  preflight refusal at 5 GiB available; it did not run the kernel tactic and is
  not counted as a capture outcome. Attempt 2 is the sole kernel capture for
  `p384_alt` and used the same 2 GiB cap. `p521_alt` completed its first
  capture. No cap fired and no timeout expired in either completed capture.

## 6. Resources, caps and disclosures

- `free -g` snapshots before each heavy run are in `free_before_start.txt`,
  `free_before_emit_p384_alt.txt`, `free_before_capture_p384_alt.txt`,
  `free_before_capture_p384_alt_attempt2.txt`,
  `free_before_emit_p521_alt.txt` and `free_before_capture_p521_alt.txt`
  (available memory 6 to 8 GiB; disk 138 GiB available before the start, above
  the 3 GB minimum). Every heavy command ran through `tools/cap.sh`; one heavy
  run ran at a time and the heavy-session lock was used. The 2 GiB cap was the
  largest cap whose 3× preflight passed (4 GiB would require 12 GiB available,
  which the host did not have); the guard was never overridden, no cap above
  2 GiB was requested and no 16 GiB run was performed.
- Observed peaks and elapsed times (verbatim cap lines are in the referenced
  measurement files): `p384_alt` emission 57,952 KiB / 0.452 s; `p384_alt`
  capture attempt 2 inner 372,356 KiB / 57.764 s, outer 465,584 KiB / 71.124 s;
  `p521_alt` emission 71,204 KiB / 0.219 s; `p521_alt` capture inner
  412,084 KiB / 59.754 s, outer 465,488 KiB / 73.015 s. No cap fired.
- All measurement files are below 8 MiB (largest 794,449 bytes). Scratch
  `.bench/t11_139_34` and the temporary query-check file were removed after
  copying the selected measurements; nothing was committed or pushed.
- **Python disclosure:** no Python interpreter was invoked in this work; all
  commands used bash, `jq`, `sha256sum`, `grep`, `find`, `sort`, `xargs`, `cmp`,
  `diff`, `rm`, `cp`, `mv`, `wc`, `ls`, `df`, `free`, `date`, `ps` and the
  native Rust tools. No `.py` file was read, edited or executed; no Python was
  used for any script, edit, build, test, measurement or verification.
- No protected/sealed target, query, answer, proof tree, admission policy,
  coverage ledger or reserve was accessed or changed; no official evaluator
  was run; no engine, bridge, emitter, freeze or frozen source changed.

## 7. Checks

Recorded in `checks.out` and `blob_sizes.txt` in the measurement directory
(regenerated after the final edits):

```text
== receipt_lint research/receipts ==
receipt_lint: 0 offender(s), 49 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
== todo_lint --root . ==
todo_lint: OK TODO.md=99013 bytes limit=100000 index=research/todo-index.json archive=research/todo-archive open=research/todo-open
== todo_index --root . --check ==
todo_index: OK
== files over 8388608 bytes (count) ==
0
```

`blob_sizes.txt` lists measurement file sizes sorted descending (excluding
itself); the
largest is `capture_p521_alt_console.out` at 794,449 bytes, below the 8 MiB
(8,388,608-byte) limit.

## 8. Files added or changed

- New receipt: `research/receipts/t11_139_cmul_quotient_transfer_p384_p521.md`
  (this file).
- New measurement directory
  `research/receipts/t11_139_cmul_quotient_transfer_p384_p521_measurements/`
  with queries, emitted tactics, emission outputs, free-memory facts, identity
  files, capture outer outputs and consoles, refusal dumps, attempt-1 compile
  logs and `sha256sums.txt`.
- `TODO.md` T11.139.34 progress line; `README.md` and `CHANGELOG.md` entries
  for this research result; regenerated `research/todo-index.md` and
  `research/todo-index.json`.
- No engine, bridge, emitter, admission, coverage, ledger, sealed, frozen or
  historical receipt file was modified.
