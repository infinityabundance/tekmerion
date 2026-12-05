# XCII.110 — sealed synthesis environment and hardened withholding validator (T11.18.1, T11.18.3)

Date: 5 December 2026. Tree: `staging` at `fe8c5bc` (clean, pushed) plus this
commit. Every number below is copied from a command run recorded here or from a
committed file. Intermediates are under `.bench/sealed_capture/` (git-ignored).

**No claim of independent synthesis is made in this receipt.** The sealed
environment is built and exercised; the candidate run in it is the emitter's
answer from XCII.105, not an independently constructed proof.

## 0. Environment and resource cap

Verbatim `free -g` immediately before the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          40           8           1          74          84
Swap:            125           0         125
```

After the work:

```
               total        used        free      shared  buff/cache   available
Mem:             125          44           3           1          75          81
Swap:            125           0         125
```

Cap = `min(12G, available/3) = min(12G, 84/3 GB = 28G) = 12G`. Every Rust
build/test and every OCaml compile/link/proof ran through `tools/cap.sh`, one at
a time, no network. Disk: `168G` free on the project volume. HOL was not
rebuilt; the XCII.34 prelude `.cmx` files were reused.

## 1. Two environments, explicitly separated

### 1.1 Retrospective — `tools/residual_capture.sh` (unchanged behaviour)

Permitted:

* replaying a known proof through the stamp3 kernel;
* checking the checker / verdict / object-digest pipeline;
* measuring the residual goal stack of a candidate against the genuine upstream
  prefix;
* the XCII.105 non-regression run, which still passes (§5.3).

Not permitted:

* any claim of independent synthesis or target-proof withholding;
* treating a conclusion digest bootstrapped from the capture as independent
  statement binding.

Why: the driver reads `$S2N/$arch/proofs/<base>.ml` and keeps every theorem
preceding the target (the prefix stage). Those theorems can supply exactly the
structure a synthesis experiment must withhold. The script now carries a header
that says this and points at the sealed tool.

### 1.2 Sealed — `tools/sealed_capture.sh` (new)

Permitted:

* running a candidate against a goal prepared from the specification text;
* comparing the candidate's verdict to an expected conclusion digest prepared
  independently of the candidate;
* recording every input (library, object, statement, expected digest, answer) and
  the approved library digests.

Not permitted:

* claiming the candidate was independently synthesised merely because the
  environment is sealed;
* claiming adversarial isolation: the candidate still runs in the same OCaml
  process as the producer, so a malicious tactic can open files the tool itself
  did not open;
* claiming statement binding for the accepted ledger until a per-task
  adjudicated conclusion digest is recorded (T11.18.2 remains open).

What the tool does:

* defines the machine code with `define_from_elf` from the object's `.text`
  section (no literal list is copied from the proof);
* parses the goal from a specification statement (`--statement`, or
  `--statement-from-problems` reading the benchmark problem set's `query`
  field);
* reads the expected conclusion digest from
  `research/axis-a/expected-statements.csv`;
* links an explicitly named approved library (`--library-dir`) and records the
  `.cmx`/`.ml` digests;
* **refuses** (exit 3) when the target's upstream proof file is reachable on the
  effective load path (kernel, library directory, `OCAMLPATH`, or any
  `--extra-load-path`).

No upstream prefix is generated. The generated unit for `iszero` begins:

```ocaml
open Hol_lib;;
open Hol_loader;;
open X25_prelude_arm;;
open X25_defs;;

let bignum_iszero_mc = define_from_elf "bignum_iszero_mc" "/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/generic/bignum_iszero.o";;
let BIGNUM_ISZERO_EXEC = ARM_MK_EXEC_RULE bignum_iszero_mc;;
```

A grep for `bignum_iszero.ml`, `BIGNUM_ISZERO_SUBROUTINE_CORRECT` and the proof's
`define_assert_from_elf … iszero` in the generated unit returns `0`.

### 1.3 Negative test — the refusal fires

The upstream proof directory added to the load path:

```
$ tools/sealed_capture.sh --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch arm \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --answer .bench/xcii105/iszero.answer --extra-load-path .bench/s2n-bignum/arm/proofs
sealed: refused: upstream proof file reachable on load path: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_iszero.ml under /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs
rc=3
```

The whole pinned tree added (an ancestor of the proof):

```
$ tools/sealed_capture.sh ... --extra-load-path .bench/s2n-bignum
sealed: refused: upstream proof file reachable on load path: /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_iszero.ml under /mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum
rc=3
```

Both refusals happen before any compile or run.

## 2. The sealed run

Task: `arm.bignum_iszero.BIGNUM_ISZERO_CORRECT` (the cheap task used in
XCII.105). Candidate: the same emitter answer, `.bench/xcii105/iszero.answer`
(SHA-256 `63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15`).

Exact command:

```
$ tools/sealed_capture.sh --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch arm \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --answer .bench/xcii105/iszero.answer --cap 12G --timeout 1800 \
    > .bench/sealed_capture/arm.bignum_iszero.BIGNUM_ISZERO_CORRECT/iszero.sealed.capture 2>&1
rc=0
```

Manifest (verbatim):

```
===SEALED MANIFEST===
mode=sealed
task=arm.bignum_iszero.BIGNUM_ISZERO_CORRECT
arch=arm
kernel=/mnt/1tb_kingston/Tekmerion/.bench/hol-light-stamp3
library_dir=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen
library=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_prelude_arm.cmx sha256=77c42eedb91bc00e3173175ea7e05cfd7e309d888d6ffca48001477e84803a5f
library_source=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_prelude_arm.ml sha256=1dee0a1cce5c76ee50e99cee0ec1b90700cded16880069342f81ea0ef30aa92e
library=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_defs.cmx sha256=e78b3c4b9717163192200a94b2e63f357f1dd85f1014ec672da761e6ee6f3405
library_source=/mnt/1tb_kingston/Tekmerion/.bench/xcii34/gen/x25_defs.ml sha256=c827a13133ca3dbc96051b73949b2dfb223acf6449c6186173010db0feb71de8
object=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/generic/bignum_iszero.o sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6
statement=/mnt/1tb_kingston/Tekmerion/.bench/sealed_capture/_statement.arm.bignum_iszero.BIGNUM_ISZERO_CORRECT sha256=95720d79d80bbbfecfaf79c830b03187c535b9f1b930ab97610722bc6e702e64
expected_statement_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40
upstream_proof=/mnt/1tb_kingston/Tekmerion/.bench/s2n-bignum/arm/proofs/bignum_iszero.ml reachable=no read=no
answer=/mnt/1tb_kingston/Tekmerion/.bench/xcii105/iszero.answer sha256=63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15
===END MANIFEST===
```

Verdict (one `===VERDICT===` line in the transcript; line 22022):

```
===VERDICT=== status=checked theorem=BIGNUM_ISZERO_CORRECT conclusion_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6
```

Exit / cap line:

```
cap.sh: group=935017 rc=0 sampled_group_peak_rss_kb=161856 max_process_vmhwm_kb=161920
```

The object digest is the committed artifact binding
(`research/axis-a/artifact-bindings.csv`, line 39), and the file on disk
re-hashes to the same value. The mask is the per-theorem `stamp_of` stamp, not a
session registry.

**Honest limit specific to this task.** `arm/proofs/bignum_iszero.ml` contains no
theorem before `BIGNUM_ISZERO_CORRECT` (only the machine-code definition and the
exec rule). The structural-withholding difference is therefore shown by
construction — the sealed unit has no prefix stage at all — not by a prefix that
a theorem-rich task would have carried. The tool refuses that prefix if it is
put on the load path (§1.3), and the same mechanism applies to theorem-rich
tasks.

## 3. Expected statement derived independently of the capture

The XCII.105 receipt recorded that the expected conclusion digest
`dc7e912a…` was bootstrapped from the capture. It is now derived from the
specification text instead.

Source: the benchmark problem set's `query` field for the task
(`.bench/problems.json#arm.bignum_iszero.BIGNUM_ISZERO_CORRECT.query`, the
retrieved problem statement). The extracted statement file has SHA-256
`95720d79d80bbbfecfaf79c830b03187c535b9f1b930ab97610722bc6e702e64`.

Exact command and output:

```
$ tools/sealed_capture.sh --task arm.bignum_iszero.BIGNUM_ISZERO_CORRECT --arch arm \
    --statement-from-problems .bench/problems.json --library-dir .bench/xcii34/gen \
    --derive-expected --cap 12G --timeout 1800
...
===EXPECTED=== dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40
===GOAL=== forall k a x pc. ensures arm (\s. aligned_bytes_loaded s (word pc) bignum_iszero_mc /\ read PC s = word pc /\ C_ARGUMENTS [k; a] s /\ bignum_from_memory (a,val k) s = x) (\s'. read PC s' = word (pc + 32) /\ C_RETURN s' = (if x = 0 then word 1 else word 0)) (MAYCHANGE [PC; X0; X2; X3] ,, MAYCHANGE SOME_FLAGS ,, MAYCHANGE [events])
cap.sh: group=933124 rc=0 sampled_group_peak_rss_kb=158764 max_process_vmhwm_kb=158860
```

The derive mode loads the approved X25 prelude, parses the specification
statement (there is no upstream proof on the load path), and prints
`sha256(canon(string_of_term goal))`. The value was committed to
`research/axis-a/expected-statements.csv`:

```
arm.bignum_iszero.BIGNUM_ISZERO_CORRECT,.bench/problems.json#arm.bignum_iszero.BIGNUM_ISZERO_CORRECT.query,dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40,"specification text: ..."
```

Comparison with the genuine proof (XCII.105 verdict, reproduced verbatim in §2):

| Source | Conclusion SHA-256 |
|---|---|
| Specification text, sealed derive mode | `dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40` |
| Genuine proof `BIGNUM_ISZERO_CORRECT` (XCII.105) | `dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40` |

They are equal. Neither side was adjusted. The "bootstrapped from the same
capture" defect is closed for this task: the expected digest is derived from the
specification statement, and the sealed run independently reproduces it.

The machine-code cross-check is separate and also exact: the object's `.text`
section is 36 bytes and decodes to the nine words the upstream proof lists
(`0xaa1f03e3 … 0xd65f03c0`). The sealed run reads those bytes from the ELF; the
proof's literal list was used only to confirm the equal word list in this
receipt.

## 4. Hardened withholding validator (T11.18.3)

`tools/evidence_dimensions.py` now has `validate_withholding_record` and
`--check-withholding`. A record is accepted only when it carries:

* `task`, `protocol` (must equal the protocol id), `protocol_version` (must equal
  the protocol version), `verifier`, `run_id`, `sealed_at`;
* a non-empty `withheld` list of `{artifact, sha256}` items, each digest 64-hex,
  covering every artifact declared in `withheld_artifacts`;
* `verified = true`; and
* `receipt` plus `receipt_sha256`, where the receipt file's SHA-256 is
  **recomputed** and compared. A mismatch is refused.

`independence_dimension` uses the same validator, so the evidence table cannot
accept a loose Boolean. `research/protocols/withholding.json` declares the schema
and still has `records: {}`.

Committed schema check (no records, so no positive claim):

```
$ python3 tools/evidence_dimensions.py --check-withholding research/protocols/withholding.json
records 0
accepted 0
rc=0
```

Three tests in `tests/withholding_protocol.rs` drive the shipped checker on
synthetic fixtures (`arm.example.SYNTHETIC_CORRECT`, a synthetic receipt and
synthetic withheld-artifact digests; not a claim about any accepted task):

```
$ tools/cap.sh --timeout 300 12G -- cargo test --offline --test withholding_protocol
running 3 tests
test a_wrong_receipt_digest_is_refused ... ok
test a_missing_required_field_is_refused ... ok
test a_complete_synthetic_record_is_accepted ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
```

The positive fixture is in `/tmp`; no real withholding record was created. The
main generator (run with `--out /tmp/xcii110-evidence.csv` so the committed table
was not touched) still reports:

```
independently_constructed: yes=0 no=44 unknown=209
```

## 5. Non-regression

### 5.1 Tests

```
$ tools/cap.sh --timeout 2400 12G -- cargo test --offline
passed=1104 failed=0 ignored=7
cap.sh: group=940854 rc=0 sampled_group_peak_rss_kb=4880604 max_process_vmhwm_kb=1964156
```

The ignored tests are the live-adjudication test and the pre-existing doc/ignored
tests.

### 5.2 Clippy

```
$ tools/cap.sh --timeout 900 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.07s
cap.sh: group=948706 rc=0 sampled_group_peak_rss_kb=91892 max_process_vmhwm_kb=66340
```

### 5.3 Retrospective path (XCII.105 live test)

The recorded artefacts still pass:

```
$ TEKMERION_LIVE_CAPTURE=.bench/xcii105/iszero.capture \
  TEKMERION_LIVE_ANSWER=.bench/xcii105/iszero.answer TEKMERION_LIVE_EXIT=0 \
  TEKMERION_LIVE_THEOREM=BIGNUM_ISZERO_CORRECT \
  TEKMERION_LIVE_CONCLUSION=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 \
  TEKMERION_LIVE_OBJECT=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6 \
  tools/cap.sh --timeout 600 12G -- cargo test --offline --test live_adjudication -- --ignored --nocapture
CheckedVerdict theorem=BIGNUM_ISZERO_CORRECT conclusion_sha256=dc7e912a431836cc10bd07f688fb5535837cfc9d15f973435899f797832f3c40 answer_sha256=63f588ae113b658742a0ea8f5a266513fbdab5e5eacb7586094e2545ba5b7a15 object_sha256=ce3b7bcfdf294f2bcf5e918ae7c178185fe638db9660cdaf24c11a79a3a025c6 hyp=0 frees=0 mask=[1, 2, 3]
test a_live_stamped_capture_reaches_a_checked_verdict ... ok
cap.sh: group=940629 rc=0 sampled_group_peak_rss_kb=192680 max_process_vmhwm_kb=179048
```

### 5.4 Ledger and proof bytes

* `research/axis-a/coverage.csv` is unchanged: 253 `official_accepted`.
* `research/axis-a/artifact-bindings.csv` is unchanged.
* No `src/**` file changed.
* No proof bytes or `.o` files were committed.
* `research/axis-a/evidence-dimensions.csv` was not regenerated; the generator
  was run with `--out /tmp/xcii110-evidence.csv` only. (That run shows the
  pre-existing stale-emitter state, not a change from this work.)

## 6. What is not claimed, and what remains open

* **No independent synthesis.** The sealed run used the XCII.105 emitter answer.
  It demonstrates the environment, the withholding refusal, and the independent
  expected-statement derivation; it does not show that a proof was synthesised
  without seeing the human proof.
* **No adversarial isolation.** The candidate and producer share one OCaml
  process and stdout. The tool does not read the upstream proof, and refuses it
  on the load path, but a malicious candidate could open the file itself. Moving
  the oracle to a separate process remains T11.2.3.
* **T11.18.2 (strengthen the evidence key) remains open.** The expected digest is
  now committed in `expected-statements.csv`, but the evidence table still has no
  per-task adjudicated conclusion digest, so `statement_bound` remains `unknown`
  for every row and the evidence key remains unavailable. That is the honest,
  fail-closed state; the new CSV is the input T11.18.2 needs, not its completion.
* **Theorem-rich prefix.** `bignum_iszero` has no preceding theorem. The sealed
  refusal is tested by adding the proof directory to the load path; a future
  task with preceding theorems will exercise the same check on a real prefix.
* **Generalisation to x86.** The sealed tool is arch-generic (the prelude supplies
  the arch's `define_from_elf`), but only the ARM `iszero` task was populated and
  run here.

## 7. Files

```
 CHANGELOG.md                        |  17 +++
 TODO.md                             |  30 +++++-
 research/protocols/withholding.json |  22 +++-
 tools/evidence_dimensions.py        | 175 +++++++++++++++++++++++++-----------
 tools/residual_capture.sh           |   9 ++
 research/axis-a/expected-statements.csv   (new, 1 data row)
 tests/withholding_protocol.rs             (new, 3 tests)
 tools/sealed_capture.sh                   (new, sealed environment)
 research/receipts/xcii110-sealed-synthesis.md (this file)
```

No `.o` file is committed; everything under `.bench/` is git-ignored.
