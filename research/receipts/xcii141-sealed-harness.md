# XCII.141 — the Tekmerion-Sealed harness (T11.23.10)

- **Date:** 2026-12-05
- **Branch:** `staging`, base commit `f07e4c0` (clean, pushed). This receipt is committed
  with the harness; the harness itself was exercised on the base tree plus these files.
- **Scope:** machinery and protocol only. **No sealed evaluation was run and no sealed
  result is claimed.** The committed CSV contains synthetic self-test rows only.
- **Files:** `tools/sealed_bench.py`, `research/protocols/tekmerion-sealed.md`,
  `tests/fixtures/sealed/**`, `tests/sealed_bench.rs`,
  `research/axis-a/sealed-results.csv`, this receipt, `TODO.md`, `CHANGELOG.md`.

## 1. Environment

`free -g` immediately before the self-test run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          46          38           0          41          79
Swap:            125          22         102
```

Cap = min(12G, available/3) = **12G** (79 / 3 = 26.3; the 12G rule binds). The Rust
test build ran under `tools/cap.sh --timeout 900 12G`.

## 2. Protocol summary

`research/protocols/tekmerion-sealed.md` fixes:

- the **evaluator**, not the compiler developer, supplies the machine code, the approved
  specification, the target status, and the validation proof;
- the **validation proof is withheld** from the construction engine, and the harness
  checks the construction working directory and load paths for it before every run;
- a `valid` target is expected to be `proved`; `invalid_binary` and `invalid_spec`
  targets are expected to be `refused`;
- **"cannot prove" is distinguished from "counterexample found"**: `crashed` is not
  evidence of invalidity, and a `refused` outcome on an `invalid_*` target is the
  evidence the target is wrong; the summary never merges the categories.

The protocol also states plainly that `proved` means **the frozen engine emitted an
answer**, not that the theorem is true, and lists what a genuine evaluation still needs
(§11 there).

## 3. Harness behaviour

`tools/sealed_bench.py` (stdlib only):

1. Loads the manifest and validates its schema.
2. Verifies every object and statement SHA-256 **before any engine runs**; a mismatch
   aborts with exit 2 and writes no CSV.
3. Refuses (exit 3, before the engine runs) when the construction working directory or a
   declared load path contains the validation proof, a same-named copy, a
   content-identical copy, the upstream `<routine>.ml`, or any `*.ml` under `proofs/`.
4. Runs the frozen engine once per target and classifies `proved` / `refused` /
   `crashed`. Exit 1 is the controlled refusal; exit 0 with an answer is `proved`;
   signals, timeouts, exit 0 without an answer, and any other exit are `crashed`.
5. Writes `research/axis-a/sealed-results.csv` and prints a per-category summary.

The engine is supplied as a command template with `{task}`, `{arch}`, `{object}`,
`{statement}`, `{out}`, `{workdir}`. A genuine run must pass a frozen engine that reads
the supplied object and specification, and `--cap 12G` to route each invocation through
`tools/cap.sh`.

## 4. Tests (executed, verbatim tail)

Command:

```
tools/cap.sh --timeout 900 12G -- cargo test --offline --test sealed_bench -- --test-threads=2
```

Output tail:

```
running 6 tests
test a_digest_mismatch_is_refused_before_any_compiler_runs ... ok
test a_non_synthetic_manifest_may_not_name_a_synthetic_task ... ok
test a_visible_validation_proof_is_refused_before_any_compiler_runs ... ok
test an_upstream_proof_module_in_the_workdir_is_refused ... ok
test an_incorrect_acceptance_on_an_invalid_target_is_recorded_as_incorrect ... ok
test invalid_targets_are_expected_to_refuse_and_the_summary_keeps_categories_apart ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s

cap.sh: group=2165617 rc=0 sampled_group_peak_rss_kb=27372 max_process_vmhwm_kb=112428
```

The tests cover:

- digest mismatch ⇒ exit 2, engine not run (run log absent), no CSV;
- validation proof visible in the workdir ⇒ exit 3, engine not run, no CSV;
- upstream `.ml` in the workdir ⇒ exit 3, engine not run, no CSV;
- invalid targets ⇒ `expected=refused`, `observed=refused`, `correct=true`, and the
  summary names each status separately;
- forced answer on an invalid target ⇒ `observed=proved`, `correct=false` (an incorrect
  acceptance is recorded, not hidden);
- a non-synthetic manifest naming a synthetic task ⇒ exit 2 (no synthetic/real mixing).

## 5. Synthetic self-test output

Command:

```
python3 tools/sealed_bench.py \
  --manifest tests/fixtures/sealed/manifest.json \
  --compiler 'python3 <repo>/tests/fixtures/sealed/synthetic_compiler.py \
              --arch {arch} --object {object} --statement {statement} --out {out}' \
  --workdir /tmp/sealed-commit/work \
  --out research/axis-a/sealed-results.csv
```

(The `<repo>` path is absolute in the executed command because the engine runs with its
working directory set to the per-target directory; the committed receipt does not
reproduce machine-specific paths.)

Summary:

```
SEALED_SUMMARY synthetic=true tasks=3
SEALED_CATEGORY synthetic=true status=valid expected=proved observed=proved count=1
SEALED_CATEGORY synthetic=true status=invalid_binary expected=refused observed=refused count=1
SEALED_CATEGORY synthetic=true status=invalid_spec expected=refused observed=refused count=1
SEALED_OBSERVED synthetic=true status=valid proved=1 refused=0 crashed=0
SEALED_OBSERVED synthetic=true status=invalid_binary proved=0 refused=1 crashed=0
SEALED_OBSERVED synthetic=true status=invalid_spec proved=0 refused=1 crashed=0
SEALED_CORRECT synthetic=true status=valid correct=1 incorrect=0
SEALED_CORRECT synthetic=true status=invalid_binary correct=1 incorrect=0
SEALED_CORRECT synthetic=true status=invalid_spec correct=1 incorrect=0
SEALED_CSV research/axis-a/sealed-results.csv
```

CSV rows (verbatim; every row is `synthetic=true`):

```
synthetic,task,arch,status,expected_outcome,observed_outcome,correct,exit_code,duration_s,object_sha256,statement_sha256,validation_proof_sha256,answer_sha256,detail
true,synthetic.arm.bignum_add.SYNTHETIC_ADD_CORRECT,arm,valid,proved,proved,true,0,0.025,b50466d2f6a40c145b8f9c92649770e1d5b554e851855359639bba696564e60a,636098c16809afa4a8769f2bfcd363e39d2c7d6084cb5cdbd187bbd8bd6e3d35,b0a51e4e7d8c27618bf816ff65a561c5c6528e5dc9e7a967ce49a3f353e4f6e5,aed665d24de1f556c7bbeb6c4ded6f7b3037578690adf3d1c0b512c2b5b223e3,
true,synthetic.arm.bignum_add.SYNTHETIC_BAD_BINARY_CORRECT,arm,invalid_binary,refused,refused,true,1,0.024,96887d2beecadb1315e725d08d91e7bb47672abf4f857487eae58be7db17975f,f41f3ffc8ea7cdf8368a98067e5bc6aa5b74b62f286dc41dba22565d0b57f2d1,cc5402a574cd0a4d2b03d95665ac4c787e17d23ae7f6b85abacc668950a46228,,refused: synthetic object is not a 4-limb add
true,synthetic.arm.bignum_add.SYNTHETIC_BAD_SPEC_CORRECT,arm,invalid_spec,refused,refused,true,1,0.025,092e48abb05a1a968aea1a653a302996aaf4758b4d9fabdf513b9d0e4372696f,8ed772b55bc6887510abb9a6e86e50acac058a255fabf767a10e4c9dd13a81a4,f5423c8bbece63d6e9c6030c9ea69b5d334a172700c6fa1feb4efc361d4d4792,,refused: specification does not state a 4-limb add
```

The three targets are miniature synthetic sentinels, not machine code and not benchmark
claims. They exist only to prove `proved` / `refused` and the category separation.

## 6. CSV schema

```
synthetic, task, arch, status, expected_outcome, observed_outcome, correct,
exit_code, duration_s, object_sha256, statement_sha256,
validation_proof_sha256, answer_sha256, detail
```

`correct = (observed_outcome == expected_outcome)`, with `expected_outcome` fixed by
`status` (`valid → proved`, `invalid_* → refused`). `answer_sha256` is empty when no
answer was emitted. `synthetic` is `true` for every row in the committed file.

## 7. Digests (this commit)

```
2d91cf790a76eca1ca850b60ae2fb16208f314c706584a2b8ff86295af2736c0  tools/sealed_bench.py
acf6e29f2621dc2a729fdedf0e665aeb55617cca423ad8fabfed4632c4d7cea0  research/protocols/tekmerion-sealed.md
a4ca01d4479a1d338b0d904a19373d553df11fc5dd31afad0addd48095189e2c  research/axis-a/sealed-results.csv
2566cc146786a22edc0b748ba7bc54ea82b51236b724e045fa8ccaa4ce6ec5bb  tests/fixtures/sealed/manifest.json
c15ff98aa9670db7f9fcff4c64d212cca39c7d7d951e886856d95e164895bd2b  tests/fixtures/sealed/synthetic_compiler.py
```

## 8. What would be needed for a genuine evaluation

1. **External supplier.** Object bytes, approved specifications, statuses and validation
   proofs from a party other than the compiler developer, with the transfer recorded.
2. **Frozen engine.** A tagged, pushed binary whose digest is recorded before the run,
   which consumes the supplied object and specification rather than the benchmark tree,
   and which is not modified per target.
3. **Withheld proofs.** Validation proofs present before the run, hashed into the
   manifest, and unreachable from the construction working directory and every load
   path for the whole run.
4. **A real sealed family.** Targets not used to develop the engine, including wrong
   binaries and wrong specifications. A family whose proofs the developer has read is
   development data, not a sealed set.
5. **Independent adjudication.** A separate adjudicator or kernel run checks every
   emitted answer. `proved` from this harness is an emission event, not a correctness
   claim.
6. **A frozen result record.** Manifest, engine digest, freeze tag, environment, cap,
   resource use and CSV committed together; failures reported, not fixed by tuning.

## 9. Honest state

- The harness and protocol are built and tested.
- **The evaluation has not been run.**
- No real withheld family is included in this commit.
- The committed CSV is synthetic and is labelled as such in every row and in the
  protocol.
- No sealed result, no coverage number and no frontier claim is made here.
