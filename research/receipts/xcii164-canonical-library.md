# XCII.164 — one canonical `madd` library and a derived returned register (T11.30.4–T11.30.5)

Commit: `staging` (the commit that adds this receipt; see `git log -1 --format=%H`).
Branch: `staging`. No branch was created. Ledger untouched: `research/axis-a/evidence-keys.csv`
has **253** data rows (`tail -n +2 research/axis-a/evidence-keys.csv | wc -l` → `253`) and is not
modified.

The objective was two fold: stop `src/tools/arith_derive/madd_library.rs` from being a second copy
of `tools/mul_forms_check.ml`, and derive the `madd` returned register from the decoded return
transition instead of embedding `X6`. The x86 transfer must need only a backend, not a second proof
architecture.

## 1. Resources

`free -g` before any run (recorded first, per AGENTS.md §7a):

```
              total        used        free      shared  buff/cache   available
Mem:             125          87          32           0           6          37
Swap:            125         123           1
```

Available memory was **37 GB**, so the brief's formula gives `min(12G, 37/3) = 12G`. Every command
that could allocate more than a couple of GB ran under `tools/cap.sh 12G`, one at a time. No HOL
proof needed more than the stamped-image session (peak `VmHWM` ≈ 1.4 GB seen during `cargo`; the
proof sessions and the identity guard stayed well below 1 GB). `free -g` at the final test run:

```
              total        used        free      shared  buff/cache   available
Mem:             125          86          30           0           9          39
Swap:            125         125           0
```

## 2. What changed

| file | change |
|---|---|
| `tools/mul_forms_check.ml` | canonical core library: the 13 original lemmas plus `LEVELF`, `REINDEX`, `TRUNCEQ`, `CARRY`, `CARRY_LAST`, `EXIT_CARRY`, `EXP2_LE`, `PROD_BOUND`, `EXIT_CARRY_S`, `CONJ1` (23 reported theorems) |
| `tools/madd_prelude_check.ml` (new) | canonical word/memory half: `SUM_RECOVER`, `SUBBLOCK_CONTAINED`, `CONTAINED_SELF`, `SUBBLOCK_NONOVERLAPPING` |
| `src/tools/arith_derive/madd_library.rs` | no proof text; a parser (`parse_blocks`), an explicit `MADD_ROOTS` set, a dependency closure, and deterministic source-order emission |
| `src/tools/arith_derive/returned.rs` (new) | `derive_return_transition`: the ABI return register, the carried endpoint, and its high word, from the decoded terminal move |
| `src/tools/emit.rs` | inlines `madd_library_from_repo(repo)`; derives the return registers in `assemble_madd_candidate` |
| `tools/check_kernel_library.sh` | adds the generation-agreement section and keeps the per-theorem digest/hyps/mask comparison |
| `tests/tools_arith_derive.rs` | the two required T11.30.4 tests |
| `tests/tools_derive.rs` | the generation/staleness test; the madd answer test now reads the generated library |
| `research/axis-a/kernel-lemmas.json` | 10 new core lemma facts + the `prelude_library` records |
| `TODO.md`, `CHANGELOG.md` | T11.30.4/T11.30.5 and the `[Unreleased]` entry |

`git diff --stat` for the tracked files:

```
 CHANGELOG.md                           |  24 ++
 TODO.md                                |  25 +-
 research/axis-a/kernel-lemmas.json     | 159 ++++++++++++
 src/tools/arith_derive/madd_library.rs | 695 ++++++++++++++---------------------------------------
 src/tools/arith_derive/mod.rs          |   7 +-
 src/tools/arith_derive/returned.rs     | 133 ++++++++++
 src/tools/emit.rs                      |  37 ++-
 tests/tools_arith_derive.rs            |  91 ++++++-
 tests/tools_derive.rs                  |  57 ++++-
 tools/check_kernel_library.sh          | 117 ++++++++-
 tools/madd_prelude_check.ml            |  59 +++++
 tools/mul_forms_check.ml               | 197 ++++++++++++++-
 12 files changed, 1066 insertions(+), 535 deletions(-)
```

## 3. One canonical library (T11.30.5)

### 3.1 The generation relation

`src/tools/arith_derive/madd_library.rs` now exposes:

* `parse_blocks(script) -> Vec<LemmaBlock>`: every `let <ID> = prove ... ;;` block, verbatim, in
  file order.  Non-proof bindings (`lowdigits`, the digest/report machinery) are not blocks.
* `MADD_ROOTS`: the lemmas the emitted answer directly cites —
  `REINDEX`, `TRUNCEQ`, `DIAG_TRUNC`, `BIGPROD`, `BRIDGE_POS`, `CONJ1`, `PROD_BOUND`,
  `EXIT_CARRY_S`, `CARRY_TERM`, `ACC_BOUND_3WORD`, `SUM_RECOVER`, `SUBBLOCK_CONTAINED`,
  `SUBBLOCK_NONOVERLAPPING`.
* `madd_library_from_sources` / `madd_library_from_repo`: parse the two scripts, reject a duplicate
  id, close the roots transitively by whole-identifier mentions, and concatenate the selected
  blocks in source order with one blank line between them.

The output is a pure function of the script bytes: there is no generated Rust table to go stale, and
no hand-maintained copy of the proof text.  The emitter (`inlined_answer` and
`inlined_answer_solver_free`) calls `madd_library_from_repo(repo)` only for a tactic carrying
`TEKMERION_MADD_STITCH`, exactly where the old `MADD_LIBRARY` constant was used.

The two scripts are split by *environment*, not by duplication: `SUM_RECOVER` and the three
`SUBBLOCK_*` lemmas speak about `read`, `contained`, `nonoverlapping` and `bignum_from_memory`.  The
plain stamped image defines none of them.  Probed directly:

```
$ printf '...' | .bench/hol-light-stamp3/hol.sh
# PROBE contained=no
PROBE read=no
PROBE memory=no
PROBE bytes64=no
PROBE bignum_from_memory=no
PROBE word_add=no
PROBE word=no
PROBE armstate=no
PROBE lowdigits=no
PROBE nonoverlapping=no
PROBE nsum=yes
```

So the core script is the canonical proof source the plain stamp can replay; the prelude script is
the canonical source of the word/memory lemmas the `madd` answer environment can replay.  Each lemma
is authored exactly once, in a committed script.

### 3.2 The kernel-library check

`tools/check_kernel_library.sh` still runs `telescope_check.ml` and `mul_forms_check.ml` against the
stamped image and compares every theorem's `sha256`, `hyps` and `mask` with
`research/axis-a/kernel-lemmas.json`.  It now also has a **generation agreement** section: it reads
`MADD_ROOTS` from the Rust source, mirrors the parser in Python, re-derives the selected library,
requires every selected id to be a canonical block exactly once, and requires every selected core
lemma to carry a matched kernel report and every selected prelude lemma to carry the recorded
`hyps=0`, `mask=[1,2,3]`.

Full run (capped, stamped image, no rebuild):

```
$ tools/check_kernel_library.sh --timeout 900 --log-dir .bench/t1130/kernel-check2
=== telescope_check.ml ===
  transcript: .bench/t1130/kernel-check2/telescope.log
OK    NSUM_0: hyps=0 mask=[1, 2, 3] sha256=daafce4e...
...
  8 expected, 8 printed
=== mul_forms_check.ml ===
  transcript: .bench/t1130/kernel-check2/mul_forms.log
OK    ACC_BOUND_3WORD: hyps=0 mask=[1, 2, 3] sha256=a9d32901...
OK    BRIDGE_POS: hyps=0 mask=[1, 2, 3] sha256=01275bad...
...
  23 expected, 23 printed
=== generation agreement ===
  roots=13 selected=27 core=23 prelude=4 bytes=20469 sha256=b582feee1f04945406264b8c9e276d063555de9a4c4d594d92e419f1c83d2521
  selected: LEVELF, LEVEL2G, REINDEX, PROD2, BIGPROD, TRUNCEQ, MOD_NSUM_MOD_PAIR, TRUNC_TERM_ZERO, TRUNC_SPLIT, TRUNCCONG, CARRY, CARRY_LAST, EXIT_CARRY, ACC_BOUND_3WORD, DIAG_TRUNC, CONV_TRUNC, CONV_TRUNC_ADD, CARRY_TERM, BRIDGE_POS, EXP2_LE, PROD_BOUND, EXIT_CARRY_S, CONJ1, SUM_RECOVER, SUBBLOCK_CONTAINED, CONTAINED_SELF, SUBBLOCK_NONOVERLAPPING
===KERNEL_LIBRARY_OK=== (no drift; canonical generation agrees)
```

All 23 core theorems are `hyps=0`, `mask=[1,2,3]`.  The four new digests added to the JSON (from the
same run) are e.g. `LEVELF 5d374d10…`, `REINDEX bdf820be…`, `EXIT_CARRY_S 9b350ee0…`, `CONJ1
e9e9336c…`; the full set is in `research/axis-a/kernel-lemmas.json`.

**Honest limit.** The four prelude lemmas cannot be re-proved in the plain stamp (probe above).
Their `hyps=0`, `mask=[1,2,3]` are recorded from the XCII.160 genuine-prelude capture
(`research/receipts/xcii160-madd-stitch.md`); the check verifies their canonical blocks and recorded
facts, but does not recompute their statement digests.  Generation agreement is therefore structural
for those four and kernel-checked for the other 23.

### 3.3 Tests

`the_inlined_library_is_generated_from_the_canonical_scripts` parses both scripts, asserts every id
is defined once, every root is selected, every selected block is byte-identical to its canonical
script block, generation is deterministic, and the text names no `.bench` path.

`the_emitted_accumulate_set_equals_the_decoded_set` still builds the real `madd` answer and asserts it
contains `let BRIDGE_POS = prove`, `let CONJ1 = prove`, `let EXIT_CARRY_S = prove`, `let REINDEX =
prove`, `let DIAG_TRUNC = prove`, `let SUM_RECOVER = prove`, `let ACC_BOUND_3WORD = prove`.

## 4. The returned register (T11.30.4)

`derive_return_transition(steps, ret_step, arch)` scans backwards from `ret`, skipping the ABI
epilogue (`pop`, `leave`, stack-pointer writes), and reads the last register move:

* **returned** = the move's destination (`X0` on AArch64, `RAX` on x86-64),
* **endpoint** = its source, the carried low word (`X6` / `R13`),
* **endpoint_high** = the source of the most recent earlier move into the endpoint (`X7` / `R14`).

`emit::assemble_madd_candidate` now emits `GHOST_INTRO_TAC \`cout:int64\` \`read {endpoint}\`` and
substitutes the derived high word for the three `read X7` uses in the exit stitch.  No `X6`/`X7`
literal remains in the assembler:

```
$ grep -n "read X6\|read X7" src/tools/emit.rs
# (only the unrelated add/sub string at 12215 remains)
```

The emitted `madd` tactic is unchanged because the derived values are the same registers the literals
named (`X0`, `X6`, `X7`):

```
$ target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT --mode answer --out .bench/t1130/madd.answer.txt
ROUTE_REASON reason=madd-answer bytes=12169 count=p outer_head=pc + 0x10 outer_test=pc + 0x84 inner_head=pc + 0x50 inner_test=pc + 0x70 ret=0x90
ROUTE_REASON reason=madd-close form=madd emitted=full-candidate bytes=12169 outer_composed=true summed=["X10"]
$ sha256sum .bench/t1130/madd.answer.txt
024390e52bc975f6fbce08e45e99f50064f5d5260d40f814666afd399805f3b5  .bench/t1130/madd.answer.txt  379458 B
```

The two required tests:

```
$ cargo test --offline --test tools_arith_derive the_returned_register_is_derived_from_the_endpoint
running 1 test
test the_returned_register_is_derived_from_the_endpoint ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 126 filtered out; finished in 0.00s

$ cargo test --offline --test tools_arith_derive a_different_abi_register_is_supported_without_a_new_architecture
running 1 test
test a_different_abi_register_is_supported_without_a_new_architecture ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 126 filtered out; finished in 0.00s
```

The first uses the decoded ARM `bignum_madd` slice and asserts `X0`/`X6`/`X7`; it then mutates the
terminal `mov x0,x6` to `mov x5,x6` and asserts the derived returned register follows (`X5`).  The
second uses the x86 epilogue (`mov r13,r14`, `mov rax,r13`, then the pops) with `Arch::X86` and
asserts `RAX`/`R13`/`R14`; it then changes the ABI destination to `RBX` and asserts `RBX` — a
different ABI register, same derivation, no new architecture.

## 5. Non-regression: six anchors

The live identity guard was run restricted to the six published anchors, with a dump directory:

```
$ TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
  TEKMERION_XCII30_DUMP=.bench/t1130/anchors \
  tools/cap.sh --timeout 1200 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1
test live_answers_match_the_audit_identities ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 1 filtered out; finished in 1.42s
```

`sha256sum` of the emitted bytes:

```
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt        376129 B
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt        376644 B
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt        372319 B
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt        376452 B
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt 373177 B
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt 377206 B
```

All six are byte-identical to the committed identities.  The change is confined to the `madd` path:
the anchors never carry `TEKMERION_MADD_STITCH`, so the library inlining is not reached for them.

## 6. Full suite and clippy

`cargo test --offline -- --test-threads=1` under `tools/cap.sh 12G`:

```
106 test-result blocks; passed=1280 failed=0 ignored=7
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.18s

cap.sh: group=3761932 rc=0 sampled_group_peak_rss_kb=4120856 max_process_vmhwm_kb=1794592
```

`cargo clippy --offline --all-targets -- -D warnings` under `tools/cap.sh 12G`:

```
    Checking tekmerion v0.4.1 (/mnt/1tb_kingston/Tekmerion)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.75s
cap.sh: group=3761131 rc=0 sampled_group_peak_rss_kb=2369524 max_process_vmhwm_kb=814120
```

## 7. Honest limits

* **The four prelude lemmas are not re-proved by the plain-stamp check** (and cannot be: the probe
  above shows the constants are undefined).  Their facts are recorded from the XCII.160 capture and
  their canonical blocks are checked; a prelude replay remains the way to recompute their digests.
* **The x86 `madd` *proof* path is not emitted.**  T11.30.4's requirement is that the *register
  transfer* need only a backend; `derive_return_transition` is backend-parameterised and the second
  test exercises it on x86.  The surrounding `madd` tactic still uses `ARM_SIM_TAC`; wiring an x86
  simulation backend is a separate task (the x86 `madd` row stays superseded).
* **No live `madd` HOL capture was run.**  The emitted answer is generated and checked for the
  library lemmas; the `madd` residual is unchanged by this work and is not claimed closed.
* **Ledger.** No ledger/aggregate file was touched. `evidence-keys.csv` remains 253 data rows.

## 8. Reproduction

```
# canonical library: kernel facts + generation agreement
tools/check_kernel_library.sh --timeout 900 --log-dir .bench/t1130/kernel-check2

# the two required tests and the generation test
tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive \
  the_returned_register_is_derived_from_the_endpoint -- --test-threads=1
tools/cap.sh 12G -- cargo test --offline --test tools_arith_derive \
  a_different_abi_register_is_supported_without_a_new_architecture -- --test-threads=1
tools/cap.sh 12G -- cargo test --offline --test tools_derive \
  the_inlined_library_is_generated_from_the_canonical_scripts -- --test-threads=1

# the emitted madd answer
tools/cap.sh 12G -- target/debug/emit --task arm.bignum_madd.BIGNUM_MADD_CORRECT \
  --mode answer --out .bench/t1130/madd.answer.txt

# anchors (writes the emitted bytes; digests in section 5)
TEKMERION_XCII30_LIVE=1 TEKMERION_XCII30_ONLY=.bench/xcii163/anchors.txt \
TEKMERION_XCII30_DUMP=.bench/t1130/anchors \
  tools/cap.sh 12G -- cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities -- --test-threads=1

# whole suite and lint
tools/cap.sh 12G -- cargo test --offline -- --test-threads=1
tools/cap.sh 12G -- cargo clippy --offline --all-targets -- -D warnings
```
