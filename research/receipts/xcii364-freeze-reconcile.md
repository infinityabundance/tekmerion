# XCII.364 — sealed-freeze and emission-binding reconciliation

Branch: `staging`. HEAD: `415799d` (`415799dc673eb1b2655272556e38f852665f956a`).
No commit, no push. This receipt records two reconciliations and the commands that
produced every number in it.

## 1. Stale pin: the sealed freeze did not authenticate

`python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json`
reported `frozen_authenticity ... overall=no` before this work. The failing artifact was
the sealed kernel script:

| Artifact | `research/sealed/frozen.json` pin | Actual bytes at HEAD |
| --- | --- | --- |
| `tools/montredc_check.ml` | `49e7cd907ac65d2f27baf47431d649677cb866c42a9e05af0febf4c002d7df3f` (13500 bytes) | `84b957fa622745c098192a987313223e19ff7551450e411efc8c93e6bf188de9` (15154 bytes) |

The delta is exactly the development-only `MONT_OUTER_FACTOR` lemma added at commit
`99d5970` (T11.58.5/.7), plus its registration in `montredc_theorems`. No other hunk
exists between the frozen blob and the HEAD blob:

```
$ git --no-pager diff 9dc6a2c 99d5970 -- tools/montredc_check.ml
+(* D5: the constant-factor law over a weighted positional sum. ... *)
+let MONT_OUTER_FACTOR = prove
+ (`!c (w:num->num) (f:num->num) n:num. ...`);
...
+  ("MONT_OUTER_FACTOR", MONT_OUTER_FACTOR);
```

The frozen blob is reproducible from git history: the file at `9dc6a2c` hashes to the
pinned digest and the pinned size:

```
$ git --no-pager show 9dc6a2c:tools/montredc_check.ml | sha256sum
49e7cd907ac65d2f27baf47431d649677cb866c42a9e05af0febf4c002d7df3f  -
$ git --no-pager show 9dc6a2c:tools/montredc_check.ml | wc -c
13500
```

## 2. Decision: restore the frozen bytes, do not re-freeze

The fix is **not** to re-freeze the sealed engine. Re-freezing would accept a new
`montredc_check.ml` into the sealed kernel set and silently grow the trusted base
(AGENTS.md §9: "The trusted base never grows without a decision record"). The lemma is a
development convenience, not part of the sealed Montgomery fold, so the correct move is:

1. **Restore the frozen bytes** of `tools/montredc_check.ml`:

   ```
   $ git --no-pager show 9dc6a2c:tools/montredc_check.ml > tools/montredc_check.ml
   $ sha256sum tools/montredc_check.ml
   49e7cd907ac65d2f27baf47431d649677cb866c42a9e05af0febf4c002d7df3f  tools/montredc_check.ml
   $ wc -c tools/montredc_check.ml
   13500 tools/montredc_check.ml
   ```

   `tools/montredc_check.ml` now contains no `MONT_OUTER_FACTOR` and matches the pin
   exactly.

2. **Keep the theorem for development in `tools/conservation_check.ml`**, which is not
   in the sealed kernel set. That script already proves the same generic law as
   `NSUM_FACTOR` (constant factor over a weighted positional sum) and uses it at the
   `MULADD_CONSERVATION` step. Only the comment was updated to record that this is the
   lemma formerly named `MONT_OUTER_FACTOR` in the sealed script; the proof was not
   altered. `NSUM_FACTOR` remains registered in the report list and is still applied
   (`tools/conservation_check.ml:289,397`).

   `tools/conservation_check.ml` after the comment edit:
   `0dac3b423111ccbccc16f82166953682169ab7da38d663807c3d11f7b93dc8ab`.

### Verification after restore

```
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
```

All 21 sealed artifacts (engine binaries, cargo lock, HOL library, kernel scripts)
authenticate. The freeze is intact; nothing was re-frozen.

## 3. Emission binding regenerated

`currently_reproducible` fell to `0 yes` because `target/debug/emit` and
`target/debug/emit_x86` were rebuilt after `research/axis-a/current-emission.csv` was
recorded. The revision-bound cell requires the row's `emitter_sha256` to equal the digest
of the emitter built right now; a stale digest made every row `unknown`, never `yes`.

### Rebuild (capped, per AGENTS.md §7a)

```
$ free -g            # 101 GB available, well above 3 x the 8 G cap
$ tools/cap.sh --timeout 1800 8G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 9.00s
cap.sh: group=3265960 rc=0 sampled_group_peak_rss_kb=2530688 max_process_vmhwm_kb=2538700
```

### Regenerate the table with the repo generator

`.bench/xcii349/make_census.py` measures the emitter digests and HEAD; it does not
hardcode them. Verbatim output:

```
$ python3 .bench/xcii349/make_census.py
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/current-emission.csv rows=248 yes=211 no=37
compiler_revision 415799dc673eb1b2655272556e38f852665f956a
emitter_sha256 arm f22678689829453d55df7ec963df09434e7fba2e7c5c77dd1bac7d93359840fb
emitter_sha256 x86 f8b4269aec71ecf581e0e4c7fad3a42e4e42698cf001f0e2c80ca32dede84ce1
```

The 7 tasks with no row are the refusals (no current emission exists); they stay
`unknown / no-current-emission-row`. The 37 row-level `no` are sweep emissions whose
recorded identity disagrees with the accepted audit for that task; they are carried
unchanged and are not back-filled.

Fresh-emission spot check against the rebuilt binaries confirms the recorded identity
still reproduces:

```
$ target/debug/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii364-scratch/arm.txt
$ target/debug/emit_x86 --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out .bench/xcii364-scratch/x86.txt
8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14  .bench/xcii364-scratch/arm.txt
2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d  .bench/xcii364-scratch/x86.txt
```

Both equal the corresponding `emitted_sha256`/`audit_sha256` rows.

## 4. Fold output (verbatim)

```
$ python3 tools/evidence_dimensions.py
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-dimensions.csv
wrote /mnt/1tb_kingston/Tekmerion/research/axis-a/evidence-keys.csv
rows 255
current_emission_rows 248
historically_accepted: yes=255 no=0 unknown=0
valid_proof: yes=255 no=0 unknown=0
currently_reproducible: yes=211 no=37 unknown=7
dependency_closed: yes=255 no=0 unknown=0
artifact_bound: yes=255 no=0 unknown=0
independently_constructed: yes=0 no=44 unknown=211
statement_bound: yes=254 no=0 unknown=1
revoked: yes=0 no=255 unknown=0
currently_admissible: yes=254 no=0 unknown=1
evidence_key: available=0 unavailable=255
proof_key: available=0 unavailable=255
observation_key: available=0 unavailable=255
collection_key: unknown reason=unavailable-observation-key
evidence_key_admitted 0 refused 255
freeze_authenticity: yes
bindings: statement=254/255 executable=255/255 certificate=211/255 semantics=255/255 dependencies=255/255 target_manifest=255/255 engine=0/255 kernel=0/255 ledger=255/255 observation=255/255 transcript=0/255
```

`currently_reproducible yes=211/no=37/unknown=7` and `certificate=211/255` are the
expected reconciled values. Authenticity rows (separate output):

```
$ python3 tools/evidence_dimensions.py --verify-authenticity research/axis-a/evidence-keys.csv | tail -4
rows 255
authenticity_artifact: yes=255 no=0 unknown=0
authenticity_statement: yes=0 no=0 unknown=255
authenticity_certificate: yes=248 no=0 unknown=7
```

### Evidence-key honesty (no back-fill)

`engine=0/255`, `kernel=0/255`, `transcript=0/255` are **not** defects introduced here.
Historical rows were adjudicated before the adjudication-time transcript, compiler and
kernel identities were recorded (T11.58/XCII.362, T11.59.3). Adding them now would
fabricate a binding that never existed, so they remain `unavailable`, `K_proof` stays
`0 available / 255 unavailable`, and admission stays `0 admitted / 255 refused`. This is
the honest state, not a regression.

## 5. Self-tests

```
$ python3 tools/current_evidence.py --self-test | tail -1
self-test ok: 75 cases
$ python3 tools/evidence_dimensions.py --self-test | tail -1
self-test ok: 42 cases
```

## 6. Changed files (no commit)

```
$ git --no-pager diff --stat
 research/CLAIMS.md                   |   8 +-
 research/axis-a/current-emission.csv | 496 +++++++++++++++++------------------
 research/axis-a/evidence-keys.csv    | 512 ++++++++++++++++++------------------
 tools/conservation_check.ml          |   8 +-
 tools/current_evidence.py            | 444 +++++++++++++++++++++++++++++--
 tools/evidence_dimensions.py         | 782 +++++++++++++++++++++++++++++++++++++++++++++++--------
 tools/montredc_check.ml              |  27 --
 7 files changed, 1611 insertions(+), 666 deletions(-)
```

New (untracked): `research/receipts/xcii364-freeze-reconcile.md` (this file).
`research/axis-a/evidence-dimensions.csv` regenerated back to its HEAD bytes (no diff).
Scratch outputs under `.bench/xcii364-scratch/` are git-ignored and not committed.
