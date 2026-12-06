# XCII.228 — sealed engine freeze, query separation, withholding guard

- **Task:** T11.43.7 (XCII.228)
- **Date:** 2026-12-06
- **Branch:** `staging`
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Frozen manifest:** `4437f90f50a3da63f2cbb14eda5271525b4227666126eb151303b62ed0908605`

This receipt records the inputs of the freeze below from actual command
output. No upstream `.ml` proof was opened. No timestamps are written into
`frozen.json` or `queries.json`.

## Deliverables

| file | purpose |
|---|---|
| `tools/freeze_sealed_engine.py` | deterministic engine/library/dependency freeze → `research/sealed/frozen.json` |
| `tools/extract_sealed_queries.py` | per-target query status → `research/sealed/queries.json` (+ `research/sealed/queries/`) |
| `tools/sealed_guard.sh` | POSIX `sh` withholding guard with `--self-test` |
| `tests/xcii228_sealed_freeze.rs` | the four pinning tests |
| `tekmerion-discovery-001/PROTOCOL.md` | appended normative section (append only) |

## Resources at run time

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          58          40           0          26          66
Swap:            125          35          90

$ cat /proc/pressure/memory
some avg10=0.00 avg60=0.00 avg300=0.02 total=1130879306
full avg10=0.00 avg60=0.00 avg300=0.01 total=1118512740
```

Available memory was well above 3× the 12 GB proof cap; no proof build was run.
Hashing only. The test target was run through `tools/cap.sh`:

```
cap.sh: group=3409922 rc=0 sampled_group_peak_rss_kb=45852 max_process_vmhwm_kb=26696
```

## A. Engine freeze

```
$ python3 tools/freeze_sealed_engine.py
freeze_sealed_engine: wrote /mnt/1tb_kingston/Tekmerion/research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
```

`frozen.json` records, from files and command output:

- engine binaries at the `release` profile (both present, so no `debug` fallback):
  `target/release/emit` (4038672 bytes),
  `target/release/emit_x86` (3894976 bytes);
- `Cargo.lock` (2392 bytes) and the 11-package closure parsed from it, including
  `sha2 0.10.9` and the root `tekmerion 0.4.1`;
- the three kernel library scripts (`tools/madd_prelude_check.ml`,
  `tools/mul_forms_check.ml`, `tools/telescope_check.ml`);
- the stamped HOL entry point `.bench/hol-light-stamp3/hol.sh`, `hol_lib.cmxa`,
  and the capture prelude/defs `.bench/xcii34/gen/x25_prelude_{arm,x86}.{cmx,cmi,o}`
  and `x25_defs.{cmi,cmx,ml,o}`;
- Rust: `rustc 1.98.0 (88d9e12ae 2026-08-18)`;
- OCaml from the stamp: `5.4.0`
  (`.bench/hol-light-stamp3/_opam/bin/ocamlc -version`);
- `egress: unverified`.

Note: `x25_defs.ml` is the generated capture defs file under
`.bench/xcii34/gen/`, not an upstream target proof. It is hashed because the
brief names `x25_defs.*`; it is a generated artefact, not a proof body.

Determinism was checked byte-for-byte:

```
=== determinism (a vs b) ===
identical
=== determinism (a vs committed) ===
identical to committed
```

## B. Query separation

```
$ python3 tools/extract_sealed_queries.py
extract_sealed_queries: wrote /mnt/1tb_kingston/Tekmerion/research/sealed/queries.json (extracted=0, absent=12, targets=12)
```

The retrieval pattern is `.bench/*/<task>/query.txt` (e.g. the retrieved
`arm.bignum_madd` query at
`.bench/xcii152-madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt`). None of
the 12 sealed tasks has a retrieved query locally, so **all 12 are `absent`**:

```
ABSENT    arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT
ABSENT    arm.bignum_cdiv_exact.BIGNUM_CDIV_EXACT_CORRECT
ABSENT    arm.bignum_divmod10.BIGNUM_DIVMOD10_CORRECT
ABSENT    arm.bignum_ksqr_16_32.BIGNUM_KSQR_16_32_CORRECT
ABSENT    arm.bignum_montifier.BIGNUM_MONTIFIER_CORRECT
ABSENT    arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT
ABSENT    x86.bignum_cdiv.BIGNUM_CDIV_CORRECT
ABSENT    x86.bignum_cmnegadd.BIGNUM_CMNEGADD_CORRECT
ABSENT    x86.bignum_cmod.BIGNUM_CMOD_CORRECT
ABSENT    x86.bignum_kmul_16_32.BIGNUM_KMUL_16_32_CORRECT
ABSENT    x86.bignum_modexp.BIGNUM_MODEXP_CORRECT
ABSENT    x86.bignum_montredc.BIGNUM_MONTREDC_CORRECT
```

Each `absent` entry carries the exact reason
`not retrieved locally; requires the benchmark retrieval step, not the upstream .ml`.
The query was **not** reconstructed from any proof. `queries.json` records the
rule string and no `extracted` entry points at a `.ml`.

## C. Withholding guard

Self-test (three synthetic cases) passes:

```
$ sh tools/sealed_guard.sh --self-test
sealed_guard: self-test ok object-ok verdict=allow
sealed_guard: self-test ok ml-object verdict=refuse
sealed_guard: self-test ok proof-lemmas verdict=refuse
sealed_guard: self-test verdict=pass cases=3
rc=0
```

Direct checks on a real target:

```
--- allow: object only ---
sealed_guard: task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT verdict=allow reason=object_o lemmas_ok query_ok; egress: unverified
rc=0
--- refuse: ml as object ---
sealed_guard: task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT verdict=refuse reason=object_is_ml
rc=1
--- refuse: proof as lemmas ---
sealed_guard: task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT verdict=refuse reason=lemmas_is_ml:.bench/s2n-bignum/arm/proofs/bignum_amontredc.ml
rc=1
--- refuse: query outside ---
sealed_guard: task=arm.bignum_amontredc.BIGNUM_AMONTREDC_CORRECT verdict=refuse reason=query_outside_sealed_queries
rc=1
```

Egress is recorded as `unverified` on the allow line: the guard is lexical and
cannot enforce where bytes are sent.

## Tests

```
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
    Finished `test` profile [optimized + debuginfo] target(s) in 1.44s
     Running tests/xcii228_sealed_freeze.rs (target/debug/deps/xcii228_sealed_freeze-b212c1d58fbb1557)

running 4 tests
test queries_are_never_taken_from_the_proof ... ok
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.38s

cap.sh: group=3409922 rc=0 sampled_group_peak_rss_kb=45852 max_process_vmhwm_kb=26696
```

## Digests of the new files

```
0122088d6bccc698bd31e6c385ca34d9400a2d2e2eafc2063f88d9c96627d215  research/sealed/frozen.json
5d5bc746ca4680734258b89fd195597f22b643a40040d73c8127eb61f7fbed7f  research/sealed/queries.json
e3a5078ea0294129a2f90b63df542bfee3abe52e41315131fb8e04064927a5db  tools/freeze_sealed_engine.py
9330dffaee2d6a8d39f03c1f57772c777222950a424535e2ad783c2b382a8686  tools/extract_sealed_queries.py
bc6c36edecc397c92e4385f713578cdf3993c8c88744b9e31cef388b57431ec9  tools/sealed_guard.sh
48ac41498f973400a0a33e593f8b2d612b1e167ebec0787b4ce3a0074b45275c  tests/xcii228_sealed_freeze.rs
```

## git status

```
$ git --no-pager status --short
 M tekmerion-discovery-001/PROTOCOL.md
?? research/sealed/frozen.json
?? research/sealed/queries.json
?? tests/xcii228_sealed_freeze.rs
?? tools/extract_sealed_queries.py
?? tools/freeze_sealed_engine.py
?? tools/sealed_guard.sh
```

Not touched: source code, `targets.json`, `strata.json`, `coverage.csv`,
`TODO.md`, the upstream proofs, `.bench/s2n-bignum-bench`. No branch was
created, nothing was committed or pushed (the orchestrator commits).
