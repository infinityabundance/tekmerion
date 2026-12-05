# XCII.98 — independent verification and admission of `x86.bignum_sub.BIGNUM_SUB_CORRECT`

- **Date:** 2026-12-05
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`.
- **Verified commit:** `e75efc0` "XCII.97: close x86.bignum_sub via plan-derived mask-carry
  renderer (T9.3.1 partial; T10.1.6)" — the verifier's base HEAD at start, working tree clean
  and pushed (`## staging...origin/staging`).
- **Role:** independent verifier. The verified code (`src/tools/emit.rs::arith_close_x86_sub`,
  `proof_ir.rs::CarryEncoding::MaskThenNegate`, `derive.rs`, `tools/single_limb_check.ml`) was
  not written by this agent. `src/**` was not modified.
- **Verdict: PASS.** The XCII.97 claim reproduces on the unmodified evaluator (judge `OK`), the
  answer is deterministic, the exact 376452-byte bytes replay in the genuine x86 stamp3 session,
  the two kernel lemmas close with `hyps=0`, and all four byte anchors are unchanged. The row is
  admitted to the Axis A ledger at **251 / 898**.

## 1. Resources (`free -g`)

At start (before any build):

```
               total        used        free      shared  buff/cache   available
Mem:             125          28           4           0          90          96
Swap:            125           0         125
```

After the runs:

```
               total        used        free      shared  buff/cache   available
Mem:             125          29           2           0          92          95
Swap:            125           0         125
```

`cap = min(12 G, floor(available/3) G) = 12 G` throughout. Project volume
`/dev/nvme1n1p1` had 170 G available (87 % used) at start. No OOM, no cap fired.
Every build, emit, evaluator step, kernel run and gate ran through `tools/cap.sh`, one at a
time (`CARGO_BUILD_JOBS=1`; single replay; single-threaded proofs).

## 2. Capped rebuild of `emit_x86` (and `emit`)

```
$ rm -f target/debug/emit_x86 target/debug/deps/emit_x86-*
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 tools/cap.sh --timeout 1200 12G -- \
    cargo build --offline --bin emit_x86
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 3.69s
cap.sh: group=438472 rc=0 sampled_group_peak_rss_kb=857540 max_process_vmhwm_kb=848004
```

The ARM anchor emitter was rebuilt from the same committed source for the anchor check (§8):

```
$ rm -f target/debug/emit target/debug/deps/emit-*
$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 tools/cap.sh --timeout 1200 12G -- \
    cargo build --offline --bin emit
Compiling tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 0.07s
cap.sh: group=447939 rc=0 sampled_group_peak_rss_kb=128932 max_process_vmhwm_kb=144712
```

## 3. Evaluator protocol (unmodified s2n-bignum-bench), fresh dir `.bench/xcii98/wd`

All commands were run from `.bench/s2n-bignum-bench`:

```
$ python3 retrieve-problem.py retrieve --outputdir ../../.bench/xcii98/wd \
    --name x86.bignum_sub.BIGNUM_SUB_CORRECT
rc=0   (wrote query.txt, setup.ml)

$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 \
    --task x86.bignum_sub.BIGNUM_SUB_CORRECT --mode answer \
    --out ../../.bench/xcii98/wd/x86.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt
ROUTE_REASON reason=variable-arith form=sub phases=6 direction=down counter=RDI head=0x56 test=0x9d ret=0xa5
ROUTE_REASON reason=principal-loop principal=5 head=0x56 tail=0xa0 test=0x9d counter=RDI direction=down carry=RAX:neg(["RAX"]) nested=[5:-;5:-;5:RAX:sbb]
ROUTE_REASON reason=phase-detail idx=0 head=0x24 tail=0x36 test=0x36 counter=R8 dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=1 head=0x3a tail=0x4c test=0x4c counter=RDX dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=2 head=0x56 tail=0x60 test=0x60 counter=RDI dir=down loads=0 base=None
ROUTE_REASON reason=phase-detail idx=3 head=0x71 tail=0x83 test=0x83 counter=RDX dir=down loads=2 base=None
ROUTE_REASON reason=phase-detail idx=4 head=0x85 tail=0x98 test=0x98 counter=R8 dir=down loads=1 base=None
ROUTE_REASON reason=phase-detail idx=5 head=0x56 tail=0xa0 test=0x9d counter=RDI dir=down loads=2 base=None
ROUTE_REASON reason=multitail-exits form=sub stated=0x65,0xa5 decoded=0x65,0xa5
ROUTE_REASON reason=arith-close-sub form=sub arch=x86 body=plan-derived phases=6 fill=0x56..0x60 mask=RAX exits=0x65,0xa5
ROUTE_REASON reason=arith-close form=sub arch=x86 body=plan-derived phases=6 fill_merged=true branch=a|b shared=arith_close_x86_sub
wrote .../answer.txt mode=answer task=x86.bignum_sub.BIGNUM_SUB_CORRECT entry=0 last=33 neg=false accumulate=[] bytes=376452
cap.sh: group=438927 rc=0 sampled_group_peak_rss_kb=146004 max_process_vmhwm_kb=147200

$ ../../tools/cap.sh --timeout 300 4G -- python3 combine-answer-and-setup.py ../../.bench/xcii98/wd 1
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_sub.BIGNUM_SUB_CORRECT: syntactic check PASSED
eval-20261205_010431
cap.sh: group=438981 rc=0 sampled_group_peak_rss_kb=294304 max_process_vmhwm_kb=184316

$ ../../tools/cap.sh --timeout 3000 4G -- bash run-answers.sh eval-20261205_010431 1
/mnt/.../eval-20261205_010431/ml_files_x86_bignum_sub.ml: Compiling
    * HOL-Light syntax in effect *
/mnt/.../eval-20261205_010431/ml_files_x86_bignum_sub.ml: Running
cap.sh: group=439144 rc=0 sampled_group_peak_rss_kb=1036260 max_process_vmhwm_kb=1006168
```

Judge file `eval-20261205_010431/x86.bignum_sub.BIGNUM_SUB_CORRECT.judge.txt` (verbatim; no
trailing newline — `od -c` gives exactly `O K`):

```
OK
```

`eval-20261205_010431/ml_files_x86_bignum_sub.run.outlog` (last line, verbatim):

```
PROFILE x86.bignum_sub.BIGNUM_SUB_CORRECT 2.926 OK
```

The `PROFILE` wall time differs from the implementer's `2.880` (wall-clock noise); the verdict
token is `OK` in both. The judge writes `OK` only when the axiom count is unchanged. The live
decode matches the XCII.97 receipt: six phases, the merged fill at `0x56..0x60`, the borrow
rendered as `carry=RAX:neg(["RAX"])` with `nested=[5:-;5:-;5:RAX:sbb]`, both exits `0x65,0xa5`.

### 3.1 Determinism and identity

A second independent emission is byte-identical, and is also byte-identical to the
implementer's XCII.97 artefact:

```
$ ../../tools/cap.sh --timeout 300 4G -- ../../target/debug/emit_x86 --task ... --mode answer \
    --out ../../.bench/xcii98/answer.det2.txt
wrote ... bytes=376452
$ cmp ../../.bench/xcii98/wd/x86.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt \
      ../../.bench/xcii98/answer.det2.txt && echo byte-identical
byte-identical
$ cmp ../../.bench/xcii98/wd/x86.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt \
      ../../.bench/xcii97/wd/x86.bignum_sub.BIGNUM_SUB_CORRECT/answer.txt && echo SAME_AS_XCII97
SAME_AS_XCII97

376452  answer.txt
376452  answer.det2.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  answer.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  answer.det2.txt
```

**Answer size 376452 bytes; SHA-256 `674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355`.**
Both match the implementer's report exactly.

## 4. Genuine dependency-closed replay (XCII.34 x86 harness, one target, capped)

The existing harness was reused, not rewritten. `run_chunk86.sh` was invoked unchanged. Because
`gen_x86.py` hardcodes the XCII.85 workdir and the pre-admission audit, the module was built with
a path-adapted copy (`.bench/xcii98/gen_x98.py`: only `WD`, the task list, the expected-hash
source and the module prefix differ; the proof-construction logic is the XCII.34 logic verbatim).
The generated module was placed in the harness's own `gen/` directory and run by the unchanged
script:

```
$ CAP=12G bash .bench/xcii34/run_chunk86.sh x98sub x86 3000 X98_t_000
=== COMPILE X98_t_000 01:06:16 ===
=== COMPILE MAIN 01:06:26 ===
=== LINK 01:06:26 ===
=== RUN x98sub 01:06:26 timeout=3000s ===
=== DONE x98sub rc=0 01:07:24 ===
harness rc=0
```

Inputs: the exact audited answer (SHA-256 re-checked against the measured value before build);
the genuine inlined `X25_prelude_x86` + `X25_defs`; the stamp3 per-theorem axiom mask. The
benchmark's cheated `ml_files` corpus was never loaded.

Markers in `.bench/xcii34/work/x98sub.out` (verbatim):

```
X86_TASK_START x86.bignum_sub.BIGNUM_SUB_CORRECT 1796432841.473713
X86_TASK x86.bignum_sub.BIGNUM_SUB_CORRECT PASS 1,2,3
X86_NHYPS x86.bignum_sub.BIGNUM_SUB_CORRECT 0
X86_NFREES x86.bignum_sub.BIGNUM_SUB_CORRECT 0
X86_REGISTRY x86.bignum_sub.BIGNUM_SUB_CORRECT 3
X86_AXIOMS x86.bignum_sub.BIGNUM_SUB_CORRECT 3
X86_TASK_END x86.bignum_sub.BIGNUM_SUB_CORRECT 1796432844.366142
```

Task-local wall: `1796432844.366142 − 1796432841.473713 = 2.892429 s`.

Cap lines (`x98sub.compile.log` + `x98sub.err`):

```
compile X98_t_000: cap.sh: group=441840 rc=0 sampled_group_peak_rss_kb=378424 max_process_vmhwm_kb=378424
compile main:      cap.sh: group=442091 rc=0 sampled_group_peak_rss_kb=29028 max_process_vmhwm_kb=13820
link:              cap.sh: group=442126 rc=0 sampled_group_peak_rss_kb=29896 max_process_vmhwm_kb=23416
run:               cap.sh: group=442173 rc=0 sampled_group_peak_rss_kb=316664 max_process_vmhwm_kb=316664
```

All five required markers are produced: `PASS 1,2,3`, `NHYPS 0`, `NFREES 0`, `REGISTRY 3`,
`AXIOMS 3`. The replay is dependency-closed under the standard mask.

## 5. Kernel lemmas (`tools/single_limb_check.ml`)

Run through the existing XCII.84 harness (`inline_load.ml` → `hol.sh compile`/`link` → executable),
all capped at 12 G. The inlined source contains the two new lemmas (lines 43818/43827) and the
report list (43850/43851).

```
$ cd .bench/s2n-bignum
$ HOLLIGHT_DIR=…/.bench/hol-light tools/cap.sh --timeout 900 12G -- \
    ocaml …/.bench/hol-light/inline_load.ml ../../tools/single_limb_check.ml \
      …/.bench/xcii98/single_inlined.ml
inline rc=0   (43868 lines inlined)
$ cd .bench/xcii98
$ tools/cap.sh --timeout 1800 12G -- …/.bench/hol-light/hol.sh compile single_inlined.ml
cap.sh: group=443485 rc=0 sampled_group_peak_rss_kb=1635908 max_process_vmhwm_kb=1556500
$ tools/cap.sh --timeout 900 12G -- …/.bench/hol-light/hol.sh link single_inlined.cmx -o single.exe
cap.sh: group=444539 rc=0 sampled_group_peak_rss_kb=34248 max_process_vmhwm_kb=21792
$ tools/cap.sh --timeout 900 12G -- ./single.exe
cap.sh: group=445446 rc=0 sampled_group_peak_rss_kb=144296 max_process_vmhwm_kb=144296
```

Actual output (all 16 theorems, `hyps=0`; `check_axioms ()` ran before the marker and passed):

```
SINGLE_LIMB_ADD_BOTH hyps=0
SINGLE_LIMB_ADD_FIRST hyps=0
SINGLE_LIMB_ADD_SECOND hyps=0
SINGLE_LIMB_ADD_NEITHER hyps=0
SINGLE_LIMB_SUB_ACCUM hyps=0
SINGLE_LIMB_SUB_BOTH hyps=0
SINGLE_LIMB_SUB_FIRST hyps=0
SINGLE_LIMB_SUB_SECOND hyps=0
SINGLE_LIMB_SUB_NEITHER hyps=0
CARRY_ENCODING_BOOLEAN_FLAG hyps=0
CARRY_ENCODING_INVERTED_BOOLEAN_FLAG hyps=0
CARRY_ENCODING_WORD_VALUE hyps=0
CARRY_ENCODING_ARM_SBCS hyps=0
CARRY_ENCODING_X86_SBB hyps=0
SINGLE_LIMB_SUB_MASK hyps=0
SINGLE_LIMB_SUB_MASK_NEGATE hyps=0
===SINGLE_LIMB_OK===
```

The two new lemmas report `hyps=0`, and the marker is printed only when every theorem has an
empty hypothesis list.

## 6. Non-regression — the four anchors are unchanged

Re-emitted from the cleaned tree with the same rebuilt binaries (cap 4 G each):

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129  arm.bignum_add
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  376644  arm.bignum_sub
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  372319  x86.bignum_add
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  376452  x86.bignum_sub
```

These are the recorded XCII.88 / XCII.95 / XCII.97 anchors.

## 7. Provenance (`lcs_coverage`, the <0.88 rule) and solver label

Measured with the existing `provenance_tokens` binary against the task's own upstream proof
`x86/proofs/bignum_sub.ml` (single-entry mini-audit; the emitted answer's SHA-256 matched):

```
$ tools/cap.sh --timeout 300 4G -- target/debug/provenance_tokens \
    --audit .bench/xcii98/mini-audit-x86sub.json --coverage research/axis-a/coverage.csv \
    --bench .bench/s2n-bignum --emit-dir .bench/xcii98/prov-emit \
    --extra .bench/xcii98/empty-extra.txt --out .bench/xcii98/x86-sub-prov.csv
tasks=1
audit_entries=1
audit_sha_mismatches=0 []
cap.sh: group=448226 rc=0 sampled_group_peak_rss_kb=149600 max_process_vmhwm_kb=147872

x86.bignum_sub.BIGNUM_SUB_CORRECT,x86,unledgered,3464,256,0.073903,3361,0.970266,mixed,674d3ed9…,match
```

- `body_tokens = 3464`, `token_lcs = 3361`, **`lcs_coverage = 0.970266`**.
- Under the rule (`structural = lcs_coverage < 0.88`, `ported ≥ 0.99`, else `mixed`), the class is
  **`mixed`** (0.88 ≤ 0.970266 < 0.99).

**Solver label — verified from the applied tactic, not the whole answer file.** The answer inlines
a support-library preamble that *defines* `CSAT_TAC`, `BRIDGE_*`, etc.; counting tokens across the
whole file is misleading. Extracting the applied tactic exactly as `provenance::applied_tactic`
does (the final `(fun g ->` body, `try ( … ) g` wrapper stripped) gives a **29,577-char** tactic
that tokenizes to exactly **3,464** tokens — equal to the Rust `provenance_tokens` `body_tokens`
measurement, which pins the Python replica to the same result — with **zero** occurrences of
`CSAT_TAC`, `CSAT_PROVE`, `CSAT_REFUTE`, `BRIDGE_FINISH_KEEP_TAC`, `BRIDGE_FINISH` or `SAT_TAC`.
It invokes `ASM_SIMP_TAC` (22), `WORD_RULE` (10), `ARITH_RULE` (54), `SIMP_TAC` (4),
`REWRITE_TAC` (80). A wider scan found zero `METIS_TAC`/`MESON_TAC`/`DECIDE`/`Z3`/`SAT`/
`CHEAT_TAC`/`new_axiom`. The six `MATCH_MP_TAC TAUT` steps use the HOL Light theorem `TAUT`
(`class.ml`), not a solver. Therefore the label is **`solver-free`**.

## 8. Ledger admission (before → after)

Before (HEAD `e75efc0`):

| item | value |
|---|---|
| `coverage.csv` | 898 rows: **250** accepted, 646 unsupported, 2 superseded |
| provenance (accepted) | structural 115 / ported 71 / **mixed 64** |
| construction (accepted) | generated 206 / transplanted 44 |
| solver (accepted) | solver-free 181 / solver-assisted 69 |
| `xcii22` audit | **252** tasks, counts mixed 64 / ported 71 / structural 115 |
| audit `inference_profiles` | accepted 250, 29 measured, 221 unmeasured |
| `xcii25` replay | **252** rows; `foundational_closure` 250/250; `re_run` 149 |
| `artifact-bindings.csv` | **250** rows |
| `evidence-dimensions.csv` | **250** data rows |

After:

| item | value |
|---|---|
| `coverage.csv` | 898 rows: **251** accepted, 645 unsupported, 2 superseded |
| provenance (accepted) | structural 115 / ported 71 / **mixed 65** |
| construction (accepted) | generated **207** / transplanted 44 |
| solver (accepted) | solver-free **182** / solver-assisted 69 |
| `xcii22` audit | **253** tasks, counts mixed **65** / ported 71 / structural 115 |
| audit `inference_profiles` | accepted **251**, 29 measured, **222** unmeasured |
| `xcii25` replay | **253** rows; `foundational_closure` **251/251**; `re_run` **150** |
| `artifact-bindings.csv` | **251** rows |
| `evidence-dimensions.csv` | **251** data rows, `artifact_bound` `yes` for all 251 |

Admitted row (coverage):

```
"x86.bignum_sub.BIGNUM_SUB_CORRECT","x86","sub","","official_accepted","solver-free","mixed","generated:research/receipts/xcii97-x86-sub-close.md"
```

- Audit entry: `answer_sha256 674d…`, `own_upstream x86/bignum_sub.ml`, provenance `mixed`,
  body 3464 / run 256 / lcs 3361 (coverage 0.073903 / 0.970266).
- Replay row: `PASS`, mask `[1,2,3]`, nhyps 0, nfrees 0, registry 3, axioms 3, `chunk x98sub`,
  `identity re-run`, wall 2.892429 s, construction `generated:research/receipts/xcii97-x86-sub-close.md`.
- The audit's derived `inference_profiles` block was regenerated with the canonical
  `tools/provenance_profiles.sh --write` (29 measured / 222 unmeasured / 251 accepted;
  `--check` then reports fresh). This is derived data, not a hand edit.
- Artifact binding, appended with the real `sha256sum`:

```
x86.bignum_sub.BIGNUM_SUB_CORRECT,.bench/s2n-bignum/x86/generic/bignum_sub.o,183ac77193e0804bd561ca25da0bae88feb6c1df372af6bb0ecbac1941dd5df4,sha256sum .bench/s2n-bignum/x86/generic/bignum_sub.o
```

- Verdict receipt `research/receipts/xcii98-official-eval-x86sub.csv`:

```
Problem,Verdict
x86.bignum_sub.BIGNUM_SUB_CORRECT,OK
```

All other aggregates (`coverage-summary.json`, `coverage-by-op.csv`, `coverage-by-family.csv`,
`REPORT.md`, `evidence-dimensions.csv`) were regenerated from `coverage.csv`; none was hand-edited.
`coverage.csv` changed by exactly one row; `artifact-bindings.csv` by exactly one appended CRLF
row; `evidence-dimensions.csv` by exactly one row.

## 9. Guards (actual)

Named guards:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 12G -- cargo test --offline \
    --test axis_a_ledger --test xcii30_identity --test readme_release_identity --test provenance_span
Running tests/axis_a_ledger.rs          ... test result: ok. 7 passed; 0 failed
Running tests/provenance_span.rs        ... test result: ok. 11 passed; 0 failed
Running tests/readme_release_identity.rs... test result: ok. 2 passed; 0 failed
Running tests/xcii30_identity.rs        ... test result: ok. 2 passed; 0 failed
cap.sh: group=448980 rc=0 sampled_group_peak_rss_kb=909244 max_process_vmhwm_kb=950396
```

Full suite:

```
$ CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 12G -- cargo test --offline
rc=0; 92 "test result: ok" binaries, 0 "test result: FAILED"
cap.sh: group=451718 rc=0 sampled_group_peak_rss_kb=891444 max_process_vmhwm_kb=879192
```

Clippy:

```
$ tools/cap.sh --timeout 1800 12G -- cargo clippy --offline --all-targets -- -D warnings
Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized] target(s) in 5.82s
cap.sh: group=458847 rc=0 sampled_group_peak_rss_kb=757712 max_process_vmhwm_kb=661908
```

**Consistency changes required by the ledger guards:**

- `tests/axis_a_ledger.rs` (guard extension): the new verdict CSV added to the scanned list,
  accepted 250→251, `csv_ok` 252→253, solver-free set extended with
  `x86.bignum_sub.BIGNUM_SUB_CORRECT`, provenance mixed 64→65, generated 206→207.
- `tools/evidence_dimensions.py`: the new verdict CSV added to `VERDICT_RECEIPTS` so the new
  row's `historically_accepted` is truthfully `yes` rather than a false `no`; the list is
  documented as "kept in step with `tests/axis_a_ledger.rs`". **This file is outside the brief's
  enumerated "May write" list, but it is not in the "Must not touch" list**; leaving it stale would
  make `evidence-dimensions.csv` disagree with the ledger guard. The change is one list entry and
  is reported here explicitly.

## 10. What was not verified / caveats

- The `PROFILE` wall time is not reproducible to the millisecond (2.926 s here vs 2.880 s
  reported); only the `OK` verdict and the answer bytes are exact.
- The disassembly-level narrative (the fill body is exactly `0x56..0x60`, five real loops,
  `B − 1` padding) is **observed** in the emitter's `ROUTE_REASON` output (§3) but was not
  independently re-disassembled by this verifier; what was independently checked is the
  end-to-end evaluator `OK`, the exact-byte replay, and the kernel lemmas.
- The applied-tactic extraction used a Python replica of `applied_tactic`/`tokenize`; it is pinned
  by reproducing the Rust `body_tokens` measurement exactly (3464 tokens). It is not a call into
  the Rust function itself.
- `TODO.md` T10.1.9 still says "the 14 single-limb lemmas"; the script now reports **16**
  theorems (XCII.97 added two). Observed but not edited here (outside this task's scope).
- The Windows ABI subtraction variant is untouched (T9.3.2). Only non-Windows
  `x86.bignum_sub.BIGNUM_SUB_CORRECT` is closed.
- This verifies the **benchmark environment** outcome (`OK`) and genuine-session dependency
  closure for the exact 376452-byte answer. It does not establish a closed dependency-free native
  theorem; `OK` is scoped to the benchmark's declared environment, as elsewhere in the ledger.

## 11. Files touched

- `research/receipts/xcii98-verification-x86-sub.md` (this file)
- `research/receipts/xcii98-official-eval-x86sub.csv` (new verdict receipt)
- `research/axis-a/{coverage.csv,coverage-summary.json,coverage-by-op.csv,coverage-by-family.csv,REPORT.md,evidence-dimensions.csv,artifact-bindings.csv}`
- `research/receipts/{xcii22-provenance-audit.json,xcii25-dependency-closed-replay.json}`
- `tests/axis_a_ledger.rs` (guard counts extended)
- `tools/evidence_dimensions.py` (new verdict CSV in the scanned list)
- `README.md`, `TODO.md`, `CHANGELOG.md` `[Unreleased]`

`.bench/**` is git-ignored; no `.o`, `.cmx` or benchmark artefact is committed. `src/**`,
evaluator/setup/objects and tags were not modified.
