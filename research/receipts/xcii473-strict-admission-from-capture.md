# XCII.473 — strict admission from the existing x86 `bignum_madd` capture

**Task:** P0.4 / T11.86.4.1. Attempt to construct a strict
`bound-observation/v1` record for `x86.bignum_madd.BIGNUM_MADD_CORRECT` from
the already-existing sealed capture and run the production admission path.

**Scope:** forensic evidence binding only. No HOL run, no new sealed capture, no
proof claim. Working tree on `staging`; not committed, not pushed, no tag. The
orchestrator commits after review.

## 1. Result in one line

The record was built from the historical capture and **strictly admitted**
(`--admit-observation` exits 0), with all three keys recomputed by the shipped
helpers. The production fold cannot use the record's certificate layer because
the historical accepted-identity audit names a different answer
(`1e78c583…`) than the sealed capture adjudicated (`ac6c4c0e…`); a current-identity
audit entry for the emitted answer would have to be produced by the shipped audit
tool. The production table generation itself is currently blocked by an
**unrelated** stale engine binding in the same audit, so no shipped derived table
was written.

## 2. Inputs verified before any work

The source bytes were hashed before and after the work and are unchanged.

```
before (from the task inputs and the pre-change sha256sum):
54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a  target/debug/deps/adjudicate-491ae18621b38d6f
29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9  .bench/xcii440/sealed.run.log
after (recomputed at the end):
54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a  research/evidence/x86.bignum_madd/historical/adjudicate-54a47815
29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9  .bench/xcii440/sealed.run.log
```

```
54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a  target/debug/deps/adjudicate-491ae18621b38d6f
e10b9010894388053d64bd6e19b3fb35624f25c0fe7f4a19d75edbf0478bfca2  target/debug/adjudicate
29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9  .bench/xcii440/sealed.run.log
84a625824a0ddefe234f492fd5304b9ad6174fe206c4ba05e1463e5d8b536d00  research/evidence/x86.bignum_madd/sealed.transcript.xz
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  research/evidence/x86.bignum_madd/object.o
2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18  research/evidence/x86.bignum_madd/statement.query.txt
ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927  research/evidence/x86.bignum_madd/answer.answer
```

The capture log is exactly the raw transcript the committed xz restores:

```
$ xz -dc research/evidence/x86.bignum_madd/sealed.transcript.xz | sha256sum
29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9  -
```

The manifest in `.bench/xcii440/sealed/manifest.txt` pins the adjudicator to
`54a47815…`, the object to `2cd7c6ce…`, the statement file to `2d220a28…`,
the expected conclusion to `00dd0e49…`, and `answer_fed`/`answer` to
`ac6c4c0e…`. The capture log is strict UTF-8 (792705 bytes, 22183 lines) and
re-encodes to the same bytes, so the gzip transcript round-trips exactly.

## 3. Preserved historical adjudicator

The current `target/debug/adjudicate` is a rebuilt binary
(`e10b9010…`, 141666488 bytes) and was **not** used. The exact historical
adjudicator was preserved from the build tree before it can be lost:

```
$ cmp target/debug/deps/adjudicate-491ae18621b38d6f \
      research/evidence/x86.bignum_madd/historical/adjudicate-54a47815
$ sha256sum target/debug/deps/adjudicate-491ae18621b38d6f \
            research/evidence/x86.bignum_madd/historical/adjudicate-54a47815
54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a  target/debug/deps/adjudicate-491ae18621b38d6f
54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a  research/evidence/x86.bignum_madd/historical/adjudicate-54a47815
```

The preserved file is 136705944 bytes and is byte-identical to the dependency
binary. The record names this path, not the current build.

## 4. Record construction

The builder is a new, focused tool that reuses the shipped helpers and never
runs HOL or `tools/sealed_capture.sh`:

- `tools/bound_observation_from_capture.py` imports `re_adjudicate`
  (`entry`, `rel`, `sha256_file`, `load_exec_ctor`, `PEAK_RE`),
  `evidence_dimensions` (`adjudication_event_entry`, `configuration_identity`,
  `compute_evidence_key`, `compute_construction_key`,
  `compute_observation_key`, `_dependency_closure_digest`, `parse_verdict_line`)
  and `current_evidence` (`engine_identity_from_doc`, `kernel_identity_from_doc`,
  `observation_identity`, `verdict_identity`).

Command (run from the repository root):

```
$ python3 tools/bound_observation_from_capture.py \
    --task x86.bignum_madd.BIGNUM_MADD_CORRECT \
    --capture-workdir .bench/xcii440/sealed \
    --capture-log .bench/xcii440/sealed.run.log \
    --capture-log-sha256 29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9 \
    --observation-dir research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT \
    --adjudicator research/evidence/x86.bignum_madd/historical/adjudicate-54a47815 \
    --object research/evidence/x86.bignum_madd/object.o \
    --statement .bench/xcii339/x86madd/query.txt \
    --answer .bench/xcii440/sealed/answer.fed \
    --record-name bound-observation.json --also-observation-json
```

```
task x86.bignum_madd.BIGNUM_MADD_CORRECT
record research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json
record research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
artifact 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
statement_file 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
statement 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
certificate ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
semantics 0883b22b2e92e4a72e03eb8203a2e4e78616e41e91df9b38d2938e324a1e9527
target_manifest 4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605
engine 4a0d3c8080383e56d57bc02b1768257ca374bb0140d0876dfbf7ece69e4efb1c
kernel 652a7240b23680effe6fbb99bf2ee7976b2f08f40e97cf889eeb2ecf6805661b
configuration 19e5ceaf09620654bbffc61e4f84dbe5221a3b448d0f452bd825796c771e1575
transcript 29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9 bytes=792705
adjudicator 54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a
K_proof 041fdf5d83e749d236ed92d89b90afc83a2df317fd600c35975ef0fe2218672d
K_construction 84be4287803ddfae74da04c3289d2bedf6f97700ebe78f177f32896019e4c8aa
K_observation eda654ec7d3936becfcaabbd92e0889e7e4a6dff7c1cb1db9c12a187282613fe
audit_answer 1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278
audit_identity_same False
```

### 4.1 What the record binds

- **artifact** `research/evidence/x86.bignum_madd/object.o` (tracked copy of
  `.bench/s2n-bignum/x86/generic/bignum_madd.o`, same `2cd7c6ce…`). The object
  is referenced from the evidence bundle because `.gitignore` excludes `*.o`;
  a copy under the observation directory would be lost on a clean checkout.
- **statement** `statement.txt` (`2d220a28…`), expected conclusion
  `00dd0e49…` from `research/axis-a/expected-statements.csv`.
- **certificate** `answer.fed` (`ac6c4c0e…`), the exact `answer_fed` the sealed
  adjudicator consumed.
- **semantics** `.bench/s2n-bignum/x86/proofs/base.ml` (`0883b22b…`).
- **dependencies** mask `[1,2,3]`, `nhyps=0`, `nfrees=0`, canonical closure
  digest `c81b4f0e…`.
- **target manifest** `research/sealed/targets.json` (`4437f90f…`, equal to the
  freeze's `manifest_sha256`).
- **engine** adjudicator `54a47815…`; `ocamlc` `892aa7b4…`;
  `ocamlopt.byte` `ffe9de50…`; `ocamlfind` `6e280156…`; the captured
  `sealed.exe` `8e2578e0…`; `cap.sh` `c5e26923…`; `Cargo.lock` `ceea1699…`;
  dependency closure from the freeze.
- **kernel** `hol.sh` `acb5e0f1…`; `hol_lib.cmxa` `789a58ca…`; `x25_defs`
  `cmx/cmi/ml`; `x25_prelude_x86` `cmx/cmi/ml`; the preserved `run/sealed.ml`
  (`9ce28959…`), `run/sealed.mli` (empty, `e3b0c442…`) and `run/setup.stub`
  (`2be06bae…`); `tools/w1_hol_capture.ml` (`0844cba2…`).
- **transcript** `capture.log.gz` (gzip of the 792705-byte capture log,
  `29962e…`), with the parsed verdict line.
- **adjudication** the `adjudication_event_entry` built from the same capture
  log: it names task `x86.bignum_madd.BIGNUM_MADD_CORRECT`, certificate
  `ac6c4c0e…`, statement `00dd0e49…`, object `2cd7c6ce…`, statement file
  `2d220a28…`, adjudicator `54a47815…`, exits 0/0, mask `[1,2,3]`.

### 4.2 Two filenames, one record

The task names the record `bound-observation.json`. The shipped fold
(`--bound-observations DIR`) discovers records only as `observation.json`
(`load_bound_observations`), so the builder wrote the same bytes to both names
from one buffer:

```
$ sha256sum .../bound-observation.json .../observation.json
8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284  .../bound-observation.json
8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284  .../observation.json
$ cmp .../bound-observation.json .../observation.json && echo IDENTICAL
IDENTICAL
```

The admission command below was run on the task-named file. The fold finds the
canonical twin.

### 4.3 Engine identities the manifest does not pin

The sealed manifest pins only the adjudicator. It does not record `sealed.exe`,
the OCaml tools, `cap.sh` or the capture driver. The record binds:

- `sealed.exe` to the actual captured runner in the capture workdir
  (`8e2578e0…`, dated at capture time);
- `ocamlc`/`ocamlopt.byte`/`ocamlfind`, `cap.sh` and the driver to the bytes
  available at forensic build time, marked `recorded_in_capture_manifest: false`
  in `reconstruction`. These are construction provenance, not `K_proof`
  components; a drift is reported as `engine_live_bytes=no`, not a refusal.

The `K_construction` value therefore binds the engine as recorded today; it is
not a claim that the OCaml tools were byte-identical at capture time.

## 5. Production admission

```
$ python3 tools/evidence_dimensions.py --admit-observation \
    research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json
bound_observation x86.bignum_madd.BIGNUM_MADD_CORRECT
  K_proof 041fdf5d83e749d236ed92d89b90afc83a2df317fd600c35975ef0fe2218672d
  K_construction 84be4287803ddfae74da04c3289d2bedf6f97700ebe78f177f32896019e4c8aa
  K_observation eda654ec7d3936becfcaabbd92e0889e7e4a6dff7c1cb1db9c12a187282613fe
  engine_live_bytes engine.binaries[0]=yes,engine.binaries[1]=yes,engine.binaries[2]=yes,engine.binaries[3]=yes,engine.binaries[4]=yes,engine.binaries[5]=yes
admitted 1
```

Exit status 0. `recompute_bound_observation` re-hashed the artifact, statement
file, certificate, semantics file, target manifest, Cargo.lock, every HOL/kernel
script and the gzip transcript, re-derived the structured verdict and observation
digests, rechecked the adjudication event against the certificate bytes, and
recomputed all three keys from the recorded components. No recorded digest was
taken on trust.

## 6. Fold / index path

### 6.1 Production mode is blocked by an unrelated stale engine binding

The default production generation refuses before writing anything:

```
$ python3 tools/evidence_dimensions.py --bound-observations research/axis-a/observations
refusing: engine binding is not fresh: audit engine_sha256=ea4ed837217270a882985ccc0f6dcab099562499794b9e5fcbe11eb0503b2180 is stale (current ebc4a97aaee736bc0910b4b43e30943cb5b1e9638a9a0f461ef48514d6f5bfe5)
```

Exit status 2. This is a pre-existing inconsistency between
`research/receipts/xcii329-accepted-identity-audit.json` and the current
`research/sealed/frozen.json`, not a property of this record. It means the
production fold did not run and **no shipped derived table was written**.

### 6.2 Documented historical fold (writes only `/tmp`)

To report the cells without touching the shipped tables, the documented
historical mode was used with explicit outputs:

```
$ python3 tools/evidence_dimensions.py --historical-audit \
    --bound-observations research/axis-a/observations \
    --out /tmp/xcii473-dim.csv --evidence-keys-out /tmp/xcii473-keys.csv
rows 256
policy_differences 212 rows 1 negative-preservation
currently_admissible: yes=256 no=0 unknown=0
evidence_key: available=1 unavailable=255
proof_key: available=1 unavailable=255
construction_key: available=1 unavailable=255
observation_key: available=1 unavailable=255
bound_observations: used=1 unavailable=222 current_artifact_superseded=0
bindings: statement=256/256 executable=256/256 certificate=211/256 semantics=256/256 dependencies=256/256 target_manifest=256/256 kernel=1/256 engine=1/256 configuration=1/256 ledger=256/256 observation=256/256 transcript=1/256 verdict=256/256
```

Exit status 0. The record is discovered and recomputed (`load_bound_observations`
puts it in `by_task`; it does not appear in the unavailable list). For this task
the folded row is:

```
currently_admissible = yes
evidence_key = unknown
evidence_key_reason = unavailable-components:certificate=certificate-no-recorded-emission-row,kernel=not-recorded-at-adjudication
keys certificate = unknown
keys kernel = unknown
keys engine = unknown
keys configuration = unknown
keys transcript_sha256 = unknown
keys observation_sha256 = 25890cb5bb4788c4d3969c670584a11d8a6892f428f13647490848ec219a5dd6
keys verdict = fa46041c294e9ef7b60a0d5cd607b7138378d9daf76407b10ea08d5a8188b03c
keys proof_key = unknown
```

The `observation_sha256` and `verdict` in the folded row are the **historical**
replay row's values (`25890cb5…`, `fa46041c…`), not this record's
(`9da93513…`, `7200b5d3…`). The shared-component gate compares the six
components and refuses the record's certificate (`ac6c4c0e…`) against the
historical row's unavailable certificate (`certificate-no-recorded-emission-row`),
so the record's engine/kernel/configuration/observation/transcript components are
**not** folded in. `bound_observations: used=1` is a different pre-existing
record (`x86.bignum_triple_p521…`), not this one.

The only cell that changes is `currently_admissible` (`no -> yes`), because the
record is strictly admitted and binds the construction record
(`construction_record_bound`). It is written as a recorded policy difference
with the record as re-checkable evidence:

```
{"authoritative_reason":"no strict bound observation record exists yet (T11.66.2); admission needs a recomputed K_observation, and the absence of a record is not a revocation","committed":"no","dimension":"currently_admissible","evidence":{"kind":"observation-record","path":"research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json","sha256":"8738959da49a80d58c1fca08b12fd6f288e466d329f670e86a997763cf0b2284"},"generated_reason":"","note":"…","policy":"reviewer-conjunction-v1","regenerated":"yes","regression":true}
```

### 6.3 Dimension preservation check

```
$ python3 tools/evidence_dimensions.py --check-dimensions /tmp/xcii473-dim.csv
policy-difference arm.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible yes->unknown policy=emission-census-v1 regression=False
policy-difference x86.bignum_madd.BIGNUM_MADD_CORRECT currently_admissible no->yes policy=reviewer-conjunction-v1 regression=True
rows 256
dimensions_checked 2304
policy_differences_recorded 212
allowed_transitions 0
policy_regressions 0
```

Exit status 0. The `no -> yes` promotion on `currently_admissible` is accepted
only because it is recorded with a policy id and an observation record that
re-checks; the tool classifies the row itself as `regression=true` but reports no
unrecorded regression.

## 7. The audited-answer identity split

Both identities are real and name different objects:

| source | answer sha256 |
|---|---|
| `research/receipts/xcii329-accepted-identity-audit.json` | `1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278` |
| `research/receipts/xcii25-dependency-closed-replay.json` | `1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278` |
| sealed capture (`answer.fed`) | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` |

The record records the split in `audit_identity_split` and binds the sealed
capture's certificate. The audit was **not** overwritten and no audit row was
typed by hand.

To make the fold ingest the record's certificate/engine/kernel/observation layer,
a new **current-identity audit entry** that binds `ac6c4c0e…` to the current
artifact and emitter is required. That entry must be generated by the shipped
audit tool `tools/current_evidence.py` (the tool named in the production
refusal, and the writer of
`research/receipts/xcii329-accepted-identity-audit.json`), not written here. The
same repair must also refresh the stale engine binding that currently blocks
production generation.

## 8. Honest boundary

- The record strictly admits **as a historical capture binding**. It does not
  claim a new proof, a new capture, or a current-artifact reproduction.
- The production fold cannot use its certificate layer until a legitimate
  current-identity audit exists; the `K_proof` component `certificate` remains
  unavailable for the historical row.
- `K_construction` binds the engine as recorded at forensic build time. Only the
  adjudicator is pinned by the sealed manifest; the OCaml tools, `sealed.exe`
  caveat, `cap.sh` and the driver are provenance recorded as available, and a
  drift shows as `engine_live_bytes=no`, not a refusal.
- The construction record's `evidence` list still has an `observation-refusal`
  entry whose role text says “so no bound observation exists”. That text is now
  stale, but the construction record must not be hand-edited here; the
  orchestrator should regenerate or annotate it with the shipped tool.
- `research/evidence/x86.bignum_madd/MANIFEST.json` still records
  `verdict.admitted: false`; the bundle is unchanged.
- No kernel/HOL run and no new capture were performed.

## 9. What changed and what did not

Added (all in the working tree, not committed):

- `research/evidence/x86.bignum_madd/historical/adjudicate-54a47815`
  (`54a47815…`).
- `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/`:
  `bound-observation.json` and byte-identical `observation.json`
  (`8738959d…`), `capture.log.gz` (`f364c04b…`), `statement.txt`
  (`2d220a28…`), `answer.fed` (`ac6c4c0e…`), and `run/`.
- `tools/bound_observation_from_capture.py`.
- `research/receipts/xcii473-strict-admission-from-capture.md` (this file).

Unchanged:

- `research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json`
  (`f1f88366…`, reason `no-audited-answer-identity`) is preserved beside the
  record.
- `research/axis-a/evidence-dimensions.csv` and `evidence-keys.csv` were not
  written: the production fold refused before writing, and the historical fold
  wrote `/tmp`.
- The construction record and the evidence bundle were not edited.

## 10. Commands run for verification

```
$ python3 tools/evidence_dimensions.py --check-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
construction_record x86.bignum_madd.BIGNUM_MADD_CORRECT
  …
admitted 1
```

## 11. Artifact path, lint and tree state

The record's artifact is the tracked evidence-bundle copy, so the record is
readable on a clean checkout:

```
$ python3 -c "...; print(r['artifact']['path']); print(r['artifact']['sha256']); print(r['artifact'].get('source'))"
research/evidence/x86.bignum_madd/object.o
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/x86/generic/bignum_madd.o
$ git ls-files research/evidence/x86.bignum_madd/object.o
research/evidence/x86.bignum_madd/object.o
```

No ignored `object.o` was left in the observation directory.

```
$ python3 tools/receipt_lint.py
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 0 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

```
$ git status --short
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/answer.fed
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/bound-observation.json
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/capture.log.gz
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/observation.json
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/run/
?? research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/statement.txt
?? research/evidence/x86.bignum_madd/historical/
?? research/receipts/xcii473-strict-admission-from-capture.md
?? tools/bound_observation_from_capture.py
```

The shipped CSV tables, the construction record and the evidence bundle do not
appear because they were not modified.

## Addendum — portable archival of the 136 MB adjudicator

The historical adjudicator is **136,705,944 bytes**, above GitHub's 100 MB file
limit. The first push was rejected. The repository therefore stores
`adjudicate-54a47815.xz` (14,837,688 bytes) and a restore script:

```sh
$ xz -dc research/evidence/x86.bignum_madd/historical/adjudicate-54a47815.xz | sha256sum
54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a  -

$ tools/restore_historical_adjudicator.sh
restored /mnt/1tb_kingston/Tekmerion/research/evidence/x86.bignum_madd/historical/adjudicate-54a47815
sha256 54a47815b3c3d18d6663b56eee81b25faf71792f43df613a97791818dd7fa58a
```

The uncompressed binary is git-ignored; the `.xz` archive is tracked. A clean
checkout must run the restore script before `--admit-observation`, which then
returns `admitted 1` as recorded above. The archive is an encoding, not a
substitute: the restored bytes must hash to `54a47815…` or the script refuses.
