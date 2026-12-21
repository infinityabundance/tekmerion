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

---

## 9. T11.61.2 — the adjudication event binds the certificate; constructor binaries preserved (2026-12-08 UTC)

**Base:** `staging` @ `4bcb043`; this follow-up is uncommitted.
**Tasks:** T11.61.2.1 (certificate binding in the authoritative adjudication
event), T11.61.2.2 (historical constructor-binary preservation), T11.61.2.3
(tightened re-validation of the 222 records), T11.61.2.4 (self-tests and
receipt).

### 9.1 The defect and the rule

Before this change a bound record bound the artifact, statement, answer,
semantics, dependency closure, target manifest, engine, kernel, construction
recipe and the kernel `verdict.transcript`. The kernel transcript checks the
*statement* and the *object*, not the answer bytes that produced the script;
the answer digest appeared only in the record (`certificate.sha256`) and in the
`capture.log.gz` adjudication event. A record whose answer bytes were replaced,
with every record hash and key recomputed, therefore admitted while retaining
the old successful transcript: the certificate had no byte-level tie to the
verdict that consumed it.

A `bound-observation/v1` record now carries an `adjudication` block built from
the committed `capture.log.gz`:

```
path, encoding, bytes, sha256            # the event bytes themselves
answer_sha256, conclusion_sha256,
object_sha256, statement_file_sha256     # what the adjudicator consumed
adjudicator_sha256, kernel_path,
adjudicator_exit, kernel_exit, task,
checked_verdict                          # the adjudicator's own line
```

`--recompute-records`, `--admit-observation` and `--admit-strict DIR` re-hash the
event bytes and require **all** of:

* the manifest `answer_fed=… sha256=…` digest,
* the adjudicator's `CheckedVerdict … answer_sha256=…` digest,
* the record's `certificate.sha256`, `adjudication.answer_sha256`, and the
  certificate bytes;

to name one digest, and the event's conclusion/object/statement-file/task/source/
adjudicator to equal the record. A record without the block is
`adjudication:not-recorded`; a substituted certificate is
`adjudication:answer_sha256-mismatch`. The kernel transcript remains checked as
before; the event adds the missing certificate binding. `tools/re_adjudicate.py`
writes the block at capture time from the same log, so a future capture cannot
omit it.

### 9.2 Re-validation of the 222 existing records

Under the tightened check, the untouched records fail closed because they do not
carry the binding yet:

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 0
refused 222
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:not-recorded
...
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
# exit 1
```

`--recompute-records` then derives the block from each record's **committed**
`capture.log.gz` and rewrites only `adjudication` and `keys`; a record whose log
does not exist or does not name its certificate is reported and left untouched.

```
$ python3 tools/evidence_dimensions.py --recompute-records research/axis-a/observations
records 222
recomputed 222
adjudication_bound 222
failed 0
# exit 0
```

No existing record's event disagreed with its certificate: all 222 committed
capture logs contain both `answer_fed` and `CheckedVerdict.answer_sha256`, and
both equal the record's certificate digest. The 222 records therefore fail
**only** because the binding was absent, not because any transcript checked a
different certificate. After the faithful binding:

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
...
refused 0
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
# exit 0
```

`git diff --stat -- research/axis-a/observations` is **222 files changed,
3552 insertions(+), 0 deletions(-)** (16 added lines per record: the
`adjudication` block; the transcripts, answers, statements and keys are
byte-identical).

### 9.3 The substitution control (real record, not only a unit fixture)

A copy of the valid `arm.bignum_add.BIGNUM_ADD_CORRECT` record was taken, its
answer bytes replaced with `substituted-answer-bytes`, and every record hash and
key recomputed — `certificate.sha256/bytes`, `certificate.emitted`,
`observation.answer_sha256/sha256`, `K_proof`, `K_construction`,
`K_observation`, and even `adjudication.answer_sha256` — while the old
successful transcript and `capture.log.gz` were retained. Strict admission
refuses it:

```
$ python3 tools/evidence_dimensions.py --admit-strict \
    .bench/x364/substitution/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 1
admitted 0
refused 1
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='e0c65177d887fa5565a813b496d80d131b7fadfce3db8e6b45016ca3de9c234a'; adjudication:answer_fed_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='e0c65177d887fa5565a813b496d80d131b7fadfce3db8e6b45016ca3de9c234a'
engine_live_bytes mismatch=1 unknown=0 (construction pin retained; not a K_proof input)
# exit 1
```

The same code path is exercised in `tools/evidence_dimensions.py --self-test`
(synthetic valid record; certificate substitution; compiled-object substitution;
strict `refused 1`), so the refusal is not only demonstrated on one real record.

### 9.4 Historical constructor binaries

`tools/preserve_binaries.py` collects every historical constructor identity from
the bound observations (adjudicator, capture driver) and from
`current-emission.csv` (the two emitters), records its SHA-256 and size, finds a
file that still hashes to that identity (including earlier committed versions of
the text driver), copies it to the content-addressed store
`.bench/historical-binaries/<sha256>` (git-ignored, 192 M), verifies the copy,
and writes `research/axis-a/construction-binaries.csv`.  The adjudicator and
driver sizes are the sizes recorded at capture; the census records the emitter
digest but not a size, so the emitter sizes are measured from the digest-matching
bytes and the manifest note says so.

```
$ python3 tools/preserve_binaries.py
wrote research/axis-a/construction-binaries.csv
rows 7
available 3 unavailable 4
retrievable 3 not_retrievable 4
  adjudicate      15976e517ac6de42d29869c28e581b36504d9d06506fee02defb2dd3555d4aa5 size=120954024 records=184 available=no retrievable=no
  adjudicate      4b0a23a12df4e510d2b1007b53d71cacd26158cb411cf99f85bb99011f1415b8 size=125773200 records=30 available=no retrievable=no
  adjudicate      c9420d108017a17dabdcff1b6a86e78f9669b1ce8b3a2fd069d7178ffb968e3c size=127143040 records=8 available=no retrievable=no
  capture-driver  745e05cb6a18c637606016d66abd3b07332d69278bb74ee69fa7ae7cac5a2fd0 size=23466 records=184 available=no retrievable=no
  capture-driver  89067075ecf372f7e69debd6962ecb89edfcd32d7298c8faa6f6b7907abd48d0 size=24765 records=38 available=yes retrievable=yes
  emit            c31578c0bfdc757d5623f1014b0461cdbd140d67bed7125861bd9294ed4aa3c6 size=100838648 records=120 available=yes retrievable=yes
  emit_x86        1f7170b5f742eb0a655f63d87d4b3a59e0618c0fea5f58c91954b2825e738271 size=100341584 records=135 available=yes retrievable=yes
manifest validation ok

$ python3 tools/preserve_binaries.py --check
manifest research/axis-a/construction-binaries.csv
valid yes
```

What is and is not preserved, stated plainly:

* **Preserved (bytes verified):** the two historical emitters
  (`c31578c0…` arm, `1f7170b5…` x86, copied from `target/debug/deps/`) and the
  current capture driver `89067075…`.
* **Not retrievable:** all three historical adjudicators (`15976e51…` 184
  captures, `4b0a23a1…` 30, `c9420d10…` 8) and the 184-capture driver
  `745e05cb…` (23,466 B). No file on the volume, and no committed driver
  version, hashes to either value. The manifest records
  `available=no, retrievable=no`; **no preservation is claimed**.
* **Rebuilt after capture:** the live `target/debug/adjudicate` is now
  `1b46916d…`, different from every recorded adjudicator. `--admit-strict`
  reports this as `engine_live_bytes mismatch = 222, unknown = 0`; it does not
  move `K_proof` because the engine is construction provenance. The notes in
  `construction-binaries.csv` carry the live digest per role.
* **Restoration for the revision-bound measurement:** the two preserved
  emitters were copied back to `target/debug/emit` / `emit_x86` (digests
  re-verified) before the fold. Without them the live rebuilds made every
  `currently_reproducible` cell `unknown`; with them the measured result is
  **211 yes / 44 no / 0 unknown**, as recorded in §4/CLAIMS. No proof or
  transcript was re-run.

### 9.5 Regenerated tables and measured counts

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
rows 255
currently_reproducible: yes=211 no=44 unknown=0
evidence_key: available=222 unavailable=33
proof_key: available=222 unavailable=33
construction_key: available=222 unavailable=33
observation_key: available=222 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=255 type=ordered-log
evidence_key_admitted 222 refused 33
bound_observations: used=222 unavailable=0 current_artifact_superseded=29
freeze_authenticity: yes
bindings: statement=255/255 executable=255/255 certificate=240/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 kernel=222/255 engine=222/255 configuration=222/255 ledger=255/255 observation=255/255 transcript=222/255 verdict=255/255
```

`python3 tools/evidence_dimensions.py --check-admission
research/axis-a/evidence-keys.csv` prints `observations 255 / admitted 222 /
refused 33`; `--admit-strict research/axis-a/evidence-keys.csv` prints
`observations 255 / admitted 0 / refused 255` (the CSV projection has no byte
paths, so it cannot authenticate; unchanged). The two regenerated tables are
**byte-identical to HEAD** — `git diff --stat` lists no change for
`evidence-dimensions.csv` or `evidence-keys.csv`; the tightened check did not
move any measured row.

### 9.6 Self-tests (verbatim tails)

```
$ python3 tools/current_evidence.py --self-test
self-test ok: 75 cases

$ python3 tools/evidence_dimensions.py --self-test
self-test ok: 72 cases

$ python3 tools/preserve_binaries.py --self-test
self-test ok: 6 cases
```

The `evidence_dimensions` cases added here are: a bound record builds from the
adjudication event; a record whose event binds its certificate is admitted; a
substituted certificate with recomputed record hashes is refused; strict
`--admit-strict` refuses it (`refused 1`); a substituted compiled object is
refused; strict admits the unmodified record; and five manifest cases (valid,
changed preserved bytes, missing preserved bytes, unavailable-but-retrievable,
malformed identity).

### 9.7 Resources

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          26          69           0          29          98
Swap:            125          17         108

$ df -h /mnt/1tb_kingston/Tekmerion
/dev/nvme1n1p1  1.3T  1.2T  118G  91% /mnt/1tb_kingston
```

No proof was run. The only allocations were file hashing (single process) and
the 192 M content-addressed copy; the 12 G proof cap was not needed.

### 9.8 Honest scope

**Established:** the authoritative adjudication event now binds the certificate
digest the adjudicator consumed; strict admission refuses a record whose
transcript checked different certificate bytes, even when every record hash and
key was recomputed; all 222 existing records were re-validated under the
tightened check and 222/222 admit with 0 failures; the two historical emitters
and the current driver are preserved with verified bytes.

**Not established:** preservation of the historical adjudicator or of the
184-capture driver — those bytes are unavailable, and the manifest says so. No
new proof, emission or capture was produced; the 33 refusals, 211/44
reproducibility, certificate 240/255 and `K_collection unknown` are unchanged.
The certificate binding is only as strong as the adjudicator's own printed
`CheckedVerdict` line and the manifest's `answer_fed` line, both of which are
now re-hashed as part of the event.

### 9.9 Files

Changed: `tools/evidence_dimensions.py` (adjudication parser and strict check;
`--recompute-records` rebuilds the binding), `tools/re_adjudicate.py` (records
the event and construction binaries at capture time), 222
`research/axis-a/observations/*/observation.json` (`adjudication` block only),
`research/CLAIMS.md`, `README.md`, this receipt. New:
`tools/preserve_binaries.py`,
`research/axis-a/construction-binaries.csv`; git-ignored preserved copies under
`.bench/historical-binaries/`. Not changed: the captured transcripts, answers,
statements, `evidence-dimensions.csv`, `evidence-keys.csv`, `src/**`.

---

## 10. T11.61.3 — helper classification of the 33 refusals (2026-12-08 UTC)

**Base:** `staging` @ `133900c`; this follow-up is uncommitted.
**Tasks:** T11.61.3.1 (extract the missing helper of every refusal), T11.61.3.2
(locate and classify each helper), T11.61.3.3 (re-adjudicate any allowed
helper), T11.61.3.4 (manifest, regenerated tables, receipt).

### 10.1 Inputs

`research/axis-a/observations/index.json` reports `processed 255`,
`admitted 222`, `refused 33`. Every one of the 33 `refusal.json` records names a
single `Unbound value <symbol>`; the target and symbol are therefore read from
the record, not guessed. The pinned s2n-bignum tree is `.bench/s2n-bignum` at
commit `5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240` (966 commits of history
available), so each defining file and introducing commit can be attributed.
Each record stops at the first unbound symbol; the extraction is the recorded
symbol per task. Any further symbol behind it lives in the same target-local
`proofs/<base>.ml` and cannot change the classification or the admission count.

### 10.2 Extraction

33 refusal rows, 33 `(task, helper)` pairs; some helpers are shared.

| helper | kind | rows | arm | x86 |
|---|---|---|---|---|
| `BIGNUM_FROMBEBYTES_4_CORRECT` | prove | 4 | 2 | 2 |
| `BIGNUM_FROMBEBYTES_6_CORRECT` | prove | 4 | 2 | 2 |
| `BIGNUM_FROMLEBYTES_4_CORRECT` | prove | 4 | 2 | 2 |
| `BIGNUM_FROMLEBYTES_6_CORRECT` | prove | 4 | 2 | 2 |
| `mmlemma` | prove | 3 | 3 | 0 |
| `swlemma` | WORD_RULE | 5 | 0 | 5 |
| `BIGNUM_FROM_MEMORY_LT_P521` | prove | 2 | 2 | 0 |
| `p256k1redlemma` | prove | 2 | 2 | 0 |
| `lemma1` | prove | 2 | 2 | 0 |
| `WORD_NEGMODINV_SEED_LEMMA_16` | prove | 2 | 1 | 1 |
| `ADK_36_TAC` | tactic | 1 | 1 | 0 |

### 10.3 Classification

The brief's two classes are: **allowed/general** — a general library lemma, or a
definition that can be re-authored / independently proved without reading the
target's own proof; **forbidden/target-local** — a `prove` / `WORD_RULE` /
tactic defined in the target's own `proofs/<base>.ml`.

For every one of the 33, the missing symbol's only definition is a
`let <symbol> = …` in the target's own `proofs/<base>.ml`. Searches for each
symbol in the shared library return nothing:

```
$ for sym in BIGNUM_FROMBEBYTES_4_CORRECT BIGNUM_FROMLEBYTES_4_CORRECT mmlemma \
      swlemma p256k1redlemma lemma1 lemma2 ADK_36_TAC BIGNUM_FROM_MEMORY_LT_P521 \
      WORD_NEGMODINV_SEED_LEMMA_16; do
    grep -rn "let $sym\b" common/ arm/proofs/base.ml x86/proofs/base.ml; done
(no output for every symbol)
```

and the defining lines are `prove` / `WORD_RULE` / tactic, never
`new_definition`:

| defining file | helper | form | introducing commit (s2n-bignum) |
|---|---|---|---|
| `arm/proofs/bignum_bigendian_4.ml`, `x86/proofs/bignum_bigendian_4.ml` | `BIGNUM_FROMBEBYTES_4_CORRECT` | `time prove` | `96ced4b2` (2021-10-28) |
| `arm/proofs/bignum_bigendian_6.ml`, `x86/proofs/bignum_bigendian_6.ml` | `BIGNUM_FROMBEBYTES_6_CORRECT` | `time prove` | `96ced4b2` (2021-10-28) |
| `arm/proofs/bignum_littleendian_4.ml`, `x86/proofs/bignum_littleendian_4.ml` | `BIGNUM_FROMLEBYTES_4_CORRECT` | `time prove` | `96ced4b2` (2021-10-28) |
| `arm/proofs/bignum_littleendian_6.ml`, `x86/proofs/bignum_littleendian_6.ml` | `BIGNUM_FROMLEBYTES_6_CORRECT` | `time prove` | `96ced4b2` (2021-10-28) |
| `arm/proofs/bignum_montmul_p384_alt.ml`, `arm/proofs/bignum_montsqr_p384_alt.ml` | `mmlemma` | `prove` | `0060c2ab` (2022-01-24) |
| `arm/proofs/bignum_montmul_p521_alt.ml`, `arm/proofs/bignum_montsqr_p521_alt.ml` | `BIGNUM_FROM_MEMORY_LT_P521` | `prove` | `290f01e4` (2022-02-05) |
| `arm/proofs/bignum_mul_6_12.ml` | `ADK_36_TAC` | tactic | `pre-existing` |
| `arm/proofs/bignum_mul_p256k1_alt.ml`, `arm/proofs/bignum_sqr_p256k1_alt.ml` | `p256k1redlemma` | `prove` | `9682bf92` (2021-12-24) |
| `arm/proofs/bignum_shl_small.ml`, `arm/proofs/bignum_shr_small.ml` | `lemma1` | `prove` | `pre-existing` |
| `arm/proofs/word_negmodinv.ml`, `x86/proofs/word_negmodinv.ml` | `WORD_NEGMODINV_SEED_LEMMA_16` | `prove` | `pre-existing` |
| `x86/proofs/bignum_montmul_p384.ml`, `x86/proofs/bignum_montsqr_p384.ml`, `x86/proofs/bignum_montsqr_p384_alt.ml` | `swlemma` | `WORD_RULE` | `pre-existing` |
| `x86/proofs/bignum_montmul_p384_alt.ml` | `swlemma` | `WORD_RULE` | `0060c2ab` (2022-01-24) |

`pre-existing` means the definition is already present in the earliest tracked
revision of that file (git `-S` finds no introducing change under `--follow`).
None is a `new_definition`, and none is a general library lemma from `common/`
or `base.ml`. The classification is therefore:

| class | rows |
|---|---|
| allowed/general | **0** |
| forbidden/target-local | **33** |

By kind: **prove 27, `WORD_RULE` 5, tactic 1**. By architecture: **arm 19,
x86 14**.

### 10.4 Exact reason each forbidden helper cannot be supplied

* **`BIGNUM_FROMBEBYTES_4/6_CORRECT`, `BIGNUM_FROMLEBYTES_4/6_CORRECT`** (16
  rows) — each is a program-correctness theorem (`time prove`) of the *same
  machine code's* other byte-order entry point, with the target's own
  `aligned_bytes_loaded …_mc` and memory effects in its statement. Supplying it
  is loading the target's own upstream program proof, which the sealed boundary
  forbids; it is not a constant and not a general library lemma.
* **`mmlemma`** (3 rows) — an arithmetic reduction lemma, but defined by
  `prove` in the target's own `proofs/<base>.ml`. Under the brief's rule a
  `prove` in that file is target-local; the target's proof file is not on the
  load path and may not be read to re-author it.
* **`swlemma`** (5 rows) — a word identity defined by `WORD_RULE` in the
  target's own `x86/proofs/<base>.ml`; target-local for the same reason.
* **`p256k1redlemma`, `lemma1`, `BIGNUM_FROM_MEMORY_LT_P521`,
  `WORD_NEGMODINV_SEED_LEMMA_16`** (8 rows) — pure arithmetic/bit facts, but
  each is a `prove` in the target's own `proofs/<base>.ml`; the brief classifies
  that form as target-local, and its only definition lives inside the target's
  upstream proof file.
* **`ADK_36_TAC`** (1 row) — a proof tactic defined in the target's own
  `arm/proofs/bignum_mul_6_12.ml`; a tactic is explicitly target-local.

Stated plainly: several of these (e.g. `mmlemma`, `swlemma`, `lemma1`,
`p256k1redlemma`, `BIGNUM_FROM_MEMORY_LT_P521`,
`WORD_NEGMODINV_SEED_LEMMA_16`) are *semantically* general arithmetic facts.
They are *syntactically* `prove`/`WORD_RULE` definitions inside the target's own
proof file, which is exactly the forbidden class in the brief. Only constants
(`new_definition`, as `n_256`/`n_384`) or lemmas already present in the shared
library qualify as allowed; there are none among the 33.

### 10.5 Re-adjudication

Because the allowed set is empty, no helper was re-authored, no `--extra-module`
module was compiled, and no capture was run. **No row was newly admitted.** No
target's upstream proof was placed on any load path. No proof ran, so the 12 G
cap was not needed.

### 10.6 Commands and measured output

The manifest is generated from the 33 `refusal.json` records and the pinned tree
(no hand-typed rows):

```
$ python3 - <<'PY' … persist research/axis-a/evidence-refusals.csv … PY
wrote research/axis-a/evidence-refusals.csv rows 33 pin 5e0fc782ae6d
by_class Counter({'forbidden/target-local': 33})
by_kind Counter({'prove': 27, 'WORD_RULE': 5, 'tactic': 1})
by_arch Counter({'arm': 19, 'x86': 14})
by_helper Counter({'swlemma': 5, 'BIGNUM_FROMBEBYTES_4_CORRECT': 4, …})
$ sha256sum research/axis-a/evidence-refusals.csv
5d9d3941ce62690c8acbd33d162437f4caad575b6331d117fbe41b94caeb3887  research/axis-a/evidence-refusals.csv
```

Strict admission over the bound records:

```
$ python3 tools/evidence_dimensions.py --admit-strict research/axis-a/observations
admission_mode strict (every mandatory component present, recomputed, bytes verified)
observations 222
admitted 222
…
refused 0
engine_live_bytes mismatch=222 unknown=0 (construction pin retained; not a K_proof input)
# exit 0
```

Consistency admission over the emitted table (a projection has no byte paths):

```
$ python3 tools/evidence_dimensions.py --check-admission research/axis-a/evidence-keys.csv
admission_mode consistency (partial/historical schemas allowed; not a strict proof identity)
observations 255
admitted 222
refused 33
# exit 1 (the 33 refused rows are name-only: evidence-key-unavailable)
```

The recorded emitter binaries had been rebuilt since the last capture
(`905e876a…` / `f01a3162…`). The preserved historical emitters were restored
(`c31578c0…` / `1f7170b5…`, verified by `sha256sum`) before the fold, exactly as
§9.4 documents, so `currently_reproducible` stays revision-bound rather than
becoming `unknown`:

```
$ git -C .bench/s2n-bignum rev-parse HEAD
5e0fc782ae6d587c2ae40faf2c2c4d0b637e6240

$ sha256sum target/debug/emit target/debug/emit_x86
c31578c0…  target/debug/emit
1f7170b5…  target/debug/emit_x86

$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
wrote …/research/axis-a/evidence-dimensions.csv
wrote …/research/axis-a/evidence-keys.csv
rows 255
currently_reproducible: yes=211 no=44 unknown=0
evidence_key: available=222 unavailable=33
proof_key: available=222 unavailable=33
construction_key: available=222 unavailable=33
observation_key: available=222 unavailable=33
collection_key: unknown reason=unavailable-observation-key n=255 type=ordered-log
evidence_key_admitted 222 refused 33
bound_observations: used=222 unavailable=0 current_artifact_superseded=29
freeze_authenticity: yes
bindings: statement=255/255 executable=255/255 certificate=240/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 kernel=222/255 engine=222/255 configuration=222/255 ledger=255/255 observation=255/255 transcript=222/255 verdict=255/255
# exit 0
```

Self-tests:

```
$ python3 tools/current_evidence.py --self-test
self-test ok: 75 cases
$ python3 tools/evidence_dimensions.py --self-test
self-test ok: 72 cases
```

Resources (no proof ran):

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          27          50           0          46          98
Swap:            125          30          94
$ df -h /mnt/1tb_kingston/Tekmerion
/dev/nvme1n1p1  1.3T  1.2T  118G  91% /mnt/1tb_kingston
```

### 10.7 Counts and regenerated tables

| quantity | measured |
|---|---|
| refusal records classified | **33** |
| allowed/general | **0** |
| forbidden/target-local | **33** |
| newly admitted rows | **0** |
| bound total (`K_proof`/`K_construction`/`K_observation` available) | **222** |
| unavailable | **33** |
| strict record admission | **222 admitted / 0 refused** |
| consistency admission (table) | **222 admitted / 33 refused** |

The two regenerated tables are **byte-identical to HEAD** (`git diff --stat`
lists no change for `evidence-dimensions.csv` or `evidence-keys.csv`); the fold
did not move any measured row.

### 10.8 Honest scope

**Established:** all 33 refusals are enumerated with task, missing helper,
defining file, form, and introducing commit; every one is a
`prove`/`WORD_RULE`/tactic defined in the target's own `proofs/<base>.ml`, and
none is a constant definition or a shared-library lemma; the bound total remains
**222**, strict record admission is **222 / 0**, and **no** row was newly
admitted.

**Not established / not claimed:** **255 / 255**. All 33 remain refused because
the allowed set is empty; admitting them would require loading a proof that
exists only in the target's own upstream file, which the sealed boundary
forbids. `K_collection` remains `unknown` (33 observation keys missing).
`currently_reproducible` is **211 yes / 44 no / 0 unknown** with the recorded
emitters restored.

### 10.9 Files

New: `research/axis-a/evidence-refusals.csv` (33 rows, sha256
`5d9d3941…`). Appended: this receipt. Regenerated but unchanged:
`research/axis-a/evidence-dimensions.csv`, `research/axis-a/evidence-keys.csv`.
Not changed: `TODO.md`, `src/**`, `tools/re_adjudicate.py`, and any
`research/axis-a/observations/**` record (no row was re-adjudicated). No target's
upstream proof was read into a capture.

## 11. T11.62.7.3 — human-proof-dependent classification of the 33 helper rows (2026-12-09 UTC)

**Base:** `staging` @ `7ef6a90` (HEAD); this follow-up is uncommitted.
**Task:** add an explicit **human-proof-dependent** row to the generalisation
metrics beside the 44 transplanted rows; split the 33 helper-dependent rows into
16 byte-order and 17 arithmetic-helper; state that none of the 33 is an
independent construction and all are excluded from any independent-construction
count.

### 11.1 Why a separate row

The 33 rows that §10 classifies `forbidden/target-local` cut across the
independent-construction axis in a way the coarse `yes 0 / no 44 / unknown 211`
triple does not make visible. Their helper was not authored by Tekmerion, so they
cannot be scored as independent constructions even when the surrounding answer
was generated. The two sub-classes carry different provenance and different
recoverability, so they are reported together as one explicit row: **not
independent, excluded from every independent-construction count**.

### 11.2 Split (derived from `evidence-refusals.csv`, no hand-typed rows)

`research/axis-a/evidence-refusals.csv` is the 33-row manifest written in §10
(sha256 `5d9d3941…`). The split is computed from its `helper` column:

```
$ python3 - <<'PY'
import csv
from collections import Counter
ref = list(csv.DictReader(open('research/axis-a/evidence-refusals.csv')))
dim = {r['task']: r for r in csv.DictReader(open('research/axis-a/evidence-dimensions.csv'))}
byte = {'BIGNUM_FROMBEBYTES_4_CORRECT','BIGNUM_FROMBEBYTES_6_CORRECT',
        'BIGNUM_FROMLEBYTES_4_CORRECT','BIGNUM_FROMLEBYTES_6_CORRECT'}
def cls(h): return 'byte-order' if h in byte else 'arithmetic-helper'
print('total refusal rows:', len(ref))
for c in ('byte-order','arithmetic-helper'):
    sub = [r for r in ref if cls(r['helper']) == c]
    print(f'{c}: rows={len(sub)}  arch={dict(Counter(r["arch"] for r in sub))}')
    print('   helpers:', dict(Counter(r['helper'] for r in sub)))
    print('   independently_constructed:', dict(Counter(dim[r['task']]['independently_constructed'] for r in sub)))
print('arithmetic independently_constructed=unknown tasks:',
      sorted(r['task'] for r in ref if cls(r['helper'])=='arithmetic-helper'
             and dim[r['task']]['independently_constructed']=='unknown'))
PY
total refusal rows: 33
byte-order: rows=16  arch={'arm': 8, 'x86': 8}
   helpers: {'BIGNUM_FROMBEBYTES_4_CORRECT': 4, 'BIGNUM_FROMBEBYTES_6_CORRECT': 4, 'BIGNUM_FROMLEBYTES_4_CORRECT': 4, 'BIGNUM_FROMLEBYTES_6_CORRECT': 4}
   independently_constructed: {'unknown': 16}
arithmetic-helper: rows=17  arch={'arm': 11, 'x86': 6}
   helpers: {'mmlemma': 3, 'BIGNUM_FROM_MEMORY_LT_P521': 2, 'ADK_36_TAC': 1, 'p256k1redlemma': 2, 'lemma1': 2, 'WORD_NEGMODINV_SEED_LEMMA_16': 2, 'swlemma': 5}
   independently_constructed: {'no': 15, 'unknown': 2}
arithmetic independently_constructed=unknown tasks: ['arm.bignum_shl_small.BIGNUM_SHL_SMALL_CORRECT', 'arm.bignum_shr_small.BIGNUM_SHR_SMALL_CORRECT']
```

So **byte-order 16** (arm 8 / x86 8; helpers `BIGNUM_FROMBEBYTES_4/6_CORRECT`,
`BIGNUM_FROMLEBYTES_4/6_CORRECT`) and **arithmetic-helper 17** (arm 11 / x86 6).

### 11.3 The 16 byte-order rows — human-proof-dependent, recoverable by own construction

Each of the 16 is a `BIGENDIAN`/`LITTLEENDIAN` word-list variant or a `TO*BYTES`
variant (on both arches, widths 4 and 6) and needs the *sibling* routine's
`BIGNUM_FROM{BE,LE}BYTES_{4,6}_CORRECT` program-correctness theorem, which lives
only in the target's own `proofs/<base>.ml` (§10.4). That theorem is exactly what
Tekmerion's own structural byte-order route already builds for the 28 accepted
byte-order rows (XCII.33; `xcii33-byte-order.md` §1, and §9, which records that
the `TO*`/`*ENDIAN` variants cite the from-bytes theorem proved in the same
combined file). So these 16 are **recoverable by own construction**: if the
structural route is extended to generate and inline the from-bytes helper theorem
rather than citing the sibling routine's upstream one, the dependency disappears.
Until that is done they are recorded as **human-proof-dependent, recoverable by
own construction** — not independent, but not a permanent obstruction either.

### 11.4 The 17 arithmetic-helper rows — human statement, possibly independent proof

The 17 rows and their helpers:

| helper | rows | arm | x86 |
|---|---|---|---|
| `mmlemma` | 3 | 3 | 0 |
| `swlemma` | 5 | 0 | 5 |
| `p256k1redlemma` | 2 | 2 | 0 |
| `lemma1` | 2 | 2 | 0 |
| `WORD_NEGMODINV_SEED_LEMMA_16` | 2 | 1 | 1 |
| `BIGNUM_FROM_MEMORY_LT_P521` | 2 | 2 | 0 |
| `ADK_36_TAC` | 1 | 1 | 0 |

Their defining statements were **chosen by the human proof** (§10.3–§10.4). Even
if such a helper is re-proved from `RADIX_FOLD` / `ARITH` / `WORD_RULE` without
reading the upstream file, the provenance of the resulting answer is
**"helper statement chosen by the human proof, proof constructed independently"**:
the statement — the thing being proved — is not Tekmerion's. Only a helper that
the residual *itself names* counts as independent; none of these does. So the 17
are not independent constructions even under a successful independent re-proof.

### 11.5 Relationship to the 44 / 211 split (stored rows unchanged)

This row is a helper-provenance characterization, not a second disjoint bucket,
and it does not move any stored row:

- all **16** byte-order rows and the two `shl_small`/`shr_small` closes (**2**)
  are within the **211** `independently_constructed = unknown`;
- the remaining **15** arithmetic-helper rows are already the **44**
  `independently_constructed = no` (all `construction = transplanted:*`) rows.

Thus **18** of the 33 name rows currently `unknown` and **15** are already `no`;
the stored `yes 0 / no 44 / unknown 211` triple is not changed. What the new row
adds is the explicit statement that none of the 33 may ever be counted as an
independent construction, and why. This is not a re-adjudication and not a count
of independently constructed rows: that number remains **0**.

### 11.6 What did not change

No proof ran, no capture was re-adjudicated, and no table was regenerated.
Accepted coverage remains **255 / 898**; bound observations remain **222
admitted / 33 refused**; `currently_reproducible` remains **211 yes / 44 no / 0
unknown**; `K_proof` / `K_construction` / `K_observation` remain **222
available / 33 unavailable**; `K_collection` remains `unknown`. The only edits
are the new metric row in `research/CLAIMS.md` and this appended section.

### 11.7 Files

Edited: `research/CLAIMS.md` (one new row in the generalisation-metrics table).
`README.md` was **not** edited: it does not carry the generalisation-metrics
table, so there was no matching row to add. Appended: this section. Not changed:
`research/axis-a/evidence-refusals.csv`, `research/axis-a/evidence-dimensions.csv`,
`research/axis-a/evidence-keys.csv`, `research/axis-a/coverage*.{csv,json}`, any
`research/axis-a/observations/**` record, `TODO.md`, `src/**`, `tools/**`. No
commit was made.

## Repository-state correction (T11.63.6, 2026-12-09)

The "No commit was made" line above was true when written. It is not the
current repository state: the work in this receipt (through §11, T11.62.7.3)
was subsequently committed. The historical line is left intact; this section
records the commit.

- Commit containing the work: `bc6c9a5` — T11.62.7: publish the
  human-proof-dependent row split 16/17
- Full SHA: `bc6c9a51f19579eec361d62c971f02b797212a09`
- Branch at writing: `staging`; HEAD at writing: `60141a7`

This correction is itself uncommitted at the time of writing; regenerate the
state after committing with `tools/receipt_state.sh`.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
