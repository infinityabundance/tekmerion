# XCII.86 — dependency-closed replay of `arm.bignum_add`; the audit/replay identity set is the 248 currently accepted answers

- **Date:** 2026-12-04
- **Repo:** `/mnt/1tb_kingston/Tekmerion`, branch `staging`, base HEAD `2518f27`
  (`git rev-parse HEAD` at start: `2518f2786747fd5a51f95562947b1a4a2fc2e1cb`). Verified unchanged.
- **Resources:** `free -g` at start: total 125, used 116, free 5, **available 8 GB**;
  project volume 172 G free. `cap = min(12 G, floor(8/3) G)` = **2 G**. Every compile,
  emit, evaluator run, replay chunk and gate ran through `tools/cap.sh --timeout <s> 2G --`,
  one at a time, with `CARGO_PROFILE_{TEST,DEV}_DEBUG=0` and `CARGO_BUILD_JOBS=1`.
- **Result (honest).** `arm.bignum_add.BIGNUM_ADD_CORRECT` replays in the genuine
  stamp3 session with axiom mask **`[1,2,3]`**, **0 hypotheses**, 0 frees, session
  registry 3 / axioms 3. The replay receipt is extended to **248** rows, the two
  XCII.81 `superseded` `bignum_madd` rows leave the current-artefact set, and the
  replay set now **equals** the audit set; `tests/xcii30_identity.rs` passes.

## 1. Answer identity

The inserted answer is the fresh Phase-1 `--mode answer` artefact from
`.bench/verify-xcii85/wd`, SHA-256
`2dcf0d3a90bc5764be63cc7504b8d66eb2df4b59c05407b484bc17fb81c39227`
(376716 bytes). The generator refuses to build a module unless this hash equals
the audit entry's.

## 2. Genuine session (actual)

Harness `.bench/xcii34/` (precompiled genuine `X25_prelude_arm` + `X25_defs`,
stamp3 per-theorem axiom mask). One task, one chunk, serialised:

```
$ CAP=2G bash .bench/xcii34/run_chunk86.sh x86a0 arm 3600 X86_t_000
=== COMPILE X86_t_000 21:04:36 ===
=== COMPILE MAIN 21:04:44 ===
=== LINK 21:04:44 ===
=== RUN x86a0 21:04:44 timeout=3600s ===
=== DONE x86a0 rc=0 21:05:18 ===
```

Markers in `.bench/xcii34/work/x86a0.out`:

```
X86_TASK arm.bignum_add.BIGNUM_ADD_CORRECT PASS 1,2,3
X86_NHYPS arm.bignum_add.BIGNUM_ADD_CORRECT 0
X86_NFREES arm.bignum_add.BIGNUM_ADD_CORRECT 0
X86_REGISTRY arm.bignum_add.BIGNUM_ADD_CORRECT 3
X86_AXIOMS arm.bignum_add.BIGNUM_ADD_CORRECT 3
```

Cap lines:

```
compile X86_t_000: cap.sh: group=3963645 rc=0 sampled_group_peak_rss_kb=299752 max_process_vmhwm_kb=299848
compile main:      cap.sh: group=3963832 rc=0 sampled_group_peak_rss_kb=30068 max_process_vmhwm_kb=13520
link:              cap.sh: group=3963869 rc=0 sampled_group_peak_rss_kb=21740 max_process_vmhwm_kb=20716
run:               cap.sh: group=3963905 rc=0 sampled_group_peak_rss_kb=201280 max_process_vmhwm_kb=201280
```

Task-local wall: **3.13 s** (`X86_TASK_END` − `X86_TASK_START`).

## 3. Replay ledger extension

`research/receipts/xcii25-dependency-closed-replay.json`:

- removed the two `superseded` rows `arm.bignum_madd.BIGNUM_MADD_CORRECT` and
  `x86.bignum_madd.BIGNUM_MADD_CORRECT` from the current-artefact replay set;
- appended the `arm.bignum_add` row (`mask [1,2,3]`, `nhyps 0`, `nfrees 0`,
  registry 3, axioms 3, `construction = generated:research/receipts/xcii85-add-close.md`);
- rows **248**, distinct ids **248**, `foundational_closure.closed = total = 248`,
  `current_artefact_closure.reused = 101`, `re_run = 147`;
- added `xcii86_extension` and `session_validation.xcii86_control`.

```
$ python3 .bench/xcii34/extend_replay_x86.py
rows 248 closed 248 / 248
wall 3.13 chunks ['x86a0']
```

Set equality with the provenance audit (248 tasks) is exact; `tests/xcii30_identity.rs`
(2 tests) passes.

## 4. Why the audit set is 248

XCII.81 marked the two `bignum_madd` rows `superseded` but left them in the
XCII.22 audit (249 entries). The brief requires the replay set to EQUAL the audit
set and to be 248. The audit is therefore reconciled to the current accepted
set: the two superseded madd entries leave it and the new `arm.bignum_add`
entry joins it (248). This deletes no historical claim — both madd `OK`s remain
in the frozen verdict CSV `xcii58-official-eval-madd-shifts.csv` and in the
XCII.81 receipt — it only makes the audit name the 248 answers the current tree
emits and the current replay covers.

## 5. Gates (actual)

```
$ RUSTFLAGS="-C link-arg=-fuse-ld=bfd -C link-arg=-Wl,--no-keep-memory -C link-arg=-Wl,--reduce-memory-overheads" \
    CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3600 2G -- cargo test --offline
rc=0; 90 "test result: ok" lines, 0 failed
cap.sh: group=3978706 rc=0 sampled_group_peak_rss_kb=202004 max_process_vmhwm_kb=191276

$ CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0 CARGO_BUILD_JOBS=1 \
    tools/cap.sh --timeout 3000 2G -- cargo clippy --offline --all-targets -- -D warnings
rc=0
cap.sh: group=3981849 rc=0 sampled_group_peak_rss_kb=808056 max_process_vmhwm_kb=768076

$ tools/cap.sh --timeout 900 2G -- bash tests/ix89/structure_routing_contract.sh \
    --tasks .bench/ix89/gen/xcii1c.tasks --logs .bench/ix89/gen \
    --shape-src src/tools/shape.rs --binary target/debug/emit --require-count 6
ROUTE_CONTRACT_OK
cap.sh: group=3982957 rc=0 sampled_group_peak_rss_kb=15808 max_process_vmhwm_kb=5984
```

**Linker note (honest).** The first `cargo test` invocation under the 2 G cap
failed at the test-binary link with `LLVM ERROR: out of memory` (the default
`rust-lld` exceeds a 2 G address space on this crate):

```
error: linking with `cc` failed ... LLVM ERROR: out of memory
cap.sh: group=3965256 rc=101 sampled_group_peak_rss_kb=911940 max_process_vmhwm_kb=903956
```

This is recorded as a capped result, not hidden. The cap was **not** raised; the
build was re-run under the same 2 G cap with the system GNU `ld` and its
low-memory flags (`-fuse-ld=bfd -Wl,--no-keep-memory -Wl,--reduce-memory-overheads`),
which links the same artefacts within the cap (peak 0.20–0.81 GB). Test
semantics are unchanged.

## 6. Files

- Added: this receipt; `research/receipts/xcii85-official-eval-add.csv`.
- Changed: `research/receipts/xcii25-dependency-closed-replay.json`,
  `research/receipts/xcii22-provenance-audit.json` (see the XCII.85 note),
  `research/axis-a/{coverage.csv,coverage-summary.json,coverage-by-op.csv,coverage-by-family.csv,REPORT.md}`,
  `README.md`, `CHANGELOG.md`, `tests/axis_a_ledger.rs`,
  `research/receipts/xcii85-add-close.md`.
- `.bench/**` is git-ignored; no `.o`, `.cmx` or benchmark artefact is committed.
