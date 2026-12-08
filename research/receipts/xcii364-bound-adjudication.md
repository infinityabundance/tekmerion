# XCII.364 — one contemporaneously bound adjudication, and a re-adjudication driver

**Date:** 2026-12-08 (UTC)
**Base:** `staging` @ `35e60d8af522f5dd0ae8b8826fb15f155a9076f2`
**Task:** T11.59.3.5 (demonstrate one fully bound end-to-end adjudication) and
the first half of the 255-row re-adjudication asked for there. T11.59.3.6
(measured CLAIMS rows) is updated only with what actually ran.

**Scope.** This receipt records **four admitted** bound observations and **one
refusal** from a real capture path. It does **not** claim 255/255, and the
historical `evidence-keys.csv` row stays at **0 admitted / 255 refused**. The
batch driver exists and is ready, but the full batch was not run.

---

## 1. What was added

| File | Role |
|---|---|
| `tools/evidence_dimensions.py` | new `--admit-observation PATH` mode plus the `bound-observation/v1` schema check; recomputes all eight `K_proof` components, the observation/verdict digests and both keys from the bytes each record names. No change to the historical table generator (regenerated output is byte-identical; §6). |
| `tools/re_adjudicate.py` | sequential batch driver: preflight, emit, statement extraction, `tools/sealed_capture.sh` (12 G cap), record construction, admission, one observation per task, `index.json`. |
| `research/axis-a/observations/**` | five task directories (four admitted, one refused) and `index.json`. |
| `research/CLAIMS.md`, `README.md` | one measured row each; the historical evidence-key row is untouched. |

The key graph is unchanged and is reused from the production module:

```
K_proof       = H(artifact, statement, certificate, semantics,
                  dependencies, target_manifest, engine, kernel)
K_observation = H(K_proof, observation_sha256, transcript_sha256, verdict)
```

`admitted 1` is printed only when every component re-hashes to its recorded
value **and** the captured transcript's own `===VERDICT===` line names the same
statement, artifact, mask, hypothesis count and free-variable count.

---

## 2. Environment at capture time

```
$ free -g
              total        used        free      shared  buff/cache   available
Mem:             125          25          69           0          29          99
Swap:            125          17         108
```

Available memory (99 G) exceeds `3 × 12 G`; the driver refuses to start below
that threshold. Each capture ran through `tools/cap.sh 12G`, one process at a
time (`-j1` equivalent: the driver never overlaps captures). `nproc` is 16 but
the sample was serial.

Disk: 126 G available on the project volume before the run (AGENTS.md §7 floor
is 3 G).

---

## 3. The exact production command and the admitted record

### 3.1 Capture invocation (arm add; written into the record)

```
tools/sealed_capture.sh \
  --task arm.bignum_add.BIGNUM_ADD_CORRECT --arch arm \
  --statement research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/statement.txt \
  --library-dir .bench/xcii34/gen \
  --answer research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/answer.fed \
  --cap 12G --timeout 1800 \
  --workdir <abs>/.bench/x364/capture/arm__bignum_add__BIGNUM_ADD_CORRECT
```

Result line from the capture log:

```
===VERDICT=== status=checked theorem=BIGNUM_ADD_CORRECT conclusion_sha256=9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

Peak from the same log (`cap.sh` stderr line):
`sampled_group_peak_rss_kb=199700 max_process_vmhwm_kb=199700` (≈ 195 MiB).

### 3.2 Record contents (the first contemporaneously bound observation)

```
task         arm.bignum_add.BIGNUM_ADD_CORRECT
artifact     69c1adeec1824d01f50298217c074efc6084dbb8d50bacabdb7d399ebfb1a1a1
statement    9d9ec47e4885b1d3a26c56ebcdb18f56d6779833a21e8d053c848328d5c85c36  (canonical conclusion;
             the specification text file `statement.txt` is 96992821f3b15a8578cacf2aaefeab5ebb3083d191f998a08f6d0a3003fa339a)
certificate  8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  (= audited answer)
semantics    4e08e32c6aa3afe27c89a500a9ef5b0d4e357d5d44ad525c9a82abaebaa0a5d0  (.bench/s2n-bignum/arm/proofs/base.ml)
dependencies c81b4f0e0d016a359e505b2dbf015fc69cb7390d193317ba0f5e15492819d0b7  (mask [1,2,3], hyp 0, frees 0)
target      4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  (research/sealed/targets.json)
engine      b28308437058bb61453addc37d0fd65397cc6332f2679e0c5fe45b7e9957bf64
kernel      5b2ca77851e0fe7881bdaba939a747334a63720b7771fa48b0ded59afad56135
transcript  4824fcec5022b65c714c161fe9fd8807942bafeb63d34188b63f77a6c7d37a26
            790068 bytes (actual verdict.transcript; stored gzipped)
K_proof       9087bbd288bc7e95057ffdde803787f2cd6d2daaed3f92730032b7e14311568f
K_observation 0cb4e28e16511eae005a6d55902e5db0826026e996e36ac3f7ce62b042a5ce2c
```

*Engine* is the canonical hash over the exact binaries used — `adjudicate`,
`ocamlc`, `ocamlopt.byte`, `ocamlfind`, the per-run `sealed.exe`, the capture
driver `sealed_capture.sh` and the resource wrapper `cap.sh` — plus `Cargo.lock`
and the frozen dependency closure.

*Kernel environment* is the canonical hash over the frozen HOL entry point
(`hol.sh`, pinned by the freeze but **not executed** by this path), the units
actually linked into the run (`hol_lib.cmxa`, `x25_defs.{cmx,cmi,ml}`,
`x25_prelude_arm.{cmx,cmi,ml}`), the structured-verdict producer source that is
compiled verbatim into the run (`tools/w1_hol_capture.ml`) and the generated run
scripts (`sealed.ml`, `sealed.mli`, `setup.stub`). It is a distinct digest from
the target manifest and from the ISA semantics component.

### 3.3 The production admission path

```
$ python3 tools/evidence_dimensions.py --admit-observation \
    research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json
bound_observation arm.bignum_add.BIGNUM_ADD_CORRECT
  K_proof 9087bbd288bc7e95057ffdde803787f2cd6d2daaed3f92730032b7e14311568f
  K_observation 0cb4e28e16511eae005a6d55902e5db0826026e996e36ac3f7ce62b042a5ce2c
admitted 1
$ echo $?
0
```

The record is
`research/axis-a/observations/arm__bignum_add__BIGNUM_ADD_CORRECT/observation.json`.

### 3.4 Tamper controls (the admission is not vacuous)

Three copies of the record were altered and re-run:

```
$ python3 tools/evidence_dimensions.py --admit-observation /tmp/tampered-key.json
  refuse ...: K_observation:mismatch:recorded=000…:recomputed=0cb4e28e…
$ python3 tools/evidence_dimensions.py --admit-observation /tmp/tampered-transcript.json
  refuse ...: transcript:sha256-mismatch:recorded=111…:actual=4824fcec…
$ python3 tools/evidence_dimensions.py --admit-observation /tmp/tampered-artifact.json
  refuse ...: artifact:sha256-mismatch:recorded=222…:actual=69c1adee…
```

Each exited 1 with `refused 1`.

---

## 4. Batch driver and sample outcome

Driver: `tools/re_adjudicate.py`. Sample command:

```
$ python3 tools/re_adjudicate.py --sample
```

The sample is five tasks spanning ARM and x86 and add/mul:

| Task | Result | Transcript bytes / SHA-256 | Peak RSS (K) | `K_proof` |
|---|---|---|---|---|
| `arm.bignum_add.BIGNUM_ADD_CORRECT` | **admitted** | 790068 / `4824fcec…37a26` | 199700 | `9087bbd2…568f` |
| `arm.bignum_madd.BIGNUM_MADD_CORRECT` | **admitted** | 786170 / `d9088c68…44b0` | 206900 | `24dcbde1…4484` |
| `arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT` | **admitted** | 787931 / `686976cc…8c7c` | 208712 | `2598abcf…f0b4` |
| `x86.bignum_add.BIGNUM_ADD_CORRECT` | **admitted** | 792451 / `9fc01f3e…59c3` | 314504 | `36138881…8f59` |
| `x86.bignum_mul_4_8.BIGNUM_MUL_4_8_CORRECT` | **refused** | 787381 / `7a631031…6247` | 305696 | — |

```
observations 5
admitted 4 refused 1
```

Each admitted task has its own `observation.json`, and
`python3 tools/re_adjudicate.py --admit-only` replays the production admission
over every existing record:

```
$ python3 tools/re_adjudicate.py --admit-only
admitted arm.bignum_add.BIGNUM_ADD_CORRECT
admitted arm.bignum_madd.BIGNUM_MADD_CORRECT
admitted arm.bignum_mul_4_8_alt.BIGNUM_MUL_4_8_ALT_CORRECT
admitted x86.bignum_add.BIGNUM_ADD_CORRECT
observations 4
admitted 4 refused 0
$ echo $?
0
```

Preflight refusals are also exercised: `arm.bignum_add_p25519` is refused at
emission (`emitter-refused:rc=1`) because the standard emitter does not
reproduce its audited answer, and the driver will not substitute a different
certificate.

### 4.1 The refusal, exactly

The x86 multiply emitted its answer and ran, but the kernel-side tactic failed:

```
Failure("X86_CONV: can't find `bytes_loaded .. .. bignum_mul_4_8_tmc` from ths")
===TACTIC EXCEPTION===
...
Rejection: TacticException { detail: Diagnostic { text: "the capture recorded a tactic exception" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

Cause: the upstream x86 multiply proofs define their step rule with
`X86_MK_CORE_EXEC_RULE`, while `tools/sealed_capture.sh` hardcodes
`X86_MK_EXEC_RULE` for the x86 shape. `x86.bignum_add` uses
`X86_MK_EXEC_RULE` and is admitted; the multiply task needs the core-rule
constructor that the capture harness does not dispatch. **123 of the 135
accepted x86 tasks** contain `X86_MK_CORE_EXEC_RULE` in their upstream proof, so
the unmodified capture path cannot bind them. This is recorded as a refusal, not
retried or worked around; `tools/sealed_capture.sh` was not edited.

## 5. Full 255-row status

**Not run, and not claimed.** The driver is ready for a task list
(`--tasks-file`, `--limit`, resumable `--admit-only`), one capture at a time,
one observation per task. The sample took 3 m 53 s for five captures; the
constructor-dispatch limitation above bounds any future run well below 255/255
even before answer-reproducibility (211/255) is considered. The honest current
statement is:

* 4 contemporaneously bound observations admitted;
* 1 refusal with a named harness cause;
* historical evidence table still **0 admitted / 255 refused**.

## 6. Historical table unchanged

The production generator was re-run to the committed paths. Its output is
byte-identical to the committed table, and the historical admission is still
zero:

```
$ python3 tools/evidence_dimensions.py --out /tmp/ed2.csv --evidence-keys-out /tmp/ek2.csv
...
proof_key: available=0 unavailable=255
observation_key: available=0 unavailable=255
collection_key: unknown reason=unavailable-observation-key
evidence_key_admitted 0 refused 255
$ diff -q /tmp/ek2.csv research/axis-a/evidence-keys.csv && echo identical
identical
$ diff -q /tmp/ed2.csv research/axis-a/evidence-dimensions.csv && echo identical
identical
```

So the historical `K_proof`/`K_observation` row remains
**0 available / 255 unavailable**; the four new records are separate
`bound-observation/v1` artifacts and do not back-fill the CSV. Only after a
complete batch is run with adjudication-time identities would the table be
regenerated with available keys.

## 7. What is and is not established

**Established (measured above):**

* a real sealed capture, adjudicated by `target/debug/adjudicate`, can be bound
  at adjudication time to artifact, statement, answer, ISA semantics,
  dependency closure, target manifest, engine binaries, kernel environment and
  the actual transcript;
* `K_proof` and `K_observation` are available and reproduce from bytes for four
  tasks;
* a tampered component is refused;
* the driver runs task-at-a-time under a 12 G cap and records refusals.

**Not established:**

* 255/255 re-adjudication — not run; blocked in part by the x86 constructor
  dispatch described in §4.1;
* any change to the historical evidence table;
* a generalisation or frontier-superiority claim (none is made here).
