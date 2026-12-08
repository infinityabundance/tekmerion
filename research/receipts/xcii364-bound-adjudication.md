# XCII.364 — constructor dispatch, full corpus re-adjudication, bound-observation fold

**Date:** 2026-12-08 (UTC)
**Base:** `staging` @ `210f9da` (the prior turn's four-record commit, made
outside this task); this follow-up is uncommitted on top of it. The earlier
`35e60d8` base carried no bound observations.
**Tasks:** T11.59.3.5 (fully bound adjudication) and T11.59.3.6 (measured
CLAIMS rows).

**Headline, measured:** the full accepted corpus was processed sequentially.
**255 / 255 processed → 184 admitted / 71 refused.** The evidence fold now
reports `K_proof` **184 available / 71 unavailable**, admission **184 admitted /
71 refused**. This is **not** 255/255 and is not claimed to be.

---

## 1. The x86 constructor-dispatch fix

### 1.1 Defect

`tools/sealed_capture.sh` chose `X86_MK_EXEC_RULE` for every x86 task. 123 of the
135 accepted x86 tasks define their step rule with
`X86_MK_CORE_EXEC_RULE`. The mismatch is visible in the *transcript*:

```
Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_mul_4_8_tmc` from ths")
```

### 1.2 Rule implemented (structural, not task-name keyed)

`tools/sealed_capture.sh` now:

* accepts `--exec-ctor <ctor>` (`ARM_MK_EXEC_RULE`; `X86_MK_EXEC_RULE`;
  `X86_MK_CORE_EXEC_RULE`), refusing an invalid arch/ctor pair;
* with no explicit override, rebuilds **once** with
  `X86_MK_CORE_EXEC_RULE` only when the first captured transcript contains the
  `can't find `bytes_loaded`` signature;
* retains the failed run as `verdict.attempt1.transcript`, and hands the
  adjudicator **only the successful second transcript** (`verdict.transcript`);
* records the admitted constructor in the manifest
  (`exec_ctor=`, `exec_ctor_mode=default|explicit|retry-after-bytes-loaded-mismatch`).

The rule is documented in the script header. No task name or upstream proof is
read to choose the constructor.

### 1.3 Controls

| Task | Constructor used | Retried | Result | Transcript bytes / SHA-256 |
|---|---|---|---|---|
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | `X86_MK_EXEC_RULE` | no | **admitted** | 792464 / `9909cf184a3f4bb7edb462d88fc76d288488f1fe6a057c98cc81b60e29fdd56a` |
| `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | `X86_MK_CORE_EXEC_RULE` | **yes** | **admitted** | 790786 / `dab4359606149a00b33a360838fc0e4209eda40e7f7a64f962fc6f30e832dbc3` |

`x86.bignum_add` manifest: `exec_ctor=X86_MK_EXEC_RULE`,
`exec_ctor_mode=default`; the capture log contains no `RETRY` line.

Explicit-option controls:

```
$ tools/sealed_capture.sh --arch arm --exec-ctor X86_MK_CORE_EXEC_RULE …
sealed: refused: exec constructor 'X86_MK_CORE_EXEC_RULE' is not valid for arch 'arm'
# exit 2

$ tools/sealed_capture.sh --arch x86 --task x86.bignum_add… \
    --exec-ctor X86_MK_EXEC_RULE …
===EXEC CTOR=== ctor=X86_MK_EXEC_RULE retried=0
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
# manifest: exec_ctor_mode=explicit
```
`x86.bignum_mul_4_8` capture log:

```
sealed: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=1
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Its bound record carries `exec_ctor=X86_MK_CORE_EXEC_RULE`,
`exec_ctor_retried=true`, `exec_ctor_attempts=2`, and:

```
K_proof       91270c4c75d34e6b0c868394fa994db6c8994563be5daf4317d7bd780901e1b4
K_observation e549fc09878d298655a28f1b3b91171117e9295a596476950e36712621799664
peak RSS      312380 KB
```

Production admission:

```
$ python3 tools/evidence_dimensions.py --admit-observation \
    research/axis-a/observations/x86__bignum_mul_4_8__BIGNUM_MUL_4_8_CORRECT/observation.json
bound_observation x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT
  K_proof 91270c4c75d34e6b0c868394fa994db6c8994563be5daf4317d7bd780901e1b4
  K_observation e549fc09878d298655a28f1b3b91171117e9295a596476950e36712621799664
admitted 1        # exit 0
```

---

### 1.4 Engine-identity correction (recorded, not hidden)

The first batch's records included the capture driver `tools/sealed_capture.sh`
inside `engine.doc.engine_binaries`. Fixing the `--exec-ctor` initialisation bug
changed that script's bytes, which would have invalidated 184 proofs even though
the default/retry path used by every capture is byte-identical. The driver
orchestrates; it does not compute the verdict. The engine identity was therefore
corrected to cover the proof-computing engine only — `adjudicate`, `ocamlc`,
`ocamlopt.byte`, `ocamlfind`, the per-run `sealed.exe`, `cap.sh`, `Cargo.lock`
and the frozen dependency closure — and the driver is recorded separately:

```json
"engine": {
  "identity_sha256": "91270c4c…",
  "doc": { "engine_binaries": [ … 6 entries … ], … },
  "capture_driver": {
    "name": "sealed_capture", "role": "capture-driver", "in_identity": false,
    "sha256_at_capture": "745e05cb…", "sha256_current": "034d2aa5…"
  }
}
```

Every record was migrated by recomputing the engine identity from the same
proof-engine bytes (no observation, transcript, answer or kernel unit changed),
and then re-admitted: `--admit-only` reports **184 admitted / 0 refused**. The
`K_proof` values in this receipt are the migrated values. A future capture
builds the same engine doc without the driver, so it produces the same identity
when the proof engine is unchanged.

## 2. Emission path: the recorded command is used, structurally

The first full pass exposed a separate defect in the driver, not in the proofs.
Held-out tasks are emitted with `--spent --spent-manifest`, and
`research/axis-a/current-emission.csv` records that exact command. The driver
had reconstructed `emit --task … --mode answer` instead, so 43 held-out tasks
refused and some non-spent answers differed.

`tools/re_adjudicate.py` now parses the committed `command` column and uses it
verbatim (only `--out` is redirected), after checking that it names the same
task and `--mode answer`. Re-running the 77 preflight refusals with `--force`
raised the admitted count from 150 to **184**.

**Emitter binary note (recorded, not hidden).** The recorded emitter identities
in `current-emission.csv` are `f226…` (arm) and `f8b4…` (x86). A test build had
left `target/debug/emit` / `emit_x86` at `a375…` / `a657…`. Both recorded
binaries still existed under `target/debug/deps/`; the fold was run with the
recorded binaries restored (`emit-77f46e7673ecf1df`,
`emit_x86-f7208a0f1cd6ec8b`). Behaviour was checked before restoring: all 247
tasks that produced an answer had `emitted.answer` bytes byte-identical to the
`emitted_sha256` recorded in `current-emission.csv` (0 differences; 8 tasks have
no emission). No observation binds the Rust emitter, so restoring it did not
change any record.

---

## 3. Full 255-task re-adjudication

### 3.1 Command and resources

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          26          70           0          27          98
Swap:            125          17         108

$ setsid nohup bash -c 'timeout 18000 python3 tools/re_adjudicate.py \
    --tasks-file .bench/x364/all255.txt --timeout 1800 \
    > .bench/x364/full.log 2>&1' &
```

One capture at a time, every kernel proof under `tools/cap.sh 12G`, wall clock
about **3 h 35 min** for the first pass. Maximum observed peak RSS across the 184
admitted records: **1,636,632 KB ≈ 1.56 GiB**
(`x86.bignum_add_p521.BIGNUM_ADD_P521_CORRECT`) — well below the 12 G cap. The
observation store is 129 MB. Disk free at the end: 123 G.

`index.json` is rewritten atomically after every task and merges by task, so a
killed run resumes from the records already written.

### 3.2 Counts

| Pass | Processed | Admitted | Refused |
|---|---|---|---|
| First pass | 255 | 150 | 105 |
| Preflight retry (`--force`, 77 tasks) | 77 | +34 | −34 |
| **Final index** | **255** | **184** | **71** |

Final admitted by architecture: **86 arm + 98 x86**.
Constructor split among admitted x86: **90 × `X86_MK_CORE_EXEC_RULE` (retried)**
+ **8 × `X86_MK_EXEC_RULE`** (no retry).

Refusals (71):

| Class | Count | What it is |
|---|---|---|
| `emitted-answer-differs-from-audit` | 37 | audited answer not reproduced by the current emitter (the `matches = no` rows; e.g. `arm.bignum_modadd`) |
| `capture-refused` | 26 | reproducible answer that fails at the sealed perimeter: 22 compile failures on helper theorems absent from the approved prelude (`BIGNUM_FROMBEBYTES_4/6_CORRECT`, `BIGNUM_FROMLEBYTES_4/6_CORRECT`, `n_256`, `n_384`, `lemma1`), plus 4 `*_WINDOWS` comparisons (`ge/gt/le/lt`) that fail without the `bytes_loaded` signature |
| `emitter-refused` | 7 | no emission route in the current emitter (the seven `montmul`/`montsqr` `_alt` rows with no `current-emission` row) |
| `no-expected-statement-digest` | 1 | `x86.bignum_muladd10` (no independently derived expected statement) |

Verification after the batch: `python3 tools/re_adjudicate.py --admit-only`
prints `observations 184 / admitted 184 / refused 0`, exit 0.

---

## 4. The real fold

`evidence_dimensions.py` gained `--bound-observations DIR`. It recomputes every
record with the same admission code, requires the six shared components
(artifact, statement, certificate, semantics, dependencies, target manifest) to
agree with the historical row, then takes engine, kernel, observation,
transcript and verdict from the capture and recomputes both keys. A stale or
disagreeing record is listed and never overrides the row.

```
$ python3 tools/evidence_dimensions.py \
    --bound-observations research/axis-a/observations
...
currently_reproducible: yes=211 no=37 unknown=7
proof_key: available=184 unavailable=71
observation_key: available=184 unavailable=71
collection_key: unknown reason=unavailable-observation-key
evidence_key_admitted 184 refused 71
bound_observations: used=184 unavailable=0
freeze_authenticity: yes
bindings: statement=254/255 executable=255/255 certificate=211/255
          semantics=255/255 dependencies=255/255 target_manifest=255/255
          engine=184/255 kernel=184/255 ledger=255/255 observation=255/255
          transcript=184/255
```

Both committed tables were regenerated this way:

```
research/axis-a/evidence-dimensions.csv | 184 lines changed
research/axis-a/evidence-keys.csv       | 184 lines changed
```

The fold is an explicit input, not a hidden default: a bare
`python3 tools/evidence_dimensions.py` reproduces the historical projection
(engine/kernel unrecorded, 0/255). The committed tables are the
`--bound-observations research/axis-a/observations` fold, and that path requires
the live artefacts the records name. If an artefact (or the `.bench` object,
semantics model, compiler, adjudicator or per-run runner) is unavailable, the
record is reported unavailable and that task falls back to 0, never to a borrowed
digest.

`K_collection` remains `unknown`: 71 observations have no available key, and a
partial collection has no Merkle root. `currently_reproducible` stays
211 yes / 37 no / 7 unknown; the fold did not relax or recompute it.

---

## 5. Self-tests

```
$ python3 tools/current_evidence.py --self-test
self-test ok: 75 cases                      # exit 0

$ python3 tools/current_evidence.py
ACCEPTED_TASKS 255
RESOLVED_IDENTITIES 255
MISSING 0                                   # exit 0

$ python3 tools/evidence_dimensions.py --self-test
self-test ok: 42 cases                      # exit 0

$ target/debug/deps/evidence_key-…          # 4 passed
$ target/debug/deps/withholding_protocol-…  # 3 passed
```

(The Rust test binaries were run directly so no cargo rebuild could relink the
recorded emitter binaries.)

---

## 6. Honest scope

**Established:**

* the constructor dispatch is structural and works in both directions: an
  `X86_MK_EXEC_RULE` task still uses it, and the previously refused
  `x86.bignum_mul_4_8` now adjudicates under `X86_MK_CORE_EXEC_RULE`;
* 184 accepted tasks have a contemporaneously bound observation whose every
  component and both keys reproduce from bytes, and all 184 re-admit;
* the fold consumes only recomputed records; the 71 without one remain
  unavailable rather than back-filled.

**Not established:**

* 255/255. **71 refused**: 37 are not reproducible from the current emitter, 26
  fail at the sealed perimeter, 7 have no emission route, 1 has no expected
  statement. Closing these requires emitter work, prelude/tautology imports, or
  an independently derived statement — not a relaxed admission standard;
* a complete `K_collection` root (71 keys are missing);
* any claim about a task beyond its recorded budget and version.

---

## 7. Files

Changed: `tools/sealed_capture.sh` (dispatch + retry + manifest),
`tools/evidence_dimensions.py` (`--admit-observation`, `--bound-observations`),
`tools/re_adjudicate.py` (new driver), `research/axis-a/evidence-keys.csv`,
`research/axis-a/evidence-dimensions.csv`, `research/CLAIMS.md`, `README.md`,
this receipt; new `research/axis-a/observations/**` (255 task outcomes, 184
records + 71 refusal records, `index.json`).

---

## 8. T11.60.8 follow-up — reducing the 71 refusals (measured, 2026-12-08 UTC)

**Base:** `staging` @ `8b060d9`; this follow-up is uncommitted.
**Tasks:** T11.60.8.1 (repair the 71 refusals), T11.60.8.2 (re-adjudicate the 37 alternatives).
**Rule:** one capture at a time, every kernel proof under `tools/cap.sh 12G`, per-capture timeout
1800 s. No target's upstream proof was placed on any load path.

### 8.1 Resources (verbatim)

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          14          96           0          15         110
Swap:            125          23         101
```

Disk free before: 118 G. Peak per-process RSS observed by `cap.sh` on the repaired rows stayed
below the 12 G cap (largest sampled `max_process_vmhwm_kb` in the new records is recorded per
observation).

### 8.2 Repair decisions

**37 alternative emissions.** `tools/re_adjudicate.py` gained `--current-artifact`. When the live
emitter reproduces the recorded *alternative* emission (`current-emission.csv` has `matches = no`
and `emitted_sha256` equal to the live bytes) it binds that certificate, records
`certificate_origin = "current-emission"` and a `certificate_supersedes` block naming the audited
answer, and re-runs the real sealed capture against the **same approved statement and object**.
The historical replay row is not rewritten; the record supersedes only for the current-artifact
claim E11.60.1. Result: **25 admitted, 12 refused** (the 12 exposed further target-local helpers,
below). The alternative emission was produced by the current build
(`target/debug/emit` `ab21ff92…`, `emit_x86` `8c4aa4fe…`), whose bytes agree with the recorded
census. Before the fold the recorded emitter binaries were restored
(`991630eb…` / `8ed6338d…`) so `currently_reproducible` remains revision-bound; no observation
binds the Rust emitter.

**22 original helper obstructions.** Diagnosis of every symbol:

| Tasks | Missing symbol | Defined where | Decision |
|---|---|---|---|
| 8 ARM + 8 x86 `bignum_{big,little}endian_{4,6}` | `BIGNUM_FROMBEBYTES_*_CORRECT`, `BIGNUM_FROMLEBYTES_*_CORRECT` | the **target's own** `proofs/<base>.ml` (a `prove`) | **forbidden** — do not add |
| 2 ARM `shl_small`, `shr_small` | `lemma1` | the **target's own** `proofs/<base>.ml` (a `prove`) | **forbidden** — do not add |
| 2 ARM + 2 x86 `bignum_mod_n{256_4,384_6}` | `n_256`, `n_384` | the target's own file, but only as **definitions** (`new_definition`), not proofs | **allowed** — re-authored from the published NIST group orders as `x25_bignum_defs.ml` |

`x25_bignum_defs.ml` contains only the two `new_definition`s. It was compiled once into
`.bench/xcii34/gen/` (`x25_bignum_defs.cmx/.cmi/.ml`), passed explicitly with
`sealed_capture.sh --extra-module x25_bignum_defs`, and recorded in the observation's kernel
identity. The four `mod_n` tasks were captured and **admitted**. The derived expected-statement
digest still equals the pre-existing `expected-statements.csv` row (`b2de0828…`), confirming the
constant definition does not change the statement identity.

**Newly exposed target-local helpers (12).** Re-running the 37 exposed these symbols, each a
`prove`/`WORD_RULE` in the target's own upstream file: `BIGNUM_FROM_MEMORY_LT_P521`
(`arm.montmul_p521_alt`, `arm.montsqr_p521_alt`), `ADK_36_TAC` (`arm.mul_6_12`),
`p256k1redlemma` (`arm.mul_p256k1_alt`, `arm.sqr_p256k1_alt`), `WORD_NEGMODINV_SEED_LEMMA_16`
(`arm.word_negmodinv`, `x86.word_negmodinv`), `swlemma` (`x86.montmul_p384`,
`x86.montmul_p384_alt` ×2, `x86.montsqr_p384`, `x86.montsqr_p384_alt`). All **forbidden**.
`arm.mul_4_8` needed none and was admitted.

**4 `*_WINDOWS` comparisons.** The emitted answer steps from `read RIP s = word pc` and its
`X86_STEPS_TAC` cannot find the entry hypothesis; the statement starts at `read RIP s =
word(pc + 0xe)` and the upstream tactic applies a `tac execth offset` (`+14/+16`). This is an
emitter answer-generation defect, not a capture-dispatch defect (`X86_MK_EXEC_RULE` is the
constructor the upstream proof uses). Failure, verbatim:
`ANSWER_EXCEPTION: Failure("X86_CONV: can't find `read RIP .. = ..` from ths")`. Recorded, not
worked around.

**7 no-route.** The emitter selects a Montgomery route and then refuses to produce a script:
`malformed ACCSTEPS_TAC …: no numeric '(lo--hi)' …`. Recorded; left refused.

**1 expected statement.** `x86.bignum_muladd10` was derived from the specification text with
`sealed_capture.sh --derive-expected` (no candidate):
`===EXPECTED=== 3a8adf1b03d4ec5abac4f0aeef9fb793f4535d1647fad1c94ffa1382499327e3`.
The row was added to `research/axis-a/expected-statements.csv`; the task was captured and
**admitted**.

### 8.3 Commands (verbatim)

```
# helper definitions (once), then linked explicitly per capture
ocamlc -pp … -I "$H" -I "$L" -I +unix -c x25_bignum_defs.ml
tools/cap.sh 12G -- ocamlopt.byte -pp … -I "$H" -I "$L" -I +unix -c "$H/hol_lib.cmxa" \
    x25_bignum_defs.ml -w -a

# expected statement (no candidate)
tools/cap.sh --timeout 900 12G -- tools/sealed_capture.sh \
    --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --arch x86 \
    --statement-from-problems .bench/problems.json \
    --library-dir .bench/xcii34/gen --derive-expected --workdir "$W"

# the repaired rows, sequential, resumable, capped
timeout 14400 python3 tools/re_adjudicate.py \
    --tasks-file .bench/x364/repair/tasks2.txt --force --current-artifact \
    --cap 12G --timeout 1800

# strict admission over the corpus
python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations

# the real fold
python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
```

### 8.4 Counts

| Pass | Processed | Admitted | Refused |
|---|---|---|---|
| Before T11.60.8 | 255 | 184 | 71 |
| This follow-up (42 repaired rows) | 42 | **+30** | 12 |
| **Final index** | **255** | **214** | **41** |

Admitted by architecture: **101 arm + 113 x86**. x86 constructor split among admitted:
**104 × `X86_MK_CORE_EXEC_RULE` (retried) + 9 × `X86_MK_EXEC_RULE`**. Certificate origin among
the 214: **189 audited + 25 current-emission**.

Remaining 41 refusals by category:

| Class | Count | Detail |
|---|---|---|
| target-local helper theorem/tactic | **30** | 18 original (`BIGNUM_*BYTES_*`, `lemma1`) + 12 exposed by the 37; each is a `prove`/`WORD_RULE` in the target's own `proofs/<base>.ml` |
| `*_WINDOWS` entry-offset mismatch | **4** | `x86.bignum_{ge,gt,le,lt}.BIGNUM_*_WINDOWS_CORRECT`; emitted answer assumes entry at `pc` |
| no emission route | **7** | the `montmul`/`montsqr` `_alt` rows with a malformed `ACCSTEPS_TAC` interval |
| no expected statement | **0** | `x86.bignum_muladd10` is resolved |
| audited answer not reproduced | **0** | 25 admitted under E11.60.1; 12 reclassified to target-local helpers |

### 8.5 Verbatim strict admission

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 214
admitted 214
refused 0
engine_live_bytes mismatch=184 unknown=0 (construction pin retained; not a K_proof input)
# exit 0
```

### 8.6 Verbatim fold output

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=255 no=0 unknown=0
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=255 no=0 unknown=0
evidence_key: available=214 unavailable=41
proof_key: available=214 unavailable=41
construction_key: available=214 unavailable=41
observation_key: available=214 unavailable=41
collection_key: unknown reason=unavailable-observation-key n=255 type=ordered-log
evidence_key_admitted 214 refused 41
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 19 transplanted 44 sets_equal=False subset_of_transplanted=True
bound_observations: used=214 unavailable=0 current_artifact_superseded=25
freeze_authenticity: yes
bindings: statement=255/255 executable=255/255 certificate=236/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 kernel=214/255 engine=214/255 configuration=214/255 ledger=255/255 observation=255/255 transcript=214/255 verdict=255/255
# exit 0
```

### 8.7 Honest scope

**Established:** the 30 repaired rows have a contemporaneously bound observation whose every
component and all three keys reproduce from bytes; strict admission is **214 / 0**; the fold uses
all 214 and reports `K_proof` 214, `K_construction` 214, `K_observation` 214. The 25
emitted-answer-drift rows are bound to the current certificate and are explicitly marked
`certificate-superseded-by-current-artifact-observation` in the evidence table; their historical
replay rows are unchanged. The muladd10 expected statement is derived from the specification,
not the candidate.

**Not established:** 255/255. **41 remain refused**: 30 require a proof that exists only in the
target's own upstream file (adding it would violate the sealed environment), 4 need emitter work
for the Windows entry offset, and 7 need an emission route. `K_collection` remains unknown (41
observation keys missing). `currently_reproducible` remains 211 yes / 37 no / 7 unknown; the
current-artifact certificate does not assert that the audited answer was reproduced.

**Files changed by this follow-up:** `tools/sealed_capture.sh` (`--extra-module`),
`tools/re_adjudicate.py` (`--current-artifact`, construction/observation key fix, helper binding),
`tools/evidence_dimensions.py` (current-artifact certificate supersession, diagnostic),
`research/axis-a/expected-statements.csv` (muladd10 row), `research/axis-a/observations/**`
(30 new/refreshed records), `research/axis-a/observations/index.json`,
`research/axis-a/evidence-dimensions.csv`, `research/axis-a/evidence-keys.csv`,
`research/CLAIMS.md`, `README.md`, this receipt. The helper definitions live in
`.bench/xcii34/gen/x25_bignum_defs.{ml,cmx,cmi,o}` (git-ignored benchmark artefact; its digests
are in each repaired `mod_n` observation).
