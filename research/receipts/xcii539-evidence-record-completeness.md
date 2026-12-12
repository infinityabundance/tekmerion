# XCII.539 — Evidence-record completeness rename, gap classification, and required substitution control

- **Task:** T11.91.8 (rename + boundary + schedule the 33 gaps) and T11.91.9
  (permanent required certificate-substitution negative control).
- **Repository / branch:** `/mnt/1tb_kingston/Tekmerion`, `staging` (not switched,
  not committed, not pushed).
- **Date:** 2026-12-12.
- **Resources:** `free -g` before the run (small files only; no proof build, no
  network, no OOM-capable command):

  ```
                 total        used        free      shared  buff/cache   available
  Mem:             125          22          91           0          12         103
  Swap:            125          27          98
  ```

  Available 103 GB, well above the 4 GB stop threshold. No HOL run was performed.

## 1. Rename and boundary

The metric **dependency closure** is renamed to **evidence-record completeness**
(T11.91.8). The tool keeps its path (`tools/dependency_closure.py`), and the
audit now writes:

- `research/axis-a/evidence-record-completeness.csv`
- `research/axis-a/evidence-record-completeness.md`
- `research/axis-a/evidence-record-completeness.json`

The old `research/axis-a/dependency-closure.csv` and `.md` are deprecation
pointers only.

The report and JSON state the boundary explicitly:

- **Establishes:** recorded component presence and internal consistency of each
  row's own recorded cells (the admission conjunction, the canonical dependency
  digest, and the recomputed `K_proof`/`K_construction`/`K_observation`).
- **Does not establish:** replay of every theorem, verification of every
  referenced artifact, or logical dependency closure. A `closed` component is a
  recorded digest, not a re-executed proof.

## 2. Verbatim audit output

```
$ python3 tools/dependency_closure.py --audit
wrote research/axis-a/evidence-record-completeness.csv
wrote research/axis-a/evidence-record-completeness.md
wrote research/axis-a/evidence-record-completeness.json
rows 256
components 17
evidence_record_complete 223/256
gaps 246
gap_rows 33
class recoverable-from-stored-bytes 0
class permanently-unrecorded 231
class policy-superseded 15
```

- 256 tasks × 17 components = 4352 cells: 4106 closed, 246 gaps.
- 223 rows fully complete; 33 rows with at least one gap.
- Per-component gap counts: `certificate 15`, `kernel 33`, `engine 33`,
  `configuration 33`, `transcript 33`, `proof_key 33`, `construction_key 33`,
  `observation_key 33`.

## 3. Classification of the 33 gap rows (stored bytes only)

Every gap cell is classified by `_classify_gap` from files that exist on disk.
The per-row record is in `evidence-record-completeness.json` under `gap_plan`,
and the per-cell classification is in the CSV columns
`classification,recovery_source,action`.

**Evidence basis.** For all 33 gap tasks, the committed observation directory
contains only `answer.fed`, `capture.log.gz`, `emit.log`, `emitted.answer`,
`refusal.json` and `statement.txt`. The following are **absent** for every one
of the 33: `observation.json`, `verdict.transcript.gz`, `run/`, and
`.bench/x364/capture/<task>`. The stored `refusal.json` records
`status=refused` with `capture-refused:rc=1:...`. Representative refusal
(`arm__bignum_bigendian_4__BIGNUM_BIGENDIAN_4_CORRECT/refusal.json`):

```
{"observation": null, "reason": "capture-refused:rc=1: ... Error: Unbound value BIGNUM_FROMBEBYTES_4_CORRECT ...", "status": "refused", "task": "arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT"}
```

Therefore the seven bound-observation components (`kernel`, `engine`,
`configuration`, `transcript`, `proof_key`, `construction_key`,
`observation_key`) are **permanently-unrecorded** for all 33 rows: the historical
capture never recorded them and no stored file can supply them. No recovery was
invented.

For the 15 certificate gaps, the stored `emitted.answer` is the **current**
emission, which differs from the audited answer and supersedes it only for the
current-artifact claim. Representative check
(`x86__bignum_montmul_p384__BIGNUM_MONTMUL_P384_CORRECT`):

```
$ sha256sum research/axis-a/observations/x86__bignum_montmul_p384__BIGNUM_MONTMUL_P384_CORRECT/emitted.answer
e5a84c0efe713c99cd051f6e74626105d1c8648743571187bd61998043fdeb4f  .../emitted.answer
$ grep '^x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT,' research/axis-a/current-emission.csv | cut -d, -f1-5
x86.bignum_montmul_p384.BIGNUM_MONTMUL_P384_CORRECT,standard,e5a84c0efe713c99cd051f6e74626105d1c8648743571187bd61998043fdeb4f,8c4bd8a5cae17266415cca34614c466639f132c315295e3dee468fe69a4b1537,no
```

The stored emission equals the census `emitted_sha256` and differs from the
audit digest (`...8c4bd8a5...`), so the certificate is **policy-superseded** by
the current-artifact observation. The historical certificate itself is not
recovered.

**Counts (verbatim):** `recoverable-from-stored-bytes 0`,
`permanently-unrecorded 231`, `policy-superseded 15` (total 246).

**STOP condition:** no gap row had evidence that could not be located; all 33
rows were classified from stored bytes, so the stop condition was not triggered.

**Schedule.** Every gap row is scheduled with a deterministic order and a batch:

- **Batch 1 — 15 rows** with a policy-superseded certificate: resolve the
  certificate policy from the current emission, then re-capture.
- **Batch 2 — 18 rows**: re-capture only.

A re-capture is a new capped sealed adjudication (`tools/cap.sh`), not a
back-fill; it is scheduled here and not performed by this audit.

## 4. Certificate-substitution control (required)

```
$ python3 tools/dependency_closure.py --substitution-control arm.bignum_add.BIGNUM_ADD_CORRECT
substitution_control task=arm.bignum_add.BIGNUM_ADD_CORRECT
baseline admitted 1
tampered_copy /tmp/tekmerion-substitution-control/arm.bignum_add.BIGNUM_ADD_CORRECT-y6kkecb1/observation.json
original_certificate_sha256 8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
substituted_certificate_sha256 580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1
admission_exit 1
substitution_control accepted=false
refusal:
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1'
  refuse arm.bignum_add.BIGNUM_ADD_CORRECT: adjudication:answer_fed_sha256-mismatch:event='8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14':record='580a99018df5b0550786baab36e2f8689c41d0254548b4e2609ae0e31a8a06d1'
```

The control is now **required**: the tool exits non-zero if a substituted
certificate is accepted, and the test
`test_substitution_control_is_a_required_negative_control` asserts
`accepted=false` and that the refusal is the adjudication-event mismatch
(`adjudication:answer_sha256-mismatch`), not a record-local checksum. It skips
only when `research/axis-a/observations` (or the specific observation) is absent,
and the skip message is loud.

## 5. Self-test (verbatim)

```
$ python3 tools/dependency_closure.py --self-test
self_test ok rows=256 evidence_record_complete=223/256 gaps=246 gap_rows=33 recoverable-from-stored-bytes=0 permanently-unrecorded=231 policy-superseded=15
```

## 6. Tests (verbatim summary)

```
$ python3 -m unittest tests.test_dependency_closure -v
Ran 10 tests in 0.915s

OK
```

## 7. Determinism

Two consecutive `--audit` runs are byte-identical:

```
$ sha256sum -c /tmp/erc.sha
research/axis-a/evidence-record-completeness.csv: OK
research/axis-a/evidence-record-completeness.md: OK
research/axis-a/evidence-record-completeness.json: OK
```

Committed digests:

```
178944f2ac63c3ee7ea882b2585767a41675f2b651bad9e0993124f553faf645  research/axis-a/evidence-record-completeness.csv
81b70ef7414bab44d5879226df2933661830cbdbbf96ad47892630bae27694f3  research/axis-a/evidence-record-completeness.md
926207fd037324fc78dae15789bf3d34f370e42dfe751309c4454a32e52a06cb  research/axis-a/evidence-record-completeness.json
```

## 8. Files changed

```
 M research/axis-a/dependency-closure.csv     (deprecation pointer)
 M research/axis-a/dependency-closure.md      (deprecation pointer)
 M tests/test_dependency_closure.py
 M tools/dependency_closure.py
?? research/axis-a/evidence-record-completeness.csv
?? research/axis-a/evidence-record-completeness.json
?? research/axis-a/evidence-record-completeness.md
```

`TODO.md`, `research/axis-a/observations/**`, `evidence-dimensions.csv`,
`current-emission.csv`, `src/**`, `Cargo.*`, proofs and bench artifacts were not
modified.

## 9. Boundary

No proof, kernel verdict, coverage row or admissible-state cell changes. The
metric only records whether the components are present and internally
consistent. A `permanently-unrecorded` gap stays permanently unrecorded in this
record; the scheduled re-capture would be a new observation, not a recovery of
the historical one.
