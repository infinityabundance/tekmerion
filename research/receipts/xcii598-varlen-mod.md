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

---

## 12. Continuation — the preservation pre-state carries the residue identity (XCII.598c)

### 12.1 Chosen mechanism and why

The XCII.598b diagnosis was exact: `ENSURES_WHILE_PADOWN_TAC` splits the
invariant body at the **top-level** `/\` into `p` (threaded through the
preservation *pre*state) and `q` (post-state only), and the flat invariant put
the residue conjunct in `q`, so the preservation pre carried only
`read RSI = word (i+1)` and `DEV_DIGIT_RECURRENCE` could not be instantiated.

This turn picks **approach 3**: restate the invariant so the register links and
the residue identity are the first (grouped) conjunct `p`, and only the
zero-flag link is `q`:

```text
\i s. (read RSI s = word i
       /\ read RCX s = x
       /\ bignum_of_wordlist [read R8 s; read R9 s; read R10 s; read R11 s]
            = (n DIV 2 EXP (64 * i)) MOD n_mod)
       /\ (read ZF s <=> read RSI s = word 0)
```

The wrapper in `.bench/xcii34/gen/x25_prelude_x86.ml`
(`ENSURES_WHILE_PADOWN_TAC = fun b a pc1 pc2 pqiv -> strip_abs pqiv; dest_conj`
`bods`) then places `p` in the preservation pre, so the residue identity is a
pre-state hypothesis.  The XCII.598b ghost is **deleted** — it is redundant once
`p` carries the conjunct, and the failed `GHOST_INTRO_TAC` of the MOD term is
gone.  This changes the emitted invariant shape only; the lemma, the recogniser
and the route are unchanged.

Justification for approach 3 over 1/2: approaches 1 and 2 both require the MOD
conjunct to be reachable in the padown pre before any ghost/extraction can act,
and the `dest_conj` split is exactly what removes it.  Grouping the conjunct in
`p` is the single placement that the rule threads through the preservation pre;
a ghost of a term that is not already in `p` cannot manufacture it (that was the
`c1n4h` `MATCH_MP_TAC: No match`).

### 12.2 Hypothesis list at the recurrence application point

Capture `c1n4j` (the preservation subgoal) shows, at the point where
`DEV_DIGIT_RECURRENCE` must be applied (hyp numbers verbatim):

```text
 14 [`read RSI s0 = word (i + 1)`]
 15 [`read RCX s0 = x`]
 16 [`bignum_of_wordlist [read R8 s0; read R9 s0; read R10 s0; read R11 s0] =
        (n DIV 2 EXP (64 * (i + 1))) MOD n_dev_c1_n4`]
...
371 [`read CF s10 <=> carry_s10`]
930 [`read CF s19 <=> carry_s19`]
...
1565 [`&(val sum_s26) =
        -- &1 * &(bitval carry_s25) + &18446744073709551616 * &(bitval carry_s26)
        + &(val (word_add sum_s15 (word (bitval carry_s18))))`]
...   (the DESUM_RULE equations sum_s23..sum_s26, sum_s12..sum_s20, sum_s7..sum_s11)
1582 [`&(val sum_s7) =
        -- &18446744073709551616 * &(bitval carry_s7)
        + &(val (read R11 s0)) + &(val (read (memory |> bytes64 (word_add x
            (word (8 * val (word (i + 1)) + 18446744073709551608)))) s4))`]
```

So both the residue identity `m = (n DIV B^(i+1)) MOD n` (with `m =
bignum_of_wordlist [read R8 s0; ..; read R11 s0]`) and the body's fold equations
(`sum_s7..sum_s26`, `carry_s7..carry_s26`, the `DESUM_RULE` conjunction) are
hypotheses at the recurrence point.  The fold carry `h` captured by the
`adc rbp,0` step is `sum_s11 = bitval carry_s10` (the equations give
`&(val sum_s11) = --&B*&(bitval carry_s11) + &(bitval (read CF s10)) +
&(val (read RBP s10))`, and `read RBP s10 = 0`, `carry_s11 = 0`).

### 12.3 Subgoal trajectory

| capture | change | preservation context | subgoals |
|---|---|---|---|
| `c1n4i` | paired invariant, ghost deleted | pre carries `[16] m = (n DIV B^(i+1)) MOD n`; DESUM conjunction as the goal antecedent | 6 |
| `c1n4j` | `+ DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC)` | DESUM fold equations introduced as **hypotheses**; isolated post-goal | 6 |

Both captures are `MissingVerdict` / `sealed: REFUSED` with RC=5; the
adjudicator sees the residual, not a verdict.

### 12.4 Residual

The preservation subgoal is now the isolated post conjunction (the `==>` is
discharged; the DESUM facts are hypotheses):

```text
word_sub (word (i + 1)) (word 1) = word i /\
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

The remaining arithmetic is the instantiation of `DEV_DIGIT_RECURRENCE`
(`m := bignum_of_wordlist [read R8 s0; ..; read R11 s0]`, `thi := val (read R11 s0)`,
`h := sum_s11 = bitval carry_s10`, `tlo`/`w`/`w2` from the `sum_s*` equations)
followed by the `DEV_CORRECTION` close of the masked final value, with the two
`n DIV B^i` transport facts (`DEV_HIGHDIGIT_STEP`, `DEV_BIGDIGIT_READ`).  The two
easy conjuncts are `word_sub (word (i+1)) (word 1) = word i` (standard word
arithmetic) and `VAL_EQ_0`.

The close was **not** completed this session; the residual above is the exact
remaining goal.  No axiom and no alternate mechanism was substituted.  A probe
check (`.bench/xcii598/probe/wordlemmas.ml`, `cap.sh 3G`) proved
`val_zero` (`val w = 0 <=> w = word 0` is exactly `VAL_EQ_0`); the
`word_sub (word (i+1)) (word 1) = word i` reduction is standard but was not
finished before the budget was spent.

The other five subgoals remain as in XCII.598b: initialisation (top-`L`
reduction), exit (`i = 0` store bridge), back-edge, and the `k = L` / `k < L`
straight-line cases.

### 12.5 Verdicts

- **L = 4:** not settled (6 subgoals; `MissingVerdict`).  Captures this
  continuation: **2** (`c1n4i`, `c1n4j`); one kernel process at a time.
- **L = 6, L = 8:** not kernel-run (gated on L = 4 settling).
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows.  **Coverage:** unchanged **272 / 898 (30.29 %)**.
- Development-exposed; **no sealed claim**.

### 12.6 Non-regression (verbatim)

The 30 named and corpus demont emissions (`.bench/xcii598/nonreg_check.py`,
debug `emit`/`emit_x86`, all `MATCH`, `total=30 diff=0`):

```text
x86_madd                     rc=0 ac6c4c0ed89f6988 169177 MATCH
arm_demont_p256              rc=0 f9e95c242bebbfd6   1681 MATCH
arm_demont_p256k1            rc=0 0dd3a8169b99fd28   5686 MATCH
arm_demont_sm2               rc=0 43e574f701658515   1680 MATCH
arm_demont_p521              rc=0 eb8d0c4e6abca7f4   6614 MATCH
x86_p256_alt                 rc=0 bd4904baaff7ae9d   2054 MATCH
arm_corpus_demont_n4..n9      rc=0 MATCH  (6/6)
x86_corpus_{lg,adx,sf}_n4..n9 rc=0 MATCH  (18/18)
total=30 diff=0
```

The 6 montmul corpus refusals (`--op montmul`, all `rc=1`, no answer):

```text
n=4..9 rc=1 out_exists=no   reason=montgomery-word-no-nprime-multiply   (6 of 6)
```

100-variant sweep (`.bench/xcii570/sweep_debug.sh .bench/xcii598/sweep5
.bench/xcii464/answer`):

```text
schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
```

```text
cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings or errors)
```

### 12.7 Census

Refreshed after the `src/tools/emit.rs` change (debug emitters): 272 rows,
emitted / audit / matches / emission_path changed **0**; only the emitter
identity columns (`emitter_source_sha256`, `emitter_bytes_sha256`,
`compiler_revision`) changed, 272 rows re-measured, new
`emitter_source_sha256 = 34e35f6732dc1c7a59ea45815d8407aa4bbdb352e74ab10cc7d7b43039a45b8e`.
`evidence_dimensions.py --refresh-emission` → `changed 0`; `--check-dimensions`
→ 2448 checked, `policy_regressions 0`; `dependency_closure.py --audit`
identical to §10 (239/272 complete; 246 gaps; 33 gap rows).

### 12.8 Working tree

```text
 M research/axis-a/current-emission.csv
 M src/tools/emit.rs
```

---

## 13. Continuation — the two easy conjuncts close; the bignum conjunct is isolated (XCII.598d)

### 13.1 What closed

The preservation post-goal (XCII.598c §12.4) is a 3-way conjunction
`A /\ B /\ C`.  This continuation closes the two easy conjuncts in the emitted
`body_sim` with `REPEAT CONJ_TAC THENL [ <A> ; ALL_TAC ; <C> ]`:

* `A: word_sub (word (i+1)) (word 1) = word i`.  Proved by
  `REWRITE_TAC[GSYM VAL_EQ; VAL_WORD_SUB_CASES; DIMINDEX_64]`, the val facts
  `val(word(i+1)) = i+1`, `val(word 1) = 1`, `val(word i) = i` (each from
  `VAL_WORD_EQ`/`VAL_WORD_1`, bound `i+1 < 2^64` derived from `i < k-4` and
  `k < 2^EXP 64` via `UNDISCH_TAC`+`ARITH_TAC`), then
  `SIMP_TAC[ARITH_RULE `1 <= (i:num)+1`] THEN ARITH_TAC`.
* `C: (val(word_sub (word (i+1)) (word 1)) = 0 <=> word_sub ... = word 0)` is
  `REWRITE_TAC[VAL_EQ_0]`.

Both were proved standalone first (`.bench/xcii598/probe/wordlemmas.ml`,
`cap.sh 3G`): `step_word: PROVED`, `step_val_eq: PROVED`.

### 13.2 The OOM and the fix

The first attempt used `ASM_ARITH_TAC` for the val bounds.  On the
post-`ACCUMULATOR_POP` context (~1582 hypotheses carrying the `sum_s*`/`carry_s*`
terms) this aborted at the 3G cap:

```text
capture-c1n4k: Fatal error: allocation failure during minor GC
cap.sh: group=740822 rc=134 sampled_group_peak_rss_kb=2880124   (2.88 GB, 3G cap)
```

Replacing `ASM_ARITH_TAC` with the targeted `UNDISCH_TAC `k < 2 EXP 64` THEN
UNDISCH_TAC `i < k - 4` THEN ARITH_TAC` (no hypothesis scan) keeps the close at
`362588 KB` (0.36 GB) under the same 3G cap — no 6G run was needed.

### 13.3 The isolated residual (capture `c1n4l`)

With `A` and `C` discharged, the preservation subgoal is now the **single**
bignum equality (all `DESUM_RULE` `sum_s*`/`carry_s*` equations and the
pre-state `m = (n DIV 2 EXP (64*(i+1))) MOD n` are hypotheses):

```text
bignum_of_wordlist
 [word_sub (word_add sum_s12 (word 1))
  (word_and (word_not (word_neg (word (bitval carry_s19)))) (word 1));
  sum_s24;
  word_sub (word_add sum_s14 (word (bitval carry_s17)))
  (word (0 + bitval carry_s24)); sum_s26] =
 (n DIV 2 EXP (64 * i)) MOD n_dev_c1_n4
```

`c1n4l` is `MissingVerdict` / `sealed: REFUSED`, RC=5, peak `362588 KB`.
Subgoal count stays 6 (the preservation is now one isolated goal instead of the
3-way conjunction).

### 13.4 Feasibility probe of the bignum close (`.bench/xcii598/probe/telescope.ml`)

The planned close is the one in the brief: expand `bignum_of_wordlist` to
`Σ B^k·val(word_k)`, use `DEV_HIGHDIGIT_STEP` for the RHS, instantiate
`DEV_DIGIT_RECURRENCE` (`m = (n DIV B^(i+1)) MOD n`, `d = bigdigit n i`,
`thi = val(read R11 s0) = b3`, `h = sum_s11 = bitval carry_s10`), and close
the masked one-shot subtract with `DEV_CORRECTION`.  The telescope splits into

* fold-1 / premise-2: `w + h·E = tlo + thi` where `w = Σ_{k<4} B^k·val(sum_s{7+k})`;
* borrow-chain / correction: `Fin = F2 - (E-1)·carry_s19` where `F2 = Σ B^k·val(sum_s{12+k})`,
  `Fin = Σ B^k·val(sum_s{23+k})`, `E = 2^EXP 256`, `n = E - 1`.

The probe tested both in reals.  Findings recorded for the next step:

1. `REAL_ARITH_TAC` treats `E·c19` / `E = B pow 4` as **nonlinear** when `E` is a
   symbolic atom (`linear_ineqs: no contradiction` on even the algebraic
   `correction_real`).  In the actual goal `E = 2 EXP 256` is a **numeral**, so
   `E·c19` is a constant·variable and stays linear — the telescope must be run
   with the concrete powers, not symbolic `B`/`E`.
2. The `sum_s*` hypotheses are **real** (`&(val sum_sX) = …`); a real→num
   transfer (`REAL_OF_NUM_ADD`/`_MUL`/`_SUB`/`_EQ`, `VAL` facts) of the ~18
   `DESUM_RULE` equations is a prerequisite before the telescope can be stated
   in `num` and closed by `ARITH_TAC` (linear in the digit monomials with
   constant powers).
3. `Fin = F2 - (E-1)·carry_s19` and `w + h·E = tlo + thi` are both linear once
   the powers are constants; the obstruction is the real→num bridge plus the
   `val(word_add …)`/`val(word_sub …)` mod-`2^64` gates inside `sum_s15/s17/s18/s19`,
   which need the no-wrap carries (already present as `carry_s*` facts).

This is a substantial multi-component proof (real→num transfer of 18 equations +
fold-1 + borrow-chain telescope + recurrence + transport).  It was **not**
completed this session.  Per the brief the exact residual (§13.3) is recorded and
Step 2 is stopped; no axiom and no alternate mechanism was substituted.

### 13.5 Subgoal trajectory

| capture | change | subgoals | peak RSS | verdict |
|---|---|---|---|---|
| `c1n4k` | `ASM_ARITH_TAC` val bounds | — | 2.88 GB | OOM abort (rc=134) at 3G |
| `c1n4l` | targeted `UNDISCH`+`ARITH_TAC`; `A`,`C` closed | 6 | 0.36 GB | RC=5, `MissingVerdict` |

Captures this continuation: **2** (`c1n4k` aborted, `c1n4l` residual).

### 13.6 Verdicts

- **L = 4:** not settled (6 subgoals).  The preservation is reduced to the single
  isolated bignum equality `Fin = (n DIV B^i) MOD n`; `A` and `C` are discharged.
- **L = 6, L = 8:** not kernel-run (gated on L = 4).
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows.  **Coverage:** unchanged **272 / 898 (30.29 %)**.
- Development-exposed; **no sealed claim**.

### 13.7 Non-regression (verbatim)

```text
x86_madd                     ac6c4c0ed89f6988 169177 MATCH
arm_demont_p256              f9e95c242bebbfd6   1681 MATCH
arm_demont_p256k1            0dd3a8169b99fd28   5686 MATCH
arm_demont_sm2               43e574f701658515   1680 MATCH
arm_demont_p521              eb8d0c4e6abca7f4   6614 MATCH
x86_p256_alt                 bd4904baaff7ae9d   2054 MATCH
corpus demont (24)           MATCH
total=30 diff=0

montmul refusals n=4..9      rc=1 out=no   (6 of 6)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0

cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings)
```

`tests/receipt_lint.rs` still flags only the five pre-existing offenders
(`xcii572/576/582/583/589`); `xcii598` is not among them.

### 13.8 Census

Refreshed after the `src/tools/emit.rs` change (debug emitters): 272 rows; only
`emitter_sha256` changed (emitted/audit/matches/emission_path 0-changed), new
`emitter_source_sha256 = 168b65594bfdbc539b22e805f1b5b33360c3571df32adfc38398dea27bf6fa47`.
`evidence_dimensions --refresh-emission` → `changed 0`; `--check-dimensions` →
2448 checked, `policy_regressions 0`; `dependency_closure --audit` identical to
§10 (239/272 complete; 246 gaps; 33 gap rows).

### 13.9 Working tree

```text
 M research/axis-a/current-emission.csv
 M src/tools/emit.rs
```

---

## 14. Continuation — the borrow/correction telescope is kernel-checked; the transfer stops (XCII.598e)

### 14.1 What was added (kernel-checked, `research/dev-corpus/mod/dev_moduli_mod.ml`)

```text
DEV_CORR_TELESCOPE
  |- !s12 s13 s14 s15 s16 s17 s18 s19 s23 s24 s25 s26 mask
       c16 c17 c18 c19 c23 c24 c25 c26.
     s16 + 2^64*c16 = s12 + 1 /\  s17 + 2^64*c17 = s13 + c16 /\
     s18 + 2^64*c18 = s14 + c17 /\  s19 + 2^64*c19 = s15 + c18 /\
     s23 + mask = s16 + 2^64*c23 /\  s24 + c23 = s17 + 2^64*c24 /\
     s25 + c24 = s18 + 2^64*c25 /\  s26 + c25 = s19 + 2^64*c26 /\
     mask + c19 = 1 /\ c26 = 0
     ==> (s23 + 2^64*s24 + 2^128*s25 + 2^192*s26) + (2^256-1)*c19
       = (s12 + 2^64*s13 + 2^128*s14 + 2^192*s15)
```

This is the **borrow-chain + one-shot correction** telescope: the four final
limbs `s23..s26` reconstruct `fin + n*c19 = w2` (`n = 2^256-1`, `w2` the fold-2
value), so `fin = w2 MOD n` follows by `MOD_LT`/`MOD_EQ` once `fin < n` and
`w2 = fin + n*c19` are known.  Proved with `ARITH_TAC` on the concrete powers
(`2^64`,`2^128`,`2^192`,`2^256-1` as numerals → constant·variable, linear).
Module rebuilt and loaded (`cap.sh 3G`, `.bench/xcii598/probe/modload.exe`) →
`DEV_CORR_TELESCOPE: forall …` / `MODULE_LOAD_OK`.

Two mechanical facts recorded for the next step: `REAL_ARITH` requires the
powers to be **numerals** (a symbolic `E` makes `E*c19` nonlinear); and
`ARITH_TAC` proves the implication **directly** — `REPEAT GEN_TAC THEN STRIP_TAC
THEN ARITH_TAC` fails on the same goal (`linear_ineqs: no contradiction`).

### 14.2 The exact residual (unchanged from §13.3)

```text
bignum_of_wordlist
 [word_sub (word_add sum_s12 (word 1))
  (word_and (word_not (word_neg (word (bitval carry_s19)))) (word 1));
  sum_s24;
  word_sub (word_add sum_s14 (word (bitval carry_s17)))
  (word (0 + bitval carry_s24)); sum_s26] =
 (n DIV 2 EXP (64 * i)) MOD n_dev_c1_n4
```

with `m = (n DIV 2 EXP (64*(i+1))) MOD n` and the ~18 real `DESUM_RULE`
`sum_s*`/`carry_s*` equations as hypotheses (capture `c1n4l`).

### 14.3 Components and what remains

The close of §14.2 decomposes into:

1. **Borrow/correction telescope** (§14.1) — *kernel-checked* (`DEV_CORR_TELESCOPE`):
   gives `fin = w2 MOD n` once the limb equations are in `num` form.
2. **Word-expression expansion** (`val r8f = s23`, `val r10f = s25`): the goal's
   `r8f = word_sub (word_add sum_s12 (word 1)) mask` and `r10f = …` must be
   identified with `sum_s23`/`sum_s25` via `VAL_WORD_SUB`/`VAL_WORD_ADD` and the
   borrow carry `carry_s23`/`carry_s24`.  *Not done.*
3. **Real→num transfer** of the needed `DESUM_RULE` equations.  The subset
   required is **17 limb equations**: `s7,s8,s9,s10,s11` (5, fold-1),
   `s12,s13,s14,s15,s16,s17,s18,s19` (8, fold-2 and `+C`), `s23,s24,s25,s26`
   (4, borrow), plus `mask + c19 = 1` and `c26 = 0`.
   Each carries a `val(word_add …)` mod-`2^64` gate that must be resolved with
   `VAL_WORD_ADD` + the limb `< 2^64` bound (and the matching carry, e.g.
   `val(word_add s15 (word c18)) + 2^64*c19 = s15 + c18`) before `REAL_OF_NUM_*`
   gives a `num` equation.  **0 transferred in-kernel this step** (the transfer
   needs the mod-`2^64` gate lemmas, analysed but not completed).
4. **Fold-2 → recurrence**: `w2 = w1 + c10` where `w1 = Σ B^k·s_{7+k}`, then
   `DEV_DIGIT_RECURRENCE` (`m`, `d = bigdigit n i`, `thi = b3`, `h = c10`).
   Needs the register-step bridges `s13 = val(word_add s12 (word carry))` … as
   `num` no-wrap facts.  *Not done.*
5. **`DEV_HIGHDIGIT_STEP` transport**: `(m*B + d) MOD n = (n DIV B^i) MOD n`.
   *Not done.*

Steps 1 is kernel-checked; 2–5 remain.  `DEV_CORR_TELESCOPE` is the reusable
arithmetic engine for the correction half; the obstruction is the word-level
expansion and the real→num transfer through the `val(word_add …)` mod gates, not
the modular algebra.

### 14.4 Verdicts

- **L = 4:** not settled.  Preservation residual is the isolated bignum equality
  (§14.2); the two easy conjuncts remain discharged (XCII.598d).
- **L = 6, L = 8:** not kernel-run (gated on L = 4).
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows.  **Coverage:** unchanged 272 / 898 (30.29 %).
- Development-exposed; **no sealed claim**.  Captures this step: **0** (probe-only).

### 14.5 Non-regression (verbatim)

Only `research/dev-corpus/mod/dev_moduli_mod.ml` changed (the helper module);
`src/tools/emit.rs` is unchanged, so the emitter emissions are byte-identical.

```text
30 named+corpus demont emissions   total=30 diff=0 (all MATCH)
montmul refusals n=4..9            ok=6 of 6 (rc=1, no answer)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0

cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings)
```

### 14.6 Census

`src/` is unchanged this step, so the census is not re-refreshed; it remains the
§13.8 state (272 rows, green).
`evidence_dimensions --check-dimensions` and `evidence_lifecycle` stay green.

### 14.7 Working tree

```text
 M research/dev-corpus/mod/dev_moduli_mod.ml
```

---

## 15. Continuation — the real→num transfer is mechanised on all 17 shapes (XCII.598f)

### 15.1 The transfer tactic (kernel-checked, `dev_moduli_mod.ml`)

```text
DEV_TRANSFER_TAC ()
  proves a `num` goal `l = r` by lifting it to `&l = &r` (real), closing with
  the hypothesis via REAL_ARITH, then injecting through REAL_OF_NUM_EQ.
```

It works for **every signed linear `&`-combination** the `DESUM_RULE` emits:
`REWRITE_TAC[GSYM REAL_OF_NUM_ADD; GSYM REAL_OF_NUM_MUL]` expands `&(a+b)`,
`&(a*b)`; `POP_ASSUM MP_TAC THEN REAL_ARITH_TAC` closes with the hyp;
`REWRITE_TAC[REAL_OF_NUM_EQ]` injects.  (Direction facts: `REAL_OF_NUM_ADD :
&m+&n = &(m+n)` and `REAL_OF_NUM_MUL : &m*&n = &(m*n)` *combine*, so `GSYM`
*expands*.  Carries are `bool` via `bitval`; `val w:int64` mis-parses as
`(val w):int64`, so `val (w:int64)` is required.)

Six concrete DESUM shapes are proved with it — together they cover **all 17
limb equations** the telescope needs:

```text
DEV_TRANSFER_A  s7                      (top limb + digit)
DEV_TRANSFER_B  s8,s9,s10,s12           (mid-limb adc / fold-2)
DEV_TRANSFER_C  s13,s14,s15,s17,s18,s19  (with a bitval(X) atom)
DEV_TRANSFER_D  s23                      (sub r8, mask)
DEV_TRANSFER_E  s24,s25,s26              (sbb borrow chain)
DEV_TRANSFER_T  s16                      (+1, two carries)
```

Each is `|- &(val w) = <signed combo> ==> val w + <negs> = <pos>` and was
proved with `DEV_TRANSFER_TAC ()` (`A..T: PROVED`).  Module rebuilt and loaded
(`modload.exe`, `cap.sh 3G`) → `CORR_TELESCOPE ok` / `TRANSFER_A ok` /
`TRANSFER_T ok` / `MODULE_LOAD_OK`.

### 15.2 Supporting link facts confirmed present

The fold-2 register links avoid the `bitval(X)` decomposition: `read R8 s12 =
word_add (read R8 s11) (read RBP s11)` (with `read R8 s11 = sum_s7`),
`read R9 s13 = word_add (read R9 s12) (word (bitval (read CF s12)))`, …;
`read R8 s23 = word_sub (read R8 s22) (read RBP s22)`, `read RBP s22 =
word_and (read RBP s21) (word 1)`; and `read Rk sY = sum_sZ` links (`read R8
s23 = sum_s23`, `read R10 s25 = sum_s25`, …) plus `read CF sY <=> carry_sY`.
These give the word-expression expansion (`word_sub (word_add sum_s12 (word 1))
mask = sum_s23`, …).

### 15.3 Boundary and transfer count

**All 17 equation shapes have kernel-checked transfer lemmas (6 shape lemmas).**
None were wired into a live preservation kernel run this step: the remaining
work is (a) dispatch the ~1582 live hypotheses to the six shapes (or a generic
real→num term parser) and (b) the fold-2 → recurrence bridge, the
`DEV_DIGIT_RECURRENCE` / `DEV_CORR_TELESCOPE` instantiation and the
`DEV_HIGHDIGIT_STEP` transport.  In-kernel transfer count for a `capture` this
step: **0 of 17** (no emitter capture run; shape coverage is 17/17 by the
lemmas).

The exact residual is unchanged (XCII.598d §13.3): the isolated equality

```text
bignum_of_wordlist
 [word_sub (word_add sum_s12 (word 1)) (mask); sum_s24;
  word_sub (word_add sum_s14 (word (bitval carry_s17))) (word (0 + bitval carry_s24)); sum_s26]
  = (n DIV 2 EXP (64*i)) MOD n_dev_c1_n4
```

with the pre-state `m = (n DIV B^(i+1)) MOD n` and the ~18 real `DESUM_RULE`
equations as hypotheses.

### 15.4 Verdicts

- **L = 4:** not settled.  Transfer mechanised on all 17 shapes (kernel-checked
  lemmas); not yet wired + fold-2/recurrence/transport remain.
- **L = 6, L = 8:** not kernel-run (gated on L = 4).
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows.  **Coverage:** unchanged 272 / 898 (30.29 %).
- Development-exposed; **no sealed claim**.  Captures this step: **0** (probe-only).

### 15.5 Non-regression (verbatim)

Only `research/dev-corpus/mod/dev_moduli_mod.ml` changed; `src/tools/emit.rs` is
unchanged, so emitter emissions are byte-identical.

```text
30 named+corpus demont emissions   total=30 diff=0
montmul refusals n=4..9            ok=6 of 6

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0

cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings)
```

### 15.6 Census

`src/` unchanged this step → census not re-refreshed (remains §13.8, green);
`evidence_lifecycle` 25 passed.

### 15.7 Working tree

```text
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M research/receipts/xcii598-varlen-mod.md
```

---

## 16. Continuation — the `--&` transfer blocker was a quoting artefact; all 18 equations transfer live (XCII.598g)

### 16.1 Root cause of the XCII.598f blocker

The prior continuation reported that `DEV_TRANSFER_TAC` failed on every limb
shape except `s23`, and diagnosed `--&` as an opaque constant that
`REAL_ARITH`/`SIMP_TAC`/`MESON` could not unfold. That diagnosis was an artefact
of term quotation.

In this HOL Light, `--& n` **with no space** parses as a *free variable*
`(--&):num->real` (the lexer takes `--&` as one token), so a hypothesis written
`&(val w) = --&18446744073709551616 * &(bitval c) + …` never matched the real
`DESUM_RULE` equation. The real equation is
`real_neg(real_of_num 18446744073709551616) * …`, which the *printer* renders as
`--&18446744073709551616`. The parser spells that `-- &18446744073709551616`
(with a space) or `real_neg(real_of_num _)`.

Term-structure probe (`.bench/xcii598/probe/d4.exe`):

```text
[--& n] : real
  [--&] : num->real          <-- nospace: free variable, type num->real
  [n] : num
[-- &n] : real
  [(--)] : real->real
    CONST=real_neg
  [&n] : real
    CONST=real_of_num
```

With the spaced form the six shape lemmas already in `dev_moduli_mod.ml`
(`DEV_TRANSFER_A/B/C/D/E/T`, which use `-- &…`) are correct, and the generic
parser transfer proves **all 18** live `DESUM_RULE` limbs. Probe
(`.bench/xcii598/probe/transfer_live.exe`, kernel):

```text
s7  => val w7 + B*bitval c7 = val a3 + val dd
s8  => val w8 + B*bitval c8 = bitval c7 + val a0
s9  => val w9 + B*bitval c9 = bitval c8 + val a1
s10 => val w10 + B*bitval c10 = bitval c9 + val a2
s11 => val w11 + B*bitval c11 = bitval c10 + val rbg
s12 => val w12 + B*bitval c12 = (bitval c10 + val a3) + val dd
s13 => val w13 + B*bitval c13 = (bitval c7 + bitval u13) + val a0
s14 => val w14 + B*bitval c14 = (bitval c8 + bitval u14) + val a1
s15 => val w15 + B*bitval c15 = (bitval c9 + bitval u15) + val a2
s16 => (val w16 + B*c12) + B*c16 = ((bitval c10 + val a3) + val dd) + 1
s17 => (val w17 + B*c13) + B*c17 = ((bitval c16 + bitval c7) + bitval u13) + val a0
s18 => (val w18 + B*c14) + B*c18 = ((bitval c17 + bitval c8) + bitval u14) + val a1
s19 => (val w19 + B*c15) + B*c19 = ((bitval c18 + bitval c9) + bitval u15) + val a2
s23 => val w23 + 1*val mw = B*bitval c23 + val g16
s24 => val w24 + 1*bitval c23 = B*bitval c24 + val g17
s25 => val w25 + 1*bitval c24 = B*bitval c25 + val g18
s26 => val w26 + 1*bitval c25 = B*bitval c26 + val g19
```

All 18 transferred (`TRANSFER_LIVE_END`), none FAILED.

### 16.2 The generic transfer, moved into the loaded helper module

The shape-agnostic machinery (previously only in the probe) is now in
`research/dev-corpus/mod/dev_moduli_mod.ml` (`dev_lin`, `dev_factor`,
`dev_transfer_th`, `DEV_TRANSFER_AUDIT`, `DEV_TRANSFER_ALL`, and a
`DEV_TRANSFER_COUNT` ref). `dev_lin` parses a signed linear `&`-combination into
positive/negative `num` monomials; `dev_transfer_th` lifts `l = r` to `&l = &r`,
closes against the real hypothesis with `DEV_TRANSFER_TAC`, and injects with
`REAL_OF_NUM_EQ`. `DEV_TRANSFER_ALL` walks the live assumptions, `TRY`-wrapping
each attempt so non-limb hypotheses are skipped, and `ASSUME_TAC`s each derived
`num` equation.

`src/tools/emit.rs` (`varlen_mod_x86_tactic`, the `body_sim` block) now runs
`DEV_TRANSFER_ALL` after `ACCUMULATOR_POP_ASSUM_LIST`/`DESUM_RULE` and prints
`DEV_TRANSFER_COUNT`:

```text
DISCH_THEN(REPEAT_TCL CONJUNCTS_THEN ASSUME_TAC) THEN
DEV_TRANSFER_ALL THEN
(fun g -> (Printf.printf "DEV_TRANSFER_COUNT=%d\n%!" !DEV_TRANSFER_COUNT; ALL_TAC g)) THEN
REPEAT CONJ_TAC THENL [ … ]
```

Module rebuilt and loaded (`MODULE_LOAD_OK`, `cap.sh 3G`, ~0.31 GB).

### 16.3 Live run — transferred count and residual (capture `c1n4m`)

```text
$ target/debug/emit_x86 --object research/dev-corpus/mod/bignum_mod_varlen_dev_c1_n4.o \
    --query …/query_bignum_mod_varlen_dev_c1_n4.txt --theorem BIGNUM_MOD_VARLEN_DEV_C1_N4_CORRECT \
    --op mod --dev-object-root research/dev-corpus --mode answer --out .bench/xcii598/c1n4.answer
ROUTE_SELECTION class=mod-varlen-digit-serial  limbs=4 (answer bytes 6674)

$ tools/sealed_capture.sh --task … --arch x86 --library-dir .bench/xcii598/gen \
    --extra-module dev_moduli_mod … --workdir …/capture-c1n4m --cap 3G --timeout 900
DEV_TRANSFER_COUNT=18
6 subgoals (6 total)
cap.sh: group=855673 rc=0 sampled_group_peak_rss_kb=365720 max_process_vmhwm_kb=365720
Rejection: MissingVerdict …
sealed: REFUSED
```

**Live transferred count: 18 of 18.** No OOM (0.37 GB; the `DEV_TRANSFER_ALL`
over ~1 582 register-link hypotheses is cheap because non-equations are
`TRY`-skipped). The two easy conjuncts (`word_sub (word(i+1)) (word 1) = word i`,
`VAL_EQ_0`) still close; the residual is unchanged — the single isolated bignum
equality of §13.3:

```text
bignum_of_wordlist
 [word_sub (word_add sum_s12 (word 1))
  (word_and (word_not (word_neg (word (bitval carry_s19)))) (word 1));
  sum_s24;
  word_sub (word_add sum_s14 (word (bitval carry_s17)))
  (word (0 + bitval carry_s24)); sum_s26] =
 (n DIV 2 EXP (64 * i)) MOD n_dev_c1_n4
```

### 16.4 Arithmetic-close feasibility probe (the direct route aborts)

With the 18 `num` equations in hand, the close reduces to
`Fin = (m*B + dd) MOD N`, `Fin = w23 + B*w24 + B²*w25 + B³*w26`,
`m = a0 + B*a1 + B²*a2 + B³*a3`, `N = 2²⁵⁶−1`. A standalone kernel probe
(`.bench/xcii598/probe/arith_core2.ml`) states exactly the 18 equations plus the
limb bounds and asks `ARITH_TAC` for
(a) the quotient existential `?kq. m*B+dd = Fin + kq*N` and
(b) the strict bound `Fin < N`. Both reduce through `REAL_ARITH`, and the run
**aborts**:

```text
cap.sh: group=874088 rc=134 sampled_group_peak_rss_kb=2878536   (2.88 GB, 3G cap)
```

So the monolithic `ARITH_TAC` over the concrete 2²⁵⁶−1 numerics is not viable at
3 G (the real translation of the huge power coefficients blows up). The close
must therefore be built from the modular lemmas rather than a single arithmetic
blast:

* `DEV_DIGIT_RECURRENCE` — `(m*B+d) MOD N = w2 MOD N` (proved, XCII.598a);
* `DEV_CORR_TELESCOPE` — `Fin + N*c19 = F1` (proved, XCII.598e), `ARITH_TAC`
  on the concrete powers staying linear (`F1` is spelled with the numeral
  coefficients only, not factored powers);
* `DEV_HIGHDIGIT_STEP` — the `(n DIV B^i)` transport (proved, XCII.598b);
* the `g1K = w1K` limb aliases (`g16 = w16`… from
  `read R8 s16 = sum_s16 = word_add sum_s12 (word 1)` and the
  `read R9/R10/R11 s17.. = word_add sum_s1x …` links), and
  `val(word_sub _ _) = w23 / w25` from `VAL_WORD_SUB` plus the mask/borrow
  equations.

Wiring those pieces (each a small module lemma applied by `MATCH_MP`, never a
full-context `ARITH_TAC`) is the remaining work; it is not a new mechanism, it is
the instantiation outlined in §13.4/§15.3. Per the brief the close was stopped
here and the exact residual recorded.

### 16.5 Subgoal trajectory

| capture | change | subgoals | transferred | peak RSS | verdict |
|---|---|---|---|---|---|
| `c1n4m` | `DEV_TRANSFER_ALL` wired into `body_sim`; count printed | 6 | **18 / 18** | 0.37 GB | RC=5, `MissingVerdict`, sealed REFUSED |

Captures this continuation: **1** (`c1n4m`). Probes (no capture budget):
`d4` (term structure), `e5` (constant name), `e6` (`subst` order), `wire`
(6 shapes), `transfer_live` (18 live shapes), `arith_core2` (direct-ARITH
feasibility — aborted at 2.88 GB).

### 16.6 Verdicts

- **L = 4:** not settled (6 subgoals). The preservation context now carries all
  18 `num` limb equations; the residual is the single isolated bignum equality.
- **L = 6, L = 8:** not kernel-run (gated on L = 4).
- **Benchmark `x86.bignum_mod_n256`:** not emitted or captured.
- **Ledger:** no rows. **Coverage:** unchanged **272 / 898 (30.29 %)**.
- Development-exposed; **no sealed claim**.

### 16.7 Non-regression (verbatim)

```text
x86_madd                     ac6c4c0ed89f6988 169177 MATCH
arm_demont_p256              f9e95c242bebbfd6   1681 MATCH
arm_demont_p256k1            0dd3a8169b99fd28   5686 MATCH
arm_demont_sm2               43e574f701658515   1680 MATCH
arm_demont_p521              eb8d0c4e6abca7f4   6614 MATCH
x86_p256_alt                 bd4904baaff7ae9d   2054 MATCH
arm_corpus_demont_n4..n9      rc=0 MATCH  (6/6)
x86_corpus_{lg,adx,sf}_n4..n9 rc=0 MATCH  (18/18)
total=30 diff=0

montmul refusals n=4..9      rc=1 out=no   (6 of 6)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0

cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings)
```

`tests/receipt_lint.rs` still flags only the five pre-existing offenders
(`xcii572/576/582/583/589`); `xcii598` is not among them.

### 16.8 Census

`src/tools/emit.rs` changed, so the census was refreshed (debug emitters rebuilt):

```text
$ python3 tools/emission_census.py --tasks-file .bench/xcii597/tasks.txt \
    --spent-manifest .bench/xcii558/spent-arm-demont.json \
    --spent-manifest research/axis-a/disclosed-development-allowlist.json \
    --out research/axis-a/current-emission.csv      → 272 rows

$ python3 tools/evidence_dimensions.py --refresh-emission research/axis-a/evidence-dimensions.csv
  rows 272 / changed 0 / emitter_source_sha256 7d050fd1a772cbc40f9b6683f91df74fa9112abc0a3ec6954004a5cf6bc603e9
$ python3 tools/evidence_dimensions.py --check-dimensions research/axis-a/evidence-dimensions.csv
  rows 272 / dimensions_checked 2448 / policy_differences_recorded 0 / policy_regressions 0
$ python3 tools/dependency_closure.py --audit
  rows 272 / evidence_record_complete 239/272 / gaps 246 / gap_rows 33
```

`evidence_lifecycle` green (25 passed) only after the refresh; the census move
(272 rows, `changed 0`, new emitter source sha) is the expected consequence of
the `emit.rs` edit.

### 16.9 Working tree

```text
 M research/axis-a/current-emission.csv
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M src/tools/emit.rs
 M research/receipts/xcii598-varlen-mod.md
```

---

## 17. Continuation — the modular close is blocked at the fold-2 bridge (XCII.598h)

### 17.1 What was checked (probes only; no capture this step)

Starting from the live context (`DEV_TRANSFER_COUNT=18`, all 18 `num` limb
equations present, XCII.598g), the planned close was the six telescoping/
recurrence/transport steps of the brief. Each piece was isolated and run in a
probe under `cap.sh 3G`. Notation below: `B = 2^64`, `B2 = B^2`, `B3 = B^3`,
`E = B^4 = 2^256`, `N = E - 1`, `Fin = w23 + B*w24 + B2*w25 + B3*w26`,
`F1 = w12 + B*w13 + B2*w14 + B3*w15`, `w1 = w7 + B*w8 + B2*w9 + B3*w10`,
`tlo = a0*B + a1*B2 + a2*B3 + dd`.

Pieces that **do** go through (kernel):

* `c26 = 0` from the sbb borrow chain (`pieces.exe`):
  ```text
  C26=0 ARITH: PROVED
  ```
  (`!s16 s17 s18 s19 s23..s26 mask c23..c26.  bounds /\ mask <= L /\
     s23+mask=s16+B*c23 /\ s24+c23=s17+B*c24 /\ s25+c24=s18+B*c25 /\
     s26+c25=s19+B*c26 ==> c26 = 0`, `L = Σ B^k s{16+k}`). Small linear goal,
  no MOD, no OOM (0.30 GB).
* `val(word(1 - bitval b)) = 1 - bitval b` (`mask4.exe`: `VALWORD: PROVED`).
  The full mask identity
  `val(word_and(word_not(word_neg(word(bitval b))))(word 1)) = 1 - bitval b`
  is true (numerically: `1` when `b=F`, `0` when `b=T`); the two-case
  `WORD_BITWISE_RULE` proof needs a `word_neg(word 1)` reduction that
  `WORD_REDUCE_CONV`/`WORD_BITWISE_RULE` do not perform for `word_neg`, so it was
  not mechanised here — but this is a local word fact, not the blocker.

### 17.2 The failing instantiation: the fold-2 bridge

`DEV_CORR_TELESCOPE` **is** instantiabile: its premises map onto the `s12..s19`,
`s23..s26` rows once the final-limb aliases `g16=w16 … g19=w19` are supplied
(`read R8 s16 = sum_s16 = word_add sum_s12 (word 1)`, `read R9/R10/R11 s17.. =
word_add sum_s1x …`), together with `mask + c19 = 1` and `c26 = 0` (both
established in §17.1). It yields

```text
Fin + N*c19 = F1                                  (telescope)
```

`DEV_DIGIT_RECURRENCE` needs `w2 = w + h*C` with `w = w1`, `h = c10`, i.e.
`w2 = w1 + c10`, and concludes `(m*B + d) MOD N = w2 MOD N`. To chain it to the
telescope one must identify `w2` (the true after-both-folds value) with the
telescope's `F1`, i.e. prove the **fold-2 bridge**

```text
F1 = w1 + c10
    i.e.  w12 + B*w13 + B2*w14 + B3*w15 = (w7 + B*w8 + B2*w9 + B3*w10) + c10
```

This is **not a consequence of the 18 transferred `num` equations**. Explicit
counter-valuation satisfying all 18 equations and every bound
(`a_i < B`, `w_k < B`, carries/overflow `<= 1`, `m < N`, `mask + c19 = 1`,
`c26 = 0`):

```text
a0=a1=a2=a3=dd=0 ; u13=1, u14=u15=0 ;
c7=c8=c9=c10=c11=c12=c13=c14=c15=c16=c17=c18=c19=c23=c24=c25=c26=0 ;
w7=w8=w9=w10=w11=w12=w14=w15=0 ; w13=1 ;
w16=1 ; w17=1 ; w18=w19=0 ; w23=0 ; w24=1 ; w25=w26=0 ; mask=1 .
```

Check (`s7..s19`, `s23..s26`): `s7..s10` give `0=0`; `s13: 1+0=(0+1)+0` ✓;
`s16: 1+0+0=0+0+0+1` ✓; `s17: 1+0+0=0+0+1+0` ✓; `s14,s15,s18,s19: 0=0` ✓;
`s23: 0+1=1+0` ✓; `s24: 1+0=1+0` ✓; `s25,s26: 0=0` ✓. Here
`F1 = B*1 = B` while `w1 + c10 = 0`, so `F1 ≠ w1 + c10`. The nested overflow
atoms `u13,u14,u15` (the `bitval(2 EXP 64 <= …)` terms in the `s13/s14/s15`
rows) are the free parameters that let the equations decouple `F1` from `w1+c10`.

In that valuation the telescope gives `Fin = F1 = B` while the recurrence gives
`(m*B+d) MOD N = (w1+c10) MOD N = 0`, so the two simply do not meet: the
identity `Fin = (m*B+d) MOD N` is not implied by the equation set alone. The
body is correct because `u13,u14,u15` are the *actual* carries of the word
additions (word-level semantics), which the 18 `DESUM_RULE` equations do not
pin. Establishing the fold-2 bridge therefore requires unfolding those overflow
terms through `VAL_WORD_ADD` and the fold-2 register links
(`read R8 s12 = word_add (read R8 s11) (read RBP s11)`, …) — a mechanism the
brief does not include.

### 17.3 The concrete-coefficient arithmetic wall (secondary)

Even the pieces that *are* polynomial identities cannot be discharged at this
cap. `FOLD1` (`tlo + a3 = w1 + c10*E`, true — it is `m*B+d = tlo + a3*E` with
`tlo` substituted) fed to `ARITH_TAC` returns `linear_ineqs: no contradiction`
on the huge `2^64/2^128/2^192/2^256` coefficients; `FOLD2`
(`F1 = w1 + c10` with all bounds) **aborts at the cap**:

```text
FOLD1 (tlo+a3 = w1 + c10*E): FAILED … linear_ineqs: no contradiction
FOLD2 (F1 = w1 + c10)      : allocation failure during minor GC
cap.sh: group=909668 rc=134 sampled_group_peak_rss_kb=2877988   (2.88 GB, 3G)
```

A `CONV_TAC REAL_RING` lift cannot help either: `REAL_RING` ignores hypotheses
(it proves a closed polynomial identity), and the fold identities are only
consequences of the equation hypotheses. So the fold/telescope linear steps
would need a theorem-proving route that does not exist at 3 G in this tree.

### 17.4 Boundary recorded; stop

- `DEV_CORR_TELESCOPE`: **instantiabile** (premises derivable) → `Fin + N*c19 = F1`.
- `DEV_DIGIT_RECURRENCE`: instantiable for premises 1–2, but premis 3
  (`w2 = w1 + c10`) cannot be identified with the telescope's `F1`. The
  fold-2 bridge is **not derivable from the 18 equations** (§17.2 countermodel)
  and is not recoverable by `ARITH_TAC`/`REAL_RING` at 3 G (§17.3).

Per the brief ("record the exact goal at the boundary and which instantiation
failed; stop; no new mechanism") the close was stopped here. No axiom, no third
mechanism, no benchmark touched.

Exact boundary goal:

```text
w12 + 2^64*w13 + 2^128*w14 + 2^192*w15
  = (w7 + 2^64*w8 + 2^128*w9 + 2^192*w10) + c10
```

### 17.5 Verdicts

- **L = 4:** not settled. Live transfer is 18/18 (XCII.598g); the modular close
  is blocked at the fold-2 bridge (§17.2).
- **L = 6, L = 8:** not kernel-run (gated on L = 4).
- **Benchmark `x86.bignum_mod_n256.BIGNUM_MOD_N256_CORRECT`:** not emitted/
  captured; no Windows sibling; no ledger rows; coverage unchanged
  **272 / 898 (30.29 %)**. Development-exposed; **no sealed claim**.
- Captures this continuation: **0** (probes only: `pieces`, `test_fold`,
  `test_fold2`, `mask2`, `mask3`, `mask4`).

### 17.6 Non-regression (verbatim)

No `src/` change this step (the `e5b26f4` tree is unchanged); emissions are
byte-identical.

```text
x86_madd                     ac6c4c0ed89f6988 169177 MATCH
arm_demont_p256              f9e95c242bebbfd6   1681 MATCH
arm_demont_p256k1            0dd3a8169b99fd28   5686 MATCH
arm_demont_sm2               43e574f701658515   1680 MATCH
arm_demont_p521              eb8d0c4e6abca7f4   6614 MATCH
x86_p256_alt                 bd4904baaff7ae9d   2054 MATCH
arm_corpus_demont_n4..n9      rc=0 MATCH  (6/6)
x86_corpus_{lg,adx,sf}_n4..n9 rc=0 MATCH  (18/18)
total=30 diff=0

montmul refusals n=4..9      rc=1 out=no   (6 of 6)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0

cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings)
```

`receipt_lint`: same five pre-existing offenders (`xcii572/576/582/583/589`);
`xcii598` clean.

### 17.7 Census

`src/` unchanged this step → census **not** re-refreshed; `evidence_lifecycle`
25 passed on the committed `e5b26f4` tree (emitter source sha unchanged).

### 17.8 Working tree

```text
 M research/receipts/xcii598-varlen-mod.md
```

---

## 18. Continuation — the fold-2 bridge: word-add split proved, telescoping composition blocked (XCII.598i)

### 18.1 What was attempted

The brief's bridge is

```text
w12 + B*w13 + B^2*w14 + B^3*w15 = (w7 + B*w8 + B^2*w9 + B^3*w10) + c10
```

with `B = 2^64`, `wK = val sum_sK`, `c10 = bitval carry_s10`. The plan was to
derive it from the fold-2 word-add semantics. The fold-2 register links are all
present in the live context (`c1n4m` log):

```text
470 read R8 s12  = word_add (read R8 s11) (read RBP s11)
528 read R9 s13  = word_add (read R9 s12) (word (bitval (read CF s12)))
588 read R10 s14 = word_add (read R10 s13) (word (bitval (read CF s13)))
650 read R11 s15 = word_add (read R11 s14) (word (bitval (read CF s14)))
407 read R8 s11 = sum_s7    462 read R9 s12 = sum_s8    519 read R10 s13 = sum_s9
578 read R11 s14 = sum_s10  484 read R8 s12 = sum_s12   541 read R9 s13 = sum_s13
600 read R10 s14 = sum_s14  661 read R11 s15 = sum_s15  427 read RBP s11 = word (bitval carry_s10)
479 read CF s12 <=> B <= w7 + c10   (and the s13/s14/s15 CF analogues)
```

So the intended derivation is: with `kk := (… ) DIV B`,
`w12 + B*k12 = w7 + c10`, `w13 + B*k13 = w8 + k12`, `w14 + B*k14 = w9 + k13`,
`w15 + B*k15 = w10 + k14`; multiplying by `1,B,B^2,B^3` and summing cancels the
carries to give `F1 + E*k15 = w1 + c10` (`E = B^4`); and `k15 = 0` from
`F1 < E`, `w1 + c10 < E`, so `F1 = w1 + c10`.

### 18.2 Proved (kernel-checked)

`DEV_WORDADD_SPLIT` — the word-add carry split, added to
`research/dev-corpus/mod/dev_moduli_mod.ml` and load-checked
(`chk.exe`: `WORDADD ok len=124`):

```text
|- !(x:int64) (y:int64).
     val(word_add x y) +
     18446744073709551616 * ((val x + val y) DIV 18446744073709551616)
     = val x + val y
```

Proof: `VAL_WORD_ADD` reduces the limb to `(val x + val y) MOD B`; the
`CONJUNCT1 DIVISION_SIMP` instance `m DIV B * B + m MOD B = m` (rewritten by
`MULT_SYM`) and a linear `ARITH_TAC` close it (`bridge5.exe`:
`WORDADD_SPLIT_DIV: PROVED`). The `bitval(B<=N) = N DIV B` companion
(`bitval` of the CF) is the same `DIV_UNIQ` shape but was not finalised
(`EXISTS_TAC` type-inference snag under the 300 s probe); it is a one-line
`DIV_UNIQ` fact, not the blocker.

### 18.3 The blocker: composing the splits into `F1 = w1 + c10`

The four carry equations do telescope **mathematically** to
`F1 + E*k15 = w1 + c10`, but every available tactic that can consume the
equation hypotheses fails on the concrete `2^64/2^128/2^192/2^256`
coefficients:

```text
TELSUM (F1 + E*k15 = w1 + c10 from the 4 carry eqs)   ARITH_TAC → linear_ineqs: no contradiction
FOLD2  (F1 = w1 + c10, all bounds)                    ARITH_TAC → allocation failure during GC (2.88 GB, 3G)
ring telescoping (symbolic B, over reals)             CONV_TAC REAL_RING → Failure("find")   (REAL_RING proves a
                                                       closed identity; it cannot use equational hypotheses)
same, via MESON_TAC[DIVISION_SIMP;MULT_SYM;ADD_SYM]   search blow-up, cap.sh TIMEOUT (rc=124)
```

So the arithmetic is the same wall recorded in §17.3: `ARITH_TAC`/`REAL_ARITH`
report `linear_ineqs: no contradiction` on a *true* linear identity once the
`2^64…2^256` coefficients are concrete, and abort at 2.88 GB on the summed form;
`REAL_RING` cannot accept the hypotheses; `MESON` diverges. A hand-built
`AP_TERM`/`MK_COMB`/`ADD_AC` telescoping (multiply each carry equation by
`B^i`, add, cancel the common `B*k12+B^2*k13+B^3*k14`) would avoid ARITH, but it
is a fresh mechanism and was not built.

### 18.4 Boundary recorded; stop

- `DEV_WORDADD_SPLIT`: **proved** and persisted (`dev_moduli_mod.ml`).
- Fold-2 bridge (`F1 = w1 + c10`): **not closed** — the split-to-telescope
  composition cannot be discharged by `ARITH_TAC`/`REAL_ARITH`/`REAL_RING`/`MESON`
  at 3 G.

Per the brief ("if the bridge does not close, record the exact goal and stop; no
new mechanism") the bridge work was stopped. The exact open goal remains

```text
w12 + 2^64*w13 + 2^128*w14 + 2^192*w15
  = (w7 + 2^64*w8 + 2^128*w9 + 2^192*w10) + c10
```

and the failing sub-step is the carry-telescope composition of §18.3. No axiom,
no new mechanism, no benchmark touched.

### 18.5 Verdicts

- **L = 4:** not settled (the fold-2 bridge is open; preservation unchanged).
- **L = 6, L = 8:** not run (gated on L = 4).
- **Benchmark `x86.bignum_mod_n256.BIGNUM_MOD_N256_CORRECT`:** not emitted/
  captured; no Windows sibling; no ledger rows; coverage unchanged
  **272 / 898 (30.29 %)**. Development-exposed; **no sealed claim**.
- Captures this step: **0** (probes `bridge1..bridge5`, `chk`).

### 18.6 Non-regression (verbatim)

`src/` is unchanged; the only source edit is the auxiliary helper module
`research/dev-corpus/mod/dev_moduli_mod.ml` (not part of any emitter binary), so
emissions are byte-identical.

```text
x86_madd                     ac6c4c0ed89f6988 169177 MATCH
arm_demont_p256              f9e95c242bebbfd6   1681 MATCH
arm_demont_p256k1            0dd3a8169b99fd28   5686 MATCH
arm_demont_sm2               43e574f701658515   1680 MATCH
arm_demont_p521              eb8d0c4e6abca7f4   6614 MATCH
x86_p256_alt                 bd4904baaff7ae9d   2054 MATCH
arm_corpus_demont_n4..n9      rc=0 MATCH  (6/6)
x86_corpus_{lg,adx,sf}_n4..n9 rc=0 MATCH  (18/18)
total=30 diff=0

montmul refusals n=4..9      rc=1 out=no   (6 of 6)

schedule_reordering:      assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0
instruction_substitution: assembled=50 emitted=50 identical_compare=50 differ_compare=0 no_compare=0

cargo test --offline --lib                       981 passed; 0 failed
cargo test --offline --test axis_a_ledger          7 passed; 0 failed
cargo test --offline --test evidence_lifecycle    25 passed; 0 failed
cargo test --offline --test structure_dispatch    33 passed; 0 failed; 5 ignored
cargo test --offline --test tools_arith_derive   176 passed; 0 failed
cargo test --offline --test tools_derive          33 passed; 0 failed
cargo clippy --offline --all-targets             rc=0 (no warnings)
```

`receipt_lint`: same five pre-existing offenders (`xcii572/576/582/583/589`);
`xcii598` clean.

### 18.7 Census

`src/` unchanged → census **not** re-refreshed; `evidence_lifecycle` 25 passed
(emitter source sha unchanged).

### 18.8 Working tree

```text
 M research/dev-corpus/mod/dev_moduli_mod.ml
 M research/receipts/xcii598-varlen-mod.md
```
