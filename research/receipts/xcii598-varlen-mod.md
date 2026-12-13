# XCII.598 — the variable-length digit-serial `mod` loop: private corpus, invariant, and kernel residual

- **Date:** 2026-12-13
- **Repository:** `/mnt/1tb_kingston/Tekmerion`
- **Branch:** `staging` at HEAD `b9d6128` (not switched)
- **Deliverable:** a private variable-length `mod` corpus; the loop invariant for
  the digit-serial reduction; an emitter route that recognises the class and
  routes the induction obligations by identity; kernel-check the private corpus
  before any benchmark target.
- **Result in one line:** the corpus is built and numerically self-checked, the
  invariant is stated once and the emitter's `ENSURES_WHILE_PADOWN_TAC` applies
  with the invariant, but the corpus **does not settle**: at the first width
  (`L = 4`) the kernel leaves **6 named subgoals** (exit, preservation, back edge,
  initialisation, and the `k < L` / `k = L` cases). Per the brief, no benchmark
  target was emitted or captured, no ledger row entered, and coverage is
  unchanged at **272 / 898 (30.29 %)**.

## 0. Resource record

`free -g` before any build or capture: **125 total / 78 free / 94 available** GB
(≫ 3 × the 3 G capture cap). Disk `/mnt/1tb_kingston`: **39 GB** available at the
start. Every build, test, census and capture ran under `tools/cap.sh`, one
process group at a time; no cap fired.

Peak group RSS by step (from the wrapper's stderr line): release build
`2 119 984` KB, debug build `3 751 040` KB, test runs `4 551 040` KB, census
`335 524` KB, evidence refresh `35 004` KB, numeric self-check `24 384` KB,
sweep `15 496` KB, kernel capture `307 512` KB. **4 / 14 captures used**
(the `c1n4` target four times while the emitted tactic was corrected, plus one
`--plan-only` binding check that starts no kernel process).

## 1. The private corpus (`tools/dev_corpus_mod.py`, `research/dev-corpus/mod/`)

The shipped variable-length reductions reduce the top field-width digits once
and then walk the remaining input digits in a loop whose body rewrites the same
stored result registers. The private corpus reproduces that shape with the odd
modulus `n = B^L - C` (`B = 2^64`, `C in {1, 3}`). Because `B^L == C (mod n)`:

```text
m_0       = (x DIV B^(k-L)) MOD n           top L digits, one conditional subtract
m_{j+1}   = (m_j * B + x[k-L-1-j]) MOD n   one digit at a time
z         = x MOD n                         after k-L digits
```

Per digit the routine shifts the accumulator, folds the shifted-out top limb
`t` as `t*C`, folds the fold's own carry `h` as `h*C`, and performs one
mask-restored conditional subtraction of `n` (`add`/`adc` carry chain,
`sbb r,r` mask, masked borrow chain). The loop rewrites `r8..r11`, so the final
stored words come from the loop — exactly the class difference XCII.597 stopped.
The routine also takes `k < L` through a zero-fill/copy path and `k = L` straight
to writeback.

| L | C | modulus `n` | object sha256 | bytes | executed | exit | span |
|---|---|---|---|---|---|---|---|
| 4 | 1 | `0xffff…ffff` (`2^256-1`) | `5ab06f0bb4adcddcbf8bc08cce33361fb407611d570c888b3cd05a5e664d1d37` | 880 | 72 | `0x109` | `0x114` |
| 4 | 3 | `0xffff…fffd` (`2^256-3`) | `f02737feaa709b4e6292660ebe30f78b39babc5bd389d68b87b1ecf9174059e6` | 904 | 77 | `0x11c` | `0x127` |
| 6 | 1 | `2^384-1` | `0d1c2d08db4158baf28823e5dece4b2a9ba683909a3f0eeef4c7284838b56407` | 992 | 100 | `0x173` | `0x17e` |
| 6 | 3 | `2^384-3` | `a087de5ed76230f5581d8e2113f98dfa5878db2765aa09d1c94a0dfb43d7ca14` | 1008 | 105 | `0x186` | `0x191` |
| 8 | 1 | `2^512-1` | `9da5c8e79d7992c8732954d64a6c6fabb5d8e5c6d032a0afa4eca5a16fc4e7b1` | 1088 | 128 | `0x1d9` | `0x1e4` |
| 8 | 3 | `2^512-3` | `4e299d8eb7fa821dbecfa8fc5d069048c39a7c6933150a0f8e80c231b7368a64` | 1112 | 133 | `0x1ec` | `0x1f7` |

The `.S` sources, HOL queries, the additive modulus module
`dev_moduli_mod.ml`, and `manifest.json` are under `research/dev-corpus/mod/`;
the object files are git-ignored (`*.o`).

### 1.1 Numeric self-check (native x86-64, 5000 vectors)

`--selfcheck` links the actual objects into a C harness and checks
`z = x MOD n` on vectors whose input length spans **below, at and above** the
field width (`k = 0,1,L-1,L,L+1,2L-1,2L,3L+1` plus random lengths up to `3L+1`),
and that the input limbs and the two words past `z` are untouched.

```console
$ tools/cap.sh 8G -- python3 tools/dev_corpus_mod.py --selfcheck --trials 5000
bignum_mod_varlen_dev_c1_n4 n=4 cases=5024 ok=5024
bignum_mod_varlen_dev_c3_n4 n=4 cases=5024 ok=5024
bignum_mod_varlen_dev_c1_n6 n=6 cases=5024 ok=5024
bignum_mod_varlen_dev_c3_n6 n=6 cases=5024 ok=5024
bignum_mod_varlen_dev_c1_n8 n=8 cases=5024 ok=5024
bignum_mod_varlen_dev_c3_n8 n=8 cases=5024 ok=5024
cap.sh: group=611176 rc=0 sampled_group_peak_rss_kb=24068 max_process_vmhwm_kb=24384
```

### 1.2 Emission (development-exposed)

All six emit with the current release emitter and the
`--dev-object-root research/dev-corpus` allowance:

```console
c1_n4 rc=0 ffb99c27a36c1cb224320d7007eb4971bc0b897f925b9a9e862195f4e5205fe8 2159
c3_n4 rc=0 2ba7d4d79daa59bbc110b0588568d23b3775cd07291309aac2c350d63d57f5ea 2159
c1_n6 rc=0 1103a15057f5acec211a1898bef217698bc7b8e37611995bbfa8b5adcfa7f5b0 2184
c3_n6 rc=0 14a75924751fdad459f331a34e91b916c8fd6f9116ee76621afbcd02d605d039 2184
c1_n8 rc=0 bf0b7b8a7019bc868db36726ccaecf3ab1e5d59fc12bfcfd44ddb5ed24683d12 2208
c3_n8 rc=0 3b1ddce9f9bc422cd117e54f03d9c6f70f6ac45380cb7b0ee3c073ff43e400c2 2208
```

The route line for the captured width is:

```text
ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial
ROUTE_REASON reason=varlen-mod-x86 limbs=4 chain=[9, 10, 11, 12] flag=12 mask=13 restore=[16, 17, 18, 19] head=22 test=49 tail=49 counter=RSI result=["R8", "R9", "R10", "R11"] input=RCX
```

## 2. The invariant, stated once

At the loop head with `i` digits still to consume, the accumulator holds the
prefix residue and the loop test is explicit:

```text
\i s.
    read RSI s = word i
 /\ read RCX s = x
 /\ bignum_of_wordlist [read R8 s; read R9 s; read R10 s; read R11 s]
      = (n DIV 2 EXP (64 * i)) MOD n_mod
 /\ (read ZF s <=> read RSI s = word 0)
```

- **Initialisation** (`i = k - L`, at the loop head): the top `L` digits reduced
  once equal `(n DIV B^(k-L)) MOD n_mod`.
- **Preservation** (one digit): `(n DIV B^(i+1)) MOD n_mod` becomes
  `(n DIV B^i) MOD n_mod`, because the next digit is `bigdigit n i` and
  `B^L == C (mod n)`.
- **Termination** (`i = 0`): `(n DIV B^0) MOD n_mod = n MOD n_mod`, which the
  writeback stores.
- The branch state is explicit: `ZF` is exactly `RSI = 0`, so the loop-back test
  is decided without guessing.

The recogniser `shape::classify_varlen_mod_x86` (a separate plan, not the
one-shot `classify_mod_condsub_x86`) names the initial chain, flag, `sbb r,r`
mask and initial restore, the decoded loop head/test/tail, the counter, the
result registers and the input pointer. On the same slice the one-shot
classifier returns `mod-condsub-x86-restore-mismatch`; the new test
`the_digit_serial_varlen_mod_is_recognised_and_not_one_shot` pins both facts.

The emitter (`emit::varlen_mod_x86_tactic`) applies
`ENSURES_WHILE_PADOWN_TAC (k - L) 0 head test invariant` and routes the
boundary, initialisation, preservation, back-edge and exit premises **by
identity** through `arith_derive::padown_obligations` /
`route_obligation`. Each arithmetic premise is attached through a fail-closed
wrapper: a simulation that does not apply leaves the goal untouched and prints
`VARLEN_MOD_INIT_FAIL` / `_STEP_FAIL` / `_BACK_FAIL`, never a silently
mis-mapped premise.

## 3. Kernel verdict

Capture binding: `sealed_capture.sh` with an absolute `--workdir`,
`--arch x86`, `--exec-ctor X86_MK_CORE_EXEC_RULE`, cap `3G`, timeout `900`, the
additive `dev_moduli_mod` module and a scratch sealed manifest
`.bench/xcii598/x86-mod-manifest.json`
(`sha256 44f720b89446582128749ddf32fe42a2697f7beb113215555902bcbe27cf100c`).

```console
$ tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT \
    --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt \
    --library-dir .bench/xcii598/gen --extra-module dev_moduli_mod \
    --sealed-manifest .bench/xcii598/x86-mod-manifest.json \
    --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
    --answer .bench/xcii598/c1n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
    --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii598/capture-c1n4d \
    --cap 3G --timeout 900
===EXPECTED=== 1e9c307908b53c3cafc3d655479562207f09438c5ddafb18ba8d150aafb11ac8
===RESIDUAL===
6 subgoals (6 total)
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
```

**Verdict: not settled (no `status=checked`).** The six residual subgoals are the
two pre-loop cases and the four `PADOWN` premises:

1. **Exit** (`RSI = 0` at the test → postcondition): the stored-limb bridge
   `bignum_of_wordlist [R8..R11] = n MOD n_mod` to
   `bignum_from_memory (z,4) = n MOD n_mod`.
2. **Preservation** (one digit): after the body is simulated the residual is the
   modular recurrence plus the index arithmetic:

   ```text
   word_sub (word (i + 1)) (word 1) = word i /\
   read RCX s27 = x /\
   bignum_of_wordlist [read R8 s27; read R9 s27; read R10 s27; read R11 s27] =
   (n DIV 2 EXP (64 * i)) MOD n_dev_c1_n4 /\
   (val (word_sub (word (i + 1)) (word 1)) = 0 <=>
    word_sub (word (i + 1)) (word 1) = word 0)
   ```

   with the body's per-limb `add/adc` and mask word facts among the hypotheses
   (the `MAYCHANGE` frame lists `R15, R11, R10, R9, R8, RBP, ZF, SF, PF, CF, OF,
   AF, RSI`). The missing step is exactly the digit recurrence over the
   folded top limb: `(m*B + d) MOD n = (t_lo + t_hi*C + h*C) MOD n`.
3. **Back edge** (test → head): `(if ~(word i = word 0) then head else writeback)
   = head`, i.e. the branch decision from `0 < i` and `val(word i) = i`.
4. **Initialisation** (entry → head): the not-taken digit guard and the word
   subtraction:

   ```text
   (if val (word_sub (word k) (word 4)) = 0 then pc + 250 else pc + 96) =
   pc + 96 /\
   word_sub (word k) (word 4) = word (k - 4)
   ```
5–6. **`k < L` short path** and **`k = L` zero-trip path**: the untouched
   straight-line obligations (the fail-closed wrapper leaves them as the original
   goal).

Widths `L = 6` and `L = 8` were **not** kernel-run: the brief makes them
conditional on `L = 4` settling, and it did not. Their objects and emitted
answers are recorded above; the same recogniser and invariant are width-generic
(only `L` and the offsets change).

## 4. Benchmark target

**Not touched.** Per the brief, `x86.bignum_mod_n256.BIGNUM_MOD_N256_CORRECT`
was only re-decoded read-only to confirm the baseline refusal:

```console
$ target/release/emit_x86 --object .bench/s2n-bignum/x86/p256/bignum_mod_n256.o \
    --query .bench/xcii597/queries/x86.bignum_mod_n256.BIGNUM_MOD_N256_CORRECT.txt \
    --theorem BIGNUM_MOD_N256_CORRECT --op mod --mode answer --out /tmp/base.answer
ROUTE_REASON reason=mod-condsub-x86-structure detail=mod-condsub-x86-restore-mismatch
REFUSED by structure: ... (reason=mod-condsub-x86-restore-mismatch)
```

With the new recogniser it advances to the same class as the private corpus
(`ROUTE_SELECTION basis=conclusion class=mod-varlen-digit-serial`), but it was
not emitted into a benchmark answer or a capture, because the corpus did not
settle.

## 5. Ledger, coverage, fold

- **Rows entering the ledger:** none.
- **New coverage count:** **272 / 898 (30.29 %)** — unchanged (ARM 128 / 463,
  x86 144 / 435; 0 failures; 626 unsupported). The backend does not support a
  `mod` benchmark row beyond the six already integrated in XCII.594.
- **Census refresh after the `src/` changes** (`tools/emission_census.py` over
  `.bench/xcii597/tasks.txt`, 272 rows):

  ```text
  old 272  new 272
  added 0  removed 0
  emitted_sha256 changed 0
  audit_sha256   changed 0
  matches        changed 0
  emission_path  changed 0
  emitter_source_sha256 b5d9c0a23e6a237974a482db49aa0d63ce12736d7a3c1cb4befbd5a6f5cc70e7
  ```

  No accepted emission changed: the new route only fires on the variable-length
  digit-serial remainder class, none of which is accepted.

  ```console
  $ tools/cap.sh --timeout 1800 12G -- python3 tools/evidence_dimensions.py \
      --refresh-emission research/axis-a/evidence-dimensions.csv
  refreshed research/axis-a/evidence-dimensions.csv
    rows 272
    changed 0
    emitter_source_sha256 b5d9c0a23e6a237974a482db49aa0d63ce12736d7a3c1cb4befbd5a6f5cc70e7

  $ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
  rows 272
  dimensions_checked 2448
  policy_differences_recorded 0
  allowed_transitions 0
  policy_regressions 0

  $ python3 tools/dependency_closure.py --audit
  rows 272
  components 17
  evidence_record_complete 239/272
  gaps 246
  gap_rows 33
  class recoverable-from-stored-bytes 0
  class permanently-unrecorded 231
  class policy-superseded 15
  ```

  ```console
  $ tools/cap.sh --timeout 1800 12G -- python3 tools/evidence_dimensions.py \
      --bound-observations research/axis-a/observations
  evidence_key_admitted 239 refused 33
  bound_observations: used=239 unavailable=0 current_artifact_superseded=31
  freeze_authenticity: no
  bindings: statement=272/272 executable=272/272 certificate=257/272 semantics=272/272 dependencies=272/272 target_manifest=272/272 kernel=239/272 engine=239/272 configuration=239/272 ledger=272/272 observation=272/272 transcript=239/272 verdict=272/272
  ```

  Identical to XCII.594–597; `freeze_authenticity: no` is pre-existing and
  unchanged.

## 6. Non-regression (verbatim)

```console
x86_madd             ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 169177
arm_demont_p256      f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 1681
arm_demont_p256k1    0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40 5686
arm_demont_sm2       43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 1680
arm_demont_p521      eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7 6614
x86_p256_alt         bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7 2054

demont emitted ok: 30 of 30
baseline matches: 24 of 24
montmul refusals: 6 of 6
diffs: []
```

The 36 corpus objects of XCII.587/589 are the 30 demont variants (6 ARM
`p_dev`, 3 + 3 ARM special-form, 18 x86) plus the 6 montmul refusals; all are
byte-identical / refused as before, and the 24 stored XCII.589 baselines compare
equal.

100-variant sweep (`.bench/xcii570/sweep_debug.sh .bench/xcii598/sweep
.bench/xcii464/answer`):

```text
schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

## 7. Tests (verbatim)

```console
$ tools/cap.sh --timeout 3000 12G -- cargo test --offline --lib
test result: ok. 981 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.31s

$ cargo test --offline --test axis_a_ledger
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test evidence_lifecycle
test result: ok. 25 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test structure_dispatch
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test tools_arith_derive
test result: ok. 176 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo test --offline --test tools_derive
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ tools/cap.sh --timeout 3000 12G -- cargo clippy --offline --all-targets
(no warnings or errors)
```

The new unit test
`tools::emit::shape::tests::the_digit_serial_varlen_mod_is_recognised_and_not_one_shot`
is among the 981. `tests/receipt_lint.rs` still reports the five pre-existing
offender receipts (`xcii572`, `xcii576`, `xcii582`, `xcii583`, `xcii589`); that
failure is unchanged by this task and none of those files was touched.

## 8. What was touched and how to reproduce

Written:

```text
tools/dev_corpus_mod.py
research/dev-corpus/mod/{bignum_mod_varlen_dev_c{1,3}_n{4,6,8}.S,
                          query_bignum_mod_varlen_dev_c{1,3}_n{4,6,8}.txt,
                          dev_moduli_mod.ml, manifest.json}
src/tools/shape.rs           (VarLenModX86 + classify_varlen_mod_x86 + unit test)
src/tools/emit.rs            (varlen_mod_x86_tactic + build_x86 route)
research/receipts/xcii598-varlen-mod.md
research/axis-a/current-emission.csv
```

Scratch (git-ignored) under `.bench/xcii598/`: answers, `gen/` (symlinked
approved `x25_prelude_x86`/`x25_defs` plus the additive `dev_moduli_mod`),
`x86-mod-manifest.json`, `nonreg/`, `sweep/`, and the four capture workdirs.
`.bench/s2n-bignum`, `.bench/ml_files`, `setup.ml`, `TODO.md` and
`research/sealed/**` were read-only or untouched. No human proof was opened; the
capture manifest records `upstream_proof=… reachable=no read=no`.

Reproduce:

```console
python3 tools/dev_corpus_mod.py --selfcheck --trials 5000
target/release/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
  --query research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt \
  --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT --op mod \
  --dev-object-root research/dev-corpus --mode answer --out .bench/xcii598/c1n4.answer
tools/sealed_capture.sh --task x86.bignum_mod_varlen_dev_c1_n4.BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT \
  --arch x86 --statement research/dev-corpus/mod/query_bignum_mod_varlen_dev_c1_n4.txt \
  --library-dir .bench/xcii598/gen --extra-module dev_moduli_mod \
  --sealed-manifest .bench/xcii598/x86-mod-manifest.json \
  --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
  --answer .bench/xcii598/c1n4.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii598/capture-c1n4d --cap 3G --timeout 900
```

## 9. Working tree

```text
 M research/axis-a/current-emission.csv
 M src/tools/emit.rs
 M src/tools/shape.rs
?? research/dev-corpus/mod/
?? tools/dev_corpus_mod.py
```

The object files under `research/dev-corpus/mod/` are git-ignored (`*.o`).

---

## 10. Continuation — the digit recurrence lemma and the preservation context (XCII.598a)

### 10.1 The lemma (kernel-checked)

`research/dev-corpus/mod/dev_moduli_mod.ml` now defines the reusable `num`
recurrence, parameterised by the decoded `B`, `L`, `C` and the body's fold
equations:

```text
DEV_DIGIT_RECURRENCE
  |- !B L C m d tlo thi h w w2.
       m * B + d = tlo + thi * (B EXP L) /\
       tlo + thi * C = w + h * (B EXP L) /\
       w2 = w + h * C /\
       C <= B EXP L
       ==> (m * B + d) MOD ((B EXP L) - C)
           = w2 MOD ((B EXP L) - C)
```

Proof (in the module, so it is kernel-checked when the helper library is
compiled and loaded by the capture):

1. add `(thi+h)*C` to the first equation and regroup with the second and
   third: `(m*B+d) + (thi+h)*C = w2 + (thi+h)*(B EXP L)`;
2. rewrite `(thi+h)*(B EXP L) = (thi+h)*C + (thi+h)*((B EXP L)-C)`
   (`GSYM LEFT_ADD_DISTRIB`, `C <= B EXP L`);
3. cancel `(thi+h)*C` with the fixed-x instance of
   `a + x = b + (x + y) ==> a = b + y`;
4. `MOD_MULT_ADD`.

The probe `(.bench/xcii598/probe/recur.ml)` printed `recur: PROVED`; the
module then compiled under `tools/cap.sh --timeout 900 3G` and the capture
loaded it (`dev_moduli_mod.cmx` digest changes, recorded in the manifest).

### 10.2 Wiring the preservation obligation

The preservation branch of `emit::varlen_mod_x86_tactic` was changed in three
steps:

- **v1 (capture `c1n4d`)** — `sim_plain` over the body.  The residual had only
  22 hypotheses: `read RSI s27`, the flag facts and `read RIP s27`, **no body
  register equations**.  `X86_SINGLE_STEP_TAC`'s `DISCARD_OLDSTATE_TAC` had
  removed every equation that mentions an older state, so the fold could not
  be read off.
- **v2 (capture `c1n4e`)** — `X86_ACCSTEPS_TAC` over the body's carry steps
  (relative indices `7..20,23..26`).  The residual was unchanged: the
  accumulator equations still referenced older states and were discarded.
- **v3 (capture `c1n4f`, final)** — the `X86_STEP_KEEP_TAC` /
  `X86_VACCSTEP_KEEP_TAC` pattern (the XCII.338/XCI.185 madd stepper): every
  body step keeps the value equations for `R8,R9,R10,R11,R15,RBP,RSI`, and the
  carry steps are accumulated.  `ACCUMULATOR_POP_ASSUM_LIST(MP_TAC o
  end_itlist CONJ o DESUM_RULE)` then exposes the accumulator equations.

The subgoal count is still **6**, but the preservation context changed from
22 hypotheses to **≈1450** (the `sum_s*`/`carry_s*` equations and the
pre-state register links).  The preservation goal is now explicit:

```text
&(val sum_s7) = -- &2^64 * bitval carry_s7 + &(val (read R11 s0)) + &d
...
&(val sum_s12) = &bitval carry_s10 + -- &2^64 * bitval carry_s12
                 + &(val (read R11 s0)) + &d
==> word_sub (word (i + 1)) (word 1) = word i /\
    read RCX s27 = x /\
    bignum_of_wordlist
      [word_sub (word_add sum_s12 (word 1))
         (word_and (word_not (word_neg (word (bitval carry_s19)))) (word 1));
       sum_s24;
       word_sub (word_add sum_s14 (word (bitval carry_s17)))
         (word (0 + bitval carry_s24)); sum_s26] =
      (n DIV 2 EXP (64 * i)) MOD n_dev_c1_n4 /\
    (val (word_sub (word (i + 1)) (word 1)) = 0 <=>
     word_sub (word (i + 1)) (word 1) = word 0)
```

where `d` is the loaded digit term (the `bytes64` read at
`word_add (read RCX s4) (word (8 * i))`).  The remaining close is the
instantiation of `DEV_DIGIT_RECURRENCE` with

```text
m   = bignum_of_wordlist [read R8 s0; read R9 s0; read R10 s0; read R11 s0]
thi = val (read R11 s0)
h   = bitval carry_s7
w2  = the word list above
B   = 2^64,  L = 4,  C = 1
```

and the two `DIV` facts `n DIV B^i = (n DIV B^(i+1))*B + bigdigit n i` and
the loaded word `= bigdigit n i`.  That instantiation was not completed inside
the 120-minute budget.  **No `NUMBER_RULE` refusal was produced** — the
recurrence lemma itself proves; the missing piece is the tactic-level
instantiation and the `DIV`/`bigdigit` transport, not the arithmetic.

### 10.3 Verdicts

- **L = 4:** still **not settled** (6 subgoals, `MissingVerdict`).  Trajectory:
  `d` (no body facts) → `e` (ACCSTEPS, facts discarded) → `f` (keep-stepper,
  facts present; goal explicit).  No `VARLEN_MOD_INIT/STEP/BACK_FAIL` message
  in `f`: the stepper applies.
- **L = 6, L = 8:** not kernel-run (conditional on L = 4).
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows; coverage unchanged at **272 / 898 (30.29 %)**.
- Captures used in this continuation: **2** (`c1n4e`, `c1n4f`), total **6 / 8**
  including the four earlier runs; time ≈ 100 minutes.

### 10.4 Non-regression (verbatim)

```text
x86_madd             ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 169177
arm_demont_p256      f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 1681
arm_demont_p256k1    0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40 5686
arm_demont_sm2       43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 1680
arm_demont_p521      eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7 6614
x86_p256_alt         bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7 2054

demont emitted ok: 30 of 30   baseline matches: 24 of 24   montmul refusals: 6 of 6   diffs: []

schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

```text
cargo test --offline --lib                         981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle     25 passed; 0 failed
cargo test --offline --test structure_dispatch     33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive     176 passed; 0 failed
cargo test --offline --test tools_derive           33 passed; 0 failed
cargo clippy --offline --all-targets               no warnings or errors
```

### 10.5 Census

`src/tools/emit.rs` changed, so the census was refreshed:

```text
old 272  new 272   added 0   removed 0
emitted_sha256 changed 0
audit_sha256   changed 0
matches        changed 0
emission_path  changed 0
emitter_source_sha256 f41a7a744036ee16be7260a6ffeeefee45fce07b37456992290874ec485c2d77
```

`evidence_dimensions --refresh-emission`: rows 272, changed 0;
`--check-dimensions`: 2448 checked, 0 regressions; `dependency_closure --audit`
and `--bound-observations` identical to XCII.597 (§5).

### 10.6 Working tree at the end of the continuation

```text
 M research/axis-a/current-emission.csv
 M src/tools/emit.rs
 M tools/dev_corpus_mod.py
 M research/dev-corpus/mod/dev_moduli_mod.ml
?? research/receipts/xcii598-varlen-mod.md   (appended, already tracked content)
```

(`research/dev-corpus/mod/*.o` remain git-ignored; `src/tools/shape.rs` is
unchanged from the committed recogniser.)

---

## 11. Continuation — transport/correction lemmas and the instantiation boundary (XCII.598b)

### 11.1 Lemmas added (kernel-checked in `dev_moduli_mod.ml`)

```text
DEV_HIGHDIGIT_STEP
  |- !n i. highdigits n i =
           2 EXP 64 * highdigits n (i + 1) + bigdigit n i
     (transport: HIGHDIGITS_STEP; highdigits n i = n DIV 2^(64i))

DEV_BIGDIGIT_READ
  |- !a k s i. i < k
       ==> bigdigit (bignum_from_memory (a,k) s) i =
           val (read (memory :> bytes64 (word_add a (word (8 * i)))) s)
     (BIGDIGIT_BIGNUM_FROM_MEMORY)

DEV_CORRECTION
  |- !E C w2. C <= E /\ w2 < 2 * (E - C)
       ==> (if E <= w2 + C then (w2 + C) - E else w2)
           = w2 MOD (E - C)
     (MOD_CASES; the masked one-shot subtraction of C)
```

`DEV_HIGHDIGIT_STEP`, `DEV_BIGDIGIT_READ` and `DEV_CORRECTION` were each proved
standalone (`(.bench/xcii598/probe/recur2.ml)` printed `transport: PROVED`,
`bigdigit_read: PROVED`, `correction: PROVED`), then placed in the helper module
with `open X25_prelude_x86`.  The module compiles and the capture loads it.
`DEV_DIGIT_RECURRENCE` (XCII.598a) is unchanged.

### 11.2 The instantiation attempt and the exact boundary

The emitted preservation branch now ghosts the pre-state accumulator:

```text
GHOST_INTRO_TAC `m0:num` `\s. bignum_of_wordlist [read R8 s; read R9 s;
                                                 read R10 s; read R11 s]`
```

and keeps the body's register equations with `X86_VACCSTEP_KEEP_TAC` plus
`ACCUMULATOR_POP_ASSUM_LIST`.  The kernel residual (`capture-c1n4g`) shows the
boundary precisely.  The preservation pre-state contains

```text
13 [`read RIP s0 = word (pc + 96)`]
14 [`read RSI s0 = word (i + 1)`]
15 [`bignum_of_wordlist [read R8 s0; read R9 s0; read R10 s0; read R11 s0] = m0`]
16 [`bignum_of_wordlist [read R8 s1; read R9 s1; read R10 s1; read R11 s1] = m0`]
```

but **not** `m0 = (n DIV 2 EXP (64 * (i + 1))) MOD n_dev_c1_n4`.  The
`GHOST_INTRO` theorem puts the ghost *definition* `f s = m0` in the pre, while
the residual pre-invariant's MOD conjunct is absent; the `DISCARD_OLDSTATE_TAC`
inside `X86_SINGLE_STEP_TAC` then keeps only the `f s = m0` chain.  Consequently
`DEV_DIGIT_RECURRENCE`'s first premise

```text
m * B + d = tlo + thi * B^L
```

cannot be discharged with `m = (n DIV B^(i+1)) MOD n`: the required hypothesis
is not in context.  The accumulator facts themselves are all present (the
`DESUM_RULE` conjunction with `sum_s7..sum_s26` and `carry_s7..carry_s26`
becomes the antecedent of the residual), and the fold identities follow from
them by `REAL_ARITH`; it is the **pre-invariant** that is lost, not the
arithmetic.  Closing this needs the pre-invariant carried state-free (for
example a `GLOBALIZE_PRECONDITION_TAC`-style transport of the MOD conjunct, or
an induction invariant stated over `m0` *before* the ghost split).  That is a
change of mechanism, so the instantiation was stopped here rather than guessed.

The residual is still **6 subgoals**, with the preservation goal

```text
(sum_s/carry_s conjunction)
==> word_sub (word (i + 1)) (word 1) = word i /\
    read RCX s27 = x /\
    bignum_of_wordlist
      [word_sub (word_add sum_s12 (word 1))
         (word_and (word_not (word_neg (word (bitval carry_s19)))) (word 1));
       sum_s24;
       word_sub (word_add sum_s14 (word (bitval carry_s17)))
         (word (0 + bitval carry_s24)); sum_s26] =
      (n DIV 2 EXP (64 * i)) MOD n_dev_c1_n4 /\
    (val (word_sub (word (i + 1)) (word 1)) = 0 <=>
     word_sub (word (i + 1)) (word 1) = word 0)
```

### 11.3 Subgoal trajectory (all runs)

| capture | preservation context | subgoals |
|---|---|---|
| `c1n4d` | plain `sim_plain`: 22 hyps, no body equations | 6 |
| `c1n4e` | `X86_ACCSTEPS_TAC`: equations discarded | 6 |
| `c1n4f` | keep-stepper + accumulator pop: ≈1450 hyps, sums present | 6 |
| `c1n4g` | + `GHOST_INTRO` of `m0`: sums + `f s0 = m0`; pre MOD conjunct absent | 6 |

### 11.4 Verdicts

- **L = 4:** not settled (6 subgoals; `MissingVerdict`).  Captures in this
  continuation: **1** (`c1n4g`); total **7 / 8**.
- **L = 6, L = 8:** not kernel-run.
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows.  **Coverage:** unchanged **272 / 898 (30.29 %)**.

### 11.5 Non-regression (verbatim)

```text
x86_madd             ac6c4c0ed89f6988a3a00245e19ddac55f641138b5bcc53dad856d311b9ca927 169177
arm_demont_p256      f9e95c242bebbfd62c1c89dd4da49dee66ad24e943d311e95d7ea5a9d0790638 1681
arm_demont_p256k1    0dd3a8169b99fd28fe9d247cf8ae2ea3b870faffac216dca50c5979a0dcedc40 5686
arm_demont_sm2       43e574f7016585158a532fa94916176b1f4ce40fcb53fd7150f6f9f61c247bf7 1680
arm_demont_p521      eb8d0c4e6abca7f424c92b50389d5e9782bca48465a97e3b308425c0ad87d3a7 6614
x86_p256_alt         bd4904baaff7ae9d79034190d672db1978a30982baaffb5d54ce02a844bb6ab7 2054

demont emitted ok: 30 of 30   baseline matches: 24 of 24   montmul refusals: 6 of 6   diffs: []

schedule_reordering: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

```text
cargo test --offline --lib                         981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle     25 passed; 0 failed
cargo test --offline --test structure_dispatch     33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive     176 passed; 0 failed
cargo test --offline --test tools_derive           33 passed; 0 failed
cargo clippy --offline --all-targets               no warnings or errors
```

### 11.6 Census

Refreshed after the `src/tools/emit.rs` change: 272→272, added/removed 0,
`emitted_sha256` / `audit_sha256` / `matches` / `emission_path` changed 0,
`emitter_source_sha256 = b463e4615c48a06f28cbc5ebbca0abcff1232085a800ea9eb236b9769ccfab65`.
`evidence_dimensions --check-dimensions`: 2448 checked, 0 regressions;
`dependency_closure --audit` identical to §10.

### 11.7 Working tree

```text
 M research/axis-a/current-emission.csv
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M research/receipts/xcii598-varlen-mod.md
 M src/tools/emit.rs
 M tools/dev_corpus_mod.py
```
