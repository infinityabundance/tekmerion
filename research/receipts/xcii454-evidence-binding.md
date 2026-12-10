# XCII.454 — Evidence artifact-to-anchor role binding (T11.83.5 / T11.83.6)

Status: implemented in the working tree on `staging` (HEAD `45c670e`). Not
committed, not pushed, no tags. The orchestrator commits after verification.

## 1. Confirmed defect

### 1.1 The object file was silently untracked

`research/evidence/x86.bignum_madd/object.o` was on disk and declared in
`MANIFEST.json`, but `.gitignore` line 7 (`*.o`) excluded it, so `git ls-files`
did not list it. A clean checkout therefore had no object file and the bundle
validator failed with `evidence-bundle-file-missing:object.o`. Recorded bytes:

```
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  research/evidence/x86.bignum_madd/object.o
```

### 1.2 The validator did not bind artifacts to anchors

`tools/evidence_dimensions.py` re-hashed each `files` entry and separately
compared the manifest's `digests` block to the construction record. It never
required that the file named `answer.answer` is the file whose digest equals
`digests.answer_sha256`, nor that `object.o` / `statement.query.txt` / the
decompressed transcript were bound by role. A manifest could therefore describe
arbitrary files while retaining the expected anchor values.

## 2. Files changed

| File | Change |
|---|---|
| `.gitignore` | Added `!research/evidence/**/object.o` after the global `*.o` (which is kept). Only evidence-bundle object files are re-included. |
| `research/evidence/x86.bignum_madd/object.o` | Staged with `git add -f`; bytes unchanged (`sha256 2cd7c6ce…`). |
| `tools/evidence_dimensions.py` | Added `import lzma`; required-role constants; `_bundle_relative_escape`, `_bundle_member_problems`, `_verdict_role_problems`, `_transcript_role_problems`, `_bundle_role_problems`; `check_bundle` and `--check-bundle DIR MANIFEST`; role/member checks wired into `evidence_bundle_block` and `_validate_evidence_bundle`. |
| `.github/workflows/ci.yml` | New `tests`-job step `Evidence bundle role binding (fresh checkout, offline)` that runs `--check-bundle` after checkout with Python 3. No existing job removed or weakened. |
| `tests/evidence_lifecycle.rs` | Existing attach fixture extended to the required roles; added committed-bundle tracking/validation tests and the five-control refusal test. All invoke the shipped Python tool. |

No record schema, committed construction record, manifest, verdict, answer,
proof artefact or golden anchor was edited.

## 3. New named refusals

| Reason | Meaning |
|---|---|
| `evidence-bundle-required-role-missing:<role>` | A required role (`answer.answer`, `object.o`, `statement.query.txt`, `verdict.txt`, `sealed.transcript.xz`) is absent from `files`. |
| `evidence-bundle-role-digest-mismatch:<role>:file=…:anchor=…` | The role's `files` digest is not the manifest's semantic anchor digest. |
| `evidence-bundle-verdict-anchor-mismatch:<field>:verdict=…:manifest=…` | The `CheckedVerdict` line in `verdict.txt` does not name the manifest's answer/conclusion/object anchor. |
| `evidence-bundle-verdict-unparseable:verdict.txt` | `verdict.txt` carries no `CheckedVerdict` line. |
| `evidence-bundle-verdict-disagrees-with-record:file=…:record=…` | When a record is supplied, the verdict file digest differs from the record's `recomputation.verdict_sha256`. |
| `evidence-bundle-transcript-raw-digest-absent:sealed.transcript.xz` | The manifest has no `transcript.raw_sha256` to bind. |
| `evidence-bundle-transcript-not-xz:sealed.transcript.xz:<error>` | The transcript cannot be decompressed with `lzma`. |
| `evidence-bundle-transcript-digest-mismatch:…:manifest=…:actual=…` | The decompressed transcript digest differs from `transcript.raw_sha256`. |
| `evidence-bundle-path-escape:<name>` | A bundle member resolves (through symlinks) outside the bundle root. |

Existing refusals (`evidence-bundle-file-missing`,
`evidence-bundle-file-sha256-mismatch`, `…-bytes-mismatch`,
`evidence-bundle-digest-disagrees-with-record`,
`evidence-bundle-block-disagrees-with-manifest`) are unchanged.

## 4. Committed bundle remains valid

```
$ python3 tools/evidence_dimensions.py --check-bundle research/evidence/x86.bignum_madd research/evidence/x86.bignum_madd/MANIFEST.json
evidence_bundle research/evidence/x86.bignum_madd
  manifest MANIFEST.json sha256 c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3
  files 6
admitted 1
rc=0
```

```
$ python3 tools/evidence_dimensions.py --check-construction-record research/axis-a/construction-records/x86.bignum_madd.BIGNUM_MADD_CORRECT.construction.json
… (excerpt; the full output exits 0)
  evidence_bundle research/evidence/x86.bignum_madd/MANIFEST.json sha256=c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3 files=6
…
admitted 1
rc=0
```

## 5. Controls (a)–(e) refused with distinct named reasons

A one-off harness (written under the git-ignored `target/`, then removed)
copied the committed bundle, introduced each defect, and invoked the shipped
tool. The same defects are asserted by
`the_check_bundle_refuses_each_role_binding_defect` in
`tests/evidence_lifecycle.rs`.

```
### valid (committed bundle copy): rc=0
evidence_bundle ../../../tmp/tekmerion-bundle-controls/valid
  manifest MANIFEST.json sha256 c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3
  files 6
admitted 1

### (a) object.o missing: rc=1
evidence_bundle ../../../tmp/tekmerion-bundle-controls/a-object-missing
  manifest MANIFEST.json sha256 c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3
  files 6
refused 1
  refuse evidence-bundle-file-missing:object.o

### (b) answer.answer replaced, manifest unchanged: rc=1
evidence_bundle ../../../tmp/tekmerion-bundle-controls/b-answer-tampered
  manifest MANIFEST.json sha256 c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3
  files 6
refused 1
  refuse evidence-bundle-file-sha256-mismatch:answer.answer:manifest=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927:actual=203336aa9bbccfaa55b0799b63309c413a7ec0ab822a54002925307107d293cc
  refuse evidence-bundle-file-bytes-mismatch:answer.answer:manifest=169177:actual=23

### (c) self-consistent files entry for a different answer: rc=1
evidence_bundle ../../../tmp/tekmerion-bundle-controls/c-self-consistent-wrong-answer
  manifest MANIFEST.json sha256 6deda4e983ce598f6cd776bc779641b9b478734dca9ddb2d65a9abdb8395bdb1
  files 6
refused 1
  refuse evidence-bundle-role-digest-mismatch:answer.answer:file=2693a0381066610d82248012df2510df5e5c833022775ad7acf11293c83ae238:anchor=ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927

### (d) symlink resolving outside the bundle: rc=1
evidence_bundle ../../../tmp/tekmerion-bundle-controls/d-symlink-escape
  manifest MANIFEST.json sha256 c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3
  files 6
refused 1
  refuse evidence-bundle-path-escape:object.o

### (e) decompressed transcript differs from transcript.raw_sha256: rc=1
evidence_bundle ../../../tmp/tekmerion-bundle-controls/e-transcript-mismatch
  manifest MANIFEST.json sha256 d0c67d287d1e9d11db9d807682f0b23beee7cc3637d67e2ddffd0b34d1418037
  files 6
refused 1
  refuse evidence-bundle-transcript-digest-mismatch:sealed.transcript.xz:manifest=29962e4513bf4b78547252bcfbc540555676c8f49665321cd98a445744d809f9:actual=f1c53701ecdcb98967d95cdf7bfa377716a1ba738c423c8e8172477f9af40e6d
```

## 6. Commands run and verbatim output

### free -g (before the suites)

```
               total        used        free      shared  buff/cache   available
Mem:             125          60          17           0          45          64
Swap:            125          14         110
```

Available memory (64 GB) comfortably exceeds 3× the 8 GB cap.

### tools/cap.sh 8G -- cargo test --offline --test evidence_lifecycle

```
Compiling tekmerion v0.5.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `test` profile [optimized + debuginfo] target(s) in 3.80s
     Running tests/evidence_lifecycle.rs (target/debug/deps/evidence_lifecycle-2af1865dc55c9b61)

running 25 tests
test the_committed_bundle_tracks_its_object_file ... ok
test an_inventory_entry_without_a_source_pointer_is_refused ... ok
test a_general_template_proven_on_another_routine_does_not_add_to_the_count ... ok
test a_forged_zero_with_a_routine_specific_text_is_refused_by_name ... ok
test a_fabricated_policy_promotion_is_refused ... ok
test a_construction_record_with_bad_evidence_is_refused ... ok
test a_synthetic_no_to_yes_promotion_is_refused ... ok
test the_hand_choices_tool_counts_the_routine_specific_closing ... ok
test an_illegal_lifecycle_transition_is_refused ... ok
test a_lifecycle_event_with_a_wrong_artifact_digest_is_refused ... ok
test the_committed_evidence_bundle_passes_check_bundle ... ok
test a_promotion_without_cited_evidence_is_refused ... ok
test an_event_whose_artifact_digest_disagrees_with_its_receipt_is_refused ... ok
test the_hand_guided_construction_record_is_valid ... ok
test the_repeated_lifecycle_ends_superseded ... ok
test two_artifacts_of_the_same_task_keep_separate_state ... ok
test the_real_event_stream_leaves_bignum_madd_accepted ... ok
test a_genuine_promotion_with_a_bound_observation_passes ... ok
test the_evidence_bundle_is_attached_and_a_tampered_file_is_refused ... ok
test the_recompute_refuses_a_mismatched_verdict_and_succeeds_on_the_real_pair ... ok
test the_check_bundle_refuses_each_role_binding_defect ... ok
test regenerated_dimensions_reproduce_the_hand_guided_row ... ok
test the_256th_row_keeps_historical_and_strict_assessments ... ok
test a_strict_change_does_not_alter_the_historical_assessment ... ok
test the_schema_refuses_admitted_without_an_admission_record ... ok

test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s

cap.sh: group=2268414 rc=0 sampled_group_peak_rss_kb=5442980 max_process_vmhwm_kb=1066372
```

### tools/cap.sh 8G -- cargo test --offline --lib (result line)

```
test result: ok. 869 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.30s

cap.sh: group=2270768 rc=0 sampled_group_peak_rss_kb=1105312 max_process_vmhwm_kb=1158972
```

### python3 -m py_compile tools/evidence_dimensions.py

```
py_compile rc=0
```

### python3 tools/evidence_dimensions.py --self-test (tool's own suite)

```
self-test ok: 72 cases
```

### git status --short

```
M .github/workflows/ci.yml
 M .gitignore
A  research/evidence/x86.bignum_madd/object.o
 M tests/evidence_lifecycle.rs
 M tools/evidence_dimensions.py
?? research/receipts/xcii454-evidence-binding.md
```

### git ls-files research/evidence/x86.bignum_madd

```
research/evidence/x86.bignum_madd/MANIFEST.json
research/evidence/x86.bignum_madd/README.md
research/evidence/x86.bignum_madd/answer.answer
research/evidence/x86.bignum_madd/object.o
research/evidence/x86.bignum_madd/sealed.transcript.xz
research/evidence/x86.bignum_madd/statement.query.txt
research/evidence/x86.bignum_madd/verdict.txt
```

## 7. What was not changed

The x86 `bignum_madd` proof and sealed verdict were not rebuilt or altered. The
committed record, manifest, verdict and answer are byte-identical; only the
previously untracked `object.o` was added to the index (bytes unchanged):

```
2cd7c6ce06e319cc5a3f6150cb23ba0c430075d3aab95aa766e002862f461e80  research/evidence/x86.bignum_madd/object.o
c5b9db4c17de2ed18aab92a27effbd38d5b44b091c399a370799a8d689aa88c3  research/evidence/x86.bignum_madd/MANIFEST.json
5aa2932bc9883bf6f621dd1dc28ef3a47265bac8886098adb30600c7cc13bd44  research/evidence/x86.bignum_madd/verdict.txt
```

## 8. Acceptance mapping

- `git ls-files` lists `object.o` — §6.
- Committed bundle passes `--check-bundle` from the working tree — §4.
- Controls (a)–(e) refused with distinct named reasons — §5 and
  `the_check_bundle_refuses_each_role_binding_defect`.
- `cargo test --offline --test evidence_lifecycle` passes — §6 (25/25).
- No proof artifact, record anchor, manifest digest or golden answer changed —
  §7.
