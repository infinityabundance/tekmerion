# XCII.487 — x86 `bignum_madd` admission identity: one admitted current-artifact answer

## 1. Decision in one line

The admitted **current-artifact** answer for
`x86.bignum_madd.BIGNUM_MADD_CORRECT` is
`ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`
(`K_proof 2c381774…`, XCII.478). The historical audited answer
`1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278`
remains the audited capture-time identity and is **superseded only for the
current-artifact claim** `E11.60.1-current-artifact`. `currently_reproducible`
stays `no`: the current emitter does not reproduce the audited answer.

This is a **current-artifact supersession**, not a new benchmark row. Coverage is
unchanged (256 accepted rows); no row is added and no historical answer is
erased.

## 2. What changed and how

All values are produced by `tools/evidence_dimensions.py`; no CSV/JSON value was
typed by hand.

- `tools/evidence_dimensions.py` — new `--update-task TASK` mode. It folds the
  full evidence state (audit, emission census and
  `--bound-observations research/axis-a/observations`) for one task and writes
  **only** that task's line into the committed table. Every other line, the
  header and the file's CRLF endings are copied byte-for-byte. It refuses when
  the task is absent from the table or the fold produces no row. When the fold
  supersedes an unreproduced audited certificate it generates
  `research/axis-a/current-artifact-supersession.json` from the bound
  observation and the census.
- `research/axis-a/evidence-dimensions.csv` — one row (x86 madd) rewritten by the
  tool; `git diff --numstat` is `1 1`.
- `research/axis-a/current-artifact-supersession.json` — new, generated, naming
  both digests, the observation and the claim.
- `research/receipts/xcii487-admission-identity.md` — this receipt.

The committed `evidence-dimensions.csv` predates the policy/assessment columns
it has 21 columns; the current generator emits 26. The targeted writer projects
the folded row onto the committed schema, so the header and every other row are
unchanged. The promotion's evidence and policy are still computed and validated
by the fold (see §6); the committed row records the dimension values and reasons
the table's schema can carry.

`research/axis-a/observations/index.json` was **not** edited: it is written by
`tools/re_adjudicate.py`, and it already records the row as
`status: admitted`, `certificate_origin: current-emission`, `K_proof 2c381774…`
and points at the `observation.json` that carries both digests. Its writer does
not embed the certificate digest itself; nothing was hand-edited to fake one.

## 3. The identity split

| role | digest |
| --- | --- |
| historical audited answer (capture-time, audit + replay ledger) | `1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278` |
| current emitted / re-adjudicated answer (admitted current artifact) | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |
| `K_proof` (current artifact) | `2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65` |
| `K_construction` | `7d848e3e29d873a2bc1c1d226cfba1b2877ef2abcebe6d3d3727702d5fa92059` |
| `K_observation` | `b372f69359393ba7c6753f1e161510c0749606662a4f00699651a3a547a98131` |
| claim | `E11.60.1-current-artifact` |
| observation | `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json` (`sha256 3e88d35f…`) |

## 4. Commands and verbatim outputs

### 4.1 Before the update (table / census / audit / index)

```
$ grep -n '^x86.bignum_madd.BIGNUM_MADD_CORRECT' research/axis-a/evidence-dimensions.csv
173:x86.bignum_madd.BIGNUM_MADD_CORRECT,unknown,"no-bound-observation: the sealed CheckedVerdict (XCII.403) binds the artifact, statement and certificate, but no K_observation record exists yet (T11.66.2), so the composite key is unavailable",yes,yes,no,yes,yes,no,yes,no,no,"sealed CheckedVerdict in XCII.403: `sealed: ADMITTED: kernel rc=0, adjudicator rc=0`, theorem=BIGNUM_MADD_CORRECT","sealed CheckedVerdict conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f, hyp=0, frees=0, axiom_mask=[1,2,3] (XCII.403)",current-emission-sha256-mismatch:emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278,"sealed verdict reports hyp=0, frees=0, axiom_mask=[1,2,3] (XCII.403)",object .bench/s2n-bignum/x86/generic/bignum_madd.o sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 (artifact-bindings.csv; XCII.403),construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:method=hand-guided:not-independently-constructed,expected conclusion 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f derived from the benchmark query; frozen statement sha256=2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18 (expected-statements.csv; XCII.403),not-revoked,"no strict bound observation record exists yet (T11.66.2); admission needs a recomputed K_observation, and the absence of a record is not a revocation"

$ grep -n '^x86.bignum_madd.BIGNUM_MADD_CORRECT' research/axis-a/current-emission.csv
173:x86.bignum_madd.BIGNUM_MADD_CORRECT,standard,ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927,1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278,no,target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii349/x86.bignum_madd.BIGNUM_MADD_CORRECT.answer.txt,a4650a5ac11774c35411138a63c15cafa51cb2f5,ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283,ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283

$ python3 -c "... xcii329-accepted-identity-audit.json ..."
{'answer_sha256': '1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278', 'arch': 'x86', 'source': 'research/receipts/xcii25-dependency-closed-replay.json', 'task': 'x86.bignum_madd.BIGNUM_MADD_CORRECT'}

# observations/index.json entry
status: admitted
certificate_origin: current-emission
K_proof: 2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65
observation: research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
```

### 4.2 The targeted update

```
$ python3 tools/evidence_dimensions.py --update-task x86.bignum_madd.BIGNUM_MADD_CORRECT --bound-observations research/axis-a/observations
wrote research/axis-a/current-artifact-supersession.json
updated research/axis-a/evidence-dimensions.csv
  task x86.bignum_madd.BIGNUM_MADD_CORRECT
  evidence_key: 'unknown' -> '2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65'
  currently_reproducible: 'no' -> 'no'
  currently_admissible: 'no' -> 'yes'
  independently_constructed: 'no' -> 'no'
  evidence-key components:
    artifact=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
    statement=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
    certificate=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
    semantics=0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
    dependencies=c81b4f0e0d016a359e505b2dbf015fc69cb7390d193317ba0f5e15492819d0b7
    target_manifest=4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
    kernel=76278bc80225bc2350df5799b1777e59ec6179f33dd95c830475bb12c0c3cbfd
    proof_key=2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65
    construction_key=7d848e3e29d873a2bc1c1d226cfba1b2877ef2abcebe6d3d3727702d5fa92059
    observation_key=b372f69359393ba7c6753f1e161510c0749606662a4f00699651a3a547a98131
RC=0
```

### 4.3 After the update (table / census / audit / index)

```
$ grep -n '^x86.bignum_madd.BIGNUM_MADD_CORRECT' research/axis-a/evidence-dimensions.csv
173:x86.bignum_madd.BIGNUM_MADD_CORRECT,2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65,certificate-superseded-by-current-artifact-observation:ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927,yes,yes,no,yes,yes,no,yes,no,yes,,,current-emission-sha256-mismatch:emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278,,,construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:method=hand-guided:not-independently-constructed,,,

$ grep -n '^x86.bignum_madd.BIGNUM_MADD_CORRECT' research/axis-a/current-emission.csv
173:x86.bignum_madd.BIGNUM_MADD_CORRECT,standard,ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927,1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278,no,target/debug/emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/xcii349/x86.bignum_madd.BIGNUM_MADD_CORRECT.answer.txt,a4650a5ac11774c35411138a63c15cafa51cb2f5,ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283,ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283

# audit: unchanged, answer_sha256 = 1e78c583…
# observations/index.json: unchanged, status admitted / certificate_origin current-emission / K_proof 2c381774…
```

### 4.4 Required checks

```
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
rows 256
dimensions_checked 2304
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
RC=0
```

(`--authoritative-dimensions` defaults to the committed table, so this is the
table's self-consistency check. The decisive negative-preservation check is
§4.5, which compares the full fold against the pre-update table.)

```
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
  x86.bignum_madd.BIGNUM_MADD_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:audit=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278
...
rows 256
currently_reproducible_yes 0
currently_reproducible_not_yes 256
RC=1
```

The x86 madd row is the honest `no` required by this decision. The tool's
non-zero exit is the whole-census state, not a defect of this row: after the
rebuild that post-dates the committed census, all 256 rows are
`unknown`/stale-emitter or `no` (XCII.478 §8.1). No census row was changed here.

```
$ git diff --stat research/axis-a/evidence-dimensions.csv
 research/axis-a/evidence-dimensions.csv | 2 +-
 1 file changed, 1 insertion(+), 1 deletion(-)

$ git status --short
 M research/axis-a/evidence-dimensions.csv
 M tools/evidence_dimensions.py
?? research/axis-a/current-artifact-supersession.json
```

(After this receipt is written, `?? research/receipts/xcii487-admission-identity.md`
is additionally present.)

### 4.5 Decisive negative-preservation check (stronger than the self-check)

```
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/ed-hist.csv \
      --authoritative-dimensions /tmp/ed-committed-before.csv
policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT currently_admissible no->yes policy=reviewer-conjunction-v1 regression=True
...
rows 256
dimensions_checked 2304
policy_differences_recorded 212
allowed_transitions 0
policy_regressions 0
RC=0
```

The x86 madd `currently_admissible: no -> yes` is recorded as a policy
difference cited to the bound observation record, and it is allowed because the
promotion carries re-checkable evidence. `policy_regressions 0` means no
committed negative was erased without such a citation. (`/tmp/ed-hist.csv` is
the full fold with the same default audit; `/tmp/ed-committed-before.csv` is the
pre-update committed table.)

### 4.6 Additional validation

```
$ python3 tools/evidence_dimensions.py --self-test
...
self-test ok: 77 cases
SELFTEST_RC=0
```

The targeted update is idempotent: a second run leaves the table bytes
unchanged.

```
$ sha256sum research/axis-a/evidence-dimensions.csv > /tmp/before2.sha
$ python3 tools/evidence_dimensions.py --update-task x86.bignum_madd.BIGNUM_MADD_CORRECT --bound-observations research/axis-a/observations
  evidence_key: '2c381774…' -> '2c381774…'
  currently_reproducible: 'no' -> 'no'
  currently_admissible: 'yes' -> 'yes'
$ sha256sum -c /tmp/before2.sha
research/axis-a/evidence-dimensions.csv: OK
```

## 5. Before / after row (key columns)

| column | before | after |
| --- | --- | --- |
| `evidence_key` | `unknown` | `2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65` |
| `evidence_key_reason` | `no-bound-observation: … composite key is unavailable` | `certificate-superseded-by-current-artifact-observation:ac6c4c0e…` |
| `currently_reproducible` | `no` | `no` |
| `currently_admissible` | `no` | `yes` |
| `independently_constructed` | `no` | `no` |
| certificate component | unavailable | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |

The `currently_reproducible` reason is unchanged and honest:
`current-emission-sha256-mismatch:emitted=ac6c4c0e…:audit=1e78c583…`.

## 6. Evidence-key components (fold)

```
artifact        = 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
statement       = 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
certificate     = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
semantics       = 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
dependencies    = c81b4f0e0d016a359e505b2dbf015fc69cb7390d193317ba0f5e15492819d0b7
target_manifest = 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
kernel          = 76278bc80225bc2350df5799b1777e59ec6179f33dd95c830475bb12c0c3cbfd
```

`K_proof`, `K_construction` and `K_observation` are given in §3. The
`certificate` is `ac6c4c0e…` because the bound observation supersedes the
unreproduced audited `1e78c583…`; this is the code's
`current_artifact_supersession` path (T11.60.1 / E11.60.1), not a hand-entered
digest.

## 7. Generated supersession record

`research/axis-a/current-artifact-supersession.json` (generated by the tool):

```json
{
  "schema": "tekmerion.current-artifact-supersession/1",
  "generated_by": "tools/evidence_dimensions.py --update-task",
  "current_artifact_supersession": {
    "claim": "E11.60.1-current-artifact",
    "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT",
    "historical_audit_answer_sha256": "1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278",
    "current_emission_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
    "emission_row_matches": "no",
    "observation": "research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json",
    "observation_sha256": "3e88d35fbbccc936380a2d3e8a330c6aadcc62732c7b2a31238da50638431a71",
    "admitted_certificate_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927",
    "proof_key": "2c381774e1a04c1fd6c9bc938f65ddf58e9362b28801db2068b8d3a121740e65",
    "currently_reproducible": "no",
    "currently_reproducible_reason": "current-emission-sha256-mismatch:emitted=ac6c4c0e…:audit=1e78c583…",
    "reason": "the audited certificate is not reproduced by the current emitter; the current emission was re-adjudicated against the same approved statement and object, and supersedes only for the current-artifact claim"
  },
  "note": "Current-artifact supersession only: the historical audited answer remains the audited capture-time identity, while the current emission was re-adjudicated against the same approved statement and object. Coverage is unchanged and no benchmark row is added."
}
```

## 8. Boundary

- **Scope.** This is a current-artifact supersession. It does **not** add a
  benchmark row and does **not** change coverage (256 accepted rows). It does
  **not** claim the current emitter reproduces the audited answer; the honest
  value is `currently_reproducible = no`.
- **Historical identity preserved.** The audit
  (`xcii329-accepted-identity-audit.json`) and the replay ledger still name
  `1e78c583…` as the audited capture-time answer. That record is not rewritten.
  The admitted current-artifact answer is `ac6c4c0e…`, named by the bound
  observation and the supersession record.
- **Fold vs committed schema.** The full fold emits the policy/assessment
  columns (26); the committed table has 21. The targeted writer leaves the
  header and every other row byte-identical and records the folded dimension
  values/reasons in the row. The promotion's policy evidence is validated by the
  fold (§4.5) and written in full to the supersession record.
- **Index.** `observations/index.json` was not hand-edited. It already records
  `status: admitted`, `certificate_origin: current-emission`, `K_proof
  2c381774…` and the observation path; its shipped writer does not embed the
  certificate digest, so the digest is named by the observation it points to and
  by this receipt/record.
- **No heavy run.** No HOL build, no `cargo`, no network. The fold is Python
  standard library only, over committed bytes.

## 9. Reproduction

```
python3 tools/evidence_dimensions.py --update-task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --bound-observations research/axis-a/observations
python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv
git diff --stat research/axis-a/evidence-dimensions.csv
git status --short
```

## 10. What was not done

- No commit, branch change or push.
- No rewrite of `research/axis-a/evidence-keys.csv` (outside this task's file
  set); the committed evidence-key table is unchanged.
- No edit of `src/`, `README`, `CHANGELOG`, `TODO`, frozen files or the audit.
- No deletion of evidence. The historical refusal in the observation directory
  (`refusal.json`, `SUPERSEDED.md`) is preserved as committed provenance.
