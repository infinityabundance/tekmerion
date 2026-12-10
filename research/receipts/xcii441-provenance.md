# XCII.441 — the two statement hashes, the tracked evidence bundle, and "checked"

## 1. Status

Three corrections and one preservation, all recorded rather than rewritten:

- **T11.77.3** The git-ignored evidence is now tracked under
  `research/evidence/x86.bignum_madd/`: the emitter-only answer, the verdict
  file, the sealed transcript (`xz -9`), the object, the statement file, a
  `MANIFEST.json`, and a `README.md`.  Every byte is a copy of the file named in
  the manifest, and the manifest re-hashes every file.
- **T11.77.4** The two statement hashes are named below as different objects.
  `00dd0e49…` is the theorem/conclusion **term** digest the adjudicator checks;
  `2d220a28…` is the **sha256 of the statement file** `query.txt`.
- **T11.77.6 / T11.77.7** XCII.438 §10 is an appended erratum: its
  "Nothing committed or pushed" is stale (the work landed as `51e7c0d`,
  `a34713e`, `6545dda`, `7a43183`), and its word "admitted" is wrong — the
  status is **checked**.
- The construction record now carries an `evidence_bundle` block, written by
  `tools/evidence_dimensions.py --attach-evidence`.  The generator re-hashes
  every file, re-sizes it, and checks the manifest's four anchors against the
  record.  A mismatch refuses by name.

The status is **checked**, with zero residuals, `hyp=0`, `frees=0` and mask
`[1,2,3]`.  It is **not admitted**: the observation path was refused and strict
admission has not run.  `independently_constructed` stays `false`.

## 2. Environment

- Repo `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- No network.  No HOL invocation: this receipt re-checks bytes that already
  exist; it does not re-run the proof.
- Canonical state at write time (the output of `tools/receipt_state.sh`):

```
base=4b6c3388bfe1c883776537984b902416724296bb branch=staging remote=4b6c3388bfe1c883776537984b902416724296bb worktree=dirty
```

- Disk `/mnt/1tb_kingston` free at write time: 140 GB.  Below the 3 GB floor is
  a stop; this run is far above it.
- Inputs reused, not rebuilt: `.bench/xcii438/x86.emitter.answer`,
  `.bench/xcii439/verdict.txt`, `.bench/xcii440/sealed.run.log`,
  `.bench/s2n-bignum/x86/generic/bignum_madd.o`,
  `.bench/xcii339/x86madd/query.txt`.

## 3. The two hashes — different objects, both recorded

`00dd0e49…` is the **term/conclusion digest** — the sha256 of the canonical
`string_of_term` of the goal — that the adjudicator checks against the frozen
expected statement. It is the `conclusion_sha256` in the `CheckedVerdict`, and
it equals the `expected_statement_sha256` in
`research/axis-a/expected-statements.csv` for this task.

`2d220a28…` is the **sha256 of the statement file** `query.txt` — the raw bytes
on disk, not a term. It is the `statement.frozen_sha256` in the construction
record.

One hashes a term; the other hashes a file. They are different objects, both
are recorded, and neither may be substituted for the other. The full digests
are:

- term/conclusion: `00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f`
- statement file: `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`

The record fields are the check, not this prose:

```
record.statement.expected_conclusion_sha256 = 00dd0e49…   (the term digest)
record.statement.frozen_sha256              = 2d220a28…   (the file digest)
record.certificate.conclusion_sha256        = 00dd0e49…   (the sealed verdict's term)
```

## 4. Byte-for-byte confirmation

The conclusion digest equals the frozen expected statement digest **and** the
original hand-guided verdict's conclusion digest.  The check reads the record,
the bundled verdict, the frozen expected-statement table and the XCII.403
receipt, and asserts equality:

```
$ python3 - <<'PY'
import csv, json, re
record = json.load(open("research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json"))
conclusion = record["statement"]["expected_conclusion_sha256"]
statement_file = record["statement"]["frozen_sha256"]
verdict_text = open("research/evidence/x86.bignum_madd/verdict.txt").read()
verdict_conclusion = re.search(r"conclusion_sha256=([0-9a-f]{64})", verdict_text).group(1)
verdict_object = re.search(r"object_sha256=([0-9a-f]{64})", verdict_text).group(1)
verdict_answer = re.search(r"answer_sha256=([0-9a-f]{64})", verdict_text).group(1)
hand_text = open("research/receipts/xcii403-madd-closure.md").read()
hand_conclusions = sorted(set(re.findall(r"conclusion_sha256=([0-9a-f]{64})", hand_text)))
with open("research/axis-a/expected-statements.csv", newline="") as handle:
    rows = [r for r in csv.DictReader(handle) if r["task"] == record["task"]]
expected_row = rows[0]["expected_statement_sha256"]
print("record.expected_conclusion_sha256 =", conclusion)
print("verdict.conclusion_sha256         =", verdict_conclusion)
print("xcii403 conclusion digests        =", hand_conclusions)
print("expected-statements.csv row       =", expected_row)
print("record.statement.frozen_sha256    =", statement_file)
print("verdict.object_sha256             =", verdict_object)
print("verdict.answer_sha256             =", verdict_answer)
assert verdict_conclusion == conclusion == expected_row == hand_conclusions[0]
assert len(hand_conclusions) == 1
print("BYTE-FOR-BYTE: verdict conclusion == record expected == frozen expected statement == XCII.403 hand-guided verdict")
assert record["certificate"]["conclusion_sha256"] == conclusion
assert record["certificate"]["answer_sha256"] == verdict_answer
assert record["object"]["sha256"] == verdict_object
print("record certificate/object agree with the verdict line")
PY
record.expected_conclusion_sha256 = 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
verdict.conclusion_sha256         = 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
xcii403 conclusion digests        = ['00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f']
expected-statements.csv row       = 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
record.statement.frozen_sha256    = 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
verdict.object_sha256             = 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
verdict.answer_sha256             = ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
BYTE-FOR-BYTE: verdict conclusion == record expected == frozen expected statement == XCII.403 hand-guided verdict
record certificate/object agree with the verdict line
```

The XCII.403 receipt is the original hand-guided capture; its `CheckedVerdict`
(both the `===VERDICT===` line and the `CheckedVerdict` line) carries exactly
one `conclusion_sha256` for this task, and it is `00dd0e49…`.  The frozen
expected statement in `research/axis-a/expected-statements.csv` (task row
`x86.bignum_madd.BIGNUM_MADD_CORRECT`) is the same digest.  The statement-file
digest `2d220a28…` in the same row is a different value because it hashes
`query.txt`, not a term.

## 5. The tracked bundle

Directory: `research/evidence/x86.bignum_madd/`.  Manifest sha256
`c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3`.

| file | sha256 | bytes |
|---|---|---|
| `answer.answer` | `ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927` | 169177 |
| `verdict.txt` | `5aa2932bc9883bf6f621dd1dc28ef3a47265bac8886098adb30600c7cc13bd44` | 356 |
| `sealed.transcript.xz` | `84a625824a0ddefe234f492fd5304b9ad6174fe206c4ba05e1463e5d8b536d00` | 30672 |
| `object.o` | `2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80` | 1456 |
| `statement.query.txt` | `2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18` | 970 |
| `README.md` | `12b2e3bce53422b34f929f632dd276998a7963a3293bfe7433514c23e19a2da4` | 5462 |

`sealed.transcript.xz` is `xz -9` (XZ Utils 5.8.5) of
`.bench/xcii440/sealed.run.log`.  It is 30672 bytes, below the 2 MiB ceiling,
so **no truncation note is needed**; the decompressed stream is 792705 bytes
(22183 lines) and re-hashes to
`29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9`, equal to
the source log:

```
$ xz -dc research/evidence/x86.bignum_madd/sealed.transcript.xz | sha256sum
29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9  -
$ xz -dc research/evidence/x86.bignum_madd/sealed.transcript.xz | wc -l
22183
$ sha256sum .bench/xcii440/sealed.run.log
29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9  .bench/xcii440/sealed.run.log
```

The bundle README repeats the two-hash explanation and gives a portable
manifest re-check (it reads the digests from `MANIFEST.json`; none are typed).

## 6. The record attachment

The block was written by the generator, not by hand:

```
$ python3 tools/evidence_dimensions.py --recompute-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json \
    --verdict .bench/xcii439/verdict.txt \
    --answer .bench/xcii438/x86.emitter.answer \
    --classification research/receipts/xcii438-emitter-closing.md \
    --attach-evidence research/evidence/x86.bignum_madd research/evidence/x86.bignum_madd/MANIFEST.json
recompute: wrote research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  task x86.bignum_madd.BIGNUM_MADD_CORRECT
  emitter_reproduces true
  hand_choices_count 0 of 18 items (derived=13, no_longer_needed=5, still_hand_supplied=0)
  verdict_answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
  wrote research/axis-a/construction-records/hand-choices.csv
  wrote research/axis-a/evidence-dimensions.csv (x86.bignum_madd.BIGNUM_MADD_CORRECT currently_reproducible no->no)
$ echo $?
0
```

The block records the bundle's relative root and manifest, the manifest sha256,
the UTC timestamp, a sorted `files` array (`name`, `sha256`, `bytes`) and the
four anchors:

```
"evidence_bundle": {
  "schema": "tekmerion.evidence-bundle/1",
  "root": "research/evidence/x86.bignum_madd",
  "manifest": "MANIFEST.json",
  "manifest_sha256": "c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3",
  "created_utc": "2026-12-10T16:46:31Z",
  "files": [ … 6 entries … ],
  "digests": {
    "object_sha256": "2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80",
    "statement_file_sha256": "2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18",
    "conclusion_sha256": "00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f",
    "answer_sha256": "ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927"
  }
}
```

The record's own digest after the attachment is
`095ea2cf43007393c7ffc429d27877458ccdab7d678245da1cb673b60cf95711`.  The
generated `hand-choices.csv` row was refreshed to the same digest;
`evidence-dimensions.csv` was byte-identical (only `record_sha256` in
`hand-choices.csv` moved, because the record changed).  The record's `evidence`
entry for XCII.438 was also refreshed to the post-erratum receipt digest, which
is required for the record to keep validating after an append-only correction.
A later recompute keeps XCII.439's historical `recomputation.previous` block
rather than chaining the current state into it.

`--check-construction-record` re-hashes the manifest and every bundled file:

```
$ python3 tools/evidence_dimensions.py --check-construction-record \
    research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
construction_record x86.bignum_madd.BIGNUM_MADD_CORRECT
  path research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
  sha256 095ea2cf43007393c7ffc429d27877458ccdab7d678245da1cb673b60cf95711
  method hand-guided
  object_sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
  statement_frozen_sha256 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18
  expected_conclusion_sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  answer_sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927
  conclusion_sha256 00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f
  answer_binding differs=true binds=sealed_verdict_answer_sha256
  emitter_reproduces yes
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
  independently_constructed no construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:method=hand-guided:not-independently-constructed
  currently_reproducible no construction-record:research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json:emitter_reproduces=true:emitted=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:audited=1e78c583a82e5ee2e746dd240c34dcad8da16a20ae59f3d4a8b974ddcf141278:exact-audited-answer-not-re-emitted
  hand_choices_count 0
  hand_choices_items 18 derived=13 no_longer_needed=5 still_hand_supplied=0
  hand_premises 12
  hand_terminal_stitch_facts 6
admitted 1
$ echo $?
0
```

(The final `admitted 1` is the tool's historical line for "the record passed its
checks and the dimension cells were derived"; it is not strict admission.)

## 7. Status: checked, not admitted

The sealed transcript's own lines, reproduced in the bundle:

```
===RESIDUAL===
===CLOSED===
===VERDICT=== status=checked theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80
===END===
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

The word `checked` is the status; `hyp=0`, zero residuals and mask `[1,2,3]`
are the recorded facts.  The observation path was refused:

```
$ cat research/axis-a/observations/x86__bignum_madd__BIGNUM_MADD_CORRECT/refusal.json
{
 "observation": null,
 "reason": "no-audited-answer-identity",
 "status": "refused",
 "task": "x86.bignum_madd.BIGNUM_MADD_CORRECT"
}
```

Strict admission has **not** run, so this receipt does not claim it, and
`independently_constructed` stays `false`.  The sealed tool's own
`sealed: ADMITTED:` banner is the capture tool's wording for "the kernel and
adjudicator exited 0"; it is not an admission record and is not used as one.

## 8. The tool change

`tools/evidence_dimensions.py` gains

```
--recompute-construction-record PATH --verdict FILE --answer FILE
                                      [--classification FILE]
                                      [--attach-evidence DIR MANIFEST]
                                      [--evidence-dimensions-out PATH]
                                      [--hand-choices-out PATH]
```

`--attach-evidence` reads the manifest, requires the bundle root to contain it,
validates the shared `files`/`digests` shape, and refuses by name on:

- `evidence-bundle-manifest-sha256-mismatch`
- `evidence-bundle-file-sha256-mismatch:<name>`
- `evidence-bundle-file-bytes-mismatch:<name>`
- `evidence-bundle-digest-disagrees-with-record:<anchor>`
- `evidence-bundle-block-disagrees-with-manifest`
- `evidence-bundle-manifest-task-mismatch`

`--check-construction-record` applies the same checks to a committed record.
A recompute without `--attach-evidence` drops any existing block (reported as
`dropped stale evidence_bundle`) so a changed answer cannot leave an old bundle
behind, and an existing XCII.438 evidence entry has its digest refreshed from
the receipt bytes so an appended erratum keeps the record valid.

The regression test is
`tests/evidence_lifecycle.rs::the_evidence_bundle_is_attached_and_a_tampered_file_is_refused`:
it attaches a synthetic three-file bundle, then tampers with one file and
requires `evidence-bundle-file-sha256-mismatch:answer.answer` with the record
left byte-identical.

## 9. Validation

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
$ echo $?
0
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --lib
test result: ok. 867 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.29s
cap.sh: group=2036121 rc=0 sampled_group_peak_rss_kb=143240 max_process_vmhwm_kb=140408
```

```
$ tools/cap.sh --timeout 1200 8G -- cargo test --offline --test evidence_lifecycle
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.59s
cap.sh: group=2037062 rc=0 sampled_group_peak_rss_kb=326100 max_process_vmhwm_kb=57796
```

## 10. What is not claimed

- Not admitted.  No observation record was produced; the observation path
  refused with `no-audited-answer-identity`, and strict admission has not run.
- Not independently constructed.  `independently_constructed` is `false` in the
  record, top level and in `claims`; the emitter's closing and inlined lemma
  library are hand-authored texts (T11.76.1).
- Not a re-run of the proof.  This receipt preserves and re-hashes the bytes of
  the earlier sealed run; it did not invoke HOL.
- The bundle is linked to the record by digest, not by faith: a clean checkout
  can re-hash every file against `MANIFEST.json` and run
  `--check-construction-record` to re-check the anchors.
