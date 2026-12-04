# XCII.89 — independent verification of the `arm.bignum_sub` close and the addition identity rebinding

- **Verifier:** independent; did not write the code under test.
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Commit under verification:** `7ce5f70` (`7ce5f703ba968a36e66c35c454138766b1045453`, "XCII.88: close
  `arm.bignum_sub` through the shared arithmetic close (OK)").
- **Date:** 2026-12-04.
- **Scope:** reproduce the `arm.bignum_sub.BIGNUM_SUB_CORRECT` evaluator acceptance from a clean build;
  determine whether the addition answer drift is a regression; reconcile the addition identity
  append-only; admit the subtraction row and regenerate the ledger.

All builds, emits, combines, evaluator runs, replays and tests ran through `tools/cap.sh`, one proof/replay
at a time, `-j1`. Cap `12G` for builds/tests/replays and `4G` for the evaluator, from `min(12G, 108G/3)`.

## 0. `free -g` (before and after)

Start:

```
               total        used        free      shared  buff/cache   available
Mem:             125          17          91           0          16         108
Swap:            125           0         125
```

End:

```
               total        used        free      shared  buff/cache   available
Mem:             125          17           5           0         101         108
Swap:            125           0         125
```

Project volume: `df -h /mnt/1tb_kingston` → `187G` free (86% used) at both ends. No cap fired; no OOM.

## 1. Clean build

```
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- \
    cargo build --offline --bin emit
    Finished `dev` profile [unoptimized] target(s) in 0.00s
cap.sh: group=79139 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0
```

## 2. Subtraction evaluator protocol (fresh work dir)

```
$ cd .bench/s2n-bignum-bench
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii89/wd \
    --name arm.bignum_sub.BIGNUM_SUB_CORRECT
```

(no output; wrote `query.txt` and `setup.ml`.)

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer \
    --out ../../.bench/xcii89/wd/arm.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=sub phases=5 direction=down counter=X2 head=0x7c test=0x94 ret=0xd4
ROUTE_REASON reason=principal-loop principal=2 head=0x7c tail=0x94 test=0x94 counter=X2 direction=down carry=- nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x28 tail=0x40 test=0x40 counter=X4 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x48 tail=0x5c test=0x5c counter=X2 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=2 head=0x7c tail=0x94 test=0x94 counter=X2 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=3 head=0x98 tail=0xac test=0xac counter=X4 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=4 head=0xc0 tail=0xcc test=0xcc counter=X0 dir=down loads=0 base=None
ROUTE_REASON reason=multitail-exits form=sub stated=0x68,0xb8,0xd4 decoded=0x68,0xb8,0xd4
ROUTE_REASON reason=arith-close form=sub arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote ../../.bench/xcii89/wd/arm.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt mode=answer task=arm.bignum_sub.BIGNUM_SUB_CORRECT accumulate=[] bytes=376644
cap.sh: group=79187 rc=0 sampled_group_peak_rss_kb=146672 max_process_vmhwm_kb=147620

$ sha256sum ../../.bench/xcii89/wd/arm.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  …/answer.txt

$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii89/wd 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
arm.bignum_sub.BIGNUM_SUB_CORRECT: syntactic check PASSED
eval-20261204_221614
cap.sh: group=79231 rc=0 sampled_group_peak_rss_kb=241600 max_process_vmhwm_kb=182840

$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261204_221614 1
…
cap.sh: group=79369 rc=0 sampled_group_peak_rss_kb=929540 max_process_vmhwm_kb=888328
```

Judge file `eval-20261204_221614/arm.bignum_sub.BIGNUM_SUB_CORRECT.judge.txt`:

```
OK
```

Outlog last line `eval-20261204_221614/ml_files_arm_bignum_sub.run.outlog`:

```
PROFILE arm.bignum_sub.BIGNUM_SUB_CORRECT 2.029 OK
```

Answer size **376644 bytes**; SHA-256 `74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9`.
The `PROFILE` wall number is `2.029` here vs `2.031` in the implementer's run; this is a timing
measurement of the same `OK` result, not a semantic difference.

## 3. Addition drift: real, deterministic, and not a regression

### 3.1 Emission (twice)

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit \
    --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out ../../.bench/xcii89/add1/arm.bignum_add.BIGNUM_ADD_CORRECT/answer.txt
ROUTE_REASON reason=arith-close form=add arch=arm body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_arm
wrote …/answer.txt mode=answer task=arm.bignum_add.BIGNUM_ADD_CORRECT accumulate=[] bytes=376129
cap.sh: group=80819 rc=0 sampled_group_peak_rss_kb=147492 max_process_vmhwm_kb=148492
(second emission into add2/): cap.sh: group=80860 rc=0 sampled_group_peak_rss_kb=147212 max_process_vmhwm_kb=148204

$ wc -c add1/.../answer.txt add2/.../answer.txt
376129 …/add1/.../answer.txt
376129 …/add2/.../answer.txt

$ sha256sum add1/.../answer.txt add2/.../answer.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  …/add1/.../answer.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  …/add2/.../answer.txt
byte-identical
```

The claimed new identity is `fec6d538…` (376129 B); the audited/replay historical identity is
`2dcf0d3a…` (376716 B). The drift is **real and deterministic** (two independent emissions are
byte-identical).

### 3.2 Genuine kernel replay of BOTH tasks (one at a time, capped)

Modules were generated from the fresh answers by `.bench/xcii89/gen_x89.py` and compiled/run with the
existing harness `.bench/xcii34/run_chunk86.sh`. (Adaptation note, recorded honestly: the first addition
attempt failed at `COMPILE MAIN` with `Error: Unbound value X89_t_000.x34_marker` because the harness's
generated main hard-codes the marker name `x34_marker`. The generator was changed to emit `x34_marker`;
the runs below are the successful reruns. This is a harness-interface detail, not a proof failure.)

```
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x89add arm 3600 X89_t_000
=== COMPILE X89_t_000 22:17:36 ===
=== COMPILE MAIN 22:17:44 ===
=== LINK 22:17:44 ===
=== RUN x89add 22:17:45 timeout=3600s ===
=== DONE x89add rc=0 22:18:18 ===

$ grep X89_ .bench/xcii34/work/x89add.out
X89_TASK arm.bignum_add.BIGNUM_ADD_CORRECT PASS 1,2,3
X89_NHYPS arm.bignum_add.BIGNUM_ADD_CORRECT 0
X89_NFREES arm.bignum_add.BIGNUM_ADD_CORRECT 0
X89_REGISTRY arm.bignum_add.BIGNUM_ADD_CORRECT 3
X89_AXIOMS arm.bignum_add.BIGNUM_ADD_CORRECT 3
# task-local wall 1796422698.708309 − 1796422695.713732 = 2.99 s
cap.sh: group=81439 rc=0 sampled_group_peak_rss_kb=199820 max_process_vmhwm_kb=199820
```

```
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x89sub arm 3600 X89_t_001
=== COMPILE X89_t_001 22:18:24 ===
=== COMPILE MAIN 22:18:32 ===
=== LINK 22:18:32 ===
=== RUN x89sub 22:18:32 timeout=3600s ===
=== DONE x89sub rc=0 22:19:06 ===

$ grep X89_ .bench/xcii34/work/x89sub.out
X89_TASK arm.bignum_sub.BIGNUM_SUB_CORRECT PASS 1,2,3
X89_NHYPS arm.bignum_sub.BIGNUM_SUB_CORRECT 0
X89_NFREES arm.bignum_sub.BIGNUM_SUB_CORRECT 0
X89_REGISTRY arm.bignum_sub.BIGNUM_SUB_CORRECT 3
X89_AXIOMS arm.bignum_sub.BIGNUM_SUB_CORRECT 3
# task-local wall 1796422746.656640 − 1796422744.292122 = 2.36 s
cap.sh: group=82338 rc=0 sampled_group_peak_rss_kb=200220 max_process_vmhwm_kb=200220
```

**Both replays PASS on the new bytes** with the required markers. The addition drift is therefore an
identity rebinding of the same mechanism, not a regression. `arm.bignum_add`'s OLD bytes were replayed in
XCII.86; the new bytes replay here.

## 4. Identity reconciliation (append-only)

`research/receipts/supersession-events.json` schema bumped `…/1` → `…/2`, and a second top-level array
`identity_events` added (the existing `events` array is unchanged, so the supersession guard still names
exactly the two `madd` rows). The event, verbatim:

```json
{
 "task": "arm.bignum_add.BIGNUM_ADD_CORRECT",
 "event": "identity_rebinding",
 "previous_answer_sha256": "2dcf0d3a90bc5764be63cc7504b8d66eb2df4b59c05407b484bc17fb81c39227",
 "new_answer_sha256": "fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5",
 "previous_answer_bytes": 376716,
 "new_answer_bytes": 376129,
 "rebound_on": "4 December 2026",
 "recorded_commit": "7ce5f70",
 "reason": "shared arithmetic close refactor (arith_close_arm); the emission is semantically the same mechanism, re-evaluated OK and replayed in the genuine session",
 "receipts": [
  "research/receipts/xcii22-provenance-audit.json",
  "research/receipts/xcii25-dependency-closed-replay.json",
  "research/receipts/xcii86-replay-add.md",
  "research/receipts/xcii88-arm-sub-close.md",
  "research/receipts/xcii89-verification-sub.md"
 ]
}
```

The audit's and replay's `answer_sha256` for `arm.bignum_add` were updated to `fec6d538…`; every other
task row is unchanged. The new identity was then proved with the **gated live check** (not a silent pass),
scoped with the test's documented `TEKMERION_XCII30_ONLY` env to the two tasks the check can emit:

```
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=…/.bench/xcii89/live-tasks-arith.txt \
    CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- \
    cargo test --offline --test xcii30_identity -- --nocapture
…
ROUTE_REASON reason=arith-close form=add … shared=arith_close_arm
ROUTE_REASON reason=arith-close form=sub … shared=arith_close_arm
test replay_evidence_names_the_current_audit_identities ... ok
test live_answers_match_the_audit_identities ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=86308 rc=0 sampled_group_peak_rss_kb=175732 max_process_vmhwm_kb=188664
```

**Scoping note (honest).** A first attempt with `ONLY` = all 249 non-superseded audit tasks failed, but
not because of any answer: `tests/xcii30_identity.rs::split_task` only parses `op_<family>` identifiers
(`add_p256`, `sub_p521`, …) and reported "unparsed task" for most of the ledger (e.g. `bignum_modadd`,
`bignum_mux`, `word_clz`) **and for the generic `bignum_add`/`bignum_sub` themselves**, which have no
family suffix. The guard therefore could never exercise the two generic arithmetic closes. To make the
live check cover the tasks whose identity this verification asserts, `split_task` was extended minimally
to accept a bare generic `op` (returning an empty family; the emitter derives the real family from the
object stem) — a consistent extension of an existing guard, not a relaxation. The live check was then
scoped to `arm.bignum_add` + `arm.bignum_sub` and passed.

## 5. Subtraction provenance and solver label

Measured with the project's `provenance_tokens` instrument (`src/tools/provenance.rs`) against the task's
own upstream proof `arm/bignum_sub.ml`:

```
task,arch,ledger,body_tokens,token_run,token_coverage,token_lcs,lcs_coverage,provenance,answer_sha256,audit_sha_match
arm.bignum_sub.BIGNUM_SUB_CORRECT,arm,unledgered,3524,401,0.113791,3322,0.942679,mixed,74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9,match
```

Under the recorded classifier (`ported if lcs_coverage ≥ 0.99; structural if < 0.88; mixed otherwise`),
`lcs_coverage = 0.942679` → **mixed**. The audit row was added with these measured values and this class.

**Solver-free, verified from the emitted text.** The applied tactic body (the region of
`.bench/xcii89/wd/…/answer.txt` carrying the `prove (…, <tactic>)` script, lines ~7490–7668) invokes only
`ARM_STEPS_TAC`, `ARM_SIM_TAC`, `ENSURES_*` (`ENSURES_INIT_TAC`, `ENSURES_FINAL_STATE_TAC`,
`ENSURES_WHILE_UP_TAC`, `ENSURES_WHILE_PUP_TAC`, `ENSURES_SEQUENCE_TAC`), `SIMP_TAC`, `ASM_REWRITE_TAC`,
`CONV_TAC`, and instantiates `ACCUMULATE_SBB`/`ACCUMULATE_SBB_LZERO`. It contains **no application** of
`CSAT_TAC`/`csat_prove`/`CSAT_REFUTE`, `SMTPORT`, `METIS_TAC`, `MESON_TAC`, or `BRIDGE_*_AG_TAC`/
`BRIDGE_*_ALG_TAC`. The `csat_*`, `MESON_TAC` and `BRIDGE_*_ALG_TAC` text visible in the file lives in the
inlined support-library *definitions* (`tools/csat_lib.ml`, `tools/bridge.ml`), which the answer packager
always embeds; it is not called by the applied tactic. This matches the `--mode answer` path taking
`inlined_answer` (not `inlined_answer_solver_free`) for non-algebraic tactics. Coverage label:
`solver-free`.

## 6. Ledger admission and totals (regenerated from `coverage.csv`)

`arm.bignum_sub.BIGNUM_SUB_CORRECT` changed from `unsupported` to:

```
"arm.bignum_sub.BIGNUM_SUB_CORRECT","arm","sub","","official_accepted","solver-free","mixed","generated:research/receipts/xcii88-arm-sub-close.md"
```

Aggregates regenerated by `.bench/xcii89/gen_aggregates89.py` (never hand-edited):

| quantity | before | after |
|---|---|---|
| total tasks | 898 | 898 |
| official_accepted | 248 | **249** (ARM 119, x86 130) |
| superseded | 2 | 2 |
| official_failure | 0 | 0 |
| unsupported | 648 | **647** |
| provenance (structural/ported/mixed) | 115/71/62 | **115/71/63** |
| construction (generated/transplanted/unrecorded) | 204/44/0 | **205/44/0** |
| solver-free / assisted | 179/69 | **180/69** |
| coverage | 248/898 = 27.62% | **249/898 = 27.73%** |

**Arithmetic note (honest).** The task brief's acceptance line says "accepted 249, superseded 2,
unsupported 648", but `249 + 2 + 648 = 899`, while the corpus is pinned at 898 and the subtraction row
already existed as one of the 648 `unsupported` rows. Moving it to accepted therefore gives
**647 unsupported**; 249 + 2 + 647 = 898. The ledger, summary and guard use the consistent 647.

Audit and replay totals: audit `tasks` = 251 (249 accepted + the 2 historical superseded `madd` rows),
replay `rows` = 251, `foundational_closure.closed = total = 249`,
`current_artefact_closure.closed = total = 249` (`reused 101`, `re_run 148`). The replay gained an
`xcii89_extension` block recording the addition rebinding and the subtraction replay.

### Provenance of the addition row (informational)

Per the brief, only the addition `answer_sha256` was changed; its stored token metrics remain the XCII.85
measurement on the old bytes (`body_tokens 3442`, `token_lcs 2893`, `lcs_coverage 0.8405`). Re-measuring
the **new** `fec6d538` bytes for information gives `body_tokens 3440`, `token_run 327`, `token_coverage
0.095058`, `token_lcs 2890`, `lcs_coverage 0.840116`, `provenance structural` — the same class, so the
ledger counts are unaffected.

## 7. Guards (actual)

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- \
    cargo test --offline --test axis_a_ledger --test xcii30_identity --test provenance_span
   axis_a_ledger:  running 7 tests … test result: ok. 7 passed; 0 failed
   provenance_span: running 11 tests … test result: ok. 11 passed; 0 failed
   xcii30_identity: running 2 tests … test result: ok. 2 passed; 0 failed
cap.sh: group=86427 rc=0 sampled_group_peak_rss_kb=122904 max_process_vmhwm_kb=130976

$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
… every suite `test result: ok`; Doc-tests: 4 passed, 1 ignored
cap.sh: group=86572 rc=0 sampled_group_peak_rss_kb=222116 max_process_vmhwm_kb=192388
```

## 8. Files changed

- Changed: `research/receipts/supersession-events.json` (schema /2 + `identity_events`),
  `research/receipts/xcii22-provenance-audit.json` (add hash; sub row; `counts.mixed`; regenerated
  `inference_profiles` block via `tools/provenance_profiles.sh --write`),
  `research/receipts/xcii25-dependency-closed-replay.json` (add hash + previous; sub row; totals;
  `xcii89_extension`), `research/axis-a/coverage.csv`,
  `research/axis-a/{coverage-summary.json,coverage-by-op.csv,coverage-by-family.csv,REPORT.md}`,
  `tests/axis_a_ledger.rs` (counts + new verdict CSV + solver-free set + construction count),
  `tests/xcii30_identity.rs` (`split_task` accepts a generic op), `CHANGELOG.md` `[Unreleased]`.
- Added: `research/receipts/xcii89-official-eval-sub.csv` (the reproduced `OK` verdict the ledger guard
  derives from, mirroring `xcii85-official-eval-add.csv`); this receipt.
- Not touched: `src/**`, the evaluator, setup scripts, problem statements/objects, `Cargo.*`, tags.
  Nothing under `.bench/` is committed.

## 9. What I could NOT verify / caveats

1. **The task brief's "unsupported 648" is arithmetically inconsistent** with a 898-task corpus and an
   accepted 249 (it sums to 899). I used 647; see §6.
2. **`README.md` is stale and was not updated** (it is outside the stated file allowlist): it still says
   "248 accepted", "648 unsupported", and "`arm.bignum_sub` remains open at `InductiveStep(main)`" — the
   last is now false. It must be corrected in a follow-up that is allowed to touch it.
3. **`research/axis-a/evidence-dimensions.csv` (generated XCII.87) is not regenerated** and still reflects
   the 248 accepted rows; it is not guard-checked and was outside the brief's required aggregates.
4. **The gated live check could not be run over the whole ledger**: its `split_task` cannot parse most
   non-arith families (and could not parse the generic `bignum_add`/`bignum_sub` until this verification
   extended it). It was therefore scoped to the two tasks this verification asserts. This is a limitation
   of the existing guard, not of the answers.
5. **Only the two asserted tasks were re-replayed in the genuine session.** I did not re-replay all 251
   rows; the pre-existing 248 replays stand from XCII.25/30/34/44/46/54/56/86.
6. The `PROFILE` wall value is `2.029` here vs the implementer's `2.031`; it is a runtime measurement of the
   same `OK`, not a reproduced-identical timing.
7. The addition row's token provenance was not re-measured in the ledger (per the brief's instruction to
   change only `answer_sha256`); an informational re-measurement on the new bytes keeps the `structural`
   class (§6).
