# XCII.608 — variable-length modular reduction dev corpus close (L = 4)

Task **T11.102.5**. Repository `/mnt/1tb_kingston/Tekmerion`, branch `staging`
(observed in the git block below). Git operations were left to the orchestrator;
the work remains in the working tree.

**Result in one line:** the private dev-corpus row `c1_n4` (L = 4) closes with
`status=checked`, `hyp=0`, `frees=0` in the kernel capture
(`sealed: ADMITTED: kernel rc=0, adjudicator rc=0`); `c1_n6` and `c1_n8` do
not close and their exact 5-subgoal residuals and failing branch diagnostics are
recorded below. No benchmark target, `research/axis-a/**`, coverage ledger, or
published claim was touched.

## 0. What was attempted

1. Diagnosed the pre-change state. The prior residual recorded in
   `research/receipts/xcii598-varlen-mod.md` §18.4 was the fold-2 bridge
   equality; the baseline capture in `.bench/xcii608/capture-c1n4-baseline.log`
   (answer sha `4d737cc2862f811c81c47d93389526fe9221b3311615703d8a813dd8af458a82`,
   module sha `5703309efb36a8ee35d4d8ff0e8de11cea9c0119458394713c4cfdf40613e1d5`)
   stopped before closing the obligations with `6 subgoals (6 total)` and
   `sealed: REFUSED` (full residual text in that log).
2. Extended the emitted variable-length modular-reduction answer
   (`src/tools/emit.rs`, `varlen_mod_x86_tactic`) and the loaded helper module
   (`research/dev-corpus/mod/dev_moduli_mod.ml`) so the initialisation, `k = 4`,
   loop preservation, exit and `k < 4` short paths are discharged from the live
   context, using the XCII.607 telescope lemmas and the XCII.598 word-add split
   rather than one monolithic arithmetic tactic on the expanded goal.
3. Kept the generator `tools/dev_corpus_mod.py` in sync with the helper module
   (the rendered module is byte-identical to the checked file; command output
   below).
4. Rebuilt `target/release/emit_x86` (capped), regenerated the answers for
   `c1_n4`, `c1_n6`, `c1_n8`, and ran the kernel capture under
   `tools/sealed_capture.sh` with `tools/cap.sh`.

## 1. Resource record

Before the validation runs (observed):

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          29          62           0          34          95
Swap:            125           6         118
$ df -h /mnt/1tb_kingston/Tekmerion | tail -2
Filesystem      Size  Used Avail Use% Mounted on
/dev/nvme0n1p1  1.3T  1.2T   74G  95% /mnt/1tb_kingston
```

Before the release build and Rust test re-run:

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          29          63           0          34          96
Swap:            125           6         118
```

All heavy commands ran through `tools/cap.sh`, one at a time. No cap fired;
no timeout occurred (observed cap lines are quoted with their commands below).

## 2. Proof shape (lemmas applied; no monolithic expanded-goal tactic)

The helper module additions in `research/dev-corpus/mod/dev_moduli_mod.ml`
construct the arithmetic from explicit equational rewrites and the proved
lemmas:

- The fold-2 register links are read from the live context as the state CF
  equations (`h_cf12`, `h_cf13`, `h_cf14`, with `bitval` rewritten through
  `DEV_VAL_WORD_BITVAL_64` and the carry predecessor), then each word-add
  equation is split by `dev_split_word_eq`, which instantiates
  **`DEV_WORDADD_SPLIT`** (`SPECL [x; y] DEV_WORDADD_SPLIT`).
- The four split carry equations are composed by `dev_carry_tel`, which
  instantiates **`DEV_WEIGHTED_CARRY_TELESCOPE`**
  (`SPECL [B; v0;v1;v2;v3; u0;u1;u2;u3; cin; c0;c1;c2;c3]
  DEV_WEIGHTED_CARRY_TELESCOPE`) and rewrites `DEV_B_EXP2/3/4`.
- The terminal carry `c3 = 0` is discharged by
  **`DEV_TERMINAL_CARRY_ZERO`** (`ct_inst` in `dev_pres_stage1`) using the live
  `DEV_BIGNUM4_BOUND` range facts (`w_bound`, `w1_bound`) and
  `DEV_TERMINAL_BOUND` / `DEV_N_EQ_EM1`; the correction stage uses
  `DEV_CORR_TELESCOPE`, `DEV_BORROW_C26_ZERO`, `DEV_MASK_VAL`, `DEV_MASK_ADD`,
  `DEV_MASK_LE1`, `DEV_MASK_LE_F2`, `DEV_FIN_LT`, `DEV_FIN_MOD`.
- Initialisation and the `k = limbs` branch share `dev_header_core`
  (header branch via `DEV_HEAD_BRANCH`, pointer normalisation
  `DEV_WORD_SUB4`/`DEV_PTR_NORM`/`DEV_HIGHDIGITS4`, add-one carry chain via
  `dev_carry_tel`/`DEV_WEIGHTED_CARRY_TELESCOPE`, borrow/correction chain via
  `DEV_CORR_TELESCOPE`) and are wrapped as `DEV_INIT_BIGNUM_TAC` and
  `DEV_K4_TAC`.
- Preservation is wrapped as `DEV_PRES_STAGE1_TAC`; the short path is
  `dev_short_tac` / `dev_short_tactic` using `DEV_LOW1`, `DEV_LOW2ID`,
  `DEV_LOW3ID`, `DEV_SC_BOUND1..3`, `DEV_ZERO_MOD_C1N4`, `DEV_K0_N0`.
- The emitted answer in `src/tools/emit.rs` adds the pointer/input invariant
  `read RDI s = zptr` and `read (memory :> bytes (xptr, 8 * count)) s = operand`,
  keeps the named registers and component write facts across simulator steps
  (`keep_sim_plain`), discharges the exit path via `BIGNUM_EXPAND_CONV` plus
  the register links and `GSYM DEV_BIGNUM4_NUM`, and dispatches the four
  `k < limbs` cases.

Small linear facts inside the individual helper lemmas use `ARITH_TAC` /
`ASM_ARITH_TAC` on their small isolated hypotheses; the expanded fold-2
weighted equality is **not** handed to `ARITH_TAC`, `REAL_ARITH`, `REAL_RING`,
or `MESON_TAC`. All new lemmas in the helper module are theorems with no
hypotheses (the loaded module is kernel-checked by HOL Light on load).

## 3. Commands and observed outputs

### 3.1 Release build

```text
$ free -g
               total        used        free      shared  buff/cache   available
Mem:             125          29          63           0          34          96
Swap:            125           6         118
$ tools/cap.sh 12G -- cargo build --release --offline 2>&1 | tail -20
    Finished `release` profile [optimized] target(s) in 0.02s
cap.sh: group=775906 rc=0 sampled_group_peak_rss_kb=27888 max_process_vmhwm_kb=27888
$ sha256sum target/release/emit_x86
f81193fd74fdd777af03d1f290fbff1ddbc8d125f8c7975df90782bca594b3f0  target/release/emit_x86
```

### 3.2 L = 4 (`c1_n4`): emit and kernel capture

Emit command and verbatim output:

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
    --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt \
    --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --op mod \
    --dev-object-root research/dev-corpus --mode answer \
    --out .bench/xcii608/out/c1n4-release.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=49 tail=49 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
wrote .bench/xcii608/out/c1n4-release.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT entry=10 last=72 neg=false accumulate=[3, 9, 10, 11, 12, 16, 17, 18, 19, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 44, 45, 46, 47] bytes=28924
$ sha256sum .bench/xcii608/out/c1n4-release.answer
15ec994bab3b8f76e5b5bf41bb2b5357e3f0e64661949e722038a339e8355b8d  .bench/xcii608/out/c1n4-release.answer
```

Kernel capture command and verbatim verdict lines from
`.bench/xcii608/capture-c1n4-release.log`:

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT \
    --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt \
    --library-dir .bench/xcii608/gen \
    --extra-module x25_bridge --extra-module dev_moduli_mod \
    --sealed-manifest .bench/xcii598/x86-mod-manifest.json \
    --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
    --answer .bench/xcii608/out/c1n4-release.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii608/capture-c1n4-release \
    --cap 3G --timeout 900
SHORT0_CLOSED
SHORT1_CLOSED
SHORT2_CLOSED
SHORT3_CLOSED
K4_CLOSED
INIT_BIGNUM_CLOSED
PRES_CLOSED
===VERDICT=== status=checked theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 hyp=0 frees=0 axiom_mask=1,2,3 object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37
===RESIDUAL===
===CLOSED===
===END===
cap.sh: group=755358 rc=0 sampled_group_peak_rss_kb=375752 max_process_vmhwm_kb=375752
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
CheckedVerdict theorem=BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT conclusion_sha256=1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8 answer_sha256=15ec994bab3b8f76e5b5bf41bb2b5357e3f0e64661949e722038a339e8355b8d object_sha256=5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37 hyp=0 frees=0 mask=[1, 2, 3] source=x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT
sealed: ADMITTED: kernel rc=0, adjudicator rc=0
```

The capture manifest in the log records the loaded helper module
`dev_moduli_mod.ml sha256=a746dafda44b48eb9f4e0ffa8bd961a5e70bc913388c77b485556dcb88ca6d10`
and the invariant/answer digests above.

### 3.3 L = 6 (`c1_n6`): emit and capture residual

Emit command and verbatim output (log `.bench/xcii608/emit-c1_n6.log`):

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n6.o \
    --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n6.txt \
    --theorem BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT --op mod \
    --dev-object-root research/dev-corpus --mode answer \
    --out .bench/xcii608/out/c1_n6-release.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=6 chain=[11, 12, 13, 14, 15, 16] flag=16 mask=17 restore=[20, 21, 22, 23, 24, 25] head=28 test=65 tail=65 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12"] input=RCX
wrote .bench/xcii608/out/c1_n6-release.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT entry=10 last=100 neg=false accumulate=[3, 11, 12, 13, 14, 15, 16, 20, 21, 22, 23, 24, 25, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 58, 59, 60, 61, 62, 63] bytes=32121
```

Capture command and key verbatim output from
`.bench/xcii608/capture-c1_n6-release.log` (full 5-subgoal residual is in the
log at `===RESIDUAL===` near line 22062):

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n6.BIGNUM_MOD_VARLEN_DEV_C1_N6_CORRECT \
    --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n6.txt \
    --library-dir .bench/xcii608/gen \
    --extra-module x25_bridge --extra-module dev_moduli_mod \
    --sealed-manifest .bench/xcii598/x86-mod-manifest.json \
    --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n6.o \
    --answer .bench/xcii608/out/c1_n6-release.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii608/capture-c1_n6-release \
    --cap 3G --timeout 900
K4_ERROR: Failure("XCII608 missing num eq containing: val sum_s9")
VARLEN_MOD_SHORT_FAIL: Failure("dest_numeral")
VARLEN_MOD_K4_FAIL: Failure("XCII608 missing num eq containing: val sum_s9")
VARLEN_MOD_INIT_FAIL: Failure("ACCEPT_TAC")
VARLEN_MOD_STEP_FAIL: Failure("UNDISCH_TAC")
VARLEN_MOD_EXIT_FAIL: Stack overflow
===RESIDUAL===
5 subgoals (5 total)
...
cap.sh: group=757282 rc=0 sampled_group_peak_rss_kb=641700 max_process_vmhwm_kb=641716
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The residual 5 subgoals are the exit, back-edge/preservation, initialisation,
`k = limbs`, and `k < limbs` obligations (the first residual header in the log
is `ensures x86` from `pc + 258` to `pc + 371`; the goal prints the 6-limb
wordlist `[read R8; read R9; read R10; read R11; read RBX; read R12]` and
`read (memory :> bytes (x,8 * k)) s = n`). The branch failures come from the
helper derivation being specialised to the L = 4 state/sum numbering (for
example `val sum_s9`, and the short path's four fixed step counts / state
reads), not from the fold-2 arithmetic.

### 3.4 L = 8 (`c1_n8`): emit and capture residual

Emit command and verbatim output (log `.bench/xcii608/emit-c1_n8.log`):

```text
$ target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n8.o \
    --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n8.txt \
    --theorem BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT --op mod \
    --dev-object-root research/dev-corpus --mode answer \
    --out .bench/xcii608/out/c1_n8-release.answer
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=8 chain=[13, 14, 15, 16, 17, 18, 19, 20] flag=20 mask=21 restore=[24, 25, 26, 27, 28, 29, 30, 31] head=34 test=81 tail=81 counter=RSI result=["R8", "R9", "R10", "R11", "RBX", "R12", "R13", "R14"] input=RCX
wrote .bench/xcii608/out/c1_n8-release.answer mode=answer task=BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT entry=10 last=128 neg=false accumulate=[3, 13, 14, 15, 16, 17, 18, 19, 20, 24, 25, 26, 27, 28, 29, 30, 31, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 72, 73, 74, 75, 76, 77, 78, 79] bytes=35318
```

Capture command and key verbatim output from
`.bench/xcii608/capture-c1_n8-release.log` (full 5-subgoal residual is in the
log at `===RESIDUAL===` near line 22062):

```text
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n8.BIGNUM_MOD_VARLEN_DEV_C1_N8_CORRECT \
    --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n8.txt \
    --library-dir .bench/xcii608/gen \
    --extra-module x25_bridge --extra-module dev_moduli_mod \
    --sealed-manifest .bench/xcii598/x86-mod-manifest.json \
    --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n8.o \
    --answer .bench/xcii608/out/c1_n8-release.answer \
    --exec-ctor X86_MK_CORE_EXEC_RULE \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii608/capture-c1_n8-release \
    --cap 3G --timeout 900
K4_ERROR: Failure("XCII608 missing num eq containing: val sum_s9")
VARLEN_MOD_SHORT_FAIL: Failure("dest_numeral")
VARLEN_MOD_K4_FAIL: Failure("XCII608 missing num eq containing: val sum_s9")
VARLEN_MOD_INIT_FAIL: Failure("ACCEPT_TAC")
VARLEN_MOD_STEP_FAIL: Failure("UNDISCH_TAC")
VARLEN_MOD_EXIT_FAIL: Stack overflow
===RESIDUAL===
5 subgoals (5 total)
...
cap.sh: group=759496 rc=0 sampled_group_peak_rss_kb=858440 max_process_vmhwm_kb=858440
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

The 8-limb residual header in the log is `ensures x86` from `pc + 322` with
the 8-limb wordlist ending `read R13 s; read R14 s` and
`read (memory :> bytes (x,8 * k)) s = n`. The same L = 4 specialisation causes
the five branch failures.

### 3.5 Generator/helper byte-identity

Command and verbatim output:

```text
$ python3 -c "import sys, tools.dev_corpus_mod as m; from pathlib import Path; rendered = m.render_moduli([m.modulus_constants(n,C) for n in m.WIDTHS for C in m.C_VARIANTS]); disk = Path('research/dev-corpus/mod/dev_moduli_mod.ml').read_text(); print('byte_identical=', rendered == disk, 'rendered_len=', len(rendered), 'disk_len=', len(disk))"
byte_identical= True rendered_len= 83396 disk_len= 83396
```

File digests:

```text
$ sha256sum src/tools/emit.rs research/dev-corpus/mod/dev_moduli_mod.ml tools/dev_corpus_mod.py
c48dc94104fe0de80287e968dee5e54a4797f14c8f7956ade355fab8442f6758  src/tools/emit.rs
a746dafda44b48eb9f4e0ffa8bd961a5e70bc913388c77b485556dcb88ca6d10  research/dev-corpus/mod/dev_moduli_mod.ml
e841f7dbaf4be8969a0d981798b5f0f55b35209ac75487445852d58af24cf404  tools/dev_corpus_mod.py
```

## 4. Validation

### 4.1 Rust test suite (capped)

Command and verbatim tail:

```text
$ tools/cap.sh 12G -- cargo test --offline 2>&1 | tail -30
independently_constructed: yes=0 no=45 unknown=227
statement_bound: yes=272 no=0 unknown=0
revoked: yes=0 no=272 unknown=0
currently_admissible: yes=271 no=1 unknown=0
evidence_key: available=0 unavailable=272
proof_key: available=0 unavailable=272
construction_key: available=0 unavailable=272
observation_key: available=0 unavailable=272
collection_key: unknown reason=unavailable-observation-key n=272 type=ordered-log
evidence_key_admitted 0 refused 272
inventory_policy undeclared
statement_unknown 0: -
certificate_unavailable 46 transplanted 44 sets_equal=False subset_of_transplanted=False
bound_observations: used=0 unavailable=0 current_artifact_superseded=0
freeze_authenticity: no
bindings: statement=272/272 executable=272/272 certificate=226/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=0/272 engine=0/272 configuration=0/272 ledger=272/272 observation=272/272 transcript=0/272 verdict=272/272
  freeze engine_binaries target/release/emit: no digest-mismatch:recorded=9416aa4395b0ec844658f02b70225a90b09ab33de2f85685b4ea87c290322219:actual=6935acc43a8799af7bcb4291ee69980c6e0edcb701358b5346b8b78e6ee014a7
  freeze engine_binaries target/release/emit_x86: no digest-mismatch:recorded=75bd01f222664c70e51d50b1e4c5e0758396bbe005597f3d3ccd181ae423dbfb:actual=f81193fd74fdd777af03d1f290fbff1ddbc8d125f8c7975df90782bca594b3f0
  freeze cargo_lock Cargo.lock: no digest-mismatch:recorded=ceea1699a63f840fb4a1a88edf9223a4b29bfd9190692c78a8ece87adb60ccd3:actual=2e996d2f5b12528184546ed9e1119eb5a9d3b44d3b529c281a51f0daaf10542d

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    regenerated_dimensions_reproduce_the_hand_guided_row

test result: FAILED. 24 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 1.61s

error: test failed, to rerun pass `--test evidence_lifecycle`
cap.sh: group=773983 rc=101 sampled_group_peak_rss_kb=223340 max_process_vmhwm_kb=146080
```

The only failing test is the known pre-existing
`evidence_lifecycle::regenerated_dimensions_reproduce_the_hand_guided_row`; no
new failure appeared. The freeze digest lines report the rebuilt
`target/release/emit_x86` and the pre-existing `Cargo.lock`/`target/release/emit`
digest state; `Cargo.lock` is not modified in the working tree (git status
below).

### 4.2 Receipt lint

Command and verbatim output:

```text
$ python3 tools/receipt_lint.py 2>&1 | tail -12
334: [no-commit-claim] tactics plus `p256_alt.answer` / `madd.answer`, and the test log. No commit or push.
REFUSED receipts/xcii589-montmul-core.md
  361: [no-commit-claim] `residual-n4*.txt`, and `arm-manifest.json`. No commit or push.
receipt_lint: 7 receipt(s) carry an appended correction (historical claims acknowledged):
  corrected xcii184-representation.md
  corrected xcii259-semantic-ordering.md
  corrected xcii267-carry-graph.md
  corrected xcii364-coefficient-parameters.md
  corrected xcii364-go-assembly.md
  corrected xcii364-mont-discovery.md
  corrected xcii365-go-addmulvvw-concrete-gate.md
receipt_lint: 5 offender(s), 7 corrected receipt(s) in /mnt/1tb_kingston/Tekmerion/research/receipts
```

The five offenders are the pre-existing set (`xcii572`, `xcii576`, `xcii582`,
`xcii583`, `xcii589`, observed in the full report before this receipt was
added); `python3 tools/receipt_lint.py --list` does not list
`xcii608-varlen-close.md`, so this receipt is not an offender.

### 4.3 Git state (read-only observations)

```text
$ git --no-optional-locks status --short
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M src/tools/emit.rs
 M tools/dev_corpus_mod.py
?? research/receipts/xcii608-varlen-close.md
$ git --no-pager diff --stat
 research/dev-corpus/mod/dev_moduli_mod.ml | 1603 ++++++++++++++++++++++++++++++++++++++++
 src/tools/emit.rs                         |  150 ++++-
 tools/dev_corpus_mod.py                   | 1611 ++++++++++++++++++++++++++++++++++++++++-
 3 files changed, 3354 insertions(+), 10 deletions(-)
$ git rev-parse HEAD
936bd12dd6c716f79cde8cadc0e0678e67e4a8ab
$ git rev-parse --abbrev-ref HEAD
staging
```

## 5. Files changed

- `src/tools/emit.rs` — `varlen_mod_x86_tactic`: pointer/input invariant
  (`read RDI s = z`, `read (memory :> bytes (x, 8 * k)) s = operand`),
  `keep_sim_plain` register/component-keeping simulator, init/k=4/short/exit
  branch tactics wired to `DEV_HEAD_BRANCH`, `DEV_WORD_SUB4`,
  `DEV_INIT_BIGNUM_TAC`, `DEV_K4_TAC`, `DEV_PRES_STAGE1_TAC`, `dev_short_tac`,
  `BIGNUM_EXPAND_CONV`, `DEV_TWO64`, `DEV_2EXP128`, `DEV_2EXP192`,
  `GSYM DEV_BIGNUM4_NUM`.
- `research/dev-corpus/mod/dev_moduli_mod.ml` — new supporting lemmas and the
  OCaml derivation (`dev_pres_stage1`, `dev_header_core`,
  `dev_digit_bigdigit`, `dev_initial_relation`, `dev_init_bignum_goal`,
  `dev_k4_goal`, `dev_short_tactic`, and their `*_TAC` wrappers); uses
  `DEV_WORDADD_SPLIT`, `DEV_WEIGHTED_CARRY_TELESCOPE`,
  `DEV_TERMINAL_CARRY_ZERO`.
- `tools/dev_corpus_mod.py` — `MODULI_EXT` appended to `render_moduli`; renders
  byte-identically to `research/dev-corpus/mod/dev_moduli_mod.ml`.
- `research/receipts/xcii608-varlen-close.md` — this new receipt.

Scratch under `.bench/xcii608/**` is git-ignored and not part of the change.

## 6. What was not closed or verified

- **`c1_n6` (L = 6) and `c1_n8` (L = 8) did not close.** The emitted answer
  uses the L = 4-specialised helper derivations (`DEV_BIGNUM4_NUM`/
  `DEV_BIGNUM4_BOUND`, fixed state/sum numbering such as `val sum_s9`,
  restore/chain indices, and fixed short-path step counts `13/17/21/24`).
  Generalising these over `limbs` was not implemented; the exact 5-subgoal
  residuals and branch errors are recorded in
  `.bench/xcii608/capture-c1_n6-release.log` and
  `.bench/xcii608/capture-c1_n8-release.log`.
- **The `c3_*` rows (different correction constant `C`) were not attempted;**
  they are gated on L = 6/8 (and use `n_dev_c3_*` definitions already present
  in the helper module, but the fixed derivations would likewise need
  generalisation and any `C`-specific rewrites verified).
- **No benchmark proof build, sealed benchmark capture, `research/axis-a/**`
  edit, coverage census refresh, or `tools/receipt_state.sh` invocation was
  performed.** The reported closure is for the private dev-corpus kernel capture
  `x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT` only;
  coverage is not claimed to change.
- The capture command argv is reconstructed from the session; the capture logs
  contain the authoritative manifest (paths, hashes, helper module digests)
  quoted in the logs. The residual goal text for `c1_n6`/`c1_n8` beyond the
  headers quoted above was not copied in full into this receipt; the complete
  goals are in the cited log files.
- The `free -g` values at the time of the earlier capture runs are recorded in
  the session summary and the cap lines in the logs; the exact pre-capture
  `free -g` output for each earlier capture was not preserved in a file.
