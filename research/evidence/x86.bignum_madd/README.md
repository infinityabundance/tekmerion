# Evidence bundle — x86 `bignum_madd` (T11.77.3, XCII.441)

This directory is the tracked copy of the evidence that closed the x86
`BIGNUM_MADD_CORRECT` candidate.  It exists because the originals under
`.bench/` are git-ignored: a clean checkout could cite the digests but could not
re-check the bytes.  Every file here is a byte-for-byte copy of the file named
in `MANIFEST.json` (`source` field), except `sealed.transcript.xz`, which is the
`xz -9` compression of its source.

## Files

| file | source (when available) | contents |
|---|---|---|
| `answer.answer` | `.bench/xcii438/x86.emitter.answer` | The exact emitter-only answer, 169177 bytes.  `emit_x86 --task x86.bignum_madd.BIGNUM_MADD_CORRECT --mode answer` produced these bytes with no spliced text.  `sha256 ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927`; identical to `.bench/xcii438/x86.emitter.recheck.answer`. |
| `verdict.txt` | `.bench/xcii439/verdict.txt` | The `CheckedVerdict` re-emitted by the committed adjudicator from the sealed transcript (no HOL run).  356 bytes; `sha256 5aa2932bc9883bf6f621dd1dc28ef3a47265bac8886098adb30600c7cc13bd44`. |
| `sealed.transcript.xz` | `.bench/xcii440/sealed.run.log` | `xz -9` of the sealed capture transcript (792705 raw bytes, 22183 lines).  The decompressed bytes have `sha256 29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9`.  No truncation was needed: the compressed file is 30672 bytes, well under the 2 MiB limit. |
| `object.o` | `.bench/s2n-bignum/x86/generic/bignum_madd.o` | Copy of the machine-code object, 1456 bytes; `sha256 2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80`. |
| `statement.query.txt` | `.bench/xcii339/x86madd/query.txt` | Copy of the frozen statement file, 970 bytes; `sha256 2d220a2899fe0f81c47215bcb2f5110e3de270370dee45fcaafa54c7fb4fbe18`. |
| `MANIFEST.json` | — | `sha256` and byte size for every other file, the UTC timestamp of this bundle, and the four anchor digests (object, statement file, conclusion/term, answer).  A manifest cannot hash itself, so `MANIFEST.json` is the one file it does not list. |
| `README.md` | — | This file. |

The verdict line recorded in `verdict.txt` (and in the sealed transcript) is:

```
CheckedVerdict theorem=BIGNUM_MADD_CORRECT conclusion_sha256=00dd0e4946766c22009fdb811c56ebef0327697c986dd2c0ba85e03184a0670f answer_sha256=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 object_sha256=2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_madd.BIGNUM_MADD_CORRECT
```

The sealed run printed an empty `===RESIDUAL===`, `===CLOSED===` and
`status=checked`; it did **not** run strict admission.  The status is
`checked`, not `admitted`.

## The two statement hashes — different objects, both recorded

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

## How to re-check

From the repository root:

```sh
# 1. Every file re-hashes to the manifest (no hand-typed numbers).
python3 - <<'PY'
import hashlib, json, pathlib
root = pathlib.Path("research/evidence/x86.bignum_madd")
manifest = json.loads((root / "MANIFEST.json").read_text())
for item in manifest["files"]:
    data = (root / item["name"]).read_bytes()
    assert len(data) == item["bytes"], (item["name"], len(data))
    assert hashlib.sha256(data).hexdigest() == item["sha256"], item["name"]
print("manifest ok:", len(manifest["files"]), "files")
PY

# 2. The transcript restores the sealed run log.
xz -t research/evidence/x86.bignum_madd/sealed.transcript.xz
xz -dc research/evidence/x86.bignum_madd/sealed.transcript.xz | sha256sum
# expect: 29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9

# 3. The record validates its bundle: manifest anchor digests, task, and the
#    object/statement/conclusion/answer anchors are checked against the record.
python3 tools/evidence_dimensions.py --check-construction-record \
  research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
```

When the original `.bench/` tree is present, the copies can also be compared
directly:

```sh
cmp research/evidence/x86.bignum_madd/answer.answer .bench/xcii438/x86.emitter.answer
cmp research/evidence/x86.bignum_madd/verdict.txt .bench/xcii439/verdict.txt
cmp research/evidence/x86.bignum_madd/object.o .bench/s2n-bignum/x86/generic/bignum_madd.o
cmp research/evidence/x86.bignum_madd/statement.query.txt .bench/xcii339/x86madd/query.txt
```

A digest or size that disagrees with `MANIFEST.json` is refused by name by the
generator (`evidence-bundle-file-sha256-mismatch`, `...-bytes-mismatch`,
`evidence-bundle-digest-disagrees-with-record`).
