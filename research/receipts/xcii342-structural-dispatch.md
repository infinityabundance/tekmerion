# XCII.342 — structural `muladd10` dispatch and the renaming gate (T11.54.3.1/.2)

Base commit: `a529470d11c953f3cad3b789982256145f24fb61` (`staging`). Read-only plan:
`research/receipts/xcii336-structural-dispatch-audit.md` §3–§5.

Scope of this receipt: remove the `x86.bignum_muladd10` task-name gate from `op_of`, keep the
route reachable from the object/specification, and extend the XCII.283 renaming property test
to `muladd10`. The decoder is **not** hardened here (T11.54.3.3 stays open); one shape negative
control was added to pin the existing stride check (T11.54.3.4 remains open for the rest).

## 0. Resource state (verbatim)

The host hovered at the gate. The first `free -g` sample was one GB under it; the immediately
following exact samples cleared 36 GiB, and all builds/tests ran with at least 36 GiB free.

```
$ free -g            # first sample, before any build
               total        used        free      shared  buff/cache   available
Mem:             125          89          25           0          11          35
$ awk '/MemAvailable/ {printf "%d kB (%.2f GiB)\n", $2, $2/1048576}' /proc/meminfo
37747108 kB (36.00 GiB)
38002720 kB (36.24 GiB)
37993556 kB (36.23 GiB)
...
$ free -g            # immediately before the full test run
               total        used        free      shared  buff/cache   available
Mem:             125          87          26           0          12          38
$ free -g            # at the freeze step
               total        used        free      shared  buff/cache   available
Mem:             125          81          19           0          25          44
```

Every build/test below ran through `tools/cap.sh 12G` with `-j 1`. No proof build was run;
`.bench/hol-light-stamp3` was not rebuilt.

## 1. The removed gate

`src/tools/emit.rs`, `op_of` (the block was at `a529470` lines 29573–29584):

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

It is deleted. `op_of` now admits only the `bignum_<op>_<family>` multi-word grammar; both
`x86.bignum_muladd10…` and `arm.bignum_muladd10…` return `Err`. The unit test that pinned the
old gate is rewritten as `the_task_registry_does_not_spell_the_single_object_operation`
(`src/tools/emit.rs`, `mod mul_slice_grammar_tests`).

## 2. The structural condition

The route is already selected inside `build_short` by the parsed conclusion plus the
fail-closed shape gate; `op` is not consulted there:

```rust
// build_short, src/tools/emit.rs
let Conclusion::VariableArith { form, .. } = &spec.conclusion else { … };
...
VarArith::MulAddConst => {
    if muladd_answer_requested() {
        let tactic = muladd_const_answer_tactic(arch, &spec, &exec, &plan, &steps, &regs, &query)?;
        ...
    }
}
```

`muladd_const_answer_tactic` requires `arch == "x86"` and
`arith_derive::decode_muladd_const_answer(steps).is_some()`, whose gate is
`decode_muladd_const(steps)` **and** `writes.len() == 1 && writes[0].index == plan.store_step`.
So the effective route condition is:

```
matches!(spec.conclusion, Conclusion::VariableArith { form: VarArith::MulAddConst, .. })
&& arch == "x86"
&& decode_muladd_const_answer(&steps).is_some()
```

with no task id read.

Three changes make that reachable without a task-id spelling and keep the token stable:

1. **Deferred token (`emit_x86`).** An `x86.*` task id that `op_of` does not admit is deferred
   (`ROUTE_REASON reason=deferred-op`); the token is derived later. A non-`x86.*` id still
   returns the original `op_of` error, so the sealed ARM id refuses at the registry.
2. **Object-derived token (`build_x86_with_spec`, short branch).** A deferred token is derived
   from the resolved artifact: `op_from_object(&obj).or_else(|| single_object_op(&obj))`. The
   new `SINGLE_OBJECT_OPS = ["muladd10"]` table is separate from `BIGNUM_OPS` and is consulted
   only after the x86 object is fixed, so `op_of` still cannot spell it.
3. **Ledger uses the derived token.** `write_certificate_ledger` is passed `&info.op`, not the
   pre-build local, so a deferred build records `x86.muladd10.<suffix>`.

`emit_arm` is unchanged: it never defers, so the ARM task path still refuses at `op_of`.

## 3. Emission and identity (verbatim)

```
$ target/debug/emit_x86 --task x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT \
    --mode answer --out /tmp/x342/by_task.answer
wrote /tmp/x342/by_task.answer mode=answer task=x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT entry=0 last=15 neg=false accumulate=[] bytes=5760
$ sha256sum /tmp/x342/by_task.answer
9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  /tmp/x342/by_task.answer
$ wc -c /tmp/x342/by_task.answer
5760 /tmp/x342/by_task.answer

$ target/debug/emit_x86 --object .bench/s2n-bignum/x86/generic/bignum_muladd10.o \
    --query /tmp/muladd10_query.txt --theorem BIGNUM_MULADD10_CORRECT --op muladd10 \
    --mode answer --out /tmp/x342/by_object.answer
wrote /tmp/x342/by_object.answer mode=answer task=BIGNUM_MULADD10_CORRECT entry=0 last=15 neg=false accumulate=[] bytes=5760
$ sha256sum /tmp/x342/by_object.answer
9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8  /tmp/x342/by_object.answer
$ cmp /tmp/x342/by_task.answer /tmp/x342/by_object.answer && echo IDENTICAL
IDENTICAL
```

The object-driven command with `--op` omitted still refuses
(`--op is required when --task is absent and the object stem does not name an operation`);
the brief's object-driven acceptance command supplies `--op muladd10`, and that is unchanged.

### Ledger ids (no id moved)

Both paths with `--certificates-out`:

```
task path:   x86.muladd10.arithmetic-close, .entry-base, .forward-fold,
             .backward-step, .exit-split, .zero-trip   (op=muladd10)
object path: x86.muladd10.arithmetic-close, .entry-base, .forward-fold,
             .backward-step, .exit-split, .zero-trip   (op=muladd10)
```

The obligation ids are identical because both derive the same `op = "muladd10"`. Only the
`task` field differs (`x86.bignum_muladd10…` vs the object-driven label
`BIGNUM_MULADD10_CORRECT`), and that field is not part of an obligation id. **No obligation id
moved**, so the committed XCII.323 observed ledgers (`research/sealed/dryrun/x86.bignum_muladd10.
{strict,noop}.observed.json`) remain current.

## 4. The four goldens (verbatim)

```
GOLDEN arm_add        bytes=29473  sha256=8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14
GOLDEN arm_madd       bytes=123653 sha256=f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05
GOLDEN x86_add        bytes=25663  sha256=2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d
GOLDEN x86_muladd10   bytes=5760   sha256=9c605873b86f462201373c4a5914325294245f44cecfb6f3e75938f19dbed3f8
```

All four match the XCII.323 acceptance set. No emitted byte changed.

## 5. The renaming gate and the negative controls

New test: `muladd10_route_is_reached_by_structure_not_by_task_name` in
`tests/xcii283_renaming.rs` (beside the XCII.283 add tests). Fixture:
`tests/fixtures/xcii342/muladd10_query.txt` (715 B, sha256
`1e66a3ea0d4d43eb85f51e54973406d9641c10fc7916be2002bafdce762d2acb`), copied verbatim from the
`x86.bignum_muladd10.BIGNUM_MULADD10_CORRECT` statement in `.bench/problems.json`. The x86
object is a live-bench input, so the test is exact when `.bench` is present and a no-op
otherwise (same convention as `the_x86_muladd10_object_decodes_if_the_bench_is_present`).

What it asserts:

1. a synthetic task id (`x86.bignum_muladd10_renamed.BIGNUM_MULADD10_CORRECT`) with the same
   object/spec reaches the route, classifies as `VarArith::MulAddConst`, and derives
   `op == "muladd10"` from the object;
2. the object-driven path with no task id produces the **same tactic bytes** as the explicit
   `--op muladd10` reference and the synthetic-task path;
3. the sealed ARM task id (`arm.bignum_muladd10…`) is refused by `emit::run_arm` before any
   build; and an addition query (different conclusion) classifies as `VarArith::Add`, never
   `MulAddConst`;
4. the decoder negatives still refuse: second destination store, unexpected/intervening memory
   write (both pre-existing), and the new `the_muladd_decoder_refuses_a_stride_mismatch`
   (load `*8`, store `*4`) in `src/tools/arith_derive/eliminate.rs`.

```
$ tools/cap.sh 12G -- cargo test --offline -j 1 --test xcii283_renaming
running 7 tests
test muladd10_route_is_reached_by_structure_not_by_task_name ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh 12G -- cargo test --offline -j 1 --lib muladd
running 11 tests
test the_muladd_decoder_refuses_a_stride_mismatch ... ok
test the_muladd_answer_gate_refuses_a_second_destination_store ... ok
test the_muladd_answer_gate_refuses_an_unexpected_memory_write ... ok
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 523 filtered out
```

Manual negatives (CLI):

```
$ target/debug/emit --task arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT --mode answer --out /tmp/x342/arm_sealed.answer
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT"
rc=1
$ target/debug/emit_x86 --task arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT --mode answer --out /tmp/x342/x86_armid.answer
not a bignum add/sub/neg/double/triple/half/sqr/mul/montmul/montsqr task: "arm.bignum_muladd10.BIGNUM_MULADD10_CORRECT"
rc=1
```

No file was written for either; the sealed target was not probed or emitted.

## 6. Tests and lint

```
$ tools/cap.sh 12G -- cargo test --offline -j 1
# rc=0; 183 `test result: ok` blocks; 0 failures
$ tools/cap.sh 12G -- cargo clippy --offline -j 1 --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 14.71s
# rc=0, clean
$ tools/cap.sh 12G -- cargo test --offline -j 1 --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## 7. Re-freeze (engine changed)

Both release binaries changed, so the XCII.341 pin was superseded and `frozen.json` regenerated
twice with `cmp`. Full detail is appended to `research/receipts/xcii293-refreeze.md` (XCII.342
section). Summary:

| | superseded (`a529470`) | new |
|---|---|---|
| `emit` | `ca19339a4e0d…` | `b5729e63a21b…` |
| `emit_x86` | `74c4119ba1d4…` | `c38690936ce0…` |

New `frozen.json` sha256 `7091491051246c6f548247429d94953185a014bf1d1d6e19df0b38b889fdc6db`;
`manifest_sha256` still `4437f90f…`; `egress: unverified`. The superseded file is
`research/sealed/frozen-superseded-a529470.json`
(`e8adfaba7b03d844c8c6ae52b1e2ac468df9f31a5c7eea5611ba0cfca6b1b32b`).

## 8. What changed, and what did not

Changed files:

- `src/tools/emit.rs` — gate removed; deferred/derived token; ledger uses `info.op`; unit test
  rewritten; `SINGLE_OBJECT_OPS`/`single_object_op` added.
- `tests/xcii283_renaming.rs` — new structural-route/renaming gate.
- `tests/fixtures/xcii342/muladd10_query.txt` — new statement fixture.
- `src/tools/arith_derive/eliminate.rs` — new stride-mismatch negative control.
- `research/sealed/frozen.json`, `research/sealed/frozen-superseded-a529470.json`,
  `research/receipts/xcii293-refreeze.md` — re-freeze.

Not changed: `tools/bridge.ml`; the x86 `madd` route; `BIGNUM_OPS`; any emitted answer byte;
any obligation id.

## 9. Honest limitations

- The decoder is **not** hardened. `decode_muladd_const` still accepts any positive stride when
  the load and store agree, and it does not check limb width, operand widths, loop-bound
  semantics, reaching definitions, implicit `mul` RAX/RDX semantics, or a typed multiplier
  comparison. T11.54.3.3 remains open; the stride-mismatch test only pins the store/load
  agreement that already existed.
- The ARM negative is a registry refusal, not a proof that no other path could construct the
  sealed target. `emit_arm` never defers, and `SINGLE_OBJECT_OPS` is consulted only inside the
  x86 short branch, so the task-id and object-derived x86 paths cannot reach it.
- The `muladd10` object is not a committed test fixture; the renaming gate runs only where the
  live `.bench` tree is present (it was present for the run above).
- `egress: unverified`, as every freeze section records.
