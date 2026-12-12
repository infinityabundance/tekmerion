# XCII.543 — structured residuals for the 25 held-out schedule failures (T11.92.6, P0)

Extraction only. No HOL run, no emitter rebuild, no sweep re-execution. The
input is the recorded seed-5332 `schedule_reordering` population in
`research/experiments/xcii533/variant-manifest.json` and the 25
`verdict.transcript` files it names.

## 0. Resource record

```
$ date -u
Sat 12 Dec 12:10:11 UTC 2026

$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          24          85           0          15         101
Swap:            125          21         104

$ df -h /mnt/1tb_kingston/Tekmerion
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T   66G  95% /mnt/1tb_kingston

$ git branch --show-current
staging

$ git rev-parse HEAD
5a996c7224f4dd578a18850c6f7fa79e5f7d83cf
```

Available memory is 101 GB, well above the 4 GB floor; disk has 66 GB free.
The extractor writes about 129 KB total.

The freeze revision recorded in `research/receipts/xcii533-heldout-seed.md` §9 is
`12db16a8a9d46ac81c4b783871befe2e67310c11`. The current worktree HEAD is
`5a996c7224f4dd578a18850c6f7fa79e5f7d83cf`; this task reads the frozen manifest
and transcripts only, so the revision difference does not affect extraction.
No source, emitter, manifest, or transcript was modified.

## 1. Inputs

| input | sha256 |
| --- | --- |
| `research/experiments/xcii533/variant-manifest.json` | `2205894fb38fe836590f899933bb4aede88f73b40fadb7738b13f70e1b50e6a7` |
| `research/experiments/xcii533/residuals.py` | `172e4277152e1503c2a424070c92eef79ae60263e90e750ef8e8ddcbd7418209` |
| `research/experiments/xcii533/test_residuals.py` | `3ae702139cec0dcb07497532af0f2587f5ca456c60894ee7dba2695a54133da0` |
| `research/experiments/xcii533/structured-residuals.json` | `7c134b5611918e1b13429281e7df74c683484f02546cfb791535d006ad30b1d1` |
| `research/experiments/xcii533/structured-residuals.md` | `fc9397b5fcf55fd94ed732278ff341b5937191eea6c90ebe9bb5e48ec8777dfe` |

The per-row `transcript_sha256` values are recorded in
`structured-residuals.json`; they are computed over the raw transcript bytes.

## 2. Transcript grammar and classification rule

The frozen `sealed.ml` prints an ordered set of named stage markers. The 25
checked schedule transcripts all share exactly one marker sequence, so it is a
deterministic reference:

```
NESTED_PASS_TRANSPORT
NESTED_PASS_STEP
MADD_EXIT_TOP_BOUND_X
MADD_EXIT_SUM_BOUND
MADD_SHIFT_NO_TOP
NESTED_PRODUCT_BRIDGE
TT_START
TT_FOUND
NCONV
TT_EXTRACT
PI_START
SPLIT:
PI_SPLIT
FEQ0:
FEQ:
PI_PRODUCT
PI_HF
PI_HSET
PI_HA
PI_DONE
```

The 25 failures all reach `NESTED_PRODUCT_BRIDGE` and then raise
`===TACTIC EXCEPTION===` before `TT_START`. `TT_START` is the first instrumented
step of the exit obligation's closing tactic (`total_tac`, applied after the
outer loop's exit simulation). The exception payloads are `dest_eq` (13) and
`hd` (12); both are functions called by that exit-close arithmetic in the frozen
`sealed.ml` (`dest_eq` at the entry decomposition, `hd` in the tensor
translation). A failure is classified `Exit` only when:

1. the first canonical marker it did not reach is in the exit-close set (here
   `TT_START`), and
2. the exception payload is an exit-close function (`dest_eq` or `hd`), and
3. at least one canonical marker was reached.

Otherwise it is recorded `Unclassified` with the raw exception line. The row
index is never consulted.

The earliest-divergent obligation is computed by pairing each failure with a
successful schedule row that has the identical answer digest and aligning the
non-CPU transcript lines. The first non-CPU-line divergence is located, and the
first canonical marker at or after it is mapped by the same rule. All 25
failures have an identical-answer successful partner.

Limitation, stated plainly: the `===RESIDUAL===` goal printed after the exception
is the whole correctness statement, not the failing subgoal. `observed_relation`
is therefore recorded as `unresolved`; no subgoal relation is recoverable from
the transcript. `expected_relation` is extracted from the exit postcondition in
the residual goal.

## 3. Class counts

Verbatim from `structured-residuals.json`:

```
by_obligation {"Exit": 25}
by_failing_tactic {"dest_eq": 13, "hd": 12}
by_obligation_and_tactic {"Exit/dest_eq": 13, "Exit/hd": 12}
```

All 25 rows are classified. No row is `Unclassified`, and no raw line was
discarded (`unclassified_without_raw_line: 0`).

The absence of a non-`Exit` class is a result, not a bucket: every failed run
reproduced the paired successful transcript through the inner-premise work and
the outer exit simulation, and diverged at the same exit-close boundary. The
extractor is fail-closed, so an earlier or ambiguous failure would have been
recorded `Unclassified` rather than forced into `Exit`.

## 4. Earliest-divergence table

Generated from `structured-residuals.json`; `line` is the 0-based index into the
non-CPU-line transcript, failure/partner.

| idx | exception | pair | answer match | first unreached | earliest divergent | line fail/ok |
| ---: | --- | ---: | :---: | --- | --- | --- |
| 0 | `dest_eq` | 1 | yes | `TT_START` | `Exit` | 22031/22031 |
| 2 | `hd` | 1 | yes | `TT_START` | `Exit` | 22039/22039 |
| 6 | `hd` | 5 | yes | `TT_START` | `Exit` | 22039/22039 |
| 9 | `dest_eq` | 8 | yes | `TT_START` | `Exit` | 22031/22031 |
| 10 | `dest_eq` | 11 | yes | `TT_START` | `Exit` | 22031/22031 |
| 21 | `hd` | 20 | yes | `TT_START` | `Exit` | 22037/22037 |
| 22 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031/22031 |
| 23 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031/22031 |
| 24 | `hd` | 13 | yes | `TT_START` | `Exit` | 22039/22039 |
| 25 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031/22031 |
| 26 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031/22031 |
| 27 | `dest_eq` | 13 | yes | `TT_START` | `Exit` | 22031/22031 |
| 28 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 29 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 30 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 31 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 32 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 33 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 37 | `dest_eq` | 36 | yes | `TT_START` | `Exit` | 22031/22031 |
| 38 | `dest_eq` | 36 | yes | `TT_START` | `Exit` | 22031/22031 |
| 39 | `dest_eq` | 40 | yes | `TT_START` | `Exit` | 22031/22031 |
| 42 | `dest_eq` | 41 | yes | `TT_START` | `Exit` | 22031/22031 |
| 43 | `dest_eq` | 41 | yes | `TT_START` | `Exit` | 22031/22031 |
| 44 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |
| 45 | `hd` | 41 | yes | `TT_START` | `Exit` | 22039/22039 |

The 13 `dest_eq` rows diverge with an inserted `s1..s13` simulation block at
line 22031; the 12 `hd` rows diverge at line 22039, where the partner emits
`TT_START`. Both are the exit-close boundary.

## 5. Reproduction

```
$ python3 research/experiments/xcii533/residuals.py --write
{"by_failing_tactic": {"dest_eq": 13, "hd": 12}, "by_obligation": {"Exit": 25}, "failures": 25}

$ python3 research/experiments/xcii533/residuals.py --check
rc=0

$ python3 research/experiments/xcii533/test_residuals.py
test_committed_artifacts_are_current (__main__.ExtractorTests.test_committed_artifacts_are_current) ... ok
test_every_failed_schedule_row_has_one_record (__main__.ExtractorTests.test_every_failed_schedule_row_has_one_record) ... ok
test_extraction_is_deterministic (__main__.ExtractorTests.test_extraction_is_deterministic) ... ok
test_pairs_match_identical_answer_digests (__main__.ExtractorTests.test_pairs_match_identical_answer_digests) ... ok
test_required_fields_and_obligation_vocabulary (__main__.ExtractorTests.test_required_fields_and_obligation_vocabulary) ... ok
test_summary_counts_are_consistent (__main__.ExtractorTests.test_summary_counts_are_consistent) ... ok
test_unknown_exception_with_full_completion_prefix_is_unclassified (__main__.ExtractorTests.test_unknown_exception_with_full_completion_prefix_is_unclassified) ... ok
test_unknown_transcript_line_is_unclassified_not_dropped (__main__.ExtractorTests.test_unknown_transcript_line_is_unclassified_not_dropped) ... ok

----------------------------------------------------------------------
Ran 8 tests in 27.436s

OK
```

The test file asserts: determinism (two builds serialize identically), one row
for each of the 25 failed indices, the obligation vocabulary, identical-answer
pairing, that the committed JSON/Markdown equal a fresh build, and that an
unknown transcript line becomes `Unclassified` while its raw line is retained.

## 6. Files written

```
$ git --no-optional-locks status --short
?? research/experiments/xcii533/residuals.py
?? research/experiments/xcii533/structured-residuals.json
?? research/experiments/xcii533/structured-residuals.md
?? research/experiments/xcii533/test_residuals.py
```

Plus this receipt. Nothing was committed or pushed; `TODO.md`, `src/**`,
`tools/**`, `Cargo.*`, the manifest, the transcripts and the proof trees were
not touched.

## 7. Boundary

These are **development inputs**, not a held-out measurement. They describe how
the recorded seed-5332 schedule proofs failed and give the next pass a
structured target. Seed 5332 is now a development seed. The next honest
measurement must come from a **fresh seed (5334)**; results from seed 5332 must
not be presented as held-out evidence.

The 25 rows remain `refused`/`tactic-failed` in the frozen manifest. This
document does not change their status, their admission class, or the seed-5332
rate. No claim is made that a fix closes them; that requires a fresh run.
