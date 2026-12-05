# XCII.158 — the harness tests the real artifact (T11.29.1 / T11.29.2 / T11.29.5)

**Status: the accumulate contract now reads the emitted tactic instead of comparing
a decoded set to itself; the live capture now consumes the emitter's own tactic
(and reports the complete `madd` artifact's subgoal count as unknown because the
emitter refuses before producing one); and the kernel library reproduces from a
clean checkout with no statement drift. Six anchors are byte-identical, `cargo
test --offline` is green (104 suites), clippy is clean, the ledger is untouched at
253.**

---

## 1. Environment (`AGENTS.md` §7a)

```
$ free -g                     # session start
               total        used        free      shared  buff/cache   available
Mem:             125          62          59           0           4          63
Swap:            125         123           1

$ free -g                     # before the final test/clippy/anchor/capture runs
               total        used        free      shared  buff/cache   available
Mem:             125          68          49           0           6          56
Swap:            125         125           0
```

Cap = `min(12G, available/3)` = **12G** throughout (63G then 56G available). Every
proof/test/capture ran through `tools/cap.sh`, one proof process at a time, no
network, no HOL rebuild (the `.bench/hol-light-stamp3` image and the genuine
`xcii34/gen` prelude were reused). Disk: 150G free on the project volume.
`.bench/` is git-ignored. Source tree at `staging` `6809048`, clean at session
start.

---

## 2. T11.29.1 — the accumulate contract checks the emitted list

### 2.1 What was wrong

In the `madd` arm of `src/tools/emit.rs`, both arguments of
`check_accumulate_contract` came from `decoded_madd_accumulate(...)`:

```
let accumulate = decoded_madd_accumulate(arch, &steps, &registers);
check_accumulate_contract("madd-body", &accumulate,
    &decoded_madd_accumulate(arch, &steps, &registers))?;
```

The rendered tactic text (which carries the `ACCSTEPS_TAC ... [list] (lo--hi)`
calls) was never read, so a wrong **emitted** list could not be detected. The old
`emitted_accumulate_sets` also `break`-ed on any unparseable site and silently
returned an empty/absent list.

### 2.2 The change

* `emitted_accumulate_calls(tactic) -> Result<Vec<EmittedAccumulate>, String>` parses
  every `ACCSTEPS_TAC <exec> [<list>] (<lo>--<hi>)` site, keeping the simulation
  interval and the step list. It **refuses**: a missing execution constant, a
  missing/unterminated `[`, a non-numeric list token, and a missing/non-numeric
  `(lo--hi)` interval. A tactic with no call returns `Ok([])` (a lift close
  legitimately emits none), never a silent skip.
* `emitted_accumulate_sets` is now `-> Result<Vec<Vec<usize>>, String>`; both
  short-close call sites propagate the refusal (`?`).
* `check_rendered_accumulate(label, rendered, expected)` parses the rendered text
  and compares it (sorted) with the calls derived *independently* from the decoded
  set `[6;7;23;25;26;27]` and the decoded body ranges (`prologue 5--20`,
  `inner 21--29`, `epilogue 30--34`). The `madd` arm runs it on the rendered
  `outer_body` schedule and on the five-obligation block before either is printed.

The six rendered calls the `madd` refusal carries — now parsed and checked, not
assumed — are:

```
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [2;3] (1--16)      # outer-body prologue
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [] (26--30)        # epilogue, zero-trip branch
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [] (26--30)        # epilogue, non-empty branch
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [3;5;6;7] (1--8)   # inner body
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [2;3] (1--16)      # obligation (4a)
ARM_ACCSTEPS_TAC BIGNUM_MADD_EXEC [] (1--6)          # obligation (4b)
```

Each is exactly the decoded set restricted to its decoded range and rebased to
the interval; e.g. inner `[21,29]` contains `23,25,26,27`, which rebase to
`[3;5;6;7]` over `(1--8)`, and step `9` is not in the decoded set.

### 2.3 Negative controls (a corrupted emitted list is rejected)

```
$ cargo test --offline --lib corrupted
test tools::emit::backend_tests::a_deliberately_corrupted_rendered_list_is_rejected ... ok

$ cargo test --offline --lib accumulate
test tools::emit::backend_tests::a_malformed_accumulate_call_is_refused_not_skipped ... ok
test tools::emit::backend_tests::a_well_formed_accumulate_call_is_parsed_with_its_interval ... ok

$ cargo test --offline --test tools_derive accumulate
test a_deliberately_wrong_accumulate_literal_is_rejected ... ok
test a_malformed_emitted_accumulate_call_is_refused ... ok
test the_emitted_accumulate_set_equals_the_decoded_set ... ok
```

`a_deliberately_corrupted_rendered_list_is_rejected` takes the correct
obligation text, replaces `[3;5;6;7]` with the over-broad `[1;2;3;4;5;6;7;8;9]`
(step 9 outside `(1--8)`), and requires
`check_rendered_accumulate` to fail with a message naming both sides
(`accumulate-set drift (obligations): emitted calls … != decoded calls …`); a
dropped step `[3;5;6]` is also rejected. The malformed set includes unterminated
list, missing `[`, non-numeric token, missing interval, symbolic `(1--N)` interval
and the `<exec>` template, all refused.

`the_emitted_accumulate_set_equals_the_decoded_set` still passes on the real
`arm.bignum_madd` object, so the rendered contract is satisfied by the actual
emission (it now checks the text, not a second decode).

---

## 3. T11.29.2 — the capture consumes the emitted tactic

### 3.1 The driver

New `tools/capture_emitted.sh` runs `emit` for the target, binds the emitted
tactic's SHA-256, and feeds *that* file into the stamp3 kernel + genuine prelude
(+ optional lemma files). If `emit` refuses before writing a tactic, it reports
the refusal and `EMITTED_SUBGOALS=unknown` — it never falls back to an older
candidate.

### 3.2 `--mode answer`: the real artifact refuses, so the count is unknown

```
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii152-madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --lemmas .bench/xcii151/algebra-lemmas.ml --workdir .bench/capture_emitted/answer
REFUSED at close: "arm.bignum_madd.BIGNUM_MADD_CORRECT" parses as variable-length madd
  (phases=2 direction=up counter=X9 head=0x10 test=0x84 ret=0x90); ... the inner loop
  recurrence (counter ?) must be summed over its own bound before it can compose with
  the outer loop; ...
EMITTED_SUBGOALS=unknown reason=the emitter refused before producing a tactic (rc=1)
```

**The complete `madd` artifact has no emitted tactic** (`build_short` reaches
`REFUSED at close` and writes no file), so its subgoal count is **unknown**. The
XCII.151/152 number (2) described the hand-written `cand_reindex.txt`, not an
emitted proof, and is withdrawn as a measurement of the artifact.

### 3.3 `--mode partial`: the emitter's own partial skeleton

```
$ tools/capture_emitted.sh ... --mode partial --workdir .bench/capture_emitted/partial
wrote .../emitted.tactic mode=partial task=arm.bignum_madd.BIGNUM_MADD_CORRECT accumulate=[] bytes=672
emitted tactic: .../emitted.tactic bytes=672 sha256=2c45be31c4b7db6a59a1715a52533e3832184c86c51cf93f47ae44f554baac23
=== capture exit rc=0 ===
===RESIDUAL===
2 subgoals (2 total)

  0 [`p < 2 EXP 64`]
EMITTED_SUBGOALS=2
cap.sh: group=3240140 rc=0 sampled_group_peak_rss_kb=159256 max_process_vmhwm_kb=159256
```

The emitted 672-byte partial skeleton (`W64_GEN_TAC … ENSURES_WHILE_UP_TAC …`)
leaves **2** subgoals. It contains **no `ACCSTEPS_TAC`**, so this number does not
measure the accumulate-set reduction; it is the count of the partial artifact the
emitter actually produces. The number is now bound to the artifact's SHA-256
(`2c45be31…`), not to a hand-written candidate.

---

## 4. T11.29.5 — clean-checkout reproduction of the kernel library

New `tools/check_kernel_library.sh` runs `tools/telescope_check.ml` and
`tools/mul_forms_check.ml` against the stamped image through `tools/cap.sh`,
extracts every report line's `hyps`, axiom `mask` and canonical statement
`sha256`, and compares them with `research/axis-a/kernel-lemmas.json`
(`lemmas` and `mul_library.lemmas`). It fails on a missing theorem, a changed
digest, a changed hypothesis count, a changed mask, or an extra printed theorem.

Run from a tree containing only committed files (`git write-tree` =
`223e8f10383af377c393ee991b0940fc993c211f`, `git archive` extraction, `.bench`
symlinked; no untracked source):

```
$ git archive 223e8f1… | tar -x -C /tmp/kernel_clean
$ ln -s /mnt/1tb_kingston/Tekmerion/.bench /tmp/kernel_clean/.bench
$ bash /tmp/kernel_clean/tools/check_kernel_library.sh --cap 12G --timeout 1800 \
    --log-dir /tmp/kernel_clean_log
=== telescope_check.ml ===
OK    INT_NSUM_0: hyps=0 mask=[1, 2, 3] sha256=18aba12ad804fff66a7271d41d173b7b8e303bb21be7a90c04be4a2cd1638d87
OK    INT_NSUM_SUC: hyps=0 mask=[1, 2, 3] sha256=4979b58e4a2eb8742346e4876f0721f5b862e1b6a1e8bf59d83cccf52b5e0267
OK    INT_TELESCOPE_STEP: hyps=0 mask=[1, 2, 3] sha256=c2874b5e36f8d3cf84adca5ada475f14e64458da2a1bc564faeafef7b5b7aec1
OK    INT_TELESCOPE_WEIGHTED: hyps=0 mask=[1, 2, 3] sha256=4232502923f6e843745e3e44696b2f17cdbce12c327f32cc715463320a506da0
OK    NSUM_0: hyps=0 mask=[1, 2, 3] sha256=daafce4eea3e363fa7de47129989ea69337688970d8111e38261b0caceb554d8
OK    NSUM_SUC: hyps=0 mask=[1, 2, 3] sha256=a4233558681afb07ecef13a90e073853f688b4abf39a41fba675138d22c1da5c
OK    TELESCOPE_STEP: hyps=0 mask=[1, 2, 3] sha256=9812992bd17a1e56aa8785dfdaea10d2bcae2325cc76c573cdb0f1935a4de186
OK    TELESCOPE_WEIGHTED: hyps=0 mask=[1, 2, 3] sha256=27c80fedde211e1e4418326f3930a3945172885e3173a0f05b7ca076c541d302
  8 expected, 8 printed
=== mul_forms_check.ml ===
OK    ACC_BOUND_3WORD: hyps=0 mask=[1, 2, 3] sha256=a9d32901402137af4d81292f744be21626482a8ca7a29c63b44c4a1976bf5b0f
OK    BIGPROD: hyps=0 mask=[1, 2, 3] sha256=26cb7f5bac5848dee8d84471deefb8429134a5d84fdb0c077e0909e91b73ac71
OK    BRIDGE_POS: hyps=0 mask=[1, 2, 3] sha256=01275bad533b921e4cd486810e03128c5eef1d4fe23ff04806193d29e2d2ba25
OK    CARRY_TERM: hyps=0 mask=[1, 2, 3] sha256=7d3d88b5ae265b6fee42b1f6f664e003d2a431f8ccecbe6ef53a5435a30a865d
OK    CONV_TRUNC: hyps=0 mask=[1, 2, 3] sha256=2c478f6fc49f6ffed54ca6b4d66804adc48f0a3d509773bfbcc31897af8d31fa
OK    CONV_TRUNC_ADD: hyps=0 mask=[1, 2, 3] sha256=b9b56c09a325eda28fdc7c8555ea350dd513fd38444e9f7be55af2c91a0bdc16
OK    DIAG_TRUNC: hyps=0 mask=[1, 2, 3] sha256=a6c6176f18d8fefc365aacb4cc5fd13f56f6c8aed184efe0c899b9dcc0efe745
OK    LEVEL2G: hyps=0 mask=[1, 2, 3] sha256=ed7a9134dd3c57ed50592aef11042d43fa4c85057c30c0c6c58e47f9006ab6d7
OK    MOD_NSUM_MOD_PAIR: hyps=0 mask=[1, 2, 3] sha256=0fd3134f9e17914d6b3b2ed967b4112a2211a611d1f4393b619cb0e72885e997
OK    PROD2: hyps=0 mask=[1, 2, 3] sha256=edae3a2c55f4bad07c71c6cf9be2ea18748f9f71ef1ec7c6cc450252f558ae91
OK    TRUNCCONG: hyps=0 mask=[1, 2, 3] sha256=aef97d570b59958cde7f0cbd90c9bbb6e51cdc8584e8e5a58ab20f1c990ae571
OK    TRUNC_SPLIT: hyps=0 mask=[1, 2, 3] sha256=c2f0f61a62275927ab7a1b125ee60b77b6ff9c00f0c050472769310a50d9a0ba
OK    TRUNC_TERM_ZERO: hyps=0 mask=[1, 2, 3] sha256=12a9654cd5f865d963b629a9ccb52d909e6f01392cf91701a9b4b83cc331d874
  13 expected, 13 printed
===KERNEL_LIBRARY_OK=== (no drift)
$ echo $?
0
```

---

## 5. Six anchors byte-identical

Re-emitted from the final tree by the live identity check
(`TEKMERION_XCII30_LIVE=1`, `TEKMERION_XCII30_ONLY` = the six task ids, which
asserts equality against `research/receipts/xcii22-provenance-audit.json`):

```
$ TEKMERION_XCII30_LIVE=1 … cargo test --offline --test xcii30_identity \
    live_answers_match_the_audit_identities
test live_answers_match_the_audit_identities ... ok
cap.sh: group=3239116 rc=0 sampled_group_peak_rss_kb=218344 max_process_vmhwm_kb=193476

$ sha256sum /tmp/anchors158/*.txt
035e163430df0a3871269e97823b3c1d31a66fa9b0f14f7cc6237b54ec3328fc  x86_bignum_sub_BIGNUM_SUB_WINDOWS_CORRECT.txt
04a6a56ed3df3d94123e7afb803b709d0168a7550b38047f79daf1cb80612479  x86_bignum_add_BIGNUM_ADD_CORRECT.txt
674d3ed9c2c34b770994dc41a374a99ca57d3190627571fed3f78fbb95773355  x86_bignum_sub_BIGNUM_SUB_CORRECT.txt
74f29f032c3d6c41c48ecb021e3f8e3c25ed978b7aa7f332a02bfa2ef55ca1a9  arm_bignum_sub_BIGNUM_SUB_CORRECT.txt
9e5fe2d5c03704eb01297454de009e1dfc4c86a8800d3999a6f3f501f6119ddc  x86_bignum_add_BIGNUM_ADD_WINDOWS_CORRECT.txt
fec6d538c58359c00c3204ad2da107c5435b64830e4b6869fb3efb8ec9ef51e5  arm_bignum_add_BIGNUM_ADD_CORRECT.txt
```

All six match the published identities exactly.

---

## 6. Tests, clippy and ledger

```
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
...
test result: ok. 8 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
cap.sh: group=3251381 rc=0 sampled_group_peak_rss_kb=304744 max_process_vmhwm_kb=275972
$ grep -c 'test result: ok' <log>      # 104 suites, no FAILED/error line
104

$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.05s
cap.sh: group=3254768 rc=0 sampled_group_peak_rss_kb=153780 max_process_vmhwm_kb=68272

$ cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`accepted_count_matches_the_verdict_csvs` asserts exactly 253 official-accepted
rows; the ledger and aggregates are untouched.

---

## 7. Diff (code and scripts)

```
$ git diff --stat        # code/scripts; the receipt/TODO/CHANGELOG are docs in the same commit
 src/tools/emit.rs             | 367 ++++++++++++++++++++++++++++++++++++++++-------
 tests/tools_derive.rs         |  33 ++++-
 tools/capture_emitted.sh      | 215 ++++++++++++++++++++++++++++++++
 tools/check_kernel_library.sh | 149 +++++++++++++++++++++++++
 4 files changed, 721 insertions(+), 43 deletions(-)
```

The `emit.rs` change is 14 focused hunks (madd arm, parser, helpers, two call
sites, unit tests); no unrelated reformatting.

---

## 8. What this does **not** prove

- **The `madd` close is still partial.** `emit --mode answer` refuses; no
  `answer.txt`, no evaluator run, no judge `OK`. Both `madd` rows stay
  `superseded`; the ledger is untouched at 253.
- **The complete artifact's subgoal count is unknown**, because no complete tactic
  exists. The emitted partial skeleton's 2 subgoals are not the accumulate-set
  reduction (the partial tactic has no `ACCSTEPS_TAC`).
- **The rendered-text contract validates the emitter's rendering**, not the kernel
  proof of the obligations: it catches a drift between the rendered list and the
  decoded set, and out-of-interval entries, but it does not discharge the
  obligations themselves.
- **The x86 `madd` transfer** is unchanged (T11.26.2).

---

## 9. Reproduce

```
$ free -g
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1200 12G -- cargo build --offline --bin emit
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode answer --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii152-madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --lemmas .bench/xcii151/algebra-lemmas.ml --workdir /tmp/xcii158-answer
    # rc=3, EMITTED_SUBGOALS=unknown (the emitter refuses before a tactic)
$ tools/capture_emitted.sh --task arm.bignum_madd.BIGNUM_MADD_CORRECT --arch arm \
    --mode partial --object .bench/s2n-bignum/arm/generic/bignum_madd.o \
    --query .bench/xcii152-madd/wd/arm.bignum_madd.BIGNUM_MADD_CORRECT/query.txt \
    --lemmas .bench/xcii151/algebra-lemmas.ml --workdir /tmp/xcii158-partial
    # rc=0, EMITTED_SUBGOALS=2 (sha256=2c45be31…)
$ tools/check_kernel_library.sh --cap 12G --timeout 1800
    # ===KERNEL_LIBRARY_OK=== (no drift)
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 3000 12G -- cargo test --offline
$ CARGO_PROFILE_TEST_DEBUG=0 tools/cap.sh --timeout 1800 12G -- \
    cargo clippy --offline --all-targets -- -D warnings
```
