# XCII.635 — `cmadd` proof wired into the production emitter; emitter answer sealed `CHECKED` and official evaluator `OK`

**Outcome (one line):** the closed `cmadd` construction now lives in the production emitter plus three committed `tools/` scripts; the emitter emits a `249,701`-byte answer (sha256 `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`) that is **sealed `CHECKED`** (`CheckedVerdict hyp=0 frees=0 mask=[1,2,3]`, residual 0) and the **unmodified official evaluator returns `OK`** (`PROFILE … 54.453 OK`); ledger admission is not attempted because the XCII.584 official cycle requires editing files outside this task's allowed write set (named blocker below).

Work branch `staging`, HEAD `88c8a34ec9ebe4fd2780e396c93bbfd3b9604e01` at dispatch. **No commit, push, branch or tag**; all changes remain in the working tree. Only the files listed in §2 were written; `TODO.md`, `README.md`, existing receipts, `research/sealed/**`, `.bench/s2n-bignum/**`, `.bench/ml_files/**`, generated dashboard files and historical evidence were not modified. Scratch work is under git-ignored `.bench/xcii635/**`.

---

## 0. Resource record

`free -g` at the start of the round:

```text
               total        used        free      shared  buff/cache   available
Mem:             125          47          26           0          50          78
Swap:            125          34          90
```

Before the census (after the builds/tests): `free -g` showed `available 88` (used 36, free 70, cache 17). Before the sealed capture and evaluator: `available 88`, `free 68` (swap used 50, free 75). Available memory stayed above 3× the 12 G cap for every build/test and above 3× the 3 G cap for every HOL capture. Disk: 64 GB available.

Every build/test/census/evaluator ran under `tools/cap.sh` (12 G, 8 G for regressions, 3 G for HOL captures); no cap fired. The 3 G HOL capture peaks are ~0.36 GB (kernel) and ~0.04 GB (wrapper).

### Verbatim `cap.sh:` lines

Logged verification runs (each log path is under `.bench/xcii635/`; `sealed_emitted3.log` contains both the kernel-run line and the outer wrapper line):

```text
# emitted1.log (byte-identical reproduction of 4b2bf1aa... before report cleanup)
cap.sh: group=2976831 rc=0 sampled_group_peak_rss_kb=187740 max_process_vmhwm_kb=188388

# initial build (not logged to a file; printed on the terminal)
cap.sh: group=2974478 rc=0 sampled_group_peak_rss_kb=5900708 max_process_vmhwm_kb=3709456

# nonreg.log / nonreg_final.log
cap.sh: group=2985648 rc=0 sampled_group_peak_rss_kb=168552 max_process_vmhwm_kb=186156
cap.sh: group=3026911 rc=0 sampled_group_peak_rss_kb=94516 max_process_vmhwm_kb=79416

# lib_arith.log / lib_arith_final.log
cap.sh: group=2985854 rc=0 sampled_group_peak_rss_kb=4283992 max_process_vmhwm_kb=4672368
cap.sh: group=3027080 rc=0 sampled_group_peak_rss_kb=41664 max_process_vmhwm_kb=25464

# tools_emit.log / tools_emit_final.log
cap.sh: group=2988876 rc=0 sampled_group_peak_rss_kb=287456 max_process_vmhwm_kb=305768
cap.sh: group=3027534 rc=0 sampled_group_peak_rss_kb=101328 max_process_vmhwm_kb=60312

# evidence_lifecycle.log (before the mandated dimensions refresh: 24 passed, 1 failed on the stale row)
cap.sh: group=2989180 rc=101 sampled_group_peak_rss_kb=331696 max_process_vmhwm_kb=57388

# axis_a_ledger.log / axis_a_ledger_final.log
cap.sh: group=2989135 rc=0 sampled_group_peak_rss_kb=275020 max_process_vmhwm_kb=286284
cap.sh: group=3027924 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

# second incremental build (after the script cleanup; cargo up-to-date)
cap.sh: group=2989494 rc=0 sampled_group_peak_rss_kb=27144 max_process_vmhwm_kb=27208
cap.sh: group=3012753 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

# census.log
cap.sh: group=2989558 rc=0 sampled_group_peak_rss_kb=335476 max_process_vmhwm_kb=190216

# dimensions.log
cap.sh: group=3002412 rc=0 sampled_group_peak_rss_kb=35276 max_process_vmhwm_kb=35672

# evidence_lifecycle_targeted.log
cap.sh: group=3002601 rc=0 sampled_group_peak_rss_kb=48488 max_process_vmhwm_kb=28948

# evidence_lifecycle_after.log / evidence_lifecycle_final.log
cap.sh: group=3002651 rc=0 sampled_group_peak_rss_kb=444988 max_process_vmhwm_kb=56996
cap.sh: group=3027740 rc=0 sampled_group_peak_rss_kb=321820 max_process_vmhwm_kb=56788

# clippy.log / clippy_final.log
cap.sh: group=3002821 rc=0 sampled_group_peak_rss_kb=3814168 max_process_vmhwm_kb=1598072
cap.sh: group=3026855 rc=0 sampled_group_peak_rss_kb=96156 max_process_vmhwm_kb=74392

# tools_arith_derive.log / tools_arith_derive_final.log
cap.sh: group=2988617 rc=0 sampled_group_peak_rss_kb=27248 max_process_vmhwm_kb=27248
cap.sh: group=3026500 rc=0 sampled_group_peak_rss_kb=474860 max_process_vmhwm_kb=446864

# emitted2.log (after report removal)
cap.sh: group=3012793 rc=0 sampled_group_peak_rss_kb=140536 max_process_vmhwm_kb=141560

# sealed_emitted1.log (initial 4b2bf1aa answer: outer wrapper, then kernel)
cap.sh: group=3005557 rc=0 sampled_group_peak_rss_kb=364020 max_process_vmhwm_kb=364020
cap.sh: group=3004623 rc=0 sampled_group_peak_rss_kb=39824 max_process_vmhwm_kb=6268

# combine.log (syntactic check FAILED for 4b2bf1aa: unbound stamp_of in report)
cap.sh: group=3012365 rc=0 sampled_group_peak_rss_kb=298172 max_process_vmhwm_kb=182876

# syntactically local debug checks (synchk_debug*.log; not proofs)
cap.sh: group=3012614 rc=2 sampled_group_peak_rss_kb=103164 max_process_vmhwm_kb=100880
cap.sh: group=3012878 rc=2 sampled_group_peak_rss_kb=103176 max_process_vmhwm_kb=100704
cap.sh: group=3013217 rc=0 sampled_group_peak_rss_kb=103424 max_process_vmhwm_kb=100660

# emitted3.log (after removing the two report-list blocks)
cap.sh: group=3013133 rc=0 sampled_group_peak_rss_kb=141244 max_process_vmhwm_kb=142288

# sealed_emitted3.log (final 316f7887 answer: kernel, then outer wrapper)
cap.sh: group=3014298 rc=0 sampled_group_peak_rss_kb=364028 max_process_vmhwm_kb=364028
cap.sh: group=3013355 rc=0 sampled_group_peak_rss_kb=39812 max_process_vmhwm_kb=6296

# combine3.log (syntactic check PASSED for 316f7887)
cap.sh: group=3020523 rc=0 sampled_group_peak_rss_kb=329804 max_process_vmhwm_kb=182628

# eval3.log (unmodified official evaluator; one HOL process)
cap.sh: group=3020687 rc=0 sampled_group_peak_rss_kb=1222588 max_process_vmhwm_kb=1136416

# emitted_final.log
cap.sh: group=3027966 rc=0 sampled_group_peak_rss_kb=61372 max_process_vmhwm_kb=65780

# exploratory emitter run before wiring (emitted0.answer; initial probe)
cap.sh: group=2950399 rc=0 sampled_group_peak_rss_kb=63056 max_process_vmhwm_kb=67120

# exploratory cmadd test before updating its expectations (failed expectation, not a kernel run)
cap.sh: group=2980669 rc=101 sampled_group_peak_rss_kb=7145464 max_process_vmhwm_kb=5503028
```

No cap fired and no capped run was retried.

---

## 1. What changed in production code

The XCII.621-634 construction was moved out of the scratch builder and into the emitter, using the same pattern as `madd_library.rs`: committed HOL scripts under `tools/` are parsed into the answer at emit time, and the emitter supplies the statement roles, execution constant and decoded control-flow offsets.

* **`src/tools/arith_derive/cmadd.rs` (new)** — parses committed `let … ;;` phrases into the exact `let … in` chains (`let_chain_from_script`), expands the committed route template with the seven statement roles (`p z c n x d a`), the execution-rule name and the five decoded offsets, and assembles the complete answer. Every parse/expansion failure is a typed error; an unexpanded `@@CMADD_…@@` placeholder is refused.
* **`src/tools/arith_derive/mod.rs`** — registers the module and re-exports its API/constants.
* **`src/tools/emit.rs`** — `cmadd_roles` reads the five `C_ARGUMENTS` words and two bignum values from the parsed statement; `cmadd_guard_target` reads the decoded pre-loop guard target; `cmadd_principal_answer_tactic` now checks the x86 sequential two-phase shape, one principal plus one tail phase, and calls the committed template constructor. The old inline 5,037-byte partial route body was removed. Route selection remains the existing fail-closed structural gate (`arch == x86`, `plan.nested.is_empty()`, `sequential_summaries.len() >= 2`, `query.contains("highdigits")`), and the answer assembly branch is selected by the route template's capture-helper marker, not by a task or routine name. The emitted answer's prelude libraries are parsed from the committed scripts, so no proof text is duplicated in Rust.
* **`tools/cmadd_library_check.ml` (new)** — the XCII.621-625 library (lemmas, store/frame rules, keep-stepper tactics) as `;;` phrases. The harness-only `report` definition and its invocation (which referenced the sealed harness's `stamp_of`, absent from the official benchmark template) were removed from the scratch artifact; all proof lemmas remain verbatim.
* **`tools/cmadd_m1_library_check.ml` (new)** — the XCII.634 helper lemmas and single-branch capture tactic as `;;` phrases (its report-list invocation removed for the same reason).
* **`tools/cmadd_tactic_template.ml` (new)** — the full route tactic template with `@@CMADD_*@@` placeholders for statement roles, `BIGNUM_CMADD_EXEC`, `pc + 0x…` offsets and the guard target. The template is parsed/expanded only; no task name appears in it or in the Rust route.
* **`tests/tools_arith_derive.rs`** — the live cmadd test was updated from the old partial-route expectations to the closed proof's expectations (principal initialization/preservation closed, tail initialization/preservation closed, `MIN p n = 1` capture, exit route and fail-closed markers), plus an exact-digest assertion for the final emitter answer `316f7887…`.

The exact emitted bytes are `249,701` bytes, sha256 `316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4`. The initial wiring reproduced the scratch XCII.634 artifact byte-for-byte (sha256 `4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7`) before the two harness-only `report` blocks were removed to make the answer compile in the official benchmark template.

---

## 2. Files changed

Tracked/untracked changes in the working tree:

```text
?? tools/cmadd_library_check.ml
?? tools/cmadd_m1_library_check.ml
?? tools/cmadd_tactic_template.ml
?? src/tools/arith_derive/cmadd.rs
?? research/receipts/xcii635-cmadd-emitter.md
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
 M research/axis-a/current-emission.csv
```

`research/axis-a/evidence-dimensions.csv` was refreshed through the mandated tool (`rows 272 changed 0`) and is unchanged in git. Scratch only: `.bench/xcii635/**` (ignored).

Exact commands used for the final artifacts/tests:

```sh
# emitter
./target/debug/emit_x86 \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT \
  --query .bench/xcii449/cmadd.query \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --mode answer --out .bench/xcii635/emitted_final.answer

# production sealed capture (scratch local binding manifest, see §4)
tools/cap.sh --timeout 420 3G -- tools/sealed_capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer .bench/xcii635/emitted3.answer \
  --exec-ctor X86_MK_CORE_EXEC_RULE \
  --sealed-manifest /mnt/1tb_kingston/Tekmerion/.bench/xcii635/cmadd-sealed-manifest.json \
  --cap 3G --timeout 240 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii635/sealed_emitted3

# official evaluator (from .bench/s2n-bignum-bench)
tools/cap.sh --timeout 3000 12G -- python3 combine-answer-and-setup.py work-xcii635-cmadd3 1
tools/cap.sh --timeout 3000 12G -- bash run-answers.sh eval-20261215_092026 1

# mandated tests / checks
tools/cap.sh 12G -- cargo test --offline --lib arith
tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive
tools/cap.sh 12G -- cargo test --offline --test tools_emit
tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle
tools/cap.sh 12G -- cargo test --offline --test axis_a_ledger
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
tools/cap.sh 8G -- python3 .bench/xcii589/nonreg.py

# census refresh
tools/cap.sh 12G -- cargo build --offline
tools/cap.sh --timeout 1800 12G -- python3 tools/emission_census.py \
  --tasks-file .bench/xcii613/tasks.txt \
  --spent-manifest .bench/xcii558/spent-arm-demont.json \
  --spent-manifest research/axis-a/disclosed-development-allowlist.json \
  --out research/axis-a/current-emission.csv
tools/cap.sh 12G -- python3 tools/evidence_dimensions.py \
  --refresh-emission research/axis-a/evidence-dimensions.csv
tools/cap.sh 12G -- cargo test --offline --test evidence_lifecycle \
  regenerated_dimensions_reproduce_the_hand_guided_row
```

---

## 3. Emitted digests / non-regression / tests

Emitter output (verbatim):

```console
$ sha256sum .bench/xcii635/emitted_final.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/emitted_final.answer
$ wc -c .bench/xcii635/emitted_final.answer
249701 .bench/xcii635/emitted_final.answer
$ sha256sum .bench/xcii635/emitted_final.answer .bench/xcii635/emitted3.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/emitted_final.answer
316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4  .bench/xcii635/emitted3.answer
$ cmp .bench/xcii635/emitted_final.answer .bench/xcii635/emitted3.answer && echo SAME
SAME
```

The first wiring (before removal of the two `report` blocks) reproduced the XCII.634 scratch artifact exactly:

```console
$ sha256sum .bench/xcii635/emitted1.answer .bench/xcii634/main.answer
4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7  .bench/xcii635/emitted1.answer
4b2bf1aaef3dd0c8f7adc163630353e65c032607fd109c4fb57b5425e27709e7  .bench/xcii634/main.answer
$ cmp .bench/xcii635/emitted1.answer .bench/xcii634/main.answer && echo BYTE_IDENTICAL
BYTE_IDENTICAL
```

Non-regression (`.bench/xcii589/nonreg.py`, 30 pre-existing answers):

```text
x86_madd ... MATCH
arm_demont_p256 ... MATCH
...
x86_corpus_sf_n9             rc=0 20eb7a592667c13b   4154 want=20eb7a592667c13b MATCH
total=30 diff=0
cap.sh: group=3026911 rc=0 sampled_group_peak_rss_kb=94516 max_process_vmhwm_kb=79416
```

Other emitted answers were not changed; the new cmadd emission is the digest above.

Tests / clippy (final runs, verbatim result lines):

```text
# cargo test --offline --lib arith
test result: ok. 379 passed; 0 failed; 0 ignored; 0 measured; 641 filtered out; finished in 0.72s
cap.sh: group=3027080 rc=0 sampled_group_peak_rss_kb=41664 max_process_vmhwm_kb=25464

# cargo test --offline --test tools_arith_derive
test result: ok. 177 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
cap.sh: group=3026500 rc=0 sampled_group_peak_rss_kb=474860 max_process_vmhwm_kb=446864

# cargo test --offline --test tools_emit
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
cap.sh: group=3027534 rc=0 sampled_group_peak_rss_kb=101328 max_process_vmhwm_kb=60312

# cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.66s
cap.sh: group=3027740 rc=0 sampled_group_peak_rss_kb=321820 max_process_vmhwm_kb=56788

# targeted after the census/dimensions refresh
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out; finished in 0.37s
cap.sh: group=3002601 rc=0 sampled_group_peak_rss_kb=48488 max_process_vmhwm_kb=28948

# cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
cap.sh: group=3027924 rc=0 sampled_group_peak_rss_kb=0 max_process_vmhwm_kb=0

# cargo clippy --offline --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.17s
cap.sh: group=3026855 rc=0 sampled_group_peak_rss_kb=96156 max_process_vmhwm_kb=74392
```

(The pre-refresh `evidence_lifecycle` run was 24 passed / 1 failed on `regenerated_dimensions_reproduce_the_hand_guided_row`; after the mandated refresh it is 25/25 passed as above.)

---

## 4. Sealed capture (production `tools/sealed_capture.sh`)

For this non-population local target, the production script's binding lookup requires either immutable CSV rows or a sealed manifest. No tracked CSV was edited; the binding was supplied from the existing XCII.522 local-harness rows in a scratch manifest `.bench/xcii635/cmadd-sealed-manifest.json` (object sha256 `88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1`, statement file sha256 `662e3f9644b525584b03209822dc3aa395b8ef2c6bc943033cd4088a4a8c6ab8`). The statement `sha256` is the raw query-file hash; the conclusion digest was derived in-capture and equals the expected `ee62603c…`.

Verbatim key lines (`.bench/xcii635/sealed_emitted3.log`, and the first capture of `4b2bf1aa…` in `sealed_emitted1.log` had the same verdict):

```text
===VERDICT=== status=checked theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
===RESIDUAL===
===CLOSED===
===END===
===EXPECTED SOURCE=== source=sealed-manifest conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii635/emitted3.answer sha256=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
answer_fed=/mnt/1tb_kingston/Tekmerion/.bench/xcii635/sealed_emitted3/answer.fed sha256=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4
expected_statement_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_CMADD_CORRECT conclusion_sha256=ee62603c9ea4f47772538e3a27f6f17fe114e7d5040efdc0cb7d23fe1cefa77e answer_sha256=316f7887307e617925bfa98e84acb3b5c6be8609c6542568be73ec4390412ff4 object_sha256=88cf174aadafb4206da69ff1b3b83fcb0538da27d937f97ed5c0e7f45e8cd5f1 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_cmadd.BIGNUM_CMADD_CORRECT
sealed: CHECKED: kernel rc=0, adjudicator rc=0
cap.sh: group=3014298 rc=0 sampled_group_peak_rss_kb=364028 max_process_vmhwm_kb=364028
cap.sh: group=3013355 rc=0 sampled_group_peak_rss_kb=39812 max_process_vmhwm_kb=6296
```

The first capture (on the pre-cleanup byte-identical `4b2bf1aa…` answer) also printed `===CLOSED===`, `hyp=0 frees=0 mask=[1,2,3]`, `sealed: CHECKED: kernel rc=0, adjudicator rc=0`.

---

## 5. Official evaluator outcome and ledger blocker

Unmodified official evaluator (`.bench/s2n-bignum-bench`; `combine-answer-and-setup.py` + `run-answers.sh`, one core, one HOL process; answer copied to `work-xcii635-cmadd3/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT/answer.txt` with sha256 `316f7887…`):

```text
Loaded per-problem timeouts for 2622 problems from timeout-map.json
x86.bignum_cmadd.BIGNUM_CMADD_CORRECT: syntactic check PASSED
eval-20261215_092026
cap.sh: group=3020523 rc=0 sampled_group_peak_rss_kb=329804 max_process_vmhwm_kb=182628
/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261215_092026/ml_files_x86_bignum_cmadd.ml: Compiling
    * HOL-Light syntax in effect *

/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum-bench/eval-20261215_092026/ml_files_x86_bignum_cmadd.ml: Running
cap.sh: group=3020687 rc=0 sampled_group_peak_rss_kb=1222588 max_process_vmhwm_kb=1136416
```

Judge file is exactly two bytes and `.run.errlog` is empty:

```text
$ od -c eval-20261215_092026/x86.bignum_cmadd.BIGNUM_CMADD_CORRECT.judge.txt
0000000   O   K
0000002
$ grep '^PROFILE' eval-20261215_092026/ml_files_x86_bignum_cmadd.run.outlog
PROFILE x86.bignum_cmadd.BIGNUM_CMADD_CORRECT 54.453 OK
$ wc -c eval-20261215_092026/*.run.errlog
0 eval-20261215_092026/ml_files_x86_bignum_cmadd.run.errlog
```

**Verdict `OK`**, exit 0, no cap fired, peak sampled group RSS 1.22 GB.

### Ledger admission: precise blocker (not performed)

The ledger was **not** changed: `coverage.csv` still marks `x86.bignum_cmadd.BIGNUM_CMADD_CORRECT` as `unsupported`. The proper XCII.584 admission cycle (the only sanctioned path; no hand editing of coverage/ledger cells) requires writing or updating

* `research/axis-a/expected-statements.csv` and `research/axis-a/artifact-bindings.csv` (append-only binding rows),
* a new frozen official-eval receipt CSV and dependency-closed replay receipt, `research/receipts/xcii25-dependency-closed-replay.json`, and provenance audit `research/receipts/xcii22-provenance-audit.json`,
* `research/axis-a/observations/**`, `research/axis-a/coverage.csv`, `research/axis-a/coverage-summary.json`,
* population-constant updates in `tools/evidence_dimensions.py`, `tools/dependency_closure.py`, `tests/axis_a_ledger.rs`, `tests/evidence_lifecycle.rs`, `tests/xcii218_sealed_targets.rs`, `tests/test_dependency_closure.py`,

and running a dependency-closed replay chunk plus identity audit. Those files are outside this task's allowed write set (only the named src/tools/tests files, the two census/dimension outputs via their tools, `coverage.csv`/summary via an official procedure, and this receipt), and the observations/receipt tooling changes require a wider ledger-admission task. Exact next steps for the orchestrator: (1) add the two binding rows, (2) record the official `OK` row in a new `xcii635-official-eval-cmadd.csv` mirroring `xcii584-official-eval-demont-p256k1.csv`, (3) generate a dependency-closed replay chunk with the `xcii584/gen_x584.py` pattern binding the digest-gated answer, (4) regenerate observations, provenance and identity audit, and (5) flip the `coverage.csv` row and regenerate summary/population tests through the XCII.584 procedure. No coverage claim is made here beyond the evaluator `OK` and kernel `CheckedVerdict` above.

---

## 6. Census refresh and diff scope

Mandated commands run after the source changes:

```text
# tools/emission_census.py (cap.sh --timeout 1800 12G -- ...) rc=0
cap.sh: group=2989558 rc=0 sampled_group_peak_rss_kb=335476 max_process_vmhwm_kb=190216
# tools/evidence_dimensions.py --refresh-emission (cap.sh 12G -- ...) rc=0
refreshed research/axis-a/evidence-dimensions.csv
  rows 272
  changed 0
  emitter_source_sha256 771ad52b5a148db26195fd5699761abf6d32c767a921804e054637f4637e66a6
cap.sh: group=3002412 rc=0 sampled_group_peak_rss_kb=35276 max_process_vmhwm_kb=35672
```

`current-emission.csv` diff scope (compared with `HEAD:research/axis-a/current-emission.csv`): **272 rows, 272 insertions/272 deletions**; only identity columns changed:

```text
changed per column:
  task 0, emission_path 0, emitted_sha256 0, audit_sha256 0, matches 0, command 0,
  compiler_revision 272, emitter_sha256 272, emitter_bytes_sha256 272, emitter_source_sha256 272
matches=no rows old/new: 46 / 46 (unchanged set)
```

`evidence-dimensions.csv` refresh: 272 rows, changed 0 (no git diff). The `x86.bignum_cmadd` task is not in the 272-row census task list, so no emitted/audit/match cell moved; the answers of all censused tasks stayed identical (non-regression `total=30 diff=0` plus the census's unchanged emitted/audit cells).

---

## 7. Working tree status

```text
$ git --no-optional-locks status --short
 M research/axis-a/current-emission.csv
 M src/tools/arith_derive/mod.rs
 M src/tools/emit.rs
 M tests/tools_arith_derive.rs
?? src/tools/arith_derive/cmadd.rs
?? tools/cmadd_library_check.ml
?? tools/cmadd_m1_library_check.ml
?? tools/cmadd_tactic_template.ml
?? research/receipts/xcii635-cmadd-emitter.md
```

(`.bench/xcii635/**` is git-ignored and absent from status; no commit was made.)
