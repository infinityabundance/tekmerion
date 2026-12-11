# XCII.514 (P1.4 / T11.86.8.1–.3) — end-to-end construction–check–failure–repair–reverification demo

**Task.** Build a reproducible, development-only, end-to-end demonstration of the
evidence lifecycle — construction, checking, controlled failure, recording, repair and
reverification — using **real components on real bytes**, not mocked outcomes.

**Result in one line.** `dev/e2e_demo/demo.py` runs the 16-step sequence on a copy of the
real `x86.bignum_madd` evidence bundle: `--check-bundle` and `--admit-observation` admit
the pristine bundle and the real observation; a one-byte `.text` flip makes both real tools
refuse; the optional real `sealed_capture`/adjudicator refuses with `ObjectMismatch`; the
failure is recorded as a typed `representation_mismatch` in the real `dev/failure_store`;
restoring the original bytes makes both real tools admit again. The default run exits 0;
10 tests pass (9 default, 1 gated on the real kernel).

---

## 1. Real inputs (read-only)

| input | role |
|---|---|
| `research/evidence/x86.bignum_madd/` | the accepted bundle (`answer.answer`, `verdict.txt`, `object.o`, `statement.query.txt`, `sealed.transcript.xz`, `MANIFEST.json`); copied, never edited in place |
| `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json` | the real `bound-observation/v1` record; `--admit-observation` returns `admitted 1` |
| `dev/failure_store/store.py` | content-addressed `FailureEvent` store (real API) |
| `tools/evidence_dimensions.py` | `--check-bundle`, `--admit-observation` (real tool) |
| `tools/sealed_capture.sh`, `tools/cap.sh` | optional real kernel re-check under a `3G` cap |

The demo writes only inside a temporary workspace (`/tmp/tekmerion-e2e-*`). It does not
touch the committed failure store, the evidence bytes, the observation records, production
code, `Cargo.toml`, `TODO.md`, or `README.md`/`CHANGELOG.md`.

## 2. Boundary (explicit)

The demo demonstrates **invalidation and restoration of the existing accepted artifact** on
a copied bundle. It does **not** construct a new proof, produce a new kernel verdict, or
change any coverage. The pass is the existing accepted artifact; the failure is a
deliberately corrupted *copy*; restoration re-copies the original bytes. The recorded
failure is a `representation_mismatch` with `logical_invalidity = false` — the theorem
about the original object is not refuted and the modified object was never proven.

## 3. The controlled defect

`demo.controlled_flip` parses the ELF section headers, finds `.text`, and flips its first
byte with XOR `0xFF`. Both digests are recomputed from the bytes on disk:

```
.text offset 64: 0xf3 -> 0x0c
original 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
modified 38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
```

The refusals below come from the real tools' own recomputation, not a simulated boolean.

## 4. Commands run and verbatim results

### 4.1 Fast path

```
$ python3 dev/e2e_demo/demo.py 2>&1 | tail -50
==============================================================================
Tekmerion end-to-end evidence lifecycle demonstration (development only)
==============================================================================
task:      x86.bignum_madd.BIGNUM_MADD_CORRECT
workspace: /tmp/tekmerion-e2e-7sv0po88
boundary:  Demonstrates invalidation and restoration of the existing accepted x86 bignum_madd artifact on a copied bundle. It does not construct a new proof, produce a new kernel verdict, or change any coverage. The pass is the existing accepted artifact; the failure is a deliberately corrupted copy; restoration re-copies the original bytes.

controlled defect (real byte change):
  bundle/object.o .text offset 64: 0xf3 -> 0x0c
  object sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 -> 38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523

steps:
  [  ok] copy-bundle                        rc=0    shutil.copytree
         bundle copied; object.o sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  [  ok] check-bundle-pristine              rc=0    tools/evidence_dimensions.py
  [  ok] admit-observation-real             rc=0    tools/evidence_dimensions.py
  [  ok] bind-object-digests                rc=0    hashlib.sha256
         copy=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 manifest=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 observation=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  [  ok] controlled-defect                  rc=0    demo.controlled_flip
         .text offset 64: 0xf3 -> 0x0c; 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 -> 38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
  [  ok] check-bundle-modified              rc=1    tools/evidence_dimensions.py
  [  ok] admit-observation-probe-modified   rc=1    tools/evidence_dimensions.py
  [  ok] kernel-recheck                     rc=-    tools/sealed_capture.sh
         skipped (pass --with-kernel to run the real kernel re-check)

failure event (real dev/failure_store):
  id:        2529c6824717b42e377df3bc3eb8845bf43fd4c1c0c28b0fa9c979519a2e5471
  outcome:   representation_mismatch
  expected:  2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  actual:    38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
  category:  typed-residual
  provenance roles: ['demo-log', 'artifact-pristine', 'artifact-modified', 'demo-script', 'source-observation']
  store.verify: ok

restoration (real tools, real bytes):
  restored object sha256: 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  matches original:       True
  [  ok] check-bundle-restored rc=0
  [  ok] admit-observation-probe-restored rc=0

OUTCOME: PASS

demo-log.json: /tmp/tekmerion-e2e-7sv0po88/demo-log.json
```

Exit code 0.

The two refusals, verbatim from the tool output stored in the log:

```
evidence-bundle-file-sha256-mismatch:object.o:manifest=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80:actual=38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
artifact:sha256-mismatch:recorded=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80:actual=38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
```

### 4.2 Test suite (fast path)

```
$ python3 -m unittest discover -s dev/e2e_demo -p 'test_*.py' 2>&1 | tail -20
...s......
----------------------------------------------------------------------
Ran 10 tests in 2.019s

OK (skipped=1)
```

Test count: **10 tests**, of which **9 run by default** and 1 is skipped unless
`TEKMERION_E2E_KERNEL=1`. The 9 default tests cover: the bundle passes before the defect;
the real observation admits; the defect is detected by the bundle check; the modified copy
is refused by admission; the failure event is recorded with the modified digest and a
content-addressed id; restoration passes again; a forged/stale digest is refused; the log
is deterministic apart from the temp path; the CLI exits 0 and writes the log.

### 4.3 Optional real kernel re-check under `cap.sh 3G`

`free -g` recorded before the run (required ≥ 9 GiB available; 79 GiB was available):

```
               total        used        free      shared  buff/cache   available
Mem:             125          46          68           0          13          79
Swap:            125          71          54
```

```
$ tools/cap.sh --timeout 900 3G -- python3 dev/e2e_demo/demo.py --with-kernel --kernel-timeout 900 2>&1 | tail -55
```

Relevant lines (the whole demo exited 0; only the step list and kernel tail are quoted):

```
  [  ok] check-bundle-modified              rc=1    tools/evidence_dimensions.py
  [  ok] admit-observation-probe-modified   rc=1    tools/evidence_dimensions.py
  [  ok] kernel-recheck                     rc=5    tools/sealed_capture.sh
         exit=5 refused=True (cap 3G, timeout 900s)

failure event (real dev/failure_store):
  id:        870603c67c3b62c26418ad21cc1f1e67b0ac39c59c4ceabb28e9d5084cac9448
  ...
  [  ok] check-bundle-restored rc=0
  [  ok] admit-observation-probe-restored rc=0

OUTCOME: PASS

cap.sh: group=1146100 rc=0 sampled_group_peak_rss_kb=58788 max_process_vmhwm_kb=25224
```

The real adjudicator refusal (retained kernel tail):

```
Rejection: ObjectMismatch { expected: "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80", found: "38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523" }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The producer's manifest confirms the modified object and the independent expected object
digest disagree:

```
object=/tmp/tekmerion-e2e-t9i6_l8m/modified/object.o sha256=38bf5bb57ecc83e69534d3a4beddb0f9d8389b8198fac1502bd604cfcb6b0523
expected_object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
```

### 4.4 Gated kernel test enabled

```
$ tools/cap.sh --timeout 900 3G -- env TEKMERION_E2E_KERNEL=1 python3 -m unittest discover -s dev/e2e_demo -p 'test_*.py' -v 2>&1 | tail -22
...
test_kernel_refuses_modified_object (test_demo.E2EDemoTest.test_kernel_refuses_modified_object) ... ok
...
----------------------------------------------------------------------
Ran 10 tests in 129.735s

OK
cap.sh: group=1158267 rc=0 sampled_group_peak_rss_kb=76320 max_process_vmhwm_kb=44280
```

### 4.5 Repository state

```
$ git status --short
?? dev/e2e_demo/
```

(Verified additionally: `git status --short` for `research/failures`,
`research/evidence/x86.bignum_madd`, and the observation directory each reported 0 changed
lines; the demo writes only under `/tmp`.)

## 5. Failure event (real store)

The event is content-addressed: `id = sha256(canonical_json(body))`, and the file
`<id>.json` contains exactly those canonical bytes. `FailureStore.verify()` reported no
problems for the temporary store (`repo_root = workspace`).

| field | value |
|---|---|
| outcome.type | `representation_mismatch` |
| outcome.expected | `2cd7c6ce…` (original object digest) |
| outcome.actual | `38bf5bb5…` (modified object digest) |
| epistemic.category | `typed-residual` |
| epistemic.logical_invalidity | `false` |
| observation.byte_offset | `64` (`.text`), `0xf3 -> 0x0c` |
| provenance roles | `demo-log`, `artifact-pristine`, `artifact-modified`, `demo-script`, `source-observation` |
| retention | `structured`; artifact `modified/object.o` |

No self-reference: `demo-run.json` (the immutable run record) is written before the event
and is what the event's `demo-log` provenance binds; `demo-log.json` is written after the
event and embeds the run record plus the event and the restoration. An event cannot contain
the hash of a log that contains the event id, so they are split.

## 6. Determinism

- `recorded_at` is a fixed, caller-supplied date; no wall clock is read.
- The byte flip is deterministic (first byte of `.text`).
- Tool output and argv sanitise the temporary workspace to the token `<workspace>`.
- Two runs produce an identical `demo-log.json` apart from the single `workspace` field and
  an identical failure-event id.

## 7. Files added

- `dev/e2e_demo/README.md` — the 16-step sequence, real-vs-orchestration, boundary.
- `dev/e2e_demo/demo.py` — the demonstration (stdlib only).
- `dev/e2e_demo/test_demo.py` — 10 tests (1 gated on the real kernel).
- `research/receipts/xcii514-e2e-demo.md` — this receipt.

## 8. What this does not claim

- No new proof, no new kernel verdict, no coverage change. The pass is the existing accepted
  artifact.
- The refused modified object is not a counterexample and does not refute the theorem; the
  theorem is about the original object.
- The failure store is written only inside the temporary workspace; the committed
  `research/failures` store is not modified.
- A cap that fires is a result, not a retry; the optional kernel step runs one process at a
  time under `tools/cap.sh 3G`.
