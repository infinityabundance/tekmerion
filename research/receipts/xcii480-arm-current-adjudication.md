# XCII.480 — Current ARM `bignum_madd` answer re-adjudicated (T11.86.4.1 / P0.4)

- **Date:** 2026-12-11
- **Repo:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch switch, no commit, no push)
- **Task:** Re-adjudicate the CURRENT ARM `bignum_madd` emitted answer
  `3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f`
  (123568 B) against the same approved statement and object, using the shipped
  `tools/re_adjudicate.py --current-artifact`. Record the result honestly.
- **Result:** **`status=checked` / `===CLOSED===`; admitted 1.** The current
  emission adjudicates to the *same* approved conclusion digest as the audited
  answer. This is a current-emission **supersession** record, not a failure.

## 1. Preconditions

### 1.1 Census row (step 1) — verbatim

`grep -n "bignum_madd" research/axis-a/current-emission.csv` (ARM is line 48):

```
task,emission_path,emitted_sha256,audit_sha256,matches,command,compiler_revision,emitter_sha256,emitter_bytes_sha256
48:arm.bignum_madd.BIGNUM_MADD_CORRECT,standard,3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f,f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05,no,target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii349/arm.bignum_madd.BIGNUM_MADD_CORRECT.answer.txt,a4650a5ac11774c35411138a63c15cafa51cb2f5,3c3805760544c94cad4fc7a3437f1b48c058533fbdde3e8cafe60ecfa8d682f4,3c3805760544c94cad4fc7a3437f1b48c058533fbdde3e8cafe60ecfa8d682f4
```

Confirms: `emitted_sha256=3bee1769…`, `audit_sha256=f6397ed4…`, `matches=no`.

### 1.2 Memory (step 2) — verbatim `free -g` before the run

```
total        used        free      shared  buff/cache   available
Mem:             125          75          47           0           3          49
Swap:            125          86          38
```

Available = 49 GiB ≥ 3 × 12 GiB = 36 GiB → the memory rule permits the run.

### 1.3 Other prerequisites

- Project volume `/mnt/1tb_kingston`: 82 G available (94% used); ≥ 3 GB kept free.
- `.bench/hol-light-stamp3`, `.bench/s2n-bignum`, `.bench/problems.json`,
  `.bench/xcii34/gen`, `target/debug/adjudicate`, `target/debug/emit` all present.
- Approved/expected conclusion for ARM madd (from `research/axis-a/expected-statements.csv`,
  not from any proof file):
  `de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc`
- Artifact binding (`research/axis-a/artifact-bindings.csv`):
  `.bench/s2n-bignum/arm/generic/bignum_madd.o`,
  sha256 `efbcd67b4041a2d4e909c13558ee06449f4f7b5342ddf151efcbd4ece817d32f`.

## 2. Command (step 3) — verbatim, one process, capped

```
tools/cap.sh --timeout 2400 12G -- python3 tools/re_adjudicate.py --current-artifact --tasks arm.bignum_madd.BIGNUM_MADD_CORRECT --force --out-dir research/axis-a/observations --cap 12G --timeout 2400
```

The driver reconstructs the recorded emitter command, emits the current answer,
and runs `tools/sealed_capture.sh` (which itself wraps every compile and the
kernel run in `tools/cap.sh`). No second HOL process ran.

### 2.1 Decisive stdout (verbatim)

```
=== free -g ===
total        used        free      shared  buff/cache   available
Mem:             125          75          47           0           3          49
Swap:            125          86          38
=== arm.bignum_madd.BIGNUM_MADD_CORRECT
  $ /mnt/1tb_kingston/Tekmerion/tools/sealed_capture.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm --statement research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/statement.txt --library-dir /mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen --answer research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/answer.fed --cap 12G --timeout 2400 --workdir /mnt/1tb_kingston/Tekmerion/.bench/x364/capture/arm__bignum_madd__BIGNUM_MADD_CORRECT
  bound_observation arm.bignum_madd.BIGNUM_MADD_CORRECT
    K_proof 068dc94df8a173123880d40f959711dbf0531b7bf2cf883f5467b2ad08216856
    K_construction 8f16abe2d752fc9145fd002dfe14a5a6e3e83e84c5a1d8a1c6c44d8eb0aee873
    K_observation 2bb915d42f2ece0ee18618e5eee9a1592af55198201819dbfccefb9a7e193b2c
    engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
  admitted 1
=== summary
admitted arm.bignum_madd.BIGNUM_MADD_CORRECT
this_run 1
index processed 256 admitted 223 refused 33
wrote research/axis-a/observations/index.json
cap.sh: group=3264088 rc=1 sampled_group_peak_rss_kb=153972 max_process_vmhwm_kb=189904
```

### 2.2 Kernel verdict lines (verbatim, from the captured transcript/log)

`verdict.transcript.gz`:

```
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=efbcd67b4041a2d4e909c13558ee06449f4f7b5342ddf151efcbd4ece817d32f
===CLOSED===
```

`capture.log.gz`:

```
===EXEC CTOR=== ctor=ARM_MK_EXEC_RULE retried=0
cap.sh: group=3264671 rc=0 sampled_group_peak_rss_kb=206644 max_process_vmhwm_kb=206644
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

The inner proof cap fired at neither limit: 206644 KB (~202 MiB) peak, far under 12 GiB.

### 2.3 On the wrapper `rc=1`

The outer `tools/cap.sh` line reports `rc=1`, but this is **not** a refusal of the
ARM task. `tools/re_adjudicate.py` returns `0 if refused == 0 else 1` over the
**whole persisted index** (line 1074), and the index carries 33 pre-existing
refusals among 256 indexed tasks (223 admitted / 33 refused). `this_run 1` and
`admitted arm.bignum_madd.BIGNUM_MADD_CORRECT` show the ARM task itself was
admitted. The task was not refused and the cap did not fire.

## 3. Standalone admission (step 4) — verbatim

Note: the shipped tool writes **`observation.json`**, not `bound-observation.json`;
`bound-observation.json` does not exist in the record directory. Admission was run
on the actual record file:

```
python3 tools/evidence_dimensions.py --admit-observation research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
```

Output (verbatim):

```
bound_observation arm.bignum_madd.BIGNUM_MADD_CORRECT
  K_proof 068dc94df8a173123880d40f959711dbf0531b7bf2cf883f5467b2ad08216856
  K_construction 8f16abe2d752fc9145fd002dfe14a5a6e3e83e84c5a1d8a1c6c44d8eb0aee873
  K_observation 2bb915d42f2ece0ee18618e5eee9a1592af55198201819dbfccefb9a7e193b2c
  engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
admitted 1
rc=0
```

`--admit-observation` dispatches to the read-only `check_bound_observation`
(`tools/evidence_dimensions.py:7308`); it does not write any evidence table.
`research/axis-a/evidence-dimensions.csv` sha256 was
`c1ab80f422d842d88aec6d4b1b5a38ac8ecc05cd52d3ad4185be51faa6de16f9` both before and
after this receipt's work — unchanged by this task.

## 4. Bound-observation key fields (step 5) — verbatim

From `research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json`
(schema `bound-observation/v1`):

```
task                        = arm.bignum_madd.BIGNUM_MADD_CORRECT
observation.status          = checked
verdict.status              = checked
verdict.conclusion_sha256   = de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc
verdict.object_sha256       = efbcd67b4041a2d4e909c13558ee06449f4f7b5342ddf151efcbd4ece817d32f
verdict.theorem             = BIGNUM_MADD_CORRECT
verdict.nhyps (hyp)         = 0
verdict.nfrees (frees)      = 0
verdict.axiom_mask_ids      = [1, 2, 3]
verdict.kernel_exit         = 0
verdict.adjudicator_exit    = 0
certificate.origin          = current-emission
certificate.bytes           = 123568
certificate.emitted.sha256  = 3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
certificate.audit_answer    = f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
certificate_supersedes.claim= E11.60.1-current-artifact
keys.K_proof                = 068dc94df8a173123880d40f959711dbf0531b7bf2cf883f5467b2ad08216856
keys.K_construction         = 8f16abe2d752fc9145fd002dfe14a5a6e3e83e84c5a1d8a1c6c44d8eb0aee873
keys.K_observation          = 2bb915d42f2ece0ee18618e5eee9a1592af55198201819dbfccefb9a7e193b2c
transcript.sha256           = 579493b2dbb326180b4f133452462ba1040c4d9f8e3a1e9dfb3979ba23b49a39
```

Independent byte check of the fed certificate:

```
emitted.answer  123568 3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
answer.fed      123568 3bee1769f794691b25f6fe0892ae4bb8393406edfc7ec4e146bd98b47ae58d2f
```

The answer actually fed to the kernel is the **current** 123568-byte emission
`3bee1769…`. The audited 123653-byte `f6397ed4…` bytes were **not** re-emitted;
they appear only as the recorded historical digest in
`certificate.audit_answer_sha256` and `certificate_supersedes`.

### 4.1 Conclusion vs. the approved/fenced conclusion

- Kernel conclusion: `de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc`
- Approved/expected statement digest: `de78735c9a0c61fe4cbfbc91739a4eff110fc73bf0b56b1b59010f13b3aee2dc`

They are **identical**. The current answer and the audited answer prove the same
approved conclusion for the same object; only the emitted certificate bytes differ.

## 5. Supersession boundary (required statement)

This is a **current-emission supersession** of the audited `f6397ed4…` ARM
`bignum_madd` answer for the **same statement and the same object**
(`.bench/s2n-bignum/arm/generic/bignum_madd.o`, `efbcd67b…`). It is **not a new
benchmark row and does not change coverage**. It records only that the current
emitter's different certificate was independently checked by the kernel to the
same approved conclusion (claim `E11.60.1-current-artifact`).

## 6. What was and was not done

Done (all writes by the shipped tools):
- `research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/` re-captured
  under `--force` by `tools/re_adjudicate.py` (answer.fed, emitted.answer,
  capture.log.gz, emit.log, observation.json, run/*, verdict.transcript.gz).
- `research/axis-a/observations/index.json` updated by the tool.

Not done (forbidden or deferred):
- `research/axis-a/evidence-dimensions.csv` was **not** rewritten (sha unchanged).
- No JSON/CSV was hand-edited. No `src/` change. No README/CHANGELOG/TODO change.
- The frozen descriptor was not touched. No evidence was deleted.
- No commit and no push.

Note: under `--force` the previously committed audited-answer `observation.json`
for this task (which recorded `f6397ed4…`, 123653 B) is replaced in the working
tree by the current-emission supersession record. The historical audited digest is
preserved verbatim inside the new record
(`certificate.audit_answer_sha256 = f6397ed4…`,
`certificate_supersedes.historical_audit_answer_sha256 = f6397ed4…`), and the
prior record remains recoverable from git history. This is the intended
current-artifact supersession mechanism, not a deletion of evidence.

## 7. `git status --short` after the run (verbatim)

```
 M research/axis-a/construction-records/hand-choices.csv
 M research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
 M research/axis-a/current-emission.csv
 M research/axis-a/evidence-dimensions.csv
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/answer.fed
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/capture.log.gz
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/emit.log
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/emitted.answer
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/run/manifest.attempt1.txt
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/run/manifest.txt
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/run/sealed.ml
 M research/axis-a/observations/arm__bignum_madd__BIGNUM_MADD_CORRECT/verdict.transcript.gz
 M research/axis-a/observations/index.json
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/capture.log.gz
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
 D research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/manifest.txt
 M research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/sealed.ml
 M tools/evidence_dimensions.py
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/emit.log
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/emitted.answer
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/manifest.attempt1.txt
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/verdict.transcript.gz
?? research/receipts/xcii478-current-identity-audit.json
?? research/receipts/xcii478-fresh-current-identity.md
?? research/receipts/xcii479-census-rebind.md
?? research/receipts/xcii480-arm-current-adjudication.md
?? tools/emission_census.py
```

For clarity: the `current-emission.csv`, `evidence-dimensions.csv`,
`construction-records/*`, `tools/evidence_dimensions.py`, and
`x86__bignum_madd…` modifications, and the `xcii478`/`xcii479`/`emission_census.py`
untracked files, **pre-existed this session**. This task added only the ARM
observation-dir changes, the `index.json` update, and this receipt.

## 8. Boundary / honesty notes

- The ARM current answer `3bee1769…` is now kernel-checked (`status=checked`,
  `hyp=0`, `frees=0`, `axiom_mask=1,2,3`, kernel rc 0, adjudicator rc 0) against the
  approved statement (`de78735c…`) and the recorded object (`efbcd67b…`).
- The x86 original answer (`ac6c4c0e…`) is unaffected and not touched here.
- No admission table was updated; the next step is to fold this bound observation
  into `research/axis-a/evidence-dimensions.csv`.
- All numbers above are copied from command output or record files; none is
  hand-typed or inferred.
