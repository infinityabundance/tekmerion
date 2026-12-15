# XCII.624 — `cmadd` tail preservation repaired and kernel-closed (residual 4 → 3)

**Outcome (one line):** the tail loop invariant is repaired (`read R11 s = word 0` moved into the carried `p` part; the tail preservation premise previously omitted it while the postcondition required it), a kernel-checked carry-algebra helper `CMADD_TAIL_ALGEBRA` is added (`hyps=0 mask=[1,2,3]`), and **tail preservation (`pc+107` → `pc+117`) is kernel-closed in the scratch answer**, reducing the residual from **4 to 3 subgoals**; tail initialisation remains a named residual (it lacks the `p - MIN p n` guard and the `a < 2 EXP (64 * n)` bound in the emitted exit route), along with the tail boundary and `MIN p n = 1`.

Work branch `staging`, HEAD `11a159c` at dispatch. **No commit, push, branch or tag**; changes are left in the working tree. `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, `tools/cmadd_principal_check.ml`, existing receipts and `.bench/s2n-bignum/**` were not modified. The only tracked-tree change is this new receipt; all answer/log work is in git-ignored `.bench/xcii624/**`.

---

## 0. Resource record

`free -g` at the start of this round (`.bench/xcii624/resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          28          35           0          62          96
Swap:            125          22         102
```

Available memory (96 G) was over 3× the 3 G cap. Every HOL process ran one at a time through `tools/cap.sh --timeout 180 3G -- .bench/xcii522/capture.sh ... --cap 3G --timeout 180 --workdir ...` (the same capture wrapper and command shape as XCII.621 §0 / XCII.623 §0, with the 180 s debug cap). Eleven capped sessions were used in total (2 probes, 9 main iterations; 2 of those were compile failures). Peak kernel RSS in the final run was ≈ 0.34 GiB (`350592` KB max process VmHWM), far below 3 G.

### Verbatim `cap.sh:` lines (all runs this round)

From `.bench/xcii624/probe1.log` … `main11.log`:

```text
# probe1.log (missing X_GEN/STRIP on tail-preservation forall)
cap.sh: group=1684673 rc=0 sampled_group_peak_rss_kb=339936 max_process_vmhwm_kb=339936
cap.sh: group=1684340 rc=5 sampled_group_peak_rss_kb=33712 max_process_vmhwm_kb=6272

# probe2.log (3-step keep-stepper diagnostic; state/CF/update facts printed)
cap.sh: group=1688534 rc=0 sampled_group_peak_rss_kb=349568 max_process_vmhwm_kb=349568
cap.sh: group=1688201 rc=5 sampled_group_peak_rss_kb=39548 max_process_vmhwm_kb=6244

# main3.log (compile error: ACCEPT_TAC ... g type mismatch)
cap.sh: group=1692212 rc=2 sampled_group_peak_rss_kb=40364 max_process_vmhwm_kb=40556
cap.sh: group=1692153 rc=1 sampled_group_peak_rss_kb=23312 max_process_vmhwm_kb=6216

# main4.log (EQ_MISS on ZF raw term after normalization)
cap.sh: group=1692649 rc=0 sampled_group_peak_rss_kb=346912 max_process_vmhwm_kb=346912
cap.sh: group=1692286 rc=5 sampled_group_peak_rss_kb=29644 max_process_vmhwm_kb=8396

# main5.log (markers through TAIL_PRES_FINAL; residual 4 with extra conjunction goal)
cap.sh: group=1696710 rc=0 sampled_group_peak_rss_kb=348696 max_process_vmhwm_kb=348760
cap.sh: group=1696367 rc=5 sampled_group_peak_rss_kb=39720 max_process_vmhwm_kb=6172

# main6.log (compile error: Unbound value null in diagnostic)
cap.sh: group=1701855 rc=2 sampled_group_peak_rss_kb=19144 max_process_vmhwm_kb=13292
cap.sh: group=1701800 rc=1 sampled_group_peak_rss_kb=23340 max_process_vmhwm_kb=6224

# main7.log (no CHK_EXTRA from VALJ/VALI/WSUB1/WADD1; residual 4)
cap.sh: group=1702367 rc=0 sampled_group_peak_rss_kb=350696 max_process_vmhwm_kb=350696
cap.sh: group=1701958 rc=5 sampled_group_peak_rss_kb=39816 max_process_vmhwm_kb=8324

# main8.log (TAIL_AFTER_ASM prints the leftover conjunction goal; residual 4)
cap.sh: group=1707001 rc=0 sampled_group_peak_rss_kb=348712 max_process_vmhwm_kb=348712
cap.sh: group=1706573 rc=5 sampled_group_peak_rss_kb=39832 max_process_vmhwm_kb=8332

# main9.log (WSUB1/WADD1 re-assumed after normalization; residual 3)
cap.sh: group=1711346 rc=0 sampled_group_peak_rss_kb=350556 max_process_vmhwm_kb=350620
cap.sh: group=1710950 rc=5 sampled_group_peak_rss_kb=39940 max_process_vmhwm_kb=6232

# main10.log (tail-init diagnostic split; X86_STEPS_TAC Failure("tryfind"); residual 3)
cap.sh: group=1716088 rc=0 sampled_group_peak_rss_kb=348740 max_process_vmhwm_kb=348740
cap.sh: group=1715689 rc=5 sampled_group_peak_rss_kb=39972 max_process_vmhwm_kb=6280

# main11.log (final clean answer: tail preservation closed; residual 3)
cap.sh: group=1720426 rc=0 sampled_group_peak_rss_kb=350592 max_process_vmhwm_kb=350592
cap.sh: group=1720026 rc=5 sampled_group_peak_rss_kb=39796 max_process_vmhwm_kb=6244
```

---

## 1. Kernel-checked helper added

`CMADD_TAIL_ALGEBRA` was proved in the answer prelude by `NUM_RING` and reported in the same final run:

```text
H_CMADD_TAIL_ALGEBRA_OK
CMADD_TAIL_ALGEBRA hyps=0 mask=[1,2,3]
```

Exact statement (as used, `B = 2 EXP 64`, `Q = P * B`):

```hol
CMADD_TAIL_ALGEBRA:
  !B P Q zold znew b0 b1 R MB0 MB3 d ca:num.
     B = 2 EXP 64 /\ Q = P * B /\
     zold + b0 = B * b1 + znew /\
     MB0 = P * zold + R /\ MB3 = P * znew + R /\
     MB0 + P * b0 = d + ca
     ==> MB3 + Q * b1 = d + ca
```

The existing kernel-checked helpers from XCII.621/622/623 are unchanged and re-checked in the same prelude (`CMADD_BYTES64_BRIDGE`, `CMADD_BIGDIGIT_BYTES64`, `CMADD_POINTWISE_FRAME`, `CMADD_POINTWISE_FRAME_0`, `CMADD_BIGNUM_NSUM`, `CMADD_STORE_STABILITY_CROSS`, `CMADD_WORD_ADD_WORD`, `CMADD_SUB_NEG_BITVAL`, `CMADD_HIGH_BOUND`, `CMADD_PRES_ALGEBRA`, `CMADD_BIGNUM_SPLIT_LIMB`, `CMADD_LIMBS_NONOVERLAPPING_CROSS`, `WITHIN_ARRAY_NONOVERLAPPING(_0)`). Their `hyps=0 mask=[1,2,3]` report lines are present in `main11.log`, together with `CMADD_TAIL_ALGEBRA`.

---

## 2. What changed in the scratch answer

Scratch answer: `.bench/xcii624/main.answer` (sha256 `817edbe3106b58904fa980a1b5d38ab167146cddafd2adc3379a8dabbf7f2ac3`, derived from `.bench/xcii623/main.answer`). Debug markers/prints remain; they do not alter the theorem statement or obligations. No goal or lemma statement was weakened.

1. **Tail invariant repaired (strengthened carried part).** The XCII.623 tail invariant was:
   ```hol
   \i s. (read RDI s = word i /\ ... /\ bignum_from_memory (word z,p) s +
           2 EXP (64 * (p - i)) * bitval (read CF s) = d + c * a)
         /\ read R11 s = word 0
         /\ (read ZF s <=> (read RDI s = word 0))
   ```
   Because `/\` is right-associative and `ENSURES_WHILE_PADOWN_TAC` splits the body at the top conjunction, `read R11 s = word 0` landed in the recomputed part `q`, so the generated preservation precondition only carried `p` (no `read R11 s = word 0`) while its postcondition required `q` (`read R11 s = word 0`). The preservation goal was therefore unprovable as stated (the tail body never writes `R11`). Fixed by moving the conjunct into the carried part:
   ```hol
   \i s. (read RDI s = word i /\ ... /\ bignum_from_memory (word z,p) s +
           2 EXP (64 * (p - i)) * bitval (read CF s) = d + c * a
         /\ read R11 s = word 0)
         /\ (read ZF s <=> (read RDI s = word 0))
   ```
   This is a strengthening of the loop invariant (proof device), not a weakening of any obligation or lemma.

2. **Tail preservation (`pc+107` → `pc+117`, `forall i`) kernel-closed.** The body is three instructions: `adc r11,[rsi+r10*8]` (`pc+107`), `inc r10` (`pc+111`), `dec rdi` (`pc+114`) to the test at `pc+117`. The proof uses the same keep-stepper/bytes64/frame pattern as principal preservation:
   - `X86_VSTEPS_KEEP_TAC BIGNUM_CMADD_EXEC CMADD_REGS (1--3)` after `ENSURES_INIT_TAC "s0"`;
   - normalizes `val (word (p - (i+1))) = p - (i+1)`, `val (word i) = i`, and the word identities `word_sub (word (i+1)) (word 1) = word i`, `word_add (word (p - (i+1))) (word 1) = word (p - i)`; derives `read ZF s3 <=> read RDI s3 = word 0`; re-assumes the two word equations after the assumption-normalizing rewrite so the final trace simplification still has them;
   - labels the single-limb update and carry facts from the `adc`: `read (memory :> bytes64 ADDR) s3 = word_add (read ... s0) (word (bitval (read CF s0)))` and `read CF s3 <=> 2 EXP 64 <= val (read ... s0) + bitval (read CF s0)`;
   - derives `ADCREL`: `val(limb s0) + bitval(CF s0) = 2 EXP 64 * bitval(CF s3) + val(limb s3)` from `ACCUMULATE_ADC_0` + `VAL_WORD_BITVAL`;
   - proves the other limbs unchanged (`OTHER`) with `WITHIN_ARRAY_NONOVERLAPPING` + the write-flip/orthogonal-read tactic, and the one-limb frame with `CMADD_POINTWISE_FRAME` and `CMADD_BIGNUM_SPLIT_LIMB`;
   - closes the invariant update with `CMADD_TAIL_ALGEBRA` (instantiated at `P = 2 EXP (64 * (p - (i+1)))`, `Q = 2 EXP (64 * (p - i))`, `B = 2 EXP 64`, `b0 = bitval (CF s0)`, `b1 = bitval (CF s3)`).

3. **Tail initialisation (`pc+78` → `pc+107`, `ensures`) — attempted, named residual.** The diagnostic attempt is recorded in §4; the exact blockers are:
   - **Missing guard in the obligation as generated:** from `pc+78` the preamble has `test rdi,rdi; je 0x7b` (the `je` at `pc+0x57` skips the tail when `p - MIN p n = 0`) and `dec rdi; je 0x77` (skips the loop when `p - MIN p n = 1`). The `ENSURES_WHILE_PADOWN_TAC` initialisation premise is stated unconditionally from `pc+78` to `pc+107`, so it is false in the `p - MIN p n ∈ {0,1}` branches; the exit route needs the `p - MIN p n = 0` / `= 1` / `>= 2` split per XCII.590 §D.3.3 before applying the tail loop.
   - **Missing bound for the `nsum → a` bridge:** even on the `p - MIN p n >= 2` branch (where `MIN p n = n`), the tail invariant right-hand side is `d + c * a`, while the principal exit invariant supplies `d + c * nsum {j | j < MIN p n} (\j. 2 EXP (64 * j) * bigdigit a j)`. The step `nsum = a` requires `BIGDIGITSUM_WORKS` with `a < 2 EXP (64 * n)`, which is derivable only from the initial ensures precondition `bignum_from_memory (word x,n) s = a` via `BIGNUM_FROM_MEMORY_BOUND`; it is not carried by the current loop invariant (the source suffix is vacuous at `i = 0`). Carrying that bound in the principal invariant would also require re-proving the kernel-closed principal initialisation/preservation/back-edge tactics, which was not attempted this round.
   - The verbatim simulation attempt in the `p - MIN p n >= 2` branch failed at the symbolic conditional with `Failure("tryfind")` (`main10.log`, §4).

---

## 3. Verbatim final kernel output (run main11)

Log `.bench/xcii624/main11.log` (kernel `rc=0`):

```text
H_CMADD_TAIL_ALGEBRA_OK
CMADD_TAIL_ALGEBRA hyps=0 mask=[1,2,3]
...
MARK TAIL_STEPS
MARK TAIL_NORM
MARK TAIL_REGS
MARK TAIL_ARITH
MARK TAIL_OTHER
MARK TAIL_FRAME
MARK TAIL_POSTINV
===RESIDUAL===
3 subgoals (3 total)
...
===EXEC CTOR=== ctor=X86_MK_CORE_EXEC_RULE retried=0
Rejection: MissingVerdict { detail: Diagnostic { text: "the process exited successfully but printed no explicit verdict" } }
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1720426 rc=0 sampled_group_peak_rss_kb=350592 max_process_vmhwm_kb=350592
cap.sh: group=1720026 rc=5 sampled_group_peak_rss_kb=39796 max_process_vmhwm_kb=6244
```

No `CMADD_TPRES_FAIL`, `CMADD_TINIT_FAIL`, `CMADD_PINIT_FAIL`, `CMADD_PRES_FAIL`, `CMADD_PBACK_FAIL`, `CMADD_TERMINAL_FAIL`, `CMADD_EXIT_ROUTE_REFUSED`, `EQ_MISS`, `CHK_EXTRA` or `ASM_EXACT_MISS` line appears in `main11.log` (the tail-preservation final marker is not printed because `ASM_REWRITE_TAC[]` closes the goal before the trailing `CMADD_MARK`/`CMADD_PRINT_GOAL` run). The principal preservation markers `SB_1` … `SB_373` (62 markers) are still present (the trailing `PRES_FINAL` marker does not print in a closing run because the final rewrite closes the goal before the marker executes, exactly as in XCII.623/main17).

The residual file `.bench/xcii624/main11.residual.txt` has exactly three goals:

1. `ensures x86` — **tail initialisation (`pc+78` → `pc+107`)**; its precondition is the principal loop exit invariant with the source suffix (vacuous at `i = 0`), and its postcondition is the repaired tail invariant with `read R11 s = word 0` inside the carried conjunct.
2. `0 < p - MIN p n - 1` — **tail boundary** (unprovable as stated without the `p ≤ n` / `p - MIN p n ∈ {0,1}` split).
3. `ensures x86` — **`MIN p n = 1`** (`pc+1` → `pc+126`), unchanged.

The principal initialisation (`pc+1` → `pc+45`), principal preservation (`pc+45` → `pc+78`), principal back edge, tail preservation (`pc+107` → `pc+117`), tail back edge (`pc+117` → `pc+107`) and the tail terminal exit (`pc+117` → `pc+126`) are absent (closed). The adjudicator wrapper still refuses with `MissingVerdict` (`kernel rc=0`, wrapper `rc=5`) because three subgoals remain.

---

## 4. Run table and failures (verbatim)

Command shape (same as XCII.623 §5, with debug cap `--timeout 180`):

```sh
tools/cap.sh --timeout 180 3G -- .bench/xcii522/capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer .bench/xcii624/main.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --cap 3G --timeout 180 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii624/sealed_mainN
```

| run | change | result |
|---|---|---|
| probe1 | tail-preservation 3-step keep-stepper probe (missing `X_GEN_TAC`/`STRIP_TAC`) | `CMADD_TPRES_FAIL: Failure("The term is neither ensures, eventually, ensures_n or eventually_n")`; residual 4 |
| probe2 | added `X_GEN_TAC`/`STRIP_TAC`; printed state/CF/update facts | `MARK TAIL_STEPS`; diagnostic only, residual 4 |
| main3 | added `CMADD_TAIL_ALGEBRA`, moved `R11=0` into `p`, full tail-preservation tactic | compile error: `ACCEPT_TAC ... g` returned `goalstate`, expected `tactic` (line 1725) |
| main4 | fixed ADCREL to use labeled `UPD`/`CF3` directly | `CMADD_TAIL_ALGEBRA hyps=0 mask=[1,2,3]`; `MARK TAIL_STEPS`; `MARK TAIL_NORM`; `EQ_MISS: read ZF s3 <=> val (word_sub (word (i + 1)) (word 1)) = 0`; `CMADD_TPRES_FAIL: Failure("EQ_MISS")`; residual 4 |
| main5 | reordered raw-fact labels before normalization | markers through `TAIL_PRES_FINAL`; residual **4** with one extra leftover conjunction goal (see below) |
| main6 | added `CMADD_CHK` diagnostic helper | compile error: `Error: Unbound value null` |
| main7 | fixed `null` → `gl <> []` | no `CHK_EXTRA` lines; residual 4 (same extra goal) |
| main8 | printed goal before/after `ENSURES_FINAL_STATE_TAC`/`ASM_REWRITE_TAC[]` | `GOAL TAIL_AFTER_ASM: word_sub (word (i + 1)) (word 1) = word i /\\ (val (word_sub (word (i + 1)) (word 1)) = 0 <=> word_sub (word (i + 1)) (word 1) = word 0)`; residual 4 |
| main9 | re-assumed `WSUB1`/`WADD1` after `RULE_ASSUM_TAC` normalization | markers through `TAIL_POSTINV`; **residual 3 — tail preservation closed** |
| main10 | tail-init diagnostic: split `p - MIN p n = 0` / `= 1` / else and step the >=2 branch 8 instructions | `MARK TINIT_PEQ_MIN`, `MARK TINIT_PEQ_MIN1`, `MARK TINIT_PGE2`, `GOAL TINIT_PRE_GE2`, `CMADD_TINIT_FAIL: Failure("tryfind")`; outer try reverted, residual 3 |
| main11 | reverted diagnostic (clean answer) | **residual 3**, `CMADD_TAIL_ALGEBRA hyps=0 mask=[1,2,3]` |

Verbatim failure lines retained in the logs:

```text
probe1: CMADD_TPRES_FAIL: Failure("The term is neither ensures, eventually, ensures_n or eventually_n")
main3:  Error: This expression has type Hol_lib.goalstate ... expected Hol_lib.tactic
main4:  EQ_MISS: read ZF s3 <=> val (word_sub (word (i + 1)) (word 1)) = 0
main4:  CMADD_TPRES_FAIL: Failure("EQ_MISS")
main5:  ===RESIDUAL=== 4 subgoals (4 total)
        `word_sub (word (i + 1)) (word 1) = word i /\
         (val (word_sub (word (i + 1)) (word 1)) = 0 <=>
          word_sub (word (i + 1)) (word 1) = word 0)`
main6:  Error: Unbound value null
main8:  GOAL TAIL_AFTER_FINALSTATE:
        bytes_loaded s3 ... /\ read RIP s3 = word (pc + 117) /\
        read RDI s3 = word i /\ read R10 s3 = word (p - i) /\ ... /\
        read (memory :> bytes (word z,8 * p)) s3 +
          2 EXP (64 * (p - i)) * bitval (read CF s3) = d + c * a /\
        read R11 s3 = word 0 /\ (read ZF s3 <=> read RDI s3 = word 0)
        GOAL TAIL_AFTER_ASM:
        word_sub (word (i + 1)) (word 1) = word i /\
        (val (word_sub (word (i + 1)) (word 1)) = 0 <=>
         word_sub (word (i + 1)) (word 1) = word 0)
main10: MARK TINIT_PEQ_MIN
        MARK TINIT_PEQ_MIN1
        MARK TINIT_PGE2
        GOAL TINIT_PRE_GE2: eventually x86 ...
        CMADD_TINIT_FAIL: Failure("tryfind")
main11: ===RESIDUAL=== 3 subgoals (3 total)
```

The main5/main8 leftover goal was caused by the `RULE_ASSUM_TAC(REWRITE_RULE[w1; w2])` normalization turning the labeled `WSUB1`/`WADD1` assumptions into `true` (self-rewrite), so the final `ASM_REWRITE_TAC[]` had lost the two word reduction rules. Re-assuming `w1`/`w2` after the normalization (main9) closed the main goal, leaving only the three untouched obligations.

---

## 5. Per-transition status

| transition | status | evidence / residual |
|---|---|---|
| principal initialisation (`pc+1` → `pc+45`) | **kernel-closed** (XCII.621/623) | unchanged |
| principal preservation (`pc+45` → `pc+78`) | **kernel-closed** (XCII.623) | unchanged |
| principal back edge (`pc+78` → `pc+45`) | settled (XCII.590) | unchanged |
| tail preservation (`pc+107` → `pc+117`) | **kernel-closed this round** | markers through `TAIL_POSTINV`; residual 4 → 3 |
| tail initialisation (`pc+78` → `pc+107`) | **open, named residual** | residual goal 1: needs exit-route split on `p - MIN p n = 0`/`= 1` and a carried bound `a < 2 EXP (64 * n)`; `X86_STEPS_TAC` diagnostic fails at the symbolic conditional (`Failure("tryfind")`) |
| tail boundary (`0 < p - MIN p n - 1`) | **open** | residual goal 2; unprovable as stated without the `p ≤ n` split |
| `MIN p n = 1` (`pc+1` → `pc+126`) | **open** | residual goal 3; unchanged |
| tail back edge (`pc+117` → `pc+107`) | settled (XCII.590) | unchanged |
| tail terminal exit (`pc+117` → `pc+126`) | settled in scratch answer (XCII.623/624) | unchanged; not in residual |

---

## 6. Files and git state

Files written this round:

* `research/receipts/xcii624-cmadd-tail.md` (this new receipt)
* `.bench/xcii624/**` (git-ignored scratch): `resources.txt`, `main.answer`, `probe.answer`, `probe1.log`, `probe2.log`, `probe2_asm.txt`, `main3.log` … `main11.log`, `main11.residual.txt`, and `sealed_probe1/**`, `sealed_probe2/**`, `sealed_main3/**` … `sealed_main11/**`.

`src/**`, `tests/**`, `tools/cmadd_principal_check.ml`, `research/axis-a/**`, `research/sealed/**`, `TODO.md`, `README.md`, existing receipts and `.bench/s2n-bignum/**` were not modified. Therefore no `cargo build/test/clippy`, no 30-answer non-regression, and no census refresh apply or are claimed.

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii624-cmadd-tail.md
```

(Scratch `.bench/xcii624/**` is git-ignored.)

---

## 7. Honest boundary

* **Established in-kernel:** `CMADD_TAIL_ALGEBRA` (`hyps=0 mask=[1,2,3]`), together with the existing XCII.621/622/623 helpers re-checked in the same run; the repaired tail invariant (carried `read R11 s = word 0`); and **tail preservation (`pc+107` → `pc+117`) is kernel-closed**, reducing the residual from **4 to 3**.
* **Not established:** tail initialisation (`pc+78` → `pc+107`) did not close. It is a named residual: the generated obligation lacks the `p - MIN p n ∈ {0,1}` guard split (`je` at `pc+0x57` / `pc+0x69`), and on the `>= 2` branch the `nsum → a` bridge needs a carried bound `a < 2 EXP (64 * n)` not present in the current loop invariant. The tail boundary and `MIN p n = 1` remain open. No full `BIGNUM_CMADD_CORRECT` verdict; no `src/**` change, non-regression or census refresh. The scratch answer still carries debug print/marker tactics and was run with a 180 s debug cap (all kernel peaks ≈ 0.34 GiB, well under 3 G).
