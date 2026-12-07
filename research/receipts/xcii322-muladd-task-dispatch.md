# XCII.322 — task-id dispatch for the x86 `muladd10` route

- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` (no branch created; HEAD `0c75301` at start).
- **Target:** the development-exposed analogue `x86.bignum_muladd10` only. **No sealed
  target was run.** In particular the sealed ARM `muladd10` was **not** probed or emitted.
- **Status:** `--task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT --mode answer` now reaches
  the `MulAddConst` close and emits **byte-identical** to the XCII.321 judged artifact
  (`9c605873…`, 5,760 B). The ARM task id still refuses.

## 1. The change

`src/tools/emit.rs`, `op_of`:

```rust
// XCII.322: `bignum_muladd10` is a single object with no `_<family>` infix,
// so the `bignum_<op>_<family>` grammar below cannot spell it.  Admit the
// token only through the exposed x86 analogue's task id: the sealed ARM
// target (`arm.bignum_muladd10...`) must stay unconstructible through this
// task registry path, so the prefix is `x86.` and never a global op token.
if let Some(rest) = task.strip_prefix("x86.") {
    if let Some(after) = rest.strip_prefix("bignum_muladd10") {
        if matches!(after.as_bytes().first(), Some(b'_') | Some(b'.')) {
            return Ok("muladd10".to_string());
        }
    }
}
```

The token is returned before the `BIGNUM_OPS` scan and only for a task that begins with
`x86.`. `muladd10` was **not** added to `BIGNUM_OPS`, so `op_from_object` and the ARM task
grammar are unchanged. With the token admitted, `parse_short_spec` already classifies the
`bignum_muladd10` postcondition as `VarArith::MulAddConst`, and `build_short` resolves the
object from the query's `bignum_muladd10_tmc` decl (`word_object`), exactly as the
object-driven path did. No emission text changed.

## 2. Byte identity with the judged artifact

```
$ target/debug/emit_x86 --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
      --mode answer --out /tmp/t321.ans
ROUTE_REASON reason=variable-arith form=muladd_const phases=1 direction=up counter=R8 \
  head=0x11 test=0x29 ret=0x31
ROUTE_REASON reason=principal-loop principal=0 head=0x11 tail=0x2c test=0x29 counter=R8 \
  direction=up carry=RDX:adc(["RCX", "RDX"]) nested=[]
ROUTE_REASON reason=phase-detail idx=0 head=0x11 tail=0x2c test=0x29 counter=R8 dir=up \
  loads=1 base=None
ROUTE_REASON reason=multitail-exits form=muladd_const stated=0x31 decoded=0x31
ROUTE_REASON reason=muladd_const-partial counter=R8 base=RSI stride=8 multiplier=10 \
  mult_reg=R9 carry=RCX addend=RDX result_reg=RAX exit=0x31 head=0x11 test=0x29 ...
PARTIAL_CLOSED form=muladd_const ...
ANSWER_CLOSED form=muladd_const counter=R8 base=RSI stride=8 multiplier=10 mult_reg=R9 \
  carry=RCX addend=RDX result_reg=RAX writes=1
wrote /tmp/t321.ans mode=answer task=x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
  entry=0 last=15 neg=false accumulate=[] bytes=5760
# rc=0

$ sha256sum /tmp/t321.ans
9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  /tmp/t321.ans
$ wc -c /tmp/t321.ans
5760 /tmp/t321.ans
$ cmp /tmp/t321.ans /tmp/xm10.answer && echo BYTE_IDENTICAL
BYTE_IDENTICAL
```

`/tmp/xm10.answer` was re-emitted from the XCII.321 object-driven command
(`--object …/bignum_muladd10.o --query … --theorem BIGNUM_MULADD10_CORRECT --op muladd10
--mode answer`) and is the same `9c605873…` / 5,760 B. The task-id path is byte-identical
to it; only the `wrote … task=` label differs (the benchmark id instead of the theorem).

## 3. ARM refusal

```
$ target/debug/emit --task arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT --mode answer \
      --out /tmp/arm-t321.ans
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: \
  "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT"
# rc=1
```

No artifact is written. `op_of("arm.bignum_muladd10…")` is `Err` (the `x86.` gate does not
match), and a unit test asserts that it does not yield `muladd10`.

## 4. Provenance-token re-emission

`target/debug/provenance_tokens` re-emits by `--task`, so the new acceptance is now
reproducible from its task id. A one-entry audit and one-row coverage file were used:

```
$ target/debug/provenance_tokens --audit /tmp/t321-audit.json \
    --coverage /tmp/t321-coverage.csv --bench .bench/s2n-bignum \
    --emit-dir /tmp/t321-emit --extra /tmp/t321-extra.txt --out /tmp/t321-prov.csv
… wrote /tmp/t321-emit/x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT.txt mode=answer \
  task=x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT … bytes=5760
tasks=1
audit_entries=1
audit_sha_mismatches=0 []
# rc=0

$ cat /tmp/t321-prov.csv
task,arch,ledger,body_tokens,token_run,token_coverage,token_lcs,lcs_coverage,provenance,answer_sha256,audit_sha_match
x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT,x86,structural,609,201,0.330049,438,0.719212,structural,9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8,match
```

The measurement is exactly the XCII.321 values: `body_tokens 609`, `token_run 201`,
`token_coverage 0.330049`, `token_lcs 438`, `lcs_coverage 0.719212`, class **structural**,
answer sha `9c605873…`, audit sha match. No recorded provenance was changed without this
measurement.

## 5. Tests and goldens

New unit test in `src/tools/emit.rs`:

- `muladd10_is_admitted_only_through_the_x86_task_id`: asserts
  `op_of("x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT") == Ok("muladd10")`, and that
  `op_of("arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT")` is `Err` and not `Ok("muladd10")`.

The existing `muladd_const` decoder tests (`arith_derive::eliminate`, XCII.318) and the
`sealed_muladd10_classifies_as_muladd_const` classifier test are untouched and green.

```
$ tools/cap.sh 12G -- cargo build --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.69s
cap.sh: group=951660 rc=0 sampled_group_peak_rss_kb=6385604 max_process_vmhwm_kb=1489668
$ tools/cap.sh 12G -- cargo test --offline
    # 183 "test result: ok" blocks; 0 FAILED; 1746 passed
cap.sh: group=957026 rc=0 sampled_group_peak_rss_kb=10037944 max_process_vmhwm_kb=2850780
$ tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.39s
cap.sh: group=1001872 rc=0 sampled_group_peak_rss_kb=1988832 max_process_vmhwm_kb=885856
```

All existing goldens are byte-identical: the change only adds an x86-gated token in
`op_of` and edits no emission text. The default ARM/x86 add/sub/neg/madd answers are
unchanged (`the_default_madd_answer_is_byte_identical_without_the_baseline_flag` and the
full suite are green).

`free -g` before the final builds: available 47 (debug) and 45 (release). No cap fired; no
OOM.

## 6. Sealed-engine re-freeze

Coverage/ledger files did not change in this task, so `manifest_sha256` is unchanged. The
release engine was rebuilt at the XCII.322 tree and frozen twice, `cmp`-identical. The
superseded freeze is preserved as `research/sealed/frozen-superseded-0c75301.json`
(sha256 `7d6ba8bb5ae0252e42edf13e830f60edfd148920ad233046f69b6ab4207ef83b`, carrying the
XCII.321 binaries `c727eff8…` / `bcacec60…`).

| binary | sha256 | bytes |
| --- | --- | ---: |
| `emit` | `c6fe646e008e8064c7bc01000296571dec2f5c12365060cb510fd3a2066326dc` | 5,417,256 |
| `emit_x86` | `61c6a05fcf7765ba81528cc5fba6521405b6acd2e58b6302f3f761b247e565c8` | 5,274,064 |

`frozen.json` sha256 is `5b069cff7798b1d4037baaa4a25cef62b017c2dd8c8749bf634c8ff13a238f17`;
`manifest_sha256` is `4437f90f…`; `egress: unverified`. The re-freeze section is appended
to `research/receipts/xcii293-refreeze.md`. Freeze test:

```
$ tools/check_claims.sh tests/xcii228_sealed_freeze.rs 4
check_claims: OK tests/xcii228_sealed_freeze.rs: cited 4, actual 4
$ tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
running 4 tests … test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
cap.sh: group=1003025 rc=0 sampled_group_peak_rss_kb=25948 max_process_vmhwm_kb=26476
```

## 7. Scope

- **Exposed analogue only.** `x86.bignum_muladd10`; no sealed target was run, and the
  sealed ARM `muladd10` was not probed. The ARM task id refuses.
- **No sealed probe and no manifest change.** The frozen target selection
  (`research/sealed/targets.json`, `4437f90f…`) is unchanged.
- **No other route changed.** `muladd10` is not a global op token; `op_from_object` and
  the ARM task grammar are untouched. All other emitted answers and goldens are unchanged.
- **In-sample.** The task is the development analogue for a sealed shape; this change adds
  task-id reachability, not independent synthesis, and changes no judged artifact.
