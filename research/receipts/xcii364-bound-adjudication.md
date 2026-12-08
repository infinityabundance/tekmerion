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
