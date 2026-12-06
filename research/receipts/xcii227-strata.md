# XCII.227 — pre-register the sealed pilot's difficulty strata (T11.43.3)

**Status: done.** The 12 frozen targets are classified from object code only and
each stratum carries a pre-registered expected outcome. The pilot has **not**
been run. The expected outcomes are **predictions**, not claims.

Branch `staging`, base HEAD `ab13170`. Nothing was committed or pushed.

Files written (new):

- `tools/classify_sealed_targets.py`
- `research/sealed/strata.json`
- `research/sealed/STRATA.md`
- `tests/xcii227_strata.rs` (5 tests)
- this receipt

Nothing else was edited. In particular `research/sealed/targets.json`, source
code, other tests, `coverage.csv`, `TODO.md`, the upstream proofs, and
`.bench/s2n-bignum-bench` were not touched. The target set is unchanged.

## 1. Contamination rule and attestation

In this local clone the machine code is embedded in the upstream proof `.ml`
files, so opening one counts as taint. **No `.ml` file was opened, parsed or
read.** Classification ran on the `.o` objects named in the frozen manifest:

```
llvm-objdump -d --no-show-raw-insn <object>
```

GNU `objdump` cannot decode the AArch64 objects on this host:

```
$ objdump -d .bench/s2n-bignum/arm/generic/bignum_amontredc.o
.bench/s2n-bignum/arm/generic/bignum_amontredc.o:     file format elf64-little
objdump: can't disassemble for architecture UNKNOWN!
```

so `llvm-objdump` (LLVM version 23.1.5) was used for both architectures. Each
object was SHA-256 hashed and compared with `targets.json` before disassembly; a
mismatch is a hard error. `strata.json` records
`object_code_only: true`, `upstream_proofs_opened: false`,
`upstream_spec_content_read: false`.

## 2. Manifest and outputs

```
$ sha256sum research/sealed/targets.json research/sealed/strata.json
4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605  research/sealed/targets.json
9250e4d4bd7580cba003df1680bb8d822376addeb2938602f01484333b94192d  research/sealed/strata.json
```

The manifest digest is the frozen `4437f90f…` selection hash. The classifier
refuses to run if the manifest no longer starts with that prefix.

Determinism (two fresh runs and the committed file):

```
$ python3 tools/classify_sealed_targets.py --out /tmp/x227-a.json
$ python3 tools/classify_sealed_targets.py --out /tmp/x227-b.json
$ cmp -s /tmp/x227-a.json /tmp/x227-b.json && echo same
same
$ cmp -s /tmp/x227-a.json research/sealed/strata.json && echo same
same
```

## 3. Classification (actual script output)

```
$ python3 tools/classify_sealed_targets.py
wrote research/sealed/strata.json
stratum counts: S1=0, S2=3, S3=7, S4=2
  S3 Residual arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT (nested_loop, n=77, loops=5, nested=1, calls=0)
  S2 Residual arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT (single_loop, n=47, loops=1, nested=0, calls=0)
  S2 Residual arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT (single_loop, n=19, loops=1, nested=0, calls=0)
  S4 Refuse   arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT (call_heavy, n=541, loops=0, nested=0, calls=3)
  S3 Residual arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT (nested_loop, n=243, loops=20, nested=4, calls=0)
  S2 Residual arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT (single_loop, n=16, loops=1, nested=0, calls=0)
  S3 Residual x86.bignum_cdiv.BIGNUM_CDIV_CORRECT (multiple_loops, n=178, loops=2, nested=0, calls=0)
  S3 Residual x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT (multiple_loops, n=48, loops=2, nested=0, calls=0)
  S3 Residual x86.bignum_cmod.BIGNUM_CMOD_CORRECT (single_loop, n=107, loops=1, nested=0, calls=0)
  S3 Residual x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT (straight_line, n=936, loops=0, nested=0, calls=0)
  S4 Refuse   x86.bignum_modexp.BIGNUM_MODEXP_CORRECT (call_heavy, n=524, loops=28, nested=6, calls=8)
  S3 Residual x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT (nested_loop, n=121, loops=6, nested=1, calls=0)
```

Stratum counts: **S1 = 0, S2 = 3, S3 = 7, S4 = 2.** No target's disassembly was
unreadable; all 12 objects decoded and all 12 object digests matched the
manifest.

Because `S1` is empty, the pre-registration predicts **zero `Close` outcomes**.
A 0/12 result is the expected baseline; a `Close` anywhere is the informative
event. `STRATA.md` states this, and states that the expected outcomes are
predictions.

## 4. Tests

Command, verbatim:

```
tools/cap.sh --timeout 1500 12G -- cargo test --offline --test xcii227_strata
```

Output (verbatim, final passing run):

```
running 5 tests
test no_target_is_expected_to_close_unconditionally_without_a_rationale ... ok
test the_attestation_is_present ... ok
test the_manifest_hash_matches ... ok
test every_frozen_target_has_a_stratum ... ok
test the_classification_is_deterministic ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
```

`cap.sh` lines, verbatim (the first passing run, then a final verification run):

```
cap.sh: group=3394978 rc=0 sampled_group_peak_rss_kb=47656 max_process_vmhwm_kb=26780
cap.sh: group=3395457 rc=0 sampled_group_peak_rss_kb=26572 max_process_vmhwm_kb=26572
```

An earlier run of the same command failed only because `strata.json` had been
generated before a wording edit to the classifier. Regenerating the file (and
verifying it byte-for-byte against a fresh run) made the determinism test pass;
the failure is recorded here rather than hidden.

The five tests check: (1) all 12 frozen tasks have a stratum and the task-id sets
are equal; (2) the recorded manifest hash equals the current `targets.json`
digest and the frozen prefix; (3) two classifier runs are byte-identical to each
other and to the committed file; (4) every expected outcome has a substantive
rationale; (5) the attestation is present and states object-code-only with no
upstream proof opened.

## 5. Resources (`AGENTS.md` §7a)

Pre-run `free -g` (available **66 GB**; cap **12G**, and `66 >= 3 × 12`):

```
               total        used        free      shared  buff/cache   available
Mem:             125          58          41           0          25          66
Swap:            125          35          90
```

Pre-run `/proc/pressure/memory`:

```
some avg10=0.00 avg60=0.00 avg300=0.08 total=1130878334
full avg10=0.00 avg60=0.00 avg300=0.07 total=1118511829
```

Post-run `free -g` (available **66 GB**):

```
               total        used        free      shared  buff/cache   available
Mem:             125          59          40           0          25          66
Swap:            125          35          90
```

Post-run `/proc/pressure/memory`:

```
some avg10=0.00 avg60=0.00 avg300=0.08 total=1130878335
full avg10=0.00 avg60=0.00 avg300=0.07 total=1118511830
```

No proof build, no network access, and no more than one capped command at a time.
The classifier only invokes `llvm-objdump` on 12 small objects.

## 6. `git status` after the work

```
$ git --no-optional-locks status --short
?? research/sealed/STRATA.md
?? research/sealed/strata.json
?? tests/xcii227_strata.rs
?? tools/classify_sealed_targets.py
```

`?? research/receipts/xcii227-strata.md` is this receipt (created after the
status snapshot above). Branch `staging`, HEAD `ab13170`. Nothing committed or
pushed.

## 7. Limitations stated plainly

- The classifier is a structural heuristic over `llvm-objdump` output, not a
  proof. It counts candidate loops and register-bound comparisons; it does not
  prove any loop invariant.
- `parameter_length_heuristic` says a bound traces to an ABI argument register
  at entry; it does **not** assert which argument is the length. One call-heavy
  target (`x86.bignum_modexp`) records `unknown` because its inlined helper
  counters were not traced back to arguments in this pass.
- `S3` folds nested loops, multiple disjoint loops, and large straight-line
  bodies (≥ 100 instructions). `x86.bignum_cmod` is a single loop but lands in
  `S3` on size; `x86.bignum_kmul_16_32` is straight-line but large.
- `TODO.md` T11.43.3.1 says "using Tekmerion's own decoder". This pass uses
  `llvm-objdump` on the objects, as the task brief specifies, because the
  in-repo decoder consumes disassembly text and no decoder binary/build was in
  scope. The classification is therefore external-decoder-based; it never reads
  the upstream `.ml` proofs.
- The pre-registration is not a claim about the engine. It exists so a 0/12
  cannot be reframed after the run.
