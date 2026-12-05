# XCII.105 — live stamped adjudication, `frees` gate, producer-computed object digest (T11.2.1, T11.2.2, T11.3.1–T11.3.3, T11.15.3)

Date: 5 December 2026. Tree: `staging` at `edd8e68` (clean, pushed) plus this
commit. The cancelled WIP `fda4bce` (`wip/t11.2-live-adjudication`) was inspected
first; it was incomplete (`StructuredVerdict` initializer missing `object_sha256`,
`adjudicate` still took the digest as a parameter) and was not landed blindly.

Every number below is copied from a command run recorded here or from a committed
file. Intermediates are under `.bench/xcii105/` (git-ignored).

## 0. Environment and resource cap

Verbatim `free -g` immediately before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          38           3           1          82          87
Swap:            125           0         125
```

After the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          38           3           1          81          86
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 86/3 GB = 28G) = 12G`. Every Rust build,
every test run, and every OCaml compile/link/proof ran through
`tools/cap.sh 12G`, one at a time, no network. Disk: `169G` free on the project
volume.

## 1. T11.3.1 — `frees = 0` is now a gate

`src/tools/verdict.rs` adds `Rejection::FreeVariables { count }` and refuses a
verdict whose `frees` is nonzero, after the `hyp` gate:

```rust
if verdict.free_variable_count != 0 {
    return Err(Rejection::FreeVariables { count: verdict.free_variable_count });
}
```

Test `a_verdict_with_free_variables_is_refused` feeds a complete verdict line
(`hyp=0 frees=1 axiom_mask=1,2,3 object_sha256=…`) and requires
`Err(FreeVariables { count: 1 })`.

**Fail → pass.** With the gate temporarily removed (`if false && …`):

```
test tools::verdict::tests::a_verdict_with_free_variables_is_refused ... FAILED
thread ... panicked at src/tools/verdict.rs:792:9:
assertion failed: matches!(r, Err(Rejection::FreeVariables { count: 1 }))
test result: FAILED. 0 passed; 1 failed; … finished in 0.00s
```

With the gate restored:

```
test tools::verdict::tests::a_verdict_with_free_variables_is_refused ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; … finished in 0.00s
```

## 2. T11.3.2 — object identity from the consumed ELF

### 2.1 What changed

`adjudicate` no longer takes an `object_sha256` parameter. `ExpectedTheorem`
carries the **expected** digest (normally `research/axis-a/artifact-bindings.csv`),
and the structured verdict carries the digest the **producer** computed. The
producer is `report_structured` in `tools/w1_hol_capture.ml`:

1. after the proof closes, it reads the task's upstream proof text (path supplied
   as `TEKMERION_CAPTURE_SETUP` by the driver);
2. it extracts every `define_assert_from_elf "<mc>" "<path>"` pair from that text
   with a small quote scanner;
3. it selects the pair whose machine-code constant the *goal* names;
4. it reads that ELF file's bytes **inside the capture process** and hashes them
   with the self-contained SHA-256 already in the producer.

If the setup path is absent or the choice is ambiguous, the producer emits
`status=unbound reason=object-unknown`, which the parser refuses. It never falls
back to a caller value.

`adjudicate` compares `verdict.object_sha256` to `expected.object_sha256` and
refuses a difference with `Rejection::ObjectMismatch`. A missing or non-hex
verdict digest is `MissingIdentity { field: "object_sha256" }`.

### 2.2 Test and fail → pass

`a_verdict_with_a_caller_supplied_object_digest_is_refused` builds a transcript
whose verdict line carries `object_sha256=0000…0001` while the expected binding is
`69c1adee…`, and requires `ObjectMismatch`. With the comparison temporarily
disabled:

```
thread ... panicked at src/tools/verdict.rs:814:22:
expected ObjectMismatch, got Ok(CheckedVerdict { theorem: "BIGNUM_ADD_CORRECT", …,
object_sha256: "0000000000000000000000000000000000000000000000000000000000000001", … })
test result: FAILED. 0 passed; 1 failed; …
```

With the comparison restored:

```
test tools::verdict::tests::a_verdict_with_a_caller_supplied_object_digest_is_refused ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; …
```

### 2.3 What this establishes, and what it does not

Established: the acceptance digest is the one the producer read from the ELF file
on disk; there is no adjudicator parameter through which a caller can substitute
it; a transcript carrying a different digest is refused.

Not established: the producer is still the **same process family** as the
candidate, and they share stdout. The digest binds the **bytes of the ELF file**,
not a semantic equivalence between the ELF and the specification. The kernel
consumes the decoded machine code (`assert_word_list` binds it to the literal
list in the proof); it does not validate the ELF container. The driver runs in
`.bench/s2n-bignum`, so the digest is of the same files the artifact-bindings
table names; it does not independently prove that those files are what the
benchmark evaluator shipped beyond that committed binding.

## 3. T11.3.3 / T11.2.1 — per-theorem axiom stamp through the stamp3 harness

### 3.1 The wiring

`tools/residual_capture.sh` no longer uses the plain kernel or
`retrieve-problem.py`'s setup. It now:

* compiles against `.bench/hol-light-stamp3` (the kernel with
  `stamp_of : thm -> int list`, `axiom_registry`, `inference_count`);
* loads the **genuine XCII.34 replay prelude** under `.bench/xcii34/gen`:
  `x25_prelude_<arch>` (the real HOL Light library proofs) and `x25_defs` (the six
  modulus constants), followed by the task's own upstream proof prefix;
* builds that prefix with the same rules as `gen_x34.py` (`needs` lines dropped
  because the prelude supplies them; the six modulus `new_definition`s dropped
  because `x25_defs` supplies them; stop at the target `prove`);
* runs the candidate from `.bench/s2n-bignum`, where the relative ELF paths resolve
  to the artifact-bound objects.

The producer's mask is now `stamp_of th`:

```ocaml
let axiom_mask th = stamp_of th;;
```

The session-registry shadow (`let axioms (_:thm) = hol_session_axioms ()`) is
deleted. There is still exactly **one** producer of the `===VERDICT===` line: the
`report_structured` block extracted verbatim from `tools/w1_hol_capture.ml`. The
captured transcript contains exactly one such line
(`grep -c "===VERDICT===" .bench/xcii105/iszero.capture` → `1`).

### 3.2 Why the benchmark setup could not be used

`retrieve-problem.py` inlines a library whose proofs are `CHEAT_TAC`
placeholders. In the stamp kernel `mk_thm` calls `new_axiom`, so every cheated
lemma allocates an axiom id. The first live attempt (benchmark setup) reported a
90-entry mask `1,2,3,858,874,…`, not `[1,2,3]`. The XCII.34 prelude uses the real
library proofs instead; its registry stays at three, matching the collected
XCII.34 replay data (`registry: 3`, `mask: [1,2,3]`).

## 4. T11.2.2 — one real live end-to-end adjudication

Task: `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` (cheap, closes today).

Exact command:

```
TEKMERION_CAPTURE_CAP=12G TEKMERION_CAPTURE_TIMEOUT=1800 \
  bash tools/residual_capture.sh arm.bignum_iszero.BIGNUM_ISZERO_CORRECT arm \
  .bench/xcii105/iszero.answer > .bench/xcii105/iszero.capture 2>&1
```

The answer was emitted first with:

```
target/debug/emit --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --mode answer \
  --out .bench/xcii105/iszero.answer
```

Verdict line, verbatim (line 1 of 1):

```
===VERDICT=== status=checked theorem=BIGNUM_ISZERO_CORRECT conclusion_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6
```

Capture exit: `cap.sh: group=653600 rc=0 sampled_group_peak_rss_kb=162948
max_process_vmhwm_kb=162948`.

The expected object digest is the committed binding, and the consumed file's
digest matches it:

```
$ sha256sum .bench/s2n-bignum/arm/generic/bignum_iszero.o
ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6  .bench/s2n-bignum/arm/generic/bignum_iszero.o
$ grep bignum_iszero.BIGNUM_ISZERO_CORRECT research/axis-a/artifact-bindings.csv
arm.bignum_iszero.BIGNUM_ISZERO_CORRECT,.bench/s2n-bignum/arm/generic/bignum_iszero.o,ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6,sha256sum .bench/s2n-bignum/arm/generic/bignum_iszero.o
```

The adjudicator was run on the **real** transcript (not a synthetic string) by
`tests/live_adjudication.rs` (an `#[ignore]` integration test):

```
TEKMERION_LIVE_CAPTURE=.bench/xcii105/iszero.capture \
TEKMERION_LIVE_ANSWER=.bench/xcii105/iszero.answer \
TEKMERION_LIVE_EXIT=0 \
TEKMERION_LIVE_THEOREM=BIGNUM_ISZERO_CORRECT \
TEKMERION_LIVE_CONCLUSION=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 \
TEKMERION_LIVE_OBJECT=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6 \
  tools/cap.sh 12G -- cargo test --offline --test live_adjudication -- --ignored --nocapture
```

Output:

```
CheckedVerdict theorem=BIGNUM_ISZERO_CORRECT conclusion_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 answer_sha256=63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15 object_sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6 hyp=0 frees=0 mask=[1, 2, 3]
test a_live_stamped_capture_reaches_a_checked_verdict ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

**Honest limitation.** The expected *conclusion* digest
(`dc7e912a…`) was bootstrapped from this same capture, because no committed
task→expected-statement table exists (T11.1.4). This demonstrates the pipeline
and the object/mask/hyp/frees gates; it is **not** independent statement
binding. The expected *object* digest is the committed artifact binding.

## 5. T11.15.3 — trust boundary

After this change, and stated the same way in `src/tools/verdict.rs`:

| Piece | Validated by |
|---|---|
| **Proof evidence** | **Kernel** — `top_thm` returns a theorem built from primitive rules; the candidate cannot fabricate one without a kernel soundness bug. Emitted only when `concl th = goal`. |
| **Dependencies** | **Kernel** — the per-theorem `stamp_of th`, not a session registry and not a candidate claim. |
| **Binary identity** | **Validation-by-the-candidate** — the producer hashes the ELF from disk, but shares the candidate's process and stdout. Binds bytes, not semantic equivalence. |
| **Statement** | **Validation-by-the-candidate** — the conclusion hash and `concl th = goal` are computed in the producer's process; no independently committed expected-statement digest yet. |

Process separation inside one OCaml runtime is **not** logical isolation. A
candidate that prints its own `===VERDICT===` line, or subverts the ML toplevel,
is not stopped by this module. Moving the oracle to a separate, logically
isolated process is T11.2.3 and remains open.

## 6. Non-regression

### 6.1 Six anchors, re-emitted/re-hashed and compared

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  376129  arm.bignum_add.BIGNUM_ADD_CORRECT
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  376644  arm.bignum_sub.BIGNUM_SUB_CORRECT
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  372319  x86.bignum_add.BIGNUM_ADD_CORRECT
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  376452  x86.bignum_sub.BIGNUM_SUB_CORRECT
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  373177  x86.bignum_add.BIGNUM_ADD_WINDOWS_CORRECT
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  377206  x86.bignum_sub.BIGNUM_SUB_WINDOWS_CORRECT
```

All match the recorded values in `research/receipts/xcii100-verification-windows.md`.
The two Windows **object** SHAs also re-hash unchanged:

```
0ae09767874697493e8fad47433b9728f98459a54f900ea1ae0e94857e4ec1f7  .bench/s2n-bignum/x86/generic/bignum_add.obj
dc381846051ea6c99bf6516dbc2c3434ffdbd065f8856337ca4861d2b7ed008d  .bench/s2n-bignum/x86/generic/bignum_sub.obj
```

### 6.2 Ledger unchanged

`research/axis-a/coverage.csv`: status counts include `253 official_accepted`,
`2 superseded`, `643 unsupported`. `artifact-bindings.csv` has 253 data rows and
`evidence-dimensions.csv` has 253 data rows. No ledger or aggregate file was
touched.

### 6.3 Tests and clippy

```
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.75s
cap.sh: group=679869 rc=0 …

$ tools/cap.sh 12G -- cargo test --offline
… passed=1082 failed=0 ignored=7   (one ignored test is the live-adjudication test)
```

The verdict module runs 16 tests, including the two new negative gates:
`a_verdict_with_free_variables_is_refused` and
`a_verdict_with_a_caller_supplied_object_digest_is_refused`.

## 7. What remains unvalidated

* **Independent statement binding (T11.1.4).** The live run's expected conclusion
  digest was bootstrapped from the same capture. There is still no committed
  per-task expected-statement digest.
* **Oracle isolation (T11.2.3).** The producer and candidate share one process and
  stdout; a candidate can print a forged verdict line. Proof evidence and
  dependencies are kernel-validated, but the verdict line itself is
  validation-by-the-candidate.
* **Binary identity semantics.** The digest binds the ELF file bytes; it does not
  prove the file is the evaluator's shipped object beyond the committed
  artifact binding, and it does not establish a semantic equivalence.
* **Full live DSFB discovery.** `src/bin/residual_loop.rs` was updated only at its
  adjudicator call sites (the expected object digest is now part of
  `ExpectedTheorem`). The full loop discovery run on a multi-iteration task was not
  re-executed in this task; the `emit → capture → verdict → CheckedVerdict` path was
  proven on `arm.bignum_iszero`.
* **`--object-sha256`** remains an *expected*-value input to `residual_loop`; it is
  not the acceptance digest. The acceptance digest is the producer's.

## 8. Files

```
CHANGELOG.md              |  17 +++
TODO.md                   |  54 +++++----
src/bin/residual_loop.rs  |  19 ++--
src/tools/verdict.rs      | 399 ++++++++++++++++++++++++++++++++--------------
tools/residual_capture.sh | 130 ++++++++++++++++------
tools/w1_hol_capture.ml   | 120 ++++++++++++++++----
tests/live_adjudication.rs (new)
```

No `.o` file is committed; everything under `.bench/` is git-ignored.
