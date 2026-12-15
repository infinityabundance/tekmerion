# XCII.625 — `cmadd` tail initialisation preparation: carried `a < 2^(64n)` and carry-overflow bounds kernel-checked (residual 3 → 3, named residual)

**Outcome (one line):** the two algebraic prerequisites for tail initialisation named in XCII.624 are now carried in the principal loop invariant and kernel-proved on both principal initialisation and principal preservation — `a < 2 EXP (64 * n)` (from `BIGNUM_FROM_MEMORY_BOUND`) and `val (read R11 s) + bitval (read CF s) < 2 EXP 64` (new kernel-checked helpers `CMADD_SNEXT_BOUND_HARD` and `CMADD_SNEXT_BOUND`, both `hyps=0 mask=[1,2,3]`) — while principal initialisation, principal preservation, principal back edge and tail preservation remain kernel-closed; **the residual stays at 3** because the tail-initialisation obligation itself still needs the `p - MIN p n ∈ {0,1}` exit-route split (not implemented this round), which is recorded as the named residual.

Work branch `staging`, HEAD `11a159c`. **No commit, push, branch or tag**; changes are left in the working tree. `src/**`, `tests/**`, `TODO.md`, `README.md`, `research/axis-a/**`, `research/sealed/**`, `tools/cmadd_principal_check.ml`, existing receipts and `.bench/s2n-bignum/**` were not modified. The only tracked-tree change is this new receipt; all answer/log work is in git-ignored `.bench/xcii625/**` (base `.bench/xcii624/main.answer` copied to `.bench/xcii625/base.answer`).

---

## 0. Resource record

`free -g` at the start of this round (`.bench/xcii625/resources.txt`):

```text
               total        used        free      shared  buff/cache   available
Mem:             125          31          30           0          64          93
Swap:            125          24         100
```

Available memory (93 G) was over 3× the 3 G cap. Every HOL process ran one at a time under `tools/cap.sh` (3 G; `--timeout 90` for debug/final runs, `--timeout 180` once on main4 which timed out, and one 20 s/60 s direct rerun of the already-compiled `sealed.exe` for localisation). Peak RSS in the final run was ≈ 0.34 GiB (`351252` KB max process VmHWM), far below 3 G.

### Verbatim `cap.sh:` lines (all runs this round)

From `.bench/xcii625/main*.log` (plus the manual direct-kernel localisation runs `direct7.log`/`direct7b.log`, which used `tools/cap.sh --timeout 20/60 3G -- .bench/xcii625/sealed_main7/sealed.exe`):

```text
# main1.log  (parse error in CMADD_SNEXT_BOUND proof; preprocessor)
cap.sh: group=1725372 rc=2 sampled_group_peak_rss_kb=19204 max_process_vmhwm_kb=13264
cap.sh: group=1725317 rc=1 sampled_group_peak_rss_kb=21552 max_process_vmhwm_kb=6124

# main2.log  (compile error: thm list vs thm in REWRITE_TAC[CONJUNCTS th])
cap.sh: group=1725578 rc=2 sampled_group_peak_rss_kb=19200 max_process_vmhwm_kb=13240
cap.sh: group=1725523 rc=1 sampled_group_peak_rss_kb=21664 max_process_vmhwm_kb=6160

# main3.log  (ARITH_RULE failure on nat subtraction B-2)
cap.sh: group=1726118 rc=0 sampled_group_peak_rss_kb=308136 max_process_vmhwm_kb=308136
cap.sh: group=1725709 rc=5 sampled_group_peak_rss_kb=39784 max_process_vmhwm_kb=6248

# main4.log  (TIMEOUT 180s: MESON/ARITH search with LE_TRANS transitivity)
cap.sh: TIMEOUT after 180s; process group 1729244 signalled (TERM then KILL)
cap.sh: group=1729244 rc=124 sampled_group_peak_rss_kb=39852 max_process_vmhwm_kb=6268

# main5.log  (tactic exception: seqapply Length mismatch in nested THENL)
cap.sh: group=1739820 rc=0 sampled_group_peak_rss_kb=308436 max_process_vmhwm_kb=308436
cap.sh: group=1739412 rc=5 sampled_group_peak_rss_kb=39796 max_process_vmhwm_kb=6300

# main6.log  (compile error: thm list vs thm in CONJUNCTS beq)
cap.sh: group=1743008 rc=2 sampled_group_peak_rss_kb=19160 max_process_vmhwm_kb=13276
cap.sh: group=1742953 rc=1 sampled_group_peak_rss_kb=21684 max_process_vmhwm_kb=6240

# main7.log  (TIMEOUT 70s: MESON blow-up in CMADD_SNEXT_BOUND_HARD)
cap.sh: TIMEOUT after 70s; process group 1743131 signalled (TERM then KILL)
cap.sh: group=1743131 rc=124 sampled_group_peak_rss_kb=39788 max_process_vmhwm_kb=6256

# main8.log  (HARD kernel-checked; MATCH_MP_TAC HARD: No match)
cap.sh: group=1763786 rc=0 sampled_group_peak_rss_kb=308336 max_process_vmhwm_kb=308336
cap.sh: group=1763380 rc=5 sampled_group_peak_rss_kb=31940 max_process_vmhwm_kb=6180

# main9.log  (same MATCH_MP_TAC: No match after rewriting goal)
cap.sh: group=1767290 rc=0 sampled_group_peak_rss_kb=308556 max_process_vmhwm_kb=308556
cap.sh: group=1766885 rc=5 sampled_group_peak_rss_kb=36572 max_process_vmhwm_kb=6248

# main10.log (debug print: SNEXT_TT_GOAL = h + 1 + 1 < B; no match)
cap.sh: group=1772203 rc=0 sampled_group_peak_rss_kb=307864 max_process_vmhwm_kb=307864
cap.sh: group=1771792 rc=5 sampled_group_peak_rss_kb=36664 max_process_vmhwm_kb=6276

# main11.log (Failure("tryfind") in FIRST_ASSUM hypothesis matching)
cap.sh: group=1775910 rc=0 sampled_group_peak_rss_kb=308228 max_process_vmhwm_kb=308228
cap.sh: group=1775502 rc=5 sampled_group_peak_rss_kb=36720 max_process_vmhwm_kb=6236

# main12.log (parse error from nested THENL bracket count)
cap.sh: group=1779108 rc=2 sampled_group_peak_rss_kb=19144 max_process_vmhwm_kb=13272
cap.sh: group=1779053 rc=1 sampled_group_peak_rss_kb=21720 max_process_vmhwm_kb=6228

# main13.log (Failure("tryfind") in hypothesis matching)
cap.sh: group=1779816 rc=0 sampled_group_peak_rss_kb=308864 max_process_vmhwm_kb=308864
cap.sh: group=1779409 rc=5 sampled_group_peak_rss_kb=39512 max_process_vmhwm_kb=6184

# main14.log (Failure("tryfind") in hypothesis matching; TAUT rewrites added)
cap.sh: group=1783364 rc=0 sampled_group_peak_rss_kb=308048 max_process_vmhwm_kb=308048
cap.sh: group=1782958 rc=5 sampled_group_peak_rss_kb=39948 max_process_vmhwm_kb=6320

# main15.log (same; patch script assertion failed before writing, rerun of main14 state)
cap.sh: group=1787236 rc=0 sampled_group_peak_rss_kb=308708 max_process_vmhwm_kb=308708
cap.sh: group=1786830 rc=5 sampled_group_peak_rss_kb=36584 max_process_vmhwm_kb=6216

# main16.log (HYPMISS: exists r c0 z l c x r1 ...)
cap.sh: group=1790786 rc=0 sampled_group_peak_rss_kb=309216 max_process_vmhwm_kb=309216
cap.sh: group=1790369 rc=5 sampled_group_peak_rss_kb=39832 max_process_vmhwm_kb=6188

# main17.log (helpers kernel-checked; CMADD_PRES_FAIL MATCH_MP_TAC in RNEWBND; residual 4)
cap.sh: group=1794357 rc=0 sampled_group_peak_rss_kb=347612 max_process_vmhwm_kb=347612
cap.sh: group=1793949 rc=5 sampled_group_peak_rss_kb=39892 max_process_vmhwm_kb=6232

# main18.log (RNEW_GOAL debug print; same MATCH_MP_TAC assoc mismatch; residual 4)
cap.sh: group=1798884 rc=0 sampled_group_peak_rss_kb=348292 max_process_vmhwm_kb=348292
cap.sh: group=1798454 rc=5 sampled_group_peak_rss_kb=39708 max_process_vmhwm_kb=8320

# main19.log (final: helpers + carried bounds; residual 3)
cap.sh: group=1803472 rc=0 sampled_group_peak_rss_kb=351252 max_process_vmhwm_kb=351252
cap.sh: group=1803046 rc=5 sampled_group_peak_rss_kb=39952 max_process_vmhwm_kb=8364

# direct localisation of main7 sealed.exe (already-compiled kernel; 20 s then 60 s)
cap.sh: TIMEOUT after 20s; process group 1747215 signalled (TERM then KILL)
cap.sh: group=1747215 rc=124 sampled_group_peak_rss_kb=128748 max_process_vmhwm_kb=128748
cap.sh: TIMEOUT after 60s; process group 1753226 signalled (TERM then KILL)
cap.sh: group=1753226 rc=124 sampled_group_peak_rss_kb=357628 max_process_vmhwm_kb=357628
```

---

## 1. Kernel-checked lemmas added

Reported in the final kernel run (`main19.log`, kernel `rc=0`):

```text
H_CMADD_SNEXT_BOUND_HARD_OK
H_CMADD_SNEXT_BOUND_OK
CMADD_SNEXT_BOUND_HARD hyps=0 mask=[1,2,3]
CMADD_SNEXT_BOUND hyps=0 mask=[1,2,3]
```

Exact statements:

```hol
CMADD_SNEXT_BOUND_HARD:
  !B r c0 z h l c x r1:num.
     B = 2 EXP 64 /\ r + c0 < B /\ z < B /\ c < B /\ x < B /\
     h + 1 < B /\ l + B * h = c * x /\
     r1 + B = r + z + c0 /\ r1 < B /\ B <= l + r1
     ==> h + 2 < B

CMADD_SNEXT_BOUND:
  !B r c0 z h l c x r1 (b1:bool) (cf:bool).
     B = 2 EXP 64 /\
     r + c0 < B /\ z < B /\ c < B /\ x < B /\
     h + 1 < B /\ l + B * h = c * x /\
     (b1 <=> B <= r + z + c0) /\
     r1 + B * bitval b1 = r + z + c0 /\ r1 < B /\
     (cf <=> B <= l + r1)
     ==> (h + bitval b1) + bitval cf < B
```

`CMADD_TAIL_ALGEBRA` (XCII.624) and all XCII.621/622/623 helpers remain kernel-checked in the same prelude.

---

## 2. What was added to the scratch answer

Scratch answer `.bench/xcii625/main.answer` (sha256 `d07884ee58b405eb3aa5dda2808f93175aa44079e7dbfee01cb9bd9815a5e146`). No goal or lemma statement was weakened; the principal loop invariant was **strengthened** by two conjuncts inside its carried part `p`:

```hol
a < 2 EXP (64 * n)
/\ val (read R11 s) + bitval (read CF s) < 2 EXP 64
```

Why these two are the named XCII.624 repairs:
- `a < 2 EXP (64 * n)` is derived in the principal initialisation branches from `read (memory :> bytes (word x,8 * n)) s7 = a` and `BIGNUM_FROM_MEMORY_BOUND`; it lets `BIGDIGITSUM_WORKS` turn `nsum {j | j < n} ...` into `a` on the `p - MIN p n >= 2` tail-init branch.
- `val (read R11 s) + bitval (read CF s) < 2 EXP 64` excludes the `R11 = word (2 EXP 64 - 1) /\ CF` overflow case, which otherwise makes the `p - MIN p n = 1` preamble branch and the `p = MIN` branch's `adc $0,%r11` lose a carry. It is proved on principal initialisation via `CMADD_HIGH_BOUND` + `BITVAL_BOUND`, and on principal preservation via `CMADD_SNEXT_BOUND` instantiated with `ACCUMULATE_ADC`/`CMADD_HIGH_BOUND`/`MULREL`/`R11VAL`/`CF10BIT`.

Both conjuncts are discharged by `ASM_REWRITE_TAC[]` at the end of the existing principal initialisation and principal preservation proofs (because the bound assumptions are in scope); `SB_1` … `SB_373` all still print, and no `CMADD_PINIT_FAIL`, `CMADD_PRES_FAIL` or `CMADD_PBACK_FAIL` appears in `main19.log`. Tail preservation (`MARK TAIL_POSTINV`, `TAIL_STEPS`, `TAIL_NORM`, `TAIL_REGS`, `TAIL_ARITH`, `TAIL_OTHER`, `TAIL_FRAME`) still closes.

---

## 3. Verbatim final kernel output (run main19)

Log `.bench/xcii625/main19.log` (kernel `rc=0`):

```text
H_CMADD_SNEXT_BOUND_HARD_OK
H_CMADD_SNEXT_BOUND_OK
CMADD_SNEXT_BOUND_HARD hyps=0 mask=[1,2,3]
CMADD_SNEXT_BOUND hyps=0 mask=[1,2,3]
...
MARK SB_373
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
sealed: REFUSED: adjudicator rejected the capture (adjudicator rc=1, kernel rc=0)
cap.sh: group=1803472 rc=0 sampled_group_peak_rss_kb=351252 max_process_vmhwm_kb=351252
cap.sh: group=1803046 rc=5 sampled_group_peak_rss_kb=39952 max_process_vmhwm_kb=8364
```

Residual file `.bench/xcii625/main19.residual.txt` has exactly 3 goals (unchanged identities):

1. `ensures x86` — **tail initialisation (`pc+78` → `pc+107`)**. Its precondition now carries the two new principal-exit conjuncts (`a < 2 EXP (64 * n)` and the `R11 + bitval CF` bound), but the obligation is still unconditional and therefore still false in the `p - MIN p n ∈ {0,1}` branches; the outer exit route must split on `p - MIN p n = 0`, `= 1`, `>= 2` before applying the tail loop.
2. `0 < p - MIN p n - 1` — **tail boundary** (will be discharged by `SIMPLE_ARITH_TAC` once the `= 0` / `= 1` case split is in place).
3. `ensures x86` — **`MIN p n = 1`** (`pc+1` → `pc+126`), unchanged.

Principal initialisation (`pc+1` → `pc+45`), principal preservation (`pc+45` → `pc+78`), principal back edge, tail preservation (`pc+107` → `pc+117`), tail back edge and tail terminal exit (`pc+117` → `pc+126`) are closed/absent from the residual.

---

## 4. Run table and failures (verbatim)

Command shape (same capture harness; debug cap 90 s, main4 180 s):

```sh
tools/cap.sh --timeout 90 3G -- .bench/xcii522/capture.sh \
  --task x86.bignum_cmadd.BIGNUM_CMADD_CORRECT --arch x86 \
  --statement .bench/xcii522/cmadd.statement.txt \
  --library-dir .bench/xcii34/gen \
  --object .bench/s2n-bignum/x86/generic/bignum_cmadd.o \
  --answer .bench/xcii625/main.answer --exec-ctor X86_MK_CORE_EXEC_RULE \
  --cap 3G --timeout 90 \
  --workdir /mnt/1tb_kingston/Tekmerion/.bench/xcii625/sealed_mainN
```

| run | change | result |
|---|---|---|
| main1 | added two carried invariants, pinit/preservation bound proofs, initial `CMADD_SNEXT_BOUND` | parse error (`sealed.ml` line 655): nested `THENL`/paren structure |
| main2 | restructured proof | compile error: `Hol_lib.thm list` vs `Hol_lib.thm` (`REWRITE_TAC[CONJUNCTS th]`) |
| main3 | fixed `CONJUNCTS` use | `===TACTIC EXCEPTION=== Failure("ARITH_RULE ... real_of_int ... linear_ineqs: no contradiction")` (nat `B - 2`) |
| main4 | replaced `B-2` by `r1 + 2 <= B`; kept `ASM_MESON_TAC[LE_TRANS]` | `cap.sh: TIMEOUT after 180s` (MESON transitivity search) |
| main5 | removed `LE_TRANS` MESON step | `===TACTIC EXCEPTION=== Failure("seqapply: Length mismatch")` |
| main6 | split HARD bounds; fixed `CONJUNCTS beq` | compile error: `thm list` vs `thm` (`REWRITE_TAC[CONJUNCTS beq]`) |
| main7 | fixed `CONJUNCTS beq` | `cap.sh: TIMEOUT after 70s` (MESON blow-up inside HARD; localised with direct 20 s/60 s runs to `CMADD_SNEXT_BOUND_HARD` before `H_CMADD_SNEXT_BOUND_HARD_OK`) |
| main8 | replaced MESON steps in HARD by deterministic rewrites/`ASM_ARITH_TAC` | `H_CMADD_SNEXT_BOUND_HARD_OK`; `===TACTIC EXCEPTION=== Failure("MATCH_MP_TAC: No match")` in `CMADD_SNEXT_BOUND` |
| main9 | added `REWRITE_TAC[ARITH_RULE x+1+1=x+2]` | same `Failure("MATCH_MP_TAC: No match")` |
| main10 | debug print `SNEXT_TT_GOAL: h + 1 + 1 < B` | same no-match (assoc/parse of the arithmetic rule) |
| main11 | fixed rule text to `x + 1 + 1 = x + 2` | `Failure("tryfind")` in `FIRST_ASSUM ACCEPT_TAC` hypothesis matching |
| main12 | restructured nested THENL | parse error (`sealed.ml` line 687: extra `]`) |
| main13 | removed extra bracket | `Failure("tryfind")` in hypothesis matching |
| main14 | added `(T <=> p) <=> p` / `(F <=> p) <=> ~p` TAUT rewrites | `Failure("tryfind")` in hypothesis matching |
| main15 | diagnostic patch aborted by Python assertion (`8` vs `9` lines) | reran main14 state; `Failure("tryfind")` |
| main16 | instrumented `HYPMISS` | `HYPMISS: exists r c0 z l c x r1.` (HARD variables left existential by bare `MATCH_MP_TAC`) |
| main17 | explicit `ISPECL` of all HARD variables | helpers kernel-checked (`H_CMADD_SNEXT_BOUND_HARD_OK`, `H_CMADD_SNEXT_BOUND_OK`, `hyps=0 mask=[1,2,3]`); `CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match")` in RNEWBND; residual 4 |
| main18 | debug print `RNEW_GOAL: (val (read RDX s4) + bitval (...) ) + bitval (...) < 2 EXP 64` | same no-match (right-assoc `+` in lemma vs left-assoc goal); residual 4 |
| main19 | changed `CMADD_SNEXT_BOUND` conclusion to `(h + bitval b1) + bitval cf < B`; fixed branch rewrite | **kernel rc=0; helpers `hyps=0 mask=[1,2,3]`; residual 3** (principal init/pres/pback + tail pres close) |

Verbatim key failure lines retained in `.bench/xcii625/main*.log`:

```text
main1:  Error while running external preprocessor (line 655 parse error)
main2:  Error: This expression has type Hol_lib.thm list but an expression was expected of type Hol_lib.thm
main3:  ===TACTIC EXCEPTION===
        Failure("ARITH_RULE `forall B l r1. l <= 1 /\\ r1 <= B - 2 ==> l + r1 < B`:
          ... linear_ineqs: no contradiction")
main4:  cap.sh: TIMEOUT after 180s; process group 1729244 signalled (TERM then KILL)
main5:  ===TACTIC EXCEPTION=== Failure("seqapply: Length mismatch")
main6:  Error: This expression has type Hol_lib.thm list ...
main7:  cap.sh: TIMEOUT after 70s; process group 1743131 signalled (TERM then KILL)
        (direct 60 s run tail: 0..0..1..2..4..9..21..49..96..162..242..392..588..1059..1676..2659..4046..5998..8785..13116..19079..27799..40154..58144..84251..120111..170363..240544..337983..475196..661087..934689..1302945..cap.sh: TIMEOUT)
main8/9: ===TACTIC EXCEPTION=== Failure("MATCH_MP_TAC: No match")
main10: SNEXT_TT_GOAL: h + 1 + 1 < B
main11: ===TACTIC EXCEPTION=== Failure("tryfind")
main12: Error while running external preprocessor (line 687 parse error)
main13/14/15: ===TACTIC EXCEPTION=== Failure("tryfind")
main16: HYPMISS: exists r c0 z l c x r1.
main17: CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match") ; ===RESIDUAL=== 4 subgoals
main18: RNEW_GOAL: (val (read RDX s4) + bitval (2 EXP 64 <= ...)) + bitval (...) < 2 EXP 64
        CMADD_PRES_FAIL: Failure("MATCH_MP_TAC: No match") ; ===RESIDUAL=== 4 subgoals
main19: CMADD_SNEXT_BOUND_HARD hyps=0 mask=[1,2,3]
        CMADD_SNEXT_BOUND hyps=0 mask=[1,2,3]
        ===RESIDUAL=== 3 subgoals (3 total)
```

No attempt weakened a theorem or helper statement; the two carried conjuncts are stronger invariants.

---

## 5. Per-transition status

| transition | status | evidence / residual |
|---|---|---|
| principal initialisation (`pc+1` → `pc+45`) | **kernel-closed** with strengthened invariant (new `a < 2^(64n)` and `R11+CF < 2^64` conjuncts) | no `CMADD_PINIT_FAIL`; `P_SRCL7` markers present |
| principal preservation (`pc+45` → `pc+78`) | **kernel-closed** with strengthened invariant (new overflow bound via `CMADD_SNEXT_BOUND`) | `MARK SB_1` … `SB_373`; `RNEWBND` accepted; no `CMADD_PRES_FAIL` |
| principal back edge | settled (XCII.590) | no `CMADD_PBACK_FAIL` |
| tail preservation (`pc+107` → `pc+117`) | **kernel-closed** (XCII.624) | markers through `TAIL_POSTINV`; unchanged |
| tail initialisation (`pc+78` → `pc+107`) | **open, named residual** | residual goal 1; prerequisites now kernel-proved and carried, but the `p - MIN p n ∈ {0,1}` exit-route split and the `= 0` / `= 1` straight-line terminal branches were **not implemented** this round |
| tail boundary (`0 < p - MIN p n - 1`) | **open** | residual goal 2; becomes `SIMPLE_ARITH_TAC` once the exit split provides `~(p - MIN p n = 0)` and `~(p - MIN p n = 1)` |
| `MIN p n = 1` (`pc+1` → `pc+126`) | **open** | residual goal 3; unchanged |
| tail back edge / tail terminal exit | settled (XCII.590/XCII.623–624) | not in residual |

---

## 6. Files and git state

Files written this round:

* `research/receipts/xcii625-cmadd-tail-init.md` (this new receipt)
* `.bench/xcii625/**` (git-ignored scratch): `resources.txt`, `base.answer`, `main.answer`, `main1.log` … `main19.log`, `main19.residual.txt`, `direct7.log`, `direct7b.log`, and `sealed_main1/**` … `sealed_main19/**`.

No `src/**`, `tests/**`, `tools/cmadd_principal_check.ml`, `research/axis-a/**`, `research/sealed/**`, `TODO.md`, `README.md`, existing receipts or `.bench/s2n-bignum/**` were modified. Therefore no `cargo build/test/clippy`, no 30-answer non-regression, and no census refresh apply or are claimed.

```text
$ git --no-optional-locks status --short
?? research/receipts/xcii625-cmadd-tail-init.md
```

(Scratch `.bench/xcii625/**` and `.bench/xcii624/**` are git-ignored.)

---

## 7. Honest boundary

* **Established in-kernel:** `CMADD_SNEXT_BOUND_HARD` and `CMADD_SNEXT_BOUND` (`hyps=0 mask=[1,2,3]`), together with all XCII.621/622/623/624 helpers re-checked; the strengthened principal invariant carrying both `a < 2 EXP (64 * n)` and `val (read R11 s) + bitval (read CF s) < 2 EXP 64`; and principal initialisation / preservation / back edge / tail preservation all still kernel-closed.
* **Not established:** tail initialisation (`pc+78` → `pc+107`) did not close; **residual stays 3** (tail init, tail boundary, `MIN p n = 1`). The remaining work is explicit and not a missing algebra fact anymore: (a) case-split the principal-exit route on `p - MIN p n = 0`, `= 1`, `>= 2`; (b) close the `= 0` and `= 1` straight-line branches to `pc+126` (with `DIVMOD`/`lowdigits`/`highdigits`); (c) on `>= 2`, apply the tail loop and prove its `pc+78 → pc+107` initialisation using `MIN p n = n`, `BIGDIGITSUM_WORKS` with the carried `a < 2^(64n)` bound, and the `R11+CF < 2^64` carry bound, then `SIMPLE_ARITH_TAC` closes the boundary. No full `BIGNUM_CMADD_CORRECT` verdict; no `src/**` change, non-regression or census refresh. The scratch answer still carries debug marker tactics and `CMADD_TRY_ACCEPT`; final kernel peak ≈ 0.34 GiB under the 3 G cap.
