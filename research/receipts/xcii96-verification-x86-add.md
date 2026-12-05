# XCII.96 — independent verification and admission of `x86.bignum_add.BIGNUM_ADD_CORRECT`

- **Date:** 2026-12-05
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Verified commit:** `58ed4fa` "XCII.95: x86 generic addition close via plan-derived adapter
  (T9.3.1 partial; sub open)" — the verifier's base HEAD at start, working tree clean and pushed.
- **Role:** independent verifier; the verified code (`src/tools/emit.rs::arith_close_x86`) was not
  written by this agent and `src/**` was not modified.
- **Verdict: PASS.** The XCII.95 claim reproduces: judge `OK`, the answer is deterministic, the exact
  bytes replay in the genuine x86 stamp3 session, and the row is now admitted to the Axis A ledger
  at **250 / 898**.

## 1. Resources (`free -g`)

At start:

```
               total        used        free      shared  buff/cache   available
Mem:             125          25           8           0          90          99
Swap:            125           0         125
```

At end:

```
               total        used        free      shared  buff/cache   available
Mem:             125          26           7           0          90          99
Swap:            125           0         125
```

`cap = min(12 G, floor(available/3) G) = 12 G` throughout. Project volume
`/dev/nvme1n1p1` had 170 G available (87% used) at start. No OOM, no cap fired.
Every build, emit, evaluator step, replay and gate ran through `tools/cap.sh`, one at a time
(`-j1`; `CARGO_BUILD_JOBS=1` for cargo). `free -g` was re-checked before the runs.

## 2. Clean rebuild of `emit_x86`

```
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1200 12G -- cargo build --offline --bin emit_x86
Finished `dev` profile [unoptimized] target(s) in 0.03s
cap.sh: group=308112 rc=0 sampled_group_peak_rss_kb=25724 max_process_vmhwm_kb=25880
```

Cargo reported the binary up to date. To make it a genuine rebuild from the committed source the
binary and its dep artefacts were removed and rebuilt:

```
$ rm -f target/debug/emit_x86 target/debug/deps/emit_x86-*
$ CARGO_PROFILE_DEV_DEBUG=0 tools/cap.sh --timeout 1200 12G -- cargo build --offline --bin emit_x86
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
Finished `dev` profile [unoptimized] target(s) in 0.10s
cap.sh: group=308169 rc=0 sampled_group_peak_rss_kb=109848 max_process_vmhwm_kb=147172
```

## 3. Evaluator protocol (unmodified s2n-bignum-bench), fresh dir `.bench/xcii96/wd`

All commands were run from `.bench/s2n-bignum-bench`:

```
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii96/wd \
    --name x86.bignum_add.BIGNUM_ADD_CORRECT
rc=0   (wrote query.txt, setup.ml)

$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_add.BIGNUM_ADD_CORRECT --mode answer \
    --out ../../.bench/xcii96/wd/x86.bignum_add.BIGNUM_ADD_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=add phases=5 direction=down counter=RDX head=0x68 test=0x7a ret=0xb4
ROUTE_REASON reason=principal-loop principal=2 head=0x68 tail=0x7a test=0x7a counter=RDX direction=down carry=- nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x24 tail=0x36 test=0x36 counter=R8 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x3a tail=0x4c test=0x4c counter=RDX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=2 head=0x68 tail=0x7a test=0x7a counter=RDX dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=3 head=0x7c tail=0x8e test=0x8e counter=R8 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=4 head=0xa8 tail=0xb2 test=0xb2 counter=RDI dir=down loads=0 base=None
ROUTE_REASON reason=multitail-exits form=add stated=0x5c,0x9e,0xb4 decoded=0x5c,0x9e,0xb4
ROUTE_REASON reason=arith-close form=add arch=x86 body=plan-derived phases=5 principal_bound=MIN(m,n) branch=a|b shared=arith_close_x86
wrote .../answer.txt mode=answer task=x86.bignum_add.BIGNUM_ADD_CORRECT entry=0 last=29 neg=false accumulate=[] bytes=372319
cap.sh: group=308283 rc=0 sampled_group_peak_rss_kb=144636 max_process_vmhwm_kb=145592

$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii96/wd 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_add.BIGNUM_ADD_CORRECT: syntactic check PASSED
eval-20261205_001253
cap.sh: group=308373 rc=0 sampled_group_peak_rss_kb=302448 max_process_vmhwm_kb=182904

$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261205_001253 1
/mnt/.../eval-20261205_001253/ml_files_x86_bignum_add.ml: Compiling
/mnt/.../eval-20261205_001253/ml_files_x86_bignum_add.ml: Running
cap.sh: group=308523 rc=0 sampled_group_peak_rss_kb=1153204 max_process_vmhwm_kb=996160
```

Judge file `eval-20261205_001253/x86.bignum_add.BIGNUM_ADD_CORRECT.judge.txt` (verbatim, no
trailing newline — `od -c` gives exactly `O K`):

```
OK
```

`eval-20261205_001253/ml_files_x86_bignum_add.run.outlog` (last line, verbatim):

```
PROFILE x86.bignum_add.BIGNUM_ADD_CORRECT 3.722 OK
```

The `PROFILE` time differs from the implementer's `3.698` (wall-clock noise); the verdict token is
`OK` in both. No `CHEAT_TAC`, `new_axiom`, or `*_CORE_CORRECT` premise is invoked in the applied
tactic; the judge writes `OK` only when the axiom count is unchanged.

### 3.1 Determinism

A second independent emission is byte-identical:

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 --task ... --mode answer \
    --out .../answer.det2.txt
$ cmp .../answer.txt .../answer.det2.txt && echo byte-identical
byte-identical
372319  .../answer.txt
372319  .../answer.det2.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .../answer.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  .../answer.det2.txt
```

**Answer size 372319 bytes; SHA-256 `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479`.**
Both match the implementer's report exactly.

## 4. Genuine dependency-closed replay (XCII.34 x86 harness, one target, capped)

The existing harness was reused, not rewritten. `run_chunk86.sh` was invoked unchanged. Because
`gen_x86.py` hardcodes the XCII.85 workdir and the pre-admission audit, the module was built with a
path-adapted copy (`gen_x96.py`: only `WD`, task list, expected-hash source and module prefix
differ; the proof-construction logic is verbatim). The generated module was placed in the harness's
own `gen/` directory and run by the unchanged script:

```
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x96a0 x86 3000 X96_t_000
=== COMPILE X96_t_000 00:14:44 ===
=== COMPILE MAIN 00:14:54 ===
=== LINK 00:14:54 ===
=== RUN x96a0 00:14:54 timeout=3000s ===
=== DONE x96a0 rc=0 00:15:53 ===
harness rc=0
```

Inputs: the exact audited answer (SHA-256 re-checked against the measured value before build);
the genuine inlined `X25_prelude_x86` + `X25_defs`; the stamp3 per-theorem axiom mask. The
benchmark's cheated `ml_files` corpus was never loaded.

Markers in `.bench/xcii34/work/x96a0.out` (verbatim):

```
X86_TASK x86.bignum_add.BIGNUM_ADD_CORRECT PASS 1,2,3
X86_NHYPS x86.bignum_add.BIGNUM_ADD_CORRECT 0
X86_NFREES x86.bignum_add.BIGNUM_ADD_CORRECT 0
X86_REGISTRY x86.bignum_add.BIGNUM_ADD_CORRECT 3
X86_AXIOMS x86.bignum_add.BIGNUM_ADD_CORRECT 3
```

Task-local wall: `1796429753.115964 − 1796429749.374305 = 3.74 s`.

Cap lines (`x96a0.compile.log` + `x96a0.err`):

```
compile X96_t_000: cap.sh: group=311119 rc=0 sampled_group_peak_rss_kb=388040 max_process_vmhwm_kb=373836
compile main:      cap.sh: group=311376 rc=0 sampled_group_peak_rss_kb=28760 max_process_vmhwm_kb=13588
link:              cap.sh: group=311411 rc=0 sampled_group_peak_rss_kb=29928 max_process_vmhwm_kb=23516
run:               cap.sh: group=311456 rc=0 sampled_group_peak_rss_kb=315456 max_process_vmhwm_kb=315456
```

All five required markers are produced. The replay is dependency-closed under the standard mask:
the theorem's axiom ids are exactly `{1,2,3}`, zero hypotheses, zero frees, registry 3, axioms 3.

## 5. ARM anchors did not move

Re-emitted with the same `target/debug/emit` (cap 4 G):

```
$ target/debug/emit --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/xcii96/arm_add.txt
cap.sh: group=312589 rc=0 ...
$ target/debug/emit --task arm.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out /tmp/xcii96/arm_sub.txt
cap.sh: group=312621 rc=0 ...

376129  arm_add.txt   fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5
376644  arm_sub.txt   74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9
```

Both equal the recorded XCII.88/XCII.89 anchors and the current audit identities.

## 6. Provenance measurement (`lcs_coverage`, the <0.88 rule)

Measured with the existing `provenance_tokens` binary against the task's own upstream proof
`x86/proofs/bignum_add.ml` (mini-audit input; the emitted answer's SHA-256 matched):

```
$ target/debug/provenance_tokens --audit .bench/xcii96/mini-audit-x86add.json \
    --coverage research/axis-a/coverage.csv --bench .bench/s2n-bignum \
    --emit-dir .bench/xcii96/prov-emit --extra .bench/xcii96/empty-extra.txt \
    --out .bench/xcii96/x86-add-prov.csv
audit_entries=1
audit_sha_mismatches=0 []
cap.sh: group=312838 rc=0 sampled_group_peak_rss_kb=146592 max_process_vmhwm_kb=144572

x86.bignum_add.BIGNUM_ADD_CORRECT,x86,unledgered,3171,252,0.079470,3072,0.968780,mixed,04a6a56e…,match
```

- `body_tokens = 3171`, `token_lcs = 3072`, **`lcs_coverage = 0.968780`**.
- Under the rule (`structural = lcs_coverage < 0.88`, `ported ≥ 0.99`, else `mixed`), the class is
  **`mixed`** (0.88 ≤ 0.9688 < 0.99). It is not structural and not ported.

**Solver label — verified from the applied tactic, not the whole answer file.** The answer inlines a
large support-library preamble that *defines* `CSAT_TAC`, `BRIDGE_*`, etc.; counting tokens across
the whole file is misleading. Extracting the applied tactic exactly as
`provenance::applied_tactic` does (the final `(fun g ->` body, `try ( … ) g` wrapper stripped)
gives a 25,500-char tactic with **zero** occurrences of `CSAT_TAC`, `CSAT_PROVE`, `CSAT_REFUTE`,
`BRIDGE_FINISH_KEEP_TAC`, `BRIDGE_FINISH` or `SAT_TAC`; it uses `X86_SIM_TAC` (29),
`ASM_SIMP_TAC`, `WORD_RULE`, `ARITH_RULE`, etc. Therefore the label is **`solver-free`**.

## 7. Ledger admission (before → after)

Before (HEAD `58ed4fa`):

| item | value |
|---|---|
| `coverage.csv` | 898 rows: **249** accepted, 647 unsupported, 2 superseded |
| provenance (accepted) | structural 115 / ported 71 / **mixed 63** |
| construction (accepted) | generated 205 / transplanted 44 |
| solver (accepted) | solver-free 180 / solver-assisted 69 |
| `xcii22` audit | **251** tasks, counts mixed 63 / ported 71 / structural 115 |
| audit `inference_profiles` | accepted 249, 29 measured, 220 unmeasured |
| `xcii25` replay | **251** rows; `foundational_closure` 249/249; `re_run` 148 |
| `artifact-bindings.csv` | **249** rows |
| `evidence-dimensions.csv` | **249** data rows |

After:

| item | value |
|---|---|
| `coverage.csv` | 898 rows: **250** accepted, 646 unsupported, 2 superseded |
| provenance (accepted) | structural 115 / ported 71 / **mixed 64** |
| construction (accepted) | generated **206** / transplanted 44 |
| solver (accepted) | solver-free **181** / solver-assisted 69 |
| `xcii22` audit | **252** tasks, counts mixed **64** / ported 71 / structural 115 |
| audit `inference_profiles` | accepted **250**, 29 measured, **221** unmeasured |
| `xcii25` replay | **252** rows; `foundational_closure` **250/250**; `re_run` **149** |
| `artifact-bindings.csv` | **250** rows |
| `evidence-dimensions.csv` | **250** data rows, `artifact_bound` `yes` for all 250 |

Admitted row (coverage):

```
"x86.bignum_add.BIGNUM_ADD_CORRECT","x86","add","","official_accepted","solver-free","mixed","generated:research/receipts/xcii95-x86-arith-close.md"
```

- Audit entry: `answer_sha256 04a6…`, `own_upstream x86/bignum_add.ml`, provenance `mixed`,
  body 3171 / run 252 / lcs 3072 (coverage 0.079470 / 0.968780).
- Replay row: PASS, mask `[1,2,3]`, nhyps 0, nfrees 0, registry 3, axioms 3, `chunk x96a0`,
  `identity re-run`, wall 3.74 s, construction `generated:research/receipts/xcii95-x86-arith-close.md`.
- The audit's derived `inference_profiles` block was regenerated with the canonical
  `tools/provenance_profiles.sh --write` (29 measured / 221 unmeasured / 250 accepted;
  `--check` then reports fresh). This is derived data, not a hand edit.
- The new task is not one of the 29 pre-measured profiles, so it is listed under `unmeasured`; the
  guard requires measured + unmeasured to cover the accepted set exactly once.

**Consistency changes required by the ledger guards (reported honestly):**

- `research/receipts/xcii96-official-eval-x86add.csv` (new) records the reproduced verdict:
  `x86.bignum_add.BIGNUM_ADD_CORRECT,OK`. `tests/axis_a_ledger.rs` derives the accepted set from
  the frozen verdict CSVs, so a new `OK` must exist there; the receipt alone is not a verdict file.
- `tests/axis_a_ledger.rs` extended consistently: the new verdict CSV added to the scanned list,
  `csv_ok` 251→252, accepted 249→250, solver-free set extended, provenance mixed 63→64, generated
  205→206.
- `tools/evidence_dimensions.py` had the new verdict CSV added to `VERDICT_RECEIPTS`, so the new
  row's `historically_accepted` is truthfully `yes` rather than a false `no`. This mirrors XCII.90,
  which last edited the same list when the accepted set changed.

All other aggregates were regenerated from `coverage.csv` with `.bench/xcii96/gen_aggregates96.py`
(summary, by-op, by-family, REPORT.md); no aggregate was hand-edited. `coverage.csv` changed by
exactly one row; `artifact-bindings.csv` by exactly one appended CRLF row.

## 8. Guards (actual)

Named guards:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 12G -- cargo test --offline \
    --test axis_a_ledger --test xcii30_identity --test provenance_span
Running tests/axis_a_ledger.rs    ... test result: ok. 7 passed; 0 failed
Running tests/provenance_span.rs  ... test result: ok. 11 passed; 0 failed
Running tests/xcii30_identity.rs  ... test result: ok. 2 passed; 0 failed
cap.sh: group=320282 rc=0 sampled_group_peak_rss_kb=45500 max_process_vmhwm_kb=27688
```

Full suite:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 12G -- cargo test --offline
rc=0; 92 "test result: ok" binaries, 0 "test result: FAILED"
cap.sh: group=320356 rc=0 sampled_group_peak_rss_kb=200488 max_process_vmhwm_kb=192048
```

(The full run includes `readme_release_identity`, whose Total-row / "accepted in total" /
unsupported / version checks all pass against the updated README.)

## 9. `x86.bignum_sub` obstruction (stated, not closed)

Re-ran the emitter (no ledger change):

```
$ tools/cap.sh --timeout 300 4G -- target/debug/emit_x86 --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer --out /tmp/xcii96/x86_sub.txt
ROUTE_REASON reason=variable-arith form=sub phases=6 ...
ROUTE_REASON reason=arith-residual form=sub path=3/3 ...
arithmetic form disagrees with the decoded carry chain
cap.sh: group=323523 rc=1 ...
```

`x86.bignum_sub.BIGNUM_SUB_CORRECT` still refuses at `arith_b_coefficient`; no answer was produced.
This is recorded in `TODO.md` `T9.3.1` and above. Windows variants were not attempted (T9.3.2).

## 10. What was not verified / caveats

- The `PROFILE` wall time is not reproducible to the millisecond (3.722 s here vs 3.698 s reported);
  only the `OK` verdict and the answer bytes are exact.
- The verifier used a path-adapted module generator (`gen_x96.py`) because the committed
  `gen_x86.py` hardcodes the XCII.85 workdir and the pre-admission audit. `run_chunk86.sh` was used
  unchanged; the module's generated proof body is the XCII.34 logic verbatim.
- This verifies the **benchmark environment** outcome (`OK`) and genuine-session dependency closure
  for the exact 372319-byte answer. It does not establish a closed dependency-free native theorem;
  `OK` is scoped to the benchmark's declared environment, as elsewhere in the ledger.

## 11. Files touched

- `research/receipts/xcii96-verification-x86-add.md` (this file)
- `research/receipts/xcii96-official-eval-x86add.csv` (new verdict receipt)
- `research/axis-a/{coverage.csv,coverage-summary.json,coverage-by-op.csv,coverage-by-family.csv,REPORT.md,evidence-dimensions.csv,artifact-bindings.csv}`
- `research/receipts/{xcii22-provenance-audit.json,xcii25-dependency-closed-replay.json}`
- `tests/axis_a_ledger.rs` (guard counts extended)
- `tools/evidence_dimensions.py` (new verdict CSV in the scanned list)
- `README.md`, `TODO.md`, `CHANGELOG.md` `[Unreleased]`

`.bench/**` is git-ignored; no `.o`, `.cmx` or benchmark artefact is committed. `src/**`,
evaluator/setup/objects and tags were not modified.
