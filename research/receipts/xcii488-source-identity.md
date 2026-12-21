# XCII.488 — emitter source identity: separate "what code produced the bytes" from today's debug binary (T11.89.17)

**Branch:** `staging` (HEAD `76bdf1f`, no branch created).
**Scope:** `tools/evidence_dimensions.py`, `tools/emission_census.py`,
`research/axis-a/current-emission.csv` (through the census tool only), the new
test `tests/test_evidence_source_identity.py`, and this receipt.
**No build, no HOL, no sealed target read.** Emit-only work, one sequential
census regeneration. The tree is left uncommitted for the orchestrator.

## 1. The defect (XCII.487)

`currently_reproducible` was decided by the digest of the **debug emitter
binary**. Any rebuild changes that digest, so after the latest source changes
`--check-emission` reported:

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv 2>&1 | tail -8
  x86.word_ctz.WORD_CTZ_CORRECT: currently_reproducible=unknown reason=stale-emitter-digest:recorded=ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283:current=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_max.WORD_MAX_CORRECT: currently_reproducible=unknown reason=stale-emitter-digest:recorded=ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283:current=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_min.WORD_MIN_CORRECT: currently_reproducible=unknown reason=stale-emitter-digest:recorded=ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283:current=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_negmodinv.WORD_NEGMODINV_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd:audit=93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41
  x86.word_popcount.WORD_POPCOUNT_CORRECT: currently_reproducible=unknown reason=stale-emitter-digest:recorded=ab3578d840da8c54b83b01fd339447f52672c94fde9584fd22296710cf69a283:current=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
rows 256
currently_reproducible_yes 0
currently_reproducible_not_yes 256
```

Every row failed with `stale-emitter-digest`, although the emitted bytes were
unchanged. A rebuild (or a source-only change) erased historical mathematical
evidence. The reviewer requires four separate dimensions and this task fixes the
third one only: current construction reproducibility.

## 2. Design

### 2.1 Source identity

`tools/evidence_dimensions.py` gains `emitter_source_identity(root=ROOT)`. It
hashes a canonical, sorted list of `(path, sha256)` under the domain tag
`emitter-source-identity/v1\n`, for:

- `Cargo.toml`
- `Cargo.lock`
- every `src/**/*.rs` file (recursive, sorted, repo-relative POSIX paths).

This is a **source identity** — *what code was built* — not a claim that a
compiler rebuild is byte-reproducible. Two builds of the same source share it
even when the binary digests differ; a source edit changes it even when no
binary has been rebuilt.

Measured at HEAD `76bdf1f` (165 source files: 163 `.rs` + 2 manifests):

```console
$ python3 - <<'PY'
import sys; sys.path.insert(0,'tools')
import evidence_dimensions as ed
print('source identity', ed.emitter_source_identity())
print('source files', len(ed.emitter_source_files()))
PY
source identity 45dda735dafe976c0e15d930b050387fcf4f6fba599e52f3bfc2c0a7733c8e92
source files 165
```

### 2.2 Census column

`tools/emission_census.py` appends one column, `emitter_source_sha256`, at the
end. The existing nine columns and their order are unchanged:

```console
$ head -1 research/axis-a/current-emission.csv
task,emission_path,emitted_sha256,audit_sha256,matches,command,compiler_revision,emitter_sha256,emitter_bytes_sha256,emitter_source_sha256
```

The generator writes the identity measured from the source tree that produced
the run. `emitter_sha256` and `emitter_bytes_sha256` stay recorded as the
binary digest; they are reported separately and are never used to invalidate a
row that carries a source identity.

### 2.3 Decision rule

In `current_emission_dimension`, after the existing `matches` / audit checks:

1. a different emission is still `no` first (`matches=no` logic is unchanged);
2. if the row has a valid `emitter_source_sha256`:
   - differs from the current source identity → `unknown` with
     `stale-emitter-source:recorded=…:current=…`;
   - equals it → `yes`, without consulting the binary digest;
3. if the row has no `emitter_source_sha256` → the historical binary-digest
   binding is kept (`stale-emitter-digest`), so old rows are not silently
   reinterpreted;
4. a malformed non-empty source digest is `unknown`
   (`emitter-source-digest-malformed`), not silently downgraded to the binary
   fallback.

`--check-emission` now prints the current source identity and each current
binary digest as separate report lines, so the two identities are never
conflated in the output.

## 3. Resource gate

`free -g` before the sweep, and the capped run's own accounting:

```console
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          62          48           0          16          63
Swap:            125          66          58

$ tools/cap.sh --timeout 1800 8G -- python3 tools/emission_census.py --tasks-file /tmp/accepted.txt --audit research/receipts/xcii478-current-identity-audit.json 2>&1 | tail -1
cap.sh: group=3632613 rc=0 sampled_group_peak_rss_kb=211032 max_process_vmhwm_kb=186336
```

The emitter processes are small (peak group RSS ≈ 206 MiB); the 8 GiB cap was
never approached. Emitters were invoked sequentially by the census tool.

## 4. Commands and verbatim outputs

### 4.1 The one-time census regeneration

Accepted tasks are `research/axis-a/coverage.csv` with `status ==
official_accepted` (**256**), written to `/tmp/accepted.txt`. All 256 were
re-emitted at the current HEAD with the accepted-identity audit
`research/receipts/xcii478-current-identity-audit.json`:

```console
$ tools/cap.sh --timeout 1800 8G -- python3 tools/emission_census.py \
    --tasks-file /tmp/accepted.txt \
    --audit research/receipts/xcii478-current-identity-audit.json 2>&1 | tail -10
  x86.bignum_triple_sm2.BIGNUM_TRIPLE_SM2_CORRECT emitted=ce0646d1ffca05a551342495971a18c876d62cf2b52d24769b5fbb958f02c61c audit=ce0646d1ffca05a551342495971a18c876d62cf2b52d24769b5fbb958f02c61c matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.bignum_triple_sm2_alt.BIGNUM_TRIPLE_SM2_ALT_CORRECT emitted=5ceb42c628ce69c36798091d079b75b428f84a5e1e8e5f1675160d4a1ac40510 audit=5ceb42c628ce69c36798091d079b75b428f84a5e1e8e5f1675160d4a1ac40510 matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_bytereverse.WORD_BYTEREVERSE_CORRECT emitted=1777f0af250f7e12aa97ebd8faa1c62e911395ec6e0a4987eab9c38d4a3f717b audit=1777f0af250f7e12aa97ebd8faa1c62e911395ec6e0a4987eab9c38d4a3f717b matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_clz.WORD_CLZ_CORRECT emitted=253b045511981eb0e22f1ba04b3e53b8906ce702f758d952d522a7d7051b3989 audit=253b045511981eb0e22f1ba04b3e53b8906ce702f758d952d522a7d7051b3989 matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_ctz.WORD_CTZ_CORRECT emitted=b897cc9d1e7f856f0a6c14e28c24d91da163be7589b524e08060159af5e3cbf3 audit=b897cc9d1e7f856f0a6c14e28c24d91da163be7589b524e08060159af5e3cbf3 matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_max.WORD_MAX_CORRECT emitted=1688eac6c1f9d9b9e3091345d99e59a1855b4b2ade060e0bcabc2bc5dab456f8 audit=1688eac6c1f9d9b9e3091345d99e59a1855b4b2ade060e0bcabc2bc5dab456f8 matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_min.WORD_MIN_CORRECT emitted=49ff363502f2a48582ca1985d194c41750163bea7ef5d5664116895da3c7e008 audit=49ff363502f2a48582ca1985d194c41750163bea7ef5d5664116895da3c7e008 matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_negmodinv.WORD_NEGMODINV_CORRECT emitted=8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd audit=93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41 matches=no emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
  x86.word_popcount.WORD_POPCOUNT_CORRECT emitted=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 audit=29162b36c4a55842fc7458b2f3b47cbbcb28bba59c7d9e31d3b741d191362182 matches=yes emitter=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
cap.sh: group=3632613 rc=0 sampled_group_peak_rss_kb=211032 max_process_vmhwm_kb=186336
```

The tool's summary lines (`wrote … rows=256`, `compiler_revision`,
`emitter_source_sha256`) precede the per-task lines; the source identity is
verified independently below.

### 4.2 Read-only verification of the written census

```console
$ python3 - <<'PY'
import csv,subprocess,io,sys
path='research/axis-a/current-emission.csv'
rows=list(csv.DictReader(open(path)))
print('rows',len(rows))
print('columns',list(rows[0].keys()))
print('matches', {m:sum(1 for r in rows if r['matches']==m) for m in ('yes','no')})
print('rows missing source identity', sum(1 for r in rows if not r.get('emitter_source_sha256')))
sys.path.insert(0,'tools')
import evidence_dimensions as ed
cur=ed.emitter_source_identity()
print('current source identity',cur)
print('all rows match current source', all(r['emitter_source_sha256']==cur for r in rows))
old=subprocess.check_output(['git','show','HEAD:'+path]).decode()
oldrows={r['task']:r for r in csv.DictReader(io.StringIO(old))}
changed=[t for t,r in {r['task']:r for r in rows}.items() if r['emitted_sha256']!=oldrows[t]['emitted_sha256']]
print('emitted hashes changed vs HEAD',len(changed))
chm=[t for t,r in {r['task']:r for r in rows}.items() if r['matches']!=oldrows[t]['matches']]
print('matches changed vs HEAD',len(chm))
PY
rows 256
columns ['task', 'emission_path', 'emitted_sha256', 'audit_sha256', 'matches', 'command', 'compiler_revision', 'emitter_sha256', 'emitter_bytes_sha256', 'emitter_source_sha256']
matches {'yes': 210, 'no': 46}
rows missing source identity 0
current source identity 45dda735dafe976c0e15d930b050387fcf4f6fba599e52f3bfc2c0a7733c8e92
all rows match current source True
emitted hashes changed vs HEAD 0
matches changed vs HEAD 0
```

### 4.3 `--check-emission` (the required check)

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv 2>&1 | tail -8
  x86.bignum_optneg_p521.BIGNUM_OPTNEG_P521_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=940bff5a0628bd64fc7eb30739c5f90fb9fe812f2facbfa129260f9379e77f02:audit=16e2c11f2e3cd25987e10eb4dc67a47d5a906c57f556ceeca90ebf78d95609ff
  x86.word_negmodinv.WORD_NEGMODINV_CORRECT: currently_reproducible=no reason=current-emission-sha256-mismatch:emitted=8ffa31bbfe65089a29bc38183275dbf91d5c0774ee904f0e4040ed28340827cd:audit=93ceaf49d4a033bcc43f0c6570f5f2aa2f95445bd40b56bc4d3b4079de0feb41
emitter_source_sha256 45dda735dafe976c0e15d930b050387fcf4f6fba599e52f3bfc2c0a7733c8e92
emitter_binary_sha256 arm=d66a6af1e2fa21e6447c88a390f3ce76639dd3a299e358a652b106374e708419
emitter_binary_sha256 x86=0b62bf9c48a11600a34c90ad9b3be7fe3d03fc5bc464a5d32eefcf3902783e23
rows 256
currently_reproducible_yes 210
currently_reproducible_not_yes 46
```

Exit code and classification of all 46 non-yes rows (separate read-only run, so
the `tail` above does not hide any other category):

```console
$ python3 tools/evidence_dimensions.py --check-emission research/axis-a/current-emission.csv >/tmp/t118917-check-emission.log 2>&1; echo "rc=$?"; grep -c 'current-emission-sha256-mismatch' /tmp/t118917-check-emission.log; grep -c 'stale-emitter-source' /tmp/t118917-check-emission.log; grep -c 'stale-emitter-digest' /tmp/t118917-check-emission.log
rc=1
46
0
0
```

The 46 `no` rows are the 44 disclosed `transplanted:` rows plus the two
`bignum_madd` rows (the `matches=no` set is unchanged from the previous
census). No row reports `stale-emitter-source` or `stale-emitter-digest`.

### 4.4 `--check-dimensions` (negative preservation)

```console
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv 2>&1 | tail -6
rows 256
dimensions_checked 2304
policy_differences_recorded 0
allowed_transitions 0
policy_regressions 0
```

Exit code 0. The committed `evidence-dimensions.csv` is **not** in this task's
allowed write set, so it was not regenerated or hand-edited; the check compares
that table against itself as instructed. The observation-validity and
certificate dimensions and the 221 bound observations were not touched.

### 4.5 Tests

```console
$ python3 tests/test_evidence_source_identity.py
test_a_source_digest_change_moves_the_identity (__main__.SourceIdentityTests.test_a_source_digest_change_moves_the_identity) ... ok
test_b_a_rebuild_with_unchanged_source_does_not_move_identity (__main__.SourceIdentityTests.test_b_a_rebuild_with_unchanged_source_does_not_move_identity) ... ok
test_c_matching_source_identity_and_match_is_yes (__main__.SourceIdentityTests.test_c_matching_source_identity_and_match_is_yes) ... ok
test_census_appends_source_column_last (__main__.SourceIdentityTests.test_census_appends_source_column_last) ... ok
test_d_stale_source_identity_is_unknown (__main__.SourceIdentityTests.test_d_stale_source_identity_is_unknown) ... ok
test_legacy_row_without_source_identity_keeps_binary_binding (__main__.SourceIdentityTests.test_legacy_row_without_source_identity_keeps_binary_binding) ... ok
test_source_identity_is_well_formed (__main__.SourceIdentityTests.test_source_identity_is_well_formed) ... ok

----------------------------------------------------------------------
Ran 7 tests in 0.027s

OK
```

The tests cover the four required cases: (a) a changed `src/*.rs` digest moves
the identity, (b) a rebuild with unchanged source leaves it fixed (and the
decision ignores two different live binary digests), (c) a matching source
identity with `matches=yes` is `yes`, (d) a stale source identity is `unknown`.
Two extra controls check the legacy binary fallback and the appended column
position.

## 5. Before / after

`--check-emission` on the same 256 sentinel rows:

| run | `currently_reproducible_yes` | `not_yes` | dominant reason |
| --- | ---: | ---: | --- |
| before (census had no source identity, binary rebuilt) | **0** | 256 | `stale-emitter-digest` (256) |
| after (census carries `emitter_source_sha256`) | **210** | 46 | `current-emission-sha256-mismatch` (46) |

Census contents across the regeneration:

| quantity | before | after |
| --- | ---: | ---: |
| rows | 256 | 256 |
| columns | 9 | 10 (source identity appended) |
| rows with `emitter_source_sha256` | 0 | **256** |
| `matches = yes` | 210 | 210 |
| `matches = no` | 46 | 46 |
| `emitted_sha256` changed | — | **0** |
| `emitter_source_sha256` (all rows) | — | `45dda735dafe976c0e15d930b050387fcf4f6fba599e52f3bfc2c0a7733c8e92` |
| recorded `emitter_sha256` (arm) | `3c3805760544…` | `d66a6af1e2fa…` |
| recorded `emitter_sha256` (x86) | `ab3578d840da…` | `0b62bf9c48a1…` |
| recorded `compiler_revision` | `a4650a5ac117…` | `76bdf1fc3bc1…` |

A rebuild with unchanged source changes no `emitter_source_sha256`, so the
210/46 decision is stable; only the separately reported binary digest moves.

## 6. Boundary

- This separates **"the source tree that produced the emitted bytes"** from
  **"today's debug emitter binary"**. It is deliberately **not** a compiler
  byte-reproducibility claim: the identity hashes source files, not a rebuilt
  binary.
- Historical observation validity (`historically_accepted`, `valid_proof`),
  mathematical certificate validity (`certificate` / evidence key) and current
  policy admission (`currently_admissible`) remain separate and unchanged. The
  221 bound observations and the engine descriptors were not rewritten.
- A legacy row without `emitter_source_sha256` is still judged by the old
  binary-digest rule; the fallback exists so historical rows are not silently
  reinterpreted. Only the regenerated census rows use the source rule.
- The 46 honest mismatches (44 `transplanted:` + 2 `madd`) remain `no`; the
  `matches=no` branch is evaluated before any identity check.

## 7. Files changed

- `tools/evidence_dimensions.py` — `emitter_source_identity()` + source-bound
  `current_emission_dimension` + separate binary/source report lines; docstrings
  and the `emission-census-v1` policy note updated.
- `tools/emission_census.py` — appends `emitter_source_sha256`; writes it from
  the measured source tree.
- `research/axis-a/current-emission.csv` — regenerated once by the tool; 256
  rows, emitted hashes unchanged, source identity added.
- `tests/test_evidence_source_identity.py` — new tests (a)–(d) plus two controls.
- `research/receipts/xcii488-source-identity.md` — this receipt.

No `src/`, README, CHANGELOG, TODO, frozen, observation or holdout file was
edited; the work is left uncommitted for the orchestrator.

## Repository-state correction (T11.134.5)

<!-- receipt-state-lint: corrected -->

The earlier repository-state sentence described the write-time working-tree state; the work was subsequently committed and is tracked in git.
