# XCII.375 / T11.65.1 — restore the three red integrity tests

Scope: branch `staging`. Three tests that enforce checker independence, the sealed
freeze and the fail-open lint were red at `ded8d98`. This receipt records, per test,
the failure as it occurred, the commit that introduced it, the root cause, the fix,
and the verbatim pass line afterwards. It is a new, append-only receipt; no earlier
receipt is edited.

Allocating commands ran one at a time through `tools/cap.sh 8G` (cargo); no HOL
proof was started.

Resource record before the first run:

```
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          27          53           0          45          98
Swap:            125          38          86
$ df -h /mnt/1tb_kingston
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme1n1p1  1.3T  1.2T  114G  91% /mnt/1tb_kingston
```

98 GB available ≥ 3 × 8 GiB; 114 GB free > the 3 GB floor.

---

## 1. `tests/checker_independence.rs` — `checker_independence`

### 1.1 Failure (verbatim)

```
running 4 tests
test the_facade_declares_the_checker_and_its_basis ... ok
test the_checker_source_never_names_an_inference_module ... ok
test the_checker_only_imports_expr_and_exact_int ... FAILED
test the_module_graph_has_no_path_from_the_checker_to_the_inference_engine ... ok

failures:

---- the_checker_only_imports_expr_and_exact_int stdout ----

thread 'the_checker_only_imports_expr_and_exact_int' (2040634) panicked at tests/checker_independence.rs:105:5:
check.rs imports {"certification", "expr"}; only {"exact_int", "expr"} are allowed
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

failures:
    the_checker_only_imports_expr_and_exact_int

test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

### 1.2 Introducing commit

The checker first imported the certificate vocabulary at `690974d` (T11.60.7):

```
$ git --no-pager log --format='%h %ci %s' -S'use super::certification' -- src/tools/arith_derive/check.rs
690974d 2026-12-08 16:56:21 +0000 T11.60.7: distinguish derived candidate, certified derivation and admitted theorem

$ git --no-pager show 690974d -- src/tools/arith_derive/check.rs | grep -n '^[+-].*certification' | head
15:+use super::certification::{CertificationLevel, CertificationWitness};
```

`4bcb043` (T11.61.1) reformatted that import to the multiline form and `b0e7b1d`
(T11.63.2) extended its item list; neither changed the dependency, which `690974d`
introduced.

### 1.3 Root cause

The allowlist in `the_checker_only_imports_expr_and_exact_int` was a snapshot of the
module split's basis (`expr`, `exact_int`). T11.60.7 added the witness types the
checker mints when a candidate is promoted, so `check.rs` legitimately imports
`super::certification`. That module is not part of the inference engine: its only
`use super::` edge is `super::expr` (plus `crate::tools::sha256`), and
`the_module_graph_has_no_path_from_the_checker_to_the_inference_engine` confirms no
path from the checker to `lift`/`sum`/`defect`/`eliminate`.

There was a second, latent gap: the graph walk's source map did not contain
`certification`, so the walk stopped when it reached it. A future
`certification -> lift` edge would therefore have escaped the graph test.

### 1.4 Fix

- The allowed basis now names the actual, non-inference dependency set:
  `expr`, `exact_int`, `certification`, with the reason recorded at the site.
- `CERTIFICATION` is included in the module-graph source map, so the independence
  check now traverses `certification` transitively instead of stopping at it. This
  strengthens the guarantee; no assertion was removed, skipped or loosened.
- The module doc in `src/tools/arith_derive/check.rs` now names `super::certification`
  alongside `super::expr`, matching the code.

### 1.5 Pass (verbatim)

```
running 4 tests
test the_checker_only_imports_expr_and_exact_int ... ok
test the_facade_declares_the_checker_and_its_basis ... ok
test the_checker_source_never_names_an_inference_module ... ok
test the_module_graph_has_no_path_from_the_checker_to_the_inference_engine ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

---

## 2. `tests/xcii228_sealed_freeze.rs` — `xcii228_sealed_freeze`

### 2.1 Failure (verbatim header and result)

`the_freeze_is_deterministic` runs `tools/freeze_sealed_engine.py` twice into a
temporary directory and compares both files with the committed
`research/sealed/frozen.json`. It failed at the committed-file comparison:

```
thread 'the_freeze_is_deterministic' (2040725) panicked at tests/xcii228_sealed_freeze.rs:144:5:
assertion `left == right` failed: the freezer must reproduce the committed frozen.json byte for byte
```

The assertion prints both files as decimal byte arrays. They differ only in the two
`engine_binaries` records, decoded here from that output:

| record | regenerated (`left`) | committed (`right`) |
|---|---|---|
| `emit` bytes | 5805728 | 5812896 |
| `emit` sha256 | `b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8` | `87daeb60d0db6e9722ac6d981e0bbf9284e0345a075da1fe58c3f70378487401` |
| `emit_x86` bytes | 5685688 | 5669528 |
| `emit_x86` sha256 | `1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6` | `51de3fcd03d0df69fa1fe56346038437d9f4422d3e24f071fd32a8b41364b9f7` |

```
test result: FAILED. 3 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
```

### 2.2 Introducing commit

The engine bytes moved at `ca05010` (T11.64.5b):

```
$ git --no-pager log --format='%h %ci %s' -3 -- src/tools/emit.rs
ca05010 2026-12-09 04:35:45 +0000 T11.64.5b: accept the whole-body Go specification dialect in the emitter
60141a7 2026-12-09 02:45:12 +0000 T11.63.5: add a generic x86 branch-resolution obligation and resolve madd s13
420157a 2026-12-08 22:49:25 +0000 T11.61.6: fix the x86 zero-trip step count and close the p=0 branch directly
```

That commit added 743 lines to `src/tools/emit.rs`. The release engine was rebuilt
at `2026-12-09 04:35:11`; `research/sealed/frozen.json` (committed at `2ef46a8`) still
pinned the engine built at `8b6ffa5` before the emitter change. The drift was already
recorded in `research/receipts/xcii372-go-spec-dialect.md` §7:

> The engine bytes have changed: `target/release/emit_x86` is now `1f21c6d6…` (was the
> frozen `51de3fcd…`). `research/sealed/frozen.json` still pins `51de3fcd…` and
> `87daeb60…`, so the descriptor **no longer authenticates the release binaries** and
> the recorded freeze is stale. This change is a `src/**` edit made after the freeze
> stamp; the freeze must be re-minted (by the XCII.370 procedure, under a recorded
> decision) before T11.64.5 can run.

### 2.3 Root cause

The trusted base legitimately moved: a recorded emitter change added the whole-body Go
specification dialect, and the release engine was rebuilt from it. The deterministic
freeze test requires the committed descriptor to equal what the recorded producer
writes from the current release engine. `frozen.json` had not been re-minted after
`ca05010`, so the test was red. This is case (b) of the brief: re-record a pinned
expectation because the trusted base moved, not a code regression to revert.

### 2.4 Freeze re-mint decision record (XCII.370 procedure)

Decision: **re-mint `research/sealed/frozen.json` at the current tree**, archive the
superseded descriptor byte for byte, and keep older sealed results bound to the
archived descriptor. `src/tools/emit.rs` is not reverted: the Go dialect work is a
recorded feature (`xcii372`). The descriptor was produced only by the recorded
producer; it was not hand-edited. The manifest digest and dependency closure are
unchanged.

Step 1 — confirm the release build is current at HEAD (nothing to rebuild):

```
$ tools/cap.sh 8G -- cargo build --release --offline
    Finished `release` profile [optimized] target(s) in 0.00s
cap.sh: group=2041025 rc=0 sampled_group_peak_rss_mb=0 max_process_vmhwm_kb=0
$ sha256sum target/release/emit target/release/emit_x86
b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8  target/release/emit
1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6  target/release/emit_x86
```

Step 2 — archive the current descriptor under the commit at which it was current
(`2ef46a8`, verified by rehashing the committed file at that commit):

```
$ git --no-pager show 2ef46a8:research/sealed/frozen.json | sha256sum
2ca89b1ce6d402937d997df9e38b71e0fc1c2d15d86b61ed0ca99aba808f4d8c  -
$ cp research/sealed/frozen.json research/sealed/frozen-superseded-2ef46a8.json
$ cmp research/sealed/frozen.json research/sealed/frozen-superseded-2ef46a8.json && echo IDENTICAL
IDENTICAL
$ sha256sum research/sealed/frozen-superseded-2ef46a8.json
2ca89b1ce6d402937d997df9e38b71e0fc1c2d15d86b61ed0ca99aba808f4d8c  research/sealed/frozen-superseded-2ef46a8.json
```

Step 3 — mint twice and compare (the producer is deterministic):

```
$ python3 tools/freeze_sealed_engine.py --out research/sealed/frozen.json
freeze_sealed_engine: wrote research/sealed/frozen.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ python3 tools/freeze_sealed_engine.py --out /tmp/frozen-regen-t1165.json
freeze_sealed_engine: wrote /tmp/frozen-regen-t1165.json (engine=emit@release, emit_x86@release, dependencies=11, ocaml=5.4.0)
$ cmp research/sealed/frozen.json /tmp/frozen-regen-t1165.json && echo IDENTICAL
IDENTICAL
$ sha256sum research/sealed/frozen.json
81691c74b7d2962958f6e911b933125f304576c0beb5946d60ccc09f673dc77e  research/sealed/frozen.json
```

Step 4 — the only difference from the superseded descriptor is the two engine
records:

```
$ diff research/sealed/frozen-superseded-2ef46a8.json research/sealed/frozen.json
58c58
<       "bytes": 5812896,
---
>       "bytes": 5805728,
63c63
<       "sha256": "87daeb60d0db6e9722ac6d981e0bbf9284e0345a075da1fe58c3f70378487401"
---
>       "sha256": "b4eab643a25340ac11a4b94ba961e137b5bbc013a004012f0f79a12f53d65ce8"
66c66
<       "bytes": 5669528,
---
>       "bytes": 5685688,
71c71
<       "sha256": "51de3fcd03d0df69fa1fe56346038437d9f4422d3e24f071fd32a8b41364b9f7"
---
>       "sha256": "1f21c6d6871d63f32b5b4c05710954e45d849d0129a73457d0a5cb5346ce79a6"
```

Step 5 — authenticity relative to the recorded inventory:

```
$ python3 tools/evidence_dimensions.py --verify-authenticity research/sealed/frozen.json \
    --inventory-policy relative-to-recorded-inventory --require-inventory-policy
frozen_authenticity yes=21 no=0 unknown=0 overall=yes
inventory_policy relative-to-recorded-inventory
inventory_scope validating every artifact in the recorded inventory authenticates those artifacts; it is not proof that every required artifact was listed. The result is relative to the recorded inventory, not exhaustive closure.
RC=0
```

Bounds of the decision:

- The re-mint records bytes; it asserts no proof. `egress` remains `unverified`.
- Old sealed results stay bound to `frozen-superseded-2ef46a8.json`; the new
  descriptor is for runs against the current engine. No published count changes.
- `manifest_sha256` (`4437f90f…`), `dependency_closure` (11 packages) and the
  `toolchain` block are byte-identical between the two descriptors.

### 2.5 Pass (verbatim)

```
running 4 tests
test the_freeze_names_the_engine_and_the_dependency_closure ... ok
test queries_are_never_taken_from_the_proof ... ok
test the_guard_refuses_a_proof_as_the_object ... ok
test the_freeze_is_deterministic ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
```

---

## 3. `tests/xcii232_lint_gate.rs` — `xcii232_lint_gate`

### 3.1 Failure (verbatim)

```
thread 'the_evidence_path_is_gated_on_allowed_with_reason_or_reported' (2040874) panicked at tests/xcii232_lint_gate.rs:273:5:
unresolved fail-open sites on the evidence path: [
    (
        "tools/sealed_capture.sh",
        544,
        ShellOrTrue,
    ),
]
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

test result: FAILED. 5 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

After the fail-open was removed, a second assertion in the same test surfaced the
stale pinned inventory:

```
thread 'the_evidence_path_is_gated_on_allowed_with_reason_or_reported' (2046885) panicked at tests/xcii232_lint_gate.rs:286:5:
assertion `left == right` failed: the evidence-path fail-open inventory changed; fix or annotate the site and update EXPECTED_ALLOWED
  left: [("tools/capture_emitted.sh", 215, ShellOrTrue), ("tools/residual_capture.sh", 162, SilentCatch), ("tools/sealed_capture.sh", 425, SilentCatch)]
 right: [("tools/capture_emitted.sh", 215, ShellOrTrue), ("tools/residual_capture.sh", 162, SilentCatch), ("tools/sealed_capture.sh", 363, SilentCatch)]
```

### 3.2 Introducing commit

Both effects come from `71619c5` (T11.59.3), which inserted the `bytes_loaded` retry
block into `tools/sealed_capture.sh`:

```
$ git --no-pager blame -L 540,547 tools/sealed_capture.sh
71619c5 (...) 540)    && [ "$exec_ctor" = "X86_MK_EXEC_RULE" ] \
71619c5 (...) 541)    && grep -q "can.t find .*bytes_loaded" "$first_transcript"; then
71619c5 (...) 542)   retried=1
71619c5 (...) 543)   cp "$workdir/sealed.ml" "$workdir/sealed.attempt1.ml"
71619c5 (...) 544)   cp "$workdir/sealed.compile.log" "$workdir/sealed.attempt1.compile.log" 2>/dev/null || true
71619c5 (...) 545)   echo "sealed: RETRY: first transcript shows the bytes_loaded constructor mismatch; rebuilding with X86_MK_CORE_EXEC_RULE"
71619c5 (...) 546)   build_unit "X86_MK_CORE_EXEC_RULE" || exit 1
71619c5 (...) 547)   write_manifest "X86_MK_CORE_EXEC_RULE" attempt2 "retry-after-bytes-loaded-mismatch"

$ git --no-pager log --format='%h %ci %s' -S'sealed.attempt1.compile.log' -- tools/sealed_capture.sh
71619c5 2026-12-08 12:44:12 +0000 T11.59.3: re-adjudicate 184/255 rows with contemporaneous engine, kernel and transcript bindings
```

The same insertion moved the already-annotated `with _ -> ()` handler from line 363
to line 425 without updating `EXPECTED_ALLOWED`.

### 3.3 Root cause

One insertion produced two failures. First, `cp … 2>/dev/null || true` is a shell
fail-open on the evidence path: a failed copy of the first attempt's compile log was
silently discarded. Second, inserting the block shifted the annotated handler, so the
pinned inventory no longer matched the tree.

The `|| true` was also unnecessary. `build_unit` writes `$workdir/sealed.compile.log`
and returns non-zero on failure; the retry branch is reached only after the first
kernel run, which is reached only after `build_unit` succeeded. The log therefore
exists. The script sets `set -u`, not `set -e`, so a bare copy failure would itself
have been silent.

### 3.4 Fix

The fail-open is removed rather than annotated: the copy now fails closed, naming the
missing evidence and aborting the sealed capture.

```
  cp "$workdir/sealed.compile.log" "$workdir/sealed.attempt1.compile.log" \
    || { echo "sealed: cannot retain the first-attempt compile log" >&2; exit 1; }
```

The pinned inventory re-records the moved site at its actual line, with the reason:

```
    // T11.59.3 (`71619c5`) inserted the bytes_loaded retry block above this
    // annotated handler, shifting it from 363 to 425; the site and its reason
    // are unchanged.
    ("tools/sealed_capture.sh", 425, FailOpenKind::SilentCatch),
```

No violation is allowed, no new allowance is introduced, and no assertion is weakened.

### 3.5 Pass (verbatim)

```
running 6 tests
test a_shell_allowance_needs_a_nonempty_inline_reason ... ok
test empty_and_whitespace_only_input_fail_closed ... ok
test scan_tree_attributes_files_and_fails_closed_on_empty_or_missing_input ... ok
test the_evidence_path_is_gated_on_allowed_with_reason_or_reported ... ok
test check_claims_pins_the_xcii216_true_count_of_five ... ok
test check_claims_accepts_the_true_count_and_rejects_a_wrong_one ... ok

test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

---

## 4. Regression check

```
$ tools/cap.sh 8G -- cargo test --offline --lib
...
test result: ok. 778 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
cap.sh: group=2047343 rc=0 sampled_group_peak_rss_kb=2626376 max_process_vmhwm_kb=2633472
```

The three targeted tests were then run again, one at a time:

```
$ tools/cap.sh 8G -- cargo test --offline --test checker_independence
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
$ tools/cap.sh 8G -- cargo test --offline --test xcii228_sealed_freeze
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.33s
$ tools/cap.sh 8G -- cargo test --offline --test xcii232_lint_gate
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## 5. Files changed

- `tests/checker_independence.rs` — allowed basis includes `certification`; graph
  traversal includes it.
- `src/tools/arith_derive/check.rs` — module doc names the certification dependency.
- `research/sealed/frozen.json` — re-minted by `tools/freeze_sealed_engine.py`.
- `research/sealed/frozen-superseded-2ef46a8.json` — archived previous descriptor.
- `tools/sealed_capture.sh` — the attempt1 compile-log copy now fails closed.
- `tests/xcii232_lint_gate.rs` — pinned inventory re-records the moved annotated site.
