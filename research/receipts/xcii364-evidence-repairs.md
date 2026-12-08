# XCII.364 — evidence repairs: Windows entry objects and the Montgomery step-range route

**Date:** 2026-12-08 (UTC)
**Repo:** `/mnt/1tb_kingston/Tekmerion`
**Branch:** `staging`, base HEAD `db32982` (no commit, no push in this task)

This receipt covers two repairs and one refusal. It is scoped to measurement:
every count below is copied from a command output in this receipt. No target's
upstream proof file was read or loaded into a capture (`sealed_capture.sh`
reported `upstream_proof=… read=no` for every capture run here).

---

## 0. Resource gate and environment

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          23          92           0          10         102
Swap:            125          27          97
$ df -h . | tail -1
/dev/nvme1n1p1  1.3T  1.2T  118G  91% /mnt/1tb_kingston
```

Every build and every emitter run went through `tools/cap.sh` (8 G for the
build and the golden suite, 12 G for the captures). Captures ran one at a time.

---

## 1. The four `*_WINDOWS` comparison tasks — diagnosis and refusal

**Tasks:** `x86.bignum_{ge,gt,le,lt}.BIGNUM_{GE,GT,LE,LT}_WINDOWS_CORRECT`.

### 1.1 What the emitter emits

The emitter selects the Windows object itself. `word_object` strips `_windows`
and looks for `<stem>.obj`, so the emitted answer for `BIGNUM_GE_WINDOWS_CORRECT`
is built against `.bench/s2n-bignum/x86/generic/bignum_ge.obj` and the offsets
in it are the Win64 trimmed offsets:

```
$ target/debug/emit_x86 --task x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT --mode answer --out /tmp/ge_win_now.answer
ROUTE_REASON reason=compare-close relation=Ge arch=x86 phases=4 pad=[false, true, false, true] exits=[70, 123] windows=true entry=0xe
wrote /tmp/ge_win_now.answer mode=answer task=x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT entry=0 last=21 neg=false accumulate=[] bytes=14206
```

The statement is the Win64 statement: entry `pc+0xe` (trimmed `xor r8,r8`),
exits `pc+0x46` / `pc+0x7b` (the two `pop rsi` epilogue entries). Those are
exactly `.obj` trimmed addresses; the SysV `.o` has neither a prologue nor those
epilogue entries.

### 1.2 The obstruction is the artifact binding, not the answer

`research/axis-a/artifact-bindings.csv` binds each of the four tasks to the
**SysV `.o`**, and `sealed_capture.sh` builds `<base>_windows_tmc` from that
bound object:

```
x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_ge.o,a5776423d82b8878c7aa83a241f83ef0eb56d449fbf5c4fbe5aed5bd80157269,…
```

The two objects are not the same code:

```
$ sha256sum .bench/s2n-bignum/x86/generic/bignum_ge.o .bench/s2n-bignum/x86/generic/bignum_ge.obj
a5776423d82b8878c7aa83a241f83ef0eb56d449fbf5c4fbe5aed5bd80157269  …/bignum_ge.o
e2a86600bba233256d79efb8fa358ab81ff1b1a53608147113268fe5733eea07  …/bignum_ge.obj
$ stat -c '%n %s' …/bignum_ge.o …/bignum_ge.obj
…/bignum_ge.o 1448
…/bignum_ge.obj 1496
```

In the trimmed `.o`, `0xe` is the `je` of the core comparison (a conditional
branch), and `0x46`/`0x7b` are not epilogue entries. The capture therefore fails
on the first conditional step:

```
Stepping to state s1
Stepping to state s2
Failed after (user) CPU time of 1.60000000022e-05: Failure("X86_CONV: can't find `read RIP .. = ..` from ths")
===TACTIC EXCEPTION===
```

Running the *same emitted answer* against the `.obj` it was built for closes:

```
$ tools/sealed_capture.sh … --object .bench/s2n-bignum/x86/generic/bignum_ge.obj …
===VERDICT=== status=checked theorem=BIGNUM_GE_WINDOWS_CORRECT
  conclusion_sha256=720a10b37155e321af528c8d389ccc46d78f76e375653ee4830eaf8ad9744c2b
  hyp=0 frees=0 axiom_mask=1,2,3
  object_sha256=e2a86600bba233256d79efb8fa358ab81ff1b1a53608147113268fe5733eea07
===CLOSED===
```

That second run is refused by the adjudicator only on the independent object
digest (`ObjectMismatch { expected: "a577…", found: "e2a8…" }`), because the
binding names the `.o`.

**Conclusion.** The emitted Windows answer already matches the statement's
entry PC and reaches a checked, hypothesis-free verdict against the object the
statement describes. No emitter change was made: the only sound repair is to
correct `artifact-bindings.csv` to the `.obj` for these four rows, which is
outside this brief's permitted writes. They remain refused, with the exact
obstruction recorded here. We did not use, and did not need, an upstream
target-local helper.

---

## 2. The seven no-route Montgomery tasks — parser/builder repair

**Tasks:** `arm.bignum_montmul_p384_alt.{AMONTMUL,MONTMUL}`,
`arm.bignum_montsqr_p384_alt.MONTSQR`,
`x86.bignum_montmul_p256_alt.{AMONTMUL,MONTMUL}`,
`x86.bignum_montmul_p521_alt.MONTMUL`,
`x86.bignum_montsqr_p521_alt.MONTSQR`.

### 2.1 Diagnosis

All seven select the conclusion-based Montgomery route and then fail in
`emitted_accumulate_calls`, the contract parser that runs on the rendered tactic
before it is serialised. Three distinct legitimate upstream call shapes were
unparsed:

1. **ARM p384 `_alt` (three tasks).** The ported close emits
   `(allpairs (fun i j -> 16 * i + j) (0--5) [ … ] @ (lo--hi))` as the
   accumulate set. The parser's `parse_interval_prefix` saw `(allpairs …)` and
   reported `no numeric '(lo--hi)' accumulate range`.
2. **x86 p256 `_alt` (two tasks).** The close uses the upstream
   `X86_GEN_ACCSTEPS_TAC (fun _ -> …) EXEC (1--149) (1--149)` form. The parser
   stopped at the leading tactic thunk and reported
   `unrecognised ACCSTEPS_TAC execution constant ""`.
3. **x86 p521 `_alt` (two tasks).** The close uses a single hand-checked step
   as a list, `X86_ACCSTEPS_TAC EXEC [424] [424]` (and `[310] [310]` for the
   square). The parser required a `(lo--hi)` simulation interval and reported
   `no numeric '(lo--hi)' simulation interval after the accumulate set`.

The three shapes are selected structurally (`MontIdiom`, limb count, operation,
`almost`), never by a task id.

### 2.2 Fix (all in `src/tools/emit.rs`)

* **Builder.** The three ARM p384 templates now spell the `allpairs` set as the
  explicit numeric list it denotes. `anums` is used only as a membership test
  by `ARM_ACCSTEPS_TAC`, so the desugaring is exact. Multiply product range:
  67 steps, `153 … 252`; square range: 67 steps, `97 … 196`.
* **Parser.** `emitted_accumulate_calls` now skips a leading parenthesised
  tactic-function thunk when it is not a numeric interval
  (`skip_tactic_thunk`, balanced-parenthesis scan with backtick terms opaque).
  `parse_simulation_interval` now accepts a contiguous `[n]`/`[n;m;…]` step
  list as the closed interval it denotes; a non-contiguous list is still
  refused.

Unit tests added in `src/tools/emit.rs`:

* `a_generated_accumulator_call_skips_the_preprocess_thunk`
* `a_single_step_list_interval_is_parsed_as_its_closed_range`
* `the_repaired_p384_montgomery_range_parses_to_its_numeric_set`

Measured test run:

```
$ tools/cap.sh 8G -- cargo test --offline --lib -- backend_tests
test result: ok. 35 passed; 0 failed; 0 ignored; 0 measured; 673 filtered out
```

### 2.3 What closed and what did not

The four x86 tasks now emit and admit:

```
x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT  admitted
x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT  admitted
x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT  admitted
x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT  admitted
```

Each capture recorded `CheckedVerdict … hyp=0 frees=0 mask=[1, 2, 3]` and
`sealed: ADMITTED`. The four used the structural x86 constructor retry
(`X86_MK_CORE_EXEC_RULE retried=1`), the same rule used by the other x86
Montgomery captures.

The three ARM p384 tasks now emit, but the ported close references an undefined
`mmlemma`:

```
Error: Unbound value mmlemma
  RULE_ASSUME_TAC(fun th -> try MATCH_MP mmlemma th with Failure _ -> th)
```

`mmlemma` is a target-local real-number lemma defined in the target's own
upstream proof file. Supplying it here would require reading that file, which
this brief forbids, so these three are refused with the exact obstruction and
not patched.

---

## 3. Emission census

The census was rebuilt over all 255 `official_accepted` rows with the repaired
debug emitters, using the same method as XCII.349 (the recorded command per
row, `--spent --spent-manifest .bench/xcii39/spent-union.json` for the 60
held-out tasks):

```
$ tools/cap.sh 8G -- python3 /tmp/sweep_census.py
rows 255 yes 211 no 44
arm emitter c31578c0bfdc757d5623f1014b0461cdbd140d67bed7125861bd9294ed4aa3c6
x86 emitter 1f7170b5f742eb0a655f63d87d4b3a59e0618c0fea5f58c91954b2825e738271
```

The 248 rows that were in the previous census are unchanged: a per-task compare
against `HEAD:research/axis-a/current-emission.csv` gives
`old rows 248 changed emitted 0`. The seven new rows are all `matches = no`
(their audited answer is the historical one, which the repaired emitter does not
reproduce):

```
ADD arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT cedd63fb3727 no
ADD arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT a0c35c3bebba no
ADD arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT 43b39f76d745 no
ADD x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT ed01a350fc97 no
ADD x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT 70a892a0dd3d no
ADD x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT a6e6b835314a no
ADD x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT 87392c39fa20 no
```

Golden suite (task 4). The repaired tasks are not in the golden corpus; the
non-Windows goldens are byte-identical:

```
$ tools/cap.sh --timeout 3000 8G -- cargo test --offline --test tools_emit
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

---

## 4. Re-adjudication (one task at a time, 12 G)

```
$ tools/cap.sh 12G -- python3 tools/re_adjudicate.py --current-artifact --force --cap 12G \
    --timeout 1800 --tasks <the seven tasks>
```

Result:

```
admitted x86.bignum_montmul_p256_alt.BIGNUM_AMONTMUL_P256_ALT_CORRECT
admitted x86.bignum_montmul_p256_alt.BIGNUM_MONTMUL_P256_ALT_CORRECT
admitted x86.bignum_montmul_p521_alt.BIGNUM_MONTMUL_P521_ALT_CORRECT
admitted x86.bignum_montsqr_p521_alt.BIGNUM_MONTSQR_P521_ALT_CORRECT
refused  arm.bignum_montmul_p384_alt.BIGNUM_AMONTMUL_P384_ALT_CORRECT  capture-refused:rc=1: Error: Unbound value mmlemma
refused  arm.bignum_montmul_p384_alt.BIGNUM_MONTMUL_P384_ALT_CORRECT   capture-refused:rc=1: Error: Unbound value mmlemma
refused  arm.bignum_montsqr_p384_alt.BIGNUM_MONTSQR_P384_ALT_CORRECT   capture-refused:rc=1: Error: Unbound value mmlemma
this_run 7
index processed 255 admitted 218 refused 37
wrote research/axis-a/observations/index.json
```

---

## 5. Regenerated evidence tables and strict admission

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations \
    --inventory-policy relative-to-recorded-inventory --require-resolver
rows 255
current_emission_rows 255
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=44 unknown=0
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=255 no=0 unknown=0
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=255 no=0 unknown=0
evidence_key: available=218 unavailable=37
proof_key: available=218 unavailable=37
construction_key: available=218 unavailable=37
observation_key: available=218 unavailable=37
collection_key: unknown reason=unavailable-observation-key n=255 type=ordered-log
evidence_key_admitted 218 refused 37
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=218 unavailable=0 current_artifact_superseded=29
freeze_authenticity: yes
bindings: statement=255/255 executable=255/255 certificate=240/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 kernel=218/255 engine=218/255 configuration=218/255 ledger=255/255 observation=255/255 transcript=218/255 verdict=255/255
```

Strict admission of the bound records:

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 218
admitted 218
refused 0
engine_live_bytes mismatch=214 unknown=0 (construction pin retained; not a K_proof input)
```

The 37 tasks without a bound record are refusals, so the strict-record pass
cannot admit them. The index records the same split: **255 processed, 218
admitted, 37 refused**.

### 5.1 The new bound total and per-category refusals

**Bound total: 218 / 255** (101 ARM + 117 x86). This is not 255/255.

The 37 refusals fall into two measured categories:

| category | count | tasks / reason |
| --- | ---: | --- |
| target-local theorem or tactic absent from the allowed environment | **33** | 30 pre-existing `Unbound value` refusals (`BIGNUM_FROMBEBYTES_4_CORRECT`, `ADK_36_TAC`, `lemma1`, `p256k1redlemma`, …) plus the 3 ARM p384 `_alt` Montgomery closes that reference `mmlemma` |
| Windows comparison object binding | **4** | `x86.bignum_{ge,gt,le,lt}…_WINDOWS_CORRECT`; binding names the SysV `.o`, statement/answer describe the Win64 `.obj`; the answer closes against `.obj` (see §1) |

There are **0** "no emission route" refusals: the seven Montgomery tasks now
emit.

Of the 44 audited answers the current emitter no longer reproduces,
**29** were re-adjudicated from the current emission and admitted under claim
E11.60.1 (the historical replay row is unchanged) and **15** still need a
target-local helper; all 15 are among the 44 `construction = transplanted:*`
rows.

---

## 6. Documents updated

`research/CLAIMS.md` and `README.md` were updated only where the numbers above
changed: exact reproducibility (211 yes / 44 no / 0 unknown over 255 census
rows), the composite key split (218 / 37), the bound-observation total and
refusal categories, and the byte-authenticity certificate count (255 yes / 0
unknown). No claim of 255/255 was made.

---

## 7. No commits

Nothing was committed or pushed. The working-tree diff is reported below; the
four `.bench` capture workdirs and the sweep output are git-ignored. The
`research/axis-a/observations/**` changes are the new/updated records written by
`tools/re_adjudicate.py` for the seven repaired rows.

---

## 8. Follow-up: the four Windows artifact bindings corrected

§1 diagnosed the four `*_WINDOWS` comparison refusals as a **binding** defect:
the emitted answer is built against the Win64 `.obj` and closes there, while
`research/axis-a/artifact-bindings.csv` bound the tasks to the SysV `.o`. This
follow-up was authorised to correct exactly those four rows.

### 8.1 Binding rows

Verified before editing (file exists, 1496 bytes, hash matches):

```
$ for s in ge gt le lt; do sha256sum .bench/s2n-bignum/x86/generic/bignum_$s.obj; stat -c %s .bench/s2n-bignum/x86/generic/bignum_$s.obj; done
e2a86600bba233256d79efb8fa358ab81ff1b1a53608147113268fe5733eea07  1496  .bench/s2n-bignum/x86/generic/bignum_ge.obj
a1b554a8a201d5777f30d89009eb21d322c5bdb09a327570b12982e69da829f8  1496  .bench/s2n-bignum/x86/generic/bignum_gt.obj
4cf413fe64bf1c1119deb236095fe1d298be755298b48c896ebd83834d59326e  1496  .bench/s2n-bignum/x86/generic/bignum_le.obj
99bc5625ceb7c989dc3f5fc92ecee5db5935a269501516b39aedbc03d5f81cd5  1496  .bench/s2n-bignum/x86/generic/bignum_lt.obj
```

Exactly four rows changed (path, digest, and derivation command):

```
x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_ge.obj,e2a86600bba233256d79efb8fa358ab81ff1b1a53608147113268fe5733eea07,sha256sum .bench/s2n-bignum/x86/generic/bignum_ge.obj
x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_gt.obj,a1b554a8a201d5777f30d89009eb21d322c5bdb09a327570b12982e69da829f8,sha256sum .bench/s2n-bignum/x86/generic/bignum_gt.obj
x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_le.obj,4cf413fe64bf1c1119deb236095fe1d298be755298b48c896ebd83834d59326e,sha256sum .bench/s2n-bignum/x86/generic/bignum_le.obj
x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT,.bench/s2n-bignum/x86/generic/bignum_lt.obj,99bc5625ceb7c989dc3f5fc92ecee5db5935a269501516b39aedbc03d5f81cd5,sha256sum .bench/s2n-bignum/x86/generic/bignum_lt.obj
```

No other binding row changed, and no emitter byte changed.

### 8.2 Re-adjudication

```
$ tools/cap.sh 12G -- python3 tools/re_adjudicate.py --current-artifact --force --cap 12G \
    --timeout 1800 --tasks \
      x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT \
      x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT \
      x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT \
      x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT
```

```
admitted x86.bignum_ge.BIGNUM_GE_WINDOWS_CORRECT
admitted x86.bignum_gt.BIGNUM_GT_WINDOWS_CORRECT
admitted x86.bignum_le.BIGNUM_LE_WINDOWS_CORRECT
admitted x86.bignum_lt.BIGNUM_LT_WINDOWS_CORRECT
this_run 4
index processed 255 admitted 222 refused 33
wrote research/axis-a/observations/index.json
```

Each observation records `status=checked`, `hyp=0 frees=0`, `axiom_mask=[1,2,3]`,
and the Win64 object digest (e.g. ge `object_sha256=e2a86600…`, matching the
binding and the artifact record).

### 8.3 Regenerated evidence and strict admission

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations \
    --inventory-policy relative-to-recorded-inventory --require-resolver
rows 255
current_emission_rows 255
currently_reproducible: yes=211 no=44 unknown=0
currently_admissible: yes=255 no=0 unknown=0
evidence_key: available=222 unavailable=33
proof_key: available=222 unavailable=33
construction_key: available=222 unavailable=33
observation_key: available=222 unavailable=33
evidence_key_admitted 222 refused 33
bound_observations: used=222 unavailable=0 current_artifact_superseded=29
certificate_unavailable 15 transplanted 44 sets_equal=False subset_of_transplanted=True
bindings: statement=255/255 executable=255/255 certificate=240/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 kernel=222/255 engine=222/255 configuration=222/255 ledger=255/255 observation=255/255 transcript=222/255 verdict=255/255
```

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
refused 0
engine_live_bytes mismatch=214 unknown=0 (construction pin retained; not a K_proof input)
```

**New bound total: 222 / 255** (101 ARM + 121 x86). The 33 remaining refusals
are all target-local-helper obstructions (30 pre-existing plus the 3 ARM p384
`_alt` Montgomery closes that reference an undefined `mmlemma`). There are **0**
Windows refusals and **0** no-emission-route refusals. The 33 target-local
refusals were not touched.

This supersedes only §1's "remain refused" conclusion. §1's diagnosis stands:
the emitted answer already entered at `pc+0xe` and closed against the `.obj`;
the binding was the sole defect.
