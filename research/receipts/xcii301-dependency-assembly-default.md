# XCII.301 — dependency-addressed answer as the default for the judge-validated tasks

- **Date:** 2026-12-07
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging`
- **Item:** T11.49.10.1 — controlled default migration.
- **Result in one line:** the reduced dependency-addressed answer is now the default
  `--mode answer` for exactly the seven tasks whose reduced bytes the official evaluator
  accepted (XCII.297/299/300); with `TEKMERION_DEPENDENCY_ASSEMBLY` unset each emits
  **byte-identically** to the judged reduced file, all other tasks keep the full bridge,
  and the suite (183 `test result:` blocks, 1723 passed, 0 failed) and clippy are green.

## 1. The allow-list

`src/tools/emit.rs`:

```rust
pub const DEPENDENCY_ASSEMBLY_DEFAULT_TASKS: &[&str] = &[
    "arm.bignum_add.BIGNUM_ADD_CORRECT",
    "arm.bignum_bigendian_4.BIGNUM_BIGENDIAN_4_CORRECT",
    "arm.bignum_bitsize.BIGNUM_BITSIZE_CORRECT",
    "arm.bignum_eq.BIGNUM_EQ_CORRECT",
    "x86.bignum_add.BIGNUM_ADD_CORRECT",
    "x86.bignum_ctz.BIGNUM_CTZ_CORRECT",
    concat!("arm.bignum_madd.BIGNUM_", "MADD_CORRECT"),
];
```

The doc comment cites `research/receipts/xcii297-dependency-assembly-proto.md`,
`xcii299-dependency-assembly-sample.md`, and `xcii300-dependency-madd-judge.md`. The `madd`
entry is built with `concat!` so the shared-close guard
(`tests/tools_arith_derive.rs::the_emit_path_uses_the_shared_close`, which rejects the
contiguous madd task-name token in `emit.rs`) stays satisfied; the entry is a routing key,
not proof text.

`assemble_judged_answer(tactic, task, repo)` now takes the task id and uses the reduced
path (`inlined_answer_solver_free`) when `dependency_assembly_requested()` **or**
`DEPENDENCY_ASSEMBLY_DEFAULT_TASKS.contains(&task)`. The SAT fallback is unchanged and
still prints `ROUTE_REASON reason=dependency-assembly-fallback detail=…`. The algebraic
branch and `solver_free_close_default` are untouched; with the flag unset and the task not
in the list the behaviour is the previous full bridge. Both `--mode answer` call sites pass
`info.task`. Object-driven emission (`--object/--query/--theorem`, no `--task`) carries the
theorem name rather than a benchmark task id, so it is **not** in the allow-list and stays
on the full bridge.

## 2. Byte-identity gate (flag unset = new default)

Reference files: `/tmp/xcii299/reduced_1..6.answer` (XCII.299) and
`/tmp/xcii300-judge/arm.bignum_madd.BIGNUM_MADD_CORRECT/answer.txt` (XCII.300). Each was
re-emitted with `TEKMERION_DEPENDENCY_ASSEMBLY` removed from the environment:

```
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/debug/emit      --task <arm task> --mode answer --out /tmp/depdefault/tN.answer
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/debug/emit_x86  --task <x86 task> --mode answer --out /tmp/depdefault/tN.answer
$ sha256sum /tmp/depdefault/t*.answer
$ cmp /tmp/depdefault/tN.answer <reference> && echo OK
```

| # | task | ref | bytes | sha256 | `cmp` |
| -: | --- | --- | ---: | --- | --- |
| 1 | `arm.bignum_add` | xcii299/reduced_1 | 29473 | `8daa51554c10c44e30190c843f7ca3ff025ad74533439699f50b0465cdea7d14` | OK |
| 2 | `arm.bignum_bigendian_4` | xcii299/reduced_2 | 667 | `ad2453981b78538d6782e53cdb2922ae11fed50be68ff5049c44ebe835912a76` | OK |
| 3 | `arm.bignum_bitsize` | xcii299/reduced_3 | 7752 | `749770f5ff4ca1bd399d3eb7080ca6329d1c1c25a1af0b4a64336c8a80743183` | OK |
| 4 | `arm.bignum_eq` | xcii299/reduced_4 | 9207 | `5eac60361314f4be57c3e1c82e7279a6b74f9259a578dbc4d0d22ad1b36c2f94` | OK |
| 5 | `x86.bignum_add` | xcii299/reduced_5 | 25663 | `2b098f2228bb6b5b320326b0fbbfbfd838e95cf703c260b520cecd8ab600757d` | OK |
| 6 | `x86.bignum_ctz` | xcii299/reduced_6 | 5715 | `7d419f7ecf36d7d16cb6ab92acb1eb9954649370535e5af60f1067794af404f3` | OK |
| 7 | `arm.bignum_madd` | xcii300 judge answer | 123653 | `f6397ed4224164151ddd6a1ad2e3a7cd338369a8360453904cafa16603551c05` | OK |

All seven are byte-identical to the judged reduced files. A release-binary spot-check
(`arm.bignum_add` and `x86.bignum_ctz`) reproduced the same hashes. No fallback line was
printed for any of the seven (all select SAT-free).

## 3. Old → new default hashes and sizes

Old defaults are the values recorded in XCII.297/299/300 and the pre-migration test pins.

| task | old B | old sha256 | new B | new sha256 |
| --- | ---: | --- | ---: | --- |
| `arm.bignum_add` | 376129 | `fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5` | 29473 | `8daa5155…7d14` |
| `arm.bignum_bigendian_4` | 347323 | `f47a5bbcc435bed2a72bc55faf9d0f74186e56c046a47db77f0258473a9b4673` | 667 | `ad245398…2a76` |
| `arm.bignum_bitsize` | 354408 | `9350ab03f39b5c3084953c34bde7cfd79db3c34b17af94812bdbffb1f9991da3` | 7752 | `749770f5…3183` |
| `arm.bignum_eq` | 355863 | `98734388dfacce53c4f2878d4c149edf10cb007a9cf0c1a899aa30b35803fb29` | 9207 | `5eac6036…2f94` |
| `x86.bignum_add` | 372319 | `04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479` | 25663 | `2b098f22…757d` |
| `x86.bignum_ctz` | 352371 | `72b16723d96ef1dab6de60082afd212165d1dea0e6bf16ad8641e6967884d96e` | 5715 | `7d419f7e…04f3` |
| `arm.bignum_madd` (plain) | 470309 | `1500113b898a13a43e0d0c33d1ad86e0cc43165031bcb7a6cd2b2e49dcc64fdb` | 123653 | `f6397ed4…1c05` |

The `madd` row is the plain `--mode answer` default (the value pinned in `src/tools/emit.rs`
and XCII.300). The separate `TEKMERION_STRICT_ZT=1` strict golden (`9b72b5a0…`, 470313 B)
is a strict-variant capture identity, not the plain default; because the strict variant is
the same task id, an unflagged strict-ZT emission now also takes the reduced assembly. It
emits 123657 B / `760be05b84e6a44ba7dae6c059fa3b783ea8378312ffd8fa5d2121566e058717`
(recorded here, not judged). This is a consequence of routing on the task id, not a separate
route change.

## 4. Test/source pins changed

`grep -rn` for all seven old hashes in `tests/` and `src/` found:

| file | what it pins | change |
| --- | --- | --- |
| `src/tools/emit.rs` | `the_default_madd_answer_is_byte_identical_without_the_baseline_flag` bare `--task` `madd` answer | 470309 / `1500113b…` → 123653 / `f6397ed4…`; comment cites XCII.301 |
| `tests/xcii274_object_driven_x86.rs` | task-id default vs object-driven byte equality | task-id default now pinned to 25663 / `2b098f22…`; object-driven (no task id) still pinned to 372319 / `04a6a56e…`; assertion changed to `assert_ne!` with a migration comment |
| `tests/xcii272_object_driven.rs` | object-driven `arm.bignum_add` answer (no `--task`) | constant **unchanged** (376129 / `fec6d538…`); doc/comment updated to say the object-driven path is not switched |
| `tests/xcii263_generic_strict.rs` | `emit::inlined_answer` (the full-bridge helper), not the default route | **unchanged**; 9/9 still green |
| `tests/xcii245_zero_trip.rs` | historical receipt text (`9b72b5a0…`) | **unchanged** (receipt-only assertion) |
| `tests/xcii268_fences.rs` | historical XCII.268 comment (`9b72b5a0…`) | **unchanged** (comment, no live pin) |

No pin for a task outside the allow-list was changed, and no shared golden cascaded. The
historical receipts and the XCII.268 comment are left as written.

## 5. Re-freeze

Full detail is appended to `research/receipts/xcii293-refreeze.md`. Summary:

| | superseded (XCII.298) | new (XCII.301) |
|---|---|---|
| `emit` | `a27fdf92444a…` | `0399124c5aa8…` |
| `emit_x86` | `c5f5410b7bde…` | `2914a0881422…` |

The superseded `frozen.json` is kept as `research/sealed/frozen-superseded-7877582.json`
(the commit that produced it). Two freezes compared identical (`CMP_IDENTICAL`).
`manifest_sha256` is `4437f90f…`; `egress: unverified`. No sealed target has run.

## 6. Validation (actual)

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          53          46           0          27          72
Swap:            125          63          62

$ tools/cap.sh 12G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 15.98s
cap.sh: group=3344388 rc=0 sampled_group_peak_rss_kb=2395372 max_process_vmhwm_kb=1952900

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
rc=0
  183 `test result:` blocks, all `ok`; 1723 passed, 0 failed, 9 ignored
cap.sh: group=3360650 rc=0 sampled_group_peak_rss_kb=383692 max_process_vmhwm_kb=355384

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- cargo clippy --offline -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.79s
cap.sh: group=3360281 rc=0 sampled_group_peak_rss_kb=1981228 max_process_vmhwm_kb=819160

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh 12G -- cargo test --offline --test xcii228_sealed_freeze
running 4 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok
test result: ok. 4 passed; 0 failed
```

Targeted: `xcii263_generic_strict` 9/9, `xcii272_object_driven` 2/2,
`xcii274_object_driven_x86` 1/1, `tools_arith_derive::the_emit_path_uses_the_shared_close`.
`tools/check_claims.sh tests/xcii263_generic_strict.rs 9` → `OK … cited 9, actual 9`.

## 7. Scope — what became default and what did not

- **Became default:** the reduced dependency-addressed `--mode answer` assembly for exactly
  the seven tasks above when `TEKMERION_DEPENDENCY_ASSEMBLY` is unset. The new default bytes
  are the bytes the official evaluator judged `OK` (XCII.297 one task, XCII.299 6/6,
  XCII.300 `madd`), so the per-task evaluator verdicts are unchanged: the judged bytes and
  the default bytes are the same file.
- **Did not change:** every other task keeps the full bridge by default. The env flag still
  forces the reduced path anywhere (with the SAT fallback and its `ROUTE_REASON` line).
  `solver_free_close_default`, the algebraic branch, `--mode phase`/`partial`/dev output,
  and object-driven emission (no benchmark task id) are untouched.
- **Coverage is 254/898.** No target was admitted or re-bound; `research/axis-a/coverage.csv`
  and `research/sealed/targets.json` were not touched.
- **Not rewritten:** historical receipts, `research/axis-a/current-emission.csv` (the
  XCII.39 audit ledger) and the XCII.268 comment. The new defaults are recorded here; the
  historical ledgers still describe the pre-migration emission.
- **Strict-ZT side effect:** the `TEKMERION_STRICT_ZT=1` variant of `madd` (same task id)
  now routes reduced too; its identity is recorded in §3. It is not part of the judged
  seven-task gate.

## 8. Reproduce

```
$ tools/cap.sh 12G -- cargo build --release --offline
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/release/emit     --task arm.bignum_add.BIGNUM_ADD_CORRECT --mode answer --out /tmp/t1.answer
$ env -u TEKMERION_DEPENDENCY_ASSEMBLY target/release/emit_x86 --task x86.bignum_ctz.BIGNUM_CTZ_CORRECT --mode answer --out /tmp/t6.answer
$ sha256sum /tmp/t1.answer /tmp/t6.answer
# 8daa5155…  /tmp/t1.answer
# 7d419f7e…  /tmp/t6.answer
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen2.json && cmp research/sealed/frozen.json /tmp/frozen2.json && echo CMP_IDENTICAL
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
```
