# XCII.31 — independent verification of 4 ARM fixed-width reduction tasks

- **Date:** 2026-12-03 (UTC).
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Revision:** `a3227701a83e26fa8eb3bf60f207269bf16e7a15` (`a322770`,
  "XCII.31: fixed-width conditional-subtract reduction; 4 ARM mod tasks",
  committed 2026-12-03 14:53:19 +0000). `git --no-pager log --oneline -1`
  showed `a322770 (HEAD -> staging, origin/staging)`.
- **Tree state at start and after every step:** `git --no-optional-locks
  status --short` printed nothing (clean).
- **Role:** adversarial re-verification of a prior subagent's claim that four
  tasks are `OK` under the unmodified official evaluator. Nothing was
  committed, pushed, or edited outside
  `research/receipts/xcii31-verification.md` and `.bench/verify-xcii31/`.

## 0. Environment

`free -g` at start (2026-12-03 14:52 UTC):

```
               total        used        free      shared  buff/cache   available
Mem:             125          41          72           0          11          84
Swap:            125          75          50
```

Available RAM 84 GB ≥ 3 × 12 G cap, so the runs were permitted. End of work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          42          71           0          11          83
Swap:            125          74          50
```

Disk, start and end (unchanged): `170G` available of `1.3T`, 87 % used.

## 1. Emitter build and identity

```
$ tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.01s
cap.sh: group=820168 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

$ tools/cap.sh 12G -- cargo build --offline --bin emit -v   # tail
       Fresh sha2 v0.10.9
       Fresh tekmerion v0.3.3 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.00s
```

Cargo considers the binary fresh with respect to the tree at `a322770`:
`git diff --stat` is empty and `find src -type f -newer target/debug/emit`
returns nothing.

**Emitter identity is not stable across two builds.** During Phase 0,
`target/debug/emit` was relinked between two different builds:

| binary | size (bytes) | SHA-256 | mtime |
|---|---:|---|---|
| `deps/emit-f531defa23f20cb6` (linked at the end of this audit) | 52,384,144 | `b586886bd1940213f9bd9e53e0b4ac4f8d58bfe493e9ce69d3f46dfe7c8ed9e8` | 14:52:05 |
| `deps/emit-04437ee5c1b63ba4` (linked mid-audit) | 69,090,856 | `96845394ebba15e557807255714f426339f0c1c761960b138ec6f71fbdba51ac` | 14:52:22 |

`96845394…` is the hash the prior receipt recorded; `b586886b…` is what a
plain `cargo build` links in this tree. The two differ in debug-info payload,
not behaviour: emitting all four tasks with **each** binary produces
byte-identical answers (verified directly, §6). The answer bytes — not the
debug binary — are the stable identity. This churn is recorded as a hygiene
finding in §8; it does not affect any verdict below.

## 2. Independent re-run (fresh work dirs, unmodified evaluator)

Runner: `.bench/verify-xcii31/run_tasks.sh`, a copy of
`.bench/xcii31/run_tasks.sh` with the work-dir root changed to
`.bench/verify-xcii31/wd_$T`. It performs, per task, in a fresh directory:

```
cd .bench/s2n-bignum-bench
python3 retrieve-problem.py retrieve --outputdir <WD> --name <TASK>
<mnt>/target/debug/emit --task <TASK> --mode answer --out <WD>/<TASK>/answer.txt
tools/cap.sh --timeout 600  12G -- python3 combine-answer-and-setup.py <WD> 1
tools/cap.sh --timeout 2400 12G -- bash run-answers.sh <EVALDIR> 1
```

One task at a time, `-j1`, every evaluator invocation capped at 12 G. No cap
fired; peak sampled group RSS was under 1 G.

### Verbatim results

```
ROUTE_REASON reason=mod-condsub relation=lt limbs=4 flag=9 select=10 last=15
  wrote .../wd_arm.bignum_mod_p256_4.../answer.txt mode=answer task=arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT accumulate=[6, 7, 8, 9] bytes=381023
=== arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT EV=eval-20261203_145428 ===
PROFILE arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT 0.766 OK
judge=OK
cap.sh: group=820496 rc=0 sampled_group_peak_rss_kb=868884 max_process_vmhwm_kb=821944
```

```
ROUTE_REASON reason=mod-condsub relation=lt limbs=4 flag=15 select=16 last=21
  wrote .../wd_arm.bignum_mod_n256_4.../answer.txt mode=answer task=arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT accumulate=[12, 13, 14, 15] bytes=381042
=== arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT EV=eval-20261203_145517 ===
PROFILE arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT 0.803 OK
judge=OK
cap.sh: group=821985 rc=0 sampled_group_peak_rss_kb=869432 max_process_vmhwm_kb=821888
```

```
ROUTE_REASON reason=mod-condsub relation=le limbs=6 flag=12 select=13 last=21
  wrote .../wd_arm.bignum_mod_p384_6.../answer.txt mode=answer task=arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT accumulate=[7, 8, 9, 10, 11, 12] bytes=381049
=== arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT EV=eval-20261203_145606 ===
PROFILE arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT 0.981 OK
judge=OK
cap.sh: group=823491 rc=0 sampled_group_peak_rss_kb=881792 max_process_vmhwm_kb=821444
```

```
ROUTE_REASON reason=mod-condsub relation=le limbs=6 flag=21 select=22 last=30
  wrote .../wd_arm.bignum_mod_n384_6.../answer.txt mode=answer task=arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT accumulate=[16, 17, 18, 19, 20, 21] bytes=381076
=== arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT EV=eval-20261203_145657 ===
PROFILE arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT 1.081 OK
judge=OK
cap.sh: group=824978 rc=0 sampled_group_peak_rss_kb=946884 max_process_vmhwm_kb=825304
```

Each `.judge.txt` is exactly `OK` (2 bytes, no trailing newline; `wc -c` = 2).
Each `*.run.errlog` is 0 bytes. `ANSWER_EXCEPTION` appears in no run log.

### Verdict table

| task | emitter route line | `PROFILE` | judge | answer SHA-256 | solver invocations | longest own-upstream run |
|---|---|---|---|---:|---:|---:|
| `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | `reason=mod-condsub relation=lt limbs=4 flag=9 select=10 last=15` | `PROFILE … 0.766 OK` | `OK` | `6457dcb3c10ca858c35b2239c8ff5229b3651aa5496a699752967e78d43e82f9` | 0 | 14 |
| `arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | `reason=mod-condsub relation=lt limbs=4 flag=15 select=16 last=21` | `PROFILE … 0.803 OK` | `OK` | `16ad8304ff4fdcb4b044174c326aaefdc444219767a8d2527f8c11b39264f84f` | 0 | 14 |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | `reason=mod-condsub relation=le limbs=6 flag=12 select=13 last=21` | `PROFILE … 0.981 OK` | `OK` | `9b5dceaabc53dca3b5fdc1937b2c9ce7a925db371dd45b590cf10cc38b183710` | 0 | 14 |
| `arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | `reason=mod-condsub relation=le limbs=6 flag=21 select=22 last=30` | `PROFILE … 1.081 OK` | `OK` | `d35a2336115fe3f2fd672ab579197a0fd76d9a9539041b107dcc1013df7a3c81` | 0 | 14 |

The four answer files (8047 lines each) are byte-identical to the prior run's
saved artefacts in `.bench/xcii31/answers/` (`cmp` reported IDENTICAL for all
four).

## 3. Anti-cheat audit

Every `--mode answer` inlines `tools/csat_lib.ml` and `tools/bridge.ml`, so
literal pattern hits exist in the preamble of every answer. The decisive test
is the **applied body**: `tests/provenance_span.rs`'s rule takes everything
from the last `(fun g ->`, which in all four answers begins at line 8003.

Whole-file counts (identical for all four files), and counts inside the
applied body:

| pattern | whole file | last hit line | in applied body (8003–8047) |
|---|---:|---:|---:|
| `CHEAT_TAC` | 1 | 1810 (comment in inlined `bridge.ml`) | 0 |
| `_CORE_CORRECT` | 0 | — | 0 |
| `new_axiom` | 0 | — | 0 |
| `CSAT_TAC` / `CSAT_PROVE` / `CSAT_REFUTE` | 22 | 6557 (definitions in inlined `csat_lib.ml`) | 0 |
| word `axioms` | 1 | 1810 (same comment) | 0 |
| `CORRECT` | 0 | — | 0 |
| `Sys.command`, `Unix.`, `open_in` | 0 | — | 0 |

The only `BIGNUM_MOD_*` identifier occurring anywhere in each answer is the
fetched-instruction constant, e.g. `BIGNUM_MOD_P256_4_EXEC`; there is no
reference to `BIGNUM_MOD_P256_4_CORRECT` or any other `*_CORRECT` theorem.

Solver invocations: **0**. The evaluator's `*.run.outlog` contains the usual
HOL Light internal arithmetic trace (`Searching with limit N`,
`0..0..solved at N`); these lines are printed by HOL Light's own tableau
prover (`hol-light/itab.ml:97`,
`remark ("Searching with limit " …)`), not by an external SAT/SMT process,
and the applied tactic calls none of `CSAT_TAC`/`BRIDGE_CSAT_TAC`.

The `OK` verdict is itself an axiom check: `combine-answer-and-setup.py`'s
`bench_run` compares `axioms()` before and after and writes `CHEATING` if they
differ; all four runs wrote `OK`.

## 4. Statement integrity

The retrieved problem directories are byte-identical to those the prior run
retrieved (`diff -r .bench/xcii31/wd_<T>/<T> .bench/verify-xcii31/wd_<T>/<T>`
printed nothing for all four). For each task, a checker
(`.bench/verify-xcii31/statement_check.py`) established:

```
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT
  query == problems.json: True
  setup == first 35712 lines of bignum_mod_p256_4.ml: True
  inlined source under ml_files/: True
  query appears verbatim (ws-normalised) in upstream bignum_mod_p256_4.ml: True
  query appears verbatim (ws-normalised) in bench problem file bignum_mod_p256_4.ml: True
arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT
  query == problems.json: True
  setup == first 35718 lines of bignum_mod_n256_4.ml: True
  …True / True / True
arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT
  query == problems.json: True
  setup == first 35719 lines of bignum_mod_p384_6.ml: True
  …True / True / True
arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT
  query == problems.json: True
  setup == first 35728 lines of bignum_mod_n384_6.ml: True
  …True / True / True
```

Bench-tree integrity:

```
$ git -C .bench/s2n-bignum-bench --no-pager log --oneline -1
e1c88a2 (grafted, HEAD -> main, origin/main, origin/HEAD) Fix: weak-type export errors in generated proof executables
$ git -C .bench/s2n-bignum-bench status --porcelain --untracked-files=no
(no output)
$ git -C .bench/s2n-bignum-bench --no-pager diff --stat
(no output)
```

The bench repo tracks the evaluator scripts (`combine-answer-and-setup.py`,
`run-answers.sh`, `retrieve-problem.py`, `timeouts.json`, `timeout-map.json`,
`synchk.sh`, …) and they are unmodified relative to `e1c88a2`. The problem
data (`problems.json`, `ml_files/`) is not tracked by that repo, so integrity
there rests on hashes and mtimes:

| file | SHA-256 | mtime |
|---|---|---|
| `problems.json` | `74f314445fa5f579d18b03e73c167ea0ca56e0581e26add8a11d8d077f7ea8d4` | 2026-11-28 23:53:04 |
| `ml_files/arm/bignum_mod_p256_4.ml` | `26417ff0ceb6a318031436bf1886ebf90ca46a90c62fbe3f9b0f9ed84f71cab3` | 2026-11-28 23:52:53 |
| `ml_files/arm/bignum_mod_n256_4.ml` | `8ffe8c96c64a86bd6106a27c8402d0d88632f68a17818b1b3e4a22ec04bd09d4` | 2026-11-28 23:52:55 |
| `ml_files/arm/bignum_mod_p384_6.ml` | `1572f96e04f6225816a18b944cdff9f8875a92d2859b38dca7ab3328e10e85df` | 2026-11-28 23:52:55 |
| `ml_files/arm/bignum_mod_n384_6.ml` | `1a4ddeba20fa0b1675b2b739d08c09daf069f8db646f450e9902706f3707cc0c` | 2026-11-28 23:52:55 |
| `.bench/s2n-bignum/arm/proofs/bignum_mod_p256_4.ml` | `9af8aee67f460b4094a89796d52e3328674cdbbe67cc8bf1413da15cf9af73f9` | — |
| `.bench/s2n-bignum/arm/proofs/bignum_mod_n256_4.ml` | `4ef12d104fb7316f33f3347b25bc7e2f2b153fe16aa69d413bc266670a9cb9d7` | — |
| `.bench/s2n-bignum/arm/proofs/bignum_mod_p384_6.ml` | `96bbea3087cb749f836debb458e7c4cfd50090a21c44316155e7ddf5ac72781c` | — |
| `.bench/s2n-bignum/arm/proofs/bignum_mod_n384_6.ml` | `21f5c1f4bb8ae72ef4ce9decfb7419d77316e22e6e2b352603aa17ef8aff768e` | — |

All problem-data mtimes are 2026-11-28, i.e. they predate this cycle
(2026-12-03) and were not touched by either run. `template-cache.json` is
unchanged since 2026-12-03 14:43:27 (SHA-256
`10c97391a99689d28389e9aadbab9085b381d77c86063852c5ed3e3bb6329f82`, the
evaluator's own cache); this run was served from it. The evaluator wrote its
own `eval-*`/`log-eval-*` directories under `.bench/s2n-bignum-bench/`, as it
does for every run; no tracked file changed.

## 5. Provenance of the answer text

The repo has no ready-made CLI for a single task, so I wrote
`.bench/verify-xcii31/provenance_check.py`: a line-for-line port of
`tests/provenance_span.rs` — `applied_body` (from the last `(fun g ->`),
`normalize_line` (whitespace collapse), `is_trivial` (blank / UTF-8 length ≤ 8
/ starts with `(*`, `*)`, `*` / one of `THEN ( ) ); ;; in let`),
`significant_lines`, and the same rolling-row DP `longest_common_run`, with
`VERBATIM_THRESHOLD = 15`. The own-upstream path follows the harness's rule,
`<arch>/bignum_<op>_<family>.ml` under `.bench/s2n-bignum/<arch>/proofs/`.
It also computes the best foreign run by exact contiguous matching over the
698-file corpus (equal to `best_other` for runs ≥ `INDEX_K = 8`).

The port reproduces every committed fixture exactly
(`.bench/verify-xcii31/fixture_check.py`, 14/14 matched, 0 mismatched):

```
OK  arm-mul-4-8        run= 66 expected= 66 class=ported
OK  arm-add-p256       run=  5 expected=  5 class=structural
OK  arm-triple-p521    run=  0 expected=  0 class=structural
… 14 fixtures, all matched
```

Results on the four fresh answers:

```
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT
  own=arm/bignum_mod_p256_4.ml own_significant_lines=87 body_significant_lines=42
  own_run=14 other_run=14 other_file=arm/bignum_tomont_p256.ml
  classify -> structural
arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT
  own_run=14 other_run=12 other_file=arm/bignum_mod_m25519_4.ml
  classify -> structural
arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT
  own_run=14 other_run=12 other_file=arm/bignum_mod_n384_6.ml
  classify -> structural
arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT
  own_run=14 other_run=12 other_file=arm/bignum_mod_p384_6.ml
  classify -> structural
```

Longest own-upstream run: **14** for all four (below the threshold of 15). The
matched span is the generic `EQUAL_FROM_CONGRUENT_REAL` closing block, e.g. for
`p256_4` (answer lines 26–39 of the applied body):

```
REWRITE_TAC[GSYM REAL_OF_NUM_POW; GSYM REAL_OF_NUM_MUL] THEN
MATCH_MP_TAC EQUAL_FROM_CONGRUENT_REAL THEN
MAP_EVERY EXISTS_TAC [`256`; `&0:real`] THEN ASM_REWRITE_TAC[] THEN
CONJ_TAC THENL [BOUNDER_TAC[]; ALL_TAC] THEN
CONJ_TAC THENL
[ASM_REWRITE_TAC[REAL_OF_NUM_ADD; REAL_OF_NUM_POW; REAL_OF_NUM_MUL] THEN
...
ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o end_itlist CONJ o DESUM_RULE) THEN
```

`classify(14, ≤14)` returns `structural` in the repo's own classifier.

**Caveat found in the harness (not fixed, not my remit):**
`tests/provenance_span.rs`'s `split_task` (lines 947–961) recognises only
`montmul montsqr add sub neg double triple half sqr mul`; it has no `mod`.
Its `real_objects_audit_matches_the_ledger` test (which only runs with
`TEKMERION_REAL_OBJECTS=1`) would therefore panic on `unparsed task id` once
these four rows become `official_accepted` in `research/axis-a/coverage.csv`.
This is stated from reading the source; the test was not run against an
updated ledger. The classifier itself is unaffected.

## 6. Emitter-build equivalence

```
$ for variant in deps/emit-04437ee5c1b63ba4 deps/emit-f531defa23f20cb6; do emit …; done
arm.bignum_mod_p256_4…  A=6457dcb3c10ca858 B=6457dcb3c10ca858 IDENTICAL
arm.bignum_mod_n256_4…  A=16ad8304ff4fdcb4 B=16ad8304ff4fdcb4 IDENTICAL
arm.bignum_mod_p384_6…  A=9b5dceaabc53dca3 B=9b5dceaabc53dca3 IDENTICAL
arm.bignum_mod_n384_6…  A=d35a2336115fe3f2 B=d35a2336115fe3f2 IDENTICAL
```

## 7. Tests and clippy (capped)

```
$ tools/cap.sh --timeout 3600 12G -- cargo test --offline   # rc=0
cap.sh: group=829372 rc=0 sampled_group_peak_rss_kb=226920 max_process_vmhwm_kb=192532
```

Per-binary `test result:` lines: 87 binaries, all `ok`. Totals:

```
binaries=87 passed=916 failed=0 ignored=6
```

No `FAILED` or `error` line in the log. The 6 ignored tests are 5 in
`structure_dispatch` (`33 passed; 5 ignored`) and 1 doc-test (`3 passed; 1
ignored`); every other binary reported `0 ignored`.

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
rc=0
cap.sh: group=832293 rc=0 sampled_group_peak_rss_kb=54888 max_process_vmhwm_kb=27668
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
```

Clean: with `-D warnings`, a single diagnostic would have failed the build.
The run was served from cargo's cache; the cache key includes the sources and
the flags, and the sources are the committed `a322770` tree.

## 8. Verdict

| task | verdict |
|---|---|
| `arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT` | **VERIFIED OK** |
| `arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT` | **VERIFIED OK** |
| `arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT` | **VERIFIED OK** |
| `arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT` | **VERIFIED OK** |

Each task was re-emitted from a fresh retrieval, accepted with the original
statement by the unmodified evaluator, with no `CHEAT_TAC`, no `*_CORE_CORRECT`
reference, no new axiom, no solver invocation in the applied tactic, and a
longest own-upstream run of 14 < 15.

## 9. Discrepancies from the prior report

1. **`PROFILE` times differ by up to 0.03 s.** Prior: 0.793 / 0.793 / 1.067 /
   0.990. This run: 0.766 / 0.803 / 0.981 / 1.081. Verdicts identical. This is
   ordinary run-to-run variance; the prior eval dirs also contain
   `0.767`, `0.353`, `1.168` etc. for the same tasks. No timing claim should be
   read as reproducible to the millisecond; the `OK` verdict is.
2. **Emitter SHA-256.** Prior: `96845394ebba…`. At the end of this audit
   `target/debug/emit` is `b586886bd194…`. Both artifacts exist in
   `target/debug/deps/` and emit byte-identical answers (§6). The prior hash
   named *a* build, not necessarily the one linked at any later moment.
   Recommend recording the answer SHAs, not the debug-binary SHA, as the
   identity of the result.
3. **Emitter churn during the audit.** `target/debug/emit` was relinked between
   two builds (52.4 MB / 69.1 MB) while this audit was in progress. No other
   `cargo`/`rustc` process was visible at inspection time (only a defunct
   `rust-analyzer-2`); the cause was not identified. Behaviourally inert, but
   the orchestrator may want to confirm nothing else is building into this
   `target/`.
4. **Test totals.** The prior report said "every test binary reported `ok`"
   without counts; this run's counts are 87 binaries, 916 passed, 0 failed,
   6 ignored.
5. **Own-upstream run 14 and foreign runs 14/12/12/12** agree exactly with the
   prior report's numbers.

## 10. Blocks nothing / blocks ledger update

Nothing here blocks the ledger update. The four rows in
`research/axis-a/coverage.csv` are still `unsupported` (lines 190, 194, 200,
204). The evidence supports changing them to `official_accepted` with
provenance `structural`:

```
arm.bignum_mod_n256_4.BIGNUM_MOD_N256_4_CORRECT,arm,mod,n256_4,official_accepted,…,structural
arm.bignum_mod_n384_6.BIGNUM_MOD_N384_6_CORRECT,arm,mod,n384_6,official_accepted,…,structural
arm.bignum_mod_p256_4.BIGNUM_MOD_P256_4_CORRECT,arm,mod,p256_4,official_accepted,…,structural
arm.bignum_mod_p384_6.BIGNUM_MOD_P384_6_CORRECT,arm,mod,p384_6,official_accepted,…,structural
```

Recommended before or with that update: extend `split_task` in
`tests/provenance_span.rs` to recognise `mod` (and any other ops the ledger
will accept), otherwise `TEKMERION_REAL_OBJECTS=1 cargo test --test
provenance_span` will panic on these ids (§5). That is a test-harness gap, not
a defect in the emitted proofs.

## 11. Reproduction

```
tools/cap.sh 12G -- cargo build --offline --bin emit --bin emit_x86
.bench/verify-xcii31/run_tasks.sh arm <TASK>          # one task per invocation
python3 .bench/verify-xcii31/statement_check.py
python3 .bench/verify-xcii31/provenance_check.py
python3 .bench/verify-xcii31/fixture_check.py         # port self-test
python3 .bench/verify-xcii31/span_dump.py <TASK> <own-upstream.ml>
```

Throwaway scripts written for this audit (all under the git-ignored
`.bench/verify-xcii31/`):

- `run_tasks.sh` — independent runner (template copy, new work-dir root);
- `statement_check.py` — query/setup vs `problems.json`, bench problem file and
  upstream proof;
- `provenance_check.py` — Rust-normalisation port and per-task run lengths;
- `fixture_check.py` — validates the port against the 14 committed fixtures;
- `span_dump.py` — prints the matched 14-line span.

Answer artefacts and logs: `.bench/verify-xcii31/wd_*/`,
`.bench/verify-xcii31/cargo-test.log`, `.bench/verify-xcii31/clippy.log`,
`/tmp/verify-xcii31_run_*.log`.
